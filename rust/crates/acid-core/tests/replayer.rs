//! The one-voice re-player machine: one sample, one voice, pitch, START and RESTART.
//!
//! A 440 Hz sine at 48 kHz is the file unless a test wants to see *where* in the file it is reading — then a
//! two-half marker (220 Hz for the first second, 880 Hz for the second) makes the read position audible as pitch.

use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::{dominant_hz, rms};
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::param;
use acid_core::pattern::Note;
use acid_core::pitch::Pitch;
use acid_core::replayer::{RePlayer, RePlayerMachine};

mod common;
use common::pattern_with_notes as pattern_with;
use common::*;

const C2: u8 = 36;
const C3: u8 = 48;
// A sixteenth at 150 BPM and SR 48 000.
const STEP_150: usize = 4_800;
// A sixteenth at 120 BPM and SR 48 000: exactly 6 000 samples, so a buffer is one whole step.
const STEP_120: usize = 6_000;

/// A two-second file whose first second is 220 Hz and whose second second is 880 Hz, so the read position shows
/// up as the pitch of the note.
fn marker() -> Arc<[f32]> {
    let n = (SR * 2.0) as usize;
    let split = SR as usize;
    (0..n)
        .map(|i| {
            let hz = if i < split { 220.0 } else { 880.0 };
            (core::f32::consts::TAU * hz * i as f32 / SR).sin()
        })
        .collect::<Vec<_>>()
        .into()
}

fn replayer_with(sample: Arc<[f32]>) -> RePlayerMachine {
    let mut machine = RePlayerMachine::new(SR);
    machine.set_sample(sample);
    machine.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    machine.set_amp_env(AmpEnvSettings::sampler_launch());
    machine
}

fn render(machine: &mut RePlayerMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
}

fn replayer_at(bpm: f32, sample: Arc<[f32]>) -> RePlayer {
    let mut replayer = RePlayer::new(SR);
    replayer.set_sample(sample);
    replayer.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    replayer.set_amp_env(decaying_env());
    replayer.set_bpm(bpm);
    replayer
}

fn render_step(replayer: &mut RePlayer, step: usize) -> Vec<f32> {
    let mut buf = vec![0.0f32; step];
    replayer.render(&mut buf);
    buf
}

#[test]
fn a_sample_plays_through_one_voice_and_start_offsets_it() {
    let mut at_start = replayer_with(marker());
    at_start.note_on(C3, 1.0);
    assert_eq!(at_start.sounding(), 1, "the note takes the one voice");
    let first = render(&mut at_start, 0.35);
    let opening = dominant_hz(&first[2_400..12_000], SR);
    assert!(
        (opening - 220.0).abs() < 10.0,
        "start 0 reads the opening 220 Hz half, got {opening}"
    );

    let mut offset = replayer_with(marker());
    offset.set_params(open_tone(), [flat(), flat()], 1.0, true, true);
    offset.note_on(C3, 1.0);
    assert_eq!(offset.sounding(), 1);
    let second = render(&mut offset, 0.35);
    let middle = dominant_hz(&second[2_400..12_000], SR);
    assert!(
        (middle - 880.0).abs() < 20.0,
        "start 1.0 s reads the 880 Hz half, got {middle}"
    );

    // A second and third note_on never grow past the single voice.
    at_start.note_on(60, 1.0);
    at_start.note_on(67, 1.0);
    assert_eq!(at_start.sounding(), 1, "the machine owns one voice");
    let mut buf = vec![0.0f32; 4_800];
    at_start.render(&mut buf);
    assert!(at_start.sounding() <= 1);
    assert!(buf.iter().all(|sample| sample.is_finite()));
}

fn pitch_of(midi: u8) -> f32 {
    let mut machine = replayer_with(sine(440.0, 2.0));
    machine.note_on(midi, 1.0);
    let buf = render(&mut machine, 0.35);
    dominant_hz(&buf[9_600..], SR)
}

#[test]
fn repitch_on_maps_middle_c_native_and_octaves_above_native() {
    let c3 = pitch_of(C3);
    assert!((c3 - 440.0).abs() < 10.0, "C3 is native 440 Hz, got {c3}");
    let c4 = pitch_of(60);
    assert!((c4 - 880.0).abs() < 20.0, "C4 is an octave up, got {c4}");
    let c2 = pitch_of(C2);
    assert!((c2 - 220.0).abs() < 8.0, "C2 is an octave down, got {c2}");

    let mut transposed = replayer_with(sine(440.0, 2.0));
    transposed.set_transpose(12);
    transposed.note_on(C3, 1.0);
    let buf = render(&mut transposed, 0.35);
    let up = dominant_hz(&buf[9_600..], SR);
    assert!(
        (up - 880.0).abs() < 20.0,
        "transpose +12 doubles the pitch, got {up}"
    );
}

#[test]
fn repitch_off_plays_every_key_at_native_speed() {
    for midi in [C2, C3, 60] {
        let mut machine = replayer_with(sine(440.0, 2.0));
        machine.set_params(open_tone(), [flat(), flat()], 0.0, false, true);
        machine.note_on(midi, 1.0);
        let buf = render(&mut machine, 0.35);
        let hz = dominant_hz(&buf[9_600..], SR);
        assert!(
            (hz - 440.0).abs() < 10.0,
            "REPITCH off leaves MIDI {midi} at native 440 Hz, got {hz}"
        );
    }

    let mut transposed = replayer_with(sine(440.0, 2.0));
    transposed.set_params(open_tone(), [flat(), flat()], 0.0, false, true);
    transposed.set_transpose(12);
    transposed.note_on(60, 1.0);
    let buf = render(&mut transposed, 0.35);
    let up = dominant_hz(&buf[9_600..], SR);
    assert!(
        (up - 880.0).abs() < 20.0,
        "transpose +12 still doubles with REPITCH off, got {up}"
    );

    // TUNING still shifts through the tone stage with REPITCH off.
    let mut tuned = replayer_with(sine(440.0, 2.0));
    let mut tone = open_tone();
    tone.tuning = 0.75; // +6 semitones
    tuned.set_params(tone, [flat(), flat()], 0.0, false, true);
    tuned.note_on(C3, 1.0);
    let buf = render(&mut tuned, 0.35);
    let hz = dominant_hz(&buf[9_600..], SR);
    let expected = 440.0 * 2f32.powf(6.0 / 12.0);
    assert!(
        (hz - expected).abs() < expected * 0.02,
        "TUNING +6 semitones should sound {expected} Hz, got {hz}"
    );
}

#[test]
fn start_clamps_and_past_end_plays_nothing() {
    let mut past = replayer_with(marker());
    past.set_params(open_tone(), [flat(), flat()], 5.0, true, true);
    past.note_on(C3, 1.0);
    assert_eq!(
        past.sounding(),
        0,
        "a start clamped to the sample's end starts no voice"
    );
    let silent = render(&mut past, 0.1);
    assert!(
        silent.iter().all(|sample| *sample == 0.0),
        "a start at or past the end is silence"
    );
    assert_eq!(
        past.strike(C3, 1.0, false),
        None,
        "a sequence strike with no playable region returns None"
    );

    let mut empty = RePlayerMachine::new(SR);
    empty.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    empty.note_on(C3, 1.0);
    assert_eq!(empty.sounding(), 0, "no sample starts no voice");
    let silent = render(&mut empty, 0.05);
    assert!(silent.iter().all(|sample| *sample == 0.0));

    // Changing START while a note is sounding does not move it; the next note uses the new value.
    let mut held = replayer_with(marker());
    held.note_on(C3, 1.0);
    let _ = render(&mut held, 0.1);
    held.set_params(open_tone(), [flat(), flat()], 1.0, true, true);
    let still_sounding = render(&mut held, 0.35);
    let still = dominant_hz(&still_sounding[2_400..12_000], SR);
    assert!(
        (still - 220.0).abs() < 10.0,
        "START must not move a sounding voice, got {still}"
    );
    held.note_on(C3, 1.0);
    let next = render(&mut held, 0.35);
    let moved = dominant_hz(&next[2_400..12_000], SR);
    assert!(
        (moved - 880.0).abs() < 20.0,
        "the next note starts at the new START, got {moved}"
    );
}

#[test]
fn restart_on_restarts_at_start_on_every_new_note() {
    let mut machine = replayer_with(marker());
    machine.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    machine.note_on(C3, 1.0);
    let _ = render(&mut machine, 1.2);
    let advancing = render(&mut machine, 0.15);
    let before = dominant_hz(&advancing[2_400..], SR);
    assert!(
        (before - 880.0).abs() < 20.0,
        "sanity: the held note has reached the 880 Hz half, got {before}"
    );

    machine.note_on(C3, 1.0);
    let restarted = render(&mut machine, 0.35);
    let after = dominant_hz(&restarted[2_400..12_000], SR);
    assert!(
        (after - 220.0).abs() < 10.0,
        "RESTART on jumps back to START on every new note, got {after}"
    );
}

#[test]
fn restart_off_continues_a_held_advancing_sample_and_restarts_the_envelope() {
    let mut machine = replayer_with(marker());
    machine.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
    machine.note_on(C3, 1.0);
    let _ = render(&mut machine, 1.2);
    assert_eq!(machine.sounding(), 1, "the note is still held");
    machine.note_on(60, 1.0); // C4 with REPITCH on: keeps the read position, doubles the speed
    let continuing = render(&mut machine, 0.2);
    let hz = dominant_hz(&continuing[2_400..], SR);
    assert!(
        (hz - 1760.0).abs() < 40.0,
        "continuing in the 880 Hz half at C4 should sound 1760 Hz, got {hz}"
    );

    // The amp envelope restarts its attack from the level it was at.
    let mut env = replayer_with(sine(440.0, 2.0));
    env.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
    env.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(5.0),
        decay: 0.2,
        sustain: 0.1,
        release: param::amp_env_position_ms(20.0),
    });
    env.note_on(C3, 1.0);
    let settled = render(&mut env, 0.35);
    let before = rms(&settled[settled.len() - 480..]);
    env.note_on(60, 1.0);
    let attack = render(&mut env, 0.02);
    let after = rms(&attack);
    assert!(
        after > before * 2.0,
        "the continuing note restarts the amp envelope: before {before}, after {after}"
    );
}

#[test]
fn restart_off_starts_at_start_after_release_or_sample_end() {
    let mut released = replayer_with(marker());
    released.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
    released.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(500.0),
    });
    released.note_on(C3, 1.0);
    let _ = render(&mut released, 1.2);
    released.note_off(C3);
    let _ = render(&mut released, 0.05);
    assert_eq!(
        released.sounding(),
        1,
        "the release tail is still active when the next note arrives"
    );
    released.note_on(C3, 1.0);
    let restarted = render(&mut released, 0.35);
    let hz = dominant_hz(&restarted[2_400..12_000], SR);
    assert!(
        (hz - 220.0).abs() < 10.0,
        "after release the note starts again at START, got {hz}"
    );

    let mut ended = replayer_with(sine(440.0, 0.1));
    ended.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
    ended.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    ended.note_on(C3, 1.0);
    let _ = render(&mut ended, 0.25);
    let silent = render(&mut ended, 0.02);
    assert!(
        rms(&silent) < 1e-3,
        "past the sample's end the voice is silent, rms {}",
        rms(&silent)
    );
    ended.note_on(C3, 1.0);
    let fresh = render(&mut ended, 0.05);
    assert!(
        rms(&fresh) > 0.01,
        "a new note after the sample ended starts at START again, rms {}",
        rms(&fresh)
    );
}

#[test]
fn mono_newest_note_wins_and_release_only_closes_its_owner() {
    let mut machine = replayer_with(sine(440.0, 2.0));

    // A sequence note takes the one voice from a keyboard key; releasing the key does not close it.
    machine.note_on(60, 1.0);
    assert!(machine.is_held(60));
    let first = machine.strike(64, 1.0, false).expect("a sample is loaded");
    assert!(machine.token_active(first));
    assert!(!machine.is_held(60), "the sequence note took the voice");
    machine.note_off(60);
    assert!(
        machine.token_active(first),
        "releasing the key must not close the sequence note that holds the voice"
    );

    // A newer sequence note wins; releasing the older token must not close it.
    let second = machine.strike(67, 1.0, false).expect("a sample is loaded");
    assert!(machine.token_active(second));
    assert!(!machine.token_active(first), "superseded token is inactive");
    machine.release_note(first);
    assert!(
        machine.token_active(second),
        "releasing an old token must not close the newest note"
    );
    machine.release_note(second);
    assert!(!machine.token_active(second));

    // A newer key wins over an older key; releasing the older key does not close it.
    machine.note_on(60, 1.0);
    machine.note_on(67, 1.0);
    assert!(machine.is_held(67));
    assert!(!machine.is_held(60));
    machine.note_off(60);
    assert!(
        machine.is_held(67),
        "releasing an older key must not close the newest key"
    );
    assert_eq!(machine.held().collect::<Vec<_>>(), vec![67]);
    machine.note_off(67);
    assert!(!machine.is_held(67));
    assert_eq!(machine.held().count(), 0);

    // note_off_all releases; panic cuts the voice to silence immediately.
    machine.note_on(60, 1.0);
    machine.note_off_all();
    assert!(!machine.is_held(60));
    machine.note_on(60, 1.0);
    let _ = render(&mut machine, 0.01);
    machine.panic();
    assert_eq!(machine.sounding(), 0);
    let silent = render(&mut machine, 0.01);
    assert!(silent.iter().all(|sample| *sample == 0.0));

    let mut empty = RePlayerMachine::new(SR);
    assert_eq!(empty.strike(60, 1.0, false), None);
}

#[test]
fn lfo_and_amp_envelope_reuse_the_sampler_routes() {
    let steady = AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    };
    let window = 1_200;

    let amp_lfo = |lfos: [Setting; 2]| {
        let mut machine = replayer_with(sine(440.0, 2.0));
        machine.set_amp_env(steady);
        machine.set_params(open_tone(), lfos, 0.0, true, true);
        machine.note_on(C3, 1.0);
        let buf = render(&mut machine, 0.5);
        swing(&buf, window, rms)
    };
    let moving = amp_lfo([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Amp,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = amp_lfo([flat(), flat()]);
    assert!(
        moving > 2.0,
        "an LFO on the amp should swing the level, measured {moving}"
    );
    assert!(
        still < 1.5,
        "flat LFOs leave the sustained level still, measured {still}"
    );

    // A pitch LFO bends the note an octave either way.
    let mut bent = replayer_with(sine(440.0, 2.0));
    bent.set_amp_env(steady);
    bent.set_params(
        open_tone(),
        [
            Setting {
                rate: 0.85,
                shape: Shape::Sine,
                dest: Dest::Pitch,
                depth: 1.0,
                retrigger: 0,
                on: true,
            },
            flat(),
        ],
        0.0,
        true,
        true,
    );
    bent.note_on(C3, 1.0);
    let buf = render(&mut bent, 0.5);
    let pitches: Vec<f32> = buf.chunks(window).map(|w| dominant_hz(w, SR)).collect();
    let low = pitches.iter().fold(f32::INFINITY, |m, v| m.min(*v));
    let high = pitches.iter().fold(0.0f32, |m, v| m.max(*v));
    assert!(
        low < 300.0 && high > 650.0,
        "a pitch LFO should swing an octave either way, measured {low}..={high}"
    );

    // A long attack ramps in rather than starting at full level.
    let mut ramped = replayer_with(sine(440.0, 2.0));
    ramped.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(100.0),
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    ramped.note_on(C3, 1.0);
    let buf = render(&mut ramped, 0.2);
    let early = rms(&buf[..480]);
    let late = rms(&buf[4_320..4_800]);
    assert!(
        late > early * 3.0,
        "the attack should rise: early {early}, late {late}"
    );
}

#[test]
fn an_off_lfo_matches_the_depth_zero_replayer_baseline() {
    let render = |setting: Setting| {
        let mut machine = replayer_with(sine(440.0, 2.0));
        machine.set_params(open_tone(), [setting, flat()], 0.0, true, true);
        machine.note_on(C3, 1.0);
        render(&mut machine, 0.1)
    };
    for dest in [Dest::Pitch, Dest::Amp] {
        let off = Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest,
            depth: 1.0,
            retrigger: 0,
            on: false,
        };
        let baseline = Setting { depth: 0.0, ..off };
        assert_eq!(
            render(off),
            render(baseline),
            "{dest:?}: an off LFO renders exactly the depth-zero RE-PLAYER baseline"
        );
        assert_ne!(
            render(Setting { on: true, ..off }),
            render(baseline),
            "{dest:?}: turning the RE-PLAYER LFO on restores modulation"
        );
    }
}

#[test]
fn a_pan_lfo_is_read_and_clamped() {
    let pan_lfo = Setting {
        rate: 0.5,
        shape: Shape::Square,
        dest: Dest::Pan,
        depth: 1.0,
        retrigger: 0,
        on: true,
    };
    let mut one = [0.0f32; 1];

    let mut machine = replayer_with(sine(440.0, 2.0));
    machine.set_params(open_tone(), [pan_lfo, flat()], 0.0, true, true);
    machine.render(&mut one);
    assert!(
        (machine.pan() - 1.0).abs() < 1e-6,
        "a pan LFO at full depth asks for full right, got {}",
        machine.pan()
    );

    let mut both = replayer_with(sine(440.0, 2.0));
    both.set_params(open_tone(), [pan_lfo, pan_lfo], 0.0, true, true);
    both.render(&mut one);
    assert_eq!(both.pan(), 1.0, "two pan LFOs sum and clamp to 1.0");

    let mut wrapper = RePlayer::new(SR);
    wrapper.set_sample(sine(440.0, 2.0));
    wrapper.set_params(open_tone(), [pan_lfo, flat()], 0.0, true, true);
    wrapper.render(&mut one);
    assert_eq!(wrapper.pan(), 1.0, "the wrapper exposes the machine's pan");
}

#[test]
fn a_roll_note_longer_than_the_bar_holds_and_suppresses_its_own_next_start() {
    let mut replayer = replayer_at(120.0, sine(440.0, 8.0));
    replayer.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 32)]));
    replayer.start();

    let first = render_step(&mut replayer, STEP_120);
    assert_eq!(replayer.sounding(), 1, "the long note takes the one voice");
    assert!(attack_ratio(&first) > 2.0, "the long note attacks on bar 1");
    for step in 1..16 {
        let buf = render_step(&mut replayer, STEP_120);
        assert_eq!(
            replayer.sounding(),
            1,
            "step {step}: the long note holds through bar 1"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }

    let bar2 = render_step(&mut replayer, STEP_120);
    assert_eq!(
        replayer.sounding(),
        1,
        "the long note holds across the loop"
    );
    assert!(
        attack_ratio(&bar2) < 1.4,
        "bar 2 does not retrigger the held note"
    );
    for step in 17..32 {
        let buf = render_step(&mut replayer, STEP_120);
        assert_eq!(
            replayer.sounding(),
            1,
            "step {step}: still held through bar 2"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 2"
        );
    }

    let bar3 = render_step(&mut replayer, STEP_120);
    assert!(
        attack_ratio(&bar3) > 2.0,
        "bar 3 retriggers once the 32-cell countdown ends"
    );
    assert_eq!(replayer.sounding(), 1);
}

#[test]
fn a_one_bar_note_restarts_on_every_bar_through_the_replayer() {
    let mut replayer = replayer_at(120.0, sine(440.0, 8.0));
    replayer.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 16)]));
    replayer.start();

    let bar1 = render_step(&mut replayer, STEP_120);
    assert!(attack_ratio(&bar1) > 2.0, "the note attacks on bar 1");
    for step in 1..16 {
        let buf = render_step(&mut replayer, STEP_120);
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }
    let bar2 = render_step(&mut replayer, STEP_120);
    assert!(
        attack_ratio(&bar2) > 2.0,
        "a 16-cell note starts again at bar 2"
    );
    assert_eq!(replayer.sounding(), 1);
}

#[test]
fn a_different_note_at_the_same_column_still_starts() {
    let mut replayer = replayer_at(120.0, sine(440.0, 8.0));
    replayer.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 32),
        Note::new(Pitch::G, 4, 127, false, 0, 1),
    ]));
    replayer.start();

    let bar1 = render_step(&mut replayer, STEP_120);
    assert_eq!(
        replayer.sounding(),
        1,
        "one voice plays the newest note at the shared column"
    );
    let g4 = 440.0 * 2f32.powf(19.0 / 12.0);
    let hz = dominant_hz(&bar1[2_400..], SR);
    assert!(
        (hz - g4).abs() < g4 * 0.03,
        "the newer G4 wins the shared column, got {hz}"
    );
    for _ in 1..16 {
        let _ = render_step(&mut replayer, STEP_120);
    }
    let bar2 = render_step(&mut replayer, STEP_120);
    assert!(
        attack_ratio(&bar2) > 2.0,
        "the different note at the same column still starts on bar 2"
    );
}

#[test]
fn a_second_note_takes_the_single_voice_and_uses_restart() {
    let pattern = pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 12),
        Note::new(Pitch::C, 3, 127, false, 11, 2),
    ]);
    let pitch_after_second = |restart: bool| -> f32 {
        let mut replayer = RePlayer::new(SR);
        replayer.set_sample(marker());
        replayer.set_params(open_tone(), [flat(), flat()], 0.0, true, restart);
        replayer.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.0,
        });
        replayer.set_bpm(150.0);
        replayer.set_pattern(Arc::clone(&pattern));
        replayer.start();
        for _ in 0..11 {
            let _ = render_step(&mut replayer, STEP_150);
        }
        assert_eq!(
            replayer.sounding(),
            1,
            "the first note holds through eleven steps"
        );
        let second = render_step(&mut replayer, STEP_150);
        assert_eq!(replayer.sounding(), 1, "one voice for both notes");
        dominant_hz(&second[1_200..], SR)
    };

    let restarted = pitch_after_second(true);
    assert!(
        (restarted - 220.0).abs() < 10.0,
        "RESTART on rewinds the second note to START, got {restarted}"
    );
    let continued = pitch_after_second(false);
    assert!(
        (continued - 880.0).abs() < 20.0,
        "RESTART off carries on from the held voice's read position, got {continued}"
    );
}

#[test]
fn the_last_note_at_a_shared_column_wins_the_one_voice() {
    let mut replayer = replayer_at(150.0, sine(440.0, 2.0));
    replayer.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::G, 4, 127, false, 0, 1),
    ]));
    replayer.start();

    let step = render_step(&mut replayer, STEP_150);
    assert_eq!(
        replayer.sounding(),
        1,
        "a second note at the same column never doubles the voice"
    );
    let g4 = 440.0 * 2f32.powf(19.0 / 12.0);
    let hz = dominant_hz(&step[1_200..], SR);
    assert!(
        (hz - g4).abs() < g4 * 0.03,
        "the last note at the shared column wins, got {hz}"
    );
}

#[test]
fn the_midi_fx_path_runs_the_roll_through_the_effect_slots() {
    let mut replayer = replayer_at(120.0, sine(440.0, 8.0));
    replayer.set_midi_fx([
        Some(midi_fx::Setting::chord(
            midi_fx::ChordType::Fifth,
            midi_fx::ChordSpread::Close,
            0.0,
            false,
        )),
        None,
    ]);
    replayer.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 32)]));
    replayer.start();

    let first = render_step(&mut replayer, STEP_120);
    assert_eq!(replayer.sounding(), 1, "the effect chain plays one voice");
    assert!(
        attack_ratio(&first) > 2.0,
        "the effect chain forwards the roll note"
    );
    let fifth = 440.0 * 2f32.powf(7.0 / 12.0);
    let hz = dominant_hz(&first[2_400..], SR);
    assert!(
        (hz - fifth).abs() < fifth * 0.03,
        "the chord's fifth is what the one voice holds, got {hz}"
    );
    for step in 1..16 {
        let buf = render_step(&mut replayer, STEP_120);
        assert_eq!(replayer.sounding(), 1, "step {step}: the chord holds");
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }

    let bar2 = render_step(&mut replayer, STEP_120);
    assert_eq!(replayer.sounding(), 1, "the chord is not doubled at bar 2");
    assert!(
        attack_ratio(&bar2) < 1.4,
        "the MIDI-FX path suppressed the long note's own restart"
    );
    for step in 17..32 {
        let buf = render_step(&mut replayer, STEP_120);
        assert_eq!(
            replayer.sounding(),
            1,
            "step {step}: no extra voice in bar 2"
        );
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 2"
        );
    }

    let bar3 = render_step(&mut replayer, STEP_120);
    assert_eq!(
        replayer.sounding(),
        1,
        "the countdown ended and the effect chain restarted"
    );
    assert!(
        attack_ratio(&bar3) > 2.0,
        "the third bar's start retriggered after 32 cells"
    );

    // A different note at the still-held long note's column still starts through the effect chain.
    let mut two_notes = replayer_at(120.0, sine(440.0, 8.0));
    two_notes.set_midi_fx([
        Some(midi_fx::Setting::chord(
            midi_fx::ChordType::Fifth,
            midi_fx::ChordSpread::Close,
            0.0,
            false,
        )),
        None,
    ]);
    two_notes.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 32),
        Note::new(Pitch::G, 4, 127, false, 0, 1),
    ]));
    two_notes.start();
    for _ in 0..16 {
        let _ = render_step(&mut two_notes, STEP_120);
    }
    let bar2 = render_step(&mut two_notes, STEP_120);
    assert!(
        attack_ratio(&bar2) > 2.0,
        "the different note at the held long note's column starts at bar 2"
    );
}

#[test]
fn transport_controls_match_the_sampler_wrapper() {
    let pattern = pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]);

    // set_bpm and set_swing: at 150 BPM full swing lengthens even steps and shortens odd ones.
    let mut swung = replayer_at(150.0, sine(440.0, 2.0));
    swung.set_swing(1.0);
    swung.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 1)]));
    swung.start();
    let _ = render_step(&mut swung, 7_200);
    assert_eq!(
        swung.position(),
        1,
        "150 BPM swung: the first sixteenth is 7 200 samples"
    );
    let _ = render_step(&mut swung, 2_400);
    assert_eq!(swung.position(), 2, "the second is 2 400 samples");

    // start_at begins on the given step.
    let mut seeked = replayer_at(150.0, sine(440.0, 2.0));
    seeked.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::C, 4, 127, false, 2, 1),
    ]));
    seeked.start_at(2);
    assert_eq!(seeked.position(), 2);
    let step = render_step(&mut seeked, STEP_150);
    let hz = dominant_hz(&step[2_400..], SR);
    assert!(
        (hz - 880.0).abs() < 20.0,
        "start_at(2) plays step 2's note, got {hz}"
    );
    assert_eq!(seeked.position(), 3);

    // start_later waits out the samples before step 0.
    let mut late = replayer_at(150.0, sine(440.0, 2.0));
    late.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 1)]));
    late.start_later(0, 100);
    let mut block = vec![0.0f32; 1_024];
    late.render(&mut block);
    assert!(
        block[..100].iter().all(|sample| *sample == 0.0),
        "nothing sounds before the delayed start"
    );
    assert!(
        block[100..].iter().any(|sample| *sample != 0.0),
        "the step sounds from the sample it was given"
    );
    assert_eq!(late.position(), 0);

    // bar_line reports the sample step 0 began on; set_pattern_at_bar waits for the wrap.
    let mut swap = replayer_at(150.0, sine(440.0, 2.0));
    swap.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 1)]));
    swap.start();
    let mut first = vec![0.0f32; STEP_150];
    swap.render(&mut first);
    assert_eq!(
        swap.bar_line(),
        Some(0),
        "a start on step 0 is a bar line at the block's head"
    );
    swap.set_pattern_at_bar(pattern_with(&[Note::new(Pitch::C, 4, 127, false, 1, 1)]));
    for cell in 1..16 {
        let step = render_step(&mut swap, STEP_150);
        // The cell-0 note's 2 ms de-click release tail spills into cell 1; the rest of the cell is
        // silent until the pending pattern applies at the bar line.
        let body = if cell == 1 { &step[100..] } else { &step[..] };
        assert!(
            rms(body) < 1e-3,
            "the pending pattern did not apply mid-bar"
        );
    }
    let bar2_cell0 = render_step(&mut swap, STEP_150);
    assert!(rms(&bar2_cell0) < 1e-3, "bar 2 cell 0 has no note");
    let bar2_cell1 = render_step(&mut swap, STEP_150);
    let hz = dominant_hz(&bar2_cell1[2_400..], SR);
    assert!(
        (hz - 880.0).abs() < 20.0,
        "the swap took effect at the bar line, got {hz}"
    );

    // set_reverse/is_reverse: a reversed bar reads from its far end.
    let mut reversed = replayer_at(150.0, sine(440.0, 2.0));
    reversed.set_pattern(pattern_with(&[
        Note::new(Pitch::C, 3, 127, false, 0, 1),
        Note::new(Pitch::C, 4, 127, false, 2, 1),
    ]));
    reversed.set_reverse(true);
    assert!(reversed.is_reverse());
    reversed.start_at(13); // sounding step 2 first
    let step = render_step(&mut reversed, STEP_150);
    let hz = dominant_hz(&step[2_400..], SR);
    assert!(
        (hz - 880.0).abs() < 20.0,
        "reverse plays step 2 first, got {hz}"
    );
    reversed.stop();
    reversed.set_reverse(false);
    assert!(!reversed.is_reverse());

    // stop releases the voice; pause keeps the step and releases, resume re-arms it.
    let mut stopped = replayer_at(150.0, sine(440.0, 2.0));
    stopped.set_pattern(Arc::clone(&pattern));
    stopped.note_on(C3, 1.0);
    stopped.start();
    let mut half = vec![0.0f32; STEP_150 / 2];
    stopped.render(&mut half);
    assert_eq!(stopped.sounding(), 1);
    stopped.stop();
    let mut tail = vec![0.0f32; STEP_150];
    stopped.render(&mut tail);
    assert_eq!(
        stopped.sounding(),
        0,
        "stop releases keyboard and sequence voices"
    );
    assert_eq!(stopped.held().count(), 0);

    let mut paused = replayer_at(150.0, sine(440.0, 2.0));
    paused.set_pattern(Arc::clone(&pattern));
    paused.start();
    let mut half = vec![0.0f32; STEP_150 / 2];
    paused.render(&mut half);
    let at_pause = paused.position();
    paused.pause();
    let mut tail = vec![0.0f32; STEP_150];
    paused.render(&mut tail);
    assert_eq!(paused.sounding(), 0, "pause releases the voice");
    assert_eq!(paused.position(), at_pause, "pause keeps the step");
    paused.resume();
    let mut resumed = vec![0.0f32; STEP_150 / 2];
    paused.render(&mut resumed);
    assert_eq!(paused.sounding(), 1, "resume re-arms the kept step");
    assert!(rms(&resumed) > 0.01, "the resumed step sounds");

    // panic cuts at once and leaves silence.
    let mut panicked = replayer_at(150.0, sine(440.0, 2.0));
    panicked.set_pattern(Arc::clone(&pattern));
    panicked.start();
    let mut half = vec![0.0f32; STEP_150 / 2];
    panicked.render(&mut half);
    assert_eq!(panicked.sounding(), 1);
    panicked.panic();
    assert_eq!(panicked.sounding(), 0, "panic cuts the voice at once");
    let mut after = vec![0.0f32; STEP_150];
    panicked.render(&mut after);
    assert!(
        after.iter().all(|sample| *sample == 0.0),
        "panic leaves silence"
    );

    // set_transpose delegates to the machine.
    let mut transposed = replayer_at(150.0, sine(440.0, 2.0));
    transposed.set_transpose(12);
    transposed.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 1)]));
    transposed.start();
    let step = render_step(&mut transposed, STEP_150);
    let hz = dominant_hz(&step[2_400..], SR);
    assert!(
        (hz - 880.0).abs() < 20.0,
        "set_transpose delegates to the machine, got {hz}"
    );
}

#[test]
fn no_allocation_in_render() {
    // The same setup renders bit-identically into a preallocated buffer, and reusing that buffer never resizes it.
    let build = || {
        let mut replayer = RePlayer::new(SR);
        replayer.set_sample(sine(440.0, 2.0));
        replayer.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
        replayer.set_amp_env(AmpEnvSettings::sampler_launch());
        replayer.set_bpm(150.0);
        replayer.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]));
        replayer.start();
        replayer
    };
    let mut first = build();
    let mut second = build();
    let mut a = vec![0.0f32; STEP_150];
    let mut b = vec![0.0f32; STEP_150];
    let capacity = a.capacity();
    for _ in 0..4 {
        first.render(&mut a);
        second.render(&mut b);
        assert_eq!(
            a.as_slice(),
            b.as_slice(),
            "the same start renders bit-identically"
        );
        assert!(a.iter().all(|sample| sample.is_finite()));
        assert_eq!(a.len(), STEP_150);
        assert_eq!(a.capacity(), capacity);
    }
}

#[test]
fn replayer_stretch_keeps_duration_across_keys() {
    let mut at_48 = replayer_with(sine(440.0, 0.5));
    at_48.set_stretch(true);
    at_48.note_on(C3, 1.0);
    let low = render(&mut at_48, 0.75);
    let low_len = last_audible(&low, 1e-3);
    let low_hz = dominant_hz(&low[4_800..14_000], SR);
    assert!(
        (low_hz - 440.0).abs() < 20.0,
        "MIDI 48 plays the file at native 440 Hz, got {low_hz}"
    );

    let mut at_60 = replayer_with(sine(440.0, 0.5));
    at_60.set_stretch(true);
    at_60.note_on(60, 1.0);
    let high = render(&mut at_60, 0.75);
    let high_len = last_audible(&high, 1e-3);
    let high_hz = dominant_hz(&high[4_800..14_000], SR);
    assert!(
        (high_hz - 880.0).abs() < 30.0,
        "MIDI 60 plays an octave up at 880 Hz, got {high_hz}"
    );
    assert!(
        low_len.abs_diff(high_len) <= 1_000,
        "STRETCH keeps the duration across keys: 48 {low_len}, 60 {high_len}"
    );
}

fn replayer_stretched(bpm: f32, repitch: bool) -> RePlayer {
    let mut replayer = RePlayer::new(SR);
    replayer.set_sample(sine(440.0, 0.5));
    replayer.set_params(open_tone(), [flat(), flat()], 0.0, repitch, true);
    replayer.set_amp_env(AmpEnvSettings::sampler_launch());
    replayer.set_bpm(bpm);
    replayer.set_stretch(true);
    replayer
}

#[test]
fn replayer_repitch_off_with_stretch_keeps_root_pitch_and_follows_tempo() {
    let duration_at = |bpm: f32, midi: u8| {
        let mut replayer = replayer_stretched(bpm, false);
        replayer.note_on(midi, 1.0);
        let buf = render_step(&mut replayer, (SR * 0.75) as usize);
        let hz = dominant_hz(&buf[4_800..14_000], SR);
        assert!(
            (hz - 440.0).abs() < 20.0,
            "REPITCH off keeps MIDI {midi} at native 440 Hz, got {hz}"
        );
        last_audible(&buf, 1e-3)
    };
    let low_130 = duration_at(130.0, C3);
    let high_130 = duration_at(130.0, 60);
    assert!(
        low_130.abs_diff(high_130) <= 1_000,
        "both keys share the duration: 48 {low_130}, 60 {high_130}"
    );
    let at_260 = duration_at(260.0, C3);
    assert!(
        at_260 < low_130 - 6_000,
        "260 BPM halves the stretched duration: 130 {low_130}, 260 {at_260}"
    );
    assert!(
        at_260.abs_diff(low_130 / 2) <= 1_500,
        "260 BPM is half of 130 BPM: 130 {low_130}, 260 {at_260}"
    );
}

#[test]
fn replayer_restart_off_carries_a_stretch_position() {
    let mut machine = replayer_with(marker());
    machine.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
    machine.set_stretch(true);
    machine.note_on(C3, 1.0);
    let _ = render(&mut machine, 1.2);
    assert_eq!(machine.sounding(), 1, "the note is still held");

    // Turning the request off must not change the sounding note's stretched mode.
    machine.set_stretch(false);
    machine.note_on(60, 1.0);
    let continuing = render(&mut machine, 0.9);
    let hz = dominant_hz(&continuing[2_400..12_000], SR);
    assert!(
        (hz - 1_760.0).abs() < 50.0,
        "continuing in the 880 Hz half an octave up is 1760 Hz, got {hz}"
    );
    let late = rms(&continuing[20_000..36_000]);
    assert!(
        late > 0.01,
        "the continued note keeps its stretched duration, rms {late}"
    );
}

fn replayer_hi_q(bpm: f32, repitch: bool) -> RePlayer {
    let mut replayer = RePlayer::new(SR);
    replayer.set_sample(sine(440.0, 0.5));
    replayer.set_params(open_tone(), [flat(), flat()], 0.0, repitch, true);
    replayer.set_amp_env(AmpEnvSettings::sampler_launch());
    replayer.set_bpm(bpm);
    replayer.set_stretch(true);
    replayer.set_live(false);
    replayer
}

#[test]
fn hi_q_replayer_keeps_repitch_and_restart_rules() {
    // REPITCH off + STRETCH + HI-Q: every key plays native 440 Hz and duration follows tempo.
    let duration_at = |bpm: f32, midi: u8| -> (f32, usize) {
        let mut replayer = replayer_hi_q(bpm, false);
        replayer.note_on(midi, 1.0);
        let buf = render_step(&mut replayer, (SR * 0.75) as usize);
        let hz = dominant_hz(&buf[4_800..14_000], SR);
        (hz, last_audible(&buf, 1e-3))
    };
    let (low_hz, low_len) = duration_at(130.0, C3);
    let (high_hz, high_len) = duration_at(130.0, 60);
    assert!(
        (low_hz - 440.0).abs() < 20.0,
        "REPITCH off keeps C3 at native 440 Hz, got {low_hz}"
    );
    assert!(
        (high_hz - 440.0).abs() < 20.0,
        "REPITCH off keeps MIDI 60 at native 440 Hz, got {high_hz}"
    );
    assert!(
        low_len.abs_diff(high_len) <= 1_000,
        "both keys share the stretched duration: 48 {low_len}, 60 {high_len}"
    );
    assert!(
        low_len.abs_diff(24_000) <= 2_500,
        "HI-Q keeps the half-second span at 130 BPM, got {low_len}"
    );
    let (_, at_260) = duration_at(260.0, C3);
    assert!(
        at_260 < low_len - 6_000,
        "260 BPM halves the HI-Q stretched duration: 130 {low_len}, 260 {at_260}"
    );
    assert!(
        at_260.abs_diff(low_len / 2) <= 1_500,
        "260 BPM is half of 130 BPM: 130 {low_len}, 260 {at_260}"
    );

    // RESTART off: note_continue keeps the HI-Q position and retunes the pitch, and the quality is
    // sampled at note-on (toggling live mid-note does not change the sounding note).
    let continuation = |live_from_start: bool, toggle_live: bool| -> (Vec<f32>, f32) {
        let mut machine = replayer_with(marker());
        machine.set_params(open_tone(), [flat(), flat()], 0.0, true, false);
        machine.set_stretch(true);
        machine.set_live(live_from_start);
        machine.note_on(C3, 1.0);
        let _ = render(&mut machine, 1.2);
        assert_eq!(machine.sounding(), 1, "the note is still held");
        if toggle_live {
            machine.set_live(!live_from_start);
        }
        machine.note_on(60, 1.0);
        let buf = render(&mut machine, 0.9);
        let hz = dominant_hz(&buf[2_400..12_000], SR);
        (buf, hz)
    };
    let (steady, hz) = continuation(false, false);
    let (toggled, _) = continuation(false, true);
    let (live, _) = continuation(true, false);
    assert_eq!(
        steady, toggled,
        "a continued note keeps the quality it was struck with"
    );
    assert!(steady != live, "HI-Q rendered the continued note");
    assert!(
        (hz - 1_760.0).abs() < 50.0,
        "continuing in the 880 Hz half an octave up is 1760 Hz, got {hz}"
    );
    let late = rms(&steady[20_000..36_000]);
    assert!(
        late > 0.01,
        "the continued note keeps its stretched duration, rms {late}"
    );
}

#[test]
fn hi_q_replayer_with_no_sample_is_silent_and_finite() {
    let mut machine = RePlayerMachine::new(SR);
    machine.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    machine.set_stretch(true);
    machine.set_live(false);
    machine.note_on(C3, 1.0);
    assert_eq!(
        machine.sounding(),
        0,
        "no sample starts no voice under HI-Q"
    );
    let silent = render(&mut machine, 0.05);
    assert!(
        silent
            .iter()
            .all(|sample| sample.is_finite() && *sample == 0.0),
        "a HI-Q replayer with no sample renders finite silence"
    );
}
