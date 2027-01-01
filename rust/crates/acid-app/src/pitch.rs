//! The two measurements an import makes of a file the player brought in.
//!
//! A root and a loop are both claims about a recording, and both are made once, when the file lands — never on the audio
//! path. The estimator is `acid_core::analysis::dominant_hz`, the crate's own; this module adds the windowing a *file*
//! needs and the one question a buffer never asks.

use acid_core::analysis::dominant_hz;
use acid_core::pitch::{hz_to_midi, midi_to_hz};
use acid_core::sampler::Region;

/// The window a root is measured over: `dominant_hz`'s own ceiling, and long enough for a 40 Hz note to hold three
/// periods.
const WINDOW: usize = 4096;

/// How much of a file's opening a root is not measured in: an attack transient is a different sound from the note.
const SKIP_ATTACK: f32 = 0.15;

/// The frequency a file is sounding, or `None` when it has no honest one.
///
/// `dominant_hz` reads its first 4096 samples. For a rendered buffer that is the note; for a file it can be the silence
/// before a bow bites, so the window here is the **loudest** one — the note is measured in its body, not its attack.
///
/// **The ceiling is the estimator's, and it is real.** Above roughly 3 kHz the sub-octave guard reports an octave low, so
/// a file whose fundamental sits up there is rooted a twelfth of the keyboard down. The pool's own top register is
/// 2091.80 Hz and all 29 recordings are inside the range that works; `EAR_TESTING.md` carries the trip, because a file
/// that plays an octave low is a file that was measured above the guard's reach.
pub fn root_of(samples: &[f32], rate: f32) -> Option<f32> {
    if samples.len() < WINDOW {
        return None;
    }
    // The loudest window *past the attack*, because the attack is not the note: a struck bar's transient puts its fourth
    // partial on top and reads six semitones high or worse, while a window later in the body is where the fundamental is
    // the thing that rings.
    let past = (SKIP_ATTACK * rate) as usize;
    let floor = past.min(samples.len() - WINDOW);
    let start = loudest_window(samples, WINDOW, floor);
    let window = &samples[start..start + WINDOW];
    let hz = dominant_hz(window, rate);
    if !(hz.is_finite() && hz > 0.0) {
        return None;
    }
    Some(partial_root(window, rate, hz).unwrap_or(hz))
}

/// The frequency a zone's playback region is sounding, or `None` when it has no honest one.
///
/// The region is clamped to the sample and sliced before the whole-file estimator sees it, so a trimmed zone is measured
/// in the part it plays and not in material the card cut away. The estimator's own windowing and attack skip still
/// apply inside the slice; a region shorter than its window has no root.
pub fn root_of_region(samples: &[f32], rate: f32, region: Region) -> Option<f32> {
    let clamped = region.clamped(samples.len());
    let start = clamped.start as usize;
    let end = (clamped.end as usize).min(samples.len());
    if end <= start {
        return None;
    }
    root_of(&samples[start..end], rate)
}

/// The lowest partial a root is argued down to: A1. Below it a window's own decay is the loudest thing it holds.
const LOWEST_PARTIAL: f32 = 55.0;

/// How quiet a partial may sit against the loudest one below the answer and still be a note the file sounds.
const PARTIAL: f32 = 0.10;

/// The biggest whole multiple of a lower note the answer may be and still be that note's partial. Past it the "note" is
/// a fraction of a hertz — the common period of a chord's whole stack, which no key plays.
const PARTIALS: f32 = 8.0;

/// How far off a whole multiple a partial may sit, as a share of that multiple: about a quarter of a tone.
const PARTIAL_SLACK: f32 = 0.03;

/// The root a file's own partials argue for: `answer`, unless the answer is a small whole multiple of a lower note the
/// file also sounds.
///
/// A single-lag autocorrelation answers the loudest periodicity in its window, and a chord has several at once: a bass
/// note under a louder partial of it makes the answer the partial, and every key below the answer then plays the file at
/// a fraction of its speed — inaudible at middle C and obvious everywhere else. The bass is the key that plays the file
/// at the speed it was recorded at, so it is the answer a player can use, and it is found the one way a file shows it: a
/// local maximum in the spectrum below the answer, close to the loudest thing down there, that the answer is a whole
/// multiple of.
///
/// This does not sort the voices of a chord. A choir stab whose loudest voice sits well above its bass is answered by
/// that voice when the bass is too weak to be a note of its own in the window; that limit is `EAR_TESTING.md`'s, beside
/// the octave.
fn partial_root(window: &[f32], rate: f32, answer: f32) -> Option<f32> {
    if !(LOWEST_PARTIAL..=5000.0).contains(&answer) {
        return None;
    }
    let low = lowest_partial(window, rate, answer)?;
    let multiple = answer / low;
    let nearest = multiple.round();
    let whole = (2.0..=PARTIALS).contains(&nearest);
    let close = (multiple - nearest).abs() / nearest <= PARTIAL_SLACK;
    (whole && close).then_some(low)
}

/// The lowest local maximum on the semitone grid below `top` that is within [`PARTIAL`] of the loudest one there,
/// refined by the three magnitudes around it so the answer is a frequency and not a grid step.
///
/// A semitone grid because a partial is a note and the answer is within a semitone of it; a Hann taper because a loud
/// partial's own leakage would otherwise be read as a quieter note beside it.
fn lowest_partial(window: &[f32], rate: f32, top: f32) -> Option<f32> {
    let floor = hz_to_midi(LOWEST_PARTIAL).ceil();
    let ceiling = hz_to_midi(top).floor();
    let mut note = floor;
    let mut grid: Vec<f32> = Vec::new();
    while note <= ceiling {
        grid.push(magnitude(window, rate, midi_to_hz(note)));
        note += 1.0;
    }
    if grid.len() < 3 {
        return None;
    }
    let loudest = grid.iter().fold(0.0_f32, |worst, level| worst.max(*level));
    if loudest <= 0.0 {
        return None;
    }
    for index in 1..grid.len() - 1 {
        let level = grid[index];
        let (below, above) = (grid[index - 1], grid[index + 1]);
        if level < PARTIAL * loudest || level < below || level < above {
            continue;
        }
        let curvature = below - 2.0 * level + above;
        let delta = if curvature.abs() > 1e-12 {
            (0.5 * (below - above) / curvature).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        return Some(midi_to_hz(floor + index as f32 + delta));
    }
    None
}

/// How much of `hz` a window holds, on a Hann taper.
fn magnitude(window: &[f32], rate: f32, hz: f32) -> f32 {
    let count = window.len() as f32;
    let (mut real, mut imaginary) = (0.0_f64, 0.0_f64);
    for (index, value) in window.iter().enumerate() {
        let taper = 0.5 - 0.5 * (core::f32::consts::TAU * index as f32 / count).cos();
        let angle = core::f32::consts::TAU * hz * index as f32 / rate;
        let weighted = f64::from(*value * taper);
        real += weighted * f64::from(angle.cos());
        imaginary -= weighted * f64::from(angle.sin());
    }
    ((real * real + imaginary * imaginary).sqrt() / f64::from(count)) as f32
}

/// Whether a file is still sounding when it ends — the one question a loop turns on.
///
/// The tail is the last 20 ms, measured against the file's own peak: a pluck that has decayed to silence answers false
/// and plays out, a pad or a held note answers true and is cut into a loop. Silent files answer false.
pub fn tail_is_sounding(samples: &[f32], rate: f32) -> bool {
    let tail = (0.020 * rate) as usize;
    if samples.len() <= tail.max(1) {
        return false;
    }
    let peak = samples
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if peak <= 0.0 {
        return false;
    }
    let end = &samples[samples.len() - tail..];
    let energy = end.iter().map(|value| value * value).sum::<f32>() / tail as f32;
    energy.sqrt() >= 0.10 * peak
}

/// The start of the loudest `size`-sample window at or after `from`, scanned in eighths of itself: a three-second file
/// then costs a few hundred sums rather than one sum per sample.
fn loudest_window(samples: &[f32], size: usize, from: usize) -> usize {
    let last = samples.len() - size;
    if last <= from {
        return last;
    }
    let step = (size / 8).max(1);
    let mut best = from;
    let mut best_energy = f32::MIN;
    let mut start = from;
    while start <= last {
        let energy: f32 = samples[start..start + size]
            .iter()
            .map(|value| value * value)
            .sum();
        if energy > best_energy {
            best_energy = energy;
            best = start;
        }
        start += step;
    }
    best
}

/// The nearest note name to a frequency, as a player reads it: `A4`, `C#3`.
///
/// The notice an import prints names the note a file was measured at, so a player can see what the machine decided
/// without a tuner in front of the speaker. A frequency with no honest answer names the note the import falls back to.
pub fn note_name(hz: f32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    if !hz.is_finite() || hz <= 0.0 {
        return "C3".to_string();
    }
    let note = hz_to_midi(hz).round() as i32;
    format!(
        "{}{}",
        NAMES[note.rem_euclid(12) as usize],
        note.div_euclid(12) - 1
    )
}

/// Parse a typed note: a letter `A..=G` (case-insensitive), optional `#` or `b`, then an octave `-1..=9` — middle C
/// is `C4`, MIDI 60 — or a decimal MIDI number `0..=127`. Whitespace is trimmed; anything else is `None`.
pub fn parse_note(text: &str) -> Option<u8> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().all(|character| character.is_ascii_digit()) {
        return text.parse::<u8>().ok().filter(|midi| *midi <= 127);
    }
    let letter = text.chars().next()?.to_ascii_uppercase();
    let semitone = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = &text[1..];
    let (accidental, rest) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') | Some(b'B') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    if rest.is_empty() {
        return None;
    }
    let digits = rest.strip_prefix('-').unwrap_or(rest);
    if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    let octave = rest.parse::<i32>().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let midi = 12 * (octave + 1) + semitone + accidental;
    (0..=127).contains(&midi).then_some(midi as u8)
}
#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(hz: f32, seconds: f32) -> Vec<f32> {
        let n = (SR * seconds) as usize;
        (0..n)
            .map(|i| (core::f32::consts::TAU * hz * i as f32 / SR).sin())
            .collect()
    }

    #[test]
    fn a_root_is_the_frequency_a_file_sounds() {
        // The octave half: a sine's fundamental is unambiguous, so an octave error here is the estimator's, not the
        // material's.
        for hz in [55.0, 110.0, 440.0, 1760.0, 2091.8] {
            let got = root_of(&sine(hz, 0.5), SR).expect("a sine has a root");
            assert!((got - hz).abs() < hz * 0.01, "expected {hz}, got {got}");
        }
    }

    #[test]
    fn a_root_is_measured_in_the_body_and_not_the_silence_before_it() {
        // A file that opens with a fifth of a second of room tone: the first window is silence, so a measurement that
        // reads it answers nothing.
        let mut file = vec![0.0_f32; (0.2 * SR) as usize];
        file.extend(sine(220.0, 0.3));
        let got = root_of(&file, SR).expect("the body has a root");
        assert!(
            (got - 220.0).abs() < 2.2,
            "expected 220 in the body, got {got}"
        );
    }

    #[test]
    fn a_root_is_measured_in_the_region_and_not_the_whole_file() {
        // First half sounds 220, second half 440: the region the zone plays decides which pitch is measured.
        let mut file = sine(220.0, 0.4);
        file.extend(sine(440.0, 0.4));
        let half = (file.len() / 2) as f32;
        let first = Region {
            start: 0.0,
            end: half,
            sustain: None,
        };
        let second = Region {
            start: half,
            end: file.len() as f32,
            sustain: None,
        };
        let low = root_of_region(&file, SR, first).expect("the first half has a root");
        let high = root_of_region(&file, SR, second).expect("the second half has a root");
        assert!((low - 220.0).abs() < 2.2, "expected 220, got {low}");
        assert!((high - 440.0).abs() < 4.4, "expected 440, got {high}");
    }

    #[test]
    fn a_region_with_no_full_window_or_no_sound_has_no_root() {
        let file = sine(440.0, 0.5);
        let short = Region {
            start: 0.0,
            end: 4_000.0,
            sustain: None,
        };
        assert!(
            root_of_region(&file, SR, short).is_none(),
            "a region shorter than the window has no root"
        );
        let silence = vec![0.0_f32; file.len()];
        let whole = Region::whole(silence.len());
        assert!(
            root_of_region(&silence, SR, whole).is_none(),
            "silence has no root"
        );
    }

    #[test]
    fn a_file_with_no_pitch_has_no_root() {
        assert!(
            root_of(&vec![0.0; 8_000], SR).is_none(),
            "silence has no root"
        );
        assert!(
            root_of(&sine(440.0, 0.01), SR).is_none(),
            "a window too short has no root"
        );
    }

    #[test]
    fn a_tail_that_is_still_sounding_is_not_a_tail_that_died() {
        assert!(
            tail_is_sounding(&sine(220.0, 0.5), SR),
            "a held note is still sounding"
        );
        assert!(
            !tail_is_sounding(&vec![0.0; 24_000], SR),
            "silence is not a sounding tail"
        );
    }

    #[test]
    fn a_decayed_tail_is_not_sounding() {
        // A pluck: a burst that dies away by its end.
        let mut file = sine(220.0, 0.3);
        let n = file.len();
        for (index, value) in file.iter_mut().enumerate() {
            *value *= 1.0 - index as f32 / n as f32;
        }
        assert!(
            !tail_is_sounding(&file, SR),
            "a decayed tail plays out instead of looping"
        );
    }

    #[test]
    fn a_note_name_is_the_note_a_player_would_say() {
        assert_eq!(note_name(440.0), "A4", "the tuning reference");
        assert_eq!(note_name(261.63), "C4", "middle C");
        assert_eq!(
            note_name(32.23),
            "C1",
            "a pool bass, cents flat and still C"
        );
        assert_eq!(note_name(2091.8), "C7", "a marimba bar");
        assert_eq!(
            note_name(0.0),
            "C3",
            "no frequency falls back to the note an import takes"
        );
    }

    #[test]
    fn parse_note_reads_names_and_midi_numbers() {
        for (text, expected) in [
            ("C3", 48),
            ("C#4", 61),
            ("Db4", 61),
            ("c4", 60),
            ("A4", 69),
            ("C-1", 0),
            ("G9", 127),
            (" 60 ", 60),
            ("0", 0),
            ("127", 127),
        ] {
            assert_eq!(parse_note(text), Some(expected), "{text:?}");
        }
        for invalid in ["", "H3", "C10", "60x", "B9", "C#10", "Cb-2", "128", "-1"] {
            assert_eq!(parse_note(invalid), None, "{invalid:?} is not a note");
        }
    }
}
