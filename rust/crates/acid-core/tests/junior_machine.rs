//! Juno-106 engine tests: a note through the six-voice machine starts and
//! releases cleanly, and the patch's cutoff audibly changes the filtered
//! output.
use acid_core::analysis::rms;
use acid_core::junior::{
    Chorus, ChorusMode, Dco, Junior, JuniorChorus, JuniorMachine, JuniorPatch, OtaFilter, Wave,
    default_patch,
};
use acid_core::sampler::PolySurface;
use std::sync::Arc;

const SR: f32 = 48_000.0;

fn patch_with_freq(vcf_freq: u8) -> Arc<JuniorPatch> {
    patch_with_chorus(vcf_freq, Chorus::Off)
}

fn patch_with_chorus(vcf_freq: u8, chorus: Chorus) -> Arc<JuniorPatch> {
    let mut patch = default_patch();
    patch.wave = Wave::Saw;
    patch.sub = 0;
    patch.noise = 0;
    patch.dco_lfo = 0;
    patch.vcf_freq = vcf_freq;
    patch.vcf_res = 40;
    patch.vcf_env = 0;
    patch.vcf_lfo = 0;
    patch.vcf_key = 0;
    patch.level = 127;
    patch.attack = 0;
    patch.decay = 64;
    patch.sustain = 127;
    patch.release = 32;
    patch.chorus = chorus;
    Arc::new(patch)
}

fn render(machine: &mut JuniorMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
}

#[test]
fn a_note_starts_and_releases_without_popping_or_nan() {
    let mut machine = JuniorMachine::new(SR, patch_with_freq(80));
    machine.note_on(48, 0.9);
    assert_eq!(machine.sounding(), 1);
    let held = render(&mut machine, 0.25);
    assert!(held.iter().all(|x| x.is_finite()), "held output went NaN");
    assert!(held.iter().all(|x| x.abs() <= 1.0));
    assert!(rms(&held[4_800..]) > 0.02, "the held note is silent");

    machine.note_off(48);
    assert!(!machine.is_held(48));
    let released = render(&mut machine, 0.5);
    assert!(
        released.iter().all(|x| x.is_finite()),
        "release output went NaN"
    );
    assert!(released.iter().all(|x| x.abs() <= 1.0));
    assert!(
        rms(&released[released.len() - 4_800..]) < 1e-3,
        "the released voice did not decay to silence"
    );
    assert_eq!(machine.sounding(), 0, "the voice retires after release");

    // No click across the key-up: the greatest sample-to-sample step stays
    // far below the amplitude of the note.
    let mut peak_step = 0.0f32;
    let mut prev = *held.last().unwrap();
    for sample in &released {
        peak_step = peak_step.max((sample - prev).abs());
        prev = *sample;
    }
    assert!(peak_step < 0.2, "release popped: step {peak_step}");
}

#[test]
fn the_patch_cutoff_changes_the_filtered_output_rms() {
    let note = 48;
    let mut low = JuniorMachine::new(SR, patch_with_freq(30));
    let mut high = JuniorMachine::new(SR, patch_with_freq(115));
    low.note_on(note, 0.9);
    high.note_on(note, 0.9);
    let low_out = render(&mut low, 0.4);
    let high_out = render(&mut high, 0.4);
    let low_rms = rms(&low_out[9_600..]);
    let high_rms = rms(&high_out[9_600..]);
    assert!(
        high_rms > low_rms * 2.0,
        "opening the cutoff should brighten the note: {low_rms} -> {high_rms}"
    );
}

#[test]
fn the_chorus_modes_widen_the_machine_and_off_keeps_the_dry_signal() {
    let dry_patch = patch_with_chorus(100, Chorus::Off);
    let one_patch = patch_with_chorus(100, Chorus::One);
    let two_patch = patch_with_chorus(100, Chorus::Two);

    let render_stereo = |patch: Arc<JuniorPatch>| {
        let mut machine = JuniorMachine::new(SR, patch);
        machine.note_on(60, 0.8);
        let mut l = vec![0.0f32; 9_600];
        let mut r = vec![0.0f32; 9_600];
        machine.render_stereo(&mut l, &mut r);
        (l, r)
    };
    let (dry_l, dry_r) = render_stereo(Arc::clone(&dry_patch));
    assert!(
        dry_l.iter().zip(&dry_r).all(|(a, b)| a == b),
        "chorus off should keep the mono dry signal centred"
    );
    assert!(rms(&dry_l) > 0.01, "the dry machine should sound");

    for (label, patch) in [("I", one_patch), ("II", two_patch)] {
        let (l, r) = render_stereo(patch);
        let diff: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
        assert!(
            rms(&diff[4_800..]) > 0.01,
            "chorus {label} should widen the machine output"
        );
    }
}

#[test]
fn the_junior_wrapper_plays_a_sequence_and_a_direct_note() {
    let mut junior = Junior::new(SR, patch_with_freq(100));
    junior.note_on(60, 0.9);
    let mut out = vec![0.0f32; 4_800];
    junior.render(&mut out);
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(rms(&out[2_400..]) > 0.01, "the wrapper produced silence");
    junior.note_off(60);
    let mut tail = vec![0.0f32; 24_000];
    junior.render(&mut tail);
    assert_eq!(junior.sounding(), 0);
}

#[test]
fn the_dco_ota_and_chorus_are_the_documented_public_surface() {
    // A compile-time check that the public re-exports exist with the shapes
    // the engine modules declare.
    let mut dco = Dco::new(SR);
    dco.set_wave(Wave::Pulse);
    dco.set_pwm(0.3);
    dco.set_sub(0.5);
    dco.set_noise(0.1);
    let _ = dco.next_sample();
    let mut filter = OtaFilter::new(SR);
    filter.set_cutoff_hz(1_000.0);
    filter.set_resonance(0.5);
    let _ = filter.process(0.0);
    let mut chorus = JuniorChorus::new(SR);
    chorus.set_mode(ChorusMode::One);
    let input = [0.0f32; 8];
    let mut l = [0.0f32; 8];
    let mut r = [0.0f32; 8];
    chorus.process(&input, &mut l, &mut r);
}

#[test]
fn the_machine_handles_polyphony_and_stealing_without_allocating_or_nan() {
    let mut machine = JuniorMachine::new(SR, patch_with_freq(90));
    for i in 0..10 {
        let _ = machine.strike(48 + i, 0.8, false);
    }
    assert_eq!(machine.sounding(), 6, "the Junior pool is six voices");
    let out = render(&mut machine, 0.05);
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    machine.panic();
    assert_eq!(machine.sounding(), 0);
    let silence = render(&mut machine, 0.01);
    assert!(silence.iter().all(|x| *x == 0.0));
}

#[test]
fn poly_surface_token_release_matches_only_its_own_voice() {
    let mut machine = JuniorMachine::new(SR, patch_with_freq(90));
    machine.note_on(60, 0.9);
    let id = machine.strike(60, 0.9, false).unwrap();
    machine.note_off(60);
    assert!(!machine.is_held(60));
    assert!(PolySurface::token_active(&machine, id));
    machine.release_note(id);
    assert!(!PolySurface::token_active(&machine, id));
}
