//! A file's root, measured the way the factory pool's were and against the corpus the pool already paid for.

use std::collections::HashMap;

use acid_app::pitch::root_of;
use acid_app::sampler_banks::all_patches;
use acid_app::sampler_patches::{POOL, SampleSource};
use acid_app::wav;

const RATE: f32 = 48_000.0;

#[test]
fn every_pool_recording_keeps_its_root_and_pitch_class() {
    // The pool's 29 roots are measurements, and the check built on them — `refresh.py`'s `periodicity`, and this suite's
    // copy of it — is a *single lag*, which an octave passes as easily as the truth. So this test asserts the pitch
    // **class**: a fifth or a third out fails here, an octave does not, because the corpus cannot settle one.
    // `EAR_TESTING.md` is where the octave lives, and `root_of`'s doc says when the guard gives up.
    let mut rooted: HashMap<&'static str, f32> = HashMap::new();
    for spec in all_patches() {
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
        assert!(
            rooted.contains_key(entry.name),
            "pool recording {} is not named by any zone",
            entry.name
        );
    }

    // Measured where the detector stood when the guard was added. A move of a quarter tone or more fails
    // the check below. The table is pinned by name, so a recording that loses or gains a root fails too.
    const PINNED: [(&str, f32); 29] = [
        ("organ-low", 131.18),
        ("organ-high", 522.33),
        ("organ-stab-low", 65.50),
        ("organ-stab-high", 261.35),
        ("strings-low", 523.97),
        ("strings-high", 1047.59),
        ("strings-pluck-low", 524.50),
        ("strings-pluck-high", 1047.02),
        ("flute-low", 523.93),
        ("flute-high", 1046.26),
        ("marimba-soft-low", 87.33),
        ("marimba-soft-mid", 524.35),
        ("marimba-soft-high", 988.40),
        ("marimba-hard-low", 87.27),
        ("marimba-hard-mid", 524.38),
        ("marimba-hard-high", 2101.90),
        ("rhodes-low", 32.74),
        ("rhodes-mid", 261.75),
        ("rhodes-high", 1046.54),
        ("koto-low", 489.88),
        ("koto-high", 979.60),
        ("koto-trem-low", 246.34),
        ("koto-trem-high", 972.75),
        ("bass-round", 65.11),
        ("bass-deep", 65.10),
        ("glass-bell-low", 632.83),
        ("glass-bell-high", 1179.41),
        ("glass-wash-low", 734.64),
        ("glass-wash-high", 1179.57),
    ];
    let pinned: HashMap<&str, f32> = PINNED.into_iter().collect();
    assert_eq!(
        pinned.len(),
        29,
        "the pinned guard is the original twenty-nine"
    );
    for (name, _) in &PINNED {
        assert!(
            rooted.contains_key(name),
            "pinned recording {name} is no longer named by any zone"
        );
    }

    // One decode and one `root_of` per recording, on its own thread (the two checks used to redo the same
    // measurement twice in two tests).
    std::thread::scope(|scope| {
        let handles: Vec<_> = POOL
            .iter()
            .map(|entry| {
                let rooted = &rooted;
                let pinned = &pinned;
                scope.spawn(move || {
                    if !entry.pitched {
                        return;
                    }
                    let expected = *rooted
                        .get(entry.name)
                        .expect("a pool entry no zone names would be an unreachable recording");
                    let samples =
                        wav::decode(entry.bytes, RATE).expect("a bundled recording decodes");
                    let got = root_of(&samples, RATE).expect("a recording the pool ships has a root");
                    if let Some(&measured_at) = pinned.get(entry.name) {
                        let cents = 1200.0 * (got / expected).log2();
                        let folded = cents.rem_euclid(1200.0);
                        let off = folded.min(1200.0 - folded);
                        assert!(
                            off < 50.0,
                            "{}: the corpus says {expected:.2} Hz, the measurement says {got:.2} Hz — {off:.0} cents off the pitch class",
                            entry.name
                        );
                        let pinned_cents = 1200.0 * (got / measured_at).log2();
                        assert!(
                            pinned_cents.abs() < 50.0,
                            "{} was measured at {measured_at:.2} Hz and is now {got:.2} Hz ({pinned_cents:.0} cents): a guard moved a recording the \
                             sixteen play",
                            entry.name
                        );
                    } else {
                        let cents = 1200.0 * (got / expected).log2();
                        assert!(
                            cents.abs() < 50.0,
                            "{}: the zone roots it at {expected:.2} Hz, the measurement says {got:.2} Hz — {cents:.0} cents off the root",
                            entry.name
                        );
                    }
                })
            })
            .collect();
        let mut first_panic: Option<Box<dyn std::any::Any + Send>> = None;
        for handle in handles {
            if let Err(payload) = handle.join()
                && first_panic.is_none()
            {
                first_panic = Some(payload);
            }
        }
        if let Some(payload) = first_panic {
            std::panic::resume_unwind(payload);
        }
    });
}

/// Every unpitched zone carries a nominal root on a real MIDI key inside its own range, so there is always a key that
/// plays the recording at its natural speed.
#[test]
fn unpitched_zones_root_a_midi_key_inside_their_range() {
    let mut unpitched = 0;
    for spec in all_patches() {
        for zone in spec.zones {
            let SampleSource::Bundled(name) = zone.sample;
            let entry = POOL
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| panic!("{} names {name}, missing from POOL", spec.name));
            if entry.pitched {
                continue;
            }
            unpitched += 1;
            let midi = 69.0 + 12.0 * (zone.root_hz / 440.0).log2();
            let nearest = midi.round();
            let cents = (midi - nearest) * 100.0;
            assert!(
                cents.abs() <= 25.0,
                "{}: nominal root {:.2} Hz is {:.0} cents from MIDI {nearest}",
                spec.name,
                zone.root_hz,
                cents.abs()
            );
            assert!(
                (f32::from(zone.key_low)..=f32::from(zone.key_high)).contains(&nearest),
                "{}: nominal key {nearest} sits outside its zone {}..={}",
                spec.name,
                zone.key_low,
                zone.key_high
            );
        }
    }
    assert!(unpitched > 0, "the pool has unpitched one-shots to check");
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
