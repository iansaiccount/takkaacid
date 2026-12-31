//! The ADSR amp envelope settings and the sampler/poly-sampler voice path that uses them.

use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::rms;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::param;
use acid_core::pitch::midi_to_hz;
use acid_core::sampler::{Loop, Patch, PolySampler, Region, Sampler, SamplerMachine, Tone, Zone};
use acid_core::voice::DEFAULT_DECAY_KNOB;

mod common;
use common::*;

const C3: u8 = 48;

/// The legacy launch tone with its sampled `decay: 0.35`, which these envelope tests exercise.
fn open_tone() -> Tone {
    Tone {
        tuning: 0.5,
        cutoff: 1.0,
        resonance: 0.0,
        env_mod: 0.0,
        decay: 0.35,
        accent: 0.0,
    }
}

fn two_zones(region: Region, seconds: f32) -> Patch {
    Patch {
        name: "ADSR TEST".to_string(),
        zones: vec![
            Zone {
                sample: sine(440.0, seconds),
                root_hz: midi_to_hz(f32::from(C3)),
                key_low: C3,
                key_high: 59,
                level: 1.0,
                region,
            },
            Zone {
                sample: sine(880.0, seconds),
                root_hz: midi_to_hz(60.0),
                key_low: 60,
                key_high: 71,
                level: 1.0,
                region,
            },
        ],
        launch: open_tone(),
    }
}

fn whole_patch() -> Patch {
    two_zones(Region::whole((SR * 2.0) as usize), 2.0)
}

fn machine() -> SamplerMachine {
    let mut machine = SamplerMachine::new(SR, Arc::new(whole_patch()));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine
}

fn render(machine: &mut SamplerMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
}

fn render_poly(machine: &mut PolySampler, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
}

#[test]
fn amp_env_mapping_matches_legacy_and_neutral_launch() {
    assert!(param::amp_env_ms(0.0).abs() < 1e-6, "0 maps to 0 ms");
    assert!(
        (param::amp_env_ms(1.0) - 2000.0).abs() < 0.01,
        "1 maps to 2 s"
    );
    assert!(param::amp_env_ms(0.5) > 0.0 && param::amp_env_ms(0.5) < 2000.0);
    for ms in [0.5, 2.0, 20.0, 250.0, 1999.0] {
        let pos = param::amp_env_position_ms(ms);
        let back = param::amp_env_ms(pos);
        assert!(
            (back - ms).abs() < 0.05,
            "{ms} ms round-tripped to {back} ms via {pos}"
        );
    }

    let legacy = AmpEnvSettings::legacy_sampler(0.35);
    let mapped = legacy.mapped();
    assert!((mapped.attack_ms - 2.0).abs() < 1e-6, "legacy attack");
    assert!(
        (mapped.decay_seconds - param::decay_seconds(0.35)).abs() < 1e-7,
        "legacy decay follows the old DECAY knob"
    );
    assert!((mapped.sustain - 0.35).abs() < 1e-6, "legacy sustain");
    assert!((mapped.release_ms - 20.0).abs() < 1e-6, "legacy release");
    assert_eq!(
        AmpEnvSettings::sampler_launch(),
        AmpEnvSettings::legacy_sampler(DEFAULT_DECAY_KNOB)
    );

    let fm = AmpEnvSettings::fm_launch();
    assert!(fm.is_fm_neutral(), "FM launches with the VCA bypassed");
    assert!(!AmpEnvSettings { attack: 0.5, ..fm }.is_fm_neutral());
    assert!(
        !AmpEnvSettings {
            sustain: 0.99,
            ..fm
        }
        .is_fm_neutral()
    );
    assert!(!AmpEnvSettings { release: 0.5, ..fm }.is_fm_neutral());
    // Decay cannot matter while sustain is 100%: moving it alone stays neutral.
    assert!(AmpEnvSettings { decay: 1.0, ..fm }.is_fm_neutral());
}

#[test]
fn zero_attack_and_release_on_a_sample_voice_still_declick() {
    // A 440 Hz sine sample voice at velocity 1.0: zero attack must not jump to full level in one
    // sample. The sine starts at zero and reaches its first peak near sample 27, where a 2 ms
    // ramp is below a third of its settled level; a zero-time attack steps it to full instead.
    let mut machine = SamplerMachine::new(SR, Arc::new(whole_patch()));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    machine.note_on(C3, 1.0);
    let attack = render(&mut machine, 0.01);
    let early_peak = attack[..48]
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let steady_peak = attack[240..]
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    assert!(
        steady_peak > 0.1,
        "the test patch should sound at full velocity, settled peak {steady_peak}"
    );
    assert!(
        early_peak < steady_peak * 0.5,
        "zero attack stepped instead of ramping: first millisecond peaks at {early_peak}, \
         settled {steady_peak}"
    );
    let _ = render(&mut machine, 0.05);
    machine.note_off(C3);
    let release = render(&mut machine, 0.01);
    assert!(
        release[..96].iter().any(|x| x.abs() > 0.02),
        "zero release cut in one step instead of ramping over the 2 ms de-click"
    );
    let _ = render(&mut machine, 0.01);
    assert_eq!(machine.sounding(), 0, "the 2 ms release finishes");
}

#[test]
fn sampler_attack_ramps_in_and_sustain_holds_the_level() {
    // A 100 ms attack, no decay, full sustain.
    let mut ramped = machine();
    ramped.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(100.0),
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    ramped.note_on(C3, 1.0);
    let buf = render(&mut ramped, 0.2);
    let early = rms(&buf[..480]); // first 10 ms
    let late = rms(&buf[4_320..4_800]); // last 10 ms of the attack
    assert!(
        late > early * 3.0,
        "the attack should rise: early {early}, late {late}"
    );

    // Short decay to 20% sustain: after the decay the level is far below full sustain.
    let mut full = machine();
    full.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    full.note_on(C3, 1.0);
    let full_buf = render(&mut full, 0.2);

    let mut decayed = machine();
    decayed.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0, // 30 ms
        sustain: 0.2,
        release: 0.0,
    });
    decayed.note_on(C3, 1.0);
    let decayed_buf = render(&mut decayed, 0.2);
    let window = 2_400..9_600;
    let ratio = rms(&decayed_buf[window.clone()]) / rms(&full_buf[window]);
    assert!(
        (ratio - 0.2).abs() < 0.08,
        "sustain should settle near 20% of full, measured {ratio}"
    );
}

#[test]
fn sampler_release_tail_last_until_the_envelope_is_idle() {
    let mut machine = machine();
    machine.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(300.0),
    });
    machine.note_on(C3, 1.0);
    let _ = render(&mut machine, 0.1);
    assert_eq!(machine.sounding(), 1);

    machine.note_off(C3);
    let tail = render(&mut machine, 0.15);
    assert!(
        rms(&tail[..4_800]) > 0.05,
        "the release should still be audible after 100 ms"
    );
    assert_eq!(
        machine.sounding(),
        1,
        "the release is still running at 150 ms"
    );
    let _ = render(&mut machine, 0.3);
    assert_eq!(machine.sounding(), 0, "the voice frees when release ends");
}

#[test]
fn sampler_stop_releases_and_panic_cuts_immediately() {
    let mut sampler = Sampler::new(SR, Arc::new(whole_patch()));
    sampler.set_params(open_tone(), [flat(), flat()], 0);
    sampler.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(400.0),
    });
    sampler.note_on(C3, 1.0);
    let mut buf = vec![0.0f32; 4_800];
    sampler.render(&mut buf);
    assert_eq!(sampler.sounding(), 1);

    sampler.stop();
    assert_eq!(sampler.sounding(), 1, "stop releases instead of cutting");
    let mut tail = vec![0.0f32; 4_800];
    sampler.render(&mut tail);
    assert!(rms(&tail) > 0.05, "stop tail is audible");

    sampler.panic();
    assert_eq!(sampler.sounding(), 0, "panic cuts immediately");
    let mut silent = vec![0.0f32; 4_800];
    sampler.render(&mut silent);
    assert!(rms(&silent) < 1e-6, "panic leaves silence");
}

#[test]
fn poly_sampler_uses_its_amp_envelope() {
    let mut poly = PolySampler::new(SR, Arc::new(whole_patch()));
    poly.set_params(open_tone(), [flat(), flat()], 0);
    poly.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(50.0),
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(250.0),
    });
    poly.note_on(C3, 1.0);
    let chord = render_poly(&mut poly, 0.1);
    assert!(rms(&chord[..480]) < rms(&chord[3_840..4_320]));
    poly.note_off(C3);
    let tail = render_poly(&mut poly, 0.1);
    assert!(rms(&tail) > 0.05, "poly release tail sounds");
    let _ = render_poly(&mut poly, 0.3);
    assert_eq!(poly.sounding(), 0);
}

#[test]
fn explicit_legacy_settings_match_the_old_sampler_path_bit_for_bit() {
    let tone = Tone {
        decay: 0.6,
        ..open_tone()
    };
    let lfos = [
        Setting {
            rate: 0.5,
            shape: Shape::Sine,
            dest: Dest::Decay,
            depth: 0.7,
            retrigger: 0,
            on: true,
        },
        flat(),
    ];
    let render = |explicit: bool| {
        let mut machine = SamplerMachine::new(SR, Arc::new(whole_patch()));
        if explicit {
            machine.set_amp_env(AmpEnvSettings::legacy_sampler(tone.decay));
        }
        machine.set_params(tone, lfos, 0);
        machine.note_on(C3, 1.0);
        let mut held = vec![0.0f32; 24_000];
        machine.render(&mut held);
        machine.note_off(C3);
        let mut tail = vec![0.0f32; 4_800];
        machine.render(&mut tail);
        (held, tail)
    };
    let legacy = render(false);
    let explicit = render(true);
    assert_eq!(
        legacy.0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        explicit.0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "explicit legacy held samples must equal the old path"
    );
    assert_eq!(
        legacy.1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        explicit.1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "explicit legacy release samples must equal the old path"
    );
}

#[test]
fn tone_decay_no_longer_shortens_the_explicit_amp_envelope() {
    let render = |tone_decay: f32| {
        let mut machine = machine();
        machine.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 1.0, // long 2 s amp decay
            sustain: 0.2,
            release: 0.0,
        });
        machine.set_params(
            Tone {
                decay: tone_decay,
                ..open_tone()
            },
            [flat(), flat()],
            0,
        );
        machine.note_on(C3, 1.0);
        render(&mut machine, 0.3)
    };
    let short_filter = render(0.0);
    let long_filter = render(1.0);
    let late = 9_600..14_400;
    assert!(
        (rms(&short_filter[late.clone()]) - rms(&long_filter[late])).abs() < 1e-4,
        "with env mod at zero the tone DECAY must not change the explicit amp envelope"
    );
    // Both are still high after 200 ms: the amp decay is the long one, not the tone's short one.
    assert!(
        rms(&short_filter[9_600..14_400]) > 0.1,
        "the explicit amp decay should still be sounding"
    );
}

#[test]
fn a_one_shot_ends_at_its_region_while_a_sustain_loop_rings_through_release() {
    // One-shot: 0.2 s file, held for 0.4 s with sustain full and a long release.
    let mut one_shot = SamplerMachine::new(
        SR,
        Arc::new(two_zones(Region::whole((SR * 0.2) as usize), 0.2)),
    );
    one_shot.set_params(open_tone(), [flat(), flat()], 0);
    one_shot.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(500.0),
    });
    one_shot.note_on(C3, 1.0);
    let held = render(&mut one_shot, 0.4);
    assert!(
        rms(&held[14_400..]) < 0.01,
        "a one-shot sample returns silence after its file ends, even while the envelope sustains"
    );

    // Loop: the same file with a sustain loop keeps sounding after key-up during the release tail.
    let mut looped = SamplerMachine::new(
        SR,
        Arc::new(two_zones(
            Region {
                start: 0.0,
                end: (SR * 0.2) as usize as f32,
                sustain: Some(Loop {
                    start: SR * 0.05,
                    end: SR * 0.1,
                }),
            },
            0.2,
        )),
    );
    looped.set_params(open_tone(), [flat(), flat()], 0);
    looped.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(500.0),
    });
    looped.note_on(C3, 1.0);
    let _ = render(&mut looped, 0.1);
    looped.note_off(C3);
    let tail = render(&mut looped, 0.3);
    assert!(
        rms(&tail[7_200..]) > 0.05,
        "a looped zone keeps sounding through the release tail"
    );
}

#[test]
fn sampler_retrigger_continues_from_its_current_amp_level_without_a_jump() {
    let sample: Arc<[f32]> = Arc::from(vec![1.0f32; (SR * 2.0) as usize]);
    let patch = Patch {
        name: "DC".to_string(),
        zones: vec![Zone {
            sample,
            root_hz: midi_to_hz(f32::from(C3)),
            key_low: C3,
            key_high: 71,
            level: 1.0,
            region: Region::whole((SR * 2.0) as usize),
        }],
        launch: open_tone(),
    };
    let mut machine = SamplerMachine::new(SR, Arc::new(patch));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine.set_amp_env(AmpEnvSettings {
        attack: param::amp_env_position_ms(100.0),
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    });
    machine.note_on(C3, 1.0);
    let before = render(&mut machine, 0.05);
    let last = *before.last().unwrap();
    assert!(
        last > 0.15,
        "the attack should be partway up before retrigger: {last}"
    );
    machine.note_on(C3, 1.0);
    let after = render(&mut machine, 0.005);
    assert!(
        after[0] > 0.15,
        "retrigger reset the amp level instead of continuing from it: {}",
        after[0]
    );
    assert!(
        (after[0] - last).abs() < 0.05,
        "retrigger jumped from {last} to {}",
        after[0]
    );
}

#[test]
fn sampler_steals_the_quietest_voice_by_its_amp_level() {
    let mut machine = machine();
    machine.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: param::amp_env_position_ms(400.0),
    });
    for midi in 60..70 {
        machine.note_on(midi, 1.0);
    }
    let _ = render(&mut machine, 0.01);
    machine.note_off(68);
    let _ = render(&mut machine, 0.05);
    machine.note_on(70, 1.0);
    let held: Vec<u8> = machine.held().collect();
    assert_eq!(held.len(), 10, "the pool still holds ten voices: {held:?}");
    for expected in (60..68).chain([69, 70]) {
        assert!(
            held.contains(&expected),
            "the releasing voice should be the one stolen; note {expected} was lost: {held:?}"
        );
    }
}
