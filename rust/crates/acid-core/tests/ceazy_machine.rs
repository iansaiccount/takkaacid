//! CEAZY phase-distortion engine tests: the PD oscillator waveforms and DCW
//! clamp, the 8-step envelopes, vibrato, detune, ring/noise, and the two-line
//! poly machine's voice counts and amp-envelope macro.
use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::rms;
use acid_core::ceazy::{
    Ceazy, CeazyMachine, CeazyPatch, EnvelopeKind, EnvelopeRunner, LineSelect, Modulation,
    PdOscillator, Step, StepEnvelope, VibratoLfo, VibratoWave, Waveform, dca_rate_scale,
    dco_semitones, dcw_effect_scale, default_patch,
};
use acid_core::sampler::PolySurface;
use std::sync::Arc;

const SR: f32 = 48_000.0;

fn patch_with(configure: impl FnOnce(&mut CeazyPatch)) -> Arc<CeazyPatch> {
    let mut patch = default_patch();
    configure(&mut patch);
    Arc::new(patch)
}

fn step(rate: u8, level: u8, falling: bool, sustain: bool) -> Step {
    Step {
        rate,
        level,
        falling,
        sustain,
    }
}

fn flat(rate: u8, level: u8, falling: bool) -> StepEnvelope {
    StepEnvelope {
        steps: [step(rate, level, falling, false); 8],
        end_step: 8,
    }
}

fn render(machine: &mut CeazyMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
}

fn spectrum(samples: &[f32], bins: usize) -> Vec<f32> {
    let n = samples.len() as f64;
    (1..=bins)
        .map(|k| {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (index, &sample) in samples.iter().enumerate() {
                let angle = -std::f64::consts::TAU * k as f64 * index as f64 / n;
                re += f64::from(sample) * angle.cos();
                im += f64::from(sample) * angle.sin();
            }
            (re * re + im * im).sqrt() as f32
        })
        .collect()
}

fn normalised_distance(a: &[f32], b: &[f32]) -> f32 {
    let norm = |v: &[f32]| {
        let sum: f32 = v.iter().sum();
        v.iter().map(|x| x / sum.max(1e-9)).collect::<Vec<_>>()
    };
    let a = norm(a);
    let b = norm(b);
    a.iter()
        .zip(&b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max)
}

fn tone_energy(samples: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (index, &sample) in samples.iter().enumerate() {
        let angle = -std::f64::consts::TAU * f64::from(hz) * index as f64 / f64::from(SR);
        re += f64::from(sample) * angle.cos();
        im += f64::from(sample) * angle.sin();
    }
    (re * re + im * im).sqrt() as f32
}

fn pure_sine_patch(line_select: LineSelect) -> Arc<CeazyPatch> {
    patch_with(|patch| {
        patch.set_line_select(line_select);
        patch.set_line1_first_wave(Waveform::Saw);
        patch.set_line2_first_wave(Waveform::Saw);
        let silent = flat(99, 0, false);
        patch.set_line1_dcw_envelope(&silent);
        patch.set_line2_dcw_envelope(&silent);
    })
}

fn ghost_dca_envelope() -> StepEnvelope {
    let mut envelope = StepEnvelope::default();
    envelope.steps[0] = step(95, 99, false, false);
    envelope.steps[1] = step(70, 20, true, true);
    envelope.steps[2] = step(70, 0, true, false);
    envelope.end_step = 3;
    envelope
}

fn render_osc(wave: Waveform, second: Option<Waveform>, hz: f32, dcw: f32) -> Vec<f32> {
    let mut osc = PdOscillator::new(SR);
    osc.set_frequency(hz);
    osc.set_waveforms(wave, second);
    osc.set_dcw(dcw);
    // 1200 samples is exactly 5 cycles at 200 Hz.
    (0..1200).map(|_| osc.next_sample()).collect()
}

#[test]
fn eight_single_line_notes_sound_and_paired_modes_hold_four() {
    let single = patch_with(|patch| patch.set_line_select(LineSelect::One));
    let mut machine = CeazyMachine::new(SR, single);
    for note in 48..56 {
        machine.note_on(note, 0.8);
    }
    assert_eq!(machine.sounding(), 8, "one line gives eight voices");
    machine.note_on(56, 0.8);
    assert_eq!(machine.sounding(), 8, "a ninth note steals, never grows");
    render(&mut machine, 0.02);

    let paired = patch_with(|patch| patch.set_line_select(LineSelect::OnePlusTwo));
    let mut machine = CeazyMachine::new(SR, paired);
    for note in 48..56 {
        machine.note_on(note, 0.8);
    }
    assert_eq!(machine.sounding(), 4, "two lines give four voices");
    let out = render(&mut machine, 0.05);
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));

    let other = patch_with(|patch| patch.set_line_select(LineSelect::OnePlusOne));
    let mut machine = CeazyMachine::new(SR, other);
    for note in 48..56 {
        let _ = machine.strike(note, 0.8, false);
    }
    assert_eq!(machine.sounding(), 4, "1+1' also pairs four voices");
}

#[test]
fn all_eight_waveforms_have_distinct_spectra_and_none_are_silent() {
    let spectra: Vec<Vec<f32>> = Waveform::ALL
        .iter()
        .map(|wave| {
            let samples = render_osc(*wave, None, 200.0, 1.0);
            assert!(rms(&samples) > 0.02, "{} is silent", wave.name());
            spectrum(&samples, 80)
        })
        .collect();
    for i in 0..spectra.len() {
        for j in (i + 1)..spectra.len() {
            let distance = normalised_distance(&spectra[i], &spectra[j]);
            assert!(
                distance > 0.02,
                "{} and {} have the same spectrum ({distance})",
                Waveform::ALL[i].name(),
                Waveform::ALL[j].name()
            );
        }
    }
}

#[test]
fn dcw_bends_a_wave_and_the_pitch_clamp_limits_high_notes() {
    for wave in [
        Waveform::Saw,
        Waveform::Square,
        Waveform::Pulse,
        Waveform::DoubleSine,
        Waveform::SawPulse,
    ] {
        let closed = render_osc(wave, None, 200.0, 0.0);
        let open = render_osc(wave, None, 200.0, 1.0);
        let distance = normalised_distance(&spectrum(&closed, 80), &spectrum(&open, 80));
        assert!(
            distance > 0.05,
            "{} does not bend with DCW ({distance})",
            wave.name()
        );
    }

    let mut low_osc = PdOscillator::new(SR);
    low_osc.set_frequency(100.0);
    let mut high_osc = PdOscillator::new(SR);
    high_osc.set_frequency(4_000.0);
    assert!(low_osc.dcw_limit() > 0.9);
    assert!(high_osc.dcw_limit() < low_osc.dcw_limit());
    assert!(high_osc.dcw_limit() > 0.0);
    let mut clamp_osc = PdOscillator::new(SR);
    clamp_osc.set_frequency(6_000.0);
    assert_eq!(clamp_osc.dcw_limit(), 0.0);
}

#[test]
fn envelope_holds_at_sustain_releases_to_end_and_dco_units_are_right() {
    let mut runner = EnvelopeRunner::new(SR, EnvelopeKind::Dca, ghost_dca_envelope());
    runner.gate_on();
    for _ in 0..20_000 {
        runner.tick(1.0);
    }
    let held = runner.value();
    assert!(
        (0.34..0.42).contains(&held),
        "the DCA envelope settles at its sustain level: {held}"
    );
    for _ in 0..5_000 {
        runner.tick(1.0);
    }
    assert!((runner.value() - held).abs() < 1e-4, "sustain holds");
    assert!(!runner.is_finished());

    runner.gate_off();
    for _ in 0..20_000 {
        runner.tick(1.0);
    }
    assert!(runner.is_finished(), "release reaches the end step");
    assert!(runner.value() < 1e-3, "the end step is silent");

    // Key follow speeds an envelope up on higher keys.
    let count = |scale: f32| {
        let mut runner = EnvelopeRunner::new(SR, EnvelopeKind::Dca, ghost_dca_envelope());
        runner.gate_on();
        for _ in 0..20_000 {
            runner.tick(scale);
        }
        runner.gate_off();
        let mut ticks = 0;
        while !runner.is_finished() && ticks < 100_000 {
            runner.tick(scale);
            ticks += 1;
        }
        ticks
    };
    let base = count(1.0);
    let high_note_scale = dca_rate_scale(96.0, 9);
    assert!(high_note_scale > 2.0, "high key follow speeds the DCA rate");
    assert!(
        count(high_note_scale) < base / 2,
        "key follow shortens the release"
    );
    assert_eq!(dca_rate_scale(96.0, 0), 1.0);
    assert_eq!(dcw_effect_scale(96.0, 0), 1.0);
    assert!(
        dcw_effect_scale(96.0, 9) < 0.5,
        "DCW follow approaches sine"
    );

    assert_eq!(dco_semitones(0), 0.0);
    assert!((dco_semitones(66) - 12.0).abs() < 1e-4, "66 is one octave");
    assert!((dco_semitones(16) - 1.0).abs() < 1e-4, "6.25-cent steps");
}

#[test]
fn detune_changes_the_detuned_line_pitch_in_both_paired_modes() {
    let mut detuned_energy = 0.0f32;
    for line_select in [LineSelect::OnePlusOne, LineSelect::OnePlusTwo] {
        let interval = 48_000;
        for (down, expected_hz) in [(false, 440.0f32), (true, 110.0f32)] {
            let patch = patch_with(|patch| {
                patch.set_line_select(line_select);
                patch.set_line1_first_wave(Waveform::Saw);
                patch.set_line2_first_wave(Waveform::Saw);
                let silent = flat(99, 0, false);
                patch.set_line1_dcw_envelope(&silent);
                patch.set_line2_dcw_envelope(&silent);
                patch.set_detune_octave(1);
                patch.set_detune_note(0);
                patch.set_detune_fine(0);
                patch.set_detune_down(down);
            });
            let mut machine = CeazyMachine::new(SR, patch);
            machine.note_on(57, 0.9);
            let out = render(&mut machine, 1.0);
            assert_eq!(out.len(), interval);
            let energy = tone_energy(&out, expected_hz);
            detuned_energy = detuned_energy.max(energy);
            // The undetuned line is 220 Hz; a pure cosine at 220 has no
            // energy at 110 or 440.
            assert!(
                energy > 1.0,
                "{line_select:?} detune down={down} missing {expected_hz} Hz energy: {energy}"
            );
        }
    }

    // With no detune, the same pure-sine patch has no energy at 440 Hz.
    let plain = pure_sine_patch(LineSelect::OnePlusOne);
    let mut machine = CeazyMachine::new(SR, plain);
    machine.note_on(57, 0.9);
    let out = render(&mut machine, 1.0);
    let energy = tone_energy(&out, 440.0);
    assert!(
        energy < detuned_energy / 100.0,
        "no detune means no 440 Hz energy: {energy} vs detuned {detuned_energy}"
    );
}

#[test]
fn vibrato_shapes_oscillate_and_warp_the_machine_pitch() {
    for wave in VibratoWave::ALL {
        let mut lfo = VibratoLfo::new(SR);
        lfo.trigger();
        lfo.set(wave, 0, 60, 80);
        let values: Vec<f32> = (0..48_000).map(|_| lfo.next()).collect();
        let lo = values.iter().cloned().fold(f32::INFINITY, f32::min);
        let hi = values.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(hi - lo > 0.4, "{wave:?} vibrato has depth: {lo}..{hi}");
        assert!(lo < -0.1 && hi > 0.1, "{wave:?} vibrato swings both ways");
    }

    // A delay keeps the vibrato quiet first.
    let mut delayed = VibratoLfo::new(SR);
    delayed.trigger();
    delayed.set(VibratoWave::Triangle, 80, 60, 99);
    assert!(delayed.next().abs() < 1e-6, "vibrato is delayed");

    let dry_patch = patch_with(|patch| {
        patch.set_line_select(LineSelect::One);
        patch.set_line1_first_wave(Waveform::Saw);
        patch.set_line1_dcw_envelope(&flat(99, 0, false));
        patch.set_vibrato_depth(0);
    });
    let wet_patch = patch_with(|patch| {
        patch.set_line_select(LineSelect::One);
        patch.set_line1_first_wave(Waveform::Saw);
        patch.set_line1_dcw_envelope(&flat(99, 0, false));
        patch.set_vibrato_wave(VibratoWave::Triangle);
        patch.set_vibrato_delay(0);
        patch.set_vibrato_rate(60);
        patch.set_vibrato_depth(90);
    });
    let mut dry = CeazyMachine::new(SR, dry_patch);
    let mut wet = CeazyMachine::new(SR, Arc::clone(&wet_patch));
    dry.note_on(57, 0.9);
    wet.note_on(57, 0.9);
    let dry_out = render(&mut dry, 0.5);
    let wet_out = render(&mut wet, 0.5);
    let difference: Vec<f32> = dry_out.iter().zip(&wet_out).map(|(a, b)| a - b).collect();
    assert!(rms(&difference) > 0.01, "vibrato warps the rendered pitch");

    // The four vibrato waves must change the rendered pitch trajectory, not just swing at all.
    let wave_outs: Vec<Vec<f32>> = VibratoWave::ALL
        .into_iter()
        .map(|wave| {
            let mut patch = (*wet_patch).clone();
            patch.set_vibrato_wave(wave);
            let mut machine = CeazyMachine::new(SR, Arc::new(patch));
            machine.note_on(57, 0.9);
            render(&mut machine, 0.5)
        })
        .collect();
    for i in 0..wave_outs.len() {
        for j in i + 1..wave_outs.len() {
            let diff: Vec<f32> = wave_outs[i]
                .iter()
                .zip(&wave_outs[j])
                .map(|(a, b)| a - b)
                .collect();
            assert!(
                rms(&diff) > 0.002,
                "{:?} and {:?} render the same vibrato",
                VibratoWave::ALL[i],
                VibratoWave::ALL[j]
            );
        }
    }
}

#[test]
fn ring_and_noise_modulate_only_in_paired_modes() {
    let build = |line_select: LineSelect, modulation: Modulation| {
        patch_with(|patch| {
            patch.set_line_select(line_select);
            patch.set_line1_first_wave(Waveform::Saw);
            patch.set_line2_first_wave(Waveform::Square);
            patch.set_line1_dcw_envelope(&flat(99, 99, false));
            patch.set_line2_dcw_envelope(&flat(99, 99, false));
            patch.set_line1_modulation(modulation);
        })
    };
    let render_mode = |line_select: LineSelect, modulation: Modulation| {
        let mut machine = CeazyMachine::new(SR, build(line_select, modulation));
        machine.note_on(57, 0.9);
        render(&mut machine, 0.15)
    };
    // Noise is MAME's two-state pitch modulation (0 or +32 semitones) changed every eight samples. A noise render
    // that stayed at either value would equal `off` (always 0) or this fixed +32 semitone detune (always 1), so
    // differing from both proves the modulation varies over time rather than jumping once at note-on.
    let static_plus_32 = |line_select: LineSelect| {
        let mut patch = (*build(line_select, Modulation::Off)).clone();
        patch.set_detune_octave(2);
        patch.set_detune_note(8);
        let mut machine = CeazyMachine::new(SR, Arc::new(patch));
        machine.note_on(57, 0.9);
        render(&mut machine, 0.15)
    };

    for line_select in [LineSelect::OnePlusOne, LineSelect::OnePlusTwo] {
        let off = render_mode(line_select, Modulation::Off);
        let ring = render_mode(line_select, Modulation::Ring);
        let noise = render_mode(line_select, Modulation::Noise);
        let fixed = static_plus_32(line_select);
        let diff =
            |a: &[f32], b: &[f32]| rms(&a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>());
        assert!(diff(&off, &ring) > 1e-3, "{line_select:?} ring is audible");
        assert!(
            diff(&off, &noise) > 1e-3,
            "{line_select:?} noise is audible"
        );
        assert!(
            diff(&ring, &noise) > 1e-3,
            "{line_select:?} ring and noise differ"
        );
        assert!(
            diff(&noise, &fixed) > 1e-3,
            "{line_select:?} noise is not a fixed +32-semitone jump"
        );
    }

    for line_select in [LineSelect::One, LineSelect::Two] {
        let off = render_mode(line_select, Modulation::Off);
        let ring = render_mode(line_select, Modulation::Ring);
        let noise = render_mode(line_select, Modulation::Noise);
        assert_eq!(off, ring, "{line_select:?} stores but ignores ring");
        assert_eq!(off, noise, "{line_select:?} stores but ignores noise");
    }
}

#[test]
fn amp_env_seed_plays_the_full_dca_and_a_moved_box_overrides_both_lines() {
    let build = |line_select: LineSelect| {
        let envelope = ghost_dca_envelope();
        patch_with(|patch| {
            patch.set_line_select(line_select);
            patch.set_line1_first_wave(Waveform::Saw);
            patch.set_line2_first_wave(Waveform::Square);
            patch.set_line1_dca_envelope(&envelope);
            patch.set_line2_dca_envelope(&envelope);
            patch.set_line1_dcw_envelope(&flat(99, 99, false));
            patch.set_line2_dcw_envelope(&flat(99, 99, false));
        })
    };

    let seed_patch = build(LineSelect::OnePlusTwo);
    let seed = seed_patch.amp_env();
    let mut from_seed = CeazyMachine::new(SR, Arc::clone(&seed_patch));
    from_seed.note_on(57, 0.9);
    let seed_out = render(&mut from_seed, 0.4);

    let mut restated = CeazyMachine::new(SR, Arc::clone(&seed_patch));
    restated.set_amp_env(seed);
    restated.note_on(57, 0.9);
    let restated_out = render(&mut restated, 0.4);
    assert_eq!(
        seed_out, restated_out,
        "restating the seed keeps the full 8-step DCA envelope"
    );

    let moved = AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    };
    let mut overridden = CeazyMachine::new(SR, Arc::clone(&seed_patch));
    overridden.set_amp_env(moved);
    overridden.note_on(57, 0.9);
    let override_out = render(&mut overridden, 0.4);
    let tail = |out: &[f32]| rms(&out[out.len() - 4_800..]);
    assert!(
        tail(&override_out) > tail(&seed_out) * 2.0,
        "a moved ADSR overrides the decayed DCA: {} vs {}",
        tail(&override_out),
        tail(&seed_out)
    );

    for line_select in [LineSelect::One, LineSelect::Two] {
        let patch = build(line_select);
        let seed = patch.amp_env();
        let mut original = CeazyMachine::new(SR, Arc::clone(&patch));
        original.set_amp_env(seed);
        original.note_on(57, 0.9);
        let original_out = render(&mut original, 0.4);
        let mut changed = CeazyMachine::new(SR, Arc::clone(&patch));
        changed.set_amp_env(moved);
        changed.note_on(57, 0.9);
        let changed_out = render(&mut changed, 0.4);
        assert!(
            tail(&changed_out) > tail(&original_out) * 2.0,
            "{line_select:?} line obeys the moved ADSR override"
        );
    }
}

#[test]
fn note_release_runs_to_the_end_step_and_retires_the_voice() {
    let patch = patch_with(|patch| {
        patch.set_line_select(LineSelect::One);
        patch.set_line1_dca_envelope(&ghost_dca_envelope());
    });
    let mut machine = CeazyMachine::new(SR, patch);
    machine.note_on(57, 0.9);
    let held = render(&mut machine, 0.1);
    assert_eq!(machine.sounding(), 1);
    assert!(rms(&held[held.len() - 4_800..]) > 0.01, "held note sounds");
    machine.note_off(57);
    assert!(!machine.is_held(57));
    let released = render(&mut machine, 0.5);
    assert_eq!(machine.sounding(), 0, "voice retires after its end step");
    assert!(
        rms(&released[released.len() - 4_800..]) < 1e-3,
        "released tail is silent"
    );
}

#[test]
fn envelope_with_nonzero_end_level_releases_to_silence_at_the_end_rate() {
    // SynthLib-style DCA envelope: no sustain bit, end step level 95. The end
    // step is the release section: key-off must ramp from the held end level
    // to silence at the end step's rate, not hold the level forever.
    let mut envelope = StepEnvelope::default();
    envelope.steps[0] = step(95, 99, false, false);
    envelope.steps[1] = step(70, 85, true, false);
    envelope.steps[2] = step(60, 95, false, false);
    envelope.end_step = 3;

    let mut runner = EnvelopeRunner::new(SR, EnvelopeKind::Dca, envelope);
    runner.gate_on();
    for _ in 0..20_000 {
        runner.tick(1.0);
    }
    let held = runner.value();
    assert!(held > 0.9, "held level should reach the end level: {held}");
    assert!(!runner.is_finished(), "held envelope is still active");

    runner.gate_off();
    runner.tick(1.0);
    let after = runner.value();
    assert!(
        after > 0.5 && after < held,
        "release should ramp down from the held level, not snap: {held} -> {after}"
    );
    let mut ticks = 0usize;
    while !runner.is_finished() && ticks < 40_000 {
        runner.tick(1.0);
        ticks += 1;
    }
    assert!(runner.is_finished(), "the release should reach silence");
    assert!(
        ticks > 100,
        "release should take the end step's time, not snap"
    );
    assert!(runner.value() < 1e-3, "released envelope is silent");
}

#[test]
fn sustain_before_a_nonzero_end_step_still_releases_to_silence() {
    let mut envelope = StepEnvelope::default();
    envelope.steps[0] = step(95, 99, false, false);
    envelope.steps[1] = step(60, 80, true, true);
    envelope.steps[2] = step(60, 95, false, false);
    envelope.end_step = 3;

    let mut runner = EnvelopeRunner::new(SR, EnvelopeKind::Dca, envelope);
    runner.gate_on();
    for _ in 0..20_000 {
        runner.tick(1.0);
    }
    assert!(runner.value() > 0.7);
    runner.gate_off();
    let mut ticks = 0usize;
    while !runner.is_finished() && ticks < 40_000 {
        runner.tick(1.0);
        ticks += 1;
    }
    assert!(
        runner.is_finished(),
        "release reaches silence from the sustain hold"
    );
    assert!(runner.value() < 1e-3);
}

#[test]
fn metal_bass_like_patch_releases_to_silence_after_note_off() {
    let patch = patch_with(|patch| {
        patch.set_line_select(LineSelect::OnePlusTwo);
        let mut line1 = StepEnvelope::default();
        line1.steps[0] = step(95, 99, false, false);
        line1.steps[1] = step(45, 85, true, false);
        line1.steps[2] = step(51, 95, false, false);
        line1.end_step = 3;
        patch.set_line1_dca_envelope(&line1);
        let mut line2 = StepEnvelope::default();
        line2.steps[0] = step(89, 99, false, false);
        line2.steps[1] = step(40, 85, true, false);
        line2.steps[2] = step(49, 0, true, false);
        line2.end_step = 3;
        patch.set_line2_dca_envelope(&line2);
    });
    let mut machine = CeazyMachine::new(SR, patch);
    machine.note_on(57, 0.9);
    let held = render(&mut machine, 0.1);
    assert_eq!(machine.sounding(), 1);
    assert!(rms(&held[held.len() - 4_800..]) > 0.01, "held note sounds");
    machine.note_off(57);
    let released = render(&mut machine, 0.8);
    assert_eq!(
        machine.sounding(),
        0,
        "the line-1 end step releases the voice to silence"
    );
    assert!(
        rms(&released[released.len() - 4_800..]) < 1e-3,
        "released tail is silent"
    );
}

#[test]
fn fresh_init_patch_note_releases_to_silence_and_retires() {
    let mut machine = CeazyMachine::new(SR, Arc::new(default_patch()));
    machine.note_on(57, 0.9);
    let held = render(&mut machine, 0.1);
    assert_eq!(machine.sounding(), 1);
    assert!(rms(&held[held.len() - 4_800..]) > 0.01, "held note sounds");
    machine.note_off(57);
    let released = render(&mut machine, 0.6);
    assert_eq!(
        machine.sounding(),
        0,
        "CEAZY INIT's DCA release runs to silence and retires the voice"
    );
    assert!(
        rms(&released[released.len() - 4_800..]) < 1e-3,
        "released tail is silent"
    );
}

#[test]
fn render_is_finite_and_silent_when_idle_or_after_panic() {
    let patch = patch_with(|patch| patch.set_line_select(LineSelect::OnePlusOne));
    let mut machine = CeazyMachine::new(SR, Arc::clone(&patch));
    let idle = render(&mut machine, 0.05);
    assert!(idle.iter().all(|x| *x == 0.0), "an idle machine is silent");

    machine.note_on(60, 0.9);
    let out = render(&mut machine, 0.2);
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(rms(&out[4_800..]) > 0.01, "the note is audible");
    machine.panic();
    assert_eq!(machine.sounding(), 0);
    let silence = render(&mut machine, 0.05);
    assert!(silence.iter().all(|x| *x == 0.0), "panic cuts to silence");

    let mut stereo_l = vec![0.0f32; 512];
    let mut stereo_r = vec![0.0f32; 512];
    machine.note_on(60, 0.9);
    machine.render_stereo(&mut stereo_l, &mut stereo_r);
    assert!(stereo_l.iter().all(|x| x.is_finite()));
    assert_eq!(stereo_l, stereo_r, "the CZ is a mono machine");
    assert_eq!(machine.pan(), 0.0);
}

#[test]
fn the_ceazy_wrapper_plays_a_sequence_and_direct_note() {
    let patch = patch_with(|patch| patch.set_line_select(LineSelect::One));
    let mut ceazy = Ceazy::new(SR, patch);
    ceazy.note_on(60, 0.9);
    let mut out = vec![0.0f32; 4_800];
    ceazy.render(&mut out);
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(rms(&out[2_400..]) > 0.01, "the wrapper produced silence");
    ceazy.note_off(60);
    ceazy.panic();
    assert_eq!(ceazy.sounding(), 0);
}

#[test]
fn poly_surface_token_release_matches_only_its_own_voice() {
    let patch = patch_with(|patch| patch.set_line_select(LineSelect::One));
    let mut machine = CeazyMachine::new(SR, patch);
    machine.note_on(60, 0.9);
    let id = machine.strike(60, 0.9, false).unwrap();
    machine.note_off(60);
    assert!(!machine.is_held(60));
    assert!(PolySurface::token_active(&machine, id));
    machine.release_note(id);
    assert!(!PolySurface::token_active(&machine, id));
}

#[test]
fn second_waveform_pairing_uses_both_waves() {
    let first = render_osc(Waveform::Saw, None, 200.0, 1.0);
    let paired = render_osc(Waveform::Saw, Some(Waveform::Square), 200.0, 1.0);
    let distance = normalised_distance(&spectrum(&first, 80), &spectrum(&paired, 80));
    assert!(distance > 0.02, "the second waveform changes the sound");
    assert!(rms(&paired) > 0.02);
}

#[test]
fn a_full_pool_steals_the_quietest_voice_then_the_oldest() {
    // The default CEAZY INIT DCA reaches its sustain hold within a few hundred samples, so after a short settle
    // each held voice's level is its velocity.
    let patch = patch_with(|_| {});
    let notes = 60..68;
    let quiet = 62;
    let mut machine = CeazyMachine::new(SR, Arc::clone(&patch));
    for note in notes.clone() {
        machine.note_on(note, if note == quiet { 0.15 } else { 0.8 });
    }
    let mut settle = vec![0.0f32; 1024];
    machine.render(&mut settle);
    machine.note_on(72, 0.8);
    assert!(
        !machine.is_held(quiet),
        "the quietest voice is the one stolen"
    );
    for note in notes.clone().filter(|note| *note != quiet) {
        assert!(machine.is_held(note), "note {note} stays held");
    }
    assert!(machine.is_held(72), "the new note sounds");

    // With every level equal, the oldest note is the one replaced.
    let mut machine = CeazyMachine::new(SR, Arc::clone(&patch));
    for note in notes.clone() {
        machine.note_on(note, 0.8);
    }
    let mut settle = vec![0.0f32; 1024];
    machine.render(&mut settle);
    machine.note_on(72, 0.8);
    assert_eq!(machine.held().count(), 8);
    assert!(
        !machine.is_held(60),
        "with equal levels the oldest note is stolen"
    );
    for note in 61..68 {
        assert!(machine.is_held(note), "note {note} stays held");
    }
}
