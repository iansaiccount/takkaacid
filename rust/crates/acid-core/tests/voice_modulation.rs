//! The voice's three new per-sample LFO offsets: resonance, envelope amount and decay.
//!
//! Each offset is a knob-travel delta on the base knob, applied before the sample's filter/envelope work. Zero must be a
//! bit-exact no-op so the 303 and the drum machines keep their untouched arithmetic.

use acid_core::analysis::{brightness, rms};
use acid_core::voice::Voice;

const SR: f32 = 48_000.0;

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn render(voice: &mut Voice, samples: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; samples];
    for slot in &mut out {
        *slot = voice.tick();
    }
    out
}

fn base_voice() -> Voice {
    let mut voice = Voice::new(SR);
    voice.set_cutoff_knob(0.4);
    voice.set_resonance_knob(0.3);
    voice.set_env_mod_knob(0.5);
    voice.set_decay_knob(0.35);
    voice.note_on(55.0, false);
    voice
}

#[test]
fn zero_modulation_offsets_are_bit_identical_to_the_flat_voice() {
    let mut flat = base_voice();
    let mut zeroed = base_voice();
    zeroed.set_resonance_mod(0.0);
    zeroed.set_env_mod_mod(0.0);
    zeroed.set_decay_mod(0.0);
    let a = render(&mut flat, 4_800);
    let b = render(&mut zeroed, 4_800);
    assert_eq!(bits(&a), bits(&b), "a zero offset must not change a sample");
}

#[test]
fn a_resonance_offset_moves_the_filter_peak_and_clamps() {
    let brightness_with = |base: f32, offset: f32| {
        let mut voice = Voice::new(SR);
        voice.set_cutoff_knob(0.4);
        voice.set_resonance_knob(base);
        voice.set_env_mod_knob(0.0);
        voice.set_resonance_mod(offset);
        voice.note_on(55.0, false);
        let out = render(&mut voice, 9_600);
        brightness(&out[4_800..])
    };
    let tame = brightness_with(0.2, 0.0);
    let resonant = brightness_with(0.2, 0.4);
    assert!(
        resonant > tame * 1.1,
        "a positive resonance offset should brighten the peak: {tame} -> {resonant}"
    );

    // Above and below the knob's travel the offset clamps to the boundary.
    let mut clamped_high = Voice::new(SR);
    clamped_high.set_cutoff_knob(0.4);
    clamped_high.set_resonance_knob(0.8);
    clamped_high.set_env_mod_knob(0.0);
    clamped_high.set_resonance_mod(0.5);
    clamped_high.note_on(55.0, false);
    let mut at_top = Voice::new(SR);
    at_top.set_cutoff_knob(0.4);
    at_top.set_resonance_knob(1.0);
    at_top.set_env_mod_knob(0.0);
    at_top.set_resonance_mod(0.0);
    at_top.note_on(55.0, false);
    assert_eq!(
        bits(&render(&mut clamped_high, 2_400)),
        bits(&render(&mut at_top, 2_400)),
        "a resonance offset past 1.0 clamps at 1.0"
    );

    let mut clamped_low = Voice::new(SR);
    clamped_low.set_cutoff_knob(0.4);
    clamped_low.set_resonance_knob(0.2);
    clamped_low.set_env_mod_knob(0.0);
    clamped_low.set_resonance_mod(-0.5);
    clamped_low.note_on(55.0, false);
    let mut at_bottom = Voice::new(SR);
    at_bottom.set_cutoff_knob(0.4);
    at_bottom.set_resonance_knob(0.0);
    at_bottom.set_env_mod_knob(0.0);
    at_bottom.set_resonance_mod(0.0);
    at_bottom.note_on(55.0, false);
    assert_eq!(
        bits(&render(&mut clamped_low, 2_400)),
        bits(&render(&mut at_bottom, 2_400)),
        "a resonance offset past 0.0 clamps at 0.0"
    );
}

#[test]
fn an_env_mod_offset_sweeps_the_filter_envelope_and_clamps() {
    let brightness_with = |base: f32, offset: f32| {
        let mut voice = Voice::new(SR);
        voice.set_cutoff_knob(0.2);
        voice.set_env_mod_knob(base);
        voice.set_env_mod_mod(offset);
        voice.note_on(55.0, false);
        let out = render(&mut voice, 4_800);
        brightness(&out[0..2_400])
    };
    let dark = brightness_with(0.1, 0.0);
    let bright = brightness_with(0.1, 0.5);
    assert!(
        bright > dark * 1.15,
        "a positive env-mod offset should brighten the attack: {dark} -> {bright}"
    );

    let mut clamped_high = Voice::new(SR);
    clamped_high.set_cutoff_knob(0.2);
    clamped_high.set_env_mod_knob(0.8);
    clamped_high.set_env_mod_mod(0.5);
    clamped_high.note_on(55.0, false);
    let mut at_top = Voice::new(SR);
    at_top.set_cutoff_knob(0.2);
    at_top.set_env_mod_knob(1.0);
    at_top.set_env_mod_mod(0.0);
    at_top.note_on(55.0, false);
    assert_eq!(
        bits(&render(&mut clamped_high, 2_400)),
        bits(&render(&mut at_top, 2_400)),
        "an env-mod offset past 1.0 clamps at 1.0"
    );

    let mut clamped_low = Voice::new(SR);
    clamped_low.set_cutoff_knob(0.2);
    clamped_low.set_env_mod_knob(0.2);
    clamped_low.set_env_mod_mod(-0.5);
    clamped_low.note_on(55.0, false);
    let mut at_bottom = Voice::new(SR);
    at_bottom.set_cutoff_knob(0.2);
    at_bottom.set_env_mod_knob(0.0);
    at_bottom.set_env_mod_mod(0.0);
    at_bottom.note_on(55.0, false);
    assert_eq!(
        bits(&render(&mut clamped_low, 2_400)),
        bits(&render(&mut at_bottom, 2_400)),
        "an env-mod offset past 0.0 clamps at 0.0"
    );
}

#[test]
fn a_decay_offset_swings_the_env_tail_and_clamps() {
    let tail_with = |base: f32, offset: f32| {
        let mut voice = Voice::new(SR);
        voice.set_decay_knob(base);
        voice.set_decay_mod(offset);
        voice.note_on(110.0, false);
        let out = render(&mut voice, 28_800);
        rms(&out[24_000..])
    };
    let short = tail_with(0.2, 0.0);
    let long = tail_with(0.2, 0.5);
    assert!(
        long > short * 1.05,
        "a positive decay offset should lengthen the tail: {short} -> {long}"
    );

    let mut clamped_high = Voice::new(SR);
    clamped_high.set_decay_knob(0.8);
    clamped_high.set_decay_mod(0.5);
    clamped_high.note_on(110.0, false);
    let mut at_top = Voice::new(SR);
    at_top.set_decay_knob(1.0);
    at_top.set_decay_mod(0.0);
    at_top.note_on(110.0, false);
    assert_eq!(
        bits(&render(&mut clamped_high, 12_000)),
        bits(&render(&mut at_top, 12_000)),
        "a decay offset past 1.0 clamps at 1.0"
    );

    let mut clamped_low = Voice::new(SR);
    clamped_low.set_decay_knob(0.2);
    clamped_low.set_decay_mod(-0.5);
    clamped_low.note_on(110.0, false);
    let mut at_bottom = Voice::new(SR);
    at_bottom.set_decay_knob(0.0);
    at_bottom.set_decay_mod(0.0);
    at_bottom.note_on(110.0, false);
    assert_eq!(
        bits(&render(&mut clamped_low, 12_000)),
        bits(&render(&mut at_bottom, 12_000)),
        "a decay offset past 0.0 clamps at 0.0"
    );
}

#[test]
fn a_decay_offset_that_returns_to_zero_restores_the_base_decay() {
    // Apply the offset only during the attack, before the decay ramp's step is computed, then let it return to zero. The
    // envelope must settle with the base knob's decay seconds, not the last modulated value.
    let mut restored = Voice::new(SR);
    restored.set_decay_knob(0.2);
    restored.note_on(110.0, false);
    let mut out = vec![0.0f32; 6_000];
    for slot in &mut out[..48] {
        restored.set_decay_mod(0.5);
        *slot = restored.tick();
    }
    for slot in &mut out[48..] {
        restored.set_decay_mod(0.0);
        *slot = restored.tick();
    }

    let mut flat = Voice::new(SR);
    flat.set_decay_knob(0.2);
    flat.note_on(110.0, false);
    let flat_out = render(&mut flat, 6_000);
    assert_eq!(
        bits(&out),
        bits(&flat_out),
        "returning the decay offset to zero restores the base knob's seconds"
    );
}

#[test]
fn a_decay_offset_that_returns_to_zero_mid_decay_restores_the_base_ramp() {
    // Apply a long decay for the attack and the first samples of the decay stage, then return to the short base decay. With
    // env_mod at zero the filter sees identical input in both voices, so by the late window the restored voice matches the
    // flat one bit for bit; a stale modulated decay step would still be falling.
    let mut restored = Voice::new(SR);
    restored.set_env_mod_knob(0.0);
    restored.set_decay_knob(0.1);
    restored.note_on(110.0, false);
    let mut out = vec![0.0f32; 12_000];
    for slot in &mut out[..200] {
        restored.set_decay_mod(0.5);
        *slot = restored.tick();
    }
    for slot in &mut out[200..] {
        restored.set_decay_mod(0.0);
        *slot = restored.tick();
    }

    let mut flat = Voice::new(SR);
    flat.set_env_mod_knob(0.0);
    flat.set_decay_knob(0.1);
    flat.note_on(110.0, false);
    let flat_out = render(&mut flat, 12_000);
    assert_eq!(
        bits(&out[10_000..]),
        bits(&flat_out[10_000..]),
        "returning the decay offset to zero mid-decay restores the base seconds"
    );
}
