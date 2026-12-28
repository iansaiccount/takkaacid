//! The poly sampler: any number of notes up to the bar's cap, each with its own whole-cell length, played on the same
//! ten voices and tone as the mono sampler.

use std::sync::Arc;

use acid_core::analysis::{brightness, dominant_hz, rms};
use acid_core::delay::Division;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::pattern::{Grid, Note, Pattern};
use acid_core::pitch::{Pitch, midi_to_hz};
use acid_core::sampler::{Patch, PolySampler, Region, SamplerMachine, Tone, VOICES, Zone};

mod common;
use common::pattern_with_notes as pattern_with;
use common::*;

const C3: u8 = 48;
const C4: u8 = 60;

// A sixteenth at 150 BPM and SR 48 000.
const STEP: usize = 4_800;

fn two_zones(seconds: f32, sample: impl Fn(f32) -> Arc<[f32]>) -> Patch {
    let len = (SR * seconds) as usize;
    Patch {
        name: "TEST TWO ZONES".to_string(),
        zones: vec![
            Zone {
                sample: sample(440.0),
                root_hz: midi_to_hz(f32::from(C3)),
                key_low: C3,
                key_high: 59,
                level: 1.0,
                region: Region::whole(len),
            },
            Zone {
                sample: sample(880.0),
                root_hz: midi_to_hz(f32::from(C4)),
                key_low: C4,
                key_high: 71,
                level: 1.0,
                region: Region::whole(len),
            },
        ],
        launch: open_tone(),
    }
}

fn at_150() -> PolySampler {
    at_bpm(150.0, 2.0)
}

fn at_bpm(bpm: f32, seconds: f32) -> PolySampler {
    let mut sampler = PolySampler::new(SR, Arc::new(two_zones(seconds, |hz| sine(hz, seconds))));
    sampler.set_bpm(bpm);
    sampler
}

fn render_step(sampler: &mut PolySampler) -> Vec<f32> {
    let mut buf = vec![0.0f32; STEP];
    sampler.render(&mut buf);
    buf
}

/// A sixteenth at 120 BPM and SR 48 000: exactly 6 000 samples, so each rendered buffer is one whole step and its
/// trigger lands on the buffer's first sample.
const STEP_120: usize = 6_000;

fn render_step_120(sampler: &mut PolySampler) -> Vec<f32> {
    let mut buf = vec![0.0f32; STEP_120];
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
fn a_note_longer_than_the_bar_holds_across_the_loop_and_suppresses_its_own_restart() {
    // A 4-second sample so the tone lasts through two full bars at 120 BPM.
    let mut sampler = at_bpm(120.0, 4.0);
    sampler.set_amp_env(decaying_env());
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 32)]));
    sampler.start();

    let first = render_step_120(&mut sampler);
    assert!(attack_ratio(&first) > 2.0, "step 0 attacks");
    for step in 1..16 {
        let buf = render_step_120(&mut sampler);
        assert_eq!(sampler.sounding(), 1, "step {step}: one held voice");
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }

    // Bar 2, cell 0: the same start column comes round, but the note has 16 cells left and suppresses its own restart.
    let bar2 = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 1, "one held voice at bar 2");
    assert!(
        attack_ratio(&bar2) < 1.4,
        "the start column did not retrigger inside bar 2"
    );
    assert!(
        rms(&bar2[2_000..]) > 0.01,
        "the note is sustained over bar 2"
    );
    for step in 17..31 {
        let buf = render_step_120(&mut sampler);
        assert_eq!(
            sampler.sounding(),
            1,
            "step {step}: no second voice in bar 2"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 2"
        );
    }

    // Bar 2's last cell: the held note, and the countdown reaches zero at the boundary after it.
    let last = render_step_120(&mut sampler);
    assert!(attack_ratio(&last) < 1.4, "the last cell of bar 2 holds");

    // Bar 3, cell 0: the 32-cell countdown reaches zero, releasing before its start fires again.
    let bar3 = render_step_120(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        1,
        "the countdown ended and the note restarted"
    );
    assert!(
        attack_ratio(&bar3) > 2.0,
        "the third bar's start column retriggered after 32 cells"
    );
}

#[test]
fn a_note_one_bar_long_starts_on_every_bar() {
    let mut sampler = at_bpm(120.0, 4.0);
    sampler.set_amp_env(decaying_env());
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 16)]));
    sampler.start();

    let first = render_step_120(&mut sampler);
    assert!(attack_ratio(&first) > 2.0, "step 0 attacks");
    for step in 1..15 {
        let buf = render_step_120(&mut sampler);
        assert_eq!(
            sampler.sounding(),
            1,
            "step {step}: the note holds through bar 1"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }
    // Bar 1's last cell holds; the countdown reaches zero at the boundary after it.
    let last = render_step_120(&mut sampler);
    assert!(attack_ratio(&last) < 1.4, "the last cell of bar 1 holds");

    let bar2 = render_step_120(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        1,
        "the bar-length note released before it restarted"
    );
    assert!(
        attack_ratio(&bar2) > 2.0,
        "a one-bar note starts again at bar 2's cell 0"
    );
}

#[test]
fn a_different_note_at_the_same_column_still_starts() {
    let mut sampler = at_bpm(120.0, 4.0);
    sampler.set_amp_env(decaying_env());
    sampler.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 32),
        Note::new(Pitch::G, 4, 127, false, 0, 2),
    ]));
    sampler.start();

    let _step0 = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 2, "both notes start on bar 1");
    let _step1 = render_step_120(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        2,
        "the short note still holds at cell 1"
    );
    for step in 2..15 {
        let _ = render_step_120(&mut sampler);
        assert_eq!(
            sampler.sounding(),
            1,
            "step {step}: only the long C3 remains"
        );
    }

    // Bar 2, cell 0: the held C3's own slot is suppressed, but the G4 at the same column is a different note. Its
    // trigger is delivered at the boundary, so it is already in the voice pool as the last bar-1 step finishes.
    let _step15 = render_step_120(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        2,
        "the held C3 does not suppress the G4 at its column"
    );
    let _bar2 = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 2, "the G4 holds its own second cell");
    let _bar2_last = render_step_120(&mut sampler);
    let _after = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 1, "the short G4 ended at its length");
}

#[test]
fn a_note_started_at_the_bar_edge_holds_across_the_wrap() {
    let mut sampler = at_bpm(120.0, 4.0);
    sampler.set_amp_env(decaying_env());
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 15, 4)]));
    sampler.start_at(15);
    let step15 = render_step_120(&mut sampler);
    assert!(rms(&step15[2_000..]) > 0.01, "step 15 sounds");
    let wrapped = render_step_120(&mut sampler);
    assert!(
        rms(&wrapped[2_000..]) > 0.01,
        "the note holds past the bar edge"
    );
    assert!(
        attack_ratio(&wrapped) < 1.4,
        "the wrap did not retrigger the held note"
    );
    assert_eq!(sampler.sounding(), 1);
}

#[test]
fn the_midi_fx_path_holds_long_notes_and_suppresses_their_own_restart() {
    // An 8-second sample: the chord's fifth reads the 440 Hz zone faster and must outlast three bars.
    let mut sampler = at_bpm(120.0, 8.0);
    sampler.set_amp_env(decaying_env());
    sampler.set_midi_fx([
        Some(midi_fx::Setting::chord(
            midi_fx::ChordType::Fifth,
            midi_fx::ChordSpread::Close,
            0.0,
            false,
        )),
        None,
    ]);
    sampler.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 32)]));
    sampler.start();

    // The fifth holds two voices for the whole note.
    let first = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 2, "the chord's two voices start");
    assert!(attack_ratio(&first) > 2.0, "step 0 attacks both voices");
    for step in 1..16 {
        let buf = render_step_120(&mut sampler);
        assert_eq!(
            sampler.sounding(),
            2,
            "step {step}: both voices hold through bar 1"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }

    let bar2 = render_step_120(&mut sampler);
    assert_eq!(sampler.sounding(), 2, "the chord is not doubled at bar 2");
    assert!(
        attack_ratio(&bar2) < 1.4,
        "the MIDI-FX path suppressed the long note's own restart"
    );
    for step in 17..32 {
        let buf = render_step_120(&mut sampler);
        assert_eq!(
            sampler.sounding(),
            2,
            "step {step}: no extra voices in bar 2"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 2"
        );
    }

    let bar3 = render_step_120(&mut sampler);
    assert_eq!(
        sampler.sounding(),
        2,
        "the countdown ended and the chord restarted"
    );
    assert!(
        attack_ratio(&bar3) > 2.0,
        "the third bar's start retriggered after 32 cells"
    );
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
        let mut sampler = PolySampler::new(SR, Arc::new(two_zones(2.0, |hz| saw(hz, 2.0))));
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
        on: true,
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
        on: true,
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
        let mut sampler = PolySampler::new(SR, Arc::new(two_zones(2.0, |hz| saw(hz, 2.0))));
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
                on: true,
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
        on: true,
    };
    let routed = render([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            retrigger: 0,
            on: true,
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
            on: true,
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

/// A half-second 600 Hz file rooted at middle C over the whole keyboard, tone wide open.
fn stretch_patch() -> Patch {
    let sample = sine(600.0, 0.5);
    let len = sample.len();
    Patch {
        name: "STRETCH".to_string(),
        zones: vec![Zone {
            sample,
            root_hz: midi_to_hz(f32::from(C4)),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(len),
        }],
        launch: open_tone(),
    }
}

fn stretch_machine() -> SamplerMachine {
    let mut machine = SamplerMachine::new(SR, Arc::new(stretch_patch()));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine.set_bpm(130.0);
    machine.set_stretch(true);
    machine
}

#[test]
fn stretch_chord_voices_end_together_at_different_pitches() {
    // Each note alone plays its own stretched pitch.
    for (midi, expected) in [(C3, 300.0f32), (C4, 600.0), (C4 + 12, 1_200.0)] {
        let mut single = stretch_machine();
        single.note_on(midi, 1.0);
        let mut buf = vec![0.0f32; 36_000];
        single.render(&mut buf);
        let hz = dominant_hz(&buf[4_000..12_000], SR);
        assert!(
            (hz - expected).abs() < expected * 0.08,
            "single note {midi}: expected {expected} Hz, got {hz}"
        );
    }

    // A chord through strike and note_on: all three end together despite their different pitches.
    let mut chord = stretch_machine();
    chord.note_on(C3, 1.0);
    assert!(chord.strike(C4, 1.0, false).is_some());
    chord.note_on(C4 + 12, 1.0);
    let mut buf = vec![0.0f32; 36_000];
    chord.render(&mut buf);
    let low_end = last_audible_at(&buf, 300.0);
    let high_end = last_audible_at(&buf, 1_200.0);
    assert!(low_end > 12_000, "the low voice sounds, end {low_end}");
    assert!(
        low_end.abs_diff(high_end) <= 960,
        "stretched chord voices end together: low {low_end}, high {high_end}"
    );
}

fn poly_stretch_machine() -> PolySampler {
    let mut machine = PolySampler::new(SR, Arc::new(stretch_patch()));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine.set_bpm(130.0);
    machine.set_stretch(true);
    machine
}

#[test]
fn hi_q_poly_sampler_plays_a_chord() {
    let mut chord = poly_stretch_machine();
    chord.set_live(false);
    chord.note_on(C3, 1.0);
    chord.note_on(C4 + 12, 1.0);
    let mut buf = vec![0.0f32; 36_000];
    chord.render(&mut buf);
    assert!(buf.iter().all(|value| value.is_finite()));
    let early = &buf[4_000..12_000];
    assert!(
        amplitude_at(early, 300.0) > 0.05,
        "the low chord note sounds at 300 Hz, got {}",
        amplitude_at(early, 300.0)
    );
    assert!(
        amplitude_at(early, 1_200.0) > 0.05,
        "the high chord note sounds at 1200 Hz, got {}",
        amplitude_at(early, 1_200.0)
    );
    let low_end = last_audible_at(&buf, 300.0);
    let high_end = last_audible_at(&buf, 1_200.0);
    assert!(low_end > 12_000, "the low voice sounds, end {low_end}");
    assert!(high_end > 12_000, "the high voice sounds, end {high_end}");
    assert!(
        low_end.abs_diff(high_end) <= 960,
        "HI-Q chord voices end together: low {low_end}, high {high_end}"
    );

    // Quality sampled at note-on mid-chord: sounding voices keep LIVE after the toggle.
    let render_chord = |toggle: bool| -> Vec<f32> {
        let mut machine = poly_stretch_machine();
        machine.set_live(true);
        machine.note_on(C3, 1.0);
        machine.note_on(C4 + 12, 1.0);
        let mut out = vec![0.0f32; 6_000];
        machine.render(&mut out);
        if toggle {
            machine.set_live(false);
        }
        let mut rest = vec![0.0f32; 30_000];
        machine.render(&mut rest);
        out.extend_from_slice(&rest);
        out
    };
    let steady = render_chord(false);
    let toggled = render_chord(true);
    assert_eq!(
        steady, toggled,
        "sounding chord voices keep the quality they were struck with"
    );

    // A note struck after the toggle uses HI-Q.
    let mut after = poly_stretch_machine();
    after.set_live(false);
    after.note_on(C4 + 12, 1.0);
    let mut after_buf = vec![0.0f32; 36_000];
    after.render(&mut after_buf);
    let hz = dominant_hz(&after_buf[4_000..12_000], SR);
    assert!(
        (hz - 1_200.0).abs() < 60.0,
        "the new HI-Q note plays 1200 Hz, got {hz}"
    );
    assert!(
        after_buf.as_slice() != &steady[..36_000],
        "the new note used the new HI-Q quality"
    );
}
