//! The record controls on the timeline face and the deck.

use acid_app::device::Rack;
use acid_app::persist::SavedState;
use acid_app::record::{Phase, RecordMode};
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use acid_app::ui::transport;
use acid_app::ui::{PanelState, tips};
use eframe::egui::{Context, Modifiers, Pos2, Rect, vec2};

mod common;
use common::design_screen as screen;
use common::*;

fn scale() -> f32 {
    layout::scale(screen())
}

fn area() -> Rect {
    timeline::timeline_area(&layout::layout(screen()))
}

fn rack() -> Rack {
    Rack::from_saved(&SavedState::default())
}

fn open(rack: &Rack, panel: &mut PanelState) {
    panel.timeline = true;
    timeline::mirror(rack, &mut panel.timeline_view);
}

#[test]
fn record_controls_fit_the_header_and_lanes_at_every_scale() {
    for scale in [0.65f32, 1.0, 1.6] {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 406.0 * scale));
        let header = timeline::header_rect(area, scale);
        let source = timeline::source_cell(area, scale);
        let loop_rect = timeline::loop_cell(area, scale);
        let readout = timeline::bar_readout(area, scale);
        let clip = timeline::clip_cell(area, scale);
        let song = timeline::song_cell(area, scale);
        let mode = timeline::mode_cell(area, scale);
        let undo = timeline::undo_rec_cell(area, scale);
        for rect in [source, loop_rect, readout, song, clip, mode, undo] {
            assert!(
                header.contains_rect(rect),
                "{scale}: {rect:?} outside header"
            );
        }
        assert!(source.right() <= loop_rect.left() + 0.01);
        assert!(loop_rect.right() <= readout.left() + 0.01);
        assert!(readout.right() <= song.left() + 0.01);
        assert!(song.right() <= clip.left() + 0.01);
        assert!(clip.right() <= mode.left() + 0.01);
        assert!(mode.right() <= undo.left() + 0.01);

        let lanes = timeline::lanes_rect(area, scale);
        let lane = timeline::lane_rect(area, scale, 0, 4);
        let note = timeline::lane_note_cell(lane, scale);
        let auto = timeline::lane_auto_cell(lane, scale);
        for rect in [note, auto] {
            assert!(lanes.contains_rect(rect), "{scale}: arm key outside lanes");
            assert!(lane.contains_rect(rect), "{scale}: arm key outside lane");
        }
        assert!(note.right() <= auto.left() + 0.01);
        assert!(auto.right() <= timeline::run_left(area, scale) + 0.01);
    }
}

#[test]
fn clip_target_mode_undo_and_lane_arms_click_through_the_face() {
    let rack = rack();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open(&rack, &mut panel);
    assert!(panel.record.targets.song, "SONG starts lit");
    let a = area();
    let scale = scale();

    let clip = timeline::clip_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        clip,
        Modifiers::default(),
    );
    assert!(panel.record.targets.clip);

    let song = timeline::song_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song,
        Modifiers::default(),
    );
    assert!(!panel.record.targets.song);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        song,
        Modifiers::default(),
    );
    assert!(panel.record.targets.song);
    let mode = timeline::mode_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        mode,
        Modifiers::default(),
    );
    assert_eq!(panel.record.mode, RecordMode::Replace);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        mode,
        Modifiers::default(),
    );
    assert_eq!(panel.record.mode, RecordMode::Overdub);

    let undo = timeline::undo_rec_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        undo,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        None,
        "UNDO REC is disabled without a recorded pass"
    );
    panel.record.undo_available = true;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        undo,
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_request.take(), Some(Request::UndoRecord));

    let lane = timeline::lane_rect(a, scale, 0, panel.timeline_view.lanes.len().max(1));
    let note = timeline::lane_note_cell(lane, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        note,
        Modifiers::default(),
    );
    assert!(panel.record.arms_for(1).note);
    assert!(!panel.record.arms_for(1).auto);
    let auto = timeline::lane_auto_cell(lane, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        auto,
        Modifiers::default(),
    );
    assert!(panel.record.arms_for(1).auto);
}

#[test]
fn the_deck_record_key_and_r_shortcut_request_record() {
    let rack = rack();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    // Clicking the painted record key sets the transport request and no notice.
    let l = layout::layout(screen());
    let cells = acid_app::ui::panel::tape_cells(l.top);
    let record_index = acid_app::ui::tape::TapeKey::ALL
        .iter()
        .position(|key| *key == acid_app::ui::tape::TapeKey::Record)
        .expect("RECORD is in the deck catalogue");
    let record = cells[record_index].center();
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
        Some(transport::Request::Record)
    );
    assert!(panel.notice.is_none(), "a wired key prints no notice");

    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    // The R shortcut asks for the same request through the panel's key dispatch.
    use acid_app::ui::dispatch::{self, KeyPress};
    let mut bank = acid_core::bank::PatternBank::factory();
    let _ = dispatch::handle(
        KeyPress {
            key: eframe::egui::Key::R,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        panel.transport_request.take(),
        Some(transport::Request::Record)
    );
    let handled = dispatch::handle(
        KeyPress {
            key: eframe::egui::Key::Backspace,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        handled,
        dispatch::Handled::Shortcut(acid_app::ui::shortcuts::Shortcut::UndoRecord)
    );
}

#[test]
fn the_face_paints_clip_mode_undo_and_arm_controls() {
    let rack = rack();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for needle in ["CLIP", "SONG", "OVERDUB", "UNDO REC"] {
        assert!(texts.contains(needle), "missing {needle:?} in {texts}");
    }
}

#[test]
fn record_tips_exist_and_are_ascii() {
    for control in [
        tips::Control::TapeRecord,
        tips::Control::RecordClip,
        tips::Control::RecordSong,
        tips::Control::RecordMode,
        tips::Control::UndoRecord,
        tips::Control::RecordNoteArm,
        tips::Control::RecordAutoArm,
    ] {
        let tip = control.tip();
        assert!(!tip.title.is_empty() && tip.title.is_ascii(), "{control:?}");
        assert!(!tip.what.is_empty() && tip.what.is_ascii(), "{control:?}");
    }
    // The old "not wired" promise is gone from the deck's record tip, and the shortcuts advertise the new keys.
    assert!(!tips::Control::TapeRecord.tip().what.contains("Not wired"));
    assert_eq!(tips::Control::TapeRecord.tip().shortcut, Some("R / F9"));
    assert_eq!(
        tips::Control::RecordNoteArm.tip().shortcut,
        Some("Shift+F9")
    );
    assert_eq!(
        tips::Control::RecordAutoArm.tip().shortcut,
        Some("Ctrl+Shift+F9")
    );
}

#[test]
fn deck_record_and_bar_keys_enter_learn_instead_of_acting() {
    use acid_app::midi::performance::PerformanceTarget;
    use acid_app::ui::learn::Step;
    use acid_app::ui::tape::TapeKey;

    let rack = rack();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let cells = acid_app::ui::panel::tape_cells(layout::layout(screen()).top);
    let cell = |key: TapeKey| {
        cells[TapeKey::ALL
            .iter()
            .position(|candidate| *candidate == key)
            .expect("the catalogue is the index")]
    };
    for (key, expected) in [
        (TapeKey::Record, PerformanceTarget::Record),
        (TapeKey::Back, PerformanceTarget::BarBack),
        (TapeKey::Forward, PerformanceTarget::BarForward),
    ] {
        panel.learn = Step::Choosing;
        panel.transport_request = None;
        click_in(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            cell(key).center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(expected),
            "{key:?} teaches its transport target"
        );
        assert_eq!(
            panel.transport_request, None,
            "{key:?} only listens while learning"
        );
    }
}

#[test]
fn f9_chords_toggle_record_note_arm_and_auto_arm_with_no_device_latch() {
    use acid_app::ui::dispatch::{self, Handled, KeyPress};
    use acid_app::ui::shortcuts::Shortcut;
    use acid_app::ui::strip::StripCell;

    let rack = rack();
    let shared = rack.state_arc();
    let mut bank = acid_core::bank::PatternBank::factory();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let press = |panel: &mut PanelState, bank: &mut acid_core::bank::PatternBank, shift, ctrl| {
        dispatch::handle(
            KeyPress {
                key: eframe::egui::Key::F9,
                shift,
                ctrl,
            },
            panel,
            &shared,
            bank,
        )
    };

    assert_eq!(
        press(&mut panel, &mut bank, false, false),
        Handled::Shortcut(Shortcut::Record)
    );
    assert_eq!(
        panel.transport_request.take(),
        Some(transport::Request::Record)
    );

    assert_eq!(
        press(&mut panel, &mut bank, true, false),
        Handled::Shortcut(Shortcut::ArmNote)
    );
    assert!(panel.record.arms_for(1).note);
    assert!(!panel.record.arms_for(1).auto);
    let _ = press(&mut panel, &mut bank, true, false);
    assert!(!panel.record.arms_for(1).note);

    assert_eq!(
        press(&mut panel, &mut bank, true, true),
        Handled::Shortcut(Shortcut::ArmAuto)
    );
    assert!(panel.record.arms_for(1).auto);
    assert!(!panel.record.arms_for(1).note);

    // With no rack device on the panel there is nothing to arm, and no stale latch is left behind.
    panel.strip.cells.clear();
    panel.record.arms.clear();
    let _ = press(&mut panel, &mut bank, true, false);
    let _ = press(&mut panel, &mut bank, true, true);
    assert!(panel.record.arms.is_empty());
}

fn record_lamp_colour(
    output: &eframe::egui::FullOutput,
    rect: Rect,
) -> Option<eframe::egui::Color32> {
    fn walk(shape: &eframe::egui::Shape, rect: Rect, found: &mut Vec<eframe::egui::Color32>) {
        match shape {
            eframe::egui::Shape::Circle(circle)
                if rect.contains(circle.center) && circle.radius > 0.0 =>
            {
                found.push(circle.fill);
            }
            eframe::egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, rect, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, rect, &mut found);
    }
    found.last().copied()
}

#[test]
fn the_deck_record_lamp_lights_for_armed_and_recording_with_distinct_faces() {
    let rack = rack();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let l = layout::layout(screen());
    let cells = acid_app::ui::panel::tape_cells(l.top);
    let index = acid_app::ui::tape::TapeKey::ALL
        .iter()
        .position(|key| *key == acid_app::ui::tape::TapeKey::Record)
        .expect("RECORD is in the deck catalogue");
    let record_rect = cells[index];
    let mut colours = Vec::new();
    for phase in [Phase::Idle, Phase::Armed, Phase::Recording] {
        let mut panel = PanelState::default();
        panel.record.phase = phase;
        let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let colour = record_lamp_colour(&output, record_rect)
            .unwrap_or_else(|| panic!("{phase:?}: record symbol was not painted"));
        colours.push(colour);
    }
    assert_ne!(colours[0], colours[1], "armed differs from idle");
    assert_ne!(colours[1], colours[2], "recording differs from armed");
    assert_eq!(
        colours[1],
        acid_app::ui::theme::BLACK.led_accent,
        "armed is a dim lamp"
    );
    assert_eq!(
        colours[2],
        acid_app::ui::theme::BLACK.led_on,
        "recording is a solid lit lamp"
    );
    assert!(
        tips::Control::UndoRecord.tip().shortcut.is_some(),
        "UNDO REC advertises its Ctrl+Backspace shortcut"
    );
}
