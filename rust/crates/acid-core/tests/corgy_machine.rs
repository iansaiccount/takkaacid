//! CORGY AI synthesis engine tests: polyphony and voice stealing, two
//! oscillators (octave/interval/detune/delay), non-resonant VDF, 6-stage VDA
//! EG, shared ADSR override, pitch/VDF MGs and their switches, mono/hold,
//! drums-mode fallback, and the rack wrapper.
use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::rms;
use acid_core::corgy::{
    Corgy, CorgyBank, CorgyMachine, CorgyPatch, MgWave, Multisound, Octave, OscMode, Oscillator,
    default_patch,
};
use acid_core::sampler::{Loop, PolySurface, Region, Zone};
use std::sync::Arc;

const SR: f32 = 48_000.0;
const ROOT_HZ: f32 = 240.0;
const NOTE60_HZ: f32 = 261.625_56;

fn sample_saw(len: usize) -> Arc<[f32]> {
    let mut data = Vec::with_capacity(len);
    for index in 0..len {
        let cycles = index as f32 * ROOT_HZ / SR;
        data.push(2.0 * (cycles - cycles.floor()) - 1.0);
    }
    data.into()
}

fn sample_sine(len: usize) -> Arc<[f32]> {
    let mut data = Vec::with_capacity(len);
    for index in 0..len {
        let cycles = index as f32 * ROOT_HZ / SR;
        data.push((std::f32::consts::TAU * cycles).sin() * 0.8);
    }
    data.into()
}

fn zone(sample: Arc<[f32]>, looped: bool) -> Zone {
    let len = sample.len() as f32;
    Zone {
        sample,
        root_hz: ROOT_HZ,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        region: Region {
            start: 0.0,
            end: len,
            sustain: if looped {
                Some(Loop {
                    start: 0.0,
                    end: len,
                })
            } else {
                None
            },
        },
    }
}

fn bank_from(sample: Arc<[f32]>, looped: bool) -> Arc<CorgyBank> {
    Arc::new(CorgyBank::new(std::array::from_fn(|_| {
        vec![zone(Arc::clone(&sample), looped)]
    })))
}

fn saw_bank() -> Arc<CorgyBank> {
    bank_from(sample_saw(4_800), true)
}

fn sine_bank() -> Arc<CorgyBank> {
    bank_from(sample_sine(4_800), true)
}

fn patch_with(configure: impl FnOnce(&mut CorgyPatch)) -> Arc<CorgyPatch> {
    let mut patch = default_patch();
    configure(&mut patch);
    Arc::new(patch)
}

fn render(machine: &mut CorgyMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (SR * seconds) as usize];
    machine.render(&mut out);
    out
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

/// Estimate the zero-crossing frequency of a windowed signal.
fn zero_crossing_hz(samples: &[f32]) -> f32 {
    let mut crossings = 0usize;
    let mut first = None;
    let mut last = None;
    for index in 1..samples.len() {
        if samples[index - 1] <= 0.0 && samples[index] > 0.0 {
            crossings += 1;
            if first.is_none() {
                first = Some(index);
            }
            last = Some(index);
        }
    }
    match (first, last) {
        (Some(first), Some(last)) if crossings >= 2 && last > first => {
            let cycles = (crossings - 1) as f32;
            cycles * SR / (last - first) as f32
        }
        _ => 0.0,
    }
}

/// The span of windowed zero-crossing frequencies across a render.
fn frequency_swing(samples: &[f32], window: usize) -> f32 {
    let mut min = f32::MAX;
    let mut max = 0.0f32;
    for chunk in samples.chunks_exact(window) {
        let hz = zero_crossing_hz(chunk);
        if hz > 0.0 {
            min = min.min(hz);
            max = max.max(hz);
        }
    }
    if min == f32::MAX { 0.0 } else { max - min }
}

#[test]
fn single_mode_holds_sixteen_voices_and_double_holds_eight() {
    let bank = saw_bank();
    for (mode, limit) in [(OscMode::Single, 16), (OscMode::Double, 8)] {
        let patch = patch_with(|patch| patch.set_osc_mode(mode));
        let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
        for note in 36..36 + limit as u8 {
            machine.note_on(note, 0.8);
        }
        assert_eq!(
            machine.sounding(),
            limit,
            "{mode:?} mode has {limit} voices"
        );
        machine.note_on(36 + limit as u8, 0.8);
        assert_eq!(
            machine.sounding(),
            limit,
            "{mode:?} mode steals instead of growing"
        );
    }
}

#[test]
fn single_mode_steals_the_quietest_voice_then_the_oldest() {
    let bank = saw_bank();
    let patch = patch_with(|_| {});
    let notes = 48..64u8;
    let quiet = 52u8;
    let mut machine = CorgyMachine::new(SR, Arc::clone(&patch), Arc::clone(&bank));
    for note in notes.clone() {
        machine.note_on(note, if note == quiet { 0.1 } else { 0.8 });
    }
    let mut settle = vec![0.0f32; 2_048];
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

    let mut machine = CorgyMachine::new(SR, Arc::clone(&patch), Arc::clone(&bank));
    for note in notes.clone() {
        machine.note_on(note, 0.8);
    }
    let mut settle = vec![0.0f32; 2_048];
    machine.render(&mut settle);
    machine.note_on(72, 0.8);
    assert_eq!(machine.held().count(), 16);
    assert!(
        !machine.is_held(48),
        "with equal levels the oldest note is stolen"
    );
    for note in 49..64 {
        assert!(machine.is_held(note), "note {note} stays held");
    }
}

#[test]
fn double_mode_steals_the_quietest_voice() {
    let bank = saw_bank();
    let patch = patch_with(|patch| patch.set_osc_mode(OscMode::Double));
    let notes = 48..56u8;
    let quiet = 50u8;
    let mut machine = CorgyMachine::new(SR, Arc::clone(&patch), Arc::clone(&bank));
    for note in notes.clone() {
        machine.note_on(note, if note == quiet { 0.1 } else { 0.8 });
    }
    let mut settle = vec![0.0f32; 2_048];
    machine.render(&mut settle);
    machine.note_on(72, 0.8);
    assert_eq!(machine.sounding(), 8);
    assert!(!machine.is_held(quiet), "the quietest voice is stolen");
    assert!(machine.is_held(72));
}

#[test]
fn double_mode_oscillators_shift_pitch_by_octave_interval_and_detune() {
    let bank = saw_bank();
    let fundamental = NOTE60_HZ;

    // OSC2 an octave up adds energy at 2x the fundamental.
    let octave_patch = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc1_octave(Octave::Normal8);
        patch.set_osc2_octave(Octave::Up4);
    });
    let mut octave_machine = CorgyMachine::new(SR, octave_patch, Arc::clone(&bank));
    octave_machine.note_on(60, 0.9);
    let octave_out = render(&mut octave_machine, 0.5);

    let single_patch = patch_with(|patch| patch.set_osc_mode(OscMode::Single));
    let mut single_machine = CorgyMachine::new(SR, single_patch, Arc::clone(&bank));
    single_machine.note_on(60, 0.9);
    let single_out = render(&mut single_machine, 0.5);

    let high = tone_energy(&octave_out, fundamental * 2.0);
    let single_high = tone_energy(&single_out, fundamental * 2.0);
    assert!(
        high > single_high * 3.0,
        "OSC2 at 4' adds the octave: {high} vs {single_high}"
    );

    // OSC2 interval shifts it a fifth up.
    let interval_patch = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc2_interval(7);
    });
    let mut interval_machine = CorgyMachine::new(SR, interval_patch, Arc::clone(&bank));
    interval_machine.note_on(60, 0.9);
    let interval_out = render(&mut interval_machine, 0.5);
    let fifth = fundamental * 2f32.powf(7.0 / 12.0);
    assert!(
        tone_energy(&interval_out, fifth) > tone_energy(&single_out, fifth) * 3.0,
        "OSC2 interval 7 adds the fifth"
    );

    // Detune splits the doubled pitch into a detuned component.
    let detuned_patch = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc2_detune(50);
    });
    let mut detuned_machine = CorgyMachine::new(SR, detuned_patch, Arc::clone(&bank));
    detuned_machine.note_on(60, 0.9);
    let detuned_out = render(&mut detuned_machine, 0.8);
    let detuned_hz = fundamental * 2f32.powf(50.0 / 1_200.0);
    let detuned_energy = tone_energy(&detuned_out, detuned_hz);
    let zero_patch = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc2_detune(0);
    });
    let mut zero_machine = CorgyMachine::new(SR, zero_patch, Arc::clone(&bank));
    zero_machine.note_on(60, 0.9);
    let zero_out = render(&mut zero_machine, 0.8);
    let zero_energy = tone_energy(&zero_out, detuned_hz);
    assert!(
        detuned_energy > zero_energy * 3.0,
        "OSC2 detune places energy at the detuned pitch: {detuned_energy} vs {zero_energy}"
    );
}

#[test]
fn osc2_delay_start_delays_the_second_oscillator() {
    let bank = sine_bank();
    let fundamental = NOTE60_HZ;
    let patch = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc2_octave(Octave::Up4);
        patch.set_osc2_delay(60);
    });
    let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    let out = render(&mut machine, 1.4);
    let early = &out[..(SR * 0.25) as usize];
    let late = &out[(SR * 0.95) as usize..(SR * 1.4) as usize];
    let early_high = tone_energy(early, fundamental * 2.0) / early.len() as f32;
    let late_high = tone_energy(late, fundamental * 2.0) / late.len() as f32;
    assert!(
        late_high > early_high * 4.0,
        "OSC2 starts late: early {early_high}, late {late_high}"
    );
}

#[test]
fn vdf_cutoff_removes_high_frequency_energy_and_eg_sweeps_it() {
    let bank = saw_bank();
    let fundamental = NOTE60_HZ;
    let harmonic = fundamental * 8.0;

    let bright = patch_with(|patch| patch.set_vdf_cutoff(Oscillator::One, 99));
    let mut bright_machine = CorgyMachine::new(SR, bright, Arc::clone(&bank));
    bright_machine.note_on(60, 0.9);
    let bright_out = render(&mut bright_machine, 0.4);

    let dark = patch_with(|patch| patch.set_vdf_cutoff(Oscillator::One, 20));
    let mut dark_machine = CorgyMachine::new(SR, dark, Arc::clone(&bank));
    dark_machine.note_on(60, 0.9);
    let dark_out = render(&mut dark_machine, 0.4);

    let bright_high = tone_energy(&bright_out, harmonic);
    let dark_high = tone_energy(&dark_out, harmonic);
    assert!(
        bright_high > dark_high * 4.0,
        "a low cutoff removes high harmonics: {bright_high} vs {dark_high}"
    );

    // VDF EG sweeps the cutoff open over its attack.
    let sweep = patch_with(|patch| {
        patch.set_vdf_cutoff(Oscillator::One, 20);
        patch.set_vdf_eg_intensity(Oscillator::One, 99);
        patch.set_vdf_eg_attack_time(Oscillator::One, 25);
        patch.set_vdf_eg_attack_level(Oscillator::One, 99);
        patch.set_vdf_eg_break_point(Oscillator::One, 99);
        patch.set_vdf_eg_decay_time(Oscillator::One, 0);
        patch.set_vdf_eg_decay_level(Oscillator::One, 99);
        patch.set_vdf_eg_sustain_level(Oscillator::One, 99);
    });
    let mut sweep_machine = CorgyMachine::new(SR, sweep, Arc::clone(&bank));
    sweep_machine.note_on(60, 0.9);
    let sweep_out = render(&mut sweep_machine, 0.6);
    let early = &sweep_out[..(SR * 0.08) as usize];
    let late = &sweep_out[(SR * 0.3) as usize..(SR * 0.55) as usize];
    let early_high = tone_energy(early, harmonic) / early.len() as f32;
    let late_high = tone_energy(late, harmonic) / late.len() as f32;
    assert!(
        late_high > early_high * 3.0,
        "VDF EG opens the cutoff: early {early_high}, late {late_high}"
    );
}

#[test]
fn vdf_keyboard_track_and_velocity_change_brightness() {
    let bank = saw_bank();
    let fundamental = NOTE60_HZ * 2f32.powf(12.0 / 12.0);
    let harmonic = fundamental * 8.0;

    // Keyboard track: at note 72 with center 60 a positive track opens the cutoff.
    let tracked = patch_with(|patch| {
        patch.set_vdf_cutoff(Oscillator::One, 20);
        patch.set_vdf_kbd_center(Oscillator::One, 60);
        patch.set_vdf_cutoff_kbd_track(Oscillator::One, 99);
    });
    let untracked = patch_with(|patch| {
        patch.set_vdf_cutoff(Oscillator::One, 20);
        patch.set_vdf_kbd_center(Oscillator::One, 60);
        patch.set_vdf_cutoff_kbd_track(Oscillator::One, 0);
    });
    let mut tracked_machine = CorgyMachine::new(SR, tracked, Arc::clone(&bank));
    tracked_machine.note_on(72, 0.9);
    let tracked_out = render(&mut tracked_machine, 0.4);
    let mut untracked_machine = CorgyMachine::new(SR, untracked, Arc::clone(&bank));
    untracked_machine.note_on(72, 0.9);
    let untracked_out = render(&mut untracked_machine, 0.4);
    assert!(
        tone_energy(&tracked_out, harmonic) > tone_energy(&untracked_out, harmonic) * 2.0,
        "positive keyboard track opens the cutoff on high keys"
    );

    // Velocity sensitivity on the VDF EG intensity: louder notes are brighter.
    let velocity_patch = patch_with(|patch| {
        patch.set_vdf_cutoff(Oscillator::One, 20);
        patch.set_vdf_eg_intensity(Oscillator::One, 60);
        patch.set_vdf_eg_intensity_vel_sens(Oscillator::One, 99);
        patch.set_vdf_eg_attack_time(Oscillator::One, 0);
        patch.set_vdf_eg_attack_level(Oscillator::One, 99);
        patch.set_vdf_eg_break_point(Oscillator::One, 99);
        patch.set_vdf_eg_decay_time(Oscillator::One, 0);
        patch.set_vdf_eg_decay_level(Oscillator::One, 99);
        patch.set_vdf_eg_sustain_level(Oscillator::One, 99);
    });
    let mut loud = CorgyMachine::new(SR, Arc::clone(&velocity_patch), Arc::clone(&bank));
    loud.note_on(60, 1.0);
    let loud_out = render(&mut loud, 0.4);
    let mut soft = CorgyMachine::new(SR, velocity_patch, Arc::clone(&bank));
    soft.note_on(60, 0.15);
    let soft_out = render(&mut soft, 0.4);
    assert!(
        tone_energy(&loud_out, NOTE60_HZ * 8.0) > tone_energy(&soft_out, NOTE60_HZ * 8.0) * 2.0,
        "velocity opens the cutoff through the VDF EG intensity sensitivity"
    );
}

#[test]
fn vda_eg_shapes_attack_sustain_release() {
    let bank = saw_bank();
    let patch = patch_with(|patch| {
        patch.set_vda_eg_attack_time(Oscillator::One, 30);
        patch.set_vda_eg_attack_level(Oscillator::One, 99);
        patch.set_vda_eg_break_point(Oscillator::One, 99);
        patch.set_vda_eg_decay_time(Oscillator::One, 0);
        patch.set_vda_eg_decay_level(Oscillator::One, 99);
        patch.set_vda_eg_sustain_level(Oscillator::One, 99);
        patch.set_vda_eg_release_time(Oscillator::One, 20);
    });
    let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    let out = render(&mut machine, 0.8);
    let early = rms(&out[..(SR * 0.04) as usize]);
    let held = rms(&out[(SR * 0.4) as usize..(SR * 0.75) as usize]);
    assert!(
        held > early * 2.0,
        "the VDA EG attack ramps up: early {early}, held {held}"
    );

    machine.note_off(60);
    let released = render(&mut machine, 0.6);
    assert_eq!(machine.sounding(), 0, "the voice retires after release");
    assert!(
        rms(&released[released.len() - 4_800..]) < 1e-3,
        "the released tail is silent"
    );
}

#[test]
fn shared_amp_env_seed_keeps_native_vda_and_a_moved_box_overrides_both_oscillators() {
    let bank = saw_bank();
    let build = || {
        patch_with(|patch| {
            patch.set_osc_mode(OscMode::Double);
            patch.set_osc2_octave(Octave::Up4);
            patch.set_vda_eg_attack_time(Oscillator::One, 0);
            patch.set_vda_eg_attack_level(Oscillator::One, 99);
            patch.set_vda_eg_break_point(Oscillator::One, 99);
            patch.set_vda_eg_decay_time(Oscillator::One, 30);
            patch.set_vda_eg_decay_level(Oscillator::One, 30);
            patch.set_vda_eg_sustain_level(Oscillator::One, 30);
            patch.set_vda_eg_release_time(Oscillator::One, 20);
            patch.set_vda_eg_attack_time(Oscillator::Two, 0);
            patch.set_vda_eg_attack_level(Oscillator::Two, 99);
            patch.set_vda_eg_break_point(Oscillator::Two, 99);
            patch.set_vda_eg_decay_time(Oscillator::Two, 30);
            patch.set_vda_eg_decay_level(Oscillator::Two, 30);
            patch.set_vda_eg_sustain_level(Oscillator::Two, 30);
            patch.set_vda_eg_release_time(Oscillator::Two, 20);
        })
    };
    let seed_patch = build();
    let seed = seed_patch.amp_env();

    let mut from_seed = CorgyMachine::new(SR, Arc::clone(&seed_patch), Arc::clone(&bank));
    from_seed.note_on(60, 0.9);
    let seed_out = render(&mut from_seed, 1.2);

    let mut restated = CorgyMachine::new(SR, Arc::clone(&seed_patch), Arc::clone(&bank));
    restated.set_amp_env(seed);
    restated.note_on(60, 0.9);
    let restated_out = render(&mut restated, 1.2);
    assert_eq!(
        seed_out, restated_out,
        "restating the seed keeps the native 6-stage VDA EG"
    );

    let moved = AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 1.0,
        release: 0.0,
    };
    let mut overridden = CorgyMachine::new(SR, Arc::clone(&seed_patch), Arc::clone(&bank));
    overridden.set_amp_env(moved);
    overridden.note_on(60, 0.9);
    let override_out = render(&mut overridden, 1.2);

    let tail = seed_out.len() - (SR * 0.2) as usize;
    let fundamental = NOTE60_HZ;
    assert!(
        rms(&override_out[tail..]) > rms(&seed_out[tail..]) * 2.0,
        "a moved ADSR overrides the decayed VDA EG"
    );
    assert!(
        tone_energy(&override_out[tail..], fundamental * 2.0)
            > tone_energy(&seed_out[tail..], fundamental * 2.0) * 2.0,
        "the moved ADSR overrides OSC2's VDA EG too"
    );
}

#[test]
fn pitch_mg_vibrato_warps_pitch_and_delay_and_key_sync_behave() {
    let bank = sine_bank();
    let vibrato = |intensity: u8, delay: u8, key_sync: bool| {
        patch_with(|patch| {
            patch.set_pitch_mg_wave(MgWave::Triangle);
            patch.set_pitch_mg_osc1(true);
            patch.set_pitch_mg_freq(70);
            patch.set_pitch_mg_delay(delay);
            patch.set_pitch_mg_intensity(intensity);
            patch.set_pitch_mg_key_sync(key_sync);
        })
    };

    let mut still = CorgyMachine::new(SR, vibrato(0, 0, true), Arc::clone(&bank));
    still.note_on(60, 0.9);
    let still_out = render(&mut still, 0.6);
    let still_swing = frequency_swing(&still_out[4_800..], 2_048);
    assert!(
        still_swing < 5.0,
        "no pitch MG leaves the pitch steady: swing {still_swing} Hz"
    );

    let mut warped = CorgyMachine::new(SR, vibrato(99, 0, true), Arc::clone(&bank));
    warped.note_on(60, 0.9);
    let warped_out = render(&mut warped, 0.6);
    let warped_swing = frequency_swing(&warped_out[4_800..], 2_048);
    assert!(
        warped_swing > 30.0,
        "pitch MG vibrato warps the pitch: swing {warped_swing} Hz"
    );

    // Delay: the modulation fades in, so the early pitch is steady.
    let mut delayed = CorgyMachine::new(SR, vibrato(99, 90, true), Arc::clone(&bank));
    delayed.note_on(60, 0.9);
    let delayed_out = render(&mut delayed, 2.0);
    let early_swing = frequency_swing(&delayed_out[..(SR * 0.2) as usize], 1_024);
    let late_swing = frequency_swing(&delayed_out[(SR * 1.5) as usize..], 1_024);
    assert!(
        early_swing < 12.0 && late_swing > 20.0,
        "pitch MG delay fades vibrato in: early {early_swing}, late {late_swing}"
    );

    // Key sync: with sync on the note's phase always starts at zero, with it
    // off a note started after idle time inherits the free-running phase.
    let note_after_silence = |key_sync: bool, silence_seconds: f32| {
        let mut machine = CorgyMachine::new(SR, vibrato(99, 0, key_sync), Arc::clone(&bank));
        let mut silence = vec![0.0f32; (SR * silence_seconds) as usize];
        machine.render(&mut silence);
        machine.note_on(60, 0.9);
        let mut out = vec![0.0f32; 4_096];
        machine.render(&mut out);
        out
    };
    let synced_a = note_after_silence(true, 0.0);
    let synced_b = note_after_silence(true, 0.1);
    assert_eq!(synced_a, synced_b, "key sync resets the MG phase per note");
    let free_a = note_after_silence(false, 0.0);
    let free_b = note_after_silence(false, 0.1);
    assert_ne!(
        free_a, free_b,
        "without key sync the MG phase free-runs between notes"
    );
}

#[test]
fn vdf_mg_modulates_brightness_with_osc_enables() {
    let bank = saw_bank();
    let brightness_swing = |samples: &[f32]| {
        let window = 2_048usize;
        let mut min = f32::MAX;
        let mut max = 0.0f32;
        for chunk in samples.chunks_exact(window) {
            let mut sum = 0.0f32;
            for index in 2..window {
                let diff = chunk[index] - 2.0 * chunk[index - 1] + chunk[index - 2];
                sum += diff * diff;
            }
            let energy = (sum / (window - 2) as f32).sqrt();
            min = min.min(energy);
            max = max.max(energy);
        }
        if min <= 0.0 { max } else { max / min }
    };

    let vdf_mg = |osc1: bool, osc2: bool| {
        patch_with(|patch| {
            patch.set_osc_mode(OscMode::Double);
            patch.set_vdf_cutoff(Oscillator::One, 40);
            patch.set_vdf_cutoff(Oscillator::Two, 40);
            patch.set_vdf_mg_wave(MgWave::Triangle);
            patch.set_vdf_mg_osc1(osc1);
            patch.set_vdf_mg_osc2(osc2);
            patch.set_vdf_mg_freq(70);
            patch.set_vdf_mg_intensity(99);
            patch.set_vdf_mg_delay(0);
        })
    };
    let mut off = CorgyMachine::new(SR, vdf_mg(false, false), Arc::clone(&bank));
    off.note_on(60, 0.9);
    let off_out = render(&mut off, 0.8);
    let mut on = CorgyMachine::new(SR, vdf_mg(true, true), Arc::clone(&bank));
    on.note_on(60, 0.9);
    let on_out = render(&mut on, 0.8);
    let off_ratio = brightness_swing(&off_out[2_048..]);
    let on_ratio = brightness_swing(&on_out[2_048..]);
    assert!(
        on_ratio > off_ratio * 2.0 && on_ratio > 1.5,
        "VDF MG modulates brightness: off {off_ratio}, on {on_ratio}"
    );

    // OSC enables: with OSC1 silenced, OSC2 is only modulated when its enable is set.
    let enabled_only = |osc1: bool, osc2: bool| {
        let mut patch = (*vdf_mg(osc1, osc2)).clone();
        patch.set_vda_level(Oscillator::One, 0);
        patch.set_vda_level(Oscillator::Two, 99);
        Arc::new(patch)
    };
    let mut osc1_only = CorgyMachine::new(SR, enabled_only(true, false), Arc::clone(&bank));
    osc1_only.note_on(60, 0.9);
    let osc1_out = render(&mut osc1_only, 0.8);
    let mut osc2_only = CorgyMachine::new(SR, enabled_only(false, true), Arc::clone(&bank));
    osc2_only.note_on(60, 0.9);
    let osc2_out = render(&mut osc2_only, 0.8);
    let osc1_ratio = brightness_swing(&osc1_out[2_048..]);
    let osc2_ratio = brightness_swing(&osc2_out[2_048..]);
    assert!(
        osc1_ratio < 1.2,
        "VDF MG on OSC1 alone does not modulate the audible OSC2: {osc1_ratio}"
    );
    assert!(
        osc2_ratio > 1.5,
        "VDF MG enabled on OSC2 modulates it: {osc2_ratio}"
    );
}

#[test]
fn pitch_mg_osc_enables_follow_the_enabled_oscillator() {
    let bank = sine_bank();
    let build = |osc1: bool, osc2: bool| {
        let mut patch = (*patch_with(|patch| {
            patch.set_osc_mode(OscMode::Double);
            patch.set_pitch_mg_wave(MgWave::Triangle);
            patch.set_pitch_mg_osc1(osc1);
            patch.set_pitch_mg_osc2(osc2);
            patch.set_pitch_mg_freq(70);
            patch.set_pitch_mg_intensity(99);
            patch.set_pitch_mg_delay(0);
            patch.set_pitch_mg_key_sync(true);
        }))
        .clone();
        patch.set_vda_level(Oscillator::One, 0);
        patch.set_vda_level(Oscillator::Two, 99);
        Arc::new(patch)
    };
    let mut osc1_only = CorgyMachine::new(SR, build(true, false), Arc::clone(&bank));
    osc1_only.note_on(60, 0.9);
    let osc1_out = render(&mut osc1_only, 0.6);
    let mut osc2_only = CorgyMachine::new(SR, build(false, true), Arc::clone(&bank));
    osc2_only.note_on(60, 0.9);
    let osc2_out = render(&mut osc2_only, 0.6);
    let osc1_swing = frequency_swing(&osc1_out[4_800..], 2_048);
    let osc2_swing = frequency_swing(&osc2_out[4_800..], 2_048);
    assert!(
        osc1_swing < 5.0,
        "pitch MG on OSC1 alone leaves the audible OSC2 steady: {osc1_swing} Hz"
    );
    assert!(
        osc2_swing > 30.0,
        "pitch MG enabled on OSC2 warps it: {osc2_swing} Hz"
    );
}

#[test]
fn mono_assignment_plays_the_last_note_and_hold_ignores_note_off() {
    let bank = saw_bank();
    let mono = patch_with(|patch| patch.set_assign_mono(true));
    let mut machine = CorgyMachine::new(SR, mono, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    machine.note_on(64, 0.9);
    assert_eq!(machine.sounding(), 1, "mono assignment plays one voice");
    assert!(!machine.is_held(60), "the first note is replaced");
    assert!(machine.is_held(64), "the last note sounds");
    machine.note_off(64);
    let mut out = vec![0.0f32; (SR * 0.8) as usize];
    machine.render(&mut out);
    assert_eq!(machine.sounding(), 0, "mono voice releases on note off");

    let hold = patch_with(|patch| patch.set_assign_hold(true));
    let mut machine = CorgyMachine::new(SR, hold, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    machine.note_off(60);
    assert_eq!(machine.sounding(), 1, "hold keeps the note after note off");
    assert!(machine.is_held(60));
    let held = render(&mut machine, 0.4);
    assert!(
        rms(&held[held.len() - 4_800..]) > 0.01,
        "the held note still sounds"
    );
    machine.note_off_all();
    let released = render(&mut machine, 0.8);
    assert_eq!(machine.sounding(), 0);
    assert!(rms(&released[released.len() - 4_800..]) < 1e-3);
}

#[test]
fn render_is_finite_nonzero_and_silent_when_idle_or_after_panic() {
    let bank = saw_bank();
    let patch = patch_with(|_| {});
    let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
    let idle = render(&mut machine, 0.05);
    assert!(idle.iter().all(|x| *x == 0.0), "an idle machine is silent");

    machine.note_on(60, 0.9);
    let out = render(&mut machine, 0.3);
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(rms(&out[2_400..]) > 0.01, "the note is audible");
    machine.panic();
    assert_eq!(machine.sounding(), 0);
    let silence = render(&mut machine, 0.05);
    assert!(silence.iter().all(|x| *x == 0.0), "panic cuts to silence");

    let mut stereo_l = vec![0.0f32; 512];
    let mut stereo_r = vec![0.0f32; 512];
    machine.note_on(60, 0.9);
    machine.render_stereo(&mut stereo_l, &mut stereo_r);
    assert!(stereo_l.iter().all(|x| x.is_finite()));
    assert_eq!(stereo_l, stereo_r, "the CORGY output is mono");
    assert_eq!(machine.pan(), 0.0);
}

#[test]
fn drums_mode_raw_byte_falls_back_to_single_oscillator_osc1() {
    let bank = saw_bank();
    let mut drums = default_patch();
    drums.set_osc1_multisound(0);
    drums.set_osc2_multisound(Multisound::Bell.m1_slot());
    drums.set_osc2_octave(Octave::Up4);
    drums.set_osc2_delay(0);
    let mut raw = drums.to_packed();
    raw.0[10] = 2; // raw drums mode byte
    let drums_patch = CorgyPatch::from_packed(&raw);
    assert_eq!(
        drums_patch.to_packed().0[10],
        2,
        "raw drums byte is preserved"
    );
    assert_eq!(drums_patch.osc_mode(), OscMode::Single);

    let single = patch_with(|patch| {
        patch.set_osc1_multisound(0);
        patch.set_osc2_multisound(Multisound::Bell.m1_slot());
        patch.set_osc2_octave(Octave::Up4);
    });
    let mut drums_machine = CorgyMachine::new(SR, Arc::new(drums_patch), Arc::clone(&bank));
    let mut single_machine = CorgyMachine::new(SR, single, Arc::clone(&bank));
    drums_machine.note_on(60, 0.9);
    single_machine.note_on(60, 0.9);
    assert_eq!(
        render(&mut drums_machine, 0.2),
        render(&mut single_machine, 0.2),
        "drums mode plays as single-oscillator OSC1"
    );
    for note in 60..76u8 {
        drums_machine.note_on(note, 0.8);
    }
    assert_eq!(
        drums_machine.sounding(),
        16,
        "drums mode has the single-mode 16-voice pool"
    );
}

#[test]
fn the_corgy_wrapper_plays_a_sequence_direct_note_and_transport() {
    let bank = saw_bank();
    let patch = patch_with(|_| {});
    let mut corgy = Corgy::new(SR, Arc::clone(&patch), Arc::clone(&bank));
    corgy.note_on(60, 0.9);
    let mut out = vec![0.0f32; 4_800];
    corgy.render(&mut out);
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(rms(&out[2_400..]) > 0.01, "the wrapper produced silence");
    let mut held = [0u8; 16];
    assert_eq!(corgy_held(&corgy, &mut held), 1);
    corgy.note_off(60);
    corgy.panic();
    assert_eq!(corgy.sounding(), 0);

    // Transport, pattern and transpose surface are present and usable.
    let mut pattern = acid_core::pattern::Pattern::default();
    pattern.notes[0] = Some(acid_core::pattern::Note {
        start: 0,
        length: 2,
        velocity: 100,
        ..Default::default()
    });
    corgy.set_pattern(Arc::new(pattern));
    corgy.set_transpose(2);
    corgy.set_reverse(true);
    assert!(corgy_is_reverse(&corgy));
    corgy.start();
    corgy.render(&mut out);
    corgy.pause();
    corgy.resume();
    corgy.stop();
    corgy.set_pattern_at_bar(Arc::new(acid_core::pattern::Pattern::default()));
    corgy.start_later(4, 2);
    let _ = corgy.position();
    let _ = corgy.bar_line();
    corgy.set_midi_fx([None, None]);

    // Token strike/release matches only its own voice.
    let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    let id = machine.strike(60, 0.9, false).unwrap();
    machine.note_off(60);
    assert!(!machine.is_held(60));
    assert!(PolySurface::token_active(&machine, id));
    machine.release_note(id);
    assert!(!PolySurface::token_active(&machine, id));

    // set_bank swaps the sample bank for subsequent notes.
    let silent_bank = Arc::new(CorgyBank::new(std::array::from_fn(|_| {
        vec![Zone {
            sample: Arc::from([0.0f32; 64]),
            root_hz: ROOT_HZ,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(64),
        }]
    })));
    machine.set_bank(silent_bank);
    machine.note_on(60, 0.9);
    let silent = render(&mut machine, 0.05);
    assert!(
        silent.iter().all(|x| *x == 0.0),
        "set_bank applies to new notes"
    );
}

#[test]
fn amp_env_move_during_release_does_not_resurrect_the_voice() {
    let bank = saw_bank();
    let patch = patch_with(|_| {});
    let mut machine = CorgyMachine::new(SR, patch, bank);
    machine.note_on(60, 0.9);
    let _ = render(&mut machine, 0.05);
    machine.note_off(60);
    let _ = render(&mut machine, 0.05);
    assert_eq!(machine.sounding(), 1, "the release tail is still sounding");

    let moved = AmpEnvSettings {
        attack: 0.0,
        decay: 0.0,
        sustain: 0.8,
        release: 0.05,
    };
    machine.set_amp_env(moved);
    let tail = render(&mut machine, 1.5);
    assert_eq!(
        machine.sounding(),
        0,
        "moving the ADSR during release must not revive the voice"
    );
    assert!(
        rms(&tail[tail.len() - 4_800..]) < 1e-3,
        "the released voice finishes and falls silent"
    );
}

#[test]
fn switching_to_double_during_a_release_does_not_retrigger_osc2() {
    let bank = saw_bank();
    let single = patch_with(|patch| patch.set_osc_mode(OscMode::Single));
    let mut machine = CorgyMachine::new(SR, single, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    let _ = render(&mut machine, 0.05);
    machine.note_off(60);
    let _ = render(&mut machine, 0.05);

    let double = patch_with(|patch| patch.set_osc_mode(OscMode::Double));
    machine.set_patch(double);
    let tail = render(&mut machine, 1.5);
    assert_eq!(
        machine.sounding(),
        0,
        "a released voice must not gain an un-gated OSC2 on a patch change"
    );
    assert!(
        rms(&tail[tail.len() - 4_800..]) < 1e-3,
        "the released voice finishes and falls silent"
    );
}

#[test]
fn set_patch_retunes_a_held_voice() {
    let bank = sine_bank();
    let single = patch_with(|patch| patch.set_osc_mode(OscMode::Single));
    let mut machine = CorgyMachine::new(SR, single, Arc::clone(&bank));
    machine.note_on(60, 0.9);
    let before = render(&mut machine, 0.25);

    let double_up = patch_with(|patch| {
        patch.set_osc_mode(OscMode::Double);
        patch.set_osc2_octave(Octave::Up4);
    });
    machine.set_patch(double_up);
    let after = render(&mut machine, 0.25);
    let octave = NOTE60_HZ * 2.0;
    let before_energy = tone_energy(&before, octave);
    let after_energy = tone_energy(&after, octave);
    assert!(
        after_energy > before_energy * 3.0,
        "set_patch starts OSC2 on the held voice: {before_energy} vs {after_energy}"
    );
}

#[test]
fn pitch_eg_bends_pitch_with_intensity() {
    let bank = sine_bank();
    let pitch_eg = |start_level: i8, intensity: u8| {
        patch_with(|patch| {
            patch.set_pitch_eg_start_level(Oscillator::One, start_level);
            patch.set_pitch_eg_attack_time(Oscillator::One, 0);
            patch.set_pitch_eg_attack_level(Oscillator::One, start_level);
            patch.set_pitch_eg_decay_time(Oscillator::One, 99);
            patch.set_pitch_eg_intensity(Oscillator::One, intensity);
        })
    };
    let measure = |patch: Arc<CorgyPatch>| {
        let mut machine = CorgyMachine::new(SR, patch, Arc::clone(&bank));
        machine.note_on(60, 0.9);
        let out = render(&mut machine, 0.3);
        zero_crossing_hz(&out[4_800..4_800 + 4_096])
    };

    let control_hz = measure(pitch_eg(99, 0));
    let bent_up_hz = measure(pitch_eg(99, 99));
    let bent_down_hz = measure(pitch_eg(-99, 99));
    assert!(
        bent_up_hz > control_hz * 1.5,
        "positive pitch EG intensity bends the pitch up: control {control_hz}, bent {bent_up_hz}"
    );
    assert!(
        bent_down_hz > 0.0 && control_hz > bent_down_hz * 1.5,
        "negative pitch EG level bends the pitch down: control {control_hz}, bent {bent_down_hz}"
    );
}

#[test]
fn eg_time_switches_speed_and_slow_the_vda_attack() {
    let bank = sine_bank();
    let slow_attack = || {
        patch_with(|patch| {
            patch.set_vda_eg_attack_time(Oscillator::One, 70);
            patch.set_vda_eg_attack_level(Oscillator::One, 99);
            patch.set_vda_eg_break_point(Oscillator::One, 99);
            patch.set_vda_eg_decay_time(Oscillator::One, 0);
            patch.set_vda_eg_decay_level(Oscillator::One, 99);
            patch.set_vda_eg_sustain_level(Oscillator::One, 99);
        })
    };
    let early_rms = |machine: &mut CorgyMachine| {
        let out = render(machine, 0.25);
        rms(&out[4_800..9_600])
    };

    // Velocity switch: sensitivity > 0 shortens, < 0 lengthens.
    let with_velocity = |switch: bool, sens: i8| {
        let mut patch = (*slow_attack()).clone();
        patch.set_vda_eg_time_vel_sens_switch(Oscillator::One, switch);
        patch.set_vda_eg_time_vel_sens(Oscillator::One, sens);
        Arc::new(patch)
    };
    let mut off = CorgyMachine::new(SR, with_velocity(false, 99), Arc::clone(&bank));
    off.note_on(60, 1.0);
    let off_rms = early_rms(&mut off);
    let mut faster = CorgyMachine::new(SR, with_velocity(true, 99), Arc::clone(&bank));
    faster.note_on(60, 1.0);
    let faster_rms = early_rms(&mut faster);
    let mut slower = CorgyMachine::new(SR, with_velocity(true, -99), Arc::clone(&bank));
    slower.note_on(60, 1.0);
    let slower_rms = early_rms(&mut slower);
    assert!(
        faster_rms > off_rms * 1.5 && slower_rms < off_rms * 0.75,
        "velocity EG-time switch shortens/lengthens the attack: faster {faster_rms}, off {off_rms}, slower {slower_rms}"
    );

    // Keyboard switch: high-key positive track shortens, negative track lengthens.
    let with_key = |switch: bool, track: i8| {
        let mut patch = (*slow_attack()).clone();
        patch.set_vda_eg_time_kbd_track_switch(Oscillator::One, switch);
        patch.set_vda_eg_time_kbd_track(Oscillator::One, track);
        Arc::new(patch)
    };
    let mut key_off = CorgyMachine::new(SR, with_key(false, 99), Arc::clone(&bank));
    key_off.note_on(72, 1.0);
    let key_off_rms = early_rms(&mut key_off);
    let mut key_faster = CorgyMachine::new(SR, with_key(true, 99), Arc::clone(&bank));
    key_faster.note_on(72, 1.0);
    let key_faster_rms = early_rms(&mut key_faster);
    let mut key_slower = CorgyMachine::new(SR, with_key(true, -99), Arc::clone(&bank));
    key_slower.note_on(72, 1.0);
    let key_slower_rms = early_rms(&mut key_slower);
    assert!(
        key_faster_rms > key_off_rms * 1.5 && key_slower_rms < key_off_rms * 0.75,
        "keyboard EG-time switch shortens/lengthens the attack: faster {key_faster_rms}, off {key_off_rms}, slower {key_slower_rms}"
    );
}

fn corgy_held(corgy: &Corgy, out: &mut [u8]) -> usize {
    corgy.held_into(out)
}

fn corgy_is_reverse(corgy: &Corgy) -> bool {
    corgy.is_reverse()
}
