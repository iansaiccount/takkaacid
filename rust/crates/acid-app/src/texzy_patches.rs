//! The self-authored `TakkaTexzy` TEXZY starter bank.
//!
//! Every voice here is original data written for takka-acid. No CC0/PD 4-op bank exists, so no
//! external bank ships in the starter slot; the bundled Yamaha factory bank lives beside this
//! catalogue in `texzy_banks` and community banks stay import-only through `IMPORT SYSEX`.

use std::sync::{Arc, OnceLock};

use acid_core::texzy::{TexzyOperator, TexzyPatch, TexzyWave};

/// The number of voices in the self-authored `TakkaTexzy` bank.
pub const TEXZY_COUNT: usize = 32;

/// One original `TakkaTexzy` voice definition: the TEXZY's common parameters plus its four
/// operators, in wire order `[OP4, OP2, OP3, OP1]`, and its name.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TexzyVoiceSpec {
    pub name: &'static str,
    pub algorithm: u8,
    pub feedback: u8,
    pub lfo_speed: u8,
    pub lfo_delay: u8,
    pub lfo_pmd: u8,
    pub lfo_amd: u8,
    pub lfo_sync: bool,
    pub lfo_waveform: u8,
    pub pitch_mod_sensitivity: u8,
    pub transpose: u8,
    pub reverb_rate: u8,
    /// `[OP4, OP2, OP3, OP1]`, the same wire order as [`TexzyPatch::operators`].
    pub operators: [TexzyOperator; 4],
}

/// A ratio-mode operator recipe; the remaining operator fields (level scaling, rate scaling,
/// EG bias and AM sensitivity) are left at zero.
#[allow(clippy::too_many_arguments)]
const fn op(
    waveform: TexzyWave,
    ratio_coarse: u8,
    freq_fine: u8,
    output_level: u8,
    detune: u8,
    eg_rates: [u8; 4],
    eg_level: u8,
    eg_shift: u8,
) -> TexzyOperator {
    TexzyOperator {
        waveform,
        fixed: false,
        fixed_range: 0,
        freq_fine,
        ratio_coarse,
        detune,
        eg_rates,
        eg_level,
        level_scaling: 0,
        rate_scaling: 0,
        amp_mod_sensitivity: 0,
        eg_bias_sensitivity: 0,
        key_velocity_sensitivity: 0,
        output_level,
        eg_shift,
    }
}

/// A fixed-frequency operator recipe, for the inharmonic partials of the percussion voices.
const fn fixed_op(
    waveform: TexzyWave,
    ratio_coarse: u8,
    freq_fine: u8,
    fixed_range: u8,
    output_level: u8,
    eg_rates: [u8; 4],
    eg_level: u8,
) -> TexzyOperator {
    TexzyOperator {
        waveform,
        fixed: true,
        fixed_range,
        freq_fine,
        ratio_coarse,
        detune: 3,
        eg_rates,
        eg_level,
        level_scaling: 0,
        rate_scaling: 0,
        amp_mod_sensitivity: 0,
        eg_bias_sensitivity: 0,
        key_velocity_sensitivity: 0,
        output_level,
        eg_shift: 0,
    }
}

/// Let the LFO's amplitude modulation reach this operator (tremolo).
const fn am(mut op: TexzyOperator) -> TexzyOperator {
    op.amp_mod_sensitivity = 1;
    op
}

/// The 32 self-authored `TakkaTexzy` voices, in bank order.
pub const TEXZY_VOICES: [TexzyVoiceSpec; TEXZY_COUNT] = [
    TexzyVoiceSpec {
        name: "TEXZY INIT",
        algorithm: 0,
        feedback: 0,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 31, 0, 15], 15, 0), // OP4
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 31, 0, 15], 15, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 31, 0, 15], 15, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 31, 0, 15], 15, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "LATE BASS",
        algorithm: 0,
        feedback: 5,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 82, 3, [31, 24, 18, 10], 12, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 70, 3, [30, 22, 14, 8], 10, 0),  // OP2
            op(TexzyWave::Odd, 4, 0, 68, 3, [31, 26, 16, 8], 8, 0),    // OP3
            op(TexzyWave::Sine, 4, 0, 96, 3, [31, 16, 6, 8], 14, 0),   // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "DUB BASS",
        algorithm: 4,
        feedback: 2,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 64, 3, [28, 20, 12, 8], 10, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 60, 3, [26, 18, 10, 8], 8, 0),  // OP2
            op(TexzyWave::Sine, 4, 0, 94, 3, [22, 16, 4, 8], 14, 0),  // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [24, 14, 4, 8], 15, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "PICK BASS",
        algorithm: 1,
        feedback: 4,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 76, 3, [31, 28, 20, 10], 10, 0), // OP4
            op(TexzyWave::Sine, 4, 0, 72, 3, [31, 27, 18, 8], 8, 0),   // OP2
            op(TexzyWave::Odd, 10, 0, 66, 2, [31, 28, 18, 8], 8, 0),   // OP3
            op(TexzyWave::Sine, 4, 0, 96, 3, [31, 24, 12, 8], 14, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "SUB BASS",
        algorithm: 7,
        feedback: 0,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 52, 3, [30, 24, 8, 8], 12, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 86, 3, [26, 14, 4, 8], 15, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 92, 3, [24, 12, 4, 8], 15, 0), // OP3
            op(TexzyWave::Sine, 0, 0, 88, 3, [24, 12, 4, 8], 15, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "GRIT BASS",
        algorithm: 0,
        feedback: 7,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(
                TexzyWave::Partials2357,
                4,
                0,
                86,
                3,
                [31, 22, 16, 10],
                10,
                0,
            ), // OP4
            op(TexzyWave::Odd, 8, 0, 76, 3, [31, 24, 14, 8], 10, 0), // OP2
            op(
                TexzyWave::Partials235678,
                4,
                0,
                70,
                3,
                [31, 26, 16, 8],
                8,
                0,
            ), // OP3
            op(TexzyWave::Odd, 4, 0, 98, 3, [31, 18, 8, 8], 12, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "GLASS EP",
        algorithm: 4,
        feedback: 3,
        lfo_speed: 40,
        lfo_delay: 24,
        lfo_pmd: 0,
        lfo_amd: 22,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 70, 3, [31, 26, 20, 12], 10, 0), // OP4
            op(TexzyWave::Sine, 4, 0, 74, 3, [31, 22, 16, 10], 12, 0), // OP2
            op(TexzyWave::Sine, 13, 0, 84, 3, [28, 22, 8, 10], 13, 0), // OP3
            am(op(TexzyWave::Sine, 4, 0, 92, 3, [31, 20, 8, 10], 14, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "TINE KEYS",
        algorithm: 0,
        feedback: 4,
        lfo_speed: 38,
        lfo_delay: 20,
        lfo_pmd: 0,
        lfo_amd: 18,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 78, 3, [31, 24, 18, 10], 11, 0), // OP4
            op(TexzyWave::Sine, 10, 0, 70, 3, [31, 22, 16, 10], 9, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 68, 3, [31, 20, 12, 8], 9, 0),   // OP3
            am(op(TexzyWave::Sine, 4, 0, 94, 3, [31, 18, 10, 10], 13, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "DIGI EP",
        algorithm: 1,
        feedback: 2,
        lfo_speed: 38,
        lfo_delay: 26,
        lfo_pmd: 0,
        lfo_amd: 14,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 72, 3, [31, 25, 18, 12], 10, 0), // OP4
            op(TexzyWave::Even, 8, 0, 66, 3, [31, 24, 16, 10], 10, 0), // OP2
            op(TexzyWave::Sine, 13, 0, 64, 3, [30, 22, 14, 8], 8, 0), // OP3
            am(op(TexzyWave::Odd, 4, 0, 90, 3, [31, 20, 10, 10], 13, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "GRIT KEYS",
        algorithm: 2,
        feedback: 6,
        lfo_speed: 36,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(
                TexzyWave::Partials2357Strong,
                4,
                0,
                80,
                3,
                [31, 24, 16, 10],
                10,
                0,
            ), // OP4
            op(TexzyWave::Odd, 4, 0, 74, 3, [31, 22, 14, 8], 10, 0), // OP2
            op(
                TexzyWave::Partials235678,
                8,
                0,
                66,
                3,
                [31, 26, 16, 8],
                8,
                0,
            ), // OP3
            op(TexzyWave::Partials2357, 4, 0, 92, 3, [31, 18, 8, 8], 13, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "CLAV KEYS",
        algorithm: 3,
        feedback: 3,
        lfo_speed: 40,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 8, 0, 74, 3, [31, 28, 22, 12], 9, 0), // OP4
            op(TexzyWave::Odd, 4, 0, 76, 3, [31, 27, 20, 10], 10, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 66, 3, [31, 26, 18, 10], 8, 0), // OP3
            op(
                TexzyWave::Partials2357,
                4,
                0,
                94,
                3,
                [31, 26, 16, 10],
                12,
                0,
            ), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "FM HARP",
        algorithm: 5,
        feedback: 2,
        lfo_speed: 36,
        lfo_delay: 20,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 72, 3, [31, 26, 20, 12], 9, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 86, 3, [30, 22, 8, 10], 14, 0), // OP2
            op(TexzyWave::Sine, 13, 0, 78, 3, [28, 24, 10, 10], 12, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 92, 3, [31, 20, 6, 10], 14, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "DIGI PLUCK",
        algorithm: 0,
        feedback: 4,
        lfo_speed: 40,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 80, 3, [31, 26, 20, 10], 8, 0), // OP4
            op(TexzyWave::Partials2357, 8, 0, 72, 3, [31, 24, 16, 8], 8, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 64, 3, [31, 24, 14, 8], 8, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 96, 3, [31, 26, 18, 12], 14, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "BELL PLUCK",
        algorithm: 4,
        feedback: 3,
        lfo_speed: 38,
        lfo_delay: 16,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 13, 0, 70, 3, [31, 26, 20, 12], 10, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 66, 3, [31, 24, 18, 10], 10, 0),  // OP2
            op(TexzyWave::Sine, 10, 0, 82, 3, [31, 24, 12, 10], 12, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 22, 8, 10], 14, 0),   // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "GLASS BELL",
        algorithm: 5,
        feedback: 1,
        lfo_speed: 36,
        lfo_delay: 12,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(
                TexzyWave::Partials3457811,
                8,
                0,
                64,
                3,
                [31, 28, 22, 14],
                8,
                0,
            ), // OP4
            op(TexzyWave::Sine, 8, 0, 84, 3, [30, 24, 10, 12], 12, 0), // OP2
            op(TexzyWave::Sine, 10, 0, 80, 3, [28, 22, 8, 12], 12, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 22, 6, 12], 14, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "KOTO FM",
        algorithm: 3,
        feedback: 5,
        lfo_speed: 42,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 8, 0, 78, 3, [31, 29, 24, 14], 8, 0), // OP4
            op(
                TexzyWave::Partials2357,
                4,
                0,
                74,
                3,
                [31, 28, 20, 12],
                10,
                0,
            ), // OP2
            op(TexzyWave::Sine, 8, 0, 64, 3, [31, 27, 18, 10], 8, 0), // OP3
            op(TexzyWave::Odd, 4, 0, 94, 3, [31, 28, 20, 12], 13, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "SYN KOTO",
        algorithm: 5,
        feedback: 3,
        lfo_speed: 42,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Partials2357, 4, 0, 70, 2, [31, 27, 20, 12], 8, 0), // OP4
            op(TexzyWave::Sine, 8, 3, 84, 4, [30, 24, 12, 12], 12, 0),        // OP2
            op(TexzyWave::Sine, 10, 0, 78, 2, [30, 24, 12, 12], 12, 0),       // OP3
            op(TexzyWave::Odd, 4, 0, 92, 4, [31, 26, 14, 12], 13, 0),         // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "DIGI LEAD",
        algorithm: 0,
        feedback: 4,
        lfo_speed: 44,
        lfo_delay: 22,
        lfo_pmd: 18,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 1,
        pitch_mod_sensitivity: 4,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 80, 3, [31, 22, 14, 8], 10, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 72, 3, [31, 20, 12, 8], 10, 0), // OP2
            op(TexzyWave::Partials2357, 4, 0, 68, 3, [31, 20, 12, 8], 8, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 94, 3, [30, 16, 6, 8], 14, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "LATE LEAD",
        algorithm: 1,
        feedback: 5,
        lfo_speed: 40,
        lfo_delay: 18,
        lfo_pmd: 14,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 3,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 78, 3, [31, 20, 10, 8], 12, 0), // OP4
            op(TexzyWave::Odd, 8, 0, 74, 3, [31, 22, 12, 8], 10, 0),  // OP2
            op(TexzyWave::Sine, 4, 0, 68, 3, [30, 20, 12, 8], 10, 0), // OP3
            op(TexzyWave::Odd, 4, 0, 92, 3, [28, 16, 6, 8], 14, 0),   // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "SOFT LEAD",
        algorithm: 2,
        feedback: 2,
        lfo_speed: 38,
        lfo_delay: 30,
        lfo_pmd: 12,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 3,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 60, 3, [28, 18, 10, 8], 12, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 56, 3, [26, 16, 8, 8], 10, 0),  // OP2
            op(TexzyWave::Sine, 4, 0, 54, 3, [26, 16, 8, 8], 10, 0),  // OP3
            op(TexzyWave::Sine, 4, 0, 94, 3, [24, 12, 4, 8], 15, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "HARD LEAD",
        algorithm: 3,
        feedback: 6,
        lfo_speed: 50,
        lfo_delay: 10,
        lfo_pmd: 20,
        lfo_amd: 0,
        lfo_sync: true,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 5,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Partials2357, 8, 0, 84, 3, [31, 20, 12, 8], 11, 0), // OP4
            op(TexzyWave::Odd, 4, 0, 80, 3, [31, 22, 12, 8], 10, 0),          // OP2
            op(
                TexzyWave::Partials235678,
                4,
                0,
                70,
                3,
                [31, 24, 14, 8],
                9,
                0,
            ), // OP3
            op(TexzyWave::Partials2357, 4, 0, 96, 3, [31, 16, 6, 8], 14, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "WIRE LEAD",
        algorithm: 5,
        feedback: 4,
        lfo_speed: 42,
        lfo_delay: 16,
        lfo_pmd: 16,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 1,
        pitch_mod_sensitivity: 4,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 8, 0, 74, 3, [31, 24, 16, 8], 10, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 82, 3, [30, 18, 8, 8], 13, 0), // OP2
            op(TexzyWave::Sine, 13, 0, 76, 3, [28, 20, 10, 8], 12, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [30, 16, 6, 8], 14, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "VIBE LEAD",
        algorithm: 6,
        feedback: 2,
        lfo_speed: 46,
        lfo_delay: 6,
        lfo_pmd: 30,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 1,
        pitch_mod_sensitivity: 5,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 68, 3, [31, 22, 14, 8], 10, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 80, 3, [28, 16, 6, 8], 14, 0),  // OP2
            op(TexzyWave::Sine, 4, 0, 86, 3, [26, 14, 4, 8], 15, 0),  // OP3
            op(TexzyWave::Sine, 4, 0, 88, 3, [28, 14, 4, 8], 15, 0),  // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "FAT LEAD",
        algorithm: 7,
        feedback: 3,
        lfo_speed: 36,
        lfo_delay: 24,
        lfo_pmd: 10,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 3,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 84, 3, [28, 14, 4, 8], 15, 0), // OP4
            op(TexzyWave::Odd, 4, 0, 82, 3, [28, 14, 4, 8], 15, 0), // OP2
            op(TexzyWave::Sine, 8, 0, 74, 3, [26, 16, 6, 8], 14, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 88, 3, [28, 12, 4, 8], 15, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "HORN FM",
        algorithm: 0,
        feedback: 2,
        lfo_speed: 32,
        lfo_delay: 20,
        lfo_pmd: 6,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 74, 3, [18, 22, 8, 8], 13, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 68, 3, [20, 20, 8, 8], 12, 0), // OP2
            op(TexzyWave::Odd, 4, 0, 64, 3, [18, 18, 8, 8], 12, 0),  // OP3
            op(TexzyWave::Sine, 4, 0, 90, 3, [14, 14, 4, 8], 15, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "DIGI BRASS",
        algorithm: 1,
        feedback: 4,
        lfo_speed: 34,
        lfo_delay: 14,
        lfo_pmd: 8,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 78, 3, [14, 24, 8, 8], 12, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 74, 3, [16, 22, 8, 8], 12, 0), // OP2
            op(TexzyWave::Partials2357, 4, 0, 68, 3, [16, 22, 8, 8], 11, 0), // OP3
            op(TexzyWave::Sine, 4, 0, 92, 3, [12, 16, 4, 8], 15, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "FM CHOIR",
        algorithm: 4,
        feedback: 1,
        lfo_speed: 28,
        lfo_delay: 42,
        lfo_pmd: 6,
        lfo_amd: 24,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 4, 0, 58, 3, [20, 18, 4, 12], 13, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 54, 3, [18, 16, 4, 12], 12, 0), // OP2
            am(op(TexzyWave::Sine, 4, 0, 84, 4, [22, 14, 2, 12], 14, 0)), // OP3
            am(op(TexzyWave::Sine, 4, 0, 86, 2, [22, 14, 2, 12], 14, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "AIR PAD",
        algorithm: 5,
        feedback: 1,
        lfo_speed: 24,
        lfo_delay: 50,
        lfo_pmd: 8,
        lfo_amd: 16,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Odd, 4, 0, 56, 3, [14, 16, 2, 14], 13, 0), // OP4
            am(op(TexzyWave::Sine, 8, 0, 80, 4, [18, 12, 2, 14], 14, 0)), // OP2
            am(op(TexzyWave::Odd, 4, 0, 76, 2, [16, 12, 2, 14], 14, 0)), // OP3
            am(op(TexzyWave::Sine, 4, 0, 86, 3, [16, 12, 2, 14], 15, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "GLASS PAD",
        algorithm: 6,
        feedback: 2,
        lfo_speed: 22,
        lfo_delay: 46,
        lfo_pmd: 10,
        lfo_amd: 18,
        lfo_sync: false,
        lfo_waveform: 1,
        pitch_mod_sensitivity: 2,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 60, 3, [12, 16, 2, 14], 13, 0), // OP4
            am(op(TexzyWave::Sine, 8, 0, 78, 4, [16, 12, 2, 14], 14, 0)), // OP2
            am(op(
                TexzyWave::Partials2357,
                4,
                0,
                80,
                2,
                [14, 12, 2, 14],
                14,
                0,
            )), // OP3
            am(op(TexzyWave::Sine, 4, 0, 86, 3, [14, 10, 2, 14], 15, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "SPACE PAD",
        algorithm: 3,
        feedback: 3,
        lfo_speed: 18,
        lfo_delay: 60,
        lfo_pmd: 14,
        lfo_amd: 20,
        lfo_sync: false,
        lfo_waveform: 3,
        pitch_mod_sensitivity: 3,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(
                TexzyWave::Partials34578,
                4,
                0,
                62,
                3,
                [10, 14, 2, 14],
                13,
                0,
            ), // OP4
            op(TexzyWave::Sine, 8, 0, 66, 3, [12, 12, 2, 14], 13, 0), // OP2
            op(TexzyWave::Odd, 4, 0, 70, 4, [12, 12, 2, 14], 14, 0),  // OP3
            am(op(TexzyWave::Sine, 4, 0, 86, 2, [12, 10, 2, 14], 15, 0)), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "FM TOM",
        algorithm: 6,
        feedback: 4,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            op(TexzyWave::Sine, 8, 0, 56, 3, [31, 31, 26, 12], 8, 0), // OP4
            op(TexzyWave::Sine, 8, 0, 84, 3, [31, 30, 24, 12], 10, 0), // OP2
            op(TexzyWave::Sine, 4, 0, 90, 3, [31, 30, 24, 12], 11, 0), // OP3
            op(TexzyWave::Sine, 0, 0, 84, 3, [31, 30, 24, 12], 10, 0), // OP1
        ],
    },
    TexzyVoiceSpec {
        name: "METAL HAT",
        algorithm: 7,
        feedback: 6,
        lfo_speed: 35,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 2,
        pitch_mod_sensitivity: 0,
        transpose: 24,
        reverb_rate: 0,
        operators: [
            fixed_op(TexzyWave::Partials2357, 32, 7, 5, 82, [31, 31, 28, 12], 6), // OP4
            fixed_op(TexzyWave::Partials34578, 36, 3, 5, 80, [31, 31, 28, 12], 7), // OP2
            fixed_op(
                TexzyWave::Partials235678,
                40,
                11,
                4,
                78,
                [31, 31, 28, 12],
                6,
            ), // OP3
            fixed_op(TexzyWave::Sine, 44, 1, 3, 76, [31, 31, 28, 12], 8),         // OP1
        ],
    },
];

impl TexzyVoiceSpec {
    /// Compile this authoring spec into a playable [`TexzyPatch`].
    pub fn to_patch(&self) -> TexzyPatch {
        TexzyPatch {
            name: self.name.to_string(),
            operators: self.operators,
            algorithm: self.algorithm & 7,
            feedback: self.feedback & 7,
            lfo_speed: self.lfo_speed & 0x7f,
            lfo_delay: self.lfo_delay & 0x7f,
            lfo_pmd: self.lfo_pmd & 0x7f,
            lfo_amd: self.lfo_amd & 0x7f,
            lfo_sync: self.lfo_sync,
            lfo_waveform: self.lfo_waveform & 3,
            pitch_mod_sensitivity: self.pitch_mod_sensitivity & 7,
            transpose: self.transpose & 0x3f,
            reverb_rate: self.reverb_rate & 7,
        }
    }
}

/// The first `TakkaTexzy` voice's name (`TEXZY INIT`).
pub fn takka_first_name() -> &'static str {
    TEXZY_VOICES[0].name
}

/// Every `TakkaTexzy` voice name, in bank order.
pub fn takka_names() -> Vec<&'static str> {
    TEXZY_VOICES.iter().map(|spec| spec.name).collect()
}

/// The spec for `name`, if it names a `TakkaTexzy` voice.
fn takka_spec(name: &str) -> Option<&'static TexzyVoiceSpec> {
    TEXZY_VOICES.iter().find(|spec| spec.name == name)
}

/// Compile one `TakkaTexzy` voice by name.
pub fn takka_voice(name: &str) -> Option<TexzyPatch> {
    takka_spec(name).map(TexzyVoiceSpec::to_patch)
}

/// Whether `name` names a `TakkaTexzy` voice.
pub fn is_takka(name: &str) -> bool {
    takka_spec(name).is_some()
}

/// The cached first `TakkaTexzy` voice (`TEXZY INIT`).
pub fn takka_first() -> Arc<TexzyPatch> {
    static FIRST: OnceLock<Arc<TexzyPatch>> = OnceLock::new();
    Arc::clone(FIRST.get_or_init(|| Arc::new(TEXZY_VOICES[0].to_patch())))
}
