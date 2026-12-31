//! The demo songs: the original demos still build as single-machine sketches, and the newer ones are full-rack
//! arranged songs, built into the binary.
//!
//! A sketch is a bank of up to sixty-four one-bar patterns plus a patch — eight variations of a genre's line and the
//! knobs that make it sound like that genre. A full song carries its own rack, mix, effects, banks, timeline and
//! automation. Nothing here touches the disk: the demos cannot be overwritten, and the card never lists them among the
//! player's own files.
//!
//! Two of the acid lines are transcriptions of the published one-bar TB-303 references at
//! `acidvoice.com/midi_pattern_tb_303_x0xb0x.htm` (patterns 07 and 19), moved into this pitch model; the blues, rock and
//! funk lines are written here. They are in the spirit of those records, not copies of them.

use acid_core::bank::PatternBank;
use acid_core::delay::{Division, position_of};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::Pitch;

use crate::arrangement::{Arrangement, ClipRef, Placement, TICKS_PER_BAR};
use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget, ClipEnvelope, Curve};
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{
    GlobalMix, Knobs, Mix, SAVE_VERSION, SavedClipEnvelopes, SavedDevice, SavedSlot, SavedState,
};

/// One demo: the name the card shows, the song it loads, and the drum machine's version of it.
pub struct Demo {
    pub name: &'static str,
    pub state: SavedState,
    /// The drum machine's side of this variation: eight one-bar grooves in `A1`..`A8`, the drums this line plays over. The
    /// grooves travel with the name, so a drum bank cannot be listed under a demo that has none, and a groove cannot outlive
    /// the demo it was written for.
    pub drums: [Pattern; 8],
}

/// Which loader a demo row asks for: a full-song rack/timeline, a sketch's single machine, or its drum bank.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DemoRoute {
    FullSong,
    Device,
    DrumBank,
}

impl Demo {
    /// Whether this demo is a whole arranged rack rather than a single machine's sketch.
    ///
    /// A sketch carries one device and no arrangement; a full song carries its devices and its timeline, so having
    /// tracks is the one fact that separates the two loads.
    pub fn is_full_song(&self) -> bool {
        !self.state.arrangement.tracks.is_empty()
    }

    /// How loading this demo's row routes, given the selected machine's kind.
    ///
    /// A full song always loads its whole rack and timeline, from any face; only a single-machine sketch asks the
    /// device's kind, where a drum machine takes the sketch's drum bank and every other machine takes its line.
    pub fn route(&self, kind: DeviceKind) -> DemoRoute {
        if self.is_full_song() {
            return DemoRoute::FullSong;
        }
        match kind {
            DeviceKind::Drums => DemoRoute::DrumBank,
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => DemoRoute::Device,
        }
    }

    /// Load this demo's document into `rack` and select the timeline source, so PLAY runs the arrangement this full
    /// song was written for rather than each device's selected bank slot.
    pub fn load_into(&self, rack: &mut crate::device::Rack) {
        rack.replace_from_saved(&self.state);
        rack.song_runtime()
            .set_source(crate::song::PlaybackSource::Song);
    }
}

/// Every demo, in the order the card lists them.
pub fn songs() -> Vec<Demo> {
    vec![
        slow_acid(),
        hard_techno(),
        blues(),
        rock(),
        funk(),
        acid_jazz(),
        fast_acid(),
        feeling_love(),
        stay(),
        bookem(),
        tabla_trance(),
        italo_rave(),
        canon_in_d(),
        bristol_rain(),
        velvet_soul(),
        made_to_love(),
    ]
}

/// The drum side of every demo, in the demos' own order, as the bank a drum device loads from `DEMO BANKS`.
///
/// The names are [`songs`]' own — one list, not a second kept beside it — so the song a player hears and the groove it
/// plays over cannot be renamed out from under each other, and the whole-rack document this phase leaves for later pairs
/// them by name without a table to keep in step.
pub fn drum_banks() -> Vec<(&'static str, PatternBank)> {
    songs()
        .into_iter()
        .map(|demo| (demo.name, bank_of(&demo.drums)))
        .collect()
}

/// Patterns as the bank a device loads: `A1` onward, and the rest of the bank empty.
fn bank_of(patterns: &[Pattern]) -> PatternBank {
    let mut bank = PatternBank::new_empty();
    for (slot, pattern) in patterns.iter().enumerate() {
        bank.replace(slot, *pattern);
    }
    bank
}

/// Put one of the demos' drum banks on a drum machine: its eight patterns into the device's bank and its shuffle on the
/// device, while the rack's existing tempo stays where the player left it.
///
/// A bank is patterns for one machine — the kit, the knobs, the session's name and the global tempo are the player's —
/// and shuffle is the device's own, so only the groove's feel travels with the bank. Answers the demo's name
/// when `index` named one, which is what the status line says.
/// The device has to be a drum machine: a bank of masks played by the 303 is silence, so `main` calls this from its
/// `DeviceKind::Drums` arm and nowhere else.
pub fn load_drum_bank(rack: &mut crate::device::Rack, index: usize) -> Option<&'static str> {
    let demo = songs().into_iter().nth(index)?;
    apply_drum_bank(rack, &demo);
    Some(demo.name)
}

/// Put one demo's drum bank on the rack's selected drum machine: its eight patterns and its shuffle.
fn apply_drum_bank(rack: &mut crate::device::Rack, demo: &Demo) {
    let device = rack.device_mut();
    device.load_bank(bank_of(&demo.drums));
    // The shuffle is the device's own, like the 303's — a song sets it from the same field — and a drum machine is built
    // at 0.0, so without this the blues demo arrives straight rather than as the shuffle it was written to be. A full
    // song carries a drum machine of its own, whose shuffle is the one the grooves were written for; the sketches carry
    // only the 303, so their first device's swing is still the answer.
    device.state.swing.set(demo_drum_swing(&demo.state));
}

/// The shuffle a demo's drum grooves arrive with: the drum machine's own when the document has one, else the first
/// device's.
fn demo_drum_swing(state: &SavedState) -> f32 {
    state
        .devices
        .iter()
        .find(|device| matches!(DeviceKind::from_name(&device.kind), Some(DeviceKind::Drums)))
        .or_else(|| state.devices.first())
        .map_or(0.0, |device| device.swing)
}

/// What a first run opens on: the single-303 starter, already carrying the name a new song starts with.
pub fn seed() -> SavedState {
    let mut state = crate::persist::new_song();
    state.song = Some(NEW_SONG.to_string());
    state
}

/// The name a demo carries once it has been adopted: it is not saved anywhere until the player renames it.
pub const NEW_SONG: &str = "New song";

/// One authored step: where it sits in the bar, what it plays, how many octaves up, and its flags.
///
/// The flags are a little language so the tables below read like a sequencer grid: `a` accent, `s` slide, `g` ghost note
/// (a soft one, the breath between the loud ones a funk line lives on).
type Hit = (usize, Pitch, i8, &'static str);

/// A phrase from a table of hits; every step not named is a rest.
fn line(grid: Grid, hits: &[Hit]) -> Pattern {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for &(at, pitch, octave, flags) in hits {
        let mut step = Step::note(pitch, octave);
        step.accent = flags.contains('a');
        step.slide = flags.contains('s');
        if flags.contains('g') {
            step.velocity = GHOST;
        }
        steps[at] = step;
    }
    Pattern::from_steps_in(grid, steps)
}

/// What a ghost note plays at: audible, never the point.
const GHOST: u8 = 60;

/// A song made of one bank: eight variations of the genre's main line and its fill, plus the patch.
fn song(bpm: f32, swing: f32, knobs: Knobs, main: Pattern, fill: Pattern) -> SavedState {
    let mut bank = PatternBank::new_empty();
    for (slot, pattern) in variations(main, fill).iter().enumerate() {
        bank.replace(slot, *pattern);
    }
    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm,
        song: None,
        ..SavedState::default()
    };
    state.devices[0].bank = bank;
    state.devices[0].knobs = knobs;
    state.devices[0].swing = swing;
    state
}

/// Eight variations from two authored lines: each line as written, the same an octave either way, and a sparser reading
/// of each — the one to build a break on. The pattern knob has somewhere to go without eight phrases to maintain.
fn variations(main: Pattern, fill: Pattern) -> [Pattern; 8] {
    [
        main,
        main.transposed(-12),
        main.transposed(12),
        sparser(main),
        fill,
        fill.transposed(-12),
        fill.transposed(12),
        sparser(fill),
    ]
}

/// Every other sounding step rests, so the line breathes: the variation to build a break on.
fn sparser(pattern: Pattern) -> Pattern {
    let mut pattern = pattern;
    let mut sounding = 0;
    // Only the bar: a slot above `len()` is a rest, and the pattern's own grid is what the variation must come back on.
    for step in pattern.iter_mut() {
        if step.on {
            sounding += 1;
            // The downbeat stays, the next note goes, and so on through the bar: half the line, in the same places.
            if sounding % 2 == 0 {
                *step = Step::rest();
            }
        }
    }
    pattern
}

/// One drum voice's strikes in a bar: which steps it hits, and which of those are accented.
///
/// The steps are written as numbers because a bar is sixteen steps and a groove is where its strikes fall; the voices are
/// always from [`Drum`], which is the one catalogue of them.
type Strike = (Drum, &'static [usize], &'static [usize]);

/// A bar of drums from a table of strikes; every step the table does not name is a rest.
///
/// Every strike goes through [`Step::hit`], the only writer of the two masks and of `on`, so a groove cannot draw a cell
/// the machine does not sound — a table written with `Step::note` would be a bar of rests with a grid that looked full.
fn bar(grid: Grid, strikes: &[Strike]) -> Pattern {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for &(drum, hits, accents) in strikes {
        for &at in hits {
            steps[at].hit(drum, accents.contains(&at));
        }
    }
    Pattern::from_steps_in(grid, steps)
}

/// The same bar with one voice taken out: the break a groove needs, without a second table to keep in step.
fn without(pattern: Pattern, drum: Drum) -> Pattern {
    let mut pattern = pattern;
    // Only the bar: every slot above `len()` is a rest, and walking the table would touch slots the bar does not hold.
    for step in pattern.iter_mut() {
        step.clear_hit(drum);
    }
    pattern
}

/// The same bar with one voice also struck on more steps: the busier reading of a groove.
fn also(pattern: Pattern, drum: Drum, hits: &[usize], accented: bool) -> Pattern {
    let mut pattern = pattern;
    for &at in hits {
        // A table may name a step the bar does not hold; the grid decides, and a slot above `len()` stays a rest.
        if let Some(step) = pattern.steps.get_mut(at) {
            step.hit(drum, accented);
        }
    }
    pattern
}

/// The drum side of one demo: the groove, six readings of it and the turnaround, so a bank has all eight slots.
///
/// Transposing is not a drum variation — it moves a lattice the masks do not read — so the eight are the ways a section
/// opens, breaks and turns around: the groove, a crash to open on, the hats out, the kick out, a shaker on the offbeats,
/// the turnaround, and two readings of the turnaround. Every variation keeps the downbeat except the kick-out break, whose
/// whole point is to lose it — that is only true because the groove it is taken from has nothing else on its first step —
/// and that each of them sounds at all is the test's to hold.
fn drum_variations(groove: Pattern, turnaround: Pattern) -> [Pattern; 8] {
    // The extra hits are placed **by the bar**, not at fixed sixteenths: "every fourth step from step 4" is a shaker on
    // the offbeats of a sixteen-step bar, of a twelve-step triplet bar and of a thirty-second one alike, and "the last
    // three steps" lifts the snare wherever the bar ends. At `1/16` these are the numbers this table used to spell.
    let len = groove.len();
    let offbeats: Vec<usize> = (3..len).step_by(4).collect();
    let lift: Vec<usize> = (len.saturating_sub(3)..len).collect();
    [
        groove,
        also(groove, Drum::Crash, &[0], true),
        without(groove, Drum::ClosedHat),
        without(groove, Drum::Kick),
        also(groove, Drum::Shaker, &offbeats, false),
        turnaround,
        without(turnaround, Drum::Snare),
        also(turnaround, Drum::Snare, &lift, true),
    ]
}

/// The patch each demo plays through. "Saw" and "square" are the wave catalogue's indices, so a demo cannot name a wave
/// the oscillator does not have.
mod patches {
    use crate::persist::Knobs;

    /// `waveform`, `tuning`, `cutoff`, `resonance`, `env_mod`, `decay`, `accent`, `volume` — in that order, so each demo
    /// reads as the six or seven numbers that make it sound like itself.
    pub fn patch(numbers: [f32; 8]) -> Knobs {
        Knobs {
            waveform: numbers[0] as u8,
            tuning: numbers[1],
            cutoff: numbers[2],
            resonance: numbers[3],
            env_mod: numbers[4],
            decay: numbers[5],
            accent: numbers[6],
            volume: numbers[7],
        }
    }

    pub const SAW: f32 = 0.0;
    pub const SQUARE: f32 = 1.0;
}

/// The original Slow Acid line and fill: a saw, the filter open enough to hear the slides, and a slow line
/// that leans on them.
fn slow_acid_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::A, 1, ""),
            (7, Pitch::C, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::G, 1, ""),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::A, 1, ""),
            (14, Pitch::C, 2, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::C, 2, ""),
            (4, Pitch::A, 1, ""),
            (6, Pitch::E, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (9, Pitch::A, 1, "g"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::A, 1, "s"),
            (12, Pitch::G, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    (main, fill)
}

/// The original Slow Acid drum groove and turnaround: four to the floor, clap on two and four, and a closed
/// hat on the offbeats.
fn slow_acid_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::ClosedHat, &[2, 6, 10], &[]),
            (Drum::LowTom, &[13, 14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    (groove, turnaround)
}

/// Slow Acid: a full-rack, 128-bar acid song at 118 BPM, built around the original sketch's saw line and 909
/// groove over an `Am9 | Fmaj7 | Dm9 | Em7` four-bar cycle.
fn slow_acid() -> Demo {
    const BPM: f32 = 118.0;

    // ACID — SLOW ACID: the original sketch's line and fill stay in A1-A8 as the eight variations, while B1-B8
    // add octave, slide, pickup and fill readings of the same A-minor figure.
    let (main, fill) = slow_acid_line();
    let slope_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::E, 2, ""),
            (6, Pitch::G, 2, ""),
            (7, Pitch::E, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::B, 1, "g"),
            (11, Pitch::C, 2, "s"),
            (12, Pitch::E, 2, ""),
            (13, Pitch::D, 2, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::E, 2, "s"),
        ],
    );
    let slope_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::A, 1, "g"),
            (2, Pitch::C, 2, "s"),
            (4, Pitch::E, 2, ""),
            (5, Pitch::D, 2, "g"),
            (6, Pitch::C, 2, ""),
            (7, Pitch::B, 1, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::G, 1, ""),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 1, "g"),
            (13, Pitch::C, 2, ""),
            (14, Pitch::E, 2, "s"),
            (15, Pitch::A, 1, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(slope_main, slope_fill));

    // ACID — ACID ECHO: a square second 303 high above the first, answering in quirky slides and roll-like
    // pickups; B1-B8 raise the counterline and decline it into short answers.
    let echo_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::E, 2, ""),
            (2, Pitch::C, 3, "s"),
            (3, Pitch::A, 2, ""),
            (4, Pitch::B, 2, "g"),
            (5, Pitch::D, 3, ""),
            (6, Pitch::E, 3, "s"),
            (7, Pitch::C, 3, ""),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::G, 2, ""),
            (10, Pitch::E, 2, "g"),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 2, "a"),
            (13, Pitch::D, 3, ""),
            (14, Pitch::C, 3, "s"),
            (15, Pitch::A, 2, ""),
        ],
    );
    let echo_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (1, Pitch::C, 3, "g"),
            (2, Pitch::A, 2, "s"),
            (3, Pitch::E, 2, ""),
            (4, Pitch::G, 2, "a"),
            (5, Pitch::B, 2, ""),
            (6, Pitch::D, 3, "s"),
            (7, Pitch::C, 3, ""),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::E, 2, "g"),
            (10, Pitch::C, 3, ""),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 2, ""),
            (13, Pitch::D, 3, "g"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::A, 2, "s"),
        ],
    );
    let echo_pick = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 3, "a"),
            (2, Pitch::E, 3, ""),
            (3, Pitch::A, 2, "s"),
            (4, Pitch::G, 2, "g"),
            (6, Pitch::A, 2, ""),
            (7, Pitch::C, 3, "s"),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::D, 3, ""),
            (11, Pitch::E, 3, "s"),
            (12, Pitch::C, 3, ""),
            (13, Pitch::A, 2, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ],
    );
    let echo_answer = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (1, Pitch::E, 2, ""),
            (2, Pitch::A, 2, "s"),
            (4, Pitch::C, 3, "a"),
            (5, Pitch::B, 2, ""),
            (6, Pitch::A, 2, "s"),
            (8, Pitch::G, 2, "a"),
            (10, Pitch::E, 2, "g"),
            (11, Pitch::D, 2, "s"),
            (12, Pitch::C, 2, ""),
            (13, Pitch::B, 1, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    let mut echo_patterns = variations(echo_main, echo_fill).to_vec();
    echo_patterns.extend(variations(echo_pick, echo_answer));

    // JUNIOR — AMBIENT PAD: held and open voicings over Am9 | Fmaj7 | Dm9 | Em7. Every voicing carries exactly
    // the chord's pitch classes; the four groups give low held, open held, high held and two-entry swells.
    let am9_low: &[(Pitch, i8)] = &[
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
    ];
    let fmaj7_low: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)];
    let dm9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let em7_low: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let am9_open: &[(Pitch, i8)] = &[
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::C, 5),
    ];
    let fmaj7_open: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::E, 4), (Pitch::A, 4)];
    let dm9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
        (Pitch::F, 4),
    ];
    let em7_open: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::G, 4)];
    let am9_high: &[(Pitch, i8)] = &[
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
        (Pitch::G, 5),
        (Pitch::B, 5),
    ];
    let fmaj7_high: &[(Pitch, i8)] = &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)];
    let dm9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let em7_high: &[(Pitch, i8)] = &[(Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)];
    let chords = [am9_low, fmaj7_low, dm9_low, em7_low];
    let open_chords = [am9_open, fmaj7_open, dm9_open, em7_open];
    let high_chords = [am9_high, fmaj7_high, dm9_high, em7_high];
    let mut pad_patterns = Vec::new();
    for chord in chords {
        pad_patterns.push(held_chord(chord, 96));
    }
    for chord in open_chords {
        pad_patterns.push(held_chord(chord, 104));
    }
    for chord in high_chords {
        pad_patterns.push(held_chord(chord, 108));
    }
    for chord in chords {
        pad_patterns.push(stab_chords(chord, &[0, 8], 6, 100));
    }

    // CORGY — ELECTRIC KEYS: Rhodes chord stabs, syncopated stabs and two broken-chord figures over the same
    // progression. Every broken figure cycles the whole voicing so Am9 and Dm9 keep their fifth pitch class.
    let all_starts: [usize; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let even_starts: [usize; 8] = [0, 2, 4, 6, 8, 10, 12, 14];
    let mut keys_patterns = Vec::new();
    for chord in chords {
        keys_patterns.push(stab_chords(chord, &[0, 4, 8, 12], 2, 96));
    }
    for chord in chords {
        keys_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 98));
    }
    for chord in chords {
        keys_patterns.push(broken_chord(chord, &all_starts, 1, 102));
    }
    for chord in chords {
        keys_patterns.push(broken_chord(chord, &even_starts, 2, 100));
    }

    // DRUMS — SLOW DRUMS: the original 909 groove stays in A1-A8; B1-B8 add build lifts and rolls, a kick-only
    // break, a half-time break, tom and snare fills, a sparse break and an ending crash.
    let (groove, turnaround) = slow_acid_drums();
    let build_lift = also(groove, Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], false);
    let build_roll = also(
        also(groove, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Snare,
        &[12, 13, 14, 15],
        false,
    );
    let kick_only = bar(Grid::Sixteenth, &[(Drum::Kick, &[0, 4, 8, 12], &[0])]);
    let half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Clap, &[12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[0, 4, 12], &[]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[8, 9, 10, 11, 12, 13, 14, 15], &[12, 14, 15]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
        ],
    );
    let sparse_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let mut drum_patterns = drum_variations(groove, turnaround).to_vec();
    drum_patterns.extend([
        build_lift,
        build_roll,
        kick_only,
        half_time,
        tom_fill,
        snare_roll,
        sparse_break,
        ending_crash,
    ]);
    let drums_sidecar: [Pattern; 8] = std::array::from_fn(|slot| drum_patterns[slot]);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. Both 303s get a Drive insert and feed both rack sends; the pad and keys
    // get light chorus inserts, the drums a compressor insert, and all of them feed the reverb wash.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "SLOW ACID",
        bank_of(&acid_patterns),
        0.74,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.28, 0.68, 0.12],
            [false, false],
        ),
        0.32,
        [0.20, 0.18],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.20), (24, 0.36), (48, 0.28), (72, 0.46), (92, 0.58)],
        )],
    }];

    let mut echo_device = saved_device(
        2,
        DeviceKind::Acid,
        "ACID ECHO",
        bank_of(&echo_patterns),
        0.56,
    );
    echo_device.knobs = patches::patch([patches::SQUARE, 0.5, 0.64, 0.72, 0.80, 0.34, 0.58, 0.56]);
    echo_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.72, 0.14],
            [false, false],
        ),
        0.30,
        [0.22, 0.26],
    );
    echo_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Accent,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.40), (72, 0.58), (92, 0.66)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "AMBIENT PAD",
        bank_of(&pad_patterns),
        0.32,
    );
    pad_device.junior.patch = Some("ROUND PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.55,
        [0.58, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (24, 0.60), (48, 0.46), (72, 0.72), (92, 0.78)],
        )],
    }];

    let mut keys_device = saved_device(
        4,
        DeviceKind::Corgy,
        "ELECTRIC KEYS",
        bank_of(&keys_patterns),
        0.32,
    );
    keys_device.corgy.patch = Some("RHODES EP".to_string());
    keys_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.68],
            [false, false],
        ),
        0.48,
        [0.42, 0.34],
    );
    keys_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.56), (48, 0.44), (72, 0.66), (92, 0.74)],
        )],
    }];

    let mut drum_device = saved_device(
        5,
        DeviceKind::Drums,
        "SLOW DRUMS",
        bank_of(&drum_patterns),
        0.52,
    );
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.08, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 5 },
            &[(0, 0.50), (24, 0.55), (48, 0.47), (72, 0.54), (92, 0.50)],
        )],
    }];

    // The 128-bar form: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47, Breakdown 48-55, Build 2 56-63,
    // Drop 2 64-79, Bridge 80-95, Final build 96-103, Final drop 104-119, Outro 120-127. Each lane's slots are
    // indexes into its own sixteen-pattern bank; the harmonic lanes cycle Am9 | Fmaj7 | Dm9 | Em7 bar by bar,
    // with the last two bars resolving to Am9.
    let mut acid_segments: Vec<(Option<usize>, usize)> = Vec::new();
    acid_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    acid_segments.extend(cycle(&[0, 0, 4, 0, 2, 4, 0, 7], 2)); // Groove 1
    acid_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    acid_segments.extend(cycle(&[8, 4, 10, 12, 2, 14, 6, 15], 2)); // Drop 1
    acid_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Breakdown
    acid_segments.extend(cycle(&[8, 9, 10, 12], 2)); // Build 2
    acid_segments.extend(cycle(&[0, 12, 2, 13, 4, 14, 6, 15], 2)); // Drop 2
    acid_segments.extend(cycle(&[0, 0, 5, 0, 2, 4, 3, 7], 2)); // Bridge
    acid_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final build
    acid_segments.extend(cycle(&[8, 12, 10, 14, 11, 13, 9, 15], 2)); // Final drop
    acid_segments.extend([(Some(0), 2), (Some(1), 2), (Some(4), 2), (Some(3), 2)]); // Outro
    let acid_form = form(&acid_segments);

    let mut echo_segments: Vec<(Option<usize>, usize)> = Vec::new();
    echo_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Intro
    echo_segments.extend(cycle(&[0, 4, 0, 7, 0, 12, 0, 15], 2)); // Groove 1
    echo_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    echo_segments.extend(cycle(&[0, 2, 4, 6, 8, 10, 12, 14], 2)); // Drop 1
    echo_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Breakdown
    echo_segments.extend(cycle(&[8, 10, 12, 14], 2)); // Build 2
    echo_segments.extend(cycle(&[0, 12, 2, 14, 5, 8, 13, 10], 2)); // Drop 2
    echo_segments.extend(cycle(&[0, 1, 4, 7, 8, 9, 12, 15], 2)); // Bridge
    echo_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final build
    echo_segments.extend(cycle(&[0, 2, 8, 10, 4, 6, 12, 14], 2)); // Final drop
    echo_segments.extend(cycle(&[0, 3, 7, 15], 2)); // Outro
    let echo_form = form(&echo_segments);

    let mut pad_segments: Vec<(Option<usize>, usize)> = Vec::new();
    pad_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Intro
    pad_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Build 1
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 1
    pad_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Build 2
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 2
    pad_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Bridge
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final build
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Final drop
    pad_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 2),
    ]); // Outro, resolving to Am9 on bars 126-127
    let pad_form = form(&pad_segments);

    let mut keys_segments: Vec<(Option<usize>, usize)> = Vec::new();
    keys_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Intro
    keys_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Groove 1
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 1
    keys_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Drop 1
    keys_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Breakdown
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 2
    keys_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 2
    keys_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Bridge
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Final build
    keys_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Final drop
    keys_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(4), 2),
    ]); // Outro, resolving to Am9 on bars 126-127
    let keys_form = form(&keys_segments);

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(cycle(&[0, 2, 0, 4], 2)); // Intro
    drum_segments.extend(cycle(&[0, 0, 3, 0, 5, 0, 6, 7], 2)); // Groove 1
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(8), 1),
        (Some(9), 1),
    ]); // Build 1
    drum_segments.extend([
        (Some(0), 4),
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(7), 1),
        (Some(9), 1),
        (Some(12), 1),
    ]); // Drop 1, ending on the tom fill at bar 47
    drum_segments.extend(cycle(&[11, 10, 14, 10], 2)); // Breakdown
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(13), 1),
        (Some(12), 1),
    ]); // Build 2
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(0), 2),
        (Some(7), 1),
        (Some(9), 1),
        (Some(0), 2),
        (Some(13), 1),
    ]); // Drop 2, crash at 64 and snare roll at 79
    drum_segments.extend(cycle(&[11, 0, 5, 14, 11, 0, 6, 0], 2)); // Bridge
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(13), 1),
        (Some(12), 1),
    ]); // Final build
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 4),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(0), 2),
        (Some(7), 1),
        (Some(9), 1),
        (Some(0), 1),
        (Some(12), 1),
    ]); // Final drop, crash at 104 and tom fill at 119
    drum_segments.extend([
        (Some(0), 2),
        (Some(2), 2),
        (Some(5), 1),
        (Some(0), 1),
        (Some(2), 1),
        (Some(15), 1),
    ]); // Outro, ending on the crash at bar 127
    let drum_form = form(&drum_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &echo_form);
    place_form(&mut arrangement, 3, &pad_form);
    place_form(&mut arrangement, 4, &keys_form);
    place_form(&mut arrangement, 5, &drum_form);

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song.
    // The two 303s open slowly from dark filters through each build, the rack reverb/delay sweep with the
    // sections, and the pad, keys and drums carry their motion in effects and sends rather than gain.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.78),
                (t(8), 0.785),
                (t(24), 0.79),
                (t(32), 0.805),
                (t(47), 0.805),
                (t(48), 0.78),
                (t(56), 0.785),
                (t(64), 0.805),
                (t(80), 0.80),
                (t(96), 0.79),
                (t(104), 0.82),
                (t(119), 0.82),
                (t(120), 0.80),
                (t(127), 0.79),
                (t(128), 0.78),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.38),
                (t(8), 0.46),
                (t(24), 0.52),
                (t(32), 0.68),
                (t(47), 0.74),
                (t(48), 0.56),
                (t(56), 0.62),
                (t(64), 0.72),
                (t(80), 0.64),
                (t(96), 0.58),
                (t(104), 0.76),
                (t(119), 0.80),
                (t(120), 0.62),
                (t(127), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(8), 0.48),
                (t(24), 0.44),
                (t(32), 0.38),
                (t(47), 0.30),
                (t(48), 0.46),
                (t(56), 0.42),
                (t(64), 0.34),
                (t(80), 0.40),
                (t(96), 0.42),
                (t(104), 0.32),
                (t(119), 0.28),
                (t(120), 0.42),
                (t(128), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.28),
                (t(24), 0.34),
                (t(32), 0.48),
                (t(47), 0.56),
                (t(48), 0.38),
                (t(56), 0.42),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.40),
                (t(104), 0.58),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(24), 0.52),
                (t(32), 0.60),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.50),
                (t(104), 0.66),
                (t(119), 0.70),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(24), 0.34),
                (t(32), 0.62),
                (t(47), 0.72),
                (t(48), 0.36),
                (t(56), 0.48),
                (t(64), 0.68),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(100), 0.58),
                (t(104), 0.82),
                (t(112), 0.95),
                (t(119), 0.95),
                (t(120), 0.56),
                (t(127), 0.40),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.30),
                (t(32), 0.46),
                (t(47), 0.54),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.50),
                (t(80), 0.40),
                (t(96), 0.32),
                (t(104), 0.58),
                (t(112), 0.66),
                (t(119), 0.66),
                (t(120), 0.42),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(24), 0.48),
                (t(32), 0.64),
                (t(47), 0.70),
                (t(48), 0.46),
                (t(56), 0.56),
                (t(64), 0.66),
                (t(80), 0.52),
                (t(96), 0.44),
                (t(104), 0.74),
                (t(112), 0.80),
                (t(119), 0.80),
                (t(120), 0.56),
                (t(128), 0.36),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.32),
                (t(16), 0.38),
                (t(24), 0.44),
                (t(32), 0.52),
                (t(48), 0.40),
                (t(56), 0.48),
                (t(64), 0.54),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(104), 0.58),
                (t(119), 0.62),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.40),
                (t(47), 0.46),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.44),
                (t(80), 0.34),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.64),
                (t(47), 0.70),
                (t(48), 0.52),
                (t(64), 0.66),
                (t(80), 0.56),
                (t(96), 0.48),
                (t(104), 0.72),
                (t(119), 0.78),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(24), 0.36),
                (t(32), 0.48),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.42),
                (t(64), 0.54),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(104), 0.64),
                (t(119), 0.76),
                (t(120), 0.42),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.12),
                (t(16), 0.18),
                (t(32), 0.28),
                (t(47), 0.44),
                (t(48), 0.22),
                (t(64), 0.34),
                (t(80), 0.28),
                (t(96), 0.24),
                (t(104), 0.42),
                (t(119), 0.54),
                (t(120), 0.28),
                (t(128), 0.12),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(24), 0.42),
                (t(32), 0.70),
                (t(47), 0.80),
                (t(48), 0.42),
                (t(56), 0.54),
                (t(64), 0.74),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.86),
                (t(119), 0.90),
                (t(120), 0.60),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(32), 0.56),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.44),
                (t(64), 0.58),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(104), 0.66),
                (t(119), 0.74),
                (t(120), 0.46),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.44),
                (t(24), 0.52),
                (t(32), 0.68),
                (t(47), 0.76),
                (t(48), 0.48),
                (t(56), 0.60),
                (t(64), 0.70),
                (t(80), 0.56),
                (t(96), 0.46),
                (t(104), 0.78),
                (t(119), 0.84),
                (t(120), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.34),
                (t(24), 0.40),
                (t(32), 0.50),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.56),
                (t(119), 0.60),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.38),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(64), 0.42),
                (t(80), 0.34),
                (t(96), 0.28),
                (t(104), 0.50),
                (t(119), 0.56),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.54),
                (t(32), 0.66),
                (t(47), 0.72),
                (t(48), 0.54),
                (t(64), 0.68),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.74),
                (t(119), 0.80),
                (t(128), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.46),
                (t(47), 0.62),
                (t(48), 0.34),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.64),
                (t(119), 0.74),
                (t(120), 0.40),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(47), 0.48),
                (t(48), 0.26),
                (t(64), 0.38),
                (t(80), 0.30),
                (t(96), 0.26),
                (t(104), 0.46),
                (t(119), 0.58),
                (t(120), 0.30),
                (t(128), 0.14),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(24), 0.42),
                (t(32), 0.58),
                (t(47), 0.62),
                (t(48), 0.40),
                (t(56), 0.48),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.68),
                (t(119), 0.72),
                (t(120), 0.50),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.22),
                (t(80), 0.36),
                (t(96), 0.24),
                (t(104), 0.32),
                (t(128), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.28),
                (t(8), 0.38),
                (t(24), 0.48),
                (t(32), 0.62),
                (t(47), 0.72),
                (t(48), 0.50),
                (t(56), 0.60),
                (t(64), 0.68),
                (t(80), 0.58),
                (t(96), 0.52),
                (t(104), 0.72),
                (t(119), 0.78),
                (t(120), 0.58),
                (t(128), 0.30),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(32), 0.52),
                (t(47), 0.56),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.56),
                (t(80), 0.48),
                (t(96), 0.40),
                (t(104), 0.62),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.38),
                (t(32), 0.50),
                (t(47), 0.60),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.56),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(104), 0.64),
                (t(119), 0.72),
                (t(120), 0.44),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.38),
                (t(47), 0.50),
                (t(48), 0.28),
                (t(64), 0.42),
                (t(80), 0.34),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.62),
                (t(120), 0.34),
                (t(128), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.42),
                (t(24), 0.46),
                (t(32), 0.52),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(80), 0.48),
                (t(96), 0.44),
                (t(104), 0.58),
                (t(119), 0.64),
                (t(120), 0.48),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.34),
                (t(16), 0.40),
                (t(32), 0.48),
                (t(48), 0.38),
                (t(64), 0.50),
                (t(80), 0.42),
                (t(96), 0.40),
                (t(104), 0.54),
                (t(119), 0.58),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 3,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.32),
                (t(32), 0.38),
                (t(48), 0.30),
                (t(64), 0.40),
                (t(80), 0.34),
                (t(96), 0.32),
                (t(104), 0.44),
                (t(119), 0.48),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.14),
                (t(32), 0.18),
                (t(47), 0.30),
                (t(48), 0.16),
                (t(56), 0.20),
                (t(64), 0.22),
                (t(80), 0.18),
                (t(96), 0.16),
                (t(104), 0.26),
                (t(119), 0.36),
                (t(120), 0.22),
                (t(128), 0.08),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.82,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.45, 0.16],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.38, 0.56],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.50,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            echo_device,
            pad_device,
            keys_device,
            drum_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Slow Acid",
        state,
        drums: drums_sidecar,
    }
}

/// The original Hard Techno Acid line and fill: short, bright, and played as a chug with an octave jump
/// every beat.
fn hard_techno_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 1, ""),
            (3, Pitch::E, 1, "s"),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, ""),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::G, 1, ""),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 2, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 1, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 2, "s"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::E, 1, "g"),
            (6, Pitch::E, 1, "s"),
            (7, Pitch::E, 1, ""),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 1, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    (main, fill)
}

/// The original Hard Techno Acid drum groove and turnaround: sixteenth hats under the kick, the clap on two
/// and four and a rim on the offbeats.
fn hard_techno_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[2, 6, 10, 14],
            ),
            (Drum::Rim, &[2, 10], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[14, 15], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12], &[2, 10]),
            (Drum::LowTom, &[11], &[]),
        ],
    );
    (groove, turnaround)
}

/// Hard Techno Acid: a full-rack, 128-bar techno song at 142 BPM, built around the original chug line and
/// 909 groove over an `Em7 | Fmaj7 | Cmaj7 | Dm9` Phrygian techno cycle.
fn hard_techno() -> Demo {
    const BPM: f32 = 142.0;

    // ACID — HARD ACID: the original chug stays in A1-A8, while B1-B8 add offbeat, rolled and octave
    // readings of the same E figure.
    let (main, fill) = hard_techno_line();
    let off_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 2, "s"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::G, 1, ""),
            (10, Pitch::E, 2, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let off_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 2, "s"),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::G, 1, ""),
            (6, Pitch::E, 1, ""),
            (7, Pitch::E, 2, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 2, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 2, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let roll_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 2, "s"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, "s"),
            (7, Pitch::E, 2, ""),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 2, "s"),
            (11, Pitch::E, 1, ""),
            (12, Pitch::G, 1, "a"),
            (13, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "s"),
            (15, Pitch::E, 1, ""),
        ],
    );
    let roll_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::E, 2, "s"),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 2, "g"),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 2, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend([
        off_main,
        off_main.transposed(12),
        off_fill,
        off_fill.transposed(-12),
        roll_main,
        roll_main.transposed(-12),
        roll_fill,
        sparser(roll_fill),
    ]);

    // ACID — ACID SCREAM: a high resonant square 303 screaming counterlines above the chug. The first pair
    // carries the main scream and its fill, the second the pickups and answers; sparse readings sit in the
    // grooves while the full lines run in builds and drops.
    let scream_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (1, Pitch::G, 3, ""),
            (2, Pitch::B, 3, "s"),
            (3, Pitch::E, 4, ""),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, ""),
            (6, Pitch::G, 3, "s"),
            (8, Pitch::E, 3, "a"),
            (9, Pitch::G, 3, "g"),
            (10, Pitch::A, 3, ""),
            (11, Pitch::B, 3, "s"),
            (12, Pitch::E, 4, "a"),
            (13, Pitch::D, 4, "g"),
            (14, Pitch::B, 3, ""),
            (15, Pitch::G, 3, "s"),
        ],
    );
    let scream_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::B, 3, "a"),
            (1, Pitch::E, 4, ""),
            (2, Pitch::D, 4, "s"),
            (3, Pitch::B, 3, ""),
            (4, Pitch::G, 3, "a"),
            (5, Pitch::A, 3, ""),
            (6, Pitch::B, 3, "s"),
            (7, Pitch::D, 4, ""),
            (8, Pitch::E, 4, "a"),
            (9, Pitch::D, 4, "g"),
            (10, Pitch::B, 3, ""),
            (11, Pitch::G, 3, "s"),
            (12, Pitch::E, 3, "a"),
            (13, Pitch::G, 3, ""),
            (14, Pitch::B, 3, "g"),
            (15, Pitch::E, 4, "s"),
        ],
    );
    let scream_pick = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::G, 3, "a"),
            (1, Pitch::B, 3, ""),
            (2, Pitch::D, 4, "s"),
            (3, Pitch::E, 4, ""),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, "g"),
            (6, Pitch::A, 3, ""),
            (7, Pitch::G, 3, "s"),
            (8, Pitch::E, 3, "a"),
            (9, Pitch::G, 3, ""),
            (10, Pitch::B, 3, "g"),
            (11, Pitch::D, 4, ""),
            (12, Pitch::E, 4, "a"),
            (13, Pitch::D, 4, "s"),
            (14, Pitch::B, 3, ""),
            (15, Pitch::G, 3, ""),
        ],
    );
    let scream_answer = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (2, Pitch::B, 3, ""),
            (3, Pitch::G, 3, "s"),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, "g"),
            (6, Pitch::A, 3, ""),
            (8, Pitch::G, 3, "a"),
            (9, Pitch::E, 3, ""),
            (10, Pitch::B, 3, "s"),
            (12, Pitch::D, 4, "a"),
            (13, Pitch::G, 3, "g"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::B, 2, "s"),
        ],
    );
    let mut scream_patterns = variations(scream_main, scream_fill).to_vec();
    scream_patterns.extend(variations(scream_pick, scream_answer));

    // CEAZY — DARK ORGAN: dark chord stabs and held swells over Em7 | Fmaj7 | Cmaj7 | Dm9. Each chord group
    // owns four slots, so the four-bar cycle stays aligned bar by bar.
    let em7_low: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let em7_open: &[(Pitch, i8)] = &[(Pitch::E, 2), (Pitch::B, 2), (Pitch::D, 3), (Pitch::G, 3)];
    let em7_high: &[(Pitch, i8)] = &[(Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)];
    let fmaj7_low: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)];
    let fmaj7_open: &[(Pitch, i8)] = &[(Pitch::F, 2), (Pitch::C, 3), (Pitch::E, 3), (Pitch::A, 3)];
    let fmaj7_high: &[(Pitch, i8)] = &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)];
    let cmaj7_low: &[(Pitch, i8)] = &[(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let cmaj7_open: &[(Pitch, i8)] = &[(Pitch::C, 2), (Pitch::G, 2), (Pitch::B, 2), (Pitch::E, 3)];
    let cmaj7_high: &[(Pitch, i8)] = &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)];
    let dm9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let dm9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::C, 3),
        (Pitch::E, 3),
        (Pitch::F, 3),
    ];
    let dm9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let low_chords = [em7_low, fmaj7_low, cmaj7_low, dm9_low];
    let open_chords = [em7_open, fmaj7_open, cmaj7_open, dm9_open];
    let high_chords = [em7_high, fmaj7_high, cmaj7_high, dm9_high];
    let mut organ_patterns = Vec::new();
    for index in 0..4 {
        organ_patterns.push(stab_chords(low_chords[index], &[0, 4, 8, 12], 2, 96));
        organ_patterns.push(stab_chords(open_chords[index], &[2, 6, 10, 14], 2, 98));
        organ_patterns.push(held_chord(high_chords[index], 94));
        organ_patterns.push(stab_chords(low_chords[index], &[0, 6, 8, 14], 2, 100));
    }

    // JUNIOR — DARK PAD: long chord swells and the breakdown bed over the same cycle, four voicings per
    // chord.
    let mut pad_patterns = Vec::new();
    for index in 0..4 {
        pad_patterns.push(held_chord(low_chords[index], 96));
        pad_patterns.push(held_chord(open_chords[index], 104));
        pad_patterns.push(held_chord(high_chords[index], 108));
        pad_patterns.push(stab_chords(low_chords[index], &[0, 8], 6, 100));
    }

    // TEXZY — SUB BASS: low-end roots over E, F, C and D, four readings per root — long note, syncopated,
    // driving eighths and a held breakdown root.
    let sub_bars = |root: Pitch, root_oct: i8, fifth: Pitch, fifth_oct: i8| -> [Pattern; 4] {
        [
            note_bar(&[
                (0, root, root_oct, 8, 112, true),
                (8, root, root_oct, 4, 102, false),
                (12, fifth, fifth_oct, 2, 96, false),
                (14, root, root_oct, 2, 98, false),
            ]),
            note_bar(&[
                (0, root, root_oct, 3, 110, true),
                (3, root, root_oct, 2, 100, false),
                (6, fifth, fifth_oct, 2, 96, false),
                (8, root, root_oct, 4, 104, true),
                (12, root, root_oct, 2, 98, false),
                (14, fifth, fifth_oct, 2, 94, false),
            ]),
            note_bar(&[
                (0, root, root_oct, 2, 112, true),
                (2, root, root_oct, 1, 96, false),
                (4, root, root_oct, 2, 102, false),
                (6, fifth, fifth_oct, 1, 94, false),
                (8, root, root_oct, 2, 112, true),
                (10, root, root_oct, 1, 98, false),
                (12, root, root_oct, 2, 102, false),
                (14, fifth, fifth_oct, 1, 94, false),
            ]),
            note_bar(&[(0, root, root_oct, 16, 108, true)]),
        ]
    };
    let mut sub_patterns = Vec::new();
    sub_patterns.extend(sub_bars(Pitch::E, 2, Pitch::B, 2));
    sub_patterns.extend(sub_bars(Pitch::F, 2, Pitch::C, 3));
    sub_patterns.extend(sub_bars(Pitch::C, 2, Pitch::G, 2));
    sub_patterns.extend(sub_bars(Pitch::D, 2, Pitch::A, 2));

    // DRUMS — TECHNO DRUMS: the original 909 groove stays in A1-A8; B1-B8 add the pedal-hat groove, rolls,
    // clap/snare layers, tom fills, the long breakdown snare roll and the ending crash.
    let (groove, turnaround) = hard_techno_drums();
    let pedal_hat_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Rim, &[2, 10], &[]),
        ],
    );
    let build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Snare, &[8, 9, 10, 11, 12, 13, 14, 15], &[12, 14, 15]),
        ],
    );
    let clap_snare_layer = also(
        also(groove, Drum::Clap, &[2, 10], true),
        Drum::Snare,
        &[4, 12],
        true,
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6, 10]),
            (Drum::LowTom, &[11, 12], &[12]),
            (Drum::MidTom, &[13, 14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let drop_tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
            (Drum::Rim, &[10], &[]),
        ],
    );
    let snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[8, 9, 10, 11, 12, 13, 14, 15], &[12, 14, 15]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
        ],
    );
    let long_breakdown_snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Rim, &[2, 10], &[10]),
            (
                Drum::Snare,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[4, 8, 12, 14, 15],
            ),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let mut drum_patterns = drum_variations(groove, turnaround).to_vec();
    drum_patterns.extend([
        pedal_hat_groove,
        build_roll,
        clap_snare_layer,
        tom_fill,
        drop_tom_fill,
        snare_roll,
        long_breakdown_snare_roll,
        ending_crash,
    ]);
    let drums_sidecar: [Pattern; 8] = std::array::from_fn(|slot| drum_patterns[slot]);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. Both 303s get Drive inserts and feed both rack sends; the drums
    // carry compressor and drive inserts, the organ and pad chorus inserts with reverb sends, and the sub
    // bass its drive/compressor pair.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "HARD ACID",
        bank_of(&acid_patterns),
        0.74,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.68, 0.12],
            [false, false],
        ),
        0.30,
        [0.18, 0.16],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.20), (24, 0.36), (48, 0.28), (72, 0.46), (92, 0.58)],
        )],
    }];

    let mut scream_device = saved_device(
        2,
        DeviceKind::Acid,
        "ACID SCREAM",
        bank_of(&scream_patterns),
        0.40,
    );
    scream_device.knobs =
        patches::patch([patches::SQUARE, 0.5, 0.74, 0.84, 0.86, 0.24, 0.60, 0.46]);
    scream_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.32, 0.72, 0.14],
            [false, false],
        ),
        0.28,
        [0.24, 0.28],
    );
    scream_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Accent,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.40), (72, 0.58), (92, 0.66)],
        )],
    }];

    let mut drum_device = saved_device(
        3,
        DeviceKind::Drums,
        "TECHNO DRUMS",
        bank_of(&drum_patterns),
        0.42,
    );
    drum_device.kit = Some("909".to_string());
    let mut drum_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.58, 0.45],
            [true, false],
        ),
        1.0,
        [0.12, 0.0],
    );
    drum_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.34, 0.68, 0.14],
        [false, false],
    );
    drum_mix.sends[1] = 0.35;
    drum_device.mix = drum_mix;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.46), (24, 0.53), (48, 0.47), (72, 0.52), (92, 0.50)],
        )],
    }];

    let mut organ_device = saved_device(
        4,
        DeviceKind::Ceazy,
        "DARK ORGAN",
        bank_of(&organ_patterns),
        0.28,
    );
    organ_device.ceazy.patch = Some("FULL ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.46, 0.66],
            [false, false],
        ),
        0.50,
        [0.52, 0.12],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.58), (48, 0.44), (72, 0.66), (92, 0.74)],
        )],
    }];

    let mut pad_device = saved_device(
        5,
        DeviceKind::Junior,
        "DARK PAD",
        bank_of(&pad_patterns),
        0.26,
    );
    pad_device.junior.patch = Some("DARK CHOIR".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.54, 0.64],
            [false, false],
        ),
        0.55,
        [0.60, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (24, 0.60), (48, 0.46), (72, 0.72), (92, 0.78)],
        )],
    }];

    let mut sub_device = saved_device(
        6,
        DeviceKind::Texzy,
        "SUB BASS",
        bank_of(&sub_patterns),
        0.44,
    );
    sub_device.texzy.patch = Some("SUB BASS".to_string());
    // SUB BASS is ALGO 8 (`patch.algorithm == 7`); a saved `algo` of 0 is an explicit ALGO 1 override.
    sub_device.texzy.algo = 7;
    sub_device.knobs.cutoff = 0.62;
    sub_device.knobs.resonance = 0.12;
    let mut sub_mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.22, 0.72, 0.10],
            [false, false],
        ),
        0.35,
        [0.08, 0.0],
    );
    sub_mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.56, 0.52, 0.45],
        [true, false],
    );
    sub_mix.sends[1] = 0.25;
    sub_device.mix = sub_mix;
    sub_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 6 },
            &[(0, 0.50), (24, 0.54), (48, 0.47), (72, 0.53), (92, 0.50)],
        )],
    }];

    // The 128-bar form: Intro 0-7, Chug 8-23, Build 1 24-31, Drop 1 32-47, Huge Breakdown/Build 48-63,
    // Drop 2 (massive return) 64-79, Groove/Bridge 80-95, Build 3 96-103, Final Drop 104-119, Outro
    // 120-127. The acids drop out through the huge breakdown; the harmonic lanes cycle
    // Em7 | Fmaj7 | Cmaj7 | Dm9 bar by bar and resolve to Em7 on bars 126-127.
    let mut acid_segments: Vec<(Option<usize>, usize)> = Vec::new();
    acid_segments.extend(cycle(&[0, 3, 8, 3, 0, 12, 8, 11], 1)); // Intro
    acid_segments.extend(cycle(&[0, 4, 0, 2, 0, 5, 0, 7], 2)); // Chug
    acid_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 1)); // Build 1
    acid_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Drop 1
    acid_segments.extend([(None, 16)]); // Huge breakdown: no acid
    acid_segments.extend(cycle(&[8, 0, 10, 4, 12, 2, 14, 6], 2)); // Drop 2
    acid_segments.extend(cycle(&[3, 11, 7, 15, 3, 9, 7, 13], 2)); // Groove/Bridge
    acid_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 1)); // Build 3
    acid_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Final Drop
    acid_segments.extend(cycle(&[0, 4, 2, 6, 0, 1, 5, 7], 1)); // Outro
    let acid_form = form(&acid_segments);

    let mut scream_segments: Vec<(Option<usize>, usize)> = Vec::new();
    scream_segments.extend(cycle(&[3, 7], 4)); // Intro
    scream_segments.extend(cycle(&[3, 7, 3, 15, 3, 7, 11, 7], 2)); // Chug
    scream_segments.extend(cycle(&[0, 1, 2, 3, 8, 9, 10, 11], 1)); // Build 1
    scream_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Drop 1
    scream_segments.extend([(None, 16)]); // Huge breakdown
    scream_segments.extend(cycle(&[8, 0, 10, 4, 12, 6, 14, 2], 2)); // Drop 2
    scream_segments.extend(cycle(&[3, 11, 7, 15, 3, 11, 7, 15], 2)); // Groove/Bridge
    scream_segments.extend(cycle(&[0, 1, 2, 3, 8, 9, 10, 11], 1)); // Build 3
    scream_segments.extend(cycle(
        &[0, 1, 8, 9, 2, 3, 10, 11, 4, 5, 12, 13, 6, 7, 14, 15],
        1,
    )); // Final Drop
    scream_segments.extend(cycle(&[0, 3, 8, 11, 7, 15, 3, 7], 1)); // Outro
    let scream_form = form(&scream_segments);

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(cycle(&[0, 4, 0, 5, 0, 4, 0, 7], 1)); // Intro
    drum_segments.extend(cycle(&[0, 0, 3, 0, 8, 2, 0, 10], 2)); // Chug
    drum_segments.extend(cycle(&[8, 9, 8, 9, 12, 13, 12, 13], 1)); // Build 1
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(10), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 2),
        (Some(12), 1),
    ]); // Drop 1, crash at 32 and tom fill at 47
    drum_segments.extend([(Some(2), 8), (Some(14), 8)]); // Huge breakdown: stripped then long snare roll
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 2),
        (Some(10), 1),
        (Some(0), 3),
        (Some(11), 1),
        (Some(0), 3),
        (Some(13), 1),
    ]); // Drop 2, crash at 64 and snare roll at 79
    drum_segments.extend(cycle(&[0, 5, 0, 3, 0, 6, 0, 2], 2)); // Groove/Bridge
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(12), 1),
        (Some(13), 1),
        (Some(12), 1),
        (Some(13), 1),
    ]); // Build 3
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(10), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 3),
        (Some(11), 1),
        (Some(0), 2),
        (Some(12), 1),
    ]); // Final Drop, crash at 104 and tom fill at 119
    drum_segments.extend([
        (Some(0), 2),
        (Some(7), 1),
        (Some(0), 2),
        (Some(6), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]); // Outro, ending on the crash at bar 127
    let drum_form = form(&drum_segments);

    let mut harmonic_segments: Vec<(Option<usize>, usize)> = Vec::new();
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 2)); // Intro: variant 0
    harmonic_segments.extend(cycle(&[1, 5, 9, 13], 4)); // Chug: variant 1
    harmonic_segments.extend(cycle(&[2, 6, 10, 14], 2)); // Build 1: variant 2
    harmonic_segments.extend(cycle(&[3, 7, 11, 15], 4)); // Drop 1: variant 3
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Breakdown: variant 0
    harmonic_segments.extend(cycle(&[1, 5, 9, 13], 4)); // Drop 2: variant 1
    harmonic_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Groove/Bridge: variant 2
    harmonic_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Build 3: variant 3
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Final Drop: variant 0
    harmonic_segments.extend(cycle(&[3, 7, 11, 15, 3, 7], 1)); // Outro bars 120-125
    harmonic_segments.extend([(Some(3), 2)]); // Outro bars 126-127 resolve to Em7
    let harmonic_form = form(&harmonic_segments);
    let organ_form = harmonic_form.clone();
    let pad_form = harmonic_form;

    let mut sub_segments: Vec<(Option<usize>, usize)> = Vec::new();
    sub_segments.extend(cycle(&[0, 4, 8, 12], 2)); // Intro: long roots
    sub_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Chug: long roots
    sub_segments.extend(cycle(&[1, 5, 9, 13], 2)); // Build 1: syncopated
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Drop 1: driving eighths
    sub_segments.extend(cycle(&[3, 7, 11, 15], 4)); // Breakdown: held tension roots
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Drop 2: driving eighths
    sub_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Groove/Bridge: long roots
    sub_segments.extend(cycle(&[1, 5, 9, 13], 2)); // Build 3: syncopated
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Final Drop: driving eighths
    sub_segments.extend(cycle(&[0, 4, 8, 12, 0, 4], 1)); // Outro bars 120-125
    sub_segments.extend([(Some(3), 2)]); // Outro bars 126-127 hold E
    let sub_form = form(&sub_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &scream_form);
    place_form(&mut arrangement, 3, &drum_form);
    place_form(&mut arrangement, 4, &organ_form);
    place_form(&mut arrangement, 5, &pad_form);
    place_form(&mut arrangement, 6, &sub_form);

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song.
    // The two 303s open slowly from dark filters through each build, the huge breakdown sweeps reverb size/damp,
    // delay feedback/tone and both chorus depths, and Master stays a gentle full-length trim.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.78),
                (t(8), 0.785),
                (t(24), 0.79),
                (t(32), 0.795),
                (t(47), 0.795),
                (t(48), 0.78),
                (t(56), 0.785),
                (t(64), 0.80),
                (t(80), 0.79),
                (t(96), 0.785),
                (t(104), 0.805),
                (t(119), 0.805),
                (t(120), 0.79),
                (t(127), 0.785),
                (t(128), 0.78),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.46),
                (t(24), 0.50),
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.42),
                (t(56), 0.68),
                (t(63), 0.94),
                (t(64), 0.86),
                (t(79), 0.78),
                (t(80), 0.60),
                (t(96), 0.52),
                (t(103), 0.76),
                (t(104), 0.86),
                (t(119), 0.88),
                (t(120), 0.62),
                (t(127), 0.54),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.54),
                (t(8), 0.50),
                (t(24), 0.46),
                (t(32), 0.40),
                (t(47), 0.34),
                (t(48), 0.56),
                (t(56), 0.40),
                (t(63), 0.24),
                (t(64), 0.30),
                (t(79), 0.36),
                (t(80), 0.46),
                (t(96), 0.52),
                (t(103), 0.34),
                (t(104), 0.28),
                (t(119), 0.26),
                (t(120), 0.42),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.28),
                (t(24), 0.34),
                (t(32), 0.46),
                (t(47), 0.54),
                (t(48), 0.34),
                (t(56), 0.58),
                (t(63), 0.86),
                (t(64), 0.72),
                (t(79), 0.64),
                (t(80), 0.44),
                (t(96), 0.40),
                (t(103), 0.62),
                (t(104), 0.74),
                (t(119), 0.80),
                (t(120), 0.48),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.48),
                (t(24), 0.54),
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.46),
                (t(56), 0.58),
                (t(63), 0.80),
                (t(64), 0.72),
                (t(80), 0.56),
                (t(96), 0.50),
                (t(103), 0.66),
                (t(104), 0.76),
                (t(119), 0.80),
                (t(128), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.16),
                (t(8), 0.24),
                (t(24), 0.32),
                (t(32), 0.58),
                (t(47), 0.68),
                (t(48), 0.30),
                (t(56), 0.44),
                (t(64), 0.66),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(104), 0.82),
                (t(112), 0.94),
                (t(119), 0.94),
                (t(120), 0.56),
                (t(127), 0.40),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.26),
                (t(24), 0.34),
                (t(32), 0.50),
                (t(47), 0.58),
                (t(48), 0.30),
                (t(56), 0.42),
                (t(64), 0.56),
                (t(80), 0.46),
                (t(96), 0.38),
                (t(104), 0.62),
                (t(112), 0.72),
                (t(119), 0.72),
                (t(120), 0.46),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.36),
                (t(8), 0.42),
                (t(24), 0.50),
                (t(32), 0.66),
                (t(47), 0.74),
                (t(48), 0.44),
                (t(56), 0.56),
                (t(64), 0.68),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(104), 0.78),
                (t(112), 0.86),
                (t(119), 0.86),
                (t(120), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.34),
                (t(24), 0.40),
                (t(32), 0.48),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.50),
                (t(80), 0.40),
                (t(96), 0.36),
                (t(104), 0.54),
                (t(119), 0.58),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.42),
                (t(47), 0.48),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.30),
                (t(104), 0.54),
                (t(119), 0.60),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.50),
                (t(64), 0.66),
                (t(80), 0.56),
                (t(96), 0.48),
                (t(104), 0.72),
                (t(119), 0.78),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(24), 0.36),
                (t(32), 0.48),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.42),
                (t(64), 0.54),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(104), 0.64),
                (t(119), 0.76),
                (t(120), 0.42),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.12),
                (t(16), 0.18),
                (t(32), 0.28),
                (t(47), 0.44),
                (t(48), 0.22),
                (t(64), 0.34),
                (t(80), 0.28),
                (t(96), 0.24),
                (t(104), 0.42),
                (t(119), 0.54),
                (t(120), 0.28),
                (t(128), 0.12),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(24), 0.42),
                (t(32), 0.70),
                (t(47), 0.80),
                (t(48), 0.42),
                (t(56), 0.54),
                (t(64), 0.74),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.86),
                (t(119), 0.90),
                (t(120), 0.60),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(32), 0.56),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.44),
                (t(64), 0.58),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(104), 0.66),
                (t(119), 0.74),
                (t(120), 0.46),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.44),
                (t(24), 0.52),
                (t(32), 0.68),
                (t(47), 0.76),
                (t(48), 0.48),
                (t(56), 0.60),
                (t(64), 0.70),
                (t(80), 0.56),
                (t(96), 0.46),
                (t(104), 0.78),
                (t(119), 0.84),
                (t(120), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.34),
                (t(24), 0.40),
                (t(32), 0.50),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.56),
                (t(119), 0.60),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.38),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(64), 0.42),
                (t(80), 0.34),
                (t(96), 0.28),
                (t(104), 0.50),
                (t(119), 0.56),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.54),
                (t(32), 0.66),
                (t(47), 0.72),
                (t(48), 0.54),
                (t(64), 0.68),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.74),
                (t(119), 0.80),
                (t(128), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.46),
                (t(47), 0.62),
                (t(48), 0.34),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.64),
                (t(119), 0.74),
                (t(120), 0.40),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(47), 0.48),
                (t(48), 0.26),
                (t(64), 0.38),
                (t(80), 0.30),
                (t(96), 0.26),
                (t(104), 0.46),
                (t(119), 0.58),
                (t(120), 0.30),
                (t(128), 0.14),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.44),
                (t(24), 0.48),
                (t(32), 0.54),
                (t(47), 0.60),
                (t(48), 0.42),
                (t(56), 0.50),
                (t(64), 0.58),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(104), 0.62),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.42),
                (t(32), 0.50),
                (t(48), 0.32),
                (t(56), 0.40),
                (t(64), 0.52),
                (t(80), 0.44),
                (t(96), 0.42),
                (t(104), 0.56),
                (t(119), 0.60),
                (t(128), 0.36),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            &[
                (t(0), 0.30),
                (t(16), 0.34),
                (t(32), 0.40),
                (t(48), 0.30),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.34),
                (t(104), 0.50),
                (t(119), 0.54),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.36),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(56), 0.34),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(24), 0.16),
                (t(32), 0.20),
                (t(47), 0.26),
                (t(48), 0.24),
                (t(56), 0.38),
                (t(63), 0.52),
                (t(64), 0.42),
                (t(79), 0.50),
                (t(80), 0.22),
                (t(96), 0.18),
                (t(104), 0.34),
                (t(119), 0.46),
                (t(120), 0.22),
                (t(128), 0.08),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(24), 0.42),
                (t(32), 0.58),
                (t(47), 0.62),
                (t(48), 0.40),
                (t(56), 0.56),
                (t(63), 0.78),
                (t(64), 0.68),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.70),
                (t(119), 0.74),
                (t(120), 0.50),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.22),
                (t(80), 0.36),
                (t(96), 0.24),
                (t(104), 0.32),
                (t(128), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.38),
                (t(32), 0.52),
                (t(47), 0.62),
                (t(48), 0.34),
                (t(56), 0.56),
                (t(63), 0.80),
                (t(64), 0.66),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(104), 0.66),
                (t(119), 0.74),
                (t(120), 0.46),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.14),
                (t(16), 0.22),
                (t(32), 0.32),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(64), 0.38),
                (t(80), 0.30),
                (t(96), 0.26),
                (t(104), 0.46),
                (t(119), 0.54),
                (t(120), 0.28),
                (t(128), 0.14),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.36),
                (t(24), 0.44),
                (t(32), 0.60),
                (t(47), 0.64),
                (t(48), 0.42),
                (t(56), 0.58),
                (t(63), 0.80),
                (t(64), 0.70),
                (t(80), 0.54),
                (t(96), 0.48),
                (t(104), 0.72),
                (t(119), 0.76),
                (t(120), 0.52),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.36),
                (t(48), 0.28),
                (t(64), 0.24),
                (t(80), 0.38),
                (t(96), 0.26),
                (t(104), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(24), 0.42),
                (t(32), 0.56),
                (t(47), 0.66),
                (t(48), 0.38),
                (t(56), 0.60),
                (t(63), 0.84),
                (t(64), 0.70),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.70),
                (t(119), 0.78),
                (t(120), 0.48),
                (t(128), 0.26),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.52),
                (t(32), 0.62),
                (t(48), 0.48),
                (t(64), 0.66),
                (t(80), 0.56),
                (t(96), 0.52),
                (t(104), 0.72),
                (t(119), 0.76),
                (t(120), 0.56),
                (t(128), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.44),
                (t(80), 0.32),
                (t(96), 0.28),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.14),
                (t(32), 0.18),
                (t(48), 0.14),
                (t(64), 0.22),
                (t(80), 0.16),
                (t(96), 0.14),
                (t(104), 0.26),
                (t(119), 0.32),
                (t(120), 0.16),
                (t(128), 0.06),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.64, 0.44, 0.18],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.42, 0.54],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.56,
        eq_mid: 0.48,
        eq_high: 0.50,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            scream_device,
            drum_device,
            organ_device,
            pad_device,
            sub_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Hard Techno Acid",
        state,
        drums: drums_sidecar,
    }
}

/// A shuffle comes from the clock, not the notes: the walk is on the eighths and SWING does the rest.
fn blues() -> Demo {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (4, Pitch::C, 2, ""),
            (6, Pitch::CSharp, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::DSharp, 2, ""),
            (12, Pitch::E, 2, ""),
            (14, Pitch::D, 2, ""),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::A, 1, "g"),
            (4, Pitch::C, 2, ""),
            (6, Pitch::CSharp, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::DSharp, 2, ""),
            (12, Pitch::E, 2, ""),
            (13, Pitch::E, 2, "g"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::D, 2, "s"),
        ],
    );

    // A shuffle is the clock's (this demo swings 0.35), so the ride walks the eighths straight on and the hats sit on the
    // last sixteenth of each beat: the drums lean where the walk leans.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::ClosedHat, &[3, 7, 11, 15], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6], &[0]),
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::LowTom, &[13], &[]),
            (Drum::MidTom, &[14], &[]),
            (Drum::Crash, &[15], &[15]),
        ],
    );
    Demo {
        name: "Blues",
        state: song(
            92.0,
            0.35,
            patches::patch([patches::SQUARE, 0.5, 0.3, 0.34, 0.36, 0.6, 0.3, 0.47]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// Eighths, root and fifth, and one slide into the downbeat: the bass part of a rock band.
fn rock() -> Demo {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::B, 1, ""),
            (6, Pitch::E, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::B, 1, ""),
            (12, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 2, ""),
            (6, Pitch::E, 1, ""),
            (8, Pitch::B, 1, "a"),
            (10, Pitch::E, 1, ""),
            (12, Pitch::E, 1, "s"),
            (14, Pitch::E, 2, ""),
        ],
    );

    // A backbeat: the kick on one and the "and" of two, the snare on two and four, eighth hats over it. The rock band's
    // drums, which is what the bass part was written against.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 8], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8], &[]),
            (Drum::MidTom, &[12, 13], &[]),
            (Drum::LowTom, &[14], &[]),
        ],
    );
    Demo {
        name: "Rock",
        state: song(
            126.0,
            0.0,
            patches::patch([patches::SQUARE, 0.5, 0.46, 0.26, 0.42, 0.52, 0.4, 0.44]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// The ghosts are the line: a funk bass plays around the beat as much as on it.
fn funk() -> Demo {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 1, ""),
            (6, Pitch::G, 1, "g"),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, "g"),
            (10, Pitch::E, 1, ""),
            (12, Pitch::B, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::E, 2, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 1, "s"),
            (6, Pitch::E, 1, "g"),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, ""),
            (12, Pitch::G, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 1, ""),
            (15, Pitch::B, 1, "s"),
        ],
    );

    // The syncopation is the point: the kick around the beat rather than on it, sixteenth hats with the accents on the
    // offbeats, a clave on the last sixteenth of two, and an open hat to close the bar.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Clave, &[7], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 10]),
            (Drum::LowConga, &[11], &[]),
            (Drum::HighConga, &[13], &[]),
        ],
    );
    Demo {
        name: "Funk",
        state: song(
            104.0,
            0.12,
            patches::patch([patches::SAW, 0.5, 0.42, 0.58, 0.62, 0.34, 0.56, 0.88]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// The triplet grid *is* the swing: a walking line over a ride on every quarter, with the shuffle knob left at zero.
///
/// Twelve steps to the bar, so a "sixteenth" here is an eighth-note triplet — the line walks in threes and the ride
/// marks the four beats at steps 1, 4, 7 and 10.
fn acid_jazz() -> Demo {
    let main = line(
        Grid::EighthTriplet,
        &[
            (0, Pitch::A, 1, "a"),
            (1, Pitch::C, 2, ""),
            (2, Pitch::E, 2, ""),
            (3, Pitch::D, 2, "s"),
            (4, Pitch::C, 2, ""),
            (5, Pitch::A, 1, ""),
            (6, Pitch::G, 1, "a"),
            (7, Pitch::E, 1, ""),
            (8, Pitch::D, 1, ""),
            (9, Pitch::C, 1, "s"),
            (10, Pitch::A, 1, ""),
            (11, Pitch::G, 1, ""),
        ],
    );
    let fill = line(
        Grid::EighthTriplet,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::C, 2, ""),
            (3, Pitch::E, 2, "s"),
            (5, Pitch::D, 2, ""),
            (6, Pitch::C, 2, "a"),
            (8, Pitch::A, 1, ""),
            (9, Pitch::G, 1, "s"),
            (11, Pitch::E, 1, ""),
        ],
    );

    // The ride carries the quarter — steps 1, 4, 7 and 10 — with the snare comping late and the kick under the first
    // and the turn into the second half. A hi-hat pedal on two and four, the way a jazz drummer keeps time with the foot,
    // and a brush of shaker through the triplets the line leaves.
    let groove = bar(
        Grid::EighthTriplet,
        &[
            (Drum::Kick, &[0, 7], &[0]),
            (Drum::Snare, &[2, 8], &[8]),
            (Drum::Ride, &[0, 3, 6, 9], &[0]),
            (Drum::ClosedHat, &[3, 9], &[]),
            (Drum::Shaker, &[1, 4, 5, 10], &[]),
        ],
    );
    let turnaround = bar(
        Grid::EighthTriplet,
        &[
            (Drum::Kick, &[0, 9], &[0]),
            (Drum::Snare, &[6, 8, 11], &[11]),
            (Drum::Ride, &[0, 3], &[]),
            (Drum::MidTom, &[10], &[]),
            (Drum::HighTom, &[11], &[]),
        ],
    );
    Demo {
        name: "Acid Jazz",
        state: song(
            140.0,
            0.0,
            // A square at a long decay is the loudest pair of knobs in the set, so its VOLUME is down with its square siblings
            // (0.47 and 0.44): at 0.9 this demo rendered 11.7 dB above the other six, and the level test caught it.
            patches::patch([patches::SQUARE, 0.6, 0.5, 0.45, 0.55, 0.7, 0.4, 0.46]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// Sixteenth slides broken by thirty-second rolls at 152: the fast one, where the bar is twice as long as it looks.
fn fast_acid() -> Demo {
    let main = line(
        Grid::ThirtySecond,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::G, 1, "s"),
            (6, Pitch::E, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::E, 2, "s"),
            (14, Pitch::D, 2, ""),
            (16, Pitch::E, 1, "a"),
            (18, Pitch::E, 1, "g"),
            (20, Pitch::G, 1, "s"),
            (22, Pitch::A, 1, ""),
            (24, Pitch::E, 1, "a"),
            (26, Pitch::C, 2, "s"),
            (28, Pitch::B, 1, ""),
            (30, Pitch::E, 1, "s"),
        ],
    );
    // The roll: every thirty-second for the last quarter of the bar, so the fill is the grid showing off.
    let fill = line(
        Grid::ThirtySecond,
        &[
            (0, Pitch::E, 1, "a"),
            (4, Pitch::E, 1, ""),
            (8, Pitch::E, 2, "a"),
            (12, Pitch::G, 1, ""),
            (16, Pitch::E, 1, "s"),
            (20, Pitch::C, 2, ""),
            (24, Pitch::E, 1, "a"),
            (25, Pitch::E, 1, ""),
            (26, Pitch::E, 1, ""),
            (27, Pitch::E, 1, ""),
            (28, Pitch::E, 2, "s"),
            (29, Pitch::E, 2, ""),
            (30, Pitch::E, 2, "s"),
            (31, Pitch::E, 2, ""),
        ],
    );

    // Kick on every eighth — steps 1, 9, 17, 25 — closed hats on the odd thirty-seconds, snare on the second and
    // fourth beats.
    let odd: &[usize] = &[1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 31];
    let groove = bar(
        Grid::ThirtySecond,
        &[
            (Drum::Kick, &[0, 8, 16, 24], &[0, 16]),
            (Drum::Snare, &[8, 24], &[24]),
            (Drum::ClosedHat, odd, &[5, 13, 21, 29]),
        ],
    );
    let turnaround = bar(
        Grid::ThirtySecond,
        &[
            (Drum::Kick, &[0, 16], &[0]),
            (Drum::Snare, &[24, 28, 30], &[30]),
            (Drum::ClosedHat, &[8, 12, 20], &[]),
            (Drum::OpenHat, &[31], &[31]),
        ],
    );
    Demo {
        name: "Fast Acid",
        state: song(
            152.0,
            0.0,
            patches::patch([patches::SAW, 0.35, 0.28, 0.82, 0.8, 0.6, 0.58, 0.86]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// One authored note of a polyphonic bar: start cell, pitch, octave, length in cells, velocity and accent.
type PlayedNote = (usize, Pitch, i8, u16, u8, bool);

/// One authored step of a monophonic bar: start cell, pitch, octave, length in cells, velocity and accent.
type MonoStep = (usize, Pitch, i8, u8, u8, bool);

/// A sixteenth-grid bar of notes; every step or slot the table does not name is silent.
fn note_bar(table: &[PlayedNote]) -> Pattern {
    note_bar_on(Grid::Sixteenth, table)
}

/// A bar of notes on `grid`, so a roll can sit on the thirty-second grid.
fn note_bar_on(grid: Grid, table: &[PlayedNote]) -> Pattern {
    let mut pattern = Pattern::empty_in(grid);
    for &(start, pitch, octave, length, velocity, accent) in table {
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                velocity,
                accent,
                start as u8,
                length,
            ))
            .expect("a demo bar fits its notes");
    }
    pattern
}

/// One CHOPPER bar from `(cell, slice)` triggers: slice `0..=15` is MIDI 36..=51 on the break's own slice table, as
/// [`acid_core::chopper::play_in_order`] writes it. Beat leans are accented and louder, so every slice bar carries its
/// own performance.
fn slice_bar(table: &[(usize, u8)]) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    for &(start, slice) in table {
        let semitones = i32::from(acid_core::chopper::SLICE_BASE) + i32::from(slice)
            - i32::from(acid_core::pitch::ROOT_MIDI);
        let pitch = Pitch::ALL[semitones.rem_euclid(12) as usize];
        let octave = semitones.div_euclid(12) as i8;
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                if start.is_multiple_of(4) { 118 } else { 104 },
                start.is_multiple_of(4),
                start as u8,
                1,
            ))
            .expect("a demo bar fits its slice triggers");
    }
    pattern
}

/// A broken chord figure: the voicing's notes in order over `starts`, each held `length` cells and accented on the beat.
fn broken_chord(chord: &[(Pitch, i8)], starts: &[usize], length: u16, velocity: u8) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    for (index, &start) in starts.iter().enumerate() {
        let (pitch, octave) = chord[index % chord.len()];
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                velocity,
                start.is_multiple_of(4),
                start as u8,
                length,
            ))
            .expect("a demo bar fits its notes");
    }
    pattern
}

/// Add one triad to `pattern` at `start`, held for `length` cells.
fn add_chord(
    pattern: &mut Pattern,
    start: usize,
    length: u16,
    velocity: u8,
    accent: bool,
    chord: &[(Pitch, i8)],
) {
    for &(pitch, octave) in chord {
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                velocity,
                accent,
                start as u8,
                length,
            ))
            .expect("a demo bar fits its notes");
    }
}

/// A held one-bar chord.
fn held_chord(chord: &[(Pitch, i8)], velocity: u8) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    add_chord(&mut pattern, 0, 16, velocity, false, chord);
    pattern
}

/// Short chord stabs: each start holds the chord for `length` cells, accented on the beat.
fn stab_chords(chord: &[(Pitch, i8)], starts: &[usize], length: u16, velocity: u8) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    for &start in starts {
        add_chord(
            &mut pattern,
            start,
            length,
            velocity,
            start.is_multiple_of(4),
            chord,
        );
    }
    pattern
}

/// A sixteenth-note arpeggio over four chord tones, accented on the beat.
fn arp_bar(tones: &[(Pitch, i8)], velocity: u8) -> Pattern {
    const ORDER: [usize; 16] = [0, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2, 3];
    arp_bar_in_order(tones, velocity, &ORDER)
}

/// A sixteenth-note arpeggio over four chord tones in a chosen order, accented on the beat.
fn arp_bar_in_order(tones: &[(Pitch, i8)], velocity: u8, order: &[usize; 16]) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    for (start, &index) in order.iter().enumerate() {
        let (pitch, octave) = tones[index];
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                velocity,
                start.is_multiple_of(4),
                start as u8,
                1,
            ))
            .expect("a sixteenth arpeggio fits the note table");
    }
    pattern
}

/// A device for the full-song document: its number, kind, name, bank and fader, on the default half.
fn saved_device(
    number: usize,
    kind: DeviceKind,
    name: &str,
    bank: PatternBank,
    volume: f32,
) -> SavedDevice {
    SavedDevice {
        number,
        name: name.to_string(),
        kind: kind.name().to_string(),
        bank,
        knobs: Knobs {
            volume,
            ..Knobs::default()
        },
        ..SavedDevice::default()
    }
}

/// An enabled effect slot at `routing`, with its first three knobs set and the rest at launch.
fn effect_slot(
    kind: EffectKind,
    routing: Routing,
    knobs: [f32; 3],
    switches: [bool; 2],
) -> SavedSlot {
    let launch = kind.launch();
    let mut slot = SavedSlot::new(kind);
    slot.routing = routing.index() as u8;
    slot.on = true;
    slot.knobs = [
        knobs[0], knobs[1], knobs[2], launch[3], launch[4], launch[5],
    ];
    slot.switches = switches;
    slot
}

/// One strip's mix: slot 0 carrying `slot`, its send at `send`, and the two rack sends at `global_sends`.
fn strip_mix(slot: SavedSlot, send: f32, global_sends: [f32; 2]) -> Mix {
    Mix {
        slots: [slot, SavedSlot::default()],
        sends: [send, 0.0],
        global_sends,
        ..Mix::default()
    }
}

/// One lane's bar-by-bar form from `(slot, bars)` runs; `None` leaves the bars empty and adjacent equal slots merge.
fn form(segments: &[(Option<usize>, usize)]) -> Vec<Option<usize>> {
    segments
        .iter()
        .flat_map(|&(slot, bars)| std::iter::repeat_n(slot, bars))
        .collect()
}

/// A slot cycle, one bar per slot, repeated `times` times.
fn cycle(slots: &[usize], times: usize) -> Vec<(Option<usize>, usize)> {
    (0..times)
        .flat_map(|_| slots.iter().map(|&slot| (Some(slot), 1)))
        .collect()
}

/// Place a lane's bars from a per-bar bank-slot form; `None` leaves a bar empty, and adjacent equal slots merge.
fn place_form(arrangement: &mut Arrangement, device: usize, form: &[Option<usize>]) {
    let mut bar = 0;
    while bar < form.len() {
        let Some(slot) = form[bar] else {
            bar += 1;
            continue;
        };
        let start = bar;
        while bar < form.len() && form[bar] == Some(slot) {
            bar += 1;
        }
        arrangement
            .track_mut_or_insert(device)
            .placements
            .push(Placement {
                start_bar: start as u32,
                bars: (bar - start) as u32,
                clip: ClipRef::Bank(PatternBank::id_of(slot)),
            });
    }
}

/// Turn `(tick, value)` pairs into sorted linear automation points.
fn points(pairs: &[(u32, f32)]) -> Vec<AutomationPoint> {
    pairs
        .iter()
        .map(|&(tick, value)| AutomationPoint {
            tick,
            value,
            curve: Curve::Linear,
        })
        .collect()
}

/// An enabled song automation lane.
fn lane(target: AutomationTarget, pairs: &[(u32, f32)]) -> AutomationLane {
    let mut lane = AutomationLane::new(target);
    lane.points = points(pairs);
    lane
}

/// A one-bar clip envelope.
fn clip_envelope(target: AutomationTarget, pairs: &[(u32, f32)]) -> ClipEnvelope {
    let mut envelope = ClipEnvelope::new(target);
    envelope.points = points(pairs);
    envelope
}

/// Feeling Love: a full-rack, 160-bar original interpretation of "I Feel Love"'s C-minor disco pulse.
///
/// Five machines, five banks of sixteen one-bar patterns, a 160-bar linked arrangement (about five minutes at 126 BPM)
/// and song automation — an interpretation in the spirit of the record, not a transcription, and with no external asset.
fn feeling_love() -> Demo {
    const BPM: f32 = 126.0;

    // ACID — BASS PULSE: a 16th-note C-minor pulse with octave jumps and slides. The two authored lines give the
    // bank its main groove, low/high variants, sparser breakdown readings and fills.
    let bass_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (1, Pitch::C, 2, ""),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::DSharp, 2, "s"),
            (4, Pitch::C, 2, "a"),
            (5, Pitch::C, 2, ""),
            (6, Pitch::G, 2, ""),
            (7, Pitch::C, 3, "s"),
            (8, Pitch::C, 2, "a"),
            (9, Pitch::C, 2, ""),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::C, 2, "s"),
            (12, Pitch::G, 2, "a"),
            (13, Pitch::C, 2, ""),
            (14, Pitch::ASharp, 2, ""),
            (15, Pitch::C, 3, "s"),
        ],
    );
    let bass_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 3, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::G, 2, "a"),
            (5, Pitch::C, 2, ""),
            (7, Pitch::DSharp, 2, "s"),
            (8, Pitch::C, 3, "a"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::ASharp, 2, "s"),
            (12, Pitch::G, 2, "a"),
            (13, Pitch::DSharp, 2, ""),
            (14, Pitch::C, 2, ""),
            (15, Pitch::C, 3, "s"),
        ],
    );
    // Two more authored lines for the second set of patterns: a rolling octave figure for verses and builds, and a
    // syncopated dance figure for the drops and final chorus.
    let bass_roll = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (1, Pitch::DSharp, 2, "s"),
            (2, Pitch::C, 2, ""),
            (3, Pitch::G, 2, "s"),
            (4, Pitch::C, 2, "a"),
            (5, Pitch::C, 3, ""),
            (6, Pitch::ASharp, 2, "s"),
            (7, Pitch::G, 2, ""),
            (8, Pitch::C, 2, "a"),
            (9, Pitch::DSharp, 2, "s"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::G, 2, "s"),
            (12, Pitch::C, 2, "a"),
            (13, Pitch::C, 3, ""),
            (14, Pitch::G, 2, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    let bass_dance = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::G, 2, "s"),
            (4, Pitch::C, 3, "a"),
            (5, Pitch::C, 2, ""),
            (6, Pitch::DSharp, 2, ""),
            (7, Pitch::C, 2, "s"),
            (8, Pitch::G, 2, "a"),
            (9, Pitch::C, 2, ""),
            (10, Pitch::C, 3, "s"),
            (11, Pitch::ASharp, 2, ""),
            (12, Pitch::C, 2, "a"),
            (13, Pitch::G, 2, "g"),
            (14, Pitch::DSharp, 2, "s"),
            (15, Pitch::C, 2, ""),
        ],
    );
    let mut bass_patterns = variations(bass_main, bass_fill).to_vec();
    bass_patterns.extend(variations(bass_roll, bass_dance));

    // DRUMS — DISCO DRUMS: four-on-the-floor kick, clap on two and four, offbeat and open hats, a kick-only break and
    // a turnaround fill. The first eight bars are the demo's drum machine side; the next eight add lifts, rolls, a
    // half-time bridge, a sparse break, a ride groove and the ending crash.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let intro_drums = without(groove, Drum::Clap);
    let build_drums = also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false);
    let shaker_drums = also(groove, Drum::Shaker, &[1, 5, 9, 13], false);
    let peak_drums = also(
        also(groove, Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], false),
        Drum::Crash,
        &[0],
        true,
    );
    let kick_only = bar(Grid::Sixteenth, &[(Drum::Kick, &[0, 4, 8, 12], &[0])]);
    let no_closed_hats = without(groove, Drum::ClosedHat);
    let turnaround_drums = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[13], &[]),
            (Drum::MidTom, &[14], &[]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let build_lift = also(
        also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Shaker,
        &[1, 3, 5, 7, 9, 11, 13, 15],
        false,
    );
    let build_roll = also(
        also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Snare,
        &[12, 13, 14, 15],
        false,
    );
    let peak_shaker = also(
        peak_drums,
        Drum::Shaker,
        &[0, 2, 4, 6, 8, 10, 12, 14],
        false,
    );
    let half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Clap, &[12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[0, 4, 12], &[]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let sparse_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let ride_groove = also(
        also(groove, Drum::Ride, &[0, 4, 8, 12], false),
        Drum::Shaker,
        &[2, 6, 10, 14],
        false,
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let drums_sidecar = [
        intro_drums,
        build_drums,
        groove,
        shaker_drums,
        peak_drums,
        kick_only,
        no_closed_hats,
        turnaround_drums,
    ];
    let mut drums = drums_sidecar.to_vec();
    drums.extend([
        build_lift,
        build_roll,
        peak_shaker,
        half_time,
        tom_fill,
        sparse_break,
        ride_groove,
        ending_crash,
    ]);

    // JUNIOR — STRING PAD: held chords over Cm7 | Fm7 | Bb7 | Eb under the 303's C–Eb–G–Bb pulse, with open
    // voicings for the peak and breakdown.
    let string_cm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
    ];
    let string_fm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let string_bb7 = [
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let string_eb = [
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let string_cm7_open = [
        (Pitch::C, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::DSharp, 5),
    ];
    let string_fm7_open = [
        (Pitch::F, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 4),
    ];
    let string_bb7_open = [
        (Pitch::ASharp, 3),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
        (Pitch::D, 5),
    ];
    let string_eb_open = [
        (Pitch::DSharp, 4),
        (Pitch::G, 5),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let string_cm7_high = [
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::G, 5),
        (Pitch::ASharp, 5),
    ];
    let string_fm7_high = [
        (Pitch::F, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 5),
    ];
    let string_bb7_high = [
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
        (Pitch::F, 5),
        (Pitch::GSharp, 5),
    ];
    let string_eb_high = [
        (Pitch::DSharp, 5),
        (Pitch::G, 5),
        (Pitch::ASharp, 5),
        (Pitch::D, 5),
    ];
    let mut string_patterns = vec![
        held_chord(&string_cm7, 96),
        held_chord(&string_fm7, 96),
        held_chord(&string_bb7, 96),
        held_chord(&string_eb, 96),
        held_chord(&string_cm7_open, 104),
        held_chord(&string_fm7_open, 104),
        held_chord(&string_bb7_open, 104),
        held_chord(&string_eb_open, 104),
    ];
    // High shimmering voicings for the drops and bridge, and two-entry swells whose rest between entries opens the bar.
    string_patterns.extend([
        held_chord(&string_cm7_high, 108),
        held_chord(&string_fm7_high, 108),
        held_chord(&string_bb7_high, 108),
        held_chord(&string_eb_high, 108),
        stab_chords(&string_cm7, &[0, 8], 6, 100),
        stab_chords(&string_fm7, &[0, 8], 6, 100),
        stab_chords(&string_bb7, &[0, 8], 6, 100),
        stab_chords(&string_eb, &[0, 8], 6, 100),
    ]);

    // TEXZY — GLASS ARP: sparse high answering figures (slots 0-3) and full 16th-note arpeggios (slots 4-7)
    // over the same Cm7 | Fm7 | Bb7 | Eb progression.
    let arp_cm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
    ];
    let arp_fm7 = [
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
    ];
    let arp_bb7 = [
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let arp_eb = [
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let mut arp_patterns = vec![
        note_bar(&[
            (2, Pitch::G, 5, 2, 92, false),
            (6, Pitch::DSharp, 5, 1, 88, false),
            (10, Pitch::C, 5, 2, 92, false),
            (14, Pitch::ASharp, 5, 1, 96, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 1, 96, true),
            (4, Pitch::C, 5, 2, 90, false),
            (8, Pitch::GSharp, 5, 1, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, false),
        ]),
        note_bar(&[
            (2, Pitch::ASharp, 4, 1, 92, false),
            (7, Pitch::F, 5, 2, 90, false),
            (11, Pitch::D, 5, 1, 90, false),
            (15, Pitch::GSharp, 5, 1, 96, true),
        ]),
        note_bar(&[
            (1, Pitch::G, 5, 2, 92, false),
            (5, Pitch::D, 5, 1, 90, false),
            (9, Pitch::ASharp, 4, 2, 90, false),
            (13, Pitch::DSharp, 5, 1, 94, false),
        ]),
        arp_bar(&arp_cm7, 102),
        arp_bar(&arp_fm7, 102),
        arp_bar(&arp_bb7, 102),
        arp_bar(&arp_eb, 102),
    ];
    // Sparse eighth-note bridge answers (slots 8-11) and full arpeggios in a second contour (slots 12-15).
    const ARP_ORDER_ALT: [usize; 16] = [0, 2, 1, 3, 0, 2, 1, 3, 2, 0, 3, 1, 2, 0, 3, 1];
    arp_patterns.extend([
        note_bar(&[
            (0, Pitch::C, 5, 2, 90, false),
            (4, Pitch::G, 5, 2, 92, false),
            (8, Pitch::DSharp, 5, 2, 88, false),
            (12, Pitch::ASharp, 4, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 90, false),
            (4, Pitch::C, 5, 2, 92, false),
            (8, Pitch::GSharp, 5, 2, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 4, 2, 90, false),
            (4, Pitch::F, 5, 2, 92, false),
            (8, Pitch::D, 5, 2, 88, false),
            (12, Pitch::GSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 90, false),
            (4, Pitch::G, 5, 2, 92, false),
            (8, Pitch::ASharp, 5, 2, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, true),
        ]),
        arp_bar_in_order(&arp_cm7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_fm7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_bb7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_eb, 108, &ARP_ORDER_ALT),
    ]);

    // CEAZY — ORGAN STAB: short stabs (slots 0-3) and held pads (slots 4-7) over the same progression.
    let organ_cm7 = [
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
    ];
    let organ_fm7 = [
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let organ_bb7 = [
        (Pitch::ASharp, 2),
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
    ];
    let organ_eb = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let organ_cm7_held = [
        (Pitch::C, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let organ_fm7_held = [
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let organ_bb7_held = [
        (Pitch::ASharp, 2),
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::D, 4),
    ];
    let organ_eb_held = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let mut organ_patterns = vec![
        stab_chords(&organ_cm7, &[0, 6, 12], 2, 96),
        stab_chords(&organ_fm7, &[2, 8, 14], 2, 94),
        stab_chords(&organ_bb7, &[0, 4, 10], 2, 96),
        stab_chords(&organ_eb, &[4, 8, 12], 2, 94),
        held_chord(&organ_cm7_held, 102),
        held_chord(&organ_fm7_held, 102),
        held_chord(&organ_bb7_held, 102),
        held_chord(&organ_eb_held, 102),
    ];
    // Bouncing one-cell stabs (slots 8-11) for the choruses and bridge, and two-entry held swells (slots 12-15).
    organ_patterns.extend([
        stab_chords(&organ_cm7, &[2, 6, 10, 14], 1, 98),
        stab_chords(&organ_fm7, &[1, 5, 9, 13], 1, 98),
        stab_chords(&organ_bb7, &[3, 7, 11, 15], 1, 98),
        stab_chords(&organ_eb, &[0, 4, 8, 12], 1, 98),
        stab_chords(&organ_cm7_held, &[0, 8], 6, 100),
        stab_chords(&organ_fm7_held, &[0, 8], 6, 100),
        stab_chords(&organ_bb7_held, &[0, 8], 6, 100),
        stab_chords(&organ_eb_held, &[0, 8], 6, 100),
    ]);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. The bass gets a subtle shaper, the drums a compressor insert, the strings and
    // organ light chorus inserts with reverb sends, and the arp an eighth-note delay send plus both rack sends.
    let mut bass_device = saved_device(
        1,
        DeviceKind::Acid,
        "BASS PULSE",
        bank_of(&bass_patterns),
        0.82,
    );
    bass_device.knobs = patches::patch([patches::SAW, 0.5, 0.38, 0.58, 0.66, 0.42, 0.55, 0.82]);
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.28, 0.75, 0.10],
            [false, false],
        ),
        0.30,
        [0.14, 0.0],
    );
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.66), (72, 0.44), (90, 0.38)],
        )],
    }];

    let mut drum_device = saved_device(2, DeviceKind::Drums, "DISCO DRUMS", bank_of(&drums), 0.78);
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.05, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 2 },
            &[(0, 0.50), (32, 0.55), (72, 0.45), (95, 0.50)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "STRING PAD",
        bank_of(&string_patterns),
        0.58,
    );
    pad_device.junior.patch = Some("STRING PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.65,
        [0.55, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.44), (32, 0.72), (60, 0.52), (90, 0.78)],
        )],
    }];

    let mut arp_device = saved_device(
        4,
        DeviceKind::Texzy,
        "GLASS ARP",
        bank_of(&arp_patterns),
        0.48,
    );
    arp_device.texzy.patch = Some("GLASS BELL".to_string());
    // GLASS BELL is ALGO 6 (stored index 5); keep the saved override in step with the patch.
    arp_device.texzy.algo = 5;
    arp_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.45, 0.60],
            [false, false],
        ),
        0.35,
        [0.25, 0.20],
    );
    arp_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::EnvMod,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (90, 0.66)],
        )],
    }];

    let mut organ_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "ORGAN STAB",
        bank_of(&organ_patterns),
        0.52,
    );
    organ_device.ceazy.patch = Some("ORGAN CHORD".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.25, 0.35, 0.70],
            [false, false],
        ),
        0.45,
        [0.30, 0.0],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (32, 0.72), (64, 0.54), (90, 0.80)],
        )],
    }];

    // The 160-bar form, section by section. Bars are 0-based: Intro 0-7, Verse 1 8-23, Build 1 24-31, Chorus 1
    // 32-47, Verse 2 48-63, Breakdown 1 64-71 (drums kick-only), Build 2 72-79, Chorus 2 / Drop 1 80-95, Breakdown 2 /
    // Bridge 96-103, Instrumental bridge 104-119, Final build 120-135, Final chorus / Drop 2 136-151, Outro / Ending
    // 152-159. Each lane's slots are indexes into its own sixteen-pattern bank.
    let bass_form = form(&[
        // Intro
        (Some(1), 4),
        (Some(0), 4),
        // Verse 1
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        // Build 1
        (Some(0), 2),
        (Some(8), 2),
        (Some(10), 2),
        (Some(12), 2),
        // Chorus 1
        (Some(2), 4),
        (Some(6), 4),
        (Some(2), 4),
        (Some(6), 4),
        // Verse 2
        (Some(8), 3),
        (Some(4), 1),
        (Some(8), 3),
        (Some(6), 1),
        (Some(12), 3),
        (Some(4), 1),
        (Some(12), 3),
        (Some(6), 1),
        // Breakdown 1
        (Some(3), 8),
        // Build 2
        (Some(8), 2),
        (Some(10), 2),
        (Some(12), 2),
        (Some(14), 2),
        // Chorus 2 / Drop 1
        (Some(14), 4),
        (Some(12), 4),
        (Some(6), 4),
        (Some(14), 4),
        // Breakdown 2 / Bridge
        (Some(9), 4),
        (Some(15), 4),
        // Instrumental bridge
        (Some(11), 4),
        (Some(8), 4),
        (Some(12), 4),
        (Some(13), 4),
        // Final build
        (Some(0), 4),
        (Some(8), 4),
        (Some(12), 4),
        (Some(14), 4),
        // Final chorus / Drop 2
        (Some(14), 4),
        (Some(6), 4),
        (Some(14), 4),
        (Some(2), 4),
        // Outro / Ending
        (Some(0), 2),
        (Some(1), 2),
        (Some(5), 2),
        (Some(7), 1),
        (Some(3), 1),
    ]);
    let drum_form = form(&[
        // Intro
        (Some(0), 4),
        (Some(1), 4),
        // Verse 1
        (Some(2), 6),
        (Some(6), 2),
        (Some(3), 4),
        (Some(2), 4),
        // Build 1
        (Some(1), 2),
        (Some(8), 2),
        (Some(3), 2),
        (Some(9), 2),
        // Chorus 1
        (Some(4), 8),
        (Some(10), 4),
        (Some(4), 2),
        (Some(12), 1),
        (Some(7), 1),
        // Verse 2
        (Some(14), 4),
        (Some(12), 4),
        (Some(3), 4),
        (Some(14), 2),
        (Some(7), 2),
        // Breakdown 1
        (Some(5), 8),
        // Build 2
        (Some(1), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(12), 2),
        // Chorus 2 / Drop 1
        (Some(10), 8),
        (Some(4), 6),
        (Some(12), 1),
        (Some(7), 1),
        // Breakdown 2 / Bridge
        (Some(13), 8),
        // Instrumental bridge
        (Some(11), 4),
        (Some(2), 4),
        (Some(12), 4),
        (Some(3), 4),
        // Final build
        (Some(1), 4),
        (Some(8), 4),
        (Some(9), 4),
        (Some(12), 4),
        // Final chorus / Drop 2
        (Some(10), 4),
        (Some(4), 4),
        (Some(10), 4),
        (Some(12), 4),
        // Outro / Ending
        (Some(2), 2),
        (Some(3), 3),
        (Some(12), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]);
    let mut string_segments: Vec<(Option<usize>, usize)> = vec![(None, 8)];
    string_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    string_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 1
    string_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 2 second half
    string_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 1
    string_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Build 2
    string_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus 2
    string_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    string_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Instrumental bridge
    string_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Final build
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final chorus first half
    string_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final chorus second half
    string_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(0), 2),
    ]); // Outro / Ending
    let string_form = form(&string_segments);
    let mut arp_segments: Vec<(Option<usize>, usize)> = Vec::new();
    arp_segments.extend([(Some(0), 4), (Some(1), 4)]); // Intro
    arp_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 1 answers
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 1 arps
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus 1 first half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus 1 second half
    arp_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 2 second half
    arp_segments.extend([(Some(0), 2), (Some(1), 2), (Some(2), 2), (Some(3), 2)]); // Breakdown 1
    arp_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Build 2
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus 2 first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus 2 second half
    arp_segments.extend([(Some(8), 2), (Some(9), 2), (Some(10), 2), (Some(11), 2)]); // Breakdown 2
    arp_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Bridge first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge second half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final build first half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final build second half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final chorus first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final chorus second half
    arp_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 2),
    ]); // Outro / Ending
    let arp_form = form(&arp_segments);
    let mut organ_segments: Vec<(Option<usize>, usize)> = vec![(None, 8)];
    organ_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1
    organ_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus 1
    organ_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    organ_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Verse 2 second half
    organ_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Breakdown 1
    organ_segments.extend([(Some(8), 2), (Some(9), 2), (Some(10), 2), (Some(11), 2)]); // Build 2
    organ_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 2
    organ_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Instrumental bridge
    organ_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Final build
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Final chorus
    organ_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(4), 2),
    ]); // Outro / Ending
    let organ_form = form(&organ_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bass_form);
    place_form(&mut arrangement, 2, &drum_form);
    place_form(&mut arrangement, 3, &string_form);
    place_form(&mut arrangement, 4, &arp_form);
    place_form(&mut arrangement, 5, &organ_form);

    // Song automation, in absolute ticks: 96 per bar and 160 bars = 15360. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95, within 1.5 dB), the bass filter and drive carry the low-end arc, and the
    // strings, arp, organ and drums breathe through chorus depth, delay feedback, sends and the rack reverb/delay.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.88),
                (t(16), 0.91),
                (t(24), 0.86),
                (t(28), 0.91),
                (t(32), 0.95),
                (t(40), 0.95),
                (t(48), 0.91),
                (t(56), 0.93),
                (t(60), 0.90),
                (t(64), 0.80),
                (t(68), 0.82),
                (t(72), 0.85),
                (t(76), 0.91),
                (t(80), 0.95),
                (t(88), 0.95),
                (t(92), 0.93),
                (t(96), 0.82),
                (t(104), 0.88),
                (t(112), 0.91),
                (t(120), 0.87),
                (t(128), 0.92),
                (t(132), 0.94),
                (t(136), 0.95),
                (t(144), 0.94),
                (t(148), 0.92),
                (t(152), 0.90),
                (t(156), 0.86),
                (t(160), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.52),
                (t(28), 0.62),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.68),
                (t(47), 0.74),
                (t(48), 0.58),
                (t(56), 0.56),
                (t(60), 0.62),
                (t(64), 0.68),
                (t(72), 0.64),
                (t(76), 0.70),
                (t(80), 0.72),
                (t(88), 0.72),
                (t(94), 0.70),
                (t(95), 0.76),
                (t(96), 0.70),
                (t(104), 0.62),
                (t(112), 0.66),
                (t(120), 0.62),
                (t(128), 0.68),
                (t(136), 0.74),
                (t(144), 0.72),
                (t(150), 0.72),
                (t(151), 0.78),
                (t(152), 0.66),
                (t(156), 0.58),
                (t(160), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.48),
                (t(32), 0.42),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(64), 0.34),
                (t(72), 0.42),
                (t(80), 0.38),
                (t(95), 0.26),
                (t(96), 0.36),
                (t(112), 0.42),
                (t(120), 0.44),
                (t(136), 0.38),
                (t(151), 0.26),
                (t(152), 0.40),
                (t(156), 0.46),
                (t(160), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.10),
                (t(32), 0.14),
                (t(64), 0.22),
                (t(80), 0.16),
                (t(96), 0.26),
                (t(136), 0.18),
                (t(151), 0.28),
                (t(160), 0.10),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.26),
                (t(8), 0.30),
                (t(16), 0.34),
                (t(24), 0.32),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.54),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(64), 0.30),
                (t(72), 0.36),
                (t(76), 0.48),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.58),
                (t(95), 0.68),
                (t(96), 0.34),
                (t(104), 0.40),
                (t(112), 0.50),
                (t(120), 0.46),
                (t(128), 0.56),
                (t(136), 0.64),
                (t(144), 0.60),
                (t(150), 0.60),
                (t(151), 0.72),
                (t(152), 0.42),
                (t(156), 0.32),
                (t(160), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.62),
                (t(48), 0.50),
                (t(64), 0.44),
                (t(80), 0.66),
                (t(96), 0.46),
                (t(112), 0.60),
                (t(136), 0.70),
                (t(152), 0.54),
                (t(160), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.26),
                (t(4), 0.38),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(28), 0.72),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(44), 0.88),
                (t(46), 0.82),
                (t(48), 0.64),
                (t(56), 0.68),
                (t(64), 0.44),
                (t(72), 0.48),
                (t(76), 0.72),
                (t(80), 0.90),
                (t(88), 0.93),
                (t(94), 0.88),
                (t(96), 0.42),
                (t(104), 0.52),
                (t(112), 0.66),
                (t(120), 0.58),
                (t(128), 0.80),
                (t(132), 0.92),
                (t(136), 0.96),
                (t(144), 0.94),
                (t(152), 0.70),
                (t(156), 0.48),
                (t(160), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.34),
                (t(56), 0.36),
                (t(64), 0.20),
                (t(72), 0.24),
                (t(76), 0.40),
                (t(80), 0.52),
                (t(88), 0.56),
                (t(96), 0.22),
                (t(104), 0.30),
                (t(112), 0.38),
                (t(120), 0.32),
                (t(126), 0.44),
                (t(132), 0.52),
                (t(136), 0.56),
                (t(144), 0.52),
                (t(152), 0.38),
                (t(156), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.46),
                (t(16), 0.52),
                (t(24), 0.48),
                (t(28), 0.60),
                (t(32), 0.68),
                (t(40), 0.72),
                (t(48), 0.52),
                (t(56), 0.56),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(76), 0.58),
                (t(80), 0.70),
                (t(88), 0.74),
                (t(96), 0.36),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(120), 0.52),
                (t(128), 0.66),
                (t(136), 0.76),
                (t(144), 0.72),
                (t(152), 0.56),
                (t(156), 0.42),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.52),
                (t(8), 0.58),
                (t(16), 0.66),
                (t(24), 0.60),
                (t(28), 0.70),
                (t(32), 0.80),
                (t(40), 0.84),
                (t(48), 0.68),
                (t(56), 0.72),
                (t(64), 0.46),
                (t(72), 0.52),
                (t(76), 0.68),
                (t(80), 0.82),
                (t(88), 0.86),
                (t(96), 0.48),
                (t(104), 0.58),
                (t(112), 0.70),
                (t(120), 0.64),
                (t(128), 0.76),
                (t(136), 0.86),
                (t(144), 0.82),
                (t(152), 0.68),
                (t(156), 0.56),
                (t(160), 0.48),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.18),
                (t(80), 0.40),
                (t(96), 0.20),
                (t(112), 0.30),
                (t(136), 0.42),
                (t(152), 0.28),
                (t(160), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(24), 0.44),
                (t(28), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.64),
                (t(48), 0.52),
                (t(64), 0.38),
                (t(72), 0.44),
                (t(76), 0.54),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.66),
                (t(96), 0.40),
                (t(104), 0.48),
                (t(120), 0.46),
                (t(128), 0.54),
                (t(136), 0.60),
                (t(148), 0.64),
                (t(152), 0.54),
                (t(156), 0.40),
                (t(160), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.36),
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.42),
                (t(28), 0.50),
                (t(32), 0.54),
                (t(46), 0.60),
                (t(48), 0.48),
                (t(64), 0.32),
                (t(72), 0.40),
                (t(76), 0.50),
                (t(80), 0.56),
                (t(94), 0.62),
                (t(96), 0.34),
                (t(104), 0.44),
                (t(120), 0.42),
                (t(128), 0.52),
                (t(136), 0.58),
                (t(148), 0.62),
                (t(152), 0.50),
                (t(156), 0.38),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(16), 0.14),
                (t(24), 0.12),
                (t(28), 0.20),
                (t(32), 0.24),
                (t(40), 0.26),
                (t(44), 0.30),
                (t(47), 0.52),
                (t(48), 0.24),
                (t(56), 0.22),
                (t(64), 0.50),
                (t(68), 0.46),
                (t(72), 0.28),
                (t(76), 0.34),
                (t(80), 0.28),
                (t(88), 0.32),
                (t(92), 0.34),
                (t(95), 0.55),
                (t(96), 0.55),
                (t(102), 0.44),
                (t(104), 0.28),
                (t(112), 0.30),
                (t(120), 0.26),
                (t(128), 0.36),
                (t(136), 0.32),
                (t(143), 0.38),
                (t(151), 0.62),
                (t(152), 0.44),
                (t(156), 0.32),
                (t(159), 0.50),
                (t(160), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.04),
                (t(16), 0.10),
                (t(32), 0.16),
                (t(46), 0.22),
                (t(47), 0.38),
                (t(48), 0.16),
                (t(64), 0.18),
                (t(72), 0.20),
                (t(80), 0.22),
                (t(94), 0.28),
                (t(95), 0.42),
                (t(96), 0.20),
                (t(112), 0.24),
                (t(136), 0.24),
                (t(150), 0.30),
                (t(151), 0.44),
                (t(152), 0.22),
                (t(160), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(16), 0.40),
                (t(24), 0.32),
                (t(28), 0.46),
                (t(32), 0.56),
                (t(40), 0.60),
                (t(48), 0.44),
                (t(56), 0.48),
                (t(64), 0.26),
                (t(72), 0.34),
                (t(76), 0.50),
                (t(80), 0.62),
                (t(88), 0.64),
                (t(96), 0.28),
                (t(104), 0.40),
                (t(112), 0.52),
                (t(120), 0.44),
                (t(128), 0.58),
                (t(136), 0.66),
                (t(144), 0.62),
                (t(152), 0.52),
                (t(156), 0.36),
                (t(160), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.16),
                (t(80), 0.38),
                (t(96), 0.18),
                (t(112), 0.30),
                (t(136), 0.40),
                (t(152), 0.26),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.36),
                (t(16), 0.48),
                (t(24), 0.42),
                (t(28), 0.60),
                (t(32), 0.70),
                (t(40), 0.74),
                (t(46), 0.74),
                (t(47), 0.78),
                (t(48), 0.54),
                (t(56), 0.52),
                (t(60), 0.60),
                (t(64), 0.62),
                (t(72), 0.56),
                (t(76), 0.68),
                (t(80), 0.74),
                (t(88), 0.76),
                (t(94), 0.74),
                (t(95), 0.78),
                (t(96), 0.64),
                (t(104), 0.58),
                (t(112), 0.68),
                (t(120), 0.62),
                (t(128), 0.72),
                (t(136), 0.78),
                (t(144), 0.76),
                (t(150), 0.74),
                (t(151), 0.78),
                (t(152), 0.68),
                (t(156), 0.54),
                (t(160), 0.26),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.48),
                (t(32), 0.58),
                (t(40), 0.62),
                (t(48), 0.38),
                (t(56), 0.42),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(76), 0.56),
                (t(80), 0.68),
                (t(88), 0.70),
                (t(94), 0.66),
                (t(95), 0.74),
                (t(96), 0.46),
                (t(104), 0.42),
                (t(112), 0.56),
                (t(120), 0.50),
                (t(128), 0.64),
                (t(136), 0.72),
                (t(144), 0.68),
                (t(152), 0.50),
                (t(156), 0.34),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.28),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.46),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(48), 0.36),
                (t(56), 0.40),
                (t(64), 0.26),
                (t(72), 0.32),
                (t(76), 0.48),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.56),
                (t(95), 0.66),
                (t(96), 0.32),
                (t(104), 0.36),
                (t(112), 0.48),
                (t(120), 0.42),
                (t(128), 0.54),
                (t(136), 0.62),
                (t(144), 0.58),
                (t(152), 0.42),
                (t(156), 0.30),
                (t(160), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.58),
                (t(32), 0.68),
                (t(48), 0.52),
                (t(64), 0.44),
                (t(80), 0.72),
                (t(96), 0.48),
                (t(112), 0.64),
                (t(136), 0.76),
                (t(152), 0.56),
                (t(160), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.22),
                (t(16), 0.28),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(32), 0.44),
                (t(40), 0.48),
                (t(46), 0.56),
                (t(47), 0.72),
                (t(48), 0.34),
                (t(56), 0.36),
                (t(64), 0.40),
                (t(72), 0.34),
                (t(76), 0.48),
                (t(80), 0.56),
                (t(88), 0.60),
                (t(94), 0.62),
                (t(95), 0.76),
                (t(96), 0.42),
                (t(104), 0.38),
                (t(112), 0.50),
                (t(120), 0.46),
                (t(128), 0.58),
                (t(136), 0.66),
                (t(144), 0.64),
                (t(150), 0.66),
                (t(151), 0.78),
                (t(152), 0.50),
                (t(156), 0.34),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.12),
                (t(8), 0.16),
                (t(16), 0.22),
                (t(24), 0.22),
                (t(28), 0.30),
                (t(32), 0.38),
                (t(40), 0.42),
                (t(46), 0.48),
                (t(47), 0.62),
                (t(48), 0.28),
                (t(56), 0.30),
                (t(64), 0.32),
                (t(72), 0.28),
                (t(76), 0.40),
                (t(80), 0.48),
                (t(88), 0.52),
                (t(94), 0.54),
                (t(95), 0.68),
                (t(96), 0.34),
                (t(104), 0.32),
                (t(112), 0.44),
                (t(120), 0.40),
                (t(128), 0.50),
                (t(136), 0.58),
                (t(144), 0.56),
                (t(150), 0.58),
                (t(151), 0.70),
                (t(152), 0.44),
                (t(156), 0.30),
                (t(160), 0.14),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(64), 0.22),
                (t(72), 0.28),
                (t(76), 0.44),
                (t(80), 0.52),
                (t(88), 0.56),
                (t(96), 0.24),
                (t(104), 0.36),
                (t(112), 0.48),
                (t(120), 0.42),
                (t(128), 0.54),
                (t(136), 0.60),
                (t(144), 0.58),
                (t(152), 0.46),
                (t(156), 0.32),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.32),
                (t(48), 0.24),
                (t(64), 0.14),
                (t(80), 0.36),
                (t(96), 0.16),
                (t(112), 0.28),
                (t(136), 0.38),
                (t(152), 0.24),
                (t(160), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.22),
                (t(8), 0.30),
                (t(16), 0.38),
                (t(24), 0.34),
                (t(28), 0.48),
                (t(32), 0.56),
                (t(40), 0.60),
                (t(46), 0.62),
                (t(47), 0.74),
                (t(48), 0.42),
                (t(56), 0.44),
                (t(64), 0.48),
                (t(72), 0.46),
                (t(76), 0.58),
                (t(80), 0.64),
                (t(88), 0.68),
                (t(94), 0.66),
                (t(95), 0.76),
                (t(96), 0.50),
                (t(104), 0.44),
                (t(112), 0.58),
                (t(120), 0.52),
                (t(128), 0.64),
                (t(136), 0.72),
                (t(144), 0.70),
                (t(150), 0.70),
                (t(151), 0.78),
                (t(152), 0.58),
                (t(156), 0.42),
                (t(160), 0.22),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.85,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.60, 0.45, 0.15],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.35, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.55,
        eq_mid: 0.5,
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bass_device,
            drum_device,
            pad_device,
            arp_device,
            organ_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Feeling Love",
        state,
        drums: drums_sidecar,
    }
}

/// Stay: a full-rack, 96-bar original interpretation in the spirit of Sly and the Family Stone's "If You Want Me to
/// Stay" — a laid-back B Dorian funk/soul groove at 104 BPM.
///
/// The patterns below are written here, not transcribed from the record: a syncopated clavinet and bass hook, live-feel
/// drums, warm Rhodes chords and horn answers over a Bm/E vamp. The form runs intro, verse, build, chorus, breakdown,
/// build, peak chorus, bridge and a resolving outro in about three minutes forty-two seconds.
fn stay() -> Demo {
    const BPM: f32 = 104.0;

    // JUNIOR — FUNK BASS: the syncopated bass hook, its E/F#m/A/Em answers, fills and octave-up readings.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_lines = [
        // 0 — B Dorian hook: octave pops, accents and ghost notes around the beat.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (1, Pitch::B, 1, "g"),
            (2, Pitch::D, 1, ""),
            (3, Pitch::B, 1, "g"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::FSharp, 1, ""),
            (7, Pitch::B, 1, "s"),
            (8, Pitch::B, 1, "a"),
            (9, Pitch::B, 2, "g"),
            (10, Pitch::A, 1, ""),
            (11, Pitch::B, 1, "s"),
            (12, Pitch::D, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::B, 1, "s"),
        ]),
        // 1 — E answer: the dominant side of the vamp.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::GSharp, 1, ""),
            (4, Pitch::B, 1, ""),
            (6, Pitch::E, 1, "s"),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::D, 1, "g"),
            (10, Pitch::B, 1, ""),
            (12, Pitch::GSharp, 1, ""),
            (14, Pitch::E, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 2 — sparse B reading for breakdowns.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (2, Pitch::B, 1, "g"),
            (4, Pitch::D, 1, ""),
            (8, Pitch::B, 1, "a"),
            (10, Pitch::FSharp, 1, "g"),
            (12, Pitch::E, 1, ""),
            (14, Pitch::D, 1, ""),
            (15, Pitch::B, 1, "s"),
        ]),
        // 3 — F#m chorus line.
        bass(&[
            (0, Pitch::FSharp, 1, "a"),
            (2, Pitch::FSharp, 1, "g"),
            (3, Pitch::A, 1, ""),
            (4, Pitch::CSharp, 2, ""),
            (6, Pitch::FSharp, 1, "s"),
            (8, Pitch::FSharp, 2, "a"),
            (9, Pitch::E, 1, "g"),
            (10, Pitch::CSharp, 2, ""),
            (12, Pitch::A, 1, ""),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::FSharp, 1, "s"),
        ]),
        // 4 — A chorus line.
        bass(&[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, "g"),
            (3, Pitch::CSharp, 2, ""),
            (4, Pitch::E, 2, ""),
            (6, Pitch::A, 1, "s"),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::GSharp, 1, "g"),
            (10, Pitch::E, 2, ""),
            (12, Pitch::CSharp, 2, ""),
            (14, Pitch::A, 1, ""),
            (15, Pitch::A, 1, "s"),
        ]),
        // 5 — B walk-up fill.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (2, Pitch::B, 1, ""),
            (3, Pitch::D, 1, "s"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::FSharp, 1, "s"),
            (8, Pitch::GSharp, 1, "a"),
            (9, Pitch::A, 1, ""),
            (10, Pitch::B, 1, ""),
            (11, Pitch::B, 2, "s"),
            (12, Pitch::A, 1, "a"),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 6 — Em bridge reading.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (4, Pitch::G, 1, ""),
            (6, Pitch::B, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::D, 1, "g"),
            (12, Pitch::B, 1, ""),
            (14, Pitch::G, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 7 — E cadence into the final resolution.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::B, 1, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::D, 1, ""),
            (8, Pitch::GSharp, 1, ""),
            (10, Pitch::B, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (14, Pitch::D, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
    ];
    let mut bass_patterns = bass_lines.to_vec();
    // Slots 8–14 are the octave-up readings the choruses and builds use.
    bass_patterns.extend(bass_lines[..7].iter().map(|line| line.transposed(12)));
    // Slot 15 — the final E pedal under the held Bm chord (the Bm/E resolution) so the last bar stops cleanly.
    bass_patterns.push(bass(&[
        (0, Pitch::E, 1, "a"),
        (6, Pitch::E, 1, "g"),
        (8, Pitch::E, 1, "a"),
        (12, Pitch::E, 1, ""),
        (15, Pitch::E, 1, "s"),
    ]));

    // DRUMS — FUNKY DRUMS: laid-back live-feel kit, sidecar first eight then lifts, half-time and ending patterns.
    let intro_drums = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::ClosedHat, &[2, 4, 6, 10, 12, 14], &[6, 14]),
        ],
    );
    let main_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let verse_groove = without(main_groove, Drum::OpenHat);
    let chorus_groove = also(main_groove, Drum::Shaker, &[1, 5, 9, 13], false);
    let peak_groove = also(
        also(chorus_groove, Drum::Crash, &[0], true),
        Drum::OpenHat,
        &[7, 15],
        true,
    );
    let thin_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
        ],
    );
    let build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[0, 2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[14], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 10]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let drums_sidecar = [
        intro_drums,
        main_groove,
        verse_groove,
        chorus_groove,
        peak_groove,
        thin_break,
        build_roll,
        turnaround,
    ];
    let build_lift = also(
        main_groove,
        Drum::Shaker,
        &[1, 3, 5, 7, 9, 11, 13, 15],
        false,
    );
    let chorus_alt = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[]),
        ],
    );
    let ride_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Shaker, &[3, 7, 11, 15], &[]),
        ],
    );
    let half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Rim, &[4, 12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
            (Drum::Shaker, &[4, 12], &[]),
        ],
    );
    let bridge_sparse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let final_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let mut drums = drums_sidecar.to_vec();
    drums.extend([
        build_lift,
        chorus_alt,
        ride_groove,
        half_time,
        bridge_sparse,
        tom_fill,
        ending_crash,
        final_crash,
    ]);

    // Shared voicings used by clavinet, Rhodes and horns, so a voicing change reaches every machine that plays it.
    let voicing_bm7 = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let voicing_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let voicing_em = [(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let voicing_fsh = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let voicing_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    // CEAZY — CLAVINET: short syncopated clavinet chords over the Bm/E/F#m/A vamp and the Em bridge.
    let clav_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let clav_bm7 = voicing_bm7;
    let clav_e = voicing_e;
    let clav_em = voicing_em;
    let clav_fsh = voicing_fsh;
    let clav_a = voicing_a;
    let clav_patterns = vec![
        stab_chords(&clav_bm, &[0, 6, 10], 2, 100),
        stab_chords(&clav_e, &[2, 8, 12], 2, 100),
        stab_chords(&clav_bm, &[0, 4, 7, 12], 1, 104),
        stab_chords(&clav_e, &[0, 6, 14], 2, 100),
        stab_chords(&clav_bm7, &[2, 5, 8, 11, 14], 1, 104),
        stab_chords(&clav_e, &[0, 3, 6, 9, 12, 15], 1, 102),
        stab_chords(&clav_fsh, &[1, 4, 7, 10, 13], 1, 100),
        stab_chords(&clav_a, &[0, 3, 6, 10, 12], 1, 100),
        stab_chords(&clav_bm, &[0, 8], 4, 96),
        stab_chords(&clav_e, &[4, 12], 4, 94),
        stab_chords(&clav_em, &[0, 6], 3, 94),
        stab_chords(&clav_bm, &[2, 10], 2, 96),
        stab_chords(&clav_bm7, &[0, 4], 3, 100),
        stab_chords(&clav_e, &[0, 8, 12], 2, 98),
        stab_chords(&clav_em, &[2, 6, 10, 14], 1, 98),
        held_chord(&clav_bm7, 102),
    ];

    // CORGY — RHODES: the electric-piano chord bed.
    let rh_bm = voicing_bm7;
    let rh_e = voicing_e;
    let rh_fsh = voicing_fsh;
    let rh_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let rh_bm_open = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let rh_e_open = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::GSharp, 3),
        (Pitch::D, 4),
    ];
    let rh_fsh_open = [
        (Pitch::FSharp, 2),
        (Pitch::CSharp, 3),
        (Pitch::A, 3),
        (Pitch::E, 4),
    ];
    let rh_a_open = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::CSharp, 4),
        (Pitch::B, 4),
    ];
    let rh_bm_hi = [
        (Pitch::B, 4),
        (Pitch::D, 5),
        (Pitch::FSharp, 5),
        (Pitch::A, 5),
    ];
    let rh_e_hi = [
        (Pitch::E, 4),
        (Pitch::GSharp, 4),
        (Pitch::B, 4),
        (Pitch::D, 5),
    ];
    let rh_em = voicing_em;
    let rh_bm_final = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let rhodes_patterns = vec![
        held_chord(&rh_bm, 96),
        held_chord(&rh_e, 96),
        held_chord(&rh_fsh, 96),
        held_chord(&rh_a, 96),
        held_chord(&rh_bm_open, 100),
        held_chord(&rh_e_open, 100),
        held_chord(&rh_fsh_open, 100),
        held_chord(&rh_a_open, 100),
        stab_chords(&rh_bm, &[0, 6, 12], 3, 98),
        stab_chords(&rh_e, &[2, 8, 14], 3, 98),
        stab_chords(&rh_fsh, &[0, 8], 6, 98),
        stab_chords(&rh_a, &[4, 12], 4, 98),
        held_chord(&rh_bm_hi, 104),
        held_chord(&rh_e_hi, 104),
        held_chord(&rh_em, 98),
        held_chord(&rh_bm_final, 108),
    ];

    // TEXZY — HORN SECTION: brass stabs, swells, answering hook lines and the final held resolution.
    let horn_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let horn_e = voicing_e;
    let horn_fsh = voicing_fsh;
    let horn_a = voicing_a;
    let horn_bm_final = voicing_bm7;
    let horn_patterns = vec![
        stab_chords(&horn_bm, &[0, 6], 2, 102),
        stab_chords(&horn_e, &[4, 12], 2, 102),
        stab_chords(&horn_bm, &[0, 3, 8, 11], 1, 104),
        stab_chords(&horn_e, &[2, 6, 10, 14], 1, 104),
        held_chord(&horn_bm, 96),
        held_chord(&horn_e, 96),
        held_chord(&horn_fsh, 96),
        held_chord(&horn_a, 96),
        note_bar(&[
            (0, Pitch::B, 4, 2, 100, true),
            (2, Pitch::D, 5, 1, 94, false),
            (4, Pitch::FSharp, 5, 2, 98, false),
            (8, Pitch::D, 5, 1, 92, false),
            (10, Pitch::B, 4, 2, 96, false),
            (12, Pitch::A, 4, 1, 92, false),
            (14, Pitch::FSharp, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 100, true),
            (2, Pitch::GSharp, 4, 2, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 2, 98, false),
            (8, Pitch::B, 4, 1, 92, false),
            (10, Pitch::GSharp, 4, 2, 94, false),
            (12, Pitch::E, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::FSharp, 4, 1, 100, true),
            (2, Pitch::A, 4, 2, 94, false),
            (4, Pitch::CSharp, 5, 1, 96, false),
            (6, Pitch::E, 5, 2, 98, false),
            (8, Pitch::CSharp, 5, 1, 92, false),
            (10, Pitch::A, 4, 2, 94, false),
            (12, Pitch::FSharp, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 100, true),
            (2, Pitch::CSharp, 5, 2, 94, false),
            (4, Pitch::E, 5, 1, 96, false),
            (6, Pitch::A, 5, 2, 98, false),
            (8, Pitch::E, 5, 1, 92, false),
            (10, Pitch::CSharp, 5, 2, 94, false),
            (12, Pitch::A, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 1, 102, true),
            (1, Pitch::D, 5, 1, 94, false),
            (3, Pitch::FSharp, 5, 1, 96, false),
            (4, Pitch::A, 5, 1, 98, false),
            (6, Pitch::FSharp, 5, 1, 94, false),
            (8, Pitch::D, 5, 2, 96, false),
            (10, Pitch::B, 4, 1, 94, false),
            (12, Pitch::A, 4, 1, 92, false),
            (13, Pitch::FSharp, 4, 1, 92, false),
            (14, Pitch::D, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 102, true),
            (2, Pitch::GSharp, 4, 1, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 1, 98, false),
            (8, Pitch::E, 5, 1, 100, true),
            (10, Pitch::D, 5, 1, 94, false),
            (12, Pitch::B, 4, 1, 92, false),
            (14, Pitch::GSharp, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 100, true),
            (2, Pitch::G, 4, 2, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 2, 98, false),
            (8, Pitch::B, 4, 1, 92, false),
            (10, Pitch::G, 4, 2, 94, false),
            (12, Pitch::E, 4, 2, 96, false),
        ]),
        held_chord(&horn_bm_final, 104),
    ];

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in lane order. Every strip is centred; the bass gets a subtle shaper and compressor insert, the drums a
    // compressor insert, the clavinet a phaser insert and small room, the Rhodes a chorus insert and reverb, and the
    // horns a chorus insert with both rack sends.
    let mut bass_device = saved_device(
        1,
        DeviceKind::Junior,
        "FUNK BASS",
        bank_of(&bass_patterns),
        0.82,
    );
    bass_device.junior.patch = Some("FUNK BASS".to_string());
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.26, 0.74, 0.10],
            [false, false],
        ),
        0.35,
        [0.10, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.58, 0.50, 0.45],
        [true, false],
    );
    bass_device.mix.sends[1] = 0.45;

    let mut drum_device = saved_device(2, DeviceKind::Drums, "FUNKY DRUMS", bank_of(&drums), 0.80);
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.06, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.44), (24, 0.58), (48, 0.50), (72, 0.64), (95, 0.46)],
        )],
    }];

    let mut clav_device = saved_device(
        3,
        DeviceKind::Ceazy,
        "CLAVINET",
        bank_of(&clav_patterns),
        0.50,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.30, 0.50, 0.25],
            [false, false],
        ),
        0.45,
        [0.28, 0.0],
    );

    let mut rhodes_device = saved_device(
        4,
        DeviceKind::Corgy,
        "RHODES",
        bank_of(&rhodes_patterns),
        0.56,
    );
    rhodes_device.corgy.patch = Some("RHODES EP".to_string());
    rhodes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.35,
        [0.42, 0.0],
    );
    rhodes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 1,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.58), (64, 0.68), (95, 0.42)],
        )],
    }];

    let mut horn_device = saved_device(
        5,
        DeviceKind::Texzy,
        "HORN SECTION",
        bank_of(&horn_patterns),
        0.46,
    );
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.62],
            [false, false],
        ),
        0.40,
        [0.36, 0.18],
    );

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Build 1 24-31, Chorus 1 32-47, Breakdown 1
    // 48-55, Build 2 56-63, Chorus 2 / Peak 64-79, Breakdown 2 / Bridge 80-87, Outro / Ending 88-95. The groove is a
    // Bm/E vamp; the builds lift through F#m and A, the bridge drops to Em, and bar 95 resolves on B.
    let bass_form = form(&[
        // Intro
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 1
        (Some(13), 2),
        (Some(9), 2),
        (Some(11), 2),
        (Some(12), 2),
        // Chorus 1
        (Some(8), 4),
        (Some(9), 4),
        (Some(3), 4),
        (Some(4), 4),
        // Breakdown 1
        (Some(2), 2),
        (Some(1), 2),
        (Some(10), 2),
        (Some(1), 2),
        // Build 2
        (Some(8), 2),
        (Some(9), 2),
        (Some(11), 2),
        (Some(12), 2),
        // Chorus 2 / Peak
        (Some(8), 4),
        (Some(9), 4),
        (Some(11), 4),
        (Some(12), 4),
        // Breakdown 2 / Bridge
        (Some(6), 2),
        (Some(14), 2),
        (Some(10), 4),
        // Outro / Ending
        (Some(0), 2),
        (Some(1), 2),
        (Some(5), 1),
        (Some(0), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]);
    let drum_form = form(&[
        // Intro
        (Some(0), 4),
        (Some(1), 4),
        // Verse 1
        (Some(2), 8),
        (Some(1), 7),
        (Some(7), 1),
        // Build 1
        (Some(6), 4),
        (Some(8), 4),
        // Chorus 1
        (Some(3), 8),
        (Some(9), 4),
        (Some(4), 3),
        (Some(7), 1),
        // Breakdown 1
        (Some(5), 8),
        // Build 2
        (Some(6), 4),
        (Some(8), 4),
        // Chorus 2 / Peak
        (Some(4), 8),
        (Some(10), 8),
        // Breakdown 2 / Bridge
        (Some(11), 4),
        (Some(12), 4),
        // Outro / Ending
        (Some(3), 2),
        (Some(9), 2),
        (Some(13), 1),
        (Some(7), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]);
    let clav_form = form(&[
        // Intro: answers from bar 5
        (None, 4),
        (Some(8), 2),
        (Some(9), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        // Build 1
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1
        (Some(4), 4),
        (Some(5), 4),
        (Some(6), 4),
        (Some(7), 4),
        // Breakdown 1
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        // Build 2
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak
        (Some(12), 4),
        (Some(13), 4),
        (Some(6), 4),
        (Some(7), 4),
        // Breakdown 2 / Bridge
        (Some(14), 2),
        (Some(10), 2),
        (Some(11), 2),
        (Some(8), 2),
        // Outro / Ending
        (Some(12), 2),
        (Some(13), 2),
        (Some(12), 2),
        (Some(13), 1),
        (Some(15), 1),
    ]);
    let rhodes_form = form(&[
        // Intro: pad enters under the groove
        (None, 4),
        (Some(4), 2),
        (Some(5), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 1
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1
        (Some(8), 4),
        (Some(9), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 2
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak
        (Some(12), 4),
        (Some(13), 4),
        (Some(2), 4),
        (Some(3), 4),
        // Breakdown 2 / Bridge
        (Some(14), 4),
        (Some(4), 4),
        // Outro / Ending
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 1),
        (Some(15), 1),
    ]);
    let horn_form = form(&[
        // Intro: the horns wait for the verse
        (None, 8),
        // Verse 1: answers to the vamp
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        // Build 1: swells rising through the chords
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1: brass hook
        (Some(0), 4),
        (Some(1), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 1: out
        (None, 8),
        // Build 2: high swells
        (Some(12), 2),
        (Some(13), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak: busy brass hook
        (Some(2), 4),
        (Some(3), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 2 / Bridge: Em answer then Bm pad
        (Some(14), 4),
        (Some(4), 4),
        // Outro / Ending
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 1),
        (Some(15), 1),
    ]);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bass_form);
    place_form(&mut arrangement, 2, &drum_form);
    place_form(&mut arrangement, 3, &clav_form);
    place_form(&mut arrangement, 4, &rhodes_form);
    place_form(&mut arrangement, 5, &horn_form);

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.86),
                (t(16), 0.88),
                (t(24), 0.86),
                (t(31), 0.92),
                (t(32), 0.92),
                (t(40), 0.90),
                (t(48), 0.86),
                (t(56), 0.86),
                (t(63), 0.92),
                (t(64), 0.94),
                (t(72), 0.93),
                (t(80), 0.86),
                (t(88), 0.90),
                (t(94), 0.88),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(32), 0.68),
                (t(40), 0.58),
                (t(48), 0.74),
                (t(56), 0.66),
                (t(64), 0.54),
                (t(72), 0.64),
                (t(80), 0.76),
                (t(88), 0.62),
                (t(94), 0.70),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.48),
                (t(32), 0.40),
                (t(48), 0.30),
                (t(56), 0.42),
                (t(64), 0.48),
                (t(80), 0.28),
                (t(88), 0.42),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.10),
                (t(16), 0.16),
                (t(32), 0.22),
                (t(48), 0.14),
                (t(64), 0.24),
                (t(80), 0.12),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.34),
                (t(32), 0.46),
                (t(48), 0.38),
                (t(56), 0.50),
                (t(64), 0.42),
                (t(72), 0.52),
                (t(80), 0.60),
                (t(88), 0.48),
                (t(96), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.60),
                (t(48), 0.50),
                (t(64), 0.44),
                (t(80), 0.68),
                (t(96), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.52),
                (t(31), 0.76),
                (t(32), 0.78),
                (t(40), 0.72),
                (t(48), 0.60),
                (t(56), 0.54),
                (t(63), 0.78),
                (t(64), 0.82),
                (t(72), 0.80),
                (t(80), 0.62),
                (t(88), 0.72),
                (t(94), 0.68),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.40),
                (t(80), 0.26),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.40),
                (t(16), 0.48),
                (t(32), 0.56),
                (t(48), 0.44),
                (t(64), 0.62),
                (t(80), 0.48),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(32), 0.28),
                (t(48), 0.14),
                (t(64), 0.30),
                (t(80), 0.18),
                (t(96), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.58),
                (t(48), 0.44),
                (t(56), 0.48),
                (t(64), 0.54),
                (t(72), 0.60),
                (t(80), 0.44),
                (t(88), 0.48),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.42),
                (t(16), 0.46),
                (t(32), 0.52),
                (t(48), 0.34),
                (t(64), 0.56),
                (t(80), 0.36),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(16), 0.14),
                (t(24), 0.18),
                (t(32), 0.22),
                (t(40), 0.24),
                (t(48), 0.52),
                (t(56), 0.34),
                (t(64), 0.22),
                (t(72), 0.28),
                (t(80), 0.50),
                (t(88), 0.32),
                (t(94), 0.48),
                (t(96), 0.08),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.30),
                (t(8), 0.40),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(32), 0.62),
                (t(48), 0.40),
                (t(56), 0.50),
                (t(64), 0.74),
                (t(72), 0.72),
                (t(80), 0.44),
                (t(88), 0.60),
                (t(96), 0.32),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.28),
                (t(32), 0.38),
                (t(48), 0.22),
                (t(64), 0.42),
                (t(80), 0.24),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.28),
                (t(32), 0.42),
                (t(48), 0.22),
                (t(64), 0.48),
                (t(80), 0.26),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.40),
                (t(48), 0.26),
                (t(64), 0.46),
                (t(80), 0.28),
                (t(94), 0.40),
                (t(96), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.66),
                (t(48), 0.52),
                (t(64), 0.72),
                (t(80), 0.54),
                (t(96), 0.48),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.34),
                (t(48), 0.22),
                (t(64), 0.40),
                (t(80), 0.24),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.18),
                (t(16), 0.30),
                (t(32), 0.46),
                (t(40), 0.38),
                (t(48), 0.54),
                (t(56), 0.46),
                (t(64), 0.34),
                (t(72), 0.54),
                (t(80), 0.38),
                (t(88), 0.50),
                (t(94), 0.60),
                (t(96), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(16), 0.38),
                (t(32), 0.54),
                (t(48), 0.34),
                (t(64), 0.62),
                (t(72), 0.58),
                (t(80), 0.40),
                (t(88), 0.52),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.42),
                (t(80), 0.28),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.20),
                (t(16), 0.28),
                (t(24), 0.26),
                (t(32), 0.42),
                (t(48), 0.30),
                (t(56), 0.34),
                (t(64), 0.52),
                (t(72), 0.50),
                (t(80), 0.36),
                (t(88), 0.46),
                (t(94), 0.56),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.10),
                (t(16), 0.16),
                (t(32), 0.28),
                (t(48), 0.14),
                (t(56), 0.20),
                (t(64), 0.36),
                (t(72), 0.32),
                (t(80), 0.22),
                (t(88), 0.30),
                (t(94), 0.40),
                (t(96), 0.08),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.42),
                (t(16), 0.50),
                (t(24), 0.48),
                (t(32), 0.72),
                (t(48), 0.48),
                (t(56), 0.52),
                (t(64), 0.82),
                (t(72), 0.80),
                (t(80), 0.58),
                (t(88), 0.72),
                (t(94), 0.78),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.12),
                (t(16), 0.20),
                (t(32), 0.34),
                (t(48), 0.16),
                (t(64), 0.40),
                (t(80), 0.22),
                (t(96), 0.14),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.84,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.60, 0.45, 0.15],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.35, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.55,
        eq_mid: 0.5,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bass_device,
            drum_device,
            clav_device,
            rhodes_device,
            horn_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Stay",
        state,
        drums: drums_sidecar,
    }
}

/// Bookem: a full-rack, 160-bar original interpretation in the spirit of LTJ Bukem's lush, rolling atmospheric drum and
/// bass — a 174 BPM E-minor journey built on a chopped break, deep sub bass, an ambient pad, Rhodes chords and a lead.
///
/// The patterns below are written here, not transcribed from any record: sixteen CHOPPER slice bars, sixteen sub-bass
/// lines, pad voicings over Em9 | Cmaj7 | Am9 | Bm7, broken Rhodes figures and answering lead phrases. The form runs an
/// intro, two grooves, three builds and drops, two breakdowns, a bridge and an outro that resolves on Em and stops
/// cleanly at bar 160, in about three minutes forty-one seconds.
fn bookem() -> Demo {
    const BPM: f32 = 174.0;

    // CHOPPER — ATMOS BREAKS: the `dnb-174` factory break, sliced by the sixteenth grid and edited by slice note.
    let chopper_patterns = vec![
        // 0 — the whole break in order.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 1 — rolling re-edit with the second slice answering its own beat.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 1),
            (4, 4),
            (5, 5),
            (6, 2),
            (7, 3),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 9),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 2 — a second rolling re-edit: swapped pairs through the bar.
        slice_bar(&[
            (0, 0),
            (1, 2),
            (2, 1),
            (3, 3),
            (4, 4),
            (5, 6),
            (6, 5),
            (7, 7),
            (8, 8),
            (9, 10),
            (10, 9),
            (11, 11),
            (12, 12),
            (13, 14),
            (14, 13),
            (15, 15),
        ]),
        // 3 — half-time: the kick, snare and a closing pickup only.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (14, 15)]),
        // 4 — paired slice-repeat stutter.
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 4),
            (5, 4),
            (6, 5),
            (7, 5),
            (8, 8),
            (9, 8),
            (10, 9),
            (11, 9),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        // 5 — a rolling repeat figure on the offbeat slices.
        slice_bar(&[
            (0, 2),
            (1, 2),
            (2, 6),
            (3, 6),
            (4, 2),
            (5, 2),
            (6, 6),
            (7, 6),
            (8, 10),
            (9, 10),
            (10, 14),
            (11, 14),
            (12, 2),
            (13, 2),
            (14, 6),
            (15, 6),
        ]),
        // 6 — roll build: slices gather from the first half into a full-bar push.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (5, 5),
            (8, 8),
            (9, 9),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 7 — a tight fill into the next phrase.
        slice_bar(&[
            (0, 0),
            (4, 4),
            (8, 8),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 8 — sparse breakdown: four slices over the bar.
        slice_bar(&[(0, 0), (8, 8), (10, 10), (14, 14)]),
        // 9 — sparse filtered second breakdown with a late pickup.
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10)]),
        // 10 — rolling junglist re-edit with syncopated doubles.
        slice_bar(&[
            (0, 0),
            (2, 1),
            (4, 4),
            (6, 5),
            (8, 8),
            (10, 9),
            (12, 12),
            (14, 13),
            (15, 15),
        ]),
        // 11 — half-time variation with the kick echoed late.
        slice_bar(&[(0, 0), (6, 4), (8, 8), (14, 12)]),
        // 12 — a longer roll build, every slice from 8 onward.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 13 — sparse intro: a handful of slices letting the room breathe.
        slice_bar(&[(0, 0), (4, 4), (6, 6), (8, 8), (12, 12), (14, 14)]),
        // 14 — a second fill with the roll climbing into the bar line.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (9, 9), (12, 12), (14, 14), (15, 15)]),
        // 15 — the ending: four sparse hits and a last slice.
        slice_bar(&[(0, 0), (6, 6), (12, 12), (15, 15)]),
    ];

    // TEXZY — DEEP BASS: sub-bass lines in E minor over Em | C | Am | Bm. Slots 0-3 hold long roots, 4-7 groove, 8-11
    // push syncopated answers, 12-15 are sparse breakdown and ending readings.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::E, 2, 8, 112, true),
            (8, Pitch::E, 1, 4, 104, false),
            (12, Pitch::B, 1, 2, 96, false),
            (14, Pitch::D, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 110, true),
            (8, Pitch::C, 2, 4, 102, false),
            (12, Pitch::G, 2, 2, 96, false),
            (14, Pitch::E, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 8, 108, true),
            (8, Pitch::A, 2, 4, 102, false),
            (12, Pitch::E, 2, 2, 96, false),
            (14, Pitch::G, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 1, 8, 108, true),
            (8, Pitch::B, 2, 4, 102, false),
            (12, Pitch::FSharp, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 4, 112, true),
            (4, Pitch::E, 2, 2, 100, false),
            (6, Pitch::G, 2, 2, 98, false),
            (8, Pitch::B, 2, 4, 104, false),
            (12, Pitch::E, 2, 2, 100, false),
            (14, Pitch::D, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 110, true),
            (3, Pitch::C, 2, 3, 100, false),
            (6, Pitch::E, 2, 2, 96, false),
            (8, Pitch::G, 2, 4, 104, false),
            (12, Pitch::C, 2, 2, 98, false),
            (14, Pitch::B, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 108, true),
            (4, Pitch::A, 1, 2, 100, false),
            (6, Pitch::C, 2, 2, 98, false),
            (8, Pitch::E, 2, 4, 104, false),
            (12, Pitch::A, 1, 2, 98, false),
            (14, Pitch::G, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 1, 4, 108, true),
            (4, Pitch::B, 1, 2, 100, false),
            (6, Pitch::D, 2, 2, 98, false),
            (8, Pitch::FSharp, 2, 4, 104, false),
            (12, Pitch::B, 1, 2, 98, false),
            (14, Pitch::A, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 3, 112, true),
            (3, Pitch::E, 2, 2, 100, false),
            (5, Pitch::G, 2, 1, 94, false),
            (6, Pitch::B, 2, 3, 102, false),
            (10, Pitch::E, 2, 2, 98, false),
            (12, Pitch::D, 2, 2, 96, false),
            (14, Pitch::E, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 3, 110, true),
            (3, Pitch::C, 2, 2, 100, false),
            (5, Pitch::E, 2, 1, 94, false),
            (6, Pitch::G, 2, 3, 102, false),
            (10, Pitch::C, 2, 2, 98, false),
            (12, Pitch::B, 1, 2, 96, false),
            (14, Pitch::C, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 3, 108, true),
            (3, Pitch::A, 1, 2, 100, false),
            (5, Pitch::C, 2, 1, 94, false),
            (6, Pitch::E, 2, 3, 102, false),
            (10, Pitch::A, 1, 2, 98, false),
            (12, Pitch::G, 1, 2, 96, false),
            (14, Pitch::A, 1, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 1, 3, 108, true),
            (3, Pitch::B, 1, 2, 100, false),
            (5, Pitch::D, 2, 1, 94, false),
            (6, Pitch::FSharp, 2, 3, 102, false),
            (10, Pitch::B, 1, 2, 98, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::B, 1, 2, 98, false),
        ]),
        // 12 — held E for the breakdowns and the final resolve.
        note_bar(&[(0, Pitch::E, 2, 16, 106, true)]),
        note_bar(&[(0, Pitch::C, 2, 16, 104, true)]),
        note_bar(&[(0, Pitch::A, 1, 16, 102, true)]),
        note_bar(&[
            (0, Pitch::B, 1, 8, 102, true),
            (8, Pitch::FSharp, 2, 2, 94, false),
            (10, Pitch::B, 1, 4, 98, false),
            (14, Pitch::D, 2, 2, 94, false),
        ]),
    ];

    // Shared chord voicings over Em9 | Cmaj7 | Am9 | Bm7, so the pad and Rhodes layers read one harmonic map.
    let em9 = [
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
    ];
    let cmaj7 = [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let am9 = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::C, 4),
    ];
    let bm7 = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];

    // JUNIOR — ATMOS PAD: lush held voicings, open swells, high shimmering drops and sparse breakdown voicings.
    let em9_open = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::G, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
    ];
    let cmaj7_open = [(Pitch::C, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::E, 4)];
    let am9_open = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::B, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let bm7_open = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let em9_hi = [
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
        (Pitch::D, 5),
        (Pitch::FSharp, 5),
    ];
    let cmaj7_hi = [(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)];
    let am9_hi = [
        (Pitch::A, 3),
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
        (Pitch::C, 5),
    ];
    let bm7_hi = [
        (Pitch::B, 3),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
        (Pitch::D, 5),
    ];
    let em9_sparse = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::D, 4),
    ];
    let cmaj7_sparse = [(Pitch::C, 3), (Pitch::G, 3), (Pitch::E, 4)];
    let am9_sparse = [(Pitch::A, 2), (Pitch::E, 3), (Pitch::G, 3), (Pitch::C, 4)];
    let bm7_sparse = [(Pitch::B, 2), (Pitch::FSharp, 3), (Pitch::D, 4)];
    let pad_patterns = vec![
        held_chord(&em9, 94),
        held_chord(&cmaj7, 94),
        held_chord(&am9, 94),
        held_chord(&bm7, 94),
        held_chord(&em9_open, 98),
        held_chord(&cmaj7_open, 98),
        held_chord(&am9_open, 98),
        held_chord(&bm7_open, 98),
        held_chord(&em9_hi, 102),
        held_chord(&cmaj7_hi, 102),
        held_chord(&am9_hi, 102),
        held_chord(&bm7_hi, 102),
        held_chord(&em9_sparse, 92),
        held_chord(&cmaj7_sparse, 92),
        held_chord(&am9_sparse, 92),
        held_chord(&bm7_sparse, 92),
    ];

    // CORGY — RHODES: held electric-piano chords, eighth-note broken figures, offbeat chord stabs and a high final
    // voicing over the same four-chord progression.
    let ripples = [0usize, 2, 4, 6, 8, 10, 12, 14];
    let chords = [&em9[..], &cmaj7[..], &am9[..], &bm7[..]];
    let mut rhodes_patterns = Vec::with_capacity(16);
    for chord in chords {
        rhodes_patterns.push(held_chord(chord, 96));
    }
    for chord in chords {
        rhodes_patterns.push(broken_chord(chord, &ripples, 2, 98));
    }
    for chord in chords {
        rhodes_patterns.push(stab_chords(chord, &[0, 6, 12], 2, 100));
    }
    for chord in chords {
        rhodes_patterns.push(held_chord(chord, 104).transposed(12));
    }

    // CEAZY — LEAD: answering calls (0-3), full phrases (4-7), sustained breakdown readings (8-11) and busy peak
    // motifs (12-15), all in E minor; slot 8 is a held E for the final resolve.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::B, 4, 2, 98, true),
            (4, Pitch::D, 5, 2, 92, false),
            (8, Pitch::E, 5, 4, 98, false),
            (12, Pitch::D, 5, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 2, 96, true),
            (2, Pitch::E, 5, 2, 92, false),
            (6, Pitch::D, 5, 2, 92, false),
            (8, Pitch::C, 5, 4, 96, false),
            (12, Pitch::G, 4, 2, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 96, true),
            (4, Pitch::C, 5, 2, 92, false),
            (8, Pitch::B, 4, 4, 96, false),
            (12, Pitch::A, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 98, true),
            (2, Pitch::FSharp, 5, 2, 92, false),
            (6, Pitch::D, 5, 2, 90, false),
            (8, Pitch::B, 4, 4, 96, false),
            (12, Pitch::A, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 102, true),
            (2, Pitch::D, 5, 1, 94, false),
            (3, Pitch::B, 4, 1, 94, false),
            (4, Pitch::G, 4, 2, 96, false),
            (8, Pitch::B, 4, 2, 98, false),
            (10, Pitch::D, 5, 2, 96, false),
            (12, Pitch::E, 5, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 102, true),
            (2, Pitch::G, 5, 2, 94, false),
            (4, Pitch::E, 5, 2, 96, false),
            (6, Pitch::D, 5, 2, 94, false),
            (8, Pitch::C, 5, 2, 98, false),
            (10, Pitch::B, 4, 2, 94, false),
            (12, Pitch::G, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 100, true),
            (2, Pitch::C, 5, 2, 94, false),
            (4, Pitch::E, 5, 2, 98, false),
            (6, Pitch::D, 5, 2, 94, false),
            (8, Pitch::C, 5, 2, 96, false),
            (10, Pitch::B, 4, 2, 94, false),
            (12, Pitch::A, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 2, 100, true),
            (2, Pitch::D, 5, 2, 94, false),
            (4, Pitch::FSharp, 5, 2, 98, false),
            (6, Pitch::E, 5, 2, 94, false),
            (8, Pitch::D, 5, 2, 96, false),
            (10, Pitch::A, 4, 2, 94, false),
            (12, Pitch::B, 4, 4, 98, false),
        ]),
        // 8 — held E for the final resolve and the quietest breakdown calls.
        note_bar(&[(0, Pitch::E, 4, 16, 94, true)]),
        note_bar(&[
            (0, Pitch::E, 4, 8, 94, true),
            (8, Pitch::G, 4, 8, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 12, 92, true),
            (12, Pitch::A, 4, 4, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::FSharp, 4, 12, 92, true),
            (12, Pitch::B, 4, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 104, true),
            (2, Pitch::B, 4, 1, 94, false),
            (3, Pitch::D, 5, 1, 94, false),
            (4, Pitch::E, 5, 2, 98, false),
            (6, Pitch::G, 5, 2, 94, false),
            (8, Pitch::FSharp, 5, 2, 98, false),
            (10, Pitch::E, 5, 2, 96, false),
            (12, Pitch::D, 5, 2, 94, false),
            (14, Pitch::B, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 102, true),
            (2, Pitch::E, 5, 1, 94, false),
            (3, Pitch::D, 5, 1, 94, false),
            (4, Pitch::C, 5, 2, 98, false),
            (6, Pitch::E, 5, 2, 94, false),
            (8, Pitch::G, 5, 2, 98, false),
            (10, Pitch::E, 5, 2, 94, false),
            (12, Pitch::D, 5, 2, 92, false),
            (14, Pitch::C, 5, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 102, true),
            (2, Pitch::C, 5, 1, 94, false),
            (3, Pitch::E, 5, 1, 94, false),
            (4, Pitch::A, 5, 2, 98, false),
            (6, Pitch::G, 5, 2, 94, false),
            (8, Pitch::E, 5, 2, 98, false),
            (10, Pitch::C, 5, 2, 94, false),
            (12, Pitch::B, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 2, 102, true),
            (2, Pitch::D, 5, 1, 94, false),
            (3, Pitch::FSharp, 5, 1, 94, false),
            (4, Pitch::B, 5, 2, 98, false),
            (6, Pitch::A, 5, 2, 94, false),
            (8, Pitch::FSharp, 5, 2, 98, false),
            (10, Pitch::D, 5, 2, 94, false),
            (12, Pitch::B, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 96, false),
        ]),
    ];

    // The drum-side pair: every demo carries eight grooves even when its rack has no drum machine. These are the
    // rolling DnB kit readings the drum machine offers under Bookem.
    let dnb_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 10], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
        ],
    );
    let dnb_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 3, 5, 6, 7, 8, 10, 11, 13, 14, 15],
                &[3, 7, 11, 15],
            ),
            (Drum::OpenHat, &[6, 14], &[14]),
        ],
    );
    let dnb_rolling = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 11], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[1, 2, 5, 6, 7, 9, 10, 13, 14, 15],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let dnb_half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[4, 12], &[]),
        ],
    );
    let dnb_stutter = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 8, 10], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13],
                &[3, 11],
            ),
            (Drum::Ride, &[14, 15], &[15]),
        ],
    );
    let dnb_sparse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let dnb_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[0, 2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[14], &[]),
        ],
    );
    let dnb_turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let drums_sidecar = [
        dnb_intro,
        dnb_groove,
        dnb_rolling,
        dnb_half_time,
        dnb_stutter,
        dnb_sparse,
        dnb_roll,
        dnb_turnaround,
    ];

    // The 160-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Chorus/Drop 1 32-47,
    // Breakdown 1 48-55, Build 2 56-63, Chorus/Drop 2 64-79, Groove 2 80-95, Breakdown 2 96-103, Build 3 104-119,
    // Chorus/Drop 3 120-135, Bridge/outro groove 136-143, Outro/Ending 144-159. The pad is continuous through every
    // section; the builds open into the drops and the lead enters with Build 1. Every bar carries a linked bank clip.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 160, "Bookem's form is 160 bars");
        built
    };

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend([(Some(13), 4), (Some(0), 4)]); // Intro
    chopper_segments.extend(cycle(&[0, 1, 10, 2], 4)); // Groove 1
    chopper_segments.extend([(Some(6), 2), (Some(4), 2), (Some(12), 2), (Some(7), 2)]); // Build 1
    chopper_segments.extend(cycle(&[0, 2, 4, 10], 3)); // Chorus/Drop 1
    chopper_segments.extend([(Some(0), 1), (Some(2), 1), (Some(12), 1), (Some(7), 1)]); // drop-end roll build + tight fill
    chopper_segments.extend([(Some(3), 4), (Some(8), 4)]); // Breakdown 1
    chopper_segments.extend([(Some(6), 2), (Some(5), 2), (Some(12), 2), (Some(14), 2)]); // Build 2
    chopper_segments.extend(cycle(&[1, 4, 10, 2], 3)); // Chorus/Drop 2
    chopper_segments.extend([(Some(1), 1), (Some(4), 1), (Some(14), 1), (Some(7), 1)]); // drop-end fill + tight fill
    chopper_segments.extend(cycle(&[0, 1, 11, 10], 4)); // Groove 2
    chopper_segments.extend([(Some(9), 4), (Some(8), 4)]); // Breakdown 2
    chopper_segments.extend([
        (Some(6), 2),
        (Some(5), 2),
        (Some(4), 2),
        (Some(12), 2),
        (Some(14), 2),
        (Some(7), 2),
        (Some(12), 2),
        (Some(7), 2),
    ]); // Build 3
    chopper_segments.extend(cycle(&[10, 2, 1, 4], 3)); // Chorus/Drop 3
    chopper_segments.extend([(Some(10), 1), (Some(2), 1), (Some(12), 1), (Some(7), 1)]); // drop-end roll build + tight fill
    chopper_segments.extend([(Some(11), 4), (Some(5), 2), (Some(14), 2)]); // Bridge/outro groove
    chopper_segments.extend([
        (Some(13), 4),
        (Some(3), 4),
        (Some(8), 2),
        (Some(14), 2),
        (Some(15), 4),
    ]); // Outro/Ending
    let chopper_form = build_form(&chopper_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro: bass enters under the second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 1 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 2
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Groove 2 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 2 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 3 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 3 second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    bass_segments.extend([
        (Some(12), 4),
        (Some(13), 2),
        (Some(14), 2),
        (Some(15), 2),
        (Some(0), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let bass_form = build_form(&bass_segments);

    let mut pad_segments: Vec<(Option<usize>, usize)> = Vec::new();
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Intro: open swells
    pad_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 1
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Breakdown 1
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 2
    pad_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 2
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Breakdown 2
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 first half
    pad_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 second half
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 3
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    pad_segments.extend([
        (Some(0), 4),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let pad_form = build_form(&pad_segments);

    let mut rhodes_segments: Vec<(Option<usize>, usize)> = Vec::new();
    rhodes_segments.extend([
        (None, 4),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Intro: sparse stabs from bar 4
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 1 first half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Chorus/Drop 1 second half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown 1
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    rhodes_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 2 first half
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 2 first half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 2 second half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown 2
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 first half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    rhodes_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Chorus/Drop 3
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    rhodes_segments.extend([
        (Some(0), 4),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let rhodes_form = build_form(&rhodes_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([(None, 8)]); // Intro
    lead_segments.extend([(None, 16)]); // Groove 1: the lead waits for Build 1
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 1
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 first half
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 1 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 1
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 2 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Groove 2 first half
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 2 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 2
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 3 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 3 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 3 second half
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Bridge/outro groove
    lead_segments.extend([
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(8), 2),
        (Some(8), 4),
    ]); // Outro/Ending
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &chopper_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &pad_form);
    place_form(&mut arrangement, 4, &rhodes_form);
    place_form(&mut arrangement, 5, &lead_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The break gets a compressor insert and a light room; the bass is dry in the
    // centre with a subtle shaper and compressor; the pad has a chorus insert and a large reverb send; the Rhodes has
    // a chorus insert with both rack sends; the lead has its own delay and both rack sends.
    let mut chopper_device = saved_device(
        1,
        DeviceKind::Chopper,
        "ATMOS BREAKS",
        bank_of(&chopper_patterns),
        0.62,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("dnb-174")
        .expect("dnb-174 is a shipped Jungle/DnB factory break");
    chopper_device.chopper.break_name = Some(break_meta.name.to_string());
    chopper_device.chopper.bar_start = break_meta.bar_start;
    chopper_device.chopper.bar_end = break_meta.bar_end;
    chopper_device.chopper.speed = crate::state::DEFAULT_CHOPPER_SPEED;
    chopper_device.chopper.repeat_random = false;
    chopper_device.chopper.stretch = false;
    chopper_device.knobs.cutoff = 0.76;
    chopper_device.knobs.resonance = 0.08;
    chopper_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        0.85,
        [0.18, 0.0],
    );
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.34), (32, 0.52), (64, 0.38), (95, 0.58)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Texzy,
        "DEEP BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("SUB BASS".to_string());
    // ALGO 8: the selector stores its eight algorithms 0-based, so 7 is painted as `08` and matches SUB BASS's
    // `patch.algorithm == 7`; leaving the saved default 0 would override the preset with ALGO 1.
    bass_device.texzy.algo = 7; // ALGO 8 (painted 08)
    bass_device.knobs.cutoff = 0.62;
    bass_device.knobs.resonance = 0.12;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.20, 0.74, 0.10],
            [false, false],
        ),
        0.26,
        [0.0, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.56, 0.50, 0.45],
        [true, false],
    );
    bass_device.mix.sends[1] = 0.50;
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 2 },
            &[(0, 0.50), (24, 0.55), (64, 0.45), (95, 0.50)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "ATMOS PAD",
        bank_of(&pad_patterns),
        0.48,
    );
    pad_device.junior.patch = Some("ROUND PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.62,
        [0.60, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.46), (95, 0.70)],
        )],
    }];

    let mut rhodes_device = saved_device(
        4,
        DeviceKind::Corgy,
        "RHODES",
        bank_of(&rhodes_patterns),
        0.50,
    );
    rhodes_device.corgy.patch = Some("RHODES EP".to_string());
    rhodes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.46,
        [0.42, 0.16],
    );
    rhodes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.58), (64, 0.48), (95, 0.72)],
        )],
    }];

    let mut lead_device = saved_device(5, DeviceKind::Ceazy, "LEAD", bank_of(&lead_patterns), 0.42);
    lead_device.ceazy.patch = Some("VIBE LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.40, 0.55],
            [false, false],
        ),
        0.40,
        [0.42, 0.18],
    );
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (32, 0.56), (64, 0.44), (95, 0.68)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 160 bars = 15360. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95), the break's filter and compressor carry its motion, the bass filter and
    // drive carry the low end, and the pad, Rhodes and lead breathe through chorus depth, delay feedback, sends and
    // the rack reverb/delay.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(4), 0.86),
                (t(8), 0.88),
                (t(16), 0.90),
                (t(24), 0.84),
                (t(28), 0.88),
                (t(31), 0.92),
                (t(32), 0.95),
                (t(40), 0.95),
                (t(46), 0.94),
                (t(47), 0.95),
                (t(48), 0.88),
                (t(52), 0.82),
                (t(56), 0.84),
                (t(60), 0.88),
                (t(63), 0.92),
                (t(64), 0.95),
                (t(72), 0.95),
                (t(78), 0.94),
                (t(79), 0.95),
                (t(80), 0.90),
                (t(88), 0.90),
                (t(96), 0.80),
                (t(100), 0.80),
                (t(104), 0.84),
                (t(112), 0.88),
                (t(119), 0.92),
                (t(120), 0.95),
                (t(128), 0.95),
                (t(134), 0.94),
                (t(135), 0.95),
                (t(136), 0.88),
                (t(144), 0.86),
                (t(152), 0.84),
                (t(156), 0.82),
                (t(160), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(4), 0.46),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(31), 0.64),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.60),
                (t(52), 0.54),
                (t(56), 0.60),
                (t(60), 0.68),
                (t(63), 0.72),
                (t(64), 0.74),
                (t(72), 0.72),
                (t(78), 0.74),
                (t(79), 0.80),
                (t(80), 0.64),
                (t(88), 0.62),
                (t(96), 0.66),
                (t(100), 0.60),
                (t(104), 0.64),
                (t(112), 0.70),
                (t(119), 0.76),
                (t(120), 0.72),
                (t(128), 0.70),
                (t(134), 0.72),
                (t(135), 0.79),
                (t(136), 0.64),
                (t(144), 0.60),
                (t(152), 0.56),
                (t(156), 0.50),
                (t(160), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.50),
                (t(24), 0.48),
                (t(32), 0.44),
                (t(46), 0.36),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.42),
                (t(78), 0.34),
                (t(79), 0.26),
                (t(80), 0.42),
                (t(96), 0.38),
                (t(104), 0.44),
                (t(112), 0.40),
                (t(118), 0.34),
                (t(119), 0.26),
                (t(120), 0.40),
                (t(128), 0.44),
                (t(136), 0.46),
                (t(152), 0.50),
                (t(160), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.32),
                (t(8), 0.36),
                (t(16), 0.38),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(31), 0.54),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.60),
                (t(72), 0.58),
                (t(78), 0.54),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(104), 0.42),
                (t(112), 0.56),
                (t(119), 0.64),
                (t(120), 0.60),
                (t(128), 0.56),
                (t(134), 0.52),
                (t(135), 0.66),
                (t(136), 0.46),
                (t(144), 0.42),
                (t(152), 0.38),
                (t(156), 0.34),
                (t(160), 0.30),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.50),
                (t(32), 0.56),
                (t(47), 0.64),
                (t(48), 0.48),
                (t(64), 0.58),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(104), 0.50),
                (t(119), 0.66),
                (t(120), 0.58),
                (t(136), 0.50),
                (t(160), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.38),
                (t(4), 0.56),
                (t(8), 0.66),
                (t(16), 0.74),
                (t(24), 0.48),
                (t(28), 0.68),
                (t(31), 0.82),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(46), 0.88),
                (t(47), 0.92),
                (t(48), 0.62),
                (t(52), 0.48),
                (t(56), 0.54),
                (t(60), 0.74),
                (t(63), 0.86),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(78), 0.90),
                (t(79), 0.94),
                (t(80), 0.78),
                (t(88), 0.82),
                (t(96), 0.60),
                (t(100), 0.46),
                (t(104), 0.50),
                (t(112), 0.72),
                (t(119), 0.90),
                (t(120), 0.92),
                (t(128), 0.94),
                (t(134), 0.92),
                (t(135), 0.94),
                (t(136), 0.82),
                (t(144), 0.72),
                (t(152), 0.56),
                (t(156), 0.44),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.10),
                (t(28), 0.18),
                (t(31), 0.28),
                (t(32), 0.30),
                (t(40), 0.32),
                (t(47), 0.36),
                (t(48), 0.18),
                (t(52), 0.12),
                (t(56), 0.14),
                (t(60), 0.22),
                (t(63), 0.30),
                (t(64), 0.32),
                (t(72), 0.34),
                (t(79), 0.38),
                (t(80), 0.22),
                (t(96), 0.14),
                (t(104), 0.16),
                (t(112), 0.24),
                (t(119), 0.34),
                (t(120), 0.36),
                (t(128), 0.38),
                (t(135), 0.40),
                (t(136), 0.24),
                (t(144), 0.18),
                (t(152), 0.12),
                (t(160), 0.08),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.22),
                (t(28), 0.36),
                (t(31), 0.48),
                (t(32), 0.52),
                (t(40), 0.54),
                (t(47), 0.58),
                (t(48), 0.30),
                (t(52), 0.22),
                (t(56), 0.26),
                (t(60), 0.40),
                (t(63), 0.50),
                (t(64), 0.54),
                (t(72), 0.56),
                (t(79), 0.60),
                (t(80), 0.36),
                (t(96), 0.26),
                (t(104), 0.28),
                (t(112), 0.44),
                (t(119), 0.54),
                (t(120), 0.58),
                (t(128), 0.56),
                (t(135), 0.60),
                (t(136), 0.40),
                (t(144), 0.32),
                (t(152), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(40), 0.62),
                (t(46), 0.58),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.68),
                (t(72), 0.64),
                (t(78), 0.58),
                (t(79), 0.68),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.48),
                (t(112), 0.58),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(128), 0.64),
                (t(134), 0.58),
                (t(135), 0.68),
                (t(136), 0.52),
                (t(144), 0.48),
                (t(152), 0.44),
                (t(160), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.14),
                (t(4), 0.18),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.34),
                (t(31), 0.42),
                (t(32), 0.46),
                (t(40), 0.42),
                (t(46), 0.52),
                (t(47), 0.66),
                (t(48), 0.58),
                (t(52), 0.64),
                (t(55), 0.60),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(63), 0.62),
                (t(64), 0.56),
                (t(72), 0.50),
                (t(78), 0.54),
                (t(79), 0.70),
                (t(80), 0.44),
                (t(88), 0.40),
                (t(96), 0.58),
                (t(100), 0.66),
                (t(104), 0.50),
                (t(112), 0.48),
                (t(119), 0.62),
                (t(120), 0.54),
                (t(128), 0.48),
                (t(134), 0.54),
                (t(135), 0.72),
                (t(136), 0.46),
                (t(144), 0.50),
                (t(152), 0.58),
                (t(156), 0.62),
                (t(160), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.30),
                (t(4), 0.46),
                (t(8), 0.58),
                (t(16), 0.64),
                (t(24), 0.52),
                (t(28), 0.68),
                (t(31), 0.78),
                (t(32), 0.80),
                (t(40), 0.82),
                (t(47), 0.86),
                (t(48), 0.54),
                (t(52), 0.44),
                (t(56), 0.50),
                (t(60), 0.66),
                (t(63), 0.78),
                (t(64), 0.82),
                (t(72), 0.84),
                (t(79), 0.88),
                (t(80), 0.70),
                (t(88), 0.72),
                (t(96), 0.48),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.64),
                (t(119), 0.82),
                (t(120), 0.84),
                (t(128), 0.86),
                (t(135), 0.88),
                (t(136), 0.70),
                (t(144), 0.60),
                (t(152), 0.46),
                (t(156), 0.38),
                (t(160), 0.28),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(8), 0.14),
                (t(16), 0.18),
                (t(24), 0.12),
                (t(28), 0.22),
                (t(31), 0.32),
                (t(32), 0.34),
                (t(40), 0.36),
                (t(47), 0.40),
                (t(48), 0.18),
                (t(56), 0.14),
                (t(60), 0.24),
                (t(63), 0.32),
                (t(64), 0.36),
                (t(72), 0.38),
                (t(79), 0.42),
                (t(80), 0.24),
                (t(96), 0.14),
                (t(104), 0.16),
                (t(112), 0.26),
                (t(119), 0.36),
                (t(120), 0.38),
                (t(128), 0.40),
                (t(135), 0.42),
                (t(136), 0.24),
                (t(144), 0.18),
                (t(152), 0.14),
                (t(160), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.36),
                (t(31), 0.46),
                (t(32), 0.50),
                (t(40), 0.52),
                (t(47), 0.56),
                (t(48), 0.30),
                (t(56), 0.28),
                (t(60), 0.40),
                (t(63), 0.48),
                (t(64), 0.52),
                (t(72), 0.54),
                (t(79), 0.58),
                (t(80), 0.36),
                (t(96), 0.26),
                (t(104), 0.28),
                (t(112), 0.42),
                (t(119), 0.52),
                (t(120), 0.54),
                (t(128), 0.56),
                (t(135), 0.58),
                (t(136), 0.38),
                (t(144), 0.32),
                (t(152), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(47), 0.66),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.44),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(135), 0.68),
                (t(136), 0.50),
                (t(144), 0.46),
                (t(152), 0.42),
                (t(160), 0.40),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.40),
                (t(28), 0.52),
                (t(31), 0.60),
                (t(32), 0.64),
                (t(40), 0.66),
                (t(47), 0.70),
                (t(48), 0.52),
                (t(56), 0.46),
                (t(60), 0.58),
                (t(63), 0.66),
                (t(64), 0.68),
                (t(72), 0.70),
                (t(79), 0.74),
                (t(80), 0.54),
                (t(96), 0.48),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(119), 0.68),
                (t(120), 0.70),
                (t(128), 0.72),
                (t(135), 0.76),
                (t(136), 0.56),
                (t(144), 0.50),
                (t(152), 0.42),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.44),
                (t(28), 0.56),
                (t(31), 0.66),
                (t(32), 0.70),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.62),
                (t(52), 0.68),
                (t(56), 0.56),
                (t(60), 0.64),
                (t(63), 0.72),
                (t(64), 0.74),
                (t(72), 0.74),
                (t(78), 0.72),
                (t(79), 0.80),
                (t(80), 0.62),
                (t(88), 0.60),
                (t(96), 0.64),
                (t(100), 0.70),
                (t(104), 0.58),
                (t(112), 0.66),
                (t(119), 0.74),
                (t(120), 0.74),
                (t(128), 0.76),
                (t(134), 0.72),
                (t(135), 0.80),
                (t(136), 0.62),
                (t(144), 0.56),
                (t(152), 0.48),
                (t(156), 0.42),
                (t(160), 0.28),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.40),
                (t(16), 0.44),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(31), 0.58),
                (t(32), 0.62),
                (t(40), 0.64),
                (t(47), 0.68),
                (t(48), 0.50),
                (t(56), 0.44),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(72), 0.68),
                (t(79), 0.72),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.44),
                (t(112), 0.56),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(128), 0.70),
                (t(135), 0.74),
                (t(136), 0.54),
                (t(144), 0.48),
                (t(152), 0.40),
                (t(160), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.36),
                (t(16), 0.42),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(31), 0.58),
                (t(32), 0.62),
                (t(40), 0.62),
                (t(47), 0.70),
                (t(48), 0.54),
                (t(56), 0.48),
                (t(60), 0.58),
                (t(63), 0.66),
                (t(64), 0.68),
                (t(79), 0.74),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.44),
                (t(112), 0.58),
                (t(119), 0.68),
                (t(120), 0.68),
                (t(128), 0.70),
                (t(135), 0.76),
                (t(136), 0.54),
                (t(144), 0.48),
                (t(152), 0.40),
                (t(160), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.16),
                (t(28), 0.26),
                (t(31), 0.34),
                (t(32), 0.38),
                (t(40), 0.40),
                (t(47), 0.46),
                (t(48), 0.28),
                (t(56), 0.24),
                (t(60), 0.34),
                (t(63), 0.42),
                (t(64), 0.44),
                (t(79), 0.50),
                (t(80), 0.30),
                (t(96), 0.22),
                (t(104), 0.22),
                (t(112), 0.34),
                (t(119), 0.44),
                (t(120), 0.44),
                (t(128), 0.46),
                (t(135), 0.52),
                (t(136), 0.32),
                (t(144), 0.26),
                (t(152), 0.20),
                (t(160), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.28),
                (t(24), 0.34),
                (t(28), 0.44),
                (t(31), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(47), 0.64),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.48),
                (t(63), 0.56),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.38),
                (t(104), 0.40),
                (t(112), 0.52),
                (t(119), 0.62),
                (t(120), 0.62),
                (t(128), 0.64),
                (t(135), 0.70),
                (t(136), 0.48),
                (t(144), 0.42),
                (t(152), 0.36),
                (t(160), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.10),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(31), 0.46),
                (t(32), 0.50),
                (t(40), 0.50),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.48),
                (t(63), 0.56),
                (t(64), 0.58),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.36),
                (t(104), 0.34),
                (t(112), 0.48),
                (t(119), 0.58),
                (t(120), 0.60),
                (t(128), 0.62),
                (t(135), 0.68),
                (t(136), 0.48),
                (t(144), 0.40),
                (t(152), 0.32),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.06),
                (t(24), 0.18),
                (t(28), 0.28),
                (t(31), 0.36),
                (t(32), 0.40),
                (t(40), 0.42),
                (t(47), 0.48),
                (t(48), 0.32),
                (t(56), 0.28),
                (t(60), 0.38),
                (t(63), 0.46),
                (t(64), 0.48),
                (t(79), 0.54),
                (t(80), 0.34),
                (t(96), 0.26),
                (t(104), 0.24),
                (t(112), 0.36),
                (t(119), 0.46),
                (t(120), 0.48),
                (t(128), 0.50),
                (t(135), 0.56),
                (t(136), 0.36),
                (t(144), 0.28),
                (t(152), 0.22),
                (t(160), 0.10),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.82,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.70, 0.45, 0.15],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.35, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.53,
        eq_mid: 0.5,
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            chopper_device,
            bass_device,
            pad_device,
            rhodes_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Bookem",
        state,
        drums: drums_sidecar,
    }
}

/// Tabla Trance: a full-rack, 128-bar original Indian-fusion dance piece in the spirit of Talvin Singh's *HA!* material.
///
/// Six machines: four self-authored CORGY Indian voices (low bayan, high dayan, sitar and tanpura drone), a TEXZY sub
/// bass in D and a CHOPPER slicing the factory `indian-slope` break. All patterns are written here; no external audio,
/// lyrics or MIDI was used.
fn tabla_trance() -> Demo {
    const BPM: f32 = 132.0;

    // CORGY — TABLA BAY: low bayan strokes in the C2/D2/E2 register, syncopated and accented, with sparse breakdown
    // and ending readings and a final D resolve.
    let bayan_patterns = vec![
        note_bar(&[
            (0, Pitch::C, 2, 1, 120, true),
            (3, Pitch::C, 2, 1, 86, false),
            (6, Pitch::D, 2, 1, 96, false),
            (8, Pitch::E, 2, 1, 118, true),
            (10, Pitch::C, 2, 1, 82, false),
            (12, Pitch::D, 2, 1, 100, false),
            (14, Pitch::E, 2, 1, 88, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 118, true),
            (2, Pitch::D, 2, 1, 84, false),
            (5, Pitch::C, 2, 1, 92, false),
            (7, Pitch::E, 2, 1, 86, false),
            (8, Pitch::D, 2, 1, 116, true),
            (10, Pitch::E, 2, 1, 82, false),
            (12, Pitch::C, 2, 2, 102, false),
            (14, Pitch::C, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 1, 120, true),
            (3, Pitch::E, 2, 1, 84, false),
            (4, Pitch::C, 2, 1, 96, false),
            (6, Pitch::D, 2, 1, 90, false),
            (8, Pitch::C, 2, 2, 114, true),
            (11, Pitch::D, 2, 1, 88, false),
            (13, Pitch::E, 2, 1, 94, false),
            (14, Pitch::C, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 118, true),
            (2, Pitch::C, 2, 1, 80, false),
            (4, Pitch::D, 2, 2, 98, false),
            (7, Pitch::C, 2, 1, 88, false),
            (8, Pitch::E, 2, 1, 116, true),
            (9, Pitch::C, 2, 1, 80, false),
            (12, Pitch::D, 2, 2, 102, false),
            (15, Pitch::E, 2, 1, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 1, 122, true),
            (3, Pitch::C, 2, 1, 88, false),
            (6, Pitch::E, 2, 1, 94, false),
            (8, Pitch::D, 2, 2, 118, true),
            (10, Pitch::C, 2, 1, 86, false),
            (11, Pitch::C, 2, 1, 82, false),
            (13, Pitch::D, 2, 1, 96, false),
            (14, Pitch::E, 2, 1, 90, false),
            (15, Pitch::E, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 116, true),
            (3, Pitch::D, 2, 1, 86, false),
            (4, Pitch::D, 2, 1, 90, false),
            (7, Pitch::C, 2, 1, 82, false),
            (8, Pitch::E, 2, 2, 114, true),
            (11, Pitch::D, 2, 1, 88, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::D, 2, 1, 84, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 1, 120, true),
            (1, Pitch::C, 2, 1, 78, false),
            (4, Pitch::D, 2, 1, 96, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::C, 2, 2, 116, true),
            (10, Pitch::D, 2, 1, 86, false),
            (11, Pitch::E, 2, 1, 82, false),
            (14, Pitch::C, 2, 1, 96, false),
            (15, Pitch::D, 2, 1, 84, false),
        ]),
        note_bar(&[
            (2, Pitch::C, 2, 1, 82, false),
            (4, Pitch::D, 2, 2, 98, false),
            (6, Pitch::E, 2, 1, 86, false),
            (8, Pitch::C, 2, 2, 120, true),
            (10, Pitch::E, 2, 1, 84, false),
            (11, Pitch::C, 2, 1, 80, false),
            (12, Pitch::D, 2, 2, 100, false),
            (14, Pitch::E, 2, 1, 88, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 118, true),
            (4, Pitch::C, 2, 1, 84, false),
            (6, Pitch::D, 2, 1, 94, false),
            (8, Pitch::E, 2, 2, 114, true),
            (12, Pitch::D, 2, 1, 98, false),
            (14, Pitch::C, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 116, true),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::C, 2, 2, 112, true),
            (10, Pitch::D, 2, 1, 86, false),
            (14, Pitch::E, 2, 1, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 120, true),
            (2, Pitch::E, 2, 1, 82, false),
            (3, Pitch::C, 2, 1, 84, false),
            (6, Pitch::D, 2, 2, 96, false),
            (8, Pitch::D, 2, 1, 116, true),
            (10, Pitch::C, 2, 1, 80, false),
            (11, Pitch::E, 2, 1, 86, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::D, 2, 1, 88, false),
            (15, Pitch::E, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 2, 118, true),
            (3, Pitch::D, 2, 1, 84, false),
            (5, Pitch::C, 2, 1, 86, false),
            (6, Pitch::C, 2, 1, 80, false),
            (8, Pitch::C, 2, 2, 114, true),
            (10, Pitch::D, 2, 1, 88, false),
            (12, Pitch::E, 2, 1, 100, false),
            (13, Pitch::D, 2, 1, 84, false),
            (15, Pitch::C, 2, 1, 80, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 116, true),
            (2, Pitch::D, 2, 1, 82, false),
            (4, Pitch::C, 2, 1, 90, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::D, 2, 2, 118, true),
            (11, Pitch::C, 2, 1, 86, false),
            (13, Pitch::E, 2, 1, 94, false),
            (14, Pitch::D, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 1, 120, true),
            (1, Pitch::D, 2, 1, 80, false),
            (4, Pitch::C, 2, 2, 96, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::E, 2, 2, 114, true),
            (10, Pitch::C, 2, 1, 84, false),
            (12, Pitch::D, 2, 1, 100, false),
            (14, Pitch::E, 2, 1, 86, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 118, true),
            (2, Pitch::C, 2, 1, 82, false),
            (4, Pitch::D, 2, 1, 94, false),
            (5, Pitch::E, 2, 1, 86, false),
            (8, Pitch::E, 2, 2, 116, true),
            (10, Pitch::D, 2, 1, 88, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::C, 2, 1, 84, false),
            (15, Pitch::D, 2, 1, 80, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 116, true),
            (4, Pitch::C, 2, 1, 86, false),
            (8, Pitch::E, 2, 2, 114, true),
            (12, Pitch::D, 2, 1, 98, false),
        ]),
    ];

    // CORGY — TABLA DAY: fast high dayan strokes, 16th syncopations and 3+3+2 cross-rhythms, plus thirty-second rolls
    // for the builds and the bridge, then sparse breakdown and ending readings.
    let dayan_roll = {
        let mut pattern = Pattern::empty_in(Grid::ThirtySecond);
        for cell in 0..32 {
            let pitch = if cell % 2 == 0 { Pitch::D } else { Pitch::A };
            let octave = if cell % 4 == 0 { 5 } else { 4 };
            let velocity = if cell % 8 == 0 {
                112
            } else {
                84 + (cell % 4) as u8 * 4
            };
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    cell % 8 == 0,
                    cell as u8,
                    1,
                ))
                .expect("a thirty-second dayan roll fits its bar");
        }
        pattern
    };
    let dayan_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 4, 1, 120, true),
            (3, Pitch::D, 4, 1, 88, false),
            (6, Pitch::A, 4, 1, 96, false),
            (8, Pitch::D, 4, 1, 114, true),
            (11, Pitch::A, 4, 1, 88, false),
            (14, Pitch::D, 4, 1, 96, false),
        ]),
        note_bar(&[
            (1, Pitch::E, 5, 1, 84, false),
            (3, Pitch::E, 5, 1, 92, false),
            (5, Pitch::G, 4, 1, 88, false),
            (7, Pitch::G, 4, 1, 96, false),
            (9, Pitch::E, 5, 1, 84, false),
            (11, Pitch::E, 5, 1, 92, false),
            (13, Pitch::G, 4, 1, 88, false),
            (15, Pitch::G, 4, 1, 104, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 118, true),
            (2, Pitch::A, 4, 1, 88, false),
            (4, Pitch::D, 4, 1, 90, false),
            (6, Pitch::A, 4, 1, 88, false),
            (8, Pitch::D, 4, 1, 112, true),
            (10, Pitch::A, 4, 1, 88, false),
            (12, Pitch::D, 4, 1, 90, false),
            (14, Pitch::A, 4, 1, 96, true),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 116, true),
            (3, Pitch::A, 4, 1, 90, false),
            (6, Pitch::D, 5, 1, 92, false),
            (9, Pitch::D, 5, 1, 90, false),
            (12, Pitch::A, 4, 1, 100, true),
            (15, Pitch::D, 4, 1, 94, true),
        ]),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 4, 1, 116, true),
                (1, Pitch::A, 4, 1, 82, false),
                (2, Pitch::D, 4, 1, 84, false),
                (3, Pitch::A, 4, 1, 84, false),
                (4, Pitch::D, 4, 1, 100, true),
                (5, Pitch::A, 4, 1, 84, false),
                (6, Pitch::D, 4, 1, 86, false),
                (7, Pitch::A, 4, 1, 86, false),
                (8, Pitch::D, 4, 1, 108, true),
                (9, Pitch::A, 4, 1, 86, false),
                (10, Pitch::D, 4, 1, 88, false),
                (11, Pitch::A, 4, 1, 88, false),
                (12, Pitch::D, 4, 1, 104, true),
                (13, Pitch::A, 4, 1, 88, false),
                (14, Pitch::D, 4, 1, 90, false),
                (15, Pitch::A, 4, 1, 96, true),
            ],
        ),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (16, Pitch::D, 5, 1, 108, true),
                (17, Pitch::A, 4, 1, 86, false),
                (18, Pitch::D, 5, 1, 88, false),
                (19, Pitch::A, 4, 1, 88, false),
                (20, Pitch::E, 5, 1, 100, true),
                (21, Pitch::A, 4, 1, 88, false),
                (22, Pitch::D, 5, 1, 90, false),
                (23, Pitch::A, 4, 1, 90, false),
                (24, Pitch::E, 5, 1, 108, true),
                (25, Pitch::G, 4, 1, 90, false),
                (26, Pitch::E, 5, 1, 92, false),
                (27, Pitch::G, 4, 1, 92, false),
                (28, Pitch::E, 5, 1, 114, true),
                (29, Pitch::G, 4, 1, 94, false),
                (30, Pitch::E, 5, 1, 100, false),
                (31, Pitch::D, 5, 1, 110, true),
            ],
        ),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 4, 1, 116, true),
                (3, Pitch::A, 4, 1, 88, false),
                (6, Pitch::D, 4, 1, 96, false),
                (9, Pitch::E, 5, 1, 90, false),
                (12, Pitch::A, 4, 1, 108, true),
                (15, Pitch::D, 5, 1, 90, false),
                (18, Pitch::E, 5, 1, 100, false),
                (21, Pitch::D, 4, 1, 90, false),
                (24, Pitch::A, 4, 1, 110, true),
                (27, Pitch::E, 5, 1, 92, false),
                (30, Pitch::D, 5, 1, 104, true),
            ],
        ),
        dayan_roll,
        note_bar(&[
            (0, Pitch::D, 4, 1, 104, true),
            (8, Pitch::A, 4, 1, 92, false),
            (12, Pitch::D, 4, 1, 88, false),
        ]),
        note_bar(&[
            (2, Pitch::E, 5, 1, 86, false),
            (6, Pitch::G, 4, 1, 90, false),
            (10, Pitch::E, 5, 1, 86, false),
            (14, Pitch::G, 4, 1, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 110, true),
            (2, Pitch::D, 4, 1, 84, false),
            (4, Pitch::A, 4, 1, 90, false),
            (6, Pitch::D, 4, 1, 86, false),
            (8, Pitch::A, 4, 1, 104, true),
            (10, Pitch::D, 4, 1, 86, false),
            (12, Pitch::A, 4, 1, 90, false),
            (14, Pitch::D, 4, 1, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 108, true),
            (3, Pitch::D, 5, 1, 88, false),
            (6, Pitch::E, 5, 1, 90, false),
            (8, Pitch::D, 5, 1, 102, true),
            (10, Pitch::A, 4, 1, 86, false),
            (11, Pitch::E, 5, 1, 88, false),
            (13, Pitch::D, 5, 1, 94, false),
            (15, Pitch::A, 4, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 1, 120, true),
            (2, Pitch::A, 4, 1, 88, false),
            (3, Pitch::E, 5, 1, 86, false),
            (6, Pitch::D, 5, 1, 96, false),
            (8, Pitch::A, 4, 1, 114, true),
            (10, Pitch::D, 5, 1, 88, false),
            (11, Pitch::E, 5, 1, 86, false),
            (14, Pitch::A, 4, 1, 98, false),
            (15, Pitch::D, 5, 1, 92, false),
        ]),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 5, 1, 114, true),
                (1, Pitch::A, 4, 1, 86, false),
                (2, Pitch::D, 5, 1, 88, false),
                (4, Pitch::E, 5, 1, 96, true),
                (5, Pitch::A, 4, 1, 86, false),
                (6, Pitch::D, 5, 1, 88, false),
                (8, Pitch::A, 4, 1, 108, true),
                (9, Pitch::D, 5, 1, 86, false),
                (10, Pitch::E, 5, 1, 88, false),
                (12, Pitch::D, 5, 1, 104, true),
                (13, Pitch::G, 4, 1, 86, false),
                (14, Pitch::A, 4, 1, 88, false),
                (16, Pitch::D, 5, 1, 110, true),
                (18, Pitch::E, 5, 1, 90, false),
                (20, Pitch::A, 4, 1, 94, false),
                (22, Pitch::D, 5, 1, 96, false),
                (24, Pitch::E, 5, 1, 112, true),
                (26, Pitch::A, 4, 1, 90, false),
                (28, Pitch::D, 5, 1, 102, false),
                (30, Pitch::A, 4, 1, 98, false),
                (31, Pitch::D, 5, 1, 104, true),
            ],
        ),
        note_bar(&[
            (0, Pitch::D, 4, 1, 104, true),
            (6, Pitch::A, 4, 1, 88, false),
            (12, Pitch::D, 4, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 110, true),
            (4, Pitch::D, 5, 1, 86, false),
            (8, Pitch::D, 4, 1, 96, false),
            (12, Pitch::A, 4, 1, 88, false),
            (15, Pitch::D, 4, 1, 86, false),
        ]),
    ];

    // CORGY — SITAR: D Dorian/minor raga phrases, long held notes for the intro, breakdown and answers, and plucked
    // bends around them; slot 0 is the held D that closes the intro and the song.
    let sitar_patterns = vec![
        note_bar(&[(0, Pitch::D, 4, 16, 98, true)]),
        note_bar(&[
            (0, Pitch::D, 3, 8, 96, true),
            (8, Pitch::A, 3, 8, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 6, 102, true),
            (6, Pitch::E, 4, 1, 90, false),
            (7, Pitch::F, 4, 1, 92, false),
            (8, Pitch::G, 4, 2, 96, false),
            (10, Pitch::A, 4, 4, 100, false),
            (14, Pitch::G, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 106, true),
            (1, Pitch::E, 4, 1, 88, false),
            (2, Pitch::F, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 92, false),
            (4, Pitch::A, 4, 2, 102, true),
            (6, Pitch::G, 4, 1, 88, false),
            (7, Pitch::F, 4, 1, 88, false),
            (8, Pitch::E, 4, 1, 90, false),
            (9, Pitch::F, 4, 1, 88, false),
            (10, Pitch::D, 4, 2, 98, false),
            (12, Pitch::C, 4, 1, 86, false),
            (13, Pitch::D, 4, 3, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 2, 104, true),
            (2, Pitch::G, 4, 1, 88, false),
            (3, Pitch::A, 4, 2, 96, false),
            (5, Pitch::ASharp, 4, 1, 90, false),
            (6, Pitch::A, 4, 2, 94, false),
            (8, Pitch::G, 4, 2, 92, false),
            (10, Pitch::F, 4, 2, 90, false),
            (12, Pitch::D, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 104, true),
            (2, Pitch::C, 5, 1, 92, false),
            (3, Pitch::A, 4, 2, 94, false),
            (5, Pitch::G, 4, 1, 88, false),
            (6, Pitch::F, 4, 2, 98, false),
            (8, Pitch::E, 4, 1, 88, false),
            (9, Pitch::F, 4, 1, 90, false),
            (10, Pitch::G, 4, 2, 94, false),
            (12, Pitch::D, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 2, 106, true),
            (2, Pitch::D, 4, 1, 88, false),
            (3, Pitch::F, 4, 2, 94, false),
            (5, Pitch::A, 4, 1, 90, false),
            (6, Pitch::G, 4, 2, 96, false),
            (8, Pitch::F, 4, 1, 88, false),
            (9, Pitch::E, 4, 1, 90, false),
            (10, Pitch::F, 4, 2, 94, false),
            (12, Pitch::G, 4, 2, 96, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 2, 102, true),
            (2, Pitch::A, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 88, false),
            (4, Pitch::F, 4, 2, 94, false),
            (6, Pitch::G, 4, 1, 88, false),
            (7, Pitch::A, 4, 1, 90, false),
            (8, Pitch::F, 4, 2, 96, false),
            (10, Pitch::E, 4, 1, 88, false),
            (11, Pitch::D, 4, 1, 88, false),
            (12, Pitch::F, 4, 2, 92, false),
            (14, Pitch::D, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 12, 94, true),
            (12, Pitch::A, 4, 4, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 3, 8, 92, true),
            (8, Pitch::C, 4, 4, 86, false),
            (12, Pitch::D, 4, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 8, 92, true),
            (8, Pitch::E, 4, 2, 86, false),
            (10, Pitch::F, 4, 2, 88, false),
            (12, Pitch::D, 4, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 4, 96, true),
            (4, Pitch::A, 4, 2, 88, false),
            (6, Pitch::ASharp, 4, 2, 90, false),
            (8, Pitch::A, 4, 4, 94, false),
            (12, Pitch::G, 4, 2, 88, false),
            (14, Pitch::F, 4, 2, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 108, true),
            (2, Pitch::C, 5, 1, 92, false),
            (3, Pitch::A, 4, 1, 88, false),
            (4, Pitch::ASharp, 4, 2, 94, false),
            (6, Pitch::A, 4, 2, 96, false),
            (8, Pitch::G, 4, 1, 88, false),
            (9, Pitch::A, 4, 1, 90, false),
            (10, Pitch::F, 4, 2, 94, false),
            (12, Pitch::G, 4, 2, 96, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 108, true),
            (1, Pitch::D, 4, 1, 88, false),
            (2, Pitch::F, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 90, false),
            (4, Pitch::A, 4, 1, 92, false),
            (5, Pitch::ASharp, 4, 1, 90, false),
            (6, Pitch::A, 4, 1, 92, false),
            (7, Pitch::G, 4, 1, 88, false),
            (8, Pitch::F, 4, 1, 90, false),
            (9, Pitch::G, 4, 1, 88, false),
            (10, Pitch::A, 4, 2, 96, false),
            (12, Pitch::D, 5, 2, 102, true),
            (14, Pitch::C, 5, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 104, true),
            (2, Pitch::A, 4, 1, 88, false),
            (3, Pitch::G, 4, 1, 88, false),
            (4, Pitch::F, 4, 2, 92, false),
            (6, Pitch::E, 4, 1, 86, false),
            (7, Pitch::F, 4, 1, 88, false),
            (8, Pitch::D, 4, 2, 98, false),
            (10, Pitch::D, 4, 1, 86, false),
            (11, Pitch::E, 4, 1, 88, false),
            (12, Pitch::F, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 2, 104, true),
            (4, Pitch::F, 4, 2, 94, false),
            (6, Pitch::E, 4, 2, 90, false),
            (8, Pitch::D, 4, 4, 98, true),
            (14, Pitch::D, 4, 2, 90, false),
        ]),
    ];

    // CORGY — TANPURA: D/A drone beds and open fifths, from sparse two-note beds to dense five-note fifths and high
    // pulsing readings.
    let tanpura_patterns = vec![
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3)], 88),
        held_chord(&[(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3)], 90),
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)], 88),
        held_chord(
            &[(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3), (Pitch::A, 3)],
            90,
        ),
        held_chord(
            &[(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4), (Pitch::A, 4)],
            86,
        ),
        held_chord(&[(Pitch::D, 4), (Pitch::A, 4)], 84),
        held_chord(&[(Pitch::D, 4), (Pitch::A, 4), (Pitch::D, 5)], 82),
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3), (Pitch::A, 4)], 84),
        note_bar(&[
            (0, Pitch::D, 3, 8, 90, true),
            (8, Pitch::A, 3, 8, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 8, 92, true),
            (8, Pitch::D, 3, 8, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 8, 88, true),
            (8, Pitch::A, 4, 8, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 4, 88, true),
            (4, Pitch::A, 4, 4, 84, false),
            (8, Pitch::D, 5, 4, 80, false),
            (12, Pitch::A, 4, 4, 84, false),
        ]),
        held_chord(
            &[
                (Pitch::D, 2),
                (Pitch::A, 2),
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
            ],
            84,
        ),
        held_chord(
            &[
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
                (Pitch::A, 4),
                (Pitch::D, 5),
            ],
            86,
        ),
        held_chord(&[(Pitch::D, 2), (Pitch::A, 2)], 88),
        held_chord(
            &[
                (Pitch::D, 2),
                (Pitch::A, 2),
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
            ],
            92,
        ),
    ];

    // TEXZY — SUB BASS: electronic sub-bass in D, with root patterns over D/F/C/A, syncopated grooves, rolling builds,
    // held breakdown roots and a final D resolve.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 2, 8, 112, true),
            (8, Pitch::D, 2, 4, 102, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::D, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 8, 110, true),
            (8, Pitch::F, 2, 4, 100, false),
            (12, Pitch::C, 2, 2, 96, false),
            (14, Pitch::F, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 108, true),
            (8, Pitch::C, 2, 4, 100, false),
            (12, Pitch::G, 1, 2, 94, false),
            (14, Pitch::C, 2, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 8, 108, true),
            (8, Pitch::A, 1, 4, 100, false),
            (12, Pitch::E, 2, 2, 94, false),
            (14, Pitch::A, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 4, 112, true),
            (4, Pitch::D, 2, 2, 102, false),
            (6, Pitch::F, 2, 2, 98, false),
            (8, Pitch::A, 1, 4, 104, false),
            (12, Pitch::D, 2, 2, 100, false),
            (14, Pitch::C, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 4, 110, true),
            (3, Pitch::F, 2, 3, 100, false),
            (6, Pitch::A, 1, 2, 96, false),
            (8, Pitch::C, 2, 4, 104, false),
            (12, Pitch::F, 2, 2, 98, false),
            (14, Pitch::E, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 108, true),
            (4, Pitch::C, 2, 2, 100, false),
            (6, Pitch::E, 2, 2, 98, false),
            (8, Pitch::G, 1, 4, 104, false),
            (12, Pitch::C, 2, 2, 98, false),
            (14, Pitch::A, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 108, true),
            (4, Pitch::A, 1, 2, 100, false),
            (6, Pitch::C, 2, 2, 96, false),
            (8, Pitch::E, 2, 4, 102, false),
            (12, Pitch::A, 1, 2, 98, false),
            (14, Pitch::G, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 3, 112, true),
            (3, Pitch::D, 2, 2, 100, false),
            (5, Pitch::F, 2, 1, 94, false),
            (6, Pitch::A, 1, 3, 102, false),
            (10, Pitch::D, 2, 2, 98, false),
            (12, Pitch::C, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 3, 110, true),
            (3, Pitch::F, 2, 2, 100, false),
            (5, Pitch::A, 1, 1, 94, false),
            (6, Pitch::C, 2, 3, 102, false),
            (10, Pitch::F, 2, 2, 98, false),
            (12, Pitch::E, 2, 2, 96, false),
            (14, Pitch::F, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 3, 108, true),
            (3, Pitch::C, 2, 2, 100, false),
            (5, Pitch::E, 2, 1, 94, false),
            (6, Pitch::G, 1, 3, 102, false),
            (10, Pitch::C, 2, 2, 98, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::C, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 3, 108, true),
            (3, Pitch::A, 1, 2, 100, false),
            (5, Pitch::C, 2, 1, 94, false),
            (6, Pitch::E, 2, 3, 102, false),
            (10, Pitch::A, 1, 2, 98, false),
            (12, Pitch::G, 1, 2, 96, false),
            (14, Pitch::A, 1, 2, 98, false),
        ]),
        note_bar(&[(0, Pitch::D, 2, 16, 106, true)]),
        note_bar(&[(0, Pitch::F, 2, 16, 104, true)]),
        note_bar(&[(0, Pitch::A, 1, 16, 102, true)]),
        note_bar(&[
            (0, Pitch::D, 2, 8, 104, true),
            (8, Pitch::D, 2, 4, 98, false),
            (12, Pitch::D, 2, 4, 96, false),
        ]),
    ];

    // CHOPPER — INDIAN BREAKS: the factory `indian-slope` break sliced on the sixteenth grid, with rolling re-edits,
    // half-time, stutters, cross-rhythms, roll builds, sparse breakdown bars and an ending pattern.
    let chopper_patterns = vec![
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 5),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10), (14, 15)]),
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 4),
            (5, 4),
            (6, 6),
            (7, 6),
            (8, 8),
            (9, 8),
            (10, 9),
            (11, 9),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (2, 2),
            (3, 1),
            (5, 4),
            (6, 5),
            (8, 8),
            (10, 10),
            (11, 9),
            (13, 12),
            (14, 13),
            (15, 15),
        ]),
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12)]),
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10), (15, 15)]),
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (4, 2),
            (6, 3),
            (8, 4),
            (9, 5),
            (10, 6),
            (11, 7),
            (12, 8),
            (13, 9),
            (14, 10),
            (15, 11),
        ]),
        slice_bar(&[(0, 0), (6, 6), (12, 12)]),
        slice_bar(&[(0, 8), (4, 10), (8, 12), (12, 14)]),
        slice_bar(&[
            (0, 0),
            (1, 2),
            (2, 4),
            (3, 6),
            (4, 8),
            (5, 10),
            (6, 12),
            (7, 14),
            (8, 15),
            (9, 13),
            (10, 11),
            (11, 9),
            (12, 7),
            (13, 5),
            (14, 3),
            (15, 1),
        ]),
        slice_bar(&[(0, 0), (4, 4), (6, 5), (8, 8), (10, 9), (12, 12), (14, 14)]),
        slice_bar(&[
            (0, 0),
            (4, 1),
            (6, 2),
            (8, 3),
            (9, 4),
            (10, 5),
            (11, 6),
            (12, 7),
            (13, 8),
            (14, 9),
            (15, 10),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 3),
            (2, 2),
            (3, 5),
            (4, 4),
            (5, 7),
            (6, 6),
            (7, 9),
            (8, 8),
            (9, 11),
            (10, 10),
            (11, 13),
            (12, 12),
            (13, 15),
            (14, 14),
            (15, 13),
        ]),
        slice_bar(&[(0, 0), (6, 8), (12, 12), (15, 15)]),
    ];

    // The drum-side pair: every demo carries eight grooves even when its rack has no drum machine. These are the
    // Indian percussion kit readings the drum machine offers under Tabla Trance, built from the conga, clave and shaker
    // slots alongside the kit's kick and snare.
    let indian_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Clave, &[0, 6, 12], &[0]),
            (Drum::Shaker, &[2, 6, 10, 14], &[10]),
            (Drum::LowConga, &[8], &[]),
        ],
    );
    let indian_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::LowConga, &[2, 7, 10], &[7]),
            (Drum::HighConga, &[3, 5, 11, 14], &[5, 14]),
            (Drum::Clave, &[0, 6, 12], &[12]),
            (Drum::Shaker, &[1, 5, 9, 13], &[9]),
        ],
    );
    let indian_sync = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0, 10]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::LowConga, &[1, 3, 8, 13], &[3, 13]),
            (Drum::HighConga, &[2, 5, 7, 11, 15], &[7, 15]),
            (Drum::Clave, &[4, 9, 14], &[9]),
        ],
    );
    let indian_half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::LowConga, &[4, 12], &[12]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Clave, &[15], &[]),
        ],
    );
    let indian_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::LowConga, &[8, 9, 10, 11, 12], &[8, 10]),
            (Drum::HighConga, &[12, 13, 14, 15], &[14]),
            (Drum::LowTom, &[14], &[]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::Clave, &[0, 6], &[6]),
        ],
    );
    let indian_sparse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Clave, &[4, 12], &[12]),
            (Drum::LowConga, &[0, 8], &[0]),
        ],
    );
    let indian_build = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (
                Drum::LowConga,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::HighConga, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11]),
            (Drum::Clave, &[0, 8], &[8]),
        ],
    );
    let indian_turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::LowConga, &[10, 11], &[10]),
            (Drum::HighConga, &[13, 14], &[14]),
            (Drum::LowTom, &[14], &[]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::HighTom, &[13], &[]),
        ],
    );
    let drums_sidecar = [
        indian_intro,
        indian_groove,
        indian_sync,
        indian_half_time,
        indian_roll,
        indian_sparse,
        indian_build,
        indian_turnaround,
    ];

    // The 128-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Chorus/Drop 1 32-47,
    // Breakdown 1 48-55, Build 2 56-63, Chorus/Drop 2 64-79, Bridge/half-time 80-95, Build 3 96-103,
    // Final Chorus/Drop 3 104-119, Outro/Ending 120-127. Tanpura is continuous; the sitar opens the intro, the
    // chopper is absent in the intro and drops out of the first half of Breakdown 1, and every bar sounds.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 128, "Tabla Trance's form is 128 bars");
        built
    };

    let mut bayan_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bayan_segments.extend(cycle(&[8, 9], 4)); // Intro
    bayan_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Chorus/Drop 1
    bayan_segments.extend(cycle(&[8, 14, 9, 15], 2)); // Breakdown 1
    bayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Chorus/Drop 2
    bayan_segments.extend(cycle(&[1, 5, 12, 13], 4)); // Bridge/half-time
    bayan_segments.extend(cycle(&[6, 7, 10, 11], 2)); // Build 3
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Final Chorus/Drop 3
    bayan_segments.extend(cycle(&[8, 14, 9, 15], 2)); // Outro/Ending
    let bayan_form = build_form(&bayan_segments);

    let mut dayan_segments: Vec<(Option<usize>, usize)> = Vec::new();
    dayan_segments.extend([(None, 4), (Some(8), 2), (Some(9), 2)]); // Intro: dayan enters at bar 4
    dayan_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    dayan_segments.extend(cycle(&[2, 3, 4, 5], 2)); // Build 1
    dayan_segments.extend(cycle(&[0, 2, 12, 13], 3)); // Chorus/Drop 1
    dayan_segments.extend([(Some(0), 1), (Some(2), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[8, 9, 14, 15], 2)); // Breakdown 1
    dayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    dayan_segments.extend(cycle(&[0, 1, 12, 13], 3)); // Chorus/Drop 2
    dayan_segments.extend([(Some(0), 1), (Some(1), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[6, 7, 10, 11], 4)); // Bridge/half-time
    dayan_segments.extend(cycle(&[4, 7, 6, 13], 2)); // Build 3
    dayan_segments.extend(cycle(&[0, 2, 12, 7], 3)); // Final Chorus/Drop 3
    dayan_segments.extend([(Some(0), 1), (Some(2), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[10, 14, 9, 15], 2)); // Outro/Ending
    let dayan_form = build_form(&dayan_segments);

    let mut sitar_segments: Vec<(Option<usize>, usize)> = Vec::new();
    sitar_segments.extend(cycle(&[0, 1], 4)); // Intro
    sitar_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    sitar_segments.extend(cycle(&[2, 3, 12, 13], 2)); // Build 1
    sitar_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Chorus/Drop 1
    sitar_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 1
    sitar_segments.extend(cycle(&[2, 3, 6, 7], 2)); // Build 2
    sitar_segments.extend(cycle(&[4, 5, 12, 13], 4)); // Chorus/Drop 2
    sitar_segments.extend(cycle(&[8, 10, 14, 15], 4)); // Bridge/half-time
    sitar_segments.extend(cycle(&[3, 6, 13, 12], 2)); // Build 3
    sitar_segments.extend(cycle(&[12, 14, 13, 15], 4)); // Final Chorus/Drop 3
    sitar_segments.extend([(Some(10), 2), (Some(11), 2), (Some(1), 2), (Some(0), 2)]); // Outro/Ending
    let sitar_form = build_form(&sitar_segments);

    let mut tanpura_segments: Vec<(Option<usize>, usize)> = Vec::new();
    tanpura_segments.extend(cycle(&[0, 2], 4)); // Intro
    tanpura_segments.extend(cycle(&[0, 2, 3, 1], 4)); // Groove 1
    tanpura_segments.extend(cycle(&[2, 4, 5, 6], 2)); // Build 1
    tanpura_segments.extend(cycle(&[3, 4, 12, 13], 4)); // Chorus/Drop 1
    tanpura_segments.extend(cycle(&[8, 9, 10, 14], 2)); // Breakdown 1
    tanpura_segments.extend(cycle(&[0, 2, 4, 7], 2)); // Build 2
    tanpura_segments.extend(cycle(&[4, 5, 12, 13], 4)); // Chorus/Drop 2
    tanpura_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Bridge/half-time
    tanpura_segments.extend(cycle(&[1, 3, 4, 13], 2)); // Build 3
    tanpura_segments.extend(cycle(&[3, 4, 6, 13], 4)); // Final Chorus/Drop 3
    tanpura_segments.extend([(Some(14), 2), (Some(15), 6)]); // Outro/Ending
    let tanpura_form = build_form(&tanpura_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4), (Some(12), 4)]); // Intro: bass enters under the second half
    bass_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    bass_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Chorus/Drop 1 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(12), 2)]); // Breakdown 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 2
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    bass_segments.extend([(Some(12), 4), (Some(13), 4), (Some(14), 4), (Some(12), 4)]); // Bridge/half-time
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final Chorus/Drop 3 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final Chorus/Drop 3 second half
    bass_segments.extend([(Some(12), 4), (Some(15), 4)]); // Outro/Ending: resolve on D
    let bass_form = build_form(&bass_segments);

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend([(None, 8)]); // Intro: the break waits
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    chopper_segments.extend(cycle(&[7, 8, 12, 13], 2)); // Build 1
    chopper_segments.extend(cycle(&[0, 4, 1, 3], 3)); // Chorus/Drop 1
    chopper_segments.extend([(Some(0), 1), (Some(4), 1), (Some(7), 1), (Some(12), 1)]); // drop-end roll build + fill
    chopper_segments.extend([(None, 4), (Some(9), 2), (Some(10), 2)]); // Breakdown 1: out, then thin
    chopper_segments.extend(cycle(&[6, 7, 13, 8], 2)); // Build 2
    chopper_segments.extend(cycle(&[0, 1, 4, 14], 3)); // Chorus/Drop 2
    chopper_segments.extend([(Some(0), 1), (Some(1), 1), (Some(7), 1), (Some(12), 1)]); // drop-end roll build + fill
    chopper_segments.extend(cycle(&[2, 12, 11, 5], 4)); // Bridge/half-time
    chopper_segments.extend(cycle(&[6, 13, 8, 7], 2)); // Build 3
    chopper_segments.extend(cycle(&[14, 4, 0, 1], 3)); // Final Chorus/Drop 3
    chopper_segments.extend([(Some(14), 1), (Some(4), 1), (Some(12), 1), (Some(7), 1)]); // drop-end fill + roll build
    chopper_segments.extend([(Some(15), 4), (None, 4)]); // Outro/Ending: thin out to the resolve
    let chopper_form = build_form(&chopper_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bayan_form);
    place_form(&mut arrangement, 2, &dayan_form);
    place_form(&mut arrangement, 3, &sitar_form);
    place_form(&mut arrangement, 4, &tanpura_form);
    place_form(&mut arrangement, 5, &bass_form);
    place_form(&mut arrangement, 6, &chopper_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The low bayan is compressed and dry; the high dayan sends to a small room and the
    // rack; the sitar runs through chorus and delay sends with the rack reverb; the tanpura is chorused into the rack
    // reverb; the sub bass is compressed and centred; the break is compressed with a light room send.
    let mut bayan_device = saved_device(
        1,
        DeviceKind::Corgy,
        "TABLA BAY",
        bank_of(&bayan_patterns),
        0.56,
    );
    bayan_device.corgy.patch = Some("TABLA BAY".to_string());
    bayan_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.50, 0.55, 0.45],
            [true, false],
        ),
        0.55,
        [0.0, 0.0],
    );
    bayan_device.mix.pan = -0.18;
    bayan_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.38), (32, 0.64), (64, 0.44), (95, 0.60)],
        )],
    }];

    let mut dayan_device = saved_device(
        2,
        DeviceKind::Corgy,
        "TABLA DAY",
        bank_of(&dayan_patterns),
        0.50,
    );
    dayan_device.corgy.patch = Some("TABLA DAY".to_string());
    dayan_device.mix = strip_mix(
        effect_slot(
            EffectKind::Reverb,
            Routing::Send,
            [0.32, 0.55, 0.04],
            [false, false],
        ),
        0.42,
        [0.30, 0.0],
    );
    dayan_device.mix.pan = 0.20;
    dayan_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.44), (24, 0.64), (48, 0.48), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut sitar_device = saved_device(
        3,
        DeviceKind::Corgy,
        "SITAR",
        bank_of(&sitar_patterns),
        0.50,
    );
    sitar_device.corgy.patch = Some("SITAR".to_string());
    sitar_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.46,
        [0.38, 0.16],
    );
    sitar_device.mix.slots[1] = effect_slot(
        EffectKind::Delay,
        Routing::Send,
        [eighth, 0.38, 0.55],
        [false, false],
    );
    sitar_device.mix.sends[1] = 0.44;
    sitar_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 12,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.64), (48, 0.48), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut tanpura_device = saved_device(
        4,
        DeviceKind::Corgy,
        "TANPURA",
        bank_of(&tanpura_patterns),
        0.40,
    );
    tanpura_device.corgy.patch = Some("TANPURA".to_string());
    tanpura_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.52, 0.62],
            [false, false],
        ),
        0.42,
        [0.52, 0.0],
    );
    tanpura_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.60), (48, 0.46), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut bass_device = saved_device(
        5,
        DeviceKind::Texzy,
        "SUB BASS",
        bank_of(&bass_patterns),
        0.66,
    );
    bass_device.texzy.patch = Some("SUB BASS".to_string());
    // SUB BASS is ALGO 8 (`patch.algorithm == 7`); a saved `algo` of 0 is an explicit ALGO 1 override, so keep it in step.
    bass_device.texzy.algo = 7;
    bass_device.knobs.cutoff = 0.62;
    bass_device.knobs.resonance = 0.12;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.45],
            [true, false],
        ),
        0.60,
        [0.0, 0.0],
    );
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 5 },
            &[(0, 0.50), (24, 0.54), (64, 0.46), (95, 0.50)],
        )],
    }];

    let mut chopper_device = saved_device(
        6,
        DeviceKind::Chopper,
        "INDIAN BREAKS",
        bank_of(&chopper_patterns),
        0.60,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("indian-slope")
        .expect("indian-slope is a shipped Funk factory break");
    chopper_device.chopper.break_name = Some(break_meta.name.to_string());
    chopper_device.chopper.bar_start = break_meta.bar_start;
    chopper_device.chopper.bar_end = break_meta.bar_end;
    chopper_device.chopper.speed = crate::state::DEFAULT_CHOPPER_SPEED;
    chopper_device.chopper.repeat_random = false;
    chopper_device.chopper.stretch = false;
    chopper_device.knobs.cutoff = 0.76;
    chopper_device.knobs.resonance = 0.08;
    chopper_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        0.85,
        [0.16, 0.0],
    );
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.56), (48, 0.42), (72, 0.60), (95, 0.46)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95), the tabla/percussion/break tracks carry no Volume lane (compressor,
    // tuning, sends and pan carry them), and the rack reverb/delay plus the sitar/tanpura/bass/break effects carry the
    // arcs. CORGY voices do not read the 303 tone, so their lanes name EffectKnob, GlobalSend, Send and Pan only.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(4), 0.86),
                (t(8), 0.88),
                (t(16), 0.90),
                (t(24), 0.84),
                (t(28), 0.88),
                (t(31), 0.92),
                (t(32), 0.95),
                (t(40), 0.95),
                (t(46), 0.94),
                (t(47), 0.95),
                (t(48), 0.86),
                (t(52), 0.82),
                (t(56), 0.84),
                (t(60), 0.88),
                (t(63), 0.92),
                (t(64), 0.95),
                (t(72), 0.95),
                (t(78), 0.94),
                (t(79), 0.95),
                (t(80), 0.88),
                (t(88), 0.88),
                (t(96), 0.84),
                (t(100), 0.88),
                (t(103), 0.92),
                (t(104), 0.95),
                (t(112), 0.95),
                (t(118), 0.94),
                (t(119), 0.95),
                (t(120), 0.88),
                (t(124), 0.84),
                (t(128), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(31), 0.64),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.62),
                (t(52), 0.68),
                (t(56), 0.56),
                (t(60), 0.64),
                (t(64), 0.72),
                (t(72), 0.72),
                (t(78), 0.74),
                (t(79), 0.80),
                (t(80), 0.60),
                (t(88), 0.58),
                (t(96), 0.54),
                (t(100), 0.62),
                (t(103), 0.70),
                (t(104), 0.72),
                (t(112), 0.72),
                (t(118), 0.74),
                (t(119), 0.80),
                (t(120), 0.64),
                (t(124), 0.56),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.50),
                (t(24), 0.50),
                (t(32), 0.44),
                (t(46), 0.36),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.42),
                (t(78), 0.34),
                (t(79), 0.26),
                (t(80), 0.44),
                (t(96), 0.42),
                (t(104), 0.42),
                (t(118), 0.34),
                (t(119), 0.26),
                (t(120), 0.42),
                (t(128), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(31), 0.54),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.44),
                (t(56), 0.40),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.60),
                (t(72), 0.58),
                (t(78), 0.54),
                (t(79), 0.66),
                (t(80), 0.48),
                (t(88), 0.46),
                (t(96), 0.40),
                (t(100), 0.48),
                (t(103), 0.56),
                (t(104), 0.58),
                (t(112), 0.58),
                (t(118), 0.54),
                (t(119), 0.66),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.48),
                (t(32), 0.54),
                (t(47), 0.62),
                (t(48), 0.48),
                (t(64), 0.56),
                (t(79), 0.66),
                (t(80), 0.50),
                (t(96), 0.48),
                (t(104), 0.54),
                (t(119), 0.64),
                (t(120), 0.50),
                (t(128), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.42),
                (t(8), 0.40),
                (t(24), 0.46),
                (t(32), 0.40),
                (t(48), 0.44),
                (t(56), 0.42),
                (t(64), 0.40),
                (t(80), 0.46),
                (t(96), 0.42),
                (t(104), 0.40),
                (t(120), 0.44),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.52),
                (t(24), 0.48),
                (t(28), 0.58),
                (t(32), 0.56),
                (t(40), 0.54),
                (t(48), 0.44),
                (t(52), 0.40),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(64), 0.56),
                (t(72), 0.54),
                (t(80), 0.48),
                (t(96), 0.46),
                (t(100), 0.54),
                (t(104), 0.56),
                (t(112), 0.54),
                (t(120), 0.48),
                (t(124), 0.44),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(32), 0.52),
                (t(40), 0.50),
                (t(48), 0.36),
                (t(56), 0.38),
                (t(60), 0.52),
                (t(64), 0.54),
                (t(72), 0.52),
                (t(80), 0.44),
                (t(96), 0.40),
                (t(100), 0.52),
                (t(104), 0.54),
                (t(112), 0.52),
                (t(120), 0.44),
                (t(124), 0.40),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.56),
                (t(8), 0.58),
                (t(24), 0.54),
                (t(32), 0.60),
                (t(48), 0.58),
                (t(56), 0.56),
                (t(64), 0.62),
                (t(80), 0.56),
                (t(96), 0.58),
                (t(104), 0.62),
                (t(120), 0.56),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.40),
                (t(40), 0.42),
                (t(48), 0.32),
                (t(56), 0.34),
                (t(60), 0.44),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(80), 0.38),
                (t(88), 0.40),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.44),
                (t(120), 0.36),
                (t(124), 0.30),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.30),
                (t(24), 0.26),
                (t(28), 0.40),
                (t(32), 0.42),
                (t(40), 0.40),
                (t(46), 0.46),
                (t(47), 0.58),
                (t(48), 0.44),
                (t(52), 0.46),
                (t(56), 0.34),
                (t(60), 0.42),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(78), 0.48),
                (t(79), 0.60),
                (t(80), 0.38),
                (t(88), 0.36),
                (t(96), 0.30),
                (t(100), 0.40),
                (t(104), 0.46),
                (t(112), 0.44),
                (t(118), 0.46),
                (t(119), 0.60),
                (t(120), 0.40),
                (t(124), 0.30),
                (t(128), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(48), 0.44),
                (t(56), 0.40),
                (t(60), 0.52),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(100), 0.50),
                (t(104), 0.54),
                (t(112), 0.60),
                (t(120), 0.46),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.44),
                (t(40), 0.46),
                (t(48), 0.36),
                (t(56), 0.32),
                (t(60), 0.44),
                (t(64), 0.48),
                (t(72), 0.50),
                (t(80), 0.38),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.52),
                (t(120), 0.38),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 1 },
            &[
                (t(0), 0.14),
                (t(8), 0.24),
                (t(24), 0.20),
                (t(28), 0.36),
                (t(32), 0.36),
                (t(40), 0.34),
                (t(48), 0.28),
                (t(56), 0.26),
                (t(60), 0.40),
                (t(64), 0.42),
                (t(72), 0.40),
                (t(80), 0.32),
                (t(96), 0.26),
                (t(100), 0.38),
                (t(104), 0.42),
                (t(112), 0.40),
                (t(120), 0.30),
                (t(128), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.42),
                (t(24), 0.38),
                (t(28), 0.54),
                (t(32), 0.52),
                (t(40), 0.50),
                (t(46), 0.54),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.44),
                (t(60), 0.56),
                (t(64), 0.58),
                (t(72), 0.56),
                (t(78), 0.58),
                (t(79), 0.70),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(100), 0.54),
                (t(104), 0.58),
                (t(112), 0.56),
                (t(118), 0.58),
                (t(119), 0.70),
                (t(120), 0.46),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.16),
                (t(24), 0.14),
                (t(28), 0.26),
                (t(32), 0.28),
                (t(40), 0.28),
                (t(47), 0.38),
                (t(48), 0.24),
                (t(56), 0.20),
                (t(60), 0.32),
                (t(64), 0.34),
                (t(72), 0.34),
                (t(79), 0.42),
                (t(80), 0.24),
                (t(96), 0.18),
                (t(100), 0.28),
                (t(104), 0.32),
                (t(112), 0.32),
                (t(119), 0.42),
                (t(120), 0.24),
                (t(128), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.38),
                (t(8), 0.42),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(32), 0.48),
                (t(40), 0.46),
                (t(46), 0.50),
                (t(47), 0.64),
                (t(48), 0.52),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.56),
                (t(72), 0.54),
                (t(78), 0.58),
                (t(79), 0.68),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.56),
                (t(112), 0.54),
                (t(118), 0.56),
                (t(119), 0.68),
                (t(120), 0.46),
                (t(124), 0.40),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.38),
                (t(24), 0.36),
                (t(28), 0.48),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.50),
                (t(64), 0.54),
                (t(72), 0.56),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(100), 0.48),
                (t(104), 0.52),
                (t(112), 0.58),
                (t(120), 0.44),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.46),
                (t(8), 0.47),
                (t(24), 0.46),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(56), 0.47),
                (t(64), 0.48),
                (t(80), 0.46),
                (t(96), 0.44),
                (t(104), 0.45),
                (t(120), 0.47),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.28),
                (t(4), 0.44),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.50),
                (t(28), 0.66),
                (t(31), 0.76),
                (t(32), 0.78),
                (t(40), 0.80),
                (t(48), 0.48),
                (t(56), 0.52),
                (t(60), 0.68),
                (t(63), 0.80),
                (t(64), 0.82),
                (t(72), 0.84),
                (t(80), 0.66),
                (t(88), 0.70),
                (t(96), 0.50),
                (t(100), 0.64),
                (t(103), 0.78),
                (t(104), 0.80),
                (t(112), 0.84),
                (t(119), 0.86),
                (t(120), 0.68),
                (t(124), 0.54),
                (t(128), 0.32),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(8), 0.14),
                (t(16), 0.18),
                (t(24), 0.12),
                (t(28), 0.22),
                (t(31), 0.32),
                (t(32), 0.34),
                (t(40), 0.36),
                (t(48), 0.18),
                (t(56), 0.16),
                (t(60), 0.26),
                (t(63), 0.34),
                (t(64), 0.36),
                (t(72), 0.38),
                (t(80), 0.24),
                (t(96), 0.16),
                (t(100), 0.26),
                (t(103), 0.34),
                (t(104), 0.38),
                (t(112), 0.40),
                (t(119), 0.40),
                (t(120), 0.26),
                (t(124), 0.18),
                (t(128), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(40), 0.62),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(72), 0.64),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(100), 0.56),
                (t(103), 0.64),
                (t(104), 0.66),
                (t(112), 0.64),
                (t(119), 0.66),
                (t(120), 0.52),
                (t(124), 0.46),
                (t(128), 0.42),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.56),
                (t(16), 0.66),
                (t(24), 0.48),
                (t(28), 0.66),
                (t(31), 0.80),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(46), 0.88),
                (t(47), 0.92),
                (t(48), 0.56),
                (t(52), 0.44),
                (t(56), 0.52),
                (t(60), 0.70),
                (t(63), 0.84),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(78), 0.90),
                (t(79), 0.94),
                (t(80), 0.72),
                (t(88), 0.78),
                (t(96), 0.50),
                (t(100), 0.66),
                (t(103), 0.84),
                (t(104), 0.86),
                (t(112), 0.92),
                (t(118), 0.90),
                (t(119), 0.94),
                (t(120), 0.84),
                (t(124), 0.68),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.08),
                (t(28), 0.14),
                (t(31), 0.22),
                (t(32), 0.24),
                (t(40), 0.26),
                (t(48), 0.10),
                (t(56), 0.10),
                (t(60), 0.18),
                (t(63), 0.26),
                (t(64), 0.28),
                (t(72), 0.30),
                (t(80), 0.16),
                (t(96), 0.12),
                (t(100), 0.20),
                (t(103), 0.28),
                (t(104), 0.30),
                (t(112), 0.32),
                (t(119), 0.34),
                (t(120), 0.20),
                (t(124), 0.12),
                (t(128), 0.06),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.20),
                (t(28), 0.30),
                (t(31), 0.40),
                (t(32), 0.42),
                (t(40), 0.44),
                (t(48), 0.24),
                (t(56), 0.22),
                (t(60), 0.34),
                (t(63), 0.42),
                (t(64), 0.44),
                (t(72), 0.46),
                (t(80), 0.30),
                (t(96), 0.24),
                (t(100), 0.34),
                (t(103), 0.42),
                (t(104), 0.44),
                (t(112), 0.46),
                (t(119), 0.48),
                (t(120), 0.32),
                (t(124), 0.24),
                (t(128), 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(40), 0.62),
                (t(46), 0.58),
                (t(47), 0.66),
                (t(48), 0.48),
                (t(56), 0.44),
                (t(60), 0.54),
                (t(63), 0.62),
                (t(64), 0.66),
                (t(72), 0.64),
                (t(78), 0.60),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(100), 0.56),
                (t(103), 0.64),
                (t(104), 0.66),
                (t(112), 0.64),
                (t(118), 0.60),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(124), 0.46),
                (t(128), 0.42),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.22),
                (t(24), 0.20),
                (t(28), 0.32),
                (t(31), 0.42),
                (t(32), 0.46),
                (t(40), 0.44),
                (t(46), 0.52),
                (t(47), 0.66),
                (t(48), 0.56),
                (t(52), 0.62),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(63), 0.60),
                (t(64), 0.58),
                (t(72), 0.52),
                (t(78), 0.56),
                (t(79), 0.70),
                (t(80), 0.46),
                (t(88), 0.44),
                (t(96), 0.54),
                (t(100), 0.62),
                (t(103), 0.58),
                (t(104), 0.56),
                (t(112), 0.52),
                (t(118), 0.56),
                (t(119), 0.70),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.36, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.48,
        eq_mid: 0.5,
        eq_high: 0.53,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bayan_device,
            dayan_device,
            sitar_device,
            tanpura_device,
            bass_device,
            chopper_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Tabla Trance",
        state,
        drums: drums_sidecar,
    }
}

/// Italo Rave: a full-rack, 128-bar original early-90s Italo piano house piece in the spirit of ASHA's "JJ Tribute"
/// and Jinny's "Keep Warm".
///
/// Six machines: a 909 drum kit, the self-authored CORGY `RAVE PIANO` voice, a TEXZY pick bass, a JUNIOR string pad,
/// a CEAZY rave organ and a CEAZY saw lead, all over an A-minor Am | F | C | G progression. Every pattern is written
/// here; no external audio, lyrics or MIDI was used.
fn italo_rave() -> Demo {
    const BPM: f32 = 130.0;

    // DRUMS — RAVE DRUMS: the factory 909 kit on a four-on-the-floor kick, clap/snare on two and four, closed and open
    // hats, ride and toms for the lifts and turnarounds. The first eight bars are the demo's drum machine side.
    let rave_four = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_snare = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_clap_snare = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
        ],
    );
    let rave_hat_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[3, 7, 11, 15],
            ),
            (Drum::OpenHat, &[2, 6, 10, 14], &[14]),
        ],
    );
    let rave_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 4, 8, 12, 14], &[0, 8, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let rave_half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Clap, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Ride, &[4], &[]),
        ],
    );
    let rave_build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6, 10]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[15], &[15]),
        ],
    );
    let rave_turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let drums_sidecar = [
        rave_four,
        rave_snare,
        rave_clap_snare,
        rave_hat_lift,
        rave_ride,
        rave_half_time,
        rave_build_roll,
        rave_turnaround,
    ];
    let rave_hats_only = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_tom_push = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[4]),
            (Drum::Snare, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::LowTom, &[10], &[10]),
            (Drum::MidTom, &[11], &[11]),
            (Drum::HighTom, &[14], &[14]),
        ],
    );
    let rave_snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 5, 12, 13, 14, 15], &[4, 12, 14]),
            (Drum::ClosedHat, &[2, 6, 10, 11], &[2, 6, 10]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let rave_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Cowbell, &[6, 14], &[14]),
        ],
    );
    let rave_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::OpenHat, &[7, 15], &[15]),
            (Drum::Ride, &[12], &[12]),
        ],
    );
    let rave_bridge = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 6, 10, 14]),
            (
                Drum::ClosedHat,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[3, 7, 11, 15],
            ),
            (Drum::LowTom, &[14], &[14]),
        ],
    );
    let rave_ending = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::LowTom, &[13], &[13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let mut drums = drums_sidecar.to_vec();
    drums.extend([
        rave_hats_only,
        rave_crash,
        rave_tom_push,
        rave_snare_roll,
        rave_peak,
        rave_break,
        rave_bridge,
        rave_ending,
    ]);

    // The four-bar A-minor piano-house progression: Am | F | C | G.
    let chords: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
    ];
    let piano_high: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::E, 5), (Pitch::A, 5)],
        &[(Pitch::F, 4), (Pitch::C, 5), (Pitch::F, 5)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5)],
        &[(Pitch::G, 4), (Pitch::D, 5), (Pitch::G, 5)],
    ];

    // CORGY — RAVE PIANO: offbeat stabs (slots 0-3), syncopated stabs (4-7), high offbeat stabs (8-11) and the piano
    // hook (12-15), each four-bar cycle following Am | F | C | G.
    let mut piano_patterns: Vec<Pattern> = Vec::new();
    for chord in chords {
        piano_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 108));
    }
    for chord in chords {
        piano_patterns.push(stab_chords(chord, &[0, 3, 6, 8, 11, 14], 2, 104));
    }
    for chord in piano_high {
        piano_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 104));
    }
    let hook_bar = |chord: &[(Pitch, i8)], melody: &[PlayedNote]| -> Pattern {
        let mut pattern = Pattern::empty_in(Grid::Sixteenth);
        add_chord(&mut pattern, 0, 16, 84, false, chord);
        for &(start, pitch, octave, length, velocity, accent) in melody {
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    accent,
                    start as u8,
                    length,
                ))
                .expect("an Italo piano hook fits its bar");
        }
        pattern
    };
    piano_patterns.push(hook_bar(
        chords[0],
        &[
            (0, Pitch::E, 5, 2, 112, true),
            (2, Pitch::D, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::A, 4, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[1],
        &[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[2],
        &[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::E, 5, 2, 100, false),
            (8, Pitch::G, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::C, 5, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[3],
        &[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 2, 100, false),
            (4, Pitch::G, 4, 2, 106, false),
            (6, Pitch::B, 4, 2, 100, false),
            (8, Pitch::D, 5, 2, 104, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::B, 4, 4, 104, false),
        ],
    ));

    // TEXZY — ITALO BASS: offbeat roots (slots 0-3), syncopated running figures (4-7), driving eighth-note octaves
    // (8-11) and held root resolves (12-15), one shape per chord root over Am | F | C | G.
    let bass_tones: [&[(Pitch, i8); 3]; 4] = [
        &[(Pitch::A, 2), (Pitch::E, 3), (Pitch::A, 3)],
        &[(Pitch::F, 2), (Pitch::C, 3), (Pitch::F, 3)],
        &[(Pitch::C, 2), (Pitch::G, 2), (Pitch::C, 3)],
        &[(Pitch::G, 2), (Pitch::D, 3), (Pitch::G, 3)],
    ];
    let bass_bar = |tones: &[(Pitch, i8); 3], shape: &[(usize, usize, u16, u8, bool)]| -> Pattern {
        let table: Vec<PlayedNote> = shape
            .iter()
            .map(|&(start, tone, length, velocity, accent)| {
                let (pitch, octave) = tones[tone];
                (start, pitch, octave, length, velocity, accent)
            })
            .collect();
        note_bar(&table)
    };
    let bass_offbeat: &[(usize, usize, u16, u8, bool)] = &[
        (2, 0, 2, 112, true),
        (6, 0, 2, 104, false),
        (10, 0, 2, 110, true),
        (14, 1, 2, 100, false),
    ];
    let bass_syncopated: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 2, 116, true),
        (3, 0, 1, 96, false),
        (4, 2, 1, 104, false),
        (6, 0, 2, 106, false),
        (8, 0, 2, 114, true),
        (11, 0, 1, 96, false),
        (12, 1, 2, 102, false),
        (14, 0, 2, 106, false),
        (15, 2, 1, 96, false),
    ];
    let bass_driving: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 2, 116, true),
        (2, 0, 1, 100, false),
        (4, 2, 1, 104, false),
        (6, 0, 2, 104, false),
        (8, 0, 2, 114, true),
        (10, 0, 1, 100, false),
        (12, 2, 1, 106, false),
        (14, 1, 2, 102, false),
    ];
    let bass_held: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 12, 108, true),
        (12, 0, 2, 100, false),
        (14, 0, 2, 104, false),
    ];
    let bass_shapes = [bass_offbeat, bass_syncopated, bass_driving, bass_held];
    let mut bass_patterns: Vec<Pattern> = Vec::new();
    for shape in bass_shapes {
        for tones in bass_tones {
            bass_patterns.push(bass_bar(tones, shape));
        }
    }

    // JUNIOR — ITALO STRINGS: low held triads (slots 0-3), open held voicings (4-7), two-entry swells (8-11) and
    // offbeat high string stabs (12-15) over the same progression.
    let string_low: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)],
        &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
    ];
    let string_open: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::F, 4), (Pitch::A, 4)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4), (Pitch::B, 4)],
    ];
    let string_high: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::C, 5), (Pitch::E, 5), (Pitch::G, 5)],
        &[(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for chord in string_low {
        string_patterns.push(held_chord(chord, 94));
    }
    for chord in string_open {
        string_patterns.push(held_chord(chord, 100));
    }
    for chord in string_low {
        string_patterns.push(stab_chords(chord, &[0, 8], 6, 98));
    }
    for chord in string_high {
        string_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 104));
    }

    // CEAZY — RAVE ORGAN: held triads (slots 0-3), syncopated stabs (4-7), bouncing one-cell stabs (8-11) and open
    // two-entry swells (12-15) over the same progression.
    let organ_low: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)],
        &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
    ];
    let organ_open: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4)],
        &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::F, 4)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5)],
        &[(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
    ];
    let mut organ_patterns: Vec<Pattern> = Vec::new();
    for chord in organ_low {
        organ_patterns.push(held_chord(chord, 100));
    }
    for chord in organ_low {
        organ_patterns.push(stab_chords(chord, &[0, 6, 8, 14], 2, 104));
    }
    for chord in organ_low {
        organ_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 1, 100));
    }
    for chord in organ_open {
        organ_patterns.push(stab_chords(chord, &[0, 8], 6, 104));
    }

    // CEAZY — ITALO LEAD: the main hook (slots 0-3), syncopated answers (4-7), anthemic held notes (8-11) and the high
    // octave answer (12-15) over the same progression.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::E, 5, 2, 112, true),
            (2, Pitch::D, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::D, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::E, 5, 2, 100, false),
            (8, Pitch::G, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::D, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 1, 100, false),
            (4, Pitch::G, 4, 2, 106, false),
            (6, Pitch::B, 4, 2, 100, false),
            (8, Pitch::D, 5, 2, 104, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::B, 4, 4, 102, false),
        ]),
        note_bar(&[
            (2, Pitch::E, 5, 1, 108, false),
            (3, Pitch::D, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::A, 4, 1, 100, false),
            (11, Pitch::C, 5, 1, 98, false),
            (14, Pitch::E, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::F, 5, 1, 108, false),
            (3, Pitch::E, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::A, 4, 1, 100, false),
            (11, Pitch::C, 5, 1, 98, false),
            (14, Pitch::F, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::G, 5, 1, 108, false),
            (3, Pitch::E, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::G, 4, 1, 100, false),
            (11, Pitch::E, 5, 1, 98, false),
            (14, Pitch::G, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::D, 5, 1, 108, false),
            (3, Pitch::B, 4, 1, 96, false),
            (6, Pitch::G, 4, 2, 106, false),
            (10, Pitch::D, 5, 1, 100, false),
            (11, Pitch::B, 4, 1, 98, false),
            (14, Pitch::D, 5, 2, 110, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 8, 110, true),
            (8, Pitch::C, 5, 4, 104, false),
            (12, Pitch::E, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 8, 110, true),
            (8, Pitch::A, 4, 4, 104, false),
            (12, Pitch::C, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 8, 110, true),
            (8, Pitch::C, 5, 4, 104, false),
            (12, Pitch::G, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 8, 110, true),
            (8, Pitch::B, 4, 4, 104, false),
            (12, Pitch::G, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::A, 5, 2, 112, true),
            (2, Pitch::G, 5, 1, 102, false),
            (4, Pitch::E, 5, 2, 108, false),
            (8, Pitch::C, 5, 2, 106, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::A, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 102, false),
            (4, Pitch::C, 5, 2, 108, false),
            (8, Pitch::A, 4, 2, 106, false),
            (10, Pitch::C, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 102, false),
            (4, Pitch::C, 5, 2, 108, false),
            (8, Pitch::E, 5, 2, 106, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::C, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 1, 102, false),
            (4, Pitch::G, 4, 2, 108, false),
            (8, Pitch::B, 4, 2, 106, false),
            (10, Pitch::D, 5, 2, 110, false),
            (12, Pitch::G, 5, 4, 104, false),
        ]),
    ];

    // The 128-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47, Breakdown / Piano
    // build 48-63, Build 2 64-71, Drop 2 72-87, Bridge 88-103, Final Drop 104-119 and Outro / Ending 120-127. Every lane
    // runs its full sixteen-pattern bank; the drums carry every bar and the finale resolves on A minor.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 128, "Italo Rave's form is 128 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend([(Some(8), 4), (Some(0), 4)]); // Intro
    drum_segments.extend(cycle(&[0, 1, 2, 4], 4)); // Groove 1
    drum_segments.extend([(Some(3), 2), (Some(10), 2), (Some(11), 2), (Some(6), 2)]); // Build 1
    drum_segments.extend(cycle(&[4, 3, 12, 2], 3)); // Drop 1
    drum_segments.extend([(Some(4), 1), (Some(3), 1), (Some(10), 1), (Some(11), 1)]); // Drop 1 fill ending
    drum_segments.extend([
        (Some(13), 4),
        (Some(5), 4),
        (Some(6), 2),
        (Some(11), 2),
        (Some(10), 2),
        (Some(7), 2),
    ]); // Breakdown / Piano build
    drum_segments.extend([(Some(6), 2), (Some(11), 2), (Some(10), 2), (Some(7), 2)]); // Build 2
    drum_segments.extend([
        (Some(12), 2),
        (Some(4), 2),
        (Some(9), 2),
        (Some(3), 2),
        (Some(12), 2),
        (Some(4), 2),
        (Some(2), 2),
        (Some(10), 1),
        (Some(7), 1),
    ]); // Drop 2 fill ending
    drum_segments.extend([(Some(14), 4), (Some(13), 4), (Some(5), 4), (Some(14), 4)]); // Bridge
    drum_segments.extend([
        (Some(12), 2),
        (Some(9), 2),
        (Some(4), 2),
        (Some(12), 2),
        (Some(3), 2),
        (Some(2), 2),
        (Some(4), 2),
        (Some(11), 1),
        (Some(7), 1),
    ]); // Final Drop fill ending
    drum_segments.extend([
        (Some(0), 2),
        (Some(3), 2),
        (Some(6), 2),
        (Some(7), 1),
        (Some(15), 1),
    ]); // Outro / Ending
    let drum_form = build_form(&drum_segments);

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    piano_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    piano_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    piano_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    piano_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 1
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Breakdown / Piano build
    piano_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 2
    piano_segments.extend(cycle(&[12, 13, 14, 15, 8, 9, 10, 11], 2)); // Drop 2
    piano_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Bridge
    piano_segments.extend(cycle(&[12, 13, 14, 15, 8, 9, 10, 11], 2)); // Final Drop
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(12), 1),
    ]); // Outro / Ending
    let piano_form = build_form(&piano_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro: the bass enters under the second half
    bass_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bass_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Drop 1
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Breakdown / Piano build
    bass_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 2
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Drop 2
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Bridge
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Final Drop
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(12), 1),
    ]); // Outro / Ending: resolve on A
    let bass_form = build_form(&bass_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    string_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    string_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Drop 1
    string_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    string_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 2
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Drop 2
    string_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Bridge
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Final Drop
    string_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(0), 1),
    ]); // Outro / Ending: resolve on A minor
    let string_form = build_form(&string_segments);

    let mut organ_segments: Vec<(Option<usize>, usize)> = Vec::new();
    organ_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    organ_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    organ_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    organ_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 1
    organ_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    organ_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 2
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 2
    organ_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Bridge
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Final Drop
    organ_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(0), 1),
    ]); // Outro / Ending: resolve on A minor
    let organ_form = build_form(&organ_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([
        (None, 4),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Intro: the lead teases the held hook at bar 4
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 1
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Drop 1
    lead_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Build 2
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Drop 2
    lead_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Bridge
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Final Drop
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(8), 1),
    ]); // Outro / Ending: resolve on A minor
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &piano_form);
    place_form(&mut arrangement, 3, &bass_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &organ_form);
    place_form(&mut arrangement, 6, &lead_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a light room; the piano runs chorus and an
    // eighth delay into both rack sends; the bass is compressed, driven and dry in the centre; strings and organ are
    // chorused into the rack reverb; the lead runs an eighth delay with reverb and delay sends.
    let mut drum_device = saved_device(1, DeviceKind::Drums, "RAVE DRUMS", bank_of(&drums), 0.78);
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.06, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 1 },
            &[(0, 0.50), (32, 0.54), (64, 0.48), (95, 0.50)],
        )],
    }];

    let mut piano_device = saved_device(
        2,
        DeviceKind::Corgy,
        "RAVE PIANO",
        bank_of(&piano_patterns),
        0.62,
    );
    piano_device.corgy.patch = Some("RAVE PIANO".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.45, 0.68],
            [false, false],
        ),
        0.55,
        [0.42, 0.28],
    );
    piano_device.mix.slots[1] = effect_slot(
        EffectKind::Delay,
        Routing::Send,
        [eighth, 0.35, 0.52],
        [false, false],
    );
    piano_device.mix.sends[1] = 0.42;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.66), (48, 0.52), (72, 0.76), (90, 0.58)],
        )],
    }];

    let mut bass_device = saved_device(
        3,
        DeviceKind::Texzy,
        "ITALO BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("PICK BASS".to_string());
    // PICK BASS is ALGO 2 (stored index 1); keep the saved override in step with the patch.
    bass_device.texzy.algo = 1;
    bass_device.knobs.cutoff = 0.64;
    bass_device.knobs.resonance = 0.10;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.50, 0.45],
            [true, false],
        ),
        0.85,
        [0.0, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.28, 0.70, 0.12],
        [false, false],
    );
    bass_device.mix.sends[1] = 0.25;
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.50), (24, 0.52), (64, 0.48), (95, 0.50)],
        )],
    }];

    let mut string_device = saved_device(
        4,
        DeviceKind::Junior,
        "ITALO STRINGS",
        bank_of(&string_patterns),
        0.48,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.64],
            [false, false],
        ),
        0.62,
        [0.55, 0.0],
    );
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.66), (48, 0.52), (72, 0.74), (90, 0.56)],
        )],
    }];

    let mut organ_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "RAVE ORGAN",
        bank_of(&organ_patterns),
        0.50,
    );
    organ_device.ceazy.patch = Some("RAVE ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.26, 0.38, 0.68],
            [false, false],
        ),
        0.50,
        [0.38, 0.0],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.64), (48, 0.52), (72, 0.74), (90, 0.56)],
        )],
    }];

    let mut lead_device = saved_device(
        6,
        DeviceKind::Ceazy,
        "ITALO LEAD",
        bank_of(&lead_patterns),
        0.48,
    );
    lead_device.ceazy.patch = Some("SAW LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.38, 0.56],
            [false, false],
        ),
        0.46,
        [0.36, 0.18],
    );
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 6 },
            &[(0, 0.50), (24, 0.54), (64, 0.46), (95, 0.50)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song. The
    // master stays a gentle trim inside 0.80..=0.95 while the builds still lift it and the bass cutoff; the drums
    // carry no Volume lane and instead breathe through compressor character and reverb/delay send washes, and the
    // racks, pianos, strings, organ and lead move through rack reverb/delay and their own effect knobs and sends.
    // CORGY, JUNIOR and CEAZY do not read the shared tone, so their lanes name Pan, Send, GlobalSend and EffectKnob.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(4), 0.86),
                (t(8), 0.88),
                (t(16), 0.90),
                (t(24), 0.80),
                (t(28), 0.86),
                (t(31), 0.91),
                (t(32), 0.94),
                (t(40), 0.95),
                (t(44), 0.94),
                (t(47), 0.92),
                (t(48), 0.84),
                (t(52), 0.82),
                (t(56), 0.86),
                (t(60), 0.90),
                (t(64), 0.82),
                (t(68), 0.88),
                (t(71), 0.92),
                (t(72), 0.95),
                (t(80), 0.95),
                (t(84), 0.94),
                (t(87), 0.92),
                (t(88), 0.88),
                (t(96), 0.86),
                (t(100), 0.88),
                (t(104), 0.94),
                (t(112), 0.95),
                (t(116), 0.94),
                (t(119), 0.92),
                (t(120), 0.88),
                (t(124), 0.84),
                (t(127), 0.82),
                (t(128), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.44),
                (t(4), 0.50),
                (t(8), 0.54),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(28), 0.62),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.68),
                (t(47), 0.76),
                (t(48), 0.58),
                (t(52), 0.56),
                (t(56), 0.62),
                (t(60), 0.68),
                (t(64), 0.64),
                (t(68), 0.70),
                (t(72), 0.74),
                (t(80), 0.74),
                (t(86), 0.72),
                (t(87), 0.78),
                (t(88), 0.62),
                (t(96), 0.58),
                (t(100), 0.64),
                (t(104), 0.72),
                (t(112), 0.76),
                (t(118), 0.72),
                (t(119), 0.80),
                (t(120), 0.64),
                (t(124), 0.54),
                (t(128), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.46),
                (t(32), 0.40),
                (t(47), 0.26),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.40),
                (t(72), 0.36),
                (t(87), 0.24),
                (t(88), 0.42),
                (t(96), 0.46),
                (t(104), 0.40),
                (t(119), 0.24),
                (t(120), 0.42),
                (t(124), 0.48),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.08),
                (t(16), 0.14),
                (t(32), 0.18),
                (t(48), 0.22),
                (t(64), 0.18),
                (t(72), 0.20),
                (t(88), 0.24),
                (t(104), 0.20),
                (t(119), 0.28),
                (t(120), 0.20),
                (t(128), 0.08),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.26),
                (t(8), 0.32),
                (t(16), 0.36),
                (t(24), 0.32),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.58),
                (t(48), 0.40),
                (t(56), 0.40),
                (t(60), 0.50),
                (t(64), 0.42),
                (t(68), 0.54),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.62),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.48),
                (t(104), 0.58),
                (t(112), 0.64),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(124), 0.34),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(32), 0.60),
                (t(48), 0.50),
                (t(64), 0.52),
                (t(72), 0.62),
                (t(88), 0.50),
                (t(96), 0.48),
                (t(104), 0.64),
                (t(120), 0.52),
                (t(128), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.54),
                (t(16), 0.56),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(32), 0.60),
                (t(40), 0.60),
                (t(48), 0.52),
                (t(56), 0.50),
                (t(60), 0.56),
                (t(64), 0.52),
                (t(68), 0.58),
                (t(72), 0.62),
                (t(80), 0.62),
                (t(88), 0.54),
                (t(96), 0.50),
                (t(100), 0.56),
                (t(104), 0.60),
                (t(112), 0.62),
                (t(120), 0.52),
                (t(124), 0.48),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.42),
                (t(28), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(47), 0.64),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.52),
                (t(64), 0.46),
                (t(68), 0.56),
                (t(72), 0.60),
                (t(80), 0.60),
                (t(87), 0.66),
                (t(88), 0.50),
                (t(96), 0.46),
                (t(100), 0.54),
                (t(104), 0.60),
                (t(112), 0.62),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(124), 0.44),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.46),
                (t(32), 0.50),
                (t(40), 0.52),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.40),
                (t(60), 0.46),
                (t(64), 0.40),
                (t(68), 0.50),
                (t(72), 0.54),
                (t(80), 0.54),
                (t(87), 0.60),
                (t(88), 0.44),
                (t(96), 0.40),
                (t(100), 0.48),
                (t(104), 0.54),
                (t(112), 0.56),
                (t(119), 0.62),
                (t(120), 0.44),
                (t(124), 0.38),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(4), 0.12),
                (t(8), 0.14),
                (t(16), 0.18),
                (t(24), 0.16),
                (t(28), 0.22),
                (t(31), 0.32),
                (t(32), 0.28),
                (t(40), 0.30),
                (t(44), 0.34),
                (t(46), 0.42),
                (t(47), 0.56),
                (t(48), 0.34),
                (t(52), 0.40),
                (t(56), 0.44),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.44),
                (t(68), 0.48),
                (t(71), 0.60),
                (t(72), 0.36),
                (t(80), 0.34),
                (t(84), 0.38),
                (t(86), 0.46),
                (t(87), 0.60),
                (t(88), 0.40),
                (t(96), 0.36),
                (t(100), 0.42),
                (t(104), 0.34),
                (t(112), 0.38),
                (t(116), 0.42),
                (t(118), 0.50),
                (t(119), 0.64),
                (t(120), 0.46),
                (t(124), 0.36),
                (t(126), 0.42),
                (t(127), 0.56),
                (t(128), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.08),
                (t(16), 0.12),
                (t(24), 0.10),
                (t(28), 0.18),
                (t(31), 0.26),
                (t(32), 0.20),
                (t(40), 0.22),
                (t(46), 0.34),
                (t(47), 0.46),
                (t(48), 0.22),
                (t(56), 0.28),
                (t(60), 0.34),
                (t(63), 0.40),
                (t(64), 0.28),
                (t(68), 0.34),
                (t(71), 0.42),
                (t(72), 0.26),
                (t(80), 0.24),
                (t(86), 0.36),
                (t(87), 0.48),
                (t(88), 0.26),
                (t(96), 0.22),
                (t(104), 0.26),
                (t(112), 0.30),
                (t(118), 0.40),
                (t(119), 0.50),
                (t(120), 0.30),
                (t(124), 0.22),
                (t(127), 0.42),
                (t(128), 0.16),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.26),
                (t(4), 0.36),
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.40),
                (t(28), 0.50),
                (t(32), 0.58),
                (t(40), 0.62),
                (t(47), 0.60),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(60), 0.54),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.64),
                (t(80), 0.66),
                (t(87), 0.62),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.62),
                (t(112), 0.68),
                (t(119), 0.64),
                (t(120), 0.50),
                (t(124), 0.44),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.18),
                (t(4), 0.28),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(60), 0.48),
                (t(64), 0.42),
                (t(68), 0.52),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.56),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.46),
                (t(104), 0.56),
                (t(112), 0.62),
                (t(119), 0.58),
                (t(120), 0.44),
                (t(124), 0.36),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.36),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.50),
                (t(32), 0.60),
                (t(40), 0.64),
                (t(46), 0.64),
                (t(47), 0.74),
                (t(48), 0.50),
                (t(56), 0.48),
                (t(60), 0.58),
                (t(64), 0.52),
                (t(68), 0.62),
                (t(72), 0.68),
                (t(80), 0.68),
                (t(86), 0.66),
                (t(87), 0.76),
                (t(88), 0.54),
                (t(96), 0.48),
                (t(100), 0.58),
                (t(104), 0.66),
                (t(112), 0.72),
                (t(118), 0.68),
                (t(119), 0.78),
                (t(120), 0.56),
                (t(124), 0.44),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.16),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.34),
                (t(32), 0.42),
                (t(40), 0.46),
                (t(47), 0.58),
                (t(48), 0.34),
                (t(56), 0.32),
                (t(60), 0.42),
                (t(64), 0.36),
                (t(68), 0.46),
                (t(72), 0.50),
                (t(80), 0.50),
                (t(87), 0.62),
                (t(88), 0.38),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.50),
                (t(112), 0.56),
                (t(119), 0.68),
                (t(120), 0.40),
                (t(124), 0.30),
                (t(128), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.28),
                (t(4), 0.44),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.50),
                (t(28), 0.68),
                (t(31), 0.78),
                (t(32), 0.84),
                (t(40), 0.86),
                (t(47), 0.84),
                (t(48), 0.46),
                (t(52), 0.42),
                (t(56), 0.48),
                (t(60), 0.62),
                (t(64), 0.54),
                (t(68), 0.70),
                (t(71), 0.80),
                (t(72), 0.86),
                (t(80), 0.88),
                (t(87), 0.86),
                (t(88), 0.64),
                (t(96), 0.50),
                (t(100), 0.64),
                (t(104), 0.84),
                (t(112), 0.90),
                (t(119), 0.86),
                (t(120), 0.66),
                (t(124), 0.52),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.16),
                (t(28), 0.28),
                (t(31), 0.34),
                (t(32), 0.38),
                (t(40), 0.42),
                (t(48), 0.18),
                (t(56), 0.20),
                (t(60), 0.30),
                (t(64), 0.20),
                (t(68), 0.32),
                (t(71), 0.38),
                (t(72), 0.42),
                (t(80), 0.46),
                (t(88), 0.26),
                (t(96), 0.20),
                (t(100), 0.30),
                (t(104), 0.42),
                (t(112), 0.48),
                (t(119), 0.44),
                (t(120), 0.28),
                (t(124), 0.20),
                (t(128), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.26),
                (t(16), 0.30),
                (t(24), 0.26),
                (t(28), 0.34),
                (t(32), 0.38),
                (t(40), 0.40),
                (t(47), 0.38),
                (t(48), 0.24),
                (t(56), 0.26),
                (t(60), 0.34),
                (t(64), 0.28),
                (t(68), 0.36),
                (t(72), 0.40),
                (t(80), 0.42),
                (t(87), 0.40),
                (t(88), 0.28),
                (t(96), 0.24),
                (t(100), 0.32),
                (t(104), 0.40),
                (t(112), 0.44),
                (t(119), 0.42),
                (t(120), 0.30),
                (t(124), 0.24),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.56),
                (t(28), 0.66),
                (t(32), 0.72),
                (t(40), 0.76),
                (t(47), 0.74),
                (t(48), 0.54),
                (t(56), 0.56),
                (t(60), 0.66),
                (t(64), 0.58),
                (t(68), 0.68),
                (t(72), 0.74),
                (t(80), 0.78),
                (t(87), 0.76),
                (t(88), 0.58),
                (t(96), 0.52),
                (t(100), 0.64),
                (t(104), 0.74),
                (t(112), 0.80),
                (t(119), 0.78),
                (t(120), 0.60),
                (t(124), 0.52),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(4), 0.32),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.46),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(47), 0.56),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(60), 0.54),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.62),
                (t(80), 0.64),
                (t(87), 0.60),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.62),
                (t(112), 0.66),
                (t(119), 0.62),
                (t(120), 0.50),
                (t(124), 0.42),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.26),
                (t(32), 0.34),
                (t(48), 0.28),
                (t(64), 0.30),
                (t(72), 0.38),
                (t(88), 0.30),
                (t(104), 0.40),
                (t(120), 0.32),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.26),
                (t(4), 0.32),
                (t(8), 0.40),
                (t(16), 0.44),
                (t(24), 0.38),
                (t(28), 0.52),
                (t(32), 0.60),
                (t(40), 0.64),
                (t(46), 0.64),
                (t(47), 0.74),
                (t(48), 0.50),
                (t(56), 0.50),
                (t(60), 0.58),
                (t(64), 0.54),
                (t(68), 0.62),
                (t(72), 0.68),
                (t(80), 0.68),
                (t(86), 0.66),
                (t(87), 0.76),
                (t(88), 0.56),
                (t(96), 0.50),
                (t(100), 0.58),
                (t(104), 0.66),
                (t(112), 0.72),
                (t(118), 0.68),
                (t(119), 0.78),
                (t(120), 0.58),
                (t(124), 0.46),
                (t(128), 0.28),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(4), 0.30),
                (t(8), 0.36),
                (t(16), 0.40),
                (t(24), 0.34),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.42),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.46),
                (t(68), 0.54),
                (t(72), 0.60),
                (t(80), 0.62),
                (t(87), 0.58),
                (t(88), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.60),
                (t(112), 0.64),
                (t(119), 0.60),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(8), 0.26),
                (t(24), 0.24),
                (t(32), 0.32),
                (t(48), 0.26),
                (t(64), 0.28),
                (t(72), 0.34),
                (t(88), 0.28),
                (t(104), 0.36),
                (t(120), 0.28),
                (t(128), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.22),
                (t(4), 0.28),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.32),
                (t(28), 0.46),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(46), 0.58),
                (t(47), 0.70),
                (t(48), 0.44),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.62),
                (t(80), 0.62),
                (t(86), 0.60),
                (t(87), 0.72),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.60),
                (t(112), 0.66),
                (t(118), 0.62),
                (t(119), 0.74),
                (t(120), 0.52),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.18),
                (t(4), 0.26),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.32),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.40),
                (t(56), 0.40),
                (t(60), 0.48),
                (t(64), 0.42),
                (t(68), 0.52),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.56),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.46),
                (t(104), 0.56),
                (t(112), 0.64),
                (t(119), 0.60),
                (t(120), 0.44),
                (t(124), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.18),
                (t(4), 0.24),
                (t(8), 0.30),
                (t(16), 0.36),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(46), 0.54),
                (t(47), 0.66),
                (t(48), 0.42),
                (t(56), 0.42),
                (t(60), 0.50),
                (t(64), 0.46),
                (t(68), 0.54),
                (t(72), 0.60),
                (t(80), 0.60),
                (t(86), 0.58),
                (t(87), 0.68),
                (t(88), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.58),
                (t(112), 0.64),
                (t(118), 0.60),
                (t(119), 0.72),
                (t(120), 0.50),
                (t(124), 0.38),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.18),
                (t(28), 0.26),
                (t(32), 0.34),
                (t(40), 0.38),
                (t(47), 0.48),
                (t(48), 0.28),
                (t(56), 0.28),
                (t(60), 0.36),
                (t(64), 0.32),
                (t(68), 0.40),
                (t(72), 0.44),
                (t(80), 0.46),
                (t(87), 0.54),
                (t(88), 0.34),
                (t(96), 0.28),
                (t(100), 0.36),
                (t(104), 0.44),
                (t(112), 0.50),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(124), 0.24),
                (t(128), 0.14),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.28),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(32), 0.44),
                (t(40), 0.48),
                (t(47), 0.46),
                (t(48), 0.34),
                (t(56), 0.34),
                (t(60), 0.42),
                (t(64), 0.36),
                (t(68), 0.46),
                (t(72), 0.52),
                (t(80), 0.54),
                (t(87), 0.50),
                (t(88), 0.40),
                (t(96), 0.34),
                (t(100), 0.42),
                (t(104), 0.52),
                (t(112), 0.58),
                (t(119), 0.54),
                (t(120), 0.40),
                (t(124), 0.32),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(32), 0.64),
                (t(40), 0.68),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.50),
                (t(60), 0.58),
                (t(64), 0.52),
                (t(68), 0.60),
                (t(72), 0.66),
                (t(80), 0.70),
                (t(87), 0.68),
                (t(88), 0.54),
                (t(96), 0.48),
                (t(100), 0.58),
                (t(104), 0.68),
                (t(112), 0.74),
                (t(119), 0.70),
                (t(120), 0.54),
                (t(124), 0.46),
                (t(128), 0.42),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.36, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.52,
        eq_mid: 0.50,
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            piano_device,
            bass_device,
            string_device,
            organ_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Italo Rave",
        state,
        drums: drums_sidecar,
    }
}

/// Canon in D: a public-domain classical showcase — Johann Pachelbel's *Canon in D* (1680) as an original
/// orchestration for a CORGY piano, JUNIOR violins, CORGY strings, TEXZY horns and a SAMPLER cello.
///
/// The 64-bar form at 72 BPM (about 3:33) follows Pachelbel's eight-bar D-major progression
/// D | A | Bm | F#m | G | D | G | A over descending violin melody and counterpoint, ground bass, building layers and
/// a final authentic cadence resolving on D. Every pattern is original material written here; no recording, MIDI
/// file or other external asset is used.
fn canon_in_d() -> Demo {
    const BPM: f32 = 72.0;

    // The drum machine's side of the demo: eight one-bar chamber figures (soft toms, rim, shaker and clave) for a
    // player who loads the demo's bank onto a drum machine. The rack itself has no drum machine.
    let chamber_pulse = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0]),
            (Drum::Shaker, &[4, 12], &[4]),
        ],
    );
    let chamber_walk = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Rim, &[12], &[12]),
        ],
    );
    let chamber_answer = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0]),
            (Drum::MidTom, &[6, 14], &[14]),
            (Drum::Shaker, &[2, 6, 10, 14], &[10]),
        ],
    );
    let chamber_march = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12], &[0, 8]),
            (Drum::MidTom, &[10], &[]),
            (Drum::HighTom, &[15], &[15]),
            (Drum::Clave, &[0, 8], &[0]),
        ],
    );
    let chamber_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0]),
            (Drum::MidTom, &[14, 15], &[15]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13], &[7]),
            (Drum::Rim, &[4, 12], &[12]),
        ],
    );
    let chamber_light = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0], &[0]),
            (Drum::Shaker, &[2, 6, 10, 14], &[2, 10]),
            (Drum::ClosedHat, &[4, 12], &[]),
        ],
    );
    let chamber_full = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12], &[0, 8]),
            (Drum::MidTom, &[6, 14], &[6, 14]),
            (Drum::Shaker, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Clave, &[4, 12], &[12]),
        ],
    );
    let chamber_cadence = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::MidTom, &[6], &[]),
            (Drum::HighTom, &[14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::Shaker, &[2, 6, 10], &[2, 10]),
        ],
    );
    let drums_sidecar = [
        chamber_pulse,
        chamber_walk,
        chamber_answer,
        chamber_march,
        chamber_roll,
        chamber_light,
        chamber_full,
        chamber_cadence,
    ];

    // CORGY — SOLO PIANO: eighth-note broken-chord accompaniment (slots 0-7) and flowing sixteenth arpeggios
    // (slots 8-15), one voicing for each of the eight bars of the progression. The repeated D and G bars carry
    // different voicings so every one of the sixteen patterns is distinct.
    let piano_voicings: [[(Pitch, i8); 4]; 8] = [
        [
            (Pitch::D, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        [
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::E, 4),
            (Pitch::A, 4),
        ],
        [
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
            (Pitch::B, 4),
        ],
        [
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::FSharp, 4),
        ],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
        ],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4), (Pitch::B, 4)],
        [
            (Pitch::A, 3),
            (Pitch::E, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
        ],
    ];
    let mut piano_patterns: Vec<Pattern> = Vec::new();
    for voicing in piano_voicings {
        piano_patterns.push(broken_chord(&voicing, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 104));
    }
    for voicing in piano_voicings {
        piano_patterns.push(arp_bar(&voicing, 112));
    }

    // JUNIOR — VIOLINS: the descending violin melody (slots 0-7) and its imitative counterpoint (slots 8-15), where
    // a higher third-above violin line answers a lower quarter-note countermelody. Both lines follow D | A | Bm |
    // F#m | G | D | G | A.
    let violin_melody: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::FSharp, 5, 8, 104, true),
            (8, Pitch::E, 5, 4, 92, false),
            (12, Pitch::D, 5, 4, 94, false),
        ],
        &[
            (0, Pitch::E, 5, 8, 102, true),
            (8, Pitch::D, 5, 4, 92, false),
            (12, Pitch::CSharp, 5, 4, 94, false),
        ],
        &[
            (0, Pitch::D, 5, 8, 104, true),
            (8, Pitch::CSharp, 5, 4, 92, false),
            (12, Pitch::B, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 102, true),
            (8, Pitch::B, 4, 4, 92, false),
            (12, Pitch::A, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::B, 4, 8, 102, true),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::G, 4, 4, 92, false),
        ],
        &[
            (0, Pitch::A, 4, 8, 100, true),
            (8, Pitch::G, 4, 4, 90, false),
            (12, Pitch::FSharp, 4, 4, 92, false),
        ],
        &[
            (0, Pitch::G, 4, 8, 98, true),
            (8, Pitch::A, 4, 4, 94, false),
            (12, Pitch::B, 4, 4, 98, false),
        ],
        &[
            (0, Pitch::A, 4, 8, 100, true),
            (8, Pitch::B, 4, 4, 94, false),
            (12, Pitch::CSharp, 5, 4, 102, false),
        ],
    ];
    let violin_upper: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::A, 5, 8, 104, true),
            (8, Pitch::G, 5, 4, 94, false),
            (12, Pitch::FSharp, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::G, 5, 8, 102, true),
            (8, Pitch::FSharp, 5, 4, 94, false),
            (12, Pitch::E, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::FSharp, 5, 8, 104, true),
            (8, Pitch::E, 5, 4, 94, false),
            (12, Pitch::D, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::E, 5, 8, 102, true),
            (8, Pitch::D, 5, 4, 94, false),
            (12, Pitch::CSharp, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::D, 5, 8, 102, true),
            (8, Pitch::CSharp, 5, 4, 92, false),
            (12, Pitch::B, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 100, true),
            (8, Pitch::B, 4, 4, 92, false),
            (12, Pitch::A, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::B, 4, 8, 98, true),
            (8, Pitch::CSharp, 5, 4, 94, false),
            (12, Pitch::D, 5, 4, 98, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 100, true),
            (8, Pitch::D, 5, 4, 94, false),
            (12, Pitch::E, 5, 4, 102, false),
        ],
    ];
    let violin_lower: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::D, 4, 4, 88, false),
            (4, Pitch::FSharp, 4, 4, 86, false),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::FSharp, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::E, 4, 4, 88, false),
            (4, Pitch::CSharp, 4, 4, 86, false),
            (8, Pitch::A, 3, 4, 84, false),
            (12, Pitch::CSharp, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::B, 3, 4, 88, false),
            (4, Pitch::D, 4, 4, 86, false),
            (8, Pitch::FSharp, 4, 4, 90, false),
            (12, Pitch::D, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::FSharp, 3, 4, 86, false),
            (4, Pitch::A, 3, 4, 84, false),
            (8, Pitch::CSharp, 4, 4, 88, false),
            (12, Pitch::A, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::G, 4, 4, 88, false),
            (4, Pitch::B, 3, 4, 84, false),
            (8, Pitch::D, 4, 4, 88, false),
            (12, Pitch::B, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::FSharp, 4, 4, 88, false),
            (4, Pitch::A, 4, 4, 90, false),
            (8, Pitch::D, 4, 4, 86, false),
            (12, Pitch::A, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::B, 3, 4, 86, false),
            (4, Pitch::D, 4, 4, 86, false),
            (8, Pitch::G, 4, 4, 88, false),
            (12, Pitch::D, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::CSharp, 4, 4, 86, false),
            (4, Pitch::E, 4, 4, 88, false),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::E, 4, 4, 88, false),
        ],
    ];
    let mut violin_patterns: Vec<Pattern> = Vec::new();
    for melody in violin_melody {
        violin_patterns.push(note_bar(melody));
    }
    for (upper, lower) in violin_upper.iter().zip(violin_lower.iter()) {
        let mut pattern = note_bar(upper);
        for &(start, pitch, octave, length, velocity, accent) in *lower {
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    accent,
                    start as u8,
                    length,
                ))
                .expect("a Canon counterpoint bar fits its notes");
        }
        violin_patterns.push(pattern);
    }

    // CORGY — STRINGS: held low triads (slots 0-7) and open high string two-entry swells (slots 8-15).
    let string_low: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)],
        [(Pitch::E, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::B, 3)],
        [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)],
    ];
    let string_high: [[(Pitch, i8); 4]; 8] = [
        [
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
            (Pitch::D, 5),
        ],
        [
            (Pitch::E, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::E, 5),
        ],
        [
            (Pitch::FSharp, 4),
            (Pitch::B, 4),
            (Pitch::D, 5),
            (Pitch::FSharp, 5),
        ],
        [
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::FSharp, 5),
        ],
        [(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [
            (Pitch::D, 4),
            (Pitch::A, 4),
            (Pitch::D, 5),
            (Pitch::FSharp, 5),
        ],
        [(Pitch::B, 3), (Pitch::G, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::E, 5),
            (Pitch::A, 5),
        ],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for chord in string_low {
        string_patterns.push(held_chord(&chord, 108));
    }
    for chord in string_high {
        string_patterns.push(stab_chords(&chord, &[0, 8], 8, 112));
    }

    // TEXZY — HORNS: warm two-entry horn chords (slots 0-7) and quarter-note climax fanfares (slots 8-15).
    let horn_low: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)],
        [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)],
        [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)],
        [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4)],
    ];
    let horn_high: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 4), (Pitch::FSharp, 4), (Pitch::A, 4)],
        [(Pitch::E, 4), (Pitch::A, 4), (Pitch::CSharp, 5)],
        [(Pitch::FSharp, 4), (Pitch::B, 4), (Pitch::D, 5)],
        [(Pitch::FSharp, 4), (Pitch::A, 4), (Pitch::CSharp, 5)],
        [(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
        [(Pitch::D, 4), (Pitch::A, 4), (Pitch::D, 5)],
        [(Pitch::B, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [(Pitch::A, 4), (Pitch::CSharp, 5), (Pitch::E, 5)],
    ];
    let mut horn_patterns: Vec<Pattern> = Vec::new();
    for chord in horn_low {
        horn_patterns.push(stab_chords(&chord, &[0, 8], 8, 106));
    }
    for chord in horn_high {
        horn_patterns.push(stab_chords(&chord, &[0, 4, 8, 12], 3, 116));
    }

    // SAMPLER — CELLO: the ground bass (slots 0-7: D-A-B-F#-G-D-G-A, with quarter-note variants on the repeated D
    // and G bars) and a flowing eighth-note basso continuo figure (slots 8-15). The sampler is monophonic, so each
    // bar is a step table with note lengths.
    let cello_bar = |table: &[MonoStep]| -> Pattern {
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        for &(start, pitch, octave, length, velocity, accent) in table {
            let mut step = Step::note(pitch, octave);
            step.length = length;
            step.velocity = velocity;
            step.accent = accent;
            steps[start] = step;
        }
        Pattern::from_steps_in(Grid::Sixteenth, steps)
    };
    let cello_ground: [&[MonoStep]; 8] = [
        &[
            (0, Pitch::D, 2, 8, 112, true),
            (8, Pitch::A, 2, 8, 102, false),
        ],
        &[
            (0, Pitch::A, 2, 8, 112, true),
            (8, Pitch::E, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::B, 2, 8, 112, true),
            (8, Pitch::FSharp, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::FSharp, 2, 8, 110, true),
            (8, Pitch::CSharp, 3, 8, 100, false),
        ],
        &[
            (0, Pitch::G, 2, 8, 112, true),
            (8, Pitch::D, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::D, 2, 4, 110, true),
            (4, Pitch::A, 2, 4, 96, false),
            (8, Pitch::D, 3, 4, 104, false),
            (12, Pitch::A, 2, 4, 98, false),
        ],
        &[
            (0, Pitch::G, 2, 4, 110, true),
            (4, Pitch::B, 2, 4, 96, false),
            (8, Pitch::D, 3, 4, 104, false),
            (12, Pitch::B, 2, 4, 98, false),
        ],
        &[
            (0, Pitch::A, 2, 4, 110, true),
            (4, Pitch::CSharp, 3, 4, 96, false),
            (8, Pitch::E, 3, 4, 104, false),
            (12, Pitch::A, 2, 4, 98, false),
        ],
    ];
    let cello_moving: [&[MonoStep]; 8] = [
        &[
            (0, Pitch::D, 2, 2, 108, true),
            (2, Pitch::A, 2, 2, 92, false),
            (4, Pitch::D, 3, 2, 100, false),
            (6, Pitch::A, 2, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::D, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::A, 2, 2, 108, true),
            (2, Pitch::CSharp, 3, 2, 92, false),
            (4, Pitch::E, 3, 2, 100, false),
            (6, Pitch::A, 3, 2, 90, false),
            (8, Pitch::E, 3, 2, 104, false),
            (10, Pitch::CSharp, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::E, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::B, 2, 2, 108, true),
            (2, Pitch::D, 3, 2, 92, false),
            (4, Pitch::FSharp, 3, 2, 100, false),
            (6, Pitch::B, 3, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::B, 2, 2, 96, false),
            (14, Pitch::D, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::FSharp, 2, 2, 108, true),
            (2, Pitch::A, 2, 2, 92, false),
            (4, Pitch::CSharp, 3, 2, 100, false),
            (6, Pitch::FSharp, 3, 2, 90, false),
            (8, Pitch::A, 3, 2, 104, false),
            (10, Pitch::FSharp, 3, 2, 94, false),
            (12, Pitch::CSharp, 3, 2, 96, false),
            (14, Pitch::A, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::G, 2, 2, 108, true),
            (2, Pitch::D, 3, 2, 92, false),
            (4, Pitch::G, 3, 2, 100, false),
            (6, Pitch::D, 3, 2, 90, false),
            (8, Pitch::B, 3, 2, 104, false),
            (10, Pitch::G, 3, 2, 94, false),
            (12, Pitch::D, 3, 2, 96, false),
            (14, Pitch::B, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::D, 2, 2, 108, true),
            (2, Pitch::FSharp, 2, 2, 92, false),
            (4, Pitch::A, 2, 2, 100, false),
            (6, Pitch::D, 3, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::G, 2, 2, 108, true),
            (2, Pitch::B, 2, 2, 92, false),
            (4, Pitch::D, 3, 2, 100, false),
            (6, Pitch::G, 3, 2, 90, false),
            (8, Pitch::B, 3, 2, 104, false),
            (10, Pitch::G, 3, 2, 94, false),
            (12, Pitch::D, 3, 2, 96, false),
            (14, Pitch::G, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::A, 2, 2, 108, true),
            (2, Pitch::CSharp, 3, 2, 92, false),
            (4, Pitch::E, 3, 2, 100, false),
            (6, Pitch::A, 3, 2, 90, false),
            (8, Pitch::E, 3, 2, 104, false),
            (10, Pitch::CSharp, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::CSharp, 3, 2, 92, false),
        ],
    ];
    let mut cello_patterns: Vec<Pattern> = Vec::new();
    for table in cello_ground {
        cello_patterns.push(cello_bar(table));
    }
    for table in cello_moving {
        cello_patterns.push(cello_bar(table));
    }

    // The 64-bar form, section by section: Intro 0-7, Statement 8-23, Counterpoint 24-39, Climax 40-55 and
    // Cadence / Ending 56-63. Each eight-bar cycle is the D | A | Bm | F#m | G | D | G | A progression; the ending
    // replaces the last G with the dominant A at bar 62 and resolves on the final D chord in bar 63.
    let shape_a = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_b = [8, 9, 10, 11, 12, 13, 14, 15];
    let ending = [0, 1, 2, 3, 4, 5, 7, 0];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 64, "Canon in D's form is 64 bars");
        built
    };

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend(run(&shape_a)); // Intro
    piano_segments.extend(run(&shape_a)); // Statement 1
    piano_segments.extend(run(&shape_b)); // Statement 2
    piano_segments.extend(run(&shape_a)); // Counterpoint 1
    piano_segments.extend(run(&shape_b)); // Counterpoint 2
    piano_segments.extend(run(&shape_b)); // Climax 1
    piano_segments.extend(run(&shape_b)); // Climax 2
    piano_segments.extend(run(&ending)); // Cadence / Ending
    let piano_form = build_form(&piano_segments);

    let mut violin_segments: Vec<(Option<usize>, usize)> = Vec::new();
    violin_segments.push((None, 8)); // Intro: the violins wait for the statement
    violin_segments.extend(run(&shape_a)); // Statement 1
    violin_segments.extend(run(&shape_a)); // Statement 2
    violin_segments.extend(run(&shape_b)); // Counterpoint 1
    violin_segments.extend(run(&shape_b)); // Counterpoint 2
    violin_segments.extend(run(&shape_b)); // Climax 1
    violin_segments.extend(run(&shape_b)); // Climax 2
    violin_segments.extend(run(&ending)); // Cadence / Ending
    let violin_form = build_form(&violin_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(run(&shape_a)); // Intro
    string_segments.extend(run(&shape_a)); // Statement 1
    string_segments.extend(run(&shape_b)); // Statement 2
    string_segments.extend(run(&shape_a)); // Counterpoint 1
    string_segments.extend(run(&shape_b)); // Counterpoint 2
    string_segments.extend(run(&shape_b)); // Climax 1
    string_segments.extend(run(&shape_b)); // Climax 2
    string_segments.extend(run(&ending)); // Cadence / Ending
    let string_form = build_form(&string_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.push((None, 8)); // Intro: the horns wait for the statement
    horn_segments.extend(run(&shape_a)); // Statement 1
    horn_segments.extend(run(&shape_a)); // Statement 2
    horn_segments.extend(run(&shape_b)); // Counterpoint 1
    horn_segments.extend(run(&shape_b)); // Counterpoint 2
    horn_segments.extend(run(&shape_b)); // Climax 1
    horn_segments.extend(run(&shape_b)); // Climax 2
    horn_segments.extend(run(&ending)); // Cadence / Ending
    let horn_form = build_form(&horn_segments);

    let mut cello_segments: Vec<(Option<usize>, usize)> = Vec::new();
    cello_segments.extend(run(&shape_a)); // Intro
    cello_segments.extend(run(&shape_a)); // Statement 1
    cello_segments.extend(run(&shape_a)); // Statement 2
    cello_segments.extend(run(&shape_b)); // Counterpoint 1
    cello_segments.extend(run(&shape_b)); // Counterpoint 2
    cello_segments.extend(run(&shape_b)); // Climax 1
    cello_segments.extend(run(&shape_b)); // Climax 2
    cello_segments.extend(run(&ending)); // Cadence / Ending
    let cello_form = build_form(&cello_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &piano_form);
    place_form(&mut arrangement, 2, &violin_form);
    place_form(&mut arrangement, 3, &string_form);
    place_form(&mut arrangement, 4, &horn_form);
    place_form(&mut arrangement, 5, &cello_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The piano runs chorus and feeds the rack reverb and a touch of delay; the
    // violins and strings run chorus into the rack reverb; the horns ring through an eighth delay with reverb and delay
    // sends; the cello is compressed with a light reverb. Rack reverb, delay and a warm EQ sit under a master below unity.
    let mut piano_device = saved_device(
        1,
        DeviceKind::Corgy,
        "SOLO PIANO",
        bank_of(&piano_patterns),
        0.56,
    );
    piano_device.corgy.patch = Some("SOLO PIANO".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.42, 0.68],
            [false, false],
        ),
        0.85,
        [0.42, 0.20],
    );
    piano_device.mix.pan = -0.08;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (24, 0.56), (48, 0.64), (72, 0.48), (95, 0.38)],
        )],
    }];

    let mut violin_device = saved_device(
        2,
        DeviceKind::Junior,
        "VIOLINS",
        bank_of(&violin_patterns),
        0.52,
    );
    violin_device.junior.patch = Some("SILK STRINGS".to_string());
    violin_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.64],
            [false, false],
        ),
        0.72,
        [0.46, 0.0],
    );
    violin_device.mix.pan = 0.12;
    violin_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.50), (32, 0.70), (64, 0.56), (95, 0.64)],
        )],
    }];

    let mut string_device = saved_device(
        3,
        DeviceKind::Corgy,
        "STRINGS",
        bank_of(&string_patterns),
        0.42,
    );
    string_device.corgy.patch = Some("STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.26, 0.44, 0.66],
            [false, false],
        ),
        0.65,
        [0.50, 0.0],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut horn_device =
        saved_device(4, DeviceKind::Texzy, "HORNS", bank_of(&horn_patterns), 0.46);
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.50;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.32, 0.52],
            [false, false],
        ),
        0.28,
        [0.42, 0.28],
    );
    horn_device.mix.pan = 0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.20), (24, 0.42), (48, 0.26), (72, 0.48), (95, 0.30)],
        )],
    }];

    let mut cello_device = saved_device(
        5,
        DeviceKind::Sampler,
        "CELLO",
        bank_of(&cello_patterns),
        0.60,
    );
    cello_device.sampler.patch = Some("BASS FINGER".to_string());
    cello_device.knobs.cutoff = 0.58;
    cello_device.knobs.resonance = 0.10;
    cello_device.knobs.env_mod = 0.35;
    cello_device.knobs.decay = 0.55;
    cello_device.knobs.accent = 0.25;
    cello_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.50, 0.45],
            [true, false],
        ),
        0.85,
        [0.16, 0.0],
    );
    cello_device.mix.pan = 0.0;
    cello_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.38), (32, 0.58), (64, 0.44), (95, 0.56)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(8), 0.84),
                (t(16), 0.86),
                (t(24), 0.84),
                (t(32), 0.88),
                (t(40), 0.92),
                (t(48), 0.95),
                (t(55), 0.94),
                (t(56), 0.91),
                (t(60), 0.88),
                (t(64), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.54),
                (t(32), 0.64),
                (t(40), 0.72),
                (t(48), 0.78),
                (t(56), 0.68),
                (t(60), 0.62),
                (t(64), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.44),
                (t(32), 0.38),
                (t(48), 0.28),
                (t(56), 0.40),
                (t(64), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(16), 0.36),
                (t(24), 0.34),
                (t(32), 0.42),
                (t(40), 0.52),
                (t(48), 0.58),
                (t(56), 0.46),
                (t(60), 0.40),
                (t(64), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.62),
                (t(48), 0.70),
                (t(56), 0.58),
                (t(64), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Pan { device: 1 },
            &[(t(0), 0.46), (t(24), 0.50), (t(48), 0.46), (t(64), 0.48)],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.72),
                (t(16), 0.82),
                (t(32), 0.88),
                (t(48), 0.94),
                (t(56), 0.86),
                (t(64), 0.74),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.42),
                (t(16), 0.48),
                (t(24), 0.46),
                (t(32), 0.56),
                (t(40), 0.64),
                (t(48), 0.72),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.08),
                (t(16), 0.16),
                (t(32), 0.24),
                (t(40), 0.30),
                (t(48), 0.36),
                (t(56), 0.24),
                (t(64), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.30),
                (t(32), 0.40),
                (t(48), 0.50),
                (t(56), 0.38),
                (t(64), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.52),
                (t(16), 0.60),
                (t(32), 0.68),
                (t(48), 0.76),
                (t(56), 0.64),
                (t(64), 0.54),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[(t(0), 0.44), (t(24), 0.40), (t(48), 0.44), (t(64), 0.42)],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.56),
                (t(16), 0.68),
                (t(32), 0.74),
                (t(48), 0.82),
                (t(56), 0.68),
                (t(64), 0.58),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.40),
                (t(16), 0.48),
                (t(24), 0.48),
                (t(32), 0.58),
                (t(40), 0.66),
                (t(48), 0.74),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.46),
                (t(56), 0.32),
                (t(64), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(16), 0.46),
                (t(32), 0.58),
                (t(48), 0.70),
                (t(56), 0.54),
                (t(64), 0.38),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[(t(0), 0.46), (t(24), 0.48), (t(48), 0.46), (t(64), 0.47)],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.54),
                (t(16), 0.64),
                (t(32), 0.70),
                (t(48), 0.78),
                (t(56), 0.64),
                (t(64), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.32),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.50),
                (t(32), 0.60),
                (t(40), 0.68),
                (t(48), 0.76),
                (t(56), 0.60),
                (t(64), 0.36),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.40),
                (t(48), 0.50),
                (t(56), 0.38),
                (t(64), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(32), 0.66),
                (t(48), 0.74),
                (t(56), 0.62),
                (t(64), 0.52),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.30),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.52),
                (t(32), 0.58),
                (t(40), 0.66),
                (t(48), 0.72),
                (t(55), 0.70),
                (t(56), 0.52),
                (t(60), 0.46),
                (t(64), 0.36),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.20),
                (t(40), 0.32),
                (t(48), 0.36),
                (t(56), 0.20),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[(t(0), 0.52), (t(24), 0.54), (t(48), 0.52), (t(64), 0.53)],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.14),
                (t(16), 0.22),
                (t(32), 0.30),
                (t(40), 0.38),
                (t(48), 0.44),
                (t(56), 0.30),
                (t(64), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.28),
                (t(16), 0.36),
                (t(24), 0.36),
                (t(32), 0.44),
                (t(40), 0.52),
                (t(48), 0.60),
                (t(56), 0.44),
                (t(64), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.08),
                (t(16), 0.16),
                (t(32), 0.26),
                (t(40), 0.34),
                (t(48), 0.42),
                (t(56), 0.28),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.56),
                (t(32), 0.64),
                (t(48), 0.72),
                (t(56), 0.58),
                (t(64), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.56),
                (t(32), 0.62),
                (t(40), 0.68),
                (t(48), 0.76),
                (t(55), 0.74),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.18),
                (t(40), 0.28),
                (t(48), 0.32),
                (t(56), 0.18),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Decay,
            },
            &[(t(0), 0.46), (t(32), 0.56), (t(48), 0.66), (t(64), 0.48)],
        ),
        lane(
            AutomationTarget::Pan { device: 5 },
            &[(t(0), 0.48), (t(24), 0.52), (t(48), 0.48), (t(64), 0.50)],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.76),
                (t(16), 0.82),
                (t(32), 0.88),
                (t(48), 0.94),
                (t(56), 0.86),
                (t(64), 0.80),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.18),
                (t(16), 0.24),
                (t(32), 0.30),
                (t(40), 0.36),
                (t(48), 0.42),
                (t(56), 0.30),
                (t(64), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.54),
                (t(32), 0.60),
                (t(48), 0.64),
                (t(56), 0.54),
                (t(64), 0.48),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(32), 0.54),
                (t(48), 0.62),
                (t(56), 0.48),
                (t(64), 0.40),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.78,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.68, 0.50, 0.10],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.30, 0.50],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.56,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            piano_device,
            violin_device,
            string_device,
            horn_device,
            cello_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Canon in D",
        state,
        drums: drums_sidecar,
    }
}

/// Bristol Rain: a 96-bar trip-hop song at 84 BPM (about 4:34) in the spirit of the Bristol sound — a dusty chopped
/// break, dark sub bass, detuned electric keys, eerie strings and a sparse haunting lead over a D-minor cycle.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
fn bristol_rain() -> Demo {
    const BPM: f32 = 84.0;

    // The drum machine's side of the demo: eight one-bar dusty half-time trip-hop grooves for `DEMO BANKS`. The rack
    // itself has no drum machine; its drums are the CHOPPER's chopped break.
    let dusty_kick = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
        ],
    );
    let dusty_ghost = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Rim, &[7, 15], &[15]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[3, 11], &[11]),
        ],
    );
    let dusty_late = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[10]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let dusty_shuffle = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 5, 7, 10, 14], &[5, 14]),
            (Drum::Rim, &[11], &[11]),
        ],
    );
    let dusty_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12, 14, 15], &[12, 15]),
            (Drum::ClosedHat, &[2, 6, 10], &[6]),
            (Drum::LowTom, &[13], &[13]),
        ],
    );
    let dusty_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[8], &[8]),
            (Drum::ClosedHat, &[2, 4, 6, 10, 12, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[15]),
        ],
    );
    let dusty_drop = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Clave, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::LowConga, &[6, 14], &[14]),
        ],
    );
    let dusty_turn = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::HighTom, &[14], &[14]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::ClosedHat, &[2, 6, 10], &[6]),
            (Drum::OpenHat, &[11], &[11]),
        ],
    );
    let drums_sidecar = [
        dusty_kick,
        dusty_ghost,
        dusty_late,
        dusty_shuffle,
        dusty_roll,
        dusty_break,
        dusty_drop,
        dusty_turn,
    ];

    // CHOPPER — DUSTY BREAKS: the factory `boom-bap-86` Hip-Hop break sliced by the sixteenth grid and edited by
    // slice note. Slots 0-7 are the boom-bap grooves and fills; slots 8-15 are sparse intros, breakdown drops, builds
    // and the ending. Every bar presses 0..=15 on the break's own slice table (MIDI 36..=51).
    let chopper_patterns = vec![
        // 0 — the whole break with a ghosted repeat on the second and fourth beats.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 4),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        // 1 — half-time: kick, snare and a closing pickup only.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (14, 14)]),
        // 2 — ghost chops answering each beat.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (10, 10),
            (12, 12),
            (14, 14),
        ]),
        // 3 — a late kick and a half-time pickup.
        slice_bar(&[(0, 0), (6, 6), (8, 8), (14, 14)]),
        // 4 — chorus push: an extra offbeat chop and a closing roll.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (5, 5),
            (8, 8),
            (10, 10),
            (12, 12),
            (14, 14),
            (15, 15),
        ]),
        // 5 — a tight fill into the next phrase.
        slice_bar(&[
            (0, 0),
            (4, 4),
            (8, 8),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 6 — a roll build: the slices gather into a full-bar push.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 7 — a sparse drop.
        slice_bar(&[(0, 0), (8, 8), (10, 10), (14, 14)]),
        // 8 — intro sparse: four slices letting the room breathe.
        slice_bar(&[(0, 0), (4, 4), (6, 6), (12, 12)]),
        // 9 — verse light groove.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (10, 10), (12, 12)]),
        // 10 — filtered chops: a re-ordered half-time figure.
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10)]),
        // 11 — a buildup roll from the middle of the bar.
        slice_bar(&[
            (0, 0),
            (3, 3),
            (6, 6),
            (8, 8),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 12 — peak variation with ghosted pairs.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (3, 3),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (11, 11),
            (12, 12),
            (14, 14),
            (15, 15),
        ]),
        // 13 — bridge half-time with a late chop.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (13, 15)]),
        // 14 — ending sparse: three slices over the bar.
        slice_bar(&[(0, 0), (6, 6), (12, 12)]),
        // 15 — the final resolve: sparse hits and a last slice.
        slice_bar(&[(0, 0), (8, 8), (12, 12), (14, 14), (15, 15)]),
    ];

    // TEXZY — DARK BASS: sub-bass lines in D minor over Dm | Bb | F | C | Dm | Gm | Am | Dm. Slots 0-7 are deep
    // roots and slow descents; slots 8-15 are syncopated, ghost-noted answers and a long closing D sub.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 1, 6, 116, true),
            (6, Pitch::D, 1, 2, 94, false),
            (8, Pitch::D, 2, 4, 104, false),
            (12, Pitch::A, 1, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 1, 8, 116, true),
            (8, Pitch::ASharp, 2, 4, 102, false),
            (12, Pitch::F, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 1, 6, 114, true),
            (6, Pitch::F, 1, 2, 94, false),
            (8, Pitch::C, 2, 4, 102, false),
            (12, Pitch::F, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 112, true),
            (8, Pitch::G, 1, 4, 102, false),
            (12, Pitch::C, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 4, 116, true),
            (4, Pitch::D, 1, 4, 98, false),
            (8, Pitch::A, 1, 4, 104, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 1, 8, 114, true),
            (8, Pitch::D, 2, 4, 102, false),
            (12, Pitch::ASharp, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 6, 114, true),
            (6, Pitch::A, 1, 2, 92, false),
            (8, Pitch::E, 2, 4, 102, false),
            (12, Pitch::A, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 12, 116, true),
            (12, Pitch::F, 2, 2, 96, false),
            (14, Pitch::A, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 4, 116, true),
            (3, Pitch::D, 1, 1, 84, false),
            (4, Pitch::A, 1, 4, 100, false),
            (8, Pitch::D, 2, 4, 104, false),
            (11, Pitch::F, 2, 1, 88, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 1, 4, 116, true),
            (2, Pitch::ASharp, 1, 2, 94, false),
            (4, Pitch::F, 1, 4, 100, false),
            (8, Pitch::ASharp, 2, 4, 104, false),
            (14, Pitch::D, 2, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 1, 4, 112, true),
            (4, Pitch::C, 2, 4, 100, false),
            (6, Pitch::C, 2, 2, 90, false),
            (8, Pitch::F, 2, 4, 104, false),
            (12, Pitch::A, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 112, true),
            (4, Pitch::G, 1, 4, 98, false),
            (8, Pitch::C, 2, 4, 102, false),
            (10, Pitch::E, 2, 2, 90, false),
            (12, Pitch::G, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 2, 116, true),
            (2, Pitch::D, 1, 2, 90, false),
            (4, Pitch::D, 1, 2, 96, false),
            (8, Pitch::A, 1, 2, 104, false),
            (10, Pitch::A, 1, 2, 90, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 1, 4, 112, true),
            (4, Pitch::D, 2, 4, 98, false),
            (8, Pitch::G, 2, 4, 102, false),
            (12, Pitch::ASharp, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 112, true),
            (4, Pitch::E, 2, 4, 98, false),
            (8, Pitch::A, 2, 4, 102, false),
            (12, Pitch::C, 2, 4, 96, false),
        ]),
        // 15 — the long closing D sub.
        note_bar(&[(0, Pitch::D, 1, 16, 116, true)]),
    ];

    // CORGY — TRIP KEYS: dark detuned electric keys. Slots 0-7 hold four-note D-minor voicings; slots 8-15 are
    // syncopated comping chords for the same eight-bar cycle.
    let key_voicings: [[(Pitch, i8); 4]; 8] = [
        [(Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        [
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
            (Pitch::F, 3),
            (Pitch::A, 3),
        ],
        [(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::F, 4)],
        [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::C, 4)],
        [(Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [
            (Pitch::G, 2),
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
            (Pitch::G, 3),
        ],
        [(Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 3), (Pitch::A, 3)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4), (Pitch::F, 4)],
    ];
    let mut key_patterns: Vec<Pattern> = Vec::new();
    for voicing in key_voicings {
        key_patterns.push(held_chord(&voicing, 100));
    }
    key_patterns.push(stab_chords(&key_voicings[0], &[0, 6, 10], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[1], &[0, 4, 8, 12], 2, 102));
    key_patterns.push(stab_chords(&key_voicings[2], &[0, 3, 8, 14], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[3], &[0, 4, 6, 10, 12], 1, 104));
    key_patterns.push(stab_chords(&key_voicings[4], &[0, 5, 10], 3, 102));
    key_patterns.push(stab_chords(&key_voicings[5], &[0, 4, 9, 12], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[6], &[0, 6, 8, 14], 2, 102));
    key_patterns.push(stab_chords(&key_voicings[7], &[0, 4, 8], 4, 104));

    // JUNIOR — DARK STRINGS: eerie choir beds. Slots 0-7 hold low D-minor voicings; slots 8-15 are two- and
    // four-entry swells over the same cycle.
    let string_voicings: [[(Pitch, i8); 4]; 8] = [
        [(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3), (Pitch::F, 3)],
        [
            (Pitch::ASharp, 1),
            (Pitch::F, 2),
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
        ],
        [(Pitch::F, 2), (Pitch::C, 3), (Pitch::F, 3), (Pitch::A, 3)],
        [(Pitch::C, 2), (Pitch::G, 2), (Pitch::C, 3), (Pitch::E, 3)],
        [(Pitch::D, 2), (Pitch::A, 2), (Pitch::F, 3), (Pitch::A, 3)],
        [
            (Pitch::G, 2),
            (Pitch::D, 3),
            (Pitch::G, 3),
            (Pitch::ASharp, 3),
        ],
        [(Pitch::A, 1), (Pitch::E, 2), (Pitch::A, 2), (Pitch::C, 3)],
        [(Pitch::D, 2), (Pitch::F, 3), (Pitch::A, 3), (Pitch::D, 4)],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for voicing in string_voicings {
        string_patterns.push(held_chord(&voicing, 94));
    }
    string_patterns.push(stab_chords(&string_voicings[0], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[1], &[0, 4, 8, 12], 4, 100));
    string_patterns.push(stab_chords(&string_voicings[2], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[3], &[0, 6, 10], 3, 100));
    string_patterns.push(stab_chords(&string_voicings[4], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[5], &[0, 4, 12], 4, 100));
    string_patterns.push(stab_chords(&string_voicings[6], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[7], &[0, 6, 12], 4, 104));

    // CEAZY — EERIE LEAD: sparse haunting flute phrases in D minor. Slots 0-7 are the verse phrases over the cycle;
    // slots 8-15 are the higher-register answers and the closing resolve on D.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 4, 4, 100, true),
            (8, Pitch::A, 4, 6, 92, false),
        ]),
        note_bar(&[
            (2, Pitch::F, 4, 4, 96, false),
            (10, Pitch::D, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 4, 98, true),
            (6, Pitch::A, 4, 6, 90, false),
            (14, Pitch::F, 4, 2, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 6, 98, true),
            (8, Pitch::E, 4, 4, 90, false),
        ]),
        note_bar(&[
            (4, Pitch::D, 5, 4, 98, false),
            (10, Pitch::F, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 4, 4, 96, true),
            (6, Pitch::G, 4, 4, 88, false),
            (12, Pitch::D, 5, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 4, 96, true),
            (8, Pitch::C, 5, 6, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 4, 100, true),
            (6, Pitch::F, 5, 4, 90, false),
            (12, Pitch::D, 5, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 94, true),
            (4, Pitch::C, 5, 2, 88, false),
            (8, Pitch::D, 5, 6, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 6, 96, true),
            (8, Pitch::D, 5, 4, 90, false),
            (14, Pitch::C, 5, 2, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 5, 4, 98, true),
            (6, Pitch::G, 5, 4, 88, false),
            (12, Pitch::F, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 8, 96, true),
            (10, Pitch::C, 5, 4, 86, false),
        ]),
        note_bar(&[
            (2, Pitch::D, 5, 4, 94, false),
            (8, Pitch::F, 5, 4, 88, false),
            (12, Pitch::A, 5, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 4, 94, true),
            (6, Pitch::ASharp, 4, 4, 86, false),
            (10, Pitch::D, 5, 6, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 4, 94, true),
            (6, Pitch::A, 4, 4, 86, false),
            (12, Pitch::E, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 12, 96, true),
            (14, Pitch::A, 4, 2, 84, false),
        ]),
    ];

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Chorus 1 24-39, Breakdown 40-47, Verse 2
    // 48-63, Bridge/Build 64-71, Chorus 2/Peak 72-87 and Outro/Ending 88-95. The bass waits four bars before
    // entering; the lead waits for bar 16 and stands out of the breakdown. Every eight-bar cycle follows
    // Dm | Bb | F | C | Dm | Gm | Am | Dm and the final bar resolves on D minor.
    let shape_a = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_b = [8, 9, 10, 11, 12, 13, 14, 15];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 96, "Bristol Rain's form is 96 bars");
        built
    };

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend(run(&shape_b)); // Intro 0-7
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1 8-23
    chopper_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 1 24-39
    chopper_segments.extend(run(&shape_b)); // Breakdown 40-47
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 2 48-63
    chopper_segments.extend(run(&[10, 11, 12, 13, 14, 15, 8, 9])); // Bridge/Build 64-71
    chopper_segments.extend(cycle(&[4, 5, 6, 7, 0, 1, 2, 3], 2)); // Chorus 2/Peak 72-87
    chopper_segments.extend(run(&[12, 13, 14, 15, 8, 9, 10, 15])); // Outro/Ending 88-95
    let chopper_form = build_form(&chopper_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4)]); // Intro 0-3: the break and keys open alone
    bass_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    bass_segments.extend(cycle(&shape_a, 2)); // Verse 1 8-23
    bass_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    bass_segments.extend(run(&[15, 7, 6, 7, 14, 13, 7, 15])); // Breakdown 40-47
    bass_segments.extend(cycle(&shape_a, 2)); // Verse 2 48-63
    bass_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    bass_segments.extend(cycle(&[0, 8, 1, 9, 2, 10, 3, 11], 2)); // Chorus 2/Peak 72-87
    bass_segments.extend(run(&[15, 14, 13, 12, 11, 10, 9, 15])); // Outro/Ending 88-95
    let bass_form = build_form(&bass_segments);

    let mut key_segments: Vec<(Option<usize>, usize)> = Vec::new();
    key_segments.extend(cycle(&shape_a, 1)); // Intro 0-7
    key_segments.extend(cycle(&shape_b, 2)); // Verse 1 8-23
    key_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    key_segments.extend(cycle(&shape_a, 1)); // Breakdown 40-47
    key_segments.extend(cycle(&shape_b, 2)); // Verse 2 48-63
    key_segments.extend(cycle(&shape_a, 1)); // Bridge/Build 64-71
    key_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    key_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let key_form = build_form(&key_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(cycle(&shape_a, 1)); // Intro 0-7
    string_segments.extend(cycle(&shape_b, 2)); // Verse 1 8-23
    string_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    string_segments.extend(cycle(&shape_a, 1)); // Breakdown 40-47
    string_segments.extend(cycle(&shape_b, 2)); // Verse 2 48-63
    string_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    string_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    string_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let string_form = build_form(&string_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([(None, 8)]); // Intro 0-7: the lead waits
    lead_segments.extend([(None, 8)]); // Verse 1 8-15: the lead waits
    lead_segments.extend(run(&shape_a)); // Verse 1 16-23
    lead_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    lead_segments.extend([(None, 8)]); // Breakdown 40-47: the lead stands out
    lead_segments.extend(cycle(&shape_a, 2)); // Verse 2 48-63
    lead_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    lead_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    lead_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &chopper_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &key_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &lead_form);

    let eighth_dotted = position_of(Division::EighthDotted, &Division::ALL);
    let quarter_dotted = position_of(Division::QuarterDotted, &Division::ALL);

    // Devices in timeline lane order. The break is compressed and feeds a dark room; the bass is compressed, driven
    // and dry in the centre; the keys run chorus into the rack reverb; the strings run chorus into both rack sends;
    // the lead runs an eighth-dotted delay with reverb and delay sends. Rack reverb slot 0, a long dubby delay in slot
    // 1 and a gentle warm EQ sit under a master below unity.
    let mut chopper_device = saved_device(
        1,
        DeviceKind::Chopper,
        "DUSTY BREAKS",
        bank_of(&chopper_patterns),
        0.64,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
        .expect("boom-bap-86 is a shipped Hip-Hop factory break");
    chopper_device.chopper.break_name = Some(break_meta.name.to_string());
    chopper_device.chopper.bar_start = break_meta.bar_start;
    chopper_device.chopper.bar_end = break_meta.bar_end;
    chopper_device.chopper.speed = crate::state::DEFAULT_CHOPPER_SPEED;
    chopper_device.chopper.repeat_random = false;
    chopper_device.chopper.stretch = false;
    chopper_device.knobs.cutoff = 0.50;
    chopper_device.knobs.resonance = 0.12;
    chopper_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.82,
        [0.26, 0.0],
    );
    chopper_device.mix.pan = -0.06;
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (24, 0.62), (48, 0.44), (72, 0.66), (95, 0.48)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Texzy,
        "DARK BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("LATE BASS".to_string());
    bass_device.knobs.cutoff = 0.54;
    bass_device.knobs.resonance = 0.10;
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.76,
        [0.0, 0.0],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.22, 0.68, 0.12],
        [false, false],
    );
    bass_mix.sends[1] = 0.50;
    bass_mix.pan = 0.0;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.44), (95, 0.58)],
        )],
    }];

    let mut key_device = saved_device(
        3,
        DeviceKind::Corgy,
        "TRIP KEYS",
        bank_of(&key_patterns),
        0.54,
    );
    key_device.corgy.patch = Some("TRIP KEYS".to_string());
    key_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.46, 0.62],
            [false, false],
        ),
        0.72,
        [0.46, 0.0],
    );
    key_device.mix.pan = -0.14;
    key_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.32), (32, 0.54), (64, 0.40), (95, 0.58)],
        )],
    }];

    let mut string_device = saved_device(
        4,
        DeviceKind::Junior,
        "DARK STRINGS",
        bank_of(&string_patterns),
        0.48,
    );
    string_device.junior.patch = Some("DARK CHOIR".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.44, 0.64],
            [false, false],
        ),
        0.66,
        [0.50, 0.20],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut lead_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "EERIE LEAD",
        bank_of(&lead_patterns),
        0.44,
    );
    lead_device.ceazy.patch = Some("FLUTE LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth_dotted, 0.42, 0.45],
            [false, false],
        ),
        0.30,
        [0.40, 0.30],
    );
    lead_device.mix.pan = 0.18;
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.36), (32, 0.58), (64, 0.44), (95, 0.62)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.86),
                (t(16), 0.89),
                (t(24), 0.94),
                (t(32), 0.92),
                (t(40), 0.84),
                (t(48), 0.88),
                (t(56), 0.86),
                (t(64), 0.88),
                (t(71), 0.94),
                (t(72), 0.95),
                (t(80), 0.94),
                (t(88), 0.90),
                (t(95), 0.86),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.48),
                (t(16), 0.56),
                (t(24), 0.62),
                (t(32), 0.58),
                (t(40), 0.72),
                (t(48), 0.60),
                (t(56), 0.54),
                (t(64), 0.62),
                (t(72), 0.70),
                (t(80), 0.64),
                (t(88), 0.56),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.46),
                (t(32), 0.42),
                (t(40), 0.28),
                (t(48), 0.40),
                (t(64), 0.38),
                (t(72), 0.32),
                (t(88), 0.46),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.32),
                (t(24), 0.38),
                (t(40), 0.48),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.40),
                (t(72), 0.54),
                (t(80), 0.48),
                (t(88), 0.36),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.60),
                (t(40), 0.68),
                (t(48), 0.52),
                (t(64), 0.58),
                (t(72), 0.66),
                (t(88), 0.54),
                (t(96), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.48),
                (t(48), 0.56),
                (t(56), 0.58),
                (t(64), 0.62),
                (t(71), 0.72),
                (t(72), 0.74),
                (t(80), 0.64),
                (t(88), 0.52),
                (t(96), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.26),
                (t(40), 0.14),
                (t(64), 0.30),
                (t(72), 0.32),
                (t(88), 0.18),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.30),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(64), 0.50),
                (t(72), 0.54),
                (t(88), 0.36),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.46),
                (t(24), 0.44),
                (t(40), 0.48),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(96), 0.48),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.74),
                (t(16), 0.80),
                (t(24), 0.86),
                (t(40), 0.78),
                (t(48), 0.84),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(88), 0.82),
                (t(96), 0.74),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.22),
                (t(24), 0.26),
                (t(32), 0.24),
                (t(40), 0.48),
                (t(48), 0.30),
                (t(56), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(80), 0.34),
                (t(88), 0.42),
                (t(95), 0.52),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.58),
                (t(48), 0.54),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(88), 0.55),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.42),
                (t(16), 0.48),
                (t(32), 0.52),
                (t(40), 0.36),
                (t(48), 0.46),
                (t(64), 0.56),
                (t(72), 0.60),
                (t(88), 0.46),
                (t(96), 0.42),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.52),
                (t(16), 0.58),
                (t(24), 0.62),
                (t(40), 0.46),
                (t(48), 0.56),
                (t(56), 0.58),
                (t(64), 0.64),
                (t(71), 0.72),
                (t(72), 0.74),
                (t(80), 0.66),
                (t(88), 0.50),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.24),
                (t(40), 0.14),
                (t(64), 0.28),
                (t(72), 0.30),
                (t(88), 0.16),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(48), 0.50),
                (t(72), 0.52),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.70),
                (t(16), 0.76),
                (t(24), 0.82),
                (t(40), 0.74),
                (t(48), 0.78),
                (t(64), 0.82),
                (t(72), 0.86),
                (t(88), 0.76),
                (t(96), 0.70),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.42),
                (t(16), 0.48),
                (t(24), 0.54),
                (t(40), 0.46),
                (t(48), 0.50),
                (t(64), 0.56),
                (t(72), 0.60),
                (t(88), 0.48),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.52),
                (t(32), 0.56),
                (t(48), 0.48),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(88), 0.52),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.40),
                (t(16), 0.48),
                (t(32), 0.54),
                (t(48), 0.44),
                (t(64), 0.58),
                (t(72), 0.62),
                (t(88), 0.48),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(24), 0.30),
                (t(40), 0.20),
                (t(48), 0.28),
                (t(64), 0.36),
                (t(72), 0.40),
                (t(88), 0.26),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.58),
                (t(16), 0.64),
                (t(24), 0.68),
                (t(40), 0.56),
                (t(48), 0.66),
                (t(64), 0.72),
                (t(72), 0.76),
                (t(88), 0.64),
                (t(96), 0.58),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.40),
                (t(8), 0.44),
                (t(24), 0.42),
                (t(40), 0.46),
                (t(48), 0.42),
                (t(64), 0.44),
                (t(72), 0.40),
                (t(88), 0.42),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.62),
                (t(16), 0.70),
                (t(24), 0.76),
                (t(40), 0.68),
                (t(48), 0.72),
                (t(64), 0.78),
                (t(72), 0.82),
                (t(88), 0.70),
                (t(96), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.42),
                (t(40), 0.55),
                (t(48), 0.38),
                (t(64), 0.46),
                (t(72), 0.52),
                (t(88), 0.40),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(40), 0.28),
                (t(48), 0.32),
                (t(64), 0.38),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.52),
                (t(16), 0.60),
                (t(24), 0.66),
                (t(40), 0.58),
                (t(48), 0.64),
                (t(64), 0.70),
                (t(72), 0.74),
                (t(88), 0.60),
                (t(96), 0.52),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.58),
                (t(24), 0.60),
                (t(48), 0.58),
                (t(72), 0.60),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.54),
                (t(16), 0.62),
                (t(24), 0.68),
                (t(40), 0.70),
                (t(48), 0.64),
                (t(64), 0.70),
                (t(72), 0.74),
                (t(88), 0.62),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.34),
                (t(8), 0.42),
                (t(16), 0.50),
                (t(24), 0.56),
                (t(32), 0.52),
                (t(40), 0.66),
                (t(48), 0.46),
                (t(64), 0.58),
                (t(72), 0.62),
                (t(88), 0.48),
                (t(96), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.36),
                (t(48), 0.20),
                (t(64), 0.28),
                (t(72), 0.32),
                (t(88), 0.20),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.36),
                (t(48), 0.30),
                (t(64), 0.36),
                (t(72), 0.44),
                (t(88), 0.30),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.66),
                (t(48), 0.60),
                (t(64), 0.66),
                (t(72), 0.70),
                (t(88), 0.58),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.58),
                (t(24), 0.60),
                (t(48), 0.58),
                (t(72), 0.56),
                (t(96), 0.60),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(24), 0.32),
                (t(40), 0.24),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(88), 0.26),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.42),
                (t(40), 0.52),
                (t(48), 0.38),
                (t(64), 0.44),
                (t(72), 0.54),
                (t(80), 0.46),
                (t(88), 0.40),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.12),
                (t(16), 0.20),
                (t(24), 0.28),
                (t(40), 0.22),
                (t(48), 0.26),
                (t(64), 0.32),
                (t(72), 0.36),
                (t(88), 0.24),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.32),
                (t(16), 0.40),
                (t(24), 0.48),
                (t(40), 0.38),
                (t(48), 0.44),
                (t(64), 0.50),
                (t(72), 0.56),
                (t(88), 0.42),
                (t(96), 0.32),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.72, 0.52, 0.10],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [quarter_dotted, 0.55, 0.44],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            chopper_device,
            bass_device,
            key_device,
            string_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Bristol Rain",
        state,
        drums: drums_sidecar,
    }
}

/// Velvet Soul: a 96-bar smooth soul song at 105 BPM (about 3:39) in the spirit of Marvin Gaye's "Let's Get It On" —
/// a laid-back live soul kit, warm melodic bass, mellow electric-piano chords, lush strings, syncopated clavinet and
/// smooth horn answers over an Eb-major cycle.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
fn velvet_soul() -> Demo {
    const BPM: f32 = 105.0;

    // DRUMS — SOUL DRUMS: a laid-back live-feel soul kit (`Acoustic`). Slots 0-7 are the `DEMO BANKS` sidecar: intro,
    // main groove, verse, chorus, lift, break, fill and turnaround. Slots 8-15 are the chorus ride, half-time bridge,
    // build, peak, strings-feature breakdown, outro and the closing crash.
    let soul_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_main = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_verse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[3, 7, 11, 15], &[11, 15]),
        ],
    );
    let soul_chorus = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 11], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let soul_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
        ],
    );
    let soul_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
        ],
    );
    let soul_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[6]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[13], &[13]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let soul_turn = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 10], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4], &[4]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[15], &[15]),
        ],
    );
    let drums_sidecar = [
        soul_intro,
        soul_main,
        soul_verse,
        soul_chorus,
        soul_lift,
        soul_break,
        soul_fill,
        soul_turn,
    ];
    let soul_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_half = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
            (Drum::Shaker, &[4, 12], &[]),
        ],
    );
    let soul_bridge = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[7, 15], &[7, 15]),
        ],
    );
    let soul_build = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 8]),
            (Drum::Snare, &[4, 8, 12, 13, 14, 15], &[12, 14]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6]),
            (Drum::LowTom, &[13], &[13]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let soul_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 11], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let soul_breakdown = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::LowConga, &[6, 14], &[14]),
        ],
    );
    let soul_outro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
        ],
    );
    let soul_final = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let drum_patterns = vec![
        soul_intro,
        soul_main,
        soul_verse,
        soul_chorus,
        soul_lift,
        soul_break,
        soul_fill,
        soul_turn,
        soul_ride,
        soul_half,
        soul_bridge,
        soul_build,
        soul_peak,
        soul_breakdown,
        soul_outro,
        soul_final,
    ];

    // JUNIOR — SOUL BASS: warm melodic soul bass over the Eb-major cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
    // Slots 0-7 are the verse roots and walks; slots 8-14 are the syncopated chorus readings and slot 15 is the final
    // long resolve on Eb.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_patterns = vec![
        // 0 — Eb verse: warm root, third and fifth walk down to the cadence.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::G, 2, "g"),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::D, 2, ""),
            (12, Pitch::C, 2, ""),
            (13, Pitch::ASharp, 2, "g"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 1 — Ab: a rising answer to the subdominant.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::G, 2, "g"),
            (12, Pitch::F, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 2 — Eb: the settled return with a light passing step.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::G, 2, ""),
            (12, Pitch::F, 2, ""),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 3 — Bb: the dominant walk under the chorus lift.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::D, 2, ""),
            (4, Pitch::F, 2, ""),
            (6, Pitch::D, 2, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::D, 2, ""),
            (14, Pitch::F, 2, ""),
            (15, Pitch::ASharp, 2, "s"),
        ]),
        // 4 — Cm: the relative minor turn.
        bass(&[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::DSharp, 2, ""),
            (4, Pitch::G, 2, ""),
            (6, Pitch::DSharp, 2, "g"),
            (8, Pitch::C, 2, "a"),
            (10, Pitch::ASharp, 2, ""),
            (12, Pitch::G, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::C, 2, "s"),
        ]),
        // 5 — Ab: a broader subdominant phrase.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::G, 2, ""),
            (12, Pitch::F, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 6 — Bb: climbing back up to the dominant.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::F, 2, ""),
            (4, Pitch::D, 2, ""),
            (6, Pitch::F, 2, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::F, 3, ""),
            (14, Pitch::D, 3, ""),
            (15, Pitch::ASharp, 2, "s"),
        ]),
        // 7 — Eb cadence: the turnaround that lands back on the tonic.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::D, 2, ""),
            (8, Pitch::DSharp, 2, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::ASharp, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 8 — Eb chorus: syncopated push with an octave pop.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::DSharp, 3, "g"),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::G, 2, ""),
            (11, Pitch::ASharp, 2, "s"),
            (12, Pitch::DSharp, 2, "a"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 9 — Ab chorus.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (9, Pitch::GSharp, 2, "g"),
            (10, Pitch::C, 3, ""),
            (11, Pitch::DSharp, 3, "s"),
            (12, Pitch::GSharp, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 10 — Eb chorus answer.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::G, 2, "g"),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::DSharp, 3, "s"),
            (8, Pitch::DSharp, 2, "a"),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::C, 2, ""),
            (12, Pitch::ASharp, 2, ""),
            (13, Pitch::G, 2, "g"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 11 — Bb chorus.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::D, 2, ""),
            (4, Pitch::F, 2, ""),
            (6, Pitch::ASharp, 3, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (9, Pitch::ASharp, 2, "g"),
            (10, Pitch::D, 2, ""),
            (11, Pitch::F, 2, "s"),
            (12, Pitch::ASharp, 2, "a"),
            (14, Pitch::C, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 12 — Cm chorus.
        bass(&[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (4, Pitch::G, 2, ""),
            (6, Pitch::C, 3, "s"),
            (8, Pitch::C, 2, "a"),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::G, 2, ""),
            (12, Pitch::C, 3, ""),
            (13, Pitch::ASharp, 2, "g"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 13 — Ab chorus swell.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (4, Pitch::C, 3, ""),
            (6, Pitch::DSharp, 3, "s"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::C, 3, "g"),
            (12, Pitch::DSharp, 3, ""),
            (13, Pitch::C, 3, "g"),
            (14, Pitch::GSharp, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 14 — Bb chorus build.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::F, 2, ""),
            (4, Pitch::D, 2, ""),
            (6, Pitch::F, 2, "g"),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::F, 3, ""),
            (11, Pitch::D, 3, "g"),
            (12, Pitch::ASharp, 2, "a"),
            (14, Pitch::F, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 15 — the final Eb resolve: the last note lands on the tonic.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (4, Pitch::DSharp, 2, "g"),
            (8, Pitch::G, 2, ""),
            (10, Pitch::DSharp, 3, ""),
            (12, Pitch::ASharp, 2, ""),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
    ];

    // CORGY — SOUL KEYS: warm electric-piano chords and broken figures over Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
    // Slots 0-7 are the verse statements (held and broken); slots 8-15 are the chorus comping figures and final chord.
    let key_eb = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let key_ab = [
        (Pitch::GSharp, 2),
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::GSharp, 3),
    ];
    let key_bb = [
        (Pitch::ASharp, 2),
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::ASharp, 3),
    ];
    let key_cm = [
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::C, 4),
    ];
    let key_eb_add9 = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::F, 4),
    ];
    let key_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
    ];
    let key_patterns = vec![
        // 0 — Eb held chord.
        held_chord(&key_eb, 100),
        // 1 — Ab held chord.
        held_chord(&key_ab, 100),
        // 2 — Eb broken figure.
        broken_chord(&key_eb, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 96),
        // 3 — Bb held chord.
        held_chord(&key_bb, 100),
        // 4 — Cm held chord.
        held_chord(&key_cm, 100),
        // 5 — Ab broken answer.
        broken_chord(&key_ab, &[0, 3, 6, 10, 12, 14], 2, 96),
        // 6 — Bb comping stabs.
        stab_chords(&key_bb, &[0, 6, 12], 3, 98),
        // 7 — Eb add-nine turnaround.
        held_chord(&key_eb_add9, 100),
        // 8 — Eb chorus comping.
        stab_chords(&key_eb, &[0, 3, 6, 10, 14], 2, 104),
        // 9 — Ab chorus flowing broken chords.
        broken_chord(&key_ab, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 100),
        // 10 — Eb chorus answering stabs.
        stab_chords(&key_eb, &[0, 2, 4, 8, 10, 12], 2, 104),
        // 11 — Bb chorus broken chords.
        broken_chord(&key_bb, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 12 — Cm chorus stabs.
        stab_chords(&key_cm, &[0, 3, 8, 11, 14], 2, 104),
        // 13 — Ab chorus stabs.
        stab_chords(&key_ab, &[0, 2, 6, 8, 12, 14], 2, 102),
        // 14 — Bb chorus stabs.
        stab_chords(&key_bb, &[0, 4, 6, 10, 12], 2, 104),
        // 15 — the final Eb major chord held across the bar.
        held_chord(&key_eb_final, 104),
    ];

    // JUNIOR — SOUL STRINGS: lush string beds and swells. Slots 0-7 hold the verse chords; slots 8-15 are the chorus,
    // breakdown and final two-entry swells.
    let string_eb = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
    ];
    let string_ab = [
        (Pitch::GSharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
    ];
    let string_bb = [
        (Pitch::ASharp, 2),
        (Pitch::F, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let string_cm = [
        (Pitch::C, 3),
        (Pitch::G, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let string_eb_add9 = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::G, 3),
        (Pitch::F, 3),
    ];
    let string_eb_final = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
    ];
    let string_patterns = vec![
        // 0 — Eb held swell.
        held_chord(&string_eb, 96),
        // 1 — Ab held swell.
        held_chord(&string_ab, 96),
        // 2 — Eb two-entry swell.
        stab_chords(&string_eb, &[0, 8], 8, 100),
        // 3 — Bb held swell.
        held_chord(&string_bb, 96),
        // 4 — Cm held swell.
        held_chord(&string_cm, 96),
        // 5 — Ab two-entry swell.
        stab_chords(&string_ab, &[0, 8], 8, 98),
        // 6 — Bb three-entry swell.
        stab_chords(&string_bb, &[0, 6, 12], 4, 98),
        // 7 — Eb add-nine held color.
        held_chord(&string_eb_add9, 98),
        // 8 — Eb chorus swell.
        stab_chords(&string_eb, &[0, 4, 12], 4, 102),
        // 9 — Ab chorus swell.
        stab_chords(&string_ab, &[0, 4, 8, 12], 4, 102),
        // 10 — Eb chorus answer.
        stab_chords(&string_eb, &[0, 2, 8, 10], 2, 102),
        // 11 — Bb chorus swell.
        stab_chords(&string_bb, &[0, 4, 8, 12], 4, 102),
        // 12 — Cm chorus swell.
        stab_chords(&string_cm, &[0, 8], 8, 104),
        // 13 — Ab chorus swell.
        stab_chords(&string_ab, &[0, 6, 12], 3, 102),
        // 14 — Bb chorus swell.
        stab_chords(&string_bb, &[0, 4, 8], 4, 104),
        // 15 — the final Eb major string chord held across the bar.
        held_chord(&string_eb_final, 106),
    ];

    // CEAZY — CLAVINET: syncopated clavinet comping. Slots 0-7 are the verse comping figures; slots 8-15 are the chorus
    // pushes and the final held Eb chord.
    let clav_eb = [(Pitch::DSharp, 3), (Pitch::G, 3), (Pitch::ASharp, 3)];
    let clav_ab = [(Pitch::GSharp, 2), (Pitch::C, 3), (Pitch::DSharp, 3)];
    let clav_bb = [(Pitch::ASharp, 2), (Pitch::D, 3), (Pitch::F, 3)];
    let clav_cm = [(Pitch::C, 3), (Pitch::DSharp, 3), (Pitch::G, 3)];
    let clav_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let clav_patterns = vec![
        // 0 — Eb verse comping.
        stab_chords(&clav_eb, &[0, 3, 6, 10, 13], 1, 104),
        // 1 — Ab verse comping.
        stab_chords(&clav_ab, &[0, 2, 4, 7, 8, 11, 14], 1, 102),
        // 2 — Eb verse answer.
        stab_chords(&clav_eb, &[0, 3, 6, 10, 12], 2, 104),
        // 3 — Bb verse comping.
        stab_chords(&clav_bb, &[0, 2, 6, 8, 10, 14], 1, 102),
        // 4 — Cm verse comping.
        stab_chords(&clav_cm, &[0, 3, 4, 7, 10, 12, 15], 1, 102),
        // 5 — Ab verse answer.
        stab_chords(&clav_ab, &[0, 2, 5, 8, 11, 14], 2, 100),
        // 6 — Bb verse comping.
        stab_chords(&clav_bb, &[0, 3, 6, 8, 11, 13], 1, 104),
        // 7 — Eb turnaround comping.
        stab_chords(&clav_eb, &[0, 4, 7, 10, 12, 14], 1, 102),
        // 8 — Eb chorus push.
        stab_chords(&clav_eb, &[0, 1, 3, 6, 8, 10, 13], 1, 106),
        // 9 — Ab chorus sixteenth comping.
        stab_chords(&clav_ab, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 10 — Eb chorus answer.
        stab_chords(&clav_eb, &[0, 3, 5, 8, 11, 14], 2, 104),
        // 11 — Bb chorus comping.
        stab_chords(&clav_bb, &[0, 2, 4, 8, 10, 12, 15], 1, 104),
        // 12 — Cm chorus comping.
        stab_chords(&clav_cm, &[0, 3, 6, 9, 12, 14], 1, 104),
        // 13 — Ab chorus answer.
        stab_chords(&clav_ab, &[0, 2, 6, 8, 10, 13], 2, 102),
        // 14 — Bb chorus comping.
        stab_chords(&clav_bb, &[0, 3, 4, 8, 10, 12, 14], 1, 106),
        // 15 — the final Eb major chord held across the bar.
        held_chord(&clav_eb_final, 104),
    ];

    // TEXZY — HORNS: smooth horn stabs, swells and answers. Slots 0-7 are the verse answers; slots 8-15 are the chorus
    // answers, the build swells and the final held Eb chord.
    let horn_eb = [(Pitch::DSharp, 3), (Pitch::G, 3), (Pitch::ASharp, 3)];
    let horn_ab = [(Pitch::GSharp, 2), (Pitch::C, 3), (Pitch::DSharp, 3)];
    let horn_bb = [(Pitch::ASharp, 2), (Pitch::D, 3), (Pitch::F, 3)];
    let horn_cm = [(Pitch::C, 3), (Pitch::DSharp, 3), (Pitch::G, 3)];
    let horn_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let horn_patterns = vec![
        // 0 — Eb verse answer.
        stab_chords(&horn_eb, &[0, 8], 2, 100),
        // 1 — Ab verse answer.
        stab_chords(&horn_ab, &[4, 12], 2, 100),
        // 2 — Eb rounded answer.
        stab_chords(&horn_eb, &[0, 6, 12], 2, 98),
        // 3 — Bb verse stab.
        stab_chords(&horn_bb, &[0, 4, 10], 1, 100),
        // 4 — Cm verse swell.
        stab_chords(&horn_cm, &[0, 8], 4, 100),
        // 5 — Ab verse answer.
        stab_chords(&horn_ab, &[2, 8, 14], 1, 98),
        // 6 — Bb verse answer.
        stab_chords(&horn_bb, &[0, 6, 12], 1, 100),
        // 7 — Eb verse swell.
        stab_chords(&horn_eb, &[0, 8], 6, 100),
        // 8 — Eb chorus answer.
        stab_chords(&horn_eb, &[0, 6, 10], 2, 106),
        // 9 — Ab chorus stabbed answer.
        stab_chords(&horn_ab, &[0, 4, 8, 12], 1, 104),
        // 10 — Eb chorus swell.
        stab_chords(&horn_eb, &[0, 4, 8, 12], 2, 104),
        // 11 — Bb chorus swell.
        stab_chords(&horn_bb, &[0, 4, 8, 12], 2, 106),
        // 12 — Cm chorus answer.
        stab_chords(&horn_cm, &[0, 6, 12], 2, 104),
        // 13 — Ab chorus answer.
        stab_chords(&horn_ab, &[2, 6, 10, 14], 1, 104),
        // 14 — Bb chorus answer.
        stab_chords(&horn_bb, &[0, 3, 6, 10], 2, 106),
        // 15 — the final Eb major horn chord held across the bar.
        held_chord(&horn_eb_final, 108),
    ];

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Chorus/Hook 24-39, Verse 2 40-55, Breakdown /
    // strings feature 56-63, Build 64-71, Final Chorus 72-87 and Outro/Ending 88-95. Every eight-bar cycle follows
    // Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb; the ending walks Eb Cm Ab Bb twice into the final Eb chord at bar 95.
    let shape_v = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_h = [8, 9, 10, 11, 12, 13, 14, 15];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 96, "Velvet Soul's form is 96 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(run(&[0, 0, 1, 2, 2, 5, 6, 7])); // Intro 0-7
    drum_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    drum_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    drum_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    drum_segments.extend(run(&[5, 5, 9, 9, 13, 13, 6, 7])); // Breakdown / strings feature 56-63
    drum_segments.extend(run(&[11, 11, 11, 12, 12, 6, 7, 7])); // Build 64-71
    drum_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    drum_segments.extend(run(&[14, 14, 9, 9, 14, 7, 6, 15])); // Outro / Ending 88-95
    let drum_form = build_form(&drum_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4)]); // Intro 0-3: drums, keys and strings open
    bass_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    bass_segments.extend(run(&[0, 1, 4, 5, 4, 5, 6, 7])); // Breakdown 56-63
    bass_segments.extend(run(&shape_h)); // Build 64-71
    bass_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    bass_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let bass_form = build_form(&bass_segments);

    let mut key_segments: Vec<(Option<usize>, usize)> = Vec::new();
    key_segments.extend(cycle(&shape_v, 1)); // Intro 0-7
    key_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    key_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    key_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    key_segments.extend([(None, 2)]); // Breakdown 56-57: strings feature
    key_segments.extend(run(&[0, 1, 4, 5, 6, 7])); // Breakdown 58-63: keys return
    key_segments.extend(run(&shape_h)); // Build 64-71
    key_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    key_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let key_form = build_form(&key_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(cycle(&shape_v, 1)); // Intro 0-7
    string_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    string_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    string_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    string_segments.extend(run(&shape_h)); // Breakdown / strings feature 56-63
    string_segments.extend(run(&shape_h)); // Build 64-71
    string_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    string_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let string_form = build_form(&string_segments);

    let mut clav_segments: Vec<(Option<usize>, usize)> = Vec::new();
    clav_segments.extend([(None, 4)]); // Intro 0-3: clavinet waits
    clav_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    clav_segments.extend([(None, 8)]); // Breakdown 56-63: strings feature
    clav_segments.extend(run(&shape_h)); // Build 64-71
    clav_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    clav_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let clav_form = build_form(&clav_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.extend([(None, 8)]); // Intro 0-7: horns wait
    horn_segments.extend([(None, 8)]); // Verse 1 8-15: horns wait
    horn_segments.extend(run(&shape_v)); // Verse 1 16-23: first answers
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    horn_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    horn_segments.extend([(None, 8)]); // Breakdown 56-63: strings feature
    horn_segments.extend(run(&shape_h)); // Build 64-71
    horn_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    horn_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let horn_form = build_form(&horn_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &key_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &clav_form);
    place_form(&mut arrangement, 6, &horn_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a warm room; the bass is compressed, driven
    // and dry in the centre; the keys run chorus into the rack reverb and delay; the strings run chorus into both
    // rack sends; the clavinet runs a phaser into the room; the horns run chorus into both rack sends. Rack reverb
    // slot 0, a subtle eighth-note delay in slot 1 and a gentle warm EQ sit under a master below unity.
    let mut drum_device = saved_device(
        1,
        DeviceKind::Drums,
        "SOUL DRUMS",
        bank_of(&drum_patterns),
        0.72,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.82,
        [0.24, 0.0],
    );
    drum_device.mix.pan = 0.0;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (24, 0.62), (48, 0.44), (72, 0.66), (95, 0.48)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Junior,
        "SOUL BASS",
        bank_of(&bass_patterns),
        0.74,
    );
    bass_device.junior.patch = Some("FUNK BASS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.76,
        [0.0, 0.0],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.22, 0.68, 0.12],
        [false, false],
    );
    bass_mix.sends[1] = 0.50;
    bass_mix.pan = 0.0;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.44), (95, 0.58)],
        )],
    }];

    let mut key_device = saved_device(
        3,
        DeviceKind::Corgy,
        "SOUL KEYS",
        bank_of(&key_patterns),
        0.58,
    );
    key_device.corgy.patch = Some("SOUL KEYS".to_string());
    key_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.46, 0.62],
            [false, false],
        ),
        0.72,
        [0.42, 0.16],
    );
    key_device.mix.pan = -0.14;
    key_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.32), (32, 0.54), (64, 0.40), (95, 0.58)],
        )],
    }];

    let mut string_device = saved_device(
        4,
        DeviceKind::Junior,
        "SOUL STRINGS",
        bank_of(&string_patterns),
        0.50,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.44, 0.64],
            [false, false],
        ),
        0.66,
        [0.50, 0.14],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut clav_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "CLAVINET",
        bank_of(&clav_patterns),
        0.50,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.30, 0.50, 0.25],
            [false, false],
        ),
        0.46,
        [0.34, 0.0],
    );
    clav_device.mix.pan = 0.12;
    clav_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (95, 0.56)],
        )],
    }];

    let mut horn_device =
        saved_device(6, DeviceKind::Texzy, "HORNS", bank_of(&horn_patterns), 0.48);
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.56;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.62],
            [false, false],
        ),
        0.40,
        [0.38, 0.20],
    );
    horn_device.mix.pan = -0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(8), 0.84),
                (t(16), 0.88),
                (t(24), 0.93),
                (t(32), 0.90),
                (t(40), 0.82),
                (t(48), 0.84),
                (t(56), 0.82),
                (t(64), 0.88),
                (t(68), 0.92),
                (t(72), 0.94),
                (t(80), 0.92),
                (t(88), 0.88),
                (t(95), 0.84),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.64),
                (t(32), 0.60),
                (t(40), 0.54),
                (t(48), 0.64),
                (t(56), 0.72),
                (t(64), 0.66),
                (t(68), 0.70),
                (t(72), 0.76),
                (t(80), 0.70),
                (t(88), 0.60),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.46),
                (t(24), 0.38),
                (t(40), 0.44),
                (t(56), 0.30),
                (t(64), 0.40),
                (t(72), 0.28),
                (t(88), 0.44),
                (t(96), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.32),
                (t(24), 0.40),
                (t(40), 0.30),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.40),
                (t(72), 0.52),
                (t(80), 0.46),
                (t(88), 0.36),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.58),
                (t(48), 0.50),
                (t(64), 0.60),
                (t(72), 0.66),
                (t(88), 0.54),
                (t(96), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.54),
                (t(24), 0.58),
                (t(40), 0.50),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(88), 0.50),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.40),
                (t(16), 0.46),
                (t(24), 0.52),
                (t(40), 0.42),
                (t(56), 0.36),
                (t(64), 0.50),
                (t(72), 0.56),
                (t(88), 0.44),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.22),
                (t(32), 0.18),
                (t(40), 0.48),
                (t(48), 0.20),
                (t(56), 0.46),
                (t(64), 0.24),
                (t(72), 0.30),
                (t(80), 0.24),
                (t(88), 0.36),
                (t(95), 0.50),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(56), 0.52),
                (t(72), 0.50),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.76),
                (t(16), 0.82),
                (t(24), 0.86),
                (t(56), 0.80),
                (t(64), 0.84),
                (t(72), 0.88),
                (t(96), 0.76),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(56), 0.50),
                (t(72), 0.52),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.70),
                (t(24), 0.78),
                (t(56), 0.72),
                (t(72), 0.82),
                (t(96), 0.68),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.42),
                (t(24), 0.50),
                (t(56), 0.44),
                (t(72), 0.54),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.52),
                (t(24), 0.56),
                (t(40), 0.50),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(88), 0.50),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(24), 0.54),
                (t(40), 0.46),
                (t(56), 0.38),
                (t(64), 0.52),
                (t(72), 0.58),
                (t(88), 0.46),
                (t(96), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(24), 0.30),
                (t(40), 0.20),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(88), 0.26),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.56),
                (t(16), 0.64),
                (t(24), 0.68),
                (t(40), 0.58),
                (t(48), 0.66),
                (t(64), 0.70),
                (t(72), 0.76),
                (t(88), 0.62),
                (t(96), 0.56),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.42),
                (t(24), 0.40),
                (t(56), 0.44),
                (t(72), 0.40),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.62),
                (t(16), 0.70),
                (t(24), 0.76),
                (t(40), 0.68),
                (t(56), 0.70),
                (t(64), 0.76),
                (t(72), 0.82),
                (t(88), 0.70),
                (t(96), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.44),
                (t(24), 0.50),
                (t(40), 0.36),
                (t(48), 0.44),
                (t(56), 0.54),
                (t(64), 0.50),
                (t(72), 0.58),
                (t(80), 0.52),
                (t(88), 0.42),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.16),
                (t(56), 0.28),
                (t(64), 0.22),
                (t(72), 0.30),
                (t(88), 0.18),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.28),
                (t(56), 0.32),
                (t(64), 0.36),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.56),
                (t(56), 0.62),
                (t(64), 0.66),
                (t(72), 0.72),
                (t(88), 0.58),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Volume { device: 4 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(40), 0.46),
                (t(56), 0.56),
                (t(64), 0.52),
                (t(72), 0.56),
                (t(88), 0.50),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.58),
                (t(24), 0.60),
                (t(56), 0.58),
                (t(72), 0.60),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.56),
                (t(16), 0.64),
                (t(24), 0.70),
                (t(40), 0.64),
                (t(56), 0.78),
                (t(64), 0.72),
                (t(72), 0.74),
                (t(88), 0.64),
                (t(96), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.44),
                (t(24), 0.48),
                (t(40), 0.40),
                (t(56), 0.62),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(80), 0.50),
                (t(88), 0.42),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.06),
                (t(16), 0.14),
                (t(24), 0.20),
                (t(40), 0.14),
                (t(56), 0.30),
                (t(64), 0.22),
                (t(72), 0.26),
                (t(88), 0.16),
                (t(96), 0.06),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(24), 0.32),
                (t(40), 0.28),
                (t(56), 0.38),
                (t(64), 0.34),
                (t(72), 0.40),
                (t(88), 0.28),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.56),
                (t(56), 0.68),
                (t(64), 0.64),
                (t(72), 0.70),
                (t(88), 0.58),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.60),
                (t(24), 0.58),
                (t(56), 0.62),
                (t(72), 0.60),
                (t(96), 0.60),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(24), 0.54),
                (t(40), 0.42),
                (t(56), 0.34),
                (t(64), 0.50),
                (t(72), 0.58),
                (t(88), 0.44),
                (t(96), 0.38),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(16), 0.38),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(56), 0.44),
                (t(64), 0.38),
                (t(72), 0.48),
                (t(88), 0.34),
                (t(96), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(40), 0.28),
                (t(56), 0.32),
                (t(64), 0.38),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(24), 0.34),
                (t(40), 0.22),
                (t(56), 0.30),
                (t(64), 0.38),
                (t(72), 0.44),
                (t(88), 0.28),
                (t(96), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(24), 0.58),
                (t(40), 0.50),
                (t(56), 0.40),
                (t(64), 0.52),
                (t(68), 0.58),
                (t(71), 0.68),
                (t(72), 0.70),
                (t(80), 0.62),
                (t(88), 0.48),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(24), 0.20),
                (t(40), 0.14),
                (t(64), 0.24),
                (t(72), 0.28),
                (t(88), 0.16),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Volume { device: 6 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.52),
                (t(40), 0.48),
                (t(56), 0.46),
                (t(64), 0.46),
                (t(71), 0.56),
                (t(72), 0.56),
                (t(88), 0.50),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 6 },
            &[
                (t(0), 0.58),
                (t(24), 0.56),
                (t(56), 0.60),
                (t(72), 0.56),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.34),
                (t(16), 0.42),
                (t(24), 0.46),
                (t(40), 0.36),
                (t(56), 0.28),
                (t(64), 0.44),
                (t(72), 0.50),
                (t(88), 0.36),
                (t(96), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(16), 0.40),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(56), 0.24),
                (t(64), 0.40),
                (t(72), 0.48),
                (t(80), 0.42),
                (t(88), 0.34),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.16),
                (t(56), 0.08),
                (t(64), 0.20),
                (t(72), 0.28),
                (t(88), 0.18),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.28),
                (t(56), 0.24),
                (t(64), 0.32),
                (t(72), 0.40),
                (t(88), 0.28),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(24), 0.62),
                (t(40), 0.56),
                (t(56), 0.50),
                (t(64), 0.60),
                (t(72), 0.70),
                (t(88), 0.58),
                (t(96), 0.48),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.78,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.70, 0.52, 0.10],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.34, 0.30],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.55,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            bass_device,
            key_device,
            string_device,
            clav_device,
            horn_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Velvet Soul",
        state,
        drums: drums_sidecar,
    }
}

/// Made to Love: a 112-bar upbeat Motown song at 124 BPM (about 3:37) in the spirit of Stevie Wonder's "I Was Made to
/// Love Her" — a bright, driving A-major arrangement with an energetic acoustic kit and tambourine/shaker, a four-to-the-
/// bar root–fifth–octave boogie bass on `PUNCH BASS`, bright piano comping and hook, syncopated clavinet, horn stabs and
/// string swells.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
fn made_to_love() -> Demo {
    const BPM: f32 = 124.0;

    // DRUMS — MOTOWN DRUMS: a bright, driving acoustic kit (`Acoustic`). Slots 0-7 are the `DEMO BANKS` sidecar: intro,
    // main groove, verse, chorus, pre-chorus lift, break, fill and turnaround. Slots 8-15 are the chorus ride, driving
    // build, peak chorus, horn-break groove, build roll, peak fill, outro and the closing crash.
    let motown_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_main = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::OpenHat, &[6, 14], &[6, 14]),
        ],
    );
    let motown_verse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::OpenHat, &[7, 15], &[7, 15]),
        ],
    );
    let motown_chorus = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 7, 8, 12, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 11]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 8, 14], &[0, 8]),
            (Drum::Snare, &[12], &[12]),
            (Drum::Rim, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::LowConga, &[3, 11], &[3, 11]),
            (Drum::Clave, &[5, 13], &[13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[4, 12, 14]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6]),
            (Drum::Shaker, &[1, 3, 5, 7], &[3, 7]),
            (Drum::HighTom, &[12, 13], &[12, 13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::LowTom, &[15], &[15]),
        ],
    );
    let motown_turn = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 10, 12], &[0, 8, 12]),
            (Drum::Snare, &[4, 12, 14], &[4, 12, 14]),
            (Drum::Clap, &[4], &[4]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::HighTom, &[13], &[13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::LowTom, &[15], &[15]),
            (Drum::OpenHat, &[7], &[7]),
        ],
    );
    let drums_sidecar = [
        motown_intro,
        motown_main,
        motown_verse,
        motown_chorus,
        motown_lift,
        motown_break,
        motown_fill,
        motown_turn,
    ];
    let motown_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_push = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 11, 15]),
            (Drum::OpenHat, &[6, 14], &[6, 14]),
        ],
    );
    let motown_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 7, 8, 11, 12, 14, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (
                Drum::Shaker,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[1, 5, 9, 13, 15],
            ),
            (Drum::OpenHat, &[14], &[14]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_feature = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Rim, &[2, 6, 10, 14], &[6, 14]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::Clave, &[3, 7, 11, 15], &[7, 15]),
            (Drum::LowConga, &[10, 14], &[10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 14, 15], &[4, 12, 15]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 3, 5, 7]),
            (Drum::HighTom, &[13, 14, 15], &[13, 14, 15]),
            (Drum::MidTom, &[12], &[12]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_peak_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[4, 12, 13, 15]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::HighTom, &[13, 14], &[13, 14]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::LowTom, &[12], &[12]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_outro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_final = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Crash, &[0], &[0]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[14, 15], &[14, 15]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
        ],
    );
    let drum_patterns = vec![
        motown_intro,
        motown_main,
        motown_verse,
        motown_chorus,
        motown_lift,
        motown_break,
        motown_fill,
        motown_turn,
        motown_ride,
        motown_push,
        motown_peak,
        motown_feature,
        motown_build_roll,
        motown_peak_fill,
        motown_outro,
        motown_final,
    ];

    // JUNIOR — MOTOWN BASS: a driving four-to-the-bar Motown boogie in A major over the verse cycle
    // A | D | A | E | F#m | D | E | A and the brighter chorus cycle A | D | E | A | F#m | D | E | A. Every pattern
    // walks eighths with on-beat root–fifth–octave accents and a chromatic or scale passing pickup into the next bar.
    // Slots 0-7 are the verse readings, slots 8-15 the chorus readings and the final A resolve on slot 15.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_patterns = vec![
        // 0 — A verse boogie with a chromatic G pickup under the root.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::E, 2, ""),
            (12, Pitch::A, 2, "a"),
            (13, Pitch::G, 2, ""),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 1 — D verse boogie with an E passing pickup.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 2, ""),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::D, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 2 — A verse answer climbing to the third.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::B, 2, ""),
            (15, Pitch::CSharp, 3, "s"),
        ]),
        // 3 — E verse boogie with a chromatic D# pickup into E.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 2, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::B, 2, ""),
            (12, Pitch::E, 2, "a"),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::E, 2, "s"),
        ]),
        // 4 — F#m verse boogie with an E pickup.
        bass(&[
            (0, Pitch::FSharp, 2, "a"),
            (2, Pitch::FSharp, 2, ""),
            (4, Pitch::CSharp, 3, "a"),
            (6, Pitch::FSharp, 2, ""),
            (8, Pitch::FSharp, 3, "a"),
            (10, Pitch::CSharp, 3, ""),
            (12, Pitch::FSharp, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::FSharp, 2, "s"),
        ]),
        // 5 — D verse boogie climbing to A and a chromatic G pickup.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 3, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 6 — E verse boogie climbing to the octave.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 3, ""),
            (8, Pitch::B, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 2, "a"),
            (14, Pitch::FSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 7 — A verse turnaround with a chromatic G pickup.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::A, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 8 — A chorus push with a sixteenth pickup.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::A, 2, ""),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 3, "a"),
            (6, Pitch::E, 2, ""),
            (8, Pitch::A, 2, "a"),
            (10, Pitch::CSharp, 3, ""),
            (12, Pitch::A, 3, "a"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 9 — D chorus boogie.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::D, 3, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::CSharp, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 10 — E chorus boogie with a chromatic D# pickup.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::B, 2, ""),
            (4, Pitch::E, 3, "a"),
            (6, Pitch::B, 2, ""),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 2, "a"),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::E, 2, "s"),
        ]),
        // 11 — A chorus walking boogie.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::B, 2, ""),
            (4, Pitch::CSharp, 3, "a"),
            (6, Pitch::D, 3, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 12 — F#m chorus boogie.
        bass(&[
            (0, Pitch::FSharp, 2, "a"),
            (2, Pitch::CSharp, 3, ""),
            (4, Pitch::FSharp, 3, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::FSharp, 2, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::CSharp, 3, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::FSharp, 2, "s"),
        ]),
        // 13 — D chorus swell with a chromatic G pickup to A.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 3, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 2, ""),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::D, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 14 — E build boogie climbing into the final chorus.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 3, ""),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 3, "a"),
            (14, Pitch::DSharp, 3, ""),
            (15, Pitch::E, 3, "s"),
        ]),
        // 15 — the final A resolve: the last note lands on the tonic.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::A, 3, ""),
            (12, Pitch::E, 2, "a"),
            (14, Pitch::GSharp, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
    ];

    // CORGY — MOTOWN: bright piano comping, stabs and hook over A | D | A | E | F#m | D | E | A (verse) and
    // A | D | E | A | F#m | D | E | A (chorus). Slots 0-7 are the verse figures; slots 8-15 the chorus figures and the
    // final held A major chord.
    let piano_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let piano_d = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let piano_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::E, 4),
    ];
    let piano_fsm = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::FSharp, 4),
    ];
    let piano_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
        (Pitch::E, 5),
    ];
    let piano_hook_a = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 4, "a"),
            (2, Pitch::CSharp, 4, ""),
            (4, Pitch::E, 4, "a"),
            (6, Pitch::CSharp, 4, ""),
            (8, Pitch::A, 4, "a"),
            (10, Pitch::B, 4, ""),
            (12, Pitch::CSharp, 5, "a"),
            (14, Pitch::A, 4, ""),
        ],
    )
    .notes_from_steps();
    let piano_chorus_hook = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 4, "a"),
            (1, Pitch::E, 4, ""),
            (2, Pitch::CSharp, 4, ""),
            (4, Pitch::A, 4, "a"),
            (6, Pitch::E, 4, ""),
            (8, Pitch::A, 5, "a"),
            (10, Pitch::GSharp, 4, ""),
            (12, Pitch::E, 4, "a"),
            (14, Pitch::CSharp, 5, ""),
        ],
    )
    .notes_from_steps();
    let piano_e_hook = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 4, "a"),
            (2, Pitch::GSharp, 4, ""),
            (4, Pitch::B, 4, "a"),
            (6, Pitch::GSharp, 4, ""),
            (8, Pitch::E, 5, "a"),
            (10, Pitch::B, 4, ""),
            (12, Pitch::GSharp, 4, "a"),
            (14, Pitch::E, 4, ""),
        ],
    )
    .notes_from_steps();
    let piano_patterns = vec![
        // 0 — A verse broken chord.
        broken_chord(&piano_a, &[0, 1, 2, 3, 4, 6, 8, 10, 12, 14], 1, 104),
        // 1 — D verse comping stabs.
        stab_chords(&piano_d, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 2 — A verse syncopated comping.
        stab_chords(&piano_a, &[0, 3, 4, 6, 8, 10, 11, 14], 2, 104),
        // 3 — E verse broken chord.
        broken_chord(&piano_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 4 — F#m verse stabs.
        stab_chords(&piano_fsm, &[0, 1, 4, 6, 8, 10, 12, 14], 1, 102),
        // 5 — D verse flowing broken chord.
        broken_chord(&piano_d, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14], 1, 104),
        // 6 — E verse stabs.
        stab_chords(&piano_e, &[0, 2, 3, 6, 8, 10, 12, 14], 2, 104),
        // 7 — A verse hook.
        piano_hook_a,
        // 8 — A chorus hook.
        piano_chorus_hook,
        // 9 — D chorus flowing broken chord.
        broken_chord(&piano_d, &[0, 1, 2, 3, 6, 8, 10, 12, 14], 1, 106),
        // 10 — E chorus stabs.
        stab_chords(&piano_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 106),
        // 11 — A chorus comping.
        stab_chords(&piano_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 12 — F#m chorus broken chord.
        broken_chord(&piano_fsm, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 13 — D chorus stabs.
        stab_chords(&piano_d, &[0, 1, 4, 6, 8, 11, 12, 14], 2, 106),
        // 14 — E chorus hook.
        piano_e_hook,
        // 15 — the final A major chord held across the bar.
        held_chord(&piano_a_final, 108),
    ];

    // CEAZY — MOTOWN CLAV: bright syncopated clavinet comping over the same A-major cycles. Slots 0-7 are the verse
    // figures; slots 8-15 the chorus pushes and the final held A chord.
    let clav_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    let clav_d = [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)];
    let clav_e = [(Pitch::E, 3), (Pitch::GSharp, 3), (Pitch::B, 3)];
    let clav_fsm = [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)];
    let clav_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let clav_patterns = vec![
        // 0 — A verse comping.
        stab_chords(&clav_a, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 1 — D verse syncopated comping.
        stab_chords(&clav_d, &[0, 1, 3, 4, 7, 8, 10, 12, 14, 15], 1, 104),
        // 2 — A verse answer.
        stab_chords(&clav_a, &[0, 3, 6, 8, 10, 11, 14], 1, 102),
        // 3 — E verse comping.
        stab_chords(&clav_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 4 — F#m verse comping.
        stab_chords(&clav_fsm, &[0, 2, 3, 6, 8, 10, 12, 14], 1, 104),
        // 5 — D verse comping.
        stab_chords(&clav_d, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 6 — E verse answer.
        stab_chords(&clav_e, &[0, 1, 4, 6, 8, 10, 12, 15], 1, 104),
        // 7 — A verse turnaround.
        stab_chords(&clav_a, &[0, 3, 4, 7, 8, 10, 12, 14, 15], 1, 106),
        // 8 — A chorus push.
        stab_chords(&clav_a, &[0, 1, 2, 4, 6, 8, 10, 12, 14, 15], 1, 106),
        // 9 — D chorus sixteenth comping.
        stab_chords(&clav_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 10 — E chorus comping.
        stab_chords(&clav_e, &[0, 1, 3, 4, 6, 8, 10, 12, 14], 1, 106),
        // 11 — A chorus comping.
        stab_chords(&clav_a, &[0, 3, 6, 8, 10, 12, 14], 2, 106),
        // 12 — F#m chorus comping.
        stab_chords(&clav_fsm, &[0, 2, 4, 6, 8, 9, 12, 14], 1, 106),
        // 13 — D chorus answer.
        stab_chords(&clav_d, &[0, 3, 4, 6, 8, 10, 12, 14], 1, 106),
        // 14 — E build.
        stab_chords(&clav_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14, 15], 1, 108),
        // 15 — the final A major chord held across the bar.
        held_chord(&clav_a_final, 106),
    ];

    // TEXZY — MOTOWN HORNS: bright horn stabs and answers. Slots 0-7 are the verse answers; slots 8-15 the chorus
    // answers, the horn-break feature and the final held A chord.
    let horn_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let horn_d = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let horn_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::E, 4),
    ];
    let horn_fsm = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::FSharp, 4),
    ];
    let horn_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
        (Pitch::CSharp, 5),
    ];
    let horn_patterns = vec![
        // 0 — A verse answer.
        stab_chords(&horn_a, &[0, 4, 8, 12], 2, 102),
        // 1 — D verse answer.
        stab_chords(&horn_d, &[2, 6, 10, 14], 2, 102),
        // 2 — A short answers.
        stab_chords(&horn_a, &[0, 6, 8, 14], 2, 102),
        // 3 — E bright stabs.
        stab_chords(&horn_e, &[0, 2, 4, 8, 10, 12], 1, 104),
        // 4 — F#m verse swells.
        stab_chords(&horn_fsm, &[0, 4, 8, 12], 2, 102),
        // 5 — D verse answers.
        stab_chords(&horn_d, &[0, 3, 8, 11, 14], 1, 102),
        // 6 — E verse answers.
        stab_chords(&horn_e, &[0, 4, 6, 8, 12, 14], 2, 104),
        // 7 — A verse turnaround.
        stab_chords(&horn_a, &[0, 2, 4, 8, 10, 12, 14], 1, 104),
        // 8 — A chorus stabs.
        stab_chords(&horn_a, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 108),
        // 9 — D chorus answers.
        stab_chords(&horn_d, &[0, 2, 4, 8, 10, 12], 2, 108),
        // 10 — E chorus answers.
        stab_chords(&horn_e, &[0, 4, 6, 8, 10, 12, 14], 1, 108),
        // 11 — A chorus answer.
        stab_chords(&horn_a, &[0, 4, 6, 8, 10, 12], 2, 108),
        // 12 — F#m chorus answer.
        stab_chords(&horn_fsm, &[0, 3, 6, 8, 10, 12, 14], 1, 108),
        // 13 — D chorus answer.
        stab_chords(&horn_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 14 — E build swells.
        stab_chords(&horn_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14], 2, 108),
        // 15 — the final A major horn chord held across the bar.
        held_chord(&horn_a_final, 110),
    ];

    // JUNIOR — MOTOWN STRINGS: brighter string beds, swells and answers. Slots 0-7 hold the verse figures; slots 8-15
    // are the chorus, horn-break feature and the final held A chord.
    let string_a = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
    ];
    let string_d = [
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
    ];
    let string_e = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
    ];
    let string_fsm = [
        (Pitch::FSharp, 2),
        (Pitch::CSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let string_a_final = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let string_patterns = vec![
        // 0 — A verse swell.
        stab_chords(&string_a, &[0, 4, 8, 12], 4, 100),
        // 1 — D verse swell.
        stab_chords(&string_d, &[0, 4, 8, 12], 4, 100),
        // 2 — A verse two-entry swell.
        stab_chords(&string_a, &[0, 2, 4, 8, 10, 12], 2, 100),
        // 3 — E verse swell.
        stab_chords(&string_e, &[0, 4, 8, 12], 4, 100),
        // 4 — F#m verse swell.
        stab_chords(&string_fsm, &[0, 2, 4, 8, 10, 12], 2, 100),
        // 5 — D verse color.
        stab_chords(&string_d, &[0, 2, 6, 8, 10, 14], 2, 100),
        // 6 — E verse color.
        stab_chords(&string_e, &[0, 3, 6, 8, 11, 14], 2, 100),
        // 7 — A verse swell.
        stab_chords(&string_a, &[0, 4, 6, 8, 12, 14], 2, 102),
        // 8 — A chorus swell.
        stab_chords(&string_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 9 — D chorus swell.
        stab_chords(&string_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 10 — E chorus swell.
        stab_chords(&string_e, &[0, 2, 4, 8, 10, 12], 2, 104),
        // 11 — A chorus swell.
        stab_chords(&string_a, &[0, 3, 4, 6, 8, 10, 12, 14], 2, 104),
        // 12 — F#m chorus swell.
        stab_chords(&string_fsm, &[0, 3, 6, 8, 10, 12, 14], 2, 104),
        // 13 — D chorus answer.
        stab_chords(&string_d, &[0, 1, 4, 6, 8, 10, 12, 14], 2, 104),
        // 14 — E build swell.
        stab_chords(&string_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14], 2, 106),
        // 15 — the final A major string chord held across the bar.
        held_chord(&string_a_final, 108),
    ];

    // The 112-bar form, section by section: Intro 0-7, Verse 1 8-23, Pre-chorus 24-31, Chorus 1 32-47, Verse 2 48-63,
    // Chorus 2 64-79, Instrumental/Horn Break 80-87 (8), Build 88-95 (8) and Final Chorus 96-111 (16, resolving on
    // A in bar 111). Every eight-bar cycle follows A | D | A | E | F#m | D | E | A in the verse and
    // A | D | E | A | F#m | D | E | A in the chorus.
    let shape_v = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_h = [8, 9, 10, 11, 12, 13, 14, 11];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 112, "Made to Love's form is 112 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(run(&[0, 0, 1, 1, 2, 2, 6, 7])); // Intro 0-7
    drum_segments.extend(cycle(&[2, 2, 3, 3, 4, 4, 2, 6], 2)); // Verse 1 8-23
    drum_segments.extend(run(&[8, 8, 9, 9, 12, 12, 6, 7])); // Pre-chorus 24-31
    drum_segments.extend(cycle(&[3, 10, 11, 12, 3, 10, 11, 7], 2)); // Chorus 1 32-47
    drum_segments.extend(cycle(&[2, 2, 4, 4, 3, 3, 2, 6], 2)); // Verse 2 48-63
    drum_segments.extend(cycle(&[3, 10, 11, 12, 3, 10, 11, 7], 2)); // Chorus 2 64-79
    drum_segments.extend(run(&[5, 5, 11, 11, 9, 9, 6, 13])); // Horn Break 80-87
    drum_segments.extend(run(&[9, 9, 9, 12, 12, 13, 6, 7])); // Build 88-95
    drum_segments.extend(run(&[
        3, 10, 11, 12, 3, 10, 11, 7, 10, 10, 11, 11, 10, 13, 14, 15,
    ])); // Final Chorus 96-111
    let drum_form = build_form(&drum_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend(run(&[0, 1, 2, 3, 0, 1, 2, 7])); // Intro 0-7
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    bass_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    bass_segments.extend(run(&[8, 9, 12, 13, 14, 14, 7, 7])); // Horn Break 80-87
    bass_segments.extend(run(&shape_h)); // Build 88-95
    bass_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let bass_form = build_form(&bass_segments);

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend(run(&shape_v)); // Intro 0-7
    piano_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    piano_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    piano_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    piano_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    piano_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    piano_segments.extend([(None, 2)]); // Horn Break 80-81: feature opens
    piano_segments.extend(run(&[0, 1, 4, 5, 6, 7])); // Horn Break 82-87: piano returns
    piano_segments.extend(run(&shape_h)); // Build 88-95
    piano_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let piano_form = build_form(&piano_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(run(&shape_v)); // Intro 0-7
    string_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    string_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    string_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    string_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    string_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    string_segments.extend(run(&shape_h)); // Horn Break 80-87
    string_segments.extend(run(&shape_h)); // Build 88-95
    string_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let string_form = build_form(&string_segments);

    let mut clav_segments: Vec<(Option<usize>, usize)> = Vec::new();
    clav_segments.extend([(None, 4)]); // Intro 0-3: clavinet waits
    clav_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    clav_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    clav_segments.extend([(None, 8)]); // Horn Break 80-87: clavinet steps out
    clav_segments.extend(run(&shape_h)); // Build 88-95
    clav_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let clav_form = build_form(&clav_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.extend([(None, 8)]); // Intro 0-7: horns wait
    horn_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    horn_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    horn_segments.extend([(None, 8)]); // Verse 2 48-55: horns wait
    horn_segments.extend(run(&shape_v)); // Verse 2 56-63: answers return
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    horn_segments.extend(run(&shape_h)); // Horn Break 80-87
    horn_segments.extend(run(&shape_h)); // Build 88-95
    horn_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let horn_form = build_form(&horn_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &piano_form);
    place_form(&mut arrangement, 4, &clav_form);
    place_form(&mut arrangement, 5, &horn_form);
    place_form(&mut arrangement, 6, &string_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a warm room; the bass is compressed, driven
    // and dry in the centre; the piano runs chorus into the rack reverb; the clavinet runs a phaser into the room; the
    // horns run chorus into reverb and delay; the strings run chorus into the reverb. Rack reverb slot 0, a subtle
    // eighth-note delay in slot 1 and a bright Motown EQ sit under a master below unity.
    let mut drum_device = saved_device(
        1,
        DeviceKind::Drums,
        "MOTOWN DRUMS",
        bank_of(&drum_patterns),
        0.74,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.58, 0.52, 0.44],
            [true, false],
        ),
        0.82,
        [0.24, 0.0],
    );
    drum_device.mix.pan = 0.0;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (24, 0.62), (48, 0.44), (72, 0.66), (95, 0.48)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Junior,
        "MOTOWN BASS",
        bank_of(&bass_patterns),
        0.76,
    );
    bass_device.junior.patch = Some("PUNCH BASS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.76,
        [0.0, 0.0],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.26, 0.72, 0.14],
        [false, false],
    );
    bass_mix.sends[1] = 0.52;
    bass_mix.pan = 0.0;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.44), (95, 0.58)],
        )],
    }];

    let mut piano_device = saved_device(
        3,
        DeviceKind::Corgy,
        "MOTOWN",
        bank_of(&piano_patterns),
        0.60,
    );
    piano_device.corgy.patch = Some("MOTOWN".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.46, 0.64],
            [false, false],
        ),
        0.72,
        [0.42, 0.0],
    );
    piano_device.mix.pan = -0.14;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.32), (32, 0.54), (64, 0.40), (95, 0.58)],
        )],
    }];

    let mut clav_device = saved_device(
        4,
        DeviceKind::Ceazy,
        "MOTOWN CLAV",
        bank_of(&clav_patterns),
        0.52,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.32, 0.50, 0.25],
            [false, false],
        ),
        0.48,
        [0.34, 0.0],
    );
    clav_device.mix.pan = 0.12;
    clav_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (95, 0.56)],
        )],
    }];

    let mut horn_device = saved_device(
        5,
        DeviceKind::Texzy,
        "MOTOWN HORNS",
        bank_of(&horn_patterns),
        0.50,
    );
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.58;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.50, 0.64],
            [false, false],
        ),
        0.42,
        [0.38, 0.20],
    );
    horn_device.mix.pan = -0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut string_device = saved_device(
        6,
        DeviceKind::Junior,
        "MOTOWN STRINGS",
        bank_of(&string_patterns),
        0.52,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.44, 0.66],
            [false, false],
        ),
        0.66,
        [0.50, 0.0],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(8), 0.84),
                (t(24), 0.86),
                (t(32), 0.93),
                (t(40), 0.90),
                (t(48), 0.84),
                (t(56), 0.86),
                (t(64), 0.90),
                (t(80), 0.86),
                (t(88), 0.90),
                (t(96), 0.95),
                (t(104), 0.92),
                (t(112), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.60),
                (t(32), 0.66),
                (t(40), 0.60),
                (t(48), 0.54),
                (t(56), 0.60),
                (t(64), 0.66),
                (t(72), 0.62),
                (t(80), 0.70),
                (t(88), 0.66),
                (t(96), 0.76),
                (t(104), 0.66),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.46),
                (t(24), 0.42),
                (t(32), 0.36),
                (t(48), 0.46),
                (t(64), 0.38),
                (t(80), 0.32),
                (t(96), 0.28),
                (t(104), 0.42),
                (t(112), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(32), 0.44),
                (t(48), 0.36),
                (t(64), 0.42),
                (t(72), 0.48),
                (t(80), 0.40),
                (t(88), 0.48),
                (t(96), 0.58),
                (t(104), 0.46),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.60),
                (t(48), 0.52),
                (t(64), 0.58),
                (t(80), 0.50),
                (t(88), 0.58),
                (t(96), 0.68),
                (t(112), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.56),
                (t(48), 0.52),
                (t(64), 0.56),
                (t(80), 0.50),
                (t(96), 0.58),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(24), 0.50),
                (t(32), 0.56),
                (t(48), 0.42),
                (t(64), 0.52),
                (t(80), 0.40),
                (t(96), 0.58),
                (t(104), 0.50),
                (t(112), 0.38),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.20),
                (t(32), 0.24),
                (t(48), 0.46),
                (t(64), 0.22),
                (t(80), 0.48),
                (t(88), 0.30),
                (t(96), 0.34),
                (t(104), 0.44),
                (t(112), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.50),
                (t(32), 0.48),
                (t(64), 0.52),
                (t(96), 0.50),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.78),
                (t(24), 0.84),
                (t(32), 0.88),
                (t(48), 0.82),
                (t(64), 0.88),
                (t(80), 0.78),
                (t(88), 0.84),
                (t(96), 0.90),
                (t(112), 0.78),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.48),
                (t(32), 0.50),
                (t(64), 0.50),
                (t(96), 0.52),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.72),
                (t(32), 0.78),
                (t(48), 0.74),
                (t(64), 0.80),
                (t(96), 0.84),
                (t(112), 0.72),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.44),
                (t(32), 0.50),
                (t(48), 0.46),
                (t(64), 0.52),
                (t(96), 0.56),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.52),
                (t(32), 0.56),
                (t(48), 0.50),
                (t(64), 0.56),
                (t(80), 0.50),
                (t(96), 0.58),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(32), 0.52),
                (t(48), 0.42),
                (t(64), 0.54),
                (t(80), 0.40),
                (t(96), 0.58),
                (t(112), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.30),
                (t(48), 0.20),
                (t(64), 0.30),
                (t(80), 0.22),
                (t(96), 0.36),
                (t(104), 0.28),
                (t(112), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.56),
                (t(16), 0.64),
                (t(32), 0.68),
                (t(48), 0.58),
                (t(64), 0.66),
                (t(80), 0.58),
                (t(96), 0.76),
                (t(104), 0.66),
                (t(112), 0.56),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.42),
                (t(32), 0.40),
                (t(64), 0.40),
                (t(96), 0.40),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.64),
                (t(24), 0.72),
                (t(32), 0.76),
                (t(48), 0.68),
                (t(64), 0.76),
                (t(80), 0.66),
                (t(88), 0.72),
                (t(96), 0.82),
                (t(112), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.54),
                (t(48), 0.38),
                (t(64), 0.52),
                (t(80), 0.36),
                (t(88), 0.44),
                (t(96), 0.56),
                (t(104), 0.46),
                (t(112), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.26),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.64),
                (t(48), 0.54),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.62),
                (t(32), 0.60),
                (t(64), 0.60),
                (t(96), 0.60),
                (t(112), 0.62),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.42),
                (t(32), 0.50),
                (t(48), 0.46),
                (t(64), 0.50),
                (t(80), 0.46),
                (t(96), 0.60),
                (t(112), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.26),
                (t(16), 0.32),
                (t(32), 0.38),
                (t(48), 0.28),
                (t(64), 0.38),
                (t(80), 0.26),
                (t(96), 0.44),
                (t(112), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.36),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.24),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.34),
                (t(80), 0.22),
                (t(96), 0.42),
                (t(112), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.46),
                (t(8), 0.52),
                (t(24), 0.58),
                (t(32), 0.64),
                (t(48), 0.54),
                (t(64), 0.60),
                (t(80), 0.62),
                (t(88), 0.60),
                (t(95), 0.72),
                (t(96), 0.68),
                (t(112), 0.42),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(24), 0.20),
                (t(48), 0.14),
                (t(64), 0.24),
                (t(80), 0.28),
                (t(96), 0.26),
                (t(112), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Volume { device: 5 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(64), 0.46),
                (t(80), 0.52),
                (t(88), 0.46),
                (t(95), 0.56),
                (t(96), 0.48),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.58),
                (t(32), 0.56),
                (t(64), 0.56),
                (t(96), 0.56),
                (t(112), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.34),
                (t(32), 0.42),
                (t(48), 0.38),
                (t(64), 0.42),
                (t(80), 0.38),
                (t(96), 0.50),
                (t(112), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.26),
                (t(16), 0.34),
                (t(32), 0.40),
                (t(48), 0.32),
                (t(64), 0.40),
                (t(80), 0.32),
                (t(96), 0.46),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.08),
                (t(32), 0.18),
                (t(48), 0.14),
                (t(64), 0.18),
                (t(80), 0.12),
                (t(96), 0.26),
                (t(112), 0.08),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.36),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(80), 0.26),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.62),
                (t(48), 0.52),
                (t(64), 0.60),
                (t(80), 0.50),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Volume { device: 6 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(64), 0.46),
                (t(80), 0.54),
                (t(88), 0.48),
                (t(96), 0.50),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 6 },
            &[
                (t(0), 0.58),
                (t(32), 0.60),
                (t(64), 0.60),
                (t(96), 0.60),
                (t(112), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.58),
                (t(24), 0.66),
                (t(32), 0.72),
                (t(48), 0.62),
                (t(64), 0.70),
                (t(80), 0.68),
                (t(88), 0.72),
                (t(96), 0.78),
                (t(112), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.30),
                (t(16), 0.38),
                (t(24), 0.42),
                (t(32), 0.46),
                (t(48), 0.36),
                (t(64), 0.44),
                (t(80), 0.40),
                (t(96), 0.52),
                (t(104), 0.44),
                (t(112), 0.32),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.28),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.62),
                (t(48), 0.52),
                (t(64), 0.60),
                (t(80), 0.54),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.76,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.68, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.34, 0.30],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.48,
        eq_mid: 0.50,
        eq_high: 0.60,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            bass_device,
            piano_device,
            clav_device,
            horn_device,
            string_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Made to Love",
        state,
        drums: drums_sidecar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Rack;
    use crate::persist::SavedDevice;
    use acid_core::bank::TOTAL_PATTERNS;
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, step_midi};
    use acid_core::timing::{MAX_BPM, MIN_BPM};

    /// Every demo's eight patterns, by slot.
    fn bank(demo: &Demo) -> Vec<Pattern> {
        (0..8)
            .map(|slot| *demo.state.devices[0].bank.get(slot))
            .collect()
    }

    /// How many drum voices `step` strikes.
    fn struck(step: &Step) -> usize {
        Drum::ALL.iter().filter(|drum| step.is_hit(**drum)).count()
    }

    /// Whether a bank pattern has at least one sound the machine of `kind` can play.
    fn pattern_audible(kind: DeviceKind, pattern: &Pattern) -> bool {
        match kind {
            DeviceKind::Acid | DeviceKind::Sampler => {
                pattern.iter().any(|step| step.on && step.audible())
            }
            DeviceKind::Drums => pattern.iter().any(|step| struck(step) > 0),
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => pattern.notes().any(Note::audible),
        }
    }

    #[test]
    fn there_are_sixteen_demos_in_order_and_no_two_share_a_name() {
        let demos = songs();
        assert_eq!(demos.len(), 16);
        let names: Vec<&str> = demos.iter().map(|demo| demo.name).collect();
        assert_eq!(
            names,
            vec![
                "Slow Acid",
                "Hard Techno Acid",
                "Blues",
                "Rock",
                "Funk",
                "Acid Jazz",
                "Fast Acid",
                "Feeling Love",
                "Stay",
                "Bookem",
                "Tabla Trance",
                "Italo Rave",
                "Canon in D",
                "Bristol Rain",
                "Velvet Soul",
                "Made to Love",
            ]
        );
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 16, "two demos share a name");
    }

    #[test]
    fn every_demo_plays_something_the_engine_can_reach() {
        for demo in songs() {
            let kind = DeviceKind::from_name(&demo.state.devices[0].kind).expect("a known kind");
            let patterns = bank(&demo);
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} A{} is empty",
                    demo.name,
                    slot + 1
                );
                // Step machines are read on their steps and roll faces on their notes: both must stay inside the
                // instrument's range, whichever half this first device plays.
                for step in pattern.steps.iter().filter(|step| step.on) {
                    let midi = step_midi(step.pitch, step.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} A{} plays MIDI {midi}, outside the instrument",
                        demo.name,
                        slot + 1
                    );
                }
                for note in pattern.notes() {
                    let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} A{} plays MIDI {midi}, outside the instrument",
                        demo.name,
                        slot + 1
                    );
                }
            }
            // The genre lives in the performance as much as the notes: a bank with no accent sounds like a test tone.
            let accented = patterns.iter().any(|pattern| {
                pattern
                    .steps
                    .iter()
                    .any(|step| step.on && (step.accent || step.accents != 0))
                    || pattern.notes().any(|note| note.accent)
            });
            assert!(accented, "{} has no accent anywhere", demo.name);
        }
    }

    #[test]
    fn a_demos_eight_variations_are_all_different() {
        for demo in songs() {
            let patterns = bank(&demo);
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} has two identical patterns in its bank",
                        demo.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_demo_is_a_line_and_a_drum_bank() {
        let firsts: Vec<Pattern> = songs()
            .iter()
            .map(|demo| *demo.state.devices[0].bank.get(0))
            .collect();
        for (a, first) in firsts.iter().enumerate() {
            for second in firsts.iter().skip(a + 1) {
                assert_ne!(first, second, "two demos start from the same phrase");
            }
        }
    }

    #[test]
    fn every_demo_patch_is_inside_the_engine_and_its_own() {
        let demos = songs();
        for demo in &demos {
            let state = &demo.state;
            assert!(
                (MIN_BPM..=MAX_BPM).contains(&state.bpm),
                "{} is out of tempo",
                demo.name
            );
            assert!(
                (0.0..=1.0).contains(&state.devices[0].swing),
                "{} swings out of range",
                demo.name
            );
            assert!(
                state.devices[0].knobs.waveform <= 3,
                "{} names a wave that is not there",
                demo.name
            );
            assert!((0.0..=1.0).contains(&state.devices[0].knobs.resonance));
            assert_eq!(state.song, None, "{} claims a file", demo.name);
        }
        // Two demos on the same patch would make the genre list a lie.
        for (a, first) in demos.iter().enumerate() {
            for second in demos.iter().skip(a + 1) {
                assert_ne!(
                    (first.state.devices[0].knobs, first.state.bpm),
                    (second.state.devices[0].knobs, second.state.bpm),
                    "{} and {} play the same patch",
                    first.name,
                    second.name
                );
            }
        }
    }

    #[test]
    fn a_first_run_opens_on_the_single_machine_starter_under_a_new_name() {
        let seeded = seed();
        assert_eq!(seeded.song.as_deref(), Some(NEW_SONG));
        let mut expected = crate::persist::new_song();
        expected.song = Some(NEW_SONG.to_string());
        assert_eq!(
            seeded, expected,
            "the seed is the single-303 starter, not a full demo rack"
        );
        assert_eq!(seeded.devices.len(), 1, "first run opens on one machine");
        assert_eq!(
            seeded.devices[0].bank.get(0),
            expected.devices[0].bank.get(0),
            "the starter line plays on load"
        );
    }

    #[test]
    fn the_nine_newer_songs_are_full_racks() {
        let demos = songs();
        assert_eq!(demos.len(), 16, "the sixteen demos");
        assert_eq!(demos[7].name, "Feeling Love");
        assert!(demos[7].is_full_song());
        assert_eq!(demos[8].name, "Stay");
        assert!(demos[8].is_full_song());
        assert_eq!(demos[9].name, "Bookem");
        assert!(demos[9].is_full_song());
        assert_eq!(demos[10].name, "Tabla Trance");
        assert!(demos[10].is_full_song());
        assert_eq!(demos[11].name, "Italo Rave");
        assert!(demos[11].is_full_song());
        assert_eq!(demos[12].name, "Canon in D");
        assert!(demos[12].is_full_song());
        assert_eq!(demos[13].name, "Bristol Rain");
        assert!(demos[13].is_full_song());
        assert_eq!(demos[14].name, "Velvet Soul");
        assert!(demos[14].is_full_song());
        assert_eq!(demos[15].name, "Made to Love");
        assert!(demos[15].is_full_song());
        // A state with a timeline track is a full song even before Feeling Love exists.
        let mut state = SavedState::default();
        state
            .arrangement
            .tracks
            .push(crate::arrangement::TrackArrangement {
                device: 1,
                ..Default::default()
            });
        let demo = Demo {
            name: "Synthetic full song",
            state,
            drums: std::array::from_fn(|_| Pattern::empty()),
        };
        assert!(demo.is_full_song());
    }

    #[test]
    fn slow_acid_is_a_five_machine_acid_song_at_118_bpm() {
        let demo = &songs()[0];
        assert_eq!(demo.name, "Slow Acid");
        assert_eq!(demo.state.bpm, 118.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 260.3).abs() < 0.2,
            "128 bars at 118 BPM is about 4:20, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "SLOW ACID", None, None),
            (DeviceKind::Acid, "ACID ECHO", None, None),
            (DeviceKind::Junior, "AMBIENT PAD", None, Some("ROUND PAD")),
            (DeviceKind::Corgy, "ELECTRIC KEYS", None, Some("RHODES EP")),
            (DeviceKind::Drums, "SLOW DRUMS", Some("909"), None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} keeps the song's straight feel",
                index + 1
            );
            match kind {
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                _ => unreachable!("Slow Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]),
            "device 1 keeps the original Slow Acid patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        assert_eq!(demo.state.devices[1].knobs.waveform, 1);
        assert_eq!(demo.state.devices[1].knobs.tuning, 0.5);
        assert_ne!(
            demo.state.devices[0].knobs, demo.state.devices[1].knobs,
            "the second 303 has its own patch"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
        assert_eq!(
            demo.drums,
            drum_variations(slow_acid_drums().0, slow_acid_drums().1),
            "the temporary drum side carries the original eight Slow Acid grooves"
        );
    }

    #[test]
    fn slow_acid_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[0];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = slow_acid_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Slow Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = slow_acid_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Slow Acid drums A{} is the original groove variation",
                slot + 1
            );
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
    }

    #[test]
    fn slow_acid_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[0];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Slow Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 128-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        // Every bar carries every lane: no arranged bar is empty on any machine.
        for bar in 0..128u32 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each of the eleven sections.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 0),
            (48, 11),
            (56, 8),
            (64, 1),
            (80, 11),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 48-55 stays on the kick/half-time/sparse break textures, and the build 56-63 uses lifts
        // and rolls, so neither run is silent.
        for bar in 48..56u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 10 | 11 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 8 | 9 | 12 | 13),
                "build bar {bar} plays slot {slot}, not a lift or roll"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "build bar {bar} is silent"
            );
        }

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn slow_acid_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[0];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let am9 = chord_set(&[Pitch::A, Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let progression = [am9, fmaj7, dm9, em7];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..128u32 {
            let expected = if bar >= 126 {
                am9
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![am9, fmaj7, dm9, em7];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Am9, Fmaj7, Dm9 and Em7"
        );
        for bar in 126..128 {
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(am9),
                    "device {device} bar {bar} must resolve to Am9"
                );
            }
        }
    }

    #[test]
    fn slow_acid_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[0];
        let end_tick = 128 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Slow Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Slow Acid is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Slow Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Slow Acid has clip envelopes");
    }

    #[test]
    fn slow_acid_effects_are_on_and_fed() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "SLOW ACID"), (1, "ACID ECHO")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let keys = &devices[3].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0);
        let drums = &devices[4].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn slow_acid_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert_eq!(devices[2].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let keys = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "RHODES EP");
        assert_eq!(devices[3].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: keys.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn hard_techno_is_a_six_machine_techno_song_at_142_bpm() {
        let demo = &songs()[1];
        assert_eq!(demo.name, "Hard Techno Acid");
        assert_eq!(demo.state.bpm, 142.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.3).abs() < 0.2,
            "128 bars at 142 BPM is about 3:36, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "HARD ACID", None, None),
            (DeviceKind::Acid, "ACID SCREAM", None, None),
            (DeviceKind::Drums, "TECHNO DRUMS", Some("909"), None),
            (DeviceKind::Ceazy, "DARK ORGAN", None, Some("FULL ORGAN")),
            (DeviceKind::Junior, "DARK PAD", None, Some("DARK CHOIR")),
            (DeviceKind::Texzy, "SUB BASS", None, Some("SUB BASS")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} keeps the song's straight feel",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy => {
                    assert_eq!(device.texzy.patch.as_deref(), voice);
                    assert_eq!(
                        device.texzy.algo, 7,
                        "SUB BASS keeps its native ALGO 8, stored 0-based as 7"
                    );
                }
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Corgy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Hard Techno Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]),
            "device 1 keeps the original Hard Techno Acid patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        assert_eq!(demo.state.devices[1].knobs.waveform, 1);
        assert_eq!(demo.state.devices[1].knobs.tuning, 0.5);
        assert_ne!(
            demo.state.devices[0].knobs, demo.state.devices[1].knobs,
            "the second 303 has its own patch"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(
            demo.drums,
            drum_variations(hard_techno_drums().0, hard_techno_drums().1),
            "the temporary drum side carries the original eight Hard Techno Acid grooves"
        );
    }

    #[test]
    fn hard_techno_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[1];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = hard_techno_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Hard Techno Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = hard_techno_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Hard Techno Acid drums A{} is the original groove variation",
                slot + 1
            );
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
    }

    #[test]
    fn hard_techno_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[1];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Hard Techno Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 128-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Hard Techno Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        // Section starts: the drums mark each of the ten sections.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 1),
            (48, 2),
            (56, 14),
            (64, 1),
            (80, 0),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }

        // The huge breakdown 48-63 strips to kick/rim and a long snare roll with no crash, no acid, and the
        // sub bass held across it.
        for bar in 48..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 2 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                !pattern.iter().any(|step| step.is_hit(Drum::Crash)),
                "breakdown bar {bar} has a crash"
            );
            assert!(
                pattern
                    .iter()
                    .any(|step| step.is_hit(Drum::Kick) || step.is_hit(Drum::Rim)),
                "breakdown bar {bar} has no kick/rim texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "breakdown bar {bar} has no sub bass"
            );
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_none()
                    && demo.state.arrangement.placement_at(2, bar).is_none(),
                "breakdown bar {bar} still carries an acid"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert_eq!(
                slot, 14,
                "late breakdown bar {bar} plays the long breakdown snare roll"
            );
            assert!(
                pattern.iter().any(|step| step.is_hit(Drum::Snare)),
                "late breakdown bar {bar} has no snare roll"
            );
        }

        // Drop 2 (64-79) is the massive return: every one of the six machines placed, a crash at 64 and a
        // snare roll ending at 79.
        for bar in 64..80u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "massive return bar {bar} is missing lane {device}"
                );
            }
        }
        let (crash_slot, crash_pattern) = slot_at(3, 64);
        assert_eq!(crash_slot, 1, "the massive return opens on the crash slot");
        assert!(
            crash_pattern.iter().any(|step| step.is_hit(Drum::Crash)),
            "the massive return bar 64 has no crash"
        );

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(3, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn hard_techno_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[1];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let cmaj7 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let progression = [em7, fmaj7, cmaj7, dm9];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Hard Techno Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..128u32 {
            let expected = if bar >= 126 {
                em7
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![em7, fmaj7, cmaj7, dm9];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Em7, Fmaj7, Cmaj7 and Dm9"
        );
        for bar in 126..128 {
            for device in [4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(em7),
                    "device {device} bar {bar} must resolve to Em7"
                );
            }
        }
    }

    #[test]
    fn hard_techno_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[1];
        let end_tick = 128 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Hard Techno Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Hard Techno Acid is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "rack lane {target:?} is too narrow for the breakdown sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Hard Techno Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Hard Techno Acid has clip envelopes");
    }

    #[test]
    fn hard_techno_effects_are_on_and_fed() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "HARD ACID"), (1, "ACID SCREAM")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let drums = &devices[2].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert_eq!(drums.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drums.slots[1].routing), Routing::Insert);
        assert!(drums.slots[1].on && drums.sends[1] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the reverb");
        let organ = &devices[3].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        let pad = &devices[4].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let sub = &devices[5].mix;
        assert_eq!(sub.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(sub.slots[0].routing), Routing::Insert);
        assert!(sub.slots[0].on && sub.sends[0] > 0.0);
        assert_eq!(sub.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(sub.slots[1].routing), Routing::Insert);
        assert!(sub.slots[1].on && sub.sends[1] > 0.0 && sub.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn hard_techno_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        let organ = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "FULL ORGAN");
        assert_eq!(devices[3].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        let pad = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "DARK CHOIR");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let sub = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(sub, "SUB BASS");
        assert_eq!(devices[5].texzy.bank, "texzy");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: sub.to_string(),
            },
            &[],
        ));
        let native = crate::texzy_patches::takka_voice("SUB BASS").expect("a built-in TEXZY voice");
        assert_eq!(devices[5].texzy.algo, native.algorithm);
        assert_eq!(devices[5].texzy.algo, 7);
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn feeling_love_is_a_five_machine_full_length_song() {
        let demo = &songs()[7];
        assert_eq!(demo.name, "Feeling Love");
        assert_eq!(demo.state.bpm, 126.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 304.8).abs() < 0.2,
            "160 bars at 126 BPM is about 5:05, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "BASS PULSE", None),
            (DeviceKind::Drums, "DISCO DRUMS", Some("909")),
            (DeviceKind::Junior, "STRING PAD", None),
            (DeviceKind::Texzy, "GLASS ARP", None),
            (DeviceKind::Ceazy, "ORGAN STAB", None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn feeling_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[7];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let drum_device = &demo.state.devices[1];
        for slot in 0..8 {
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
    }

    #[test]
    fn feeling_love_arrangement_uses_linked_audible_bank_slots() {
        let demo = &songs()[7];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Feeling Love uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 160-bar form must have a placement sounding"
        );

        // Breakdown 1 is the drums' kick-only bar: no other voice is struck on bars 64-71.
        for bar in 64..72 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the first breakdown");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| {
                    Drum::ALL
                        .iter()
                        .all(|drum| *drum == Drum::Kick || !step.is_hit(*drum))
                }),
                "bar {bar} of the first breakdown has a drum voice besides the kick"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
        }

        // Breakdown 2 drops the kick entirely, while the Chorus 2 drop has all five lanes and the full kit.
        for bar in 96..104 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the second breakdown sparsely");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the second breakdown still has a kick"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "bar {bar} of the second breakdown is silent"
            );
        }
        for bar in 80..96 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of bar {bar} of the drop"
                );
            }
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the drop");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().any(|step| {
                    Drum::ALL
                        .iter()
                        .any(|drum| *drum != Drum::Kick && step.is_hit(*drum))
                }),
                "bar {bar} of the drop has only a kick"
            );
        }

        // The final bar holds a C-minor-7 chord in the string pad and ends on the crash drum groove.
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(3, 159)
            .expect("strings hold the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let strings = *demo.state.devices[2].bank.get(PatternBank::index_of(id));
        let notes: Vec<&Note> = strings.notes().collect();
        assert!(!notes.is_empty(), "the final string chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final string chord is not held across the bar"
        );
        assert!(
            notes.iter().all(|note| matches!(
                note.pitch,
                Pitch::C | Pitch::DSharp | Pitch::G | Pitch::ASharp
            )),
            "the final string chord is not C minor 7"
        );
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(2, 159)
            .expect("drums close the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let drums = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn feeling_love_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[7];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let cm7 = chord_set(&[Pitch::C, Pitch::DSharp, Pitch::G, Pitch::ASharp]);
        let fm7 = chord_set(&[Pitch::F, Pitch::GSharp, Pitch::C, Pitch::DSharp]);
        let bb7 = chord_set(&[Pitch::ASharp, Pitch::D, Pitch::F, Pitch::GSharp]);
        let eb = chord_set(&[Pitch::DSharp, Pitch::G, Pitch::ASharp, Pitch::D]);
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Feeling Love uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..160u32 {
            let (Some(strings), Some(arp), Some(organ)) =
                (placed(3, bar), placed(4, bar), placed(5, bar))
            else {
                continue;
            };
            assert_eq!(
                strings, arp,
                "bar {bar}: strings and arp disagree on the chord"
            );
            assert_eq!(
                strings, organ,
                "bar {bar}: strings and organ disagree on the chord"
            );
            if !seen.contains(&strings) {
                seen.push(strings);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![cm7, fm7, bb7, eb];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Cm7, Fm7, Bb7 and Eb"
        );
        for bar in 158..160 {
            for device in [3, 4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(cm7),
                    "device {device} bar {bar} must resolve to Cm7"
                );
            }
        }
    }

    #[test]
    fn feeling_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[7];
        let end_tick = 160 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Feeling Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Feeling Love is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Feeling Love is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 2 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Feeling Love has clip envelopes");
    }

    #[test]
    fn feeling_love_effects_are_on_and_fed() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let drive = &devices[0].mix;
        assert_eq!(drive.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drive.slots[0].routing), Routing::Insert);
        assert!(drive.slots[0].on && drive.sends[0] > 0.0);
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let strings = &devices[2].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0 && strings.global_sends[0] > 0.0);
        let arp = &devices[3].mix;
        assert_eq!(arp.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(arp.slots[0].routing), Routing::Send);
        assert!(arp.slots[0].on && arp.sends[0] > 0.0);
        assert!(arp.global_sends[0] > 0.0 && arp.global_sends[1] > 0.0);
        let organ = &devices[4].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn feeling_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let arp = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: arp.to_string(),
            },
            &[],
        ));
        let organ = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn stay_is_a_five_machine_full_song_at_104_bpm() {
        let demo = &songs()[8];
        assert_eq!(demo.name, "Stay");
        assert_eq!(demo.state.bpm, 104.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 221.5).abs() < 0.3,
            "96 bars at 104 BPM is about 3:42, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Junior, "FUNK BASS", None, Some("FUNK BASS")),
            (DeviceKind::Drums, "FUNKY DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Corgy, "RHODES", None, Some("RHODES EP")),
            (DeviceKind::Texzy, "HORN SECTION", None, Some("HORN FM")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn stay_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[8];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let drum_device = &demo.state.devices[1];
        for slot in 0..8 {
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
    }

    #[test]
    fn stay_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[8];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Stay uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Stay's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };
        let drum_voices = |pattern: &Pattern| -> usize {
            Drum::ALL
                .iter()
                .filter(|drum| pattern.iter().any(|step| step.is_hit(**drum)))
                .count()
        };

        // Breakdown 1 thins the kit to kick and closed hat.
        for bar in 48..56 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| Drum::ALL.iter().all(|drum| {
                    matches!(drum, Drum::Kick | Drum::ClosedHat) || !step.is_hit(*drum)
                })),
                "bar {bar} of Breakdown 1 has a drum voice besides kick and hat"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
            assert!(drum_voices(&pattern) <= 2);
        }
        // Breakdown 2 / Bridge is half-time (kick only on 1 and 3) then a kickless sparse bar.
        for bar in 80..84 {
            let pattern = pattern_at(2, bar);
            let mut kicked = false;
            for (at, step) in pattern.steps.iter().enumerate() {
                if step.is_hit(Drum::Kick) {
                    kicked = true;
                    assert!(
                        at == 0 || at == 8,
                        "half-time kick at step {at} in bar {bar}"
                    );
                }
            }
            assert!(kicked, "bar {bar} of the bridge lost its half-time kick");
        }
        for bar in 84..88 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the sparse bridge still has a kick"
            );
            assert!(pattern.iter().any(|step| struck(step) > 0));
        }
        // The choruses are full: every lane is placed and the kit has more than the breakdown's thin pair.
        for bar in [32..48, 64..80].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
            let pattern = pattern_at(2, bar);
            assert!(
                drum_voices(&pattern) >= 3,
                "chorus bar {bar} has only {} drum voices",
                drum_voices(&pattern)
            );
        }
        // Builds rise: the automation opens the master and the bass tone from the start to the end of each build.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for build_start in [24, 56] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + 7) * TICKS_PER_BAR;
            let master = value_at(AutomationTarget::Master, start);
            let master_end = value_at(AutomationTarget::Master, end);
            assert!(
                master_end > master,
                "build at bar {build_start} does not raise the master ({master:.2} -> {master_end:.2})"
            );
            let tone_target = AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            };
            let tone = value_at(tone_target, start);
            let tone_end = value_at(tone_target, end);
            assert!(
                tone_end > tone,
                "build at bar {build_start} does not open the bass tone"
            );
        }

        // The final bar resolves on the held Bm chord over the E pedal, with the closing crash, and ends at bar 96.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let rhodes = pattern_at(4, 95);
        let notes: Vec<&Note> = rhodes.notes().collect();
        assert!(!notes.is_empty(), "the final Rhodes chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final Rhodes chord is not held across the bar"
        );
        for pitch in [Pitch::B, Pitch::D, Pitch::FSharp] {
            assert!(
                notes.iter().any(|note| note.pitch == pitch),
                "the final Rhodes chord is missing {pitch:?}"
            );
        }
        let bass = pattern_at(1, 95);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E pedal under the Bm chord"
        );
        let drums = pattern_at(2, 95);
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn stay_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[8];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: 5,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1..=4 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Stay lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Stay's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Stay is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Stay is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 2 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 2, "Stay has clip envelopes");
    }

    #[test]
    fn stay_effects_are_on_and_fed() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = &devices[0].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let clav = &devices[2].mix;
        assert_eq!(clav.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(Routing::from_index(clav.slots[0].routing), Routing::Insert);
        assert!(clav.slots[0].on && clav.sends[0] > 0.0 && clav.global_sends[0] > 0.0);
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0 && rhodes.global_sends[0] > 0.0);
        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn stay_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = devices[0].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[0].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let clav = devices[2].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[2].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn bookem_is_a_five_machine_atmospheric_dnb_song_at_174_bpm() {
        let demo = &songs()[9];
        assert_eq!(demo.name, "Bookem");
        assert_eq!(demo.state.bpm, 174.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 220.7).abs() < 0.5,
            "160 bars at 174 BPM is about 3:41, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Chopper, "ATMOS BREAKS", None),
            (DeviceKind::Texzy, "DEEP BASS", Some("SUB BASS")),
            (DeviceKind::Junior, "ATMOS PAD", Some("ROUND PAD")),
            (DeviceKind::Corgy, "RHODES", Some("RHODES EP")),
            (DeviceKind::Ceazy, "LEAD", Some("VIBE LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);

        let chopper = &demo.state.devices[0].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("dnb-174"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("dnb-174")
            .expect("dnb-174 is a shipped Jungle/DnB factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.617).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("dnb-174"), Some("Jungle/DnB"));
    }

    #[test]
    fn bookem_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[9];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Chopper) {
                    let notes: Vec<&Note> = pattern.notes().collect();
                    assert!(
                        !notes.is_empty(),
                        "{} slot {} has no slice",
                        device.name,
                        slot
                    );
                    for note in notes {
                        let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (36..=51).contains(&midi),
                            "{} slot {} triggers MIDI {midi}, outside the 16 break slices",
                            device.name,
                            slot
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Bookem drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Bookem repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn bookem_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[9];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Bookem uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Bookem's 160-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: the filtered break and pad carry the opening, with sparse Rhodes from bar 4 and no lead yet.
        for bar in 0..8 {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of intro bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(3, bar).is_some(),
                "pad drops out of intro bar {bar}"
            );
        }
        for bar in 0..24 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "lead enters before Build 1 at bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_some() || bar < 4,
                "Rhodes enters after the first four intro bars at bar {bar}"
            );
        }

        // Breakdowns thin the break to sparse slice patterns while the other voices carry.
        for bar in (48..56).chain(96..104) {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of breakdown bar {bar}"
            );
            let break_pattern = pattern_at(1, bar);
            assert!(
                break_pattern.note_count() <= 8,
                "breakdown bar {bar} has {} slice hits, not a thin break",
                break_pattern.note_count()
            );
        }

        // Choruses and drops are full: all five lanes placed.
        for bar in [32..48, 64..80, 120..136].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }

        // Builds rise: master and the break's cutoff both open from the first bar of each build to its last.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (56, 8), (104, 16)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 1,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: all five lanes sound and resolve on Em.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 159).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let em_pitches = [Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp];
        for device in [3, 4] {
            let chord = pattern_at(device, 159);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| em_pitches.contains(&note.pitch)),
                "lane {device}'s final chord is outside E minor"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::E),
                "lane {device}'s final chord has no E"
            );
        }
        let bass = pattern_at(2, 159);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E resolve"
        );
        let lead = pattern_at(5, 159);
        assert!(
            lead.notes().all(|note| note.pitch == Pitch::E),
            "the final lead phrase does not resolve on E"
        );
        assert!(
            pattern_at(1, 159).notes().next().is_some(),
            "the final break bar is empty"
        );
    }

    #[test]
    fn bookem_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[9];
        let end_tick = 160 * TICKS_PER_BAR;
        assert_eq!(end_tick, 15360);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device >= 3 {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared tone",
                    track.device
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Bookem's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Bookem is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Bookem is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the break track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Bookem has clip envelopes");
    }

    #[test]
    fn bookem_effects_are_on_and_fed() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let chopper = &devices[0].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break has a light room send"
        );
        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0);
        assert!(pad.global_sends[0] >= 0.5, "the pad sends a large reverb");
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0);
        assert!(rhodes.global_sends[0] > 0.0 && rhodes.global_sends[1] > 0.0);
        let lead = &devices[4].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(lead.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn bookem_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let bass = devices[1].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "SUB BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[1].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(rhodes, "RHODES EP");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let lead = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(lead, "VIBE LEAD");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: lead.to_string(),
            },
            &[],
        ));
        assert!(crate::break_banks::is_factory_break_name("dnb-174"));
        assert!(crate::break_banks::find_factory_break("dnb-174").is_some());
        assert_eq!(devices[0].chopper.break_name.as_deref(), Some("dnb-174"));
    }

    #[test]
    fn bookem_deep_bass_keeps_sub_bass_algo_eight_after_load() {
        let demo = &songs()[9];
        assert_eq!(
            demo.state.devices[1].texzy.patch.as_deref(),
            Some("SUB BASS")
        );
        assert_eq!(
            demo.state.devices[1].texzy.algo, 7,
            "SUB BASS is ALGO 8, stored 0-based as 7"
        );
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        let state = &rack.devices()[1].state;
        assert!(crate::texzy_banks::fill_if_silent_with(state, &[]));
        assert_eq!(
            state.texzy_algo(),
            7,
            "the saved ALGO 8 selector (index 7, painted 08) overrides the SUB BASS patch"
        );
        assert_eq!(
            crate::ui::stepper::number_text(usize::from(state.texzy_algo())),
            "08",
            "Bookem's bass paints ALGO 08"
        );
        assert_eq!(state.texzy_patch().expect("SUB BASS resolves").algorithm, 7);
    }

    #[test]
    fn tabla_trance_is_a_six_machine_indian_fusion_song_at_132_bpm() {
        let demo = &songs()[10];
        assert_eq!(demo.name, "Tabla Trance");
        assert_eq!(demo.state.bpm, 132.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 232.7).abs() < 0.5,
            "128 bars at 132 BPM is about 3:53, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Corgy, "TABLA BAY", Some("TABLA BAY")),
            (DeviceKind::Corgy, "TABLA DAY", Some("TABLA DAY")),
            (DeviceKind::Corgy, "SITAR", Some("SITAR")),
            (DeviceKind::Corgy, "TANPURA", Some("TANPURA")),
            (DeviceKind::Texzy, "SUB BASS", Some("SUB BASS")),
            (DeviceKind::Chopper, "INDIAN BREAKS", None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::RePlayer
                | DeviceKind::Ceazy
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);

        let chopper = &demo.state.devices[5].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("indian-slope"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("indian-slope")
            .expect("indian-slope is a shipped Funk factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.200).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("indian-slope"), Some("Funk"));
    }

    #[test]
    fn tabla_trance_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[10];
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                    match device.name.as_str() {
                        "TABLA BAY" => assert!(
                            (36..=40).contains(&midi),
                            "TABLA BAY slot {slot} plays MIDI {midi}, outside its low C2/D2/E2 register"
                        ),
                        "SITAR" => assert!(
                            d_minor.contains(&note.pitch),
                            "SITAR slot {slot} plays {:?}, outside D Dorian/minor",
                            note.pitch
                        ),
                        "TANPURA" => assert!(
                            matches!(note.pitch, Pitch::D | Pitch::A),
                            "TANPURA slot {slot} plays {:?}, outside the D/A drone",
                            note.pitch
                        ),
                        "SUB BASS" => assert!(
                            d_minor.contains(&note.pitch),
                            "SUB BASS slot {slot} plays {:?}, outside D Dorian/minor",
                            note.pitch
                        ),
                        "INDIAN BREAKS" => assert!(
                            (36..=51).contains(&midi),
                            "INDIAN BREAKS slot {slot} triggers MIDI {midi}, outside the 16 break slices"
                        ),
                        _ => {}
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let sitar: Vec<Note> = (0..16)
            .flat_map(|slot| demo.state.devices[2].bank.get(slot).notes().copied())
            .collect();
        assert!(
            sitar.iter().any(|note| note.length >= 4),
            "the sitar has no held/long note"
        );
        assert!(
            sitar.iter().any(|note| note.length == 1),
            "the sitar has no plucked note"
        );
        let bass_final: Vec<&Note> = demo.state.devices[4].bank.get(15).notes().collect();
        assert!(!bass_final.is_empty(), "the bass final bar is empty");
        assert!(
            bass_final.iter().all(|note| note.pitch == Pitch::D),
            "the bass final bar does not resolve on D"
        );
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Tabla Trance drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Tabla Trance repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn tabla_trance_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[10];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Tabla Trance uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Tabla Trance's 128-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: tanpura, sitar and sparse bayan carry the opening; the dayan enters at bar 4 and the chopper waits.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the chopper enters the intro at bar {bar}"
            );
        }
        for bar in 0..4 {
            assert!(
                demo.state.arrangement.placement_at(2, bar).is_none(),
                "the dayan enters before bar 4 at bar {bar}"
            );
        }

        // Breakdown 1: the chopper drops out for four bars and then plays thin, sparse breaks while the rest carry.
        for bar in 48..52 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the chopper stays in the first half of breakdown 1 at bar {bar}"
            );
        }
        for bar in 52..56 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "the chopper drops out of breakdown 1 bar {bar}"
            );
            let break_pattern = pattern_at(6, bar);
            assert!(
                break_pattern.note_count() <= 4,
                "breakdown bar {bar} has {} slice hits, not a thin break",
                break_pattern.note_count()
            );
        }

        // Choruses and drops are full: all six lanes placed.
        for bar in [32..48, 64..80, 104..120].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }

        // Builds rise: master and the chopper's cutoff both open from the start of each build to its last bar.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (56, 8), (96, 8)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 6,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: the pitched lanes resolve on D (or its A fifth) and the chopper has thinned out.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 127).is_some(),
                "lane {device} misses the final bar"
            );
        }
        assert!(
            demo.state.arrangement.placement_at(6, 127).is_none(),
            "the chopper plays the final bar instead of thinning out"
        );
        let sitar = pattern_at(3, 127);
        let sitar_notes: Vec<&Note> = sitar.notes().collect();
        assert!(!sitar_notes.is_empty(), "the final sitar note is empty");
        assert!(
            sitar_notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16 && note.pitch == Pitch::D),
            "the final sitar note is not a held D resolve"
        );
        let bass = pattern_at(5, 127);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::D),
            "the final bass phrase does not resolve on D"
        );
        let tanpura = pattern_at(4, 127);
        assert!(
            tanpura
                .notes()
                .all(|note| matches!(note.pitch, Pitch::D | Pitch::A)),
            "the final tanpura bed leaves D/A"
        );
        let bayan = pattern_at(1, 127);
        assert!(
            bayan.notes().any(|note| note.pitch == Pitch::D),
            "the final bayan stroke is not on D"
        );
        let dayan = pattern_at(2, 127);
        assert!(
            dayan
                .notes()
                .all(|note| matches!(note.pitch, Pitch::D | Pitch::A)),
            "the final dayan stroke leaves D/A"
        );
    }

    #[test]
    fn tabla_trance_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[10];
        let end_tick = 128 * TICKS_PER_BAR;
        assert_eq!(end_tick, 12288);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device <= 4 {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} is a CORGY and does not read the shared tone",
                    track.device
                );
            } else {
                assert!(
                    track
                        .automation
                        .iter()
                        .any(|lane| matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} has no shared-tone lane",
                    track.device
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Tabla Trance's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Tabla Trance is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Send { device: 3, slot: 1 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Tabla Trance is missing lane {target:?}"
            );
        }
        for device in [1usize, 2, 6] {
            assert!(
                !targets.contains(&AutomationTarget::Volume { device }),
                "the tabla/percussion/break track {device} carries no Volume lane"
            );
        }
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            assert!(
                !device.clip_automation.is_empty(),
                "{} has no clip envelope",
                device.name
            );
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Tabla Trance has one clip envelope per machine"
        );
    }

    #[test]
    fn tabla_trance_effects_are_on_and_fed() {
        let demo = &songs()[10];
        let devices = &demo.state.devices;
        let bayan = &devices[0].mix;
        assert_eq!(bayan.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bayan.slots[0].routing), Routing::Insert);
        assert!(bayan.slots[0].on && bayan.sends[0] > 0.0);
        assert_eq!(bayan.global_sends, [0.0, 0.0], "the bayan is dry");
        let dayan = &devices[1].mix;
        assert_eq!(dayan.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(dayan.slots[0].routing), Routing::Send);
        assert!(dayan.slots[0].on && dayan.sends[0] > 0.0);
        assert!(dayan.global_sends[0] > 0.0, "the dayan has a room send");
        let sitar = &devices[2].mix;
        assert_eq!(sitar.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(sitar.slots[0].routing), Routing::Insert);
        assert!(sitar.slots[0].on && sitar.sends[0] > 0.0);
        assert_eq!(sitar.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(sitar.slots[1].routing), Routing::Send);
        assert!(sitar.slots[1].on && sitar.sends[1] > 0.0);
        assert!(sitar.global_sends[0] > 0.0 && sitar.global_sends[1] > 0.0);
        let tanpura = &devices[3].mix;
        assert_eq!(tanpura.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(tanpura.slots[0].routing),
            Routing::Insert
        );
        assert!(tanpura.slots[0].on && tanpura.sends[0] > 0.0);
        assert!(
            tanpura.global_sends[0] > 0.0,
            "the tanpura feeds the reverb"
        );
        let bass = &devices[4].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let chopper = &devices[5].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break has a light room send"
        );
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn tabla_trance_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[10];
        let devices = &demo.state.devices;
        for (index, name) in [
            (0usize, "TABLA BAY"),
            (1, "TABLA DAY"),
            (2, "SITAR"),
            (3, "TANPURA"),
        ] {
            let patch = devices[index]
                .corgy
                .patch
                .as_deref()
                .expect("a Corgy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].corgy.bank, "corgy");
            assert!(
                crate::corgy_banks::has_voice(
                    &crate::corgy_banks::CorgyVoice {
                        bank: "corgy".to_string(),
                        name: patch.to_string(),
                    },
                    &[],
                ),
                "{patch} resolves in the TakkaCorgy bank"
            );
        }
        let bass = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "SUB BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        assert!(crate::break_banks::is_factory_break_name("indian-slope"));
        assert!(crate::break_banks::find_factory_break("indian-slope").is_some());
        assert_eq!(crate::break_banks::bank_of("indian-slope"), Some("Funk"));
        assert_eq!(
            devices[5].chopper.break_name.as_deref(),
            Some("indian-slope")
        );
    }

    #[test]
    fn tabla_trance_sub_bass_keeps_sub_bass_algo_eight_after_load() {
        let demo = &songs()[10];
        assert_eq!(
            demo.state.devices[4].texzy.patch.as_deref(),
            Some("SUB BASS")
        );
        assert_eq!(
            demo.state.devices[4].texzy.algo, 7,
            "SUB BASS is ALGO 8, stored 0-based as 7"
        );
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        let state = &rack.devices()[4].state;
        assert!(crate::texzy_banks::fill_if_silent_with(state, &[]));
        assert_eq!(
            state.texzy_algo(),
            7,
            "the saved ALGO 8 overrides the SUB BASS patch instead of loading ALGO 1"
        );
        assert_eq!(state.texzy_patch().expect("SUB BASS resolves").algorithm, 7);
    }

    #[test]
    fn every_demo_texzy_patch_keeps_its_native_algorithm_after_load() {
        for demo in songs() {
            let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
            demo.load_into(&mut rack);
            for device in &demo.state.devices {
                let Some(name) = device.texzy.patch.as_deref() else {
                    continue;
                };
                let patch =
                    crate::texzy_patches::takka_voice(name).expect("a built-in TEXZY voice");
                assert_eq!(
                    device.texzy.algo, patch.algorithm,
                    "{} device {} ({name}) stores its patch's native algorithm",
                    demo.name, device.number
                );
                let live = rack
                    .devices()
                    .iter()
                    .find(|live| live.number == device.number)
                    .expect("the loaded device");
                assert!(
                    crate::texzy_banks::fill_if_silent_with(&live.state, &[]),
                    "{} {name} resolves",
                    demo.name
                );
                assert_eq!(
                    live.state.texzy_algo(),
                    patch.algorithm,
                    "{} {name} loads its native algorithm",
                    demo.name
                );
                assert_eq!(
                    crate::ui::stepper::number_text(usize::from(live.state.texzy_algo())),
                    format!("{:02}", patch.algorithm + 1),
                    "{} {name} paints its native ALGO",
                    demo.name
                );
            }
        }
    }

    #[test]
    fn a_drum_bank_takes_the_drum_machines_shuffle_when_the_document_has_one() {
        let mut state = SavedState::default();
        state.devices[0].swing = 0.12;
        state.devices.push(SavedDevice {
            number: 2,
            name: "DRUMS 2".to_string(),
            kind: DeviceKind::Drums.name().to_string(),
            swing: 0.35,
            ..SavedDevice::default()
        });
        let mut drums = [Pattern::empty(); 8];
        drums[0] = *songs()[0].state.devices[0].bank.get(0);
        let demo = Demo {
            name: "Synthetic full song",
            state,
            drums,
        };
        let mut rack = Rack::from_saved(&demo.state);
        assert!(rack.select(1), "the drum machine is the second device");

        apply_drum_bank(&mut rack, &demo);

        assert_eq!(
            rack.device().state.snapshot().swing,
            0.35,
            "the drum machine's shuffle wins over the first device's"
        );
        assert_eq!(rack.device().bank.get(0), &drums[0]);
    }

    #[test]
    fn a_drum_bank_without_a_drum_machine_falls_back_to_the_first_device_swing() {
        let mut state = SavedState::default();
        state.devices[0].swing = 0.27;
        let demo = Demo {
            name: "Synthetic sketch",
            state,
            drums: std::array::from_fn(|_| Pattern::empty()),
        };
        let mut rack = Rack::from_saved(&demo.state);

        apply_drum_bank(&mut rack, &demo);

        assert_eq!(rack.device().state.snapshot().swing, 0.27);
    }

    #[test]
    fn italo_rave_is_a_six_machine_italo_house_song_at_130_bpm() {
        let demo = &songs()[11];
        assert_eq!(demo.name, "Italo Rave");
        assert_eq!(demo.state.bpm, 130.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 236.3).abs() < 0.5,
            "128 bars at 130 BPM is about 3:56, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "RAVE DRUMS", Some("909")),
            (DeviceKind::Corgy, "RAVE PIANO", Some("RAVE PIANO")),
            (DeviceKind::Texzy, "ITALO BASS", Some("PICK BASS")),
            (DeviceKind::Junior, "ITALO STRINGS", Some("SILK STRINGS")),
            (DeviceKind::Ceazy, "RAVE ORGAN", Some("RAVE ORGAN")),
            (DeviceKind::Ceazy, "ITALO LEAD", Some("SAW LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Drums => device.kit.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn italo_rave_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[11];
        let a_minor = [
            Pitch::A,
            Pitch::B,
            Pitch::C,
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = step_midi(note.pitch, note.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} slot {slot} plays MIDI {midi}, outside the instrument",
                        device.name
                    );
                    assert!(
                        a_minor.contains(&note.pitch),
                        "{} slot {slot} plays {:?}, outside A minor",
                        device.name,
                        note.pitch
                    );
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let drum_bank: Vec<Pattern> = (0..8)
            .map(|slot| *demo.state.devices[0].bank.get(slot))
            .collect();
        assert_eq!(
            demo.drums.as_slice(),
            drum_bank.as_slice(),
            "the demo's drum side is the first eight patterns of its Drums device"
        );
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Italo Rave drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Italo Rave repeats a drum sidecar groove");
            }
        }
        let bass_final: Vec<&Note> = demo.state.devices[2].bank.get(12).notes().collect();
        assert!(!bass_final.is_empty(), "the bass resolve bar is empty");
        assert!(
            bass_final.iter().all(|note| note.pitch == Pitch::A),
            "the bass resolve bar does not hold A"
        );
        let piano_notes: Vec<Note> = (12..16)
            .flat_map(|slot| demo.state.devices[1].bank.get(slot).notes().copied())
            .collect();
        assert!(
            piano_notes.iter().any(|note| note.length == 16),
            "the piano has no held chord"
        );
        assert!(
            piano_notes.iter().any(|note| note.length == 2),
            "the piano hook has no short melody note"
        );
    }

    #[test]
    fn italo_rave_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[11];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Italo Rave uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Italo Rave's 128-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: drums and piano carry bars 0-3; bass, strings, organ and the lead enter at bar 4.
        for bar in 0..4 {
            for device in [1, 2] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [3, 4, 5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters before bar 4 at bar {bar}"
                );
            }
        }
        for bar in 4..8 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} misses intro bar {bar}"
                );
            }
        }

        // The drops are full: every one of the six lanes is placed.
        for bar in [32..48, 72..88, 104..120].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of drop bar {bar}"
                );
            }
        }

        // Builds rise: the master and the bass cutoff both open from the first bar of each build to its last.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (64, 8)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 3,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: all six lanes play and the pitched parts resolve on A minor, with the closing crash on the drums.
        for device in 1..=6 {
            assert!(
                demo.state.arrangement.placement_at(device, 127).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let am = [Pitch::A, Pitch::C, Pitch::E];
        let piano = pattern_at(2, 127);
        let piano_notes: Vec<&Note> = piano.notes().collect();
        assert!(
            piano_notes
                .iter()
                .any(|note| note.start == 0 && note.length == 16 && am.contains(&note.pitch)),
            "the final piano bar has no held A-minor chord"
        );
        assert!(
            piano_notes
                .iter()
                .any(|note| note.start == 12 && note.pitch == Pitch::A),
            "the final piano melody does not resolve on A"
        );
        for (device, part) in [(4usize, "strings"), (5, "organ"), (6, "lead")] {
            let pattern = pattern_at(device, 127);
            let notes: Vec<&Note> = pattern.notes().collect();
            assert!(!notes.is_empty(), "the final {part} bar is empty");
            assert!(
                notes.iter().all(|note| am.contains(&note.pitch)),
                "the final {part} bar leaves A minor"
            );
        }
        let bass = pattern_at(3, 127);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::A),
            "the final bass bar does not resolve on A"
        );
        let drums = pattern_at(1, 127);
        assert!(
            drums.steps[0].is_hit(Drum::Crash),
            "the final drum bar has no closing crash"
        );
    }

    #[test]
    fn italo_rave_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[11];
        let end_tick = 128 * TICKS_PER_BAR;
        assert_eq!(end_tick, 12288);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device == 3 {
                assert!(
                    track
                        .automation
                        .iter()
                        .any(|lane| matches!(lane.target, AutomationTarget::Knob { .. })),
                    "the TEXZY bass has no shared-tone lane"
                );
            } else {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared tone",
                    track.device
                );
            }
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Italo Rave's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Italo Rave is missing rack lane {target:?}"
            );
        }
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Italo Rave is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            assert!(
                !device.clip_automation.is_empty(),
                "{} has no clip envelope",
                device.name
            );
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Italo Rave has one clip envelope per machine"
        );
    }

    #[test]
    fn italo_rave_effects_are_on_and_fed() {
        let demo = &songs()[11];
        let devices = &demo.state.devices;
        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the room");
        let piano = &devices[1].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert_eq!(piano.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(piano.slots[1].routing), Routing::Send);
        assert!(piano.slots[1].on && piano.sends[1] > 0.0);
        assert!(piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0);
        let bass = &devices[2].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(strings.global_sends[0] > 0.0, "the strings feed the reverb");
        let organ = &devices[4].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0);
        assert!(organ.global_sends[0] > 0.0, "the organ feeds the reverb");
        let lead = &devices[5].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Send);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(lead.global_sends[0] > 0.0, "the lead feeds the reverb");
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn italo_rave_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[11];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("909"));
        assert!(
            crate::kits::is_factory("909"),
            "the 909 kit is a factory kit"
        );
        let piano = devices[1].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(piano, "RAVE PIANO");
        assert_eq!(devices[1].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: piano.to_string(),
            },
            &[],
        ));
        let bass = devices[2].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "PICK BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[2].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));
        for (index, name) in [(4usize, "RAVE ORGAN"), (5, "SAW LEAD")] {
            let patch = devices[index]
                .ceazy
                .patch
                .as_deref()
                .expect("a Ceazy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].ceazy.bank, "ceazy");
            assert!(
                crate::ceazy_banks::has_voice(
                    &crate::ceazy_banks::CeazyVoice {
                        bank: "ceazy".to_string(),
                        name: patch.to_string(),
                    },
                    &[],
                ),
                "{patch} resolves in the TakkaCeazy bank"
            );
        }
    }

    #[test]
    fn canon_in_d_is_a_five_machine_classical_song_at_72_bpm() {
        let demo = &songs()[12];
        assert_eq!(demo.name, "Canon in D");
        assert_eq!(demo.state.bpm, 72.0);
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let seconds = 64.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 213.3).abs() < 0.2,
            "64 bars at 72 BPM is about 3:33, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Corgy, "SOLO PIANO", Some("SOLO PIANO")),
            (DeviceKind::Junior, "VIOLINS", Some("SILK STRINGS")),
            (DeviceKind::Corgy, "STRINGS", Some("STRINGS")),
            (DeviceKind::Texzy, "HORNS", Some("HORN FM")),
            (DeviceKind::Sampler, "CELLO", Some("BASS FINGER")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Sampler => device.sampler.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(
            demo.state.devices.iter().all(|device| !matches!(
                DeviceKind::from_name(&device.kind),
                Some(DeviceKind::Drums)
            )),
            "the classical showcase has no drum machine"
        );
        assert!(
            demo.state.devices.iter().all(|device| device.kit.is_none()),
            "no machine in the classical showcase names a drum kit"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn canon_in_d_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[12];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                match kind {
                    DeviceKind::Sampler => {
                        for step in pattern.iter().filter(|step| step.on && step.audible()) {
                            let midi = step_midi(step.pitch, step.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&step.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                step.pitch
                            );
                        }
                    }
                    DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                        for note in pattern.notes() {
                            let midi = step_midi(note.pitch, note.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&note.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                note.pitch
                            );
                        }
                    }
                    DeviceKind::Acid
                    | DeviceKind::Drums
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy => {
                        panic!("Canon in D has no {kind:?} device")
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Canon in D drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Canon in D repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn canon_in_d_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[12];
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let mut covered = [0u32; 64];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 64);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Canon in D uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Canon in D's 64-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: strings, piano and cello establish the progression; the violins and horns wait for bar 8.
        for bar in 0..8 {
            for device in [1, 3, 5] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters before the statement at bar {bar}"
                );
            }
        }
        // Statement 8-23, Counterpoint 24-39, Climax 40-55 and Cadence / Ending 56-63: all five lanes placed.
        for bar in 8..64 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} misses bar {bar}"
                );
            }
        }

        // Master dynamic arc: the climax is louder than the intro and the cadence settles below it.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(48) > master_at(0),
            "the master rises from the intro to the climax"
        );
        assert!(
            master_at(48) > master_at(64),
            "the master settles at the cadence"
        );
        assert!(
            master_at(40) > master_at(24),
            "the climax builds out of the counterpoint"
        );

        // The cello's ground bass follows Pachelbel's D-A-B-F#-G-D-G-A, with the final cadence A -> D.
        let cycle_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::G,
            Pitch::A,
        ];
        let ending_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::A,
            Pitch::D,
        ];
        for bar in 0..64usize {
            let expected = if bar < 56 {
                cycle_roots[bar % 8]
            } else {
                ending_roots[bar - 56]
            };
            let pattern = pattern_at(5, bar as u32);
            let first = pattern
                .iter()
                .find(|step| step.on && step.audible())
                .unwrap_or_else(|| panic!("cello bar {bar} is silent"));
            assert_eq!(
                first.pitch, expected,
                "cello bar {bar} does not sound the progression root"
            );
        }

        // Violin statement: the descending melody of the first cycle (bars 8-15) in D major.
        let melody_midi: Vec<i32> = (8..16)
            .map(|bar| {
                let pattern = pattern_at(2, bar);
                let note = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .expect("the violin melody has a note");
                step_midi(note.pitch, note.octave_offset)
            })
            .collect();
        assert_eq!(
            melody_midi,
            vec![78, 76, 74, 73, 71, 69, 67, 69],
            "the violin statement is not the descending F#-E-D-C#-B-A-G then A line"
        );

        // Final bar 63 resolves on D major: every lane sounds D-major material and the tonic D is present.
        let d_triad = [Pitch::D, Pitch::FSharp, Pitch::A];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
        ];
        let pitches_of = |kind: DeviceKind, pattern: &Pattern| -> Vec<Pitch> {
            match kind {
                DeviceKind::Sampler => pattern
                    .iter()
                    .filter(|step| step.on && step.audible())
                    .map(|step| step.pitch)
                    .collect(),
                DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                    pattern.notes().map(|note| note.pitch).collect()
                }
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => panic!("Canon in D has no {kind:?} device"),
            }
        };
        for device in 1..=5usize {
            let kind = DeviceKind::from_name(&demo.state.devices[device - 1].kind)
                .expect("a known device kind");
            let pattern = pattern_at(device, 63);
            let pitches = pitches_of(kind, &pattern);
            assert!(
                !pitches.is_empty(),
                "device {device} is silent in the final bar"
            );
            assert!(
                pitches.iter().all(|pitch| d_major.contains(pitch)),
                "device {device}'s final bar leaves D major"
            );
            assert!(
                pitches.contains(&Pitch::D),
                "device {device}'s final bar has no tonic D"
            );
            if device != 2 {
                assert!(
                    pitches.iter().all(|pitch| d_triad.contains(pitch)),
                    "device {device}'s final bar is not a D-major chord"
                );
            }
        }
        let cello_final = pattern_at(5, 63);
        assert!(
            cello_final
                .iter()
                .find(|step| step.on && step.audible())
                .is_some_and(|step| step.pitch == Pitch::D),
            "the final cello bar does not resolve on D"
        );
    }

    #[test]
    fn canon_in_d_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[12];
        let end_tick = 64 * TICKS_PER_BAR;
        assert_eq!(end_tick, 6144);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                1..=3 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                4 | 5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: track.device,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device {} has no shared-tone cutoff lane",
                    track.device
                ),
                other => panic!("unexpected Canon in D lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Canon In D's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Canon In D is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Resonance,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Decay,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Canon In D is missing lane {target:?}"
            );
        }
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 5,
            "Canon In D has one clip envelope per machine"
        );
    }

    #[test]
    fn canon_in_d_effects_are_on_and_fed() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = &devices[0].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0,
            "the piano feeds the rack reverb and delay"
        );
        let violins = &devices[1].mix;
        assert_eq!(violins.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(violins.slots[0].routing),
            Routing::Insert
        );
        assert!(violins.slots[0].on && violins.sends[0] > 0.0);
        assert!(
            violins.global_sends[0] > 0.0,
            "the violins feed the rack reverb"
        );
        let strings = &devices[2].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0,
            "the strings feed the rack reverb"
        );
        let horns = &devices[3].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Send);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );
        let cello = &devices[4].mix;
        assert_eq!(cello.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(cello.slots[0].routing), Routing::Insert);
        assert!(cello.slots[0].on && cello.sends[0] > 0.0);
        assert!(
            cello.global_sends[0] > 0.0,
            "the cello feeds a light rack reverb"
        );
        assert_eq!(cello.pan, 0.0, "the cello sits in the centre");
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn canon_in_d_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = devices[0].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(piano, "SOLO PIANO");
        assert_eq!(devices[0].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: piano.to_string(),
            },
            &[],
        ));
        let violins = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(violins, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: violins.to_string(),
            },
            &[],
        ));
        let strings = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(strings, "STRINGS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: strings.to_string(),
            },
            &[],
        ));
        let horns = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        let cello = devices[4]
            .sampler
            .patch
            .as_deref()
            .expect("a sampler patch");
        assert_eq!(cello, "BASS FINGER");
        assert!(
            crate::sampler_patches::ships(cello),
            "{cello} is a shipped sampler patch"
        );
        assert_eq!(
            crate::sampler_patches::zone_count(cello),
            Some(1),
            "the cello patch has one zone"
        );
    }

    #[test]
    fn bristol_rain_is_a_five_machine_trip_hop_song_at_84_bpm() {
        let demo = &songs()[13];
        assert_eq!(demo.name, "Bristol Rain");
        assert_eq!(demo.state.bpm, 84.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 274.3).abs() < 0.5,
            "96 bars at 84 BPM is about 4:34, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Chopper, "DUSTY BREAKS", None),
            (DeviceKind::Texzy, "DARK BASS", Some("LATE BASS")),
            (DeviceKind::Corgy, "TRIP KEYS", Some("TRIP KEYS")),
            (DeviceKind::Junior, "DARK STRINGS", Some("DARK CHOIR")),
            (DeviceKind::Ceazy, "EERIE LEAD", Some("FLUTE LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let chopper = &demo.state.devices[0].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("boom-bap-86"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
            .expect("boom-bap-86 is a shipped Hip-Hop factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.791).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("boom-bap-86"), Some("Hip-Hop"));
        assert!(
            demo.state.devices.iter().all(|device| !matches!(
                DeviceKind::from_name(&device.kind),
                Some(DeviceKind::Drums)
            )),
            "the trip-hop song has no drum machine"
        );
        assert!(
            demo.state.devices.iter().all(|device| device.kit.is_none()),
            "no machine in Bristol Rain names a drum kit"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn bristol_rain_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[13];
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = step_midi(note.pitch, note.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} slot {slot} plays MIDI {midi}, outside the instrument",
                        device.name
                    );
                    if matches!(kind, DeviceKind::Chopper) {
                        assert!(
                            (36..=51).contains(&midi),
                            "{} slot {slot} triggers MIDI {midi}, outside the 16 break slices",
                            device.name
                        );
                    } else {
                        assert!(
                            d_minor.contains(&note.pitch),
                            "{} slot {slot} plays {:?}, outside D minor",
                            device.name,
                            note.pitch
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Bristol Rain drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Bristol Rain repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn bristol_rain_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[13];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Bristol Rain uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Bristol Rain's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: the break, keys and strings open the song; the bass enters at bar 4 and the lead waits.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 5] {
                if bar < 4 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 4 at bar {bar}"
                    );
                } else if device == 5 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 16 at bar {bar}"
                    );
                } else {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_some(),
                        "bass misses intro bar {bar}"
                    );
                }
            }
        }
        // Verse 1: the lead waits through bars 8-15, then enters at bar 16.
        for bar in 8..16 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the lead enters before bar 16 at bar {bar}"
            );
        }
        for bar in 16..24 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_some(),
                "the lead misses verse bar {bar}"
            );
        }
        // Chorus 1 and Chorus 2/Peak are full five-lane passages; the lead stands out of the breakdown.
        for bar in [24..40, 72..88].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        for bar in 40..48 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the lead enters the breakdown at bar {bar}"
            );
            for device in [1, 2, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of breakdown bar {bar}"
                );
            }
        }

        // The bass verse follows the D-minor root cycle D | Bb | F | C | Dm | Gm | Am | Dm.
        let roots = [
            Pitch::D,
            Pitch::ASharp,
            Pitch::F,
            Pitch::C,
            Pitch::D,
            Pitch::G,
            Pitch::A,
            Pitch::D,
        ];
        for (offset, root) in roots.iter().enumerate() {
            let pattern = pattern_at(2, 8 + offset as u32);
            let first = pattern
                .notes()
                .min_by_key(|note| note.start)
                .unwrap_or_else(|| panic!("bass verse bar {} is silent", 8 + offset));
            assert_eq!(
                first.pitch,
                *root,
                "bass verse bar {} does not sound the cycle root",
                8 + offset
            );
        }

        // Master arc and the build: the chorus lifts out of the intro, the bridge rises into the peak and the ending
        // settles.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(24) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(24) > master_at(40),
            "the master settles into the breakdown"
        );
        assert!(
            master_at(72) > master_at(0),
            "the peak is louder than the intro"
        );
        assert!(
            master_at(96) < master_at(72),
            "the master settles at the ending"
        );
        for target in [
            AutomationTarget::Master,
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 71 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the bridge/build does not raise {target:?}"
            );
        }

        // Final bar 95: all five lanes placed and resolve on D minor.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        let d_triad = [Pitch::D, Pitch::F, Pitch::A];
        for device in [3, 4] {
            let chord = pattern_at(device, 95);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| d_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not a D-minor triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::D),
                "lane {device}'s final chord has no tonic D"
            );
        }
        let bass = pattern_at(2, 95);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::D),
            "the final bass note is not the D resolve"
        );
        let lead = pattern_at(5, 95);
        let lead_notes: Vec<&Note> = lead.notes().collect();
        assert!(!lead_notes.is_empty(), "the final lead phrase is empty");
        assert!(
            lead_notes.iter().all(|note| d_minor.contains(&note.pitch)),
            "the final lead phrase leaves D minor"
        );
        assert_eq!(
            lead_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a lead note")
                .pitch,
            Pitch::D,
            "the final lead phrase does not resolve on D"
        );
        let break_final = pattern_at(1, 95);
        assert!(
            break_final.notes().next().is_some(),
            "the final break bar is empty"
        );
    }

    #[test]
    fn bristol_rain_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[13];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                1 | 2 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device {} has no shared-tone cutoff lane",
                    track.device
                ),
                3..=5 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Bristol Rain lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Bristol Rain's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Bristol Rain is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Bristol Rain is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 5,
            "Bristol Rain has one clip envelope per machine"
        );
    }

    #[test]
    fn bristol_rain_effects_are_on_and_fed() {
        let demo = &songs()[13];
        let devices = &demo.state.devices;
        let chopper = &devices[0].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break feeds the rack reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let keys = &devices[2].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(keys.global_sends[0] > 0.0, "the keys feed the rack reverb");

        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0 && strings.global_sends[1] > 0.0,
            "the strings feed the rack reverb and delay"
        );

        let lead = &devices[4].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Send);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(
            lead.global_sends[0] > 0.0 && lead.global_sends[1] > 0.0,
            "the lead feeds the rack reverb and delay"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[0] >= position_of(Division::Quarter, &Division::ALL),
            "the rack delay is a long, dubby division"
        );
        assert!(
            global.slots[1].knobs[1] > 0.4,
            "the rack delay has deep feedback"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn bristol_rain_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[13];
        let devices = &demo.state.devices;
        assert_eq!(
            devices[0].chopper.break_name.as_deref(),
            Some("boom-bap-86")
        );
        let (meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
            .expect("boom-bap-86 is a shipped Hip-Hop factory break");
        assert_eq!(devices[0].chopper.bar_start, meta.bar_start);
        assert_eq!(devices[0].chopper.bar_end, meta.bar_end);
        assert_eq!(crate::break_banks::bank_of("boom-bap-86"), Some("Hip-Hop"));

        let bass = devices[1].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "LATE BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[1].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "TRIP KEYS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "DARK CHOIR");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));

        let lead = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(lead, "FLUTE LEAD");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: lead.to_string(),
            },
            &[],
        ));
    }

    #[test]
    fn velvet_soul_is_a_six_machine_smooth_soul_song_at_105_bpm() {
        let demo = &songs()[14];
        assert_eq!(demo.name, "Velvet Soul");
        assert_eq!(demo.state.bpm, 105.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 219.4).abs() < 0.5,
            "96 bars at 105 BPM is about 3:39, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "SOUL DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "SOUL BASS", None, Some("FUNK BASS")),
            (DeviceKind::Corgy, "SOUL KEYS", None, Some("SOUL KEYS")),
            (
                DeviceKind::Junior,
                "SOUL STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "HORNS", None, Some("HORN FM")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn velvet_soul_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[14];
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                } else {
                    for note in pattern.notes() {
                        let midi = step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                            "{} slot {slot} plays MIDI {midi}, outside the instrument",
                            device.name
                        );
                        assert!(
                            eb_major.contains(&note.pitch),
                            "{} slot {slot} plays {:?}, outside Eb major",
                            device.name,
                            note.pitch
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let drum_device = &demo.state.devices[0];
        for slot in 0..8 {
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Velvet Soul drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Velvet Soul repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn velvet_soul_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[14];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Velvet Soul uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Velvet Soul's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: drums, keys and strings open; bass and clavinet enter at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 5] {
                if bar < 4 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 4 at bar {bar}"
                    );
                } else {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_some(),
                        "lane {device} misses intro bar {bar}"
                    );
                }
            }
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1: the horns wait through bars 8-15, then enter at bar 16.
        for bar in 8..16 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter before bar 16 at bar {bar}"
            );
        }
        for bar in 16..24 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "the horns miss verse bar {bar}"
            );
        }
        // Chorus/Hook and Final Chorus are full six-lane passages.
        for bar in [24..40, 72..88].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Breakdown 56-63: the strings feature; clavinet and horns step out, keys rest bars 56-57 then return.
        for bar in 56..64 {
            for device in [5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters the breakdown at bar {bar}"
                );
            }
            for device in [1, 2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of breakdown bar {bar}"
                );
            }
            if bar < 58 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the keys return too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the keys miss breakdown bar {bar}"
                );
            }
        }
        // Build 64-71: all six lanes rise into the final chorus.
        for bar in 64..72 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of build bar {bar}"
                );
            }
        }

        // The bass verse follows the Eb-major root cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
        let roots = [
            Pitch::DSharp,
            Pitch::GSharp,
            Pitch::DSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::DSharp,
        ];
        for (offset, root) in roots.iter().enumerate() {
            let pattern = pattern_at(2, 8 + offset as u32);
            let first = pattern
                .notes()
                .min_by_key(|note| note.start)
                .unwrap_or_else(|| panic!("bass verse bar {} is silent", 8 + offset));
            assert_eq!(
                first.pitch,
                *root,
                "bass verse bar {} does not sound the cycle root",
                8 + offset
            );
        }

        // Master arc and build: the chorus lifts out of the intro, the breakdown settles and the ending falls away.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(24) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(24) > master_at(40),
            "the master settles into verse 2"
        );
        assert!(
            master_at(72) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(72) > master_at(56),
            "the final chorus rises out of the breakdown"
        );
        assert!(master_at(68) > master_at(64), "the build lifts the master");
        assert!(
            master_at(96) < master_at(72),
            "the master settles at the ending"
        );
        assert!(
            value_at(AutomationTarget::Volume { device: 4 }, 56 * TICKS_PER_BAR)
                > value_at(AutomationTarget::Volume { device: 4 }, 40 * TICKS_PER_BAR),
            "the breakdown is the strings feature"
        );
        for target in [
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 71 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 95: all six lanes placed and resolve on an Eb-major chord.
        for device in 1..=6 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
        let eb_triad = [Pitch::DSharp, Pitch::G, Pitch::ASharp];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, 95);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| eb_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an Eb-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::DSharp),
                "lane {device}'s final chord has no tonic Eb"
            );
        }
        let bass = pattern_at(2, 95);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| eb_major.contains(&note.pitch)),
            "the final bass line leaves Eb major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::DSharp,
            "the final bass note does not resolve on Eb"
        );
        let drums = pattern_at(1, 95);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn velvet_soul_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[14];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                6 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 6 has no shared-tone cutoff lane"
                ),
                1..=5 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Velvet Soul lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Velvet Soul's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Velvet Soul is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Volume { device: 4 },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Velvet Soul is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Velvet Soul has one clip envelope per machine"
        );
    }

    #[test]
    fn velvet_soul_effects_are_on_and_fed() {
        let demo = &songs()[14];
        let devices = &demo.state.devices;

        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(
            drums.global_sends[0] > 0.0,
            "the drums feed the rack room reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let keys = &devices[2].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(
            keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0,
            "the keys feed the rack reverb and delay"
        );

        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0 && strings.global_sends[1] > 0.0,
            "the strings feed the rack reverb and delay"
        );

        let clavinet = &devices[4].mix;
        assert_eq!(clavinet.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(
            Routing::from_index(clavinet.slots[0].routing),
            Routing::Insert
        );
        assert!(clavinet.slots[0].on && clavinet.sends[0] > 0.0);
        assert!(
            clavinet.global_sends[0] > 0.0,
            "the clavinet feeds the rack reverb"
        );

        let horns = &devices[5].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[2] < 0.4,
            "the rack delay is subtle, not a lead effect"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn velvet_soul_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[14];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "FUNK BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "SOUL KEYS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));

        let clav = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
    }

    #[test]
    fn made_to_love_is_a_six_machine_motown_song_at_124_bpm() {
        let demo = &songs()[15];
        assert_eq!(demo.name, "Made to Love");
        assert_eq!(demo.state.bpm, 124.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.8).abs() < 0.5,
            "112 bars at 124 BPM is about 3:37, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "MOTOWN DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "MOTOWN BASS", None, Some("PUNCH BASS")),
            (DeviceKind::Corgy, "MOTOWN", None, Some("MOTOWN")),
            (DeviceKind::Ceazy, "MOTOWN CLAV", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "MOTOWN HORNS", None, Some("HORN FM")),
            (
                DeviceKind::Junior,
                "MOTOWN STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn made_to_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[15];
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let chromatic_passing = [Pitch::G, Pitch::DSharp];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                } else {
                    for note in pattern.notes() {
                        let midi = step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                            "{} slot {slot} plays MIDI {midi}, outside the instrument",
                            device.name
                        );
                        let allowed = a_major.contains(&note.pitch)
                            || (device.number == 2 && chromatic_passing.contains(&note.pitch));
                        assert!(
                            allowed,
                            "{} slot {slot} plays {:?}, outside A major",
                            device.name, note.pitch
                        );
                    }
                }
            }
            if device.number == 2 {
                for (slot, pattern) in patterns.iter().enumerate() {
                    for beat in [0usize, 4, 8, 12] {
                        let step = pattern.steps[beat];
                        assert!(
                            step.on && step.accent,
                            "bass slot {slot} misses its accented beat at step {beat}"
                        );
                    }
                }
                let passing = patterns
                    .iter()
                    .flat_map(Pattern::notes)
                    .any(|note| chromatic_passing.contains(&note.pitch));
                assert!(passing, "the bass boogie has no chromatic passing pickup");
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let drum_device = &demo.state.devices[0];
        for slot in 0..8 {
            assert_eq!(
                demo.drums[slot],
                *drum_device.bank.get(slot),
                "the demo's drum side is the first eight patterns of its Drums device"
            );
        }
        for (slot, pattern) in demo.drums.iter().enumerate() {
            assert!(
                pattern_audible(DeviceKind::Drums, pattern),
                "Made to Love drum sidecar slot {slot} is silent"
            );
        }
        for (a, first) in demo.drums.iter().enumerate() {
            for second in demo.drums.iter().skip(a + 1) {
                assert_ne!(first, second, "Made to Love repeats a drum sidecar groove");
            }
        }
    }

    #[test]
    fn made_to_love_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[15];
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let mut covered = [0u32; 112];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 112);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Made to Love uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Made to Love's 112-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: drums, bass, piano and strings open the song; clavinet enters at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 2, 3, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            if bar < 4 {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_none(),
                    "the clavinet enters before bar 4 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_some(),
                    "the clavinet misses intro bar {bar}"
                );
            }
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1 8-23 and the Pre-chorus 24-31 are full six-lane passages.
        for bar in [8..24, 24..32].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse bar {bar}"
                );
            }
        }
        // Chorus 1 32-47 is a full six-lane passage.
        for bar in 32..48 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Verse 2 48-63: the horns wait through bars 48-55, then enter at bar 56; the rest carry the verse.
        for bar in 48..64 {
            for device in [1, 2, 3, 4, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse 2 bar {bar}"
                );
            }
            if bar < 56 {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_none(),
                    "the horns enter verse 2 before bar 56 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_some(),
                    "the horns miss verse 2 bar {bar}"
                );
            }
        }
        // Chorus 2 64-79 is a full six-lane passage.
        for bar in 64..80 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus 2 bar {bar}"
                );
            }
        }
        // Horn Break 80-87: the clavinet steps out and the piano rests bars 80-81 then returns; the rest feature.
        for bar in 80..88 {
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_none(),
                "the clavinet enters the horn break at bar {bar}"
            );
            for device in [1, 2, 5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of horn break bar {bar}"
                );
            }
            if bar < 82 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the piano returns too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the piano misses horn break bar {bar}"
                );
            }
        }
        // Build 88-95 and the Final Chorus 96-111 are full six-lane passages.
        for bar in [88..96, 96..112].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of the run into the final chorus at bar {bar}"
                );
            }
        }

        // The bass verse follows the A-major root cycle A | D | A | E | F#m | D | E | A.
        let roots = [
            Pitch::A,
            Pitch::D,
            Pitch::A,
            Pitch::E,
            Pitch::FSharp,
            Pitch::D,
            Pitch::E,
            Pitch::A,
        ];
        for pass in 0..2 {
            for (offset, root) in roots.iter().enumerate() {
                let bar = 8 + pass * 8 + offset as u32;
                let pattern = pattern_at(2, bar);
                let first = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .unwrap_or_else(|| panic!("bass verse bar {bar} is silent"));
                assert_eq!(
                    first.pitch, *root,
                    "bass verse bar {bar} does not sound the cycle root"
                );
            }
        }

        // Master arc and build: the chorus lifts out of the intro, verse 2 settles, the horn break drops, the build
        // rises into the final chorus and the ending falls away.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(32) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(48) < master_at(32),
            "the master settles into verse 2"
        );
        assert!(
            master_at(96) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(96) > master_at(80),
            "the final chorus rises out of the horn break"
        );
        assert!(master_at(96) > master_at(88), "the build lifts the master");
        assert!(
            master_at(112) < master_at(96),
            "the master settles at the ending"
        );
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Volume { device: 6 },
        ] {
            assert!(
                value_at(target, 80 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the horn break does not lift {target:?}"
            );
        }
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 95 * TICKS_PER_BAR) > value_at(target, 88 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 111: all six lanes placed and resolve on an A-major chord.
        let final_bar = 111;
        for device in 1..=6 {
            assert!(
                demo.state
                    .arrangement
                    .placement_at(device, final_bar)
                    .is_some(),
                "lane {device} misses the final bar"
            );
        }
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let a_triad = [Pitch::A, Pitch::CSharp, Pitch::E];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, final_bar);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| a_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an A-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::A),
                "lane {device}'s final chord has no tonic A"
            );
        }
        let bass = pattern_at(2, final_bar);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| a_major.contains(&note.pitch)),
            "the final bass line leaves A major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::A,
            "the final bass note does not resolve on A"
        );
        let drums = pattern_at(1, final_bar);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn made_to_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[15];
        let end_tick = 112 * TICKS_PER_BAR;
        assert_eq!(end_tick, 10752);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                5 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1 | 2 | 3 | 4 | 6 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Made to Love lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Made To Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Made To Love is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Made To Love is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Made To Love has one clip envelope per machine"
        );
    }

    #[test]
    fn made_to_love_effects_are_on_and_fed() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;

        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(
            drums.global_sends[0] > 0.0,
            "the drums feed the rack room reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let piano = &devices[2].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0,
            "the piano feeds the rack reverb"
        );

        let clavinet = &devices[3].mix;
        assert_eq!(clavinet.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(
            Routing::from_index(clavinet.slots[0].routing),
            Routing::Insert
        );
        assert!(clavinet.slots[0].on && clavinet.sends[0] > 0.0);
        assert!(
            clavinet.global_sends[0] > 0.0,
            "the clavinet feeds the rack reverb"
        );

        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );

        let strings = &devices[5].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0,
            "the strings feed the rack reverb"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[2] < 0.4,
            "the rack delay is subtle, not a lead effect"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_high > global.eq_low,
            "the rack EQ carries a bright Motown balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn made_to_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "PUNCH BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "MOTOWN");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let clav = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));

        let strings = devices[5].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[5].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));
    }

    #[test]
    fn full_song_automation_contract_holds() {
        let range = |points: &[AutomationPoint]| -> f32 {
            let min = points
                .iter()
                .map(|point| point.value)
                .fold(f32::INFINITY, f32::min);
            let max = points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max);
            max - min
        };
        let mut full_songs = 0;
        for demo in songs().iter().filter(|demo| demo.is_full_song()) {
            full_songs += 1;
            let state = &demo.state;
            let master = state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == AutomationTarget::Master)
                .unwrap_or_else(|| panic!("{} has no Master lane", demo.name));
            assert!(master.enabled, "{} Master lane is disabled", demo.name);
            assert_eq!(
                state
                    .arrangement
                    .rack_automation
                    .iter()
                    .filter(|lane| lane.target == AutomationTarget::Master)
                    .count(),
                1,
                "{} must carry exactly one Master lane",
                demo.name
            );
            assert!(
                !master.points.is_empty(),
                "{} Master lane is empty",
                demo.name
            );
            let master_min = master
                .points
                .iter()
                .map(|point| point.value)
                .fold(f32::INFINITY, f32::min);
            let master_max = master
                .points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
                "{} Master lane leaves 0.78..=0.96 or range <= 0.16 ({master_min:.3}..{master_max:.3})",
                demo.name
            );
            let end_tick = state.arrangement.end_bar() * TICKS_PER_BAR;
            assert_eq!(
                master.points[0].tick, 0,
                "{} Master lane starts after the song opens",
                demo.name
            );
            assert_eq!(
                master.points[master.points.len() - 1].tick,
                end_tick,
                "{} Master lane stops before the song ends",
                demo.name
            );

            for track in &state.arrangement.tracks {
                assert!(
                    !track.automation.is_empty(),
                    "{} lane {} has no automation",
                    demo.name,
                    track.device
                );
                let device = state
                    .devices
                    .iter()
                    .find(|device| device.number == track.device)
                    .unwrap_or_else(|| {
                        panic!("{} names a missing device {}", demo.name, track.device)
                    });
                let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
                for lane in &track.automation {
                    if matches!(lane.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            range(&lane.points) <= 0.12,
                            "{} device {} Volume lane is a wide gain move (range {:.3})",
                            demo.name,
                            track.device,
                            range(&lane.points)
                        );
                        if matches!(kind, DeviceKind::Drums | DeviceKind::Chopper) {
                            assert!(
                                range(&lane.points) <= 0.05,
                                "{} drum/break device {} Volume lane is not a light emphasis (range {:.3})",
                                demo.name,
                                track.device,
                                range(&lane.points)
                            );
                        }
                    }
                }
            }

            for device in &state.devices {
                for entry in &device.clip_automation {
                    for envelope in &entry.envelopes {
                        let span = range(&envelope.points);
                        if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                            assert!(
                                span <= 0.08,
                                "{} clip Volume envelope spans {:.3}, more than 0.08",
                                demo.name,
                                span
                            );
                        }
                        if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                            assert!(
                                span <= 0.12,
                                "{} clip Pan envelope spans {:.3}, more than 0.12",
                                demo.name,
                                span
                            );
                        }
                        if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                            assert!(
                                span >= 0.18,
                                "{} clip EffectKnob envelope spans {:.3}, less than 0.18",
                                demo.name,
                                span
                            );
                        }
                    }
                }
            }

            let lanes: Vec<&AutomationLane> = state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .collect();
            let moving = lanes
                .iter()
                .filter(|lane| {
                    !matches!(lane.target, AutomationTarget::Volume { .. })
                        && range(&lane.points) >= 0.20
                })
                .count();
            assert!(
                moving >= 4,
                "{} has only {moving} non-volume lanes with range >= 0.20",
                demo.name
            );
            let sweep = lanes.iter().any(|lane| {
                matches!(
                    lane.target,
                    AutomationTarget::GlobalSend { slot: 0, .. }
                        | AutomationTarget::RackEffectKnob { slot: 0, .. }
                ) && range(&lane.points) >= 0.25
            });
            assert!(
                sweep,
                "{} has no reverb/global-send sweep with range >= 0.25",
                demo.name
            );
        }
        assert_eq!(full_songs, 11, "expected eleven full songs");
    }

    #[test]
    fn dance_songs_end_every_drop_on_a_fill_or_turnaround() {
        let demos = songs();
        let pattern_at = |demo: &Demo, device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| {
                    panic!("{} lane {device} has no placement at bar {bar}", demo.name)
                });
            let ClipRef::Bank(id) = placement.clip else {
                panic!("{} uses linked bank placements", demo.name);
            };
            let slot = PatternBank::index_of(id);
            let device = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device.bank.get(slot))
        };
        let has_drum = |pattern: &Pattern, drums: &[Drum]| -> bool {
            pattern
                .iter()
                .any(|step| drums.iter().any(|drum| step.is_hit(*drum)))
        };
        let toms = [Drum::LowTom, Drum::MidTom, Drum::HighTom];
        let fill_drums = [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom];

        // Feeling Love: both drops end on the tom fill and turnaround pairs on the disco drums.
        let love = &demos[7];
        assert_eq!(love.name, "Feeling Love");
        for bar in [46u32, 47, 94, 95] {
            let (slot, pattern) = pattern_at(love, 2, bar);
            assert!(
                matches!(slot, 12 | 7),
                "Feeling Love drop-ending bar {bar} plays slot {slot}, not a tom fill or turnaround"
            );
            assert!(
                has_drum(&pattern, &toms),
                "Feeling Love drop-ending bar {bar} has no tom fill"
            );
        }

        // Bookem: every drop ends on a CHOPPER roll build/fill pair, not the ordinary break re-edit.
        let bookem = &demos[9];
        assert_eq!(bookem.name, "Bookem");
        for (roll_bar, fill_bar) in [(46u32, 47u32), (78, 79), (134, 135)] {
            for (bar, allowed) in [(roll_bar, &[12usize, 14][..]), (fill_bar, &[7usize][..])] {
                let (slot, pattern) = pattern_at(bookem, 1, bar);
                assert!(
                    allowed.contains(&slot),
                    "Bookem drop-ending bar {bar} plays slot {slot}, not a roll build or tight fill"
                );
                assert!(
                    pattern.note_count() <= 12,
                    "Bookem drop-ending bar {bar} is the full break, not a fill"
                );
            }
        }

        // Tabla Trance: every drop ends on a dense dayan roll fill and a CHOPPER roll build/fill.
        let tabla = &demos[10];
        assert_eq!(tabla.name, "Tabla Trance");
        for (roll_bar, fill_bar) in [(46u32, 47u32), (78, 79), (118, 119)] {
            for (bar, allowed) in [(roll_bar, &[13usize][..]), (fill_bar, &[7usize][..])] {
                let (slot, pattern) = pattern_at(tabla, 2, bar);
                assert!(
                    allowed.contains(&slot),
                    "Tabla Trance drop-ending bar {bar} plays dayan slot {slot}, not a roll fill"
                );
                assert!(
                    pattern.note_count() >= 11,
                    "Tabla Trance drop-ending bar {bar} has no dense tabla roll"
                );
            }
            for bar in [roll_bar, fill_bar] {
                let (slot, pattern) = pattern_at(tabla, 6, bar);
                assert!(
                    matches!(slot, 7 | 12),
                    "Tabla Trance drop-ending bar {bar} plays break slot {slot}, not a roll build or fill"
                );
                assert!(
                    pattern.note_count() <= 12,
                    "Tabla Trance drop-ending bar {bar} is the full break, not a fill"
                );
            }
        }

        // Italo Rave: every drop ends on a tom push, snare roll or turnaround with extra percussion.
        let rave = &demos[11];
        assert_eq!(rave.name, "Italo Rave");
        for bar in [46u32, 47, 86, 87, 118, 119] {
            let (slot, pattern) = pattern_at(rave, 1, bar);
            assert!(
                matches!(slot, 7 | 10 | 11),
                "Italo Rave drop-ending bar {bar} plays slot {slot}, not a fill or turnaround"
            );
            assert!(
                has_drum(&pattern, &fill_drums),
                "Italo Rave drop-ending bar {bar} has no extra percussive activity"
            );
        }
    }
}
