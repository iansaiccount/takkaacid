use acid_core::bank::PatternBank;
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::Pitch;

use crate::arrangement::{Arrangement, ClipRef, Placement};
use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget, ClipEnvelope, Curve};
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::persist::{Knobs, Mix, SavedDevice, SavedSlot};

/// Patterns as the bank a device loads: `A1` onward, and the rest of the bank empty.
pub(super) fn bank_of(patterns: &[Pattern]) -> PatternBank {
    let mut bank = PatternBank::new_empty();
    for (slot, pattern) in patterns.iter().enumerate() {
        bank.replace(slot, *pattern);
    }
    bank
}

/// One authored step: where it sits in the bar, what it plays, how many octaves up, and its flags.
///
/// The flags are a little language so the tables below read like a sequencer grid: `a` accent, `s` slide, `g` ghost note
/// (a soft one, the breath between the loud ones a funk line lives on).
pub(super) type Hit = (usize, Pitch, i8, &'static str);

/// A phrase from a table of hits; every step not named is a rest.
pub(super) fn line(grid: Grid, hits: &[Hit]) -> Pattern {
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
pub(super) const GHOST: u8 = 60;

/// Eight variations from two authored lines: each line as written, the same an octave either way, and a sparser reading
/// of each — the one to build a break on. The pattern knob has somewhere to go without eight phrases to maintain.
pub(super) fn variations(main: Pattern, fill: Pattern) -> [Pattern; 8] {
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
pub(super) fn sparser(pattern: Pattern) -> Pattern {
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
pub(super) type Strike = (Drum, &'static [usize], &'static [usize]);

/// A bar of drums from a table of strikes; every step the table does not name is a rest.
///
/// Every strike goes through [`Step::hit`], the only writer of the two masks and of `on`, so a groove cannot draw a cell
/// the machine does not sound — a table written with `Step::note` would be a bar of rests with a grid that looked full.
pub(super) fn bar(grid: Grid, strikes: &[Strike]) -> Pattern {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for &(drum, hits, accents) in strikes {
        for &at in hits {
            steps[at].hit(drum, accents.contains(&at));
        }
    }
    Pattern::from_steps_in(grid, steps)
}

/// The same bar with one voice taken out: the break a groove needs, without a second table to keep in step.
pub(super) fn without(pattern: Pattern, drum: Drum) -> Pattern {
    let mut pattern = pattern;
    // Only the bar: every slot above `len()` is a rest, and walking the table would touch slots the bar does not hold.
    for step in pattern.iter_mut() {
        step.clear_hit(drum);
    }
    pattern
}

/// The same bar with one voice also struck on more steps: the busier reading of a groove.
pub(super) fn also(pattern: Pattern, drum: Drum, hits: &[usize], accented: bool) -> Pattern {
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
pub(super) fn drum_variations(groove: Pattern, turnaround: Pattern) -> [Pattern; 8] {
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
pub(super) mod patches {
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

/// One authored note of a polyphonic bar: start cell, pitch, octave, length in cells, velocity and accent.
pub(super) type PlayedNote = (usize, Pitch, i8, u16, u8, bool);

/// One authored step of a monophonic bar: start cell, pitch, octave, length in cells, velocity and accent.
pub(super) type MonoStep = (usize, Pitch, i8, u8, u8, bool);

/// A sixteenth-grid bar of notes; every step or slot the table does not name is silent.
pub(super) fn note_bar(table: &[PlayedNote]) -> Pattern {
    note_bar_on(Grid::Sixteenth, table)
}

/// A bar of notes on `grid`, so a roll can sit on the thirty-second grid.
pub(super) fn note_bar_on(grid: Grid, table: &[PlayedNote]) -> Pattern {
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
pub(super) fn slice_bar(table: &[(usize, u8)]) -> Pattern {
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

/// A broken chord figure on the sixteenth grid: [`broken_chord_on`] with `Grid::Sixteenth`.
pub(super) fn broken_chord(
    chord: &[(Pitch, i8)],
    starts: &[usize],
    length: u16,
    velocity: u8,
) -> Pattern {
    broken_chord_on(Grid::Sixteenth, chord, starts, length, velocity)
}

/// A chord figure on `grid`: the voicing at each start, held `length` cells, accented on the beat.
pub(super) fn chord_stabs_on(
    grid: Grid,
    chord: &[(Pitch, i8)],
    starts: &[usize],
    length: u16,
    velocity: u8,
) -> Pattern {
    let mut pattern = Pattern::empty_in(grid);
    for &start in starts {
        add_chord(
            &mut pattern,
            start,
            length,
            velocity,
            grid.is_beat(start),
            chord,
        );
    }
    pattern
}

/// A broken chord figure on `grid`: the voicing's notes in order over `starts`, each held `length` cells and accented
/// on the beat.
pub(super) fn broken_chord_on(
    grid: Grid,
    chord: &[(Pitch, i8)],
    starts: &[usize],
    length: u16,
    velocity: u8,
) -> Pattern {
    let mut pattern = Pattern::empty_in(grid);
    for (index, &start) in starts.iter().enumerate() {
        let (pitch, octave) = chord[index % chord.len()];
        pattern
            .add_note(Note::new(
                pitch,
                octave,
                velocity,
                grid.is_beat(start),
                start as u8,
                length,
            ))
            .expect("a demo bar fits its notes");
    }
    pattern
}

/// A held one-bar chord on `grid`.
pub(super) fn held_chord_on(grid: Grid, chord: &[(Pitch, i8)], velocity: u8) -> Pattern {
    let mut pattern = Pattern::empty_in(grid);
    add_chord(
        &mut pattern,
        0,
        grid.steps_per_bar() as u16,
        velocity,
        false,
        chord,
    );
    pattern
}

/// Add one triad to `pattern` at `start`, held for `length` cells.
pub(super) fn add_chord(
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

/// A held one-bar chord on the sixteenth grid: [`held_chord_on`] with `Grid::Sixteenth`.
pub(super) fn held_chord(chord: &[(Pitch, i8)], velocity: u8) -> Pattern {
    held_chord_on(Grid::Sixteenth, chord, velocity)
}

/// Short chord stabs on the sixteenth grid: [`chord_stabs_on`] with `Grid::Sixteenth`.
pub(super) fn stab_chords(
    chord: &[(Pitch, i8)],
    starts: &[usize],
    length: u16,
    velocity: u8,
) -> Pattern {
    chord_stabs_on(Grid::Sixteenth, chord, starts, length, velocity)
}

/// A sixteenth-note arpeggio over four chord tones, accented on the beat.
pub(super) fn arp_bar(tones: &[(Pitch, i8)], velocity: u8) -> Pattern {
    const ORDER: [usize; 16] = [0, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2, 3];
    arp_bar_in_order(tones, velocity, &ORDER)
}

/// A sixteenth-note arpeggio over four chord tones in a chosen order, accented on the beat.
pub(super) fn arp_bar_in_order(
    tones: &[(Pitch, i8)],
    velocity: u8,
    order: &[usize; 16],
) -> Pattern {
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
pub(super) fn saved_device(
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
pub(super) fn effect_slot(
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
        knobs[0], knobs[1], knobs[2], launch[3], launch[4], launch[5], launch[6], launch[7],
        launch[8],
    ];
    slot.switches = switches;
    slot
}

/// One strip's mix: slot 0 carrying `slot`, its send at `send`, and the two rack sends at `global_sends`.
pub(super) fn strip_mix(slot: SavedSlot, send: f32, global_sends: [f32; 2]) -> Mix {
    Mix {
        slots: [slot, SavedSlot::default()],
        sends: [send, 0.0],
        global_sends,
        ..Mix::default()
    }
}

/// One lane's bar-by-bar form from `(slot, bars)` runs; `None` leaves the bars empty and adjacent equal slots merge.
pub(super) fn form(segments: &[(Option<usize>, usize)]) -> Vec<Option<usize>> {
    segments
        .iter()
        .flat_map(|&(slot, bars)| std::iter::repeat_n(slot, bars))
        .collect()
}

/// A slot cycle, one bar per slot, repeated `times` times.
pub(super) fn cycle(slots: &[usize], times: usize) -> Vec<(Option<usize>, usize)> {
    (0..times)
        .flat_map(|_| slots.iter().map(|&slot| (Some(slot), 1)))
        .collect()
}

/// Place a lane's bars from a per-bar bank-slot form; `None` leaves a bar empty, and adjacent equal slots merge.
pub(super) fn place_form(arrangement: &mut Arrangement, device: usize, form: &[Option<usize>]) {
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
pub(super) fn points(pairs: &[(u32, f32)]) -> Vec<AutomationPoint> {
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
pub(super) fn lane(target: AutomationTarget, pairs: &[(u32, f32)]) -> AutomationLane {
    let mut lane = AutomationLane::new(target);
    lane.points = points(pairs);
    lane
}

/// A one-bar clip envelope.
pub(super) fn clip_envelope(target: AutomationTarget, pairs: &[(u32, f32)]) -> ClipEnvelope {
    let mut envelope = ClipEnvelope::new(target);
    envelope.points = points(pairs);
    envelope
}
