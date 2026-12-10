//! The dub delay on its own: a stereo line, a filtered feedback loop, divisions, ping-pong, and a fade when it is switched off.

use acid_core::delay::{Delay, Division, affordable};

const RATE: f32 = 48_000.0;
const LINE: f32 = 3.2;

fn render(delay: &mut Delay, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    delay.process(input, &mut l, &mut r);
    (l, r)
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

/// The biggest jump from the last sample measured to any sample in `samples` — and it carries the last one forward, so a
/// step across a block boundary is measured too.
fn biggest_step(samples: &[f32], previous: &mut f32) -> f32 {
    let mut biggest = 0.0f32;
    for sample in samples {
        biggest = biggest.max((sample - *previous).abs());
        *previous = *sample;
    }
    biggest
}

/// Where the loudest thing after the impulse comes back, in samples.
fn first_echo(seconds: f32) -> usize {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, seconds, 0.5, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 2.0) as usize];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    l.iter()
        .enumerate()
        .skip(1)
        .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
        .map(|(i, _)| i)
        .unwrap()
}

#[test]
fn divisions_are_fractions_of_the_beat() {
    assert!((Division::Eighth.seconds(120.0) - 0.25).abs() < 1e-6);
    assert!((Division::QuarterDotted.seconds(120.0) - 0.75).abs() < 1e-6);
    assert!((Division::EighthTriplet.seconds(120.0) - 0.5 / 3.0).abs() < 1e-6);
    assert_eq!(Division::ALL.len(), 7);
    assert_eq!(Division::Eighth.label(), "1/8");
}

#[test]
fn an_echo_comes_back_at_its_time() {
    assert!((first_echo(0.25) as f32 / RATE - 0.25).abs() < 0.01);
    assert!((first_echo(0.75) as f32 / RATE - 0.75).abs() < 0.02);
}

#[test]
fn feedback_decays_and_the_line_goes_silent() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 0.6, 1.0, false);
    let mut input = vec![0.0f32; 24_000];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    // Each repeat is quieter than the one before it.
    let peaks: Vec<f32> = (1..6)
        .map(|k| {
            let from = (RATE * 0.05 * k as f32) as usize;
            let to = from + (RATE * 0.02) as usize;
            peak_of(&l[from..to])
        })
        .collect();
    assert!(peaks.windows(2).all(|pair| pair[1] < pair[0]), "{peaks:?}");
    // And once it has died, the instance says so.
    for _ in 0..40 {
        let _ = render(&mut delay, &vec![0.0; 4_800]);
    }
    assert!(delay.is_silent());
}

/// `FDBK` cannot run away: a request past the cap is clamped, so a delay asked for a growing loop still decays.
#[test]
fn the_feedback_cap_holds_however_the_knob_is_asked() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 2.0, 1.0, false);
    let mut input = vec![0.0f32; 24_000];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    let peaks: Vec<f32> = (1..6)
        .map(|k| {
            let from = (RATE * 0.05 * k as f32) as usize;
            peak_of(&l[from..from + (RATE * 0.02) as usize])
        })
        .collect();
    assert!(
        peaks.windows(2).all(|pair| pair[1] < pair[0]),
        "a request for a runaway loop must still decay: {peaks:?}"
    );
}

#[test]
fn ping_pong_alternates_the_sides() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.1, 0.8, 1.0, true);
    let mut input = vec![0.0f32; RATE as usize];
    input[0] = 1.0;
    let (l, r) = render(&mut delay, &input);
    let at = (RATE * 0.1) as usize;
    let window = (RATE * 0.03) as usize;
    let left = peak_of(&l[at..at + window]);
    let right = peak_of(&r[at..at + window]);
    assert!(
        left > right * 4.0,
        "the first repeat is on one side: {left} {right}"
    );
    // And the next one has crossed over: that is ping-pong, rather than one side twice.
    let left_second = peak_of(&l[at * 2..at * 2 + window]);
    let right_second = peak_of(&r[at * 2..at * 2 + window]);
    assert!(
        right_second > left_second * 4.0,
        "the second repeat is on the other side: {left_second} {right_second}"
    );
}

#[test]
fn a_darker_tone_takes_the_top_off_the_repeats() {
    let bright = {
        let mut delay = Delay::new(RATE, LINE);
        delay.set(true, 0.05, 0.8, 1.0, false);
        let mut input = vec![0.0f32; (RATE * 0.4) as usize];
        input[0] = 1.0;
        let (l, _) = render(&mut delay, &input);
        let from = (RATE * 0.15) as usize;
        l[from..from + (RATE * 0.05) as usize]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f32>()
    };
    let dark = {
        let mut delay = Delay::new(RATE, LINE);
        delay.set(true, 0.05, 0.8, 0.0, false);
        let mut input = vec![0.0f32; (RATE * 0.4) as usize];
        input[0] = 1.0;
        let (l, _) = render(&mut delay, &input);
        let from = (RATE * 0.15) as usize;
        l[from..from + (RATE * 0.05) as usize]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f32>()
    };
    assert!(dark < bright * 0.5, "TONE dark: {dark} bright: {bright}");
}

#[test]
fn a_time_change_bends_the_tail() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.25, 0.7, 1.0, false);
    // A continuous tone, not one impulse: with a sparse tail the read pointer could jump between two silences and no test
    // would see it. And 190 Hz is deliberately not a whole number of periods across the 0.15 s the pointer moves, so a
    // jump would land on the other half of the wave.
    let mut input: Vec<f32> = (0..RATE as usize)
        .map(|i| (std::f32::consts::TAU * 190.0 * i as f32 / RATE).sin() * 0.25)
        .collect();
    let _ = render(&mut delay, &input);
    input.fill(0.0);
    // What the tail was already stepping, before anything moves. The measurement is relative to this, as phase 10's
    // removed-reverb test is: "no step bigger than the signal's own" is a claim about the change, not about the tone.
    let mut previous = 0.0f32;
    let mut own = 0.0f32;
    for _ in 0..4 {
        let (l, _) = render(&mut delay, &vec![0.0; 1_024]);
        own = own.max(biggest_step(&l, &mut previous));
    }
    // Turn the time mid-tail: the pointer bends rather than jumping. A ramp from 0.25 s to 0.1 s over fifty milliseconds
    // reads at up to four samples per sample — a 190 Hz tone becomes a 760 Hz one — so the wobble is a few times the tone's
    // own step; a pointer that jumped would land half a wave away and step by its whole amplitude.
    let mut biggest = 0.0f32;
    for _ in 0..8 {
        delay.set(true, 0.1, 0.7, 1.0, false);
        let (l, _) = render(&mut delay, &vec![0.0; 1_024]);
        biggest = biggest.max(biggest_step(&l, &mut previous));
    }
    assert!(
        biggest < own * 10.0,
        "a time turn stepped the output by {biggest}, where the tail stepped {own}"
    );
}

#[test]
fn on_off_fades_the_return_and_then_clears() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 0.9, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 0.2) as usize];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    let tail = peak_of(&l);
    assert!(tail > 0.01, "the throw is already ringing");

    // Off fades the return over fifty milliseconds and *then* clears the line, so the fading window still carries the last
    // repeat, arrives at silence by its end, and is gone after it. A cut would leave the window empty; a ring would not
    // end.
    delay.set(false, 0.05, 0.9, 1.0, false);
    let samples = (RATE * 0.05) as usize;
    let (l, _) = render(&mut delay, &vec![0.0; samples]);
    let during = peak_of(&l);
    assert!(during > 0.0, "off cut the return dead instead of fading it");
    assert!(
        during <= tail,
        "off made the return louder: {during} of {tail}"
    );
    assert!(
        l[samples - 1].abs() < tail * 0.01,
        "the fade had not landed by fifty milliseconds: {} of {tail}",
        l[samples - 1]
    );
    let (l, _) = render(&mut delay, &vec![0.0; (RATE * 0.1) as usize]);
    assert_eq!(peak_of(&l), 0.0, "past the fade there is nothing");
    assert!(delay.is_silent(), "off clears the line once it has faded");
}

#[test]
fn eco_cannot_afford_the_half_note() {
    assert_eq!(affordable(3.2).len(), 7);
    // A 2 s line holds five divisions at the slowest tempo the panel allows, 40 BPM: `1/2` is 3.0 s and `1/4.` is 2.25 s,
    // so both are out. `1/8.` at 40 BPM is 1.125 s and stays. The design's "six" miscounted `1/4.`; see ruling T2a.
    let eco = affordable(2.0);
    assert_eq!(eco.len(), 5);
    assert!(
        !eco.contains(&Division::Half),
        "a 2 s line cannot hold 1/2 at 40 BPM"
    );
    assert!(
        !eco.contains(&Division::QuarterDotted),
        "nor 1/4., which is 2.25 s there"
    );
    assert!(eco.contains(&Division::EighthDotted));
}

#[test]
fn the_return_climbs_out_of_an_off_fade() {
    // Pressing `ON` again inside the off-fade must pick the return up where the fade had got to and climb from there. The gain is
    // what tells the two apart: a snap goes straight to 1.0, a climb moves one step.
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 0.9, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 0.2) as usize];
    input[0] = 1.0;
    let _ = render(&mut delay, &input);
    assert!(
        (delay.return_gain() - 1.0).abs() < 1e-6,
        "a running delay's return is at full: {}",
        delay.return_gain()
    );

    delay.set(false, 0.05, 0.9, 1.0, false);
    let _ = render(&mut delay, &vec![0.0; 1_200]);
    let half = delay.return_gain();
    assert!(
        half > 0.0 && half < 1.0,
        "half-way through the fade the return is part-way: {half}"
    );

    delay.set(true, 0.05, 0.9, 1.0, false);
    let _ = render(&mut delay, &[0.0; 1]);
    let after = delay.return_gain();
    assert!(after > half, "coming back on climbs: {after} from {half}");
    assert!(
        after < half + 0.01,
        "one step at a time, not a snap to full: {after} from {half}"
    );
}
