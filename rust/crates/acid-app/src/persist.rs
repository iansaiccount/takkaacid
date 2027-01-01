//! The save file: bank, knobs and transport as JSON, written atomically.
//!
//! `state.json` is the document the app reads back on launch; each non-empty pattern also gets its own
//! `patterns/<id>.json` so a human can read or hand-edit one pattern without the rest. Every write goes to
//! a `.tmp` file and is renamed into place, so a crash mid-save can never leave a half-written save behind.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::bank::PatternBank;
use acid_core::drums::{Drum, FilterKind, Kit, MAX_GROUP, default_kit};
use acid_core::engine::{DEFAULT_TUNING_KNOB, DEFAULT_VOLUME_KNOB};
use acid_core::fm::{PackedVoice, sysex};
use acid_core::junior::PackedJuniorVoice;
use acid_core::lfo::{Dest, Setting, Shape, clamp_retrigger};
use acid_core::mutator::Destination;
use acid_core::oscillator::Waveform;
use acid_core::sampler::LFOS;
use acid_core::texzy::PackedTexzyVoice;
use acid_core::timing::DEFAULT_BPM;
use acid_core::voice::{
    DEFAULT_ACCENT_KNOB, DEFAULT_CUTOFF_KNOB, DEFAULT_DECAY_KNOB, DEFAULT_ENV_MOD_KNOB,
    DEFAULT_RESONANCE_KNOB,
};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::ceazy_banks::{CEAZY_BANK, CeazyVoice};
use crate::corgy_banks::{CORGY_BANK, CorgyVoice};
use crate::device::{Device, DeviceKind, MAX_DEVICES, Rack, Scheme};
use crate::effects::{EffectKind, Routing};
use crate::fm_banks::{FmVoice, TAKKA_BANK};
use crate::junior_banks::{JUNIOR_BANK, JuniorVoice};
use crate::knobs::Knob;
use crate::midi::performance::{
    Binding, DeviceScope, EffectFocus, EffectScope, MAX_BINDINGS, MAX_LAYERS, MidiInput,
    PerformanceMap, PerformanceTarget,
};
use crate::midi::route::{Channel, Ports, Role};
use crate::normalise::Normalise;
use crate::song_key::SongKey;
use crate::state::{ALGO_COUNT, AtomicF32, EffectSlot, FX_KNOBS, SharedState, a_live_source};
use crate::texzy_banks::{TEXZY_BANK, TexzyVoice};

/// Directory name under the data home.
pub const APP_DIR: &str = "takka-acid";
/// Environment override for the whole data directory — tests and the user can sandbox it.
pub const ENV_DATA_DIR: &str = "TAKKA_ACID_DATA_DIR";
/// The document that holds everything but the pattern bodies.
const STATE_FILE: &str = "state.json";

/// Every knob, as the file stores it. `waveform` is `0` saw / `1` square.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Knobs {
    pub waveform: u8,
    pub tuning: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub env_mod: f32,
    pub decay: f32,
    pub accent: f32,
    pub volume: f32,
}

impl Default for Knobs {
    fn default() -> Self {
        Self {
            waveform: 0,
            tuning: DEFAULT_TUNING_KNOB,
            cutoff: DEFAULT_CUTOFF_KNOB,
            resonance: DEFAULT_RESONANCE_KNOB,
            env_mod: DEFAULT_ENV_MOD_KNOB,
            decay: DEFAULT_DECAY_KNOB,
            accent: DEFAULT_ACCENT_KNOB,
            volume: DEFAULT_VOLUME_KNOB,
        }
    }
}

impl Knobs {
    /// The seven tone knobs, in `Knob::ALL` order — the panel's order. The file's field names are the wire format; this
    /// pair of methods is the only place that says which field belongs to which knob, so a knob cannot be saved into a
    /// neighbour's slot, and a knob added to the catalogue fails to compile here instead of landing in a `_` arm.
    pub fn positions(&self) -> [f32; 7] {
        Knob::ALL.map(|knob| match knob {
            Knob::Waveform => {
                crate::ui::waveform_position(Waveform::from_index(usize::from(self.waveform)))
            }
            Knob::Tuning => self.tuning,
            Knob::Cutoff => self.cutoff,
            Knob::Resonance => self.resonance,
            Knob::EnvMod => self.env_mod,
            Knob::Decay => self.decay,
            Knob::Accent => self.accent,
        })
    }

    /// The file's knobs from seven positions in `Knob::ALL` order. Positions are clamped, and the switch snaps to its
    /// nearest face, so a hand-edited file still loads as a wave.
    ///
    /// `volume` is **not** one of the seven: it keeps [`Knobs::default`], and a caller holding a real volume overwrites it
    /// (see `shared_to_saved`). Volume is not in the knob row, so it is not in the catalogue.
    pub fn from_positions(positions: &[f32; 7]) -> Knobs {
        let mut knobs = Knobs::default();
        for (knob, position) in Knob::ALL.iter().zip(positions) {
            let position = position.clamp(0.0, 1.0);
            match knob {
                Knob::Waveform => {
                    knobs.waveform = crate::ui::waveform_from_position(position).index() as u8;
                }
                Knob::Tuning => knobs.tuning = position,
                Knob::Cutoff => knobs.cutoff = position,
                Knob::Resonance => knobs.resonance = position,
                Knob::EnvMod => knobs.env_mod = position,
                Knob::Decay => knobs.decay = position,
                Knob::Accent => knobs.accent = position,
            }
        }
        knobs
    }
}

/// One machine of a rack, as the file stores it.
///
/// Every field is something the strip, the face or the sound would otherwise forget: a name and a colour live only in
/// memory, and a bank, a patch, a shuffle, a set of ports and a kit are each their own thing to that machine. The learned
/// controllers are the rack's performance map, not a device's.
/// A device's **kind** is a caption rather than an index — `DeviceKind::name()` written down — because a reader of the file
/// should be able to see which machine it is, and because `from_name` derives the mapping from the catalogue instead of
/// spelling the variants a second time.
/// A bank slot's clip envelopes as a document stores them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedClipEnvelopes {
    #[serde(default)]
    pub slot: u8,
    #[serde(default)]
    pub envelopes: Vec<crate::automation::ClipEnvelope>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedDevice {
    /// Stable for the device's life, and never reused; the rack's next number is one above the highest it reads.
    pub number: usize,
    pub name: String,
    pub kind: String,
    pub scheme: String,
    pub inputs: SavedInputs,
    pub bank: PatternBank,
    pub knobs: Knobs,
    /// The panel's `SHUFFLE`, which is each machine's own.
    pub swing: f32,
    /// The kit a drum machine plays, by name. `None` is the default kit, which is what an acid device always holds.
    pub kit: Option<String>,
    /// Where this machine sits in the mix; every field defaults to the position of a machine nobody has moved.
    #[serde(default)]
    pub mix: Mix,
    /// The sampler's own half: the patch it plays, its `ZONE` knob and both LFOs. Every field defaults to a
    /// `SAMPLER INIT` patch, `ZONE` at zero and flat LFOs.
    #[serde(default)]
    pub sampler: SavedSampler,
    /// Whether the player muted this machine; false by default.
    #[serde(default)]
    pub muted: bool,
    /// The FM machine's own half: selected DX7 voice name and `ALGO` override.
    #[serde(default)]
    pub fm: SavedFm,
    /// One-bar clip envelopes per bank slot; empty by default.
    #[serde(default)]
    pub clip_automation: Vec<SavedClipEnvelopes>,
    /// The machine's ADSR amp envelope; only the machines whose faces carry one write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amp_env: Option<SavedAmpEnv>,
    /// The Junior machine's own half: selected bank-qualified voice, defaulting to `JUNIOR INIT`.
    #[serde(default)]
    pub junior: SavedJunior,
    /// The TEXZY machine's own half: selected bank-qualified voice and `ALGO` override, defaulting to `TEXZY INIT`.
    #[serde(default)]
    pub texzy: SavedTexzy,
    /// The RE-PLAYER's own half: the stored sample's name, `START`, `REPITCH`, `RESTART` and both LFOs.
    #[serde(default)]
    pub replayer: SavedRePlayer,
    /// The CHOPPER's own half: the break's name, its bar markers, `SPEED`, `REPEAT RANDOM`, `AMOUNT` and both LFOs.
    #[serde(default)]
    pub chopper: SavedChopper,
    /// `REPEAT RANDOM` for every kind but the chopper: whether the pattern re-rolls and the `BARS` cadence between
    /// regenerations. The chopper keeps its own `repeat_random` and `bars` in `chopper`; this half is written as the
    /// default for a chopper and ignored on load.
    #[serde(default)]
    pub repeat_random: SavedRepeatRandom,
    /// This device's `RANDOM` box settings: density, scale and chord/lead mode.
    #[serde(default)]
    pub random: SavedRandom,
    /// The CEAZY machine's own half: selected bank-qualified voice, defaulting to `CEAZY INIT`.
    #[serde(default)]
    pub ceazy: SavedCeazy,
    /// The CORGY machine's own half: selected bank-qualified voice, defaulting to `CORGY INIT`.
    #[serde(default)]
    pub corgy: SavedCorgy,
}

/// A device's four amp-envelope knob positions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedAmpEnv {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl SavedAmpEnv {
    pub fn from_settings(settings: AmpEnvSettings) -> Self {
        let settings = settings.clamped();
        Self {
            attack: settings.attack,
            decay: settings.decay,
            sustain: settings.sustain,
            release: settings.release,
        }
    }

    pub fn settings(self) -> AmpEnvSettings {
        AmpEnvSettings {
            attack: self.attack,
            decay: self.decay,
            sustain: self.sustain,
            release: self.release,
        }
        .clamped()
    }
}

/// An FM machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedFm {
    /// Selected voice name; `None` is `FM INIT`.
    #[serde(default)]
    pub patch: Option<String>,
    /// The `ALGO` override, `0..31`.
    #[serde(default)]
    pub algo: u8,
    /// The bank key (`takka`, `rom1a`…`rom4b`, or `user:<name>`); defaults to `takka`.
    #[serde(default = "default_fm_bank")]
    pub bank: String,
}

fn default_fm_bank() -> String {
    TAKKA_BANK.to_string()
}

impl Default for SavedFm {
    fn default() -> Self {
        Self {
            patch: None,
            algo: 0,
            bank: default_fm_bank(),
        }
    }
}

/// A JUNIOR machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedJunior {
    /// Selected voice name; `None` is `JUNIOR INIT`, the starter bank's first voice.
    #[serde(default)]
    pub patch: Option<String>,
    /// The bank key (`junior`, `factory:<slug>` for one of the ten factory sections, the legacy
    /// `factory` key accepted from older sessions, or `user:<name>`); defaults to `junior`.
    #[serde(default = "default_junior_bank")]
    pub bank: String,
}

fn default_junior_bank() -> String {
    JUNIOR_BANK.to_string()
}

impl Default for SavedJunior {
    fn default() -> Self {
        Self {
            patch: None,
            bank: default_junior_bank(),
        }
    }
}

/// A CEAZY machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCeazy {
    /// Selected voice name; `None` is `CEAZY INIT`, the starter bank's first voice.
    #[serde(default)]
    pub patch: Option<String>,
    /// The bank key (`ceazy`, a bundled bank key, or `user:<name>`); defaults to `ceazy`.
    #[serde(default = "default_ceazy_bank")]
    pub bank: String,
}

fn default_ceazy_bank() -> String {
    CEAZY_BANK.to_string()
}

impl Default for SavedCeazy {
    fn default() -> Self {
        Self {
            patch: None,
            bank: default_ceazy_bank(),
        }
    }
}

/// A CORGY machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCorgy {
    /// Selected voice name; `None` is `CORGY INIT`, the starter bank's first voice.
    #[serde(default)]
    pub patch: Option<String>,
    /// The bank key (`corgy` or `user:<name>`); defaults to `corgy`.
    #[serde(default = "default_corgy_bank")]
    pub bank: String,
}

fn default_corgy_bank() -> String {
    CORGY_BANK.to_string()
}

impl Default for SavedCorgy {
    fn default() -> Self {
        Self {
            patch: None,
            bank: default_corgy_bank(),
        }
    }
}

/// A TEXZY machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedTexzy {
    /// Selected voice name; `None` is `TEXZY INIT`, the starter bank's first voice.
    #[serde(default)]
    pub patch: Option<String>,
    /// The `ALGO` override, `0..8`.
    #[serde(default)]
    pub algo: u8,
    /// The bank key (`texzy`, `factory-a`…`factory-d`, or `user:<name>`); defaults to `texzy`.
    #[serde(default = "default_texzy_bank")]
    pub bank: String,
}

fn default_texzy_bank() -> String {
    TEXZY_BANK.to_string()
}

impl Default for SavedTexzy {
    fn default() -> Self {
        Self {
            patch: None,
            algo: 0,
            bank: default_texzy_bank(),
        }
    }
}

/// A RE-PLAYER machine's own half of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedRePlayer {
    /// The stored sound's name in `<data>/sounds`, never a path.
    #[serde(default)]
    pub sample: Option<String>,
    /// `START` in seconds, clamped finite and non-negative.
    #[serde(default)]
    pub start: f32,
    /// Pitch tracking, on by default.
    #[serde(default = "default_true")]
    pub repitch: bool,
    /// Restart at `START` on a new note, on by default.
    #[serde(default = "default_true")]
    pub restart: bool,
    /// Both LFOs, in `sampler::LFOS` order, flat by default.
    #[serde(default)]
    pub lfos: [SavedLfo; LFOS],
    /// Whether `STRETCH` decouples pitch from duration; off by default.
    #[serde(default)]
    pub stretch: bool,
    /// Whether `STRETCH` uses the `LIVE` WSOLA engine (`true`) or the `HI-Q` spectral engine (`false`); `LIVE` by default.
    #[serde(default = "default_sample_live")]
    pub stretch_live: bool,
}

impl Default for SavedRePlayer {
    fn default() -> Self {
        Self {
            sample: None,
            start: 0.0,
            repitch: true,
            restart: true,
            lfos: std::array::from_fn(|_| SavedLfo::default()),
            stretch: crate::state::DEFAULT_STRETCH,
            stretch_live: crate::state::DEFAULT_SAMPLE_LIVE,
        }
    }
}

/// `REPEAT RANDOM` for every kind but the chopper: whether the pattern re-rolls at each regeneration bar, and the
/// `BARS` cadence between whole-pattern regenerations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedRepeatRandom {
    /// `REPEAT RANDOM`, off by default.
    #[serde(default)]
    pub on: bool,
    /// The `BARS` cadence; one by default.
    #[serde(default = "default_repeat_random_bars")]
    pub bars: u8,
}

impl Default for SavedRepeatRandom {
    fn default() -> Self {
        Self {
            on: false,
            bars: default_repeat_random_bars(),
        }
    }
}

/// One device's `RANDOM` box settings: how full a roll fills the pattern, the scale it draws from, and whether the five
/// chord-generating kinds write a single-note lead line instead of chords.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedRandom {
    /// How full a roll fills a pattern, `0.0..=1.0`; one half by default.
    #[serde(default = "default_random_density")]
    pub density: f32,
    /// The scale a roll draws from, as a `ui::scale::Scale` index; `0` (`CHROM`) by default.
    #[serde(default)]
    pub scale: u8,
    /// Whether the chord-generating kinds write a single-note lead line (`MONO`, true) rather than chords (`POLY`,
    /// false); false by default.
    #[serde(default)]
    pub mono: bool,
    /// Whether this device's played notes and randomiser follow the song key: the `RANDOM` box's `KEY` toggle, off by
    /// default.
    #[serde(default)]
    pub force_key: bool,
}

impl Default for SavedRandom {
    fn default() -> Self {
        Self {
            density: default_random_density(),
            scale: 0,
            mono: false,
            force_key: false,
        }
    }
}

/// A CHOPPER machine's own half of a document.
///
/// The six tone knobs and `amp_env` are **not** here: they are the device's own `knobs` and `amp_env`, which every
/// machine writes and `apply_device` pours. Duplicating them here would be a second answer to "where is CUTOFF".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedChopper {
    /// The break's name in the break store, never a path. `None` is no break.
    #[serde(default)]
    pub break_name: Option<String>,
    /// The bar's `START` marker in seconds, clamped finite and non-negative.
    #[serde(default)]
    pub bar_start: f32,
    /// The bar's `END` marker in seconds; `0.0` means the whole sample.
    #[serde(default)]
    pub bar_end: f32,
    /// The `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
    #[serde(default = "default_chopper_speed")]
    pub speed: u8,
    /// `REPEAT RANDOM`, off by default.
    #[serde(default)]
    pub repeat_random: bool,
    /// The per-step mutation probability of `REPEAT RANDOM`, `0.0..=1.0`; 0.25 by default.
    #[serde(default = "default_chopper_amount")]
    pub amount: f32,
    /// Both LFOs, in `sampler::LFOS` order, flat by default.
    #[serde(default)]
    pub lfos: [SavedLfo; LFOS],
    /// The `BARS` cadence; one by default.
    #[serde(default = "default_repeat_random_bars")]
    pub bars: u8,
    /// Whether `STRETCH` keeps pitch while `SPEED` changes duration; off by default.
    #[serde(default)]
    pub stretch: bool,
    /// Whether `STRETCH` uses the `LIVE` WSOLA engine (`true`) or the `HI-Q` prepared rendition (`false`);
    /// `HI-Q` (false) by default.
    #[serde(default)]
    pub stretch_live: bool,
}

fn default_chopper_speed() -> u8 {
    crate::state::DEFAULT_CHOPPER_SPEED
}

fn default_chopper_amount() -> f32 {
    crate::state::DEFAULT_CHOPPER_AMOUNT
}

fn default_repeat_random_bars() -> u8 {
    crate::repeat_random_control::DEFAULT_BARS as u8
}

/// The launch stretch quality of the pitched sample players: `LIVE`.
fn default_sample_live() -> bool {
    crate::state::DEFAULT_SAMPLE_LIVE
}

impl Default for SavedChopper {
    fn default() -> Self {
        Self {
            break_name: None,
            bar_start: 0.0,
            bar_end: 0.0,
            speed: crate::state::DEFAULT_CHOPPER_SPEED,
            repeat_random: false,
            amount: crate::state::DEFAULT_CHOPPER_AMOUNT,
            lfos: std::array::from_fn(|_| SavedLfo::default()),
            bars: default_repeat_random_bars(),
            stretch: crate::state::DEFAULT_CHOPPER_STRETCH,
            stretch_live: crate::state::DEFAULT_CHOPPER_LIVE,
        }
    }
}

/// A sampler's own half of a document.
///
/// The six tone knobs are **not** here: they are the device's own `knobs`, which every machine writes and `apply_device`
/// pours. The sampler's tone *is* the 303's tone, so a second copy of six floats in this struct would be a second answer to
/// "where is CUTOFF", free to disagree with the first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSampler {
    /// The patch's **name**, never its samples: a factory patch is code, and a document carries the word a player picks by.
    /// `None` is the first patch, the same meaning `SavedDevice::kit`'s `None` has for the default kit.
    #[serde(default)]
    pub patch: Option<String>,
    /// The `ZONE` knob, clamped to the patch's own zone count on load.
    #[serde(default)]
    pub zone: u8,
    /// Both LFOs, in `sampler::LFOS` order.
    #[serde(default)]
    pub lfos: [SavedLfo; LFOS],
    /// Whether `STRETCH` decouples pitch from duration; off by default.
    #[serde(default)]
    pub stretch: bool,
    /// Whether `STRETCH` uses the `LIVE` WSOLA engine (`true`) or the `HI-Q` spectral engine (`false`); `LIVE` by default.
    #[serde(default = "default_sample_live")]
    pub stretch_live: bool,
}

impl Default for SavedSampler {
    fn default() -> Self {
        Self {
            patch: None,
            zone: 0,
            lfos: std::array::from_fn(|_| SavedLfo::default()),
            stretch: crate::state::DEFAULT_STRETCH,
            stretch_live: crate::state::DEFAULT_SAMPLE_LIVE,
        }
    }
}

/// One LFO's six fields, in the shape the face and the machine both use.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedLfo {
    /// The `RATE` knob, `0.0..=1.0`.
    #[serde(default)]
    pub rate: f32,
    /// `lfo::Shape`'s index, clipped by the catalogue on the way back in.
    #[serde(default)]
    pub shape: u8,
    /// `lfo::Dest`'s index, clipped the same way.
    #[serde(default)]
    pub dest: u8,
    /// The `DEPTH` knob, `0.0..=1.0`.
    #[serde(default)]
    pub depth: f32,
    /// Clock steps between LFO phase resets; `0` is `OFF` (free-running), the rest clamp to `RETRIGGER_MAX`.
    #[serde(default)]
    pub retrigger: u8,
    /// Whether this LFO modulates anything; on by default.
    #[serde(default = "default_true")]
    pub on: bool,
}

impl Default for SavedLfo {
    /// Flat and on, and the same six fields [`Setting::default`] gives a machine nobody has routed: the sine, to `PITCH`,
    /// at no depth, no retrigger and on. Written *from* that default rather than derived beside it, so "no LFOs in the
    /// document" and "the machine's own default" cannot drift into two answers.
    fn default() -> Self {
        Setting::default().into()
    }
}

impl From<Setting> for SavedLfo {
    fn from(setting: Setting) -> Self {
        Self {
            rate: setting.rate,
            shape: setting.shape.index() as u8,
            dest: setting.dest.index() as u8,
            depth: setting.depth,
            retrigger: clamp_retrigger(setting.retrigger),
            on: setting.on,
        }
    }
}

impl From<&SavedLfo> for Setting {
    fn from(saved: &SavedLfo) -> Self {
        Setting {
            rate: saved.rate.clamp(0.0, 1.0),
            shape: Shape::from_index(usize::from(saved.shape)),
            dest: Dest::from_index(usize::from(saved.dest)),
            depth: saved.depth.clamp(0.0, 1.0),
            retrigger: clamp_retrigger(saved.retrigger),
            on: saved.on,
        }
    }
}

/// One effect slot, as the file stores it: what it is, whether it is on, and its controls.
///
/// The kind is an index into `EffectKind`'s catalogue rather than a name, which is why that catalogue's order is a save-file
/// fact: `REVERB` is 0 and `DELAY` is 1 in every document this build writes, and a kind appended after them cannot move either.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSlot {
    pub kind: u8,
    /// Where the slot sits, as its index in `Routing::ALL`; **0 is `SEND`**, the default.
    pub routing: u8,
    /// The **device number** a compressor's detector listens to, or `0` for `SELF`: its own sound, and every slot's default.
    ///
    /// A number rather than a rack position, because positions move when a device is dragged and numbers never do. A number that names
    /// nothing, or that names the slot's own device, is repaired to `0` on load — see `state::a_live_source`.
    pub sidechain: usize,
    /// Where that key is taken from the source track: `false` is **after** its fader (the default) and `true` is before
    /// the fader. Neither tap sees the mute, so a muted source still keys.
    pub key_pre: bool,
    pub on: bool,
    /// The slot's nine knob positions. A document from before `SAVE_VERSION` 59 carries six and loads with the last
    /// three zeroed, so an old song keeps every position it had.
    #[serde(deserialize_with = "deserialize_knobs")]
    pub knobs: [f32; FX_KNOBS],
    pub switches: [bool; 2],
    /// A small state a kind's cycling key selects; `0` for every kind that has no such key.
    pub mode: u8,
    /// The **name** of a `VOCODER` or `ROBOT` slot's modulator sample in the `<data>/vocoder` store, never its samples: the
    /// file is copied beside the store's other samples when it is loaded, and a document carries the word the store knows it
    /// by. Absent reads as `None`, which is a vocoder with a silent modulator.
    pub sample: Option<String>,
}

/// Read a slot's knob array, padding a shorter one with zeros: a version-58 document wrote six and this build reads nine.
fn deserialize_knobs<'de, D>(deserializer: D) -> Result<[f32; FX_KNOBS], D::Error>
where
    D: serde::Deserializer<'de>,
{
    let values = Vec::<f32>::deserialize(deserializer)?;
    let mut knobs = [0.0; FX_KNOBS];
    for (slot, value) in knobs.iter_mut().zip(values) {
        *slot = value;
    }
    Ok(knobs)
}

impl SavedSlot {
    /// A slot of `kind` at its launch positions — the same numbers `EffectSlot::new` gives a running console, because both read
    /// them from the catalogue.
    pub fn new(kind: EffectKind) -> Self {
        Self {
            kind: kind.index() as u8,
            routing: Routing::Send.index() as u8,
            sidechain: 0,
            key_pre: false,
            on: false,
            knobs: kind.launch(),
            switches: [false, false],
            mode: 0,
            sample: None,
        }
    }

    /// This slot's kind, wherever in the catalogue that index lands. A hand-edited file that says 200 is the last kind, which
    /// `sanitize_slot` then writes back, so the document and the sound cannot disagree.
    pub fn effect(&self) -> EffectKind {
        EffectKind::from_index(self.kind)
    }
}

impl Default for SavedSlot {
    /// A fresh slot is a room: the first kind, and the one every song before the picker opened on.
    fn default() -> Self {
        Self::new(EffectKind::Reverb)
    }
}

/// One machine's place in the mix, as the file stores it.
///
/// The fader is **not** here: a strip's level is the machine's own `VOLUME`, written in `knobs`, and a second copy of it would be
/// the two-places-answer-one-question bug this round exists to remove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    /// `-1` hard left … `+1` hard right; centre is unity in both channels.
    pub pan: f32,
    /// This machine's two effect slots, in the band's order.
    pub slots: [SavedSlot; 2],
    /// `0…1` into each of this machine's own slots, taken where the strip's `sends_pre` says. A slot's effect is fully wet, so
    /// the send *is* that effect's mix.
    pub sends: [f32; 2],
    /// `0…1` into the rack's slot 0 and slot 1, taken at the same tap.
    pub global_sends: [f32; 2],
    /// Whether **this strip's sends** are taken before its fader and after its mute (`true`) or after both (`false`). One switch
    /// for every send the strip has: `PRE` is *before the fader*, so a fader move does not take a send with it, and *after the
    /// mute*, because a muted strip is a strip nobody hears and it feeds nothing.
    pub sends_pre: bool,
    /// The strip's EQ: whether it is on, and its three gains as knob positions, `0.5` being 0 dB and the launch position, so a
    /// session that has never touched them is filtered by nothing.
    pub eq_on: bool,
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
}

impl Default for Mix {
    /// The mix a machine that has never been moved has: sends shut, pan centred, its two slots at their launch positions and
    /// switched off. These are the numbers `SharedState::new` gives a device — both read them from `EffectKind`, so a default
    /// changed in one place cannot quietly change the sound of every song — and `the_files_defaults_are_the_launch_position`
    /// pins the two together.
    fn default() -> Self {
        Self {
            pan: 0.0,
            slots: std::array::from_fn(|slot| SavedSlot::new(EffectKind::DEFAULT_SLOTS[slot])),
            sends: [0.0, 0.0],
            global_sends: [0.0, 0.0],
            sends_pre: false,
            eq_on: false,
            eq_low: 0.5,
            eq_mid: 0.5,
            eq_high: 0.5,
        }
    }
}

/// The rack's own mix: the master fader and the rack's two effect slots. Belongs to no device, so it travels on the
/// document rather than on a `SavedDevice`, and a rack document carries it too — a rack is a console's worth of positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalMix {
    /// `0…1`, unity at `1.0`; one gain over both channels, applied before the ceiling.
    pub master: f32,
    /// The rack's two effect slots, in the band's order. Every strip's send for a slot goes into that one instance, so a
    /// second strip in the rack's room is a louder room, not a second one.
    pub slots: [SavedSlot; 2],
    /// The rack's EQ: whether it is on, and its three gains as knob positions. It sits **after every return and before the
    /// master fader**, so it is the master's tone and shapes the rooms and the echoes; the fader and the ceiling stay the last
    /// things done to the mix.
    pub eq_on: bool,
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
}

impl Default for GlobalMix {
    /// Master at unity and both of the rack's slots at their launch positions, switched off: the rack a new session opens on.
    fn default() -> Self {
        Self {
            master: 1.0,
            slots: std::array::from_fn(|slot| SavedSlot::new(EffectKind::DEFAULT_SLOTS[slot])),
            eq_on: false,
            eq_low: 0.5,
            eq_mid: 0.5,
            eq_high: 0.5,
        }
    }
}

/// What a device hears. The route types are written with serde's own names: they are open data — a port name is whatever
/// the system reports — not a catalogue the face spells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedInputs {
    pub ports: Ports,
    pub channel: Channel,
    pub role: Role,
}

impl SavedInputs {
    /// The factory filter: every port, every channel, notes and controllers — what a device has when the file says nothing.
    pub fn everything() -> Self {
        Self {
            ports: Ports::All,
            channel: Channel::All,
            role: Role::PlayAndControl,
        }
    }
}

impl Default for SavedDevice {
    /// A default machine: the factory 303 with its factory bank and default knobs, on every input port.
    fn default() -> Self {
        let kind = DeviceKind::Acid;
        Self {
            number: 1,
            name: Device::default_name(kind, 1),
            kind: kind.name().to_string(),
            scheme: Scheme::default().name().to_string(),
            inputs: SavedInputs::everything(),
            bank: PatternBank::factory(),
            knobs: Knobs::default(),
            swing: 0.0,
            kit: None,
            mix: Mix::default(),
            sampler: SavedSampler::default(),
            muted: false,
            fm: SavedFm::default(),
            clip_automation: Vec::new(),
            amp_env: None,
            junior: SavedJunior::default(),
            texzy: SavedTexzy::default(),
            replayer: SavedRePlayer::default(),
            chopper: SavedChopper::default(),
            repeat_random: SavedRepeatRandom::default(),
            random: SavedRandom::default(),
            ceazy: SavedCeazy::default(),
            corgy: SavedCorgy::default(),
        }
    }
}

/// The save-file format this build writes. Documents with a smaller `version` load with serde defaults for missing
/// fields; documents written by a newer build are refused cleanly. `55` appended `SavedTarget::RandomBox`; `56` renamed
/// the `JUNO`/`TX81Z` kinds and their saved device halves to `JUNIOR`/`TEXZY` (`junior`/`texzy`), with no legacy aliases;
/// `57` appended `SavedDevice::ceazy` (the CEAZY machine's defaulting bank-qualified voice), with no legacy aliases.
/// `58` appended `SavedDevice::corgy` (the CORGY machine's defaulting bank-qualified voice), with no legacy aliases.
/// `59` widened each slot's `knobs` to nine (old six-float arrays load with the last three zeroed) and added the slot's
/// `mode` byte. `60` appended `SavedState::song_key` (the song's key byte, `0` = `OFF`) and `SavedRandom::force_key`.
pub const SAVE_VERSION: u32 = 60;
/// Everything that survives a restart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedState {
    /// The format this file was written in.
    #[serde(default)]
    pub version: u32,
    pub bpm: f32,
    /// One MIDI input name, kept for the frozen save format: the first port the session had open, or `None` when it had
    /// none. It cannot say "none on purpose" apart from "nothing chosen yet", so a session that closed every port opens one
    /// again on the next launch — the save-a-list round is where that gets a field.
    #[serde(default)]
    pub midi_input: Option<String>,
    /// The named song this session is working on, if any; `None` until it is first saved by name.
    #[serde(default)]
    pub song: Option<String>,
    /// Whether hovering a control explains it. On for a file that predates the field: help should not have to be found.
    #[serde(default = "default_true")]
    pub tooltips: bool,
    /// Whether the session writes itself when it changes. Off unless the player turns it on: saving is a decision, and an
    /// autosave that silently overwrites the song you were about to discard is exactly the surprise this avoids.
    #[serde(default)]
    pub autosave: bool,
    /// Whether the console runs on eco's shorter delay lines. Panel-side like `autosave`, so `main` carries it — and read
    /// *before* the rack's first mixer, so a session opened in eco never allocates the bigger lines at all.
    #[serde(default)]
    pub eco: bool,
    /// Every machine in the rack, in rack order. A document with no machines loads as one default 303.
    pub devices: Vec<SavedDevice>,
    /// The rack's own mix: the master fader and the shared reverb slots.
    pub global: GlobalMix,
    /// The rack-level performance map.
    pub performance: SavedPerformance,
    /// The song arrangement: per-device clip lanes and the loop region.
    pub arrangement: crate::arrangement::Arrangement,
    /// The song's key, as `SongKey::ALL`'s picker byte: `0` is `OFF`, `1..=24` the 24 Major/Minor keys.
    #[serde(default)]
    pub song_key: u8,
}

/// One machine or rack input, as the file stores it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedInput {
    Cc { channel: Option<u8>, cc: u8 },
    Note { channel: Option<u8>, note: u8 },
}

/// A device scope as the file stores it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedDeviceScope {
    Focused,
    Device(usize),
}

/// An effect scope as the file stores it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedEffectScope {
    Focused,
    TrackFx { device: SavedDeviceScope, slot: u8 },
    TrackEq { device: SavedDeviceScope },
    GlobalFx { slot: u8 },
    GlobalEq,
}

fn saved_effect_scope(scope: EffectScope) -> SavedEffectScope {
    match scope {
        EffectScope::Focused => SavedEffectScope::Focused,
        EffectScope::TrackFx { device, slot } => SavedEffectScope::TrackFx {
            device: saved_scope(device),
            slot,
        },
        EffectScope::TrackEq { device } => SavedEffectScope::TrackEq {
            device: saved_scope(device),
        },
        EffectScope::GlobalFx { slot } => SavedEffectScope::GlobalFx { slot },
        EffectScope::GlobalEq => SavedEffectScope::GlobalEq,
    }
}

fn live_effect_scope(scope: SavedEffectScope) -> EffectScope {
    match scope {
        SavedEffectScope::Focused => EffectScope::Focused,
        SavedEffectScope::TrackFx { device, slot } => EffectScope::TrackFx {
            device: live_scope(device),
            slot: slot.min(1),
        },
        SavedEffectScope::TrackEq { device } => EffectScope::TrackEq {
            device: live_scope(device),
        },
        SavedEffectScope::GlobalFx { slot } => EffectScope::GlobalFx { slot: slot.min(1) },
        SavedEffectScope::GlobalEq => EffectScope::GlobalEq,
    }
}

/// One performance target, serialized exhaustively in its current shape.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedTarget {
    Knob {
        device: SavedDeviceScope,
        knob: u8,
    },
    Volume {
        device: SavedDeviceScope,
    },
    Swing {
        device: SavedDeviceScope,
    },
    Pattern {
        device: SavedDeviceScope,
    },
    Pan {
        device: SavedDeviceScope,
    },
    Send {
        device: SavedDeviceScope,
        slot: u8,
    },
    GlobalSend {
        device: SavedDeviceScope,
        slot: u8,
    },
    SendPre {
        device: SavedDeviceScope,
    },
    Solo {
        device: SavedDeviceScope,
    },
    Mute {
        device: SavedDeviceScope,
    },
    KeyboardLock {
        device: SavedDeviceScope,
    },
    AutomationLock {
        device: SavedDeviceScope,
    },
    DrumDial {
        device: SavedDeviceScope,
        dial: u8,
    },
    DrumFilter {
        device: SavedDeviceScope,
    },
    DrumHit {
        device: SavedDeviceScope,
    },
    DrumVoice {
        device: SavedDeviceScope,
    },
    DrumVoiceMute {
        device: SavedDeviceScope,
    },
    Zone {
        device: SavedDeviceScope,
    },
    Algo {
        device: SavedDeviceScope,
    },
    JuniorKnob {
        device: SavedDeviceScope,
        knob: u8,
    },
    JuniorWave {
        device: SavedDeviceScope,
    },
    JuniorChorus {
        device: SavedDeviceScope,
    },
    AmpEnv {
        device: SavedDeviceScope,
        control: u8,
    },
    Lfo {
        device: SavedDeviceScope,
        lfo: u8,
        control: u8,
    },
    RePlayer {
        device: SavedDeviceScope,
        control: u8,
    },
    Chopper {
        device: SavedDeviceScope,
        control: u8,
    },
    EffectKnob {
        scope: SavedEffectScope,
        index: u8,
    },
    EffectSwitch {
        scope: SavedEffectScope,
        index: u8,
    },
    EffectOn {
        scope: SavedEffectScope,
    },
    Tempo,
    TempoDown,
    TempoUp,
    MasterVolume,
    FocusDevice(usize),
    FocusNext,
    FocusPrev,
    FocusEffect(u8),
    EffectNext,
    EffectPrev,
    PatternNext {
        device: SavedDeviceScope,
    },
    PatternPrev {
        device: SavedDeviceScope,
    },
    PatternSlot {
        device: SavedDeviceScope,
        slot: usize,
    },
    Play,
    Pause,
    Stop,
    Panic,
    Reverse {
        device: SavedDeviceScope,
    },
    TransposeUp {
        device: SavedDeviceScope,
    },
    TransposeDown {
        device: SavedDeviceScope,
    },
    OctaveUp {
        device: SavedDeviceScope,
    },
    OctaveDown {
        device: SavedDeviceScope,
    },
    StepMode,
    RollFace,
    MixFace,
    NoteFocus,
    Record,
    ArmNote {
        device: SavedDeviceScope,
    },
    ArmAuto {
        device: SavedDeviceScope,
    },
    BarBack,
    BarForward,
    Stretch {
        device: SavedDeviceScope,
    },
    RandomBox {
        device: SavedDeviceScope,
        control: u8,
    },
}

/// One binding in the saved performance map. `source` is the optional controller name shown by the mapping browser; when
/// absent the UI falls back to the layer's template or port match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBinding {
    pub input: SavedInput,
    pub target: SavedTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// One controller layer in `SavedPerformance::extra_layers`. A multi-layer save writes every layer here (including the
/// first); the primary fields mirror the first layer, and `performance_layers_from_saved` reads only `extra_layers` when
/// it is non-empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPerformanceLayer {
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub port_match: Option<String>,
    #[serde(default)]
    pub note_focus: bool,
    #[serde(default)]
    pub bindings: Vec<SavedBinding>,
}

/// The rack's performance map as the file stores it. The primary fields are the first layer (or the only layer of a
/// single-controller map); `extra_layers` holds every layer of a multi-controller map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPerformance {
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub port_match: Option<String>,
    #[serde(default)]
    pub note_focus: bool,
    #[serde(default)]
    pub bindings: Vec<SavedBinding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_layers: Vec<SavedPerformanceLayer>,
}

impl Default for SavedPerformance {
    /// A new session opens with the factory focused CC pairing.
    fn default() -> Self {
        saved_performance_from_map(&PerformanceMap::default())
    }
}

fn saved_scope(scope: DeviceScope) -> SavedDeviceScope {
    match scope {
        DeviceScope::Focused => SavedDeviceScope::Focused,
        DeviceScope::Device(number) => SavedDeviceScope::Device(number),
    }
}

fn live_scope(scope: SavedDeviceScope) -> DeviceScope {
    match scope {
        SavedDeviceScope::Focused => DeviceScope::Focused,
        SavedDeviceScope::Device(number) => DeviceScope::Device(number),
    }
}

fn saved_input(input: MidiInput) -> SavedInput {
    match input {
        MidiInput::Cc { channel, cc } => SavedInput::Cc { channel, cc },
        MidiInput::Note { channel, note } => SavedInput::Note { channel, note },
    }
}

fn live_input(input: SavedInput) -> MidiInput {
    match input {
        SavedInput::Cc { channel, cc } => MidiInput::Cc {
            channel: channel.filter(|channel| *channel <= 15),
            cc: cc.min(127),
        },
        SavedInput::Note { channel, note } => MidiInput::Note {
            channel: channel.filter(|channel| *channel <= 15),
            note: note.min(127),
        },
    }
}

fn saved_target(target: PerformanceTarget) -> SavedTarget {
    use PerformanceTarget as P;
    use SavedTarget as S;
    match target {
        P::Knob { device, knob } => S::Knob {
            device: saved_scope(device),
            knob: knob.index() as u8,
        },
        P::Volume { device } => S::Volume {
            device: saved_scope(device),
        },
        P::Swing { device } => S::Swing {
            device: saved_scope(device),
        },
        P::Pattern { device } => S::Pattern {
            device: saved_scope(device),
        },
        P::Pan { device } => S::Pan {
            device: saved_scope(device),
        },
        P::Send { device, slot } => S::Send {
            device: saved_scope(device),
            slot,
        },
        P::GlobalSend { device, slot } => S::GlobalSend {
            device: saved_scope(device),
            slot,
        },
        P::SendPre { device } => S::SendPre {
            device: saved_scope(device),
        },
        P::Solo { device } => S::Solo {
            device: saved_scope(device),
        },
        P::Mute { device } => S::Mute {
            device: saved_scope(device),
        },
        P::KeyboardLock { device } => S::KeyboardLock {
            device: saved_scope(device),
        },
        P::AutomationLock { device } => S::AutomationLock {
            device: saved_scope(device),
        },
        P::DrumDial { device, dial } => S::DrumDial {
            device: saved_scope(device),
            dial: dial.index() as u8,
        },
        P::DrumFilter { device } => S::DrumFilter {
            device: saved_scope(device),
        },
        P::DrumHit { device } => S::DrumHit {
            device: saved_scope(device),
        },
        P::DrumVoice { device } => S::DrumVoice {
            device: saved_scope(device),
        },
        P::DrumVoiceMute { device } => S::DrumVoiceMute {
            device: saved_scope(device),
        },
        P::Zone { device } => S::Zone {
            device: saved_scope(device),
        },
        P::Algo { device } => S::Algo {
            device: saved_scope(device),
        },
        P::JuniorKnob { device, knob } => S::JuniorKnob {
            device: saved_scope(device),
            knob: knob.index() as u8,
        },
        P::JuniorWave { device } => S::JuniorWave {
            device: saved_scope(device),
        },
        P::JuniorChorus { device } => S::JuniorChorus {
            device: saved_scope(device),
        },
        P::AmpEnv { device, control } => S::AmpEnv {
            device: saved_scope(device),
            control: control.index() as u8,
        },
        P::Lfo {
            device,
            lfo,
            control,
        } => S::Lfo {
            device: saved_scope(device),
            lfo,
            control: control.index() as u8,
        },
        P::RePlayer { device, control } => S::RePlayer {
            device: saved_scope(device),
            control: control.index() as u8,
        },
        P::Chopper { device, control } => S::Chopper {
            device: saved_scope(device),
            control: control.index() as u8,
        },
        P::EffectKnob { scope, index } => S::EffectKnob {
            scope: saved_effect_scope(scope),
            index,
        },
        P::EffectSwitch { scope, index } => S::EffectSwitch {
            scope: saved_effect_scope(scope),
            index,
        },
        P::EffectOn { scope } => S::EffectOn {
            scope: saved_effect_scope(scope),
        },
        P::Tempo => S::Tempo,
        P::TempoDown => S::TempoDown,
        P::TempoUp => S::TempoUp,
        P::MasterVolume => S::MasterVolume,
        P::FocusDevice(slot) => S::FocusDevice(slot),
        P::FocusNext => S::FocusNext,
        P::FocusPrev => S::FocusPrev,
        P::FocusEffect(focus) => S::FocusEffect(focus.index() as u8),
        P::EffectNext => S::EffectNext,
        P::EffectPrev => S::EffectPrev,
        P::PatternNext { device } => S::PatternNext {
            device: saved_scope(device),
        },
        P::PatternPrev { device } => S::PatternPrev {
            device: saved_scope(device),
        },
        P::PatternSlot { device, slot } => S::PatternSlot {
            device: saved_scope(device),
            slot,
        },
        P::Play => S::Play,
        P::Pause => S::Pause,
        P::Stop => S::Stop,
        P::Panic => S::Panic,
        P::Reverse { device } => S::Reverse {
            device: saved_scope(device),
        },
        P::TransposeUp { device } => S::TransposeUp {
            device: saved_scope(device),
        },
        P::TransposeDown { device } => S::TransposeDown {
            device: saved_scope(device),
        },
        P::OctaveUp { device } => S::OctaveUp {
            device: saved_scope(device),
        },
        P::OctaveDown { device } => S::OctaveDown {
            device: saved_scope(device),
        },
        P::StepMode => S::StepMode,
        P::RollFace => S::RollFace,
        P::MixFace => S::MixFace,
        P::Record => S::Record,
        P::ArmNote { device } => S::ArmNote {
            device: saved_scope(device),
        },
        P::ArmAuto { device } => S::ArmAuto {
            device: saved_scope(device),
        },
        P::BarBack => S::BarBack,
        P::BarForward => S::BarForward,
        P::NoteFocus => S::NoteFocus,
        P::Stretch { device } => S::Stretch {
            device: saved_scope(device),
        },
        P::RandomBox { device, control } => S::RandomBox {
            device: saved_scope(device),
            control: control.index() as u8,
        },
    }
}

fn live_target(target: SavedTarget) -> Option<PerformanceTarget> {
    use PerformanceTarget as P;
    use SavedTarget as S;
    Some(match target {
        S::Knob { device, knob } => P::Knob {
            device: live_scope(device),
            knob: *Knob::ALL.get(usize::from(knob))?,
        },
        S::Volume { device } => P::Volume {
            device: live_scope(device),
        },
        S::Swing { device } => P::Swing {
            device: live_scope(device),
        },
        S::Pattern { device } => P::Pattern {
            device: live_scope(device),
        },
        S::Pan { device } => P::Pan {
            device: live_scope(device),
        },
        S::Send { device, slot } => P::Send {
            device: live_scope(device),
            slot: slot.min(1),
        },
        S::GlobalSend { device, slot } => P::GlobalSend {
            device: live_scope(device),
            slot: slot.min(1),
        },
        S::SendPre { device } => P::SendPre {
            device: live_scope(device),
        },
        S::Solo { device } => P::Solo {
            device: live_scope(device),
        },
        S::Mute { device } => P::Mute {
            device: live_scope(device),
        },
        S::KeyboardLock { device } => P::KeyboardLock {
            device: live_scope(device),
        },
        S::AutomationLock { device } => P::AutomationLock {
            device: live_scope(device),
        },
        S::DrumDial { device, dial } => P::DrumDial {
            device: live_scope(device),
            dial: crate::drum_dial::Dial::from_index(usize::from(dial)),
        },
        S::DrumFilter { device } => P::DrumFilter {
            device: live_scope(device),
        },
        S::DrumHit { device } => P::DrumHit {
            device: live_scope(device),
        },
        S::DrumVoice { device } => P::DrumVoice {
            device: live_scope(device),
        },
        S::DrumVoiceMute { device } => P::DrumVoiceMute {
            device: live_scope(device),
        },
        S::Zone { device } => P::Zone {
            device: live_scope(device),
        },
        S::Algo { device } => P::Algo {
            device: live_scope(device),
        },
        S::JuniorKnob { device, knob } => P::JuniorKnob {
            device: live_scope(device),
            knob: crate::junior_knobs::JuniorKnob::from_index(usize::from(knob)),
        },
        S::JuniorWave { device } => P::JuniorWave {
            device: live_scope(device),
        },
        S::JuniorChorus { device } => P::JuniorChorus {
            device: live_scope(device),
        },
        S::AmpEnv { device, control } => P::AmpEnv {
            device: live_scope(device),
            control: crate::amp_env::AmpEnvControl::from_index(usize::from(control)),
        },
        S::Lfo {
            device,
            lfo,
            control,
        } => P::Lfo {
            device: live_scope(device),
            lfo: lfo.min((LFOS - 1) as u8),
            control: crate::lfo_control::LfoControl::from_index(usize::from(control)),
        },
        S::RePlayer { device, control } => P::RePlayer {
            device: live_scope(device),
            control: crate::replayer_control::RePlayerControl::from_index(usize::from(control)),
        },
        S::Chopper { device, control } => P::Chopper {
            device: live_scope(device),
            control: crate::chopper_control::ChopperControl::from_index(usize::from(control)),
        },
        S::EffectKnob { scope, index } => P::EffectKnob {
            scope: live_effect_scope(scope),
            index: index.min((crate::state::FX_KNOBS - 1) as u8),
        },
        S::EffectSwitch { scope, index } => P::EffectSwitch {
            scope: live_effect_scope(scope),
            index: index.min(1),
        },
        S::EffectOn { scope } => P::EffectOn {
            scope: live_effect_scope(scope),
        },
        S::Tempo => P::Tempo,
        S::TempoDown => P::TempoDown,
        S::TempoUp => P::TempoUp,
        S::MasterVolume => P::MasterVolume,
        S::FocusDevice(slot) => P::FocusDevice(slot.min(crate::device::MAX_DEVICES - 1)),
        S::FocusNext => P::FocusNext,
        S::FocusPrev => P::FocusPrev,
        S::FocusEffect(index) => P::FocusEffect(EffectFocus::from_index(usize::from(index))),
        S::EffectNext => P::EffectNext,
        S::EffectPrev => P::EffectPrev,
        S::PatternNext { device } => P::PatternNext {
            device: live_scope(device),
        },
        S::PatternPrev { device } => P::PatternPrev {
            device: live_scope(device),
        },
        S::PatternSlot { device, slot } => P::PatternSlot {
            device: live_scope(device),
            slot: slot % acid_core::bank::PATTERNS_PER_BANK,
        },
        S::Play => P::Play,
        S::Pause => P::Pause,
        S::Stop => P::Stop,
        S::Panic => P::Panic,
        S::Reverse { device } => P::Reverse {
            device: live_scope(device),
        },
        S::TransposeUp { device } => P::TransposeUp {
            device: live_scope(device),
        },
        S::TransposeDown { device } => P::TransposeDown {
            device: live_scope(device),
        },
        S::OctaveUp { device } => P::OctaveUp {
            device: live_scope(device),
        },
        S::OctaveDown { device } => P::OctaveDown {
            device: live_scope(device),
        },
        S::StepMode => P::StepMode,
        S::RollFace => P::RollFace,
        S::MixFace => P::MixFace,
        S::Record => P::Record,
        S::ArmNote { device } => P::ArmNote {
            device: live_scope(device),
        },
        S::ArmAuto { device } => P::ArmAuto {
            device: live_scope(device),
        },
        S::BarBack => P::BarBack,
        S::BarForward => P::BarForward,
        S::NoteFocus => P::NoteFocus,
        S::Stretch { device } => P::Stretch {
            device: live_scope(device),
        },
        S::RandomBox { device, control } => P::RandomBox {
            device: live_scope(device),
            control: crate::random_control::RandomBoxControl::from_index(usize::from(control)),
        },
    })
}

/// Trim and bound a controller source string; an empty source means none.
fn sanitize_source(source: Option<&str>) -> Option<String> {
    source
        .map(str::trim)
        .filter(|source| !source.is_empty())
        .map(|source| source.chars().take(64).collect())
}

fn saved_binding(binding: &Binding) -> SavedBinding {
    SavedBinding {
        input: saved_input(binding.input),
        target: saved_target(binding.target),
        source: sanitize_source(binding.source.as_deref()),
    }
}

fn saved_layer_from_map(map: &PerformanceMap) -> SavedPerformanceLayer {
    SavedPerformanceLayer {
        template: map.template.clone(),
        port_match: map.port_match.clone(),
        note_focus: map.note_focus,
        bindings: map
            .bindings
            .iter()
            .take(MAX_BINDINGS)
            .map(saved_binding)
            .collect(),
    }
}

fn live_bindings(bindings: &[SavedBinding]) -> Vec<Binding> {
    let mut out = Vec::new();
    for binding in bindings.iter().take(MAX_BINDINGS) {
        let Some(target) = live_target(binding.target) else {
            continue;
        };
        let input = live_input(binding.input);
        if out
            .iter()
            .any(|held: &Binding| held.input == input && held.target == target)
        {
            continue;
        }
        out.push(Binding {
            input,
            target,
            source: sanitize_source(binding.source.as_deref()),
        });
    }
    out
}

/// A live performance map as the file stores it (one layer).
pub fn saved_performance_from_map(map: &PerformanceMap) -> SavedPerformance {
    SavedPerformance {
        template: map.template.clone(),
        port_match: map.port_match.clone(),
        note_focus: map.note_focus,
        bindings: map
            .bindings
            .iter()
            .take(MAX_BINDINGS)
            .map(saved_binding)
            .collect(),
        extra_layers: Vec::new(),
    }
}

/// Every active controller layer as the file stores it. A single layer keeps the callers that only write one map small.
pub fn saved_performance_from_layers(
    layers: &crate::midi::performance::PerformanceSet,
    note_focus: bool,
) -> SavedPerformance {
    let mut maps = layers.layers.iter().map(|layer| (**layer).clone());
    let Some(first) = maps.next() else {
        return SavedPerformance {
            note_focus,
            ..saved_performance_from_map(&PerformanceMap::default())
        };
    };
    let rest: Vec<PerformanceMap> = maps.collect();
    if rest.is_empty() {
        return SavedPerformance {
            template: first.template,
            port_match: first.port_match,
            note_focus,
            bindings: first.bindings.iter().map(saved_binding).collect(),
            extra_layers: Vec::new(),
        };
    }
    let mut all = vec![first];
    all.extend(rest);
    let primary = saved_layer_from_map(&all[0]);
    SavedPerformance {
        template: primary.template,
        port_match: primary.port_match,
        note_focus,
        bindings: primary.bindings,
        extra_layers: all.iter().map(saved_layer_from_map).collect(),
    }
}

/// Every live controller layer a saved performance block describes.
pub fn performance_layers_from_saved(saved: &SavedPerformance) -> Vec<PerformanceMap> {
    if !saved.extra_layers.is_empty() {
        return saved
            .extra_layers
            .iter()
            .map(|layer| PerformanceMap {
                template: layer.template.clone(),
                port_match: layer.port_match.clone(),
                note_focus: layer.note_focus,
                bindings: live_bindings(&layer.bindings),
            })
            .collect();
    }
    vec![PerformanceMap {
        template: saved.template.clone(),
        port_match: saved.port_match.clone(),
        note_focus: saved.note_focus,
        bindings: live_bindings(&saved.bindings),
    }]
}

/// The live map a saved performance block describes. Invalid targets and duplicate exact bindings are dropped; several
/// layers are returned as one flattened map.
pub fn performance_from_saved(saved: &SavedPerformance) -> PerformanceMap {
    let mut layers = performance_layers_from_saved(saved);
    if layers.len() == 1 {
        return layers.remove(0);
    }
    let mut bindings = Vec::new();
    for layer in layers {
        for binding in layer.bindings {
            if bindings.len() >= MAX_BINDINGS {
                break;
            }
            bindings.push(binding);
        }
    }
    PerformanceMap {
        template: None,
        port_match: None,
        note_focus: saved.note_focus,
        bindings,
    }
}

/// Hover help defaults on: a player should not have to find the switch to be told what things do.
fn default_true() -> bool {
    true
}

/// A device whose saved `RANDOM` block has no density fills patterns half full, which is where the randomiser started.
fn default_random_density() -> f32 {
    crate::ui::randomise::DEFAULT_DENSITY
}

impl Default for SavedState {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            bpm: DEFAULT_BPM,
            midi_input: None,
            song: None,
            tooltips: true,
            autosave: false,
            eco: false,
            devices: vec![SavedDevice::default()],
            global: GlobalMix::default(),
            performance: SavedPerformance::default(),
            arrangement: crate::arrangement::Arrangement::default(),
            song_key: 0,
        }
    }
}

/// Where the save file lives: the env override, else `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(ENV_DATA_DIR) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join(APP_DIR);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local").join("share").join(APP_DIR)
}

/// Write `state.json` atomically through a `.tmp` file and a rename. The recovery snapshot has its own path so an
/// unsaved session never touches this file.
///
/// After the state file is committed, the vocoder sample store is swept of canonical `<name>.wav` files that no slot
/// in `state` names. The sweep lives here rather than in `store_vocoder_sample` because `save` is the one place that
/// has both the committed document and the data directory; a failed state write returns before anything is removed.
pub fn save(dir: &Path, state: &SavedState) -> Result<()> {
    let json = serde_json::to_vec_pretty(state)?;
    write_atomic(&dir.join(STATE_FILE), &json)?;
    sweep_vocoder_store(dir, &referenced_vocoder_samples(state))
}

/// The vocoder sample names a committed document still references: every device slot and the rack's global slots.
/// Read from `state` rather than the live rack so the keep set is exactly the document that was just written.
fn referenced_vocoder_samples(state: &SavedState) -> BTreeSet<String> {
    state
        .devices
        .iter()
        .flat_map(|device| device.mix.slots.iter())
        .chain(state.global.slots.iter())
        .filter_map(|slot| slot.sample.clone())
        .collect()
}

/// Remove orphaned samples from `<data>/vocoder` after a session save.
///
/// Only canonical `<name>.wav` regular files directly under the store are candidates — the names this module writes,
/// Only canonical `<name>.wav` regular files directly under the store are candidates — the names this module writes,
/// as in a kit folder's sweep — so non-WAVs, directories, symlinks and files outside the store are untouched. A
/// missing store is a no-op; a symlinked store is skipped rather than followed; any other read failure is returned
/// with context and removes nothing.
fn sweep_vocoder_store(dir: &Path, keep: &BTreeSet<String>) -> Result<()> {
    let store = vocoder_samples_dir(dir);
    if std::fs::symlink_metadata(&store).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Ok(());
    }
    let entries = match std::fs::read_dir(&store) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(anyhow::Error::new(error).context(format!("reading {}", store.display())));
        }
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("reading {}", store.display()))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("reading {}", entry.path().display()))?;
        if !file_type.is_file() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            continue;
        };
        let Some(stem) = file_name.strip_suffix(".wav") else {
            continue;
        };
        if document_name(stem).as_deref() != Some(stem) || keep.contains(stem) {
            continue;
        }
        let path = entry.path();
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(
                    anyhow::Error::new(error).context(format!("removing {}", path.display()))
                );
            }
        }
    }
    Ok(())
}

/// The crash-recovery snapshot: an unsaved session kept apart from `state.json` and the song files.
pub const RECOVERY_FILE: &str = "recovery.json";

/// Write the recovery snapshot atomically, without touching `state.json` or a song file.
pub fn save_recovery(dir: &Path, state: &SavedState) -> Result<()> {
    let json = serde_json::to_vec_pretty(state)?;
    write_atomic(&dir.join(RECOVERY_FILE), &json)
}

/// The recovery snapshot, if one exists: `None` when there is none, `Some(Err)` when it is unreadable.
pub fn load_recovery(dir: &Path) -> Option<std::result::Result<SavedState, LoadError>> {
    let path = dir.join(RECOVERY_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            return Some(Err(LoadError::Other(
                anyhow::Error::new(error).context(format!("reading {}", path.display())),
            )));
        }
    };
    Some(load_document(&bytes, &path).map(|mut state| {
        sanitize(&mut state);
        state
    }))
}

/// Remove the recovery snapshot; a missing file is already the clean state.
pub fn clear_recovery(dir: &Path) -> Result<()> {
    let path = dir.join(RECOVERY_FILE);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => {
            Err(anyhow::Error::new(error).context(format!("removing {}", path.display())))
        }
    }
}

/// Why a document could not be read.
#[derive(Debug)]
pub enum LoadError {
    /// Written by a newer build: its `version` is greater than this one's. The file has not been touched.
    Newer { version: u32, path: PathBuf },
    /// Anything else: no permission, a truncated file, JSON this build cannot parse.
    Other(anyhow::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Newer { version, path } => write!(
                f,
                "{} was written by a newer build (version {version}; this build reads {SAVE_VERSION})",
                path.display()
            ),
            Self::Other(error) => write!(f, "{error:#}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<anyhow::Error> for LoadError {
    fn from(error: anyhow::Error) -> Self {
        Self::Other(error)
    }
}

/// The version rule, alone: read a document's own `version` and refuse one a newer build wrote. **The one place the number
/// is compared** — the save file, a song, an import and a rack all come through here, so the rule cannot drift between the
/// four readers.
///
/// The version is read on its own, before anything else is parsed: a file too broken to parse must be `Other`, never
/// reported as somebody's newer document. `#[serde(default)]` keeps every version-0 file (no field) readable.
pub fn checked_version(bytes: &[u8], path: &Path) -> std::result::Result<u32, LoadError> {
    #[derive(serde::Deserialize)]
    struct Version {
        #[serde(default)]
        version: u32,
    }
    let probe: Version =
        serde_json::from_slice(bytes).with_context(|| format!("parsing {}", path.display()))?;
    if probe.version > SAVE_VERSION {
        return Err(LoadError::Newer {
            version: probe.version,
            path: path.to_path_buf(),
        });
    }
    Ok(probe.version)
}

/// Read a document from bytes, refusing one a newer build wrote.
pub fn load_document(bytes: &[u8], path: &Path) -> std::result::Result<SavedState, LoadError> {
    checked_version(bytes, path)?;
    serde_json::from_slice(bytes)
        .with_context(|| format!("parsing {}", path.display()))
        .map_err(LoadError::Other)
}

/// Read the save file. `Ok(None)` means there is nothing saved yet; a broken file is an error that names it.
pub fn load(dir: &Path) -> std::result::Result<Option<SavedState>, LoadError> {
    let path = dir.join(STATE_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(LoadError::Other(
                anyhow::Error::new(error).context(format!("reading {}", path.display())),
            ));
        }
    };
    load_document(&bytes, &path).map(Some)
}

/// Write `bytes` to `path` through a `.tmp` and a rename, which is the one place the app writes a file it could be
/// interrupted during. Both the save file and a kit's folder go through it, so there is one rule for "never half a file".
fn write_through(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Write `bytes` to `path` without ever leaving a partial file there.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    write_through(path, bytes).with_context(|| format!("writing {}", path.display()))
}

/// Build the shared state the app runs on from a saved document: device 1's machine.
pub fn saved_to_shared(state: &SavedState) -> Arc<SharedState> {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    apply_saved(state, &shared, &mut bank);
    shared
}

/// One device's machine, built from its saved half.
pub fn saved_device_to_shared(saved: &SavedDevice, tempo: Arc<AtomicF32>) -> Arc<SharedState> {
    saved_device_to_shared_with_song(saved, tempo, crate::song::SongRuntime::new())
}

/// As `saved_device_to_shared`, on the rack's shared song runtime.
pub fn saved_device_to_shared_with_song(
    saved: &SavedDevice,
    tempo: Arc<AtomicF32>,
    song: Arc<crate::song::SongRuntime>,
) -> Arc<SharedState> {
    let kind = DeviceKind::from_name(&saved.kind).unwrap_or(DeviceKind::Acid);
    // The tempo cell is the rack's, so a machine loaded from a file follows the same clock every other one does.
    let shared = SharedState::with_tempo_song_for(kind, tempo, song);
    apply_device(saved, &shared);
    publish_pattern(&saved.bank, &shared);
    shared
}

/// Pour a saved document into a running app: the shared state the audio thread reads, and the bank the panel
/// navigates. Loading a song uses this, so a load and a restart cannot disagree about what a field means.
///
/// Device 1's half only — a document with a list is poured one device at a time by `Rack::replace_from_saved`, which owns the
/// rack. A document with an empty list is poured as the default device.
pub fn apply_saved(state: &SavedState, shared: &SharedState, bank: &mut PatternBank) {
    shared.tempo_bpm.set(state.bpm);
    shared.set_song_key(SongKey::from_byte(state.song_key));
    let device = state.devices.first().cloned().unwrap_or_default();
    *bank = device.bank.clone();
    apply_device(&device, shared);
    publish_pattern(bank, shared);
}

/// One device's own half of a pour: its patch and its shuffle.
fn apply_device(saved: &SavedDevice, shared: &SharedState) {
    // The tone knobs load through the catalogue, so the file's field order cannot disagree with the panel's.
    for (knob, position) in Knob::ALL.iter().zip(saved.knobs.positions()) {
        knob.publish(shared, position);
    }
    shared.volume.set(saved.knobs.volume);
    shared.swing.set(saved.swing.clamp(0.0, 1.0));
    // The sampler's half: the patch it is meant to play (a name, resolved where the rate is known), its `ZONE` and both LFOs.
    // A machine of another kind reads none of them, and the defaults are what it gets.
    apply_sampler(&saved.sampler, shared);
    apply_fm(&saved.fm, shared);
    apply_junior(&saved.junior, shared);
    apply_texzy(&saved.texzy, shared);
    apply_ceazy(&saved.ceazy, shared);
    apply_corgy(&saved.corgy, shared);
    apply_replayer(&saved.replayer, shared);
    apply_chopper(&saved.chopper, shared);
    apply_repeat_random(&saved.repeat_random, shared);
    apply_random(&saved.random, shared);
    if let Some(env) = saved.amp_env {
        shared.set_amp_env(env.settings());
    }
    // A song and the session carry each machine's mute; a rack recall cleared it to false in `into_saved` before this pour.
    shared.set_mute(saved.muted);
    // The console's positions last: one strip's pan, sends and reverb, written into the same atomics the mixer reads.
    apply_mix(&saved.mix, shared);
}

/// The pattern a bank is sitting on, and which one that is: a pattern controller reads the index to know where it points.
fn publish_pattern(bank: &PatternBank, shared: &SharedState) {
    shared.set_pattern(Arc::new(*bank.current_pattern()));
    shared.set_pattern_index(bank.current());
}

/// The parts of a document a machine owns: its knobs and its shuffle. The performance map is the rack's.
fn saved_fields(shared: &SharedState) -> (Knobs, f32) {
    let knobs = Knobs {
        volume: shared.volume.get(),
        ..Knobs::from_positions(&Knob::ALL.map(|knob| knob.read(shared)))
    };
    (knobs, shared.swing.get())
}

/// One machine's place in the mix, read off the atomics the mixer reads.
///
/// The one reader: `saved_device_from` and the test that pins `Mix::default` to a fresh device's position both come here, so the
/// file's defaults and the app's launch state cannot drift apart unnoticed.
pub fn mix_from(shared: &SharedState) -> Mix {
    Mix {
        pan: shared.pan.get(),
        slots: [saved_slot(&shared.slots[0]), saved_slot(&shared.slots[1])],
        sends: [shared.sends[0].get(), shared.sends[1].get()],
        global_sends: [shared.global_sends[0].get(), shared.global_sends[1].get()],
        sends_pre: shared.sends_pre.load(std::sync::atomic::Ordering::Relaxed),
        eq_on: shared.eq_on.load(std::sync::atomic::Ordering::Relaxed),
        eq_low: shared.eq_low.get(),
        eq_mid: shared.eq_mid.get(),
        eq_high: shared.eq_high.get(),
    }
}

/// One slot, read off the atomics the mixer reads.
pub fn saved_slot(slot: &EffectSlot) -> SavedSlot {
    SavedSlot {
        kind: slot.kind().index() as u8,
        routing: slot.routing().index() as u8,
        sidechain: slot.sidechain(),
        key_pre: slot.key_pre(),
        on: slot.is_on(),
        knobs: std::array::from_fn(|index| slot.knob(index)),
        switches: [slot.switch(0), slot.switch(1)],
        mode: slot.mode(),
        // The stored name the slot carries, never the decoded samples: the file holds a word the vocoder store resolves.
        sample: slot.sample_name().map(|name| name.to_string()),
    }
}

/// One slot, poured into a running machine. The kind first, then the positions: a slot keeps its knobs across a kind change, so a
/// load that wrote only one of the two would show one kind's words over another's positions. The routing comes right after the kind,
/// because it is what the same send knob means: read as a level before this line, as a wet/dry mix after it.
pub fn apply_slot(saved: &SavedSlot, slot: &EffectSlot) {
    slot.set_kind(saved.effect());
    slot.set_routing(Routing::from_index(saved.routing));
    slot.set_sidechain(saved.sidechain);
    slot.set_key_pre(saved.key_pre);
    for (index, value) in saved.knobs.iter().enumerate() {
        slot.set_knob(index, *value);
    }
    slot.set_switch(0, saved.switches[0]);
    slot.set_switch(1, saved.switches[1]);
    slot.set_mode(saved.mode);
    slot.set_on(saved.on);
    // The name lands now so a face can show it; the decoded sample is cleared and the frame that knows the rate restores it
    // through [`restore_vocoder_sample`], the same split a sampler's `want_patch` uses.
    slot.set_sample_name(saved.sample.as_deref().map(Arc::from));
    slot.set_sample(None);
}

/// Pour a saved mix into a running machine. The other half of [`mix_from`], so a save and a load cannot answer a field differently.
pub fn apply_mix(mix: &Mix, shared: &SharedState) {
    shared.pan.set(mix.pan);
    apply_slot(&mix.slots[0], &shared.slots[0]);
    apply_slot(&mix.slots[1], &shared.slots[1]);
    for (index, amount) in mix.sends.iter().enumerate() {
        shared.sends[index].set(*amount);
    }
    for (index, amount) in mix.global_sends.iter().enumerate() {
        shared.global_sends[index].set(*amount);
    }
    shared
        .sends_pre
        .store(mix.sends_pre, std::sync::atomic::Ordering::Relaxed);
    shared
        .eq_on
        .store(mix.eq_on, std::sync::atomic::Ordering::Relaxed);
    shared.eq_low.set(mix.eq_low);
    shared.eq_mid.set(mix.eq_mid);
    shared.eq_high.set(mix.eq_high);
}

/// The rack's mix, read off the cells the mixer reads: the master fader and the one shared reverb.
pub fn global_mix_from(global: &crate::device::GlobalMix) -> GlobalMix {
    GlobalMix {
        master: global.master.get(),
        slots: [saved_slot(&global.slots[0]), saved_slot(&global.slots[1])],
        eq_on: global.eq_on.load(std::sync::atomic::Ordering::Relaxed),
        eq_low: global.eq_low.get(),
        eq_mid: global.eq_mid.get(),
        eq_high: global.eq_high.get(),
    }
}

/// Pour a saved rack mix into the running one. The meter cell is not in the file: it is the last block's peak, not a position.
pub fn apply_global(saved: &GlobalMix, global: &crate::device::GlobalMix) {
    global.master.set(saved.master);
    apply_slot(&saved.slots[0], &global.slots[0]);
    apply_slot(&saved.slots[1], &global.slots[1]);
    global
        .eq_on
        .store(saved.eq_on, std::sync::atomic::Ordering::Relaxed);
    global.eq_low.set(saved.eq_low);
    global.eq_mid.set(saved.eq_mid);
    global.eq_high.set(saved.eq_high);
}

/// One machine, as the file stores it.
pub fn saved_device_from(device: &Device) -> SavedDevice {
    let (knobs, swing) = saved_fields(&device.state);
    SavedDevice {
        number: device.number,
        name: device.name.clone(),
        kind: device.kind().name().to_string(),
        scheme: device.scheme.name().to_string(),
        inputs: SavedInputs {
            ports: device.inputs.ports.clone(),
            channel: device.inputs.channel,
            role: device.inputs.role,
        },
        // The pattern the engine is playing, merged into the slot the bank is on: see `bank_with_live_pattern`.
        bank: bank_with_live_pattern(&device.bank, &device.state),
        knobs,
        swing,
        // A device still on the default kit has no name to write, and an absent field is what "the default kit" means.
        kit: Some(device.state.kit().name.clone())
            .filter(|name| name != acid_core::drums::DEFAULT_KIT_NAME),
        // The console's positions, read off the same atomics the mixer reads — never from the panel's copy of them.
        mix: mix_from(&device.state),
        // A sampler's four facts. On a machine of another kind they are the defaults, which is what its kind never reads.
        sampler: saved_sampler(&device.state),
        muted: device.state.is_muted(),
        fm: saved_fm(&device.state),
        clip_automation: device
            .clip_automation
            .iter()
            .map(|(slot, envelopes)| SavedClipEnvelopes {
                slot: *slot as u8,
                envelopes: envelopes.clone(),
            })
            .collect(),
        amp_env: saved_amp_env(&device.state),
        junior: saved_junior(&device.state),
        texzy: saved_texzy(&device.state),
        ceazy: saved_ceazy(&device.state),
        corgy: saved_corgy(&device.state),
        replayer: saved_replayer(&device.state),
        chopper: saved_chopper(&device.state),
        repeat_random: saved_repeat_random(&device.state),
        random: saved_random(&device.state),
    }
}

/// The optional amp-envelope block: only the machines whose faces carry one write it.
fn saved_amp_env(shared: &SharedState) -> Option<SavedAmpEnv> {
    if shared.kind.has_amp_env() {
        Some(SavedAmpEnv::from_settings(shared.amp_env()))
    } else {
        None
    }
}

/// Normalise a captured device document for a kind change from `from` to `to`.
///
/// Identity (number, name, scheme, inputs), mix, mute, shuffle, random settings, the bank and the current selection
/// travel unchanged. The sound state both kinds share travels: the seven tone dials only when both kinds have a tone
/// stage, both LFOs only when both kinds have LFOs, the amp envelope only when both kinds have one, and the sampler's
/// patch, zone, stretch and quality only when both kinds have patches. The old kind's own halves are reset to their
/// document defaults so changing back can never resurrect them.
///
/// The LFO array lives in three saved halves: `apply_sampler` always pours `sampler.lfos`, and the RE-PLAYER and
/// CHOPPER halves overwrite the LFOs from their own copies, so a carried array is placed in whichever half the target
/// kind reads.
///
pub fn change_saved_kind(mut saved: SavedDevice, from: DeviceKind, to: DeviceKind) -> SavedDevice {
    saved.kind = to.name().to_string();

    // The seven tone dials travel only between two kinds with a tone stage; the volume is the machine's fader and
    // always travels.
    let volume = saved.knobs.volume;
    if !(from.has_tone_stage() && to.has_tone_stage()) {
        saved.knobs = Knobs::default();
    }
    saved.knobs.volume = volume;

    let carried_lfos = (from.has_lfos() && to.has_lfos()).then_some(saved.sampler.lfos);

    // The sampler half: patch, zone, stretch and quality belong to the two pitched sampler kinds; the LFOs are set below.
    if !(from.has_patch() && to.has_patch()) {
        saved.sampler.patch = None;
        saved.sampler.zone = 0;
        saved.sampler.stretch = crate::state::DEFAULT_STRETCH;
        saved.sampler.stretch_live = crate::state::DEFAULT_SAMPLE_LIVE;
    }

    if !(from.has_amp_env() && to.has_amp_env()) {
        saved.amp_env = None;
    }

    // Reset the old kind's own halves to their document defaults.
    saved.kit = None;
    saved.fm = SavedFm::default();
    saved.junior = SavedJunior::default();
    saved.texzy = SavedTexzy::default();
    saved.ceazy = SavedCeazy::default();
    saved.corgy = SavedCorgy::default();
    saved.replayer = SavedRePlayer::default();
    saved.chopper = SavedChopper::default();
    if matches!(from, DeviceKind::Chopper) || matches!(to, DeviceKind::Chopper) {
        saved.repeat_random = SavedRepeatRandom::default();
    }

    match carried_lfos {
        Some(lfos) => {
            saved.sampler.lfos = lfos;
            saved.replayer.lfos = lfos;
            saved.chopper.lfos = lfos;
        }
        None => {
            saved.sampler.lfos = std::array::from_fn(|_| SavedLfo::default());
        }
    }

    saved
}

/// A sampler's own half, read off the atomics the audio thread reads.
///
/// The patch's *name* is what a file keeps: a factory patch is code, and `include_bytes!` is not something a document carries.
/// A device between the file and the frame that knows the rate has only the name — it is waiting in `want_patch` — so that is
/// read as well, and the two cannot disagree because publishing a patch is what clears the wait.
fn saved_sampler(shared: &SharedState) -> SavedSampler {
    SavedSampler {
        patch: shared
            .patch()
            .map(|patch| patch.name.to_string())
            // The silent machine a sampler is built on before its patch arrives has no name: it is not a patch anybody chose.
            .filter(|name| !name.is_empty())
            .or_else(|| shared.want_patch()),
        zone: shared.zone(),
        lfos: std::array::from_fn(|index| shared.lfo(index).into()),
        stretch: match shared.kind {
            DeviceKind::Sampler | DeviceKind::PolySampler => shared.stretch(),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => crate::state::DEFAULT_STRETCH,
        },
        stretch_live: match shared.kind {
            DeviceKind::Sampler | DeviceKind::PolySampler => shared.stretch_live(),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => crate::state::DEFAULT_SAMPLE_LIVE,
        },
        // A zone list is not written: a user patch's zones are its **folder's** document, and this one holds the name that
        // folder is called. The field this comment used to sit on is gone.
    }
}

/// An FM machine's own half: its selected voice (bank and name) and `ALGO` override.
fn saved_fm(shared: &SharedState) -> SavedFm {
    let voice = shared.fm_voice().or_else(|| shared.want_fm_patch());
    SavedFm {
        patch: shared
            .fm_patch()
            .map(|patch| patch.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| voice.as_ref().map(|voice| voice.name.clone())),
        algo: shared.fm_algo(),
        bank: voice
            .map(|voice| voice.bank)
            .unwrap_or_else(default_fm_bank),
    }
}

/// The FM half of a load: ask for the bank-qualified voice (resolved on the UI thread) and clamp `ALGO`.
fn apply_fm(saved: &SavedFm, shared: &SharedState) {
    let bank = if saved.bank.is_empty() {
        TAKKA_BANK.to_string()
    } else {
        saved.bank.clone()
    };
    shared.set_want_fm_patch(saved.patch.as_ref().map(|name| FmVoice {
        bank,
        name: name.clone(),
    }));
    shared.set_fm_algo(saved.algo);
    shared.mark_fm_algo_saved();
}

/// A Junior machine's own half: its selected voice (bank and name).
fn saved_junior(shared: &SharedState) -> SavedJunior {
    let voice = shared.junior_voice().or_else(|| shared.want_junior_patch());
    SavedJunior {
        patch: shared
            .junior_patch()
            .map(|patch| patch.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| voice.as_ref().map(|voice| voice.name.clone())),
        bank: voice
            .map(|voice| voice.bank)
            .unwrap_or_else(default_junior_bank),
    }
}

/// The Junior half of a load: ask for the bank-qualified voice (resolved on the UI thread).
fn apply_junior(saved: &SavedJunior, shared: &SharedState) {
    let bank = if saved.bank.is_empty() {
        JUNIOR_BANK.to_string()
    } else {
        saved.bank.clone()
    };
    shared.set_want_junior_patch(saved.patch.as_ref().map(|name| JuniorVoice {
        bank,
        name: name.clone(),
    }));
}

/// A TEXZY machine's own half: its selected voice (bank and name) and `ALGO` override.
fn saved_texzy(shared: &SharedState) -> SavedTexzy {
    let voice = shared.texzy_voice().or_else(|| shared.want_texzy_patch());
    SavedTexzy {
        patch: shared
            .texzy_patch()
            .map(|patch| patch.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| voice.as_ref().map(|voice| voice.name.clone())),
        algo: shared.texzy_algo(),
        bank: voice
            .map(|voice| voice.bank)
            .unwrap_or_else(default_texzy_bank),
    }
}

/// The TEXZY half of a load: ask for the bank-qualified voice (resolved on the UI thread) and keep the saved `ALGO`.
fn apply_texzy(saved: &SavedTexzy, shared: &SharedState) {
    let bank = if saved.bank.is_empty() {
        TEXZY_BANK.to_string()
    } else {
        saved.bank.clone()
    };
    shared.set_want_texzy_patch(saved.patch.as_ref().map(|name| TexzyVoice {
        bank,
        name: name.clone(),
    }));
    shared.set_texzy_algo(saved.algo);
    shared.mark_texzy_algo_saved();
}

/// A CEAZY machine's own half: its selected voice (bank and name).
fn saved_ceazy(shared: &SharedState) -> SavedCeazy {
    let voice = shared.ceazy_voice().or_else(|| shared.want_ceazy_patch());
    SavedCeazy {
        patch: shared
            .ceazy_patch()
            .map(|patch| patch.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| voice.as_ref().map(|voice| voice.name.clone())),
        bank: voice
            .map(|voice| voice.bank)
            .unwrap_or_else(default_ceazy_bank),
    }
}

/// The CEAZY half of a load: ask for the bank-qualified voice (resolved on the UI thread).
fn apply_ceazy(saved: &SavedCeazy, shared: &SharedState) {
    let bank = if saved.bank.is_empty() {
        CEAZY_BANK.to_string()
    } else {
        saved.bank.clone()
    };
    shared.set_want_ceazy_patch(saved.patch.as_ref().map(|name| CeazyVoice {
        bank,
        name: name.clone(),
    }));
}

/// A CORGY machine's own half: its selected voice (bank and name).
fn saved_corgy(shared: &SharedState) -> SavedCorgy {
    let voice = shared.corgy_voice().or_else(|| shared.want_corgy_patch());
    SavedCorgy {
        patch: shared
            .corgy_patch()
            .map(|patch| patch.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| voice.as_ref().map(|voice| voice.name.clone())),
        bank: voice
            .map(|voice| voice.bank)
            .unwrap_or_else(default_corgy_bank),
    }
}

/// The CORGY half of a load: ask for the bank-qualified voice (resolved on the UI thread).
fn apply_corgy(saved: &SavedCorgy, shared: &SharedState) {
    let bank = if saved.bank.is_empty() {
        CORGY_BANK.to_string()
    } else {
        saved.bank.clone()
    };
    shared.set_want_corgy_patch(saved.patch.as_ref().map(|name| CorgyVoice {
        bank,
        name: name.clone(),
    }));
}

/// A RE-PLAYER's own half: the stored sample's name, `START`, both switches and both LFOs.
///
/// The sample itself is not decoded here — a `SharedState` cannot decode a WAV and the rate is only known when the stream
/// opens — so the name waits in [`SharedState::want_replayer_sound`] for the frame that knows the rate. Everything else is
/// an atomic and lands now, because the face draws it before any rate is known.
fn saved_replayer(shared: &SharedState) -> SavedRePlayer {
    SavedRePlayer {
        sample: shared
            .replayer_sound()
            .map(|sound| sound.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| shared.want_replayer_sound()),
        start: shared.replayer_start(),
        repitch: shared.replayer_repitch(),
        restart: shared.replayer_restart(),
        lfos: std::array::from_fn(|index| shared.lfo(index).into()),
        stretch: match shared.kind {
            DeviceKind::RePlayer => shared.stretch(),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::Chopper => crate::state::DEFAULT_STRETCH,
        },
        stretch_live: match shared.kind {
            DeviceKind::RePlayer => shared.stretch_live(),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::Chopper => crate::state::DEFAULT_SAMPLE_LIVE,
        },
    }
}

/// The RE-PLAYER half of a load: ask for the stored sample by name (resolved where the rate is known) and land `START`,
/// `REPITCH`, `RESTART` and both LFOs now.
fn apply_replayer(saved: &SavedRePlayer, shared: &SharedState) {
    // Only a RE-PLAYER reads this half; a sampler's or chopper's own LFOs live in `apply_sampler`/`apply_chopper`, and
    // applying a stale copy here would overwrite an edited document's LFOs with the duplicate `replayer.lfos` field.
    match shared.kind {
        DeviceKind::RePlayer => {}
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::Chopper => return,
    }
    shared.set_want_replayer_sound(saved.sample.clone());
    shared.set_replayer_start(saved.start);
    shared.set_replayer_repitch(saved.repitch);
    shared.set_replayer_restart(saved.restart);
    shared.set_stretch(saved.stretch);
    shared.set_stretch_live(saved.stretch_live);
    for (index, lfo) in saved.lfos.iter().enumerate() {
        shared.set_lfo(index, lfo.into());
    }
}

/// A CHOPPER's own half: the break's name, bar markers, `SPEED`, `REPEAT RANDOM`, `AMOUNT`, both LFOs, `BARS`,
/// `STRETCH` and its quality (`stretch_live`).
///
/// The break itself is not decoded here — a `SharedState` cannot decode a WAV and the rate is only known when the stream
/// opens — so the name waits in [`SharedState::want_chopper_break`] for the frame that knows the rate. The break is
/// published empty with its markers kept, because the card draws them before any rate is known and `bar_end == 0.0`
/// means the whole sample, resolved once the duration is.
fn saved_chopper(shared: &SharedState) -> SavedChopper {
    let brk = shared.chopper_break();
    let (repeat_random, bars, stretch, stretch_live) = match shared.kind {
        DeviceKind::Chopper => (
            shared.repeat_random(),
            shared.repeat_random_bars() as u8,
            shared.chopper_stretch(),
            shared.chopper_live(),
        ),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => (
            false,
            default_repeat_random_bars(),
            crate::state::DEFAULT_CHOPPER_STRETCH,
            crate::state::DEFAULT_CHOPPER_LIVE,
        ),
    };
    SavedChopper {
        break_name: (!brk.name.is_empty())
            .then(|| brk.name.clone())
            .or_else(|| shared.want_chopper_break()),
        bar_start: brk.bar_start,
        bar_end: brk.bar_end,
        speed: shared.chopper_speed(),
        repeat_random,
        amount: shared.chopper_amount(),
        lfos: std::array::from_fn(|index| shared.lfo(index).into()),
        bars,
        stretch,
        stretch_live,
    }
}

/// The generic `REPEAT RANDOM` half: the flag and `BARS` for every kind but the chopper, which keeps its own in
/// `SavedChopper`. A chopper writes the default here, since its own half owns both facts.
fn saved_repeat_random(shared: &SharedState) -> SavedRepeatRandom {
    match shared.kind {
        DeviceKind::Chopper => SavedRepeatRandom::default(),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => SavedRepeatRandom {
            on: shared.repeat_random(),
            bars: shared.repeat_random_bars() as u8,
        },
    }
}

/// One device's `RANDOM` settings, read off its atomics.
fn saved_random(shared: &SharedState) -> SavedRandom {
    SavedRandom {
        density: shared.random_density(),
        scale: shared.random_scale().index() as u8,
        mono: shared.random_mode().mono(),
        force_key: shared.force_key(),
    }
}

/// The `RANDOM` box half of a load: this device's density, scale, mode and `KEY` toggle.
fn apply_random(saved: &SavedRandom, shared: &SharedState) {
    shared.set_random_density(saved.density);
    shared.set_random_scale(crate::ui::scale::Scale::from_index(usize::from(
        saved.scale,
    )));
    shared.set_random_mode(crate::ui::randomise::RandomMode::from_mono(saved.mono));
    shared.set_force_key(saved.force_key);
}

/// Repair a hand-edited device `RANDOM` block: clamp the density into `0..=1` (a non-finite value lands on the launch
/// default) and clamp the scale index to the catalogue.
fn sanitize_random(random: &mut SavedRandom) {
    random.density = if random.density.is_finite() {
        random.density.clamp(0.0, 1.0)
    } else {
        default_random_density()
    };
    random.scale = random
        .scale
        .min((crate::ui::scale::Scale::ALL.len() - 1) as u8);
}

/// The CHOPPER half of a load: ask for the break by name (decoded where the rate is known) and land the markers,
/// `SPEED`, `REPEAT RANDOM`, `AMOUNT`, both LFOs, `BARS`, `STRETCH` and its quality now.
fn apply_chopper(saved: &SavedChopper, shared: &SharedState) {
    // Only a CHOPPER reads this half; the other machines' LFOs live in `apply_sampler` (or `apply_replayer`), and
    // applying a chopper's flat copy here would overwrite an edited document's LFOs.
    match shared.kind {
        DeviceKind::Chopper => {}
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => return,
    }
    let name = saved.break_name.clone();
    shared.set_want_chopper_break(name.clone());
    shared.set_chopper_break(
        name.unwrap_or_default(),
        Arc::from(Vec::new()),
        saved.bar_start,
        saved.bar_end,
    );
    shared.set_chopper_speed(saved.speed);
    shared.set_repeat_random(saved.repeat_random);
    shared.set_repeat_random_bars(usize::from(saved.bars));
    shared.set_chopper_amount(saved.amount);
    shared.set_chopper_stretch(saved.stretch);
    shared.set_chopper_live(saved.stretch_live);
    for (index, lfo) in saved.lfos.iter().enumerate() {
        shared.set_lfo(index, lfo.into());
    }
}

/// The generic `REPEAT RANDOM` half of a load: land `on` and `BARS` for every kind but the chopper. A chopper's
/// flag and cadence live in its own half, so this one is not read on a chopper.
fn apply_repeat_random(saved: &SavedRepeatRandom, shared: &SharedState) {
    match shared.kind {
        DeviceKind::Chopper => {}
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => {
            shared.set_repeat_random(saved.on);
            shared.set_repeat_random_bars(usize::from(saved.bars));
        }
    }
}

/// The sampler's half of a load: which patch it is *meant* to play, its `ZONE`, and both LFOs.
///
/// The patch itself is not resolved here — a `SharedState` cannot decode a WAV, and the rate is only known when the stream
/// opens — so the name is left in [`SharedState::want_patch`] for the frame that can. Everything else is an atomic and lands
/// now, because the face draws it before any rate is known.
fn apply_sampler(saved: &SavedSampler, shared: &SharedState) {
    shared.set_want_patch(saved.patch.clone());
    shared.set_zone(saved.zone);
    // Only the two pitched sampler kinds own these flags; a chopper keeps its own STRETCH and quality in
    // `apply_chopper`, and a replayer keeps them in `apply_replayer`.
    match shared.kind {
        DeviceKind::Sampler | DeviceKind::PolySampler => {
            shared.set_stretch(saved.stretch);
            shared.set_stretch_live(saved.stretch_live);
        }
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {}
    }
    for (index, lfo) in saved.lfos.iter().enumerate() {
        shared.set_lfo(index, lfo.into());
    }
}

/// The bank with the pattern the engine is actually playing written into the slot the bank is on.
///
/// A pattern is edited **into `SharedState`** — that is where the audio thread reads it — and the bank only learns about an edit
/// when the pattern moves, when one is pasted, or when one is loaded. A save therefore has to merge, or it writes the copy from
/// before the player's last keystroke. One function, because a one-device document and a rack must not answer this differently.
pub(crate) fn bank_with_live_pattern(bank: &PatternBank, shared: &SharedState) -> PatternBank {
    let mut bank = bank.clone();
    let current = bank.current();
    bank.replace(current, *shared.pattern());
    bank
}

/// Capture the running state for saving as a one-device document. A whole rack comes from [`rack_to_saved`], and that
/// is what `main` saves.
pub fn shared_to_saved(shared: &SharedState, bank: PatternBank) -> SavedState {
    let (knobs, swing) = saved_fields(shared);
    let bank = bank_with_live_pattern(&bank, shared);
    let device = SavedDevice {
        number: 1,
        name: Device::default_name(shared.kind, 1),
        kind: shared.kind.name().to_string(),
        scheme: Scheme::default().name().to_string(),
        inputs: SavedInputs::everything(),
        bank,
        knobs,
        swing,
        kit: Some(shared.kit().name.clone())
            .filter(|name| name != acid_core::drums::DEFAULT_KIT_NAME),
        mix: mix_from(shared),
        sampler: saved_sampler(shared),
        muted: shared.is_muted(),
        fm: saved_fm(shared),
        clip_automation: Vec::new(),
        amp_env: saved_amp_env(shared),
        junior: saved_junior(shared),
        texzy: saved_texzy(shared),
        ceazy: saved_ceazy(shared),
        corgy: saved_corgy(shared),
        replayer: saved_replayer(shared),
        chopper: saved_chopper(shared),
        repeat_random: saved_repeat_random(shared),
        random: saved_random(shared),
    };
    SavedState {
        version: SAVE_VERSION,
        bpm: shared.tempo_bpm.get(),
        midi_input: None,
        // Which named song is loaded; `main` fills it in, like the MIDI choice.
        song: None,
        performance: SavedPerformance::default(),
        arrangement: crate::arrangement::Arrangement::default(),
        // The hover-help switch lives with the panel, not the shared state; `main` fills it in like the MIDI choice.
        tooltips: true,
        autosave: false,
        eco: false,
        devices: vec![device],
        // Nothing here knows a rack, and the rack's mix is the rack's: a session's own is written by `rack_to_saved`.
        global: GlobalMix::default(),
        song_key: SongKey::to_byte(shared.song_key()),
    }
}

/// The kits a session names, by device index: one per drum machine, and the default factory kit for a machine that names
/// none. What `main` queues for the frame that learns the sample rate — a kit is a folder of WAVs and the rate is not known
/// when the file is read, so the decision of *which* kits to decode belongs here, where it can be tested.
pub fn wanted_kits(state: &SavedState) -> Vec<(usize, String)> {
    state
        .devices
        .iter()
        .enumerate()
        .filter(|(_, device)| DeviceKind::from_name(&device.kind).is_some_and(DeviceKind::has_kit))
        .map(|(index, device)| {
            (
                index,
                device
                    .kit
                    .clone()
                    .unwrap_or_else(|| crate::kits::default_name().to_string()),
            )
        })
        .collect()
}

/// The ports a session names that `open` has not got, in the order they are first named and without repeats.
///
/// A song from another machine names ports by the system's own names, so a load can leave a device deaf. Nothing is rewritten
/// — the routing is worth keeping for the day the port comes back — and this is the list the status line says once.
pub fn unopened_ports(state: &SavedState, open: &[String]) -> Vec<String> {
    let mut missing: Vec<String> = Vec::new();
    for device in &state.devices {
        if let Ports::Named(names) = &device.inputs.ports {
            for port in names {
                if !open.iter().any(|have| have == port) && !missing.contains(port) {
                    missing.push(port.clone());
                }
            }
        }
    }
    missing
}

/// A whole rack, as the file stores it: every machine and the rack's own mix.
pub fn rack_to_saved(rack: &Rack) -> SavedState {
    let layers = rack.performance().layers();
    let note_focus = rack.performance().note_focus();
    let mut saved = SavedState {
        devices: rack.devices().iter().map(saved_device_from).collect(),
        // The rack's own mix: one master fader and one shared reverb, read off the cells the mixer reads.
        global: global_mix_from(&rack.global_arc()),
        performance: saved_performance_from_layers(&layers, note_focus),
        // The song's key travels with the document that saved it: a song load restores it, a rack recall ignores it.
        song_key: SongKey::to_byte(rack.song_key()),
        ..SavedState::default()
    };
    // A document leaving this build is repaired by the same function as one arriving.
    sanitize(&mut saved);
    saved.bpm = rack.tempo_bpm();
    saved.performance.note_focus = rack.performance().note_focus();
    saved
}

/// Never fails: a wrong save file means "start again", so the app always opens.
///
/// The second half of the answer is whether this was a first run — no session file at all — which `main` uses to mark the
/// session unsaved and to say so: a first run opens on the single-303 starter, and nothing about it is on disk yet.
/// What a launch opened.
pub struct Opened {
    pub state: SavedState,
    /// Nothing was on disk: the session is the starter song, and it is unsaved.
    pub first_run: bool,
    /// A newer document was refused, with the version it named. The file is still there and must not be overwritten.
    pub refused: Option<u32>,
}

pub fn open(dir: &Path) -> Opened {
    match load(dir) {
        Ok(Some(mut state)) => {
            sanitize(&mut state);
            Opened {
                state,
                first_run: false,
                refused: None,
            }
        }
        Ok(None) => Opened {
            state: crate::demo::seed(),
            first_run: true,
            refused: None,
        },
        Err(LoadError::Newer { version, path }) => {
            // The document is newer than this build. It is left exactly as it is: the session opens as a first run and
            // `main` keeps it out of the autosave path, so a tick cannot rewrite what it could not read.
            eprintln!(
                "takka-acid: {} is version {version}, newer than this build; opened the starter and left it alone",
                path.display()
            );
            Opened {
                state: crate::demo::seed(),
                first_run: true,
                refused: Some(version),
            }
        }
        Err(error) => {
            eprintln!("takka-acid: ignoring unreadable save file: {error}");
            Opened {
                state: crate::demo::seed(),
                first_run: true,
                refused: None,
            }
        }
    }
}

/// The session with no song in it: the factory bank. Kept for callers that want a blank machine rather than a first run.
pub fn load_or_default(dir: &Path) -> SavedState {
    match load(dir) {
        Ok(Some(mut state)) => {
            sanitize(&mut state);
            state
        }
        Ok(None) => SavedState::default(),
        Err(error) => {
            eprintln!("takka-acid: ignoring unreadable save file: {error}");
            SavedState::default()
        }
    }
}

/// Whether a song of this name is already on disk: SAVE rewrites it when it is, and leaves the session alone when it is not.
pub fn song_exists(dir: &Path, name: &str) -> bool {
    list_songs(dir).iter().any(|listed| listed == name)
}

/// Clamp everything a hand-edited file could get wrong, so an edited JSON can never build an invalid
/// engine.
pub fn sanitize(state: &mut SavedState) {
    state.version = SAVE_VERSION;
    state.bpm = acid_core::timing::clamp_bpm(state.bpm);
    state.song_key = state.song_key.min(24);
    sanitize_global_mix(&mut state.global);
    sanitize_devices(state);
    let arrangement_numbers: Vec<usize> =
        state.devices.iter().map(|device| device.number).collect();
    state.arrangement.sanitize(&arrangement_numbers);
    for device in &mut state.devices {
        let live = [device.number];
        device
            .clip_automation
            .retain(|entry| usize::from(entry.slot) < acid_core::bank::TOTAL_PATTERNS);
        device.clip_automation.sort_by_key(|entry| entry.slot);
        device.clip_automation.dedup_by_key(|entry| entry.slot);
        for entry in &mut device.clip_automation {
            crate::automation::sanitize_envelopes(&mut entry.envelopes, device.number, &live);
        }
        device
            .clip_automation
            .retain(|entry| !entry.envelopes.is_empty());
    }
    let numbers: Vec<usize> = state.devices.iter().map(|device| device.number).collect();
    sanitize_performance(&mut state.performance, &numbers);
    // The sidechain's source is a device number and a document may name one it no longer has — or itself. `a_live_source` is the one
    // rule, and this is the pass that puts its answer in the file. **After** `sanitize_devices`, because that is where numbers are
    // de-duplicated and floored: a document with duplicate numbers would otherwise repair the wrong slot.
    let numbers: Vec<usize> = state.devices.iter().map(|device| device.number).collect();
    for device in &mut state.devices {
        let own = Some(device.number);
        for slot in &mut device.mix.slots {
            slot.sidechain = a_live_source(slot.sidechain, &numbers, own);
        }
    }
    for slot in &mut state.global.slots {
        slot.sidechain = a_live_source(slot.sidechain, &numbers, None);
    }
}

/// Every level the console has is a `0…1` position except `pan`, which is a side: `-1` hard left, `+1` hard right.
///
/// A NaN becomes the field's default rather than a silent mute — a hand-edited file that says `NaN` asked for a knob nobody
/// turned, not for silence, and a NaN in an atomic is a value the panel's own arithmetic would carry into every frame.
fn sanitize_global_mix(global: &mut GlobalMix) {
    global.master = sane(global.master, 0.0, 1.0, 1.0);
    for (index, slot) in global.slots.iter_mut().enumerate() {
        sanitize_slot(slot, EffectKind::DEFAULT_SLOTS[index], false);
        // The rack's two slots have no channel: every strip's global send arrives here at the master, so an `INSERT` on one of them
        // has nowhere to sit. A file that says otherwise is repaired to `SEND` rather than honoured, and `mixer::render_rack` reads
        // no routing at all — the guard the audio path cannot forget is the one on the file.
        slot.routing = Routing::Send.index() as u8;
    }
    global.eq_low = sane(global.eq_low, 0.0, 1.0, 0.5);
    global.eq_mid = sane(global.eq_mid, 0.0, 1.0, 0.5);
    global.eq_high = sane(global.eq_high, 0.0, 1.0, 0.5);
}

/// One strip's half of the same pass.
fn sanitize_device_mix(mix: &mut Mix, kind: DeviceKind) {
    mix.pan = sane(mix.pan, -1.0, 1.0, 0.0);
    mix.sends[0] = sane(mix.sends[0], 0.0, 1.0, 0.0);
    mix.sends[1] = sane(mix.sends[1], 0.0, 1.0, 0.0);
    mix.global_sends[0] = sane(mix.global_sends[0], 0.0, 1.0, 0.0);
    mix.global_sends[1] = sane(mix.global_sends[1], 0.0, 1.0, 0.0);
    mix.eq_low = sane(mix.eq_low, 0.0, 1.0, 0.5);
    mix.eq_mid = sane(mix.eq_mid, 0.0, 1.0, 0.5);
    mix.eq_high = sane(mix.eq_high, 0.0, 1.0, 0.5);
    let allow_midi = kind.accepts_midi_fx();
    sanitize_slot(&mut mix.slots[0], EffectKind::DEFAULT_SLOTS[0], allow_midi);
    sanitize_slot(&mut mix.slots[1], EffectKind::DEFAULT_SLOTS[1], allow_midi);
}

/// One slot, brought back inside what its kind can mean.
///
/// The kind is clamped to the catalogue, and `fallback` is the kind the row was built for: a hand-edited document that says 200
/// lands on the wrong kind rather than on the end of the catalogue, so a corrupt byte cannot silently turn a strip's room into an
/// echo. The nine positions are `0…1` like every level here, except where a kind narrows one — a delay's `FDBK` stops at
/// `delay::MAX_FEEDBACK`, because a feedback above it is not a louder echo but a growing one, and a file may not ask for that.
fn sanitize_slot(slot: &mut SavedSlot, fallback: EffectKind, allow_midi: bool) {
    // A routing byte past the catalogue is a `SEND`, and the repair is written back so the next save is honest: `Routing::from_index`
    // owns that rule, and this line only puts the answer in the file.
    slot.routing = Routing::from_index(slot.routing).index() as u8;
    let parsed =
        (usize::from(slot.kind) < EffectKind::ALL.len()).then(|| EffectKind::from_index(slot.kind));
    let kind = match parsed {
        Some(kind) if allow_midi || !kind.is_midi() => kind,
        _ => {
            slot.kind = fallback.index() as u8;
            fallback
        }
    };
    // A mode byte is only meaningful for the kind whose cycling key owns it; every other kind repairs to 0.
    let raw_mode = slot.mode;
    slot.mode = 0;
    let launch = kind.launch();
    for (index, value) in slot.knobs.iter_mut().enumerate() {
        *value = sane(*value, 0.0, 1.0, launch[index]);
    }
    match kind {
        EffectKind::Reverb => {}
        EffectKind::Delay => {
            slot.knobs[1] = sane(slot.knobs[1], 0.0, acid_core::delay::MAX_FEEDBACK, 0.4);
            slot.knobs[2] = sane(slot.knobs[2], 0.0, 1.0, 0.6);
        }
        // A chorus narrows nothing: its three positions are the plain `0…1` the loop above has already clamped, which is what an
        // arm with no body says. The narrowing of a delay's `FDBK` is the only one, so far.
        EffectKind::Chorus => {}
        EffectKind::Drive => {}
        EffectKind::Phaser => {}
        EffectKind::Crush => {}
        // A compressor narrows nothing either: its three knobs are positions, and its switches are the attack's mode and the
        // sidechain's door, which the mixer and the card own rather than the file.
        EffectKind::Compressor => {}
        // The pump's three positions are the plain 0…1 the loop above has already clamped.
        EffectKind::Pump => {}
        // The amp's six positions are all plain 0…1 too; `MASTER` being a gain is the mixer's meaning, not a narrower range.
        EffectKind::Amp => {}
        // The vocoder's three positions are plain 0…1 as well: `SOURCE` is a detent of the three modulators and `MIX` / `SHIFT`
        // are positions, so the loop above has already done the narrowing it needs.
        EffectKind::Vocoder => {}
        // The robot shares the vocoder's three live positions (`SOURCE`, `MIX`, `SHIFT`) and leaves the other three inert at
        // their launch `0.0`, so the loop above already clamped everything it needs.
        EffectKind::Robot => {}
        // The mutator's destination key stores its catalogue index in the mode byte; a byte past the catalogue clamps to
        // `VCA`, the last destination.
        EffectKind::Mutator => {
            slot.mode = Destination::from_index(usize::from(raw_mode)).index() as u8;
        }
        EffectKind::MidiDelay | EffectKind::Chord | EffectKind::Arpeggiator => {}
    }
}

/// `value` clamped into `low..=high`, or `fallback` when it is not a number.
fn sane(value: f32, low: f32, high: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(low, high)
    }
}

/// Every knob is a `0.0..=1.0` position except the waveform, which is a catalogue index. Four faces, not two: the save file
/// stores the wave catalogue index, so clipping it to 1 would load SINE and TRI as SQUARE — the bug the two-state switch left
/// behind.
fn sanitize_knobs(knobs: &mut Knobs) {
    knobs.waveform = knobs
        .waveform
        .min((acid_core::oscillator::Waveform::ALL.len() - 1) as u8);
    knobs.tuning = knobs.tuning.clamp(0.0, 1.0);
    knobs.cutoff = knobs.cutoff.clamp(0.0, 1.0);
    knobs.resonance = knobs.resonance.clamp(0.0, 1.0);
    knobs.env_mod = knobs.env_mod.clamp(0.0, 1.0);
    knobs.decay = knobs.decay.clamp(0.0, 1.0);
    knobs.accent = knobs.accent.clamp(0.0, 1.0);
    knobs.volume = knobs.volume.clamp(0.0, 1.0);
}

/// The device a target names explicitly, if any. Used by `sanitize_performance` to drop bindings to devices that are gone.
fn target_device(target: PerformanceTarget) -> Option<usize> {
    match target.device_scope(EffectFocus::TrackFx0) {
        Some(DeviceScope::Device(number)) => Some(number),
        Some(DeviceScope::Focused) | None => None,
    }
}

/// Repair the rack's performance map: unknown targets and duplicate exact bindings drop, `MAX_BINDINGS` truncates, effect
/// focus and slots clamp, and explicit device numbers that no longer exist are dropped. Distinct inputs may share a target
/// because the APC40 grid and its track-select/clip-stop rows do.
fn sanitize_binding_list(
    bindings: &[SavedBinding],
    numbers: &[usize],
    remaining: &mut usize,
) -> Vec<SavedBinding> {
    let mut kept: Vec<SavedBinding> = Vec::new();
    for binding in bindings {
        if kept.len() >= *remaining {
            break;
        }
        let Some(target) = live_target(binding.target) else {
            continue;
        };
        if let Some(number) = target_device(target)
            && !numbers.contains(&number)
        {
            continue;
        }
        let input = live_input(binding.input);
        let source = sanitize_source(binding.source.as_deref());
        let saved_binding = SavedBinding {
            input: saved_input(input),
            target: saved_target(target),
            source,
        };
        if kept
            .iter()
            .any(|held| held.input == saved_binding.input && held.target == saved_binding.target)
        {
            continue;
        }
        kept.push(saved_binding);
        if kept.len() >= MAX_BINDINGS {
            break;
        }
    }
    *remaining = remaining.saturating_sub(kept.len());
    kept
}

fn sanitize_performance(performance: &mut SavedPerformance, numbers: &[usize]) {
    if performance.extra_layers.is_empty() {
        let mut remaining = MAX_BINDINGS;
        performance.bindings =
            sanitize_binding_list(&performance.bindings, numbers, &mut remaining);
        return;
    }
    // A multi-controller save mirrors its first layer in the primary fields and writes every layer in `extra_layers`.
    // A hand-edited file cannot grow unbounded layer lists; keep the cap before sanitising each layer.
    let mut primary_remaining = MAX_BINDINGS;
    performance.bindings =
        sanitize_binding_list(&performance.bindings, numbers, &mut primary_remaining);
    performance.extra_layers.truncate(MAX_LAYERS);
    let mut remaining = MAX_BINDINGS;
    for layer in &mut performance.extra_layers {
        layer.bindings = sanitize_binding_list(&layer.bindings, numbers, &mut remaining);
    }
}

/// A sampler's half, repaired where a hand-edited file or a build from the future could get it wrong.
///
/// Only a **factory** name can be judged here, because it is the only one whose zone count is in the build. Any other name is
/// left exactly as written: it is the player's own patch (`<data>/patches/<name>`) or a folder that has gone, and only the
/// load path in `main`, which owns the directory, can tell those apart. This function runs on the **save** path too, so
/// clearing a name it does not know would empty the player's patch out of their song at the first autosave — and a folder
/// that has gone must keep its name, which is the design's rule: silence, a notice, and the name back with the folder.
///
/// An **absent** name means the first patch — every other absent name in a document does — so its `ZONE` is clamped against
/// the first patch's count. A name with no count here keeps its `ZONE`, and the patch that arrives clamps it again.
fn sanitize_sampler(sampler: &mut SavedSampler) {
    let name = sampler
        .patch
        .as_deref()
        .unwrap_or_else(|| crate::sampler_patches::first_name());
    if let Some(count) = crate::sampler_patches::zone_count(name) {
        sampler.zone = sampler.zone.min((count.max(1) - 1) as u8);
    }
}

/// A CHOPPER's half, repaired where a hand-edited file or a build from the future could get it wrong: the markers are
/// finite and non-negative, `SPEED` is a detent, `AMOUNT` is a `0.0..=1.0` probability and `BARS` is a cadence.
fn sanitize_chopper(chopper: &mut SavedChopper) {
    chopper.bar_start = crate::state::chopper_marker(chopper.bar_start);
    chopper.bar_end = crate::state::chopper_marker(chopper.bar_end);
    chopper.speed = chopper.speed.min(2);
    chopper.amount = sane(
        chopper.amount,
        0.0,
        1.0,
        crate::state::DEFAULT_CHOPPER_AMOUNT,
    );
    chopper.bars = crate::repeat_random_control::bars_saved(chopper.bars);
}

/// Clamp a hand-edited `BARS` field into `1..=16`.
fn sanitize_repeat_random(repeat_random: &mut SavedRepeatRandom) {
    repeat_random.bars = crate::repeat_random_control::bars_saved(repeat_random.bars);
}

/// Clamp the amp-envelope block and repair non-finite values to the machine's launch position for that field.
fn sanitize_amp_env(env: &mut SavedAmpEnv, kind: DeviceKind) {
    let fallback = match kind {
        DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => AmpEnvSettings::sampler_launch(),
        DeviceKind::Ceazy => crate::ceazy_patches::takka_first().amp_env(),
        DeviceKind::Corgy => crate::corgy_patches::takka_first().amp_env(),
        DeviceKind::Fm
        | DeviceKind::Texzy
        | DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Junior => AmpEnvSettings::fm_launch(),
    };
    env.attack = sane(env.attack, 0.0, 1.0, fallback.attack);
    env.decay = sane(env.decay, 0.0, 1.0, fallback.decay);
    env.sustain = sane(env.sustain, 0.0, 1.0, fallback.sustain);
    env.release = sane(env.release, 0.0, 1.0, fallback.release);
}

/// Repair the rack's machines: missing ones become a default 303, captions and ranges are clamped, numbers and names
/// are made distinct.
fn sanitize_devices(state: &mut SavedState) {
    if state.devices.is_empty() {
        state.devices.push(SavedDevice::default());
    }
    // The strip shows eight slots, so the first eight are the ones that can be played; a ninth is a file that grew.
    state.devices.truncate(MAX_DEVICES);
    for device in &mut state.devices {
        // A caption this build does not know becomes the default one: a hand-edited word must not cost the player their song.
        if DeviceKind::from_name(&device.kind).is_none() {
            device.kind = DeviceKind::Acid.name().to_string();
        }
        if Scheme::from_name(&device.scheme).is_none() {
            device.scheme = Scheme::default().name().to_string();
        }
        device.swing = device.swing.clamp(0.0, 1.0);
        sanitize_knobs(&mut device.knobs);
        let kind = DeviceKind::from_name(&device.kind).unwrap_or(DeviceKind::Acid);
        sanitize_device_mix(&mut device.mix, kind);
        // An unknown patch name is kept for the loader to resolve, and a `ZONE` past the patch's count is the last one.
        // The sampler's half: a name nobody ships is the first patch, and a `ZONE` past the patch's count is the last one.
        sanitize_sampler(&mut device.sampler);
        sanitize_chopper(&mut device.chopper);
        sanitize_repeat_random(&mut device.repeat_random);
        sanitize_random(&mut device.random);
        match kind {
            DeviceKind::Acid | DeviceKind::Drums => device.amp_env = None,
            DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => {
                if let Some(env) = &mut device.amp_env {
                    sanitize_amp_env(env, kind);
                }
            }
        }
        device.fm.algo = device.fm.algo.min((ALGO_COUNT - 1) as u8);
        device.bank.normalise();
    }
    // Numbers before names: the default a blank name falls back to is built from the number, so the number has to be settled
    // first. A duplicate is moved above the highest number in the file, which is the rule the rack's own counter keeps.
    let mut numbers: Vec<usize> = Vec::new();
    let mut next = state
        .devices
        .iter()
        .map(|device| device.number)
        .max()
        .unwrap_or(0)
        + 1;
    for device in &mut state.devices {
        // `0` is the sidechain's "no key", so a document may not number a device with it: a hand-edited zero is floored too.
        while device.number == 0 || numbers.contains(&device.number) {
            device.number = next;
            next += 1;
        }
        numbers.push(device.number);
    }
    let mut taken: Vec<String> = Vec::new();
    for device in &mut state.devices {
        let kind = DeviceKind::from_name(&device.kind).unwrap_or(DeviceKind::Acid);
        let wanted = match device.name.trim() {
            "" => Device::default_name(kind, device.number),
            trimmed => trimmed.to_string(),
        };
        let name = distinct_name(&wanted, |candidate| {
            taken.iter().any(|held| held == candidate)
        });
        taken.push(name.clone());
        device.name = name;
    }
}

/// Where named songs live: one file each, under the data directory.
pub const SONGS_DIR: &str = "songs";

/// The file a named song lives in. [`Library`] owns the pattern; what is left here is which library.
pub fn song_path(dir: &Path, name: &str) -> PathBuf {
    Library::SONGS.path(dir, name)
}

/// The song file a saved session can honestly claim: the name it was left under, when a file of that name is in the library.
///
/// `SavedState::song` is the name the session was last shown under, and a demo or a `NEW` song has a name with nothing on disk
/// behind it. A launch that took that name for its file would have the next `SAVE` write `songs/<the demo's name>.json` — over
/// whatever the player had saved under it, which is the one thing `save_target` exists to prevent.
pub fn session_song_file(dir: &Path, song: Option<&str>) -> Option<String> {
    let name = document_name(song?)?;
    song_path(dir, &name).is_file().then_some(name)
}

/// A name that can be a file name, or `None` when the typed one cannot: blank, too long, or shaped like a path.
///
/// One validator for **every** document a player names — a song, a bank, the files of an imported kit — because they all land as
/// files in the same data directory. The rules are deliberately conservative: a name is typed into a panel, not a shell.
pub fn document_name(typed: &str) -> Option<String> {
    let name = typed.trim();
    if name.is_empty() || name.chars().count() > 48 {
        return None;
    }
    let forbidden = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if name.chars().any(|c| forbidden.contains(&c)) || name.starts_with('.') || name.contains("..")
    {
        return None;
    }
    Some(name.to_string())
}

/// One family of saved documents: a `<dir>/<name>.json` for each, under the data directory.
///
/// Songs, banks and racks are three quarters the same file — a name checked by [`document_name`], a folder made on the first
/// write, a `.tmp` and a rename, a sorted listing, a delete that refuses a name shaped like a path, and a free-name search. Each
/// family wrote all six out itself; the listing had already been copied twice before the third kind arrived, and its own doc said
/// so. A fourth document kind would have been the eighth function, which is the finding this type answers: the file mechanics are
/// here once, and a family keeps only what is genuinely its own — what a save stamps, how a load repairs what it read.
///
/// `noun` is here for the same reason [`DeviceKind`] carries its caption: "song", "bank" and "rack" are the only part of these
/// messages that differs, and those messages are read by a player rather than by a developer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Library {
    /// The folder under the data directory.
    pub dir: &'static str,
    /// What a player calls one of these documents.
    pub noun: &'static str,
}

impl Library {
    pub const SONGS: Self = Self {
        dir: SONGS_DIR,
        noun: "song",
    };
    pub const BANKS: Self = Self {
        dir: BANKS_DIR,
        noun: "bank",
    };
    pub const RACKS: Self = Self {
        dir: RACKS_DIR,
        noun: "rack",
    };

    /// The file a named document lives in. **The name is not checked here**: `save` and `delete` check it because they write and
    /// remove, while a reader asks about whatever the caller holds. A check here would be the second place the rule lives.
    pub fn path(&self, base: &Path, name: &str) -> PathBuf {
        base.join(self.dir).join(format!("{name}.json"))
    }

    /// Every document already saved, sorted so the card's list does not jump about.
    pub fn list(&self, base: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(base.join(self.dir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_string)
            })
            .collect();
        names.sort();
        names
    }

    /// One document's bytes, with the file named in the error, which is what every reader here starts from.
    pub fn bytes(&self, base: &Path, name: &str) -> Result<Vec<u8>> {
        let path = self.path(base, name);
        std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
    }

    /// One document read back as a `T`: the bytes, then the parse. The version rule is the caller's, because the three families
    /// do not share one — see `load_song`, `load_bank` and `load_rack`.
    pub fn load<T: serde::de::DeserializeOwned>(&self, base: &Path, name: &str) -> Result<T> {
        let path = self.path(base, name);
        let bytes = self.bytes(base, name)?;
        serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", path.display()))
    }

    /// Write `document` as `name`, through the `.tmp` and rename every document goes through. The name is checked here, so no
    /// caller can write a file outside the library.
    pub fn save<T: Serialize>(&self, base: &Path, name: &str, document: &T) -> Result<()> {
        let Some(name) = document_name(name) else {
            return Err(anyhow!("a {} needs a name", self.noun));
        };
        let path = self.path(base, &name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        write_atomic(&path, &serde_json::to_vec_pretty(document)?)
    }

    /// Remove one document. The name is checked first, so a stray one can never point out of the library.
    pub fn delete(&self, base: &Path, name: &str) -> Result<()> {
        let Some(name) = document_name(name) else {
            return Err(anyhow!("that is not a {} name", self.noun));
        };
        let path = self.path(base, &name);
        std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))
    }

    /// The name, or the first `X (2)`, `X (3)` and so on that is free here: a save or an import never destroys a document by
    /// being given its name.
    pub fn free_name(&self, base: &Path, wanted: &str) -> String {
        free_name(wanted, |name| self.path(base, name).exists())
    }
}

/// Every song already saved, sorted so the card's list does not jump about.
pub fn list_songs(dir: &Path) -> Vec<String> {
    Library::SONGS.list(dir)
}

/// Write a named song. Same format as the session file, so reading one is the same read, and the file names itself: `song` is
/// what a launch seeds the session's file from, so a copy must not carry the name of the song it was copied from.
pub fn save_song(dir: &Path, name: &str, state: &SavedState) -> Result<()> {
    let mut state = state.clone();
    // Stamped here rather than by the caller, so what a file says its name is cannot drift from the file it is in. A name that
    // is not a file name is `Library::save`'s to refuse, so the stamp is the validated name or nothing is written at all.
    state.song = document_name(name);
    Library::SONGS.save(dir, name, &state)
}

/// Read a named song back and sanitise it like the session file.
pub fn load_song(dir: &Path, name: &str) -> Result<SavedState> {
    let path = Library::SONGS.path(dir, name);
    let bytes = Library::SONGS.bytes(dir, name)?;
    let mut state = load_document(&bytes, &path).map_err(anyhow::Error::new)?;
    // A song is a save file like any other, and it may be hand-edited: sanitise before anyone reads its bank.
    sanitize(&mut state);
    Ok(state)
}

/// Remove a saved song. The name is validated first, so a stray one can never point out of the songs directory.
pub fn delete_song(dir: &Path, name: &str) -> Result<()> {
    Library::SONGS.delete(dir, name)
}

// A song is never renamed in the app: a save under a new name writes a new file, and the file manager can move files.

/// Where a save should land: the file the session is on, or a new one under a typed name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveTarget {
    /// Overwrite the song the session came from.
    InPlace(String),
    /// Write a new song under this name, leaving the old file where it is.
    NewFile(String),
}

/// Decide where a save goes. A typed name equal to the session's song means "keep it current"; anything else is a new
/// file, so a save never silently moves a song. A blank name keeps the current one; blank with nothing open saves nothing.
pub fn save_target(current: Option<&str>, typed: &str) -> Option<SaveTarget> {
    let typed = document_name(typed);
    match (current, typed) {
        (Some(current), Some(typed)) if current == typed => Some(SaveTarget::InPlace(typed)),
        (_, Some(typed)) => Some(SaveTarget::NewFile(typed)),
        (Some(current), None) => Some(SaveTarget::InPlace(current.to_string())),
        (None, None) => None,
    }
}

/// Write the session to a path the player chose. The bytes are the library's own format, so an export can be dropped
/// straight into `songs/` and will load there.
pub fn export_song(to: &Path, state: &SavedState) -> Result<()> {
    if let Some(parent) = to.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        return Err(anyhow!("there is no folder at {}", parent.display()));
    }
    write_atomic(to, &serde_json::to_vec_pretty(state)?)
        .with_context(|| format!("writing {}", to.display()))
}

/// Copy a song from a path the player chose into the library, and answer the name it landed under.
///
/// A song is a save file like any other and may be hand-edited, so it is sanitised before it is written; a
/// file that is not a song is refused before anything touches the library.
pub fn import_song(from: &Path, dir: &Path) -> Result<String> {
    let bytes = std::fs::read(from).with_context(|| format!("reading {}", from.display()))?;
    let mut state = load_document(&bytes, from).map_err(anyhow::Error::new)?;
    sanitize(&mut state);

    let stem = from
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let wanted = document_name(&stem).unwrap_or_else(|| "Imported song".to_string());
    let name = free_song_name(dir, &wanted);
    save_song(dir, &name, &state)?;
    Ok(name)
}

/// Where a player's pattern banks live: one file each, under the data directory, beside `songs/` and `kits/`.
pub const BANKS_DIR: &str = "banks";

/// A pattern bank as a document of its own: its sixty-four patterns, the machine it was written from, and the version this
/// build writes.
///
/// `kind` is the caption (`DeviceKind::name()`) rather than an index, for the same reason a saved device's is: a reader of the
/// file can see which machine it belongs to. A step carries **both** machines' fields, so a bank is never *wrong* on the other
/// face — it is silent, which is worse than wrong because nothing would say why — and that is why a mismatch is a warning and
/// not a refusal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BankDocument {
    /// The format this file was written in: `SAVE_VERSION`, because a bank is a second **kind** of saved document and not a
    /// second version.
    #[serde(default)]
    pub version: u32,
    pub kind: String,
    pub bank: PatternBank,
    #[serde(default)]
    pub clip_automation: Vec<SavedClipEnvelopes>,
}

impl BankDocument {
    /// The bank a device is playing now, stamped with the caption of the machine it is played on. The one place a bank document
    /// is built, so `kind` cannot be forgotten at one call site and written at another.
    pub fn of(
        bank: &PatternBank,
        kind: DeviceKind,
        clip_automation: Vec<SavedClipEnvelopes>,
    ) -> Self {
        Self {
            version: SAVE_VERSION,
            kind: kind.name().to_string(),
            bank: bank.clone(),
            clip_automation,
        }
    }
}

/// Remap a saved bank's clip envelopes onto `destination`'s stable device number.
pub fn clip_envelopes_for_device(
    entries: &[SavedClipEnvelopes],
    destination: usize,
    live_numbers: &[usize],
) -> std::collections::BTreeMap<usize, Vec<crate::automation::ClipEnvelope>> {
    let mut map = std::collections::BTreeMap::new();
    for entry in entries {
        let slot = usize::from(entry.slot);
        if slot >= acid_core::bank::TOTAL_PATTERNS {
            continue;
        }
        let mut envelopes = entry.envelopes.clone();
        for envelope in &mut envelopes {
            envelope.target = envelope
                .target
                .with_device(destination)
                .unwrap_or(crate::automation::AutomationTarget::Unknown);
        }
        crate::automation::sanitize_envelopes(&mut envelopes, destination, live_numbers);
        if !envelopes.is_empty() {
            map.insert(slot, envelopes);
        }
    }
    map
}

/// The file a named bank lives in. [`Library`] owns the pattern; what is left here is which library.
pub fn bank_path(dir: &Path, name: &str) -> PathBuf {
    Library::BANKS.path(dir, name)
}

/// Every bank already saved, sorted so the card's list does not jump about.
pub fn list_banks(dir: &Path) -> Vec<String> {
    Library::BANKS.list(dir)
}

/// Write a named bank, through the same `.tmp` and rename every other document goes through.
pub fn save_bank(dir: &Path, name: &str, document: &BankDocument) -> Result<()> {
    Library::BANKS.save(dir, name, document)
}

/// Read a named bank back. The patterns are repaired the way a song's bank is — a hand-edited file can hold fewer than the box
/// has, and every accessor assumes the full catalogue.
pub fn load_bank(dir: &Path, name: &str) -> Result<BankDocument> {
    // `Library::load` does not compare versions, and a bank has never refused one: a bank written by a newer build reads here,
    // its patterns repaired and its number restamped. That is the rule this reader has, and it is kept deliberately — see the
    // Progress for step 7.
    let mut document: BankDocument = Library::BANKS.load(dir, name)?;
    document.bank.normalise();
    document
        .clip_automation
        .retain(|entry| usize::from(entry.slot) < acid_core::bank::TOTAL_PATTERNS);
    document.clip_automation.sort_by_key(|entry| entry.slot);
    document.clip_automation.dedup_by_key(|entry| entry.slot);
    for entry in &mut document.clip_automation {
        crate::automation::sanitize_envelopes_for_bank(&mut entry.envelopes);
    }
    document.version = SAVE_VERSION;
    Ok(document)
}

/// What the status line says when a bank was written on a machine other than the one on the panel, or `None` when they agree.
///
/// A mismatch is a **warning, never a refusal**: a step carries both machines' fields, so a drum bank loads on a 303 and plays
/// nothing — worse than wrong, because nothing would say why. An unknown caption gets a line too, naming the caption it read,
/// because a file from a machine this build does not have is exactly what the caption is for.
pub fn bank_kind_notice(written: &str, playing: DeviceKind) -> Option<String> {
    match DeviceKind::from_name(written) {
        Some(kind) if kind == playing => None,
        Some(kind) => Some(format!(
            "a {} bank on a {} device: its patterns are there and may play nothing",
            kind.name(),
            playing.name()
        )),
        None => Some(format!(
            "a bank written on {written}, which this build does not know: its patterns are there and may play nothing"
        )),
    }
}

/// Remove a saved bank. The name is validated first, so a stray one can never point out of the banks directory.
pub fn delete_bank(dir: &Path, name: &str) -> Result<()> {
    Library::BANKS.delete(dir, name)
}

/// The name, or the first `X (2)`, `X (3)`, and so on that is free: a bank save never destroys another bank by being given its
/// name, which is the rule `import_song` has and the reason both go through `free_name`.
pub fn free_bank_name(dir: &Path, wanted: &str) -> String {
    Library::BANKS.free_name(dir, wanted)
}

/// The name, or the first `X (2)`, `X (3)`, and so on that is free: a save or an import never overwrites a song nobody
/// opened. Public because `SAVE`, `SAVE A COPY` and `IMPORT` all land the same way, and one copy of this rule is enough.
pub fn free_song_name(dir: &Path, wanted: &str) -> String {
    Library::SONGS.free_name(dir, wanted)
}

/// The name, or the first `X (2)`, `X (3)` and so on that `taken` answers free.
///
/// One rule with four callers: a song (a file in `songs/`), a bank (a file in `banks/`), a kit (a folder in `kits/`), and the
/// copy an edit of a factory kit makes, which is a name the panel holds in memory before anything is written. A second
/// implementation of this, or of the name rule it starts from, is the hand-kept second list this project has paid for twice.
pub fn free_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    let wanted = document_name(wanted).unwrap_or_else(|| "Untitled".to_string());
    distinct_name(&wanted, taken)
}

/// `wanted`, or the first `wanted (2)`, `wanted (3)` … that `taken` answers free.
///
/// The rule for telling two names of a kind apart, in one place: a device in a rack (`Rack::rename` and `sanitize`), a song
/// file, a kit folder, and the copy an edit of a factory kit makes. `free_name` puts a file name's validation in front of it
/// and is the only caller that needs to; a device's name is not a file name, so it comes here directly.
pub fn distinct_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    numbered_name(
        wanted,
        |copy| format!(" ({copy})"),
        |stem| format!("{stem} (copy)"),
        &taken,
    )
}

/// The numbering loop [`distinct_name`] uses: `wanted` or the first numbered neighbour the caller's suffix builds
/// that `taken` answers free, with the suffix's room taken off the stem so the result stays a valid name.
fn numbered_name(
    wanted: &str,
    suffix: impl Fn(usize) -> String,
    fallback: impl Fn(&str) -> String,
    taken: impl Fn(&str) -> bool,
) -> String {
    let wanted = match wanted.trim() {
        "" => "Untitled",
        trimmed => trimmed,
    };
    if !taken(wanted) {
        return wanted.to_string();
    }
    for copy in 2..1000 {
        let suffix = suffix(copy);
        // The suffix must not push the name past what a name may be, or the free name could not be saved at all.
        let room = 48usize.saturating_sub(suffix.chars().count());
        let stem: String = wanted.chars().take(room).collect();
        let candidate = format!("{stem}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    fallback(wanted)
}

/// Where the player's racks live: one file each, beside `songs/`, `banks/` and `kits/`.
pub const RACKS_DIR: &str = "racks";

/// A rack as a document of its own: every machine, and nothing about the song it was built in.
///
/// There is no `bpm` here, and that is the point: tempo is the song's, one cell every machine shares, and a preset that
/// carried its own would retune whatever session it was recalled into. There is no `song` and no panel state either — a
/// rack file is the machines, and a `SavedState` under another name is a session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RackDocument {
    /// The format this file was written in: `SAVE_VERSION`, because a rack is a third **kind** of saved document and not a
    /// third version.
    #[serde(default)]
    pub version: u32,
    pub devices: Vec<SavedDevice>,
    /// The rack's own mix — the master fader and the shared reverb. A rack file is a console's worth of positions, so it carries
    /// the same two mixes a song does; absent means the defaults, which is where a rack saved before the mixer opens.
    #[serde(default)]
    pub global: GlobalMix,
    /// The rack-level performance map, so a recalled rack keeps its controller layout.
    #[serde(default)]
    pub performance: SavedPerformance,
}

impl RackDocument {
    /// The rack as it stands. `rack_to_saved` merges each device's live pattern and runs `sanitize`, so a rack written by
    /// this build and one arriving have passed the same gate; its tempo is dropped here, because a rack document has none.
    pub fn of(rack: &Rack) -> Self {
        // One pass, one document: `rack_to_saved` reads every device's mix and the rack's own, so the two halves cannot be
        // taken from different moments.
        let saved = rack_to_saved(rack);
        Self {
            version: SAVE_VERSION,
            // Rack recall's pinned rule is that nothing is muted: a rack document writes the field false.
            devices: saved
                .devices
                .into_iter()
                .map(|mut device| {
                    device.muted = false;
                    device
                })
                .collect(),
            global: saved.global,
            performance: saved.performance,
        }
    }

    /// The state a rack load's rack half takes: the machines, the rack's mix and the performance map. The `bpm` left in it
    /// is nobody's — `Rack::replace_devices_from` does not read it.
    pub fn into_saved(&self) -> SavedState {
        // A rack recall starts every machine unmuted, so the field is cleared before `sanitize` and the pour.
        let mut devices = self.devices.clone();
        for device in &mut devices {
            device.muted = false;
        }
        let mut state = SavedState {
            devices,
            // The rack's mix travels with it: a load that forgot the master would reopen every rack at unity.
            global: self.global.clone(),
            performance: self.performance.clone(),
            ..SavedState::default()
        };
        sanitize(&mut state);
        state
    }
}

/// The file a named rack lives in. [`Library`] owns the pattern; what is left here is which library.
pub fn rack_path(dir: &Path, name: &str) -> PathBuf {
    Library::RACKS.path(dir, name)
}

/// Every rack already saved, sorted so the card's list does not jump about.
pub fn list_racks(dir: &Path) -> Vec<String> {
    Library::RACKS.list(dir)
}

/// Write a named rack, through the same `.tmp` and rename every other document goes through.
pub fn save_rack(dir: &Path, name: &str, document: &RackDocument) -> Result<()> {
    Library::RACKS.save(dir, name, document)
}

/// Read a named rack back. The machines are repaired when they reach `into_saved`'s `sanitize`, which is the pass a song
/// takes — a hand-edited rack opens playable rather than refused.
pub fn load_rack(dir: &Path, name: &str) -> std::result::Result<RackDocument, LoadError> {
    let path = Library::RACKS.path(dir, name);
    let bytes = Library::RACKS.bytes(dir, name).map_err(LoadError::Other)?;
    checked_version(&bytes, &path)?;
    let mut document: RackDocument = serde_json::from_slice(&bytes)
        .with_context(|| format!("parsing {}", path.display()))
        .map_err(LoadError::Other)?;
    document.version = SAVE_VERSION;
    Ok(document)
}

/// Remove a saved rack. The name is validated first, so a stray one can never point out of the racks directory.
pub fn delete_rack(dir: &Path, name: &str) -> Result<()> {
    Library::RACKS.delete(dir, name)
}

/// The name, or the first `X (2)`, `X (3)` and so on that is free: a rack save never destroys a rack by being given its name.
pub fn free_rack_name(dir: &Path, wanted: &str) -> String {
    Library::RACKS.free_name(dir, wanted)
}

/// Where the player's kits live: one folder each, under the data directory. Kept beside [`SONGS_DIR`] because a kit and a
/// song are the same kind of thing to a player — something on disk with a name.
pub const KITS_DIR: &str = "kits";

/// The document inside a kit's folder.
const KIT_FILE: &str = "kit.json";

/// Where kits live for this run: `<data>/kits`.
pub fn kits_dir() -> PathBuf {
    data_dir().join(KITS_DIR)
}

/// Where the player's own sampler patches live: one folder each under a device-kind subfolder (`SAMPLER` or `POLYSAMPLER`,
/// named by `DeviceKind::patch_folder`), beside the kits and for the same reason — a patch is something on disk with a
/// name, not a field in a document. `patches/` is the root `patch_library` resolves and migrates against; older flat
/// `patches/<PATCH>/` folders still there are migrated into the kind folders.
pub const PATCHES_DIR: &str = "patches";

/// Where patches live for this run: `<data>/patches`, the root of the per-kind folders.
pub fn patches_dir() -> PathBuf {
    data_dir().join(PATCHES_DIR)
}

/// A kit's name, by the rule a song's name uses.
///
/// A name is typed into a panel and becomes a folder, so it has to be a name and never a path. This is deliberately the same
/// function rather than a second rule with its own list of forbidden characters: the two would drift, and the drift would be
/// a way out of `kits/`.
pub fn kit_name(typed: &str) -> Option<String> {
    document_name(typed)
}

/// The folder a kit of this name lives in.
pub fn kit_folder(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

/// The name a kit should land under: the one asked for, or the first `X (2)` free of both the player's folders and the names
/// that are reserved — the factory kits that ship, because a player's folder called `808` would shadow the kit that ships,
/// and `Init`,
/// because a kit of that name would be forgotten on the next save.
pub fn free_kit_name(dir: &Path, wanted: &str) -> String {
    free_name(wanted, |name| {
        crate::kits::is_reserved(name) || kit_folder(dir, name).exists()
    })
}

/// One voice of a kit, as its document stores it.
///
/// The playable fields are in [`KitVoice`](acid_core::drums::KitVoice)'s order and then the three provenance fields: `file`
/// is the WAV's name in the kit's folder, `source` and `credit` say where the sample came from. The order is the document's
/// contract, like [`SavedState`]'s — a rename or a reorder is a migration.
///
/// `group` is the one field an older document may omit: `None` means it predates groups, and the reader resolves it through
/// the legacy hat choke. The writer always writes `Some(...)`, so the JSON carries a plain integer.
///
/// `file` empty means the voice has no sample, which is a silent voice and not a missing file. `filter` is the catalogue
/// index of a [`FilterKind`](acid_core::drums::FilterKind), the way [`Knobs::waveform`] is a waveform's index: the file
/// stores the position in a catalogue whose order the code owns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KitVoiceDoc {
    pub tune: f32,
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain: f32,
    pub release_ms: f32,
    pub filter: u8,
    pub cutoff: f32,
    pub resonance: f32,
    pub mute: bool,
    #[serde(default)]
    pub group: Option<u8>,
    pub file: String,
    pub source: String,
    pub credit: String,
}

/// A kit's document: `<data>/kits/<name>/kit.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KitDocument {
    /// The kit's name. It is written for a human reading the folder, and it never overrides the folder's name: the folder
    /// is what the browser lists, so a hand-edited name here must not rename a kit out from under the list.
    pub name: String,
    pub voices: [KitVoiceDoc; Drum::ALL.len()],
}

/// Why a kit would not load or would not save.
/// Every variant's [`Display`](std::fmt::Display) is a sentence the status line can print as it stands, naming the voice and
/// the file where there is one: a kit is a folder a player can own, damage and hand to a friend, so "this did not work" is
/// never the whole answer.
///
/// The two variants that carry a `std::io::ErrorKind` keep it for a caller that wants to tell "no permission" from "no space";
/// the sentence a player reads does not spell it, because an `ErrorKind`'s own words are for a programmer.
#[derive(Clone, Debug, PartialEq)]
pub enum KitError {
    /// There is no `kit.json` in the folder.
    NoDocument,
    /// There is one and it is not a kit this build can read.
    UnreadableDocument,
    /// The name is not a name, or it is one of the factory kits' and those are read-only.
    BadName,
    /// The folder could not be written.
    Write(std::io::ErrorKind),
    /// The document names a file that is not in the folder.
    Missing { voice: Drum, file: String },
    /// The file is there and could not be read off the disk.
    Unreadable {
        voice: Drum,
        file: String,
        kind: std::io::ErrorKind,
    },
    /// The file is there and is not a WAV this build reads. The decoder's own words, so a bad sample has one vocabulary.
    Undecodable {
        voice: Drum,
        file: String,
        error: crate::wav::WavError,
    },
    /// The document names something that is not a file name — a path, or a blank.
    NotAName { voice: Drum, file: String },
}

impl fmt::Display for KitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDocument => f.write_str("no kit document in that folder"),
            Self::UnreadableDocument => f.write_str("the kit's document will not read"),
            Self::BadName => f.write_str("that is not a name a kit can have"),
            Self::Write(_) => f.write_str("the kit could not be written"),
            Self::Missing { voice, file } => write!(f, "{}: {file} is missing", voice.label()),
            Self::Unreadable { voice, file, .. } => {
                write!(f, "{}: {file} could not be read", voice.label())
            }
            Self::Undecodable { voice, file, error } => {
                write!(f, "{}: {file} - {error}", voice.label())
            }
            Self::NotAName { voice, file } => {
                write!(f, "{}: {file:?} is not a file name", voice.label())
            }
        }
    }
}

impl std::error::Error for KitError {}

/// A kit that loaded, and the voices that did not.
///
/// A kit is sixteen files, and one of them being gone must not cost the player the other fifteen (Review Focus 2): what is
/// wrong arrives here as a [`KitError`] per voice, for the panel to say in a notice, while the kit itself is the one the
/// files that are there describe.
#[derive(Clone, Debug)]
pub struct LoadedKit {
    pub kit: Kit,
    pub problems: Vec<KitError>,
}

/// A kit that was copied into the library, and the voices that did not come with it.
///
/// An import is the one moment a player is holding a folder from somewhere else, so a kit with a broken voice lands anyway and
/// says which file to replace: refusing it whole would leave them nothing to fix, and a kit that is fifteen-sixteenths right is
/// worth more than no kit. `problems` is the same vocabulary [`LoadedKit`] uses, one entry per voice.
#[derive(Clone, Debug)]
pub struct ImportedKit {
    /// The folder the copy landed in, which is `<dir>/<name>` and never an existing one.
    pub folder: PathBuf,
    /// The name it landed under — the one asked for, or the first free `X (2)`.
    pub name: String,
    /// The voices that are silent in the copy, each naming the file to put in the folder.
    pub problems: Vec<KitError>,
}

/// Where one voice's sample came from, kept when a kit is written again so a save cannot forget a licence.
type Provenance = (String, String);

/// Write one kit folder: the document, and one WAV per voice that has a sample.
fn write_folder(
    folder: &Path,
    name: &str,
    kit: &Kit,
    carried: [Provenance; Drum::ALL.len()],
    named: [Option<String>; Drum::ALL.len()],
    rate: f32,
) -> Result<(), KitError> {
    std::fs::create_dir_all(folder).map_err(|error| KitError::Write(error.kind()))?;

    let mut voices: [KitVoiceDoc; Drum::ALL.len()] = std::array::from_fn(|slot| KitVoiceDoc {
        tune: kit.voices[slot].tune,
        attack_ms: kit.voices[slot].attack_ms,
        decay_ms: kit.voices[slot].decay_ms,
        sustain: kit.voices[slot].sustain,
        release_ms: kit.voices[slot].release_ms,
        filter: kit.voices[slot].filter.index() as u8,
        cutoff: kit.voices[slot].cutoff,
        resonance: kit.voices[slot].resonance,
        mute: kit.voices[slot].mute,
        group: Some(kit.voices[slot].group),
        file: String::new(),
        source: carried[slot].0.clone(),
        credit: carried[slot].1.clone(),
    });

    for drum in Drum::ALL {
        let voice = &kit.voices[drum.index()];
        if voice.sample.is_empty() {
            // A silent voice writes no file — but it may still be *named*, and one case needs that: the copy an import makes of
            // a kit whose KICK.wav was broken. A document that names the file is a kit with a hole a player can fill, and the
            // notice says which file; a document that names nothing is a kit whose voice is simply silent for ever.
            if let Some(file) = &named[drum.index()] {
                voices[drum.index()].file = file.clone();
            }
            continue;
        }
        let file = format!("{}.wav", drum.label());
        write_file(
            &folder.join(&file),
            &crate::wav::encode(&voice.sample, rate),
        )?;
        voices[drum.index()].file = file;
    }

    // A file this write did not name is a WAV the document does not reference any more, and the folder should not keep it: the
    // kit would carry a stale sample a player could hear by re-adding the name by hand. Only the names this module writes are
    // ever removed, so nothing else in the folder is touched.
    for drum in Drum::ALL {
        if voices[drum.index()].file.is_empty() {
            let stale = folder.join(format!("{}.wav", drum.label()));
            if stale.is_file() {
                std::fs::remove_file(&stale).map_err(|error| KitError::Write(error.kind()))?;
            }
        }
    }

    let document = KitDocument {
        name: name.to_string(),
        voices,
    };
    let json = serde_json::to_vec_pretty(&document)
        .map_err(|_| KitError::Write(std::io::ErrorKind::InvalidData))?;
    write_file(&folder.join(KIT_FILE), &json)
}

/// Read a kit's document, or say which of the two ways it is not there.
fn read_document(folder: &Path) -> Result<KitDocument, KitError> {
    match std::fs::read(folder.join(KIT_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| KitError::UnreadableDocument),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(KitError::NoDocument),
        Err(_) => Err(KitError::UnreadableDocument),
    }
}

/// Read the kit in `folder`, decoding every voice at `rate`.
fn read_kit(folder: &Path, name: &str, rate: f32) -> Result<LoadedKit, KitError> {
    let document = read_document(folder)?;
    let mut kit = default_kit();
    // The folder names the kit, not the document: the browser lists folders, so a hand-edited name must not disagree with
    // the list the player picked from.
    kit.name = name.to_string();
    let mut problems = Vec::new();

    for drum in Drum::ALL {
        let entry = &document.voices[drum.index()];
        let voice = &mut kit.voices[drum.index()];
        // Everything a hand-edited document could get wrong is clamped, so an edited kit cannot build a voice the panel has
        // no way to draw and the engine no way to play.
        voice.tune = entry.tune.clamp(-12.0, 12.0);
        voice.attack_ms = entry.attack_ms.clamp(0.0, 10_000.0);
        voice.decay_ms = entry.decay_ms.clamp(0.0, 10_000.0);
        voice.sustain = entry.sustain.clamp(0.0, 1.0);
        voice.release_ms = entry.release_ms.clamp(0.0, 10_000.0);
        voice.filter = FilterKind::ALL[(entry.filter as usize).min(FilterKind::ALL.len() - 1)];
        voice.cutoff = entry.cutoff.clamp(0.0, 1.0);
        voice.resonance = entry.resonance.clamp(0.0, 1.0);
        voice.mute = entry.mute;
        voice.group = entry
            .group
            .map(|group| group.min(MAX_GROUP))
            .unwrap_or_else(|| legacy_group(drum));

        if entry.file.is_empty() {
            continue;
        }
        let Some(file) = document_name(&entry.file) else {
            problems.push(KitError::NotAName {
                voice: drum,
                file: entry.file.clone(),
            });
            continue;
        };
        match std::fs::read(folder.join(&file)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                problems.push(KitError::Missing { voice: drum, file });
            }
            Err(error) => problems.push(KitError::Unreadable {
                voice: drum,
                file,
                kind: error.kind(),
            }),
            // The decoder is handed the rate the engine is running at, never a default: a kit decoded at the wrong rate
            // plays every voice at the wrong pitch (trap 1). Task 8 owns reloading when the rate changes.
            Ok(bytes) => match crate::wav::decode(&bytes, rate) {
                Ok(samples) => voice.sample = samples,
                Err(error) => problems.push(KitError::Undecodable {
                    voice: drum,
                    file,
                    error,
                }),
            },
        }
    }

    Ok(LoadedKit { kit, problems })
}

/// The group a document written before groups existed implies: the closed hat chokes the open hat, and every other voice
/// is ungrouped. Written out in full so adding a [`Drum`] variant has to decide which side of that rule it falls on.
fn legacy_group(drum: Drum) -> u8 {
    match drum {
        Drum::ClosedHat | Drum::OpenHat => 1,
        Drum::Kick
        | Drum::Snare
        | Drum::Rim
        | Drum::Clap
        | Drum::LowTom
        | Drum::MidTom
        | Drum::HighTom
        | Drum::Crash
        | Drum::Ride
        | Drum::Cowbell
        | Drum::LowConga
        | Drum::HighConga
        | Drum::Clave
        | Drum::Shaker => 0,
    }
}

/// Write a kit into `<dir>/<kit.name>/`: one WAV per voice that has a sample, beside a `kit.json`.
///
/// A save writes in place — the folder is the kit — so which name a *new* kit takes is decided before this is called, by
/// [`free_kit_name`] or by the panel's own copy rule. A factory kit's name is refused: those are compiled in, and a folder
/// under one of their names would shadow the kit that ships.
///
/// `rate` is the rate the kit's samples are held at: a WAV records its own rate, and a kit written at a rate nobody is
/// running would come back at the wrong pitch.
///
/// Provenance the folder already held is carried over, per voice, when the file it describes is the file being written: the
/// player editing a decay must not erase where the sample came from.
pub fn save_kit(kit: &Kit, dir: &Path, rate: f32) -> Result<PathBuf, KitError> {
    let Some(name) = kit_name(&kit.name) else {
        return Err(KitError::BadName);
    };
    if crate::kits::is_reserved(&name) {
        return Err(KitError::BadName);
    }
    let folder = kit_folder(dir, &name);
    let before = read_document(&folder).ok();
    // What the folder already knew, kept per voice: where a sample came from, and — for a voice that has no sample now — the
    // file the document names, so a save cannot turn a kit with one missing WAV into a kit that has forgotten it ever had one.
    let carried: [Provenance; Drum::ALL.len()] = std::array::from_fn(|slot| {
        let Some(document) = &before else {
            return (String::new(), String::new());
        };
        let entry = &document.voices[slot];
        if entry.file != format!("{}.wav", Drum::ALL[slot].label()) {
            return (String::new(), String::new());
        }
        (entry.source.clone(), entry.credit.clone())
    });
    let named: [Option<String>; Drum::ALL.len()] = std::array::from_fn(|slot| {
        if !kit.voices[slot].sample.is_empty() {
            return None;
        }
        let document = before.as_ref()?;
        let file = document_name(&document.voices[slot].file)?;
        // The name is kept for every file this build cannot **play back**: gone, unreadable, or not a WAV. That is the hole a
        // notice tells the player to fill — `KICK: KICK.wav is missing` or `KICK: KICK.wav - not a RIFF file` — and keeping the
        // name (and the bytes) is what lets them fill it. Only a sample this build *can* decode is one the player deleted from
        // the kit: then the save deletes its file and the name with it, and the folder stops carrying a stale voice.
        let playable =
            crate::wav::decode(&std::fs::read(folder.join(&file)).unwrap_or_default(), rate)
                .is_ok();
        if playable { None } else { Some(file) }
    });
    write_folder(&folder, &name, kit, carried, named, rate)?;
    Ok(folder)
}

/// Read the kit `name` out of `dir`, decoding every voice at the engine's `rate`.
///
/// A voice whose file is gone, unreadable or not a WAV does not stop the kit loading: it arrives silent and is named in
/// `problems`. What the whole kit refuses is having no document at all, or a name that is a path.
pub fn load_kit(dir: &Path, name: &str, rate: f32) -> Result<LoadedKit, KitError> {
    let Some(name) = kit_name(name) else {
        return Err(KitError::BadName);
    };
    read_kit(&kit_folder(dir, &name), &name, rate)
}

/// Decode one vocoder modulator at the engine's `sample_rate`, whatever container it came in — the `decoder` door the
/// sampler's import uses, so a WAV, MP3, FLAC, OGG or M4A all answer the same mono `Arc<[f32]>`. Nothing here measures a
/// pitch or cuts a zone — the stage-1 sample loops the whole file.
///
/// A file that cannot be read is refused in the decoder's own vocabulary, so the face has one sentence for a bad sample.
pub fn load_vocoder_sample(
    path: &Path,
    sample_rate: f32,
) -> Result<Arc<[f32]>, crate::decoder::DecodeError> {
    let bytes = std::fs::read(path).map_err(|_| crate::decoder::DecodeError::Unknown)?;
    crate::decoder::decode_any(&bytes, sample_rate)
}

/// The folder under the data directory where the vocoder's modulator samples live, one file each — the `fm`, `junior` and
/// `texzy` subdir pattern.
pub const VOCODER_DIR: &str = "vocoder";

/// Where vocoder modulator samples live for this run: `<data>/vocoder`.
pub fn vocoder_samples_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(VOCODER_DIR)
}

/// The file a stored vocoder sample lives in: `<data>/vocoder/<name>.wav`, or `None` when `name` is not a name.
///
/// The check is [`document_name`]'s, the one validator every stored document's name goes through, so a hand-edited
/// document cannot name a path out of the store.
pub fn vocoder_sample_path(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let name = document_name(name)?;
    Some(vocoder_samples_dir(data_dir).join(format!("{name}.wav")))
}

/// Why storing a vocoder sample failed.
#[derive(Debug)]
pub enum VocoderSampleError {
    Read(std::io::Error),
    Name,
    Write(std::io::Error),
}

impl fmt::Display for VocoderSampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "could not read the file: {error}"),
            Self::Name => write!(f, "the file name has no usable sample name"),
            Self::Write(error) => write!(f, "could not save the sample: {error}"),
        }
    }
}

impl std::error::Error for VocoderSampleError {}

/// The name `source` already has in the vocoder sample store, when it is one of the store's own `<name>.wav` files.
///
/// Selecting a sample from `<data>/vocoder` reuses it in place rather than copying it beside itself. A file from
/// anywhere else, or a non-`.wav` file dropped into the folder (which must still land as `<stem>.wav` to resolve
/// through [`vocoder_sample_path`]), returns `None` and is stored.
fn stored_vocoder_sample_name(source: &Path, data_dir: &Path) -> Option<String> {
    let stem = source.file_stem()?.to_str()?;
    let name = document_name(stem)?;
    let expected = vocoder_sample_path(data_dir, &name)?;
    (same_file(source, &expected) && source.is_file()).then_some(name)
}

/// Copy `source` into the vocoder sample store under `name`, and answer the name it landed under. A taken name lands beside
/// it; nothing is overwritten (the `import_*` rule). A source that is already a file in the store is not copied: its
/// existing stored name is answered.
///
/// The bytes are copied verbatim, in whatever container the source came in: [`load_vocoder_sample`] has already decoded
/// them (so the file is readable), and the load sniffs the bytes again rather than trusting the `.wav` name it is stored
/// under. Keeping the source's own bytes lets the load resample to whatever rate the running device plays at.
pub fn store_vocoder_sample(
    source: &Path,
    name: &str,
    data_dir: &Path,
) -> Result<String, VocoderSampleError> {
    if let Some(existing) = stored_vocoder_sample_name(source, data_dir) {
        return Ok(existing);
    }
    let wanted = document_name(name).ok_or(VocoderSampleError::Name)?;
    let bytes = std::fs::read(source).map_err(VocoderSampleError::Read)?;
    let dir = vocoder_samples_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(VocoderSampleError::Write)?;
    let stored = free_name(&wanted, |candidate| {
        vocoder_sample_path(data_dir, candidate).is_some_and(|path| path.exists())
    });
    let path = vocoder_sample_path(data_dir, &stored).expect("a free name is a name");
    write_atomic(&path, &bytes)
        .map_err(|error| VocoderSampleError::Write(std::io::Error::other(error)))?;
    Ok(stored)
}

/// Decode the sample `slot` names from the vocoder store at `rate` and publish it on the slot. `None` when the slot names no
/// sample or it loaded; the notice a missing or unreadable sample deserves otherwise.
///
/// The split is the sampler's `want_patch` shape: a document sets the name on the frame it is poured, and the frame that
/// knows the sample rate is the one that can decode. A name with nothing behind it leaves the slot silent and forgets the
/// name, so the next save writes the silence the player is hearing rather than a reference that will fail again.
pub fn restore_vocoder_sample(slot: &EffectSlot, data_dir: &Path, rate: f32) -> Option<String> {
    let name = slot.sample_name()?;
    if slot.sample().is_some() {
        return None;
    }
    let Some(path) = vocoder_sample_path(data_dir, &name) else {
        slot.set_sample_name(None);
        slot.set_sample(None);
        return Some(format!("vocoder sample {name}: not a usable sample name"));
    };
    match load_vocoder_sample(&path, rate) {
        Ok(sample) => {
            slot.set_sample(Some(sample));
            None
        }
        Err(error) => {
            slot.set_sample_name(None);
            slot.set_sample(None);
            Some(format!("vocoder sample {name}: {error}"))
        }
    }
}

/// The folder under the data directory where the RE-PLAYER's sounds live, one folder each.
pub const SOUNDS_DIR: &str = "sounds";

/// Where stored sounds live for this run: `<data>/sounds`.
pub fn sounds_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(SOUNDS_DIR)
}

/// Where one stored sound's folder sits: `<data>/sounds/<name>`, or `None` when `name` is not a name.
///
/// The check is [`document_name`]'s, the one validator every stored document's name goes through, so a hand-edited
/// document cannot name a path out of the store.
pub fn sound_folder(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let name = document_name(name)?;
    Some(sounds_dir(data_dir).join(name))
}

/// The file a stored sound lives in: `<data>/sounds/<name>/<name>.wav`, or `None` when `name` is not a name.
pub fn sound_path(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let folder = sound_folder(data_dir, name)?;
    let name = document_name(name)?;
    Some(folder.join(format!("{name}.wav")))
}

/// Whether two paths name the same file, following symlinks and relative paths.
fn same_file(one: &Path, other: &Path) -> bool {
    if one == other {
        return true;
    }
    matches!(
        (std::fs::canonicalize(one), std::fs::canonicalize(other)),
        (Ok(one), Ok(other)) if one == other
    )
}

/// Move a legacy flat `<data>/sounds/<name>.wav` into `<data>/sounds/<name>/<name>.wav` when the folder's file does
/// not exist yet, answering whether it moved. A missing legacy file or an already-present new file leaves everything as
/// it is.
fn migrate_legacy_sound(data_dir: &Path, name: &str) -> Result<bool, SoundError> {
    let Some(folder) = sound_folder(data_dir, name) else {
        return Ok(false);
    };
    let Some(path) = sound_path(data_dir, name) else {
        return Ok(false);
    };
    let legacy = sounds_dir(data_dir).join(format!("{name}.wav"));
    if path.exists() || !legacy.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(&folder).map_err(SoundError::Write)?;
    std::fs::rename(&legacy, &path).map_err(SoundError::Write)?;
    Ok(true)
}

/// Why importing or loading a stored sound failed.
#[derive(Debug)]
pub enum SoundError {
    /// The source file could not be read.
    Read(std::io::Error),
    /// The file is not audio this build can decode.
    Decode(crate::decoder::DecodeError),
    /// The wanted name is not a usable file name, or the name asked for is not one.
    Name,
    /// The file decoded to no sound, or to a silent one with no peak to normalise.
    Empty,
    /// The stored WAV could not be written.
    Write(std::io::Error),
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "could not read the file: {error}"),
            Self::Decode(error) => write!(f, "could not decode the sample: {error}"),
            Self::Name => f.write_str("the file name has no usable sample name"),
            Self::Empty => f.write_str("the file holds no sound"),
            Self::Write(error) => write!(f, "could not save the sample: {error}"),
        }
    }
}

impl std::error::Error for SoundError {}

/// Decode a player's whole file — whatever container it came in — raw (no gain applied), write it as a mono 16-bit
/// WAV under `<data>/sounds/<name>/<name>.wav`, and answer the name it landed under and the decoded samples.
///
/// No length cap, trim or shaping: the RE-PLAYER plays the recording whole. A source already at the stored path (new
/// folder or legacy flat) is reused in place, and any legacy flat file under the wanted name is migrated into its
/// folder before the candidate scan. The candidate names `name`, `name-2`, … are then scanned: a stored file with
/// identical encoded bytes is reused, and the first free candidate takes a new folder and WAV written atomically.
/// Nothing is stored but the name — never the source path.
pub fn import_sound(
    source: &Path,
    wanted: &str,
    rate: f32,
    data_dir: &Path,
) -> Result<(String, Arc<[f32]>), SoundError> {
    let wanted = document_name(wanted).ok_or(SoundError::Name)?;
    let bytes = std::fs::read(source).map_err(SoundError::Read)?;
    let decoded = crate::decoder::decode_any_full(&bytes, rate).map_err(SoundError::Decode)?;
    if decoded.is_empty() {
        return Err(SoundError::Empty);
    }
    let samples: Vec<f32> = decoded.to_vec();
    let peak = samples
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if samples.iter().any(|value| !value.is_finite()) || peak <= 0.0 {
        return Err(SoundError::Empty);
    }
    let encoded = crate::wav::encode(&samples, rate);

    let stored_path = sound_path(data_dir, &wanted).ok_or(SoundError::Name)?;
    let legacy = sounds_dir(data_dir).join(format!("{wanted}.wav"));
    if same_file(source, &stored_path) {
        return Ok((wanted, Arc::from(samples)));
    }
    if same_file(source, &legacy) && migrate_legacy_sound(data_dir, &wanted)? {
        return Ok((wanted, Arc::from(samples)));
    }
    migrate_legacy_sound(data_dir, &wanted)?;

    let candidate = store_plain_file(
        &wanted,
        &encoded,
        |name| sound_path(data_dir, name),
        |name, _path| {
            let folder = sound_folder(data_dir, name).ok_or(SoundError::Name)?;
            std::fs::create_dir_all(&folder).map_err(SoundError::Write)
        },
        |_name| false,
    )?;
    Ok((candidate, Arc::from(samples)))
}

/// The `copy`th candidate name in a plain-file store's `name`, `name-2`, `name-3`, … sequence, with the suffix's room
/// taken off the stem so the name stays a valid document name.
fn plain_copy_name(wanted: &str, copy: usize) -> String {
    if copy == 1 {
        return wanted.to_string();
    }
    let suffix = format!("-{copy}");
    let room = 48usize.saturating_sub(suffix.chars().count());
    let stem: String = wanted.chars().take(room).collect();
    format!("{stem}{suffix}")
}

/// Store `encoded` under the first free plain candidate name for `wanted` — `wanted`, `wanted-2`, `wanted-3`, … — and
/// answer the name it landed under.
///
/// A candidate the caller reserves (`taken`) is skipped as if it were on disk: the CHOPPER reserves the factory break
/// names, so a player's break named after one lands beside it and the saved name stays unambiguous. An existing candidate
/// whose bytes already equal `encoded` is reused rather than duplicated; the first free candidate goes through `prepare`
/// (which may create its folder) and is then written atomically. `path_for` maps a candidate name to its stored path.
/// One rule for both plain-name stores — the RE-PLAYER's sounds and the CHOPPER's breaks — so a suffix or length fix
/// cannot drift between them.
fn store_plain_file(
    wanted: &str,
    encoded: &[u8],
    path_for: impl Fn(&str) -> Option<PathBuf>,
    prepare: impl Fn(&str, &Path) -> Result<(), SoundError>,
    taken: impl Fn(&str) -> bool,
) -> Result<String, SoundError> {
    let mut copy = 1usize;
    loop {
        let candidate = plain_copy_name(wanted, copy);
        if taken(&candidate) {
            copy += 1;
            continue;
        }
        let path = path_for(&candidate).ok_or(SoundError::Name)?;
        if path.is_file() {
            if std::fs::read(&path)
                .ok()
                .is_some_and(|bytes| bytes.as_slice() == encoded)
            {
                return Ok(candidate);
            }
            copy += 1;
            continue;
        }
        prepare(&candidate, &path)?;
        write_atomic(&path, encoded)
            .map_err(|error| SoundError::Write(std::io::Error::other(error)))?;
        return Ok(candidate);
    }
}

/// Read and decode a stored sound by name at `rate`, with no length cap. A legacy flat `<data>/sounds/<name>.wav` is
/// migrated into `<data>/sounds/<name>/<name>.wav` before the read.
///
/// A name that is not a name is [`SoundError::Name`] without touching the disk, so a hand-edited document cannot escape
/// the store; a missing file is [`SoundError::Read`] and a file that will not decode is [`SoundError::Decode`].
pub fn load_sound(name: &str, rate: f32, data_dir: &Path) -> Result<Arc<[f32]>, SoundError> {
    let name = document_name(name).ok_or(SoundError::Name)?;
    let path = sound_path(data_dir, &name).ok_or(SoundError::Name)?;
    migrate_legacy_sound(data_dir, &name)?;
    let bytes = std::fs::read(&path).map_err(SoundError::Read)?;
    crate::decoder::decode_any_full(&bytes, rate).map_err(SoundError::Decode)
}

/// Apply `normalise` to the stored sound `name` in place and answer the new samples.
///
/// The sound is loaded through [`load_sound`] (so a legacy flat file migrates first) and the encoded WAV is written back
/// to the same [`sound_path`] atomically: no new folder, name or copy. A silent or zero-peak sound answers
/// [`SoundError::Empty`] and writes nothing.
pub fn normalise_sound(
    name: &str,
    rate: f32,
    data_dir: &Path,
    normalise: Normalise,
) -> Result<Arc<[f32]>, SoundError> {
    let samples = load_sound(name, rate, data_dir)?;
    let mut normalised: Vec<f32> = samples.to_vec();
    if !crate::normalise::apply(&mut normalised, rate, normalise) {
        return Err(SoundError::Empty);
    }
    let path = sound_path(data_dir, name).ok_or(SoundError::Name)?;
    write_atomic(&path, &crate::wav::encode(&normalised, rate))
        .map_err(|error| SoundError::Write(std::io::Error::other(error)))?;
    Ok(Arc::from(normalised))
}

/// Load every RE-PLAYER's wanted sample at `rate`, the frame the stream opens or a document names one. Answers the
/// notices a missing or undecodable sound deserves.
///
/// A missing file publishes the **name with an empty sample**, so the face says `MISSING` and the next save keeps the
/// name the player can repair by putting the file back; the wait is cleared after the attempt either way, so a bad file is
/// not re-read every frame. A device with nothing waiting costs one lock and no I/O.
pub fn fill_replayer_samples(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String> {
    let mut notices = Vec::new();
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::RePlayer => {}
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::Chopper => continue,
        }
        let Some(name) = device.state.want_replayer_sound() else {
            continue;
        };
        device.state.set_want_replayer_sound(None);
        match load_sound(&name, rate, data_dir) {
            Ok(sample) => {
                let duration = sample.len() as f32 / rate;
                device.state.set_replayer_sound(name, sample, duration);
            }
            Err(error) => {
                notices.push(format!("replayer sample {name}: {error}"));
                device
                    .state
                    .set_replayer_sound(name, Arc::from(Vec::new()), 0.0);
            }
        }
    }
    notices
}

/// Re-decode every published RE-PLAYER sound at a new rate. `START` stays in seconds and is clamped to the new duration.
/// Answers the notices a sound that has gone or will not decode deserves, keeping its name and an empty sample.
pub fn republish_replayer_samples(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String> {
    let mut notices = Vec::new();
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::RePlayer => {}
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::Chopper => continue,
        }
        let Some(name) = device
            .state
            .replayer_sound()
            .map(|sound| sound.name.clone())
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        match load_sound(&name, rate, data_dir) {
            Ok(sample) => {
                let duration = sample.len() as f32 / rate;
                device.state.set_replayer_sound(name, sample, duration);
            }
            Err(error) => {
                notices.push(format!("replayer sample {name}: {error}"));
                device
                    .state
                    .set_replayer_sound(name, Arc::from(Vec::new()), 0.0);
            }
        }
    }
    notices
}

/// The folder under the data directory where the CHOPPER's imported breaks live, one flat WAV each.
pub const BREAKS_DIR: &str = "breaks";

/// The shortest bar span the CHOPPER's markers may describe, in seconds: one millisecond, so a dragged or
/// hand-edited pair of markers cannot collapse the span to nothing.
const MIN_BAR_SPAN: f32 = 0.001;

/// Where imported breaks live for this run: `<data>/breaks`.
pub fn breaks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(BREAKS_DIR)
}

/// The file a stored break lives in: `<data>/breaks/<name>.wav`, or `None` when `name` is not a name.
///
/// The check is [`document_name`]'s, the one validator every stored document's name goes through, so a hand-edited
/// document cannot name a path out of the store.
pub fn break_path(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let name = document_name(name)?;
    Some(breaks_dir(data_dir).join(format!("{name}.wav")))
}

/// Clamp a CHOPPER's bar markers into a break of `duration` seconds, keeping the span non-empty.
///
/// Both markers clamp into `0.0..=duration`, and `bar_end > bar_start` holds with at least [`MIN_BAR_SPAN`] of room when
/// the break is long enough. Unlike [`resolve_chopper_markers`], zero is an ordinary END here: this is the live-edit
/// rule, where dragging END to the left edge means the shortest bar rather than the whole sample.
pub fn clamp_chopper_markers(bar_start: f32, bar_end: f32, duration: f32) -> (f32, f32) {
    if duration <= 0.0 || !duration.is_finite() {
        return (0.0, 0.0);
    }
    let start = crate::state::chopper_marker(bar_start).clamp(0.0, duration);
    let end = crate::state::chopper_marker(bar_end).clamp(0.0, duration);
    if end > start {
        return (start, end);
    }
    let span = MIN_BAR_SPAN.min(duration);
    let start = start.min(duration - span).max(0.0);
    (start, start + span)
}

/// Move one CHOPPER bar marker to `seconds`, keeping the other marker where it is and the span non-empty.
///
/// This is the card's live-edit rule: `moving_start` drags `START` up to `END` (minus [`MIN_BAR_SPAN`]) without pushing
/// `END`, and dragging `END` down to `START` (plus [`MIN_BAR_SPAN`]) without pushing `START`; both stay inside the break.
pub fn move_chopper_marker(
    bar_start: f32,
    bar_end: f32,
    moving_start: bool,
    seconds: f32,
    duration: f32,
) -> (f32, f32) {
    if duration <= 0.0 || !duration.is_finite() {
        return (0.0, 0.0);
    }
    let span = MIN_BAR_SPAN.min(duration);
    let (start, end) = resolve_chopper_markers(bar_start, bar_end, duration);
    if moving_start {
        let limit = (end - span).max(0.0);
        let start = crate::state::chopper_marker(seconds).clamp(0.0, limit);
        clamp_chopper_markers(start, end, duration)
    } else {
        let limit = (start + span).min(duration);
        let end = crate::state::chopper_marker(seconds).clamp(limit, duration);
        clamp_chopper_markers(start, end, duration)
    }
}

/// Resolve a CHOPPER's saved bar markers against a break's duration in seconds.
///
/// `bar_end == 0.0` means the whole sample and resolves to `duration`; the pair is then clamped as
/// [`clamp_chopper_markers`] does.
pub fn resolve_chopper_markers(bar_start: f32, bar_end: f32, duration: f32) -> (f32, f32) {
    if duration <= 0.0 || !duration.is_finite() {
        return (0.0, 0.0);
    }
    let end = if bar_end == 0.0 { duration } else { bar_end };
    clamp_chopper_markers(bar_start, end, duration)
}

/// Decode a break's bytes whole — whatever container it came in — to mono at `rate` and normalise the samples to
/// [`CEILING`](crate::normalise::CEILING).
///
/// No length cap: a break is the whole recording, not the sampler's ten-second slice. The one decode-and-normalise rule
/// for a break, shared by the `LOAD` door and a factory bank selection.
pub fn decode_break(bytes: &[u8], rate: f32) -> Result<Vec<f32>, SoundError> {
    let decoded = crate::decoder::decode_any_full(bytes, rate).map_err(SoundError::Decode)?;
    if decoded.is_empty() {
        return Err(SoundError::Empty);
    }
    let mut samples: Vec<f32> = decoded.to_vec();
    if !crate::normalise::apply(&mut samples, rate, Normalise::Standard) {
        return Err(SoundError::Empty);
    }
    Ok(samples)
}

/// Decode a break whole — whatever container it came in — to mono at `rate`, normalise it to
/// [`CEILING`](crate::normalise::CEILING), write it as a 16-bit mono WAV under `<data>/breaks/<name>.wav`, and answer
/// the name it landed under and the normalised samples.
///
/// No length cap: a break is the whole recording, not the sampler's ten-second slice. A source already stored at the
/// wanted path is not overwritten: a break with identical encoded bytes is reused, and the first free `name-2`,
/// `name-3`, … candidate takes a new WAV written atomically. The factory break names are reserved, so a player's break
/// named after one lands beside it. Only the file name is stored, never the source path.
pub fn import_break(
    source: &Path,
    wanted: &str,
    rate: f32,
    data_dir: &Path,
) -> Result<(String, Arc<[f32]>), SoundError> {
    let wanted = document_name(wanted).ok_or(SoundError::Name)?;
    let bytes = std::fs::read(source).map_err(SoundError::Read)?;
    let samples = decode_break(&bytes, rate)?;
    let encoded = crate::wav::encode(&samples, rate);
    std::fs::create_dir_all(breaks_dir(data_dir)).map_err(SoundError::Write)?;
    let candidate = store_plain_file(
        &wanted,
        &encoded,
        |name| break_path(data_dir, name),
        |_name, _path| Ok(()),
        crate::break_banks::is_factory_break_name,
    )?;
    Ok((candidate, Arc::from(samples)))
}

/// Read and decode a break by name at `rate`, whole and with no length cap.
///
/// A factory break name resolves to its bundled bytes and is normalised, so a saved factory break reloads without a
/// copy in the player's store; every other name is the player's WAV under `<data>/breaks/<name>.wav`. A name that is
/// not a name is [`SoundError::Name`] without touching the disk; a missing break is [`SoundError::Read`] and a file
/// that will not decode is [`SoundError::Decode`].
pub fn load_break(name: &str, rate: f32, data_dir: &Path) -> Result<Arc<[f32]>, SoundError> {
    let name = document_name(name).ok_or(SoundError::Name)?;
    if let Some((_, bytes)) = crate::break_banks::find_factory_break(&name) {
        return decode_break(bytes, rate).map(Arc::from);
    }
    let path = break_path(data_dir, &name).ok_or(SoundError::Name)?;
    let bytes = std::fs::read(&path).map_err(SoundError::Read)?;
    crate::decoder::decode_any_full(&bytes, rate).map_err(SoundError::Decode)
}

/// The player's own breaks under `<data>/breaks/`: the WAV stems, sorted, with the factory break names left out so a
/// file dropped in under one can never be listed as a user break.
pub fn list_breaks(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(breaks_dir(data_dir)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("wav"))
        .filter_map(|entry| {
            entry
                .path()
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|name| document_name(name).is_some())
        .filter(|name| !crate::break_banks::is_factory_break_name(name))
        .collect();
    names.sort();
    names
}

/// Load every CHOPPER's wanted break at `rate`, the frame the stream opens or a document names one. Answers the
/// notices a missing or undecodable break deserves.
///
/// A missing file publishes the **name with an empty sample**, so the face says `MISSING` and the next save keeps the
/// name the player can repair by putting the file back; `bar_end == 0.0` resolves to the decoded duration and both
/// markers clamp into the break. The wait is cleared after the attempt either way, so a bad file is not re-read every
/// frame.
pub fn fill_chopper_breaks(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String> {
    let mut notices = Vec::new();
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::Chopper => {}
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => continue,
        }
        let Some(name) = device.state.want_chopper_break() else {
            continue;
        };
        device.state.set_want_chopper_break(None);
        let brk = device.state.chopper_break();
        match load_break(&name, rate, data_dir) {
            Ok(sample) => {
                let duration = sample.len() as f32 / rate;
                let (start, end) = resolve_chopper_markers(brk.bar_start, brk.bar_end, duration);
                device.state.set_chopper_break(name, sample, start, end);
            }
            Err(error) => {
                notices.push(format!("chopper break {name}: {error}"));
                device.state.set_chopper_break(
                    name,
                    Arc::from(Vec::new()),
                    brk.bar_start,
                    brk.bar_end,
                );
            }
        }
    }
    notices
}

/// Re-decode every published CHOPPER break at a new rate. The markers stay in seconds and are re-clamped to the new
/// duration. Answers the notices a break that has gone or will not decode deserves, keeping its name and an empty
/// sample.
pub fn republish_chopper_breaks(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String> {
    let mut notices = Vec::new();
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::Chopper => {}
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => continue,
        }
        let brk = device.state.chopper_break();
        if brk.name.is_empty() {
            continue;
        }
        let name = brk.name.clone();
        match load_break(&name, rate, data_dir) {
            Ok(sample) => {
                let duration = sample.len() as f32 / rate;
                let (start, end) = resolve_chopper_markers(brk.bar_start, brk.bar_end, duration);
                device.state.set_chopper_break(name, sample, start, end);
            }
            Err(error) => {
                notices.push(format!("chopper break {name}: {error}"));
                device.state.set_chopper_break(
                    name,
                    Arc::from(Vec::new()),
                    brk.bar_start,
                    brk.bar_end,
                );
            }
        }
    }
    notices
}

/// Copy a kit folder into the library, and answer where it landed and what is wrong with it.
///
/// The copy is decoded and written again rather than copied byte for byte: a kit handed to the player may be 24-bit, at
/// another rate, or with a file that is not a WAV at all, and the library holds kits this build can play. Provenance travels
/// with it.
///
/// A kit with a broken voice **lands anyway**, with that voice silent and the problem named in `problems`: an import is the
/// moment a player is holding a folder from somewhere else, and refusing it whole would leave them nothing to fix. The voice's
/// slot in the document keeps its file name (`KICK.wav`) even though no file was written for it, so the notice says exactly
/// which file to put in the folder — and the kit's next save writes the rest.
pub fn import_kit(from: &Path, name: &str, dir: &Path, rate: f32) -> Result<ImportedKit, KitError> {
    let source = read_kit(from, name, rate)?;
    // A document that names something which is not a file name is the one problem an import cannot make repairable: there is
    // no file the player could put in the folder, and the name cannot be written into the copy's document either. That is a
    // broken document, not a broken sample, and it is refused whole — with the decoder's sentence naming the entry.
    if let Some(problem) = source
        .problems
        .iter()
        .find(|problem| matches!(problem, KitError::NotAName { .. }))
    {
        return Err(problem.clone());
    }
    let wanted = kit_name(name).unwrap_or_else(|| "Imported kit".to_string());
    let landed = free_kit_name(dir, &wanted);

    let document = read_document(from)?;
    let carried: [Provenance; Drum::ALL.len()] = std::array::from_fn(|slot| {
        (
            document.voices[slot].source.clone(),
            document.voices[slot].credit.clone(),
        )
    });
    // A voice that did not decode keeps the file name the source document gave it, so the copy is a kit *with a hole* rather
    // than a kit that never had the voice — and dropping the right WAV into that name is the whole repair.
    let named: [Option<String>; Drum::ALL.len()] = std::array::from_fn(|slot| {
        if !source.kit.voices[slot].sample.is_empty() {
            return None;
        }
        document_name(&document.voices[slot].file)
    });
    let folder = kit_folder(dir, &landed);
    write_folder(&folder, &landed, &source.kit, carried, named, rate)?;
    Ok(ImportedKit {
        folder,
        name: landed,
        problems: source.problems,
    })
}

/// Every kit on offer: the factory kits' names first, then the player's folders, each sorted.
///
/// A first run has no `kits/` directory at all — `TAKKA_ACID_DATA_DIR` on a fresh path is how the guide's screenshots are
/// taken — and that is the factory kits, not an error. A plain file in the directory is not a kit: the folder with a
/// document in it is.
pub fn kit_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = crate::kits::factory_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    names.sort();
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut player: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().join(KIT_FILE).is_file())
            .filter_map(|entry| kit_name(&entry.file_name().to_string_lossy()))
            .filter(|name| !crate::kits::is_reserved(name))
            .collect();
        player.sort();
        player.dedup();
        names.extend(player);
    }
    names
}

/// Write a kit file through a `.tmp` and a rename, so a crash mid-kit cannot leave half a voice on disk.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), KitError> {
    write_through(path, bytes).map_err(|error| KitError::Write(error.kind()))
}

/// A brand-new song: the starter phrase in the first pattern, every other pattern empty, knobs and tempo at their
/// defaults — so a new song sounds like the panel intends before a hand touches it.
pub fn new_song() -> SavedState {
    let mut bank = PatternBank::new_empty();
    bank.replace(0, acid_core::factory::starter());
    let mut state = SavedState::default();
    state.devices[0].bank = bank;
    state
}
/// How long the panel may stay dirty before it is written.
pub const AUTOSAVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// Debounces saves: the first change saves at once, later ones wait for the interval.
#[derive(Debug)]
pub struct Autosave {
    last_save: Option<std::time::Instant>,
}

impl Default for Autosave {
    fn default() -> Self {
        Self::new()
    }
}

impl Autosave {
    pub fn new() -> Self {
        Self { last_save: None }
    }

    /// True when there are unsaved changes and either nothing has been saved yet or the interval has
    /// passed. Recording the save time here keeps every caller from having to.
    pub fn should_save(&mut self, dirty: bool, now: std::time::Instant) -> bool {
        if !dirty {
            return false;
        }
        let due = match self.last_save {
            None => true,
            Some(last) => now.duration_since(last) >= AUTOSAVE_INTERVAL,
        };
        if due {
            self.last_save = Some(now);
        }
        due
    }
}

/// What the status line says when a launch refused a newer document: the version it named, and the promise that the file
/// is still there. A notice, not a dialog — nothing this app says needs dismissing (`AGENTS.md`).
pub fn refusal_notice(version: u32) -> String {
    format!(
        "session file is version {version}; this build reads {SAVE_VERSION} - opened the starter, file untouched"
    )
}

/// One imported DX7 SysEx bank as stored under `<data>/fm/<name>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedFmBank {
    pub name: String,
    pub voices: Vec<PackedVoice>,
}

/// Why importing a `.syx` file failed.
#[derive(Debug)]
pub enum FmImportError {
    Read(std::io::Error),
    Parsed(acid_core::fm::SysexError),
    Name,
    Write(std::io::Error),
}

impl std::fmt::Display for FmImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FmImportError::Read(error) => write!(f, "could not read the file: {error}"),
            FmImportError::Parsed(error) => write!(f, "{error}"),
            FmImportError::Name => write!(f, "the file name has no usable bank name"),
            FmImportError::Write(error) => write!(f, "could not save the imported bank: {error}"),
        }
    }
}
impl std::error::Error for FmImportError {}

/// The directory imported FM banks live in.
pub fn fm_banks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("fm")
}

fn unique_fm_bank_name(dir: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_string();
    let mut number = 2usize;
    while dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{wanted} {number}");
        number += 1;
    }
    candidate
}

/// Import a DX7 `.syx` file into the user FM bank folder.
pub fn import_fm_sysex(data_dir: &Path, source: &Path) -> Result<SavedFmBank, FmImportError> {
    let bytes = std::fs::read(source).map_err(FmImportError::Read)?;
    let parsed = sysex::parse_sysex(&bytes).map_err(FmImportError::Parsed)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(crate::patch_library::name_from_stem)
        .ok_or(FmImportError::Name)?;
    let dir = fm_banks_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(FmImportError::Write)?;
    let name = unique_fm_bank_name(&dir, &stem);
    let bank = SavedFmBank {
        name: name.clone(),
        voices: parsed.voices,
    };
    let bytes = serde_json::to_vec_pretty(&bank)
        .map_err(|error| FmImportError::Write(std::io::Error::other(error)))?;
    write_atomic(&dir.join(format!("{name}.json")), &bytes)
        .map_err(|error| FmImportError::Write(std::io::Error::other(error)))?;
    Ok(bank)
}

/// Every stored user FM bank, ordered by name.
pub fn list_fm_banks(data_dir: &Path) -> Vec<SavedFmBank> {
    let dir = fm_banks_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut banks: Vec<SavedFmBank> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            serde_json::from_slice(&bytes).ok()
        })
        .collect();
    banks.sort_by(|a, b| a.name.cmp(&b.name));
    banks
}

/// One imported Juno-106 SysEx bank as stored under `<data>/juno/<name>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedJunoBank {
    pub name: String,
    pub voices: Vec<PackedJuniorVoice>,
}

/// One imported TX81Z SysEx bank as stored under `<data>/tx81z/<name>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedTx81zBank {
    pub name: String,
    pub voices: Vec<PackedTexzyVoice>,
}

/// One imported CEAZY SysEx bank as stored under `<data>/ceazy/<name>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCeazyBank {
    pub name: String,
    pub voices: Vec<acid_core::ceazy::PackedCeazyVoice>,
}

/// One imported CORGY SysEx bank as stored under `<data>/corgy/<name>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCorgyBank {
    pub name: String,
    pub voices: Vec<acid_core::corgy::PackedCorgyProgram>,
}

/// Why importing a Juno-106 `.syx` file failed.
#[derive(Debug)]
pub enum JunoImportError {
    Read(std::io::Error),
    Parsed(acid_core::junior::SysexError),
    Name,
    Write(std::io::Error),
}

impl std::fmt::Display for JunoImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JunoImportError::Read(error) => write!(f, "could not read the file: {error}"),
            JunoImportError::Parsed(error) => write!(f, "{error}"),
            JunoImportError::Name => write!(f, "the file name has no usable bank name"),
            JunoImportError::Write(error) => {
                write!(f, "could not save the imported bank: {error}")
            }
        }
    }
}
impl std::error::Error for JunoImportError {}

/// The directory imported Juno-106 banks live in, `<data>/juno`.
pub fn juno_banks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("juno")
}

fn unique_juno_bank_name(dir: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_string();
    let mut number = 2usize;
    while dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{wanted} {number}");
        number += 1;
    }
    candidate
}

/// Import a Juno-106 `.syx` file into the user JUNIOR bank folder. A taken name lands beside it; nothing is overwritten.
pub fn import_juno_sysex(data_dir: &Path, source: &Path) -> Result<SavedJunoBank, JunoImportError> {
    let bytes = std::fs::read(source).map_err(JunoImportError::Read)?;
    let parsed = acid_core::junior::parse_sysex(&bytes).map_err(JunoImportError::Parsed)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(crate::patch_library::name_from_stem)
        .ok_or(JunoImportError::Name)?;
    let dir = juno_banks_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(JunoImportError::Write)?;
    let name = unique_juno_bank_name(&dir, &stem);
    let bank = SavedJunoBank {
        name: name.clone(),
        voices: parsed.voices,
    };
    let bytes = serde_json::to_vec_pretty(&bank)
        .map_err(|error| JunoImportError::Write(std::io::Error::other(error)))?;
    write_atomic(&dir.join(format!("{name}.json")), &bytes)
        .map_err(|error| JunoImportError::Write(std::io::Error::other(error)))?;
    Ok(bank)
}

/// Every stored user JUNIOR bank, ordered by name.
pub fn list_junior_banks(data_dir: &Path) -> Vec<SavedJunoBank> {
    let dir = juno_banks_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut banks: Vec<SavedJunoBank> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            serde_json::from_slice(&bytes).ok()
        })
        .collect();
    banks.sort_by(|a, b| a.name.cmp(&b.name));
    banks
}

/// Why importing a TX81Z `.syx` file failed.
#[derive(Debug)]
pub enum Tx81zImportError {
    Read(std::io::Error),
    Parsed(acid_core::texzy::SysexError),
    Name,
    Write(std::io::Error),
}

impl std::fmt::Display for Tx81zImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Tx81zImportError::Read(error) => write!(f, "could not read the file: {error}"),
            Tx81zImportError::Parsed(error) => write!(f, "{error}"),
            Tx81zImportError::Name => write!(f, "the file name has no usable bank name"),
            Tx81zImportError::Write(error) => {
                write!(f, "could not save the imported bank: {error}")
            }
        }
    }
}
impl std::error::Error for Tx81zImportError {}

/// The directory imported TX81Z banks live in, `<data>/tx81z`.
pub fn tx81z_banks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("tx81z")
}

fn unique_tx81z_bank_name(dir: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_string();
    let mut number = 2usize;
    while dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{wanted} {number}");
        number += 1;
    }
    candidate
}

/// Import a TX81Z `.syx` bank into the user TEXZY bank folder. A taken name lands beside it; nothing is overwritten.
pub fn import_tx81z_sysex(
    data_dir: &Path,
    source: &Path,
) -> Result<SavedTx81zBank, Tx81zImportError> {
    let bytes = std::fs::read(source).map_err(Tx81zImportError::Read)?;
    let parsed = acid_core::texzy::parse_sysex(&bytes).map_err(Tx81zImportError::Parsed)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(crate::patch_library::name_from_stem)
        .ok_or(Tx81zImportError::Name)?;
    let dir = tx81z_banks_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(Tx81zImportError::Write)?;
    let name = unique_tx81z_bank_name(&dir, &stem);
    let bank = SavedTx81zBank {
        name: name.clone(),
        voices: parsed.voices,
    };
    let bytes = serde_json::to_vec_pretty(&bank)
        .map_err(|error| Tx81zImportError::Write(std::io::Error::other(error)))?;
    write_atomic(&dir.join(format!("{name}.json")), &bytes)
        .map_err(|error| Tx81zImportError::Write(std::io::Error::other(error)))?;
    Ok(bank)
}

/// Every stored user TEXZY bank, ordered by name.
pub fn list_texzy_banks(data_dir: &Path) -> Vec<SavedTx81zBank> {
    let dir = tx81z_banks_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut banks: Vec<SavedTx81zBank> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            serde_json::from_slice(&bytes).ok()
        })
        .collect();
    banks.sort_by(|a, b| a.name.cmp(&b.name));
    banks
}

/// Why importing a Casio CZ `.syx` file failed.
#[derive(Debug)]
pub enum CeazyImportError {
    Read(std::io::Error),
    Parsed(acid_core::ceazy::SysexError),
    Name,
    Write(std::io::Error),
}

impl std::fmt::Display for CeazyImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CeazyImportError::Read(error) => write!(f, "could not read the file: {error}"),
            CeazyImportError::Parsed(error) => write!(f, "{error}"),
            CeazyImportError::Name => write!(f, "the file name has no usable bank name"),
            CeazyImportError::Write(error) => {
                write!(f, "could not save the imported bank: {error}")
            }
        }
    }
}
impl std::error::Error for CeazyImportError {}

/// The directory imported CEAZY banks live in, `<data>/ceazy`.
pub fn ceazy_banks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("ceazy")
}

fn unique_ceazy_bank_name(dir: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_string();
    let mut number = 2usize;
    while dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{wanted} {number}");
        number += 1;
    }
    candidate
}

/// Import a Casio CZ `.syx` file into the user CEAZY bank folder. A taken name lands beside it; nothing is overwritten.
pub fn import_ceazy_sysex(
    data_dir: &Path,
    source: &Path,
) -> Result<SavedCeazyBank, CeazyImportError> {
    let bytes = std::fs::read(source).map_err(CeazyImportError::Read)?;
    let parsed = acid_core::ceazy::parse_sysex(&bytes).map_err(CeazyImportError::Parsed)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(crate::patch_library::name_from_stem)
        .ok_or(CeazyImportError::Name)?;
    let dir = ceazy_banks_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(CeazyImportError::Write)?;
    let name = unique_ceazy_bank_name(&dir, &stem);
    let bank = SavedCeazyBank {
        name: name.clone(),
        voices: parsed.voices,
    };
    let bytes = serde_json::to_vec_pretty(&bank)
        .map_err(|error| CeazyImportError::Write(std::io::Error::other(error)))?;
    write_atomic(&dir.join(format!("{name}.json")), &bytes)
        .map_err(|error| CeazyImportError::Write(std::io::Error::other(error)))?;
    Ok(bank)
}

/// Every stored user CEAZY bank, ordered by name.
pub fn list_ceazy_banks(data_dir: &Path) -> Vec<SavedCeazyBank> {
    let dir = ceazy_banks_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut banks: Vec<SavedCeazyBank> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            serde_json::from_slice(&bytes).ok()
        })
        .collect();
    banks.sort_by(|a, b| a.name.cmp(&b.name));
    banks
}

/// Why importing an M1 `.syx` file failed.
#[derive(Debug)]
pub enum CorgyImportError {
    Read(std::io::Error),
    Parsed(acid_core::corgy::SysexError),
    Name,
    Write(std::io::Error),
}

impl std::fmt::Display for CorgyImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CorgyImportError::Read(error) => write!(f, "could not read the file: {error}"),
            CorgyImportError::Parsed(error) => write!(f, "{error}"),
            CorgyImportError::Name => write!(f, "the file name has no usable bank name"),
            CorgyImportError::Write(error) => {
                write!(f, "could not save the imported bank: {error}")
            }
        }
    }
}
impl std::error::Error for CorgyImportError {}

/// The directory imported CORGY banks live in, `<data>/corgy`.
pub fn corgy_banks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("corgy")
}

fn unique_corgy_bank_name(dir: &Path, wanted: &str) -> String {
    let mut candidate = wanted.to_string();
    let mut number = 2usize;
    while dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{wanted} {number}");
        number += 1;
    }
    candidate
}

/// Import an M1 `.syx` file into the user CORGY bank folder. A taken name lands beside it; nothing is overwritten.
pub fn import_corgy_sysex(
    data_dir: &Path,
    source: &Path,
) -> Result<SavedCorgyBank, CorgyImportError> {
    let bytes = std::fs::read(source).map_err(CorgyImportError::Read)?;
    let parsed = acid_core::corgy::parse_sysex(&bytes).map_err(CorgyImportError::Parsed)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(crate::patch_library::name_from_stem)
        .ok_or(CorgyImportError::Name)?;
    let dir = corgy_banks_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(CorgyImportError::Write)?;
    let name = unique_corgy_bank_name(&dir, &stem);
    let bank = SavedCorgyBank {
        name: name.clone(),
        voices: parsed.programs,
    };
    let bytes = serde_json::to_vec_pretty(&bank)
        .map_err(|error| CorgyImportError::Write(std::io::Error::other(error)))?;
    write_atomic(&dir.join(format!("{name}.json")), &bytes)
        .map_err(|error| CorgyImportError::Write(std::io::Error::other(error)))?;
    Ok(bank)
}

/// Every stored user CORGY bank, ordered by name.
pub fn list_corgy_banks(data_dir: &Path) -> Vec<SavedCorgyBank> {
    let dir = corgy_banks_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut banks: Vec<SavedCorgyBank> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            serde_json::from_slice(&bytes).ok()
        })
        .collect();
    banks.sort_by(|a, b| a.name.cmp(&b.name));
    banks
}
