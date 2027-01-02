//! The SONG timeline face: its switch, geometry, painting, click requests and the `apply` contract.

use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipRef, Placement};
use acid_app::automation::{self, AutomationLane, AutomationTarget, Curve};
use acid_app::device::{DeviceKind, Rack};
use acid_app::persist::SavedState;
use acid_app::song::{PlaybackSource, SongSync};
use acid_app::song_edit::SongEdit;
use acid_app::state::SharedState;
use acid_app::ui::bottom_row;
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use acid_app::ui::{PanelState, draw_panel};
use acid_core::pattern::PatternId;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, Rect, vec2};

mod common;
use common::design_screen as screen;
use common::*;

fn s() -> f32 {
    layout::scale(screen())
}

fn area() -> Rect {
    timeline::timeline_area(&layout::layout(screen()))
}

fn id(bank: u8, number: u8) -> PatternId {
    PatternId { bank, number }
}

fn rack_with_lanes() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 2,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack
}

fn open_timeline(rack: &Rack, panel: &mut PanelState) {
    panel.timeline = true;
    timeline::mirror(rack, &mut panel.timeline_view);
}

fn frame_events(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> eframe::egui::FullOutput {
    run_frame(ctx, screen(), panel, shared, events)
}

fn press_button(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    }
}

fn drag_from_to(ctx: &Context, panel: &mut PanelState, shared: &SharedState, from: Pos2, to: Pos2) {
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(from)],
    ));
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![press_button(from, true)],
    ));
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(to)],
    ));
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(to), press_button(to, false)],
    ));
}

#[test]
fn timeline_geometry_fits_its_area_and_controls_do_not_overlap() {
    for scale in [0.65f32, 1.0, 1.6] {
        let area = timeline::timeline_area(&layout::layout(Rect::from_min_size(
            Pos2::ZERO,
            vec2(980.0 * scale, 670.0 * scale),
        )));
        let header = timeline::header_rect(area, scale);
        let ruler = timeline::ruler_rect(area, scale);
        let lanes = timeline::lanes_rect(area, scale);
        let rack = timeline::rack_row_rect(area, scale);
        let band = timeline::band_rect(area, scale);
        for rect in [header, ruler, lanes, rack, band] {
            assert!(
                area.contains_rect(rect),
                "{scale}: {rect:?} inside {area:?}"
            );
        }
        assert!(header.bottom() <= ruler.top() + 0.01);
        assert!(ruler.bottom() <= lanes.top() + 0.01);
        assert!(lanes.bottom() <= rack.top() + 0.01);
        assert!(rack.bottom() <= band.top() + 0.01);
        assert!((band.height() - 32.0 * scale).abs() < 0.05);
        assert!(lanes.intersect(rack).height() <= 0.01);
        assert!(rack.intersect(band).height() <= 0.01);
        // fixed eight slots, equal height, inside lanes, none overlapping rack
        let first = timeline::lane_rect(area, scale, 0, false);
        let eighth = timeline::lane_rect(area, scale, 7, false);
        assert!((first.height() - lanes.height() / 8.0).abs() < 0.05);
        assert!(eighth.bottom() <= lanes.bottom() + 0.05);
        assert!(eighth.intersect(rack).height() <= 0.01);

        let source = timeline::source_cell(area, scale);
        let loop_rect = timeline::loop_cell(area, scale);
        let readout = timeline::bar_readout(area, scale);
        for rect in [source, loop_rect, readout] {
            assert!(
                header.contains_rect(rect),
                "{scale}: header control outside"
            );
        }
        assert!(source.right() <= loop_rect.left() + 0.01);
        assert!(loop_rect.right() <= readout.left() + 0.01);

        let place = timeline::place_cell(area, scale);
        let delete = timeline::delete_cell(area, scale);
        for rect in [place, delete] {
            assert!(band.contains_rect(rect), "{scale}: band key outside");
        }
        assert!(place.right() <= delete.left() + 0.01);

        let mut previous_bottom = lanes.top();
        for index in 0..8 {
            let lane = timeline::lane_rect(area, scale, index, false);
            assert!(lanes.contains_rect(lane), "{scale}: lane {index} outside");
            assert!((lane.top() - previous_bottom).abs() < 0.01);
            previous_bottom = lane.bottom();
        }
        assert!((previous_bottom - lanes.bottom()).abs() < 0.5);

        let placement = Placement {
            start_bar: 1,
            bars: 2,
            clip: ClipRef::Bank(id(0, 0)),
        };
        let clip = timeline::clip_rect(area, scale, &placement, 0);
        assert!((clip.width() - 2.0 * timeline::bar_width(scale)).abs() < 0.01);
        assert!(clip.left() >= timeline::run_left(area, scale) - 0.01);
        let bar = timeline::bar_rect(area, scale, 1, 0);
        assert!((bar.left() - clip.left()).abs() < 0.01);
    }
}

#[test]
fn eight_devices_paint_and_select_their_eight_lanes() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(DeviceKind::Acid).expect("room for eight");
    }
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for number in 1..=8 {
        assert!(
            texts.contains(&format!("ACID {number}")),
            "track {number} missing: {texts}"
        );
    }
    let a = area();
    let scale = s();
    let rack_row = timeline::rack_row_rect(a, scale);
    let eighth = timeline::lane_rect(a, scale, 7, false);
    assert!(
        eighth.bottom() <= rack_row.top() + 0.01,
        "lane 8 is covered by the rack lane"
    );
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
fn fewer_than_eight_devices_show_only_their_lanes_and_ignore_other_slots() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid).expect("room for two");
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1"), "{texts}");
    assert!(texts.contains("ACID 2"), "{texts}");
    assert!(!texts.contains("ACID 3"), "{texts}");
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(2);
    let a = area();
    let scale = s();
    let sixth = timeline::lane_rect(a, scale, 5, false);
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        sixth.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pos,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
}

#[test]
fn the_song_switch_is_on_every_face_and_opens_the_timeline_face() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let l = layout::layout(screen());
    let song = bottom_row::cell(l.actions, bottom_row::Action::Song).center();
    let mix = bottom_row::cell(l.actions, bottom_row::Action::Mix).center();

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song,
        Modifiers::default(),
    );
    assert!(panel.timeline, "clicking SONG opens the timeline");
    assert!(!panel.mixer && !panel.roll, "other faces close");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        mix,
        Modifiers::default(),
    );
    assert!(panel.mixer, "MIX opens the mixer");
    assert!(!panel.timeline, "and closes the timeline");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song,
        Modifiers::default(),
    );
    assert!(panel.timeline);
    assert!(!panel.mixer);
}

#[test]
fn the_face_paints_the_ruler_lanes_clips_and_controls() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for needle in [
        "PATTERN",
        "LOOP",
        "FOLLOW",
        "BAR 01/3",
        "0:00 / 0:05",
        "ACID 1 A1",
        "A1",
        "A2 x2",
        "DELETE",
        "PLACE",
    ] {
        assert!(texts.contains(needle), "missing {needle:?} in {texts}");
    }
    assert!(
        texts.contains('1') && texts.contains('2'),
        "ruler bar numbers are drawn"
    );
}

#[test]
fn a_tempo_lane_curves_the_elapsed_and_total_clock() {
    let mut rack = rack_with_lanes();
    rack.set_tempo_bpm(120.0);
    rack.song_runtime().publish_playhead(96);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let texts = painted_text(&frame_events(&ctx, &mut panel, &shared, vec![])).join(" | ");
    assert!(
        texts.contains("0:02 / 0:06"),
        "no tempo lane keeps the manual 120 BPM clock: {texts}"
    );

    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(240.0),
        Curve::Hold,
    );
    rack.arrangement_mut().rack_automation.push(lane);
    open_timeline(&rack, &mut panel);
    let texts = painted_text(&frame_events(&ctx, &mut panel, &shared, vec![])).join(" | ");
    assert!(
        texts.contains("0:01 / 0:03"),
        "a 240 BPM tempo lane curves elapsed and total: {texts}"
    );
}

#[test]
fn clicking_the_ruler_seeks_and_the_source_and_loop_keys_ask_to_change() {
    let mut rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let ruler = timeline::ruler_rect(a, scale);

    let target = Pos2::new(
        timeline::bar_x(a, scale, 2, 0) + timeline::bar_width(scale) * 0.5,
        ruler.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        target,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Seek(2 * 96)),
        "a ruler click seeks to bar 2"
    );
    assert_eq!(panel.timeline_view.selected_bar, 2);

    let source = timeline::source_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        source,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetSource(PlaybackSource::Song))
    );
    assert!(timeline::apply(
        &mut rack,
        &mut panel,
        Request::SetSource(PlaybackSource::Song)
    ));
    timeline::mirror(&rack, &mut panel.timeline_view);
    assert_eq!(rack.song_runtime().source(), PlaybackSource::Song);
    assert!(
        !rack.transport().is_playing(),
        "changing source stops the transport"
    );

    let loop_key = timeline::loop_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        loop_key,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_request.take(), Some(Request::ToggleLoop));
    assert!(timeline::apply(&mut rack, &mut panel, Request::ToggleLoop));
    assert!(rack.arrangement().loop_on);
}

#[test]
fn dragging_a_loop_marker_sets_the_loop_range() {
    let mut rack = rack_with_lanes();
    rack.arrangement_mut().loop_in = 0;
    rack.arrangement_mut().loop_out = 4;
    rack.arrangement_mut().loop_on = true;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let ruler = timeline::ruler_rect(a, scale);
    let from = Pos2::new(timeline::bar_x(a, scale, 0, 0), ruler.center().y);
    let to = Pos2::new(timeline::bar_x(a, scale, 2, 0) + 1.0, ruler.center().y);
    drag_from_to(&ctx, &mut panel, &shared, from, to);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetLoop { start: 2, end: 4 })
    );
    assert!(timeline::apply(
        &mut rack,
        &mut panel,
        Request::SetLoop { start: 2, end: 4 }
    ));
    assert_eq!(
        (rack.arrangement().loop_in, rack.arrangement().loop_out),
        (2, 4)
    );
}

#[test]
fn loop_handles_are_visible_and_grabbed_inside_their_width() {
    let mut rack = rack_with_lanes();
    rack.arrangement_mut().loop_in = 0;
    rack.arrangement_mut().loop_out = 4;
    rack.arrangement_mut().loop_on = false;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let handle = timeline::loop_handle_rect(a, scale, 0, 0);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    fn has_handle(shape: &eframe::egui::Shape, rect: Rect) -> bool {
        match shape {
            eframe::egui::Shape::Rect(shape) => {
                (shape.rect.min - rect.min).length() < 0.01
                    && (shape.rect.max - rect.max).length() < 0.01
            }
            eframe::egui::Shape::Vec(inner) => inner.iter().any(|shape| has_handle(shape, rect)),
            _ => false,
        }
    }
    assert!(
        out.shapes
            .iter()
            .any(|clipped| has_handle(&clipped.shape, handle)),
        "the handle is painted even with LOOP off"
    );
    // Grab just inside the handle's right edge to prove the handle's full width is a grab zone.
    let ruler = timeline::ruler_rect(a, scale);
    let from = Pos2::new(handle.right() - 1.0 * scale, ruler.center().y);
    let to = Pos2::new(timeline::bar_x(a, scale, 2, 0), ruler.center().y);
    drag_from_to(&ctx, &mut panel, &shared, from, to);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetLoop { start: 2, end: 4 })
    );
}

#[test]
fn loop_handle_drags_keep_end_after_start_on_a_short_region() {
    let mut rack = rack_with_lanes();
    rack.arrangement_mut().loop_in = 1;
    rack.arrangement_mut().loop_out = 2;
    rack.arrangement_mut().loop_on = true;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let ruler = timeline::ruler_rect(a, scale);
    let end = Pos2::new(timeline::bar_x(a, scale, 2, 0), ruler.center().y);
    let to = Pos2::new(timeline::bar_x(a, scale, 4, 0), ruler.center().y);
    drag_from_to(&ctx, &mut panel, &shared, end, to);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetLoop { start: 1, end: 4 })
    );
    assert!(timeline::apply(
        &mut rack,
        &mut panel,
        Request::SetLoop { start: 1, end: 4 }
    ));
    timeline::mirror(&rack, &mut panel.timeline_view);
    let start = Pos2::new(timeline::bar_x(a, scale, 1, 0), ruler.center().y);
    drag_from_to(&ctx, &mut panel, &shared, start, to);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetLoop { start: 3, end: 4 }),
        "the start handle clamps to one bar before the end"
    );
}

#[test]
fn clips_select_place_move_resize_and_delete_through_the_face() {
    let mut rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let lanes = timeline::lanes_rect(a, scale);
    let lane = timeline::lane_rect(a, scale, 0, false);

    // Click the clip at bar 0 to select it.
    let clip = timeline::clip_rect(
        a,
        scale,
        &rack.arrangement().track(1).unwrap().placements[0],
        0,
    );
    let inside = Pos2::new(clip.left() + 12.0 * scale, lane.center().y);
    assert!(lanes.contains(inside));
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        inside,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));

    // DELETE the selected clip.
    let delete = timeline::delete_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        delete,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Delete {
            device: 1,
            index: 0
        })
    );
    let mut edit = SongEdit::default();
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Delete {
            device: 1,
            index: 0
        }
    ));
    assert_eq!(rack.arrangement().track(1).unwrap().placements.len(), 1);

    // Select bar 3 and PLACE the current bank pattern there.
    timeline::mirror(&rack, &mut panel.timeline_view);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 3;
    let place = timeline::place_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        place,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Place { device: 1, bar: 3 })
    );
    assert!(edit.apply_clip(&mut rack, &mut panel, &Request::Place { device: 1, bar: 3 }));
    assert!(rack.arrangement().placement_at(1, 3).is_some());

    // Drag the bar-3 clip one bar right, then drag its right edge to repeat it.
    timeline::mirror(&rack, &mut panel.timeline_view);
    let placement = *rack
        .arrangement()
        .placement_at(1, 3)
        .map(|(_, p)| p)
        .unwrap();
    let clip = timeline::clip_rect(a, scale, &placement, 0);
    let start = Pos2::new(clip.left() + 10.0 * scale, lane.center().y);
    let end = Pos2::new(start.x + timeline::bar_width(scale), start.y);
    drag_from_to(&ctx, &mut panel, &shared, start, end);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Move {
            device: 1,
            index: 1,
            to_bar: 4
        })
    );
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Move {
            device: 1,
            index: 1,
            to_bar: 4
        }
    ));
    timeline::mirror(&rack, &mut panel.timeline_view);
    let placement = *rack
        .arrangement()
        .placement_at(1, 4)
        .map(|(_, p)| p)
        .unwrap();
    let clip = timeline::clip_rect(a, scale, &placement, 0);
    let right_edge = Pos2::new(clip.right() - 3.0 * scale, lane.center().y);
    let stretched = Pos2::new(right_edge.x + timeline::bar_width(scale), right_edge.y);
    drag_from_to(&ctx, &mut panel, &shared, right_edge, stretched);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Resize {
            device: 1,
            index: 1,
            bars: 2
        })
    );
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Resize {
            device: 1,
            index: 1,
            bars: 2
        }
    ));
    assert_eq!(rack.arrangement().track(1).unwrap().placements[1].bars, 2);
}

#[test]
fn delete_key_removes_the_selected_clip_from_the_timeline() {
    let mut rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let lanes = timeline::lanes_rect(a, scale);
    let lane = timeline::lane_rect(a, scale, 0, false);
    let clip = timeline::clip_rect(
        a,
        scale,
        &rack.arrangement().track(1).unwrap().placements[0],
        0,
    );
    let inside = Pos2::new(clip.left() + 12.0 * scale, lane.center().y);
    assert!(lanes.contains(inside));
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        inside,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));

    let mut events = vec![key_press(eframe::egui::Key::Delete, Modifiers::default())];
    let presses = acid_app::ui::dispatch::take_presses_at(
        &mut events,
        DeviceKind::Acid,
        false,
        panel.timeline,
        false,
        false,
    );
    assert_eq!(
        presses.len(),
        1,
        "Delete is claimed while the timeline is open"
    );
    assert!(events.is_empty(), "Delete is taken from the frame");
    let mut bank = acid_core::bank::PatternBank::factory();
    let handled = acid_app::ui::dispatch::handle(presses[0], &mut panel, &shared, &mut bank);
    assert_eq!(handled, acid_app::ui::dispatch::Handled::Face);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::Delete {
            device: 1,
            index: 0
        })
    );
    let mut edit = SongEdit::default();
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Delete {
            device: 1,
            index: 0
        }
    ));
    assert!(rack.arrangement().placement_at(1, 0).is_none());
}

#[test]
fn a_refused_request_leaves_the_arrangement_and_dirty_untouched() {
    let mut rack = rack_with_lanes();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.dirty = false;
    let before = rack.arrangement().clone();
    let mut edit = SongEdit::default();
    assert!(!edit.apply_clip(&mut rack, &mut panel, &Request::Place { device: 1, bar: 0 }));
    assert!(!edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Move {
            device: 1,
            index: 0,
            to_bar: 2
        }
    ));
    assert!(!edit.apply_clip(
        &mut rack,
        &mut panel,
        &Request::Delete {
            device: 1,
            index: 9
        }
    ));
    assert_eq!(rack.arrangement(), &before);
    assert!(!panel.dirty);
}

#[test]
fn mirroring_keeps_the_panels_selection_and_scroll() {
    let mut rack = rack_with_lanes();
    let mut panel = PanelState::default();
    timeline::mirror(&rack, &mut panel.timeline_view);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 3;
    panel.timeline_view.scroll_bar = 2;
    panel.timeline_view.selected_placement = Some((1, 0));
    rack.arrangement_mut().place_bank(1, 5, id(0, 2));
    timeline::mirror(&rack, &mut panel.timeline_view);
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert_eq!(panel.timeline_view.selected_bar, 3);
    assert_eq!(panel.timeline_view.scroll_bar, 2);
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
    assert!(panel.timeline_view.arrangement.placement_at(1, 5).is_some());
}

fn wheel_at_point(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    delta: eframe::egui::Vec2,
) {
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    ));
    drop(frame_events(
        ctx,
        panel,
        shared,
        vec![Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta,
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::default(),
        }],
    ));
    // egui smooths a point wheel over several frames; let the whole delta arrive before asserting.
    for _ in 0..30 {
        drop(frame_events(ctx, panel, shared, Vec::new()));
    }
}

#[test]
fn timeline_wheel_scrolls_bars_on_both_axes_and_accumulates_small_steps() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let lane = timeline::lane_rect(a, scale, 0, false);
    let clip = timeline::clip_rect(
        a,
        scale,
        &rack.arrangement().track(1).unwrap().placements[0],
        0,
    );
    let over_clip = Pos2::new(clip.left() + 12.0 * scale, lane.center().y);
    let step = timeline::bar_width(scale);

    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(0.0, -step * 2.0));
    assert_eq!(
        panel.timeline_view.scroll_bar, 2,
        "a vertical wheel over a clip scrolls the bars"
    );
    timeline::mirror(&rack, &mut panel.timeline_view);
    assert_eq!(
        panel.timeline_view.scroll_bar, 2,
        "the frame's mirror refresh does not snap the user's scroll back to the selected bar"
    );

    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.scroll_accum = 0.0;
    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(-step * 1.1, 0.0));
    assert_eq!(
        panel.timeline_view.scroll_bar, 1,
        "a horizontal wheel or trackpad delta scrolls the bars"
    );

    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.scroll_accum = 0.0;
    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(-step * 0.3, 0.0));
    assert_eq!(
        panel.timeline_view.scroll_bar, 0,
        "a sub-half-bar smooth delta is carried rather than lost"
    );
    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(-step * 0.3, 0.0));
    assert_eq!(panel.timeline_view.scroll_bar, 1);

    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.scroll_accum = 0.0;
    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(0.0, step * 4.0));
    assert_eq!(
        panel.timeline_view.scroll_bar, 0,
        "scrolling back clamps at zero"
    );

    panel.settings_open = true;
    wheel_at_point(&ctx, &mut panel, &shared, over_clip, vec2(0.0, -step * 2.0));
    assert_eq!(
        panel.timeline_view.scroll_bar, 0,
        "an open card leaves the timeline behind it still"
    );
}

#[test]
fn timeline_tips_exist_and_are_ascii() {
    use acid_app::ui::tips::Control;
    for control in [
        Control::Timeline,
        Control::TimelineSource,
        Control::TimelineLoop,
        Control::TimelineSeek,
        Control::TimelineClip,
        Control::TimelineDelete,
        Control::TimelinePlace,
    ] {
        let tip = control.tip();
        assert!(!tip.title.is_empty() && tip.title.is_ascii(), "{control:?}");
        assert!(!tip.what.is_empty() && tip.what.is_ascii(), "{control:?}");
    }
}

#[test]
fn opening_the_timeline_keeps_roll_and_mixer_closed_and_switches_do_not_dirty() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        roll: true,
        mixer: true,
        ..PanelState::default()
    };
    let l = layout::layout(screen());
    let song = bottom_row::cell(l.actions, bottom_row::Action::Song).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song,
        Modifiers::default(),
    );
    assert!(panel.timeline);
    assert!(!panel.roll && !panel.mixer);
    assert!(!panel.dirty, "opening a face is not an edit");
    let _ = (draw_panel, Arc::new(0));
}

#[test]
fn all_header_keys_fit_without_overlap_at_every_scale() {
    for scale in [0.65f32, 1.0, 1.6] {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 406.0 * scale));
        let header = timeline::header_rect(area, scale);
        let mut keys = vec![
            ("source", timeline::source_cell(area, scale)),
            ("loop", timeline::loop_cell(area, scale)),
            ("readout", timeline::bar_readout(area, scale)),
            ("edit", timeline::edit_cell(area, scale)),
            ("follow", timeline::follow_cell(area, scale)),
            ("undo_rec", timeline::undo_rec_cell(area, scale)),
            ("mode", timeline::mode_cell(area, scale)),
            ("clip", timeline::clip_cell(area, scale)),
            ("song", timeline::song_cell(area, scale)),
            ("snap", timeline::snap_cell(area, scale)),
            ("touch", timeline::touch_cell(area, scale)),
            ("lane", timeline::lane_cell(area, scale)),
            ("env", timeline::env_cell(area, scale)),
        ];
        for (name, rect) in &keys {
            assert!(
                header.contains_rect(*rect),
                "{scale}: {name} outside header: {rect:?} vs {header:?}"
            );
        }
        keys.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        for pair in keys.windows(2) {
            assert!(
                pair[0].1.right() <= pair[1].1.left() + 0.01,
                "{scale}: {} overlaps {}: {:?} vs {:?}",
                pair[0].0,
                pair[1].0,
                pair[0].1,
                pair[1].1
            );
        }
    }
}

#[test]
fn follow_pages_the_bar_window_when_the_playhead_leaves_it() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.source = PlaybackSource::Song;
    panel.timeline_view.playing = true;
    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.playhead_tick = 20 * 96;
    assert!(panel.timeline_view.follow, "FOLLOW defaults on");
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.timeline_view.scroll_bar, 19,
        "the view pages to put the playhead one bar in"
    );
    panel.timeline_view.follow = false;
    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.playhead_tick = 20 * 96;
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.timeline_view.scroll_bar, 0,
        "FOLLOW off does not scroll"
    );
    panel.timeline_view.follow = true;
    panel.timeline_view.scroll_bar = 20;
    panel.timeline_view.playhead_tick = 0;
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.timeline_view.scroll_bar, 0,
        "wrapping to bar 0 scrolls back to show it"
    );
    panel.timeline_view.scroll_bar = 20;
    panel.timeline_view.playhead_tick = 2 * 96;
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.timeline_view.scroll_bar, 1,
        "a loop return to bar 2 pages to one bar in"
    );
}

#[test]
fn the_follow_key_and_ctrl_f_toggle_follow() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let at = timeline::follow_cell(area(), s()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::default(),
    );
    assert!(!panel.timeline_view.follow, "the FOLLOW key toggles it");
    assert_eq!(
        acid_app::ui::shortcuts::shortcut_for(eframe::egui::Key::F, false, true),
        Some(acid_app::ui::shortcuts::Shortcut::TimelineFollow)
    );
    panel.timeline = true;
    let mut bank = acid_core::bank::PatternBank::factory();
    let handled = acid_app::ui::dispatch::handle(
        acid_app::ui::dispatch::KeyPress {
            key: eframe::egui::Key::F,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        handled,
        acid_app::ui::dispatch::Handled::Shortcut(
            acid_app::ui::shortcuts::Shortcut::TimelineFollow
        )
    );
    assert!(panel.timeline_view.follow, "Ctrl+F toggles it back");
}

#[test]
fn clicking_a_second_lane_selects_it_and_the_ruler_keeps_it() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let mut arrangement = rack.arrangement().clone();
    arrangement.place_bank(2, 0, id(0, 0));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    assert_eq!(panel.timeline_view.lanes.len(), 2);
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let empty_bar = Pos2::new(
        timeline::bar_x(a, scale, 3, 0) + timeline::bar_width(scale) * 0.5,
        lane2.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        empty_bar,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert_eq!(panel.timeline_view.selected_bar, 3);
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1)),
        "clicking a lane asks the rack to select that device"
    );

    let ruler = timeline::ruler_rect(a, scale);
    let bar_one = Pos2::new(
        timeline::bar_x(a, scale, 1, 0) + timeline::bar_width(scale) * 0.5,
        ruler.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        bar_one,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_bar, 1);
    assert_eq!(
        panel.timeline_view.selected_device,
        Some(2),
        "a ruler click keeps the selected lane"
    );
}

#[test]
fn clicking_a_lane_bar_area_on_the_same_device_keeps_lane_selection_and_clears_placement() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_rack = true;
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.lane_scroll = 1;
    panel.timeline_view.lane_scroll_accum = 3.0;
    panel.timeline_view.env_lane = 1;
    panel.timeline_view.env_point = Some(0);
    panel.timeline_view.env_scroll = 1;
    let a = area();
    let scale = s();
    let lane = timeline::lane_rect(a, scale, 0, false);
    let at = Pos2::new(
        timeline::bar_x(a, scale, 4, 0) + timeline::bar_width(scale) * 0.5,
        lane.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    assert!(
        !panel.timeline_view.selected_rack,
        "a lane click leaves RACK"
    );
    assert_eq!(
        panel.timeline_view.selected_placement, None,
        "a lane click still clears the clip placement"
    );
    assert_eq!(panel.timeline_view.selected_lane, 1);
    assert_eq!(panel.timeline_view.selected_point, Some(0));
    assert_eq!(panel.timeline_view.lane_scroll, 1);
    assert_eq!(panel.timeline_view.lane_scroll_accum, 3.0);
    assert_eq!(panel.timeline_view.env_lane, 1);
    assert_eq!(panel.timeline_view.env_point, Some(0));
    assert_eq!(panel.timeline_view.env_scroll, 1);
    assert_eq!(panel.timeline_view.selected_bar, 4);
    assert_eq!(panel.strip.selected, 0);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(0))
    );
}

#[test]
fn clicking_a_lane_on_a_new_device_resets_the_envelope_selection_and_scroll() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let mut arrangement = rack.arrangement().clone();
    arrangement.place_bank(2, 0, id(0, 0));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.lane_scroll = 1;
    panel.timeline_view.env_lane = 1;
    panel.timeline_view.env_point = Some(0);
    panel.timeline_view.env_scroll = 1;
    panel.timeline_view.env_scroll_accum = 2.0;
    let a = area();
    let scale = s();
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let at = Pos2::new(
        timeline::bar_x(a, scale, 3, 0) + timeline::bar_width(scale) * 0.5,
        lane2.center().y,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, None);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.selected_point, None);
    assert_eq!(panel.timeline_view.lane_scroll, 0);
    assert_eq!(panel.timeline_view.env_lane, 0);
    assert_eq!(panel.timeline_view.env_point, None);
    assert_eq!(panel.timeline_view.env_scroll, 0);
    assert_eq!(panel.timeline_view.env_scroll_accum, 0.0);
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1))
    );
}

#[test]
fn rack_row_and_rack_auto_clicks_keep_the_clip_placement_and_lane_scroll() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.lane_scroll = 1;
    let a = area();
    let scale = s();
    let rack_row = timeline::rack_row_rect(a, scale);
    let row_click = Pos2::new(rack_row.right() - 4.0 * scale, rack_row.center().y);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        row_click,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.selected_point, None);
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
    assert_eq!(panel.timeline_view.lane_scroll, 1);

    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_lane = 1;
    panel.timeline_view.selected_point = Some(0);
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
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert_eq!(panel.timeline_view.selected_point, None);
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
    assert_eq!(panel.timeline_view.lane_scroll, 1);
}

#[test]
fn clicking_a_lane_name_chip_selects_that_lane_without_moving_the_bar() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let mut arrangement = rack.arrangement().clone();
    arrangement.place_bank(2, 0, id(0, 0));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.selected_bar = 4;
    panel.timeline_view.selected_rack = true;
    let a = area();
    let scale = s();
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let chip = Pos2::new(lane2.left() + 4.0 * scale, lane2.center().y);
    assert!(
        chip.x < timeline::lane_note_cell(lane2, scale).left() - 2.0 * scale,
        "the click lands on the name chip, left of the arm icons"
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        chip,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.timeline_view.selected_placement, None);
    assert_eq!(
        panel.timeline_view.selected_bar, 4,
        "a name-chip click leaves the bar where it was"
    );
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1)),
        "a name-chip click asks the rack to select that device"
    );
}

#[test]
fn clicking_a_lane_arm_cell_toggles_only_its_arm() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    assert_eq!(panel.timeline_view.selected_device, Some(1));
    let a = area();
    let scale = s();
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let auto = timeline::lane_auto_cell(lane2, scale);
    let note = timeline::lane_note_cell(lane2, scale);

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        auto.center(),
        Modifiers::default(),
    );
    assert!(panel.record.arms_for(2).auto);
    assert_eq!(
        panel.timeline_view.selected_device,
        Some(1),
        "the auto arm click does not select lane 2"
    );
    assert!(!panel.timeline_view.selected_rack);
    assert_eq!(panel.strip.selected, 0);
    assert_eq!(panel.device_request, None);

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        note.center(),
        Modifiers::default(),
    );
    assert!(panel.record.arms_for(2).note);
    assert!(panel.record.arms_for(2).auto);
    assert_eq!(
        panel.timeline_view.selected_device,
        Some(1),
        "the note arm click does not select lane 2"
    );
    assert_eq!(panel.device_request, None);
}

#[test]
fn select_device_clears_rack_and_only_resets_on_a_new_device() {
    let mut view = timeline::View::default();
    view.selected_device = Some(1);
    view.selected_rack = true;
    view.selected_placement = Some((1, 0));
    view.selected_lane = 2;
    view.selected_point = Some(4);
    view.lane_scroll = 2;
    view.lane_scroll_accum = 7.0;
    view.env_lane = 1;
    view.env_point = Some(3);
    view.env_scroll = 1;
    view.env_scroll_accum = 5.0;

    // Same device: RACK clears, placement, lane selection and envelope selection survive.
    view.select_device(1);
    assert_eq!(view.selected_device, Some(1));
    assert!(!view.selected_rack);
    assert_eq!(view.selected_placement, Some((1, 0)));
    assert_eq!(view.selected_lane, 2);
    assert_eq!(view.selected_point, Some(4));
    assert_eq!(view.lane_scroll, 2);
    assert_eq!(view.lane_scroll_accum, 7.0);
    assert_eq!(view.env_lane, 1);
    assert_eq!(view.env_point, Some(3));
    assert_eq!(view.env_scroll, 1);
    assert_eq!(view.env_scroll_accum, 5.0);

    // Different device: RACK clears with placement and the lane/envelope selection and scroll.
    view.select_device(2);
    assert_eq!(view.selected_device, Some(2));
    assert!(!view.selected_rack);
    assert_eq!(view.selected_placement, None);
    assert_eq!(view.selected_lane, 0);
    assert_eq!(view.selected_point, None);
    assert_eq!(view.lane_scroll, 0);
    assert_eq!(view.lane_scroll_accum, 0.0);
    assert_eq!(view.env_lane, 0);
    assert_eq!(view.env_point, None);
    assert_eq!(view.env_scroll, 0);
    assert_eq!(view.env_scroll_accum, 0.0);
}

#[test]
fn clicking_a_clip_selects_its_device_too() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let mut arrangement = rack.arrangement().clone();
    arrangement.place_bank(2, 1, id(0, 0));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.selected_rack = true;
    let a = area();
    let scale = s();
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let clip = timeline::clip_rect(
        a,
        scale,
        &rack.arrangement().track(2).unwrap().placements[0],
        0,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        Pos2::new(clip.left() + 10.0 * scale, lane2.center().y),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert!(
        !panel.timeline_view.selected_rack,
        "a clip click leaves the rack lane"
    );
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1)),
        "a clip click asks the rack to select the clip's device"
    );
}

#[test]
fn delete_in_env_view_is_consumed_when_no_envelope_point_is_selected() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.env_view = true;
    panel.timeline_view.selected_point = Some(0);
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.env_point = None;
    let mut bank = acid_core::bank::PatternBank::factory();
    let handled = acid_app::ui::dispatch::handle(
        acid_app::ui::dispatch::KeyPress {
            key: eframe::egui::Key::Delete,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, acid_app::ui::dispatch::Handled::Face);
    assert_eq!(panel.timeline_request, None);
}

#[test]
fn opening_roll_or_mix_closes_the_timeline_face() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a roll device");
    rack.select(poly);
    let mut panel = PanelState::default();
    panel.strip.selected = rack.selected();
    panel.strip.cells = rack
        .devices()
        .iter()
        .map(|device| acid_app::ui::strip::StripCell {
            name: device.name.clone(),
            kind: device.kind(),
            number: device.number,
            scheme: device.scheme,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    panel.timeline = true;
    acid_app::ui::actions::roll(&mut panel);
    assert!(panel.roll);
    assert!(!panel.timeline);
    acid_app::ui::actions::timeline(&mut panel);
    assert!(panel.timeline);
    assert!(!panel.roll);
    acid_app::ui::actions::mix(&mut panel);
    assert!(panel.mixer);
    assert!(!panel.timeline);
}

#[test]
fn lane_arm_icons_toggle_paint_shapes_and_are_learnable() {
    use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
    use acid_app::ui::learn::Step;
    use acid_app::ui::{panel, theme, transport};
    use eframe::egui::Shape;

    fn marks_in(shapes: &[Shape], rect: Rect) -> usize {
        fn visit(shape: &Shape, rect: Rect, count: &mut usize) {
            match shape {
                Shape::Vec(inner) => inner.iter().for_each(|shape| visit(shape, rect, count)),
                Shape::Circle(circle) if rect.contains(circle.center) => *count += 1,
                Shape::LineSegment { points, .. }
                    if points.iter().any(|point| rect.contains(*point)) =>
                {
                    *count += 1
                }
                Shape::Path(path) if path.points.iter().any(|point| rect.contains(*point)) => {
                    *count += 1
                }
                _ => {}
            }
        }
        let mut count = 0;
        for shape in shapes {
            visit(shape, rect, &mut count);
        }
        count
    }

    let mut rack = rack_with_lanes();
    rack.add(DeviceKind::Acid).unwrap();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel_state = PanelState::default();
    open_timeline(&rack, &mut panel_state);
    let a = area();
    let scale = s();
    let lane = timeline::lane_rect(a, scale, 0, false);
    let note = timeline::lane_note_cell(lane, scale);
    let auto = timeline::lane_auto_cell(lane, scale);
    let out = frame_events(&ctx, &mut panel_state, &shared, vec![]);
    for (cell, word) in [(note, "NOTE"), (auto, "AUTO")] {
        for (rect, text) in painted_text_rects(&out) {
            assert!(
                !(rect.intersects(cell) && text.contains(word)),
                "arm cell still prints {word:?}: {text:?} at {rect:?}"
            );
        }
    }
    let shapes: Vec<Shape> = out
        .shapes
        .into_iter()
        .map(|clipped| clipped.shape)
        .collect();
    assert!(
        marks_in(&shapes, note) >= 2,
        "the note arm icon is drawn with shapes"
    );
    assert!(
        marks_in(&shapes, auto) >= 2,
        "the automation arm icon is drawn with shapes"
    );

    click_in(
        &ctx,
        screen(),
        &mut panel_state,
        &shared,
        note.center(),
        Modifiers::default(),
    );
    assert!(panel_state.record.arms_for(1).note);
    assert!(!panel_state.record.arms_for(1).auto);
    click_in(
        &ctx,
        screen(),
        &mut panel_state,
        &shared,
        auto.center(),
        Modifiers::default(),
    );
    assert!(panel_state.record.arms_for(1).auto);

    // In LEARN choosing mode the icon starts listening for its lane's device and does not toggle.
    panel_state.record.arms.clear();
    panel_state.learn = Step::Choosing;
    let out = frame_events(&ctx, &mut panel_state, &shared, vec![]);
    for cell in [note, auto] {
        let key_scale = transport::key_scale(cell);
        let bounds = panel::learn_highlight_bounds(cell, key_scale);
        assert!(
            painted_strokes(&out).iter().any(|(rect, stroke)| {
                stroke.color == theme::BLACK.learn_target
                    && (rect.min - bounds.min).length() < 0.5
                    && (rect.width() - bounds.width()).abs() < 0.5
            }),
            "arm icon at {cell:?} wears its learn outline while choosing"
        );
    }
    click_in(
        &ctx,
        screen(),
        &mut panel_state,
        &shared,
        note.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel_state.learn,
        Step::Listening(PerformanceTarget::ArmNote {
            device: DeviceScope::Device(1)
        })
    );
    assert!(
        !panel_state.record.arms_for(1).note,
        "picking in learn does not toggle the arm"
    );
    panel_state.learn = Step::Choosing;
    click_in(
        &ctx,
        screen(),
        &mut panel_state,
        &shared,
        auto.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel_state.learn,
        Step::Listening(PerformanceTarget::ArmAuto {
            device: DeviceScope::Device(1)
        })
    );
    assert!(!panel_state.record.arms_for(1).auto);
}

#[test]
fn the_song_target_defaults_lit_and_recording_needs_no_target_arming() {
    use acid_app::device::Scheme;
    use acid_app::record::{Controller, Phase};
    use acid_app::ui::tape::TapeKey;
    use acid_app::ui::{panel, theme};

    let mut rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    assert!(panel.record.targets.song, "SONG defaults lit");
    assert!(!panel.record.targets.clip, "CLIP defaults unlit");
    open_timeline(&rack, &mut panel);
    let palette = theme::palette(Scheme::Black);
    let a = area();
    let scale = s();
    let song = timeline::song_cell(a, scale);
    let song_face = |out: &eframe::egui::FullOutput| {
        painted_rects(out)
            .into_iter()
            .rev()
            .find(|(rect, fill)| {
                *fill != eframe::egui::Color32::TRANSPARENT
                    && rect.contains(song.center())
                    && (rect.width() - song.width()).abs() < 0.01
                    && (rect.height() - song.height()).abs() < 0.01
            })
            .expect("SONG key face")
            .1
    };

    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        song_face(&out),
        palette.panel_raised,
        "SONG starts painted lit"
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song.center(),
        Modifiers::default(),
    );
    assert!(!panel.record.targets.song, "clicking SONG turns it off");
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(song_face(&out), palette.key_face, "SONG paints unlit off");
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song.center(),
        Modifiers::default(),
    );
    assert!(panel.record.targets.song, "clicking SONG turns it back on");

    // Leave both targets off before pressing RECORD.
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song.center(),
        Modifiers::default(),
    );
    assert!(!panel.record.targets.song);
    if panel.record.targets.clip {
        let clip = timeline::clip_cell(a, scale).center();
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            clip,
            Modifiers::default(),
        );
    }
    assert!(!panel.record.targets.clip);
    let l = layout::layout(screen());
    let cells = panel::tape_cells(l.top);
    let record_index = TapeKey::ALL
        .iter()
        .position(|key| *key == TapeKey::Record)
        .expect("RECORD is in the deck catalogue");
    let record = cells[record_index].center();
    panel.transport_request = None;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        record,
        Modifiers::default(),
    );
    assert_eq!(
        panel.transport_request.take(),
        Some(acid_app::ui::transport::Request::Record),
        "the deck RECORD key asks to record"
    );
    let mut controller = Controller::new();
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(panel.record.targets.song, "RECORD re-lights SONG");
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        song_face(&out),
        palette.panel_raised,
        "SONG paints lit after RECORD re-lights it"
    );
}

#[test]
fn lane_names_wear_their_own_device_theme() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.set_scheme(1, acid_app::device::Scheme::FestivalCitrus);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let a = area();
    let scale = s();
    let second_lane = timeline::lane_rect(a, scale, 1, false);
    let second_inks = painted_text_inks(&out);
    let (_, _, second_ink) = second_inks
        .iter()
        .find(|(rect, text, _)| text.starts_with("ACID 2") && second_lane.contains_rect(*rect))
        .expect("ACID 2 lane name painted");
    assert_eq!(
        *second_ink,
        acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).silkscreen_dim
    );
    let chip = Rect::from_min_max(
        second_lane.min,
        Pos2::new(
            timeline::lane_note_cell(second_lane, scale).left() - 2.0 * scale,
            second_lane.bottom(),
        ),
    );
    assert!(
        painted_rects(&out).iter().any(|(rect, fill)| {
            rect.contains(chip.center())
                && *fill
                    == acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).panel
        }),
        "lane 2 name chip does not wear its device's panel colour"
    );

    panel.timeline_view.selected_device = Some(2);
    timeline::mirror(&rack, &mut panel.timeline_view);
    panel.scheme = acid_app::device::Scheme::FestivalCitrus;
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let (_, _, selected_ink) = painted_text_inks(&out)
        .into_iter()
        .find(|(rect, text, _)| text.starts_with("ACID 2") && second_lane.contains_rect(*rect))
        .expect("selected ACID 2 lane name painted");
    assert_eq!(
        selected_ink,
        acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).silkscreen
    );
    let first_lane = timeline::lane_rect(a, scale, 0, false);
    let (_, _, first_ink) = painted_text_inks(&out)
        .into_iter()
        .find(|(rect, text, _)| text.starts_with("ACID 1") && first_lane.contains_rect(*rect))
        .expect("ACID 1 lane name painted");
    assert_eq!(
        first_ink,
        acid_app::ui::theme::palette(acid_app::device::Scheme::Black).silkscreen_dim
    );
    let first_chip = Rect::from_min_max(
        first_lane.min,
        Pos2::new(
            timeline::lane_note_cell(first_lane, scale).left() - 2.0 * scale,
            first_lane.bottom(),
        ),
    );
    assert!(
        painted_rects(&out).iter().any(|(rect, fill)| {
            (rect.min - first_chip.min).length() <= 0.01
                && (rect.max - first_chip.max).length() <= 0.01
                && *fill == acid_app::ui::theme::palette(acid_app::device::Scheme::Black).panel
        }),
        "selecting lane 2 repainted lane 1's name chip"
    );
}

#[test]
fn lane_arms_wear_their_own_device_theme() {
    use acid_app::device::Scheme;
    use acid_app::ui::theme;

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.set_scheme(1, Scheme::FestivalCitrus);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let a = area();
    let scale = s();
    for (index, scheme) in [(0, Scheme::Black), (1, Scheme::FestivalCitrus)] {
        let lane = timeline::lane_rect(a, scale, index, false);
        let palette = theme::palette(scheme);
        for (name, cell) in [
            ("note", timeline::lane_note_cell(lane, scale)),
            ("auto", timeline::lane_auto_cell(lane, scale)),
        ] {
            assert!(
                painted_rects(&out).iter().any(|(rect, fill)| {
                    rect.contains(cell.center()) && *fill == palette.key_face
                }),
                "lane {} {name} arm does not wear its device's key face",
                index + 1
            );
        }
    }
}

#[test]
fn the_bottom_view_key_names_the_other_view_and_shift_q_toggles() {
    use acid_app::ui::dispatch::{self, Handled, KeyPress};
    use acid_app::ui::shortcuts::Shortcut;
    use acid_core::bank::PatternBank;
    use eframe::egui::Key;

    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let mut bank = PatternBank::factory();
    let l = layout::layout(screen());
    let view = bottom_row::cell(l.actions, bottom_row::Action::Song);

    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    assert!(
        painted_text_rects(&out)
            .iter()
            .any(|(rect, text)| { text == "TIMELINE" && view.expand(1.0).contains_rect(*rect) }),
        "the bottom view key reads TIMELINE in the device view"
    );
    let seen = hover(&ctx, &mut panel, &shared, screen(), view.center());
    assert!(
        seen.iter()
            .any(|text| text.contains("Opens the timeline view") && text.contains("shift+Q")),
        "the view key's tooltip names what it opens and its key: {seen:?}"
    );

    let handled = dispatch::handle(
        KeyPress {
            key: Key::Q,
            shift: true,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, Handled::Shortcut(Shortcut::Timeline));
    assert!(panel.timeline, "Shift+Q opens the timeline view");

    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    assert!(
        painted_text_rects(&out)
            .iter()
            .any(|(rect, text)| { text == "DEVICE" && view.expand(1.0).contains_rect(*rect) }),
        "the bottom view key reads DEVICE in the timeline view"
    );
    let seen = hover(&ctx, &mut panel, &shared, screen(), view.center());
    assert!(
        seen.iter()
            .any(|text| text.contains("returns to the device view") && text.contains("shift+Q")),
        "the view key's tooltip names the return and its key: {seen:?}"
    );

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        view.center(),
        Modifiers::default(),
    );
    assert!(
        !panel.timeline,
        "clicking DEVICE returns to the device view"
    );

    panel.mapping_card.open = true;
    let handled = dispatch::handle(
        KeyPress {
            key: Key::Q,
            shift: true,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, Handled::Refused);
    assert!(!panel.timeline, "a card blocks the view toggle");
}

#[test]
fn timeline_control_ctrl_shortcuts_match_their_buttons() {
    use acid_app::automation::AutoMode;
    use acid_app::ui::dispatch::{self, Handled, KeyPress};
    use acid_app::ui::shortcuts::Shortcut;
    use acid_core::bank::PatternBank;
    use eframe::egui::{Key, Modifiers};

    fn press_timeline(
        panel: &mut PanelState,
        shared: &SharedState,
        key: Key,
        ctrl: bool,
    ) -> (Handled, Option<Request>) {
        let mut events = vec![key_press(
            key,
            Modifiers {
                ctrl,
                ..Modifiers::default()
            },
        )];
        let presses = dispatch::take_presses_at(
            &mut events,
            DeviceKind::Acid,
            false,
            panel.timeline,
            false,
            false,
        );
        assert_eq!(
            presses.len(),
            1,
            "{key:?} should be claimed in the timeline view"
        );
        assert!(events.is_empty(), "{key:?} is taken from the frame");
        let mut bank = PatternBank::factory();
        let handled = dispatch::handle(presses[0], panel, shared, &mut bank);
        (handled, panel.timeline_request.take())
    }

    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let _ = ctx;

    assert_eq!(
        press_timeline(&mut panel, &shared, Key::P, true),
        (
            Handled::Shortcut(Shortcut::TimelineSource),
            Some(Request::SetSource(PlaybackSource::Song))
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::L, true),
        (
            Handled::Shortcut(Shortcut::TimelineLoop),
            Some(Request::ToggleLoop)
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::I, true).0,
        Handled::Shortcut(Shortcut::RecordClip)
    );
    assert!(panel.record.targets.clip, "Ctrl+I toggles CLIP");
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::O, true).0,
        Handled::Shortcut(Shortcut::RecordSong)
    );
    assert!(!panel.record.targets.song, "Ctrl+O toggles SONG");
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::R, true).0,
        Handled::Shortcut(Shortcut::RecordMode)
    );
    assert_eq!(panel.record.mode, acid_app::record::RecordMode::Replace);

    panel.record.undo_available = true;
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::U, true),
        (
            Handled::Shortcut(Shortcut::UndoRecord),
            Some(Request::UndoRecord)
        )
    );

    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 1;
    panel.timeline_view.selected_placement = Some((1, 0));
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::E, true),
        (
            Handled::Shortcut(Shortcut::TimelineEdit),
            Some(Request::OpenBar { device: 1, bar: 1 })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::N, true),
        (
            Handled::Shortcut(Shortcut::TimelineSnap),
            Some(Request::SetSnap(false))
        )
    );
    assert!(!panel.record.snap);
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::H, true),
        (
            Handled::Shortcut(Shortcut::TimelineAutoMode),
            Some(Request::SetAutoMode(AutoMode::Latch))
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::A, true).0,
        Handled::Shortcut(Shortcut::TimelineLane)
    );
    assert!(panel.timeline_view.picker_open);
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::J, true),
        (
            Handled::Shortcut(Shortcut::TimelineClipEnv),
            Some(Request::SetClipEnvView(true))
        )
    );
    assert!(panel.timeline_view.env_view);
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::Z, true),
        (Handled::Face, Some(Request::UndoEdit))
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::T, true),
        (
            Handled::Shortcut(Shortcut::TimelineSplit),
            Some(Request::Split { device: 1, bar: 1 })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::D, true),
        (
            Handled::Shortcut(Shortcut::TimelineDuplicate),
            Some(Request::Duplicate {
                device: 1,
                index: 0
            })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::M, true),
        (
            Handled::Shortcut(Shortcut::TimelineMakeUnique),
            Some(Request::MakeUnique { device: 1, bar: 1 })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::K, true),
        (
            Handled::Shortcut(Shortcut::TimelineCapture),
            Some(Request::CapturePattern { device: 1, bar: 1 })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::G, true),
        (
            Handled::Shortcut(Shortcut::TimelinePlace),
            Some(Request::Place { device: 1, bar: 1 })
        )
    );
    assert_eq!(
        press_timeline(&mut panel, &shared, Key::B, true),
        (
            Handled::Shortcut(Shortcut::TimelineDelete),
            Some(Request::Delete {
                device: 1,
                index: 0
            })
        )
    );

    // Outside the timeline view the Ctrl chords belong to nothing else and are not claimed.
    let mut device_panel = PanelState::default();
    let mut events = vec![key_press(
        Key::P,
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    )];
    assert!(
        dispatch::take_presses_at(&mut events, DeviceKind::Acid, false, false, false, false)
            .is_empty(),
        "timeline chords are claimed only while the timeline view is open"
    );
    let mut bank = PatternBank::factory();
    assert_eq!(
        dispatch::handle(
            KeyPress {
                key: Key::N,
                shift: false,
                ctrl: true,
            },
            &mut device_panel,
            &shared,
            &mut bank
        ),
        Handled::Nothing
    );
}
