//! The self-authored DX7-format FM factory bank.
//!
//! Every voice here is original data written for takka-acid. None of the
//! voice parameters are copied from Yamaha/Dexed/community banks or from the
//! M-VAVE FM-1 factory bank; see `acid-core/NOTICE` for the engine provenance.

use std::sync::{Arc, OnceLock};

use acid_core::fm::{FmPatch, Operator};

/// The number of factory voices.
pub const FACTORY_COUNT: usize = 32;

/// Compact operator recipe compiled into one DX7 [`Operator`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OpSpec {
    pub coarse: u8,
    pub fine: u8,
    pub output_level: u8,
    pub osc_mode: u8,
    pub detune: u8,
    pub rate: u8,
    pub amp: u8,
    pub key_velocity: u8,
}

/// One original factory voice definition.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VoiceSpec {
    pub name: &'static str,
    pub algorithm: u8,
    pub feedback: u8,
    pub lfo_speed: u8,
    pub lfo_delay: u8,
    pub lfo_pmd: u8,
    pub lfo_amd: u8,
    pub lfo_waveform: u8,
    pub lfo_sync: bool,
    pub pitch_mod_sensitivity: u8,
    pub pitch_levels: [u8; 4],
    pub operators: [OpSpec; 6],
}

#[allow(clippy::too_many_arguments)]
const fn op(
    coarse: u8,
    fine: u8,
    output_level: u8,
    osc_mode: u8,
    detune: u8,
    rate: u8,
    amp: u8,
    key_velocity: u8,
) -> OpSpec {
    OpSpec {
        coarse,
        fine,
        output_level,
        osc_mode,
        detune,
        rate,
        amp,
        key_velocity,
    }
}

const FACTORY: [VoiceSpec; FACTORY_COUNT] = [
    VoiceSpec {
        name: "FM INIT",
        algorithm: 0,
        feedback: 0,
        lfo_speed: 0,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(0, 0, 60, 1, 0, 40, 40, 0),
            op(3, 0, 73, 0, 3, 51, 57, 3),
            op(2, 0, 86, 1, 6, 62, 74, 6),
            op(3, 39, 99, 1, 9, 73, 91, 1),
            op(0, 0, 72, 1, 12, 84, 48, 4),
            op(11, 0, 85, 0, 0, 95, 65, 7),
        ],
    },
    VoiceSpec {
        name: "GLASS EP",
        algorithm: 1,
        feedback: 3,
        lfo_speed: 17,
        lfo_delay: 11,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 0, 67, 0, 5, 45, 43, 1),
            op(6, 0, 80, 0, 8, 56, 60, 4),
            op(8, 33, 93, 0, 11, 67, 77, 7),
            op(10, 0, 66, 0, 14, 78, 94, 2),
            op(12, 0, 79, 0, 2, 89, 51, 5),
            op(14, 12, 92, 0, 5, 40, 68, 0),
        ],
    },
    VoiceSpec {
        name: "TINE BELL",
        algorithm: 2,
        feedback: 6,
        lfo_speed: 34,
        lfo_delay: 22,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 2,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(7, 0, 74, 0, 10, 50, 46, 2),
            op(9, 27, 87, 0, 13, 61, 63, 5),
            op(11, 0, 60, 0, 1, 72, 80, 0),
            op(13, 0, 73, 0, 4, 83, 97, 3),
            op(15, 6, 86, 0, 7, 94, 54, 6),
            op(2, 0, 99, 0, 10, 45, 71, 1),
        ],
    },
    VoiceSpec {
        name: "RUBBERBASS",
        algorithm: 3,
        feedback: 1,
        lfo_speed: 51,
        lfo_delay: 33,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 3,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 21, 81, 0, 0, 55, 49, 3),
            op(12, 0, 94, 0, 3, 66, 66, 6),
            op(14, 0, 67, 0, 6, 77, 83, 1),
            op(1, 0, 80, 0, 9, 88, 40, 4),
            op(3, 0, 93, 0, 12, 99, 57, 7),
            op(5, 0, 66, 0, 0, 50, 74, 2),
        ],
    },
    VoiceSpec {
        name: "BRASS HALL",
        algorithm: 4,
        feedback: 4,
        lfo_speed: 68,
        lfo_delay: 44,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 4,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 0, 88, 0, 5, 60, 52, 4),
            op(15, 0, 61, 0, 8, 71, 69, 7),
            op(2, 54, 74, 0, 11, 82, 86, 2),
            op(4, 0, 87, 0, 14, 93, 43, 5),
            op(6, 0, 60, 0, 2, 44, 60, 0),
            op(8, 33, 73, 0, 5, 55, 77, 3),
        ],
    },
    VoiceSpec {
        name: "DRAWBAR",
        algorithm: 5,
        feedback: 7,
        lfo_speed: 85,
        lfo_delay: 55,
        lfo_pmd: 65,
        lfo_amd: 0,
        lfo_waveform: 5,
        lfo_sync: false,
        pitch_mod_sensitivity: 5,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 0, 95, 0, 10, 65, 55, 5),
            op(3, 48, 68, 0, 13, 76, 72, 0),
            op(5, 0, 81, 0, 1, 87, 89, 3),
            op(7, 0, 94, 0, 4, 98, 46, 6),
            op(9, 27, 67, 0, 7, 49, 63, 1),
            op(11, 0, 80, 0, 10, 60, 80, 4),
        ],
    },
    VoiceSpec {
        name: "STRING PAD",
        algorithm: 6,
        feedback: 2,
        lfo_speed: 2,
        lfo_delay: 66,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 42, 62, 0, 0, 70, 58, 6),
            op(6, 0, 75, 0, 3, 81, 75, 1),
            op(8, 0, 88, 0, 6, 92, 92, 4),
            op(10, 21, 61, 0, 9, 43, 49, 7),
            op(12, 0, 74, 0, 12, 54, 66, 2),
            op(14, 0, 87, 0, 0, 65, 83, 5),
        ],
    },
    VoiceSpec {
        name: "CITY PLUCK",
        algorithm: 7,
        feedback: 5,
        lfo_speed: 19,
        lfo_delay: 77,
        lfo_pmd: 0,
        lfo_amd: 49,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(7, 0, 69, 0, 5, 75, 61, 7),
            op(9, 0, 82, 0, 8, 86, 78, 2),
            op(11, 15, 95, 0, 11, 97, 95, 5),
            op(13, 0, 68, 0, 14, 48, 52, 0),
            op(15, 0, 81, 0, 2, 59, 69, 3),
            op(2, 54, 94, 0, 5, 70, 86, 6),
        ],
    },
    VoiceSpec {
        name: "CLAV FUNK",
        algorithm: 8,
        feedback: 0,
        lfo_speed: 36,
        lfo_delay: 8,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 2,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 0, 76, 0, 10, 80, 64, 0),
            op(12, 9, 89, 0, 13, 91, 81, 3),
            op(14, 0, 62, 0, 1, 42, 98, 6),
            op(1, 0, 75, 0, 4, 53, 55, 1),
            op(3, 48, 88, 0, 7, 64, 72, 4),
            op(5, 0, 61, 0, 10, 75, 89, 7),
        ],
    },
    VoiceSpec {
        name: "WOODMARIMB",
        algorithm: 9,
        feedback: 3,
        lfo_speed: 53,
        lfo_delay: 19,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 3,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 3, 83, 0, 0, 85, 67, 1),
            op(15, 0, 96, 0, 3, 96, 84, 4),
            op(2, 0, 69, 0, 6, 47, 41, 7),
            op(4, 42, 82, 0, 9, 58, 58, 2),
            op(6, 0, 95, 0, 12, 69, 75, 5),
            op(8, 0, 68, 0, 0, 80, 92, 0),
        ],
    },
    VoiceSpec {
        name: "METAL HIT",
        algorithm: 10,
        feedback: 6,
        lfo_speed: 70,
        lfo_delay: 30,
        lfo_pmd: 30,
        lfo_amd: 0,
        lfo_waveform: 4,
        lfo_sync: false,
        pitch_mod_sensitivity: 2,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 0, 90, 0, 5, 90, 70, 2),
            op(3, 0, 63, 0, 8, 41, 87, 5),
            op(5, 36, 76, 0, 11, 52, 44, 0),
            op(7, 0, 89, 0, 14, 63, 61, 3),
            op(9, 0, 62, 0, 2, 74, 78, 6),
            op(11, 15, 75, 0, 5, 85, 95, 1),
        ],
    },
    VoiceSpec {
        name: "SOFT LEAD",
        algorithm: 11,
        feedback: 1,
        lfo_speed: 87,
        lfo_delay: 41,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 5,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(3, 0, 97, 1, 10, 95, 73, 3),
            op(6, 30, 70, 0, 13, 46, 90, 6),
            op(1, 0, 83, 1, 1, 57, 47, 1),
            op(10, 0, 96, 0, 4, 68, 64, 4),
            op(3, 9, 69, 1, 7, 79, 81, 7),
            op(14, 0, 82, 0, 10, 90, 98, 2),
        ],
    },
    VoiceSpec {
        name: "DIGI HORN",
        algorithm: 12,
        feedback: 4,
        lfo_speed: 4,
        lfo_delay: 52,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(7, 24, 64, 0, 0, 40, 76, 4),
            op(9, 0, 77, 0, 3, 51, 93, 7),
            op(11, 0, 90, 0, 6, 62, 50, 2),
            op(13, 3, 63, 0, 9, 73, 67, 5),
            op(15, 0, 76, 0, 12, 84, 84, 0),
            op(2, 0, 89, 0, 0, 95, 41, 3),
        ],
    },
    VoiceSpec {
        name: "AIR CHOIR",
        algorithm: 13,
        feedback: 7,
        lfo_speed: 21,
        lfo_delay: 63,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 0, 71, 0, 5, 45, 79, 5),
            op(12, 0, 84, 0, 8, 56, 96, 0),
            op(14, 57, 97, 0, 11, 67, 53, 3),
            op(1, 0, 70, 0, 14, 78, 70, 6),
            op(3, 0, 83, 0, 2, 89, 87, 1),
            op(5, 36, 96, 0, 5, 40, 44, 4),
        ],
    },
    VoiceSpec {
        name: "SYNTH KOTO",
        algorithm: 14,
        feedback: 2,
        lfo_speed: 38,
        lfo_delay: 74,
        lfo_pmd: 0,
        lfo_amd: 98,
        lfo_waveform: 2,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 0, 78, 0, 10, 50, 82, 6),
            op(15, 51, 91, 0, 13, 61, 99, 1),
            op(2, 0, 64, 0, 1, 72, 56, 4),
            op(4, 0, 77, 0, 4, 83, 73, 7),
            op(6, 30, 90, 0, 7, 94, 90, 2),
            op(8, 0, 63, 0, 10, 45, 47, 5),
        ],
    },
    VoiceSpec {
        name: "PULSE ORG",
        algorithm: 15,
        feedback: 5,
        lfo_speed: 55,
        lfo_delay: 5,
        lfo_pmd: 95,
        lfo_amd: 0,
        lfo_waveform: 3,
        lfo_sync: true,
        pitch_mod_sensitivity: 7,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 45, 85, 0, 0, 55, 85, 7),
            op(3, 0, 98, 0, 3, 66, 42, 2),
            op(5, 0, 71, 0, 6, 77, 59, 5),
            op(7, 24, 84, 0, 9, 88, 76, 0),
            op(9, 0, 97, 0, 12, 99, 93, 3),
            op(11, 0, 70, 0, 0, 50, 50, 6),
        ],
    },
    VoiceSpec {
        name: "HOLLOWBEL",
        algorithm: 16,
        feedback: 0,
        lfo_speed: 72,
        lfo_delay: 16,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 4,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 0, 92, 0, 5, 60, 88, 0),
            op(6, 0, 65, 0, 8, 71, 45, 3),
            op(8, 18, 78, 0, 11, 82, 62, 6),
            op(10, 0, 91, 0, 14, 93, 79, 1),
            op(12, 0, 64, 0, 2, 44, 96, 4),
            op(14, 57, 77, 0, 5, 55, 53, 7),
        ],
    },
    VoiceSpec {
        name: "FROST PAD",
        algorithm: 17,
        feedback: 3,
        lfo_speed: 89,
        lfo_delay: 27,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 5,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(7, 0, 99, 0, 10, 65, 91, 1),
            op(9, 12, 72, 0, 13, 76, 48, 4),
            op(11, 0, 85, 0, 1, 87, 65, 7),
            op(0, 0, 98, 1, 4, 98, 82, 2),
            op(15, 51, 71, 0, 7, 49, 99, 5),
            op(2, 0, 84, 0, 10, 60, 56, 0),
        ],
    },
    VoiceSpec {
        name: "PICK BASS",
        algorithm: 18,
        feedback: 6,
        lfo_speed: 6,
        lfo_delay: 38,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 6, 66, 0, 0, 70, 94, 2),
            op(12, 0, 79, 0, 3, 81, 51, 5),
            op(14, 0, 92, 0, 6, 92, 68, 0),
            op(1, 45, 65, 0, 9, 43, 85, 3),
            op(3, 0, 78, 0, 12, 54, 42, 6),
            op(5, 0, 91, 0, 0, 65, 59, 1),
        ],
    },
    VoiceSpec {
        name: "HARD BRASS",
        algorithm: 19,
        feedback: 1,
        lfo_speed: 23,
        lfo_delay: 49,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 0, 73, 0, 5, 75, 97, 3),
            op(15, 0, 86, 0, 8, 86, 54, 6),
            op(2, 39, 99, 0, 11, 97, 71, 1),
            op(4, 0, 72, 0, 14, 48, 88, 4),
            op(6, 0, 85, 0, 2, 59, 45, 7),
            op(8, 18, 98, 0, 5, 70, 62, 2),
        ],
    },
    VoiceSpec {
        name: "VIBE ORGAN",
        algorithm: 20,
        feedback: 4,
        lfo_speed: 40,
        lfo_delay: 60,
        lfo_pmd: 60,
        lfo_amd: 0,
        lfo_waveform: 2,
        lfo_sync: false,
        pitch_mod_sensitivity: 4,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 0, 80, 0, 10, 80, 40, 4),
            op(3, 33, 93, 0, 13, 91, 57, 7),
            op(5, 0, 66, 0, 1, 42, 74, 2),
            op(7, 0, 79, 0, 4, 53, 91, 5),
            op(9, 12, 92, 0, 7, 64, 48, 0),
            op(11, 0, 65, 0, 10, 75, 65, 3),
        ],
    },
    VoiceSpec {
        name: "SLAP CLAV",
        algorithm: 21,
        feedback: 7,
        lfo_speed: 57,
        lfo_delay: 71,
        lfo_pmd: 0,
        lfo_amd: 47,
        lfo_waveform: 3,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 27, 87, 0, 0, 85, 43, 5),
            op(6, 0, 60, 0, 3, 96, 60, 0),
            op(8, 0, 73, 0, 6, 47, 77, 3),
            op(10, 6, 86, 0, 9, 58, 94, 6),
            op(12, 0, 99, 0, 12, 69, 51, 1),
            op(14, 0, 72, 0, 0, 80, 68, 4),
        ],
    },
    VoiceSpec {
        name: "BELLCHOIR",
        algorithm: 22,
        feedback: 2,
        lfo_speed: 74,
        lfo_delay: 2,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 4,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(2, 0, 94, 1, 5, 90, 46, 6),
            op(9, 0, 67, 0, 8, 41, 63, 1),
            op(0, 0, 80, 1, 11, 52, 80, 4),
            op(13, 0, 93, 0, 14, 63, 97, 7),
            op(2, 0, 66, 1, 2, 74, 54, 2),
            op(2, 39, 79, 0, 5, 85, 71, 5),
        ],
    },
    VoiceSpec {
        name: "WIRE LEAD",
        algorithm: 23,
        feedback: 5,
        lfo_speed: 91,
        lfo_delay: 13,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 5,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 0, 61, 0, 10, 95, 49, 7),
            op(12, 54, 74, 0, 13, 46, 66, 2),
            op(14, 0, 87, 0, 1, 57, 83, 5),
            op(1, 0, 60, 0, 4, 68, 40, 0),
            op(3, 33, 73, 0, 7, 79, 57, 3),
            op(5, 0, 86, 0, 10, 90, 74, 6),
        ],
    },
    VoiceSpec {
        name: "STONEMARIM",
        algorithm: 24,
        feedback: 0,
        lfo_speed: 8,
        lfo_delay: 24,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 48, 68, 0, 0, 40, 52, 0),
            op(15, 0, 81, 0, 3, 51, 69, 3),
            op(2, 0, 94, 0, 6, 62, 86, 6),
            op(4, 27, 67, 0, 9, 73, 43, 1),
            op(6, 0, 80, 0, 12, 84, 60, 4),
            op(8, 0, 93, 0, 0, 95, 77, 7),
        ],
    },
    VoiceSpec {
        name: "FAR HORN",
        algorithm: 25,
        feedback: 3,
        lfo_speed: 25,
        lfo_delay: 35,
        lfo_pmd: 25,
        lfo_amd: 0,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 1,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 0, 75, 0, 5, 45, 55, 1),
            op(3, 0, 88, 0, 8, 56, 72, 4),
            op(5, 21, 61, 0, 11, 67, 89, 7),
            op(7, 0, 74, 0, 14, 78, 46, 2),
            op(9, 0, 87, 0, 2, 89, 63, 5),
            op(11, 0, 60, 0, 5, 40, 80, 0),
        ],
    },
    VoiceSpec {
        name: "LOW BREATH",
        algorithm: 26,
        feedback: 6,
        lfo_speed: 42,
        lfo_delay: 46,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 2,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 0, 82, 0, 10, 50, 58, 2),
            op(6, 15, 95, 0, 13, 61, 75, 5),
            op(8, 0, 68, 0, 1, 72, 92, 0),
            op(10, 0, 81, 0, 4, 83, 49, 3),
            op(12, 54, 94, 0, 7, 94, 66, 6),
            op(14, 0, 67, 0, 10, 45, 83, 1),
        ],
    },
    VoiceSpec {
        name: "GLASS HARP",
        algorithm: 27,
        feedback: 1,
        lfo_speed: 59,
        lfo_delay: 57,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 3,
        lfo_sync: true,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(7, 9, 89, 0, 0, 55, 61, 3),
            op(9, 0, 62, 0, 3, 66, 78, 6),
            op(11, 0, 75, 0, 6, 77, 95, 1),
            op(13, 48, 88, 0, 9, 88, 52, 4),
            op(15, 0, 61, 0, 12, 99, 69, 7),
            op(2, 0, 74, 0, 0, 50, 86, 2),
        ],
    },
    VoiceSpec {
        name: "TINE ORGAN",
        algorithm: 28,
        feedback: 4,
        lfo_speed: 76,
        lfo_delay: 68,
        lfo_pmd: 0,
        lfo_amd: 96,
        lfo_waveform: 4,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(10, 0, 96, 0, 5, 60, 64, 4),
            op(12, 0, 69, 0, 8, 71, 81, 7),
            op(14, 42, 82, 0, 11, 82, 98, 2),
            op(1, 0, 95, 0, 14, 93, 55, 5),
            op(3, 0, 68, 0, 2, 44, 72, 0),
            op(5, 21, 81, 0, 5, 55, 89, 3),
        ],
    },
    VoiceSpec {
        name: "BENT BRASS",
        algorithm: 29,
        feedback: 7,
        lfo_speed: 93,
        lfo_delay: 79,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 5,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(13, 0, 63, 0, 10, 65, 67, 5),
            op(15, 36, 76, 0, 13, 76, 84, 0),
            op(2, 0, 89, 0, 1, 87, 41, 3),
            op(4, 0, 62, 0, 4, 98, 58, 6),
            op(6, 15, 75, 0, 7, 49, 75, 1),
            op(8, 0, 88, 0, 10, 60, 92, 4),
        ],
    },
    VoiceSpec {
        name: "MUTED LEAD",
        algorithm: 30,
        feedback: 2,
        lfo_speed: 10,
        lfo_delay: 10,
        lfo_pmd: 90,
        lfo_amd: 0,
        lfo_waveform: 0,
        lfo_sync: true,
        pitch_mod_sensitivity: 6,
        pitch_levels: [45, 55, 40, 50],
        operators: [
            op(1, 30, 70, 0, 0, 70, 70, 6),
            op(3, 0, 83, 0, 3, 81, 87, 1),
            op(5, 0, 96, 0, 6, 92, 44, 4),
            op(7, 9, 69, 0, 9, 43, 61, 7),
            op(9, 0, 82, 0, 12, 54, 78, 2),
            op(11, 0, 95, 0, 0, 65, 95, 5),
        ],
    },
    VoiceSpec {
        name: "SPACEDRONE",
        algorithm: 31,
        feedback: 5,
        lfo_speed: 27,
        lfo_delay: 21,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_waveform: 1,
        lfo_sync: false,
        pitch_mod_sensitivity: 0,
        pitch_levels: [50, 50, 50, 50],
        operators: [
            op(4, 0, 77, 0, 5, 75, 73, 7),
            op(6, 0, 90, 0, 8, 86, 90, 2),
            op(8, 3, 63, 0, 11, 97, 47, 5),
            op(10, 0, 76, 0, 14, 48, 64, 0),
            op(12, 0, 89, 0, 2, 59, 81, 3),
            op(14, 42, 62, 0, 5, 70, 98, 6),
        ],
    },
];

/// Compile one voice spec into the engine's parsed DX7 voice.
pub fn compile(spec: &VoiceSpec) -> FmPatch {
    let mut operators = [Operator::default(); 6];
    for (slot, op) in operators.iter_mut().zip(spec.operators) {
        *slot = Operator {
            rates: [
                op.rate,
                op.rate.saturating_sub(20),
                op.rate.saturating_sub(35),
                op.rate.saturating_sub(15),
            ],
            levels: [99, op.amp, op.amp.saturating_sub(25), 0],
            break_point: 39,
            left_depth: 0,
            right_depth: 0,
            left_curve: 0,
            right_curve: 0,
            rate_scaling: 0,
            detune: op.detune.min(14),
            amp_mod_sensitivity: 0,
            key_velocity_sensitivity: op.key_velocity & 7,
            output_level: op.output_level.min(99),
            osc_mode: op.osc_mode & 1,
            freq_coarse: if op.osc_mode & 1 != 0 {
                op.coarse & 3
            } else {
                op.coarse & 31
            },
            freq_fine: op.fine.min(99),
        };
    }
    FmPatch {
        name: spec.name.to_string(),
        operators,
        pitch_rates: [99; 4],
        pitch_levels: spec.pitch_levels,
        algorithm: spec.algorithm & 31,
        feedback: spec.feedback & 7,
        osc_key_sync: spec.lfo_sync,
        lfo_speed: spec.lfo_speed,
        lfo_delay: spec.lfo_delay,
        lfo_pmd: spec.lfo_pmd,
        lfo_amd: spec.lfo_amd,
        lfo_sync: spec.lfo_sync,
        lfo_waveform: spec.lfo_waveform,
        pitch_mod_sensitivity: spec.pitch_mod_sensitivity & 7,
        transpose: 24,
    }
}

/// The first factory voice's name.
pub fn first_name() -> &'static str {
    FACTORY[0].name
}

/// Every factory voice name, in bank order.
pub fn factory_names() -> Vec<&'static str> {
    FACTORY.iter().map(|spec| spec.name).collect()
}

/// The spec for `name`, if it names a factory voice.
fn factory_spec(name: &str) -> Option<&'static VoiceSpec> {
    FACTORY.iter().find(|spec| spec.name == name)
}

/// Compile one factory voice by name.
pub fn factory_voice(name: &str) -> Option<FmPatch> {
    factory_spec(name).map(compile)
}

/// Whether `name` names a factory voice.
pub fn is_factory(name: &str) -> bool {
    factory_spec(name).is_some()
}

/// The cached first factory voice (`FM INIT`).
pub fn first() -> Arc<FmPatch> {
    static FIRST: OnceLock<Arc<FmPatch>> = OnceLock::new();
    Arc::clone(FIRST.get_or_init(|| Arc::new(compile(&FACTORY[0]))))
}

/// Resolve a factory voice by optional name, falling back to `FM INIT`.
pub fn resolve_factory(name: Option<&str>) -> Arc<FmPatch> {
    match name.and_then(factory_voice) {
        Some(patch) if patch.name != first_name() => Arc::new(patch),
        _ => first(),
    }
}

/// Publish the first/resolved FM voice into a `DeviceKind::Fm` device's state.
/// Returns true when a new voice was published. Runs on the UI thread.
pub fn fill_if_silent(state: &crate::state::SharedState) -> bool {
    if state.kind != crate::device::DeviceKind::Fm {
        return false;
    }
    let wanted = state.want_fm_patch();
    let desired = wanted.as_deref().unwrap_or(first_name());
    if let Some(current) = state.fm_patch() {
        if current.name == desired {
            return false;
        }
        if wanted.as_deref().is_some_and(|name| !is_factory(name)) && current.name == first_name() {
            return false;
        }
    }
    let patch = resolve_factory(wanted.as_deref());
    let algo = patch.algorithm;
    let name = patch.name.clone();
    state.set_fm_patch(patch);
    if wanted.is_none() || wanted.as_deref() == Some(name.as_str()) {
        state.set_fm_algo(algo);
    }
    true
}

/// Fill every FM device in `rack` that has no resolved voice yet.
pub fn republish_fms(rack: &crate::device::Rack) -> usize {
    rack.devices()
        .iter()
        .filter(|device| fill_if_silent(&device.state))
        .count()
}

/// A notice for a requested voice name that is not a factory voice (and, until the
/// SysEx import path lands, not any imported bank either).
pub fn missing_notice(name: &str) -> Option<String> {
    if is_factory(name) {
        None
    } else {
        Some(format!(
            "FM voice {name} not found; playing {}",
            first_name()
        ))
    }
}

/// Factory names first, then imported voice names, in bank order.
pub fn all_names(imported: &[crate::persist::SavedFmBank]) -> Vec<String> {
    let mut names: Vec<String> = factory_names().into_iter().map(String::from).collect();
    for bank in imported {
        for voice in &bank.voices {
            let patch = FmPatch::from_packed(voice);
            if !names.iter().any(|name| name == &patch.name) {
                names.push(patch.name);
            }
        }
    }
    names
}

/// Resolve a factory or imported voice name, falling back to `FM INIT`.
pub fn resolve(name: Option<&str>, imported: &[crate::persist::SavedFmBank]) -> Arc<FmPatch> {
    let Some(name) = name else {
        return first();
    };
    if let Some(patch) = factory_voice(name) {
        return if patch.name == first_name() {
            first()
        } else {
            Arc::new(patch)
        };
    }
    for bank in imported {
        for voice in &bank.voices {
            let patch = FmPatch::from_packed(voice);
            if patch.name == name {
                return Arc::new(patch);
            }
        }
    }
    first()
}

/// Whether `name` is a factory or imported voice.
pub fn has_voice(name: &str, imported: &[crate::persist::SavedFmBank]) -> bool {
    is_factory(name)
        || imported.iter().any(|bank| {
            bank.voices
                .iter()
                .any(|voice| FmPatch::from_packed(voice).name == name)
        })
}

/// A notice for a requested voice name that is not a factory or imported voice.
pub fn missing_notice_with(name: &str, imported: &[crate::persist::SavedFmBank]) -> Option<String> {
    if has_voice(name, imported) {
        None
    } else {
        Some(format!(
            "FM voice {name} not found; playing {}",
            first_name()
        ))
    }
}

/// Fill one FM device against factory + imported voices.
pub fn fill_if_silent_with(
    state: &crate::state::SharedState,
    imported: &[crate::persist::SavedFmBank],
) -> bool {
    if state.kind != crate::device::DeviceKind::Fm {
        return false;
    }
    let wanted = state.want_fm_patch();
    let desired = wanted.as_deref().unwrap_or(first_name());
    if let Some(current) = state.fm_patch() {
        if current.name == desired {
            return false;
        }
        if wanted
            .as_deref()
            .is_some_and(|name| !has_voice(name, imported))
            && current.name == first_name()
        {
            return false;
        }
    }
    let patch = resolve(wanted.as_deref(), imported);
    let algo = patch.algorithm;
    let name = patch.name.clone();
    let known = wanted.is_none() || has_voice(name.as_str(), imported);
    state.set_fm_patch(patch);
    if known {
        state.set_fm_algo(algo);
    }
    true
}

/// Fill every FM device in `rack` against the stored user banks.
pub fn republish_fms_with(
    rack: &crate::device::Rack,
    imported: &[crate::persist::SavedFmBank],
) -> usize {
    rack.devices()
        .iter()
        .filter(|device| fill_if_silent_with(&device.state, imported))
        .count()
}
