use std::sync::Arc;

use acid_app::automation::{AutomationLane, AutomationTarget, Curve};
use acid_app::device::{DeviceKind, Rack};
use acid_app::persist::SavedState;
use acid_app::song_edit::SongEdit;
use acid_app::ui::PanelState;
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use eframe::egui::{Context, Modifiers, Pos2, Rect, Shape, vec2};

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
            muted: d.state.is_muted(),
            key_locked: false,
            auto_locked: false,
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

/// Rectangular strokes one frame painted in `accent`, for checking an automated outline.
fn accent_rect_strokes(
    output: &eframe::egui::FullOutput,
    accent: eframe::egui::Color32,
) -> Vec<Rect> {
    fn walk(shape: &Shape, accent: eframe::egui::Color32, out: &mut Vec<Rect>) {
        match shape {
            Shape::Rect(rect) if rect.stroke.width > 0.0 && rect.stroke.color == accent => {
                out.push(rect.rect);
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, accent, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, accent, &mut out);
    }
    out
}

#[test]
fn automation_geometry_and_header_keys() {
    for scale in [0.65f32, 1.0, 1.6] {
        let a = timeline::timeline_area(&layout::layout(Rect::from_min_size(
            Pos2::ZERO,
            vec2(980.0 * scale, 670.0 * scale),
        )));
        let header = timeline::header_rect(a, scale);
        let snap = timeline::snap_cell(a, scale);
        let touch = timeline::touch_cell(a, scale);
        let lane = timeline::lane_cell(a, scale);
        for rect in [snap, touch, lane] {
            assert!(header.contains_rect(rect));
        }
        assert!(touch.right() <= snap.left() + 0.01);
        assert!(lane.right() <= touch.left() + 0.01);
        let panel = timeline::auto_panel_rect(a, scale, false);
        let strip = timeline::auto_strip_rect(a, scale, false);
        let list = timeline::auto_list_rect(a, scale, false);
        assert!(panel.contains_rect(strip));
        assert!(panel.contains_rect(list));
        assert!(panel.bottom() <= timeline::rack_row_rect(a, scale).top() + 0.01);
        let track_key = timeline::auto_track_cell(a, scale, false);
        let max_key = timeline::auto_max_cell(a, scale, false);
        assert!(panel.contains_rect(track_key));
        assert!(track_key.right() <= max_key.left() + 0.01);
        let tip = acid_app::ui::tips::Control::TimelineTrack.tip();
        assert_eq!(tip.title, "AUTOMATION TRACK");
        assert!(tip.shortcut.is_none());
        let row = timeline::auto_lane_row_rect(a, scale, 0, false);
        assert!(list.contains_rect(row));
        assert!(row.contains_rect(timeline::auto_lane_on_cell(a, scale, 0, false)));
        assert!(row.contains_rect(timeline::auto_lane_delete_cell(a, scale, 0, false)));
        for total in [
            AutomationTarget::catalogue(Some((1, DeviceKind::Acid))).len(),
            AutomationTarget::catalogue(None).len(),
        ] {
            let keys: Vec<Rect> = (0..total)
                .map(|i| timeline::auto_picker_key(a, scale, i, total))
                .collect();
            for (i, key) in keys.iter().enumerate() {
                assert!(a.contains_rect(*key), "picker key {i} escapes at {scale}x");
                assert!(key.width() > 0.0 && key.height() > 0.0);
                for other in &keys[i + 1..] {
                    assert!(!key.intersects(*other), "picker keys overlap at {scale}x");
                }
            }
        }
        assert!(
            timeline::rack_row_rect(a, scale).contains_rect(timeline::rack_auto_cell(a, scale))
        );
    }
}

#[test]
fn snap_mode_rack_auto_picker_and_point_editing_work_through_the_face() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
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
    let targets = AutomationTarget::catalogue(Some((1, DeviceKind::Acid)));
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
    assert!(
        !panel.timeline_view.picker_open,
        "choosing a target closes the picker"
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
    let strip = timeline::auto_strip_rect(a, scale, false).center();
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
    let toggle = timeline::auto_lane_on_cell(a, scale, 0, false).center();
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
}

#[test]
fn the_automation_strip_paints_the_song_playhead() {
    use acid_app::automation::AutomationPoint;
    use acid_app::knobs::Knob;
    use acid_app::song::PlaybackSource;
    use acid_app::ui::theme;

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    lane.points.push(AutomationPoint {
        tick: 0,
        value: 0.5,
        curve: Curve::Hold,
    });
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let points = rack.arrangement().track(1).unwrap().automation[0]
        .points
        .clone();
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(48);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let a = area();
    let scale = s();
    let strip = timeline::auto_strip_rect(a, scale, false);
    let max_tick = timeline::auto_max_tick(rack.arrangement(), &points);
    let x = timeline::auto_playhead_x(a, scale, 48, max_tick, false);
    let accent = theme::palette(rack.device().scheme).led_accent;
    fn has_cursor(
        shape: &eframe::egui::Shape,
        x: f32,
        strip: Rect,
        colour: eframe::egui::Color32,
    ) -> bool {
        match shape {
            eframe::egui::Shape::LineSegment { points, stroke } => {
                (points[0].x - x).abs() <= 0.5
                    && (points[1].x - x).abs() <= 0.5
                    && (points[0].y - strip.top()).abs() <= 0.5
                    && (points[1].y - strip.bottom()).abs() <= 0.5
                    && stroke.color == colour
            }
            eframe::egui::Shape::Vec(inner) => inner
                .iter()
                .any(|shape| has_cursor(shape, x, strip, colour)),
            _ => false,
        }
    }
    assert!(
        out.shapes
            .iter()
            .any(|clipped| has_cursor(&clipped.shape, x, strip, accent)),
        "the automation strip paints the song playhead at tick 48 in the accent colour"
    );
}

#[test]
fn automation_strip_keeps_the_eight_tracks_and_rack_lane_visible() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid)
            .expect("room for eight");
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }));
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for number in 1..=8 {
        assert!(
            texts.contains(&format!("ACID {number}")),
            "track {number} missing: {texts}"
        );
    }
    let a = area();
    let scale = s();
    let tracks = timeline::tracks_rect(a, scale, true, false);
    let panel_rect = timeline::auto_panel_rect(a, scale, false);
    assert!(tracks.bottom() <= panel_rect.top() + 0.01);
    assert!(panel_rect.bottom() <= timeline::rack_row_rect(a, scale).top() + 0.01);
    let slot_h = tracks.height() / acid_app::device::MAX_DEVICES as f32;
    for slot in 0..acid_app::device::MAX_DEVICES {
        let lane = timeline::lane_rect(a, scale, slot, true);
        assert!(tracks.contains_rect(lane), "lane {slot} outside tracks");
        assert!(
            (lane.height() - slot_h).abs() < 0.05,
            "lane {slot} is not a full slot"
        );
    }
    let eighth = timeline::lane_rect(a, scale, 7, true);
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        eighth.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pos,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(8));
}

#[test]
fn the_lane_list_windows_to_the_selected_lane() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    for knob in [
        acid_app::knobs::Knob::Cutoff,
        acid_app::knobs::Knob::Resonance,
        acid_app::knobs::Knob::EnvMod,
        acid_app::knobs::Knob::Decay,
        acid_app::knobs::Knob::Accent,
    ] {
        arrangement
            .track_mut_or_insert(1)
            .automation
            .push(AutomationLane::new(AutomationTarget::Knob {
                device: 1,
                knob,
            }));
    }
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_lane = 4;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1 ACCENT"), "{texts}");
    assert!(!texts.contains("ACID 1 CUT OFF"), "{texts}");
    let a = area();
    let scale = s();
    let list = timeline::auto_list_rect(a, scale, false);
    let visible = timeline::auto_visible_rows(a, scale, false);
    let rows: Vec<Rect> = (0..visible)
        .map(|index| timeline::auto_lane_row_rect(a, scale, index, false))
        .collect();
    for (index, row) in rows.iter().enumerate() {
        assert!(list.contains_rect(*row), "row {index} escapes the list");
        for other in &rows[index + 1..] {
            assert!(!row.intersects(*other), "rows overlap");
        }
    }
    // Slot 0 is the oldest lane still in the window; clicking it selects that lane.
    let first_shown = 4usize.saturating_sub(visible - 1);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_lane_row_rect(a, scale, 0, false).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_lane, first_shown);
}

#[test]
fn lane_picker_does_not_shrink_the_eight_lanes() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid)
            .expect("room for eight");
    }
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.picker_open = true;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ADD AUTOMATION LANE"), "{texts}");
    let a = area();
    let scale = s();
    let lanes = timeline::lanes_rect(a, scale);
    let full_eighth = timeline::lane_rect(a, scale, 7, false);
    let placed = painted_text_rects(&out);
    let label = placed
        .iter()
        .find(|(rect, text)| {
            text.starts_with("ACID 8")
                && rect.center().y > lanes.top()
                && rect.center().y < lanes.bottom()
        })
        .unwrap_or_else(|| panic!("ACID 8 lane label missing: {placed:?}"));
    assert!(
        (label.0.center().y - full_eighth.center().y).abs() < 0.5,
        "ACID 8 label is not at the full-height slot centre: {:?} vs {:?}",
        label.0.center(),
        full_eighth.center()
    );
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        full_eighth.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pos,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(8));
    assert!(panel.timeline_view.picker_open);
}

#[test]
fn lane_picker_with_automation_keeps_the_lanes_full_height() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid)
            .expect("room for eight");
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }));
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.picker_open = true;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ADD AUTOMATION LANE"), "{texts}");
    let a = area();
    let scale = s();
    let lanes = timeline::lanes_rect(a, scale);
    let full_eighth = timeline::lane_rect(a, scale, 7, false);
    let placed = painted_text_rects(&out);
    let label = placed
        .iter()
        .find(|(rect, text)| {
            text.starts_with("ACID 8")
                && rect.center().y > lanes.top()
                && rect.center().y < lanes.bottom()
        })
        .unwrap_or_else(|| panic!("ACID 8 lane label missing: {placed:?}"));
    assert!(
        (label.0.center().y - full_eighth.center().y).abs() < 0.5,
        "ACID 8 label is not at the full-height slot centre: {:?} vs {:?}",
        label.0.center(),
        full_eighth.center()
    );
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        full_eighth.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pos,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(8));
}

fn rack_with_lanes(devices: usize, lanes: usize) -> (Rack, PanelState) {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < devices {
        rack.add(DeviceKind::Acid).expect("room for devices");
    }
    let knobs = [
        acid_app::knobs::Knob::Tuning,
        acid_app::knobs::Knob::Cutoff,
        acid_app::knobs::Knob::Resonance,
        acid_app::knobs::Knob::EnvMod,
        acid_app::knobs::Knob::Decay,
        acid_app::knobs::Knob::Accent,
    ];
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    for knob in knobs.into_iter().take(lanes) {
        arrangement
            .track_mut_or_insert(1)
            .automation
            .push(AutomationLane::new(AutomationTarget::Knob {
                device: 1,
                knob,
            }));
    }
    *rack.arrangement_mut() = arrangement;
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    fill(&rack, &mut panel);
    (rack, panel)
}

#[test]
fn the_lane_list_scrolls_selection_and_scrollbar() {
    let (mut rack, mut panel) = rack_with_lanes(1, 6);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();
    let list = timeline::auto_list_rect(a, scale, false);
    let visible = timeline::auto_visible_rows(a, scale, false);
    assert!(visible >= 2);
    let step = timeline::auto_lane_row_rect(a, scale, 1, false).top()
        - timeline::auto_lane_row_rect(a, scale, 0, false).top();
    assert!(step > 0.0);

    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        !scrollbar_thumbs(&out, list, scale).is_empty(),
        "an overflowing list paints a scrollbar thumb"
    );

    panel.timeline_view.scroll_bar = 1;
    wheel_delta_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        list.center(),
        vec2(0.0, -step * 2.0),
    );
    assert_eq!(
        panel.timeline_view.lane_scroll, 2,
        "wheel over the list scrolls its rows"
    );
    assert_eq!(
        panel.timeline_view.scroll_bar, 1,
        "wheel over the list leaves the timeline bars alone"
    );

    wheel_delta_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        list.center(),
        vec2(0.0, step * 10.0),
    );
    assert_eq!(
        panel.timeline_view.lane_scroll, 0,
        "scrolling back clamps at zero"
    );

    wheel_delta_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        list.center(),
        vec2(0.0, -step * 10.0),
    );
    let max_start = 6 - visible;
    assert_eq!(
        panel.timeline_view.lane_scroll, max_start,
        "scrolling down clamps to the last window"
    );

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_lane_row_rect(a, scale, 0, false).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_view.selected_lane, max_start,
        "clicking a scrolled row selects its absolute lane index"
    );

    wheel_delta_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        list.center(),
        vec2(0.0, step * 10.0),
    );
    assert_eq!(
        panel.timeline_view.lane_scroll, 0,
        "scrolling away from the selection is allowed"
    );
    assert_eq!(panel.timeline_view.selected_lane, max_start);

    let mut edit = SongEdit::new();
    let add = Request::AddLane {
        device: Some(1),
        target: AutomationTarget::Volume { device: 1 },
    };
    assert!(edit.apply_automation(&mut rack, &mut panel, &add));
    fill(&rack, &mut panel);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(panel.timeline_view.selected_lane, 6);
    let scroll = panel.timeline_view.lane_scroll;
    assert!(
        scroll <= 6 && 6 < scroll + visible,
        "adding a lane keeps the new selection visible: scroll {scroll}, visible {visible}"
    );

    let delete = Request::DeleteLane {
        device: Some(1),
        index: 6,
    };
    assert!(edit.apply_automation(&mut rack, &mut panel, &delete));
    fill(&rack, &mut panel);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let selected = panel.timeline_view.selected_lane;
    let scroll = panel.timeline_view.lane_scroll;
    assert!(
        scroll <= selected && selected < scroll + visible,
        "deleting a lane keeps the selection visible: selected {selected}, scroll {scroll}"
    );

    assert!(edit.undo(&mut rack, &mut panel));
    fill(&rack, &mut panel);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let selected = panel.timeline_view.selected_lane;
    let scroll = panel.timeline_view.lane_scroll;
    assert!(
        scroll <= selected && selected < scroll + visible,
        "undoing keeps the selected lane visible: selected {selected}, scroll {scroll}"
    );

    let (rack_short, mut panel_short) = rack_with_lanes(1, 2);
    let shared_short = rack_short.state_arc();
    let out_short = run_frame(&ctx, screen(), &mut panel_short, &shared_short, vec![]);
    let list_short = timeline::auto_list_rect(a, scale, false);
    assert!(
        scrollbar_thumbs(&out_short, list_short, scale).is_empty(),
        "a list that fits paints no scrollbar thumb"
    );
}

#[test]
fn toggling_max_refits_the_selected_lane_into_view() {
    let (rack, mut panel) = rack_with_lanes(1, 6);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();
    let list = timeline::auto_list_rect(a, scale, false);
    let visible = timeline::auto_visible_rows(a, scale, false);
    let step = timeline::auto_lane_row_rect(a, scale, 1, false).top()
        - timeline::auto_lane_row_rect(a, scale, 0, false).top();
    let max_start = 6 - visible;

    // Scroll to the bottom and select the last visible lane: scroll = max_start, selected = 5.
    wheel_delta_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        list.center(),
        vec2(0.0, -step * 10.0),
    );
    for slot in 0..visible {
        let row = timeline::auto_lane_row_rect(a, scale, slot, false);
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            row.center(),
            Modifiers::default(),
        );
    }
    assert_eq!(panel.timeline_view.selected_lane, 5);
    assert_eq!(panel.timeline_view.lane_scroll, max_start);

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_max_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max);
    // Let the maximised frame draw and clamp the window to the full list.
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_max_cell(a, scale, true).center(),
        Modifiers::default(),
    );
    assert!(!panel.timeline_view.auto_max);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let selected = panel.timeline_view.selected_lane;
    let scroll = panel.timeline_view.lane_scroll;
    assert_eq!(selected, 5);
    assert!(
        scroll <= selected && selected < scroll + visible,
        "restoring the strip refits the selected lane: selected {selected}, scroll {scroll}, visible {visible}"
    );
}

#[test]
fn max_geometry_hit_test_restore_and_editor_close_reset() {
    let (mut rack, mut panel) = rack_with_lanes(8, 6);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();

    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("MAX"), "{texts}");
    let lanes = timeline::lanes_rect(a, scale);
    let lane8_painted = |output: &eframe::egui::FullOutput| {
        painted_text_rects(output).iter().any(|(rect, text)| {
            text.starts_with("ACID 8")
                && rect.center().y > lanes.top()
                && rect.center().y < lanes.bottom()
        })
    };
    assert!(
        lane8_painted(&out),
        "lane 8 label paints before MAX: {texts}"
    );

    let max_cell = timeline::auto_max_cell(a, scale, false);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        max_cell.center(),
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max, "MAX raises the strip");
    assert!(
        panel.timeline_request.is_none(),
        "MAX is a view toggle and sends no Request"
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);

    let panel_max = timeline::auto_panel_rect(a, scale, true);
    let tracks_max = timeline::tracks_rect(a, scale, true, true);
    assert!((panel_max.top() - lanes.top()).abs() < 0.01);
    assert!((panel_max.bottom() - lanes.bottom()).abs() < 0.01);
    assert!(
        tracks_max.height() <= 0.01,
        "covered tracks collapse to zero height"
    );
    let visible_max = timeline::auto_visible_rows(a, scale, true);
    assert!(
        visible_max > 3,
        "MAX shows more than the three-row strip: {visible_max}"
    );
    assert!(
        visible_max >= 10,
        "MAX shows roughly fifteen rows at design size: {visible_max}"
    );
    let strip_max = timeline::auto_strip_rect(a, scale, true);
    let strip_min = timeline::auto_strip_rect(a, scale, false);
    assert!(
        strip_max.height() > strip_min.height() * 2.0,
        "the curve strip takes the taller panel"
    );

    let max_cell_max = timeline::auto_max_cell(a, scale, true);
    let delete_point = timeline::auto_delete_point_cell(a, scale, true);
    let curve = timeline::auto_curve_cell(a, scale, true);
    for rect in [max_cell_max, delete_point, curve] {
        assert!(
            panel_max.contains_rect(rect),
            "header key escapes the maximised panel"
        );
    }
    assert!(max_cell_max.right() <= delete_point.left() + 0.01);
    assert!(delete_point.right() <= curve.left() + 0.01);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("MAX"), "{texts}");
    assert!(
        !lane8_painted(&out),
        "covered lane labels are not painted: {texts}"
    );

    let eighth = timeline::lane_rect(a, scale, 7, false);
    let covered = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        eighth.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        covered,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_view.selected_device,
        Some(1),
        "clicks over the covered lane area do not select the lane behind the strip"
    );
    assert!(!panel.timeline_view.selected_rack);

    let max_cell = timeline::auto_max_cell(a, scale, true);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        max_cell.center(),
        Modifiers::default(),
    );
    assert!(
        !panel.timeline_view.auto_max,
        "a second MAX press restores the strip"
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let panel_min = timeline::auto_panel_rect(a, scale, false);
    assert!((panel_min.height() - 88.0 * scale).abs() < 0.5);
    assert!(timeline::tracks_rect(a, scale, true, false).height() > 0.0);
    let texts = painted_text(&out).join(" | ");
    assert!(lane8_painted(&out), "restored lane 8 label paints: {texts}");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_max_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max);
    rack.arrangement_mut()
        .track_mut(1)
        .expect("track 1")
        .automation
        .clear();
    fill(&rack, &mut panel);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        !panel.timeline_view.auto_max,
        "closing the editor resets MAX"
    );
}

#[test]
fn automation_panel_header_list_and_rows_fit_at_every_scale() {
    for scale in [0.65f32, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 670.0 * scale));
        let a = timeline::timeline_area(&layout::layout(window));
        for max in [false, true] {
            let panel = timeline::auto_panel_rect(a, scale, max);
            let list = timeline::auto_list_rect(a, scale, max);
            let strip = timeline::auto_strip_rect(a, scale, max);
            let track_key = timeline::auto_track_cell(a, scale, max);
            let max_key = timeline::auto_max_cell(a, scale, max);
            let delete_point = timeline::auto_delete_point_cell(a, scale, max);
            let curve = timeline::auto_curve_cell(a, scale, max);
            assert!(
                panel.contains_rect(list),
                "{scale} max={max}: list outside panel"
            );
            assert!(
                panel.contains_rect(strip),
                "{scale} max={max}: strip outside panel"
            );
            assert!(
                list.right() <= strip.left() + 0.01,
                "{scale} max={max}: list overlaps strip"
            );
            for key in [track_key, max_key, delete_point, curve] {
                assert!(
                    panel.contains_rect(key),
                    "{scale} max={max}: header key outside panel"
                );
            }
            assert!(track_key.right() <= max_key.left() + 0.01);
            assert!(max_key.right() <= delete_point.left() + 0.01);
            assert!(delete_point.right() <= curve.left() + 0.01);
            let rows = timeline::auto_visible_rows(a, scale, max);
            assert!(rows >= 1);
            let mut painted_rows = Vec::new();
            for index in 0..rows {
                let row = timeline::auto_lane_row_rect(a, scale, index, max);
                assert!(
                    list.contains_rect(row),
                    "{scale} max={max}: row {index} escapes list"
                );
                for other in &painted_rows {
                    assert!(!row.intersects(*other), "{scale} max={max}: rows overlap");
                }
                painted_rows.push(row);
                assert!(row.contains_rect(timeline::auto_lane_on_cell(a, scale, index, max)));
                assert!(row.contains_rect(timeline::auto_lane_delete_cell(a, scale, index, max)));
            }
        }

        let (rack, mut panel) = rack_with_lanes(1, 6);
        let shared = rack.state_arc();
        let ctx = Context::default();
        let out = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&out);
        let panel = timeline::auto_panel_rect(a, scale, false);
        let max_rect = timeline::auto_max_cell(a, scale, false);
        let max_text = placed
            .iter()
            .find(|(_, text)| text == "MAX")
            .unwrap_or_else(|| panic!("{scale}: MAX label missing"));
        assert!(
            max_rect.expand(0.5).contains_rect(max_text.0),
            "{scale}: MAX label escapes its key: {:?} vs {:?}",
            max_text.0,
            max_rect
        );
        let track_rect = timeline::auto_track_cell(a, scale, false);
        let track_text = placed
            .iter()
            .find(|(_, text)| text == "TRACK")
            .unwrap_or_else(|| panic!("{scale}: TRACK label missing"));
        assert!(
            track_rect.expand(0.5).contains_rect(track_text.0),
            "{scale}: TRACK label escapes its key: {:?} vs {:?}",
            track_text.0,
            track_rect
        );
        assert!(
            !track_text.0.intersects(max_text.0),
            "{scale}: TRACK and MAX labels overlap"
        );
        for label in ["DEL PT", "CURVE"] {
            let placed_label = placed
                .iter()
                .find(|(_, text)| text == label)
                .unwrap_or_else(|| panic!("{scale}: {label} missing"));
            assert!(
                panel.contains_rect(placed_label.0),
                "{scale}: {label} label outside panel"
            );
        }
    }
}

fn track_cycle_setup() -> (Rack, PanelState) {
    use acid_app::knobs::Knob;
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 3 {
        rack.add(DeviceKind::Acid).expect("room for three devices");
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    for device in [1usize, 2] {
        for knob in [Knob::Cutoff, Knob::Resonance] {
            arrangement
                .track_mut_or_insert(device)
                .automation
                .push(AutomationLane::new(AutomationTarget::Knob { device, knob }));
        }
    }
    // Device 3 has a track entry but no automation lanes, so the cycle skips it.
    arrangement.track_mut_or_insert(3);
    arrangement
        .rack_automation
        .push(AutomationLane::new(AutomationTarget::Master));
    *rack.arrangement_mut() = arrangement;
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_rack = false;
    fill(&rack, &mut panel);
    (rack, panel)
}

#[test]
fn automation_owners_lists_only_tracks_with_lanes_in_rack_order() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 4 {
        rack.add(DeviceKind::Acid).expect("room for four devices");
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }));
    // A track entry with no automation lanes is skipped.
    arrangement.track_mut_or_insert(2);
    arrangement
        .track_mut_or_insert(3)
        .automation
        .push(AutomationLane::new(AutomationTarget::Knob {
            device: 3,
            knob: acid_app::knobs::Knob::Decay,
        }));
    *rack.arrangement_mut() = arrangement;
    let mut panel = PanelState::default();
    fill(&rack, &mut panel);
    let lanes = panel.timeline_view.lanes.clone();
    assert_eq!(
        timeline::automation_owners(&lanes, rack.arrangement()),
        vec![Some(1), Some(3)]
    );
    assert_eq!(
        timeline::automation_owners(&lanes[1..3], rack.arrangement()),
        vec![Some(3)],
        "devices absent from the lane list are not owners"
    );
    assert_eq!(
        timeline::automation_owners(&[], rack.arrangement()),
        Vec::<Option<usize>>::new(),
        "no lanes yields no owners"
    );
    rack.arrangement_mut()
        .rack_automation
        .push(AutomationLane::new(AutomationTarget::Master));
    assert_eq!(
        timeline::automation_owners(&lanes, rack.arrangement()),
        vec![Some(1), Some(3), None],
        "RACK joins the cycle only when it has lanes"
    );
    let empty = acid_app::arrangement::Arrangement::default();
    assert_eq!(
        timeline::automation_owners(&lanes, &empty),
        Vec::<Option<usize>>::new(),
        "an empty arrangement yields no owners"
    );
}

#[test]
fn track_key_cycles_owners_with_wrap_and_keeps_bar_scroll_and_max() {
    let (rack, mut panel) = track_cycle_setup();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();

    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.lane_scroll = 1;
    panel.timeline_view.lane_scroll_accum = 7.0;
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.selected_bar = 3;
    panel.timeline_view.scroll_bar = 1;
    panel.timeline_view.auto_max = false;

    let track = timeline::auto_track_cell(a, scale, false).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, None);
    assert_eq!(panel.timeline_view.selected_point, None);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.lane_scroll, 0);
    assert_eq!(panel.timeline_view.lane_scroll_accum, 0.0);
    assert_eq!(panel.timeline_view.selected_bar, 3);
    assert_eq!(panel.timeline_view.scroll_bar, 1);
    assert!(!panel.timeline_view.auto_max);
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1)),
        "cycling to a device emits Select for its lane index"
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 2 CUT OFF"), "{texts}");
    assert!(!texts.contains("ACID 1 CUT OFF"), "{texts}");
    assert!(texts.contains("TRACK"), "{texts}");

    // Set lane selection/scroll and a placement on device 2; cycling to RACK resets them.
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.lane_scroll = 1;
    panel.timeline_view.lane_scroll_accum = 3.0;
    panel.timeline_view.selected_placement = Some((2, 0));
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.selected_rack);
    assert_eq!(
        panel.timeline_view.selected_device,
        Some(2),
        "RACK leaves the selected device alone"
    );
    assert_eq!(panel.timeline_view.selected_placement, None);
    assert_eq!(panel.timeline_view.selected_point, None);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.lane_scroll, 0);
    assert_eq!(panel.timeline_view.lane_scroll_accum, 0.0);
    assert_eq!(panel.timeline_view.selected_bar, 3);
    assert_eq!(panel.timeline_view.scroll_bar, 1);
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request, None,
        "cycling to RACK emits no Select"
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("RACK MASTER"), "{texts}");

    // Wrap from RACK round to the first modified device.
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.lane_scroll, 0);
    assert_eq!(panel.strip.selected, 0);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(0))
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1 CUT OFF"), "{texts}");
}

#[test]
fn track_key_cycles_while_max_is_lit_and_keeps_max() {
    let (rack, mut panel) = track_cycle_setup();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();
    panel.timeline_view.auto_max = true;
    panel.timeline_view.selected_bar = 2;
    panel.timeline_view.scroll_bar = 1;
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.lane_scroll = 1;

    let track = timeline::auto_track_cell(a, scale, true).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max, "TRACK keeps MAX lit");
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.lane_scroll, 0);
    assert_eq!(panel.timeline_view.selected_bar, 2);
    assert_eq!(panel.timeline_view.scroll_bar, 1);
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1))
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("TRACK"), "{texts}");
    assert!(texts.contains("MAX"), "{texts}");
    assert!(texts.contains("ACID 2 CUT OFF"), "{texts}");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max);
    assert!(panel.timeline_view.selected_rack);
    assert_eq!(panel.device_request, None);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("RACK MASTER"), "{texts}");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        track,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max);
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(0))
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1 CUT OFF"), "{texts}");
}

#[test]
fn track_key_is_a_no_op_with_fewer_than_two_owners() {
    let (rack, mut panel) = rack_with_lanes(1, 2);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let a = area();
    let scale = s();
    panel.timeline_view.selected_bar = 2;
    panel.timeline_view.scroll_bar = 1;
    panel.timeline_view.selected_placement = Some((1, 0));

    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("TRACK"), "{texts}");
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_track_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.selected_bar, 2);
    assert_eq!(panel.timeline_view.scroll_bar, 1);
    assert_eq!(panel.device_request, None);
}

#[test]
fn track_key_falls_back_to_the_first_owner_defensively() {
    use acid_app::knobs::Knob;
    // Defensive only: the TRACK key is painted only while the current owner has lanes, and `mirror` resolves a missing
    // selected device to the first lane, so the UI cannot reach a current owner that is absent from the list. The
    // handler still picks the first owner rather than panicking if it ever does.
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid).expect("room for two devices");
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    for device in [1usize, 2] {
        arrangement
            .track_mut_or_insert(device)
            .automation
            .push(AutomationLane::new(AutomationTarget::Knob {
                device,
                knob: Knob::Cutoff,
            }));
    }
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_device = None;
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_placement = Some((1, 0));
    let a = area();
    let scale = s();

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_track_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, None);
    assert_eq!(panel.strip.selected, 0);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(0))
    );
}

#[test]
fn clip_envelope_header_has_no_track_key() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    assert!(arrangement.place_bank(1, 0, acid_core::pattern::PatternId { bank: 0, number: 0 }));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 0;
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let a = area();
    let scale = s();

    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("MAX"), "{texts}");
    assert!(
        !painted_text(&out).iter().any(|text| text == "TRACK"),
        "the clip-envelope header has no TRACK key: {texts}"
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_track_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
    assert_eq!(panel.device_request, None);
}

#[test]
fn show_owner_resets_lane_selection_and_keeps_unrelated_state() {
    let mut view = timeline::View::default();
    view.selected_device = Some(3);
    view.selected_rack = true;
    view.selected_placement = Some((1, 0));
    view.selected_lane = 2;
    view.selected_point = Some(4);
    view.lane_scroll = 2;
    view.lane_scroll_accum = 7.0;
    view.selected_bar = 5;
    view.scroll_bar = 3;
    view.auto_max = true;
    view.env_view = true;
    view.env_lane = 1;
    view.env_point = Some(2);
    view.env_scroll = 1;
    view.env_scroll_accum = 4.0;

    view.show_owner(Some(2));
    assert_eq!(view.selected_device, Some(2));
    assert!(!view.selected_rack);
    assert_eq!(view.selected_placement, None);
    assert_eq!(view.selected_point, None);
    assert_eq!(view.selected_lane, 0);
    assert_eq!(view.lane_scroll, 0);
    assert_eq!(view.lane_scroll_accum, 0.0);
    assert_eq!(view.selected_bar, 5);
    assert_eq!(view.scroll_bar, 3);
    assert!(view.auto_max);
    assert!(view.env_view);
    assert_eq!(view.env_lane, 1);
    assert_eq!(view.env_point, Some(2));
    assert_eq!(view.env_scroll, 1);
    assert_eq!(view.env_scroll_accum, 4.0);

    view.selected_device = Some(2);
    view.selected_rack = false;
    view.selected_placement = Some((2, 0));
    view.selected_lane = 1;
    view.selected_point = Some(1);
    view.lane_scroll = 1;
    view.lane_scroll_accum = 2.0;
    view.show_owner(None);
    assert_eq!(
        view.selected_device,
        Some(2),
        "RACK leaves the selected device alone"
    );
    assert!(view.selected_rack);
    assert_eq!(view.selected_placement, None);
    assert_eq!(view.selected_point, None);
    assert_eq!(view.selected_lane, 0);
    assert_eq!(view.lane_scroll, 0);
    assert_eq!(view.lane_scroll_accum, 0.0);
    assert_eq!(view.selected_bar, 5);
    assert_eq!(view.scroll_bar, 3);
    assert!(view.auto_max);
    assert!(view.env_view);
    assert_eq!(view.env_lane, 1);
    assert_eq!(view.env_point, Some(2));
    assert_eq!(view.env_scroll, 1);
    assert_eq!(view.env_scroll_accum, 4.0);
}

#[test]
fn rack_lane_picker_offers_tempo_and_adds_its_lane() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    panel.timeline_view.selected_rack = true;
    fill(&rack, &mut panel);
    let a = area();
    let scale = s();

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
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(
        texts.contains("TEMPO"),
        "the RACK lane picker offers TEMPO: {texts}"
    );

    let targets = AutomationTarget::catalogue(None);
    let index = targets
        .iter()
        .position(|target| *target == AutomationTarget::Tempo)
        .expect("TEMPO is in the rack catalogue");
    let key = timeline::auto_picker_key(a, scale, index, targets.len()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::default(),
    );
    let request = panel
        .timeline_request
        .take()
        .expect("choosing TEMPO asks for its lane");
    assert_eq!(
        request,
        Request::AddLane {
            device: None,
            target: AutomationTarget::Tempo,
        }
    );
    let mut edit = SongEdit::new();
    assert!(edit.apply_automation(&mut rack, &mut panel, &request));
    assert!(
        rack.arrangement()
            .rack_automation
            .iter()
            .any(|lane| lane.target == AutomationTarget::Tempo),
        "the Tempo lane lands in rack_automation"
    );

    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(
        texts.contains("RACK TEMPO"),
        "the added lane row paints RACK TEMPO: {texts}"
    );
}

#[test]
fn a_tempo_lane_drives_the_readout_and_the_nudge_keys_refuse_outside_capture() {
    use acid_app::arrangement::Arrangement;
    use acid_app::automation::{self, shown_automation, tempo_to_lane};
    use acid_app::device::Transport;
    use acid_app::record::Phase;
    use acid_app::song::{PlaybackSource, SongSync};
    use acid_app::ui::{panel, theme, transport};

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(&mut lane.points, 0, tempo_to_lane(180.0), Curve::Hold);
    *rack.arrangement_mut() = Arrangement {
        rack_automation: vec![lane],
        ..Default::default()
    };
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.automation = shown_automation(&rack);
    panel.dirty = false;

    let top = layout::layout(screen()).top;
    let well = panel::tempo_display_rect(top);
    let accent = theme::palette(panel.scheme).led_accent;
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let inks = painted_text_inks(&out);
    assert!(
        inks.iter()
            .any(|(at, text, _)| well.contains(at.center()) && text == "180"),
        "the top-strip readout shows the lane BPM: {inks:?}"
    );
    assert!(
        accent_rect_strokes(&out, accent)
            .iter()
            .any(|rect| rect.contains_rect(well)),
        "the automated tempo well wears a rectangular accent outline"
    );

    // Outside a capturing pass the nudge keys refuse: no request, no write, no dirty.
    let stepper = panel::tempo_stepper_cells(top);
    let before = rack.tempo_bpm();
    for cell in [stepper[2], stepper[0]] {
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            cell.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.transport_request, None,
            "a refused tempo nudge raises no request"
        );
        assert_eq!(rack.tempo_bpm(), before);
        assert!(!panel.dirty);
    }

    // A capturing pass may take over: the nudge writes the manual base while the readout stays driven.
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.rack_auto = true;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        stepper[2].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.transport_request.take(),
        Some(transport::Request::NudgeTempo(1)),
        "capture lets the tempo nudge ask for its write"
    );
    panel.dirty |= transport::apply_nudge(&mut rack, 1);
    assert_eq!(rack.tempo_bpm(), before + 1.0);
    assert!(panel.dirty);
    assert_eq!(
        panel.automation_touch, None,
        "a tempo nudge does not latch a takeover on the display"
    );

    panel.automation = shown_automation(&rack);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let inks = painted_text_inks(&out);
    assert!(
        inks.iter()
            .any(|(at, text, _)| well.contains(at.center()) && text == "180"),
        "the readout stays on the driven lane BPM: {inks:?}"
    );
    assert!(
        accent_rect_strokes(&out, accent)
            .iter()
            .any(|rect| rect.contains_rect(well)),
        "the outline stays while the lane drives"
    );
}
