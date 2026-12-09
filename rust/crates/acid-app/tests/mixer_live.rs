//! The `MIX` face, driven through real egui frames: the key, the swap, and the one atomic the fader and the knob share.

mod common;

use std::sync::Arc;

use acid_app::device::GlobalMix;
use acid_app::state::SharedState;
use acid_app::ui::{self, PanelState, dispatch, layout, switches, tips};
use common::{click, design_screen, painted_text, run_frame, screen};
use eframe::egui::{Context, Event, Modifiers, Pos2};

/// A press, three moved frames and a release — the harness has no drag of its own, and a relative drag needs the frames
/// between the two ends to accumulate.
fn drag_knob(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    // The pointer has to be *over* the control before the button goes down: egui routes a press to whatever the last known
    // pointer position is over, and a press with the pointer still at the origin lands on nothing.
    common::run_on(ctx, panel, shared, vec![Event::PointerMoved(at)]);
    common::run_on(ctx, panel, shared, vec![common::press(at, Modifiers::NONE)]);
    for step in 1..=3 {
        let moved = Pos2::new(at.x, at.y + dy * step as f32 / 3.0);
        common::run_on(ctx, panel, shared, vec![Event::PointerMoved(moved)]);
    }
    common::run_on(
        ctx,
        panel,
        shared,
        vec![common::release(Pos2::new(at.x, at.y + dy))],
    );
}

/// The mixer's geometry at the design size, which is where 183 px is 183 px.
fn strips_area() -> eframe::egui::Rect {
    layout::mixer_areas(layout::layout(design_screen()).knobs.area).strips
}

#[test]
fn the_switch_row_has_a_mix_key_and_it_toggles_the_face() {
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let shared = SharedState::new();
    let at = switches::cell(layout::layout(screen()).switches, switches::Switch::Mix).center();
    click(&ctx, &mut panel, &shared, at);
    assert!(panel.mixer, "MIX opens the console");
    click(&ctx, &mut panel, &shared, at);
    assert!(!panel.mixer, "and MIX again puts it away");
}

#[test]
fn a_one_device_rack_keeps_its_strip_width_and_puts_the_master_at_the_wall() {
    let area = strips_area();
    let cells = layout::mixer_strip_cells(area, 1);
    assert_eq!(cells.len(), 1);
    assert!(
        (cells[0].width() - 183.0).abs() < 0.5,
        "a lone strip is not stretched: {}",
        cells[0].width()
    );
    assert_eq!(layout::master_cell(area).right(), area.right());
}

#[test]
fn the_machines_are_gone_and_the_strips_are_there() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        !words.iter().any(|line| line == "CUT OFF"),
        "the knob row is gone with the machines"
    );
    assert!(
        !words.iter().any(|line| line == "CLEAR"),
        "the performance row is gone too"
    );
    assert!(
        words.iter().any(|line| line == "MIX"),
        "and the way back is on the switch row"
    );
    assert!(
        words.iter().any(|line| line == "PAN"),
        "a strip's controls are there instead"
    );
}

#[test]
fn the_top_bands_volume_knob_is_not_drawn_in_the_mixer() {
    // A click where the knob sits changes the volume on the machine face and does nothing in the mixer: the knob is not
    // painted there, so nothing is hit-tested — the fader is the one live view of this number.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let at = acid_app::ui::panel::volume_knob_rect(layout::layout(screen()).top).center();
    click(&ctx, &mut panel, &shared, at);
    let before = shared.volume.get();
    panel.mixer = true;
    panel.states = vec![Arc::clone(&shared)];
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        shared.volume.get(),
        before,
        "the mixer draws no second volume knob"
    );
}

#[test]
fn a_fader_drag_writes_the_volume_the_knob_writes() {
    // The round's central claim, as a test: one atomic, two views.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let area = strips_area();
    let fader = ui::mixer_panel::strip_rects(area, 1)[0].fader.center();
    let before = shared.volume.get();
    // Up is louder, which is what a fader means: a 40 px pull up over a track a little under 200 px is a fifth of the travel.
    drag_knob(&ctx, &mut panel, &shared, fader, -40.0);
    assert!(
        shared.volume.get() > before,
        "the fader moved the machine's own volume: {} was {before}",
        shared.volume.get()
    );
}

#[test]
fn escape_leaves_the_mixer_when_no_card_is_up() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    assert!(
        dispatch::escape(&mut panel, &shared),
        "Escape had something to give up"
    );
    assert!(!panel.mixer, "Escape gives the mixer up");
    let _ = ctx;
}

#[test]
fn the_master_fader_drag_writes_the_global_master() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::new(GlobalMix::default()),
        ..PanelState::default()
    };
    let global = Arc::clone(&panel.global);
    let cap = layout::master_cell(strips_area()).center();
    drag_knob(&ctx, &mut panel, &shared, cap, -40.0);
    assert!(
        global.master.get() > 0.99,
        "the master fader moved the global gain: {}",
        global.master.get()
    );
    assert_eq!(shared.volume.get(), 0.8, "and not a strip's volume");
}

#[test]
fn every_mixer_control_explains_itself() {
    for control in [
        tips::Control::Mix,
        tips::Control::MixFader,
        tips::Control::MixMute,
    ] {
        let tip = control.tip();
        assert!(!tip.title.is_empty(), "{control:?} has no title");
        assert!(tip.title.is_ascii(), "{control:?} is not ASCII");
        assert!(
            tip.what.split_whitespace().count() >= 3,
            "{control:?} has no sentence"
        );
    }
}
