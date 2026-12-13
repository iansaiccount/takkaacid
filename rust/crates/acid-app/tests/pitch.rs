//! A file's root, measured the way the factory pool's were and against the corpus the pool already paid for.

use std::collections::HashMap;

use acid_app::pitch::root_of;
use acid_app::sampler_patches::{PATCHES, POOL, SampleSource};
use acid_app::wav;

const RATE: f32 = 48_000.0;

#[test]
fn a_root_agrees_with_every_pool_recording_it_was_measured_for() {
    // The pool's 29 roots are measurements, and the check built on them — `refresh.py`'s `periodicity`, and this suite's
    // copy of it — is a *single lag*, which an octave passes as easily as the truth. So this test asserts the pitch
    // **class**: a fifth or a third out fails here, an octave does not, because the corpus cannot settle one.
    // `EAR_TESTING.md` is where the octave lives, and `root_of`'s doc says when the guard gives up.
    let mut rooted: HashMap<&'static str, f32> = HashMap::new();
    for spec in &PATCHES {
        for zone in spec.zones {
            match zone.sample {
                SampleSource::Bundled(name) => {
                    rooted.insert(name, zone.root_hz);
                }
            }
        }
    }
    assert_eq!(
        rooted.len(),
        POOL.len(),
        "every pool recording is the root of some zone"
    );

    for entry in &POOL {
        let expected = *rooted
            .get(entry.name)
            .expect("a pool entry no zone names would be an unreachable recording");
        let samples = wav::decode(entry.bytes, RATE).expect("a bundled recording decodes");
        let got = root_of(&samples, RATE).expect("a recording the pool ships has a root");
        let cents = 1200.0 * (got / expected).log2();
        let folded = cents.rem_euclid(1200.0);
        let off = folded.min(1200.0 - folded);
        assert!(
            off < 50.0,
            "{}: the corpus says {expected:.2} Hz, the measurement says {got:.2} Hz — {off:.0} cents off the pitch class",
            entry.name
        );
    }
}

/// A chord is several periodicities at once, and a single-lag estimator answers the loudest of them.
///
/// A bass note under a louder note that is a whole multiple of it — an organ's 4' stop, a voice with a strong formant, two
/// notes of one chord — is exactly that shape, and the answer lands on the partial. Then every key below the answer plays
/// the file at a fraction of its speed, which is inaudible at middle C and obvious everywhere else. The root is the key
/// that plays the file at the speed it was recorded at, so the bass is the answer a player can use: the measurement may
/// sit an octave above it (the corpus cannot settle an octave) but not two.
#[test]
fn a_chord_is_not_rooted_on_a_partial_of_its_bass() {
    for (label, notes) in [
        ("two notes", vec![(110.0, 0.15), (440.0, 0.5)]),
        (
            "three notes",
            vec![(110.0, 0.12), (440.0, 0.3), (660.0, 0.3)],
        ),
    ] {
        let chord: Vec<f32> = {
            let mut mix = vec![0.0_f32; (RATE * 2.0) as usize];
            for (hz, amp) in &notes {
                for (index, value) in sine(*hz, *amp).iter().enumerate() {
                    mix[index] += value;
                }
            }
            mix
        };
        let lowest = notes.iter().map(|(hz, _)| *hz).fold(f32::MAX, f32::min);
        let root = root_of(&chord, RATE).expect("a chord is still a sound");
        let above = 12.0 * (root / lowest).log2();
        assert!(
            above <= 12.0,
            "{label}: rooted {above:.0} semitones above the lowest note — {root:.2} Hz for a chord on {lowest} Hz"
        );
    }
}

/// Two seconds of a sine at `hz`, at `amp`, at the engine's rate.
fn sine(hz: f32, amp: f32) -> Vec<f32> {
    (0..(RATE * 2.0) as usize)
        .map(|index| amp * (core::f32::consts::TAU * hz * index as f32 / RATE).sin())
        .collect()
}
