//! The Juno-106 patch: its eighteen parameters and the 18-byte packed
//! single-patch wire form.
//!
//! The byte layout is pinned from the three fetched Juno-106 SysEx specs —
//! `hinzen.de/midi/juno-106/howto-02.html`, `sid6581.net/synths/juno/j106sysex.txt`,
//! and `shorepine/amy` `amy/juno.py` — and recorded as test constants in
//! `tests/junior_voice.rs`. A single-patch dump is 24 bytes:
//!
//! ```text
//! F0 41 30 0n pp  <18 parameter bytes, each 0..=127>  F7
//! ```
//!
//! The 18 payload bytes are the packed form. Sixteen are continuous levels
//! (0..=127); the last two are bit switches. A handful of switch bits — the
//! 16'/8'/4' range, the PWM source, the VCA gate/envelope choice, the VCF
//! polarity and the HPF — have no home among [`JuniorPatch`]'s eighteen
//! parameters: [`PackedJuniorVoice`] carries them exactly, while
//! [`JuniorPatch::to_packed`] writes them at their documented defaults.

/// The length of the Juno-106 single-patch payload, in bytes.
pub const PATCH_LEN: usize = 18;

// Payload offsets inside the 18-byte parameter body (SysEx message bytes 5..=22).
const OFF_LFO_RATE: usize = 0;
const OFF_LFO_DELAY: usize = 1;
const OFF_DCO_LFO: usize = 2;
const OFF_DCO_PWM: usize = 3;
const OFF_DCO_NOISE: usize = 4;
const OFF_VCF_FREQ: usize = 5;
const OFF_VCF_RES: usize = 6;
const OFF_VCF_ENV: usize = 7;
const OFF_VCF_LFO: usize = 8;
const OFF_VCF_KEY: usize = 9;
const OFF_VCA_LEVEL: usize = 10;
const OFF_ENV_ATTACK: usize = 11;
const OFF_ENV_DECAY: usize = 12;
const OFF_ENV_SUSTAIN: usize = 13;
const OFF_ENV_RELEASE: usize = 14;
const OFF_DCO_SUB: usize = 15;
const OFF_SWITCH_1: usize = 16;
const OFF_SWITCH_2: usize = 17;

// Switch byte 1 (payload byte 16).
/// The 16'/8'/4' range bits are 0..=2; `to_packed` writes the default 8' (`1 << 1`).
const SWITCH1_RANGE_8FT: u8 = 1 << 1;
/// Pulse on/off: both `j106sysex.txt` and `amy/juno.py` put Pulse at bit 3.
const SWITCH1_PULSE: u8 = 1 << 3;
/// Saw on/off: `amy/juno.py` names bit 4 `saw`; `j106sysex.txt` names it `Tri`.
/// Factory patches (`amy/juno.py` A11 Brass Set 1, byte 16 = `0x51`) carry bit 4
/// as the sawtooth, so [`Wave::Saw`] sets it. The two waveform bits are mutually
/// exclusive on the hardware; [`Wave::Pulse`] wins if both are set in a payload.
const SWITCH1_SAW: u8 = 1 << 4;
/// Chorus lives in bits 5 and 6: `00` = II, `01` (bit 5) = off, `10` (bit 6) = I,
/// `11` = off. Both `j106sysex.txt` and `amy/juno.py` agree on this mapping.
const CHORUS_SHIFT: u8 = 5;

// Switch byte 2 (payload byte 17). None of these bits is among the eighteen
// parameters; `to_packed` writes the documented defaults: DCO PWM = LFO (bit 0
// clear), VCF polarity + (bit 1 clear), VCA envelope (bit 2 clear), HPF = 0
// (bits 3+4 = `11`, the encoding `j106sysex.txt` and `amy/juno.py` give HPF 0).
const SWITCH2_DEFAULT: u8 = 0b0001_1000;

/// The Juno-106 DCO waveform: `SAW` or `PULSE`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Wave {
    Saw,
    Pulse,
}

/// The Juno-106 chorus setting: off, chorus I, or chorus II.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Chorus {
    Off,
    /// Chorus I.
    One,
    /// Chorus II.
    Two,
}

impl Wave {
    /// Every DCO waveform the face offers, in the order the selector steps through them.
    pub const ALL: [Wave; 2] = [Wave::Saw, Wave::Pulse];

    /// Where this waveform sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every wave is in ALL")
    }

    /// The waveform at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this waveform.
    pub fn name(self) -> &'static str {
        match self {
            Wave::Saw => "SAW",
            Wave::Pulse => "PULSE",
        }
    }
}

impl Chorus {
    /// Every chorus setting, in the order a controller cycles them.
    pub const ALL: [Chorus; 3] = [Chorus::Off, Chorus::One, Chorus::Two];

    /// Where this setting sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|chorus| *chorus == self)
            .expect("every chorus setting is in ALL")
    }

    /// The panel's ASCII caption for this setting.
    pub fn name(self) -> &'static str {
        match self {
            Chorus::Off => "OFF",
            Chorus::One => "I",
            Chorus::Two => "II",
        }
    }

    /// The next setting in the catalogue, wrapping: what a learned toggle steps through.
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }
}

/// A parsed Juno-106 patch: the eighteen parameters from the single-patch dump
/// plus a voice name the SysEx itself does not carry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct JuniorPatch {
    /// DCO waveform (switch byte 1, bit 3 Pulse / bit 4 Saw).
    pub wave: Wave,
    /// DCO pulse width, 0..=127 (payload byte 3).
    pub pwm: u8,
    /// DCO sub-oscillator level, 0..=127 (payload byte 15).
    pub sub: u8,
    /// DCO noise level, 0..=127 (payload byte 4).
    pub noise: u8,
    /// LFO to DCO depth, 0..=127 (payload byte 2).
    pub dco_lfo: u8,
    /// VCF cutoff frequency, 0..=127 (payload byte 5).
    pub vcf_freq: u8,
    /// VCF resonance, 0..=127 (payload byte 6).
    pub vcf_res: u8,
    /// VCF envelope amount, 0..=127 (payload byte 7).
    pub vcf_env: u8,
    /// LFO to VCF depth, 0..=127 (payload byte 8).
    pub vcf_lfo: u8,
    /// VCF keyboard tracking, 0..=127 (payload byte 9).
    pub vcf_key: u8,
    /// VCA level, 0..=127 (payload byte 10).
    pub level: u8,
    /// Envelope attack, 0..=127 (payload byte 11).
    pub attack: u8,
    /// Envelope decay, 0..=127 (payload byte 12).
    pub decay: u8,
    /// Envelope sustain, 0..=127 (payload byte 13).
    pub sustain: u8,
    /// Envelope release, 0..=127 (payload byte 14).
    pub release: u8,
    /// LFO rate, 0..=127 (payload byte 0).
    pub lfo_rate: u8,
    /// LFO delay, 0..=127 (payload byte 1).
    pub lfo_delay: u8,
    /// Chorus setting (switch byte 1, bits 5 and 6).
    pub chorus: Chorus,
    /// The voice name; a Juno-106 patch dump carries none, so bank code or the
    /// player supplies it. [`JuniorPatch::from_packed`] leaves it empty.
    pub name: String,
}

/// A Juno-106 patch in the packed 18-byte single-patch payload format.
///
/// Every byte is the raw SysEx parameter byte, so an imported dump re-encodes
/// byte-for-byte even for the switch bits [`JuniorPatch`] does not model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct PackedJuniorVoice(pub [u8; PATCH_LEN]);

#[cfg(feature = "serde")]
impl serde::Serialize for PackedJuniorVoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PackedJuniorVoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = <Vec<u8> as serde::Deserialize>::deserialize(deserializer)?;
        if bytes.len() != PATCH_LEN {
            return Err(serde::de::Error::custom(
                "packed Juno-106 voice is not 18 bytes",
            ));
        }
        let mut arr = [0u8; PATCH_LEN];
        arr.copy_from_slice(&bytes);
        Ok(PackedJuniorVoice(arr))
    }
}

fn decode_chorus(switch1: u8) -> Chorus {
    // Bit 5 is the chorus-on flag (clear = on); bit 6 picks I (set) over II (clear).
    let on = switch1 >> CHORUS_SHIFT & 1 == 0;
    let one = switch1 >> (CHORUS_SHIFT + 1) & 1 != 0;
    match (on, one) {
        (true, false) => Chorus::Two,
        (true, true) => Chorus::One,
        (false, false) => Chorus::Off,
        (false, true) => Chorus::Off,
    }
}

fn encode_chorus(chorus: Chorus) -> u8 {
    let bits = match chorus {
        Chorus::Off => 0b01,
        Chorus::One => 0b10,
        Chorus::Two => 0b00,
    };
    bits << CHORUS_SHIFT
}

impl JuniorPatch {
    /// Parse a patch from the 18-byte packed Juno-106 single-patch payload.
    ///
    /// The SysEx carries no name, so `name` is left empty.
    pub fn from_packed(packed: &PackedJuniorVoice) -> JuniorPatch {
        let b = &packed.0;
        let switch1 = b[OFF_SWITCH_1];
        JuniorPatch {
            wave: if switch1 & SWITCH1_PULSE != 0 {
                Wave::Pulse
            } else {
                Wave::Saw
            },
            pwm: b[OFF_DCO_PWM] & 0x7f,
            sub: b[OFF_DCO_SUB] & 0x7f,
            noise: b[OFF_DCO_NOISE] & 0x7f,
            dco_lfo: b[OFF_DCO_LFO] & 0x7f,
            vcf_freq: b[OFF_VCF_FREQ] & 0x7f,
            vcf_res: b[OFF_VCF_RES] & 0x7f,
            vcf_env: b[OFF_VCF_ENV] & 0x7f,
            vcf_lfo: b[OFF_VCF_LFO] & 0x7f,
            vcf_key: b[OFF_VCF_KEY] & 0x7f,
            level: b[OFF_VCA_LEVEL] & 0x7f,
            attack: b[OFF_ENV_ATTACK] & 0x7f,
            decay: b[OFF_ENV_DECAY] & 0x7f,
            sustain: b[OFF_ENV_SUSTAIN] & 0x7f,
            release: b[OFF_ENV_RELEASE] & 0x7f,
            lfo_rate: b[OFF_LFO_RATE] & 0x7f,
            lfo_delay: b[OFF_LFO_DELAY] & 0x7f,
            chorus: decode_chorus(switch1),
            name: String::new(),
        }
    }

    /// Emit the patch in the 18-byte packed Juno-106 single-patch payload.
    ///
    /// The switch bits with no modelled field are written at their documented
    /// defaults: 8' range, DCO PWM = LFO, VCF polarity +, VCA envelope, HPF 0.
    pub fn to_packed(&self) -> PackedJuniorVoice {
        let mut b = [0u8; PATCH_LEN];
        b[OFF_LFO_RATE] = self.lfo_rate & 0x7f;
        b[OFF_LFO_DELAY] = self.lfo_delay & 0x7f;
        b[OFF_DCO_LFO] = self.dco_lfo & 0x7f;
        b[OFF_DCO_PWM] = self.pwm & 0x7f;
        b[OFF_DCO_NOISE] = self.noise & 0x7f;
        b[OFF_VCF_FREQ] = self.vcf_freq & 0x7f;
        b[OFF_VCF_RES] = self.vcf_res & 0x7f;
        b[OFF_VCF_ENV] = self.vcf_env & 0x7f;
        b[OFF_VCF_LFO] = self.vcf_lfo & 0x7f;
        b[OFF_VCF_KEY] = self.vcf_key & 0x7f;
        b[OFF_VCA_LEVEL] = self.level & 0x7f;
        b[OFF_ENV_ATTACK] = self.attack & 0x7f;
        b[OFF_ENV_DECAY] = self.decay & 0x7f;
        b[OFF_ENV_SUSTAIN] = self.sustain & 0x7f;
        b[OFF_ENV_RELEASE] = self.release & 0x7f;
        b[OFF_DCO_SUB] = self.sub & 0x7f;
        let mut switch1 = SWITCH1_RANGE_8FT;
        match self.wave {
            Wave::Saw => switch1 |= SWITCH1_SAW,
            Wave::Pulse => switch1 |= SWITCH1_PULSE,
        }
        switch1 |= encode_chorus(self.chorus);
        b[OFF_SWITCH_1] = switch1;
        b[OFF_SWITCH_2] = SWITCH2_DEFAULT;
        PackedJuniorVoice(b)
    }
    /// The amp envelope this patch launches on, as the shared `amp_env` positions the face's `ADSR` box and the
    /// engine both read. `attack`, `decay`, `sustain` and `release` are 0..=127 in the dump; each maps linearly to a
    /// 0..=1 position. This is the one mapping between a Junior patch's ENV group and the amp envelope, so the face and
    /// the machine cannot disagree about where a voice's envelope lands.
    pub fn amp_env(&self) -> crate::adsr::AmpEnvSettings {
        crate::adsr::AmpEnvSettings {
            attack: f32::from(self.attack) / 127.0,
            decay: f32::from(self.decay) / 127.0,
            sustain: f32::from(self.sustain) / 127.0,
            release: f32::from(self.release) / 127.0,
        }
        .clamped()
    }
}

/// The `JUNIOR INIT` voice: a plain audible sawtooth patch with a short envelope,
/// the analogue of the FM bank's `FM INIT` voice.
pub fn default_patch() -> JuniorPatch {
    JuniorPatch {
        wave: Wave::Saw,
        pwm: 64,
        sub: 0,
        noise: 0,
        dco_lfo: 0,
        vcf_freq: 96,
        vcf_res: 0,
        vcf_env: 32,
        vcf_lfo: 0,
        vcf_key: 32,
        level: 100,
        attack: 0,
        decay: 64,
        sustain: 127,
        release: 24,
        lfo_rate: 48,
        lfo_delay: 0,
        chorus: Chorus::Off,
        name: "JUNIOR INIT".to_string(),
    }
}
