//! What a voice reads when its zone is a region: a moved loop is still a wave, a shortened end fades, and the loop is
//! followed inside its own span.

use std::sync::Arc;

use acid_core::analysis::{dominant_hz, peak, rms};
use acid_core::sampler::{Loop, Region};
use acid_core::sequencer::Performer;
use acid_core::voice::Voice;

const SR: f32 = 48_000.0;

fn sine(hz: f32, seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * hz * i as f32 / SR).sin() * 0.5)
        .collect::<Vec<_>>()
        .into()
}

fn open_the_filter(voice: &mut Voice) {
    voice.set_cutoff_knob(1.0);
    voice.set_env_mod_knob(0.0);
    voice.set_resonance_knob(0.0);
    voice.set_decay_knob(1.0);
}

fn rms_step(samples: &[f32]) -> f32 {
    let energy: f32 = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).powi(2))
        .sum();
    (energy / samples.len().saturating_sub(1).max(1) as f32).sqrt()
}

fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_loop_point_the_player_moved_is_still_a_wave() {
    // A loop the test chose, not one the import would have: its length is not an integer number of periods, so without
    // the crossfade the last sample before the wrap and the first sample after it are far apart. Measured the way the
    // pool's own recordings are: against the wave's own RMS sample step.
    let sample = sine(220.0, 2.0);
    let len = sample.len();
    let period = SR / 220.0;
    let start = 0.4 * SR;
    let end = start + 132.25 * period;
    let region = Region {
        start,
        end: len as f32,
        sustain: Some(Loop { start, end }),
    };
    let mut voice = Voice::sample(SR, sample, 220.0, region);
    open_the_filter(&mut voice);
    voice.note_on(220.0, false);

    let mut buf = vec![0.0f32; (SR * 2.0) as usize];
    voice.render(&mut buf);

    let wrap = (end - start) as usize;
    let steady = rms_step(&buf[4_000..wrap - 2_000]);
    let around = max_step(&buf[4_000..]);
    assert!(
        around <= steady * 3.0,
        "a moved loop stepped at its wrap: {around:.5} against a wave that moves {steady:.5} a sample"
    );
}

#[test]
fn a_voice_starts_at_the_region_s_start() {
    // The file's first half is negative and its second half positive: the sign of the first rendered sample says which
    // half the voice started in.
    let len = SR as usize;
    let half = len / 2;
    let sample: Arc<[f32]> = (0..len)
        .map(|index| if index < half { -0.8 } else { 0.8 })
        .collect::<Vec<_>>()
        .into();
    let region = Region {
        start: half as f32,
        end: len as f32,
        sustain: None,
    };
    let mut voice = Voice::sample(SR, sample, 220.0, region);
    open_the_filter(&mut voice);
    voice.note_on(220.0, false);

    let mut first = vec![0.0f32; 1];
    voice.render(&mut first);
    assert!(
        first[0] > 0.0,
        "the first rendered sample should come from the region's start, got {}",
        first[0]
    );
}

#[test]
fn a_shortened_end_fades_instead_of_stepping() {
    // The region ends on a mid-cycle sample: the last 10 ms decays to zero and there is no step at the cut.
    let sample = sine(220.0, 1.0);
    let end = (0.4 * SR) as usize + 37;
    let region = Region {
        start: 0.0,
        end: end as f32,
        sustain: None,
    };
    let mut voice = Voice::sample(SR, sample, 220.0, region);
    open_the_filter(&mut voice);
    voice.note_on(220.0, false);

    let mut buf = vec![0.0f32; end + 500];
    voice.render(&mut buf);

    let fade = (0.010 * SR) as usize;
    let before = peak(&buf[end - fade - 1_000..end - fade]);
    let near_end = peak(&buf[end - 10..end]);
    assert!(
        near_end < before * 0.1,
        "the last samples before the end should have faded: {near_end:.5} against {before:.5} before the fade"
    );

    let steady = rms_step(&buf[2_000..end - fade - 1_000]);
    let around = max_step(&buf[end - 100..end + 10]);
    assert!(
        around <= steady * 8.0,
        "a shortened end stepped instead of fading: {around:.5} against a wave that moves {steady:.5} a sample"
    );
}

#[test]
fn a_sustain_loop_stays_inside_its_own_span() {
    // The first tenth of a second is 220 Hz, the rest 440 Hz. A loop over the first tenth must keep playing 220 Hz
    // long after the file's own end, following the loop's span and not the file.
    let mut samples: Vec<f32> = (0..(SR * 0.1) as usize)
        .map(|i| (core::f32::consts::TAU * 220.0 * i as f32 / SR).sin() * 0.5)
        .collect();
    samples.extend(
        (0..(SR * 0.4) as usize)
            .map(|i| (core::f32::consts::TAU * 440.0 * i as f32 / SR).sin() * 0.5),
    );
    let len = samples.len();
    let region = Region {
        start: 0.0,
        end: len as f32,
        sustain: Some(Loop {
            start: 0.0,
            end: SR * 0.1,
        }),
    };
    let mut voice = Voice::sample(SR, Arc::from(samples), 220.0, region);
    open_the_filter(&mut voice);
    voice.note_on(220.0, false);

    let mut buf = vec![0.0f32; (SR * 5.0) as usize];
    voice.render(&mut buf);
    let late = &buf[(SR * 3.0) as usize..];
    assert!(
        rms(late) > 0.01,
        "a looped voice died inside its own span: rms {:.5}",
        rms(late)
    );
    let hz = dominant_hz(late, SR);
    assert!(
        (hz - 220.0).abs() < 15.0,
        "the loop should follow its own span at 220 Hz, measured {hz}"
    );
}

#[test]
fn a_loop_starting_at_the_playback_end_sustains_to_the_file_end() {
    // The first fifth is 220 Hz and the rest 440 Hz: the loop from the playback end to the file end plays the 440 Hz tail.
    let mut samples: Vec<f32> = (0..(SR * 0.2) as usize)
        .map(|i| (core::f32::consts::TAU * 220.0 * i as f32 / SR).sin() * 0.5)
        .collect();
    samples.extend(
        (0..(SR * 0.8) as usize)
            .map(|i| (core::f32::consts::TAU * 440.0 * i as f32 / SR).sin() * 0.5),
    );
    let len = samples.len();
    let raw = Region {
        start: 0.0,
        end: SR * 0.2,
        sustain: Some(Loop {
            start: SR * 0.2,
            end: len as f32,
        }),
    };
    let region = raw.clamped(len);
    assert_eq!(
        region.sustain, raw.sustain,
        "the loop starting at the playback end survives clamping"
    );
    let mut voice = Voice::sample(SR, Arc::from(samples), 220.0, region);
    open_the_filter(&mut voice);
    voice.note_on(220.0, false);

    let mut buf = vec![0.0f32; (SR * 2.0) as usize];
    voice.render(&mut buf);
    let late = &buf[(SR * 1.5) as usize..];
    assert!(
        rms(late) > 0.01,
        "a loop to the file end keeps sounding past the playback end: rms {:.5}",
        rms(late)
    );
    let hz = dominant_hz(late, SR);
    assert!(
        (hz - 440.0).abs() < 25.0,
        "the loop plays the file tail at 440 Hz, measured {hz}"
    );
}
