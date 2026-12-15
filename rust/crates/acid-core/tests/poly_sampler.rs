//! The poly sampler: any number of notes up to the bar's cap, each with its own whole-cell length, played on the same
//! ten voices and tone as the mono sampler.

use std::sync::Arc;

use acid_core::analysis::{brightness, dominant_hz, rms};
use acid_core::delay::Division;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::pattern::{Grid, Note, Pattern};
use acid_core::pitch::{Pitch, midi_to_hz};
use acid_core::sampler::{Patch, PolySampler, Region, Tone, VOICES, Zone};

const SR: f32 = 48_000.0;
const C3: u8 = 48;
const C4: u8 = 60;

// A sixteenth at 150 BPM and SR 48 000.
const STEP: usize = 4_800;

fn sine(hz: f32, seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * hz * i as f32 / SR).sin())
        .collect::<Vec<_>>()
        .into()
}

fn saw(hz: f32, seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| 2.0 * (hz * i as f32 / SR).fract() - 1.0)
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

fn flat() -> Setting {
    Setting {
        rate: 0.0,
        shape: Shape::Sine,
        dest: Dest::Amp,
        depth: 0.0,
        retrigger: 0,
    }
}

fn two_zones(sample: impl Fn(f32) -> Arc<[f32]>) -> Patch {
    Patch {
        name: "TEST TWO ZONES".to_string(),
        zones: vec![
            Zone {
                sample: sample(440.0),
                root_hz: midi_to_hz(f32::from(C3)),
                key_low: C3,
                key_high: 59,
                level: 1.0,
                region: Region::whole((SR * 2.0) as usize),
            },
            Zone {
                sample: sample(880.0),
                root_hz: midi_to_hz(f32::from(C4)),
                key_low: C4,
                key_high: 71,
                level: 1.0,
                region: Region::whole((SR * 2.0) as usize),
            },
        ],
        launch: open_tone(),
    }
}

fn at_150() -> PolySampler {
    let mut sampler = PolySampler::new(SR, Arc::new(two_zones(|hz| sine(hz, 2.0))));
    sampler.set_bpm(150.0);
    sampler
}

fn pattern_with(notes: &[Note]) -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    for note in notes {
        pattern.add_note(*note).expect("room in the note table");
    }
    Arc::new(pattern)
}

fn render_step(sampler: &mut PolySampler) -> Vec<f32> {
    let mut buf = vec![0.0f32; STEP];
    sampler.render(&mut buf);
    buf
}

fn render_pan_steps(sampler: &mut PolySampler, steps: usize) -> f32 {
    for _ in 0..steps {
        let _ = render_step(sampler);
    }
    sampler.pan()
}

#[test]
fn a_chord_sounds_all_its_notes() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::E, 3, 127, false, 0, 1),
        Note::new(Pitch::G, 3, 127, false, 0, 1),
    ]));
    sampler.start();
    let mut half = vec![0.0f32; STEP / 2];
    sampler.render(&mut half);
    assert_eq!(sampler.sounding(), 3, "three notes, three voices");
    assert!(rms(&half[1_000..]) > 0.01, "the chord makes sound");
}

#[test]
fn notes_release_at_their_own_lengths() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::C, 3, 127, false, 0, 3),
    ]));
    sampler.start();

    let s0 = render_step(&mut sampler);
    assert!(rms(&s0[2_000..]) > 0.01, "step 0 sounds both notes");
    let s1 = render_step(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        1,
        "the length-1 note ended, the length-3 remains"
    );
    assert!(rms(&s1[2_000..]) > 0.01, "the long note still holds");
    let s2 = render_step(&mut sampler);
    assert!(rms(&s2[2_000..]) > 0.01, "holds through its third cell");
    let s3 = render_step(&mut sampler);
    assert!(rms(&s3[2_000..]) < 0.001, "releases at its length");
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn overlapping_notes_keep_their_own_voices() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 2),
        Note::new(Pitch::C, 4, 127, false, 1, 2),
    ]));
    sampler.start();

    let _s0 = render_step(&mut sampler); // step 0: C3; the boundary starts step 1 and B
    assert_eq!(sampler.sounding(), 2, "both notes are sounding at step 1");
    let _s1 = render_step(&mut sampler); // step 1: both overlap; the boundary starts step 2 and releases A
    let mut early = vec![0.0f32; 1_000];
    sampler.render(&mut early);
    assert_eq!(
        sampler.sounding(),
        1,
        "A ended at its own length while B still holds"
    );
    let mut rest = vec![0.0f32; STEP - 1_000];
    sampler.render(&mut rest); // finish step 2; the boundary starts step 3 and releases B
    let s3 = render_step(&mut sampler);
    assert!(rms(&s3[2_000..]) < 0.001, "B ended at its own length");
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn same_pitch_overlap_retriggers_a_second_voice_and_releases_the_right_one() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 4),
        Note::new(Pitch::C, 3, 127, false, 1, 1),
    ]));
    sampler.start();

    let _s0 = render_step(&mut sampler); // step 0: long note; the boundary triggers the short one on the same pitch
    assert_eq!(
        sampler.sounding(),
        2,
        "a same-pitch overlap gets a second voice"
    );
    let _s1 = render_step(&mut sampler); // step 1: both overlap; the boundary releases the short one
    let mut early = vec![0.0f32; 1_000];
    sampler.render(&mut early);
    assert_eq!(
        sampler.sounding(),
        1,
        "releasing the short note left the long note's own voice"
    );
    let mut rest = vec![0.0f32; STEP - 1_000];
    sampler.render(&mut rest); // finish step 2; the boundary starts step 3
    let s3 = render_step(&mut sampler); // step 3: long note still holds
    assert!(rms(&s3[2_000..]) > 0.01, "the long note keeps sounding");
    let s4 = render_step(&mut sampler); // step 4: released at its length
    assert!(rms(&s4[2_000..]) < 0.001);
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn more_notes_than_voices_steal_by_the_existing_rule() {
    let mut sampler = at_150();
    let notes: Vec<Note> = Pitch::ALL
        .iter()
        .take(12)
        .map(|pitch| Note::new(*pitch, 3, 127, false, 0, 1))
        .collect();
    sampler.set_pattern(pattern_with(&notes));
    sampler.start();
    let mut half = vec![0.0f32; STEP / 2];
    sampler.render(&mut half);
    assert_eq!(sampler.sounding(), VOICES, "the pool holds at ten voices");
    assert!(rms(&half[1_000..]) > 0.01);
}

#[test]
fn a_retired_key_token_cannot_cut_the_sequence_note_that_stole_it() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]));
    for midi in C3..C3 + VOICES as u8 {
        sampler.note_on(midi, 1.0);
    }
    assert_eq!(sampler.sounding(), VOICES, "the keyboard fills the pool");
    sampler.start();
    let mut early = vec![0.0f32; STEP / 2];
    sampler.render(&mut early);
    assert_eq!(
        sampler.sounding(),
        VOICES,
        "the sequence note stole a voice"
    );
    assert!(
        !sampler.is_held(C3),
        "the oldest held key was the voice stolen"
    );
    assert!(rms(&early[1_000..]) > 0.01, "the sequence note sounds");

    sampler.note_off(C3);
    assert_eq!(
        sampler.sounding(),
        VOICES,
        "releasing the stolen key must not cut the sequence note"
    );
    let mut rest = vec![0.0f32; STEP / 2];
    sampler.render(&mut rest);
    assert_eq!(sampler.sounding(), VOICES);
    assert!(rms(&rest[1_000..]) > 0.01);
}

#[test]
fn a_retired_sequence_token_cannot_cut_the_note_that_stole_its_voice() {
    let mut sampler = at_150();
    let mut notes: Vec<Note> = Pitch::ALL
        .iter()
        .take(VOICES)
        .map(|pitch| Note::new(*pitch, 3, 127, false, 0, 2))
        .collect();
    notes.push(Note::new(Pitch::C, 4, 127, false, 1, 4));
    sampler.set_pattern(pattern_with(&notes));
    sampler.start();

    let step0 = render_step(&mut sampler);
    assert_eq!(sampler.sounding(), VOICES, "ten notes at step 0");
    assert!(rms(&step0[2_000..]) > 0.01);
    let step1 = render_step(&mut sampler);
    assert_eq!(sampler.sounding(), VOICES, "the step-1 note stole a voice");
    assert!(rms(&step1[2_000..]) > 0.01);
    let step2 = render_step(&mut sampler);
    assert!(
        rms(&step2[2_000..]) > 0.01,
        "the long note survived the retired tokens"
    );
    assert_eq!(
        sampler.sounding(),
        1,
        "only the length-4 note remains; no retired token cut it"
    );
}

#[test]
fn a_note_outside_the_bar_is_held_not_played() {
    let mut sampler = at_150();
    let mut narrow = Pattern::empty();
    narrow.add_note(Note::new(Pitch::C, 3, 127, false, 20, 1));
    sampler.set_pattern(Arc::new(narrow));
    sampler.start();
    let silent = render_step(&mut sampler);
    assert!(
        rms(&silent) < 1e-6,
        "a note past the 1/16 bar plays nothing"
    );
    assert_eq!(sampler.sounding(), 0);

    let mut wide = Pattern::empty_in(Grid::ThirtySecond);
    wide.add_note(Note::new(Pitch::C, 3, 127, false, 20, 1));
    let mut sampler = at_150();
    sampler.set_pattern(Arc::new(wide));
    sampler.start_at(20);
    let mut half = vec![0.0f32; STEP / 2];
    sampler.render(&mut half);
    assert!(rms(&half[1_000..]) > 0.01, "on 1/32 the same note plays");
    assert_eq!(sampler.sounding(), 1);
}

#[test]
fn reverse_starts_notes_in_reverse_and_plays_their_length_forward() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::C, 4, 127, false, 2, 2),
    ]));
    sampler.set_reverse(true);
    sampler.start_at(13); // sounding step 2 first

    let s0 = render_step(&mut sampler);
    assert!(
        (dominant_hz(&s0[2_000..], SR) - 880.0).abs() < 20.0,
        "the reversed bar starts at step 2's pitch"
    );
    let s1 = render_step(&mut sampler);
    assert!(rms(&s1[2_000..]) > 0.01, "its length holds forward");
    assert!((dominant_hz(&s1[2_000..], SR) - 880.0).abs() < 20.0);
    let s2 = render_step(&mut sampler);
    assert!(rms(&s2[2_000..]) > 0.01);
    assert!(
        (dominant_hz(&s2[2_000..], SR) - 440.0).abs() < 20.0,
        "then step 0's note"
    );
}

#[test]
fn stop_and_pause_release_all_voices_as_the_sampler_does() {
    let pattern = pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]);
    for pause in [false, true] {
        let mut sampler = at_150();
        sampler.set_pattern(Arc::clone(&pattern));
        sampler.note_on(C4, 1.0);
        sampler.start();
        let mut half = vec![0.0f32; STEP / 2];
        sampler.render(&mut half);
        assert_eq!(sampler.sounding(), 2, "keyboard and sequence voices");
        if pause {
            sampler.pause();
        } else {
            sampler.stop();
        }
        let mut tail = vec![0.0f32; STEP];
        sampler.render(&mut tail);
        assert_eq!(
            sampler.sounding(),
            0,
            "stop and pause release keyboard and sequence voices"
        );
        assert_eq!(sampler.held().count(), 0);
    }
}

#[test]
fn arm_clears_a_started_bar() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]));
    sampler.start();
    let mut half = vec![0.0f32; STEP / 2];
    sampler.render(&mut half);
    assert_eq!(sampler.sounding(), 1, "the note is sounding");

    sampler.start(); // re-arm the same bar without stopping first
    let mut again = vec![0.0f32; STEP / 2];
    sampler.render(&mut again);
    assert_eq!(
        sampler.sounding(),
        1,
        "the re-armed start released the leftover note and struck one fresh"
    );
}

#[test]
fn bar_clipping_keeps_a_note_inside_the_bar() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 15, 4)]));
    sampler.start_at(15);
    let step15 = render_step(&mut sampler);
    assert!(rms(&step15[2_000..]) > 0.01, "step 15 sounds");
    let wrapped = render_step(&mut sampler);
    assert!(
        rms(&wrapped[2_000..]) < 0.001,
        "the note released at the wrap, clipped to the bar"
    );
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn a_pattern_swap_mid_bar_keeps_active_note_lengths() {
    let mut sampler = at_150();
    let first = pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]);
    sampler.set_pattern(first);
    sampler.start();
    let s0 = render_step(&mut sampler);
    assert!(rms(&s0[2_000..]) > 0.01);
    // At step 1 the long note's countdown is 3.
    let second = pattern_with(&[Note::new(Pitch::C, 4, 127, false, 2, 1)]);
    sampler.set_pattern(second);

    let s1 = render_step(&mut sampler);
    assert!(
        rms(&s1[2_000..]) > 0.01,
        "the swap did not cut the active note"
    );
    assert!(
        (dominant_hz(&s1[2_000..], SR) - 440.0).abs() < 15.0,
        "still the old note"
    );
    let s2 = render_step(&mut sampler);
    assert!(rms(&s2[2_000..]) > 0.01);
    assert_eq!(
        sampler.sounding(),
        2,
        "the old note holds while the new pattern's note triggers at step 2"
    );
    let s3 = render_step(&mut sampler);
    assert!(
        rms(&s3[2_000..]) > 0.01,
        "the active note kept its own countdown"
    );
    let s4 = render_step(&mut sampler);
    assert!(
        rms(&s4[2_000..]) < 0.001,
        "and released on its original length"
    );
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn velocity_and_accent_reach_the_voice_as_on_a_step() {
    let render = |velocity: u8, accent: bool, tone: Tone| {
        let mut sampler = PolySampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
        sampler.set_bpm(150.0);
        sampler.set_params(tone, [flat(), flat()], 0);
        sampler.set_pattern(pattern_with(&[Note::new(
            Pitch::C,
            3,
            velocity,
            accent,
            0,
            1,
        )]));
        sampler.start();
        render_step(&mut sampler)
    };

    let low = render(40, false, open_tone());
    let high = render(127, false, open_tone());
    assert!(
        rms(&high[2_000..]) > rms(&low[2_000..]) * 2.0,
        "velocity scales the note: {} vs {}",
        rms(&high[2_000..]),
        rms(&low[2_000..])
    );

    let accent_tone = Tone {
        cutoff: 0.25,
        env_mod: 0.0,
        accent: 1.0,
        ..open_tone()
    };
    let plain = render(127, false, accent_tone);
    let accented = render(127, true, accent_tone);
    assert!(
        brightness(&accented[0..2_400]) > brightness(&plain[0..2_400]) * 1.5,
        "an accent kicks the filter brighter at the attack: {:.4} vs {:.4}",
        brightness(&accented[0..2_400]),
        brightness(&plain[0..2_400])
    );
}

#[test]
fn a_poly_sampler_lfo_resets_on_the_retrigger_steps() {
    let mut sampler = at_150();
    let pan_lfo = Setting {
        rate: 0.5,
        shape: Shape::Saw,
        dest: Dest::Pan,
        depth: 1.0,
        retrigger: 4,
    };
    sampler.set_params(open_tone(), [pan_lfo, flat()], 0);
    sampler.start();
    let step1 = render_pan_steps(&mut sampler, 1);
    let _ = render_pan_steps(&mut sampler, 3);
    let step5 = render_pan_steps(&mut sampler, 1);
    assert!(
        (step5 - step1).abs() < 1e-4,
        "the shared machine resets the PolySampler LFO too: {step1} -> {step5}"
    );
}

#[test]
fn a_poly_sampler_resume_re_arms_the_retrigger() {
    let pan_lfo = Setting {
        rate: 0.5,
        shape: Shape::Saw,
        dest: Dest::Pan,
        depth: 1.0,
        retrigger: 4,
    };
    let mut sampler = at_150();
    sampler.set_params(open_tone(), [pan_lfo, flat()], 0);
    sampler.start();
    let _ = render_pan_steps(&mut sampler, 3);
    let paused_at = sampler.pan();
    sampler.pause();
    sampler.resume();
    let resumed = render_pan_steps(&mut sampler, 1);

    let mut fresh = at_150();
    fresh.set_params(open_tone(), [pan_lfo, flat()], 0);
    fresh.start();
    let step1 = render_pan_steps(&mut fresh, 1);
    assert!(
        (resumed - step1).abs() < 1e-4,
        "PolySampler resume re-arms the LFO reset too: {resumed} vs {step1}"
    );
    assert!(
        (resumed - paused_at).abs() > 0.01,
        "the resumed PolySampler phase is not where the pause left it: {paused_at} -> {resumed}"
    );
}

#[test]
fn new_destinations_and_lfo_two_rate_are_audible_on_a_chord() {
    let tone = Tone {
        cutoff: 0.35,
        resonance: 0.4,
        env_mod: 0.4,
        decay: 0.4,
        ..open_tone()
    };
    let render = |lfos: [Setting; 2]| {
        let mut sampler = PolySampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
        sampler.set_bpm(150.0);
        sampler.set_params(tone, lfos, 0);
        sampler.set_pattern(pattern_with(&[
            Note::new(Pitch::C, 3, 127, false, 0, 1),
            Note::new(Pitch::E, 3, 127, false, 0, 1),
            Note::new(Pitch::G, 3, 127, false, 0, 1),
        ]));
        sampler.start();
        let mut buf = vec![0.0f32; STEP];
        sampler.render(&mut buf);
        buf
    };
    let max_diff = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max)
    };
    let flat_out = render([flat(), flat()]);
    for dest in [Dest::Resonance, Dest::EnvMod, Dest::Decay] {
        let moved = render([
            Setting {
                rate: 0.85,
                shape: Shape::Sine,
                dest,
                depth: 1.0,
                retrigger: 0,
            },
            flat(),
        ]);
        let diff = max_diff(&moved, &flat_out);
        assert!(
            diff > 1e-3,
            "{dest:?} should change the chord, max diff {diff}"
        );
    }

    // LFO 1 -> LFO 2 rate -> LFO 2 amp on the same chord: depth on LFO 1's route changes LFO 2's phase and level.
    let lfo2_amp = Setting {
        rate: 0.5,
        shape: Shape::Sine,
        dest: Dest::Amp,
        depth: 1.0,
        retrigger: 0,
    };
    let routed = render([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            retrigger: 0,
        },
        lfo2_amp,
    ]);
    let unrouted = render([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Lfo2Rate,
            depth: 0.0,
            retrigger: 0,
        },
        lfo2_amp,
    ]);
    let diff = max_diff(&routed, &unrouted);
    assert!(
        diff > 1e-3,
        "LFO 1's LFO 2 rate route should move the chord, max diff {diff}"
    );
}

#[test]
fn a_poly_sampler_arp_plays_held_notes_in_order() {
    let mut sampler = at_150();
    sampler.set_midi_fx([
        Some(midi_fx::Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            1,
            false,
            false,
        )),
        None,
    ]);
    sampler.midi_note_on(C3, 127, false);
    sampler.midi_note_on(C3 + 4, 127, false);
    let first = render_step(&mut sampler);
    let second = render_step(&mut sampler);
    let hz0 = dominant_hz(&first[500..2_000], SR);
    let hz1 = dominant_hz(&second[500..2_000], SR);
    assert!((hz0 - 440.0).abs() < 20.0, "first tick C3: {hz0}");
    let e_hz = 440.0 * 2f32.powf(4.0 / 12.0);
    assert!(
        (hz1 - e_hz).abs() / e_hz < 0.05,
        "second tick E3: expected {e_hz:.1}, got {hz1:.1}"
    );
    sampler.midi_note_off(C3);
    sampler.midi_note_off(C3 + 4);
    let third = render_step(&mut sampler);
    assert!(
        rms(&third[1_000..3_000]) < 0.001,
        "released held notes stop the arp: {}",
        rms(&third[1_000..3_000])
    );
}

#[test]
fn a_poly_sampler_note_length_through_an_arp_holds_for_its_cells() {
    let mut sampler = at_150();
    sampler.set_midi_fx([
        Some(midi_fx::Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            1,
            false,
            false,
        )),
        None,
    ]);
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 3)]));
    sampler.start();
    for cell in 0..3 {
        let buf = render_step(&mut sampler);
        assert!(rms(&buf[1_000..2_000]) > 0.01, "arp tick in cell {cell}");
    }
    let after = render_step(&mut sampler);
    assert!(
        rms(&after[1_000..3_000]) < 0.001,
        "note length released the arp: {}",
        rms(&after[1_000..3_000])
    );
}
