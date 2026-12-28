use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::rms;
use acid_core::delay::Division;
use acid_core::fm::{Fm, FmMachine, FmPatch, PackedVoice};
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::param;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::sampler::{PolySurface, Tone};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fm")
}

fn patch(name: &str) -> Arc<FmPatch> {
    let hex = fs::read_to_string(fixture_dir().join(format!("{name}.hex"))).unwrap();
    let hex = hex.trim();
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let mut arr = [0u8; 128];
    arr.copy_from_slice(&bytes);
    Arc::new(FmPatch::from_packed(&PackedVoice(arr)))
}

fn lfos() -> [Setting; 2] {
    [Setting::default(), Setting::default()]
}

fn machine(patch: Arc<FmPatch>) -> FmMachine {
    let algo = patch.algorithm;
    let mut m = FmMachine::new(48_000.0, patch);
    m.set_params(Tone::LAUNCH, lfos(), algo);
    m
}

fn render_seconds(m: &mut FmMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (48_000.0 * seconds) as usize];
    m.render(&mut out);
    out
}

fn finite_and_bounded(out: &[f32]) {
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(out.iter().all(|x| x.abs() <= 1.0));
}

#[test]
fn fm_voices_allocate_steal_and_release_by_owner_without_clicks() {
    let p = patch("algo01_ratio");
    let mut m = machine(p.clone());
    let seq_id = m.strike(60, 0.8, false).expect("sequence voice");
    assert!(PolySurface::token_active(&m, seq_id));
    m.note_on(64, 0.8);
    assert_eq!(m.sounding(), 2);
    assert!(m.is_held(64));
    assert!(!m.is_held(60));

    m.release_note(seq_id);
    assert!(m.is_held(64));
    let _ = render_seconds(&mut m, 0.2);
    assert!(!PolySurface::token_active(&m, seq_id));
    assert!(m.is_held(64));

    // Fill the fixed pool; further strikes steal without growing the count.
    for i in 0..12 {
        let _ = m.strike(48 + i, 0.9, i % 2 == 0);
    }
    assert_eq!(m.sounding(), 8);
    let out = render_seconds(&mut m, 0.05);
    finite_and_bounded(&out);

    // Releasing a key does not release a sequence token on the same pitch.
    let mut m2 = machine(p);
    m2.note_on(60, 0.9);
    let id = m2.strike(60, 0.9, false).unwrap();
    m2.note_off(60);
    assert!(!m2.is_held(60));
    assert!(PolySurface::token_active(&m2, id));
    m2.release_note(id);
    let out = render_seconds(&mut m2, 2.0);
    finite_and_bounded(&out);
    assert_eq!(m2.sounding(), 0);
}

#[test]
fn fm_release_tail_is_governed_by_dx7_envelopes_not_a_vca_envelope() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.note_on(60, 1.0);
    let _ = render_seconds(&mut m, 0.02);
    assert_eq!(m.sounding(), 1);
    m.note_off(60);
    assert!(!m.is_held(60));
    // The voice remains active through its DX7 release tail.
    let mut out = vec![0.0f32; 128];
    m.render(&mut out);
    assert_eq!(m.sounding(), 1, "release tail still sounding after key-up");
    let tail = render_seconds(&mut m, 2.0);
    finite_and_bounded(&tail);
    assert_eq!(m.sounding(), 0, "voice retires when its envelopes finish");
}

#[test]
fn fm_tone_stage_and_rack_lfos_apply_after_the_operator_sum() {
    let p = patch("algo01_ratio");
    let mut low = machine(p.clone());
    low.set_params(
        Tone {
            cutoff: 0.05,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    let mut high = machine(p.clone());
    high.set_params(
        Tone {
            cutoff: 0.95,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    low.note_on(60, 0.9);
    high.note_on(60, 0.9);
    let a = render_seconds(&mut low, 0.02);
    let b = render_seconds(&mut high, 0.02);
    finite_and_bounded(&a);
    finite_and_bounded(&b);
    assert_ne!(a, b, "CUT OFF changes the post-FM filter");

    let mut accented = machine(p.clone());
    let _ = accented.strike(60, 0.9, true);
    let mut plain = machine(p.clone());
    let _ = plain.strike(60, 0.9, false);
    let a = render_seconds(&mut accented, 0.02);
    let b = render_seconds(&mut plain, 0.02);
    assert_ne!(a, b, "ACCENT changes the post-FM stage");

    let mut tuned = machine(p.clone());
    tuned.set_params(
        Tone {
            tuning: 0.0,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    let mut tuned_up = machine(p.clone());
    tuned_up.set_params(
        Tone {
            tuning: 1.0,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    tuned.note_on(60, 0.9);
    tuned_up.note_on(60, 0.9);
    let a = render_seconds(&mut tuned, 0.02);
    let b = render_seconds(&mut tuned_up, 0.02);
    assert_ne!(a, b, "TUNING transposes the FM note");

    let mut with_lfo = machine(p.clone());
    let set = Setting {
        rate: 0.8,
        depth: 1.0,
        dest: Dest::Cutoff,
        ..Setting::default()
    };
    with_lfo.set_params(Tone::LAUNCH, [set, Setting::default()], p.algorithm);
    let mut no_lfo = machine(p.clone());
    with_lfo.note_on(60, 0.9);
    no_lfo.note_on(60, 0.9);
    let a = render_seconds(&mut with_lfo, 0.05);
    let b = render_seconds(&mut no_lfo, 0.05);
    assert_ne!(a, b, "rack LFO cutoff destination modulates the FM voice");

    let mut pitch_lfo = machine(p.clone());
    let pitch_set = Setting {
        rate: 0.5,
        depth: 1.0,
        dest: Dest::Pitch,
        ..Setting::default()
    };
    pitch_lfo.set_params(Tone::LAUNCH, [pitch_set, Setting::default()], p.algorithm);
    let mut no_pitch_lfo = machine(p.clone());
    pitch_lfo.note_on(60, 0.9);
    no_pitch_lfo.note_on(60, 0.9);
    let a = render_seconds(&mut pitch_lfo, 0.05);
    let b = render_seconds(&mut no_pitch_lfo, 0.05);
    assert_ne!(a, b, "rack LFO pitch destination modulates the FM voice");

    let mut panned = machine(p.clone());
    let pan_set = Setting {
        rate: 0.5,
        depth: 1.0,
        dest: Dest::Pan,
        ..Setting::default()
    };
    panned.set_params(Tone::LAUNCH, [pan_set, Setting::default()], 0);
    panned.note_on(60, 0.9);
    let _ = render_seconds(&mut panned, 0.05);
    assert!(
        panned.pan().abs() > 0.0,
        "PAN destination reaches the mixer"
    );
}

#[test]
fn an_off_lfo_matches_the_depth_zero_fm_baseline() {
    let p = patch("algo01_ratio");
    let off = Setting {
        rate: 0.8,
        shape: Shape::Saw,
        dest: Dest::Cutoff,
        depth: 1.0,
        retrigger: 0,
        on: false,
    };
    let baseline = Setting { depth: 0.0, ..off };
    let render = |setting: Setting| {
        let mut m = machine(p.clone());
        m.set_params(Tone::LAUNCH, [setting, Setting::default()], p.algorithm);
        m.note_on(60, 0.9);
        render_seconds(&mut m, 0.05)
    };
    assert_eq!(
        render(off),
        render(baseline),
        "an off LFO renders exactly the depth-zero FM baseline"
    );
    assert_ne!(
        render(Setting { on: true, ..off }),
        render(baseline),
        "turning the FM LFO on restores modulation"
    );
}

#[test]
fn fm_pattern_and_live_notes_play_through_poly_player_and_midi_fx() {
    let p = patch("algo01_ratio");
    let mut fm = Fm::new(48_000.0, p.clone());
    fm.set_params(Tone::LAUNCH, lfos(), p.algorithm);
    fm.set_bpm(120.0);
    let mut pattern = Pattern::empty();
    assert!(
        pattern
            .add_note(Note::new(Pitch::C, 4, 110, false, 0, 2))
            .is_some()
    );
    fm.set_pattern(Arc::new(pattern));
    fm.start();
    let mut out = vec![0.0f32; 4_800];
    fm.render(&mut out);
    finite_and_bounded(&out);
    assert!(out.iter().any(|x| *x != 0.0), "pattern note should sound");
    fm.stop();
    let mut tail = vec![0.0f32; 48_000];
    fm.render(&mut tail);
    finite_and_bounded(&tail);

    // Live note + arpeggiator MIDI effect + reverse/transpose on the FM performer.
    fm.set_midi_fx([
        Some(midi_fx::Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            2,
            false,
            false,
        )),
        None,
    ]);
    fm.set_transpose(12);
    fm.set_reverse(true);
    fm.note_on(60, 0.9);
    let mut live = vec![0.0f32; 4_800];
    fm.render(&mut live);
    finite_and_bounded(&live);
    assert!(live.iter().any(|x| *x != 0.0), "arp should output notes");
    fm.note_off(60);
    fm.stop();
    let mut flush = vec![0.0f32; 4_800];
    fm.render(&mut flush);
    finite_and_bounded(&flush);
}

#[test]
fn fm_render_is_block_size_independent_and_free_of_nan_or_clipping() {
    let p = patch("fixed_mode");
    let render = |chunks: &[usize]| {
        let mut m = machine(p.clone());
        m.set_params(Tone::LAUNCH, lfos(), p.algorithm);
        m.note_on(60, 0.9);
        let mut out = vec![0.0f32; 1_024];
        let mut pos = 0;
        let mut idx = 0;
        while pos < out.len() {
            let take = chunks[idx % chunks.len()].min(out.len() - pos);
            m.render(&mut out[pos..pos + take]);
            pos += take;
            idx += 1;
        }
        out
    };
    let one = render(&[1_024]);
    let split = render(&[1, 17, 64, 100, 7]);
    finite_and_bounded(&one);
    assert_eq!(
        one, split,
        "block size must not change the rendered samples"
    );
}

#[test]
fn algo_change_applies_to_the_holding_voice() {
    let p = patch("algo01_ratio");
    let mut m = machine(p.clone());
    m.note_on(60, 0.9);
    let first = render_seconds(&mut m, 0.02);
    m.set_params(Tone::LAUNCH, lfos(), 1);
    let second = render_seconds(&mut m, 0.02);
    assert_ne!(
        first, second,
        "set_params algorithm applies while a voice holds"
    );
}

#[test]
fn fm_neutral_amp_env_is_bit_identical_and_keeps_the_dx7_tail() {
    let p = patch("algo01_ratio");
    let render = |env: Option<AmpEnvSettings>| {
        let mut m = machine(p.clone());
        if let Some(env) = env {
            m.set_amp_env(env);
        }
        m.note_on(60, 1.0);
        let held = render_seconds(&mut m, 0.02);
        m.note_off(60);
        let mut tail = vec![0.0f32; 128];
        m.render(&mut tail);
        let sounding = m.sounding();
        (held, tail, sounding)
    };
    let plain = render(None);
    let neutral = render(Some(AmpEnvSettings::fm_launch()));
    let neutral_with_decay = render(Some(AmpEnvSettings {
        decay: 1.0,
        ..AmpEnvSettings::fm_launch()
    }));
    assert_eq!(
        plain.0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        neutral.0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "neutral FM held samples must be bit-identical"
    );
    assert_eq!(
        plain.1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        neutral.1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "neutral FM release samples must be bit-identical"
    );
    assert_eq!(
        neutral.0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        neutral_with_decay
            .0
            .iter()
            .map(|x| x.to_bits())
            .collect::<Vec<_>>(),
        "decay is inaudible while sustain is 100%"
    );
    assert_eq!(neutral.2, 1, "the DX7 release tail still owns the voice");
    assert_eq!(plain.2, 1);
}

#[test]
fn fm_active_amp_env_shapes_attack_sustain_and_release() {
    let p = patch("algo01_ratio");

    // A 100 ms VCA attack: the beginning is quieter than the end of the attack.
    let mut ramped = machine(p.clone());
    ramped.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(100.0),
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    ramped.note_on(60, 1.0);
    let buf = render_seconds(&mut ramped, 0.15);
    assert!(
        rms(&buf[3_840..4_320]) > rms(&buf[..480]) * 2.0,
        "the VCA attack should rise"
    );

    // Sustain 20% against sustain 100%, same DX7 patch and same window.
    let held = |sustain: f32| {
        let mut m = machine(p.clone());
        m.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 0.0,
            sustain,
            release: 0.0,
        });
        m.note_on(60, 1.0);
        render_seconds(&mut m, 0.12)
    };
    let full = held(1.0);
    let low = held(0.2);
    let window = 2_400..5_760;
    let ratio = rms(&low[window.clone()]) / rms(&full[window]);
    assert!(
        (ratio - 0.2).abs() < 0.08,
        "the VCA sustain should scale the held note: {ratio}"
    );

    // A long release holds the voice after key-up.
    let mut released = machine(p.clone());
    released.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(400.0),
    });
    released.note_on(60, 1.0);
    let _ = render_seconds(&mut released, 0.02);
    released.note_off(60);
    let tail = render_seconds(&mut released, 0.1);
    assert!(rms(&tail[..4_800]) > 0.0001, "the VCA release is audible");
    assert_eq!(released.sounding(), 1, "voice is still releasing at 100 ms");
    let _ = render_seconds(&mut released, 0.4);
    assert_eq!(released.sounding(), 0, "voice retires when the VCA is idle");
}

#[test]
fn fm_active_vca_short_release_can_retire_before_the_dx7_tail() {
    let p = patch("algo01_ratio");
    let mut neutral = machine(p.clone());
    neutral.note_on(60, 1.0);
    let _ = render_seconds(&mut neutral, 0.01);
    neutral.note_off(60);
    let mut tail = vec![0.0f32; 128];
    neutral.render(&mut tail);
    assert_eq!(neutral.sounding(), 1, "neutral keeps the DX7 release tail");

    let mut short = machine(p);
    short.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(1.0),
    });
    short.note_on(60, 1.0);
    let _ = render_seconds(&mut short, 0.01);
    short.note_off(60);
    let mut gone = vec![0.0f32; 128];
    short.render(&mut gone);
    assert_eq!(
        short.sounding(),
        0,
        "a 1 ms VCA release cuts a long DX7 tail"
    );
}

#[test]
fn fm_active_vca_zero_release_is_an_immediate_fade() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 0.5,
        release: 0.0,
    });
    m.note_on(60, 1.0);
    let held = render_seconds(&mut m, 0.02);
    assert!(rms(&held) > 0.0001, "the active VCA note sounds while held");
    m.note_off(60);
    let mut gone = vec![0.0f32; 128];
    m.render(&mut gone);
    assert_eq!(m.sounding(), 0, "the active 0 ms voice retires at once");
    assert!(!m.is_held(60), "the key is released at once");
}

#[test]
fn fm_switching_to_neutral_during_a_vca_release_hands_the_tail_to_the_dx7_envelope() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(800.0),
    });
    m.note_on(60, 1.0);
    let _ = render_seconds(&mut m, 0.02);
    m.note_off(60);
    let held = render_seconds(&mut m, 0.1);
    assert!(rms(&held) > 0.0001);
    assert_eq!(m.sounding(), 1, "the VCA release is in flight");
    m.set_amp_env(AmpEnvSettings::fm_launch());
    let mut retired_ms = 0;
    while m.sounding() > 0 && retired_ms < 6_000 {
        let tail = render_seconds(&mut m, 0.05);
        finite_and_bounded(&tail);
        retired_ms += 50;
    }
    assert_eq!(
        m.sounding(),
        0,
        "returning to neutral during a VCA release must let the DX7 note key up and finish"
    );
    let silent = render_seconds(&mut m, 0.05);
    assert!(rms(&silent) < 1e-6, "the handoff must end in silence");
}

#[test]
fn fm_switching_to_active_during_a_neutral_release_keeps_the_dx7_tail() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.note_on(60, 1.0);
    let _ = render_seconds(&mut m, 0.02);
    m.note_off(60);
    let early = render_seconds(&mut m, 0.01);
    assert!(rms(&early) > 0.0001);
    assert_eq!(m.sounding(), 1, "the neutral DX7 tail is still running");
    m.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(800.0),
    });
    let tail = render_seconds(&mut m, 0.01);
    assert!(
        rms(&tail) > 0.0001,
        "the already-releasing DX7 tail must not be cut"
    );
    assert_eq!(
        m.sounding(),
        1,
        "activating the VCA on a releasing neutral voice keeps its DX7 lifetime"
    );
}

#[test]
fn fm_active_release_outlives_the_dx7_tail_until_the_vca_is_idle() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(2_000.0),
    });
    m.note_on(60, 1.0);
    let _ = render_seconds(&mut m, 0.02);
    m.note_off(60);
    let mid = render_seconds(&mut m, 1.0);
    finite_and_bounded(&mid);
    assert_eq!(
        m.sounding(),
        1,
        "an active 2 s VCA release keeps the held DX7 source alive past 1 s"
    );
    let rest = render_seconds(&mut m, 1.2);
    finite_and_bounded(&rest);
    assert_eq!(
        m.sounding(),
        0,
        "the voice retires when the VCA release reaches idle"
    );
}

#[test]
fn fm_active_amp_env_handles_stealing_retrigger_and_panic() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(20.0),
        decay: 0.0,
        sustain: 0.5,
        release: param::amp_env_position_ms(100.0),
    });
    m.note_on(60, 0.9);
    let _ = render_seconds(&mut m, 0.01);
    m.note_on(60, 0.9); // retrigger the same key from its current VCA level
    let retrig = render_seconds(&mut m, 0.05);
    finite_and_bounded(&retrig);
    for i in 0..12 {
        let _ = m.strike(48 + i, 0.9, i % 2 == 0);
    }
    assert_eq!(m.sounding(), 8);
    let stolen = render_seconds(&mut m, 0.05);
    finite_and_bounded(&stolen);
    m.panic();
    assert_eq!(m.sounding(), 0);
    let silent = render_seconds(&mut m, 0.01);
    assert!(rms(&silent) < 1e-6, "panic cuts the FM VCA immediately");
}

#[test]
fn fm_reused_voice_starts_from_zero_after_its_vca_finishes() {
    let p = patch("algo01_ratio");
    let active_env = AmpEnvSettings {
        attack: param::amp_env_position_ms(100.0),
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(2_000.0),
    };
    let mut reused = machine(p.clone());
    reused.set_amp_env(active_env);
    reused.note_on(60, 1.0);
    let _ = render_seconds(&mut reused, 0.05);
    reused.note_off(60);
    let mut retired_ms = 0;
    while reused.sounding() > 0 && retired_ms < 2_600 {
        let _ = render_seconds(&mut reused, 0.01);
        retired_ms += 10;
    }
    assert_eq!(reused.sounding(), 0, "the VCA release retires the voice");

    reused.note_on(60, 1.0);
    let early = render_seconds(&mut reused, 0.01);

    let mut fresh = machine(p);
    fresh.set_amp_env(active_env);
    fresh.note_on(60, 1.0);
    let reference = render_seconds(&mut fresh, 0.01);

    let early_rms = rms(&early);
    let reference_rms = rms(&reference);
    assert!(
        early_rms < reference_rms * 1.6,
        "reused voice started its VCA from a leftover release level: {early_rms} vs {reference_rms}"
    );
}

#[test]
fn fm_active_amp_env_decay_follows_the_decay_lfo() {
    let p = patch("algo01_ratio");
    let render = |with_lfo: bool| {
        let mut m = machine(p.clone());
        let lfos = if with_lfo {
            [
                Setting {
                    rate: 0.85,
                    shape: Shape::Sine,
                    dest: Dest::Decay,
                    depth: 1.0,
                    retrigger: 0,
                    on: true,
                },
                Setting::default(),
            ]
        } else {
            lfos()
        };
        m.set_params(
            Tone {
                env_mod: 0.0,
                ..Tone::LAUNCH
            },
            lfos,
            p.algorithm,
        );
        m.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 0.2,
            release: 0.0,
        });
        m.note_on(60, 1.0);
        render_seconds(&mut m, 0.25)
    };
    let plain = render(false);
    let moving = render(true);
    let max_diff = plain
        .iter()
        .zip(&moving)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_diff > 0.01,
        "an LFO on DECAY should modulate the active FM VCA decay: {max_diff}"
    );
}

/// How much louder a step's first 10 ms are than its last 10 ms: a fresh strike attacks from zero and decays towards
/// the sustain, so the ratio is well above one, while a held note stays at its sustain and reads near one.
fn attack_ratio(step: &[f32]) -> f32 {
    let peak = |slice: &[f32]| slice.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let early = peak(&step[..480]);
    let late = peak(&step[step.len() - 480..]);
    if late <= 1e-6 {
        return f32::INFINITY;
    }
    early / late
}

#[test]
fn fm_holds_a_long_note_across_the_loop() {
    let p = patch("algo04_fb");
    let mut fm = Fm::new(48_000.0, p.clone());
    fm.set_params(Tone::LAUNCH, lfos(), p.algorithm);
    // A decaying VCA makes a retrigger visible: a fresh strike attacks from the top, a held note sits at its sustain.
    fm.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.2,
        sustain: 0.2,
        release: 0.0,
    });
    fm.set_bpm(120.0);
    let mut pattern = Pattern::empty();
    assert!(
        pattern
            .add_note(Note::new(Pitch::C, 4, 110, false, 0, 32))
            .is_some()
    );
    fm.set_pattern(Arc::new(pattern));
    fm.start();

    let render_step = |fm: &mut Fm| {
        let mut out = vec![0.0f32; 6_000];
        fm.render(&mut out);
        out
    };
    let first = render_step(&mut fm);
    assert!(attack_ratio(&first) > 2.0, "step 0 attacks");
    for step in 1..16 {
        let buf = render_step(&mut fm);
        assert_eq!(fm.sounding(), 1, "step {step}: one held voice in bar 1");
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 1"
        );
    }

    // Bar 2, cell 0: the note has 16 cells left and suppresses its own restart.
    let bar2 = render_step(&mut fm);
    assert_eq!(fm.sounding(), 1, "the long note is not doubled at bar 2");
    assert!(
        attack_ratio(&bar2) < 1.4,
        "the start column did not retrigger inside bar 2"
    );
    for step in 17..31 {
        let buf = render_step(&mut fm);
        assert_eq!(fm.sounding(), 1, "step {step}: one held voice in bar 2");
        assert!(
            attack_ratio(&buf) < 1.4,
            "step {step}: no attack inside bar 2"
        );
    }

    // Bar 2's last cell holds; the countdown reaches zero at the boundary after it.
    let last = render_step(&mut fm);
    assert!(attack_ratio(&last) < 1.4, "the last cell of bar 2 holds");

    // Bar 3, cell 0: the 32-cell countdown ended, so the start column fires again.
    let bar3 = render_step(&mut fm);
    assert_eq!(fm.sounding(), 1, "the note restarted at bar 3");
    assert!(
        attack_ratio(&bar3) > 2.0,
        "the third bar's start column retriggered after 32 cells"
    );
}
