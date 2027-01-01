use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipRef};
use acid_app::automation::{AutomationTarget, ClipEnvelope, Curve};
use acid_app::device::{DeviceKind, Rack};
use acid_app::knobs::Knob;
use acid_app::persist::SavedState;
use acid_app::song_edit::SongEdit;
use acid_app::ui::layout;
use acid_app::ui::timeline::{self, Request};
use acid_app::ui::{PanelState, tips};
use acid_core::pattern::{Grid, Pattern, PatternId};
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

fn env_setup() -> (Rack, PanelState, Context, SongEdit) {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement.owned_bar(1, 1, Pattern::empty_in(Grid::Sixteenth));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 0;
    panel.timeline_view.selected_placement = Some((1, 0));
    fill(&rack, &mut panel);
    (rack, panel, Context::default(), SongEdit::new())
}

fn drag_from_to(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &acid_app::state::SharedState,
    from: Pos2,
    to: Pos2,
) {
    for events in [
        vec![Event::PointerMoved(from)],
        vec![Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        }],
        vec![Event::PointerMoved(to)],
        vec![
            Event::PointerMoved(to),
            Event::PointerButton {
                pos: to,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            },
        ],
    ] {
        drop(run_frame(ctx, screen(), panel, shared, events));
    }
}

#[test]
fn envelope_geometry_and_tips() {
    for scale in [0.65f32, 1.0, 1.6] {
        let a = timeline::timeline_area(&layout::layout(Rect::from_min_size(
            Pos2::ZERO,
            vec2(980.0 * scale, 670.0 * scale),
        )));
        let header = timeline::header_rect(a, scale);
        let env = timeline::env_cell(a, scale);
        let lane = timeline::lane_cell(a, scale);
        assert!(header.contains_rect(env));
        assert!(env.right() <= lane.left() + 0.01);
        let panel = timeline::auto_panel_rect(a, scale, false);
        assert!(timeline::lanes_rect(a, scale).contains_rect(panel));
        assert!(panel.bottom() <= timeline::rack_row_rect(a, scale).top() + 0.01);
        assert!(panel.contains_rect(timeline::auto_strip_rect(a, scale, false)));
    }
    let tip = tips::Control::TimelineClipEnv.tip();
    assert!(!tip.title.is_empty() && tip.title.is_ascii());
    assert!(!tip.what.is_empty() && tip.what.is_ascii());
}

#[test]
fn env_view_edits_linked_and_owned_envelopes_with_undo() {
    let (mut rack, mut panel, ctx, mut edit) = env_setup();
    let shared = rack.state_arc();
    let a = area();
    let scale = s();

    let env_key = timeline::env_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        env_key,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.env_view);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetClipEnvView(true))
    );
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("CLIP ENVELOPE"), "{texts}");

    // Linked bar: add a Cutoff lane from the picker.
    let lane_key = timeline::lane_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        lane_key,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.env_picker_open);
    fill(&rack, &mut panel);
    let target = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    };
    let targets = AutomationTarget::catalogue(Some((1, DeviceKind::Acid)));
    let index = targets.iter().position(|t| *t == target).unwrap();
    let pick = timeline::auto_picker_key(a, scale, index, targets.len()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pick,
        Modifiers::default(),
    );
    assert!(
        !panel.timeline_view.env_picker_open,
        "choosing a target closes the picker"
    );
    let request = panel.timeline_request.take().unwrap();
    assert_eq!(
        request,
        Request::AddClipLane {
            device: 1,
            bar: 0,
            target
        }
    );
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    assert_eq!(rack.device().clip_envelopes(0).len(), 1);
    assert_eq!(rack.device().clip_envelopes(0)[0].points.len(), 0);

    // Clicking the strip adds a snapped point; click at tick 50 snaps to 48.
    fill(&rack, &mut panel);
    let click_pos = timeline::auto_strip_pos(a, scale, 50, 96, 0.5, false);
    run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(click_pos)],
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        click_pos,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    match request {
        Request::AddClipPoint {
            device,
            bar,
            lane,
            tick,
            ..
        } => {
            assert_eq!((device, bar, lane), (1, 0, 0));
            assert_eq!(tick, 48, "SNAP rounds to the pattern's cell grid");
        }
        other => panic!("expected AddClipPoint, got {other:?}"),
    }
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    let point = rack.device().clip_envelopes(0)[0].points[0];
    assert_eq!(point.tick, 48);
    assert_eq!(point.curve, Curve::Linear);

    // Curve cycles LINEAR -> SMOOTH.
    fill(&rack, &mut panel);
    let curve = timeline::auto_curve_cell(a, scale, false).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        curve,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    assert!(matches!(request, Request::CycleClipCurve { point: 0, .. }));
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    assert_eq!(
        rack.device().clip_envelopes(0)[0].points[0].curve,
        Curve::Smooth
    );

    // Drag the point to tick 24 / value 0.25.
    let from = timeline::auto_strip_pos(a, scale, 48, 96, 0.5, false);
    let to = timeline::auto_strip_pos(a, scale, 24, 96, 0.25, false);
    drag_from_to(&ctx, &mut panel, &shared, from, to);
    let request = panel.timeline_request.take().unwrap();
    match request {
        Request::MoveClipPoint {
            device,
            bar,
            lane,
            point,
            ..
        } => assert_eq!((device, bar, lane, point), (1, 0, 0, 0)),
        other => panic!("expected MoveClipPoint, got {other:?}"),
    }
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    let moved = rack.device().clip_envelopes(0)[0].points[0];
    assert_eq!(moved.tick, 24);
    assert!((moved.value - 0.25).abs() < 0.02);

    // DEL PT deletes and undo restores it.
    fill(&rack, &mut panel);
    let del = timeline::auto_delete_point_cell(a, scale, false).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        del,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    assert!(matches!(request, Request::DeleteClipPoint { point: 0, .. }));
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    assert!(rack.device().clip_envelopes(0)[0].points.is_empty());
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.device().clip_envelopes(0)[0].points[0].tick, 24);
    assert_eq!(
        rack.device().clip_envelopes(0)[0].points[0].curve,
        Curve::Smooth
    );

    // Owned bar: its own envelope is edited, not the bank slot.
    panel.timeline_view.selected_bar = 1;
    panel.timeline_view.selected_placement = None;
    fill(&rack, &mut panel);
    let lane_key = timeline::lane_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        lane_key,
        Modifiers::default(),
    );
    assert!(panel.timeline_view.env_picker_open);
    fill(&rack, &mut panel);
    let target = AutomationTarget::Volume { device: 1 };
    let index = targets.iter().position(|t| *t == target).unwrap();
    let pick = timeline::auto_picker_key(a, scale, index, targets.len()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pick,
        Modifiers::default(),
    );
    assert!(
        !panel.timeline_view.env_picker_open,
        "choosing a target closes the picker"
    );
    let request = panel.timeline_request.take().unwrap();
    assert_eq!(
        request,
        Request::AddClipLane {
            device: 1,
            bar: 1,
            target
        }
    );
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    let ClipRef::Owned(clip) = rack.arrangement().clip_ref_at(1, 1).unwrap() else {
        panic!("owned clip expected");
    };
    assert_eq!(
        rack.arrangement()
            .track(1)
            .unwrap()
            .clips
            .iter()
            .find(|c| c.id == clip)
            .unwrap()
            .envelopes
            .len(),
        1
    );
    assert_eq!(
        rack.device().clip_envelopes(0).len(),
        1,
        "linked slot untouched"
    );
    assert!(edit.undo(&mut rack, &mut panel));
    assert!(
        rack.arrangement()
            .track(1)
            .unwrap()
            .clips
            .iter()
            .find(|c| c.id == clip)
            .unwrap()
            .envelopes
            .is_empty()
    );

    // Delete lane button on the face requests DeleteClipLane.
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    fill(&rack, &mut panel);
    let del_lane = timeline::auto_lane_delete_cell(a, scale, 0, false).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        del_lane,
        Modifiers::default(),
    );
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::DeleteClipLane {
            device: 1,
            bar: 1,
            index: 0
        })
    );
}

#[test]
fn the_clip_envelope_strip_marks_the_local_bar_playhead() {
    use acid_app::automation::AutomationPoint;
    use acid_app::song::PlaybackSource;
    use acid_app::ui::theme;

    let (mut rack, mut panel, ctx, _edit) = env_setup();
    let mut envelope = ClipEnvelope::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    envelope.points.push(AutomationPoint {
        tick: 0,
        value: 0.5,
        curve: Curve::Hold,
    });
    rack.device_mut().set_clip_envelopes(0, vec![envelope]);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(24);
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let shared = rack.state_arc();
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let a = area();
    let scale = s();
    let strip = timeline::auto_strip_rect(a, scale, false);
    let x = timeline::auto_playhead_x(a, scale, 24, 96, false);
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
        "the clip-envelope strip marks the local-bar playhead at tick 24"
    );
}

#[test]
fn snap_off_allows_any_tick() {
    let (mut rack, mut panel, ctx, mut edit) = env_setup();
    let shared = rack.state_arc();
    let a = area();
    let scale = s();
    let env_key = timeline::env_cell(a, scale).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        env_key,
        Modifiers::default(),
    );
    panel.timeline_request = None;
    let lane_key = timeline::lane_cell(a, scale).center();
    fill(&rack, &mut panel);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        lane_key,
        Modifiers::default(),
    );
    fill(&rack, &mut panel);
    let target = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    };
    let targets = AutomationTarget::catalogue(Some((1, DeviceKind::Acid)));
    let index = targets.iter().position(|t| *t == target).unwrap();
    let pick = timeline::auto_picker_key(a, scale, index, targets.len()).center();
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        pick,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    assert!(edit.apply_clip_envelope(&mut rack, &mut panel, &request));
    // SNAP is on by default; turn it off.
    let snap = timeline::snap_cell(a, scale).center();
    fill(&rack, &mut panel);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        snap,
        Modifiers::default(),
    );
    assert!(!panel.record.snap);
    panel.timeline_request = None;
    fill(&rack, &mut panel);
    let click_pos = timeline::auto_strip_pos(a, scale, 50, 96, 0.5, false);
    run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(click_pos)],
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        click_pos,
        Modifiers::default(),
    );
    let request = panel.timeline_request.take().unwrap();
    match request {
        Request::AddClipPoint { tick, .. } => assert_eq!(tick, 50),
        other => panic!("expected AddClipPoint, got {other:?}"),
    }
}

#[test]
fn env_view_keeps_tracks_painted_and_does_not_open_without_a_clip() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid)
            .expect("room for eight");
    }
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement.owned_bar(1, 1, Pattern::empty_in(Grid::Sixteenth));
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
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("CLIP ENVELOPE"), "{texts}");
    for number in 1..=8 {
        assert!(
            texts.contains(&format!("ACID {number}")),
            "track {number} missing: {texts}"
        );
    }
    panel.timeline_view.selected_bar = 20;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(!texts.contains("CLIP ENVELOPE"), "{texts}");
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

#[test]
fn env_picker_card_paints_the_clip_envelope_title() {
    let (mut rack, mut panel, ctx, _edit) = env_setup();
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid)
            .expect("room for eight");
    }
    let shared = rack.state_arc();
    panel.timeline_view.env_view = true;
    panel.timeline_view.env_picker_open = true;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out);
    let joined = texts.join(" | ");
    assert!(joined.contains("ACID 1 CLIP ENVELOPE"), "{joined}");
    let titles = texts
        .iter()
        .filter(|text| text.contains("CLIP ENVELOPE"))
        .count();
    assert_eq!(
        titles, 1,
        "CLIP ENVELOPE painted {titles} times; the strip panel must not paint under the card: {joined}"
    );
    let a = area();
    let scale = s();
    let lanes = timeline::lanes_rect(a, scale);
    let positions = painted_text_positions(&out);
    assert!(
        positions
            .iter()
            .any(|(text, pos)| text.contains("CLIP ENVELOPE") && pos.y < lanes.center().y),
        "CLIP ENVELOPE title is not in the picker card header: {positions:?}"
    );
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
}

#[test]
fn the_clip_envelope_list_windows_to_the_selected_lane() {
    let (mut rack, mut panel, ctx, _edit) = env_setup();
    let envelopes: Vec<ClipEnvelope> = [
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff,
        },
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::Resonance,
        },
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::EnvMod,
        },
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::Decay,
        },
        AutomationTarget::Knob {
            device: 1,
            knob: Knob::Accent,
        },
    ]
    .into_iter()
    .map(ClipEnvelope::new)
    .collect();
    rack.device_mut().set_clip_envelopes(0, envelopes);
    panel.timeline_view.env_view = true;
    panel.timeline_view.env_lane = 4;
    fill(&rack, &mut panel);
    let shared = rack.state_arc();
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1 ACCENT"), "{texts}");
    assert!(!texts.contains("ACID 1 CUT OFF"), "{texts}");
    let a = area();
    let scale = s();
    let visible = timeline::auto_visible_rows(a, scale, false);
    assert!(visible >= 2);
    let first_shown = 4usize.saturating_sub(visible - 1);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_lane_row_rect(a, scale, 0, false).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.env_lane, first_shown);
}

/// A Pattern-source rack whose Cutoff clip envelope drives device 1 to 0.2, with the record controls wired for a pass.
fn clip_envelope_takeover_panel(
    song: bool,
    clip: bool,
    arm_auto: bool,
) -> (
    Rack,
    PanelState,
    std::sync::Arc<acid_app::state::SharedState>,
) {
    use acid_app::automation::shown_automation;
    use acid_app::device::Transport;
    use acid_app::record::Phase;
    use acid_app::song::PlaybackSource;

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut envelope = ClipEnvelope::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    envelope.points.push(acid_app::automation::AutomationPoint {
        tick: 0,
        value: 0.2,
        curve: Curve::Hold,
    });
    rack.device_mut().set_clip_envelopes(0, vec![envelope]);
    rack.publish_clip_envelopes();
    rack.song_runtime().set_source(PlaybackSource::Pattern);
    rack.state()
        .position
        .store(0, std::sync::atomic::Ordering::Relaxed);
    rack.set_transport(Transport::Playing);
    let mut panel = PanelState::default();
    fill(&rack, &mut panel);
    panel.automation = shown_automation(&rack);
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = song;
    panel.record.targets.clip = clip;
    panel.record.arms_mut(1).auto = arm_auto;
    let shared = rack.state_arc();
    (rack, panel, shared)
}

fn press_drag_cutoff(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &acid_app::state::SharedState,
    pos: Pos2,
    dy: f32,
) {
    let press_event = Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::default(),
    };
    for events in [
        vec![],
        vec![Event::PointerMoved(pos), press_event],
        vec![Event::PointerMoved(pos - vec2(0.0, dy))],
    ] {
        drop(run_frame(ctx, screen(), panel, shared, events));
    }
}

#[test]
fn a_clip_envelope_dial_takes_the_hand_only_when_clip_is_lit_and_auto_armed() {
    use acid_app::automation::AutomationTarget;

    let pos = layout::layout(screen()).knobs.cells[Knob::Cutoff.index()].center();

    let (_rack, mut panel, shared) = clip_envelope_takeover_panel(false, true, true);
    let manual = shared.cutoff.get();
    let ctx = Context::default();
    press_drag_cutoff(&ctx, &mut panel, &shared, pos, 18.0);
    assert!(
        (shared.cutoff.get() - 0.3).abs() < 0.03,
        "the clip envelope's dial took the hand from 0.2: {}",
        shared.cutoff.get()
    );
    assert_eq!(
        panel.automation_touch,
        Some(AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff,
        })
    );
    assert!(panel.dirty);

    // Without CLIP lit the same envelope refuses the hand.
    let (_rack, mut panel, shared) = clip_envelope_takeover_panel(false, false, true);
    let ctx = Context::default();
    press_drag_cutoff(&ctx, &mut panel, &shared, pos, 18.0);
    assert_eq!(
        shared.cutoff.get(),
        manual,
        "CLIP off leaves the envelope dial refused"
    );
    assert_eq!(panel.automation_touch, None);

    // Without the automatic arm the envelope also refuses.
    let (_rack, mut panel, shared) = clip_envelope_takeover_panel(false, true, false);
    let ctx = Context::default();
    press_drag_cutoff(&ctx, &mut panel, &shared, pos, 18.0);
    assert_eq!(
        shared.cutoff.get(),
        manual,
        "arm off leaves the envelope dial refused"
    );
    assert_eq!(panel.automation_touch, None);
}

fn clip_envelopes(n: usize) -> Vec<ClipEnvelope> {
    let knobs = [
        Knob::Tuning,
        Knob::Cutoff,
        Knob::Resonance,
        Knob::EnvMod,
        Knob::Decay,
        Knob::Accent,
    ];
    knobs
        .into_iter()
        .take(n)
        .map(|knob| ClipEnvelope::new(AutomationTarget::Knob { device: 1, knob }))
        .collect()
}

#[test]
fn the_clip_envelope_list_scrolls_selection_and_scrollbar() {
    let (mut rack, mut panel, ctx, _edit) = env_setup();
    rack.device_mut().set_clip_envelopes(0, clip_envelopes(6));
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let shared = rack.state_arc();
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
        "an overflowing clip-envelope list paints a scrollbar thumb"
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
        panel.timeline_view.env_scroll, 2,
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
        panel.timeline_view.env_scroll, 0,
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
        panel.timeline_view.env_scroll, max_start,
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
        panel.timeline_view.env_lane, max_start,
        "clicking a scrolled clip-envelope row selects its absolute index"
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
        panel.timeline_view.env_scroll, 0,
        "scrolling away from the selection is allowed"
    );
    assert_eq!(panel.timeline_view.env_lane, max_start);

    let (mut rack_short, mut panel_short, ctx_short, _edit) = env_setup();
    rack_short
        .device_mut()
        .set_clip_envelopes(0, clip_envelopes(2));
    panel_short.timeline_view.env_view = true;
    fill(&rack_short, &mut panel_short);
    let shared_short = rack_short.state_arc();
    let out_short = run_frame(
        &ctx_short,
        screen(),
        &mut panel_short,
        &shared_short,
        vec![],
    );
    let list_short = timeline::auto_list_rect(a, scale, false);
    assert!(
        scrollbar_thumbs(&out_short, list_short, scale).is_empty(),
        "a clip-envelope list that fits paints no scrollbar thumb"
    );
}

#[test]
fn toggling_clip_max_refits_the_selected_envelope_into_view() {
    let (mut rack, mut panel, ctx, _edit) = env_setup();
    rack.device_mut().set_clip_envelopes(0, clip_envelopes(6));
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let shared = rack.state_arc();
    let a = area();
    let scale = s();
    let list = timeline::auto_list_rect(a, scale, false);
    let visible = timeline::auto_visible_rows(a, scale, false);
    let step = timeline::auto_lane_row_rect(a, scale, 1, false).top()
        - timeline::auto_lane_row_rect(a, scale, 0, false).top();
    let max_start = 6 - visible;

    // Scroll to the bottom and select the last visible envelope: env_scroll = max_start, env_lane = 5.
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
    assert_eq!(panel.timeline_view.env_lane, 5);
    assert_eq!(panel.timeline_view.env_scroll, max_start);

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
    let selected = panel.timeline_view.env_lane;
    let scroll = panel.timeline_view.env_scroll;
    assert_eq!(selected, 5);
    assert!(
        scroll <= selected && selected < scroll + visible,
        "restoring the clip strip refits the selected envelope: selected {selected}, scroll {scroll}, visible {visible}"
    );
}

#[test]
fn clip_envelope_max_geometry_hit_test_restore_and_editor_close_reset() {
    let (mut rack, mut panel, ctx, _edit) = env_setup();
    rack.device_mut().set_clip_envelopes(0, clip_envelopes(6));
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let shared = rack.state_arc();
    let a = area();
    let scale = s();

    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("CLIP ENVELOPE"), "{texts}");
    assert!(texts.contains("MAX"), "{texts}");

    let max_cell = timeline::auto_max_cell(a, scale, false);
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        max_cell.center(),
        Modifiers::default(),
    );
    assert!(
        panel.timeline_view.auto_max,
        "MAX raises the clip-envelope strip"
    );
    assert!(
        panel.timeline_request.is_none(),
        "MAX is a view toggle and sends no Request"
    );
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);

    let lanes = timeline::lanes_rect(a, scale);
    let panel_max = timeline::auto_panel_rect(a, scale, true);
    let tracks_max = timeline::tracks_rect(a, scale, true, true);
    assert!((panel_max.top() - lanes.top()).abs() < 0.01);
    assert!((panel_max.bottom() - lanes.bottom()).abs() < 0.01);
    assert!(tracks_max.height() <= 0.01);
    let visible_max = timeline::auto_visible_rows(a, scale, true);
    assert!(
        visible_max > 3,
        "MAX shows more than the three-row strip: {visible_max}"
    );
    let strip_max = timeline::auto_strip_rect(a, scale, true);
    let strip_min = timeline::auto_strip_rect(a, scale, false);
    assert!(strip_max.height() > strip_min.height() * 2.0);

    let max_cell_max = timeline::auto_max_cell(a, scale, true);
    let delete_point = timeline::auto_delete_point_cell(a, scale, true);
    let curve = timeline::auto_curve_cell(a, scale, true);
    for rect in [max_cell_max, delete_point, curve] {
        assert!(panel_max.contains_rect(rect));
    }
    assert!(max_cell_max.right() <= delete_point.left() + 0.01);
    assert!(delete_point.right() <= curve.left() + 0.01);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("MAX"), "{texts}");

    let covered = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 1.5,
        lanes.center().y,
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
        panel.timeline_view.selected_bar, 0,
        "clicks over the covered lane/clip area do not change the selected bar"
    );
    assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));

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
    assert!((timeline::auto_panel_rect(a, scale, false).height() - 88.0 * scale).abs() < 0.5);
    assert!(timeline::tracks_rect(a, scale, true, false).height() > 0.0);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("CLIP ENVELOPE"), "{texts}");

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        timeline::auto_max_cell(a, scale, false).center(),
        Modifiers::default(),
    );
    assert!(panel.timeline_view.auto_max);
    panel.timeline_view.env_view = false;
    fill(&rack, &mut panel);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        !panel.timeline_view.auto_max,
        "closing the clip-envelope editor resets MAX"
    );
}

#[test]
fn clip_envelope_panel_header_list_and_rows_fit_at_every_scale() {
    for scale in [0.65f32, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 670.0 * scale));
        let a = timeline::timeline_area(&layout::layout(window));
        for max in [false, true] {
            let panel = timeline::auto_panel_rect(a, scale, max);
            let list = timeline::auto_list_rect(a, scale, max);
            let strip = timeline::auto_strip_rect(a, scale, max);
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
            assert!(list.right() <= strip.left() + 0.01);
            for key in [max_key, delete_point, curve] {
                assert!(
                    panel.contains_rect(key),
                    "{scale} max={max}: header key outside panel"
                );
            }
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
                assert!(row.contains_rect(timeline::auto_lane_delete_cell(a, scale, index, max)));
            }
        }

        let (mut rack, mut panel, ctx, _edit) = env_setup();
        rack.device_mut().set_clip_envelopes(0, clip_envelopes(6));
        panel.timeline_view.env_view = true;
        fill(&rack, &mut panel);
        let shared = rack.state_arc();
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
