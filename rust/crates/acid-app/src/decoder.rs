//! One entry for a sample file: the container is sniffed, and every arm answers the same mono `Arc<[f32]>` at the engine's
//! rate.
//!
//! The format here is **input only**. An import decodes a chosen file, measures it, shapes it and writes a WAV into the
//! patch's folder, so nothing downstream — a zone, the audio path, a document — ever sees a compressed file. That is what
//! keeps this module the whole of the round: one door, entered from `patch_library::land_one` and `build_zones`, and never
//! from the audio thread.
//!
//! A WAV goes to [`wav::decode_upto`], which is the decoder the drum kits and the sampler's pool have always used and whose
//! output the pool's 29 measured roots are pinned against. The shared half — the fold to mono, the resample, the cap — lives
//! in [`wav::to_engine_rate`], because two resamplers is two pitches.

use std::fmt;
use std::sync::Arc;

use crate::wav::{self, WavError};

/// A container this build can sniff and read.
///
/// The catalogue is the *only* list of formats: the dialog's filter and the sentence a refused import prints are both
/// generated from it, so a fourth container is one arm here and nothing to remember anywhere else.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Container {
    /// `RIFF`/`WAVE`: the decoder that has been here since the drum machine.
    Wav,
    /// An MPEG-1/2 audio layer III stream, with or without an ID3v2 tag in front of it.
    Mp3,
    /// A native FLAC stream.
    Flac,
}

impl Container {
    /// Every container this build reads, in the order the sentence and the filter name them.
    pub const ALL: [Container; 3] = [Container::Wav, Container::Mp3, Container::Flac];

    /// Where this container sits in [`Self::ALL`] —
    /// derived, never a second positional list (the bug this repository has paid for twice).
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|container| *container == self)
            .expect("every container is in ALL")
    }

    /// The word a player reads: the sentence, the dialog's filter, and the guide.
    pub fn label(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Mp3 => "MP3",
            Self::Flac => "FLAC",
        }
    }

    /// The file name extension a file dialog's filter takes, in lower case.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
        }
    }

    /// The containers as one phrase: `"WAV, MP3 or FLAC"`.
    ///
    /// Built from [`Self::ALL`] rather than written down again, so the sentence a refused import prints and the filter a
    /// dialog offers cannot name a format this build does not read.
    pub fn list_words() -> String {
        let mut words = String::new();
        for (at, container) in Self::ALL.iter().enumerate() {
            if at > 0 {
                words.push_str(if at + 1 == Self::ALL.len() {
                    " or "
                } else {
                    ", "
                });
            }
            words.push_str(container.label());
        }
        words
    }

    /// Which container `bytes` claims to be, from its first bytes alone.
    ///
    /// `RIFF` is enough for [`Self::Wav`]: a RIFF that is not a WAVE is then refused by the decoder with its own words
    /// (`not a WAVE file`) rather than by a sniffer that cannot say why.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"RIFF") {
            return Some(Self::Wav);
        }
        if bytes.starts_with(b"fLaC") {
            return Some(Self::Flac);
        }
        // An ID3v2 tag is the usual first bytes of an MP3: the frames follow it, and the decoder reads past it.
        if bytes.starts_with(b"ID3") {
            return Some(Self::Mp3);
        }
        // Otherwise an MPEG audio frame's sync word: eleven set bits.
        let sync = bytes.get(0..2)?;
        (sync[0] == 0xFF && sync[1] & 0xE0 == 0xE0).then_some(Self::Mp3)
    }
}

/// Why a sample file could not be decoded.
///
/// [`Display`](fmt::Display) is for the developer and for a test; the words a player reads are
/// [`ImportError::Undecodable`](crate::patch_library::ImportError), which is one sentence for all of these on purpose — a
/// player holding a file needs to know what *would* read, not which layer refused it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// A WAV, refused by the RIFF decoder with its own reason: truncated, a compression, a width.
    Wav(WavError),
    /// No container this build recognises.
    Unknown,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wav(error) => write!(f, "wav: {error}"),
            Self::Unknown => f.write_str("no container this build recognises"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// A sample file, mono, at `rate` — whatever container it came in.
///
/// A file longer than [`wav::MAX_SAMPLES`] is **cut** at the cap rather than refused: the import keeps ten seconds of it, and
/// a player sampling a four-minute track should not be told their file is the wrong shape. What was decoded is what the
/// tail question is asked of, which is the region the import keeps anyway.
pub fn decode_any(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError> {
    match Container::sniff(bytes) {
        Some(Container::Wav) => {
            wav::decode_upto(bytes, rate, wav::MAX_SAMPLES).map_err(DecodeError::Wav)
        }
        // Recognised and not yet read: Task 2 of `plans/phase 17/02-compressed-imports-plan.md` fills these two in. Until
        // then a compressed file is the same answer as a file this build cannot read, which is true of this commit.
        Some(Container::Mp3 | Container::Flac) => Err(DecodeError::Unknown),
        None => Err(DecodeError::Unknown),
    }
}
