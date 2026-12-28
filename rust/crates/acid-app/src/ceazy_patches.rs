//! The self-authored `TakkaCeazy` CEAZY starter bank.
//!
//! Every voice here is original data written for takka-acid; no SynthLib patch bytes and no
//! Casio ROM or factory bytes are copied. `RAVE ORGAN` is modelled on the CZ-101 preset #6
//! `ELEC. ORGAN` as a two-line detuned organ, written from scratch as original parameter data.
//! The ten community SynthLib banks live beside this starter in `ceazy_banks` and are documented
//! in `ceazy_banks/CREDITS.md`.

use std::sync::{Arc, OnceLock};

use acid_core::ceazy::{
    CeazyPatch, LineSelect, Modulation, PATCH_LEN, PackedCeazyVoice, Step, StepEnvelope,
    VibratoWave, Waveform,
};

/// The number of voices in the self-authored `TakkaCeazy` bank.
pub const CEAZY_COUNT: usize = 32;

/// One original `TakkaCeazy` voice definition: the CZ voice parameters plus its name.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CeazyVoiceSpec {
    pub name: &'static str,
    pub line_select: LineSelect,
    pub octave: i8,
    pub detune_down: bool,
    pub detune_octave: u8,
    pub detune_note: u8,
    pub detune_fine: u8,
    pub vibrato_wave: VibratoWave,
    pub vibrato_delay: u8,
    pub vibrato_rate: u8,
    pub vibrato_depth: u8,
    pub line1_wave: Waveform,
    pub line1_second: Option<Waveform>,
    pub modulation: Modulation,
    pub line2_wave: Waveform,
    pub line2_second: Option<Waveform>,
    pub line1_dca_key: u8,
    pub line1_dcw_key: u8,
    pub line2_dca_key: u8,
    pub line2_dcw_key: u8,
    pub line1_dca: StepEnvelope,
    pub line1_dcw: StepEnvelope,
    pub line1_dco: StepEnvelope,
    pub line2_dca: StepEnvelope,
    pub line2_dcw: StepEnvelope,
    pub line2_dco: StepEnvelope,
}

const fn step(rate: u8, level: u8) -> Step {
    Step {
        rate,
        level,
        falling: false,
        sustain: false,
    }
}

const fn fall(rate: u8, level: u8) -> Step {
    Step {
        rate,
        level,
        falling: true,
        sustain: false,
    }
}

const fn fall_hold(rate: u8, level: u8) -> Step {
    Step {
        rate,
        level,
        falling: true,
        sustain: true,
    }
}

const fn env(end_step: u8, steps: [Step; 8]) -> StepEnvelope {
    StepEnvelope { steps, end_step }
}

const REST: Step = fall(0, 0);

/// The full-open DCW envelope `CEAZY INIT` holds.
const OPEN: StepEnvelope = StepEnvelope {
    steps: [step(99, 99); 8],
    end_step: 8,
};

/// The `CEAZY INIT` DCA envelope: full level held at step 7, then step 8 falls to silence so
/// releasing the key retires the voice instead of droning.
const INIT_DCA: StepEnvelope = env(
    8,
    [
        step(99, 99),
        step(99, 99),
        step(99, 99),
        step(99, 99),
        step(99, 99),
        step(99, 99),
        Step {
            rate: 99,
            level: 99,
            falling: false,
            sustain: true,
        },
        fall(70, 0),
    ],
);

/// The flat DCO envelope `CEAZY INIT` holds at base pitch.
const FLAT: StepEnvelope = StepEnvelope {
    steps: [step(99, 0); 8],
    end_step: 8,
};

/// Fast attack, full sustain, then the given release rate.
const fn steady(release: u8) -> StepEnvelope {
    env(
        3,
        [
            step(99, 99),
            fall_hold(99, 99),
            fall(release, 0),
            REST,
            REST,
            REST,
            REST,
            REST,
        ],
    )
}

/// Slow attack to full level, full sustain, then the given release rate.
const fn swell(attack: u8, release: u8) -> StepEnvelope {
    env(
        3,
        [
            step(attack, 99),
            fall_hold(99, 99),
            fall(release, 0),
            REST,
            REST,
            REST,
            REST,
            REST,
        ],
    )
}

/// Attack, decay to a held sustain level, then release to zero.
const fn adsr(attack: u8, decay: u8, sustain: u8, release: u8) -> StepEnvelope {
    env(
        3,
        [
            step(attack, 99),
            fall_hold(decay, sustain),
            fall(release, 0),
            REST,
            REST,
            REST,
            REST,
            REST,
        ],
    )
}

/// Instant attack then a decay to a held level (used for DCW wave-shape settling).
const fn decay_to(decay: u8, level: u8) -> StepEnvelope {
    env(
        2,
        [
            step(99, 99),
            fall_hold(decay, level),
            REST,
            REST,
            REST,
            REST,
            REST,
            REST,
        ],
    )
}

/// A DCO pitch drop from `high` down to base pitch.
const fn dco_drop(high: u8, decay: u8) -> StepEnvelope {
    env(
        2,
        [
            step(99, high),
            fall_hold(decay, 0),
            REST,
            REST,
            REST,
            REST,
            REST,
            REST,
        ],
    )
}

/// The `CEAZY INIT` default, the base for every other voice's overrides.
const BASE: CeazyVoiceSpec = CeazyVoiceSpec {
    name: "CEAZY INIT",
    line_select: LineSelect::One,
    octave: 0,
    detune_down: false,
    detune_octave: 0,
    detune_note: 0,
    detune_fine: 0,
    vibrato_wave: VibratoWave::Triangle,
    vibrato_delay: 0,
    vibrato_rate: 0,
    vibrato_depth: 0,
    line1_wave: Waveform::Saw,
    line1_second: None,
    modulation: Modulation::Off,
    line2_wave: Waveform::Saw,
    line2_second: None,
    line1_dca_key: 0,
    line1_dcw_key: 0,
    line2_dca_key: 0,
    line2_dcw_key: 0,
    line1_dca: INIT_DCA,
    line1_dcw: OPEN,
    line1_dco: FLAT,
    line2_dca: INIT_DCA,
    line2_dcw: OPEN,
    line2_dco: FLAT,
};

/// The 32 self-authored `TakkaCeazy` voices, in bank order.
pub const TAKKA: [CeazyVoiceSpec; CEAZY_COUNT] = [
    BASE,
    CeazyVoiceSpec {
        name: "RAVE ORGAN",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 10,
        vibrato_delay: 20,
        vibrato_rate: 45,
        vibrato_depth: 12,
        line1_wave: Waveform::Square,
        line2_wave: Waveform::Square,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: steady(42),
        line1_dcw: steady(42),
        line2_dca: steady(42),
        line2_dcw: steady(42),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SUB BASS",
        octave: -1,
        line1_wave: Waveform::Square,
        line1_dca_key: 1,
        line1_dcw_key: 2,
        line1_dca: adsr(99, 55, 70, 50),
        line1_dcw: decay_to(60, 40),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "ACID BASS",
        octave: -1,
        line1_wave: Waveform::SawPulse,
        line1_dca_key: 2,
        line1_dcw_key: 3,
        line1_dca: adsr(99, 75, 35, 60),
        line1_dcw: decay_to(85, 15),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SLAP BASS",
        line1_wave: Waveform::Pulse,
        line1_second: Some(Waveform::Saw),
        line1_dca_key: 3,
        line1_dcw_key: 4,
        line1_dca: adsr(99, 45, 25, 40),
        line1_dcw: decay_to(90, 25),
        line1_dco: dco_drop(30, 95),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "WOB BASS",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 14,
        vibrato_rate: 60,
        vibrato_depth: 8,
        line1_wave: Waveform::Saw,
        modulation: Modulation::Ring,
        line2_wave: Waveform::Square,
        line1_dca_key: 2,
        line1_dcw_key: 3,
        line2_dca_key: 2,
        line2_dcw_key: 3,
        line1_dca: adsr(99, 60, 70, 55),
        line1_dcw: decay_to(50, 30),
        line2_dca: adsr(99, 60, 70, 55),
        line2_dcw: decay_to(50, 30),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "GRIT BASS",
        line_select: LineSelect::OnePlusTwo,
        detune_down: true,
        detune_fine: 5,
        line1_wave: Waveform::SawPulse,
        line2_wave: Waveform::Resonance3,
        line1_dca_key: 3,
        line1_dcw_key: 4,
        line2_dca_key: 3,
        line2_dcw_key: 4,
        line1_dca: adsr(99, 50, 55, 40),
        line1_dcw: decay_to(80, 20),
        line1_dco: dco_drop(24, 90),
        line2_dca: adsr(99, 50, 55, 40),
        line2_dcw: decay_to(80, 20),
        line2_dco: dco_drop(24, 90),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "PICK BASS",
        line1_wave: Waveform::Square,
        line1_second: Some(Waveform::Saw),
        line1_dca_key: 4,
        line1_dcw_key: 5,
        line1_dca: adsr(99, 35, 15, 35),
        line1_dcw: decay_to(88, 10),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "ORGAN CHORD",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 6,
        vibrato_delay: 15,
        vibrato_rate: 40,
        vibrato_depth: 10,
        line1_wave: Waveform::DoubleSine,
        line1_second: Some(Waveform::Square),
        line2_wave: Waveform::Square,
        line2_second: Some(Waveform::DoubleSine),
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: steady(55),
        line1_dcw: steady(55),
        line2_dca: steady(55),
        line2_dcw: steady(55),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "FULL ORGAN",
        line_select: LineSelect::OnePlusTwo,
        detune_down: true,
        detune_octave: 1,
        detune_fine: 8,
        vibrato_delay: 18,
        vibrato_rate: 42,
        vibrato_depth: 8,
        line1_wave: Waveform::Square,
        line1_second: Some(Waveform::DoubleSine),
        line2_wave: Waveform::DoubleSine,
        line2_second: Some(Waveform::Square),
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line1_dca: steady(65),
        line1_dcw: steady(65),
        line2_dca: steady(65),
        line2_dcw: steady(65),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SOFT ORGAN",
        vibrato_delay: 25,
        vibrato_rate: 35,
        vibrato_depth: 6,
        line1_wave: Waveform::DoubleSine,
        line1_dca_key: 1,
        line1_dcw_key: 1,
        line1_dca: adsr(72, 80, 85, 65),
        line1_dcw: steady(70),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "CHURCH ORGAN",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 4,
        vibrato_delay: 30,
        vibrato_rate: 30,
        vibrato_depth: 5,
        line1_wave: Waveform::DoubleSine,
        line1_second: Some(Waveform::Square),
        line2_wave: Waveform::DoubleSine,
        line1_dca_key: 1,
        line1_dcw_key: 1,
        line2_dca_key: 1,
        line2_dcw_key: 1,
        line1_dca: swell(68, 75),
        line1_dcw: steady(75),
        line2_dca: swell(68, 75),
        line2_dcw: steady(75),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "ELEC PIANO",
        line1_wave: Waveform::DoubleSine,
        line1_dca_key: 4,
        line1_dcw_key: 5,
        line1_dca: adsr(99, 55, 25, 55),
        line1_dcw: decay_to(70, 30),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "GLASS EP",
        line_select: LineSelect::OnePlusTwo,
        detune_fine: 7,
        vibrato_delay: 20,
        vibrato_rate: 38,
        vibrato_depth: 6,
        line1_wave: Waveform::DoubleSine,
        line2_wave: Waveform::Square,
        line2_second: Some(Waveform::Square),
        line1_dca_key: 4,
        line1_dcw_key: 5,
        line2_dca_key: 4,
        line2_dcw_key: 5,
        line1_dca: adsr(99, 60, 30, 65),
        line1_dcw: decay_to(75, 35),
        line2_dca: adsr(99, 60, 30, 65),
        line2_dcw: decay_to(75, 35),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "PHASE KEYS",
        line_select: LineSelect::Two,
        line2_wave: Waveform::SawPulse,
        line2_second: Some(Waveform::Saw),
        line1_dca_key: 3,
        line1_dcw_key: 4,
        line2_dca_key: 3,
        line2_dcw_key: 4,
        line1_dca: adsr(99, 50, 40, 55),
        line1_dcw: decay_to(80, 45),
        line2_dca: adsr(99, 50, 40, 55),
        line2_dcw: decay_to(80, 45),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "CLAV KEYS",
        line1_wave: Waveform::Pulse,
        line1_second: Some(Waveform::Saw),
        line1_dca_key: 5,
        line1_dcw_key: 4,
        line1_dca: adsr(99, 40, 20, 35),
        line1_dcw: decay_to(92, 20),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "BRIGHT BELL",
        octave: 1,
        vibrato_delay: 5,
        vibrato_rate: 44,
        vibrato_depth: 6,
        line1_wave: Waveform::Saw,
        line1_second: Some(Waveform::Square),
        line1_dca_key: 4,
        line1_dcw_key: 5,
        line1_dca: adsr(99, 30, 10, 70),
        line1_dcw: decay_to(85, 20),
        line1_dco: dco_drop(18, 95),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "TUBULAR",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 3,
        vibrato_rate: 30,
        vibrato_depth: 4,
        line1_wave: Waveform::Square,
        line1_second: Some(Waveform::DoubleSine),
        line2_wave: Waveform::DoubleSine,
        line1_dca_key: 3,
        line1_dcw_key: 4,
        line2_dca_key: 3,
        line2_dcw_key: 4,
        line1_dca: adsr(99, 45, 20, 80),
        line1_dcw: decay_to(60, 30),
        line2_dca: adsr(99, 45, 20, 80),
        line2_dcw: decay_to(60, 30),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "CELESTE",
        detune_fine: 2,
        vibrato_delay: 10,
        vibrato_rate: 42,
        vibrato_depth: 8,
        line1_wave: Waveform::DoubleSine,
        line1_second: Some(Waveform::Square),
        line1_dca_key: 4,
        line1_dcw_key: 4,
        line1_dca: adsr(99, 45, 0, 65),
        line1_dcw: decay_to(65, 25),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "VIBES",
        vibrato_rate: 50,
        vibrato_depth: 18,
        line1_wave: Waveform::DoubleSine,
        line1_dca_key: 3,
        line1_dcw_key: 3,
        line1_dca: adsr(99, 45, 15, 70),
        line1_dcw: decay_to(70, 40),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "WARM PAD",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 12,
        vibrato_delay: 35,
        vibrato_rate: 32,
        vibrato_depth: 5,
        line1_wave: Waveform::Saw,
        line2_wave: Waveform::Saw,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: swell(68, 78),
        line1_dcw: swell(68, 78),
        line2_dca: swell(68, 78),
        line2_dcw: swell(68, 78),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "STRING PAD",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 15,
        vibrato_delay: 40,
        vibrato_rate: 34,
        vibrato_depth: 4,
        line1_wave: Waveform::SawPulse,
        line2_wave: Waveform::Saw,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: swell(65, 82),
        line1_dcw: swell(70, 82),
        line2_dca: swell(65, 82),
        line2_dcw: swell(70, 82),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "GLASS PAD",
        line_select: LineSelect::OnePlusTwo,
        detune_fine: 9,
        vibrato_delay: 30,
        vibrato_rate: 36,
        vibrato_depth: 6,
        line1_wave: Waveform::DoubleSine,
        line2_wave: Waveform::Square,
        line2_second: Some(Waveform::DoubleSine),
        line1_dca_key: 3,
        line1_dcw_key: 3,
        line2_dca_key: 3,
        line2_dcw_key: 3,
        line1_dca: swell(70, 85),
        line1_dcw: swell(72, 85),
        line2_dca: swell(70, 85),
        line2_dcw: swell(72, 85),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SWEEP PAD",
        vibrato_delay: 40,
        vibrato_rate: 28,
        vibrato_depth: 4,
        line1_wave: Waveform::Resonance1,
        line1_dca_key: 2,
        line1_dcw_key: 3,
        line1_dca: swell(66, 80),
        line1_dcw: swell(55, 80),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "CHOIR PAD",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 5,
        vibrato_delay: 25,
        vibrato_rate: 38,
        vibrato_depth: 12,
        line1_wave: Waveform::DoubleSine,
        line2_wave: Waveform::DoubleSine,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: swell(64, 76),
        line1_dcw: swell(74, 76),
        line2_dca: swell(64, 76),
        line2_dcw: swell(74, 76),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SOLO LEAD",
        vibrato_wave: VibratoWave::Square,
        vibrato_delay: 25,
        vibrato_rate: 48,
        vibrato_depth: 18,
        line1_wave: Waveform::Saw,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line1_dca: adsr(99, 60, 75, 50),
        line1_dcw: decay_to(55, 55),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SQUARE LEAD",
        vibrato_wave: VibratoWave::SawUp,
        vibrato_delay: 20,
        vibrato_rate: 50,
        vibrato_depth: 12,
        line1_wave: Waveform::Square,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line1_dca: adsr(99, 62, 70, 48),
        line1_dcw: decay_to(60, 45),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "SAW LEAD",
        octave: 1,
        vibrato_delay: 18,
        vibrato_rate: 46,
        vibrato_depth: 14,
        line1_wave: Waveform::SawPulse,
        line1_second: Some(Waveform::Saw),
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line1_dca: adsr(99, 58, 78, 46),
        line1_dcw: decay_to(70, 50),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "FLUTE LEAD",
        vibrato_wave: VibratoWave::SawDown,
        vibrato_delay: 30,
        vibrato_rate: 44,
        vibrato_depth: 22,
        line1_wave: Waveform::Square,
        line1_dca_key: 3,
        line1_dcw_key: 3,
        line1_dca: adsr(85, 70, 80, 60),
        line1_dcw: decay_to(45, 55),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "VIBE LEAD",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 6,
        vibrato_delay: 12,
        vibrato_rate: 52,
        vibrato_depth: 20,
        line1_wave: Waveform::Saw,
        line2_wave: Waveform::Square,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: adsr(99, 55, 72, 52),
        line1_dcw: decay_to(65, 50),
        line2_dca: adsr(99, 55, 72, 52),
        line2_dcw: decay_to(65, 50),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "LASER FX",
        vibrato_rate: 60,
        vibrato_depth: 15,
        line1_wave: Waveform::Resonance2,
        line1_second: Some(Waveform::Saw),
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line1_dca: adsr(99, 40, 5, 60),
        line1_dcw: decay_to(70, 20),
        line1_dco: dco_drop(80, 70),
        ..BASE
    },
    CeazyVoiceSpec {
        name: "NOISE FX",
        line_select: LineSelect::OnePlusOne,
        detune_fine: 7,
        vibrato_rate: 65,
        vibrato_depth: 30,
        line1_wave: Waveform::Saw,
        modulation: Modulation::Noise,
        line2_wave: Waveform::Pulse,
        line1_dca_key: 2,
        line1_dcw_key: 2,
        line2_dca_key: 2,
        line2_dcw_key: 2,
        line1_dca: adsr(99, 50, 20, 65),
        line1_dcw: decay_to(80, 30),
        line2_dca: adsr(99, 50, 20, 65),
        line2_dcw: decay_to(80, 30),
        ..BASE
    },
];

/// Compile one `TakkaCeazy` voice definition into a playable [`CeazyPatch`].
fn compile(spec: &CeazyVoiceSpec) -> CeazyPatch {
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
    patch.name = spec.name.to_string();
    patch.set_line_select(spec.line_select);
    patch.set_octave(spec.octave);
    patch.set_detune_down(spec.detune_down);
    patch.set_detune_fine(spec.detune_fine);
    patch.set_detune_octave(spec.detune_octave);
    patch.set_detune_note(spec.detune_note);
    patch.set_vibrato_wave(spec.vibrato_wave);
    patch.set_vibrato_delay(spec.vibrato_delay);
    patch.set_vibrato_rate(spec.vibrato_rate);
    patch.set_vibrato_depth(spec.vibrato_depth);
    patch.set_line1_first_wave(spec.line1_wave);
    patch.set_line1_second_wave(spec.line1_second);
    patch.set_line1_modulation(spec.modulation);
    patch.set_line2_first_wave(spec.line2_wave);
    patch.set_line2_second_wave(spec.line2_second);
    patch.set_line1_dca_key_follow(spec.line1_dca_key);
    patch.set_line1_dcw_key_follow(spec.line1_dcw_key);
    patch.set_line2_dca_key_follow(spec.line2_dca_key);
    patch.set_line2_dcw_key_follow(spec.line2_dcw_key);
    patch.set_line1_dca_envelope(&spec.line1_dca);
    patch.set_line1_dcw_envelope(&spec.line1_dcw);
    patch.set_line1_dco_envelope(&spec.line1_dco);
    patch.set_line2_dca_envelope(&spec.line2_dca);
    patch.set_line2_dcw_envelope(&spec.line2_dcw);
    patch.set_line2_dco_envelope(&spec.line2_dco);
    patch
}

/// The first `TakkaCeazy` voice's name (`CEAZY INIT`).
pub fn takka_first_name() -> &'static str {
    TAKKA[0].name
}

/// Every `TakkaCeazy` voice name, in bank order.
pub fn takka_names() -> Vec<&'static str> {
    TAKKA.iter().map(|spec| spec.name).collect()
}

/// The spec for `name`, if it names a `TakkaCeazy` voice.
fn takka_spec(name: &str) -> Option<&'static CeazyVoiceSpec> {
    TAKKA.iter().find(|spec| spec.name == name)
}

/// Compile one `TakkaCeazy` voice by name.
pub fn takka_voice(name: &str) -> Option<CeazyPatch> {
    takka_spec(name).map(compile)
}

/// Whether `name` names a `TakkaCeazy` voice.
pub fn is_takka(name: &str) -> bool {
    takka_spec(name).is_some()
}

/// The cached first `TakkaCeazy` voice (`CEAZY INIT`).
pub fn takka_first() -> Arc<CeazyPatch> {
    static FIRST: OnceLock<Arc<CeazyPatch>> = OnceLock::new();
    Arc::clone(FIRST.get_or_init(|| Arc::new(compile(&TAKKA[0]))))
}
