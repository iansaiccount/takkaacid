//! The DX7 voice: its parsed parameter form and the standard 128-byte packed
//! VMEM wire format, as documented by the DX7 SysEx specification.
//!
//! The packed/unpacked layout follows the standard DX7 format; the expanded
//! byte order matches the Apache-2.0 MSFA `UnpackPatch` layout used by the
//! FM engine port in this module tree.

/// One operator's parameters from a DX7 voice.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Operator {
    pub rates: [u8; 4],
    pub levels: [u8; 4],
    pub break_point: u8,
    pub left_depth: u8,
    pub right_depth: u8,
    pub left_curve: u8,
    pub right_curve: u8,
    pub rate_scaling: u8,
    pub detune: u8,
    pub amp_mod_sensitivity: u8,
    pub key_velocity_sensitivity: u8,
    pub output_level: u8,
    /// `0` for ratio mode, `1` for fixed frequency.
    pub osc_mode: u8,
    pub freq_coarse: u8,
    pub freq_fine: u8,
}

/// A parsed DX7 voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FmPatch {
    pub name: String,
    pub operators: [Operator; 6],
    pub pitch_rates: [u8; 4],
    pub pitch_levels: [u8; 4],
    pub algorithm: u8,
    pub feedback: u8,
    pub osc_key_sync: bool,
    pub lfo_speed: u8,
    pub lfo_delay: u8,
    pub lfo_pmd: u8,
    pub lfo_amd: u8,
    pub lfo_sync: bool,
    pub lfo_waveform: u8,
    pub pitch_mod_sensitivity: u8,
    pub transpose: u8,
}

/// A DX7 voice in the packed 128-byte VMEM bank format.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PackedVoice(pub [u8; 128]);

#[cfg(feature = "serde")]
impl serde::Serialize for PackedVoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PackedVoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = <Vec<u8> as serde::Deserialize>::deserialize(deserializer)?;
        if bytes.len() != 128 {
            return Err(serde::de::Error::custom(
                "packed DX7 voice is not 128 bytes",
            ));
        }
        let mut arr = [0u8; 128];
        arr.copy_from_slice(&bytes);
        Ok(PackedVoice(arr))
    }
}

impl Default for PackedVoice {
    fn default() -> Self {
        Self([0u8; 128])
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

impl FmPatch {
    /// Parse a voice from the standard 128-byte packed DX7 VMEM layout.
    pub fn from_packed(packed: &PackedVoice) -> FmPatch {
        let b = &packed.0;
        let mut operators = [Operator::default(); 6];
        for (op, slot) in operators.iter_mut().enumerate() {
            let p = &b[op * 17..op * 17 + 17];
            *slot = Operator {
                rates: [p[0], p[1], p[2], p[3]],
                levels: [p[4], p[5], p[6], p[7]],
                break_point: p[8],
                left_depth: p[9],
                right_depth: p[10],
                left_curve: p[11] & 3,
                right_curve: (p[11] >> 2) & 3,
                rate_scaling: p[12] & 7,
                detune: (p[12] >> 3) & 0x0f,
                amp_mod_sensitivity: p[13] & 3,
                key_velocity_sensitivity: (p[13] >> 2) & 7,
                output_level: p[14],
                osc_mode: p[15] & 1,
                freq_coarse: (p[15] >> 1) & 0x1f,
                freq_fine: p[16],
            };
        }
        FmPatch {
            name: trim_name(&b[118..128]),
            operators,
            pitch_rates: [b[102], b[103], b[104], b[105]],
            pitch_levels: [b[106], b[107], b[108], b[109]],
            algorithm: b[110] & 0x1f,
            feedback: b[111] & 7,
            osc_key_sync: (b[111] >> 3) & 1 != 0,
            lfo_speed: b[112],
            lfo_delay: b[113],
            lfo_pmd: b[114],
            lfo_amd: b[115],
            lfo_sync: b[116] & 1 != 0,
            lfo_waveform: (b[116] >> 1) & 7,
            pitch_mod_sensitivity: (b[116] >> 4) & 7,
            transpose: b[117],
        }
    }

    /// Emit the voice in the standard 128-byte packed DX7 VMEM layout.
    pub fn to_packed(&self) -> PackedVoice {
        let mut b = [0u8; 128];
        for (op, p) in self.operators.iter().enumerate() {
            let o = op * 17;
            b[o..o + 4].copy_from_slice(&p.rates);
            b[o + 4..o + 8].copy_from_slice(&p.levels);
            b[o + 8] = p.break_point;
            b[o + 9] = p.left_depth;
            b[o + 10] = p.right_depth;
            b[o + 11] = (p.left_curve & 3) | ((p.right_curve & 3) << 2);
            b[o + 12] = (p.rate_scaling & 7) | ((p.detune & 0x0f) << 3);
            b[o + 13] = (p.amp_mod_sensitivity & 3) | ((p.key_velocity_sensitivity & 7) << 2);
            b[o + 14] = p.output_level;
            b[o + 15] = (p.osc_mode & 1) | ((p.freq_coarse & 0x1f) << 1);
            b[o + 16] = p.freq_fine;
        }
        b[102..106].copy_from_slice(&self.pitch_rates);
        b[106..110].copy_from_slice(&self.pitch_levels);
        b[110] = self.algorithm & 0x1f;
        b[111] = (self.feedback & 7) | ((self.osc_key_sync as u8) << 3);
        b[112] = self.lfo_speed;
        b[113] = self.lfo_delay;
        b[114] = self.lfo_pmd;
        b[115] = self.lfo_amd;
        b[116] = (self.lfo_sync as u8)
            | ((self.lfo_waveform & 7) << 1)
            | ((self.pitch_mod_sensitivity & 7) << 4);
        b[117] = self.transpose;
        b[118..128].copy_from_slice(&pack_name(&self.name));
        PackedVoice(b)
    }
}

/// Convert a packed voice to the 155-byte expanded form used by DX7 single-voice
/// SysEx (the expanded form omits the trailing operator-on mask).
pub(crate) fn packed_to_expanded(packed: &PackedVoice) -> [u8; 155] {
    let b = &packed.0;
    let mut p = [0u8; 155];
    for op in 0..6 {
        let src = &b[op * 17..op * 17 + 17];
        let dst = &mut p[op * 21..op * 21 + 21];
        dst[..11].copy_from_slice(&src[..11]);
        let curves = src[11];
        dst[11] = curves & 3;
        dst[12] = (curves >> 2) & 3;
        let detune_rs = src[12];
        dst[13] = detune_rs & 7;
        dst[20] = detune_rs >> 3;
        let kvs_ams = src[13];
        dst[14] = kvs_ams & 3;
        dst[15] = kvs_ams >> 2;
        dst[16] = src[14];
        let fcoarse_mode = src[15];
        dst[17] = fcoarse_mode & 1;
        dst[18] = fcoarse_mode >> 1;
        dst[19] = src[16];
    }
    p[126..135].copy_from_slice(&b[102..111]);
    let oks_fb = b[111];
    p[135] = oks_fb & 7;
    p[136] = oks_fb >> 3;
    p[137..141].copy_from_slice(&b[112..116]);
    let lpms_lfw_lks = b[116];
    p[141] = lpms_lfw_lks & 1;
    p[142] = (lpms_lfw_lks >> 1) & 7;
    p[143] = lpms_lfw_lks >> 4;
    p[144..155].copy_from_slice(&b[117..128]);
    p
}

/// Convert a 155-byte expanded DX7 single-voice payload back to packed VMEM.
pub(crate) fn expanded_to_packed(expanded: &[u8; 155]) -> PackedVoice {
    let p = expanded;
    let mut b = [0u8; 128];
    for op in 0..6 {
        let src = &p[op * 21..op * 21 + 21];
        let dst = &mut b[op * 17..op * 17 + 17];
        dst[..11].copy_from_slice(&src[..11]);
        dst[11] = src[11] | (src[12] << 2);
        dst[12] = src[13] | (src[20] << 3);
        dst[13] = src[14] | (src[15] << 2);
        dst[14] = src[16];
        dst[15] = src[17] | (src[18] << 1);
        dst[16] = src[19];
    }
    b[102..111].copy_from_slice(&p[126..135]);
    b[111] = p[135] | (p[136] << 3);
    b[112..116].copy_from_slice(&p[137..141]);
    b[116] = p[141] | (p[142] << 1) | (p[143] << 4);
    b[117..128].copy_from_slice(&p[144..155]);
    PackedVoice(b)
}
