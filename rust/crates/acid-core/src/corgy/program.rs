//! The CORGY program model: the 143-byte M1 program layout and its typed view.
//!
//! The byte layout is the M1 Program Parameter Dump structure (Korg M1
//! Owner's/Service Manual; parameter offsets cross-checked against the
//! Patchwork MIT reference and MAME's `korgm1.cpp`, BSD-3-Clause — see
//! `NOTICE`). Accuracy is Option A: the layout and SysEx codec are the patch
//! model, while the engine renders the parameters functionally in floating
//! point.
//!
//! Every raw byte is kept verbatim in [`PackedCorgyProgram`]: [`CorgyPatch`]
//! holds those bytes plus a display name, and its typed setters rewrite only
//! the bytes/bits they own. Sections we do not expose (aftertouch, joystick,
//! effects and their parameter bytes) therefore survive import byte-for-byte.
//!
//! The raw 143-byte map (voice 1 at 63..=102, voice 2 at 103..=142):
//!
//! ```text
//!   0..=9    program name, 10 ASCII bytes, space padded
//!   10       osc mode (0 single, 1 double, 2 drums preserved raw)
//!   11       assign: bit 0 mono, bit 1 hold, other bits preserved
//!   12       OSC1 multisound slot
//!   13       OSC1 octave (0 = 16', 1 = 8', 2 = 4')
//!   14       OSC2 multisound slot
//!   15       OSC2 octave
//!   16       OSC2 interval (-12..=+12, signed byte)
//!   17       OSC2 detune (-50..=+50, signed byte)
//!   18       OSC2 delay start (0..=99)
//!   19       pitch MG flags: bits 1:0 wave, bit 2 osc1, bit 3 osc2, bit 4 key sync
//!   20..=22  pitch MG frequency, delay, intensity (0..=99)
//!   23       VDF MG flags (same bit layout)
//!   24..=26  VDF MG frequency, delay, intensity (0..=99)
//!   27..=31  aftertouch (preserved)
//!   32..=37  joystick (preserved)
//!   38..=46  effects 1/2 types, balances, output pans, routing (preserved)
//!   47..=62  effect parameters (preserved)
//!   63..=102 voice 1 (OSC1) parameters, 40 bytes
//!   103..=142 voice 2 (OSC2) parameters, 40 bytes
//! ```
//!
//! Each 40-byte voice block:
//!
//! ```text
//!   +0..=7   pitch EG: start level (signed), attack time, attack level (signed),
//!            decay time, release time, release level (signed),
//!            time key track (signed), intensity
//!   +8..=14  VDF: cutoff, kbd center, cutoff kbd track (signed),
//!            EG intensity (signed), EG time kbd track (signed),
//!            EG time vel sens (signed), EG intensity vel sens (signed)
//!   +15..=22 VDF EG: attack time/level, break point, decay time/level,
//!            sustain level, release time/level
//!   +23..=28 VDA: level, kbd center, kbd track (signed), velocity sens (signed),
//!            EG time kbd track (signed), EG time vel sens (signed)
//!   +29..=35 VDA EG: attack time/level, break point, decay time/level,
//!            sustain level, release time
//!   +36..=39 EG time switches: VDF kbd track, VDF vel sens, VDA kbd track,
//!            VDA vel sens (0/1)
//! ```
//!
//! Signed parameters are two's-complement bytes; typed getters/setters clamp
//! to the documented range (-99..=+99 unless noted) without touching other
//! bytes.

use crate::adsr::AmpEnvSettings;

/// The length of a CORGY program in raw bytes.
pub const PROGRAM_LEN: usize = 143;

// Global offsets.
const OFF_NAME: usize = 0;
const NAME_LEN: usize = 10;
const OFF_OSC_MODE: usize = 10;
const OFF_ASSIGN: usize = 11;
const OFF_OSC1_MULTISOUND: usize = 12;
const OFF_OSC1_OCTAVE: usize = 13;
const OFF_OSC2_MULTISOUND: usize = 14;
const OFF_OSC2_OCTAVE: usize = 15;
const OFF_OSC2_INTERVAL: usize = 16;
const OFF_OSC2_DETUNE: usize = 17;
const OFF_OSC2_DELAY: usize = 18;
const OFF_PITCH_MG_FLAGS: usize = 19;
const OFF_PITCH_MG_FREQ: usize = 20;
const OFF_PITCH_MG_DELAY: usize = 21;
const OFF_PITCH_MG_INTENSITY: usize = 22;
const OFF_VDF_MG_FLAGS: usize = 23;
const OFF_VDF_MG_FREQ: usize = 24;
const OFF_VDF_MG_DELAY: usize = 25;
const OFF_VDF_MG_INTENSITY: usize = 26;

// Voice block geometry: voice 1 (OSC1) at 63, voice 2 (OSC2) at 103.
const VOICE1_OFFSET: usize = 63;
const VOICE_LEN: usize = 40;

// Voice-relative offsets.
const VO_PITCH_EG_START_LEVEL: usize = 0;
const VO_PITCH_EG_ATTACK_TIME: usize = 1;
const VO_PITCH_EG_ATTACK_LEVEL: usize = 2;
const VO_PITCH_EG_DECAY_TIME: usize = 3;
const VO_PITCH_EG_RELEASE_TIME: usize = 4;
const VO_PITCH_EG_RELEASE_LEVEL: usize = 5;
const VO_PITCH_EG_TIME_KEY_TRACK: usize = 6;
const VO_PITCH_EG_INTENSITY: usize = 7;

const VO_VDF_CUTOFF: usize = 8;
const VO_VDF_KBD_CENTER: usize = 9;
const VO_VDF_CUTOFF_KBD_TRACK: usize = 10;
const VO_VDF_EG_INTENSITY: usize = 11;
const VO_VDF_EG_TIME_KBD_TRACK: usize = 12;
const VO_VDF_EG_TIME_VEL_SENS: usize = 13;
const VO_VDF_EG_INTENSITY_VEL_SENS: usize = 14;

const VO_VDF_EG_ATTACK_TIME: usize = 15;
const VO_VDF_EG_ATTACK_LEVEL: usize = 16;
const VO_VDF_EG_BREAK_POINT: usize = 17;
const VO_VDF_EG_DECAY_TIME: usize = 18;
const VO_VDF_EG_DECAY_LEVEL: usize = 19;
const VO_VDF_EG_SUSTAIN_LEVEL: usize = 20;
const VO_VDF_EG_RELEASE_TIME: usize = 21;
const VO_VDF_EG_RELEASE_LEVEL: usize = 22;

const VO_VDA_LEVEL: usize = 23;
const VO_VDA_KBD_CENTER: usize = 24;
const VO_VDA_KBD_TRACK: usize = 25;
const VO_VDA_VELOCITY_SENS: usize = 26;
const VO_VDA_EG_TIME_KBD_TRACK: usize = 27;
const VO_VDA_EG_TIME_VEL_SENS: usize = 28;

const VO_VDA_EG_ATTACK_TIME: usize = 29;
const VO_VDA_EG_ATTACK_LEVEL: usize = 30;
const VO_VDA_EG_BREAK_POINT: usize = 31;
const VO_VDA_EG_DECAY_TIME: usize = 32;
const VO_VDA_EG_DECAY_LEVEL: usize = 33;
const VO_VDA_EG_SUSTAIN_LEVEL: usize = 34;
const VO_VDA_EG_RELEASE_TIME: usize = 35;

const VO_VDF_EG_TIME_KBD_TRACK_SWITCH: usize = 36;
const VO_VDF_EG_TIME_VEL_SENS_SWITCH: usize = 37;
const VO_VDA_EG_TIME_KBD_TRACK_SWITCH: usize = 38;
const VO_VDA_EG_TIME_VEL_SENS_SWITCH: usize = 39;

// Assign bits.
const ASSIGN_MONO: u8 = 1 << 0;
const ASSIGN_HOLD: u8 = 1 << 1;

// MG flag bits.
const MG_WAVE_MASK: u8 = 0b11;
const MG_OSC1: u8 = 1 << 2;
const MG_OSC2: u8 = 1 << 3;
const MG_KEY_SYNC: u8 = 1 << 4;

const MAX_LEVEL: i8 = 99;

fn voice_base(osc: Oscillator) -> usize {
    VOICE1_OFFSET + VOICE_LEN * osc.index()
}

/// The program's oscillator mode.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum OscMode {
    Single,
    Double,
}

impl OscMode {
    /// Every selectable oscillator mode, in selector order.
    pub const ALL: [OscMode; 2] = [OscMode::Single, OscMode::Double];

    /// Where this mode sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every osc mode is in ALL")
    }

    /// The mode at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this mode.
    pub fn name(self) -> &'static str {
        match self {
            OscMode::Single => "SINGLE",
            OscMode::Double => "DOUBLE",
        }
    }
}

/// The oscillator octave, 16' / 8' / 4'.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Octave {
    Down16,
    Normal8,
    Up4,
}

impl Octave {
    /// Every octave, in selector order.
    pub const ALL: [Octave; 3] = [Octave::Down16, Octave::Normal8, Octave::Up4];

    /// Where this octave sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|octave| *octave == self)
            .expect("every octave is in ALL")
    }

    /// The octave at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this octave.
    pub fn name(self) -> &'static str {
        match self {
            Octave::Down16 => "16'",
            Octave::Normal8 => "8'",
            Octave::Up4 => "4'",
        }
    }

    /// The program byte value this octave writes.
    pub fn code(self) -> u8 {
        match self {
            Octave::Down16 => 0,
            Octave::Normal8 => 1,
            Octave::Up4 => 2,
        }
    }

    /// Decode a program byte; undocumented values fall back to 8'.
    pub fn from_code(code: u8) -> Octave {
        match code {
            0 => Octave::Down16,
            2 => Octave::Up4,
            _ => Octave::Normal8,
        }
    }
}

/// The pitch/VDF MG waveform.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MgWave {
    Triangle,
    SawUp,
    SawDown,
    Square,
}

impl MgWave {
    /// Every MG wave, in waveform-code order.
    pub const ALL: [MgWave; 4] = [
        MgWave::Triangle,
        MgWave::SawUp,
        MgWave::SawDown,
        MgWave::Square,
    ];

    /// Where this wave sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every MG wave is in ALL")
    }

    /// The wave at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this wave.
    pub fn name(self) -> &'static str {
        match self {
            MgWave::Triangle => "TRIANGLE",
            MgWave::SawUp => "SAW UP",
            MgWave::SawDown => "SAW DOWN",
            MgWave::Square => "SQUARE",
        }
    }

    /// The 2-bit waveform code this wave writes.
    pub fn code(self) -> u8 {
        match self {
            MgWave::Triangle => 0,
            MgWave::SawUp => 1,
            MgWave::SawDown => 2,
            MgWave::Square => 3,
        }
    }

    /// Decode the 2-bit waveform field.
    pub fn from_code(code: u8) -> MgWave {
        match code & MG_WAVE_MASK {
            0 => MgWave::Triangle,
            1 => MgWave::SawUp,
            2 => MgWave::SawDown,
            3 => MgWave::Square,
            _ => MgWave::Triangle,
        }
    }
}

/// One of the program's two oscillator voices.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Oscillator {
    One,
    Two,
}

impl Oscillator {
    /// Both oscillators, in voice-block order.
    pub const ALL: [Oscillator; 2] = [Oscillator::One, Oscillator::Two];

    /// Where this oscillator sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|osc| *osc == self)
            .expect("every oscillator is in ALL")
    }

    /// The oscillator at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this oscillator.
    pub fn name(self) -> &'static str {
        match self {
            Oscillator::One => "OSC 1",
            Oscillator::Two => "OSC 2",
        }
    }
}

/// A CORGY program in the packed 143-byte M1 layout.
///
/// Every byte is stored verbatim, so an imported program re-encodes
/// byte-for-byte through [`super::sysex`] even when it carries undocumented
/// bit combinations or preserved-only aftertouch/joystick/effects bytes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PackedCorgyProgram(pub [u8; PROGRAM_LEN]);

impl Default for PackedCorgyProgram {
    fn default() -> Self {
        PackedCorgyProgram([0; PROGRAM_LEN])
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for PackedCorgyProgram {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PackedCorgyProgram {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = <Vec<u8> as serde::Deserialize>::deserialize(deserializer)?;
        if bytes.len() != PROGRAM_LEN {
            return Err(serde::de::Error::custom(
                "packed CORGY program is not 143 bytes",
            ));
        }
        let mut arr = [0u8; PROGRAM_LEN];
        arr.copy_from_slice(&bytes);
        Ok(PackedCorgyProgram(arr))
    }
}

/// A parsed CORGY program: the raw 143 bytes plus the display name.
///
/// The raw bytes are the source of truth. Typed accessors decode documented
/// fields; typed setters rewrite only the bytes/bits they own. `name` is a
/// display name initialised from the bytes at offset 0..=9; bank code may
/// replace it without altering the raw program bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CorgyPatch {
    packed: PackedCorgyProgram,
    /// The display name; initialised from the packed name bytes.
    pub name: String,
}

fn decode_name(bytes: &[u8]) -> String {
    let mut name = String::with_capacity(NAME_LEN);
    for &byte in bytes.iter().take(NAME_LEN) {
        let ch = if byte == 0 || !byte.is_ascii() {
            ' '
        } else {
            byte as char
        };
        name.push(ch);
    }
    name.trim_end().to_string()
}

impl CorgyPatch {
    /// Parse a program from the packed 143-byte layout.
    pub fn from_packed(packed: &PackedCorgyProgram) -> CorgyPatch {
        let name = decode_name(&packed.0[OFF_NAME..OFF_NAME + NAME_LEN]);
        CorgyPatch {
            packed: *packed,
            name,
        }
    }

    /// Emit the raw 143-byte program, byte-for-byte as stored.
    pub fn to_packed(&self) -> PackedCorgyProgram {
        self.packed
    }

    /// The display name.
    pub fn display_name(&self) -> &str {
        &self.name
    }

    /// The program name decoded from the packed name bytes (0..=9).
    pub fn program_name(&self) -> String {
        decode_name(&self.packed.0[OFF_NAME..OFF_NAME + NAME_LEN])
    }

    /// Set the program name: up to 10 ASCII bytes, space padded, updating both
    /// the packed bytes and the display name. Non-ASCII bytes become spaces.
    pub fn set_program_name(&mut self, name: &str) {
        let mut bytes = [b' '; NAME_LEN];
        for (slot, byte) in bytes.iter_mut().zip(name.bytes()) {
            *slot = if byte == 0 || !byte.is_ascii() {
                b' '
            } else {
                byte
            };
        }
        self.packed.0[OFF_NAME..OFF_NAME + NAME_LEN].copy_from_slice(&bytes);
        self.name = decode_name(&bytes);
    }

    fn unsigned(&self, offset: usize) -> u8 {
        self.packed.0[offset].min(99)
    }

    fn set_unsigned(&mut self, offset: usize, value: u8) {
        self.packed.0[offset] = value.min(99);
    }

    fn signed(&self, offset: usize) -> i8 {
        (self.packed.0[offset] as i8).clamp(-MAX_LEVEL, MAX_LEVEL)
    }

    fn set_signed(&mut self, offset: usize, value: i8) {
        self.packed.0[offset] = value.clamp(-MAX_LEVEL, MAX_LEVEL) as u8;
    }

    fn flag(&self, offset: usize, mask: u8) -> bool {
        self.packed.0[offset] & mask != 0
    }

    fn set_flag(&mut self, offset: usize, mask: u8, value: bool) {
        let raw = self.packed.0[offset];
        self.packed.0[offset] = if value { raw | mask } else { raw & !mask };
    }

    fn switch(&self, offset: usize) -> bool {
        self.packed.0[offset] != 0
    }

    fn set_switch(&mut self, offset: usize, value: bool) {
        self.packed.0[offset] = u8::from(value);
    }

    fn mg_wave(&self, offset: usize) -> MgWave {
        MgWave::from_code(self.packed.0[offset] & MG_WAVE_MASK)
    }

    fn set_mg_wave(&mut self, offset: usize, wave: MgWave) {
        let raw = self.packed.0[offset];
        self.packed.0[offset] = (raw & !MG_WAVE_MASK) | wave.code() & MG_WAVE_MASK;
    }

    /// Oscillator mode from byte 10. Raw drums mode (byte 2) and undocumented
    /// values read as `Single`, so they play single-oscillator OSC1.
    pub fn osc_mode(&self) -> OscMode {
        match self.packed.0[OFF_OSC_MODE] {
            0 => OscMode::Single,
            1 => OscMode::Double,
            _ => OscMode::Single,
        }
    }

    /// Set the oscillator mode byte (0 single, 1 double).
    pub fn set_osc_mode(&mut self, mode: OscMode) {
        self.packed.0[OFF_OSC_MODE] = match mode {
            OscMode::Single => 0,
            OscMode::Double => 1,
        };
    }

    /// Assign mono flag (byte 11 bit 0).
    pub fn assign_mono(&self) -> bool {
        self.flag(OFF_ASSIGN, ASSIGN_MONO)
    }

    /// Set assign mono (byte 11 bit 0), preserving other bits.
    pub fn set_assign_mono(&mut self, value: bool) {
        self.set_flag(OFF_ASSIGN, ASSIGN_MONO, value);
    }

    /// Assign hold flag (byte 11 bit 1).
    pub fn assign_hold(&self) -> bool {
        self.flag(OFF_ASSIGN, ASSIGN_HOLD)
    }

    /// Set assign hold (byte 11 bit 1), preserving other bits.
    pub fn set_assign_hold(&mut self, value: bool) {
        self.set_flag(OFF_ASSIGN, ASSIGN_HOLD, value);
    }

    /// OSC1 multisound slot (0..=99).
    pub fn osc1_multisound(&self) -> u8 {
        self.unsigned(OFF_OSC1_MULTISOUND)
    }

    /// Set OSC1 multisound slot, clamped to 0..=99.
    pub fn set_osc1_multisound(&mut self, slot: u8) {
        self.set_unsigned(OFF_OSC1_MULTISOUND, slot);
    }

    /// OSC1 octave.
    pub fn osc1_octave(&self) -> Octave {
        Octave::from_code(self.packed.0[OFF_OSC1_OCTAVE])
    }

    /// Set OSC1 octave.
    pub fn set_osc1_octave(&mut self, octave: Octave) {
        self.packed.0[OFF_OSC1_OCTAVE] = octave.code();
    }

    /// OSC2 multisound slot (0..=99).
    pub fn osc2_multisound(&self) -> u8 {
        self.unsigned(OFF_OSC2_MULTISOUND)
    }

    /// Set OSC2 multisound slot, clamped to 0..=99.
    pub fn set_osc2_multisound(&mut self, slot: u8) {
        self.set_unsigned(OFF_OSC2_MULTISOUND, slot);
    }

    /// OSC2 octave.
    pub fn osc2_octave(&self) -> Octave {
        Octave::from_code(self.packed.0[OFF_OSC2_OCTAVE])
    }

    /// Set OSC2 octave.
    pub fn set_osc2_octave(&mut self, octave: Octave) {
        self.packed.0[OFF_OSC2_OCTAVE] = octave.code();
    }

    /// OSC2 interval in semitones (-12..=+12).
    pub fn osc2_interval(&self) -> i8 {
        (self.packed.0[OFF_OSC2_INTERVAL] as i8).clamp(-12, 12)
    }

    /// Set OSC2 interval in semitones, clamped to -12..=+12.
    pub fn set_osc2_interval(&mut self, value: i8) {
        self.packed.0[OFF_OSC2_INTERVAL] = value.clamp(-12, 12) as u8;
    }

    /// OSC2 detune in cents (-50..=+50).
    pub fn osc2_detune(&self) -> i8 {
        (self.packed.0[OFF_OSC2_DETUNE] as i8).clamp(-50, 50)
    }

    /// Set OSC2 detune in cents, clamped to -50..=+50.
    pub fn set_osc2_detune(&mut self, value: i8) {
        self.packed.0[OFF_OSC2_DETUNE] = value.clamp(-50, 50) as u8;
    }

    /// OSC2 delay start (0..=99).
    pub fn osc2_delay(&self) -> u8 {
        self.unsigned(OFF_OSC2_DELAY)
    }

    /// Set OSC2 delay start, clamped to 0..=99.
    pub fn set_osc2_delay(&mut self, value: u8) {
        self.set_unsigned(OFF_OSC2_DELAY, value);
    }

    /// Pitch MG waveform.
    pub fn pitch_mg_wave(&self) -> MgWave {
        self.mg_wave(OFF_PITCH_MG_FLAGS)
    }

    /// Set pitch MG waveform, preserving osc enables, key sync and reserved bits.
    pub fn set_pitch_mg_wave(&mut self, wave: MgWave) {
        self.set_mg_wave(OFF_PITCH_MG_FLAGS, wave);
    }

    /// Whether pitch MG drives OSC1.
    pub fn pitch_mg_osc1(&self) -> bool {
        self.flag(OFF_PITCH_MG_FLAGS, MG_OSC1)
    }

    /// Set whether pitch MG drives OSC1.
    pub fn set_pitch_mg_osc1(&mut self, value: bool) {
        self.set_flag(OFF_PITCH_MG_FLAGS, MG_OSC1, value);
    }

    /// Whether pitch MG drives OSC2.
    pub fn pitch_mg_osc2(&self) -> bool {
        self.flag(OFF_PITCH_MG_FLAGS, MG_OSC2)
    }

    /// Set whether pitch MG drives OSC2.
    pub fn set_pitch_mg_osc2(&mut self, value: bool) {
        self.set_flag(OFF_PITCH_MG_FLAGS, MG_OSC2, value);
    }

    /// Whether pitch MG key sync is on.
    pub fn pitch_mg_key_sync(&self) -> bool {
        self.flag(OFF_PITCH_MG_FLAGS, MG_KEY_SYNC)
    }

    /// Set pitch MG key sync.
    pub fn set_pitch_mg_key_sync(&mut self, value: bool) {
        self.set_flag(OFF_PITCH_MG_FLAGS, MG_KEY_SYNC, value);
    }

    /// Pitch MG frequency (0..=99).
    pub fn pitch_mg_freq(&self) -> u8 {
        self.unsigned(OFF_PITCH_MG_FREQ)
    }

    /// Set pitch MG frequency, clamped to 0..=99.
    pub fn set_pitch_mg_freq(&mut self, value: u8) {
        self.set_unsigned(OFF_PITCH_MG_FREQ, value);
    }

    /// Pitch MG delay (0..=99).
    pub fn pitch_mg_delay(&self) -> u8 {
        self.unsigned(OFF_PITCH_MG_DELAY)
    }

    /// Set pitch MG delay, clamped to 0..=99.
    pub fn set_pitch_mg_delay(&mut self, value: u8) {
        self.set_unsigned(OFF_PITCH_MG_DELAY, value);
    }

    /// Pitch MG intensity (0..=99).
    pub fn pitch_mg_intensity(&self) -> u8 {
        self.unsigned(OFF_PITCH_MG_INTENSITY)
    }

    /// Set pitch MG intensity, clamped to 0..=99.
    pub fn set_pitch_mg_intensity(&mut self, value: u8) {
        self.set_unsigned(OFF_PITCH_MG_INTENSITY, value);
    }

    /// VDF MG waveform.
    pub fn vdf_mg_wave(&self) -> MgWave {
        self.mg_wave(OFF_VDF_MG_FLAGS)
    }

    /// Set VDF MG waveform, preserving osc enables, key sync and reserved bits.
    pub fn set_vdf_mg_wave(&mut self, wave: MgWave) {
        self.set_mg_wave(OFF_VDF_MG_FLAGS, wave);
    }

    /// Whether VDF MG drives OSC1.
    pub fn vdf_mg_osc1(&self) -> bool {
        self.flag(OFF_VDF_MG_FLAGS, MG_OSC1)
    }

    /// Set whether VDF MG drives OSC1.
    pub fn set_vdf_mg_osc1(&mut self, value: bool) {
        self.set_flag(OFF_VDF_MG_FLAGS, MG_OSC1, value);
    }

    /// Whether VDF MG drives OSC2.
    pub fn vdf_mg_osc2(&self) -> bool {
        self.flag(OFF_VDF_MG_FLAGS, MG_OSC2)
    }

    /// Set whether VDF MG drives OSC2.
    pub fn set_vdf_mg_osc2(&mut self, value: bool) {
        self.set_flag(OFF_VDF_MG_FLAGS, MG_OSC2, value);
    }

    /// Whether VDF MG key sync is on.
    pub fn vdf_mg_key_sync(&self) -> bool {
        self.flag(OFF_VDF_MG_FLAGS, MG_KEY_SYNC)
    }

    /// Set VDF MG key sync.
    pub fn set_vdf_mg_key_sync(&mut self, value: bool) {
        self.set_flag(OFF_VDF_MG_FLAGS, MG_KEY_SYNC, value);
    }

    /// VDF MG frequency (0..=99).
    pub fn vdf_mg_freq(&self) -> u8 {
        self.unsigned(OFF_VDF_MG_FREQ)
    }

    /// Set VDF MG frequency, clamped to 0..=99.
    pub fn set_vdf_mg_freq(&mut self, value: u8) {
        self.set_unsigned(OFF_VDF_MG_FREQ, value);
    }

    /// VDF MG delay (0..=99).
    pub fn vdf_mg_delay(&self) -> u8 {
        self.unsigned(OFF_VDF_MG_DELAY)
    }

    /// Set VDF MG delay, clamped to 0..=99.
    pub fn set_vdf_mg_delay(&mut self, value: u8) {
        self.set_unsigned(OFF_VDF_MG_DELAY, value);
    }

    /// VDF MG intensity (0..=99).
    pub fn vdf_mg_intensity(&self) -> u8 {
        self.unsigned(OFF_VDF_MG_INTENSITY)
    }

    /// Set VDF MG intensity, clamped to 0..=99.
    pub fn set_vdf_mg_intensity(&mut self, value: u8) {
        self.set_unsigned(OFF_VDF_MG_INTENSITY, value);
    }

    // ---- Per-oscillator voice block -------------------------------------

    /// Pitch EG start level (-99..=+99).
    pub fn pitch_eg_start_level(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_PITCH_EG_START_LEVEL)
    }

    /// Set pitch EG start level, clamped to -99..=+99.
    pub fn set_pitch_eg_start_level(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_PITCH_EG_START_LEVEL, value);
    }

    /// Pitch EG attack time (0..=99).
    pub fn pitch_eg_attack_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_PITCH_EG_ATTACK_TIME)
    }

    /// Set pitch EG attack time, clamped to 0..=99.
    pub fn set_pitch_eg_attack_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_PITCH_EG_ATTACK_TIME, value);
    }

    /// Pitch EG attack level (-99..=+99).
    pub fn pitch_eg_attack_level(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_PITCH_EG_ATTACK_LEVEL)
    }

    /// Set pitch EG attack level, clamped to -99..=+99.
    pub fn set_pitch_eg_attack_level(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_PITCH_EG_ATTACK_LEVEL, value);
    }

    /// Pitch EG decay time (0..=99).
    pub fn pitch_eg_decay_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_PITCH_EG_DECAY_TIME)
    }

    /// Set pitch EG decay time, clamped to 0..=99.
    pub fn set_pitch_eg_decay_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_PITCH_EG_DECAY_TIME, value);
    }

    /// Pitch EG release time (0..=99).
    pub fn pitch_eg_release_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_PITCH_EG_RELEASE_TIME)
    }

    /// Set pitch EG release time, clamped to 0..=99.
    pub fn set_pitch_eg_release_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_PITCH_EG_RELEASE_TIME, value);
    }

    /// Pitch EG release level (-99..=+99).
    pub fn pitch_eg_release_level(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_PITCH_EG_RELEASE_LEVEL)
    }

    /// Set pitch EG release level, clamped to -99..=+99.
    pub fn set_pitch_eg_release_level(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_PITCH_EG_RELEASE_LEVEL, value);
    }

    /// Pitch EG time key track (-99..=+99).
    pub fn pitch_eg_time_key_track(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_PITCH_EG_TIME_KEY_TRACK)
    }

    /// Set pitch EG time key track, clamped to -99..=+99.
    pub fn set_pitch_eg_time_key_track(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_PITCH_EG_TIME_KEY_TRACK, value);
    }

    /// Pitch EG intensity (0..=99).
    pub fn pitch_eg_intensity(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_PITCH_EG_INTENSITY)
    }

    /// Set pitch EG intensity, clamped to 0..=99.
    pub fn set_pitch_eg_intensity(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_PITCH_EG_INTENSITY, value);
    }

    /// VDF cutoff (0..=99).
    pub fn vdf_cutoff(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_CUTOFF)
    }

    /// Set VDF cutoff, clamped to 0..=99.
    pub fn set_vdf_cutoff(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_CUTOFF, value);
    }

    /// VDF keyboard tracking center (0..=99).
    pub fn vdf_kbd_center(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_KBD_CENTER)
    }

    /// Set VDF keyboard tracking center, clamped to 0..=99.
    pub fn set_vdf_kbd_center(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_KBD_CENTER, value);
    }

    /// VDF cutoff keyboard track (-99..=+99).
    pub fn vdf_cutoff_kbd_track(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDF_CUTOFF_KBD_TRACK)
    }

    /// Set VDF cutoff keyboard track, clamped to -99..=+99.
    pub fn set_vdf_cutoff_kbd_track(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDF_CUTOFF_KBD_TRACK, value);
    }

    /// VDF EG intensity (-99..=+99).
    pub fn vdf_eg_intensity(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDF_EG_INTENSITY)
    }

    /// Set VDF EG intensity, clamped to -99..=+99.
    pub fn set_vdf_eg_intensity(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDF_EG_INTENSITY, value);
    }

    /// VDF EG time keyboard track (-99..=+99).
    pub fn vdf_eg_time_kbd_track(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDF_EG_TIME_KBD_TRACK)
    }

    /// Set VDF EG time keyboard track, clamped to -99..=+99.
    pub fn set_vdf_eg_time_kbd_track(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDF_EG_TIME_KBD_TRACK, value);
    }

    /// VDF EG time velocity sensitivity (-99..=+99).
    pub fn vdf_eg_time_vel_sens(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDF_EG_TIME_VEL_SENS)
    }

    /// Set VDF EG time velocity sensitivity, clamped to -99..=+99.
    pub fn set_vdf_eg_time_vel_sens(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDF_EG_TIME_VEL_SENS, value);
    }

    /// VDF EG intensity velocity sensitivity (-99..=+99).
    pub fn vdf_eg_intensity_vel_sens(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDF_EG_INTENSITY_VEL_SENS)
    }

    /// Set VDF EG intensity velocity sensitivity, clamped to -99..=+99.
    pub fn set_vdf_eg_intensity_vel_sens(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDF_EG_INTENSITY_VEL_SENS, value);
    }

    /// VDF EG attack time (0..=99).
    pub fn vdf_eg_attack_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_ATTACK_TIME)
    }

    /// Set VDF EG attack time, clamped to 0..=99.
    pub fn set_vdf_eg_attack_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_ATTACK_TIME, value);
    }

    /// VDF EG attack level (0..=99).
    pub fn vdf_eg_attack_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_ATTACK_LEVEL)
    }

    /// Set VDF EG attack level, clamped to 0..=99.
    pub fn set_vdf_eg_attack_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_ATTACK_LEVEL, value);
    }

    /// VDF EG break point (0..=99).
    pub fn vdf_eg_break_point(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_BREAK_POINT)
    }

    /// Set VDF EG break point, clamped to 0..=99.
    pub fn set_vdf_eg_break_point(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_BREAK_POINT, value);
    }

    /// VDF EG decay time (0..=99).
    pub fn vdf_eg_decay_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_DECAY_TIME)
    }

    /// Set VDF EG decay time, clamped to 0..=99.
    pub fn set_vdf_eg_decay_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_DECAY_TIME, value);
    }

    /// VDF EG decay level (0..=99).
    pub fn vdf_eg_decay_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_DECAY_LEVEL)
    }

    /// Set VDF EG decay level, clamped to 0..=99.
    pub fn set_vdf_eg_decay_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_DECAY_LEVEL, value);
    }

    /// VDF EG sustain level (0..=99).
    pub fn vdf_eg_sustain_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_SUSTAIN_LEVEL)
    }

    /// Set VDF EG sustain level, clamped to 0..=99.
    pub fn set_vdf_eg_sustain_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_SUSTAIN_LEVEL, value);
    }

    /// VDF EG release time (0..=99).
    pub fn vdf_eg_release_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_RELEASE_TIME)
    }

    /// Set VDF EG release time, clamped to 0..=99.
    pub fn set_vdf_eg_release_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_RELEASE_TIME, value);
    }

    /// VDF EG release level (0..=99).
    pub fn vdf_eg_release_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDF_EG_RELEASE_LEVEL)
    }

    /// Set VDF EG release level, clamped to 0..=99.
    pub fn set_vdf_eg_release_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDF_EG_RELEASE_LEVEL, value);
    }

    /// VDA level (0..=99).
    pub fn vda_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_LEVEL)
    }

    /// Set VDA level, clamped to 0..=99.
    pub fn set_vda_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_LEVEL, value);
    }

    /// VDA keyboard tracking center (0..=99).
    pub fn vda_kbd_center(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_KBD_CENTER)
    }

    /// Set VDA keyboard tracking center, clamped to 0..=99.
    pub fn set_vda_kbd_center(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_KBD_CENTER, value);
    }

    /// VDA keyboard track intensity (-99..=+99).
    pub fn vda_kbd_track(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDA_KBD_TRACK)
    }

    /// Set VDA keyboard track intensity, clamped to -99..=+99.
    pub fn set_vda_kbd_track(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDA_KBD_TRACK, value);
    }

    /// VDA velocity sensitivity (-99..=+99).
    pub fn vda_velocity_sens(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDA_VELOCITY_SENS)
    }

    /// Set VDA velocity sensitivity, clamped to -99..=+99.
    pub fn set_vda_velocity_sens(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDA_VELOCITY_SENS, value);
    }

    /// VDA EG time keyboard track (-99..=+99).
    pub fn vda_eg_time_kbd_track(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDA_EG_TIME_KBD_TRACK)
    }

    /// Set VDA EG time keyboard track, clamped to -99..=+99.
    pub fn set_vda_eg_time_kbd_track(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDA_EG_TIME_KBD_TRACK, value);
    }

    /// VDA EG time velocity sensitivity (-99..=+99).
    pub fn vda_eg_time_vel_sens(&self, osc: Oscillator) -> i8 {
        self.signed(voice_base(osc) + VO_VDA_EG_TIME_VEL_SENS)
    }

    /// Set VDA EG time velocity sensitivity, clamped to -99..=+99.
    pub fn set_vda_eg_time_vel_sens(&mut self, osc: Oscillator, value: i8) {
        self.set_signed(voice_base(osc) + VO_VDA_EG_TIME_VEL_SENS, value);
    }

    /// VDA EG attack time (0..=99).
    pub fn vda_eg_attack_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_ATTACK_TIME)
    }

    /// Set VDA EG attack time, clamped to 0..=99.
    pub fn set_vda_eg_attack_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_ATTACK_TIME, value);
    }

    /// VDA EG attack level (0..=99).
    pub fn vda_eg_attack_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_ATTACK_LEVEL)
    }

    /// Set VDA EG attack level, clamped to 0..=99.
    pub fn set_vda_eg_attack_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_ATTACK_LEVEL, value);
    }

    /// VDA EG break point (0..=99).
    pub fn vda_eg_break_point(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_BREAK_POINT)
    }

    /// Set VDA EG break point, clamped to 0..=99.
    pub fn set_vda_eg_break_point(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_BREAK_POINT, value);
    }

    /// VDA EG decay time (0..=99).
    pub fn vda_eg_decay_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_DECAY_TIME)
    }

    /// Set VDA EG decay time, clamped to 0..=99.
    pub fn set_vda_eg_decay_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_DECAY_TIME, value);
    }

    /// VDA EG decay level (0..=99).
    pub fn vda_eg_decay_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_DECAY_LEVEL)
    }

    /// Set VDA EG decay level, clamped to 0..=99.
    pub fn set_vda_eg_decay_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_DECAY_LEVEL, value);
    }

    /// VDA EG sustain level (0..=99).
    pub fn vda_eg_sustain_level(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_SUSTAIN_LEVEL)
    }

    /// Set VDA EG sustain level, clamped to 0..=99.
    pub fn set_vda_eg_sustain_level(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_SUSTAIN_LEVEL, value);
    }

    /// VDA EG release time (0..=99).
    pub fn vda_eg_release_time(&self, osc: Oscillator) -> u8 {
        self.unsigned(voice_base(osc) + VO_VDA_EG_RELEASE_TIME)
    }

    /// Set VDA EG release time, clamped to 0..=99.
    pub fn set_vda_eg_release_time(&mut self, osc: Oscillator, value: u8) {
        self.set_unsigned(voice_base(osc) + VO_VDA_EG_RELEASE_TIME, value);
    }

    /// VDF EG time keyboard track switch.
    pub fn vdf_eg_time_kbd_track_switch(&self, osc: Oscillator) -> bool {
        self.switch(voice_base(osc) + VO_VDF_EG_TIME_KBD_TRACK_SWITCH)
    }

    /// Set VDF EG time keyboard track switch.
    pub fn set_vdf_eg_time_kbd_track_switch(&mut self, osc: Oscillator, value: bool) {
        self.set_switch(voice_base(osc) + VO_VDF_EG_TIME_KBD_TRACK_SWITCH, value);
    }

    /// VDF EG time velocity sensitivity switch.
    pub fn vdf_eg_time_vel_sens_switch(&self, osc: Oscillator) -> bool {
        self.switch(voice_base(osc) + VO_VDF_EG_TIME_VEL_SENS_SWITCH)
    }

    /// Set VDF EG time velocity sensitivity switch.
    pub fn set_vdf_eg_time_vel_sens_switch(&mut self, osc: Oscillator, value: bool) {
        self.set_switch(voice_base(osc) + VO_VDF_EG_TIME_VEL_SENS_SWITCH, value);
    }

    /// VDA EG time keyboard track switch.
    pub fn vda_eg_time_kbd_track_switch(&self, osc: Oscillator) -> bool {
        self.switch(voice_base(osc) + VO_VDA_EG_TIME_KBD_TRACK_SWITCH)
    }

    /// Set VDA EG time keyboard track switch.
    pub fn set_vda_eg_time_kbd_track_switch(&mut self, osc: Oscillator, value: bool) {
        self.set_switch(voice_base(osc) + VO_VDA_EG_TIME_KBD_TRACK_SWITCH, value);
    }

    /// VDA EG time velocity sensitivity switch.
    pub fn vda_eg_time_vel_sens_switch(&self, osc: Oscillator) -> bool {
        self.switch(voice_base(osc) + VO_VDA_EG_TIME_VEL_SENS_SWITCH)
    }

    /// Set VDA EG time velocity sensitivity switch.
    pub fn set_vda_eg_time_vel_sens_switch(&mut self, osc: Oscillator, value: bool) {
        self.set_switch(voice_base(osc) + VO_VDA_EG_TIME_VEL_SENS_SWITCH, value);
    }

    /// Project OSC1's VDA EG onto the shared `ADSR` box's four positions.
    ///
    /// This is the one mapping from a CORGY patch to the shared `ADSR` box:
    /// attack time, decay time, sustain level and release time each scale by
    /// `/99` into `0.0..=1.0`. It is a seed for the box, not a rewrite of the
    /// stored 6-stage VDA EG.
    pub fn amp_env(&self) -> AmpEnvSettings {
        let osc = Oscillator::One;
        AmpEnvSettings {
            attack: f32::from(self.vda_eg_attack_time(osc)) / 99.0,
            decay: f32::from(self.vda_eg_decay_time(osc)) / 99.0,
            sustain: f32::from(self.vda_eg_sustain_level(osc)) / 99.0,
            release: f32::from(self.vda_eg_release_time(osc)) / 99.0,
        }
        .clamped()
    }
}

/// The `CORGY INIT` program: a single-oscillator, open-VDF, sustained
/// program used as the fresh-device patch and test seed.
pub fn default_patch() -> CorgyPatch {
    let mut patch = CorgyPatch::from_packed(&PackedCorgyProgram([0; PROGRAM_LEN]));
    patch.set_program_name("CORGY INIT");
    patch.set_osc_mode(OscMode::Single);
    patch.set_assign_mono(false);
    patch.set_assign_hold(false);
    patch.set_osc1_multisound(0);
    patch.set_osc1_octave(Octave::Normal8);
    patch.set_osc2_multisound(0);
    patch.set_osc2_octave(Octave::Normal8);
    patch.set_osc2_interval(0);
    patch.set_osc2_detune(0);
    patch.set_osc2_delay(0);

    patch.set_pitch_mg_wave(MgWave::Triangle);
    patch.set_pitch_mg_osc1(true);
    patch.set_pitch_mg_osc2(true);
    patch.set_pitch_mg_key_sync(false);
    patch.set_pitch_mg_freq(0);
    patch.set_pitch_mg_delay(0);
    patch.set_pitch_mg_intensity(0);

    patch.set_vdf_mg_wave(MgWave::Triangle);
    patch.set_vdf_mg_osc1(true);
    patch.set_vdf_mg_osc2(true);
    patch.set_vdf_mg_key_sync(false);
    patch.set_vdf_mg_freq(0);
    patch.set_vdf_mg_delay(0);
    patch.set_vdf_mg_intensity(0);

    for osc in Oscillator::ALL {
        patch.set_pitch_eg_start_level(osc, 0);
        patch.set_pitch_eg_attack_time(osc, 0);
        patch.set_pitch_eg_attack_level(osc, 0);
        patch.set_pitch_eg_decay_time(osc, 0);
        patch.set_pitch_eg_release_time(osc, 0);
        patch.set_pitch_eg_release_level(osc, 0);
        patch.set_pitch_eg_time_key_track(osc, 0);
        patch.set_pitch_eg_intensity(osc, 0);

        patch.set_vdf_cutoff(osc, 99);
        patch.set_vdf_kbd_center(osc, 60);
        patch.set_vdf_cutoff_kbd_track(osc, 0);
        patch.set_vdf_eg_intensity(osc, 0);
        patch.set_vdf_eg_time_kbd_track(osc, 0);
        patch.set_vdf_eg_time_vel_sens(osc, 0);
        patch.set_vdf_eg_intensity_vel_sens(osc, 0);

        patch.set_vdf_eg_attack_time(osc, 0);
        patch.set_vdf_eg_attack_level(osc, 99);
        patch.set_vdf_eg_break_point(osc, 0);
        patch.set_vdf_eg_decay_time(osc, 0);
        patch.set_vdf_eg_decay_level(osc, 99);
        patch.set_vdf_eg_sustain_level(osc, 99);
        patch.set_vdf_eg_release_time(osc, 0);
        patch.set_vdf_eg_release_level(osc, 0);

        patch.set_vda_level(osc, 99);
        patch.set_vda_kbd_center(osc, 60);
        patch.set_vda_kbd_track(osc, 0);
        patch.set_vda_velocity_sens(osc, 0);
        patch.set_vda_eg_time_kbd_track(osc, 0);
        patch.set_vda_eg_time_vel_sens(osc, 0);

        patch.set_vda_eg_attack_time(osc, 0);
        patch.set_vda_eg_attack_level(osc, 99);
        patch.set_vda_eg_break_point(osc, 0);
        patch.set_vda_eg_decay_time(osc, 0);
        patch.set_vda_eg_decay_level(osc, 99);
        patch.set_vda_eg_sustain_level(osc, 99);
        patch.set_vda_eg_release_time(osc, 20);

        patch.set_vdf_eg_time_kbd_track_switch(osc, false);
        patch.set_vdf_eg_time_vel_sens_switch(osc, false);
        patch.set_vda_eg_time_kbd_track_switch(osc, false);
        patch.set_vda_eg_time_vel_sens_switch(osc, false);
    }
    patch
}
