//! Panic: the rack stops the transport and the next block is exact silence, with held notes cleared.

use acid_app::audio::MAX_BLOCK;
use acid_app::audio::mixer::Mixer;
use acid_app::device::{Rack, Transport};
use acid_app::persist;

fn monaural(mixer: &mut Mixer, out: &mut [f32]) {
    let mut right = vec![0.0; out.len()];
    mixer.render(out, &mut right);
}

fn peak(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn panic_stops_transport_clears_notes_and_silences_every_output() {
    let rack = Rack::from_saved(&persist::SavedState::default());
    rack.state().notes.press(60);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut before = vec![0.0f32; 4_096];
    monaural(&mut mixer, &mut before);
    assert!(peak(&before) > 1e-4, "the test needs sound before panic");

    rack.panic();
    assert_eq!(rack.transport(), Transport::Stopped);
    assert_eq!(rack.state().notes.iter().count(), 0, "held notes dropped");
    let mut after = vec![0.0f32; 4_096];
    monaural(&mut mixer, &mut after);
    assert!(
        peak(&after) < 1e-6,
        "the panic block must be exact silence: peak {}",
        peak(&after)
    );
    let mut later = vec![0.0f32; 4_096];
    monaural(&mut mixer, &mut later);
    assert!(peak(&later) < 1e-6, "silence holds on the next block");

    // A fresh key after panic can still play; the machine was not bricked.
    rack.state().notes.press(64);
    let mut fresh = vec![0.0f32; 4_096];
    monaural(&mut mixer, &mut fresh);
    assert!(peak(&fresh) > 1e-4, "a later note plays after panic");
}
