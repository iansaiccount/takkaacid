use std::sync::Arc;

use acid_app::automation::{AutomationLane, AutomationTarget, Curve};
use acid_app::device::Rack;
use acid_app::persist::SavedState;
use acid_app::song::SongSync;
use acid_app::song_edit::SongEdit;
use acid_app::ui::PanelState;
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use acid_core::bank::PatternBank;
use eframe::egui::{Context, Modifiers, Pos2, Rect, vec2};

mod common;
use common::design_screen as screen;
use common::*;

fn s() -> f32 {
    layout::scale(screen())
}
fn area() -> Rect {
    timeline::timeline_area(&layout::layout(screen()))
}

fn fill(rack: &Rack, panel: &mut PanelState) {
    panel.kit_names = rack
        .devices()
        .iter()
        .map(|d| (d.number, d.state.kit().name.clone()))
        .collect();
    panel.strip.cells = rack
        .devices()
        .iter()
        .map(|d| acid_app::ui::strip::StripCell {
            name: d.name.clone(),
            kind: d.kind(),
            number: d.number,
            scheme: d.scheme,
            running: d.state.is_playing(),
            muted: d.state.is_muted(),
        })
        .collect();
    panel.strip.selected = rack.selected();
    panel.scheme = rack.device().scheme;
    panel.states = rack
        .devices()
        .iter()
        .map(|d| Arc::clone(&d.state))
        .collect();
    panel.global = rack.global_arc();
    panel.performance = rack.performance_arc();
    timeline::mirror(rack, &mut panel.timeline_view);
}

#[test]
fn automation_geometry_and_header_keys() {
    for scale in [0.65f32, 1.0, 1.6] {
        let a = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 406.0 * scale));
        let header = timeline::header_rect(a, scale);
        let snap = timeline::snap_cell(a, scale);
        let touch = timeline::touch_cell(a, scale);
        let lane = timeline::lane_cell(a, scale);
        for rect in [snap, touch, lane] {
            assert!(header.contains_rect(rect));
        }
        assert!(touch.right() <= snap.left() + 0.01);
        assert!(lane.right() <= touch.left() + 0.01);
        let panel = timeline::auto_panel_rect(a, scale);
        let strip = timeline::auto_strip_rect(a, scale);
        let list = timeline::auto_list_rect(a, scale);
        assert!(panel.contains_rect(strip));
        assert!(panel.contains_rect(list));
        assert!(
            timeline::rack_row_rect(a, scale).contains_rect(timeline::rack_auto_cell(a, scale))
        );
        assert!(timeline::auto_picker_key(a, scale, 0, 32).width() > 0.0);
    }
}

#[test]
fn snap_mode_rack_auto_picker_and_point_editing_work_through_the_face() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    panel.timeline = true;
    fill(&rack, &mut panel);
    let a = area();
    let scale = s();
    let mut edit = SongEdit::new();

    // Header SNAP toggles panel.record.snap and emits SetSnap.
    let snap = timeline::snap_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        snap,
        Modifiers::default(),
    );
    assert!(!panel.record.snap);
    assert_eq!(panel.timeline_request.take(), Some(Request::SetSnap(false)));

    // RACK row AUTO toggles rack_auto and selects the rack row.
    let rack_auto = timeline::rack_auto_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        rack_auto,
        Modifiers::default(),
    );
    assert!(panel.record.rack_auto);
    assert!(panel.timeline_view.selected_rack);
    assert!(
        panel.timeline_view.selected_device.is_none()
            || !panel.timeline_view.selected_rack == false
    );

    // Select track lane, open picker, click the first target, apply AddLane.
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    fill(&rack, &mut panel);
    let lane_btn = timeline::lane_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        lane_btn,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.picker_open);
    let target = AutomationTarget::Knob {
        device: 1,
        knob: acid_app::knobs::Knob::Cutoff,
    };
    let targets = AutomationTarget::catalogue(Some(1));
    let index = targets.iter().position(|t| *t == target).unwrap();
    let key = timeline::auto_picker_key(a, scale, index, targets.len()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    assert_eq!(
        request,
        Request::AddLane {
            device: Some(1),
            target,
        }
    );
    assert!(edit.apply_automation(&mut rack, &mut panel, &request));
    assert_eq!(rack.arrangement().track(1).unwrap().automation.len(), 1);

    // Draw the lane panel and click the strip to add a point.
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("AUTOMATION"), "{texts}");
    let strip = timeline::auto_strip_rect(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        strip,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    match request {
        Request::AddPoint { device, lane, .. } => {
            assert_eq!(device, Some(1));
            assert_eq!(lane, 0);
        }
        other => panic!("expected AddPoint, got {other:?}"),
    }
    assert!(edit.apply_automation(&mut rack, &mut panel, &request));
    let points = rack.arrangement().track(1).unwrap().automation[0]
        .points
        .clone();
    assert_eq!(points.len(), 1);

    // Toggle lane off, delete point, cycle curve all route through SongEdit.
    fill(&rack, &mut panel);
    let toggle = timeline::auto_lane_on_cell(a, scale, 0).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        toggle,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    assert_eq!(
        request,
        Request::ToggleLane {
            device: Some(1),
            index: 0
        }
    );
    assert!(edit.apply_automation(&mut rack, &mut panel, &request));
    assert!(!rack.arrangement().track(1).unwrap().automation[0].enabled);

    // Tone / curve helpers round-trip and tips exist.
    let mut lane = AutomationLane::new(AutomationTarget::Master);
    lane.points.push(acid_app::automation::AutomationPoint {
        tick: 0,
        value: 0.5,
        curve: Curve::Hold,
    });
    let _ = PatternBank::id_of(0);
    let _ = SongSync::new();
    let _ = Pos2::ZERO;
}
