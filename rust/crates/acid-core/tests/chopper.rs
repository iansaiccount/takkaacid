//! The chopper engine: one break cut into a section per grid step and played through the sampler's ten-voice pool.
//!
//! The break is a 600 Hz sine unless a test needs to see *where* in it the read position is — then a slice's output
//! is audible only over that slice's own time span, and `rms` per slice says which section a note played.

use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::{dominant_hz, rms};
use acid_core::chopper::{
    Chopper, ChopperMachine, ChopperStretch, SLICE_BASE, play_in_order, stretch_rate,
};
use acid_core::lfo::Setting;
use acid_core::pattern::{DEFAULT_VELOCITY, Grid, Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::sampler::Tone;
use acid_core::stretch::stretch_offline;

const SR: f32 = 48_000.0;
const TONE_HZ: f32 = 600.0;

fn sine_break(seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * TONE_HZ * i as f32 / SR).sin())
        .collect::<Vec<_>>()
        .into()
}

/// A break whose `count` slices each carry their own frequency, so a slice's rendered audio names which one was
/// struck: slice `i` is a sine at `220 + 60 * i` Hz.
fn per_slice_break(seconds: f32, count: usize) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| {
            let slice = i * count / n;
            let hz = 220.0 + 60.0 * slice as f32;
            (core::f32::consts::TAU * hz * i as f32 / SR).sin()
        })
        .collect::<Vec<_>>()
        .into()
}

/// A break whose `count` slices all carry the same 600 Hz tone at a different level, so every slice note plays the
/// same pitch: slice `i` is `(i + 1) / count` of full scale.
fn scaled_break(seconds: f32, count: usize) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| {
            let slice = i * count / n;
            let level = (slice + 1) as f32 / count as f32;
            level * (core::f32::consts::TAU * TONE_HZ * i as f32 / SR).sin()
        })
        .collect::<Vec<_>>()
        .into()
}

fn open_tone() -> Tone {
    Tone {
        tuning: 0.5,
        cutoff: 1.0,
        resonance: 0.0,
        env_mod: 0.0,
        decay: 1.0,
        accent: 0.0,
    }
}

/// An envelope held at constant full level, so any change in the rendered audio is the source's, not the envelope's.
fn flat_env() -> AmpEnvSettings {
    AmpEnvSettings {
        attack: 0.0,
        decay: 1.0,
        sustain: 1.0,
        release: 0.0,
    }
}

fn chopper_machine(
    sample: Arc<[f32]>,
    bar_start: f32,
    bar_end: f32,
    grid: Grid,
    speed: u8,
) -> ChopperMachine {
    let mut machine = ChopperMachine::new(SR);
    machine.set_break(sample, bar_start, bar_end);
    machine.set_grid(grid);
    machine.set_params(open_tone(), [Setting::default(); 2], speed);
    machine.set_amp_env(flat_env());
    machine
}

fn render_machine(machine: &mut ChopperMachine, samples: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; samples];
    machine.render(&mut out);
    out
}

fn note_at_midi(midi: u8, start: u8, length: u16) -> Note {
    let offset = i32::from(midi) - 12;
    let pitch = Pitch::ALL[offset.rem_euclid(12) as usize];
    let octave = offset.div_euclid(12) as i8;
    Note::new(pitch, octave, 127, false, start, length)
}

fn chopper_with_break() -> Chopper {
    let mut chopper = Chopper::new(SR);
    chopper.set_break(sine_break(1.0), 0.0, 1.0);
    chopper.set_params(open_tone(), [Setting::default(); 2], 1);
    chopper.set_amp_env(flat_env());
    chopper.set_bpm(120.0);
    chopper
}

#[test]
fn slicing_follows_the_grid() {
    let sample = sine_break(2.0);
    let len = sample.len() as f32;
    for grid in Grid::ALL {
        let machine = chopper_machine(Arc::clone(&sample), 0.0, 2.0, grid, 1);
        let n = grid.steps_per_bar();
        let slices = machine.slices();
        assert_eq!(
            slices.len(),
            n,
            "{} divides the bar into {n} slices",
            grid.name()
        );
        let span = len / n as f32;
        assert_eq!(slices[0].start, 0.0);
        assert_eq!(slices[n - 1].end, len, "the last slice ends at the bar end");
        for (i, slice) in slices.iter().enumerate() {
            let start = span * i as f32;
            assert!((slice.start - start).abs() <= 0.5, "slice {i} start");
            assert!(
                (slice.end - slice.start - span).abs() <= 0.5,
                "slice {i} has an equal span"
            );
            if i + 1 < n {
                assert_eq!(slice.end, slices[i + 1].start, "slices are contiguous");
            }
        }
    }

    // A marker change re-slices over the new span.
    let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 2.0, Grid::EighthTriplet, 1);
    machine.set_break(Arc::clone(&sample), 0.5, 1.5);
    let slices = machine.slices();
    assert_eq!(slices.len(), 12);
    assert_eq!(slices[0].start, 0.5 * SR);
    assert_eq!(slices[11].end, 1.5 * SR);
    assert!((slices[0].end - slices[0].start - (SR / 12.0)).abs() <= 0.5);

    // Markers clamp to the break; a zero or reversed span has no slices.
    let clamped = chopper_machine(Arc::clone(&sample), -1.0, 100.0, Grid::Sixteenth, 1);
    assert_eq!(clamped.slices()[0].start, 0.0);
    assert_eq!(clamped.slices()[15].end, len);
    let empty = chopper_machine(Arc::clone(&sample), 0.75, 0.25, Grid::Sixteenth, 1);
    assert!(empty.slices().is_empty());
    assert!(ChopperMachine::new(SR).slices().is_empty());
}

#[test]
fn a_note_plays_only_its_slice() {
    let sample = per_slice_break(1.0, 16);
    let full = sample.len();
    let span = full / 16;
    let mut machine = chopper_machine(sample, 0.0, 1.0, Grid::Sixteenth, 1);
    let slices = machine.slices().to_vec();
    assert_eq!(slices.len(), 16);
    assert_eq!(slices[0].start, 0.0);
    assert_eq!(slices[15].end, full as f32);

    let struck = 5usize;
    machine.note_on(SLICE_BASE + struck as u8, 1.0);
    assert_eq!(machine.sounding(), 1, "the slice note strikes a voice");

    let out = render_machine(&mut machine, full);
    // Slice 5's own tone is 220 + 60 * 5 = 520 Hz: the note plays section 5 and no other section's material.
    let hz = dominant_hz(&out[100..1_300], SR);
    assert!(
        (hz - 520.0).abs() < 20.0,
        "slice 5 plays its own 520 Hz section, got {hz}"
    );
    assert!(
        rms(&out[100..span - 600]) > 0.1,
        "the slice sounds over its span"
    );
    assert!(
        rms(&out[span + 600..span + 1_600]) < 0.005,
        "the slice ends at its span, got {}",
        rms(&out[span + 600..span + 1_600])
    );
    assert!(
        rms(&out[2 * span..full]) < 0.005,
        "nothing plays after the slice"
    );

    // A different slice note plays a different section of the same break.
    let mut first = chopper_machine(per_slice_break(1.0, 16), 0.0, 1.0, Grid::Sixteenth, 1);
    first.note_on(SLICE_BASE, 1.0);
    let first_out = render_machine(&mut first, full);
    let first_hz = dominant_hz(&first_out[100..1_300], SR);
    assert!(
        (first_hz - 220.0).abs() < 20.0,
        "slice 0 plays its own 220 Hz section, got {first_hz}"
    );

    // Out-of-range notes start no voice.
    let mut out_of_range = chopper_machine(sine_break(1.0), 0.0, 1.0, Grid::Sixteenth, 1);
    out_of_range.note_on(SLICE_BASE - 1, 1.0);
    assert_eq!(
        out_of_range.sounding(),
        0,
        "below the slice base is ignored"
    );
    out_of_range.note_on(SLICE_BASE + 16, 1.0);
    assert_eq!(out_of_range.sounding(), 0, "past the last slice is ignored");
    assert!(out_of_range.strike(SLICE_BASE + 16, 1.0, false).is_none());

    // The slice count follows the grid: 12 slices leaves MIDI 36 + 12 out of range and 36 + 11 in range.
    let mut triplet = chopper_machine(sine_break(1.0), 0.0, 1.0, Grid::EighthTriplet, 1);
    triplet.note_on(SLICE_BASE + 12, 1.0);
    assert_eq!(triplet.sounding(), 0);
    triplet.note_on(SLICE_BASE + 11, 1.0);
    assert_eq!(triplet.sounding(), 1);
}

#[test]
fn speed_is_repitch_not_pitch_tracking() {
    let sample = sine_break(1.0);
    // Grid Sixteenth over 1 s: slice 0 is samples 0..3000.
    let render_at = |speed: u8| {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, speed);
        machine.note_on(SLICE_BASE, 1.0);
        render_machine(&mut machine, 7_000)
    };
    let half = render_at(0);
    let norm = render_at(1);
    let double = render_at(2);

    let half_hz = dominant_hz(&half[100..1_300], SR);
    let norm_hz = dominant_hz(&norm[100..1_300], SR);
    let double_hz = dominant_hz(&double[100..1_300], SR);
    assert!(
        (norm_hz - TONE_HZ).abs() < 25.0,
        "NORM plays the break at its native rate, got {norm_hz}"
    );
    assert!(
        (double_hz - 2.0 * TONE_HZ).abs() < 50.0,
        "DOUBLE plays an octave up, got {double_hz}"
    );
    assert!(
        (half_hz - TONE_HZ / 2.0).abs() < 15.0,
        "HALF plays an octave down, got {half_hz}"
    );

    // The region is consumed at that rate: DOUBLE is done by sample 1500, NORM by 3000, HALF still runs at 5000.
    assert!(
        rms(&double[1_800..2_400]) < 0.005,
        "DOUBLE finishes its slice in half the time"
    );
    assert!(
        rms(&norm[1_800..2_400]) > 0.1,
        "NORM still plays inside its slice"
    );
    assert!(
        rms(&norm[3_600..5_400]) < 0.005,
        "NORM finishes at the slice boundary"
    );
    assert!(
        rms(&half[3_600..5_400]) > 0.1,
        "HALF stretches the slice over double the time"
    );

    // Different slice notes at the same speed select the slice only: the slice's level changes, the pitch ratio never.
    let scaled = scaled_break(1.0, 16);
    let render_slice = |slice: u8| {
        let mut machine = chopper_machine(Arc::clone(&scaled), 0.0, 1.0, Grid::Sixteenth, 1);
        machine.note_on(SLICE_BASE + slice, 1.0);
        render_machine(&mut machine, 48_000)
    };
    let first = render_slice(0);
    let fifth = render_slice(5);
    let first_hz = dominant_hz(&first[100..1_300], SR);
    let fifth_hz = dominant_hz(&fifth[100..1_300], SR);
    assert!(
        (first_hz - TONE_HZ).abs() < 25.0,
        "slice 0 plays native, got {first_hz}"
    );
    assert!(
        (fifth_hz - TONE_HZ).abs() < 25.0,
        "slice 5 plays native, got {fifth_hz}"
    );
    assert!(
        (first_hz - fifth_hz).abs() < 1.0,
        "the slice note changes the section, never the pitch ratio"
    );
    let level_ratio = rms(&fifth[100..2_400]) / rms(&first[100..2_400]);
    assert!(
        (level_ratio - 6.0).abs() < 0.6,
        "slice 5 is six times slice 0's level, got {level_ratio}"
    );
    assert!(
        rms(&fifth[3_600..4_800]) < 0.005,
        "both slices end at the same span"
    );
}

#[test]
fn tails_overlap_across_slices() {
    // Grid Sixteenth over 8 s: each slice is 0.5 s, long enough to outlast the release.
    let sample = sine_break(8.0);
    let mut machine = chopper_machine(sample, 0.0, 8.0, Grid::Sixteenth, 1);
    machine.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 1.0,
        sustain: 1.0,
        release: 0.75, // ~298 ms
    });

    machine.note_on(SLICE_BASE, 1.0);
    assert_eq!(machine.sounding(), 1);
    let _ = render_machine(&mut machine, 4_800);

    machine.note_on(SLICE_BASE + 1, 1.0);
    assert_eq!(
        machine.sounding(),
        2,
        "the next slice strikes while the first still sounds"
    );
    let both = render_machine(&mut machine, 4_800);
    assert!(rms(&both) > 0.1, "both slices sound together");

    machine.note_off(SLICE_BASE);
    machine.note_off(SLICE_BASE + 1);
    assert_eq!(
        machine.sounding(),
        2,
        "a released voice still sounds its tail"
    );
    let early = render_machine(&mut machine, 4_800);
    let late = render_machine(&mut machine, 4_800);
    let early_level = rms(&early);
    let late_level = rms(&late);
    assert!(
        early_level > 0.1,
        "the tail is audible at the start of the release, got {early_level}"
    );
    assert!(
        late_level > 0.0,
        "the release is still fading, got {late_level}"
    );
    assert!(
        early_level > late_level * 1.3,
        "the amp envelope fades the tail: {early_level} then {late_level}"
    );

    let tail = render_machine(&mut machine, 14_400);
    assert_eq!(
        machine.sounding(),
        0,
        "the release finishes and the voices go idle"
    );
    let quiet = rms(&tail[6_000..]);
    assert!(quiet < 0.005, "silence after the release, got {quiet}");
}

#[test]
fn grid_change_reslices_and_keeps_a_sounding_voice() {
    let sample = sine_break(1.0);
    let mut machine = chopper_machine(sample, 0.0, 1.0, Grid::Sixteenth, 1);
    assert_eq!(machine.slices().len(), 16);

    machine.note_on(SLICE_BASE, 1.0);
    assert_eq!(machine.sounding(), 1);
    // The old slice 0 is samples 0..3000; the 32-step grid would make it 0..1500.
    machine.set_grid(Grid::ThirtySecond);
    assert_eq!(machine.slices().len(), 32, "the grid re-slices the table");
    assert_eq!(machine.sounding(), 1, "the struck voice keeps sounding");

    let out = render_machine(&mut machine, 6_000);
    assert!(
        rms(&out[1_800..2_400]) > 0.1,
        "the struck voice kept its old 1/16 region"
    );
    assert!(
        rms(&out[3_600..5_400]) < 0.005,
        "the struck voice ends where its old region ended"
    );

    // The next note uses the new slice count: the 32nd slice is now reachable.
    machine.note_on(SLICE_BASE + 31, 1.0);
    assert_eq!(
        machine.sounding(),
        2,
        "MIDI 36 + 31 starts a voice on the 1/32 grid"
    );
}

#[test]
fn set_pattern_reslices_the_chopper_to_the_pattern_grid() {
    let mut chopper = chopper_with_break();
    // On the 1/32 grid the last slice is MIDI 36 + 31; that note only exists once set_pattern re-slices.
    let mut pattern = Pattern::empty_in(Grid::ThirtySecond);
    assert!(
        pattern
            .add_note(note_at_midi(SLICE_BASE + 31, 0, 1))
            .is_some()
    );
    chopper.set_pattern(Arc::new(pattern));
    chopper.start();
    let mut out = vec![0.0f32; 4_000];
    chopper.render(&mut out);
    assert!(
        rms(&out[..2_400]) > 0.01,
        "the 32nd slice triggers once the pattern's grid re-slices the engine"
    );

    // A note outside the new grid's slice range stays silent.
    let mut chopper = chopper_with_break();
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    assert!(
        pattern
            .add_note(note_at_midi(SLICE_BASE + 16, 0, 1))
            .is_some()
    );
    chopper.set_pattern(Arc::new(pattern));
    chopper.start();
    let mut out = vec![0.0f32; 4_000];
    chopper.render(&mut out);
    assert!(
        rms(&out) < 0.005,
        "MIDI 36 + 16 has no slice on the 1/16 grid"
    );
}

#[test]
fn play_in_order_is_every_slice_once_in_order() {
    for grid in Grid::ALL {
        let pattern = play_in_order(grid);
        let notes: Vec<Note> = pattern.notes().copied().collect();
        assert_eq!(
            notes.len(),
            grid.steps_per_bar(),
            "{} has one note per slice",
            grid.name()
        );
        for (i, note) in notes.iter().enumerate() {
            assert_eq!(
                note.midi(),
                i32::from(SLICE_BASE) + i as i32,
                "slice {i} is MIDI 36+{i}"
            );
            assert_eq!(usize::from(note.start), i, "slice {i} starts on cell {i}");
            assert_eq!(note.length, 1, "each slice holds one cell");
            assert_eq!(note.velocity, DEFAULT_VELOCITY);
            assert!(!note.accent, "the default plays every slice plainly");
        }
    }
}

fn stretched_with(
    sample: &[f32],
    speed: u8,
    tempo_bpm: f32,
    tuning_knob: f32,
    transpose: i32,
) -> Arc<ChopperStretch> {
    let rate = stretch_rate(tempo_bpm, speed, tuning_knob, transpose);
    Arc::new(ChopperStretch {
        speed,
        tempo_bpm,
        tuning_knob,
        transpose,
        sample_rate: SR,
        sample: stretch_offline(sample, SR, rate).into(),
    })
}

fn stretched_for(sample: &[f32], speed: u8) -> Arc<ChopperStretch> {
    stretched_with(sample, speed, acid_core::timing::DEFAULT_BPM, 0.5, 0)
}

#[test]
fn stretch_mode_keeps_pitch_while_speed_repitches() {
    let sample = sine_break(1.0);
    let render_at_half = |stretch: bool| {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 0);
        machine.set_stretched(Some(stretched_for(&sample, 0)));
        machine.set_stretch(stretch);
        machine.note_on(SLICE_BASE, 1.0);
        render_machine(&mut machine, 7_000)
    };
    let norm = {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
        machine.note_on(SLICE_BASE, 1.0);
        render_machine(&mut machine, 7_000)
    };
    let stretched = render_at_half(true);
    let tape = render_at_half(false);

    let stretched_hz = dominant_hz(&stretched[100..1_300], SR);
    assert!(
        (stretched_hz - TONE_HZ).abs() < 20.0,
        "STRETCH HALF keeps the break's 600 Hz pitch, got {stretched_hz}"
    );
    let tape_hz = dominant_hz(&tape[100..1_300], SR);
    assert!(
        (tape_hz - TONE_HZ / 2.0).abs() < 20.0,
        "SPEED HALF repitches an octave down, got {tape_hz}"
    );

    // STRETCH HALF lasts about twice the NORM slice (3000 samples -> 6000), while NORM has ended by then.
    assert!(
        rms(&stretched[3_600..5_400]) > 0.1,
        "STRETCH HALF still plays its second half, got {}",
        rms(&stretched[3_600..5_400])
    );
    assert!(
        rms(&norm[3_600..5_400]) < 0.005,
        "NORM ends at its 3000-sample slice boundary, got {}",
        rms(&norm[3_600..5_400])
    );
    assert!(
        rms(&stretched[6_600..7_000]) < 0.005,
        "STRETCH HALF ends at twice the NORM slice, got {}",
        rms(&stretched[6_600..7_000])
    );
    assert!(
        rms(&tape[3_600..5_400]) > 0.1,
        "tape HALF also lasts twice the NORM slice"
    );
}

#[test]
fn stretch_mode_at_norm_is_the_original_playback() {
    let sample = sine_break(1.0);
    let mut tape = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    tape.note_on(SLICE_BASE, 1.0);
    let tape_out = render_machine(&mut tape, 4_000);

    let mut stretched = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    stretched.set_stretched(Some(stretched_for(&sample, 1)));
    stretched.set_stretch(true);
    stretched.note_on(SLICE_BASE, 1.0);
    let stretched_out = render_machine(&mut stretched, 4_000);

    assert_eq!(
        stretched_out, tape_out,
        "NORM reads the original sample in either mode"
    );
    let hz = dominant_hz(&stretched_out[100..1_300], SR);
    assert!(
        (hz - TONE_HZ).abs() < 25.0,
        "NORM plays the break at its native pitch, got {hz}"
    );
    assert!(rms(&stretched_out[100..2_400]) > 0.1);
    assert!(rms(&stretched_out[3_600..4_000]) < 0.005);
}

#[test]
fn stretch_mode_maps_slices_onto_the_stretched_break() {
    let sample = per_slice_break(1.0, 16);
    let stretched = stretched_for(&sample, 2);
    let scale = stretched.sample.len() as f32 / sample.len() as f32;
    let mut machine = chopper_machine(sample, 0.0, 1.0, Grid::Sixteenth, 2);
    let slice = machine.slices()[1];
    machine.set_stretched(Some(stretched));
    machine.set_stretch(true);
    machine.note_on(SLICE_BASE + 1, 1.0);
    let out = render_machine(&mut machine, 4_000);

    // Slice 1's 280 Hz section is samples 3000..6000 of the input; at DOUBLE the rendition scales those boundaries.
    let start = (slice.start * scale).round() as usize;
    let end = (slice.end * scale).round() as usize;
    assert!(
        (start as i64 - 1_500).abs() <= 2 && (end as i64 - 3_000).abs() <= 2,
        "slice 1 maps to 1500..3000 in the half-length rendition, got {start}..{end}"
    );
    let hz = dominant_hz(&out[100..1_300], SR);
    assert!(
        (hz - 280.0).abs() < 20.0,
        "slice 1 plays its own 280 Hz section at DOUBLE, got {hz}"
    );
    let span = end - start;
    assert!(
        rms(&out[100..span - 100]) > 0.1,
        "the mapped slice sounds over its scaled span, got {}",
        rms(&out[100..span - 100])
    );
    assert!(
        rms(&out[span + 100..span + 700]) < 0.005,
        "the mapped slice ends at its scaled boundary, got {}",
        rms(&out[span + 100..span + 700])
    );
    assert!(
        rms(&out[span + 1_000..4_000]) < 0.005,
        "nothing plays after the mapped slice"
    );
}

#[test]
fn stretch_mode_falls_back_to_speed_without_a_rendition() {
    let sample = sine_break(1.0);
    for speed in [0u8, 2u8] {
        let render = |stretch: bool| {
            let mut machine =
                chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, speed);
            machine.set_stretch(stretch);
            machine.note_on(SLICE_BASE, 1.0);
            render_machine(&mut machine, 7_000)
        };
        let tape = render(false);
        let missing = render(true);
        assert_eq!(
            missing, tape,
            "speed {speed}: a missing rendition falls back to tape speed"
        );
        assert!(
            rms(&missing) > 0.05,
            "speed {speed}: the fallback is audible, got {}",
            rms(&missing)
        );
    }
}

#[test]
fn stretch_mode_falls_back_when_a_rendition_has_the_wrong_length() {
    let sample = sine_break(1.0);
    for speed in [0u8, 2u8] {
        let render = |stretch: bool, wrong_length: bool| {
            let mut machine =
                chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, speed);
            if wrong_length {
                let wrong = ChopperStretch {
                    speed,
                    tempo_bpm: acid_core::timing::DEFAULT_BPM,
                    tuning_knob: 0.5,
                    transpose: 0,
                    sample_rate: SR,
                    sample: Arc::clone(&sample),
                };
                machine.set_stretched(Some(Arc::new(wrong)));
            }
            machine.set_stretch(stretch);
            machine.note_on(SLICE_BASE, 1.0);
            render_machine(&mut machine, 7_000)
        };
        let tape = render(false, false);
        let refusal = render(true, true);
        assert_eq!(
            refusal, tape,
            "speed {speed}: a wrong-length rendition (a refused stretch returning the input) falls back to tape speed"
        );
    }
}

#[test]
fn stretch_mode_falls_back_when_a_rendition_has_a_stale_key() {
    let sample = sine_break(1.0);
    let default_bpm = acid_core::timing::DEFAULT_BPM;
    let valid = stretched_with(&sample, 0, default_bpm, 0.5, 0);
    let stale = [
        (
            "speed",
            ChopperStretch {
                speed: 2,
                tempo_bpm: default_bpm,
                tuning_knob: 0.5,
                transpose: 0,
                sample_rate: SR,
                sample: Arc::clone(&valid.sample),
            },
        ),
        (
            "tempo",
            ChopperStretch {
                speed: 0,
                tempo_bpm: default_bpm + 1.0,
                tuning_knob: 0.5,
                transpose: 0,
                sample_rate: SR,
                sample: Arc::clone(&valid.sample),
            },
        ),
        (
            "tuning",
            ChopperStretch {
                speed: 0,
                tempo_bpm: default_bpm,
                tuning_knob: 0.75,
                transpose: 0,
                sample_rate: SR,
                sample: Arc::clone(&valid.sample),
            },
        ),
        (
            "transpose",
            ChopperStretch {
                speed: 0,
                tempo_bpm: default_bpm,
                tuning_knob: 0.5,
                transpose: 6,
                sample_rate: SR,
                sample: Arc::clone(&valid.sample),
            },
        ),
        (
            "sample_rate",
            ChopperStretch {
                speed: 0,
                tempo_bpm: default_bpm,
                tuning_knob: 0.5,
                transpose: 0,
                sample_rate: SR * 2.0,
                sample: Arc::clone(&valid.sample),
            },
        ),
    ];
    let tape = {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 0);
        machine.note_on(SLICE_BASE, 1.0);
        render_machine(&mut machine, 7_000)
    };
    for (field, rendition) in stale {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 0);
        machine.set_stretched(Some(Arc::new(rendition)));
        machine.set_stretch(true);
        machine.note_on(SLICE_BASE, 1.0);
        let out = render_machine(&mut machine, 7_000);
        assert_eq!(
            out, tape,
            "a rendition with the wrong {field} falls back to tape speed"
        );
    }
}

#[test]
fn stretch_is_sampled_at_note_on() {
    let sample = sine_break(1.0);
    let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 0);
    machine.set_stretched(Some(stretched_for(&sample, 1)));
    // Struck in SPEED HALF: 300 Hz, lasting twice the NORM slice.
    machine.note_on(SLICE_BASE, 1.0);
    machine.set_stretch(true);
    machine.set_params(open_tone(), [Setting::default(); 2], 1);
    let held = render_machine(&mut machine, 7_000);

    let held_hz = dominant_hz(&held[100..1_300], SR);
    assert!(
        (held_hz - TONE_HZ / 2.0).abs() < 15.0,
        "the held voice keeps the speed it was struck with, got {held_hz}"
    );
    assert!(
        rms(&held[3_600..5_400]) > 0.1,
        "the held voice still runs at tape HALF's length, got {}",
        rms(&held[3_600..5_400])
    );
    assert!(
        rms(&held[6_600..7_000]) < 0.005,
        "the held voice still ends at tape HALF's time"
    );

    // The next note uses the mode and speed now in force: STRETCH NORM is the original slice.
    machine.note_on(SLICE_BASE, 1.0);
    let next = render_machine(&mut machine, 4_000);
    let next_hz = dominant_hz(&next[100..1_300], SR);
    assert!(
        (next_hz - TONE_HZ).abs() < 20.0,
        "the next note obeys STRETCH NORM, got {next_hz}"
    );
    assert!(
        rms(&next[3_600..4_000]) < 0.005,
        "the next note lasts the NORM slice, got {}",
        rms(&next[3_600..4_000])
    );
}

#[test]
fn tempo_scales_tape_pitch() {
    let sample = sine_break(1.0);
    let render_at = |bpm: f32| {
        let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
        machine.set_bpm(bpm);
        machine.note_on(SLICE_BASE, 1.0);
        render_machine(&mut machine, 4_000)
    };
    let fast = render_at(260.0);
    let slow = render_at(65.0);
    let fast_hz = dominant_hz(&fast[100..1_300], SR);
    let slow_hz = dominant_hz(&slow[100..1_300], SR);
    assert!(
        (fast_hz - 2.0 * TONE_HZ).abs() < 50.0,
        "double tempo plays the break an octave up in SPEED mode, got {fast_hz}"
    );
    assert!(
        (slow_hz - TONE_HZ / 2.0).abs() < 25.0,
        "half tempo plays the break an octave down in SPEED mode, got {slow_hz}"
    );
}

#[test]
fn stretch_mode_keeps_pitch_across_tempo_and_scales_duration() {
    let sample = sine_break(1.0);
    let mut fast = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    fast.set_bpm(260.0);
    fast.set_stretched(Some(stretched_with(&sample, 1, 260.0, 0.5, 0)));
    fast.set_stretch(true);
    fast.note_on(SLICE_BASE, 1.0);
    let fast_out = render_machine(&mut fast, 4_000);
    let fast_hz = dominant_hz(&fast_out[100..1_300], SR);
    assert!(
        (fast_hz - TONE_HZ).abs() < 20.0,
        "STRETCH keeps the break's pitch at double tempo, got {fast_hz}"
    );
    assert!(
        rms(&fast_out[1_800..2_400]) < 0.005,
        "STRETCH halves the slice's duration at double tempo, got {}",
        rms(&fast_out[1_800..2_400])
    );

    let mut slow = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    slow.set_bpm(65.0);
    slow.set_stretched(Some(stretched_with(&sample, 1, 65.0, 0.5, 0)));
    slow.set_stretch(true);
    slow.note_on(SLICE_BASE, 1.0);
    let slow_out = render_machine(&mut slow, 7_000);
    let slow_hz = dominant_hz(&slow_out[100..1_300], SR);
    assert!(
        (slow_hz - TONE_HZ).abs() < 20.0,
        "STRETCH keeps the break's pitch at half tempo, got {slow_hz}"
    );
    assert!(
        rms(&slow_out[3_600..5_400]) > 0.1,
        "STRETCH stretches the slice at half tempo, got {}",
        rms(&slow_out[3_600..5_400])
    );
}

#[test]
fn stretch_mode_transpose_pitches_without_changing_duration() {
    let sample = sine_break(1.0);
    let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    machine.set_transpose(12);
    machine.set_stretched(Some(stretched_with(
        &sample,
        1,
        acid_core::timing::DEFAULT_BPM,
        0.5,
        12,
    )));
    machine.set_stretch(true);
    machine.note_on(SLICE_BASE, 1.0);
    let out = render_machine(&mut machine, 4_000);
    let hz = dominant_hz(&out[100..1_300], SR);
    assert!(
        (hz - 2.0 * TONE_HZ).abs() < 50.0,
        "TRANS +12 raises STRETCH's pitch an octave, got {hz}"
    );
    assert!(
        rms(&out[2_400..2_900]) > 0.05 && rms(&out[3_600..4_000]) < 0.005,
        "TRANS leaves STRETCH's duration at the NORM slice: {} then {}",
        rms(&out[2_400..2_900]),
        rms(&out[3_600..4_000])
    );
}

#[test]
fn stretch_mode_tuning_pitches_without_changing_duration() {
    let sample = sine_break(1.0);
    let mut machine = chopper_machine(Arc::clone(&sample), 0.0, 1.0, Grid::Sixteenth, 1);
    let mut tone = open_tone();
    tone.tuning = 1.0;
    machine.set_params(tone, [Setting::default(); 2], 1);
    machine.set_stretched(Some(stretched_with(
        &sample,
        1,
        acid_core::timing::DEFAULT_BPM,
        1.0,
        0,
    )));
    machine.set_stretch(true);
    machine.note_on(SLICE_BASE, 1.0);
    let out = render_machine(&mut machine, 4_000);
    let hz = dominant_hz(&out[100..1_300], SR);
    assert!(
        (hz - 2.0 * TONE_HZ).abs() < 50.0,
        "TUNING at the top raises STRETCH's pitch an octave, got {hz}"
    );
    assert!(
        rms(&out[2_400..2_900]) > 0.05 && rms(&out[3_600..4_000]) < 0.005,
        "TUNING leaves STRETCH's duration at the NORM slice: {} then {}",
        rms(&out[2_400..2_900]),
        rms(&out[3_600..4_000])
    );
}
