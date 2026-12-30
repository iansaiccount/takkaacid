//! The demo songs: seven single-machine sketches and two full-rack arranged songs, built into the binary.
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

impl Demo {
    /// Whether this demo is a whole arranged rack rather than a single machine's sketch.
    ///
    /// The seven sketches carry one device and no arrangement; a full song carries its devices and its timeline, so
    /// having tracks is the one fact that separates the two loads.
    pub fn is_full_song(&self) -> bool {
        !self.state.arrangement.tracks.is_empty()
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

/// What a first run opens on: the slow acid demo, already carrying the name a new song starts with.
pub fn seed() -> SavedState {
    let mut state = slow_acid().state;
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

/// The original: a saw, the filter open enough to hear the slides, and a slow line that leans on them.
fn slow_acid() -> Demo {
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

    // The drums four to the floor, with the clap on two and four and a closed hat on the offbeats: the slow acid records'
    // own pulse, sparse enough that the slides are still what a player hears.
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
    Demo {
        name: "Slow Acid",
        state: song(
            118.0,
            0.0,
            patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
    }
}

/// The same box at the other end: short, bright, and played as a chug with an octave jump every beat.
fn hard_techno() -> Demo {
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

    // Sixteenth hats under the kick, the clap on two and four and a rim on the offbeats: the same chug the line plays, at the
    // tempo the demo calls hard techno.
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
    Demo {
        name: "Hard Techno Acid",
        state: song(
            142.0,
            0.0,
            patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]),
            main,
            fill,
        ),
        drums: drum_variations(groove, turnaround),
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

/// A sixteenth-grid bar of notes; every step or slot the table does not name is silent.
fn note_bar(table: &[PlayedNote]) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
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
            .expect("a Feeling Love bar fits its notes");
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
            .expect("a Feeling Love bar fits its notes");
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

    // JUNIOR — STRING PAD: held triads over Cm | Ab | Eb | Bb, with open voicings for the peak and breakdown.
    let string_cm = [(Pitch::C, 4), (Pitch::DSharp, 4), (Pitch::G, 4)];
    let string_ab = [(Pitch::GSharp, 3), (Pitch::C, 4), (Pitch::DSharp, 4)];
    let string_eb = [(Pitch::DSharp, 4), (Pitch::G, 4), (Pitch::ASharp, 4)];
    let string_bb = [(Pitch::ASharp, 3), (Pitch::D, 4), (Pitch::F, 4)];
    let string_cm_open = [(Pitch::C, 4), (Pitch::G, 4), (Pitch::DSharp, 5)];
    let string_ab_open = [(Pitch::GSharp, 3), (Pitch::DSharp, 4), (Pitch::C, 5)];
    let string_eb_open = [(Pitch::DSharp, 4), (Pitch::ASharp, 4), (Pitch::G, 5)];
    let string_bb_open = [(Pitch::ASharp, 3), (Pitch::F, 4), (Pitch::D, 5)];
    let string_cm_high = [(Pitch::C, 5), (Pitch::DSharp, 5), (Pitch::G, 5)];
    let string_ab_high = [
        (Pitch::GSharp, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 5),
    ];
    let string_eb_high = [(Pitch::DSharp, 5), (Pitch::G, 5), (Pitch::ASharp, 5)];
    let string_bb_high = [
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
        (Pitch::F, 5),
        (Pitch::ASharp, 5),
    ];
    let mut string_patterns = vec![
        held_chord(&string_cm, 96),
        held_chord(&string_ab, 96),
        held_chord(&string_eb, 96),
        held_chord(&string_bb, 96),
        held_chord(&string_cm_open, 104),
        held_chord(&string_ab_open, 104),
        held_chord(&string_eb_open, 104),
        held_chord(&string_bb_open, 104),
    ];
    // High shimmering voicings for the drops and bridge, and two-entry swells whose rest between entries opens the bar.
    string_patterns.extend([
        held_chord(&string_cm_high, 108),
        held_chord(&string_ab_high, 108),
        held_chord(&string_eb_high, 108),
        held_chord(&string_bb_high, 108),
        stab_chords(&string_cm, &[0, 8], 6, 100),
        stab_chords(&string_ab, &[0, 8], 6, 100),
        stab_chords(&string_eb, &[0, 8], 6, 100),
        stab_chords(&string_bb, &[0, 8], 6, 100),
    ]);

    // TEXZY — GLASS ARP: sparse high answering figures (slots 0-3) and full 16th-note arpeggios (slots 4-7) over the
    // same progression.
    let arp_cm = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::C, 5),
    ];
    let arp_ab = [
        (Pitch::GSharp, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 5),
    ];
    let arp_eb = [
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::DSharp, 5),
    ];
    let arp_bb = [
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::ASharp, 4),
    ];
    let mut arp_patterns = vec![
        note_bar(&[
            (2, Pitch::G, 5, 2, 92, false),
            (6, Pitch::DSharp, 5, 1, 88, false),
            (10, Pitch::C, 5, 2, 92, false),
            (14, Pitch::G, 5, 1, 96, true),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 1, 96, true),
            (4, Pitch::GSharp, 5, 2, 90, false),
            (8, Pitch::DSharp, 5, 1, 88, false),
            (12, Pitch::C, 5, 2, 94, false),
        ]),
        note_bar(&[
            (2, Pitch::ASharp, 4, 1, 92, false),
            (7, Pitch::G, 5, 2, 90, false),
            (11, Pitch::DSharp, 5, 1, 90, false),
            (15, Pitch::G, 5, 1, 96, true),
        ]),
        note_bar(&[
            (1, Pitch::F, 5, 2, 92, false),
            (5, Pitch::D, 5, 1, 90, false),
            (9, Pitch::ASharp, 4, 2, 90, false),
            (13, Pitch::D, 5, 1, 94, false),
        ]),
        arp_bar(&arp_cm, 102),
        arp_bar(&arp_ab, 102),
        arp_bar(&arp_eb, 102),
        arp_bar(&arp_bb, 102),
    ];
    // Sparse eighth-note bridge answers (slots 8-11) and full arpeggios in a second contour (slots 12-15).
    const ARP_ORDER_ALT: [usize; 16] = [0, 2, 1, 3, 0, 2, 1, 3, 2, 0, 3, 1, 2, 0, 3, 1];
    arp_patterns.extend([
        note_bar(&[
            (0, Pitch::C, 5, 2, 90, false),
            (4, Pitch::G, 5, 2, 92, false),
            (8, Pitch::DSharp, 5, 2, 88, false),
            (12, Pitch::G, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::GSharp, 5, 2, 90, false),
            (4, Pitch::DSharp, 5, 2, 92, false),
            (8, Pitch::C, 5, 2, 88, false),
            (12, Pitch::GSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::DSharp, 5, 2, 90, false),
            (4, Pitch::ASharp, 4, 2, 92, false),
            (8, Pitch::G, 5, 2, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 4, 2, 90, false),
            (4, Pitch::F, 5, 2, 92, false),
            (8, Pitch::D, 5, 2, 88, false),
            (12, Pitch::ASharp, 5, 2, 94, true),
        ]),
        arp_bar_in_order(&arp_cm, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_ab, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_eb, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_bb, 108, &ARP_ORDER_ALT),
    ]);

    // CEAZY — ORGAN STAB: short stabs (slots 0-3) and held pads (slots 4-7) over the same progression.
    let organ_cm = [(Pitch::C, 3), (Pitch::DSharp, 3), (Pitch::G, 3)];
    let organ_ab = [(Pitch::GSharp, 2), (Pitch::C, 3), (Pitch::DSharp, 3)];
    let organ_eb = [(Pitch::DSharp, 3), (Pitch::G, 3), (Pitch::ASharp, 3)];
    let organ_bb = [(Pitch::ASharp, 2), (Pitch::D, 3), (Pitch::F, 3)];
    let organ_cm_held = [(Pitch::C, 3), (Pitch::G, 3), (Pitch::DSharp, 4)];
    let organ_ab_held = [(Pitch::GSharp, 2), (Pitch::DSharp, 3), (Pitch::C, 4)];
    let organ_eb_held = [(Pitch::DSharp, 3), (Pitch::ASharp, 3), (Pitch::G, 4)];
    let organ_bb_held = [(Pitch::ASharp, 2), (Pitch::F, 3), (Pitch::D, 4)];
    let mut organ_patterns = vec![
        stab_chords(&organ_cm, &[0, 6, 12], 2, 96),
        stab_chords(&organ_ab, &[2, 8, 14], 2, 94),
        stab_chords(&organ_eb, &[0, 4, 10], 2, 96),
        stab_chords(&organ_bb, &[4, 8, 12], 2, 94),
        held_chord(&organ_cm_held, 102),
        held_chord(&organ_ab_held, 102),
        held_chord(&organ_eb_held, 102),
        held_chord(&organ_bb_held, 102),
    ];
    // Bouncing one-cell stabs (slots 8-11) for the choruses and bridge, and two-entry held swells (slots 12-15).
    organ_patterns.extend([
        stab_chords(&organ_cm, &[2, 6, 10, 14], 1, 98),
        stab_chords(&organ_ab, &[1, 5, 9, 13], 1, 98),
        stab_chords(&organ_eb, &[3, 7, 11, 15], 1, 98),
        stab_chords(&organ_bb, &[0, 4, 8, 12], 1, 98),
        stab_chords(&organ_cm_held, &[0, 8], 6, 100),
        stab_chords(&organ_ab_held, &[0, 8], 6, 100),
        stab_chords(&organ_eb_held, &[0, 8], 6, 100),
        stab_chords(&organ_bb_held, &[0, 8], 6, 100),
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
            AutomationTarget::Volume { device: 1 },
            &[(0, 0.82), (48, 0.90), (90, 0.80)],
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
            &[(0, 0.50), (32, 0.56), (72, 0.44), (95, 0.50)],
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

    let mut arp_device = saved_device(
        4,
        DeviceKind::Texzy,
        "GLASS ARP",
        bank_of(&arp_patterns),
        0.48,
    );
    arp_device.texzy.patch = Some("GLASS BELL".to_string());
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
        (Some(4), 4),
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
        (Some(4), 8),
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
    arp_segments.extend(cycle(&[0, 4, 1, 5, 2, 6, 3, 7], 2)); // Verse 2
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
    organ_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Build 1
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus 1
    organ_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    organ_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Verse 2 second half
    organ_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Breakdown 1
    organ_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 2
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
        (Some(12), 2),
        (Some(4), 2),
    ]); // Outro / Ending
    let organ_form = form(&organ_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bass_form);
    place_form(&mut arrangement, 2, &drum_form);
    place_form(&mut arrangement, 3, &string_form);
    place_form(&mut arrangement, 4, &arp_form);
    place_form(&mut arrangement, 5, &organ_form);

    // Song automation, in absolute ticks: 96 per bar and 160 bars = 15360. Every lane walks the whole song from bar 0
    // to the end tick, opening through each build and chorus and closing into the breakdowns and the final stop.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.push(lane(
        AutomationTarget::Master,
        &[
            (t(0), 0.55),
            (t(8), 0.78),
            (t(16), 0.84),
            (t(24), 0.82),
            (t(28), 0.88),
            (t(32), 0.92),
            (t(48), 0.88),
            (t(56), 0.86),
            (t(64), 0.70),
            (t(72), 0.78),
            (t(76), 0.88),
            (t(80), 0.95),
            (t(96), 0.70),
            (t(104), 0.78),
            (t(112), 0.86),
            (t(120), 0.88),
            (t(128), 0.94),
            (t(136), 0.96),
            (t(152), 0.88),
            (t(156), 0.78),
            (t(160), 0.60),
        ],
    ));
    arrangement.track_mut_or_insert(1).automation.push(lane(
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff,
        },
        &[
            (t(0), 0.24),
            (t(4), 0.36),
            (t(8), 0.48),
            (t(16), 0.56),
            (t(24), 0.52),
            (t(28), 0.72),
            (t(32), 0.84),
            (t(40), 0.88),
            (t(48), 0.64),
            (t(56), 0.68),
            (t(64), 0.42),
            (t(72), 0.46),
            (t(76), 0.72),
            (t(80), 0.90),
            (t(88), 0.92),
            (t(96), 0.40),
            (t(100), 0.46),
            (t(104), 0.50),
            (t(112), 0.64),
            (t(120), 0.56),
            (t(128), 0.80),
            (t(132), 0.92),
            (t(136), 0.96),
            (t(144), 0.92),
            (t(152), 0.70),
            (t(156), 0.48),
            (t(160), 0.24),
        ],
    ));
    arrangement.track_mut_or_insert(2).automation.push(lane(
        AutomationTarget::Volume { device: 2 },
        &[
            (t(0), 0.68),
            (t(4), 0.74),
            (t(8), 0.82),
            (t(24), 0.80),
            (t(28), 0.88),
            (t(32), 0.90),
            (t(48), 0.86),
            (t(64), 0.50),
            (t(72), 0.68),
            (t(76), 0.84),
            (t(80), 0.92),
            (t(96), 0.48),
            (t(104), 0.72),
            (t(112), 0.82),
            (t(120), 0.84),
            (t(128), 0.90),
            (t(136), 0.94),
            (t(152), 0.84),
            (t(156), 0.76),
            (t(160), 0.55),
        ],
    ));
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Volume { device: 3 },
            &[
                (t(0), 0.0),
                (t(8), 0.38),
                (t(16), 0.60),
                (t(24), 0.62),
                (t(28), 0.72),
                (t(32), 0.74),
                (t(48), 0.64),
                (t(64), 0.56),
                (t(72), 0.58),
                (t(76), 0.72),
                (t(80), 0.78),
                (t(96), 0.60),
                (t(104), 0.64),
                (t(112), 0.74),
                (t(120), 0.68),
                (t(128), 0.78),
                (t(136), 0.82),
                (t(152), 0.72),
                (t(156), 0.62),
                (t(160), 0.45),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.40),
                (t(16), 0.44),
                (t(24), 0.44),
                (t(28), 0.60),
                (t(32), 0.68),
                (t(48), 0.50),
                (t(64), 0.56),
                (t(72), 0.52),
                (t(76), 0.68),
                (t(80), 0.74),
                (t(96), 0.60),
                (t(104), 0.56),
                (t(112), 0.68),
                (t(120), 0.60),
                (t(128), 0.74),
                (t(136), 0.80),
                (t(152), 0.66),
                (t(156), 0.52),
                (t(160), 0.32),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Volume { device: 4 },
            &[
                (t(0), 0.34),
                (t(4), 0.40),
                (t(8), 0.48),
                (t(16), 0.52),
                (t(24), 0.50),
                (t(28), 0.64),
                (t(32), 0.68),
                (t(48), 0.56),
                (t(64), 0.46),
                (t(72), 0.50),
                (t(76), 0.68),
                (t(80), 0.74),
                (t(96), 0.42),
                (t(104), 0.50),
                (t(112), 0.64),
                (t(120), 0.60),
                (t(128), 0.74),
                (t(136), 0.80),
                (t(152), 0.62),
                (t(156), 0.48),
                (t(160), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.15),
                (t(8), 0.28),
                (t(16), 0.32),
                (t(24), 0.28),
                (t(28), 0.46),
                (t(32), 0.55),
                (t(48), 0.36),
                (t(64), 0.42),
                (t(72), 0.34),
                (t(76), 0.54),
                (t(80), 0.60),
                (t(96), 0.48),
                (t(104), 0.40),
                (t(112), 0.52),
                (t(120), 0.48),
                (t(128), 0.62),
                (t(136), 0.68),
                (t(152), 0.48),
                (t(156), 0.34),
                (t(160), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.push(lane(
        AutomationTarget::Volume { device: 5 },
        &[
            (t(0), 0.0),
            (t(8), 0.36),
            (t(16), 0.55),
            (t(24), 0.54),
            (t(28), 0.64),
            (t(32), 0.68),
            (t(48), 0.58),
            (t(64), 0.46),
            (t(72), 0.52),
            (t(76), 0.66),
            (t(80), 0.72),
            (t(96), 0.52),
            (t(104), 0.56),
            (t(112), 0.68),
            (t(120), 0.62),
            (t(128), 0.74),
            (t(136), 0.78),
            (t(152), 0.64),
            (t(156), 0.52),
            (t(160), 0.38),
        ],
    ));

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
        // 0 — B Dorian hook: octave pops, slides and ghost notes around the beat.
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

    // CEAZY — CLAVINET: short syncopated clavinet chords over the Bm/E/F#m/A vamp and the Em bridge.
    let clav_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let clav_bm7 = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let clav_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let clav_em = [(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let clav_fsh = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let clav_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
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
    let rh_bm = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let rh_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let rh_fsh = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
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
    let rh_em = [(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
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
    let horn_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let horn_fsh = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let horn_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    let horn_bm_final = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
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
            &[(0, 0.50), (32, 0.62), (64, 0.50), (95, 0.55)],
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
            &[(0, 0.40), (24, 0.55), (64, 0.65), (95, 0.45)],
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

    // Song automation, in absolute ticks: 96 per bar, so the song ends at tick 96 * 96 = 9216. Every lane walks the whole
    // song, opening through the intro, rising into each build and chorus, thinning in the breakdowns and settling at the
    // final stop.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.push(lane(
        AutomationTarget::Master,
        &[
            (t(0), 0.52),
            (t(8), 0.72),
            (t(16), 0.80),
            (t(24), 0.78),
            (t(30), 0.86),
            (t(32), 0.90),
            (t(48), 0.86),
            (t(56), 0.76),
            (t(62), 0.88),
            (t(64), 0.94),
            (t(72), 0.92),
            (t(80), 0.80),
            (t(84), 0.84),
            (t(88), 0.90),
            (t(94), 0.88),
            (t(96), 0.62),
        ],
    ));
    // The JUNIOR carries its tone in the voice patch, so the bass's filter movement is the shaper's TONE knob rather
    // than the shared 303 cutoff, which a JUNIOR would not read.
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Volume { device: 1 },
            &[
                (t(0), 0.55),
                (t(4), 0.66),
                (t(8), 0.76),
                (t(16), 0.80),
                (t(24), 0.80),
                (t(30), 0.88),
                (t(32), 0.86),
                (t(48), 0.78),
                (t(56), 0.82),
                (t(62), 0.88),
                (t(64), 0.90),
                (t(72), 0.88),
                (t(80), 0.72),
                (t(84), 0.78),
                (t(88), 0.84),
                (t(94), 0.82),
                (t(96), 0.55),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.45),
                (t(4), 0.60),
                (t(8), 0.68),
                (t(16), 0.72),
                (t(24), 0.70),
                (t(30), 0.82),
                (t(32), 0.86),
                (t(48), 0.74),
                (t(56), 0.76),
                (t(62), 0.86),
                (t(64), 0.90),
                (t(72), 0.88),
                (t(80), 0.68),
                (t(84), 0.74),
                (t(88), 0.82),
                (t(94), 0.80),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.push(lane(
        AutomationTarget::Volume { device: 2 },
        &[
            (t(0), 0.66),
            (t(4), 0.74),
            (t(8), 0.82),
            (t(16), 0.82),
            (t(24), 0.82),
            (t(30), 0.90),
            (t(32), 0.90),
            (t(48), 0.54),
            (t(52), 0.50),
            (t(56), 0.78),
            (t(62), 0.90),
            (t(64), 0.94),
            (t(72), 0.92),
            (t(80), 0.62),
            (t(84), 0.58),
            (t(88), 0.86),
            (t(94), 0.88),
            (t(96), 0.60),
        ],
    ));
    // CEAZY has no shared 303 filter stage either: its phaser DEPTH is the clavinet's filter movement.
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Volume { device: 3 },
            &[
                (t(0), 0.40),
                (t(4), 0.52),
                (t(8), 0.62),
                (t(16), 0.66),
                (t(24), 0.64),
                (t(30), 0.76),
                (t(32), 0.80),
                (t(48), 0.56),
                (t(56), 0.68),
                (t(62), 0.80),
                (t(64), 0.84),
                (t(72), 0.82),
                (t(80), 0.58),
                (t(84), 0.62),
                (t(88), 0.74),
                (t(94), 0.76),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.35),
                (t(4), 0.50),
                (t(8), 0.55),
                (t(16), 0.60),
                (t(24), 0.58),
                (t(30), 0.72),
                (t(32), 0.76),
                (t(48), 0.42),
                (t(56), 0.62),
                (t(62), 0.76),
                (t(64), 0.82),
                (t(72), 0.80),
                (t(80), 0.50),
                (t(84), 0.54),
                (t(88), 0.68),
                (t(94), 0.70),
                (t(96), 0.40),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Volume { device: 4 },
            &[
                (t(0), 0.38),
                (t(4), 0.50),
                (t(8), 0.64),
                (t(16), 0.68),
                (t(24), 0.66),
                (t(30), 0.76),
                (t(32), 0.80),
                (t(48), 0.74),
                (t(56), 0.70),
                (t(62), 0.80),
                (t(64), 0.86),
                (t(72), 0.84),
                (t(80), 0.74),
                (t(84), 0.72),
                (t(88), 0.80),
                (t(94), 0.78),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(4), 0.28),
                (t(8), 0.34),
                (t(16), 0.36),
                (t(24), 0.34),
                (t(30), 0.46),
                (t(32), 0.52),
                (t(48), 0.46),
                (t(56), 0.40),
                (t(62), 0.52),
                (t(64), 0.60),
                (t(72), 0.58),
                (t(80), 0.52),
                (t(84), 0.50),
                (t(88), 0.58),
                (t(94), 0.56),
                (t(96), 0.32),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Volume { device: 5 },
            &[
                (t(0), 0.34),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.50),
                (t(30), 0.68),
                (t(32), 0.76),
                (t(48), 0.42),
                (t(56), 0.54),
                (t(62), 0.74),
                (t(64), 0.84),
                (t(72), 0.82),
                (t(80), 0.62),
                (t(84), 0.66),
                (t(88), 0.78),
                (t(94), 0.80),
                (t(96), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.22),
                (t(16), 0.26),
                (t(24), 0.24),
                (t(30), 0.44),
                (t(32), 0.50),
                (t(48), 0.30),
                (t(56), 0.30),
                (t(62), 0.50),
                (t(64), 0.56),
                (t(72), 0.54),
                (t(80), 0.46),
                (t(84), 0.48),
                (t(88), 0.54),
                (t(94), 0.56),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.0),
                (t(8), 0.08),
                (t(16), 0.12),
                (t(24), 0.10),
                (t(30), 0.24),
                (t(32), 0.30),
                (t(48), 0.14),
                (t(56), 0.16),
                (t(62), 0.30),
                (t(64), 0.36),
                (t(72), 0.34),
                (t(80), 0.26),
                (t(84), 0.28),
                (t(88), 0.32),
                (t(94), 0.34),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.36),
                (t(8), 0.46),
                (t(16), 0.52),
                (t(24), 0.50),
                (t(30), 0.70),
                (t(32), 0.82),
                (t(48), 0.52),
                (t(56), 0.56),
                (t(62), 0.78),
                (t(64), 0.88),
                (t(72), 0.86),
                (t(80), 0.62),
                (t(84), 0.66),
                (t(88), 0.78),
                (t(94), 0.80),
                (t(96), 0.48),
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
    fn there_are_nine_demos_in_order_and_no_two_share_a_name() {
        let demos = songs();
        assert_eq!(demos.len(), 9);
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
            ]
        );
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 9, "two demos share a name");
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
                pattern.steps.iter().any(|step| step.on && step.accent)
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
    fn a_first_run_opens_on_the_slow_acid_line_under_a_new_name() {
        let seeded = seed();
        assert_eq!(seeded.song.as_deref(), Some(NEW_SONG));
        assert_eq!(
            seeded.devices[0].bank.get(0),
            songs()[0].state.devices[0].bank.get(0),
            "the seed is the first demo"
        );
        assert_eq!(songs()[0].name, "Slow Acid");
    }

    #[test]
    fn the_seven_sketches_are_not_full_songs_and_the_two_songs_are() {
        let demos = songs();
        assert_eq!(demos.len(), 9, "seven sketches and two full songs");
        for demo in &demos[..7] {
            assert!(
                !demo.is_full_song(),
                "{} is a single-machine sketch, not a full song",
                demo.name
            );
        }
        assert_eq!(demos[7].name, "Feeling Love");
        assert!(demos[7].is_full_song());
        assert_eq!(demos[8].name, "Stay");
        assert!(demos[8].is_full_song());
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

        // The final bar holds a C-minor chord in the string pad and ends on the crash drum groove.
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
            notes
                .iter()
                .all(|note| matches!(note.pitch, Pitch::C | Pitch::DSharp | Pitch::G)),
            "the final string chord is not C minor"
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
        let has_lane = |target: AutomationTarget| {
            demo.state
                .arrangement
                .tracks
                .iter()
                .flat_map(|track| track.automation.iter())
                .any(|lane| lane.target == target)
        };
        assert!(has_lane(AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff,
        }));
        assert!(has_lane(AutomationTarget::Volume { device: 3 }));
        assert!(has_lane(AutomationTarget::GlobalSend {
            device: 3,
            slot: 0,
        }));
        assert!(has_lane(AutomationTarget::Volume { device: 4 }));
        assert!(has_lane(AutomationTarget::Send { device: 4, slot: 0 }));
        assert!(has_lane(AutomationTarget::Volume { device: 5 }));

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
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                }
            }
        }
        assert!(envelope_count >= 2, "Feeling Love has clip envelopes");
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
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Volume { device: 1 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Volume { device: 2 },
            AutomationTarget::Volume { device: 3 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Volume { device: 4 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(targets.contains(&target), "Stay is missing lane {target:?}");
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
}
