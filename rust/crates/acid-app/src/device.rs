//! A device, and the rack of them.
//!
//! A [`Device`] is one machine: its own engine state ([`SharedState`]), its own pattern bank, its own number and name. A
//! [`Rack`] owns the list, the selection and the transport, and publishes what the other two threads read.

use std::sync::Arc;

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use acid_core::sampler::Region;
use acid_core::timing::clamp_bpm;
use arc_swap::ArcSwap;

use acid_core::bank::PatternBank;
use acid_core::pattern::Pattern;

use crate::effects::EffectKind;
use crate::midi::performance::{
    Binding, DeviceScope, PerformanceMap, PerformanceState, PerformanceTarget,
};
use crate::normalise::Normalise;
use crate::state::{AtomicF32, EffectSlot, SharedState};

use crate::arrangement::Arrangement;
use crate::song::SongRuntime;
use crate::song_key::SongKey;
/// The most devices a rack may hold.
///
/// The strip is two rows of four cells, so eight machines are always shown at once. A hard cap rather than a growing list:
/// the strip has to show every device at once, and a rack that outgrows its own strip is a layout problem this round does
/// not want. `+` greys out at the cap instead of failing silently.
pub const MAX_DEVICES: usize = 8;

/// What a device is, in the catalogue the picker reads.
///
/// Eleven entries today — the bass, the drum machine, the sampler, the polyphonic sampler, the FM machine, the JUNIOR,
/// the TEXZY, the RE-PLAYER, the CHOPPER, the CEAZY and the CORGY — and `match`es over it are written out in full on
/// purpose: a twelfth kind has to fail to compile wherever a decision is owed.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DeviceKind {
    /// The 303 clone: one voice, one bank, one shuffle.
    Acid,
    /// The drum machine: sixteen sample voices on the same bar, bank, transport and shuffle.
    Drums,
    /// The sampler: ten pitched voices over a patch of sampled zones, with the 303's tone and two routable LFOs.
    Sampler,
    /// The polyphonic sampler: the sampler's sound and controls, with a piano roll instead of a single-note step row.
    PolySampler,
    /// The DX7-style six-operator FM machine, with the sampler's piano roll and the shared tone stage.
    Fm,
    /// The JUNIOR-style subtractive-analog poly: DCO, cascaded-OTA filter, chorus.
    Junior,
    /// The TEXZY-style four-operator FM machine, with the FM face and a piano roll.
    Texzy,
    /// The RE-PLAYER: one voice over one long sample, with the sampler's tone and two LFOs and a piano roll.
    RePlayer,
    /// The CHOPPER: one break sliced per grid step and played on the sampler's ten-voice pool, triggered by note.
    Chopper,
    /// The CEAZY: a Casio CZ-101 style phase-distortion poly, with two lines and eight waveforms.
    Ceazy,
    /// The CORGY: an M1-style PCM workstation poly with two oscillators and 16/8 voices.
    Corgy,
}

/// Which pattern language a kind reads: the one partition behind the RANDOM box, the hover help and a kind change's
/// transfer rule.
///
/// Written out in `DeviceKind::pattern_language`, so a kind added to the catalogue must say which language it speaks.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PatternLanguage {
    /// The 303's step line, and the sampler's step face.
    Steps,
    /// The roll synths' note table: chords, lead lines and notes carried over from steps.
    Notes,
    /// The CHOPPER's slice triggers, stored as notes naming a slice.
    Slices,
    /// The drum machine's hit masks: each step's sixteen voice bits.
    Hits,
}

/// How a pattern in one kind's language transfers to another kind.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PatternTransfer {
    /// Same language: the pattern is carried verbatim.
    Keep,
    /// `Steps` to `Notes`: the step line becomes notes and the step half is kept.
    FromSteps,
    /// Incompatible: a non-empty pattern is cleared to an empty bar of its grid.
    Clear,
}

/// What one pattern became in a kind change.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct TransferredPattern {
    pub pattern: Pattern,
    pub converted: bool,
    pub lost: bool,
}

/// What a kind change took: how many patterns were cleared and how many converted.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct KindChange {
    pub lost: usize,
    pub converted: usize,
}

/// The rack refused to change a device's kind.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChangeKindError {
    /// There is no device at that index.
    NoSuchDevice,
}

impl DeviceKind {
    /// Every kind the picker offers, in the order it offers them.
    pub const ALL: [DeviceKind; 11] = [
        DeviceKind::Acid,
        DeviceKind::Drums,
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::RePlayer,
        DeviceKind::Chopper,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
    ];

    /// The kind `name` names, by the caption `name()` spells — the one mapping between a catalogue entry and the word a file
    /// stores. Derived from `ALL`, so a variant added or renamed needs no second list here.
    pub fn from_name(name: &str) -> Option<DeviceKind> {
        DeviceKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.name() == name)
    }

    /// The caption on a picker row, and the stem of a default name: `ACID 3`, `DRUMS 2`.
    pub fn name(self) -> &'static str {
        match self {
            DeviceKind::Acid => "ACID",
            DeviceKind::Drums => "DRUMS",
            DeviceKind::Sampler => "SAMPLER",
            DeviceKind::PolySampler => "POLYSAMPLER",
            DeviceKind::Fm => "FM",
            DeviceKind::Junior => "JUNIOR",
            DeviceKind::Texzy => "TEXZY",
            DeviceKind::RePlayer => "RE-PLAYER",
            DeviceKind::Chopper => "CHOPPER",
            DeviceKind::Ceazy => "CEAZY",
            DeviceKind::Corgy => "CORGY",
        }
    }

    /// Whether this kind's sound is a kit of samples — the question a card's `KIT` row and the rate-change reload both ask.
    ///
    /// Written out rather than compared with `== DeviceKind::Drums`: a third kind must fail to compile here and say whether it
    /// has a kit, not quietly take the `false` arm and get no row and no reload.
    pub fn has_kit(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => true,
            DeviceKind::Sampler => false,
            DeviceKind::PolySampler => false,
            DeviceKind::Fm => false,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => false,
            DeviceKind::RePlayer => false,
            DeviceKind::Chopper => false,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// Whether this kind's face is the drum grid — the question the trigger-row drain and the GM waiting-note flash ask.
    ///
    /// Written out for the reason [`DeviceKind::has_kit`] is: a kind added here must say whether it draws the drum grid, and
    /// `has_kit` is a different question (the sampler and the drum machine both answer a kit, but only the drum machine has
    /// the sixteen-row grid).
    pub fn has_drum_grid(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => true,
            DeviceKind::Sampler => false,
            DeviceKind::PolySampler => false,
            DeviceKind::Fm => false,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => false,
            DeviceKind::RePlayer => false,
            DeviceKind::Chopper => false,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// Whether this kind shares the tone stage whose seven dials live on the face and in the automation catalogue.
    ///
    /// Written out for the reason [`DeviceKind::has_kit`] is: a kind added here must say whether it has the tone stage,
    /// rather than take a `false` arm and quietly lose its dial lanes.
    pub fn has_tone_stage(self) -> bool {
        match self {
            DeviceKind::Acid => true,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => true,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => true,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => true,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => true,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// Whether this kind's face and machine have a song key: every kind except the drum grid and the CHOPPER, whose
    /// patterns hold GM percussion notes and slice numbers rather than pitches. The `KEY` toggle, `FORCE NOW` and the
    /// song-key snap all consult this one predicate.
    ///
    /// Written out for the reason [`DeviceKind::has_kit`] is: a kind added here must say whether the song key applies
    /// to it, rather than take a `false` arm and quietly inherit the drum machine's exemption.
    pub fn has_song_key(self) -> bool {
        match self {
            DeviceKind::Acid => true,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => true,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => true,
            DeviceKind::Junior => true,
            DeviceKind::Texzy => true,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => false,
            DeviceKind::Ceazy => true,
            DeviceKind::Corgy => true,
        }
    }

    /// Whether this kind's sound is a *patch* of samples — the question the rate-change reload and the first-frame fill ask.
    ///
    /// Written out for the reason [`DeviceKind::has_kit`] is: a kind added here must say whether it has one, rather than take a
    /// `false` arm that would leave it silent for ever with a green suite.
    pub fn has_patch(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => true,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => false,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => false,
            DeviceKind::RePlayer => false,
            DeviceKind::Chopper => false,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// The folder under `<data>/patches` where this kind's custom patches live, if this kind has patches.
    ///
    /// Written out in full for the reason [`DeviceKind::has_kit`] is: a kind added here must say where its patches go,
    /// rather than take a `None` arm that would leave its patches unresolvable.
    pub fn patch_folder(self) -> Option<&'static str> {
        match self {
            DeviceKind::Acid => None,
            DeviceKind::Drums => None,
            DeviceKind::Sampler => Some("SAMPLER"),
            DeviceKind::PolySampler => Some("POLYSAMPLER"),
            DeviceKind::Fm => None,
            DeviceKind::Junior => None,
            DeviceKind::Texzy => None,
            DeviceKind::RePlayer => None,
            DeviceKind::Chopper => None,
            DeviceKind::Ceazy => None,
            DeviceKind::Corgy => None,
        }
    }

    /// Whether this kind's face owns a piano roll — the question the `ROLL` switch and the mini preview ask. Written out
    /// for the reason [`DeviceKind::has_kit`] is.
    pub fn has_roll(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => false,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => true,
            DeviceKind::Junior => true,
            DeviceKind::Texzy => true,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => true,
            DeviceKind::Ceazy => true,
            DeviceKind::Corgy => true,
        }
    }

    /// Which pattern language this kind reads: the one mapping that decides `random_chords`, the randomiser `NOW` and
    /// `REPEAT RANDOM` call, the RANDOM box's hover words and a kind change's transfer rule. Written out in full so a
    /// new kind must answer.
    pub fn pattern_language(self) -> PatternLanguage {
        match self {
            DeviceKind::Acid | DeviceKind::Sampler => PatternLanguage::Steps,
            DeviceKind::Chopper => PatternLanguage::Slices,
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => PatternLanguage::Notes,
            DeviceKind::Drums => PatternLanguage::Hits,
        }
    }

    /// Whether this kind's roll is a chord progression (`NOW` and `REPEAT RANDOM`), which is also the set of kinds that
    /// offer the `MONO`/`POLY` mode key. Derived from [`DeviceKind::pattern_language`], so the two cannot drift.
    pub fn random_chords(self) -> bool {
        match self.pattern_language() {
            PatternLanguage::Notes => true,
            PatternLanguage::Steps | PatternLanguage::Slices | PatternLanguage::Hits => false,
        }
    }

    /// Whether this kind's face and machine carry the ADSR amp envelope. Written out for the reason
    /// [`DeviceKind::has_kit`] is: a kind added here must say whether it has the envelope, so a kind change knows
    /// whether to carry it and `saved_amp_env` knows whether to write it.
    pub fn has_amp_env(self) -> bool {
        match self {
            DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => true,
            DeviceKind::Acid | DeviceKind::Drums => false,
        }
    }

    /// How a pattern in this kind's language transfers to a kind of `to`'s language: `Keep` for equal languages,
    /// `FromSteps` for `Steps` to `Notes`, `Clear` for every other differing pair. Written out over all sixteen
    /// language pairs so a fifth language must answer here.
    pub fn pattern_transfer(self, to: DeviceKind) -> PatternTransfer {
        match (self.pattern_language(), to.pattern_language()) {
            (PatternLanguage::Steps, PatternLanguage::Steps)
            | (PatternLanguage::Notes, PatternLanguage::Notes)
            | (PatternLanguage::Slices, PatternLanguage::Slices)
            | (PatternLanguage::Hits, PatternLanguage::Hits) => PatternTransfer::Keep,
            (PatternLanguage::Steps, PatternLanguage::Notes) => PatternTransfer::FromSteps,
            (PatternLanguage::Steps, PatternLanguage::Slices)
            | (PatternLanguage::Steps, PatternLanguage::Hits)
            | (PatternLanguage::Notes, PatternLanguage::Steps)
            | (PatternLanguage::Notes, PatternLanguage::Slices)
            | (PatternLanguage::Notes, PatternLanguage::Hits)
            | (PatternLanguage::Slices, PatternLanguage::Steps)
            | (PatternLanguage::Slices, PatternLanguage::Notes)
            | (PatternLanguage::Slices, PatternLanguage::Hits)
            | (PatternLanguage::Hits, PatternLanguage::Steps)
            | (PatternLanguage::Hits, PatternLanguage::Notes)
            | (PatternLanguage::Hits, PatternLanguage::Slices) => PatternTransfer::Clear,
        }
    }

    /// Whether `pattern` has any content in this kind's pattern language: an `on` step anywhere in the steps table
    /// (held steps included), a live note, or a hit bit.
    pub fn pattern_has_content(self, pattern: &Pattern) -> bool {
        match self.pattern_language() {
            PatternLanguage::Steps => pattern.steps.iter().any(|step| step.on),
            PatternLanguage::Notes | PatternLanguage::Slices => pattern.note_count() > 0,
            PatternLanguage::Hits => pattern.steps.iter().any(|step| step.hits != 0),
        }
    }

    /// Whether this kind's face and machine carry the two rack LFOs. Written out for the same
    /// reason as `has_kit`.
    pub fn has_lfos(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => true,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => true,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => true,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => true,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// Whether a track of this kind has pitched notes a MIDI effect can transform.
    pub fn accepts_midi_fx(self) -> bool {
        match self {
            DeviceKind::Acid => true,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => true,
            DeviceKind::PolySampler => true,
            DeviceKind::Fm => true,
            DeviceKind::Junior => true,
            DeviceKind::Texzy => true,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => false,
            DeviceKind::Ceazy => true,
            DeviceKind::Corgy => true,
        }
    }

    /// Whether this kind's sound is a stored sample the first frame and the rate change reload.
    ///
    /// Written out for the reason [`DeviceKind::has_kit`] is: the RE-PLAYER and the CHOPPER are the kinds whose sound is
    /// neither a kit nor a patch, and borrowing `has_patch` would make the sampler's zone patch and this sample one
    /// answer.
    pub fn has_sample(self) -> bool {
        match self {
            DeviceKind::Acid => false,
            DeviceKind::Drums => false,
            DeviceKind::Sampler => false,
            DeviceKind::PolySampler => false,
            DeviceKind::Fm => false,
            DeviceKind::Junior => false,
            DeviceKind::Texzy => false,
            DeviceKind::RePlayer => true,
            DeviceKind::Chopper => true,
            DeviceKind::Ceazy => false,
            DeviceKind::Corgy => false,
        }
    }

    /// Whether another device of this kind fits in a rack of `count` devices.
    ///
    /// The strip's `+` and the picker's rows both grey out from this, so the two cannot disagree about when the rack is
    /// full. A greyed row still answers a click: the refusal is `Rack::add`'s to say, and a dead key would say nothing.
    pub fn enabled(self, count: usize) -> bool {
        // Every kind shares the rack's cap — the cap is the panel's width and the voice count, not the kind's.
        match self {
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => count < MAX_DEVICES,
        }
    }
}

/// Which theme a device paints its face in — its own, so eight machines are told apart at a glance, not the rack's.
///
/// A catalogue: `match`es over it are written out in full, so a theme added or removed fails to compile wherever a decision
/// is owed. The colours are `ui::theme`'s (`theme::palette`), derived from the five-colour palettes on
/// <https://www.media.io/color-palette/music-color-palette.html>; each one's five source colours live in `theme`'s table,
/// which is the one place they are written down.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Scheme {
    /// The face the instrument has always had: near-black slab, amber silkscreen.
    #[default]
    Black,
    /// Page 1.
    VinylNoir,
    /// Page 2.
    StageSpotlight,
    /// Page 3.
    JazzLounge,
    /// Page 4.
    SynthNeon,
    /// Page 5.
    AcousticSunrise,
    /// Page 6.
    FestivalCitrus,
    /// Page 7.
    IndieDusk,
    /// Page 8.
    OperaVelvet,
    /// Page 9.
    LoFiRain,
    /// Page 10.
    DrumlineConcrete,
    /// Page 11.
    ChoirPastel,
    /// Page 12.
    BasslineEmber,
    /// Page 13.
    PopBubblegum,
    /// Page 14.
    OrchestralIce,
    /// Page 15.
    GarageGrunge,
    /// Page 16.
    DiscoMirrorball,
    /// Page 17.
    AmbientMoss,
    /// Page 18.
    KPopCandy,
    /// Page 19.
    StudioSandalwood,
    /// Page 20.
    EdmLaser,
    /// Page 21.
    RetroCassette,
}

impl Scheme {
    /// The theme `name` names, by the caption `name()` spells — the mapping a saved device needs and nothing else does.
    /// Derived from `ALL` for the same reason `DeviceKind::from_name` is: a second list of twenty-two spellings would be the
    /// bug this repo has paid for twice.
    pub fn from_name(name: &str) -> Option<Scheme> {
        Scheme::ALL
            .iter()
            .copied()
            .find(|scheme| scheme.name() == name)
    }

    /// Every theme there is, in the order the card's list offers them.
    pub const ALL: [Scheme; 22] = [
        Scheme::Black,
        Scheme::VinylNoir,
        Scheme::StageSpotlight,
        Scheme::JazzLounge,
        Scheme::SynthNeon,
        Scheme::AcousticSunrise,
        Scheme::FestivalCitrus,
        Scheme::IndieDusk,
        Scheme::OperaVelvet,
        Scheme::LoFiRain,
        Scheme::DrumlineConcrete,
        Scheme::ChoirPastel,
        Scheme::BasslineEmber,
        Scheme::PopBubblegum,
        Scheme::OrchestralIce,
        Scheme::GarageGrunge,
        Scheme::DiscoMirrorball,
        Scheme::AmbientMoss,
        Scheme::KPopCandy,
        Scheme::StudioSandalwood,
        Scheme::EdmLaser,
        Scheme::RetroCassette,
    ];

    /// Where this theme sits in `ALL`. Found rather than written down: a second positional list is the bug this repo has
    /// paid for twice, and twenty-two arms of `Scheme::X => 12` would be exactly that.
    pub fn index(self) -> usize {
        Scheme::ALL
            .iter()
            .position(|scheme| *scheme == self)
            .expect("every scheme is in ALL")
    }

    /// The caption on the card's key and in its list.
    pub fn name(self) -> &'static str {
        match self {
            Scheme::Black => "BLACK",
            Scheme::VinylNoir => "VINYL NOIR",
            Scheme::StageSpotlight => "STAGE SPOTLIGHT",
            Scheme::JazzLounge => "JAZZ LOUNGE",
            Scheme::SynthNeon => "SYNTH NEON",
            Scheme::AcousticSunrise => "ACOUSTIC SUNRISE",
            Scheme::FestivalCitrus => "FESTIVAL CITRUS",
            Scheme::IndieDusk => "INDIE DUSK",
            Scheme::OperaVelvet => "OPERA VELVET",
            Scheme::LoFiRain => "LO FI RAIN",
            Scheme::DrumlineConcrete => "DRUMLINE CONCRETE",
            Scheme::ChoirPastel => "CHOIR PASTEL",
            Scheme::BasslineEmber => "BASSLINE EMBER",
            Scheme::PopBubblegum => "POP BUBBLEGUM",
            Scheme::OrchestralIce => "ORCHESTRAL ICE",
            Scheme::GarageGrunge => "GARAGE GRUNGE",
            Scheme::DiscoMirrorball => "DISCO MIRRORBALL",
            Scheme::AmbientMoss => "AMBIENT MOSS",
            Scheme::KPopCandy => "K POP CANDY",
            Scheme::StudioSandalwood => "STUDIO SANDALWOOD",
            Scheme::EdmLaser => "EDM LASER",
            Scheme::RetroCassette => "RETRO CASSETTE",
        }
    }
}

/// What `pattern` becomes changing from kind `from` to kind `to`.
///
/// A source-language-empty pattern transfers as `Pattern::empty_in(grid)` for every target, so stale data in the other
/// language half cannot surface on the new kind. `FromSteps` runs `Pattern::notes_from_steps()` and keeps the step half
/// verbatim; `Clear` turns a non-empty pattern into `Pattern::empty_in(grid)` and marks it lost.
pub fn transfer_pattern(pattern: Pattern, from: DeviceKind, to: DeviceKind) -> TransferredPattern {
    let grid = pattern.grid;
    if !from.pattern_has_content(&pattern) {
        return TransferredPattern {
            pattern: Pattern::empty_in(grid),
            converted: false,
            lost: false,
        };
    }
    match from.pattern_transfer(to) {
        PatternTransfer::Keep => TransferredPattern {
            pattern,
            converted: false,
            lost: false,
        },
        PatternTransfer::FromSteps => TransferredPattern {
            pattern: pattern.notes_from_steps(),
            converted: true,
            lost: false,
        },
        PatternTransfer::Clear => TransferredPattern {
            pattern: Pattern::empty_in(grid),
            converted: false,
            lost: true,
        },
    }
}

/// How many patterns in `bank` hold content in `kind`'s pattern language.
pub fn nonempty_patterns(bank: &PatternBank, kind: DeviceKind) -> usize {
    let slots = bank.pattern_count().min(acid_core::bank::TOTAL_PATTERNS);
    (0..slots)
        .filter(|slot| kind.pattern_has_content(bank.get(*slot)))
        .count()
}

/// The status-line words for a finished kind change: `changed <name> to <KIND>`, then the cleared and converted
/// counts when either is non-zero, singular for one.
pub fn kind_change_notice(name: &str, kind: DeviceKind, change: KindChange) -> String {
    let mut notice = format!("changed {name} to {}", kind.name());
    if change.lost > 0 {
        notice.push_str(&format!("; {} cleared", pattern_phrase(change.lost)));
    }
    if change.converted > 0 {
        notice.push_str(&format!("; {} converted", pattern_phrase(change.converted)));
    }
    notice
}

fn pattern_phrase(count: usize) -> String {
    if count == 1 {
        "1 pattern".to_string()
    } else {
        format!("{count} patterns")
    }
}

/// One machine: its own sound, its own patterns, its own identity.
pub struct Device {
    /// The kind is not a field here: the state carries it, and [`Device::kind`] reads it, so a device's face and its sound
    /// cannot disagree about which machine it is.
    /// The engine state this device's thread pair shares: its knobs, its pattern, its mute, its position.
    pub state: Arc<SharedState>,
    /// The sixty-four patterns this device is working through.
    pub bank: PatternBank,
    /// What this device hears: which ports, which channel, and whether it plays notes or only answers controllers. A device
    /// What this device hears: which ports, which channel, and whether it plays notes or only answers controllers. A device
    /// hears every open port unless its `PORTS` or `CHANNEL` is narrowed.
    pub inputs: crate::midi::route::InputFilter,
    /// Stable for the device's life: taken from the rack's counter when it is created, never reused and never renumbered.
    pub number: usize,
    /// What the strip and the cards call it. Editable, and distinct from its neighbours.
    pub name: String,
    /// Which way round this device paints its face. In memory only, like the name: the save file is frozen at 9 this phase,
    /// so a colour is gone on restart until the round that saves the whole rack.
    pub scheme: Scheme,
    /// One-bar clip envelopes per flat bank slot, keyed by `PatternBank::index_of`.
    pub clip_automation: std::collections::BTreeMap<usize, Vec<crate::automation::ClipEnvelope>>,
}

impl Device {
    /// What this device is.
    ///
    /// Read from the state, which is the one place the answer lives: `AudioRenderer` builds the machine a device renders
    /// from the same field, so a device's face and its sound cannot disagree about which machine it is.
    pub fn kind(&self) -> DeviceKind {
        self.state.kind
    }

    /// A brand-new device: the starter phrase in `A1`, the launch patch, and the number it was given, on a tempo cell of
    /// its own.
    pub fn new(kind: DeviceKind, number: usize) -> Self {
        Self::on(number, SharedState::for_kind(kind))
    }

    /// A brand-new device built on somebody else's state — how a device joins a rack, where the state holds the rack's own
    /// tempo cell so there is one tempo for every engine. The state already says which machine it is: the rack builds it
    /// with [`SharedState::with_tempo_for`].
    pub fn on(number: usize, state: Arc<SharedState>) -> Self {
        // The same pair `persist::new_song` builds, so a new device and a new song open on the same phrase.
        let starter = Self::starter_for(state.kind);
        let mut bank = PatternBank::new_empty();
        bank.replace(0, starter);
        Self::adopted(number, state, bank)
    }

    /// The pattern a brand-new device of this kind opens on.
    fn starter_for(kind: DeviceKind) -> acid_core::pattern::Pattern {
        match kind {
            // A chopper opens on the whole break playing in order: one note per slice, each in its own cell.
            DeviceKind::Chopper => {
                acid_core::chopper::play_in_order(acid_core::pattern::Grid::Sixteenth)
            }
            // The 303 phrase in steps. A drum device reads the same phrase with both masks zero — an empty grid —
            // because the 303's notes are not drum hits and a starter phrase for the drums is the factory banks' work.
            DeviceKind::Acid | DeviceKind::Drums => acid_core::factory::starter(),
            // A face with a roll reads notes, not steps: open the roll on the starter phrase rather than silence.
            DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => acid_core::factory::starter().notes_from_steps(),
        }
    }

    /// A device wrapped around state and patterns that already exist — what a session loads. Its kind is the state's.
    pub fn adopted(number: usize, state: Arc<SharedState>, bank: PatternBank) -> Self {
        let device = Self {
            number,
            name: Self::default_name(state.kind, number),
            scheme: Scheme::Black,
            // A loaded device hears everything, which is what the factory device does: a session that never opens the device
            // card cannot tell phase 2 happened.
            inputs: crate::midi::route::InputFilter::everything(),
            state,
            bank,
            clip_automation: std::collections::BTreeMap::new(),
        };
        device.publish_pattern();
        device
    }

    /// Give this device a whole bank of patterns, and open on its first: what loading a factory bank does.
    ///
    /// A bank is patterns only — the kit, the knobs, the name and the route are not its business, so a machine handed a
    /// groove keeps the sound it was edited to make. *Which* bank a device takes is its caller's question, and it is the
    /// caller's to answer: a drum device loads the drum banks, a 303 a song's, because a bank of masks played by the 303
    /// is silence rather than a line.
    pub fn load_bank(&mut self, bank: PatternBank) {
        self.bank = bank;
        self.bank.select(0);
        self.clip_automation.clear();
        self.publish_pattern();
    }

    /// Load a bank together with its remapped slot envelopes, replacing the old map.
    pub fn load_bank_with_envelopes(
        &mut self,
        bank: PatternBank,
        envelopes: std::collections::BTreeMap<usize, Vec<crate::automation::ClipEnvelope>>,
    ) {
        self.bank = bank;
        self.bank.select(0);
        self.clip_automation = envelopes;
        self.publish_pattern();
    }

    pub fn clip_envelopes(&self, slot: usize) -> &[crate::automation::ClipEnvelope] {
        self.clip_automation
            .get(&slot)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn set_clip_envelopes(
        &mut self,
        slot: usize,
        envelopes: Vec<crate::automation::ClipEnvelope>,
    ) {
        if envelopes.is_empty() {
            self.clip_automation.remove(&slot);
        } else {
            self.clip_automation.insert(slot, envelopes);
        }
    }

    pub fn clip_envelopes_mut(&mut self, slot: usize) -> &mut Vec<crate::automation::ClipEnvelope> {
        self.clip_automation.entry(slot).or_default()
    }

    /// The engine plays what `SharedState` holds, not what the bank holds: say which pattern the bank is on. A device
    /// whose state was never handed its pattern renders silence, which the mixer's sum test found the day a second
    /// device existed.
    ///
    /// One spelling, because a bank arrives two ways — a session load and a factory bank — and the second caller is how
    /// the first one's rule comes to be forgotten.
    fn publish_pattern(&self) {
        self.state
            .set_pattern(Arc::new(*self.bank.current_pattern()));
        self.state.set_pattern_index(self.bank.current());
    }

    /// The name a device carries until a hand types one: `ACID 3`.
    pub fn default_name(kind: DeviceKind, number: usize) -> String {
        format!("{} {number}", kind.name())
    }
}

/// The click rule for the solo chain and the two lock chains: `chain` is the current chain of device numbers, `number`
/// the clicked device, and `shift` whether Shift was held.
///
/// A normal click isolates the clicked device (`{number}`), or clears the chain when that device is already the only one
/// in it. A Shift-click adds the clicked device to the chain, or removes only that device when it is already in it.
/// Mute inverts this rule — see [`mute_after_click`].
pub(crate) fn chain_after_click(chain: &[usize], number: usize, shift: bool) -> Vec<usize> {
    if shift {
        if chain.contains(&number) {
            chain
                .iter()
                .copied()
                .filter(|member| *member != number)
                .collect()
        } else {
            let mut next = chain.to_vec();
            next.push(number);
            next
        }
    } else if chain == [number] {
        Vec::new()
    } else {
        vec![number]
    }
}

/// The mute click rule, the opposite of [`chain_after_click`]: `chain` is the current chain of muted device numbers,
/// `number` the clicked device, and `shift` whether Shift was held.
///
/// A normal click toggles only the clicked device — it joins the chain if absent and leaves it if present — without
/// changing any other muted device. A Shift-click isolates the clicked device: it unmutes every other muted device, or
/// clears it when it is the only one muted.
pub(crate) fn mute_after_click(chain: &[usize], number: usize, shift: bool) -> Vec<usize> {
    if shift {
        if chain == [number] {
            Vec::new()
        } else {
            vec![number]
        }
    } else if chain.contains(&number) {
        chain
            .iter()
            .copied()
            .filter(|member| *member != number)
            .collect()
    } else {
        let mut next = chain.to_vec();
        next.push(number);
        next
    }
}

/// The rack's one mix: the master fader, the master meter, and the global reverb every strip sends into.
///
/// An `Arc` of atomics rather than fields on each device, because it is not any device's — it is the bus's. `Rack` owns one
/// and clones it into [`BusState`] at publish, so the mixer reads it once per block without a republish per knob move, and the
/// panel reads the same cells the audio thread writes.
///
/// The master meter is written by the mixer once a block; everything else here is a position the panel and the file both own.
#[derive(Debug)]
pub struct GlobalMix {
    /// The master fader's position, `0.0..=1.0`, `1.0` at unity. One gain over both channels, applied before the ceiling.
    pub master: AtomicF32,
    /// The peak of the last block after the linked limiter: `max(|L|, |R|)`.
    pub master_peak: AtomicF32,
    /// Set by the mixer when the pre-limiter sum went over full scale; consumed by the panel's clip lamp. Never saved.
    pub clip: AtomicBool,
    /// The rack's two effect slots, in the band's order: every strip's send for a slot goes into that one instance — at the tap
    /// that strip's `PRE`/`POST` says — so a second send is a second *place* a strip can be put, not a second effect. Each slot
    /// is the same shape a strip's is: a kind, an `ON`, three positions and two switches.
    pub slots: [EffectSlot; 2],
    /// The rack's EQ: whether it is on, and its three gains as knob positions. It sits **after every return and before the
    /// master fader**, so it is the master's tone and shapes the rooms and the echoes; the fader and the ceiling stay the
    /// last things done to the mix.
    pub eq_on: AtomicBool,
    pub eq_low: AtomicF32,
    pub eq_mid: AtomicF32,
    pub eq_high: AtomicF32,
    /// Bumped by `Rack::panic`; every audio block that sees a new generation cuts all machines and effect tails.
    pub panic: AtomicU64,
    /// The sample browser's preview: a decoded sample the panel publishes once and the mixer loops into the output
    /// while it is there. An `ArcSwap` like a slot's vocoder sample — the UI thread swaps the `Arc`, the audio thread
    /// clones it once a block, and nothing on either side waits.
    preview: ArcSwap<Option<Arc<[f32]>>>,
}

impl GlobalMix {
    /// The current panic generation; the mixer remembers the last one it applied.
    pub fn panic_epoch(&self) -> u64 {
        self.panic.load(Ordering::Acquire)
    }

    /// Whether the mix clipped since the panel last looked; reading clears the flag.
    pub fn take_clip(&self) -> bool {
        self.clip.swap(false, Ordering::Relaxed)
    }

    /// Ask every audio reader to panic on its next block.
    pub fn request_panic(&self) {
        self.panic.fetch_add(1, Ordering::Release);
    }

    /// The preview the panel last published, if one is sounding. A clone of the `Arc`, not of the samples.
    pub fn preview(&self) -> Option<Arc<[f32]>> {
        self.preview.load().as_ref().clone()
    }

    /// Publish a decoded preview for the mixer to loop while browsing, or clear it with `None`.
    pub fn set_preview(&self, sample: Option<Arc<[f32]>>) {
        self.preview.store(Arc::new(sample));
    }
}

impl Default for GlobalMix {
    fn default() -> Self {
        Self {
            master: AtomicF32::new(1.0),
            master_peak: AtomicF32::new(0.0),
            clip: AtomicBool::new(false),
            slots: std::array::from_fn(|slot| EffectSlot::new(EffectKind::DEFAULT_SLOTS[slot])),
            // Flat and off, like a strip's: the rack's EQ at the centre is a bypass, and a session that has never touched
            // it is filtered by nothing. The delay is off and its send is zero, so the default rack makes no echoes.
            eq_on: AtomicBool::new(false),
            eq_low: AtomicF32::new(0.5),
            eq_mid: AtomicF32::new(0.5),
            eq_high: AtomicF32::new(0.5),
            panic: AtomicU64::new(0),
            preview: ArcSwap::from_pointee(None),
        }
    }
}

/// What the audio callback and the MIDI handlers read: the rack's devices, in rack order.
///
/// One published value rather than several atomics, so a reader can never see a half-changed list. `Rack::publish` writes it;
/// the mixer loads it once per block and each port's router loads it once per message.
#[derive(Debug)]
pub struct BusState {
    /// One entry per device, in rack order. The mixer reconciles its engines against this list and nothing else.
    pub slots: Vec<Arc<SharedState>>,
    /// One entry per device, in the same order: what each device hears. Read by the MIDI handlers, ignored by the mixer.
    pub routes: Vec<crate::midi::route::InputFilter>,
    /// The rack's one mix — the master fader, the master meter and the global reverb. Shared with the panel, because it is
    /// nobody's device: `Arc::clone` moves a pointer, not a parameter, so a knob move costs the bus no publish at all.
    pub global: Arc<GlobalMix>,
    /// One entry per device, in the same order: each device's **stable number**, which is what a sidechain names its source by.
    ///
    /// Derived from the devices on every publish rather than stored twice: `Device::number` is the one home of the fact, and this is
    /// the list the mixer resolves a slot's key against.
    pub numbers: Vec<usize>,
    /// The rack's one performance map, focus and learn capture. Shared by the MIDI handlers and the panel.
    pub performance: Arc<PerformanceState>,
    /// The rack's song runtime: shared with the mixer for seek, playhead and finished, and with automation.
    pub song: Arc<SongRuntime>,
}

/// The rack refused to take another device.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum AddError {
    /// [`MAX_DEVICES`] is already holding devices.
    AtCapacity,
    /// There is no device at that index.
    NoSuchDevice,
}

/// The rack refused to give up a device.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum RemoveError {
    /// A rack always holds at least one device: there is nothing to play a pattern on without one.
    LastDevice,
    /// There is no device at that index.
    OutOfRange,
}

/// What the panel asks the rack to do.
///
/// The panel paints and asks; `main` owns the list and answers. A catalogue: `main`'s drain matches it in full, so a new
/// request fails to compile where a decision is owed.
#[derive(Clone, PartialEq, Debug)]
pub enum Request {
    /// Show this device on the panel.
    Select(usize),
    /// Apply the mute click rule to this device — the index the key was drawn for, never the selected one. `chain` is
    /// `true` when Shift was held: a normal click toggles only that device's mute without changing any other muted
    /// device, while a Shift-click isolates it (unmutes every other muted device, or clears it when it is the only one
    /// muted).
    ClickMute { index: usize, chain: bool },
    /// Apply the solo click rule to this device — the index the key was drawn for, never the selected one. `chain` is
    /// `true` when Shift was held: a normal click isolates the clicked device (or clears a single solo), a Shift-click
    /// adds it to the chain or removes only that device when it is already in it.
    ClickSolo { index: usize, chain: bool },
    /// Apply the keyboard-lock click rule to this device — the index the key was drawn for, never the selected one.
    /// `chain` is `true` when Shift was held: a normal click isolates the clicked device (or clears a single lock), a
    /// Shift-click adds it to the chain or removes only that device when it is already in it.
    ClickKeyboardLock { index: usize, chain: bool },
    /// Apply the automation-lock click rule to this device, with the same rule as the keyboard lock.
    ClickAutomationLock { index: usize, chain: bool },
    /// Open this device's card. A request rather than panel state for the same reason the settings card's lists are: what
    /// a card shows is a reading of the machine, and `main` is the only thing allowed to take that reading.
    Open(usize),
    /// Close whichever card is open.
    Close,
    /// Add a device of this kind.
    Add(DeviceKind),
    /// The `+` was clicked: offer the kinds there are. Nothing is added until a row is clicked.
    OpenPicker,
    /// Rename this device. The panel asks with what was typed and shows what the rack answers: a collision lands as
    /// `BASS (2)`, and the panel must display the store's answer, not the hand's.
    Rename(usize, String),
    /// Whether this device plays what it hears, or only answers controllers.
    SetRole(usize, crate::midi::route::Role),
    /// Which of the opened ports may address this device.
    SetPorts(usize, crate::midi::route::Ports),
    /// Which channel on those ports.
    SetChannel(usize, crate::midi::route::Channel),
    /// Which way round this device paints its face. The card's `COLOUR` key asks for the other scheme.
    SetScheme(usize, Scheme),
    /// Change this device's kind in place — the card's `TYPE` list or its warning confirmation. The index is the card's
    /// device, never the selected one, and `main` owns the undo clearing, dirty flags and notice.
    SetKind(usize, DeviceKind),
    /// The REMOVE key: arm it. Nothing goes until the second click.
    AskRemove(usize),
    /// The second click on REMOVE: this device may go, unless it is the last one.
    ConfirmRemove(usize),

    /// A copy of this device: the card's `DUPLICATE`. The rack places it last under a name it makes distinct and carries the
    /// source's decoded kit, so nothing here needs a sample rate.
    Duplicate(usize),
    /// Play this patch on the **selected** device — the sampler's card. A name, because a patch is code: resolving it needs
    /// the sample rate, which is `main`'s and not the panel's.
    SetPatch(String),
    /// Play this bank-qualified FM voice on the selected FM device.
    SetFmPatch(crate::fm_banks::FmVoice),
    /// Open the DX7 `.syx` file dialog for the selected FM device's card.
    ImportFmSysex,
    /// Play this bank-qualified Junior voice on the selected Junior device.
    SetJuniorPatch(crate::junior_banks::JuniorVoice),
    /// Open the Juno-106 `.syx` file dialog for the selected Junior device's card.
    ImportJunoSysex,
    /// Play this bank-qualified TEXZY voice on the selected TEXZY device.
    SetTexzyPatch(crate::texzy_banks::TexzyVoice),
    /// Open the TX81Z `.syx` file dialog for the selected TEXZY device's card.
    ImportTx81zSysex,
    /// Play this bank-qualified CEAZY voice on the selected CEAZY device.
    SetCeazyPatch(crate::ceazy_banks::CeazyVoice),
    /// Open the Casio CZ `.syx` file dialog for the selected CEAZY device's card.
    ImportCeazySysex,
    /// Play this bank-qualified CORGY voice on the selected CORGY device.
    SetCorgyPatch(crate::corgy_banks::CorgyVoice),
    /// Open the Korg M1-style `.syx` file dialog for the selected CORGY device's card.
    ImportCorgySysex,
    /// Play the named break from the named bank (a factory genre key, or the user bank) on the selected CHOPPER. A name
    /// and a bank rather than bytes, because resolving and decoding needs the sample rate, which is `main`'s.
    SetChopperBreak { bank: String, name: String },
    /// Adopt this patch on the selected device and open its edit card. `main` resolves and publishes the patch first, then
    /// calls `PanelState::open_edit_card`, so the card never paints a patch the player did not ask for.
    EditPatch(String),
    /// Save the open patch draft once: write the document (moving a renamed folder together) and keep the card open
    /// clean. Does nothing when the draft has no edits.
    SavePatch,
    /// Discard the open patch draft, removing its staged WAVs and restoring the patch the card opened on.
    CancelPatch,

    /// A drag on the strip, released: move the device `number` to the slot `to`. The **number** rather than an index, because
    /// the cell the drag started on may name a slot that has moved by the time the hand lets go.
    MoveDevice { number: usize, to: usize },

    /// Delete a patch the player brought in, by name.
    DeletePatch(String),
    /// Trim one zone of the playing patch: the start, end and sustain loop the card moved. `main` writes the document and
    /// publishes the patch `set_region` answers.
    TrimZone { zone: u8, region: Region },
    /// Rename a patch of the player's: the old folder name and what was typed. `main` moves the folder and document
    /// together, then follows every device that named the old patch.
    RenamePatch { old: String, typed: String },
    /// Set one edge (`Low`/`High`) of a zone's key range to `key`, or clear that edge's override with `None` (AUTO).
    SetZoneRange {
        zone: u8,
        edge: crate::patch_library::RangeEdge,
        key: Option<u8>,
    },
    /// Set one zone's root frequency; `main` refuses a non-finite or non-positive root.
    SetZoneRoot { zone: u8, root_hz: f32 },
    /// Re-measure one zone's root from its current playback region on the open draft; leaves it unchanged on no pitch.
    DetectZoneRoot { zone: u8 },
    /// Set one zone's level, clamped to `0.0..=1.0`.
    SetZoneLevel { zone: u8, level: f32 },
    /// Remove one zone's document entry from the playing patch; the WAV stays in the folder.
    RemoveZone { zone: u8 },
    /// Normalise one zone's stored WAV in place on the open draft, through
    /// [`crate::patch_library::draft_normalise_zone`].
    NormaliseZone { zone: u8, normalise: Normalise },
    /// Normalise a RE-PLAYER's stored sound in place, through [`crate::persist::normalise_sound`].
    NormaliseRePlayerSample { device: usize, normalise: Normalise },
}

/// A list of devices, the one the panel is showing, and what the other threads read.
/// The three things a transport can be. Stopped and Paused are both silent; they differ in what a play does next.
///
/// This is the rack's, and each device's copy is a mirror of it (`SharedState::transport`). The audio thread reads the mirror
/// and decides what a change means for the engine: a play out of `Paused` resumes on the kept step, a play out of `Stopped`
/// starts the bar again. Below the engine there is only one silence, which is why this is where the distinction lives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Transport {
    #[default]
    Stopped = 0,
    Playing = 1,
    Paused = 2,
}

impl Transport {
    /// The catalogue: every state, in the order the deck's keys and the byte numbering follow.
    pub const ALL: [Transport; 3] = [Transport::Stopped, Transport::Playing, Transport::Paused];

    /// The byte an atomic carries, written out in full so a fourth state fails to compile *here* rather than arriving at the
    /// audio thread as `Stopped` with the panel lit. The catalogue owns the numbering.
    pub fn byte(self) -> u8 {
        match self {
            Transport::Stopped => 0,
            Transport::Playing => 1,
            Transport::Paused => 2,
        }
    }

    /// The state a byte carries, read through [`Transport::ALL`] so the decode cannot drift from the encode. An unknown byte
    /// reads as `Stopped`: a transport is not a thing to guess at.
    pub fn from_mirror(byte: u8) -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|state| state.byte() == byte)
            .unwrap_or(Transport::Stopped)
    }

    /// Whether the clock runs. False for a pause: a paused deck is not playing, it is merely still on its step.
    pub fn is_playing(self) -> bool {
        self == Transport::Playing
    }
}

pub struct Rack {
    devices: Vec<Device>,
    selected: usize,
    /// The number the next device will be given. A high-water mark: a removal never frees one, so two devices never share a
    /// default name and "the one I muted" is still the one that was muted.
    next_number: usize,
    /// The rack's transport, as one of three states. An atomic because the rack is read from the panel and from the MIDI
    /// thread; the devices' own copies are mirrors of it, never a second opinion. Every device follows it, so a play starts
    /// them all on one frame — the downbeats coincide rather than drifting apart by a block.
    transport: AtomicU8,
    /// The rack's tempo: one cell, and the same cell in every device's `SharedState`. The panel, an external clock and a
    /// tempo controller all write it, and every engine reads it at its next block, so no fan-out and no frame stands between
    /// a hand and the sound. Swing stays each device's own.
    tempo_bpm: Arc<AtomicF32>,
    bus: Arc<ArcSwap<BusState>>,
    /// The rack's one mix. Owned here and cloned into the bus at publish; the panel holds the same `Arc`.
    global: Arc<GlobalMix>,
    /// The rack-level performance map, shared with the panel and the MIDI handlers.
    performance: Arc<PerformanceState>,
    /// The song arrangement: per-device lanes of clips over bars.
    arrangement: Arrangement,
    /// The compiled-arrangement snapshot and playback source shared with the song playback path.
    song_runtime: Arc<SongRuntime>,
    /// The compile-time pattern fill for an armed or running song record pass (never saved).
    record_fill: Option<crate::arrangement::RecordFill>,
}

impl Rack {
    /// Publish the current bank slot's clip envelopes to every device's shared state. One writer
    /// for every envelope edit, record pass and song load, so no path can update storage and miss
    /// the atomics the audio callback and panel read.
    pub fn publish_clip_envelopes(&self) {
        for device in &self.devices {
            let slot = device.bank.current();
            let envelopes = device.clip_envelopes(slot);
            if device.state.clip_envelopes().as_slice() != envelopes {
                device.state.set_clip_envelopes(envelopes.to_vec());
            }
        }
    }

    /// Compile the current arrangement against the live rack and publish it to the song runtime.
    pub fn compile_song(&self) {
        let compiled = crate::arrangement::compile(self.arrangement(), self);
        self.song_runtime().publish_compiled(compiled);
    }

    /// The session's rack: every machine the file carries, at the tempo it was saved at.
    pub fn from_saved(saved: &crate::persist::SavedState) -> Self {
        let tempo_bpm = Arc::new(AtomicF32::new(clamp_bpm(saved.bpm)));
        let song_runtime = SongRuntime::new();
        let devices = Self::devices_for(saved, &tempo_bpm, &song_runtime);
        let next_number = devices
            .iter()
            .map(|device| device.number)
            .max()
            .unwrap_or(0)
            + 1;
        // The rack's own mix comes from the document, before the machines are published: the bus carries this `Arc`, so a
        // session opened at half master opens at half master rather than ramping down from unity.
        let global = Arc::new(GlobalMix::default());
        crate::persist::apply_global(&saved.global, &global);
        let performance = Arc::new(PerformanceState::new());
        install_saved_performance(&performance, saved);
        if let Some(first) = devices.first() {
            performance.set_focus_device(first.number);
        }
        let mut arrangement = saved.arrangement.clone();
        let numbers: Vec<usize> = devices.iter().map(|device| device.number).collect();
        arrangement.sanitize(&numbers);
        let rack = Self {
            devices,
            selected: 0,
            next_number,
            transport: AtomicU8::new(Transport::Stopped.byte()),
            tempo_bpm,
            bus: Arc::new(ArcSwap::from_pointee(BusState {
                slots: Vec::new(),
                routes: Vec::new(),
                global: Arc::clone(&global),
                numbers: Vec::new(),
                performance: Arc::clone(&performance),
                song: Arc::clone(&song_runtime),
            })),
            global,
            performance,
            arrangement,
            song_runtime,
            record_fill: None,
        };
        rack.set_song_key(SongKey::from_byte(saved.song_key));
        rack.sync_transport();
        rack.publish();
        rack
    }

    /// Replace every machine with the ones `saved` carries, keeping this rack's **tempo cell**, transport and bus: the audio
    /// thread holds the bus and every engine holds the cell, so a load may not swap either of them out. The panel shows slot 0
    /// afterwards — the file records no selection, and "where I was" means nothing once the rack it pointed into is gone.
    ///
    /// The document's own `bpm` is **not** read. This is the seam a document with no clock goes through — a rack file — and a
    /// song's load adds its tempo on top, in [`Self::replace_from_saved`].
    pub fn replace_devices_from(&mut self, saved: &crate::persist::SavedState) {
        self.devices = Self::devices_for(saved, &self.tempo_bpm, &self.song_runtime);
        let numbers: Vec<usize> = self.devices.iter().map(|device| device.number).collect();
        self.arrangement.sanitize(&numbers);
        // The rack's mix travels with the machines: a load that forgot the master would leave the console's one big fader
        // showing a number nothing on disk agreed with. The meter is not written — it is the last block's peak.
        crate::persist::apply_global(&saved.global, &self.global);
        self.sync_solo();
        self.selected = 0;
        self.next_number = self
            .devices
            .iter()
            .map(|device| device.number)
            .max()
            .unwrap_or(0)
            + 1;
        install_saved_performance(&self.performance, saved);
        // Locks are live performance state, and every device they could name has just been replaced.
        self.performance.set_keyboard_locks(Vec::new());
        self.performance.set_automation_locks(Vec::new());
        if let Some(first) = self.devices.first() {
            self.performance.set_focus_device(first.number);
        }
        self.sync_transport();
        self.publish();
    }

    /// A song load: the machines, and the document's tempo. The tempo is set before the machines are built on the one cell,
    /// so the bus is published with the clock the file asked for rather than the one the session had.
    pub fn replace_from_saved(&mut self, saved: &crate::persist::SavedState) {
        self.set_tempo_bpm(saved.bpm);
        self.replace_devices_from(saved);
        self.set_song_key(SongKey::from_byte(saved.song_key));
        self.arrangement = saved.arrangement.clone();
        let numbers: Vec<usize> = self.devices.iter().map(|device| device.number).collect();
        self.arrangement.sanitize(&numbers);
    }

    /// Every machine a document describes, each holding `tempo` — the rack's one cell, so a tempo written by the panel or the
    /// MIDI thread is heard by every engine without a fan-out.
    fn devices_for(
        saved: &crate::persist::SavedState,
        tempo: &Arc<AtomicF32>,
        song: &Arc<SongRuntime>,
    ) -> Vec<Device> {
        if saved.devices.is_empty() {
            return vec![Self::device_from_saved(
                &crate::persist::SavedDevice::default(),
                tempo,
                song,
            )];
        }
        saved
            .devices
            .iter()
            .map(|one| Self::device_from_saved(one, tempo, song))
            .collect()
    }

    /// One machine from the file's description of it, on `tempo`.
    ///
    /// The one place a document becomes a device: a session load, a recall and a duplicate all arrive here, so a field the
    /// file keeps cannot be remembered by one caller and forgotten by another.
    fn device_from_saved(
        saved: &crate::persist::SavedDevice,
        tempo: &Arc<AtomicF32>,
        song: &Arc<SongRuntime>,
    ) -> Device {
        let mut device = Device::adopted(
            saved.number,
            crate::persist::saved_device_to_shared_with_song(
                saved,
                Arc::clone(tempo),
                Arc::clone(song),
            ),
            saved.bank.clone(),
        );
        device.name = saved.name.clone();
        device.scheme = Scheme::from_name(&saved.scheme).unwrap_or_default();
        // A saved device whose only port was the ALSA virtual loopback is repaired to "all ports", so it follows the
        // real input default. An empty Named list is a deliberately silent device and stays silent.
        let ports = match &saved.inputs.ports {
            crate::midi::route::Ports::Named(names)
                if crate::midi::ports::only_virtual_through(names) =>
            {
                crate::midi::route::Ports::All
            }
            crate::midi::route::Ports::Named(names) => {
                crate::midi::route::Ports::Named(names.clone())
            }
            crate::midi::route::Ports::All => crate::midi::route::Ports::All,
        };
        device.inputs = crate::midi::route::InputFilter {
            ports,
            channel: saved.inputs.channel,
            role: saved.inputs.role,
        };
        device.clip_automation.clear();
        let live = [saved.number];
        for saved_env in &saved.clip_automation {
            let slot = usize::from(saved_env.slot);
            if slot >= acid_core::bank::TOTAL_PATTERNS {
                continue;
            }
            let mut envelopes = saved_env.envelopes.clone();
            crate::automation::sanitize_envelopes(&mut envelopes, saved.number, &live);
            if !envelopes.is_empty() {
                device.clip_automation.insert(slot, envelopes);
            }
        }
        device
    }

    /// The bus, for the audio thread and the MIDI handlers to hold a clone of.
    pub fn bus(&self) -> Arc<ArcSwap<BusState>> {
        Arc::clone(&self.bus)
    }

    /// The rack's one mix, for the panel to hold: the master fader and meter, and the global reverb's controls. The same `Arc`
    /// the bus carries, so the panel's master fader and the audio thread's master gain are one cell.
    pub fn global_arc(&self) -> Arc<GlobalMix> {
        Arc::clone(&self.global)
    }

    /// The rack-level performance state, for the panel and for `main`.
    pub fn performance(&self) -> &PerformanceState {
        &self.performance
    }

    /// The same performance state as an `Arc`, for `PanelState`.
    pub fn performance_arc(&self) -> Arc<PerformanceState> {
        Arc::clone(&self.performance)
    }

    /// Install a shipped template, resolving its `TrackAt` placements to the device numbers currently in those rack slots.
    /// The selected machine and focused effect stay where the player left them. Accepts the template or its shipped name;
    /// an unknown name changes nothing and answers false.
    pub fn apply_template<S: TemplateSource>(&mut self, source: S) -> bool {
        let Some(template) = source.controller_template() else {
            return false;
        };
        let mut bindings = Vec::new();
        for row in template.bindings {
            let target = match row.target {
                crate::midi::templates::TemplateTarget::Direct(target) => target,
                crate::midi::templates::TemplateTarget::TrackAt { slot, target } => {
                    let Some(device) = self.devices.get(slot) else {
                        continue;
                    };
                    place_on_device(target, device.number)
                }
            };
            if bindings.len() >= crate::midi::performance::MAX_BINDINGS {
                break;
            }
            bindings.push(Binding {
                input: row.input,
                target,
                source: Some(template.name.to_string()),
            });
        }
        let layer = PerformanceMap {
            template: Some(template.name.to_string()),
            port_match: template.port_match.map(str::to_string),
            note_focus: template.note_focus,
            bindings,
        };
        let set = self.performance.layers();
        let mut maps: Vec<PerformanceMap> = set.layers.iter().map(|map| (**map).clone()).collect();
        let any_templates = maps.iter().any(|map| map.template.is_some());
        if !any_templates {
            maps = vec![layer];
        } else if let Some(index) = maps
            .iter()
            .position(|map| map.template.as_deref() == Some(template.name))
        {
            maps[index] = layer;
        } else {
            maps.push(layer);
        }
        self.performance.install_layers(maps);
        true
    }

    /// Toggle a shipped template layer: apply it when absent, remove that layer when active. Returns whether the map
    /// changed; an unknown name changes nothing and answers false.
    pub fn toggle_template<S: TemplateSource>(&mut self, source: S) -> bool {
        let Some(template) = source.controller_template() else {
            return false;
        };
        if self.performance.template_active(template.name) {
            let set = self.performance.layers();
            let mut maps: Vec<PerformanceMap> = set
                .layers
                .iter()
                .map(|map| (**map).clone())
                .filter(|map| map.template.as_deref() != Some(template.name))
                .collect();
            if maps.is_empty() {
                maps.push(PerformanceMap {
                    template: None,
                    port_match: None,
                    note_focus: false,
                    bindings: Vec::new(),
                });
            }
            self.performance.install_layers(maps);
            true
        } else {
            self.apply_template(template)
        }
    }

    /// Clear the performance map back to a single custom, unbound layer.
    pub fn clear_performance_map(&mut self) {
        self.performance.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: Vec::new(),
        });
    }

    /// Publish the device list. Adding, removing or moving a device ends here; a selection does not, because nothing but the panel
    /// draws one. An `ArcSwap::store` never blocks a reader.
    pub fn publish(&self) {
        // Built in one pass, so the two lists cannot drift: every reader assumes `routes[i]` belongs to `slots[i]`.
        let mut slots = Vec::with_capacity(self.devices.len());
        let mut routes = Vec::with_capacity(self.devices.len());
        let mut numbers = Vec::with_capacity(self.devices.len());
        for device in &self.devices {
            slots.push(Arc::clone(&device.state));
            routes.push(device.inputs.clone());
            numbers.push(device.number);
        }
        self.bus.store(Arc::new(BusState {
            slots,
            routes,
            global: Arc::clone(&self.global),
            numbers,
            performance: Arc::clone(&self.performance),
            song: Arc::clone(&self.song_runtime),
        }));
    }

    /// What the other threads currently see.
    pub fn hold(&self) -> Arc<BusState> {
        self.bus.load_full()
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Show a device. An index that is not there is refused rather than clamped: the caller decides what to show instead.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.devices.len() {
            return false;
        }
        self.selected = index;
        self.performance
            .set_focus_device(self.devices[index].number);
        true
    }

    /// The device the panel is showing.
    pub fn device(&self) -> &Device {
        &self.devices[self.selected]
    }

    /// The selected device, mutably, for the callers that need its state and its bank at once.
    ///
    /// `f(&device.state, &mut device.bank)` is two disjoint field borrows of one `&mut Device`, which the compiler allows;
    /// `f(rack.state(), rack.bank_mut())` is two borrows of the same `rack`, which it does not.
    pub fn device_mut(&mut self) -> &mut Device {
        let index = self.selected;
        &mut self.devices[index]
    }

    /// One device by rack index, mutably: an unselected machine's kit or pattern edits drain through here without
    /// moving the panel's selection.
    pub fn device_mut_at(&mut self, index: usize) -> Option<&mut Device> {
        self.devices.get_mut(index)
    }
    pub fn state(&self) -> &SharedState {
        &self.device().state
    }

    pub fn state_arc(&self) -> Arc<SharedState> {
        Arc::clone(&self.device().state)
    }

    pub fn bank(&self) -> &PatternBank {
        &self.device().bank
    }

    pub fn bank_mut(&mut self) -> &mut PatternBank {
        let index = self.selected;
        &mut self.devices[index].bank
    }

    pub fn arrangement(&self) -> &Arrangement {
        &self.arrangement
    }

    pub fn arrangement_mut(&mut self) -> &mut Arrangement {
        &mut self.arrangement
    }

    pub fn song_runtime(&self) -> &Arc<SongRuntime> {
        &self.song_runtime
    }

    pub fn song_runtime_arc(&self) -> Arc<SongRuntime> {
        Arc::clone(&self.song_runtime)
    }

    /// The song's key, read from the rack's shared song runtime; `None` is `OFF`.
    pub fn song_key(&self) -> Option<SongKey> {
        self.song_runtime.song_key()
    }

    /// Set the song's key on the rack's shared song runtime; `None` is `OFF`.
    pub fn set_song_key(&self, key: Option<SongKey>) {
        self.song_runtime.set_song_key(key);
    }

    pub fn record_fill(&self) -> Option<&crate::arrangement::RecordFill> {
        self.record_fill.as_ref()
    }

    pub fn set_record_fill(&mut self, fill: Option<crate::arrangement::RecordFill>) {
        self.record_fill = fill;
    }

    pub fn device_by_number(&self, number: usize) -> Option<&Device> {
        self.devices.iter().find(|device| device.number == number)
    }

    /// A new device, numbered from the high-water mark, placed last and published. It does not take the selection: that is
    /// the panel's request to make, so the rack never moves under a hand that was not asking.
    pub fn add(&mut self, kind: DeviceKind) -> Result<usize, AddError> {
        if self.devices.len() >= MAX_DEVICES {
            return Err(AddError::AtCapacity);
        }
        let number = self.next_number;
        self.next_number += 1;
        // Built on the rack's own tempo cell, so the new device's engine follows the tempo without being told it.
        self.devices.push(Device::on(
            number,
            SharedState::with_tempo_song_for(
                kind,
                Arc::clone(&self.tempo_bpm),
                Arc::clone(&self.song_runtime),
            ),
        ));
        // A device that arrives while the rack is playing joins the transport rather than sitting silent.
        self.sync_transport();
        self.sync_solo();
        self.publish();
        Ok(self.devices.len() - 1)
    }

    /// Another machine of the source's kind, carrying everything the file would keep of it — bank, patch, kit, colour,
    /// routes and shuffle — under a name made distinct by the rule every named thing in this app uses. The rack's one
    /// performance map is not a device's and is not copied.
    ///
    /// The copy is the file's own description of a machine, put through [`Self::device_from_saved`] — the one mapping from a
    /// document to a device — so a field the file gains arrives here without being named a second time. Numbered from the
    /// high-water mark, placed last, published; it does **not** take the selection: the panel asks, as it asks after
    /// [`Self::add`]. A kit's *samples* are not in that mapping, so the copy takes the source's decoded kit table through
    /// [`SharedState::adopt_kit`] — the load path's own seam, which also seeds the copy's mute mask from the kit — and no
    /// sample rate is needed here.
    pub fn duplicate(&mut self, index: usize) -> Result<usize, AddError> {
        if index >= self.devices.len() {
            return Err(AddError::NoSuchDevice);
        }
        if self.devices.len() >= MAX_DEVICES {
            return Err(AddError::AtCapacity);
        }
        let mut saved = crate::persist::saved_device_from(&self.devices[index]);
        saved.name = crate::persist::distinct_name(&saved.name, |candidate| {
            self.devices.iter().any(|device| device.name == candidate)
        });
        saved.number = self.next_number;
        self.next_number += 1;
        for entry in &mut saved.clip_automation {
            for envelope in &mut entry.envelopes {
                envelope.target = envelope
                    .target
                    .with_device(saved.number)
                    .unwrap_or(crate::automation::AutomationTarget::Unknown);
            }
        }
        let copy = Self::device_from_saved(&saved, &self.tempo_bpm, &self.song_runtime);
        // The kit's samples are not in the file's mapping — they need a sample rate, so the file keeps only the name — but the
        // source's decoded table is right here. `adopt_kit` is the load path's seam, and it seeds the copy's mute mask from the
        // kit's own flags; the clone is one machine's table, not a share, so editing either device's kit swaps its own.
        copy.state
            .adopt_kit((*self.devices[index].state.kit()).clone());
        self.devices.push(copy);
        // A copy that arrives while the rack is playing joins the transport rather than sitting silent, like a new device.
        self.sync_transport();
        self.sync_solo();
        self.publish();
        Ok(self.devices.len() - 1)
    }

    /// Give up a device. The last one stays, and the selection never points past the end.
    pub fn remove(&mut self, index: usize) -> Result<(), RemoveError> {
        if index >= self.devices.len() {
            return Err(RemoveError::OutOfRange);
        }
        if self.devices.len() == 1 {
            return Err(RemoveError::LastDevice);
        }
        let removed_number = self.devices[index].number;
        self.devices.remove(index);
        self.arrangement.take_device(removed_number);
        // A sidechain that named the device that just went is no key: the same rule the file uses, so the live session and the next save
        // agree without a restart. One function, `a_live_source`, and the light follows the byte, so the `SC` key goes out with the track.
        let numbers: Vec<usize> = self.devices.iter().map(|device| device.number).collect();
        for device in &mut self.devices {
            let own = Some(device.number);
            for slot in &device.state.slots {
                slot.set_sidechain(crate::state::a_live_source(slot.sidechain(), &numbers, own));
            }
        }
        for slot in &self.global.slots {
            slot.set_sidechain(crate::state::a_live_source(
                slot.sidechain(),
                &numbers,
                None,
            ));
        }
        // A lock is live performance state and names a device number; one that pointed at the machine just removed has
        // nothing left to play or drive, and the rest of its chain stays.
        let keyboard_locks = self.performance.keyboard_locks();
        if keyboard_locks.contains(&removed_number) {
            self.performance.set_keyboard_locks(
                keyboard_locks
                    .iter()
                    .copied()
                    .filter(|number| *number != removed_number)
                    .collect(),
            );
        }
        let automation_locks = self.performance.automation_locks();
        if automation_locks.contains(&removed_number) {
            self.performance.set_automation_locks(
                automation_locks
                    .iter()
                    .copied()
                    .filter(|number| *number != removed_number)
                    .collect(),
            );
        }
        self.sync_solo();
        if self.selected >= self.devices.len() {
            self.selected = self.devices.len() - 1;
        }
        self.performance
            .set_focus_device(self.devices[self.selected].number);
        self.publish();
        Ok(())
    }

    /// Move the device at `from` so it sits at `to`. Numbers, names and everything else travel with it; the panel stays on the
    /// device it was showing; the bus is republished in the new order. Out of range answers false and changes nothing.
    ///
    /// The selection is kept by **number**, because it follows a machine and not a slot: a move that crosses the device on the
    /// panel shifts that device's index, and dragging the third cell to the front must leave that machine on the panel. A move
    /// onto the slot the device already sits in is done, and changes nothing.
    pub fn move_device(&mut self, from: usize, to: usize) -> bool {
        if from >= self.devices.len() || to >= self.devices.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let showing = self.devices[self.selected].number;
        let device = self.devices.remove(from);
        self.devices.insert(to, device);
        self.selected = self
            .devices
            .iter()
            .position(|device| device.number == showing)
            .unwrap_or(self.selected);
        self.publish();
        true
    }

    /// How many patterns this device holds content in: its bank's non-empty slots (with the live current-slot pattern
    /// merged, the way `saved_device_from` captures it) plus this device's owned song clips, all in the kind's own
    /// pattern language.
    pub fn pattern_content_count(&self, index: usize) -> usize {
        let Some(device) = self.devices.get(index) else {
            return 0;
        };
        let kind = device.kind();
        let current = device.bank.current();
        let slots = device
            .bank
            .pattern_count()
            .min(acid_core::bank::TOTAL_PATTERNS);
        let bank_count = (0..slots)
            .filter(|slot| {
                if *slot == current {
                    kind.pattern_has_content(device.state.pattern().as_ref())
                } else {
                    kind.pattern_has_content(device.bank.get(*slot))
                }
            })
            .count();
        let clip_count = self
            .arrangement
            .track(device.number)
            .map(|track| {
                track
                    .clips
                    .iter()
                    .filter(|clip| kind.pattern_has_content(&clip.pattern))
                    .count()
            })
            .unwrap_or(0);
        bank_count + clip_count
    }

    /// Change the kind of the device at `index` in place, keeping its number, name, scheme, inputs, mix, mute, solo
    /// membership, bank selection and the sound state both kinds share.
    ///
    /// The bank and this device's owned song clips follow the pattern-language rule: same language is carried
    /// verbatim, `Steps` to `Notes` converts through `Pattern::notes_from_steps`, source-language-empty patterns
    /// become `Pattern::empty_in(grid)`, and any other non-empty pattern is cleared and counted as lost. Clip and
    /// owned-clip envelopes are dropped for cleared slots. The slot is rebuilt through `SavedDevice` so the bus holds a
    /// fresh `SharedState` of the new kind, which is how the mixer rebuilds its machine. Same kind is a no-op.
    pub fn change_kind(
        &mut self,
        index: usize,
        to: DeviceKind,
    ) -> Result<KindChange, ChangeKindError> {
        let Some(device) = self.devices.get(index) else {
            return Err(ChangeKindError::NoSuchDevice);
        };
        let from = device.kind();
        if from == to {
            return Ok(KindChange::default());
        }
        let number = device.number;
        let was_soloed = device.state.is_soloed();
        let mut saved = crate::persist::saved_device_from(device);
        let mut change = KindChange::default();
        let slots = saved
            .bank
            .pattern_count()
            .min(acid_core::bank::TOTAL_PATTERNS);
        for slot in 0..slots {
            let transferred = transfer_pattern(*saved.bank.get(slot), from, to);
            if transferred.converted {
                change.converted += 1;
            }
            if transferred.lost {
                change.lost += 1;
            }
            saved.bank.replace(slot, transferred.pattern);
            if transferred.lost {
                saved
                    .clip_automation
                    .retain(|entry| usize::from(entry.slot) != slot);
            }
        }
        if let Some(track) = self.arrangement.track_mut(number) {
            for clip in &mut track.clips {
                let transferred = transfer_pattern(clip.pattern, from, to);
                if transferred.converted {
                    change.converted += 1;
                }
                if transferred.lost {
                    change.lost += 1;
                    clip.envelopes.clear();
                }
                clip.pattern = transferred.pattern;
            }
        }
        let saved = crate::persist::change_saved_kind(saved, from, to);
        let mut rebuilt = Self::device_from_saved(&saved, &self.tempo_bpm, &self.song_runtime);
        rebuilt.number = number;
        if was_soloed {
            rebuilt.state.set_solo(true, true);
        }
        self.devices[index] = rebuilt;
        self.sync_transport();
        self.sync_solo();
        self.publish_clip_envelopes();
        self.publish();
        Ok(change)
    }

    /// Give a device a name of its own, and answer the name it landed on.
    ///
    /// It never fails: a blank falls back to the device's default name, and a name another device already holds is suffixed
    /// `(2)` — the rule `persist::distinct_name` gives every named thing, songs and kits included — because two `BASS` cells would make "which one is muted"
    /// unanswerable. Truncation is the strip's business (`ui::text::fit`), not the store's. An index that is not there
    /// answers with the empty string and changes nothing.
    pub fn rename(&mut self, index: usize, typed: &str) -> String {
        if index >= self.devices.len() {
            return String::new();
        }
        let wanted = match typed.trim() {
            "" => Device::default_name(self.devices[index].kind(), self.devices[index].number),
            trimmed => trimmed.to_string(),
        };
        let name = crate::persist::distinct_name(&wanted, |candidate| {
            self.devices
                .iter()
                .enumerate()
                .any(|(other, device)| other != index && device.name == candidate)
        });
        self.devices[index].name.clone_from(&name);
        name
    }

    /// The rack's transport. No device may disagree: their copies are mirrors of this one.
    pub fn transport(&self) -> Transport {
        Transport::from_mirror(self.transport.load(Ordering::Relaxed))
    }

    /// Whether the clock is running. False for a pause.
    pub fn is_playing(&self) -> bool {
        self.transport().is_playing()
    }

    /// Move every device to the same transport state, on the same frame. This is what makes the downbeats coincide.
    ///
    /// Pausing a stopped rack is refused: the engine keeps its step through a stop, so a pause taken from there would resume
    /// mid-bar on the next play, and the plan's key table says a pause from `Stopped` does nothing. The refusal lives here
    /// because here is where the two states are both known, and it **answers**, so the one caller that has to say something
    /// about it — the panel's `PAUSE` key — reads the rule instead of keeping a copy of it. Every other change is always
    /// taken, which is why a caller that does not care can ignore the answer.
    pub fn set_transport(&self, transport: Transport) -> bool {
        if transport == Transport::Paused && self.transport() == Transport::Stopped {
            return false;
        }
        self.transport.store(transport.byte(), Ordering::Relaxed);
        self.sync_transport();
        true
    }

    /// Panic: stop every machine now, drop held/queued notes, and cut all sound on the next audio block (including
    /// effect tails) by stamping the rack's panic generation.
    pub fn panic(&self) {
        self.set_transport(Transport::Stopped);
        for device in &self.devices {
            device.state.panic();
        }
        self.global.request_panic();
    }

    pub fn tempo_bpm(&self) -> f32 {
        self.tempo_bpm.get()
    }

    /// Set the tempo. Every device's state already holds this cell, so there is nothing to fan out: the engines read it at
    /// their next block.
    pub fn set_tempo_bpm(&self, bpm: f32) {
        self.tempo_bpm.set(clamp_bpm(bpm));
    }

    /// The tempo cell, for the MIDI thread's clock follower and for a tempo controller. It is the cell every device's
    /// `SharedState` holds, so whatever writes it is heard by every engine at the next block — no copy, no fan-out, and
    /// nothing a frame can put back.
    pub fn tempo_cell(&self) -> Arc<AtomicF32> {
        Arc::clone(&self.tempo_bpm)
    }

    /// Fan the transport out to every device.
    ///
    /// Only the transport needs it: the tempo is one cell every device already holds, and the transpose is each device's own,
    /// so neither is carried. Called when the rack's transport changes and when a device joins, never per frame.
    pub fn sync_transport(&self) {
        let transport = self.transport();
        for device in &self.devices {
            device.state.set_transport(transport);
        }
    }

    /// The device numbers the rack has soloed, in rack order.
    pub fn soloed(&self) -> Vec<usize> {
        self.devices
            .iter()
            .filter(|device| device.state.is_soloed())
            .map(|device| device.number)
            .collect()
    }

    /// Apply the solo click rule to the device at `index` — the chain rule, unlike mute: a normal click isolates it
    /// (or clears a single solo), and a Shift-click adds it to the solo chain or removes only that device. Monitoring
    /// only, so the document is not marked dirty.
    pub fn click_solo(&mut self, index: usize, shift: bool) {
        let Some(device) = self.devices.get(index) else {
            return;
        };
        let number = device.number;
        let chain = self.soloed();
        let next = chain_after_click(&chain, number, shift);
        let active = !next.is_empty();
        for device in &self.devices {
            device.state.set_solo(active, next.contains(&device.number));
        }
    }

    /// Apply the mute click rule to the device at `index`: a normal click toggles only that device's mute without
    /// changing any other muted device, and a Shift-click isolates it (unmutes every other muted device, or clears it
    /// when it is the only one muted).
    pub fn click_mute(&mut self, index: usize, shift: bool) {
        let Some(device) = self.devices.get(index) else {
            return;
        };
        let number = device.number;
        let chain: Vec<usize> = self
            .devices
            .iter()
            .filter(|device| device.state.is_muted())
            .map(|device| device.number)
            .collect();
        let next = mute_after_click(&chain, number, shift);
        for device in &self.devices {
            device.state.set_mute(next.contains(&device.number));
        }
    }

    /// Apply the keyboard-lock click rule to the device at `index`: a normal click isolates it (or clears a single
    /// lock), a Shift-click adds it to the chain or removes only that device.
    pub fn click_keyboard_lock(&mut self, index: usize, shift: bool) {
        let Some(device) = self.devices.get(index) else {
            return;
        };
        let number = device.number;
        let current = self.performance.keyboard_locks();
        let next = chain_after_click(&current, number, shift);
        self.performance.set_keyboard_locks(next);
    }

    /// Apply the automation-lock click rule to the device at `index`, like [`Self::click_keyboard_lock`].
    pub fn click_automation_lock(&mut self, index: usize, shift: bool) {
        let Some(device) = self.devices.get(index) else {
            return;
        };
        let number = device.number;
        let current = self.performance.automation_locks();
        let next = chain_after_click(&current, number, shift);
        self.performance.set_automation_locks(next);
    }

    /// Fan the rack's solo chain out to every device's mixer gate: `solo_active` is true when any device is soloed,
    /// and each device's `solo_me` membership is kept as it was.
    pub fn sync_solo(&self) {
        let active = self.devices.iter().any(|device| device.state.is_soloed());
        for device in &self.devices {
            let me = active && device.state.is_soloed();
            device.state.set_solo(active, me);
        }
    }
}

/// A template may be passed by its shipped table or by its name, so callers in `main` and in tests do not need two paths.
pub trait TemplateSource {
    fn controller_template(&self) -> Option<&'static crate::midi::templates::ControllerTemplate>;
}

impl TemplateSource for &'static crate::midi::templates::ControllerTemplate {
    fn controller_template(&self) -> Option<&'static crate::midi::templates::ControllerTemplate> {
        Some(*self)
    }
}

impl TemplateSource for &str {
    fn controller_template(&self) -> Option<&'static crate::midi::templates::ControllerTemplate> {
        crate::midi::templates::by_name(self)
    }
}

impl TemplateSource for String {
    fn controller_template(&self) -> Option<&'static crate::midi::templates::ControllerTemplate> {
        crate::midi::templates::by_name(self)
    }
}

impl TemplateSource for &String {
    fn controller_template(&self) -> Option<&'static crate::midi::templates::ControllerTemplate> {
        crate::midi::templates::by_name(self)
    }
}

fn install_saved_performance(state: &PerformanceState, saved: &crate::persist::SavedState) {
    let layers = crate::persist::performance_layers_from_saved(&saved.performance);
    state.install_layers_with_note_focus(layers, saved.performance.note_focus);
}

/// Resolve a template target's focused scope to the device number a slot holds.
fn place_on_device(target: PerformanceTarget, number: usize) -> PerformanceTarget {
    use PerformanceTarget as P;
    let device = DeviceScope::Device(number);
    match target {
        P::Knob { knob, .. } => P::Knob { device, knob },
        P::Volume { .. } => P::Volume { device },
        P::Swing { .. } => P::Swing { device },
        P::Pattern { .. } => P::Pattern { device },
        P::Pan { .. } => P::Pan { device },
        P::Send { slot, .. } => P::Send { device, slot },
        P::GlobalSend { slot, .. } => P::GlobalSend { device, slot },
        P::SendPre { .. } => P::SendPre { device },
        P::Solo { .. } => P::Solo { device },
        P::Mute { .. } => P::Mute { device },
        P::KeyboardLock { .. } => P::KeyboardLock { device },
        P::AutomationLock { .. } => P::AutomationLock { device },
        P::DrumDial { dial, .. } => P::DrumDial { device, dial },
        P::DrumFilter { .. } => P::DrumFilter { device },
        P::DrumHit { .. } => P::DrumHit { device },
        P::DrumVoice { .. } => P::DrumVoice { device },
        P::DrumVoiceMute { .. } => P::DrumVoiceMute { device },
        P::Zone { .. } => P::Zone { device },
        P::Algo { .. } => P::Algo { device },
        P::JuniorKnob { knob, .. } => P::JuniorKnob { device, knob },
        P::JuniorWave { .. } => P::JuniorWave { device },
        P::JuniorChorus { .. } => P::JuniorChorus { device },
        P::AmpEnv { control, .. } => P::AmpEnv { device, control },
        P::Lfo {
            device: _,
            lfo,
            control,
        } => P::Lfo {
            device,
            lfo,
            control,
        },
        P::RePlayer { control, .. } => P::RePlayer { device, control },
        P::Chopper { control, .. } => P::Chopper { device, control },
        P::RandomBox { control, .. } => P::RandomBox { device, control },
        P::EffectKnob { scope, index } => P::EffectKnob { scope, index },
        P::EffectSwitch { scope, index } => P::EffectSwitch { scope, index },
        P::EffectOn { scope } => P::EffectOn { scope },
        P::Tempo => P::Tempo,
        P::TempoDown => P::TempoDown,
        P::TempoUp => P::TempoUp,
        P::MasterVolume => P::MasterVolume,
        P::FocusDevice(slot) => P::FocusDevice(slot),
        P::FocusNext => P::FocusNext,
        P::FocusPrev => P::FocusPrev,
        P::FocusEffect(focus) => P::FocusEffect(focus),
        P::EffectNext => P::EffectNext,
        P::EffectPrev => P::EffectPrev,
        P::PatternNext { .. } => P::PatternNext { device },
        P::PatternPrev { .. } => P::PatternPrev { device },
        P::PatternSlot { slot, .. } => P::PatternSlot { device, slot },
        P::Play => P::Play,
        P::Pause => P::Pause,
        P::Stop => P::Stop,
        P::Panic => P::Panic,
        P::Record => P::Record,
        P::ArmNote { .. } => P::ArmNote { device },
        P::ArmAuto { .. } => P::ArmAuto { device },
        P::BarBack => P::BarBack,
        P::BarForward => P::BarForward,
        P::Stretch { .. } => P::Stretch { device },
        P::Reverse { .. } => P::Reverse { device },
        P::TransposeUp { .. } => P::TransposeUp { device },
        P::TransposeDown { .. } => P::TransposeDown { device },
        P::OctaveUp { .. } => P::OctaveUp { device },
        P::OctaveDown { .. } => P::OctaveDown { device },
        P::StepMode => P::StepMode,
        P::RollFace => P::RollFace,
        P::MixFace => P::MixFace,
        P::NoteFocus => P::NoteFocus,
    }
}

impl Rack {
    /// What a device hears. Publishes, because the MIDI handlers read it from the bus and not from here.
    pub fn set_inputs(&mut self, index: usize, inputs: crate::midi::route::InputFilter) {
        if let Some(device) = self.devices.get_mut(index) {
            device.inputs = inputs;
            self.publish();
        }
    }

    /// What a device hears, if there is one at that index.
    pub fn inputs(&self, index: usize) -> Option<&crate::midi::route::InputFilter> {
        self.devices.get(index).map(|device| &device.inputs)
    }

    /// Which way round a device paints its face, if there is one at that index.
    ///
    /// Nothing to publish: the audio thread and the MIDI handlers cannot see a colour, so the bus has no field for it and no
    /// reader has to be told.
    pub fn set_scheme(&mut self, index: usize, scheme: Scheme) {
        if let Some(device) = self.devices.get_mut(index) {
            device.scheme = scheme;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chord_randomising_kinds_are_exactly_the_roll_faces() {
        for kind in DeviceKind::ALL {
            let expected = match kind {
                DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::RePlayer
                | DeviceKind::Ceazy
                | DeviceKind::Corgy => true,
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::Chopper => false,
            };
            assert_eq!(kind.random_chords(), expected, "{kind:?}");
        }
    }

    #[test]
    fn only_the_drum_grid_and_chopper_lack_a_song_key() {
        for kind in DeviceKind::ALL {
            let expected = match kind {
                DeviceKind::Drums | DeviceKind::Chopper => false,
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::RePlayer
                | DeviceKind::Ceazy
                | DeviceKind::Corgy => true,
            };
            assert_eq!(kind.has_song_key(), expected, "{kind:?}");
        }
    }

    #[test]
    fn chain_after_click_pins_every_transition() {
        assert_eq!(chain_after_click(&[], 2, false), vec![2]);
        assert_eq!(chain_after_click(&[1], 1, false), Vec::<usize>::new());
        assert_eq!(chain_after_click(&[1], 2, false), vec![2]);
        assert_eq!(chain_after_click(&[1, 2], 1, false), vec![1]);
        assert_eq!(chain_after_click(&[1, 2], 3, false), vec![3]);
        assert_eq!(chain_after_click(&[1], 1, true), Vec::<usize>::new());
        assert_eq!(chain_after_click(&[1], 2, true), vec![1, 2]);
        assert_eq!(chain_after_click(&[1, 2], 1, true), vec![2]);
        assert_eq!(chain_after_click(&[1, 2, 3], 2, true), vec![1, 3]);
        assert_eq!(chain_after_click(&[1, 2], 3, true), vec![1, 2, 3]);
    }

    #[test]
    fn mute_after_click_pins_every_transition() {
        // A normal click toggles only the clicked device and leaves every other muted device alone.
        assert_eq!(mute_after_click(&[], 2, false), vec![2]);
        assert_eq!(mute_after_click(&[1], 1, false), Vec::<usize>::new());
        assert_eq!(mute_after_click(&[1], 2, false), vec![1, 2]);
        assert_eq!(mute_after_click(&[1, 2], 1, false), vec![2]);
        assert_eq!(mute_after_click(&[1, 2], 3, false), vec![1, 2, 3]);
        // A Shift-click isolates the clicked device, clearing it when it is the only muted one.
        assert_eq!(mute_after_click(&[], 1, true), vec![1]);
        assert_eq!(mute_after_click(&[1], 1, true), Vec::<usize>::new());
        assert_eq!(mute_after_click(&[1], 2, true), vec![2]);
        assert_eq!(mute_after_click(&[1, 2], 1, true), vec![1]);
        assert_eq!(mute_after_click(&[1, 2], 3, true), vec![3]);
        assert_eq!(mute_after_click(&[1, 2, 3], 2, true), vec![2]);
    }

    #[test]
    fn keyboard_and_automation_lock_chains_follow_the_click_rule() {
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        rack.add(DeviceKind::Acid).unwrap();
        let first = rack.devices()[0].number;
        let second = rack.devices()[1].number;
        let third = rack.devices()[2].number;

        // The keyboard lock: normal clicks isolate, a second click clears, Shift adds and removes.
        rack.click_keyboard_lock(0, false);
        assert_eq!(*rack.performance().keyboard_locks(), vec![first]);
        rack.click_keyboard_lock(1, false);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            vec![second],
            "a normal click on another key isolates it"
        );
        rack.click_keyboard_lock(1, false);
        assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());
        rack.click_keyboard_lock(0, false);
        rack.click_keyboard_lock(1, true);
        assert_eq!(*rack.performance().keyboard_locks(), vec![first, second]);
        rack.click_keyboard_lock(2, true);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            vec![first, second, third]
        );
        rack.click_keyboard_lock(1, true);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            vec![first, third],
            "Shift on a member removes only that member"
        );
        rack.click_keyboard_lock(1, true);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            vec![first, third, second],
            "Shift adds it back to the chain"
        );
        rack.click_keyboard_lock(0, false);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            vec![first],
            "a normal click on another key isolates it out of a chain"
        );
        rack.click_keyboard_lock(0, false);
        assert_eq!(
            *rack.performance().keyboard_locks(),
            Vec::<usize>::new(),
            "a normal click on the sole member clears it"
        );
        rack.click_keyboard_lock(99, false);
        assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());

        // The automation lock follows the same rule.
        rack.click_automation_lock(0, false);
        assert_eq!(*rack.performance().automation_locks(), vec![first]);
        rack.click_automation_lock(1, false);
        assert_eq!(*rack.performance().automation_locks(), vec![second]);
        rack.click_automation_lock(1, false);
        assert_eq!(*rack.performance().automation_locks(), Vec::<usize>::new());
        rack.click_automation_lock(0, false);
        rack.click_automation_lock(1, true);
        assert_eq!(*rack.performance().automation_locks(), vec![first, second]);
        rack.click_automation_lock(2, true);
        assert_eq!(
            *rack.performance().automation_locks(),
            vec![first, second, third]
        );
        rack.performance().set_focus_device(third);
        assert_eq!(
            rack.performance().automation_device(),
            first,
            "a focused mapping follows the first automation lock, not the focus"
        );
        rack.click_automation_lock(1, true);
        assert_eq!(
            *rack.performance().automation_locks(),
            vec![first, third],
            "Shift on a member removes only that member"
        );
        rack.click_automation_lock(0, false);
        assert_eq!(*rack.performance().automation_locks(), vec![first]);
        rack.click_automation_lock(0, false);
        assert_eq!(
            *rack.performance().automation_locks(),
            Vec::<usize>::new(),
            "a normal click on the sole member clears it"
        );
        rack.click_automation_lock(99, false);
        assert_eq!(*rack.performance().automation_locks(), Vec::<usize>::new());
    }

    #[test]
    fn place_on_device_resolves_arm_scopes_and_leaves_transport_targets_alone() {
        assert_eq!(
            place_on_device(
                PerformanceTarget::ArmNote {
                    device: DeviceScope::Focused,
                },
                3,
            ),
            PerformanceTarget::ArmNote {
                device: DeviceScope::Device(3),
            }
        );
        assert_eq!(
            place_on_device(
                PerformanceTarget::ArmAuto {
                    device: DeviceScope::Focused,
                },
                2,
            ),
            PerformanceTarget::ArmAuto {
                device: DeviceScope::Device(2),
            }
        );
        assert_eq!(
            place_on_device(PerformanceTarget::Record, 2),
            PerformanceTarget::Record
        );
        assert_eq!(
            place_on_device(PerformanceTarget::BarBack, 2),
            PerformanceTarget::BarBack
        );
    }

    #[test]
    fn place_on_device_resolves_junior_targets_to_the_given_device_number() {
        assert_eq!(
            place_on_device(
                PerformanceTarget::JuniorKnob {
                    device: DeviceScope::Focused,
                    knob: crate::junior_knobs::JuniorKnob::Cutoff,
                },
                3,
            ),
            PerformanceTarget::JuniorKnob {
                device: DeviceScope::Device(3),
                knob: crate::junior_knobs::JuniorKnob::Cutoff,
            }
        );
        assert_eq!(
            place_on_device(
                PerformanceTarget::JuniorWave {
                    device: DeviceScope::Focused,
                },
                3,
            ),
            PerformanceTarget::JuniorWave {
                device: DeviceScope::Device(3),
            }
        );
        assert_eq!(
            place_on_device(
                PerformanceTarget::JuniorChorus {
                    device: DeviceScope::Focused,
                },
                3,
            ),
            PerformanceTarget::JuniorChorus {
                device: DeviceScope::Device(3),
            }
        );
    }

    #[test]
    fn the_pattern_languages_cover_every_kind_pair() {
        for from in DeviceKind::ALL {
            for to in DeviceKind::ALL {
                let expected = if from.pattern_language() == to.pattern_language() {
                    PatternTransfer::Keep
                } else if from.pattern_language() == PatternLanguage::Steps
                    && to.pattern_language() == PatternLanguage::Notes
                {
                    PatternTransfer::FromSteps
                } else {
                    PatternTransfer::Clear
                };
                assert_eq!(from.pattern_transfer(to), expected, "{from:?} -> {to:?}");
            }
        }
        // Representatives of every rule, so the matrix above cannot be satisfied by one wrong mapping.
        assert_eq!(
            DeviceKind::Acid.pattern_transfer(DeviceKind::Sampler),
            PatternTransfer::Keep
        );
        assert_eq!(
            DeviceKind::Fm.pattern_transfer(DeviceKind::Corgy),
            PatternTransfer::Keep
        );
        assert_eq!(
            DeviceKind::Acid.pattern_transfer(DeviceKind::Fm),
            PatternTransfer::FromSteps
        );
        assert_eq!(
            DeviceKind::Drums.pattern_transfer(DeviceKind::Acid),
            PatternTransfer::Clear
        );
        assert_eq!(
            DeviceKind::Fm.pattern_transfer(DeviceKind::Acid),
            PatternTransfer::Clear
        );
        assert_eq!(
            DeviceKind::Chopper.pattern_transfer(DeviceKind::Drums),
            PatternTransfer::Clear
        );
    }

    #[test]
    fn transferring_a_pattern_keeps_or_converts_or_clears_it() {
        use acid_core::drums::Drum;
        use acid_core::pattern::{Grid, Note};
        use acid_core::pitch::Pitch;

        let mut step = Pattern::empty_in(Grid::Sixteenth);
        step.steps[0] = acid_core::pattern::Step::note(Pitch::A, 1);
        step.steps[4] = acid_core::pattern::Step::note(Pitch::C, 2);

        // Keep: same language, verbatim, no count.
        let kept = transfer_pattern(step, DeviceKind::Acid, DeviceKind::Sampler);
        assert_eq!(kept.pattern, step);
        assert!(!kept.converted);
        assert!(!kept.lost);

        // FromSteps: the notes are `notes_from_steps`, the step half and grid stay verbatim.
        let converted = transfer_pattern(step, DeviceKind::Acid, DeviceKind::Fm);
        assert!(converted.converted);
        assert!(!converted.lost);
        assert_eq!(converted.pattern.grid, step.grid);
        assert_eq!(converted.pattern.notes, step.notes_from_steps().notes);
        assert_eq!(converted.pattern.note_count(), 2);
        assert_eq!(converted.pattern.steps, step.steps);

        // Clear: a non-empty pattern in an incompatible language becomes empty_in(grid) and is lost.
        let mut noted = Pattern::empty_in(Grid::ThirtySecond);
        noted
            .add_note(Note::new(Pitch::D, 0, 100, false, 2, 4))
            .expect("room for one note");
        let cleared = transfer_pattern(noted, DeviceKind::Fm, DeviceKind::Acid);
        assert!(cleared.lost);
        assert!(!cleared.converted);
        assert_eq!(cleared.pattern, Pattern::empty_in(Grid::ThirtySecond));

        // A hit pattern is content in Hits and is cleared into a step language.
        let mut hits = Pattern::empty_in(Grid::Sixteenth);
        hits.steps[0].hit(Drum::Kick, false);
        assert!(DeviceKind::Drums.pattern_has_content(&hits));
        let cleared_hits = transfer_pattern(hits, DeviceKind::Drums, DeviceKind::Acid);
        assert!(cleared_hits.lost);
        assert_eq!(cleared_hits.pattern, Pattern::empty_in(Grid::Sixteenth));
        let kept_hits = transfer_pattern(hits, DeviceKind::Drums, DeviceKind::Drums);
        assert_eq!(kept_hits.pattern, hits);
        assert!(!kept_hits.lost);

        // Source-language-empty patterns empty in their grid even when the other half is stale, and never count.
        let mut stale_notes = Pattern::empty_in(Grid::Sixteenth);
        stale_notes
            .add_note(Note::new(Pitch::C, 0, 100, false, 0, 1))
            .expect("room for one note");
        let dropped = transfer_pattern(stale_notes, DeviceKind::Acid, DeviceKind::Acid);
        assert_eq!(dropped.pattern, Pattern::empty_in(Grid::Sixteenth));
        assert!(!dropped.converted && !dropped.lost);
        let dropped_from_notes = transfer_pattern(step, DeviceKind::Fm, DeviceKind::Corgy);
        assert_eq!(
            dropped_from_notes.pattern,
            Pattern::empty_in(Grid::Sixteenth)
        );
        assert!(!dropped_from_notes.converted && !dropped_from_notes.lost);

        // Held steps beyond the bar are content: they keep, and Clear marks them lost.
        let mut held = Pattern::empty_in(Grid::Sixteenth);
        held.steps[20].on = true;
        assert!(DeviceKind::Acid.pattern_has_content(&held));
        let held_kept = transfer_pattern(held, DeviceKind::Acid, DeviceKind::Sampler);
        assert_eq!(held_kept.pattern, held);
        assert!(!held_kept.lost);
        let held_cleared = transfer_pattern(held, DeviceKind::Acid, DeviceKind::Drums);
        assert!(held_cleared.lost);
        assert_eq!(held_cleared.pattern, Pattern::empty_in(Grid::Sixteenth));

        // Every kind pair carries an empty pattern as empty_in(grid), with its grid kept.
        let empty = Pattern::empty_in(Grid::EighthTriplet);
        for from in DeviceKind::ALL {
            for to in DeviceKind::ALL {
                let transferred = transfer_pattern(empty, from, to);
                assert_eq!(transferred.pattern, Pattern::empty_in(Grid::EighthTriplet));
                assert!(!transferred.converted && !transferred.lost);
            }
        }
    }

    #[test]
    fn kind_change_notice_wordings_are_exact() {
        assert_eq!(
            kind_change_notice("ACID 1", DeviceKind::Sampler, KindChange::default()),
            "changed ACID 1 to SAMPLER"
        );
        assert_eq!(
            kind_change_notice(
                "ACID 1",
                DeviceKind::Drums,
                KindChange {
                    lost: 1,
                    converted: 0
                }
            ),
            "changed ACID 1 to DRUMS; 1 pattern cleared"
        );
        assert_eq!(
            kind_change_notice(
                "ACID 1",
                DeviceKind::Drums,
                KindChange {
                    lost: 2,
                    converted: 0
                }
            ),
            "changed ACID 1 to DRUMS; 2 patterns cleared"
        );
        assert_eq!(
            kind_change_notice(
                "ACID 1",
                DeviceKind::Fm,
                KindChange {
                    lost: 0,
                    converted: 1
                }
            ),
            "changed ACID 1 to FM; 1 pattern converted"
        );
        assert_eq!(
            kind_change_notice(
                "ACID 1",
                DeviceKind::Drums,
                KindChange {
                    lost: 2,
                    converted: 3
                }
            ),
            "changed ACID 1 to DRUMS; 2 patterns cleared; 3 patterns converted"
        );
    }
}
