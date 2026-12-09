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
///
/// The frames are run at `design_screen`, the size the rects the caller is pointing at were measured in: `screen` is 110 px
/// shorter than the design, so the face letterboxes to 0.836 and a fader's design-pixel centre lands off the panel entirely.
fn drag_knob(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    // The pointer has to be *over* the control before the button goes down: egui routes a press to whatever the last known
    // pointer position is over, and a press with the pointer still at the origin lands on nothing.
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![common::press(at, Modifiers::NONE)],
    );
    for step in 1..=3 {
        let moved = Pos2::new(at.x, at.y + dy * step as f32 / 3.0);
        common::run_in(
            ctx,
            design_screen(),
            panel,
            shared,
            vec![Event::PointerMoved(moved)],
        );
    }
    common::run_in(
        ctx,
        design_screen(),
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

/// The meter's segment fills this frame. Its well is the whole column and the segments sit inside it, so the segments are every
/// filled rect in the column except the column itself.
fn meter_segments(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    meter: eframe::egui::Rect,
) -> Vec<eframe::egui::Color32> {
    let output = run_frame(ctx, design_screen(), panel, shared, vec![]);
    common::painted_rects(&output)
        .into_iter()
        .filter(|(rect, _)| *rect != meter && meter.contains_rect(*rect))
        .map(|(_, fill)| fill)
        .collect()
}

#[test]
fn a_strips_meter_lights_the_segments_its_peak_reaches() {
    // The meter is the one control with nothing to write back: a strip's published peak is drawn as segments, and the panel's
    // own repaint is what makes them move. So the assertion is on the paint.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let meter = ui::mixer_panel::strip_rects(strips_area(), 1)[0].meter;
    let dark = meter_segments(&ctx, &mut panel, &shared, meter);
    assert_eq!(dark.len(), 16, "the column is sixteen segments");
    let unlit = dark[0];
    assert!(
        dark.iter().all(|fill| *fill == unlit),
        "with nothing sounding, every segment is dark"
    );
    shared.peak.set(0.9);
    let lit = meter_segments(&ctx, &mut panel, &shared, meter);
    let on = lit.iter().filter(|fill| **fill != unlit).count();
    assert_eq!(
        on, 15,
        "a peak of 0.9 reaches fifteen of the sixteen segments"
    );
}

#[test]
fn clicking_a_strip_selects_that_device() {
    // The strip band's own `Select` request: the lit cell above the face and the mixer cannot disagree about which device is
    // showing, because the click on a strip is the same request the strip band sends.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared), SharedState::new()],
        ..PanelState::default()
    };
    let at = ui::mixer_panel::strip_rects(strips_area(), 2)[1]
        .name
        .center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::Select(1)),
        "a click on the second strip selects the second device"
    );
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
    // Down, not up: the master opens at unity, so a pull towards the player is the only direction that can show the drag
    // arrived at all. An upward drag would pass on the launch value whether the fader worked or not.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::new(GlobalMix::default()),
        ..PanelState::default()
    };
    let global = Arc::clone(&panel.global);
    assert_eq!(global.master.get(), 1.0, "the master opens at unity");
    let cap = layout::master_cell(strips_area()).center();
    // 40 px over the fader's 136 px of travel is a little under a third of the range.
    drag_knob(&ctx, &mut panel, &shared, cap, 40.0);
    assert!(
        global.master.get() < 0.9,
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
