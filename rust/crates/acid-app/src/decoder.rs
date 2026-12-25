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
/// generated from it, so a fifth container is one arm here and nothing to remember anywhere else.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Container {
    /// `RIFF`/`WAVE`: the decoder that has been here since the drum machine.
    Wav,
    /// An MPEG-1/2 audio layer III stream, with or without an ID3v2 tag in front of it.
    Mp3,
    /// A native FLAC stream.
    Flac,
    /// An Ogg container holding Vorbis audio.
    Ogg,
    /// An ISO-BMFF (M4A) container holding AAC audio.
    M4a,
}

impl Container {
    /// Every container this build reads, in the order the sentence and the filter name them.
    pub const ALL: [Container; 5] = [
        Container::Wav,
        Container::Mp3,
        Container::Flac,
        Container::Ogg,
        Container::M4a,
    ];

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
            Self::Ogg => "OGG",
            Self::M4a => "M4A",
        }
    }

    /// The file name extension of this container's files, in lower case.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::M4a => "m4a",
        }
    }

    /// The containers as one phrase: `"WAV, MP3, FLAC, OGG or M4A"`.
    ///
    /// Built from [`Self::ALL`] rather than written down again, so the sentence a refused import prints cannot name a
    /// format this build does not read.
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
        if bytes.starts_with(b"OggS") {
            return Some(Self::Ogg);
        }
        // ISO-BMFF files put the `ftyp` box type at offset 4; M4A is an ISO-BMFF audio container.
        if bytes.get(4..8) == Some(b"ftyp".as_slice()) {
            return Some(Self::M4a);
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
    /// A WAV, refused by the RIFF decoder with its own reason — or the shared fold-and-resample both arms finish in, which
    /// is where a compressed file's rate is refused.
    Wav(WavError),
    /// A container this build recognises, whose frames would not decode: a tag alone, a file cut inside its first frame, a
    /// stream of nothing but garbage after a valid header.
    Broken,
    /// No container this build recognises.
    Unknown,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wav(error) => write!(f, "wav: {error}"),
            Self::Broken => f.write_str("the container's frames would not decode"),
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
        Some(container @ (Container::Mp3 | Container::Flac | Container::Ogg | Container::M4a)) => {
            symphonia_any(bytes, container, rate, Some(wav::MAX_SAMPLES))
        }
        None => Err(DecodeError::Unknown),
    }
}

/// The same one entry with no length cap: the whole file, whatever container it came in.
///
/// This is the RE-PLAYER's door. The WAV arm is [`wav::decode_full`], the compressed arm decodes to the end of the
/// stream instead of stopping at a budget, and both finish in the same fold and resample as [`decode_any`].
pub fn decode_any_full(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError> {
    match Container::sniff(bytes) {
        Some(Container::Wav) => wav::decode_full(bytes, rate).map_err(DecodeError::Wav),
        Some(container @ (Container::Mp3 | Container::Flac | Container::Ogg | Container::M4a)) => {
            symphonia_any(bytes, container, rate, None)
        }
        None => Err(DecodeError::Unknown),
    }
}

/// The compressed arms: symphonia demuxes and decodes, and this crate's own fold and resample finish the job.
///
/// With a `budget`, the decode stops once it has enough frames to answer `limit` samples at the engine's rate, so a
/// four-minute track costs the ten seconds the import keeps and a little more, not four minutes of `f32`. Without one it
/// reads the stream to its end. A failure before any audio is [`Broken`]; a failure after some is the cut a short decode
/// always was — a half-copied file imports what it has, exactly as a WAV cut at the cap does.
fn symphonia_any(
    bytes: &[u8],
    container: Container,
    rate: f32,
    limit: Option<usize>,
) -> Result<Arc<[f32]>, DecodeError> {
    use symphonia::core::codecs::CodecParameters;
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;

    // The hint carries the extension the sniff already decided, so the prober does not have to guess twice. The bytes are
    // copied rather than borrowed: a stream reading a `&[u8]` would tie its lifetime to the caller's slice, and this runs
    // once, on the UI thread, over a file the import already read whole.
    let mut hint = Hint::new();
    hint.with_extension(container.extension());
    let source = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(bytes.to_vec())),
        MediaSourceStreamOptions::default(),
    );
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| DecodeError::Broken)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(DecodeError::Broken)?
        .clone();
    // A `codec_params` of `None` is a stream symphonia could not identify: it is there, and it cannot be read. A video or a
    // subtitle track reached by mistake is the same answer, because neither is a sample.
    let params = match track.codec_params.clone().ok_or(DecodeError::Broken)? {
        CodecParameters::Audio(params) => params,
        // The five this build knows, named so a reader sees what was decided, and then `_` because the enum is
        // `#[non_exhaustive]`: a variant a later symphonia adds is not a sample this build can read, and that is the same
        // answer the video and subtitle tracks get. This is the one `_` in the module, and it is the language's, not a
        // catalogue's.
        CodecParameters::Video(_) | CodecParameters::Subtitle(_) | _ => {
            return Err(DecodeError::Broken);
        }
    };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|_| DecodeError::Broken)?;

    let mut interleaved: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut file_rate = 0.0f32;
    let mut budget: Option<usize> = None;
    // The end of the media, and a container that stops inside a header, are both how a file ends — and a cut is what a cut
    // always was, so neither is an error here.
    while let Ok(Some(packet)) = format.next_packet() {
        // A container may hold more than audio; only the track the decoder was made for is read.
        if packet.track_id != track.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // One frame that will not decode is not the file: the rest of it may be sound, and a player's MP3 with a bad
            // frame in the middle is worth importing.
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        if channels == 0 {
            let spec = decoded.spec();
            channels = spec.channels().count().max(1);
            file_rate = spec.rate() as f32;
            budget = limit.map(|limit| wav::needed_frames(limit, file_rate, rate));
        }
        // `copy_to_vec_interleaved` *replaces* its vector rather than appending to it, which is how the first version of
        // this loop ended up importing the last frame of a file. The buffer is written into the end of the accumulator
        // instead, growing it by exactly one decoded buffer.
        let frames = decoded.frames();
        let at = interleaved.len();
        interleaved.resize(at + frames * channels, 0.0);
        decoded.copy_to_slice_interleaved(&mut interleaved[at..]);
        if budget.is_some_and(|budget| interleaved.len() / channels >= budget) {
            break;
        }
    }
    if interleaved.is_empty() {
        return Err(DecodeError::Broken);
    }
    let limit = match limit {
        Some(limit) => wav::Limit::Cut(limit),
        None => wav::Limit::Unlimited,
    };
    wav::to_engine_rate_with(&interleaved, channels, file_rate, rate, limit)
        .map_err(DecodeError::Wav)
}
