//! Controller pickup, seen from the panel: a fader that has not reached its knob must not move the face.

mod common;
use common::*;

use acid_app::device::GlobalMix;
use acid_app::knobs::Knob;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{self, PerformanceState};
use acid_app::midi::route::InputFilter;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use eframe::egui::Context;
use std::sync::Arc;

fn frame(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_frame(ctx, screen(), panel, shared, Vec::new());
}

#[test]
fn a_fader_that_has_not_reached_the_knob_leaves_the_face_alone() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };

    // A song (or the last session) left the cutoff open.
    shared.cutoff.set(0.8);
    frame(&ctx, &mut panel, &shared);
    assert!((panel.knobs[Knob::Cutoff.index()] - 0.8).abs() < 1e-6);

    let bus = acid_app::device::BusState {
        slots: vec![Arc::clone(&shared)],
        routes: vec![InputFilter::everything()],
        global: Arc::new(GlobalMix::default()),
        numbers: vec![1],
        performance: Arc::clone(&panel.performance),
        song: acid_app::song::SongRuntime::new(),
    };
    let performance = Arc::clone(&panel.performance);
    let send = |cc: u8, value: u8| {
        let _ = performance::apply(
            &performance,
            &bus,
            "test",
            MidiEvent::ControlChange {
                channel: 0,
                cc,
                value,
            },
        );
    };

    // The fader is parked at the bottom: the knob must not jump to it.
    send(74, 0);
    frame(&ctx, &mut panel, &shared);
    assert!(
        (panel.knobs[Knob::Cutoff.index()] - 0.8).abs() < 1e-6,
        "the face jumped to {}",
        panel.knobs[Knob::Cutoff.index()]
    );

    // Sweeping up to and past the knob takes over; the face follows.
    send(74, 127);
    frame(&ctx, &mut panel, &shared);
    assert!(
        (panel.knobs[Knob::Cutoff.index()] - 1.0).abs() < 1e-6,
        "the face follows after the sweep"
    );
}
