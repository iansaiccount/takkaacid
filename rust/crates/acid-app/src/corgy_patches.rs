//! The self-authored `TakkaCorgy` CORGY starter bank.
//!
//! Every program here is original data written for takka-acid. No Korg factory bytes and no
//! program names copied from a Korg M1 factory bank are used. `HOUSE ORG` is modelled on
//! Organ 2, `PIANO STAB` on Piano 16 and `STARFIELD` on Universe, each written from scratch as
//! original parameter data in the 143-byte M1 program layout. The sample bank and its provenance
//! live in `corgy_samples` and `corgy_banks/CREDITS.md`.

use std::sync::{Arc, OnceLock};

use acid_core::corgy::{
    CorgyPatch, MgWave, Multisound, Octave, OscMode, Oscillator, default_patch,
};

/// The number of programs in the self-authored `TakkaCorgy` bank.
pub const CORGY_COUNT: usize = 41;

fn single(patch: &mut CorgyPatch, sound: Multisound) {
    patch.set_osc_mode(OscMode::Single);
    patch.set_osc1_multisound(sound.m1_slot());
}

fn double(
    patch: &mut CorgyPatch,
    osc1: Multisound,
    osc2: Multisound,
    octave: Octave,
    interval: i8,
    detune: i8,
    delay: u8,
) {
    patch.set_osc_mode(OscMode::Double);
    patch.set_osc1_multisound(osc1.m1_slot());
    patch.set_osc2_multisound(osc2.m1_slot());
    patch.set_osc2_octave(octave);
    patch.set_osc2_interval(interval);
    patch.set_osc2_detune(detune);
    patch.set_osc2_delay(delay);
}

fn amp_env(patch: &mut CorgyPatch, attack: u8, decay: u8, sustain: u8, release: u8) {
    for osc in Oscillator::ALL {
        patch.set_vda_eg_attack_time(osc, attack);
        patch.set_vda_eg_attack_level(osc, 99);
        patch.set_vda_eg_break_point(osc, sustain);
        patch.set_vda_eg_decay_time(osc, decay);
        patch.set_vda_eg_decay_level(osc, sustain);
        patch.set_vda_eg_sustain_level(osc, sustain);
        patch.set_vda_eg_release_time(osc, release);
    }
}

#[allow(clippy::too_many_arguments)]
fn vdf_env(
    patch: &mut CorgyPatch,
    cutoff: u8,
    eg_intensity: i8,
    attack: u8,
    decay: u8,
    sustain: u8,
    release: u8,
) {
    for osc in Oscillator::ALL {
        patch.set_vdf_cutoff(osc, cutoff);
        patch.set_vdf_eg_intensity(osc, eg_intensity);
        patch.set_vdf_eg_attack_time(osc, attack);
        patch.set_vdf_eg_attack_level(osc, 99);
        patch.set_vdf_eg_break_point(osc, sustain);
        patch.set_vdf_eg_decay_time(osc, decay);
        patch.set_vdf_eg_decay_level(osc, sustain);
        patch.set_vdf_eg_sustain_level(osc, sustain);
        patch.set_vdf_eg_release_time(osc, release);
        patch.set_vdf_eg_release_level(osc, 0);
    }
}

fn vibrato(patch: &mut CorgyPatch, freq: u8, delay: u8, intensity: u8) {
    patch.set_pitch_mg_wave(MgWave::Triangle);
    patch.set_pitch_mg_osc1(true);
    patch.set_pitch_mg_osc2(true);
    patch.set_pitch_mg_key_sync(true);
    patch.set_pitch_mg_freq(freq);
    patch.set_pitch_mg_delay(delay);
    patch.set_pitch_mg_intensity(intensity);
}

fn vdf_mg(patch: &mut CorgyPatch, freq: u8, delay: u8, intensity: u8) {
    patch.set_vdf_mg_wave(MgWave::Triangle);
    patch.set_vdf_mg_osc1(true);
    patch.set_vdf_mg_osc2(true);
    patch.set_vdf_mg_key_sync(true);
    patch.set_vdf_mg_freq(freq);
    patch.set_vdf_mg_delay(delay);
    patch.set_vdf_mg_intensity(intensity);
}

fn velocity(patch: &mut CorgyPatch, sens: i8) {
    for osc in Oscillator::ALL {
        patch.set_vda_velocity_sens(osc, sens);
    }
}

fn mono(patch: &mut CorgyPatch) {
    patch.set_assign_mono(true);
}

/// One original `TakkaCorgy` program: its name and the builder that writes its parameters.
struct TakkaSpec {
    name: &'static str,
    build: fn(&mut CorgyPatch),
}

fn specs() -> &'static [TakkaSpec] {
    static SPECS: OnceLock<Vec<TakkaSpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        let list = vec![
            TakkaSpec {
                name: "CORGY INIT",
                build: |_| {},
            },
            TakkaSpec {
                name: "HOUSE ORG",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Organ2,
                        Multisound::Organ1,
                        Octave::Down16,
                        0,
                        4,
                        0,
                    );
                    amp_env(patch, 0, 0, 99, 25);
                    vdf_env(patch, 88, 0, 0, 0, 99, 0);
                    vibrato(patch, 42, 15, 8);
                },
            },
            TakkaSpec {
                name: "PIANO STAB",
                build: |patch| {
                    single(patch, Multisound::APiano);
                    amp_env(patch, 0, 42, 35, 30);
                    vdf_env(patch, 72, 55, 0, 35, 20, 30);
                    velocity(patch, 35);
                },
            },
            TakkaSpec {
                name: "STARFIELD",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Strings,
                        Multisound::Voices,
                        Octave::Normal8,
                        7,
                        7,
                        0,
                    );
                    amp_env(patch, 55, 60, 85, 72);
                    vdf_env(patch, 58, 20, 50, 70, 70, 60);
                    vibrato(patch, 30, 40, 12);
                    vdf_mg(patch, 25, 35, 18);
                },
            },
            TakkaSpec {
                name: "DEEP BASS",
                build: |patch| {
                    single(patch, Multisound::ABass);
                    amp_env(patch, 0, 50, 70, 20);
                    vdf_env(patch, 45, 35, 0, 40, 45, 20);
                    velocity(patch, 20);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "ACID SUB",
                build: |patch| {
                    single(patch, Multisound::SynthBass1);
                    amp_env(patch, 0, 60, 30, 25);
                    vdf_env(patch, 35, 75, 0, 55, 35, 25);
                    velocity(patch, 25);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "PICK BASS",
                build: |patch| {
                    single(patch, Multisound::PickBass);
                    amp_env(patch, 0, 45, 25, 20);
                    vdf_env(patch, 55, 40, 0, 40, 30, 20);
                    velocity(patch, 30);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "FRETLESS",
                build: |patch| {
                    single(patch, Multisound::Fretless);
                    amp_env(patch, 4, 40, 80, 30);
                    vdf_env(patch, 60, 25, 0, 35, 55, 28);
                    vibrato(patch, 36, 25, 6);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "SLAP BASS",
                build: |patch| {
                    double(
                        patch,
                        Multisound::PickBass,
                        Multisound::SynthBass1,
                        Octave::Up4,
                        0,
                        5,
                        0,
                    );
                    amp_env(patch, 0, 40, 20, 20);
                    vdf_env(patch, 68, 60, 0, 35, 25, 20);
                    velocity(patch, 40);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "RHODES EP",
                build: |patch| {
                    single(patch, Multisound::EPiano1);
                    amp_env(patch, 0, 55, 35, 45);
                    vdf_env(patch, 78, 30, 0, 45, 45, 40);
                    velocity(patch, 40);
                },
            },
            TakkaSpec {
                name: "TINE KEYS",
                build: |patch| {
                    single(patch, Multisound::EPiano2);
                    amp_env(patch, 0, 50, 45, 45);
                    vdf_env(patch, 84, 25, 0, 40, 50, 40);
                    velocity(patch, 35);
                    vdf_mg(patch, 34, 25, 10);
                },
            },
            TakkaSpec {
                name: "CLAV KEYS",
                build: |patch| {
                    single(patch, Multisound::Guitar1);
                    amp_env(patch, 0, 35, 18, 18);
                    vdf_env(patch, 80, 50, 0, 30, 25, 18);
                    velocity(patch, 45);
                },
            },
            TakkaSpec {
                name: "BRIGHT EP",
                build: |patch| {
                    double(
                        patch,
                        Multisound::EPiano2,
                        Multisound::EPiano1,
                        Octave::Up4,
                        0,
                        6,
                        0,
                    );
                    amp_env(patch, 0, 45, 40, 40);
                    vdf_env(patch, 90, 35, 0, 40, 50, 38);
                    velocity(patch, 35);
                },
            },
            TakkaSpec {
                name: "STRINGS",
                build: |patch| {
                    single(patch, Multisound::Strings);
                    amp_env(patch, 18, 40, 92, 45);
                    vdf_env(patch, 65, 12, 20, 45, 80, 40);
                    vibrato(patch, 32, 30, 5);
                },
            },
            TakkaSpec {
                name: "STR PAD",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Strings,
                        Multisound::Voices,
                        Octave::Down16,
                        0,
                        5,
                        0,
                    );
                    amp_env(patch, 50, 55, 92, 60);
                    vdf_env(patch, 58, 15, 45, 60, 80, 55);
                    vibrato(patch, 28, 35, 8);
                    vdf_mg(patch, 22, 30, 12);
                },
            },
            TakkaSpec {
                name: "CHAMBER",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Strings,
                        Multisound::Choir,
                        Octave::Normal8,
                        0,
                        4,
                        0,
                    );
                    amp_env(patch, 22, 45, 90, 40);
                    vdf_env(patch, 62, 10, 20, 40, 82, 35);
                    vibrato(patch, 30, 25, 4);
                },
            },
            TakkaSpec {
                name: "BRASS",
                build: |patch| {
                    single(patch, Multisound::Brass1);
                    amp_env(patch, 8, 35, 88, 25);
                    vdf_env(patch, 65, 45, 8, 30, 70, 25);
                    velocity(patch, 25);
                },
            },
            TakkaSpec {
                name: "BRASS STAB",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Brass2,
                        Multisound::Brass1,
                        Octave::Normal8,
                        0,
                        6,
                        0,
                    );
                    amp_env(patch, 0, 28, 35, 18);
                    vdf_env(patch, 72, 65, 0, 25, 35, 18);
                    velocity(patch, 40);
                },
            },
            TakkaSpec {
                name: "TENOR SAX",
                build: |patch| {
                    single(patch, Multisound::TenorSax);
                    amp_env(patch, 10, 35, 85, 28);
                    vdf_env(patch, 70, 35, 10, 32, 68, 26);
                    vibrato(patch, 38, 28, 7);
                    velocity(patch, 30);
                },
            },
            TakkaSpec {
                name: "FLUTE",
                build: |patch| {
                    single(patch, Multisound::Flute);
                    amp_env(patch, 14, 30, 88, 30);
                    vdf_env(patch, 62, 20, 14, 30, 72, 28);
                    vibrato(patch, 36, 30, 6);
                },
            },
            TakkaSpec {
                name: "PAN FLUTE",
                build: |patch| {
                    single(patch, Multisound::PanFlute);
                    amp_env(patch, 12, 28, 86, 28);
                    vdf_env(patch, 66, 18, 12, 28, 70, 26);
                    vibrato(patch, 34, 28, 7);
                    vdf_mg(patch, 26, 30, 6);
                },
            },
            TakkaSpec {
                name: "CHOIR",
                build: |patch| {
                    single(patch, Multisound::Choir);
                    amp_env(patch, 28, 40, 90, 50);
                    vdf_env(patch, 60, 15, 28, 42, 78, 45);
                    vibrato(patch, 30, 35, 5);
                },
            },
            TakkaSpec {
                name: "VOICES",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Voices,
                        Multisound::Choir,
                        Octave::Up4,
                        0,
                        6,
                        0,
                    );
                    amp_env(patch, 32, 40, 90, 52);
                    vdf_env(patch, 62, 15, 30, 42, 78, 45);
                    vibrato(patch, 30, 35, 6);
                },
            },
            TakkaSpec {
                name: "WARM PAD",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Choir,
                        Multisound::Strings,
                        Octave::Down16,
                        0,
                        8,
                        0,
                    );
                    amp_env(patch, 48, 60, 88, 65);
                    vdf_env(patch, 52, 18, 44, 60, 75, 58);
                    vibrato(patch, 28, 40, 8);
                    vdf_mg(patch, 20, 30, 14);
                },
            },
            TakkaSpec {
                name: "SWEEP PAD",
                build: |patch| {
                    single(patch, Multisound::Voices);
                    amp_env(patch, 45, 65, 80, 60);
                    vdf_env(patch, 48, 30, 42, 65, 70, 55);
                    vibrato(patch, 26, 35, 5);
                    vdf_mg(patch, 22, 10, 45);
                },
            },
            TakkaSpec {
                name: "GLASS PAD",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Choir,
                        Multisound::Bell,
                        Octave::Up4,
                        0,
                        5,
                        8,
                    );
                    amp_env(patch, 46, 60, 85, 60);
                    vdf_env(patch, 75, 12, 44, 58, 78, 55);
                    vibrato(patch, 32, 35, 6);
                    vdf_mg(patch, 24, 25, 16);
                },
            },
            TakkaSpec {
                name: "BELL",
                build: |patch| {
                    single(patch, Multisound::Bell);
                    amp_env(patch, 0, 42, 5, 55);
                    vdf_env(patch, 90, 25, 0, 38, 25, 50);
                    velocity(patch, 25);
                },
            },
            TakkaSpec {
                name: "TUBULAR",
                build: |patch| {
                    single(patch, Multisound::Tubular);
                    amp_env(patch, 0, 44, 8, 60);
                    vdf_env(patch, 85, 20, 0, 40, 30, 55);
                    velocity(patch, 25);
                },
            },
            TakkaSpec {
                name: "VIBES",
                build: |patch| {
                    single(patch, Multisound::Vibes);
                    amp_env(patch, 0, 36, 10, 50);
                    vdf_env(patch, 85, 18, 0, 32, 25, 45);
                    vibrato(patch, 42, 12, 5);
                },
            },
            TakkaSpec {
                name: "KARIMBA",
                build: |patch| {
                    single(patch, Multisound::Karimba);
                    amp_env(patch, 0, 34, 8, 35);
                    vdf_env(patch, 82, 36, 0, 30, 20, 32);
                    velocity(patch, 35);
                },
            },
            TakkaSpec {
                name: "SQUARE LD",
                build: |patch| {
                    single(patch, Multisound::SquareWave);
                    amp_env(patch, 2, 30, 82, 20);
                    vdf_env(patch, 70, 30, 2, 28, 62, 20);
                    vibrato(patch, 44, 22, 10);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "LASER FX",
                build: |patch| {
                    single(patch, Multisound::Pulse25);
                    amp_env(patch, 0, 45, 10, 40);
                    vdf_env(patch, 55, 60, 0, 40, 30, 35);
                    vibrato(patch, 50, 0, 30);
                    vdf_mg(patch, 60, 0, 40);
                    for osc in Oscillator::ALL {
                        patch.set_pitch_eg_start_level(osc, -60);
                        patch.set_pitch_eg_attack_time(osc, 0);
                        patch.set_pitch_eg_attack_level(osc, 60);
                        patch.set_pitch_eg_decay_time(osc, 35);
                        patch.set_pitch_eg_release_level(osc, -20);
                        patch.set_pitch_eg_intensity(osc, 80);
                    }
                },
            },
            TakkaSpec {
                name: "SITAR",
                build: |patch| {
                    single(patch, Multisound::Sitar1);
                    amp_env(patch, 0, 42, 18, 28);
                    vdf_env(patch, 80, 68, 0, 34, 22, 30);
                    vibrato(patch, 38, 12, 9);
                    velocity(patch, 45);
                },
            },
            TakkaSpec {
                name: "TABLA BAY",
                build: |patch| {
                    single(patch, Multisound::CongaLow);
                    amp_env(patch, 0, 22, 0, 18);
                    vdf_env(patch, 72, 42, 0, 20, 12, 18);
                    velocity(patch, 50);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "TABLA DAY",
                build: |patch| {
                    double(
                        patch,
                        Multisound::CongaHigh,
                        Multisound::Clave,
                        Octave::Up4,
                        0,
                        4,
                        0,
                    );
                    amp_env(patch, 0, 16, 0, 15);
                    vdf_env(patch, 92, 34, 0, 16, 10, 15);
                    velocity(patch, 60);
                    mono(patch);
                },
            },
            TakkaSpec {
                name: "TANPURA",
                build: |patch| {
                    double(
                        patch,
                        Multisound::Strings,
                        Multisound::KotoTrem,
                        Octave::Normal8,
                        7,
                        4,
                        0,
                    );
                    amp_env(patch, 58, 48, 94, 72);
                    vdf_env(patch, 62, 12, 52, 52, 86, 62);
                    vibrato(patch, 26, 45, 6);
                    vdf_mg(patch, 20, 40, 10);
                },
            },
            TakkaSpec {
                name: "RAVE PIANO",
                build: |patch| {
                    double(
                        patch,
                        Multisound::APiano,
                        Multisound::EPiano2,
                        Octave::Up4,
                        0,
                        5,
                        0,
                    );
                    amp_env(patch, 0, 34, 20, 26);
                    vdf_env(patch, 86, 68, 0, 30, 22, 24);
                    velocity(patch, 45);
                },
            },
            TakkaSpec {
                name: "SOLO PIANO",
                build: |patch| {
                    double(
                        patch,
                        Multisound::APiano,
                        Multisound::APiano,
                        Octave::Normal8,
                        0,
                        4,
                        0,
                    );
                    amp_env(patch, 0, 62, 65, 55);
                    vdf_env(patch, 74, 35, 0, 55, 45, 50);
                    velocity(patch, 35);
                },
            },
            TakkaSpec {
                name: "TRIP KEYS",
                build: |patch| {
                    double(
                        patch,
                        Multisound::EPiano1,
                        Multisound::EPiano2,
                        Octave::Down16,
                        0,
                        -9,
                        0,
                    );
                    amp_env(patch, 5, 58, 50, 55);
                    vdf_env(patch, 48, 28, 4, 52, 48, 50);
                    vibrato(patch, 28, 35, 5);
                    vdf_mg(patch, 20, 30, 14);
                },
            },
            TakkaSpec {
                name: "SOUL KEYS",
                build: |patch| {
                    single(patch, Multisound::EPiano1);
                    amp_env(patch, 4, 58, 55, 52);
                    vdf_env(patch, 62, 22, 4, 50, 50, 48);
                    vibrato(patch, 34, 28, 4);
                    velocity(patch, 38);
                },
            },
            TakkaSpec {
                name: "MOTOWN",
                build: |patch| {
                    single(patch, Multisound::APiano);
                    amp_env(patch, 0, 24, 8, 16);
                    vdf_env(patch, 94, 78, 0, 20, 15, 16);
                    velocity(patch, 55);
                },
            },
        ];
        assert_eq!(list.len(), CORGY_COUNT, "TakkaCorgy has CORGY_COUNT voices");
        list
    })
}

fn compile(spec: &TakkaSpec) -> CorgyPatch {
    let mut patch = default_patch();
    patch.set_program_name(spec.name);
    (spec.build)(&mut patch);
    patch
}

/// The first `TakkaCorgy` voice's name (`CORGY INIT`).
pub fn takka_first_name() -> &'static str {
    specs()[0].name
}

/// Every `TakkaCorgy` voice name, in bank order.
pub fn takka_names() -> Vec<&'static str> {
    specs().iter().map(|spec| spec.name).collect()
}

/// The spec for `name`, if it names a `TakkaCorgy` voice.
fn takka_spec(name: &str) -> Option<&'static TakkaSpec> {
    specs().iter().find(|spec| spec.name == name)
}

/// Compile one `TakkaCorgy` voice by name.
pub fn takka_voice(name: &str) -> Option<CorgyPatch> {
    takka_spec(name).map(compile)
}

/// Whether `name` names a `TakkaCorgy` voice.
pub fn is_takka(name: &str) -> bool {
    takka_spec(name).is_some()
}

/// The cached first `TakkaCorgy` voice (`CORGY INIT`).
pub fn takka_first() -> Arc<CorgyPatch> {
    static FIRST: OnceLock<Arc<CorgyPatch>> = OnceLock::new();
    Arc::clone(FIRST.get_or_init(|| Arc::new(compile(&specs()[0]))))
}
