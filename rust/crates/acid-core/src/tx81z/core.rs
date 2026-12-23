//! Fixed-point four-operator TX81Z voice core.
//!
//! The fixed-point scaffolding follows the same Apache-2.0 MSFA-derived
//! reference as `fm::core` (see `NOTICE`), reduced to four operators and eight
//! waveforms. The TX81Z has no pitch EG; pitch LFO is PMD only.
//!
//! # Operator order
//!
//! Engine operator indices `0..=3` are `[OP4, OP3, OP2, OP1]`: index 0 is the
//! feedback operator OP4 and index 3 is OP1, the carrier at the bottom of the
//! common chains. That is the same convention as `fm::core`, where index 0 is
//! the feedback operator. [`Tx81zPatch::operators`] is stored in the wire
//! order `[OP4, OP2, OP3, OP1]`, so [`PATCH_TO_ENGINE`] is the one mapping
//! between the two.
//!
//! # Algorithms
//!
//! [`ALGORITHMS`] holds the eight standard Yamaha four-operator routing
//! graphs shared by the DX11/DX21/TX81Z/V50, in manual numbering 1..=8
//! (`algorithm` byte 0..=7). Each byte uses the FM core's flag layout: bits
//! 0-1 output bus, bit 2 add to that bus, bits 4-5 input bus, and bits 6-7
//! mark the feedback operator. Feedback is always on OP4.

use super::patch::{Tx81zOperator, Tx81zPatch, Tx81zWave};
use super::wave::mk_wave;
use crate::fm::tables::{FM_Q30_ONE, FreqLut, dx7_outlvl, fm_exp2_fixed, k_log2_q24};
use crate::fm::{FmCtrl, FmEnvelope, FmLfo};

const ENV_MAX: i32 = 1 << 14;
const TX81Z_OPS: usize = 4;

/// The eight standard four-operator algorithms, in the Yamaha
/// DX11/DX21/TX81Z/V50 numbering (manual 1..=8, stored byte 0..=7).
#[rustfmt::skip]
pub const ALGORITHMS: [[u8; 4]; 8] = [
    // 1: OP4 -> OP3 -> OP2 -> OP1 (carrier OP1)
    [0xc1, 0x11, 0x11, 0x14],
    // 2: (OP4 + OP3) -> OP2 -> OP1 (carrier OP1)
    [0xc1, 0x05, 0x11, 0x14],
    // 3: (OP4 + (OP3 -> OP2)) -> OP1 (carrier OP1)
    [0xc1, 0x02, 0x25, 0x14],
    // 4: ((OP4 -> OP3) + OP2) -> OP1 (carrier OP1)
    [0xc1, 0x12, 0x06, 0x24],
    // 5: (OP4 -> OP3) + (OP2 -> OP1) (carriers OP3 + OP1)
    [0xc1, 0x10, 0x01, 0x14],
    // 6: OP4 -> OP3, OP2, OP1 (carriers OP3 + OP2 + OP1)
    [0xc1, 0x10, 0x14, 0x14],
    // 7: OP4 -> OP3 plus carriers OP3, OP2, OP1 (carriers OP3 + OP2 + OP1)
    [0xc1, 0x10, 0x04, 0x04],
    // 8: OP4 + OP3 + OP2 + OP1 (all carriers)
    [0xc4, 0x04, 0x04, 0x04],
];

/// The routing byte table row for one algorithm (0..=7).
pub fn algorithm_flags(algorithm: u8) -> [u8; 4] {
    ALGORITHMS[(algorithm & 7) as usize]
}

/// Maps a [`Tx81zPatch::operators`] slot (wire order `[OP4, OP2, OP3, OP1]`)
/// to the engine's operator index order `[OP4, OP3, OP2, OP1]`.
const PATCH_TO_ENGINE: [usize; 4] = [0, 2, 1, 3];

/// TX81Z pitch modulation sensitivity 0..=7, in the FM core's log units.
const PITCHMODSENS_TAB: [i32; 8] = [0, 10, 20, 33, 55, 92, 153, 255];
/// Whether an operator receives the LFO's amplitude modulation (AME is on/off).
const AMPMODSENS_TAB: [u32; 2] = [0, 16_777_216];

/// Coarse-ratio permutation from the TX81Z firmware (`D_B4EA`); the low two
/// bits pick one of the four sub-multipliers below, the upper bits the
/// integer/fractional multiple.
const D_B4EA: [u8; 64] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0A, 0x0B, 0x10, 0x0D, 0x0E,
    0x14, 0x0F, 0x11, 0x18, 0x12, 0x13, 0x1C, 0x15, 0x16, 0x20, 0x19, 0x17, 0x24, 0x1A, 0x1D, 0x28,
    0x1B, 0x1E, 0x2C, 0x21, 0x30, 0x1F, 0x22, 0x25, 0x34, 0x23, 0x38, 0x29, 0x26, 0x3C, 0x2D, 0x27,
    0x2A, 0x31, 0x2E, 0x2B, 0x35, 0x32, 0x2F, 0x39, 0x36, 0x33, 0x3D, 0x3A, 0x37, 0x3E, 0x3B, 0x3F,
];
/// Fractional sub-multipliers from the firmware (`D_A2A8` / 100).
const RATIO_SUB: [f32; 4] = [1.00, 1.41, 1.57, 1.73];
/// EG Shift codes 0..=3 correspond to off (full 96 dB), 48, 24, 12 dB.
const EG_SHIFT_DB: [i32; 4] = [96, 48, 24, 12];

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tx81zOpParams {
    pub gaincur: i32,
    pub gaindst: i32,
    pub freq: i32,
    pub phase: i32,
    pub wave: Tx81zWave,
}

/// Per-voice cache of the amplitude-modulation attenuation, indexed by the
/// 0/1 operator amplitude-modulation enable.
#[derive(Copy, Clone, Debug, Default)]
pub struct Tx81zModCache {
    input: [u32; 2],
    attenuation: [u32; 2],
}

fn phase_add(phase: i32, delta: i32) -> i32 {
    phase.wrapping_add(delta)
}

fn phase_advance_block_64(phase: i32, frequency: i32) -> i32 {
    (phase as u32)
        .wrapping_add((frequency as u32).wrapping_mul(64))
        .wrapping_add(0) as i32
}

#[allow(clippy::too_many_arguments)]
fn compute_64(
    output: &mut [i32],
    input: &[i32],
    mut phase: i32,
    freq: i32,
    mut gaincur: i32,
    gaindst: i32,
    add: bool,
    wave: Tx81zWave,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    if add {
        for (i, out) in output.iter_mut().enumerate().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = out.wrapping_add(mk_wave(phase_add(phase, input[i]), gaincur, wave));
            phase = phase_add(phase, freq);
        }
    } else {
        for (i, out) in output.iter_mut().enumerate().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = mk_wave(phase_add(phase, input[i]), gaincur, wave);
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
    wave: Tx81zWave,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    if add {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = out.wrapping_add(mk_wave(phase, gaincur, wave));
            phase = phase_add(phase, freq);
        }
    } else {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            *out = mk_wave(phase, gaincur, wave);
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
    wave: Tx81zWave,
) {
    let dgain = (gaindst - gaincur + 32) >> 6;
    let mut y0 = fb_buf[0];
    let mut y = fb_buf[1];
    if add {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            let scaled_fb = (y0.wrapping_add(y)) >> (fb_shift + 1);
            y0 = y;
            y = mk_wave(phase_add(phase, scaled_fb), gaincur, wave);
            *out = out.wrapping_add(y);
            phase = phase_add(phase, freq);
        }
    } else {
        for out in output.iter_mut().take(64) {
            gaincur = gaincur.wrapping_add(dgain);
            let scaled_fb = (y0.wrapping_add(y)) >> (fb_shift + 1);
            y0 = y;
            y = mk_wave(phase_add(phase, scaled_fb), gaincur, wave);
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

/// Render one 64-sample block of the four-operator TX81Z graph.
pub fn tx81z_core_compute_64(
    output: &mut [i32; 64],
    scratch: &mut [i32; 128],
    params: &mut [Tx81zOpParams; 4],
    algorithm: i32,
    fb_buf: &mut [i32; 2],
    feedback_shift: i32,
) {
    let k_level_thresh = ENV_MAX - 100;
    let mut has_contents = [false; 3];
    let fb_on = feedback_shift < 16;
    let algorithm = algorithm & 7;
    let alg = ALGORITHMS[algorithm as usize];
    let mut op = 0usize;
    while op < TX81Z_OPS {
        let flags = alg[op] as i32;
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
            let wave = params[op].wave;
            if !has_input {
                if (flags & 0xc0) == 0xc0 && fb_on {
                    compute_fb_64(
                        &mut block,
                        params[op].phase,
                        params[op].freq,
                        gain1,
                        gain2,
                        fb_buf,
                        feedback_shift,
                        add,
                        wave,
                    );
                } else {
                    compute_pure_64(
                        &mut block,
                        params[op].phase,
                        params[op].freq,
                        gain1,
                        gain2,
                        add,
                        wave,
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
                    wave,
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
        let param = &mut params[op];
        param.phase = phase_advance_block_64(param.phase, param.freq);
        op += 1;
    }
    if !has_contents[0] {
        output.fill(0);
    }
}

fn dx7_rate(rate: u8, max: u8) -> u8 {
    ((u16::from(rate.min(max)) * 99) / u16::from(max)) as u8
}

fn dx7_level(level: u8) -> u8 {
    ((u16::from(level.min(15)) * 99) / 15) as u8
}

fn rate_scale(midi: i32, sensitivity: u8) -> i32 {
    let x = (midi / 3 - 7).clamp(0, 31);
    (i32::from(sensitivity) * x) >> 3
}

fn velocity_offset(velocity: u8, sensitivity: u8) -> i32 {
    if sensitivity == 0 {
        return 0;
    }
    let drop = 100 - i32::from(velocity.min(100));
    -((drop * i32::from(sensitivity) * 4) / 7) * 8
}

fn level_scale_offset(midi: i32, sensitivity: u8) -> i32 {
    if sensitivity == 0 {
        return 0;
    }
    let above = (midi - 60).max(0);
    (i32::from(sensitivity) * above) / 64
}

/// The operator's ratio/fixed frequency in Q24 log2-hertz units.
fn osc_freq(notelogfreq: i32, oper: &Tx81zOperator) -> i32 {
    if oper.fixed {
        let coarse = (oper.ratio_coarse & 0x3f) >> 2;
        let high = if coarse == 0 {
            8
        } else {
            u32::from(coarse) * 16
        };
        let units = (high + u32::from(oper.freq_fine & 0x0f)).min(255);
        // Fixed frequency = units * 2^range Hz (manual p. 18).
        let hz_log = k_log2_q24(units << 24);
        hz_log.wrapping_add(i32::from(oper.fixed_range.min(7)) << 24)
    } else {
        let mut logfreq = notelogfreq;
        // TX81Z detune 0..=6 with 3 in the centre; map it onto the FM core's
        // 0..=14 detune scale so the same MSFA detune curve applies.
        let detune = i32::from(oper.detune.min(6)) * 2 + 1;
        if detune != 7 {
            let exponent = -(((logfreq as i64).wrapping_mul(425_201_762) >> 30) as i32);
            let decay = fm_exp2_fixed(((exponent as i64 * 1_549_082_005) >> 30) as i32, 30);
            let ratio = ((decay as i64 * 3_205_886) >> 30) as i32;
            logfreq = logfreq.wrapping_add(
                (ratio as i64 * logfreq as i64 * (detune as i64 - 7) / FM_Q30_ONE as i64) as i32,
            );
        }
        logfreq.wrapping_add(ratio_logfreq(oper))
    }
}

/// Ratio-mode frequency offset in Q24 log2 units, from the firmware mapping:
/// the coarse byte selects a multiple (0.5 for the top bits zero, else the
/// integer) and a `[1.00, 1.41, 1.57, 1.73]` sub-multiplier, with the 4-bit
/// fine field adding sixteenths to the multiple.
fn ratio_logfreq(oper: &Tx81zOperator) -> i32 {
    let c = D_B4EA[(oper.ratio_coarse & 0x3f) as usize];
    let high = c >> 2;
    let mut multiple = if high == 0 { 0.5 } else { f32::from(high) };
    multiple += f32::from(oper.freq_fine & 0x0f) / 16.0;
    let ratio = multiple * RATIO_SUB[(c & 3) as usize];
    let q24 = (ratio * ((1u32 << 24) as f32)).round().max(1.0) as u32;
    k_log2_q24(q24)
}

/// Compress an operator's envelope attenuation swing to its EG Shift range.
/// `gain` runs 0 (loudest) to `ENV_MAX` (silence); `peak` is the gain at the
/// envelope's maximum. A shift of 96 dB is the full, unmodified envelope.
fn compress_eg_shift(gain: i32, peak: i32, range_db: i32) -> i32 {
    let gain = gain.clamp(peak, ENV_MAX);
    if range_db >= 96 {
        return gain;
    }
    peak + (((gain - peak) as i64 * i64::from(range_db)) / 96) as i32
}

#[derive(Clone, Debug)]
pub struct Tx81zNote {
    pub env: [FmEnvelope; 4],
    pub params: [Tx81zOpParams; 4],
    pub basepitch: [i32; 4],
    pub freq_pitch: [i32; 2],
    pub ampmodsens: [u8; 4],
    pub fixed_ops: u8,
    pub freq_valid: u8,
    pub fb_buf: [i32; 2],
    pub fb_shift: i32,
    pub algorithm: i32,
    pub pitchmoddepth: i32,
    pub pitchmodsens: i32,
    pub ampmoddepth: i32,
    pub glide_offset: i32,
    pub glide_step: i32,
    pub keydown: bool,
    shift_peak: [i32; 4],
    shift_range: [i32; 4],
}

impl Default for Tx81zNote {
    fn default() -> Self {
        Self {
            env: [FmEnvelope::default(); 4],
            params: [Tx81zOpParams::default(); 4],
            basepitch: [0; 4],
            freq_pitch: [0; 2],
            ampmodsens: [0; 4],
            fixed_ops: 0,
            freq_valid: 0,
            fb_buf: [0; 2],
            fb_shift: 16,
            algorithm: 0,
            pitchmoddepth: 0,
            pitchmodsens: 0,
            ampmoddepth: 0,
            glide_offset: 0,
            glide_step: 0,
            keydown: false,
            shift_peak: [0; 4],
            shift_range: [96; 4],
        }
    }
}

impl Tx81zNote {
    pub fn new(_sample_rate: u32) -> Self {
        Self::default()
    }

    /// Initialise a note from a parsed TX81Z voice. `midi` is already transposed.
    pub fn init(
        &mut self,
        patch: &Tx81zPatch,
        midi: u8,
        velocity: u8,
        cents: i32,
        sample_rate: u32,
    ) {
        let notelogfreq = 50_857_777i32
            .wrapping_add(((midi as i32) << 24) / 12)
            .wrapping_add(((i64::from(cents) * (1 << 24)) / 1200) as i32);
        self.fixed_ops = 0;
        self.freq_valid = 0;
        self.freq_pitch = [0, 0];
        for (op, patch_slot) in PATCH_TO_ENGINE.into_iter().enumerate() {
            let oper = &patch.operators[patch_slot];
            let mut outlvl = dx7_outlvl(oper.output_level);
            outlvl -= level_scale_offset(i32::from(midi), oper.level_scaling);
            outlvl = outlvl.clamp(0, 127) << 5;
            outlvl += velocity_offset(velocity, oper.key_velocity_sensitivity);
            outlvl = outlvl.max(0);
            let rates = [
                dx7_rate(oper.eg_rates[0], 31),
                dx7_rate(oper.eg_rates[1], 31),
                dx7_rate(oper.eg_rates[2], 31),
                dx7_rate(oper.eg_rates[3], 15),
            ];
            let levels = [99, dx7_level(oper.eg_level), 0, 0];
            self.env[op].set(
                rates,
                levels,
                outlvl,
                rate_scale(i32::from(midi), oper.rate_scaling),
                sample_rate,
            );
            let peak_level = (((dx7_outlvl(99) >> 1) << 6) + outlvl - 4256).max(16) << 16;
            self.shift_peak[op] = (ENV_MAX - (peak_level >> 14)).max(0);
            self.shift_range[op] = EG_SHIFT_DB[oper.eg_shift.min(3) as usize];
            self.basepitch[op] = osc_freq(notelogfreq, oper);
            self.ampmodsens[op] = oper.amp_mod_sensitivity.min(1);
            self.params[op].wave = oper.waveform;
            if oper.fixed {
                self.fixed_ops |= 1u8 << op;
            }
            self.params[op].phase = 0;
            self.params[op].gaindst = 0;
        }
        self.algorithm = i32::from(patch.algorithm & 7);
        self.fb_shift = if patch.feedback != 0 {
            8 - i32::from(patch.feedback & 7)
        } else {
            16
        };
        self.pitchmoddepth = (i32::from(patch.lfo_pmd) * 165) >> 6;
        self.pitchmodsens = PITCHMODSENS_TAB[(patch.pitch_mod_sensitivity & 7) as usize];
        self.ampmoddepth = (i32::from(patch.lfo_amd) * 165) >> 6;
        self.glide_offset = 0;
        self.glide_step = 0;
        self.keydown = true;
    }

    pub fn oscsync(&mut self) {
        for op in 0..TX81Z_OPS {
            self.params[op].gaindst = 0;
            self.params[op].phase = 0;
        }
    }

    pub fn keyup(&mut self) {
        for env in &mut self.env {
            env.keyup();
        }
        self.keydown = false;
    }

    pub fn is_finished(&self) -> bool {
        if self.keydown {
            return false;
        }
        self.env.iter().all(|env| env.is_finished())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute_block(
        &mut self,
        buf: &mut [i32; 64],
        scratch: &mut [i32; 128],
        lfo_val: i32,
        lfo_delay: i32,
        ctrl: &FmCtrl,
        mod_cache: &mut Tx81zModCache,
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
        // No pitch EG on the TX81Z: pitch LFO is PMD only.
        pitchmod = if wheel_lfo < 0 {
            pitchmod.wrapping_neg()
        } else {
            pitchmod
        };

        let mut pb = ctrl.pitchbend - 0x2000;
        if pb != 0 && ctrl.pitchstep == 0 {
            if pb >= 0 {
                pb = ((pb as i64) * 2048 * i64::from(ctrl.pitchrangeup) / 12) as i32;
            } else {
                pb = ((pb as i64) * 2048 * i64::from(ctrl.pitchrangedn) / 12) as i32;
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
        for op in 0..TX81Z_OPS {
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
                    let sensitivity = usize::from(self.ampmodsens[op]);
                    if mod_cache.attenuation[sensitivity] == 0
                        || mod_cache.input[sensitivity] != amd_mod
                    {
                        let sensamp =
                            (((amd_mod as u64) * AMPMODSENS_TAB[sensitivity] as u64) >> 24) as u32;
                        let exponent = 204_682_035i32.wrapping_add((sensamp * 112 / 25) as i32);
                        mod_cache.attenuation[sensitivity] =
                            fm_exp2_fixed(((exponent as i64 * 1_549_082_005) >> 30) as i32, 0);
                        mod_cache.input[sensitivity] = amd_mod;
                    }
                    let attenuation = mod_cache.attenuation[sensitivity];
                    let ldiff = (((level as u64) * ((attenuation as u64) << 4)) >> 28) as i32;
                    level = level.wrapping_sub(ldiff);
                }
                let gain = ENV_MAX - (level >> 14);
                let compressed = compress_eg_shift(
                    gain.max(self.shift_peak[op]),
                    self.shift_peak[op],
                    self.shift_range[op],
                );
                self.params[op].gaindst = (ENV_MAX - compressed) << 14;
            } else {
                self.env[op].sample_block();
                self.params[op].gaindst = 0;
            }
        }
        self.freq_valid |= ctrl.opswitch;
        tx81z_core_compute_64(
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

/// A single-voice raw TX81Z core used for reference rendering and tests.
#[derive(Debug)]
pub struct Tx81zVoiceCore {
    fs: u32,
    patch: Tx81zPatch,
    started: bool,
    note: Tx81zNote,
    lfo: FmLfo,
    ctrl: FmCtrl,
    mod_cache: Tx81zModCache,
    freq_lut: FreqLut,
    pending: [i32; 64],
    pending_pos: usize,
    pending_len: usize,
}

impl Tx81zVoiceCore {
    pub fn new(sample_rate: f32) -> Self {
        let fs = sample_rate.round().max(1.0) as u32;
        let patch = super::patch::default_patch();
        let mut lfo = FmLfo::default();
        let params = [
            patch.lfo_speed,
            patch.lfo_delay,
            patch.lfo_pmd,
            patch.lfo_amd,
            u8::from(patch.lfo_sync),
            patch.lfo_waveform,
        ];
        lfo.reset(&params, fs, 64);
        Self {
            fs,
            patch,
            started: false,
            note: Tx81zNote::new(fs),
            lfo,
            ctrl: FmCtrl::default(),
            mod_cache: Tx81zModCache::default(),
            freq_lut: FreqLut::new(fs).expect("unsupported TX81Z sample rate"),
            pending: [0; 64],
            pending_pos: 0,
            pending_len: 0,
        }
    }

    pub fn set_patch(&mut self, patch: &Tx81zPatch) {
        self.patch = patch.clone();
        let lfo_params = [
            patch.lfo_speed,
            patch.lfo_delay,
            patch.lfo_pmd,
            patch.lfo_amd,
            u8::from(patch.lfo_sync),
            patch.lfo_waveform,
        ];
        self.lfo.reset(&lfo_params, self.fs, 64);
        self.started = false;
        self.pending_pos = 0;
        self.pending_len = 0;
    }

    pub fn note_on(&mut self, midi: u8, velocity: u8) {
        let pitch = midi as i32 + i32::from(self.patch.transpose) - 24;
        if !(0..=127).contains(&pitch) {
            return;
        }
        self.lfo.keydown();
        let velocity = ((velocity as u32 * 100) >> 7) as u8;
        self.note
            .init(&self.patch, pitch as u8, velocity, 0, self.fs);
        self.started = true;
        self.pending_pos = 0;
        self.pending_len = 0;
    }

    pub fn note_off(&mut self) {
        if self.started {
            self.note.keyup();
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_patch(algorithm: u8) -> Tx81zPatch {
        let mut patch = super::super::patch::default_patch();
        patch.algorithm = algorithm;
        patch.feedback = 0;
        for op in &mut patch.operators {
            op.waveform = Tx81zWave::Sine;
            op.fixed = false;
            op.fixed_range = 0;
            op.freq_fine = 0;
            op.ratio_coarse = 4; // ratio 1.00
            op.detune = 3;
            op.eg_rates = [31, 31, 0, 15];
            op.eg_level = 15;
            op.level_scaling = 0;
            op.rate_scaling = 0;
            op.amp_mod_sensitivity = 0;
            op.eg_bias_sensitivity = 0;
            op.key_velocity_sensitivity = 0;
            op.output_level = 0;
            op.eg_shift = 0; // off = full 96 dB envelope range
        }
        patch
    }

    fn render(patch: &Tx81zPatch, midi: u8, samples: usize) -> Vec<i32> {
        let mut core = Tx81zVoiceCore::new(44_100.0);
        core.set_patch(patch);
        core.note_on(midi, 100);
        let mut out = vec![0i32; samples];
        core.render_raw(&mut out);
        out
    }

    fn is_silent(patch: &Tx81zPatch) -> bool {
        render(patch, 60, 4096).iter().all(|&sample| sample == 0)
    }

    #[test]
    fn algorithm_table_pins_the_eight_manual_graphs() {
        let expected: [[u8; 4]; 8] = [
            [0xc1, 0x11, 0x11, 0x14],
            [0xc1, 0x05, 0x11, 0x14],
            [0xc1, 0x02, 0x25, 0x14],
            [0xc1, 0x12, 0x06, 0x24],
            [0xc1, 0x10, 0x01, 0x14],
            [0xc1, 0x10, 0x14, 0x14],
            [0xc1, 0x10, 0x04, 0x04],
            [0xc4, 0x04, 0x04, 0x04],
        ];
        assert_eq!(ALGORITHMS, expected);
        for (i, row) in expected.iter().enumerate() {
            assert_eq!(algorithm_flags(i as u8), *row);
        }
        // Algorithm bytes wrap at the 8-entry catalogue.
        assert_eq!(algorithm_flags(8), expected[0]);
    }

    #[test]
    fn a_note_renders_non_silent_at_the_right_fundamental() {
        let mut patch = test_patch(7); // algorithm 8: all operators are carriers
        patch.operators[3].output_level = 99; // OP1
        let out = render(&patch, 69, 44_100); // A4 = 440 Hz
        let peak = out.iter().map(|sample| sample.abs()).max().unwrap();
        assert!(
            peak > 100_000,
            "a held note should be non-silent, peak {peak}"
        );

        // Count upward zero crossings after the first 4096 samples have
        // settled, giving the fundamental frequency.
        let tail = &out[4096..];
        let crossings = tail
            .windows(2)
            .filter(|pair| pair[0] <= 0 && pair[1] > 0)
            .count();
        let seconds = tail.len() as f32 / 44_100.0;
        let hz = crossings as f32 / seconds;
        assert!((hz - 440.0).abs() < 3.0, "expected ~440 Hz, got {hz}");
    }

    #[test]
    fn algorithm_change_moves_operators_between_modulator_and_carrier() {
        // OP4 is the feedback modulator in algorithms 1..7 and a carrier only
        // in algorithm 8: with only OP4 audible, 1..7 must be silent.
        let mut op4_only = test_patch(0);
        op4_only.operators[0].output_level = 99; // OP4
        for algorithm in 0..7u8 {
            let mut patch = op4_only.clone();
            patch.algorithm = algorithm;
            assert!(
                is_silent(&patch),
                "OP4 alone is a modulator in algorithm {}",
                algorithm + 1
            );
        }
        let mut patch = op4_only.clone();
        patch.algorithm = 7;
        assert!(!is_silent(&patch), "OP4 is a carrier in algorithm 8");

        // OP1 is the carrier at the bottom of algorithm 1's chain.
        let mut op1_only = test_patch(0);
        op1_only.operators[3].output_level = 99; // OP1
        assert!(!is_silent(&op1_only), "OP1 is a carrier in algorithm 1");

        // OP3 is a modulator in algorithm 1 and a carrier in algorithm 5.
        let mut op3_only = test_patch(0);
        op3_only.operators[2].output_level = 99; // OP3
        assert!(is_silent(&op3_only), "OP3 modulates OP2 in algorithm 1");
        let mut alg5 = op3_only.clone();
        alg5.algorithm = 4;
        assert!(!is_silent(&alg5), "OP3 is a carrier in algorithm 5");

        // OP2 is a modulator in algorithm 1 and a carrier in algorithm 7.
        let mut op2_only = test_patch(0);
        op2_only.operators[1].output_level = 99; // OP2
        assert!(is_silent(&op2_only), "OP2 modulates OP1 in algorithm 1");
        let mut alg7 = op2_only.clone();
        alg7.algorithm = 6;
        assert!(!is_silent(&alg7), "OP2 is a carrier in algorithm 7");
    }
}
