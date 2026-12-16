//! Fixed-point six-operator DX7 voice core.
//!
//! Ported from the Apache-2.0 MSFA-derived `dx7core.c`, `dx7note.c`, and
//! `dx7env.c` in the pinned `m-vave/fm1_open` commit; see `NOTICE`.

use super::env::FmEnvelope;
use super::lfo::FmLfo;
use super::pitchenv::FmPitchEnvelope;
use super::tables::{FM_Q30_ONE, FreqLut, dx7_outlvl, fm_exp2_fixed, k_log2_q24, mk_sin};
use super::voice::FmPatch;

const ENV_MAX: i32 = 1 << 14;

/// The 32 DX7 algorithm routing tables, in the reference's byte order.
#[rustfmt::skip]
pub const ALGORITHMS: [[u8; 6]; 32] = [
    [0xc1, 0x11, 0x11, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0x11, 0x14, 0xc1, 0x14],
    [0xc1, 0x11, 0x14, 0x01, 0x11, 0x14],
    [0x41, 0x11, 0x94, 0x01, 0x11, 0x14],
    [0xc1, 0x14, 0x01, 0x14, 0x01, 0x14],
    [0x41, 0x94, 0x01, 0x14, 0x01, 0x14],
    [0xc1, 0x11, 0x05, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0xc5, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0x05, 0x14, 0xc1, 0x14],
    [0x01, 0x05, 0x14, 0xc1, 0x11, 0x14],
    [0xc1, 0x05, 0x14, 0x01, 0x11, 0x14],
    [0x01, 0x05, 0x05, 0x14, 0xc1, 0x14],
    [0xc1, 0x05, 0x05, 0x14, 0x01, 0x14],
    [0xc1, 0x05, 0x11, 0x14, 0x01, 0x14],
    [0x01, 0x05, 0x11, 0x14, 0xc1, 0x14],
    [0xc1, 0x11, 0x02, 0x25, 0x05, 0x14],
    [0x01, 0x11, 0x02, 0x25, 0xc5, 0x14],
    [0x01, 0x11, 0x11, 0xc5, 0x05, 0x14],
    [0xc1, 0x14, 0x14, 0x01, 0x11, 0x14],
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x14],
    [0x01, 0x14, 0x14, 0xc1, 0x14, 0x14],
    [0xc1, 0x14, 0x14, 0x14, 0x01, 0x14],
    [0xc1, 0x14, 0x14, 0x01, 0x14, 0x04],
    [0xc1, 0x14, 0x14, 0x14, 0x04, 0x04],
    [0xc1, 0x14, 0x14, 0x04, 0x04, 0x04],
    [0xc1, 0x05, 0x14, 0x01, 0x14, 0x04],
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x04],
    [0x04, 0xc1, 0x11, 0x14, 0x01, 0x14],
    [0xc1, 0x14, 0x01, 0x14, 0x04, 0x04],
    [0x04, 0xc1, 0x11, 0x14, 0x04, 0x04],
    [0xc1, 0x14, 0x04, 0x04, 0x04, 0x04],
    [0xc4, 0x04, 0x04, 0x04, 0x04, 0x04],
];

/// The routing byte table row for one algorithm (0..31).
pub fn algorithm_flags(algorithm: u8) -> [u8; 6] {
    ALGORITHMS[(algorithm & 31) as usize]
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FmOpParams {
    pub gaincur: i32,
    pub gaindst: i32,
    pub freq: i32,
    pub phase: i32,
}

fn phase_add(phase: i32, delta: i32) -> i32 {
    phase.wrapping_add(delta)
}

fn phase_advance_block_64(phase: i32, frequency: i32) -> i32 {
    (phase as u32)
        .wrapping_add((frequency as u32).wrapping_mul(64))
        .wrapping_add(0) as i32
}

fn compute_fb4(
    output: &mut [i32],
    params: &mut [FmOpParams; 6],
    gaincur: i32,
    gaindst: i32,
    fb_buf: &mut [i32; 2],
    feedback_shift: i32,
) {
    let mut phase = [params[0].phase, params[1].phase, params[2].phase];
    let freq = [params[0].freq, params[1].freq, params[2].freq];
    let mut y0 = fb_buf[0];
    let mut y = fb_buf[1];
    let g1_op1 = if params[1].gaincur == 0 {
        ENV_MAX - 1
    } else {
        params[1].gaincur
    };
    let g2_op1 = ENV_MAX - (params[1].gaindst >> 14);
    let g1_op2 = if params[2].gaincur == 0 {
        ENV_MAX - 1
    } else {
        params[2].gaincur
    };
    let g2_op2 = ENV_MAX - (params[2].gaindst >> 14);
    params[1].gaindst = g2_op1;
    params[2].gaindst = g2_op2;
    let mut gain = [gaincur, g1_op1, g1_op2];
    let dgain = [
        (gaindst - gaincur + 32) >> 6,
        (g2_op1 - g1_op1 + 32) >> 6,
        (g2_op2 - g1_op2 + 32) >> 6,
    ];
    for out in output.iter_mut().take(64) {
        let scaled_fb = (y0.wrapping_add(y)) >> (feedback_shift + 1);
        gain[0] = gain[0].wrapping_add(dgain[0]);
        y0 = y;
        y = mk_sin(phase_add(phase[0], scaled_fb), gain[0]);
        phase[0] = phase_add(phase[0], freq[0]);
        gain[1] = gain[1].wrapping_add(dgain[1]);
        y = mk_sin(phase_add(phase[1], y), gain[1]);
        phase[1] = phase_add(phase[1], freq[1]);
        gain[2] = gain[2].wrapping_add(dgain[2]);
        y = mk_sin(phase_add(phase[2], y), gain[2]);
        phase[2] = phase_add(phase[2], freq[2]);
        *out = y;
    }
    fb_buf[0] = y0;
    fb_buf[1] = y;
}

fn compute_fb6(
    output: &mut [i32],
    params: &mut [FmOpParams; 6],
    gaincur: i32,
    gaindst: i32,
    fb_buf: &mut [i32; 2],
    feedback_shift: i32,
) {
    let mut phase = [params[0].phase, params[1].phase];
    let freq = [params[0].freq, params[1].freq];
    let mut y0 = fb_buf[0];
    let mut y = fb_buf[1];
    let g1_op1 = if params[1].gaincur == 0 {
        ENV_MAX - 1
    } else {
        params[1].gaincur
    };
    let g2_op1 = ENV_MAX - (params[1].gaindst >> 14);
    params[1].gaindst = g2_op1;
    let mut gain = [gaincur, g1_op1];
    let dgain = [(gaindst - gaincur + 32) >> 6, (g2_op1 - g1_op1 + 32) >> 6];
    for out in output.iter_mut().take(64) {
        let scaled_fb = (y0.wrapping_add(y)) >> (feedback_shift + 1);
        gain[0] = gain[0].wrapping_add(dgain[0]);
        y0 = y;
        y = mk_sin(phase_add(phase[0], scaled_fb), gain[0]);
        phase[0] = phase_add(phase[0], freq[0]);
        gain[1] = gain[1].wrapping_add(dgain[1]);
        y = mk_sin(phase_add(phase[1], y), gain[1]);
        phase[1] = phase_add(phase[1], freq[1]);
        *out = y;
    }
    fb_buf[0] = y0;
    fb_buf[1] = y;
}

fn compute_64(
    output: &mut [i32],
    input: &[i32],
    mut phase: i32,
    freq: i32,
    mut gaincur: i32,
    gaindst: i32,
    add: bool,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    if add {
        for (i, out) in output.iter_mut().enumerate().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = out.wrapping_add(mk_sin(phase_add(phase, input[i]), gaincur));
            phase = phase_add(phase, freq);
        }
    } else {
        for (i, out) in output.iter_mut().enumerate().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = mk_sin(phase_add(phase, input[i]), gaincur);
            phase = phase_add(phase, freq);
        }
    }
}

fn compute_pure_64(
    output: &mut [i32],
    mut phase: i32,
    freq: i32,
    mut gaincur: i32,
    gaindst: i32,
    add: bool,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    if add {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = out.wrapping_add(mk_sin(phase, gaincur));
            phase = phase_add(phase, freq);
        }
    } else {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = mk_sin(phase, gaincur);
            phase = phase_add(phase, freq);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_fb_64(
    output: &mut [i32],
    mut phase: i32,
    freq: i32,
    mut gaincur: i32,
    gaindst: i32,
    fb_buf: &mut [i32; 2],
    fb_shift: i32,
    add: bool,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    let mut y0 = fb_buf[0];
    let mut y = fb_buf[1];
    if add {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            let scaled_fb = (y0.wrapping_add(y)) >> (fb_shift + 1);
            y0 = y;
            y = mk_sin(phase_add(phase, scaled_fb), gaincur);
            *out = out.wrapping_add(y);
            phase = phase_add(phase, freq);
        }
    } else {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            let scaled_fb = (y0.wrapping_add(y)) >> (fb_shift + 1);
            y0 = y;
            y = mk_sin(phase_add(phase, scaled_fb), gaincur);
            *out = y;
            phase = phase_add(phase, freq);
        }
    }
    fb_buf[0] = y0;
    fb_buf[1] = y;
}

fn apply_add(dest: &mut [i32], src: &[i32; 64], add: bool) {
    if add {
        for (d, s) in dest.iter_mut().zip(src.iter()) {
            *d = d.wrapping_add(*s);
        }
    } else {
        dest.copy_from_slice(src);
    }
}

/// Render one 64-sample block of the operator graph.
pub fn dx7core_compute_64(
    output: &mut [i32; 64],
    scratch: &mut [i32; 128],
    params: &mut [FmOpParams; 6],
    algorithm: i32,
    fb_buf: &mut [i32; 2],
    feedback_shift: i32,
) {
    let k_level_thresh = ENV_MAX - 100;
    let mut has_contents = [false; 3];
    let fb_on = feedback_shift < 16;
    let algorithm = algorithm & 31;
    let alg = ALGORITHMS[algorithm as usize];
    let mut op = 0usize;
    while op < 6 {
        let orig_op = op;
        let mut flags = alg[op] as i32;
        if op == 0 && fb_on && (algorithm == 3 || algorithm == 5) {
            flags = 0xc4;
        }
        let mut add = (flags & 4) != 0;
        let inbus = ((flags >> 4) & 3) as usize;
        let outbus = (flags & 3) as usize;

        let gain1 = if params[op].gaincur == 0 {
            ENV_MAX - 1
        } else {
            params[op].gaincur
        };
        let gain2 = ENV_MAX - (params[op].gaindst >> 14);
        params[op].gaindst = gain2;

        let mut skip = 0usize;
        if gain1 <= k_level_thresh || gain2 <= k_level_thresh {
            if !has_contents[outbus] {
                add = false;
            }
            let mut input = [0i32; 64];
            let has_input = inbus != 0 && has_contents[inbus];
            if has_input {
                let src = if inbus == 1 {
                    &scratch[0..64]
                } else {
                    &scratch[64..128]
                };
                input.copy_from_slice(src);
            }
            let mut block = [0i32; 64];
            if !has_input {
                if (flags & 0xc0) == 0xc0 && fb_on {
                    match algorithm {
                        3 => {
                            compute_fb4(
                                &mut block,
                                params,
                                gain1,
                                gain2,
                                fb_buf,
                                (feedback_shift + 2).min(16),
                            );
                            params[1].phase =
                                phase_advance_block_64(params[1].phase, params[1].freq);
                            params[2].phase =
                                phase_advance_block_64(params[2].phase, params[2].freq);
                            skip = 2;
                        }
                        5 => {
                            compute_fb6(
                                &mut block,
                                params,
                                gain1,
                                gain2,
                                fb_buf,
                                (feedback_shift + 2).min(16),
                            );
                            params[1].phase =
                                phase_advance_block_64(params[1].phase, params[1].freq);
                            skip = 1;
                        }
                        31 => compute_fb_64(
                            &mut block,
                            params[op].phase,
                            params[op].freq,
                            gain1,
                            gain2,
                            fb_buf,
                            (feedback_shift + 2).min(16),
                            add,
                        ),
                        _ => compute_fb_64(
                            &mut block,
                            params[op].phase,
                            params[op].freq,
                            gain1,
                            gain2,
                            fb_buf,
                            feedback_shift,
                            add,
                        ),
                    }
                } else {
                    compute_pure_64(
                        &mut block,
                        params[op].phase,
                        params[op].freq,
                        gain1,
                        gain2,
                        add,
                    );
                }
            } else {
                compute_64(
                    &mut block,
                    &input,
                    params[op].phase,
                    params[op].freq,
                    gain1,
                    gain2,
                    add,
                );
            }
            match outbus {
                0 => apply_add(&mut output[..], &block, add),
                1 => apply_add(&mut scratch[0..64], &block, add),
                2 => apply_add(&mut scratch[64..128], &block, add),
                _ => unreachable!(),
            }
            has_contents[outbus] = true;
        } else if !add {
            has_contents[outbus] = false;
        }
        let param = &mut params[orig_op];
        param.phase = phase_advance_block_64(param.phase, param.freq);
        op = orig_op + 1 + skip;
    }
    if !has_contents[0] {
        output.fill(0);
    }
}

const COARSEMUL: [i32; 32] = [
    -16_777_216,
    0,
    16_777_216,
    26_591_258,
    33_554_432,
    38_955_489,
    43_368_474,
    47_099_600,
    50_331_648,
    53_182_516,
    55_732_705,
    58_039_632,
    60_145_690,
    62_083_076,
    63_876_816,
    65_546_747,
    67_108_864,
    68_576_247,
    69_959_732,
    71_268_397,
    72_509_921,
    73_690_858,
    74_816_848,
    75_892_776,
    76_922_906,
    77_910_978,
    78_860_292,
    79_773_775,
    80_654_032,
    81_503_396,
    82_323_963,
    83_117_622,
];

const VELOCITY_DATA: [u8; 64] = [
    0, 70, 86, 97, 106, 114, 121, 126, 132, 138, 142, 148, 152, 156, 160, 163, 166, 170, 173, 174,
    178, 181, 184, 186, 189, 190, 194, 196, 198, 200, 202, 205, 206, 209, 211, 214, 216, 218, 220,
    222, 224, 225, 227, 229, 230, 232, 233, 235, 237, 238, 240, 241, 242, 243, 244, 246, 246, 248,
    249, 250, 251, 252, 253, 254,
];

const EXP_SCALE_DATA: [u8; 33] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 16, 19, 23, 27, 33, 39, 47, 56, 66, 80, 94, 110, 126,
    142, 158, 174, 190, 206, 222, 238, 250,
];

const PITCHMODSENS_TAB: [i32; 8] = [0, 10, 20, 33, 55, 92, 153, 255];
const AMPMODSENS_TAB: [u32; 4] = [0, 4_342_338, 7_171_437, 16_777_216];

fn osc_freq(notelogfreq: i32, mode: u8, coarse: u8, fine: u8, detune: u8) -> i32 {
    let mut logfreq;
    if mode == 0 {
        logfreq = notelogfreq;
        if detune != 7 {
            let exponent = -(((logfreq as i64).wrapping_mul(425_201_762) >> 30) as i32);
            let decay = fm_exp2_fixed(((exponent as i64 * 1_549_082_005) >> 30) as i32, 30);
            let ratio = ((decay as i64 * 3_205_886) >> 30) as i32;
            logfreq = logfreq.wrapping_add(
                (ratio as i64 * logfreq as i64 * (detune as i64 - 7) / FM_Q30_ONE as i64) as i32,
            );
        }
        logfreq = logfreq.wrapping_add(COARSEMUL[(coarse & 31) as usize]);
        if fine != 0 {
            logfreq = logfreq.wrapping_add(k_log2_q24((1 << 24) + 167_772 * fine as u32));
        }
    } else {
        logfreq = (4_458_616 * ((coarse & 3) as i32 * 100 + fine as i32)) >> 3;
        if detune > 7 {
            logfreq = logfreq.wrapping_add(13_457 * (detune as i32 - 7));
        }
    }
    logfreq
}

fn scale_velocity(velocity: u8, sensitivity: u8) -> i32 {
    let vel_value = VELOCITY_DATA[(velocity >> 1) as usize] as i32 - 239;
    ((sensitivity as i32 * vel_value + 7) >> 3) * 16
}

fn scalerate(midinote: i32, sensitivity: u8) -> i32 {
    let x = (midinote / 3 - 7).clamp(0, 31);
    let mut qratedelta = ((sensitivity as i32) * x) >> 3;
    let rem = x & 7;
    if sensitivity == 3 && rem == 3 {
        qratedelta -= 1;
    } else if sensitivity == 7 && rem > 0 && rem < 4 {
        qratedelta += 1;
    }
    qratedelta
}

fn scalecurve(group: i32, depth: u8, curve: u8) -> i32 {
    let scale = if curve == 0 || curve == 3 {
        (group * depth as i32 * 329) >> 12
    } else {
        let raw_exp = EXP_SCALE_DATA[group.min(32) as usize] as i32;
        (raw_exp * depth as i32 * 329) >> 15
    };
    if curve < 2 { -scale } else { scale }
}

fn scale_lvl(
    midinote: i32,
    break_pt: u8,
    left_depth: u8,
    right_depth: u8,
    left_curve: u8,
    right_curve: u8,
) -> i32 {
    let offset = midinote - break_pt as i32 - 17;
    if offset >= 0 {
        scalecurve((offset + 1) / 3, right_depth, right_curve)
    } else {
        scalecurve(-(offset - 1) / 3, left_depth, left_curve)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct FmCtrl {
    pub pitch_mod: i32,
    pub amp_mod: i32,
    pub eg_mod: i32,
    pub pitchbend: i32,
    pub pitchrangeup: i32,
    pub pitchrangedn: i32,
    pub pitchstep: i32,
    pub mastertune: i32,
    pub opswitch: u8,
}

impl Default for FmCtrl {
    fn default() -> Self {
        Self {
            pitch_mod: 0,
            amp_mod: 0,
            eg_mod: 127,
            pitchbend: 0x2000,
            pitchrangeup: 12,
            pitchrangedn: 12,
            pitchstep: 0,
            mastertune: 0,
            opswitch: 0x3f,
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct FmModCache {
    input: [u32; 4],
    attenuation: [u32; 4],
}

/// One sounding DX7 voice note.
#[derive(Clone, Debug)]
pub struct FmNote {
    pub env: [FmEnvelope; 6],
    pub params: [FmOpParams; 6],
    pub basepitch: [i32; 6],
    pub freq_pitch: [i32; 2],
    pub ampmodsens: [u8; 6],
    pub fixed_ops: u8,
    pub freq_valid: u8,
    pub pitchenv: FmPitchEnvelope,
    pub fb_buf: [i32; 2],
    pub fb_shift: i32,
    pub algorithm: i32,
    pub pitchmoddepth: i32,
    pub pitchmodsens: i32,
    pub ampmoddepth: i32,
    pub glide_offset: i32,
    pub glide_step: i32,
    pub keydown: bool,
}

impl Default for FmNote {
    fn default() -> Self {
        Self {
            env: [FmEnvelope::default(); 6],
            params: [FmOpParams::default(); 6],
            basepitch: [0; 6],
            freq_pitch: [0; 2],
            ampmodsens: [0; 6],
            fixed_ops: 0,
            freq_valid: 0,
            pitchenv: FmPitchEnvelope::default(),
            fb_buf: [0; 2],
            fb_shift: 16,
            algorithm: 0,
            pitchmoddepth: 0,
            pitchmodsens: 0,
            ampmoddepth: 0,
            glide_offset: 0,
            glide_step: 0,
            keydown: false,
        }
    }
}

impl FmNote {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            pitchenv: FmPitchEnvelope::new(sample_rate),
            ..Self::default()
        }
    }

    /// Initialise a note from a parsed voice. `midi` is already transposed.
    pub fn init(&mut self, patch: &FmPatch, midi: u8, velocity: u8, cents: i32, sample_rate: u32) {
        let notelogfreq = 50_857_777i32
            .wrapping_add(((midi as i32) << 24) / 12)
            .wrapping_add(((i64::from(cents) * (1 << 24)) / 1200) as i32);
        self.fixed_ops = 0;
        self.freq_valid = 0;
        self.freq_pitch = [0, 0];
        for (op, oper) in patch.operators.iter().enumerate() {
            let mut outlvl = dx7_outlvl(oper.output_level);
            outlvl += scale_lvl(
                midi as i32,
                oper.break_point,
                oper.left_depth,
                oper.right_depth,
                oper.left_curve,
                oper.right_curve,
            );
            outlvl = outlvl.min(127) << 5;
            outlvl += scale_velocity(velocity, oper.key_velocity_sensitivity);
            outlvl = outlvl.max(0);
            self.env[op].set(
                oper.rates,
                oper.levels,
                outlvl,
                scalerate(midi as i32, oper.rate_scaling),
                sample_rate,
            );
            self.basepitch[op] = osc_freq(
                notelogfreq,
                oper.osc_mode,
                oper.freq_coarse,
                oper.freq_fine,
                oper.detune,
            );
            self.ampmodsens[op] = oper.amp_mod_sensitivity & 3;
            if oper.osc_mode != 0 {
                self.fixed_ops |= 1u8 << op;
            }
            self.params[op].phase = 0;
            self.params[op].gaindst = 0;
        }
        self.pitchenv.set(patch.pitch_rates, patch.pitch_levels);
        self.algorithm = patch.algorithm as i32;
        self.fb_shift = if patch.feedback != 0 {
            8 - patch.feedback as i32
        } else {
            16
        };
        self.pitchmoddepth = (patch.lfo_pmd as i32 * 165) >> 6;
        self.pitchmodsens = PITCHMODSENS_TAB[(patch.pitch_mod_sensitivity & 7) as usize];
        self.ampmoddepth = (patch.lfo_amd as i32 * 165) >> 6;
        self.glide_offset = 0;
        self.glide_step = 0;
        self.keydown = true;
    }

    pub fn oscsync(&mut self) {
        for op in 0..6 {
            self.params[op].gaindst = 0;
            self.params[op].phase = 0;
        }
    }

    pub fn keyup(&mut self) {
        for env in &mut self.env {
            env.keyup();
        }
        self.pitchenv.keyup();
        self.keydown = false;
    }

    pub fn is_finished(&self) -> bool {
        if self.keydown {
            return false;
        }
        self.env.iter().all(|env| env.is_finished())
    }

    pub fn set_glide(&mut self, start_offset: i32, step: i32) {
        self.glide_offset = start_offset;
        self.glide_step = step;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute_block(
        &mut self,
        buf: &mut [i32; 64],
        scratch: &mut [i32; 128],
        lfo_val: i32,
        lfo_delay: i32,
        ctrl: &FmCtrl,
        mod_cache: &mut FmModCache,
        freq_lut: &FreqLut,
    ) {
        let pmd = (self.pitchmoddepth as u32).wrapping_mul(lfo_delay as u32);
        let senslfo = self
            .pitchmodsens
            .wrapping_mul(lfo_val.wrapping_sub(1 << 23));
        let pmd1 = (((pmd as i64) * (senslfo as i64)) >> 39).cast_abs();
        let wheel_lfo = if self.pitchmodsens != 0 {
            self.pitchmodsens
        } else {
            10
        }
        .wrapping_mul(lfo_val.wrapping_sub(1 << 23));
        let pmd2 = (((ctrl.pitch_mod as i64) * (wheel_lfo as i64)) >> 14).cast_abs();
        let mut pitchmod = pmd1.max(pmd2);
        pitchmod = self.pitchenv.sample_block().wrapping_add(if wheel_lfo < 0 {
            pitchmod.wrapping_neg()
        } else {
            pitchmod
        });

        let mut pb = ctrl.pitchbend - 0x2000;
        if pb != 0 && ctrl.pitchstep == 0 {
            if pb >= 0 {
                pb = ((pb as i64) * 2048 * ctrl.pitchrangeup as i64 / 12) as i32;
            } else {
                pb = ((pb as i64) * 2048 * ctrl.pitchrangedn as i64 / 12) as i32;
            }
        }
        let pitchbase = pb.wrapping_add(ctrl.mastertune);
        pitchmod = pitchmod.wrapping_add(pitchbase);
        if self.glide_offset != 0 {
            pitchmod = pitchmod.wrapping_add(self.glide_offset);
            if self.glide_offset > 0 {
                self.glide_offset -= self.glide_step;
                if self.glide_offset < 0 {
                    self.glide_offset = 0;
                }
            } else {
                self.glide_offset += self.glide_step;
                if self.glide_offset > 0 {
                    self.glide_offset = 0;
                }
            }
        }

        let lfo_val = (1 << 24) - lfo_val;
        let amod_1 = (((self.ampmoddepth as i64 * lfo_delay as i64) >> 8) as u32) as i64;
        let amod_1 = ((amod_1 * lfo_val as i64) >> 24) as u32;
        let amod_2 = ((ctrl.amp_mod as i64 * lfo_val as i64) >> 7) as u32;
        let mut amd_mod = amod_1.max(amod_2);
        let amod_3 = ((ctrl.eg_mod + 1) << 17) as u32;
        amd_mod = ((1u32 << 24).wrapping_sub(amod_3)).max(amd_mod);

        if pitchmod != self.freq_pitch[0] {
            self.freq_valid &= self.fixed_ops;
        }
        if pitchbase != self.freq_pitch[1] {
            self.freq_valid &= !self.fixed_ops;
        }
        self.freq_pitch = [pitchmod, pitchbase];
        let changed = ctrl.opswitch & !self.freq_valid;
        let mut cached_sensitivity = 0u8;
        let mut cached_attenuation = 0u32;
        for op in 0..6 {
            self.params[op].gaincur = self.params[op].gaindst;
            if ctrl.opswitch & (1u8 << op) != 0 {
                if changed & (1u8 << op) != 0 {
                    let pitch_input =
                        self.basepitch[op].wrapping_add(if self.fixed_ops & (1u8 << op) != 0 {
                            pitchbase
                        } else {
                            pitchmod
                        });
                    self.params[op].freq = freq_lut.lookup(pitch_input);
                }
                let mut level = self.env[op].sample_block();
                if self.ampmodsens[op] != 0 {
                    if self.ampmodsens[op] != cached_sensitivity {
                        let sensitivity = self.ampmodsens[op];
                        if mod_cache.attenuation[sensitivity as usize] == 0
                            || mod_cache.input[sensitivity as usize] != amd_mod
                        {
                            let sensamp = (((amd_mod as u64)
                                * AMPMODSENS_TAB[sensitivity as usize] as u64)
                                >> 24) as u32;
                            let exponent = 204_682_035i32.wrapping_add((sensamp * 112 / 25) as i32);
                            mod_cache.attenuation[sensitivity as usize] =
                                fm_exp2_fixed(((exponent as i64 * 1_549_082_005) >> 30) as i32, 0);
                            mod_cache.input[sensitivity as usize] = amd_mod;
                        }
                        cached_attenuation = mod_cache.attenuation[sensitivity as usize];
                        cached_sensitivity = sensitivity;
                    }
                    let ldiff =
                        (((level as u64) * ((cached_attenuation as u64) << 4)) >> 28) as i32;
                    level = level.wrapping_sub(ldiff);
                }
                self.params[op].gaindst = level;
            } else {
                self.env[op].sample_block();
                self.params[op].gaindst = 0;
            }
        }
        self.freq_valid |= ctrl.opswitch;
        dx7core_compute_64(
            buf,
            scratch,
            &mut self.params,
            self.algorithm,
            &mut self.fb_buf,
            self.fb_shift,
        );
    }
}

trait CastAbs {
    fn cast_abs(self) -> i32;
}
impl CastAbs for i64 {
    fn cast_abs(self) -> i32 {
        (self as i32).abs()
    }
}

/// A single-voice raw FM core used for reference rendering and tests.
#[derive(Debug)]
pub struct FmVoiceCore {
    fs: u32,
    patch: FmPatch,
    started: bool,
    algorithm_override: Option<u8>,
    note: FmNote,
    lfo: FmLfo,
    ctrl: FmCtrl,
    mod_cache: FmModCache,
    freq_lut: FreqLut,
    pending: [i32; 64],
    pending_pos: usize,
    pending_len: usize,
}

impl FmVoiceCore {
    pub fn new(sample_rate: f32) -> Self {
        let fs = sample_rate.round().max(1.0) as u32;
        let patch = FmPatch {
            name: String::new(),
            operators: [super::voice::Operator::default(); 6],
            pitch_rates: [0; 4],
            pitch_levels: [50; 4],
            algorithm: 0,
            feedback: 0,
            osc_key_sync: false,
            lfo_speed: 0,
            lfo_delay: 0,
            lfo_pmd: 0,
            lfo_amd: 0,
            lfo_sync: false,
            lfo_waveform: 0,
            pitch_mod_sensitivity: 0,
            transpose: 24,
        };
        Self {
            fs,
            patch,
            started: false,
            algorithm_override: None,
            note: FmNote::new(fs),
            lfo: FmLfo::default(),
            ctrl: FmCtrl::default(),
            mod_cache: FmModCache::default(),
            freq_lut: FreqLut::new(fs).expect("unsupported FM sample rate"),
            pending: [0; 64],
            pending_pos: 0,
            pending_len: 0,
        }
    }

    pub fn set_patch(&mut self, patch: &FmPatch) {
        self.patch = patch.clone();
        let lfo_params = [
            patch.lfo_speed,
            patch.lfo_delay,
            patch.lfo_pmd,
            patch.lfo_amd,
            patch.lfo_sync as u8,
            patch.lfo_waveform,
        ];
        self.lfo.reset(&lfo_params, self.fs, 64);
        self.started = false;
        self.pending_pos = 0;
        self.pending_len = 0;
    }

    pub fn set_algorithm(&mut self, algorithm: u8) {
        let algorithm = algorithm & 31;
        self.algorithm_override = Some(algorithm);
        if self.started {
            self.note.algorithm = algorithm as i32;
        }
    }

    pub fn note_on(&mut self, midi: u8, velocity: u8) {
        let pitch = midi as i32 + self.patch.transpose as i32 - 24;
        if !(0..=127).contains(&pitch) {
            return;
        }
        self.lfo.keydown();
        let velocity = ((velocity as u32 * 100) >> 7) as u8;
        self.note
            .init(&self.patch, pitch as u8, velocity, 0, self.fs);
        if let Some(algorithm) = self.algorithm_override {
            self.note.algorithm = algorithm as i32;
        }
        if self.patch.osc_key_sync {
            self.note.oscsync();
        }
        self.started = true;
        self.pending_pos = 0;
        self.pending_len = 0;
    }

    pub fn note_off(&mut self) {
        if self.started {
            self.note.keyup();
        }
    }

    pub fn is_active(&self) -> bool {
        self.started && !self.note.is_finished()
    }

    pub fn render_raw(&mut self, out: &mut [i32]) {
        let mut copied = 0;
        while copied < out.len() {
            if self.pending_pos == self.pending_len {
                let lfo_val = self.lfo.sample_block();
                let lfo_delay = self.lfo.delay();
                if self.started && !self.note.is_finished() {
                    let mut scratch = [0i32; 128];
                    self.note.compute_block(
                        &mut self.pending,
                        &mut scratch,
                        lfo_val,
                        lfo_delay,
                        &self.ctrl,
                        &mut self.mod_cache,
                        &self.freq_lut,
                    );
                } else {
                    self.pending.fill(0);
                }
                self.pending_pos = 0;
                self.pending_len = 64;
            }
            let take = (self.pending_len - self.pending_pos).min(out.len() - copied);
            out[copied..copied + take]
                .copy_from_slice(&self.pending[self.pending_pos..self.pending_pos + take]);
            self.pending_pos += take;
            copied += take;
        }
    }
}
