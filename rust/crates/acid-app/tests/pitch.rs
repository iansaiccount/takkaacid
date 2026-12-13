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
