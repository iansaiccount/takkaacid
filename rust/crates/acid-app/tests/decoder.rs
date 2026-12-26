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
        assert_eq!(
            container.label(),
            container.extension().to_uppercase(),
            "a container's label is no longer its extension in capitals"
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

/// A committed fixture, read from the crate's own directory: the suite never shells out to `ffmpeg`, so a machine without it
/// still runs these tests. `README.md` beside them records the command each file came from.
fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The tone every fixture holds, within 1 %: an MP3 is lossy, so the answer is the note and not the samples.
fn assert_the_tone(samples: &[f32], what: &str) {
    let root = acid_app::pitch::root_of(samples, RATE)
        .unwrap_or_else(|| panic!("{what}: no fundamental at all"));
    assert!(
        (root - 220.0).abs() < 2.2,
        "{what}: the entry measured {root} Hz, and the fixture is a 220 Hz tone"
    );
}

#[test]
fn an_mp3_decodes_to_the_tone_it_holds() {
    let samples = decoder::decode_any(&fixture("tone.mp3"), RATE).expect("an mp3 this build reads");
    let seconds = samples.len() as f32 / RATE;
    assert!(
        (seconds - 2.0).abs() < 0.05,
        "the fixture is two seconds long, and the entry answered {seconds}"
    );
    assert_the_tone(&samples, "tone.mp3");
}

#[test]
fn a_flac_decodes_to_the_tone_it_holds() {
    let samples =
        decoder::decode_any(&fixture("tone.flac"), RATE).expect("a flac this build reads");
    let seconds = samples.len() as f32 / RATE;
    assert!(
        (seconds - 2.0).abs() < 0.05,
        "the fixture is two seconds long, and the entry answered {seconds}"
    );
    assert_the_tone(&samples, "tone.flac");
}

#[test]
fn an_ogg_decodes_to_the_tone_it_holds() {
    let samples = decoder::decode_any(&fixture("tone.ogg"), RATE).expect("an ogg this build reads");
    let seconds = samples.len() as f32 / RATE;
    assert!(
        (seconds - 2.0).abs() < 0.05,
        "the fixture is two seconds long, and the entry answered {seconds}"
    );
    assert_the_tone(&samples, "tone.ogg");
}

#[test]
fn an_m4a_decodes_to_the_tone_it_holds() {
    let samples = decoder::decode_any(&fixture("tone.m4a"), RATE).expect("an m4a this build reads");
    let seconds = samples.len() as f32 / RATE;
    assert!(
        (seconds - 2.0).abs() < 0.05,
        "the fixture is two seconds long, and the entry answered {seconds}"
    );
    assert_the_tone(&samples, "tone.m4a");
}

#[test]
fn an_mp3_with_an_id3v2_tag_decodes() {
    // The file a player actually has: most MP3s open with a tag rather than with a frame, and a reader without the metadata
    // feature has no answer for those bytes. The assertion on the bytes is what makes this fixture's purpose a fact.
    let bytes = fixture("tone-tagged.mp3");
    assert!(
        bytes.starts_with(b"ID3"),
        "the tagged fixture lost its tag, so this test would prove nothing"
    );
    let samples = decoder::decode_any(&bytes, RATE).expect("an mp3 with a tag is still an mp3");
    assert_the_tone(&samples, "tone-tagged.mp3");
}

#[test]
fn every_container_lands_at_the_same_pitch() {
    // One resampler, one pitch: the same tone in five containers is the same note, and the WAV arm is the reference.
    let wav_bytes = wav::encode(&sine(220.0, 2.0, 44_100.0), 44_100.0);
    for (what, bytes) in [
        ("a wav", wav_bytes),
        ("an mp3", fixture("tone.mp3")),
        ("a flac", fixture("tone.flac")),
        ("an ogg", fixture("tone.ogg")),
        ("an m4a", fixture("tone.m4a")),
    ] {
        let samples = decoder::decode_any(&bytes, RATE).expect("one of the five containers");
        assert_the_tone(&samples, what);
    }
}

#[test]
fn a_truncated_mp3_is_broken_not_empty() {
    // A file cut while copying must not import as a silent zone: it is either refused or decoded into something with sound in
    // it. Silence is the one answer that would look like success.
    let mut bytes = fixture("tone.mp3");
    bytes.truncate(4096);
    match decoder::decode_any(&bytes, RATE) {
        Err(decoder::DecodeError::Broken) => {}
        Ok(samples) => {
            let peak = samples.iter().fold(0.0f32, |loud, one| loud.max(one.abs()));
            assert!(
                peak > 0.05,
                "a half an mp3 decoded into {} samples of near-silence (peak {peak})",
                samples.len()
            );
        }
        other => panic!("a truncated mp3 answered {other:?}"),
    }
}

#[test]
fn a_compressed_file_is_never_mistaken_for_a_wav() {
    assert_eq!(
        decoder::Container::sniff(&fixture("tone.mp3")),
        Some(decoder::Container::Mp3)
    );
    assert_eq!(
        decoder::Container::sniff(&fixture("tone.flac")),
        Some(decoder::Container::Flac)
    );
    assert_eq!(
        decoder::Container::sniff(&fixture("tone.ogg")),
        Some(decoder::Container::Ogg)
    );
    assert_eq!(
        decoder::Container::sniff(&fixture("tone.m4a")),
        Some(decoder::Container::M4a)
    );
    assert_eq!(
        decoder::Container::sniff(&wav::encode(&sine(220.0, 0.1, RATE), RATE)),
        Some(decoder::Container::Wav)
    );
}

#[test]
fn a_truncated_ogg_or_m4a_is_broken_not_empty() {
    for (what, name) in [("ogg", "tone.ogg"), ("m4a", "tone.m4a")] {
        let mut bytes = fixture(name);
        bytes.truncate(512);
        match decoder::decode_any(&bytes, RATE) {
            Err(decoder::DecodeError::Broken) => {}
            Ok(samples) => {
                let peak = samples.iter().fold(0.0f32, |loud, one| loud.max(one.abs()));
                assert!(
                    peak > 0.05,
                    "a half an {what} decoded into {} samples of near-silence (peak {peak})",
                    samples.len()
                );
            }
            other => panic!("a truncated {what} answered {other:?}"),
        }
    }
}

#[test]
fn full_decode_keeps_a_wav_past_the_old_cap() {
    // 30 s at the engine's rate is 1 440 000 samples, well past `MAX_SAMPLES` (1 048 576): the uncapped entry answers
    // the whole file, while the sampler's entry still cuts at the cap and the kit decoder still refuses it.
    let bytes = wav::encode(&sine(220.0, 30.0, RATE), RATE);
    let whole =
        decoder::decode_any_full(&bytes, RATE).expect("the uncapped entry keeps the whole file");
    assert_eq!(whole.len(), 30 * 48_000);
    assert_eq!(
        decoder::decode_any(&bytes, RATE)
            .expect("the capped entry cuts")
            .len(),
        wav::MAX_SAMPLES,
        "the capped entry still cuts at the old cap"
    );
    assert!(
        matches!(wav::decode(&bytes, RATE), Err(wav::WavError::TooLong)),
        "and the kit decoder still refuses it"
    );
}

#[test]
fn full_decode_folds_a_long_stereo_file_to_mono_whole() {
    // A long stereo file past the cap: the break door's uncapped entry keeps the whole thing, folds both channels
    // to one, and resamples to the engine's rate.
    let mono = sine(220.0, 23.0, 44_100.0);
    let stereo: Vec<f32> = mono.iter().flat_map(|sample| [*sample, *sample]).collect();
    let bytes = pcm_file(2, 16, 44_100, &stereo);
    let whole = decoder::decode_any_full(&bytes, RATE).expect("the uncapped entry reads it whole");
    let expected = (23.0 * RATE) as usize;
    assert!(
        whole.len() > wav::MAX_SAMPLES && (whole.len() as i64 - expected as i64).abs() <= 2,
        "the whole 23-second file lands at the engine's rate: {} samples, expected {expected}",
        whole.len()
    );
    let loudest = whole
        .iter()
        .fold(0.0f32, |loud, sample| loud.max(sample.abs()));
    assert!(
        (loudest - 0.5).abs() < 0.01,
        "folding two equal channels keeps the tone's level: {loudest}"
    );
    assert_the_tone(&whole, "long stereo wav");
}

#[test]
fn full_decode_agrees_with_decode_any_below_the_cap() {
    // Short files through both entries are the same decoder: bit-identical, not merely the same length.
    let bytes = pcm_file(2, 24, 44_100, &sine(220.0, 0.25, 44_100.0));
    let capped =
        decoder::decode_any(&bytes, RATE).expect("a short file decodes through the capped entry");
    let full = decoder::decode_any_full(&bytes, RATE).expect("and through the uncapped one");
    assert_eq!(capped.len(), full.len());
    assert!(
        capped
            .iter()
            .zip(full.iter())
            .all(|(one, other)| one == other),
        "a short file through both entries is bit-identical"
    );
}
