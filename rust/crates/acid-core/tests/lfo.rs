//! The sampler's LFO: one free-running phase, four shapes, eight destinations.
//!
//! It is a general oscillator rather than a chorus's, so the things the design promised are what these tests pin: the
//! shapes stay inside `-1.0..=1.0` (everything downstream multiplies that number by a law), the rate is the mapping the
//! chorus and phaser already share, and each destination's depth law is one named number in the catalogue.

use acid_core::lfo::{Dest, Lfo, Shape};
use acid_core::param;

const SR: f32 = 48_000.0;

fn sine_at(rate_knob: f32, samples: usize) -> f32 {
    let mut lfo = Lfo::new(SR);
    lfo.set(rate_knob, Shape::Sine, Dest::Amp, 1.0, true);
    let mut buf = vec![0.0f32; samples];
    lfo.advance(&mut buf);
    lfo.value()
}

#[test]
fn every_shape_stays_inside_its_range() {
    for shape in Shape::ALL {
        let mut lfo = Lfo::new(SR);
        lfo.set(0.5, shape, Dest::Amp, 1.0, true);
        // Three seconds at this rate is nearly two full cycles, so every shape must reach both of its ends.
        let mut buf = vec![0.0f32; (SR * 3.0) as usize];
        lfo.advance(&mut buf);

        let lowest = buf.iter().fold(f32::INFINITY, |m, s| m.min(*s));
        let highest = buf.iter().fold(f32::NEG_INFINITY, |m, s| m.max(*s));
        assert!(
            lowest >= -1.0 && highest <= 1.0,
            "{shape:?} left -1.0..=1.0: {lowest}..={highest}"
        );
        // A shape that is flat, or that never reaches its ends, is not an LFO at full depth.
        assert!(
            lowest < -0.95 && highest > 0.95,
            "{shape:?} does not swing the full range: {lowest}..={highest}"
        );
        // `value` is the last sample `advance` wrote, not a second answer.
        assert_eq!(lfo.value(), *buf.last().expect("a buffer was advanced"));
    }
}

#[test]
fn a_sine_crosses_zero_twice_per_cycle() {
    let rate_knob = 0.5;
    let hz = param::lfo_rate_hz(rate_knob);
    let seconds = 10.0;
    let mut lfo = Lfo::new(SR);
    lfo.set(rate_knob, Shape::Sine, Dest::Amp, 1.0, true);
    let mut buf = vec![0.0f32; (SR * seconds) as usize];
    lfo.advance(&mut buf);

    let crossings = buf
        .windows(2)
        .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
        .count() as f32;
    let expected = 2.0 * hz * seconds;
    assert!(
        (crossings - expected).abs() <= 2.0,
        "a {hz} Hz sine over {seconds} s should cross zero {expected} times, crossed {crossings}"
    );
}

#[test]
fn the_rate_is_the_one_the_chorus_uses() {
    // The bottom of the travel is `param::LFO_MIN_HZ`: one second of a sine is that many cycles, so the value is the sine of
    // the phase it reached.
    let slow = sine_at(0.0, SR as usize);
    let expected = (core::f32::consts::TAU * param::LFO_MIN_HZ).sin();
    assert!(
        (slow - expected).abs() < 0.01,
        "a rate knob of 0.0 should be {} Hz, one second of it gave {slow}",
        param::LFO_MIN_HZ
    );

    // The top is `param::LFO_MAX_HZ`: a quarter period of it is the sine's peak.
    let fast_hz = param::LFO_MAX_HZ;
    let quarter = (SR / fast_hz / 4.0).round() as usize;
    let fast = sine_at(1.0, quarter);
    assert!(
        (fast - 1.0).abs() < 0.01,
        "a rate knob of 1.0 should be {fast_hz} Hz, a quarter period reached {fast}"
    );
}

#[test]
fn the_destination_sets_the_depth_law() {
    // The four original numbers the design names, at full depth: semitones, octaves, gain, pan.
    assert_eq!(Dest::Pitch.amount(1.0), 12.0);
    assert_eq!(Dest::Cutoff.amount(1.0), 4.0);
    assert_eq!(Dest::Amp.amount(1.0), 0.5);
    assert_eq!(Dest::Pan.amount(1.0), 1.0);

    // Depth is a knob position, so nothing at zero and half at half.
    for dest in Dest::ALL {
        assert_eq!(dest.amount(0.0), 0.0, "{dest:?} at no depth");
        assert_eq!(
            dest.amount(0.5),
            dest.amount(1.0) / 2.0,
            "{dest:?} is linear in the knob"
        );
        // A knob outside its travel cannot push past the destination's own full depth.
        assert_eq!(dest.amount(2.0), dest.amount(1.0), "{dest:?} clamps");
        assert_eq!(dest.amount(-1.0), 0.0, "{dest:?} clamps at the bottom");
    }
}

#[test]
fn both_catalogues_round_trip_and_are_named() {
    for shape in Shape::ALL {
        assert_eq!(Shape::from_index(shape.index()), shape);
        assert!(shape.name().is_ascii(), "{shape:?} has a font glyph in it");
    }
    for dest in Dest::ALL {
        assert_eq!(Dest::from_index(dest.index()), dest);
        assert!(dest.name().is_ascii(), "{dest:?} has a font glyph in it");
    }
    // Distinct captions, so no two entries read the same on the face.
    let shapes: Vec<&str> = Shape::ALL.iter().map(|s| s.name()).collect();
    let dests: Vec<&str> = Dest::ALL.iter().map(|d| d.name()).collect();
    assert_eq!(shapes.len(), 4);
    assert_eq!(dests.len(), Dest::ALL.len());
    assert_eq!(Dest::ALL.len(), 8);
    for (i, a) in shapes.iter().enumerate() {
        for b in &shapes[i + 1..] {
            assert_ne!(a, b);
        }
    }
    for (i, a) in dests.iter().enumerate() {
        for b in &dests[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // A file from a newer build names a shape this one lacks; it clamps rather than refusing to load.
    assert_eq!(
        Shape::from_index(99),
        *Shape::ALL.last().expect("catalogue")
    );
    assert_eq!(Dest::from_index(99), *Dest::ALL.last().expect("catalogue"));
}

#[test]
fn a_flat_lfo_sits_at_its_catalogues_home() {
    // The face lights a cycled key when it is off its catalogue's first entry, and the book says a fresh machine's row is dark.
    // Both are only true while the flat default *is* the home of both catalogues: a destination that is not the first entry
    // would paint the row lit on a machine nobody has touched, on an LFO that moves nothing at depth zero.
    let flat = acid_core::lfo::Setting::default();
    assert_eq!(
        flat.dest,
        Dest::ALL[0],
        "a flat LFO's destination is the row's first entry"
    );
    assert_eq!(
        flat.shape,
        Shape::ALL[0],
        "a flat LFO's shape is the row's first entry"
    );
    assert_eq!(flat.depth, 0.0, "a flat LFO moves nothing");
}

#[test]
fn the_four_original_destinations_keep_their_saved_indices() {
    // A saved document stores `Dest::index()` as a byte, so the first four positions are a save-file contract.
    assert_eq!(Dest::Pitch.index(), 0);
    assert_eq!(Dest::Cutoff.index(), 1);
    assert_eq!(Dest::Amp.index(), 2);
    assert_eq!(Dest::Pan.index(), 3);
    assert_eq!(Dest::Resonance.index(), 4);
    assert_eq!(Dest::EnvMod.index(), 5);
    assert_eq!(Dest::Decay.index(), 6);
    assert_eq!(Dest::Lfo2Rate.index(), 7);
    for dest in Dest::ALL {
        assert_eq!(Dest::from_index(dest.index()), dest);
    }
    assert_eq!(Dest::Pitch.name(), "PITCH");
    assert_eq!(Dest::Cutoff.name(), "CUTOFF");
    assert_eq!(Dest::Amp.name(), "AMP");
    assert_eq!(Dest::Pan.name(), "PAN");
    assert_eq!(Dest::Resonance.name(), "RESO");
    assert_eq!(Dest::EnvMod.name(), "ENV MOD");
    assert_eq!(Dest::Decay.name(), "DECAY");
    assert_eq!(Dest::Lfo2Rate.name(), "LFO 2");
    // A byte past the catalogue clamps to the appended end.
    assert_eq!(Dest::from_index(99), Dest::Lfo2Rate);
}

#[test]
fn full_depth_has_a_known_amount_for_every_destination() {
    // Catalogue order, full depth: the four original laws unchanged, the four new ones half a knob's travel.
    let amounts: Vec<f32> = Dest::ALL.iter().map(|dest| dest.amount(1.0)).collect();
    assert_eq!(amounts, vec![12.0, 4.0, 0.5, 1.0, 0.5, 0.5, 0.5, 0.5]);
    assert_eq!(Dest::Resonance.amount(1.0), 0.5);
    assert_eq!(Dest::EnvMod.amount(1.0), 0.5);
    assert_eq!(Dest::Decay.amount(1.0), 0.5);
    assert_eq!(Dest::Lfo2Rate.amount(1.0), 0.5);
}

#[test]
fn lfo_two_cannot_choose_lfo_two_rate() {
    let on_lfo_one: Vec<Dest> = Dest::ALL
        .into_iter()
        .filter(|dest| dest.allowed_on(0))
        .collect();
    assert_eq!(on_lfo_one, Dest::ALL.to_vec());
    let on_lfo_two: Vec<Dest> = Dest::ALL
        .into_iter()
        .filter(|dest| dest.allowed_on(1))
        .collect();
    assert_eq!(on_lfo_two.len(), 7);
    assert!(
        on_lfo_two
            .iter()
            .all(|dest| !matches!(dest, Dest::Lfo2Rate))
    );

    // `next_on` walks the catalogue in ALL order and skips the destination LFO 2 cannot pick.
    assert_eq!(Dest::next_on(0, Dest::Pan), Dest::Resonance);
    assert_eq!(Dest::next_on(0, Dest::Decay), Dest::Lfo2Rate);
    assert_eq!(Dest::next_on(0, Dest::Lfo2Rate), Dest::Pitch);
    assert_eq!(Dest::next_on(1, Dest::Pan), Dest::Resonance);
    assert_eq!(Dest::next_on(1, Dest::Decay), Dest::Pitch);
    assert_eq!(Dest::next_on(1, Dest::Lfo2Rate), Dest::Pitch);

    let mut dest = Dest::Pitch;
    for _ in 0..7 {
        dest = Dest::next_on(1, dest);
        assert!(
            !matches!(dest, Dest::Lfo2Rate),
            "LFO 2 never cycles onto LFO 2"
        );
    }
    assert_eq!(dest, Dest::Pitch, "seven steps close the cycle");
}
