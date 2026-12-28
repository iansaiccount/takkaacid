//! The CEAZY voice: the 128-byte packed CZ-101/1000 voice and its typed view.
//!
//! The byte layout is pinned from the Casio CZ MIDI guide (`CZ.sysex.txt`,
//! youngmonkey.ca), the `CZ101_SYSEX_FORMAT.md` cross-check, the Kasploosh
//! envelope machine-value tables, MAME's uPD933 register view (`upd933.cpp`,
//! BSD-3-Clause), and the real SynthLib `METAL_BASS_1` dump recorded in
//! `tests/ceazy_voice.rs`.
//!
//! Every logical byte of the 128 is stored verbatim in [`PackedCeazyVoice`]:
//! [`CeazyPatch`] holds those bytes and a name, and its typed setters rewrite
//! only the bits they own, so an imported voice re-encodes byte-for-byte even
//! when it uses undocumented bit combinations.
//!
//! The 128-byte map (logical offsets):
//!
//! ```text
//!   0        pflag: bits 3:2 octave (00=0, 01=+1, 10=-1), bits 1:0 line select
//!   1        pds: detune direction (bit 0 clear = up, set = down)
//!   2        pdl: detune fine (6-bit documented field << 2)
//!   3        pdh: detune coarse = octave * 12 + note
//!   4        pvk: vibrato wave (0x08 triangle, 0x04 saw up, 0x20 saw down, 0x02 square)
//!   5..=7    vibrato delay: [value, low, high]
//!   8..=10   vibrato rate
//!   11..=13  vibrato depth
//!   14..=15  line 1 waveform field (first, second, SL, window, modulation)
//!   16..=17  line 1 DCA key follow (xMD, xMV table byte)
//!   18..=19  line 1 DCW key follow
//!   20       line 1 DCA end step (0..=7 -> steps 1..=8)
//!   21..=36  line 1 DCA envelope, 8 x [rate, level]
//!   37       line 1 DCW end step
//!   38..=53  line 1 DCW envelope
//!   54       line 1 DCO end step
//!   55..=70  line 1 DCO envelope
//!   71..=72  line 2 waveform field
//!   73..=74  line 2 DCA key follow
//!   75..=76  line 2 DCW key follow
//!   77       line 2 DCA end step
//!   78..=93  line 2 DCA envelope
//!   94       line 2 DCW end step
//!   95..=110 line 2 DCW envelope
//!   111      line 2 DCO end step
//!   112..=127 line 2 DCO envelope
//! ```
//!
//! Each line's waveform field is two logical bytes: byte 1 bits 7:5 first
//! waveform code, bits 4:2 second waveform code, bit 1 enable-second, bit 0 the
//! top bit of the 3-bit window; byte 2 bits 7:6 the low two window bits, bits
//! 5:3 modulation (4 = ring, 3 = noise), bit 2 output/mute, bits 1:0 unused.
//! The three documented resonant panel waves are waveform code 6 with window
//! 1 (saw), 2 (triangle) or 3 (trapezoid). Line 2's modulation bits are stored
//! but ignored by the hardware, so only line 1's modulation setting is exposed.

use crate::adsr::AmpEnvSettings;

/// The length of a CEAZY voice in logical bytes, before the SysEx nibble
/// encoding doubles it to the 256 transmitted bytes.
pub const PATCH_LEN: usize = 128;

// Logical byte offsets, pinned against the spec and tests/ceazy_voice.rs.
const OFF_PFLAG: usize = 0;
const OFF_DETUNE_DIRECTION: usize = 1;
const OFF_DETUNE_FINE: usize = 2;
const OFF_DETUNE_COARSE: usize = 3;
const OFF_VIBRATO_WAVE: usize = 4;
const OFF_VIBRATO_DELAY: usize = 5;
const OFF_VIBRATO_RATE: usize = 8;
const OFF_VIBRATO_DEPTH: usize = 11;
const OFF_LINE1_WAVE: usize = 14;
const OFF_LINE1_DCA_KEY_FOLLOW: usize = 16;
const OFF_LINE1_DCW_KEY_FOLLOW: usize = 18;
const OFF_LINE1_DCA_END: usize = 20;
const OFF_LINE1_DCA: usize = 21;
const OFF_LINE1_DCW_END: usize = 37;
const OFF_LINE1_DCW: usize = 38;
const OFF_LINE1_DCO_END: usize = 54;
const OFF_LINE1_DCO: usize = 55;
const OFF_LINE2_WAVE: usize = 71;
const OFF_LINE2_DCA_KEY_FOLLOW: usize = 73;
const OFF_LINE2_DCW_KEY_FOLLOW: usize = 75;
const OFF_LINE2_DCA_END: usize = 77;
const OFF_LINE2_DCA: usize = 78;
const OFF_LINE2_DCW_END: usize = 94;
const OFF_LINE2_DCW: usize = 95;
const OFF_LINE2_DCO_END: usize = 111;
const OFF_LINE2_DCO: usize = 112;

// Pflag fields.
const PFLAG_LINE_MASK: u8 = 0b0000_0011;
const PFLAG_OCTAVE_SHIFT: u32 = 2;
const PFLAG_OCTAVE_MASK: u8 = 0b0000_1100;

// Waveform-field bit positions.
const WAVE_FIRST_SHIFT: u32 = 5;
const WAVE_SECOND_SHIFT: u32 = 2;
const WAVE_SECOND_ENABLE: u8 = 1 << 1;
const MOD_SHIFT: u32 = 3;
const MOD_MASK: u8 = 0b0011_1000;

// Key-follow xMV lookup tables: key follow 0..=9 -> second byte.
const DCA_KEY_FOLLOW_TABLE: [u8; 10] = [0x00, 0x08, 0x11, 0x1A, 0x24, 0x2F, 0x3A, 0x45, 0x52, 0x5F];
const DCW_KEY_FOLLOW_TABLE: [u8; 10] = [0x00, 0x1F, 0x2C, 0x39, 0x46, 0x53, 0x60, 0x6E, 0x92, 0xFF];

// Vibrato 3-byte groups, values 25..=99, already in data order
// `[value, low, high]`. The published tables print `[value, high, low]`; real
// dumps store the 16-bit machine value little-endian (low byte first). Values
// 0..=24 are generated from the published pattern in `vibrato_bytes`.
// The delay table's printed value-87 row has `67 01 7F`; its first byte is the
// value 0x57 (87), the `67` a typo, corrected here so encode/decode agree.
const VIBRATO_DELAY_BYTES: [[u8; 3]; 75] = [
    [0x19, 0x19, 0x00],
    [0x1A, 0x1A, 0x00],
    [0x1B, 0x1B, 0x00],
    [0x1C, 0x1C, 0x00],
    [0x1D, 0x1D, 0x00],
    [0x1E, 0x1E, 0x00],
    [0x1F, 0x1F, 0x00],
    [0x20, 0x21, 0x00],
    [0x21, 0x23, 0x00],
    [0x22, 0x25, 0x00],
    [0x23, 0x27, 0x00],
    [0x24, 0x29, 0x00],
    [0x25, 0x2B, 0x00],
    [0x26, 0x2D, 0x00],
    [0x27, 0x2F, 0x00],
    [0x28, 0x31, 0x00],
    [0x29, 0x33, 0x00],
    [0x2A, 0x35, 0x00],
    [0x2B, 0x37, 0x00],
    [0x2C, 0x39, 0x00],
    [0x2D, 0x3B, 0x00],
    [0x2E, 0x3D, 0x00],
    [0x2F, 0x3F, 0x00],
    [0x30, 0x43, 0x00],
    [0x31, 0x47, 0x00],
    [0x32, 0x4B, 0x00],
    [0x33, 0x4F, 0x00],
    [0x34, 0x53, 0x00],
    [0x35, 0x57, 0x00],
    [0x36, 0x5B, 0x00],
    [0x37, 0x5F, 0x00],
    [0x38, 0x63, 0x00],
    [0x39, 0x67, 0x00],
    [0x3A, 0x6B, 0x00],
    [0x3B, 0x6F, 0x00],
    [0x3C, 0x73, 0x00],
    [0x3D, 0x77, 0x00],
    [0x3E, 0x7B, 0x00],
    [0x3F, 0x7F, 0x00],
    [0x40, 0x87, 0x00],
    [0x41, 0x8F, 0x00],
    [0x42, 0x97, 0x00],
    [0x43, 0x9F, 0x00],
    [0x44, 0xA7, 0x00],
    [0x45, 0xAF, 0x00],
    [0x46, 0xB7, 0x00],
    [0x47, 0xBF, 0x00],
    [0x48, 0xC7, 0x00],
    [0x49, 0xCF, 0x00],
    [0x4A, 0xD7, 0x00],
    [0x4B, 0xDF, 0x00],
    [0x4C, 0xE7, 0x00],
    [0x4D, 0xEF, 0x00],
    [0x4E, 0xF7, 0x00],
    [0x4F, 0xFF, 0x00],
    [0x50, 0x0F, 0x01],
    [0x51, 0x1F, 0x01],
    [0x52, 0x2F, 0x01],
    [0x53, 0x3F, 0x01],
    [0x54, 0x4F, 0x01],
    [0x55, 0x5F, 0x01],
    [0x56, 0x6F, 0x01],
    [0x57, 0x7F, 0x01],
    [0x58, 0x8F, 0x01],
    [0x59, 0x9F, 0x01],
    [0x5A, 0xAF, 0x01],
    [0x5B, 0xBF, 0x01],
    [0x5C, 0xCF, 0x01],
    [0x5D, 0xDF, 0x01],
    [0x5E, 0xEF, 0x01],
    [0x5F, 0xFF, 0x01],
    [0x60, 0x1F, 0x02],
    [0x61, 0x3F, 0x02],
    [0x62, 0x5F, 0x02],
    [0x63, 0x7F, 0x02],
];

const VIBRATO_RATE_BYTES: [[u8; 3]; 75] = [
    [0x19, 0x40, 0x03],
    [0x1A, 0x60, 0x03],
    [0x1B, 0x80, 0x03],
    [0x1C, 0xA0, 0x03],
    [0x1D, 0xC0, 0x03],
    [0x1E, 0xE0, 0x03],
    [0x1F, 0x00, 0x04],
    [0x20, 0x60, 0x04],
    [0x21, 0xA0, 0x04],
    [0x22, 0xE0, 0x04],
    [0x23, 0x20, 0x05],
    [0x24, 0x60, 0x05],
    [0x25, 0xA0, 0x05],
    [0x26, 0xE0, 0x05],
    [0x27, 0x20, 0x06],
    [0x28, 0x60, 0x06],
    [0x29, 0xA0, 0x06],
    [0x2A, 0xE0, 0x06],
    [0x2B, 0x20, 0x07],
    [0x2C, 0x60, 0x07],
    [0x2D, 0xA0, 0x07],
    [0x2E, 0xE0, 0x07],
    [0x2F, 0x20, 0x08],
    [0x30, 0xE0, 0x08],
    [0x31, 0x60, 0x09],
    [0x32, 0xE0, 0x09],
    [0x33, 0x60, 0x0A],
    [0x34, 0xE0, 0x0A],
    [0x35, 0x60, 0x0B],
    [0x36, 0xE0, 0x0B],
    [0x37, 0x60, 0x0C],
    [0x38, 0xE0, 0x0C],
    [0x39, 0x60, 0x0D],
    [0x3A, 0xE0, 0x0D],
    [0x3B, 0x60, 0x0E],
    [0x3C, 0xE0, 0x0E],
    [0x3D, 0x60, 0x0F],
    [0x3E, 0xE0, 0x0F],
    [0x3F, 0x60, 0x10],
    [0x40, 0xE0, 0x11],
    [0x41, 0xE0, 0x12],
    [0x42, 0xE0, 0x13],
    [0x43, 0xE0, 0x14],
    [0x44, 0xE0, 0x15],
    [0x45, 0xE0, 0x16],
    [0x46, 0xE0, 0x17],
    [0x47, 0xE0, 0x18],
    [0x48, 0xE0, 0x19],
    [0x49, 0xE0, 0x1A],
    [0x4A, 0xE0, 0x1B],
    [0x4B, 0xE0, 0x1C],
    [0x4C, 0xE0, 0x1D],
    [0x4D, 0xE0, 0x1E],
    [0x4E, 0xE0, 0x1F],
    [0x4F, 0xE0, 0x20],
    [0x50, 0xE0, 0x23],
    [0x51, 0xE0, 0x25],
    [0x52, 0xE0, 0x27],
    [0x53, 0xE0, 0x29],
    [0x54, 0xE0, 0x2B],
    [0x55, 0xE0, 0x2D],
    [0x56, 0xE0, 0x2F],
    [0x57, 0xE0, 0x31],
    [0x58, 0xE0, 0x33],
    [0x59, 0xE0, 0x35],
    [0x5A, 0xE0, 0x37],
    [0x5B, 0xE0, 0x39],
    [0x5C, 0xE0, 0x3B],
    [0x5D, 0xE0, 0x3D],
    [0x5E, 0xE0, 0x3F],
    [0x5F, 0xE0, 0x41],
    [0x60, 0xE0, 0x47],
    [0x61, 0xE0, 0x4B],
    [0x62, 0xE0, 0x4F],
    [0x63, 0xE0, 0x53],
];

const VIBRATO_DEPTH_BYTES: [[u8; 3]; 75] = [
    [0x19, 0x1A, 0x00],
    [0x1A, 0x1B, 0x00],
    [0x1B, 0x1C, 0x00],
    [0x1C, 0x1D, 0x00],
    [0x1D, 0x1E, 0x00],
    [0x1E, 0x1F, 0x00],
    [0x1F, 0x20, 0x00],
    [0x20, 0x23, 0x00],
    [0x21, 0x25, 0x00],
    [0x22, 0x27, 0x00],
    [0x23, 0x29, 0x00],
    [0x24, 0x2B, 0x00],
    [0x25, 0x2D, 0x00],
    [0x26, 0x2F, 0x00],
    [0x27, 0x31, 0x00],
    [0x28, 0x33, 0x00],
    [0x29, 0x35, 0x00],
    [0x2A, 0x37, 0x00],
    [0x2B, 0x39, 0x00],
    [0x2C, 0x3B, 0x00],
    [0x2D, 0x3D, 0x00],
    [0x2E, 0x3F, 0x00],
    [0x2F, 0x41, 0x00],
    [0x30, 0x47, 0x00],
    [0x31, 0x4B, 0x00],
    [0x32, 0x4F, 0x00],
    [0x33, 0x53, 0x00],
    [0x34, 0x57, 0x00],
    [0x35, 0x5B, 0x00],
    [0x36, 0x5F, 0x00],
    [0x37, 0x63, 0x00],
    [0x38, 0x67, 0x00],
    [0x39, 0x6B, 0x00],
    [0x3A, 0x6F, 0x00],
    [0x3B, 0x73, 0x00],
    [0x3C, 0x77, 0x00],
    [0x3D, 0x7B, 0x00],
    [0x3E, 0x7F, 0x00],
    [0x3F, 0x83, 0x00],
    [0x40, 0x8F, 0x00],
    [0x41, 0x97, 0x00],
    [0x42, 0x9F, 0x00],
    [0x43, 0xA7, 0x00],
    [0x44, 0xAF, 0x00],
    [0x45, 0xB7, 0x00],
    [0x46, 0xBF, 0x00],
    [0x47, 0xC7, 0x00],
    [0x48, 0xCF, 0x00],
    [0x49, 0xD7, 0x00],
    [0x4A, 0xDF, 0x00],
    [0x4B, 0xE7, 0x00],
    [0x4C, 0xEF, 0x00],
    [0x4D, 0xF7, 0x00],
    [0x4E, 0xFF, 0x00],
    [0x4F, 0x07, 0x01],
    [0x50, 0x1F, 0x01],
    [0x51, 0x2F, 0x01],
    [0x52, 0x3F, 0x01],
    [0x53, 0x4F, 0x01],
    [0x54, 0x5F, 0x01],
    [0x55, 0x6F, 0x01],
    [0x56, 0x7F, 0x01],
    [0x57, 0x8F, 0x01],
    [0x58, 0x9F, 0x01],
    [0x59, 0xAF, 0x01],
    [0x5A, 0xBF, 0x01],
    [0x5B, 0xCF, 0x01],
    [0x5C, 0xDF, 0x01],
    [0x5D, 0xEF, 0x01],
    [0x5E, 0xFF, 0x01],
    [0x5F, 0x0F, 0x02],
    [0x60, 0x3F, 0x02],
    [0x61, 0x5F, 0x02],
    [0x62, 0x7F, 0x02],
    [0x63, 0x00, 0x03],
];

fn vibrato_bytes(offset: usize, value: u8) -> [u8; 3] {
    let value = value.min(99);
    let table = match offset {
        OFF_VIBRATO_DELAY => VIBRATO_DELAY_BYTES,
        OFF_VIBRATO_RATE => VIBRATO_RATE_BYTES,
        OFF_VIBRATO_DEPTH => VIBRATO_DEPTH_BYTES,
        _ => unreachable!("vibrato group offset"),
    };
    if value >= 25 {
        return table[(value - 25) as usize];
    }
    match offset {
        OFF_VIBRATO_DELAY => [value, value, 0x00],
        OFF_VIBRATO_RATE => {
            let machine = 0x20u16 * (u16::from(value) + 1);
            [value, (machine & 0xFF) as u8, (machine >> 8) as u8]
        }
        OFF_VIBRATO_DEPTH => [value, value + 1, 0x00],
        _ => unreachable!("vibrato group offset"),
    }
}

/// The CZ line-select mode: line 1, line 2, 1+1' or 1+2'.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LineSelect {
    /// Line 1 alone, 8-voice.
    One,
    /// Line 2 alone, 8-voice.
    Two,
    /// Line 1 with a detuned copy of itself, 4-voice.
    OnePlusOne,
    /// Line 1 with detuned line 2, 4-voice.
    OnePlusTwo,
}

impl LineSelect {
    /// Every line-select mode, in selector order.
    pub const ALL: [LineSelect; 4] = [
        LineSelect::One,
        LineSelect::Two,
        LineSelect::OnePlusOne,
        LineSelect::OnePlusTwo,
    ];

    /// Where this mode sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every line select is in ALL")
    }

    /// The mode at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this mode.
    pub fn name(self) -> &'static str {
        match self {
            LineSelect::One => "1",
            LineSelect::Two => "2",
            LineSelect::OnePlusOne => "1+1'",
            LineSelect::OnePlusTwo => "1+2'",
        }
    }

    /// The next mode in the catalogue, wrapping: what a selector steps to.
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }
}

/// The voice's ring/noise modulation setting.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Modulation {
    Off,
    Ring,
    Noise,
}

impl Modulation {
    /// Every documented modulation setting, in the order the key steps through them.
    pub const ALL: [Modulation; 3] = [Modulation::Off, Modulation::Ring, Modulation::Noise];

    /// Where this setting sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|modulation| *modulation == self)
            .expect("every modulation setting is in ALL")
    }

    /// The setting at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this setting.
    pub fn name(self) -> &'static str {
        match self {
            Modulation::Off => "OFF",
            Modulation::Ring => "RING",
            Modulation::Noise => "NOISE",
        }
    }

    /// The modulation 3-bit field in the line 1 waveform's second byte.
    pub fn code(self) -> u8 {
        match self {
            Modulation::Off => 0b000,
            Modulation::Ring => 0b100,
            Modulation::Noise => 0b011,
        }
    }

    /// Decode the 3-bit field; only the two documented codes are settings, and
    /// undocumented combinations are left in the packed bytes untouched.
    pub fn from_code(code: u8) -> Modulation {
        match code & 0b111 {
            0b100 => Modulation::Ring,
            0b011 => Modulation::Noise,
            _ => Modulation::Off,
        }
    }
}

/// The CZ-101 vibrato waveform.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum VibratoWave {
    Triangle,
    SawUp,
    SawDown,
    Square,
}

impl VibratoWave {
    /// Every vibrato wave, in wave-number order.
    pub const ALL: [VibratoWave; 4] = [
        VibratoWave::Triangle,
        VibratoWave::SawUp,
        VibratoWave::SawDown,
        VibratoWave::Square,
    ];

    /// Where this wave sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every vibrato wave is in ALL")
    }

    /// The wave at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this wave.
    pub fn name(self) -> &'static str {
        match self {
            VibratoWave::Triangle => "TRIANGLE",
            VibratoWave::SawUp => "SAW UP",
            VibratoWave::SawDown => "SAW DOWN",
            VibratoWave::Square => "SQUARE",
        }
    }

    /// The one-hot pvk byte this wave is stored as.
    pub fn code(self) -> u8 {
        match self {
            VibratoWave::Triangle => 0x08,
            VibratoWave::SawUp => 0x04,
            VibratoWave::SawDown => 0x20,
            VibratoWave::Square => 0x02,
        }
    }

    /// Decode a pvk byte, defaulting an unknown value to triangle.
    pub fn from_code(code: u8) -> VibratoWave {
        match code {
            0x04 => VibratoWave::SawUp,
            0x20 => VibratoWave::SawDown,
            0x02 => VibratoWave::Square,
            _ => VibratoWave::Triangle,
        }
    }
}

/// The eight documented CZ-101 panel waveforms.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Waveform {
    Saw,
    Square,
    Pulse,
    DoubleSine,
    SawPulse,
    /// Waveform code 6 with window 1: Resonance I (saw).
    Resonance1,
    /// Waveform code 6 with window 2: Resonance II (triangle).
    Resonance2,
    /// Waveform code 6 with window 3: Resonance III (trapezoid).
    Resonance3,
}

impl Waveform {
    /// Every panel waveform, in manual order.
    pub const ALL: [Waveform; 8] = [
        Waveform::Saw,
        Waveform::Square,
        Waveform::Pulse,
        Waveform::DoubleSine,
        Waveform::SawPulse,
        Waveform::Resonance1,
        Waveform::Resonance2,
        Waveform::Resonance3,
    ];

    /// Where this waveform sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every waveform is in ALL")
    }

    /// The waveform at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this waveform.
    pub fn name(self) -> &'static str {
        match self {
            Waveform::Saw => "SAW",
            Waveform::Square => "SQUARE",
            Waveform::Pulse => "PULSE",
            Waveform::DoubleSine => "DOUBLE SINE",
            Waveform::SawPulse => "SAW PULSE",
            Waveform::Resonance1 => "RESONANCE 1",
            Waveform::Resonance2 => "RESONANCE 2",
            Waveform::Resonance3 => "RESONANCE 3",
        }
    }

    /// The 3-bit waveform code this waveform writes.
    fn code(self) -> u8 {
        match self {
            Waveform::Saw => 0b000,
            Waveform::Square => 0b001,
            Waveform::Pulse => 0b010,
            Waveform::DoubleSine => 0b100,
            Waveform::SawPulse => 0b101,
            Waveform::Resonance1 => 0b110,
            Waveform::Resonance2 => 0b110,
            Waveform::Resonance3 => 0b110,
        }
    }

    /// The window this waveform writes, for the three resonant forms only.
    fn window(self) -> Option<u8> {
        match self {
            Waveform::Saw => None,
            Waveform::Square => None,
            Waveform::Pulse => None,
            Waveform::DoubleSine => None,
            Waveform::SawPulse => None,
            Waveform::Resonance1 => Some(1),
            Waveform::Resonance2 => Some(2),
            Waveform::Resonance3 => Some(3),
        }
    }

    /// Decode a waveform code and the line's window; undocumented codes fall
    /// back to a plain saw and an unknown resonance to Resonance I, matching
    /// the emulator reference while leaving the raw bytes untouched.
    fn decode(code: u8, window: u8) -> Waveform {
        match code {
            0b000 => Waveform::Saw,
            0b001 => Waveform::Square,
            0b010 => Waveform::Pulse,
            0b100 => Waveform::DoubleSine,
            0b101 => Waveform::SawPulse,
            0b110 => match window {
                2 => Waveform::Resonance2,
                3 => Waveform::Resonance3,
                _ => Waveform::Resonance1,
            },
            _ => Waveform::Saw,
        }
    }
}

/// One step of a CZ 8-step envelope, in human units.
///
/// `rate` is the 0..=99 panel rate (the DCA machine range extends a little
/// above 99, so this is read unclamped); `level` is the 0..=99 panel level
/// (the DCO pitch level extends above 99). `falling` is the rate byte's top
/// bit. `sustain` is the level byte's top bit, the DCW envelope's sustain
/// mark; on DCA/DCO envelopes it is carried verbatim so a decoded step
/// re-encodes to the same bytes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    pub rate: u8,
    pub level: u8,
    pub falling: bool,
    pub sustain: bool,
}

/// One 8-step CZ envelope plus its 1-based end step (1..=8).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StepEnvelope {
    pub steps: [Step; 8],
    /// The last active step, 1..=8.
    pub end_step: u8,
}

impl Default for StepEnvelope {
    fn default() -> Self {
        Self {
            steps: [Step::default(); 8],
            end_step: 8,
        }
    }
}

impl StepEnvelope {
    /// The 1-based sustain step: the first step whose DCW sustain bit is set,
    /// or the end step when the envelope marks none.
    pub fn sustain_step(&self) -> u8 {
        for (index, step) in self.steps.iter().enumerate() {
            if step.sustain {
                return index as u8 + 1;
            }
        }
        self.end_step.clamp(1, 8)
    }
}

/// Which of the three CZ envelope encodings a group uses.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum EnvelopeKind {
    Dca,
    Dcw,
    Dco,
}

fn decode_rate(raw: u8, kind: EnvelopeKind) -> u8 {
    let byte = raw & 0x7F;
    match kind {
        EnvelopeKind::Dca => {
            if byte == 0 {
                0
            } else if byte == 119 {
                99
            } else {
                (u16::from(byte) * 99 / 119).min(255) as u8 + 1
            }
        }
        EnvelopeKind::Dcw => {
            if byte <= 8 {
                0
            } else if byte == 127 {
                99
            } else {
                (u16::from(byte - 8) * 99 / 119) as u8 + 1
            }
        }
        EnvelopeKind::Dco => {
            if byte == 0 {
                0
            } else if byte == 127 {
                99
            } else {
                (u16::from(byte) * 99 / 127) as u8 + 1
            }
        }
    }
}

fn encode_rate(rate: u8, kind: EnvelopeKind) -> u8 {
    match kind {
        EnvelopeKind::Dca => (u32::from(rate) * 119 / 99).min(127) as u8,
        EnvelopeKind::Dcw => {
            if rate == 0 {
                8
            } else {
                (u32::from(rate) * 119 / 99 + 8).min(127) as u8
            }
        }
        EnvelopeKind::Dco => {
            if rate == 0 {
                0
            } else {
                (u32::from(rate) * 127 / 99).min(127) as u8
            }
        }
    }
}

fn decode_level(raw: u8, kind: EnvelopeKind) -> u8 {
    let byte = raw & 0x7F;
    match kind {
        EnvelopeKind::Dca => {
            if byte == 0 {
                0
            } else {
                byte.saturating_sub(28)
            }
        }
        EnvelopeKind::Dcw => {
            if byte == 0 {
                0
            } else if byte == 127 {
                99
            } else {
                (u16::from(byte) * 99 / 127) as u8 + 1
            }
        }
        EnvelopeKind::Dco => {
            if byte <= 63 {
                byte
            } else {
                byte - 4
            }
        }
    }
}

fn encode_level(level: u8, kind: EnvelopeKind) -> u8 {
    match kind {
        EnvelopeKind::Dca => {
            if level == 0 {
                0
            } else {
                level.saturating_add(28).min(127)
            }
        }
        EnvelopeKind::Dcw => {
            if level == 0 {
                0
            } else {
                (u32::from(level) * 127 / 99).min(127) as u8
            }
        }
        EnvelopeKind::Dco => {
            if level <= 63 {
                level
            } else {
                level.saturating_add(4).min(127)
            }
        }
    }
}

fn decode_step(raw_rate: u8, raw_level: u8, kind: EnvelopeKind) -> Step {
    Step {
        rate: decode_rate(raw_rate, kind),
        level: decode_level(raw_level, kind),
        falling: raw_rate & 0x80 != 0,
        sustain: raw_level & 0x80 != 0,
    }
}

fn encode_step(step: Step, kind: EnvelopeKind) -> (u8, u8) {
    let rate = encode_rate(step.rate, kind) | if step.falling { 0x80 } else { 0 };
    let level = encode_level(step.level, kind) | if step.sustain { 0x80 } else { 0 };
    (rate, level)
}

/// A CEAZY voice in the packed 128-byte logical format.
///
/// Every byte is the raw logical byte after nibble unpacking, so a voice
/// re-encodes byte-for-byte through [`CeazyPatch`] and [`super::sysex`] even
/// for undocumented waveform codes, modulation combinations or high pflag bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PackedCeazyVoice(pub [u8; PATCH_LEN]);

impl Default for PackedCeazyVoice {
    fn default() -> Self {
        PackedCeazyVoice([0; PATCH_LEN])
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for PackedCeazyVoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PackedCeazyVoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = <Vec<u8> as serde::Deserialize>::deserialize(deserializer)?;
        if bytes.len() != PATCH_LEN {
            return Err(serde::de::Error::custom(
                "packed CEAZY voice is not 128 bytes",
            ));
        }
        let mut arr = [0u8; PATCH_LEN];
        arr.copy_from_slice(&bytes);
        Ok(PackedCeazyVoice(arr))
    }
}

/// A parsed CEAZY patch: the raw 128 bytes plus the voice name the SysEx
/// itself does not carry.
///
/// The raw bytes are the source of truth. Typed accessors decode the documented
/// fields; typed setters rewrite only the bits they own, so untouched fields —
/// and undocumented bits sharing a byte with an edited field — stay identical.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CeazyPatch {
    packed: PackedCeazyVoice,
    /// The voice name; SysEx carries none, so bank code or the player supplies it.
    pub name: String,
}

impl CeazyPatch {
    /// Parse a patch from the packed 128-byte CZ voice.
    ///
    /// The SysEx carries no name, so `name` is left empty.
    pub fn from_packed(packed: &PackedCeazyVoice) -> CeazyPatch {
        CeazyPatch {
            packed: *packed,
            name: String::new(),
        }
    }

    /// Emit the raw 128-byte voice, byte-for-byte as stored.
    pub fn to_packed(&self) -> PackedCeazyVoice {
        self.packed
    }

    /// The line-select mode (pflag bits 1:0).
    pub fn line_select(&self) -> LineSelect {
        LineSelect::from_index(usize::from(self.packed.0[OFF_PFLAG] & PFLAG_LINE_MASK))
    }

    /// Set the line-select mode, preserving the octave and undocumented bits.
    pub fn set_line_select(&mut self, line: LineSelect) {
        let raw = self.packed.0[OFF_PFLAG];
        self.packed.0[OFF_PFLAG] = (raw & !PFLAG_LINE_MASK) | line.index() as u8;
    }

    /// The patch octave, -1, 0 or +1 (pflag bits 3:2).
    pub fn octave(&self) -> i8 {
        match (self.packed.0[OFF_PFLAG] & PFLAG_OCTAVE_MASK) >> PFLAG_OCTAVE_SHIFT {
            1 => 1,
            2 => -1,
            _ => 0,
        }
    }

    /// Set the patch octave, preserving line select and undocumented bits.
    pub fn set_octave(&mut self, octave: i8) {
        let bits = match octave {
            value if value > 0 => 1u8,
            value if value < 0 => 2u8,
            _ => 0u8,
        };
        let raw = self.packed.0[OFF_PFLAG];
        self.packed.0[OFF_PFLAG] = (raw & !PFLAG_OCTAVE_MASK) | (bits << PFLAG_OCTAVE_SHIFT);
    }

    /// Whether detune direction is down (pds bit 0).
    pub fn detune_down(&self) -> bool {
        self.packed.0[OFF_DETUNE_DIRECTION] & 1 != 0
    }

    /// Set the detune direction, preserving undocumented bits of the pds byte.
    pub fn set_detune_down(&mut self, down: bool) {
        let raw = self.packed.0[OFF_DETUNE_DIRECTION] & !1;
        self.packed.0[OFF_DETUNE_DIRECTION] = raw | u8::from(down);
    }

    /// Detune coarse octave, 0..=3 by the manual (real dumps reach higher).
    pub fn detune_octave(&self) -> u8 {
        self.packed.0[OFF_DETUNE_COARSE] / 12
    }

    /// Set the detune coarse octave, keeping the semitone note.
    pub fn set_detune_octave(&mut self, octave: u8) {
        let note = self.packed.0[OFF_DETUNE_COARSE] % 12;
        let coarse = u32::from(octave) * 12 + u32::from(note);
        self.packed.0[OFF_DETUNE_COARSE] = coarse.min(127) as u8;
    }

    /// Detune coarse semitone, 0..=11.
    pub fn detune_note(&self) -> u8 {
        self.packed.0[OFF_DETUNE_COARSE] % 12
    }

    /// Set the detune coarse semitone, keeping the octave.
    pub fn set_detune_note(&mut self, note: u8) {
        let octave = u32::from(self.packed.0[OFF_DETUNE_COARSE] / 12);
        let coarse = octave * 12 + u32::from(note % 12);
        self.packed.0[OFF_DETUNE_COARSE] = coarse.min(127) as u8;
    }

    /// Detune fine, 0..=60 in 1/60-semitone steps.
    ///
    /// The fine field is the documented 6-bit nibble value stored left-shifted
    /// by two in the logical byte: 0x08 is fine 2, 0xFC is fine 60.
    pub fn detune_fine(&self) -> u8 {
        let field = self.packed.0[OFF_DETUNE_FINE] >> 2;
        let high = field >> 4;
        let low = field & 0x0F;
        if high == 0 { low } else { high * 15 + low }
    }

    /// Set the detune fine value, clamped to 0..=60.
    pub fn set_detune_fine(&mut self, fine: u8) {
        let fine = fine.min(60);
        let (high, low) = if fine <= 15 {
            (0u8, fine)
        } else {
            let high = (fine - 1) / 15;
            (high, fine - 15 * high)
        };
        self.packed.0[OFF_DETUNE_FINE] = (high << 4 | low) << 2;
    }

    /// The vibrato waveform (pvk).
    pub fn vibrato_wave(&self) -> VibratoWave {
        VibratoWave::from_code(self.packed.0[OFF_VIBRATO_WAVE])
    }

    /// Set the vibrato waveform.
    pub fn set_vibrato_wave(&mut self, wave: VibratoWave) {
        self.packed.0[OFF_VIBRATO_WAVE] = wave.code();
    }

    /// The vibrato delay, 0..=99.
    pub fn vibrato_delay(&self) -> u8 {
        self.packed.0[OFF_VIBRATO_DELAY].min(99)
    }

    /// Set the vibrato delay, clamped to 0..=99.
    pub fn set_vibrato_delay(&mut self, value: u8) {
        let bytes = vibrato_bytes(OFF_VIBRATO_DELAY, value);
        self.packed.0[OFF_VIBRATO_DELAY..OFF_VIBRATO_DELAY + 3].copy_from_slice(&bytes);
    }

    /// The vibrato rate, 0..=99.
    pub fn vibrato_rate(&self) -> u8 {
        self.packed.0[OFF_VIBRATO_RATE].min(99)
    }

    /// Set the vibrato rate, clamped to 0..=99.
    pub fn set_vibrato_rate(&mut self, value: u8) {
        let bytes = vibrato_bytes(OFF_VIBRATO_RATE, value);
        self.packed.0[OFF_VIBRATO_RATE..OFF_VIBRATO_RATE + 3].copy_from_slice(&bytes);
    }

    /// The vibrato depth, 0..=99.
    pub fn vibrato_depth(&self) -> u8 {
        self.packed.0[OFF_VIBRATO_DEPTH].min(99)
    }

    /// Set the vibrato depth, clamped to 0..=99.
    pub fn set_vibrato_depth(&mut self, value: u8) {
        let bytes = vibrato_bytes(OFF_VIBRATO_DEPTH, value);
        self.packed.0[OFF_VIBRATO_DEPTH..OFF_VIBRATO_DEPTH + 3].copy_from_slice(&bytes);
    }

    fn window(&self, base: usize) -> u8 {
        let byte1 = self.packed.0[base];
        let byte2 = self.packed.0[base + 1];
        ((byte1 & 1) << 2) | (byte2 >> 6)
    }

    fn set_window(&mut self, base: usize, window: u8) {
        let window = window & 0b111;
        let byte1 = &mut self.packed.0[base];
        *byte1 = (*byte1 & !1) | (window >> 2);
        let byte2 = &mut self.packed.0[base + 1];
        *byte2 = (*byte2 & 0x3F) | ((window & 0b11) << 6);
    }

    fn first_wave(&self, base: usize) -> Waveform {
        let code = (self.packed.0[base] >> WAVE_FIRST_SHIFT) & 0b111;
        Waveform::decode(code, self.window(base))
    }

    fn set_first_wave(&mut self, base: usize, wave: Waveform) {
        let byte1 = &mut self.packed.0[base];
        *byte1 = (*byte1 & !(0b111 << WAVE_FIRST_SHIFT)) | (wave.code() << WAVE_FIRST_SHIFT);
        if let Some(window) = wave.window() {
            self.set_window(base, window);
        }
    }

    fn second_wave(&self, base: usize) -> Option<Waveform> {
        let byte1 = self.packed.0[base];
        if byte1 & WAVE_SECOND_ENABLE == 0 {
            return None;
        }
        let code = (byte1 >> WAVE_SECOND_SHIFT) & 0b111;
        Some(Waveform::decode(code, self.window(base)))
    }

    fn set_second_wave(&mut self, base: usize, wave: Option<Waveform>) {
        match wave {
            None => {
                self.packed.0[base] &= !WAVE_SECOND_ENABLE;
            }
            Some(wave) => {
                let byte1 = &mut self.packed.0[base];
                *byte1 = (*byte1 & !(0b111 << WAVE_SECOND_SHIFT))
                    | (wave.code() << WAVE_SECOND_SHIFT)
                    | WAVE_SECOND_ENABLE;
                if let Some(window) = wave.window() {
                    self.set_window(base, window);
                }
            }
        }
    }

    /// Line 1's first (primary) waveform.
    pub fn line1_first_wave(&self) -> Waveform {
        self.first_wave(OFF_LINE1_WAVE)
    }

    /// Set line 1's first waveform; a resonant wave also writes the line's
    /// shared window bits, and a non-resonant one leaves them alone.
    pub fn set_line1_first_wave(&mut self, wave: Waveform) {
        self.set_first_wave(OFF_LINE1_WAVE, wave);
    }

    /// Line 1's second ("window") waveform when its enable bit is set.
    pub fn line1_second_wave(&self) -> Option<Waveform> {
        self.second_wave(OFF_LINE1_WAVE)
    }

    /// Set or clear line 1's second waveform.
    pub fn set_line1_second_wave(&mut self, wave: Option<Waveform>) {
        self.set_second_wave(OFF_LINE1_WAVE, wave);
    }

    /// The voice's ring/noise modulation setting (line 1 waveform byte 2 bits 5:3).
    pub fn line1_modulation(&self) -> Modulation {
        Modulation::from_code((self.packed.0[OFF_LINE1_WAVE + 1] >> MOD_SHIFT) & 0b111)
    }

    /// Set the voice's ring/noise modulation, preserving the window, output
    /// and unused bits of the waveform's second byte.
    pub fn set_line1_modulation(&mut self, modulation: Modulation) {
        let byte2 = &mut self.packed.0[OFF_LINE1_WAVE + 1];
        *byte2 = (*byte2 & !MOD_MASK) | (modulation.code() << MOD_SHIFT);
    }

    /// Line 2's first waveform.
    pub fn line2_first_wave(&self) -> Waveform {
        self.first_wave(OFF_LINE2_WAVE)
    }

    /// Set line 2's first waveform; a resonant wave also writes line 2's
    /// shared window bits, and a non-resonant one leaves them alone.
    pub fn set_line2_first_wave(&mut self, wave: Waveform) {
        self.set_first_wave(OFF_LINE2_WAVE, wave);
    }

    /// Line 2's second ("window") waveform when its enable bit is set.
    pub fn line2_second_wave(&self) -> Option<Waveform> {
        self.second_wave(OFF_LINE2_WAVE)
    }

    /// Set or clear line 2's second waveform.
    pub fn set_line2_second_wave(&mut self, wave: Option<Waveform>) {
        self.set_second_wave(OFF_LINE2_WAVE, wave);
    }

    fn key_follow(&self, offset: usize, table: &[u8; 10]) -> u8 {
        // The second byte is the machine table value the hardware and SynthLib
        // read; some real dumps leave the redundant first byte undefined.
        let machine = self.packed.0[offset + 1];
        table
            .iter()
            .position(|&entry| entry == machine)
            .unwrap_or(0) as u8
    }

    fn set_key_follow(&mut self, offset: usize, table: &[u8; 10], value: u8) {
        let value = value.min(9);
        self.packed.0[offset] = value;
        self.packed.0[offset + 1] = table[usize::from(value)];
    }

    /// Line 1 DCA key follow, 0..=9.
    pub fn line1_dca_key_follow(&self) -> u8 {
        self.key_follow(OFF_LINE1_DCA_KEY_FOLLOW, &DCA_KEY_FOLLOW_TABLE)
    }

    /// Set line 1 DCA key follow, 0..=9 (writes xMD and the xMV table byte).
    pub fn set_line1_dca_key_follow(&mut self, value: u8) {
        self.set_key_follow(OFF_LINE1_DCA_KEY_FOLLOW, &DCA_KEY_FOLLOW_TABLE, value);
    }

    /// Line 1 DCW key follow, 0..=9.
    pub fn line1_dcw_key_follow(&self) -> u8 {
        self.key_follow(OFF_LINE1_DCW_KEY_FOLLOW, &DCW_KEY_FOLLOW_TABLE)
    }

    /// Set line 1 DCW key follow, 0..=9.
    pub fn set_line1_dcw_key_follow(&mut self, value: u8) {
        self.set_key_follow(OFF_LINE1_DCW_KEY_FOLLOW, &DCW_KEY_FOLLOW_TABLE, value);
    }

    /// Line 2 DCA key follow, 0..=9.
    pub fn line2_dca_key_follow(&self) -> u8 {
        self.key_follow(OFF_LINE2_DCA_KEY_FOLLOW, &DCA_KEY_FOLLOW_TABLE)
    }

    /// Set line 2 DCA key follow, 0..=9.
    pub fn set_line2_dca_key_follow(&mut self, value: u8) {
        self.set_key_follow(OFF_LINE2_DCA_KEY_FOLLOW, &DCA_KEY_FOLLOW_TABLE, value);
    }

    /// Line 2 DCW key follow, 0..=9.
    pub fn line2_dcw_key_follow(&self) -> u8 {
        self.key_follow(OFF_LINE2_DCW_KEY_FOLLOW, &DCW_KEY_FOLLOW_TABLE)
    }

    /// Set line 2 DCW key follow, 0..=9.
    pub fn set_line2_dcw_key_follow(&mut self, value: u8) {
        self.set_key_follow(OFF_LINE2_DCW_KEY_FOLLOW, &DCW_KEY_FOLLOW_TABLE, value);
    }

    fn envelope(&self, steps_offset: usize, end_offset: usize, kind: EnvelopeKind) -> StepEnvelope {
        let mut steps = [Step::default(); 8];
        for (index, step) in steps.iter_mut().enumerate() {
            *step = decode_step(
                self.packed.0[steps_offset + index * 2],
                self.packed.0[steps_offset + index * 2 + 1],
                kind,
            );
        }
        StepEnvelope {
            steps,
            end_step: (self.packed.0[end_offset] & 0x07) + 1,
        }
    }

    fn set_envelope(
        &mut self,
        steps_offset: usize,
        end_offset: usize,
        kind: EnvelopeKind,
        envelope: &StepEnvelope,
    ) {
        for (index, step) in envelope.steps.iter().enumerate() {
            let (rate, level) = encode_step(*step, kind);
            self.packed.0[steps_offset + index * 2] = rate;
            self.packed.0[steps_offset + index * 2 + 1] = level;
        }
        self.packed.0[end_offset] = envelope.end_step.clamp(1, 8) - 1;
    }

    /// Line 1 DCA (amplitude) 8-step envelope.
    pub fn line1_dca_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE1_DCA, OFF_LINE1_DCA_END, EnvelopeKind::Dca)
    }

    /// Replace line 1 DCA envelope.
    pub fn set_line1_dca_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE1_DCA,
            OFF_LINE1_DCA_END,
            EnvelopeKind::Dca,
            envelope,
        );
    }

    /// Line 1 DCW (wave shape) 8-step envelope.
    pub fn line1_dcw_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE1_DCW, OFF_LINE1_DCW_END, EnvelopeKind::Dcw)
    }

    /// Replace line 1 DCW envelope.
    pub fn set_line1_dcw_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE1_DCW,
            OFF_LINE1_DCW_END,
            EnvelopeKind::Dcw,
            envelope,
        );
    }

    /// Line 1 DCO (pitch) 8-step envelope.
    pub fn line1_dco_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE1_DCO, OFF_LINE1_DCO_END, EnvelopeKind::Dco)
    }

    /// Replace line 1 DCO envelope.
    pub fn set_line1_dco_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE1_DCO,
            OFF_LINE1_DCO_END,
            EnvelopeKind::Dco,
            envelope,
        );
    }

    /// Line 2 DCA (amplitude) 8-step envelope.
    pub fn line2_dca_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE2_DCA, OFF_LINE2_DCA_END, EnvelopeKind::Dca)
    }

    /// Replace line 2 DCA envelope.
    pub fn set_line2_dca_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE2_DCA,
            OFF_LINE2_DCA_END,
            EnvelopeKind::Dca,
            envelope,
        );
    }

    /// Line 2 DCW (wave shape) 8-step envelope.
    pub fn line2_dcw_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE2_DCW, OFF_LINE2_DCW_END, EnvelopeKind::Dcw)
    }

    /// Replace line 2 DCW envelope.
    pub fn set_line2_dcw_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE2_DCW,
            OFF_LINE2_DCW_END,
            EnvelopeKind::Dcw,
            envelope,
        );
    }

    /// Line 2 DCO (pitch) 8-step envelope.
    pub fn line2_dco_envelope(&self) -> StepEnvelope {
        self.envelope(OFF_LINE2_DCO, OFF_LINE2_DCO_END, EnvelopeKind::Dco)
    }

    /// Replace line 2 DCO envelope.
    pub fn set_line2_dco_envelope(&mut self, envelope: &StepEnvelope) {
        self.set_envelope(
            OFF_LINE2_DCO,
            OFF_LINE2_DCO_END,
            EnvelopeKind::Dco,
            envelope,
        );
    }

    /// Project line 1's DCA envelope onto the shared `ADSR` box's four positions.
    ///
    /// This is the one mapping between a CEAZY patch and the shared `ADSR` box:
    /// the box seeds from it, and while the box equals this seed the machine
    /// plays both lines' full 8-step DCA envelopes. The projection turns the
    /// CZ's faster-is-higher rates into the rack's longer-is-higher positions
    /// and takes the sustain level from the sustain/end step. It is a seed for
    /// the box, not a lossy rewrite of the stored 8-step envelope.
    pub fn amp_env(&self) -> AmpEnvSettings {
        let envelope = self.line1_dca_envelope();
        let end = usize::from(envelope.end_step.clamp(1, 8) - 1);
        let sustain_index = usize::from(envelope.sustain_step().clamp(1, 8) - 1);
        let rate_position = |index: usize| {
            let rate = u16::from(envelope.steps[index.min(7)].rate.min(99));
            1.0 - rate as f32 / 99.0
        };
        let release_index = if sustain_index < end {
            sustain_index + 1
        } else {
            end
        };
        AmpEnvSettings {
            attack: rate_position(0),
            decay: rate_position(1.min(end)),
            sustain: f32::from(envelope.steps[sustain_index].level.min(99)) / 99.0,
            release: rate_position(release_index),
        }
        .clamped()
    }
}

/// The `CEAZY INIT` voice: a plain audible sawtooth patch whose DCA and DCW
/// envelopes hold full open and whose DCO envelope stays at base pitch.
pub fn default_patch() -> CeazyPatch {
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
    patch.name = "CEAZY INIT".to_string();
    patch.set_line_select(LineSelect::One);
    patch.set_octave(0);
    patch.set_detune_down(false);
    patch.set_detune_fine(0);
    patch.set_detune_octave(0);
    patch.set_detune_note(0);
    patch.set_vibrato_wave(VibratoWave::Triangle);
    patch.set_vibrato_delay(0);
    patch.set_vibrato_rate(0);
    patch.set_vibrato_depth(0);
    patch.set_line1_first_wave(Waveform::Saw);
    patch.set_line1_second_wave(None);
    patch.set_line1_modulation(Modulation::Off);
    patch.set_line2_first_wave(Waveform::Saw);
    patch.set_line2_second_wave(None);
    patch.set_line1_dca_key_follow(0);
    patch.set_line1_dcw_key_follow(0);
    patch.set_line2_dca_key_follow(0);
    patch.set_line2_dcw_key_follow(0);

    let open = Step {
        rate: 99,
        level: 99,
        falling: false,
        sustain: false,
    };
    // Hold full level at step 7 while the key is down, then release to silence at step 8 so key-off
    // finishes the voice instead of droning on a full-level end step.
    let hold = Step {
        sustain: true,
        ..open
    };
    let release = Step {
        rate: 70,
        level: 0,
        falling: true,
        sustain: false,
    };
    let dca = StepEnvelope {
        steps: [open, open, open, open, open, open, hold, release],
        end_step: 8,
    };
    let dcw = StepEnvelope {
        steps: [open; 8],
        end_step: 8,
    };
    let flat = Step {
        rate: 99,
        level: 0,
        falling: false,
        sustain: false,
    };
    let dco = StepEnvelope {
        steps: [flat; 8],
        end_step: 8,
    };
    patch.set_line1_dca_envelope(&dca);
    patch.set_line1_dcw_envelope(&dcw);
    patch.set_line1_dco_envelope(&dco);
    patch.set_line2_dca_envelope(&dca);
    patch.set_line2_dcw_envelope(&dcw);
    patch.set_line2_dco_envelope(&dco);
    patch
}
