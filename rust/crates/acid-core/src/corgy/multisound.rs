//! The CORGY multisound catalogue: the 32 pitched and 16 percussion sounds our
//! sample bank covers, and the single mapping from the M1's 100 internal
//! multisound numbers onto them.
//!
//! The variant list and each variant's M1 slot number are a compatibility
//! contract with imported M1 programs. [`Multisound::for_m1_slot`] is the one
//! mapping from a program's multisound byte to a bank entry; slots we do not
//! sample fall back to the nearest catalogue slot so every byte value resolves
//! to a playable sound.

/// One sample-bank entry, in catalogue order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Multisound {
    APiano,
    EPiano1,
    EPiano2,
    Organ1,
    Organ2,
    MagicOrgan,
    Guitar1,
    Sitar1,
    ABass,
    PickBass,
    Fretless,
    SynthBass1,
    Vibes,
    Bell,
    Tubular,
    Karimba,
    SynMallet,
    Flute,
    PanFlute,
    Voices,
    Choir,
    Strings,
    Brass1,
    Brass2,
    TenorSax,
    KotoTrem,
    DwgsPiano,
    DwgsBass,
    DwgsBell,
    SquareWave,
    SawWave,
    Pulse25,
    Kick,
    Snare,
    Rim,
    Clap,
    ClosedHat,
    OpenHat,
    TomLow,
    TomMid,
    TomHigh,
    Crash,
    Ride,
    Cowbell,
    CongaLow,
    CongaHigh,
    Clave,
    Shaker,
}

impl Multisound {
    /// Every multisound our bank covers, 32 pitched followed by 16 percussion.
    pub const ALL: [Multisound; 48] = [
        Multisound::APiano,
        Multisound::EPiano1,
        Multisound::EPiano2,
        Multisound::Organ1,
        Multisound::Organ2,
        Multisound::MagicOrgan,
        Multisound::Guitar1,
        Multisound::Sitar1,
        Multisound::ABass,
        Multisound::PickBass,
        Multisound::Fretless,
        Multisound::SynthBass1,
        Multisound::Vibes,
        Multisound::Bell,
        Multisound::Tubular,
        Multisound::Karimba,
        Multisound::SynMallet,
        Multisound::Flute,
        Multisound::PanFlute,
        Multisound::Voices,
        Multisound::Choir,
        Multisound::Strings,
        Multisound::Brass1,
        Multisound::Brass2,
        Multisound::TenorSax,
        Multisound::KotoTrem,
        Multisound::DwgsPiano,
        Multisound::DwgsBass,
        Multisound::DwgsBell,
        Multisound::SquareWave,
        Multisound::SawWave,
        Multisound::Pulse25,
        Multisound::Kick,
        Multisound::Snare,
        Multisound::Rim,
        Multisound::Clap,
        Multisound::ClosedHat,
        Multisound::OpenHat,
        Multisound::TomLow,
        Multisound::TomMid,
        Multisound::TomHigh,
        Multisound::Crash,
        Multisound::Ride,
        Multisound::Cowbell,
        Multisound::CongaLow,
        Multisound::CongaHigh,
        Multisound::Clave,
        Multisound::Shaker,
    ];

    /// Where this multisound sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|sound| *sound == self)
            .expect("every multisound is in ALL")
    }

    /// The multisound at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this multisound.
    pub fn name(self) -> &'static str {
        match self {
            Multisound::APiano => "A PIANO",
            Multisound::EPiano1 => "E PIANO 1",
            Multisound::EPiano2 => "E PIANO 2",
            Multisound::Organ1 => "ORGAN 1",
            Multisound::Organ2 => "ORGAN 2",
            Multisound::MagicOrgan => "MAGIC ORGAN",
            Multisound::Guitar1 => "GUITAR 1",
            Multisound::Sitar1 => "SITAR 1",
            Multisound::ABass => "A BASS",
            Multisound::PickBass => "PICK BASS",
            Multisound::Fretless => "FRETLESS",
            Multisound::SynthBass1 => "SYNTH BASS",
            Multisound::Vibes => "VIBES",
            Multisound::Bell => "BELL",
            Multisound::Tubular => "TUBULAR",
            Multisound::Karimba => "KARIMBA",
            Multisound::SynMallet => "SYN MALLET",
            Multisound::Flute => "FLUTE",
            Multisound::PanFlute => "PAN FLUTE",
            Multisound::Voices => "VOICES",
            Multisound::Choir => "CHOIR",
            Multisound::Strings => "STRINGS",
            Multisound::Brass1 => "BRASS 1",
            Multisound::Brass2 => "BRASS 2",
            Multisound::TenorSax => "TENOR SAX",
            Multisound::KotoTrem => "KOTO TREM",
            Multisound::DwgsPiano => "DWGS PIANO",
            Multisound::DwgsBass => "DWGS BASS",
            Multisound::DwgsBell => "DWGS BELL",
            Multisound::SquareWave => "SQUARE WAVE",
            Multisound::SawWave => "SAW WAVE",
            Multisound::Pulse25 => "PULSE 25",
            Multisound::Kick => "KICK",
            Multisound::Snare => "SNARE",
            Multisound::Rim => "RIM",
            Multisound::Clap => "CLAP",
            Multisound::ClosedHat => "CLOSED HAT",
            Multisound::OpenHat => "OPEN HAT",
            Multisound::TomLow => "TOM LOW",
            Multisound::TomMid => "TOM MID",
            Multisound::TomHigh => "TOM HIGH",
            Multisound::Crash => "CRASH",
            Multisound::Ride => "RIDE",
            Multisound::Cowbell => "COWBELL",
            Multisound::CongaLow => "CONGA LOW",
            Multisound::CongaHigh => "CONGA HIGH",
            Multisound::Clave => "CLAVE",
            Multisound::Shaker => "SHAKER",
        }
    }

    /// The M1 internal multisound slot number this entry stands for.
    pub fn m1_slot(self) -> u8 {
        match self {
            Multisound::APiano => 0,
            Multisound::EPiano1 => 1,
            Multisound::EPiano2 => 2,
            Multisound::Organ1 => 5,
            Multisound::Organ2 => 6,
            Multisound::MagicOrgan => 7,
            Multisound::Guitar1 => 8,
            Multisound::Sitar1 => 11,
            Multisound::ABass => 13,
            Multisound::PickBass => 14,
            Multisound::Fretless => 16,
            Multisound::SynthBass1 => 17,
            Multisound::Vibes => 19,
            Multisound::Bell => 20,
            Multisound::Tubular => 21,
            Multisound::Karimba => 23,
            Multisound::SynMallet => 25,
            Multisound::Flute => 26,
            Multisound::PanFlute => 27,
            Multisound::Voices => 29,
            Multisound::Choir => 30,
            Multisound::Strings => 31,
            Multisound::Brass1 => 32,
            Multisound::Brass2 => 33,
            Multisound::TenorSax => 34,
            Multisound::KotoTrem => 39,
            Multisound::DwgsPiano => 80,
            Multisound::DwgsBass => 83,
            Multisound::DwgsBell => 85,
            Multisound::SquareWave => 89,
            Multisound::SawWave => 91,
            Multisound::Pulse25 => 93,
            Multisound::Kick => 41,
            Multisound::Snare => 42,
            Multisound::Rim => 43,
            Multisound::Clap => 44,
            Multisound::ClosedHat => 46,
            Multisound::OpenHat => 47,
            Multisound::TomLow => 48,
            Multisound::TomMid => 49,
            Multisound::TomHigh => 50,
            Multisound::Crash => 51,
            Multisound::Ride => 52,
            Multisound::Cowbell => 54,
            Multisound::CongaLow => 56,
            Multisound::CongaHigh => 58,
            Multisound::Clave => 60,
            Multisound::Shaker => 61,
        }
    }

    /// The single mapping from an M1 internal multisound slot byte to our bank.
    ///
    /// An exact catalogue slot maps to its variant; any other byte maps to the
    /// catalogue slot nearest to it (lower catalogue position wins a tie), so
    /// every `0..=127` value resolves to a playable multisound.
    pub fn for_m1_slot(slot: u8) -> Multisound {
        if let Some(exact) = Self::ALL
            .iter()
            .copied()
            .find(|sound| sound.m1_slot() == slot)
        {
            return exact;
        }
        Self::ALL
            .iter()
            .copied()
            .min_by_key(|sound| (sound.m1_slot().abs_diff(slot), sound.index()))
            .unwrap_or(Self::APiano)
    }
}
