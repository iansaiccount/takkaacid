//! The TEXZY voice: its parsed parameter form and the VCED, ACED and 128-byte
//! VMEM wire layouts.
//!
//! The byte offsets are pinned from the Yamaha TX81Z Owner's Manual, "System
//! Exclusive Data Format" (pp. 67-75), and cross-checked against the TX81Z
//! firmware's `LOAD_VOICE` and `SEND_SYSEX_VMEM` routines and the factory bank
//! in `acid-app/texzy_banks/tx81z-factory-d.syx`.
//!
//! # Operator order
//!
//! All three voice wire formats store the four operators in the order
//! **OP4, OP2, OP3, OP1**: [`TexzyPatch::operators`] is indexed
//! `[OP4, OP2, OP3, OP1]`. The manual's VMEM table (p. 74) prints that order,
//! and the firmware's `LOAD_VOICE` maps the packed 10-byte operator blocks 1:1
//! into the VCED/ACED edit buffers. The manual's VCED/ACED tables (pp. 71-72)
//! print their operator labels as OP4, OP3, OP2, OP1, contradicting its own
//! VMEM table; the firmware mapping and the hardware's VMEM order govern.
//!
//! # What VMEM does not carry
//!
//! A few voice parameters are outside [`TexzyPatch`]: operator AM sensitivity
//! (AMS), the performance-ish VCED bytes (poly/mono, pitch-bend range,
//! portamento, foot-control volume, sustain/portamento/chorus switches, mod
//! wheel and breath-controller depths), the DX21-only pitch EG bytes, and the
//! ACED foot-controller pitch/amplitude depths. They are kept byte-for-byte in
//! [`PackedTexzyVoice`] (which is what a bank is made of); [`TexzyPatch::to_packed`]
//! writes them at the TEXZY INIT voice's documented defaults.
//!
//! There is no operator on/off bit in VMEM or in the 93-byte VCED payload
//! (the manual's VCED parameter 93 lies outside the 93-byte dump, and the
//! hardware keeps `OP_ENABLE` separately); a silent operator is modelled as an
//! `output_level` of 0.

/// Length of a packed TEXZY voice in the VMEM bank format, in bytes.
pub const VMEM_LEN: usize = 128;
/// Length of a VCED voice payload, in bytes.
pub const VCED_LEN: usize = 93;
/// Length of an ACED voice payload, in bytes.
pub const ACED_LEN: usize = 23;

// VMEM layout, manual pp. 74-75.
const VMEM_OP_STRIDE: usize = 10;
const VMEM_OP_EXTRA_BASE: usize = 73;
const VMEM_OP_EXTRA_STRIDE: usize = 2;
const VMEM_NAME: usize = 57;
const VMEM_PEG: usize = 67;
const VMEM_REVERB: usize = 81;
const VMEM_FC_PITCH: usize = 82;
const VMEM_FC_AMPLITUDE: usize = 83;

// VCED layout, manual p. 71-72. A 93-byte payload: 4 x 13-byte operator
// blocks, 25 common bytes (52..=76), the 10-character voice name (77..=86),
// and 6 unused-in-TX81Z pitch-EG bytes (87..=92).
const VCED_OP_STRIDE: usize = 13;
const VCED_ALGORITHM: usize = 52;
const VCED_FEEDBACK: usize = 53;
const VCED_LFO_SPEED: usize = 54;
const VCED_LFO_DELAY: usize = 55;
const VCED_LFO_PMD: usize = 56;
const VCED_LFO_AMD: usize = 57;
const VCED_LFO_SYNC: usize = 58;
const VCED_LFO_WAVE: usize = 59;
const VCED_PITCH_MOD_SENS: usize = 60;
const VCED_AMP_MOD_SENS: usize = 61;
const VCED_TRANSPOSE: usize = 62;
const VCED_POLY_MONO: usize = 63;
const VCED_PITCH_BEND_RANGE: usize = 64;
const VCED_PORTA_MODE: usize = 65;
const VCED_PORTA_TIME: usize = 66;
const VCED_FC_VOLUME: usize = 67;
const VCED_SUSTAIN: usize = 68;
const VCED_PORTA: usize = 69;
const VCED_CHORUS: usize = 70;
const VCED_MW_PITCH: usize = 71;
const VCED_MW_AMPLITUDE: usize = 72;
const VCED_BC_PITCH: usize = 73;
const VCED_BC_AMPLITUDE: usize = 74;
const VCED_BC_PITCH_BIAS: usize = 75;
const VCED_BC_EG_BIAS: usize = 76;
const VCED_NAME: usize = 77;
const VCED_PEG: usize = 87;

// ACED layout, manual p. 72. A 23-byte payload: 4 x 5-byte operator blocks
// [FIX, Fix Range, FINE (RATIO), OSW, SHFT], then Reverb Rate and the two
// foot-controller depths.
const ACED_OP_STRIDE: usize = 5;
const ACED_REVERB: usize = 20;
const ACED_FC_PITCH: usize = 21;
const ACED_FC_AMPLITUDE: usize = 22;

// The TEXZY INIT voice's values for the fields TexzyPatch does not model.
const AMS_DEFAULT: u8 = 0;
const PBR_DEFAULT: u8 = 2;
const PORTA_TIME_DEFAULT: u8 = 0;
const FC_VOLUME_DEFAULT: u8 = 99;
const SUSTAIN_DEFAULT: u8 = 1;
const MW_PITCH_DEFAULT: u8 = 50;
const MW_AMPLITUDE_DEFAULT: u8 = 0;
const BC_PITCH_DEFAULT: u8 = 0;
const BC_AMPLITUDE_DEFAULT: u8 = 0;
const BC_PITCH_BIAS_DEFAULT: u8 = 50;
const BC_EG_BIAS_DEFAULT: u8 = 0;
const PEG_DEFAULT: [u8; 6] = [99, 99, 99, 50, 50, 50];
const FC_PITCH_DEFAULT: u8 = 0;
const FC_AMPLITUDE_DEFAULT: u8 = 0;

/// The TEXZY's eight operator waveforms, in the manual's W1..W8 order
/// (p. 50, "Waveform Harmonic Content").
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TexzyWave {
    /// W1: sine, fundamental only.
    #[default]
    Sine,
    /// W2: odd partials, somewhat like a square wave.
    Odd,
    /// W3: even partials.
    Even,
    /// W4: partials 2, 3, 5, 7, ...
    Partials2357,
    /// W5: partials 2, 3, 5, 7, 9, ...; stronger partials than W4.
    Partials2357Strong,
    /// W6: partials 2, 3, 5, 6, 7, 9, 10, 11, ... (no 4, 8, ...).
    Partials235678,
    /// W7: partials 3, 4, 5, 7, 8, 9, ... (no 2, 6, 10, ...).
    Partials34578,
    /// W8: partials 3, 4, 5, 7, 8, 11, ... (no 2, 6, 8, 10, ...).
    Partials3457811,
}

impl TexzyWave {
    /// Every waveform the operator selector offers, in the manual's W1..W8 order.
    pub const ALL: [TexzyWave; 8] = [
        TexzyWave::Sine,
        TexzyWave::Odd,
        TexzyWave::Even,
        TexzyWave::Partials2357,
        TexzyWave::Partials2357Strong,
        TexzyWave::Partials235678,
        TexzyWave::Partials34578,
        TexzyWave::Partials3457811,
    ];

    /// Where this waveform sits in [`Self::ALL`]; also its wire value 0..=7.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every waveform is in ALL")
    }

    /// The waveform for a wire value 0..=7, clamped to the catalogue.
    pub fn from_u8(value: u8) -> Self {
        Self::ALL[(value as usize).min(Self::ALL.len() - 1)]
    }
}

/// One TEXZY operator's parameters.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TexzyOperator {
    /// ACED Operator Waveform (OSW), 0..=7.
    pub waveform: TexzyWave,
    /// ACED Fixed Frequency on/off (FIX).
    pub fixed: bool,
    /// ACED Fixed Frequency Range (Fix Range), 0..=7.
    pub fixed_range: u8,
    /// ACED Frequency Range Fine (FIN (RATIO)), 0..=15; the one 4-bit fine
    /// value the hardware stores per operator, shared by fixed and ratio modes.
    pub freq_fine: u8,
    /// VCED Frequency Coarse (CRS), 0..=63.
    pub ratio_coarse: u8,
    /// VCED Detune (DET), 0..=6 (center 3).
    pub detune: u8,
    /// VCED [AR, D1R, D2R, RR]: attack, decay 1, decay 2, release rates.
    pub eg_rates: [u8; 4],
    /// VCED D1L (D1R decay level), 0..=15.
    pub eg_level: u8,
    /// VCED Level Scaling (LS), 0..=99.
    pub level_scaling: u8,
    /// VCED Rate Scaling (RS), 0..=3.
    pub rate_scaling: u8,
    /// VCED Operator Amplitude Modulation Enable (AME), 0..=1.
    pub amp_mod_sensitivity: u8,
    /// VCED EG Bias Sensitivity (EBS), 0..=7.
    pub eg_bias_sensitivity: u8,
    /// VCED Key Velocity Sensitivity (KVS), 0..=7.
    pub key_velocity_sensitivity: u8,
    /// VCED Operator Output Level (OUT), 0..=99.
    pub output_level: u8,
    /// ACED EG Shift (SHFT), 0..=3 (96, 48, 24, 12 dB).
    pub eg_shift: u8,
}

/// A parsed TEXZY voice.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TexzyPatch {
    pub name: String,
    /// The four operators in wire order: `[OP4, OP2, OP3, OP1]`.
    pub operators: [TexzyOperator; 4],
    /// Algorithm, 0..=7.
    pub algorithm: u8,
    /// Feedback, 0..=7.
    pub feedback: u8,
    /// LFO speed, 0..=99.
    pub lfo_speed: u8,
    /// LFO delay, 0..=99.
    pub lfo_delay: u8,
    /// LFO pitch modulation depth, 0..=99.
    pub lfo_pmd: u8,
    /// LFO amplitude modulation depth, 0..=99.
    pub lfo_amd: u8,
    /// LFO key sync on/off.
    pub lfo_sync: bool,
    /// LFO waveform, 0..=3.
    pub lfo_waveform: u8,
    /// Pitch modulation sensitivity (PMS), 0..=7.
    pub pitch_mod_sensitivity: u8,
    /// Transpose, 0..=48 (middle C = 24).
    pub transpose: u8,
    /// Reverb rate, 0..=7 (0 = off, 7 = fastest).
    pub reverb_rate: u8,
}

/// A TEXZY voice in the packed 128-byte VMEM bank format.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PackedTexzyVoice(pub [u8; VMEM_LEN]);

#[cfg(feature = "serde")]
impl serde::Serialize for PackedTexzyVoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PackedTexzyVoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = <Vec<u8> as serde::Deserialize>::deserialize(deserializer)?;
        if bytes.len() != VMEM_LEN {
            return Err(serde::de::Error::custom(
                "packed TEXZY voice is not 128 bytes",
            ));
        }
        let mut arr = [0u8; VMEM_LEN];
        arr.copy_from_slice(&bytes);
        Ok(PackedTexzyVoice(arr))
    }
}

impl Default for PackedTexzyVoice {
    fn default() -> Self {
        Self([0u8; VMEM_LEN])
    }
}

fn trim_name(bytes: &[u8]) -> String {
    let mapped: Vec<u8> = bytes
        .iter()
        .take(10)
        .map(|&byte| {
            if (0x20..=0x7e).contains(&byte) {
                byte
            } else {
                b' '
            }
        })
        .collect();
    let start = mapped
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(mapped.len());
    let end = mapped
        .iter()
        .rposition(|&b| b != b' ')
        .map_or(start, |i| i + 1);
    String::from_utf8_lossy(&mapped[start..end]).into_owned()
}

fn pack_name(name: &str) -> [u8; 10] {
    let mut out = [b' '; 10];
    for (i, &byte) in name.as_bytes().iter().take(10).enumerate() {
        out[i] = if (0x20..=0x7e).contains(&byte) {
            byte
        } else {
            b' '
        };
    }
    out
}

impl TexzyPatch {
    /// Parse a voice from the packed 128-byte TEXZY VMEM layout (manual pp. 74-75).
    pub fn from_packed(packed: &PackedTexzyVoice) -> TexzyPatch {
        let b = &packed.0;
        let mut operators = [TexzyOperator::default(); 4];
        for (slot, op) in operators.iter_mut().enumerate() {
            let o = slot * VMEM_OP_STRIDE;
            let e = VMEM_OP_EXTRA_BASE + slot * VMEM_OP_EXTRA_STRIDE;
            *op = TexzyOperator {
                eg_rates: [
                    b[o] & 0x1f,
                    b[o + 1] & 0x1f,
                    b[o + 2] & 0x1f,
                    b[o + 3] & 0x0f,
                ],
                eg_level: b[o + 4] & 0x0f,
                level_scaling: b[o + 5] & 0x7f,
                amp_mod_sensitivity: (b[o + 6] >> 6) & 1,
                eg_bias_sensitivity: (b[o + 6] >> 3) & 7,
                key_velocity_sensitivity: b[o + 6] & 7,
                output_level: b[o + 7] & 0x7f,
                ratio_coarse: b[o + 8] & 0x3f,
                rate_scaling: (b[o + 9] >> 3) & 3,
                detune: b[o + 9] & 7,
                eg_shift: (b[e] >> 4) & 3,
                fixed: (b[e] >> 3) & 1 != 0,
                fixed_range: b[e] & 7,
                freq_fine: b[e + 1] & 0x0f,
                waveform: TexzyWave::from_u8((b[e + 1] >> 4) & 7),
            };
        }
        TexzyPatch {
            name: trim_name(&b[VMEM_NAME..VMEM_NAME + 10]),
            operators,
            algorithm: b[40] & 7,
            feedback: (b[40] >> 3) & 7,
            lfo_sync: (b[40] >> 6) & 1 != 0,
            lfo_speed: b[41] & 0x7f,
            lfo_delay: b[42] & 0x7f,
            lfo_pmd: b[43] & 0x7f,
            lfo_amd: b[44] & 0x7f,
            pitch_mod_sensitivity: (b[45] >> 4) & 7,
            lfo_waveform: b[45] & 3,
            transpose: b[46] & 0x3f,
            reverb_rate: b[VMEM_REVERB] & 7,
        }
    }

    /// Emit the voice in the packed 128-byte TEXZY VMEM layout.
    ///
    /// Fields [`TexzyPatch`] does not model are written at the TEXZY INIT
    /// voice's defaults; a bank of [`PackedTexzyVoice`]s is the lossless form.
    pub fn to_packed(&self) -> PackedTexzyVoice {
        let mut b = [0u8; VMEM_LEN];
        for (slot, op) in self.operators.iter().enumerate() {
            let o = slot * VMEM_OP_STRIDE;
            let e = VMEM_OP_EXTRA_BASE + slot * VMEM_OP_EXTRA_STRIDE;
            b[o] = op.eg_rates[0] & 0x1f;
            b[o + 1] = op.eg_rates[1] & 0x1f;
            b[o + 2] = op.eg_rates[2] & 0x1f;
            b[o + 3] = op.eg_rates[3] & 0x0f;
            b[o + 4] = op.eg_level & 0x0f;
            b[o + 5] = op.level_scaling & 0x7f;
            b[o + 6] = ((op.amp_mod_sensitivity & 1) << 6)
                | ((op.eg_bias_sensitivity & 7) << 3)
                | (op.key_velocity_sensitivity & 7);
            b[o + 7] = op.output_level & 0x7f;
            b[o + 8] = op.ratio_coarse & 0x3f;
            b[o + 9] = ((op.rate_scaling & 3) << 3) | (op.detune & 7);
            b[e] = ((op.eg_shift & 3) << 4) | ((op.fixed as u8) << 3) | (op.fixed_range & 7);
            b[e + 1] = ((op.waveform.index() as u8) << 4) | (op.freq_fine & 0x0f);
        }
        b[40] = (self.algorithm & 7) | ((self.feedback & 7) << 3) | ((self.lfo_sync as u8) << 6);
        b[41] = self.lfo_speed & 0x7f;
        b[42] = self.lfo_delay & 0x7f;
        b[43] = self.lfo_pmd & 0x7f;
        b[44] = self.lfo_amd & 0x7f;
        b[45] = ((self.pitch_mod_sensitivity & 7) << 4)
            | ((AMS_DEFAULT & 3) << 2)
            | (self.lfo_waveform & 3);
        b[46] = self.transpose & 0x3f;
        b[47] = PBR_DEFAULT;
        b[48] = SUSTAIN_DEFAULT << 2;
        b[49] = PORTA_TIME_DEFAULT;
        b[50] = FC_VOLUME_DEFAULT;
        b[51] = MW_PITCH_DEFAULT;
        b[52] = MW_AMPLITUDE_DEFAULT;
        b[53] = BC_PITCH_DEFAULT;
        b[54] = BC_AMPLITUDE_DEFAULT;
        b[55] = BC_PITCH_BIAS_DEFAULT;
        b[56] = BC_EG_BIAS_DEFAULT;
        b[VMEM_NAME..VMEM_NAME + 10].copy_from_slice(&pack_name(&self.name));
        b[VMEM_PEG..VMEM_PEG + 6].copy_from_slice(&PEG_DEFAULT);
        b[VMEM_REVERB] = self.reverb_rate & 7;
        b[VMEM_FC_PITCH] = FC_PITCH_DEFAULT;
        b[VMEM_FC_AMPLITUDE] = FC_AMPLITUDE_DEFAULT;
        PackedTexzyVoice(b)
    }

    /// Parse a voice from its 93-byte VCED payload and 23-byte ACED payload
    /// (manual pp. 71-72). Both payloads store the operators in the same
    /// `[OP4, OP2, OP3, OP1]` order as VMEM.
    pub fn from_vced_aced(vced: &[u8; VCED_LEN], aced: &[u8; ACED_LEN]) -> TexzyPatch {
        let mut operators = [TexzyOperator::default(); 4];
        for (slot, op) in operators.iter_mut().enumerate() {
            let v = slot * VCED_OP_STRIDE;
            let a = slot * ACED_OP_STRIDE;
            *op = TexzyOperator {
                eg_rates: [
                    vced[v] & 0x1f,
                    vced[v + 1] & 0x1f,
                    vced[v + 2] & 0x1f,
                    vced[v + 3] & 0x0f,
                ],
                eg_level: vced[v + 4] & 0x0f,
                level_scaling: vced[v + 5] & 0x7f,
                rate_scaling: vced[v + 6] & 3,
                eg_bias_sensitivity: vced[v + 7] & 7,
                amp_mod_sensitivity: vced[v + 8] & 1,
                key_velocity_sensitivity: vced[v + 9] & 7,
                output_level: vced[v + 10] & 0x7f,
                ratio_coarse: vced[v + 11] & 0x3f,
                detune: vced[v + 12] & 7,
                fixed: aced[a] & 1 != 0,
                fixed_range: aced[a + 1] & 7,
                freq_fine: aced[a + 2] & 0x0f,
                waveform: TexzyWave::from_u8(aced[a + 3] & 7),
                eg_shift: aced[a + 4] & 3,
            };
        }
        TexzyPatch {
            name: trim_name(&vced[VCED_NAME..VCED_NAME + 10]),
            operators,
            algorithm: vced[VCED_ALGORITHM] & 7,
            feedback: vced[VCED_FEEDBACK] & 7,
            lfo_speed: vced[VCED_LFO_SPEED] & 0x7f,
            lfo_delay: vced[VCED_LFO_DELAY] & 0x7f,
            lfo_pmd: vced[VCED_LFO_PMD] & 0x7f,
            lfo_amd: vced[VCED_LFO_AMD] & 0x7f,
            lfo_sync: vced[VCED_LFO_SYNC] & 1 != 0,
            lfo_waveform: vced[VCED_LFO_WAVE] & 3,
            pitch_mod_sensitivity: vced[VCED_PITCH_MOD_SENS] & 7,
            transpose: vced[VCED_TRANSPOSE] & 0x3f,
            reverb_rate: aced[ACED_REVERB] & 7,
        }
    }

    /// Emit the 93-byte VCED payload and 23-byte ACED payload (manual
    /// pp. 71-72), with the unmodelled parameters at INIT-voice defaults.
    pub fn to_vced_aced(&self) -> ([u8; VCED_LEN], [u8; ACED_LEN]) {
        let mut vced = [0u8; VCED_LEN];
        let mut aced = [0u8; ACED_LEN];
        for (slot, op) in self.operators.iter().enumerate() {
            let v = slot * VCED_OP_STRIDE;
            let a = slot * ACED_OP_STRIDE;
            vced[v] = op.eg_rates[0] & 0x1f;
            vced[v + 1] = op.eg_rates[1] & 0x1f;
            vced[v + 2] = op.eg_rates[2] & 0x1f;
            vced[v + 3] = op.eg_rates[3] & 0x0f;
            vced[v + 4] = op.eg_level & 0x0f;
            vced[v + 5] = op.level_scaling & 0x7f;
            vced[v + 6] = op.rate_scaling & 3;
            vced[v + 7] = op.eg_bias_sensitivity & 7;
            vced[v + 8] = op.amp_mod_sensitivity & 1;
            vced[v + 9] = op.key_velocity_sensitivity & 7;
            vced[v + 10] = op.output_level & 0x7f;
            vced[v + 11] = op.ratio_coarse & 0x3f;
            vced[v + 12] = op.detune & 7;
            aced[a] = op.fixed as u8;
            aced[a + 1] = op.fixed_range & 7;
            aced[a + 2] = op.freq_fine & 0x0f;
            aced[a + 3] = op.waveform.index() as u8;
            aced[a + 4] = op.eg_shift & 3;
        }
        vced[VCED_ALGORITHM] = self.algorithm & 7;
        vced[VCED_FEEDBACK] = self.feedback & 7;
        vced[VCED_LFO_SPEED] = self.lfo_speed & 0x7f;
        vced[VCED_LFO_DELAY] = self.lfo_delay & 0x7f;
        vced[VCED_LFO_PMD] = self.lfo_pmd & 0x7f;
        vced[VCED_LFO_AMD] = self.lfo_amd & 0x7f;
        vced[VCED_LFO_SYNC] = self.lfo_sync as u8;
        vced[VCED_LFO_WAVE] = self.lfo_waveform & 3;
        vced[VCED_PITCH_MOD_SENS] = self.pitch_mod_sensitivity & 7;
        vced[VCED_AMP_MOD_SENS] = AMS_DEFAULT;
        vced[VCED_TRANSPOSE] = self.transpose & 0x3f;
        vced[VCED_POLY_MONO] = 0;
        vced[VCED_PITCH_BEND_RANGE] = PBR_DEFAULT;
        vced[VCED_PORTA_MODE] = 0;
        vced[VCED_PORTA_TIME] = PORTA_TIME_DEFAULT;
        vced[VCED_FC_VOLUME] = FC_VOLUME_DEFAULT;
        vced[VCED_SUSTAIN] = SUSTAIN_DEFAULT;
        vced[VCED_PORTA] = 0;
        vced[VCED_CHORUS] = 0;
        vced[VCED_MW_PITCH] = MW_PITCH_DEFAULT;
        vced[VCED_MW_AMPLITUDE] = MW_AMPLITUDE_DEFAULT;
        vced[VCED_BC_PITCH] = BC_PITCH_DEFAULT;
        vced[VCED_BC_AMPLITUDE] = BC_AMPLITUDE_DEFAULT;
        vced[VCED_BC_PITCH_BIAS] = BC_PITCH_BIAS_DEFAULT;
        vced[VCED_BC_EG_BIAS] = BC_EG_BIAS_DEFAULT;
        vced[VCED_NAME..VCED_NAME + 10].copy_from_slice(&pack_name(&self.name));
        vced[VCED_PEG..VCED_PEG + 6].copy_from_slice(&PEG_DEFAULT);
        aced[ACED_REVERB] = self.reverb_rate & 7;
        aced[ACED_FC_PITCH] = FC_PITCH_DEFAULT;
        aced[ACED_FC_AMPLITUDE] = FC_AMPLITUDE_DEFAULT;
        (vced, aced)
    }
}

/// The `TEXZY INIT` voice: a plain audible sine patch, the analogue of the FM
/// `FM INIT` and Junior `JUNIOR INIT` voices.
pub fn default_patch() -> TexzyPatch {
    let operator = TexzyOperator {
        waveform: TexzyWave::Sine,
        fixed: false,
        fixed_range: 0,
        freq_fine: 0,
        ratio_coarse: 4,
        detune: 3,
        eg_rates: [31, 31, 0, 15],
        eg_level: 15,
        level_scaling: 0,
        rate_scaling: 0,
        amp_mod_sensitivity: 0,
        eg_bias_sensitivity: 0,
        key_velocity_sensitivity: 0,
        output_level: 90,
        eg_shift: 0,
    };
    TexzyPatch {
        name: "TEXZY INIT".to_string(),
        operators: [operator; 4],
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Offsets pinned from the manual before the decoder was written:
    // VMEM p. 74-75, VCED p. 71-72, ACED p. 72.
    const VMEM_OPS: [usize; 4] = [0, 10, 20, 30];
    const VMEM_OPS_EXTRA: [usize; 4] = [73, 75, 77, 79];
    const VCED_OPS: [usize; 4] = [0, 13, 26, 39];
    const ACED_OPS: [usize; 4] = [0, 5, 10, 15];
    const VMEM_ALG_FB_SYNC: usize = 40;
    const VMEM_NAME_OFFSET: usize = 57;
    const VMEM_REVERB_OFFSET: usize = 81;
    const VCED_ALGORITHM_OFFSET: usize = 52;
    const VCED_NAME_OFFSET: usize = 77;
    const ACED_REVERB_OFFSET: usize = 20;
    // ACED per-operator block fields: [FIX, Fix Range, FINE (RATIO), OSW, SHFT].
    const ACED_FIX: usize = 0;
    const ACED_FIXED_RANGE: usize = 1;
    const ACED_FINE: usize = 2;
    const ACED_WAVEFORM: usize = 3;
    const ACED_EG_SHIFT: usize = 4;

    fn fixture_patch() -> TexzyPatch {
        let mut operators = [TexzyOperator::default(); 4];
        for (slot, op) in operators.iter_mut().enumerate() {
            let i = slot as u8;
            *op = TexzyOperator {
                waveform: TexzyWave::ALL[slot],
                fixed: slot % 2 == 1,
                fixed_range: i + 1,
                freq_fine: i + 5,
                ratio_coarse: 10 + i,
                detune: i + 1,
                eg_rates: [1 + i, 5 + i, 9 + i, 11 + i],
                eg_level: i + 2,
                level_scaling: 20 + i,
                rate_scaling: i % 4,
                amp_mod_sensitivity: i % 2,
                eg_bias_sensitivity: i + 2,
                key_velocity_sensitivity: i + 3,
                output_level: 30 + i,
                eg_shift: i % 4,
            };
        }
        TexzyPatch {
            name: "PACKED V01".to_string(),
            operators,
            algorithm: 5,
            feedback: 3,
            lfo_speed: 42,
            lfo_delay: 13,
            lfo_pmd: 27,
            lfo_amd: 8,
            lfo_sync: true,
            lfo_waveform: 1,
            pitch_mod_sensitivity: 6,
            transpose: 30,
            reverb_rate: 4,
        }
    }

    #[test]
    fn vmem_offsets_are_pinned() {
        let patch = fixture_patch();
        let packed = patch.to_packed();
        let b = &packed.0;

        for slot in 0..4 {
            let i = slot as u8;
            let o = VMEM_OPS[slot];
            let e = VMEM_OPS_EXTRA[slot];
            assert_eq!(b[o], 1 + i, "AR at offset {o}");
            assert_eq!(b[o + 1], 5 + i, "D1R");
            assert_eq!(b[o + 2], 9 + i, "D2R");
            assert_eq!(b[o + 3], 11 + i, "RR");
            assert_eq!(b[o + 4], 2 + i, "D1L");
            assert_eq!(b[o + 5], 20 + i, "LS");
            let word6 = ((i % 2) << 6) | ((i + 2) << 3) | (i + 3);
            assert_eq!(b[o + 6], word6, "AME|EBS|KVS");
            assert_eq!(b[o + 7], 30 + i, "OUT");
            assert_eq!(b[o + 8], 10 + i, "CRS");
            assert_eq!(b[o + 9], ((i % 4) << 3) | (i + 1), "RS|DET");
            let word_e = ((i % 4) << 4) | (((slot % 2 == 1) as u8) << 3) | (i + 1);
            assert_eq!(b[e], word_e, "EGSFT|FIX|FIXRG");
            assert_eq!(b[e + 1], ((slot as u8) << 4) | (i + 5), "OPW|FINE");
        }
        assert_eq!(b[VMEM_ALG_FB_SYNC], 5 | (3 << 3) | (1 << 6));
        assert_eq!(b[41], 42);
        assert_eq!(b[42], 13);
        assert_eq!(b[43], 27);
        assert_eq!(b[44], 8);
        assert_eq!(b[45], (6 << 4) | 1, "PMS|AMS|LFW");
        assert_eq!(b[46], 30);
        assert_eq!(&b[VMEM_NAME_OFFSET..VMEM_NAME_OFFSET + 10], b"PACKED V01");
        assert_eq!(b[VMEM_REVERB_OFFSET], 4);
    }

    #[test]
    fn a_vmem_voice_round_trips_through_the_patch() {
        let patch = fixture_patch();
        let packed = patch.to_packed();
        assert_eq!(TexzyPatch::from_packed(&packed), patch);
    }

    #[test]
    fn unmodelled_vmem_bytes_are_written_at_init_defaults() {
        let packed = fixture_patch().to_packed();
        let b = &packed.0;
        assert_eq!(&b[67..73], &[99, 99, 99, 50, 50, 50], "PEG defaults");
        assert_eq!(b[47], 2, "pitch bend range");
        assert_eq!(b[48], 0x04, "sustain on");
        assert_eq!(b[49], 0);
        assert_eq!(b[50], 99);
        assert_eq!(b[51], 50);
        assert_eq!(b[52], 0);
        assert_eq!(b[53], 0);
        assert_eq!(b[54], 0);
        assert_eq!(b[55], 50);
        assert_eq!(b[56], 0);
        assert_eq!(b[82..84], [0, 0], "foot-controller pitch/amplitude");
        assert!(b[84..128].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn vced_and_aced_offsets_are_pinned() {
        let patch = fixture_patch();
        let (vced, aced) = patch.to_vced_aced();
        assert_eq!(vced.len(), 93);
        assert_eq!(aced.len(), 23);

        for slot in 0..4 {
            let i = slot as u8;
            let v = VCED_OPS[slot];
            assert_eq!(vced[v], 1 + i, "VCED AR at offset {v}");
            assert_eq!(vced[v + 1], 5 + i, "VCED D1R");
            assert_eq!(vced[v + 2], 9 + i, "VCED D2R");
            assert_eq!(vced[v + 3], 11 + i, "VCED RR");
            assert_eq!(vced[v + 4], 2 + i, "VCED D1L");
            assert_eq!(vced[v + 5], 20 + i, "VCED LS");
            assert_eq!(vced[v + 6], i % 4, "VCED RS");
            assert_eq!(vced[v + 7], i + 2, "VCED EBS");
            assert_eq!(vced[v + 8], i % 2, "VCED AME");
            assert_eq!(vced[v + 9], i + 3, "VCED KVS");
            assert_eq!(vced[v + 10], 30 + i, "VCED OUT");
            assert_eq!(vced[v + 11], 10 + i, "VCED CRS");
            assert_eq!(vced[v + 12], i + 1, "VCED DET");

            let a = ACED_OPS[slot];
            assert_eq!(aced[a + ACED_FIX], (slot % 2 == 1) as u8, "FIX");
            assert_eq!(aced[a + ACED_FIXED_RANGE], i + 1, "Fix Range");
            assert_eq!(aced[a + ACED_FINE], i + 5, "FINE");
            assert_eq!(aced[a + ACED_WAVEFORM], slot as u8, "OSW");
            assert_eq!(aced[a + ACED_EG_SHIFT], i % 4, "SHFT");
        }
        assert_eq!(vced[VCED_ALGORITHM_OFFSET], 5);
        assert_eq!(vced[53], 3);
        assert_eq!(vced[54], 42);
        assert_eq!(vced[55], 13);
        assert_eq!(vced[56], 27);
        assert_eq!(vced[57], 8);
        assert_eq!(vced[58], 1, "LFO sync");
        assert_eq!(vced[59], 1, "LFO wave");
        assert_eq!(vced[60], 6, "PMS");
        assert_eq!(vced[62], 30, "transpose");
        assert_eq!(
            &vced[VCED_NAME_OFFSET..VCED_NAME_OFFSET + 10],
            b"PACKED V01"
        );
        assert_eq!(aced[ACED_REVERB_OFFSET], 4);

        // The ACED waveforms sit at indices 3, 8, 13 and 18 (one per operator
        // block), not in one contiguous run.
        assert_eq!(
            [
                aced[ACED_OPS[0] + ACED_WAVEFORM],
                aced[ACED_OPS[1] + ACED_WAVEFORM],
                aced[ACED_OPS[2] + ACED_WAVEFORM],
                aced[ACED_OPS[3] + ACED_WAVEFORM],
            ],
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn a_voice_round_trips_through_vced_and_aced() {
        let patch = fixture_patch();
        let (vced, aced) = patch.to_vced_aced();
        assert_eq!(TexzyPatch::from_vced_aced(&vced, &aced), patch);
    }

    #[test]
    fn vced_aced_and_vmem_share_the_operator_order() {
        let patch = fixture_patch();
        let packed = patch.to_packed();
        let (vced, aced) = patch.to_vced_aced();
        for slot in 0..4 {
            // AR is the first byte of each operator block in every format.
            assert_eq!(packed.0[VMEM_OPS[slot]], patch.operators[slot].eg_rates[0]);
            assert_eq!(vced[VCED_OPS[slot]], patch.operators[slot].eg_rates[0]);
            assert_eq!(
                aced[ACED_OPS[slot] + ACED_WAVEFORM],
                patch.operators[slot].waveform.index() as u8
            );
        }
    }

    #[test]
    fn waveform_catalogue_has_eight_variants() {
        assert_eq!(TexzyWave::ALL.len(), 8);
        for (index, wave) in TexzyWave::ALL.into_iter().enumerate() {
            assert_eq!(wave.index(), index);
            assert_eq!(TexzyWave::from_u8(index as u8), wave);
        }
        assert_eq!(TexzyWave::from_u8(7), TexzyWave::Partials3457811);
        assert_eq!(TexzyWave::from_u8(8), TexzyWave::Partials3457811);
    }

    #[test]
    fn default_patch_is_an_audible_init_voice() {
        let patch = default_patch();
        assert_eq!(patch.name, "TEXZY INIT");
        assert!(patch.operators.iter().all(|op| op.output_level == 90));
        assert_eq!(TexzyPatch::from_packed(&patch.to_packed()), patch);
        let (vced, aced) = patch.to_vced_aced();
        assert_eq!(TexzyPatch::from_vced_aced(&vced, &aced), patch);
    }
}
