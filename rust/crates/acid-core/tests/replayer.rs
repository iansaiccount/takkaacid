//! The one-voice re-player machine: one sample, one voice, pitch, START and RESTART.
//!
//! A 440 Hz sine at 48 kHz is the file unless a test wants to see *where* in the file it is reading — then a
//! two-half marker (220 Hz for the first second, 880 Hz for the second) makes the read position audible as pitch.

use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::{dominant_hz, rms};
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::param;
use acid_core::replayer::RePlayerMachine;
use acid_core::sampler::Tone;

const SR: f32 = 48_000.0;
const C2: u8 = 36;
const C3: u8 = 48;

fn sine(hz: f32, seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * hz * i as f32 / SR).sin())
        .collect::<Vec<_>>()
        .into()
}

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

fn swing(buf: &[f32], window: usize, measure: impl Fn(&[f32]) -> f32) -> f32 {
    let values: Vec<f32> = buf.chunks(window).map(&measure).collect();
    let high = values.iter().fold(0.0f32, |m, v| m.max(*v));
    let low = values.iter().fold(f32::INFINITY, |m, v| m.min(*v));
    high / low.max(1e-9)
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
