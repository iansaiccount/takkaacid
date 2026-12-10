//! The reverb: bypassed is silence, an impulse rings a stereo tail that dies, and a dead tail says so.
//!
//! None of these tests listen. They pin the four promises the mixer relies on — exact silence when it is off, a finite stereo
//! tail when it is on, a tail that lives longer the bigger `SIZE` is, and a dead tail that can be skipped — because those are
//! what make a reverb per strip affordable, not the character of the room.

use acid_core::reverb::Reverb;

const RATE: f32 = 48_000.0;

/// Render `input` through `r` and hand back both sides.
fn render(r: &mut Reverb, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    r.process(input, &mut left, &mut right);
    (left, right)
}

/// An impulse in a buffer of `len` samples.
fn impulse(len: usize) -> Vec<f32> {
    let mut input = vec![0.0; len];
    input[0] = 1.0;
    input
}

#[test]
fn a_bypassed_reverb_is_exact_silence() {
    // A reverb whose `ON` key is off must contribute nothing at all, not a very small tail: the strip's dry path is the whole
    // of what a player hears, and an effect that leaks is an effect that cannot be switched off.
    let mut r = Reverb::new(RATE);
    r.set(false, 0.9, 0.4, 0.0);
    let (left, right) = render(&mut r, &vec![0.5; 512]);
    assert!(left.iter().all(|s| *s == 0.0) && right.iter().all(|s| *s == 0.0));
    assert!(r.is_silent(), "a bypassed reverb has nothing to run");
}

#[test]
fn an_impulse_rings_a_stereo_tail_that_never_goes_non_finite() {
    let mut r = Reverb::new(RATE);
    r.set(true, 0.9, 0.3, 0.0);
    let (left, right) = render(&mut r, &impulse(48_000));
    assert!(
        left.iter().all(|s| s.is_finite()) && right.iter().all(|s| s.is_finite()),
        "a feedback network that is not bounded is a speaker-destroying bug"
    );
    assert!(
        left[100..].iter().any(|s| s.abs() > 1e-4),
        "the tail must outlast the impulse"
    );
    assert_ne!(
        left, right,
        "the two channels must decorrelate, or the tail is a mono line written twice"
    );
}

#[test]
fn a_bigger_size_rings_longer_and_switching_off_clears_it() {
    let energy = |samples: &[f32]| samples.iter().map(|s| s * s).sum::<f32>();

    let mut short = Reverb::new(RATE);
    short.set(true, 0.1, 0.5, 0.0);
    let (s, _) = render(&mut short, &impulse(24_000));
    let mut long = Reverb::new(RATE);
    long.set(true, 0.95, 0.5, 0.0);
    let (g, _) = render(&mut long, &impulse(24_000));
    assert!(
        energy(&g[12_000..]) > energy(&s[12_000..]) * 4.0,
        "SIZE must lengthen the tail: {} against {}",
        energy(&g[12_000..]),
        energy(&s[12_000..])
    );

    // Switching it off clears the tail rather than merely muting it: switched back on, it must not replay the old one.
    long.set(false, 0.95, 0.5, 0.0);
    let (after, _) = render(&mut long, &vec![0.0; 64]);
    assert!(
        after.iter().all(|s| *s == 0.0),
        "switching off clears the tail"
    );
    long.set(true, 0.95, 0.5, 0.0);
    let (replayed, _) = render(&mut long, &vec![0.0; 64]);
    assert!(
        replayed.iter().all(|s| *s == 0.0),
        "switching it back on must not dump the tail from before"
    );
}

#[test]
fn a_decayed_tail_reports_silent() {
    // A reverb that is off, or whose tail has died, costs nothing: the mixer skips it. Without this answer an "off" reverb
    // still runs its whole network every sample in every strip.
    let mut r = Reverb::new(RATE);
    r.set(true, 0.1, 0.9, 0.0);
    let mut input = vec![0.0; 4];
    input[0] = 1.0;
    render(&mut r, &input);
    assert!(!r.is_silent(), "a fresh tail is not silent");
    // One hundred milliseconds of nothing, six hundred times: sixty seconds, which outlasts the smallest room by far.
    for _ in 0..600 {
        render(&mut r, &vec![0.0; 4_800]);
    }
    assert!(r.is_silent(), "a dead tail must be skippable");
}

#[test]
fn a_pre_delay_pushes_the_onset_back() {
    // PRE-DELAY is ahead of the combs: a whole knob of it is 100 ms, and the tail must not arrive at the same instant the note
    // does. The comb bank's own first echo is the floor under this, which is why the assertion is in thousands of samples.
    let onset = |predelay: f32| {
        let mut r = Reverb::new(RATE);
        r.set(true, 0.8, 0.3, predelay);
        let (left, _) = render(&mut r, &impulse(24_000));
        left.iter()
            .position(|s| s.abs() > 1e-6)
            .expect("the tail must arrive")
    };
    let dry = onset(0.0);
    let late = onset(1.0);
    assert!(
        late >= dry + 4_000,
        "100 ms of pre-delay is 4800 samples: onset moved from {dry} to {late}"
    );
}
