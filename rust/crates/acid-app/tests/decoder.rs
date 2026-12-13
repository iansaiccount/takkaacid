//! One entry for a sample file: a container is sniffed, and every arm answers the same `Arc<[f32]>` at the engine's rate.
//!
//! A drum kit and the sampler pool are decoded by [`wav::decode`] directly — the 29 measured roots are pinned against the
//! samples *it* produces — so they are not this module's business: `tests/kits.rs` and `tests/sampler_patches.rs` hold them.
//! What these tests own is that the shared half (the fold, the resample, the cap) is one implementation, and that a file this
//! build cannot read says which container it thought it was.

use acid_app::{decoder, wav};

/// The engine's rate in these tests, so a file already at it is not resampled.
const RATE: f32 = 48_000.0;

/// A tone, so a decoded file has something in it that a bug in the fold or the resample would move.
fn sine(hz: f32, seconds: f32, rate: f32) -> Vec<f32> {
    let count = (seconds * rate) as usize;
    (0..count)
        .map(|at| {
            let phase = hz * at as f32 / rate;
            (phase * std::f32::consts::TAU).sin() * 0.5
        })
        .collect()
}

/// A RIFF/WAVE file from `frames`, `bits` wide and `channels` interleaved: the widths and channel counts the decoder's fold
/// and resample have to agree on, built here rather than through [`wav::encode`] (which writes one shape) so that the
/// equality test below covers the paths a refactor is most likely to disturb.
fn pcm_file(channels: u16, bits: u16, rate: u32, frames: &[f32]) -> Vec<u8> {
    let width = usize::from(bits / 8);
    let mut data = Vec::with_capacity(frames.len() * width);
    for sample in frames {
        let shifted = (sample.clamp(-1.0, 1.0) * 32_767.0) as i32;
        match bits {
            16 => data.extend_from_slice(&(shifted as i16).to_le_bytes()),
            24 => data.extend_from_slice(&shifted.to_le_bytes()[..3]),
            other => panic!("no builder for {other}-bit frames"),
        }
    }
    let align = channels * bits / 8;
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
    fmt.extend_from_slice(&align.to_le_bytes());
    fmt.extend_from_slice(&bits.to_le_bytes());

    let mut body = Vec::new();
    body.extend_from_slice(b"fmt ");
    body.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
    body.extend_from_slice(&fmt);
    body.extend_from_slice(b"data");
    body.extend_from_slice(&(data.len() as u32).to_le_bytes());
    body.extend_from_slice(&data);
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&body);
    out
}

#[test]
fn the_wav_arm_is_the_decoder_that_already_shipped() {
    let mono = sine(220.0, 0.25, 44_100.0);
    // Two channels, two widths, two rates: the fold's arms and the resample's both rate directions.
    let stereo: Vec<f32> = mono.iter().flat_map(|sample| [*sample, *sample]).collect();
    let cases: [(u16, u16, u32, &Vec<f32>); 4] = [
        (1, 16, 44_100, &mono),
        (2, 16, 44_100, &stereo),
        (1, 24, 48_000, &mono),
        (2, 24, 48_000, &stereo),
    ];
    for (channels, bits, rate, frames) in cases {
        let bytes = pcm_file(channels, bits, rate, frames);
        let before = wav::decode(&bytes, RATE).expect("a file this build wrote decodes");
        let after = decoder::decode_any(&bytes, RATE).expect("and through the one entry as well");
        assert_eq!(
            before.len(),
            after.len(),
            "{channels}ch {bits}-bit {rate}Hz: the entry changed the length"
        );
        assert!(
            before
                .iter()
                .zip(after.iter())
                .all(|(one, other)| one == other),
            "{channels}ch {bits}-bit {rate}Hz: the entry changed a sample — this is the refactor's net, not a tolerance"
        );
    }
}

#[test]
fn a_file_longer_than_the_cap_is_cut_not_refused() {
    // 30 s at 44.1 kHz is 32.7 s of output at the engine's rate, so it is past `MAX_SAMPLES` — 21.8 s.
    let bytes = wav::encode(&sine(220.0, 30.0, 44_100.0), 44_100.0);
    assert!(
        matches!(wav::decode(&bytes, RATE), Err(wav::WavError::TooLong)),
        "the kit decoder still refuses an oversized file: a 22-second drum voice is a mistake"
    );
    let cut = wav::decode_upto(&bytes, RATE, 48_000).expect("a cut is not an error");
    assert_eq!(
        cut.len(),
        48_000,
        "asking for 48 000 samples answers 48 000"
    );
    let whole = decoder::decode_any(&bytes, RATE).expect("the entry cuts rather than refusing");
    assert_eq!(
        whole.len(),
        wav::MAX_SAMPLES,
        "it is cut at the machine's cap"
    );
}

#[test]
fn a_wav_that_is_broken_keeps_its_reason() {
    // A file cut while copying is `Truncated`, and a player's notice must not lose the difference between a file that is
    // wrong and a format this build does not read — both would be `Undecodable` further out, with different words.
    let mut bytes = wav::encode(&sine(220.0, 0.25, RATE), RATE);
    bytes.truncate(30);
    assert_eq!(
        decoder::decode_any(&bytes, RATE),
        Err(decoder::DecodeError::Wav(wav::WavError::Truncated))
    );
}

#[test]
fn a_file_that_is_no_container_at_all_is_unknown() {
    for bytes in [
        b"this is not audio, it is a shopping list".as_slice(),
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".as_slice(),
        &[],
    ] {
        assert_eq!(
            decoder::decode_any(bytes, RATE),
            Err(decoder::DecodeError::Unknown),
            "nothing in this build's vocabulary claims those bytes"
        );
    }
}

#[test]
fn the_filter_and_the_sentence_name_every_container() {
    // The relations, not the positions: every container's label is in the sentence and every extension in the filter, and
    // `index` agrees with `ALL`'s own order because it is derived from it.
    let words = decoder::Container::list_words();
    let lower = words.to_lowercase();
    for container in decoder::Container::ALL {
        assert!(
            words.contains(container.label()),
            "the sentence never names {}: {words}",
            container.label()
        );
        assert!(
            lower.contains(container.extension()),
            "the filter never offers {}: {lower}",
            container.extension()
        );
        assert!(
            container.label().is_ascii() && container.extension().is_ascii(),
            "a label or an extension is not ASCII: it is drawn on the face"
        );
    }
    let mut labels: Vec<&str> = decoder::Container::ALL
        .iter()
        .map(|one| one.label())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(
        labels.len(),
        decoder::Container::ALL.len(),
        "two containers share a label"
    );
    for (at, container) in decoder::Container::ALL.iter().enumerate() {
        assert_eq!(
            container.index(),
            at,
            "index does not follow ALL, so it is not derived"
        );
    }
}
