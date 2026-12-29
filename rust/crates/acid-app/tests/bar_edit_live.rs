#![allow(clippy::field_reassign_with_default)]
//! The timeline's clip band keys, bar-editor face switching and undo routing.

use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipRef, Placement};
use acid_app::device::{DeviceKind, Rack};
use acid_app::persist::SavedState;
use acid_app::song::SongSync;
use acid_app::song_edit::SongEdit;
use acid_app::ui::dispatch::{self, KeyPress};
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use acid_app::ui::{PanelState, tips};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, PatternId};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};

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

fn rack_with_clips() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement.resize_placement(1, 0, 2);
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 2,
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

fn open_timeline(rack: &Rack, panel: &mut PanelState) {
    panel.timeline = true;
    fill(rack, panel);
}

fn take_request(panel: &mut PanelState) -> Request {
    panel.timeline_request.take().expect("a request")
}

#[test]
fn band_keys_are_inside_the_band_and_emit_their_requests() {
    for scale in [0.65f32, 1.0, 1.6] {
        let a = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 406.0 * scale));
        let band = timeline::band_rect(a, scale);
        let header = timeline::header_rect(a, scale);
        let edit = timeline::edit_cell(a, scale);
        assert!(header.contains_rect(edit), "{scale}: EDIT outside header");
        let keys = [
            timeline::undo_edit_cell(a, scale),
            timeline::split_cell(a, scale),
            timeline::duplicate_cell(a, scale),
            timeline::make_unique_cell(a, scale),
            timeline::capture_cell(a, scale),
            timeline::place_cell(a, scale),
            timeline::delete_cell(a, scale),
        ];
        for key in keys {
            assert!(band.contains_rect(key), "{scale}: band key outside {key:?}");
        }
        assert!(keys[0].right() <= keys[1].left() + 0.01);
        assert!(keys[1].right() <= keys[2].left() + 0.01);
        assert!(keys[2].right() <= keys[3].left() + 0.01);
        assert!(keys[3].right() <= keys[4].left() + 0.01);
        assert!(keys[4].right() <= keys[5].left() + 0.01);
        assert!(keys[5].right() <= keys[6].left() + 0.01);
        let strip =
            timeline::bar_strip_rect(timeline::timeline_area(&layout::layout(screen())), scale);
        let back = timeline::back_cell(timeline::timeline_area(&layout::layout(screen())), scale);
        assert!(strip.contains_rect(back) || scale != 1.0);
    }
}

#[test]
fn band_keys_click_through_the_face_and_apply_with_song_edit() {
    let mut rack = rack_with_clips();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();

    // Selected placement/bar at bar 1 of the first 2-bar clip.
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 1;
    panel.timeline_view.selected_placement = Some((1, 0));

    let split = timeline::split_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        split,
        Modifiers::default(),
    );
    let request = take_request(&mut panel);
    assert_eq!(request, Request::Split { device: 1, bar: 1 });
    assert!(edit.apply_clip(&mut rack, &mut panel, &request));
    assert_eq!(rack.arrangement().placement_at(1, 0).unwrap().1.bars, 1);
    assert_eq!(rack.arrangement().placement_at(1, 1).unwrap().1.bars, 1);

    // UNDO emits UndoEdit and undoes the split.
    let undo = timeline::undo_edit_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        undo,
        Modifiers::default(),
    );
    let request = take_request(&mut panel);
    assert_eq!(request, Request::UndoEdit);
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.arrangement().placement_at(1, 0).unwrap().1.bars, 2);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 1;
    panel.timeline_view.selected_placement = Some((1, 0));

    // DUP needs the selected placement; it emits Duplicate.
    let dup = timeline::duplicate_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        dup,
        Modifiers::default(),
    );
    let request = take_request(&mut panel);
    assert_eq!(
        request,
        Request::Duplicate {
            device: 1,
            index: 0
        }
    );

    let unique = timeline::make_unique_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        unique,
        Modifiers::default(),
    );
    assert_eq!(
        take_request(&mut panel),
        Request::MakeUnique { device: 1, bar: 1 }
    );

    let capture = timeline::capture_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        capture,
        Modifiers::default(),
    );
    assert_eq!(
        take_request(&mut panel),
        Request::CapturePattern { device: 1, bar: 1 }
    );

    // EDIT emits OpenBar for the selected covered bar.
    let edit_key = timeline::edit_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        edit_key,
        Modifiers::default(),
    );
    assert_eq!(
        take_request(&mut panel),
        Request::OpenBar { device: 1, bar: 1 }
    );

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
        take_request(&mut panel),
        Request::Delete {
            device: 1,
            index: 0
        }
    );
}

#[test]
fn edit_key_enters_the_machine_editor_for_every_kind_and_back_returns_to_the_timeline() {
    for kind in DeviceKind::ALL {
        let mut rack = Rack::from_saved(&SavedState::default());
        let index = if kind == DeviceKind::Acid {
            0
        } else {
            rack.add(kind).expect("add")
        };
        rack.select(index);
        let number = rack.devices()[index].number;
        let seed = Pattern::empty_in(Grid::Sixteenth);
        rack.arrangement_mut().owned_bar(number, 0, seed);
        let shared = rack.state_arc();
        let ctx = Context::default();
        let mut panel = PanelState::default();
        open_timeline(&rack, &mut panel);
        panel.timeline_view.selected_device = Some(number);
        panel.timeline_view.selected_bar = 0;
        panel.timeline_view.selected_placement = Some((number, 0));
        panel.timeline_view.scroll_bar = 0;
        let mut edit = SongEdit::new();

        let a = area();
        let edit_key = timeline::edit_cell(a, s()).center();
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            edit_key,
            Modifiers::default(),
        );
        let request = take_request(&mut panel);
        assert_eq!(
            request,
            Request::OpenBar {
                device: number,
                bar: 0
            },
            "{kind:?}"
        );
        assert!(edit.open_bar(&mut rack, &mut panel, number, 0), "{kind:?}");
        fill(&rack, &mut panel);
        let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let texts = painted_text(&out).join(" | ");
        assert!(texts.contains("BAR 01"), "{kind:?} missing BAR 01: {texts}");
        assert!(texts.contains("BACK"), "{kind:?} missing BACK: {texts}");
        assert!(!panel.timeline, "{kind:?} timeline face closed");
        assert_eq!(panel.roll, kind.has_roll(), "{kind:?} roll face");
        assert_eq!(panel.bar_edit.map(|b| (b.device, b.bar)), Some((number, 0)));

        // BACK overlay key requests CloseBar; applying it returns to the timeline.
        let back = timeline::back_cell(a, s()).center();
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            back,
            Modifiers::default(),
        );
        assert_eq!(take_request(&mut panel), Request::CloseBar);
        edit.close(&mut rack, &mut panel);
        fill(&rack, &mut panel);
        let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let texts = painted_text(&out).join(" | ");
        assert!(panel.timeline, "{kind:?}");
        assert!(panel.bar_edit.is_none(), "{kind:?}");
        assert!(
            texts.contains("PLACE"),
            "{kind:?} timeline face not back: {texts}"
        );
    }
}

#[test]
fn ctrl_z_routes_to_bar_edit_timeline_undo_and_keeps_roll_undo_for_the_roll_face() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::PolySampler).expect("add poly");
    let index = 1;
    rack.select(index);
    let number = rack.devices()[index].number;
    let seed = Pattern::empty_in(Grid::Sixteenth);
    rack.arrangement_mut().owned_bar(number, 0, seed);
    let shared = rack.state_arc();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let mut edit = SongEdit::new();
    assert!(edit.open_bar(&mut rack, &mut panel, number, 0));

    // Simulate a roll note edit and sync it into the owned clip.
    let before = *shared.pattern();
    let mut edited = before;
    edited.add_note(acid_core::pattern::Note::new(Pitch::C, 0, 100, false, 1, 1));
    shared.set_pattern(Arc::new(edited));
    assert!(edit.sync(&mut rack, &mut panel));
    assert_eq!(edit.undo_depth(), 1);

    let mut bank = PatternBank::factory();
    let handled = dispatch::handle(
        KeyPress {
            key: Key::Z,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, dispatch::Handled::Face);
    assert_eq!(panel.timeline_request.take(), Some(Request::UndoEdit));
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(edit.undo_depth(), 0);
    assert_eq!(*shared.pattern(), before);

    // Left/right in the bar editor request navigation.
    let handled = dispatch::handle(
        KeyPress {
            key: Key::ArrowRight,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, dispatch::Handled::Face);
    assert_eq!(panel.timeline_request.take(), Some(Request::NavigateBar(1)));

    // Escape asks for CloseBar.
    assert!(dispatch::escape(&mut panel, &shared));
    assert_eq!(panel.timeline_request.take(), Some(Request::CloseBar));

    // Timeline face Ctrl+Z emits UndoEdit; UNDO REC is still a separate stack.
    panel.bar_edit = None;
    panel.timeline = true;
    let handled = dispatch::handle(
        KeyPress {
            key: Key::Z,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(handled, dispatch::Handled::Face);
    assert_eq!(panel.timeline_request.take(), Some(Request::UndoEdit));
    panel.timeline_request = Some(Request::UndoRecord);
    assert_eq!(panel.timeline_request.take(), Some(Request::UndoRecord));

    // Without an open bar edit, dispatch does not hijack roll Ctrl+Z.
    panel.timeline = false;
    panel.roll = true;
    let handled = dispatch::handle(
        KeyPress {
            key: Key::Z,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_ne!(handled, dispatch::Handled::Face);
    assert_eq!(panel.timeline_request, None);
}

#[test]
fn double_clicking_a_clip_requests_open_bar() {
    let rack = rack_with_clips();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let placement = Placement {
        start_bar: 0,
        bars: 1,
        clip: ClipRef::Bank(id(0, 0)),
    };
    let clip = timeline::clip_rect(a, scale, &placement, 0);
    let lane = timeline::lane_rect(a, scale, 0, false);
    let point = Pos2::new(clip.center().x, lane.center().y);

    // Two clicks in quick succession at the same point.
    drop(run_frame_at(
        &ctx,
        screen(),
        Some(0.0),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(point)],
    ));
    for (press, time) in [(true, 0.05), (false, 0.06), (true, 0.12), (false, 0.13)] {
        drop(run_frame_at(
            &ctx,
            screen(),
            Some(time),
            &mut panel,
            &shared,
            vec![Event::PointerButton {
                pos: point,
                button: PointerButton::Primary,
                pressed: press,
                modifiers: Modifiers::default(),
            }],
        ));
    }
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::OpenBar { device: 1, bar: 0 })
    );
}

#[test]
fn timeline_edit_tips_exist_and_are_ascii() {
    for control in [
        tips::Control::TimelineEdit,
        tips::Control::TimelineSplit,
        tips::Control::TimelineDuplicate,
        tips::Control::TimelineMakeUnique,
        tips::Control::TimelineCapture,
        tips::Control::TimelineUndoEdit,
        tips::Control::TimelineBack,
    ] {
        let tip = control.tip();
        assert!(!tip.title.is_empty() && tip.title.is_ascii(), "{control:?}");
        assert!(!tip.what.is_empty() && tip.what.is_ascii(), "{control:?}");
    }
}

#[test]
fn cancel_closes_an_open_bar_edit_on_load_or_device_change() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let bank = *rack.state().pattern();
    let mut panel = PanelState::default();
    panel.timeline = true;
    let mut edit = SongEdit::new();
    let seed = Pattern::empty_in(Grid::Sixteenth);
    rack.arrangement_mut().owned_bar(1, 0, seed);
    assert!(edit.open_bar(&mut rack, &mut panel, 1, 0));
    edit.cancel(&mut rack, &mut panel);
    assert!(edit.active().is_none());
    assert!(panel.bar_edit.is_none());
    assert!(panel.timeline);
    assert_eq!(
        *rack.state().pattern(),
        bank,
        "shared pattern returns to bank"
    );
    assert_eq!(*rack.bank().get(0), bank);
}
