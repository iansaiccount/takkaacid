//! Knob drags must reach `SharedState`, because that is the only path to the engine: `draw_panel` writes the
//! value, `AudioRenderer::render_mono` snapshots it and `apply` pushes it into the engine's knobs. The waveform is a
//! selector, not a dial, so it is stepped with the up/down keys instead of dragged.

use acid_app::knobs::Knob;
use acid_app::state::SharedState;
use acid_app::ui::{PanelState, layout, stepper};
use acid_core::oscillator::Waveform;

mod common;
use common::*;

/// Drive `draw_panel` through a warm-up frame, a press on `cell`, and a vertical drag of `dy` pixels.
fn drag_knob(shared: &SharedState, panel: &mut PanelState, knob: Knob, dy: f32) -> f32 {
    let ctx = egui::Context::default();
    let pos = layout::layout(screen()).knobs.cells[knob.index()].center();
    let press = egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    };
    let frames = [
        vec![],
        vec![egui::Event::PointerMoved(pos), press],
        vec![egui::Event::PointerMoved(pos - egui::vec2(0.0, dy))],
    ];
    for events in frames {
        run_frame(&ctx, screen(), panel, shared, events);
    }
    panel.knobs[knob.index()]
}

/// The WAVEFORM selector steps one wave per click and wraps at both ends of the catalogue.
#[test]
fn the_waveform_selector_steps_one_wave_per_click() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = egui::Context::default();
    let l = layout::layout(screen());
    let cell = l.knobs.cells[Knob::Waveform.index()];
    let keys = stepper::layout_in(cell, l.knobs.area.height(), layout::scale(screen()));
    run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(shared.waveform(), Waveform::Saw, "launch waveform");

    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(
        shared.waveform(),
        Waveform::Square,
        "one click up is the next wave"
    );
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.waveform(), Waveform::Sine);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.waveform(), Waveform::Triangle);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.waveform(), Waveform::Saw, "up wraps at the top");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.waveform(),
        Waveform::Triangle,
        "down wraps at the bottom"
    );
}

#[test]
fn dragging_the_tuning_knob_publishes_to_the_shared_state() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    drag_knob(&shared, &mut panel, Knob::Tuning, 18.0); // one tenth of the travel, upwards
    assert!(
        (shared.tuning.get() - 0.6).abs() < 0.02,
        "the engine reads tuning from SharedState: {}",
        shared.tuning.get()
    );
}

#[test]
fn every_knob_reaches_its_own_shared_field() {
    let shared = SharedState::new();
    for (knob, read) in [
        (
            Knob::Cutoff,
            (|s: &SharedState| s.cutoff.get()) as fn(&SharedState) -> f32,
        ),
        (Knob::Resonance, |s: &SharedState| s.resonance.get()),
        (Knob::EnvMod, |s: &SharedState| s.env_mod.get()),
        (Knob::Decay, |s: &SharedState| s.decay.get()),
        (Knob::Accent, |s: &SharedState| s.accent.get()),
    ] {
        let mut panel = PanelState::default();
        let before = read(&shared);
        drag_knob(&shared, &mut panel, knob, 18.0);
        assert!(
            (read(&shared) - before - 0.1).abs() < 0.02,
            "knob {knob:?} did not move its own field: {} -> {}",
            before,
            read(&shared)
        );
    }
}

#[test]
fn each_wave_position_names_exactly_one_wave() {
    use acid_app::ui::{waveform_from_position, waveform_position};

    // Four detents, evenly spread: a position always means exactly one wave.
    assert_eq!(waveform_position(Waveform::Saw), 0.0);
    assert_eq!(waveform_position(Waveform::Square), 1.0 / 3.0);
    assert_eq!(waveform_position(Waveform::Sine), 2.0 / 3.0);
    assert_eq!(waveform_position(Waveform::Triangle), 1.0);

    // No gaps and no overlap: either side of each midpoint stays on its own wave.
    for wave in Waveform::ALL {
        let position = waveform_position(wave);
        assert_eq!(
            waveform_from_position(position),
            wave,
            "{wave:?} at its detent"
        );
        assert_eq!(
            waveform_from_position(position - 0.02),
            wave,
            "{wave:?} just below"
        );
        assert_eq!(
            waveform_from_position(position + 0.02),
            wave,
            "{wave:?} just above"
        );
    }
    assert_eq!(waveform_from_position(0.0), Waveform::Saw);
    assert_eq!(waveform_from_position(1.0), Waveform::Triangle);
    // A position out of range still names a wave rather than panicking.
    assert_eq!(waveform_from_position(-1.0), Waveform::Saw);
    assert_eq!(waveform_from_position(2.0), Waveform::Triangle);
}

/// The acid face draws its six tone captions and `WAVE` inside the shared top-row cells, and a drag on a moved cell
/// still reaches that knob's `SharedState` field.
#[test]
fn the_acid_tone_row_paints_in_the_shared_top_row_and_drags_from_there() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = egui::Context::default();
    let window = design_screen();
    let l = layout::layout(window);
    let rows = layout::knob_rows(l.knobs.area);
    assert_eq!(l.knobs.cells, rows.tone.cells);
    let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&output);
    for knob in Knob::ALL {
        let caption = knob.caption();
        let rect = placed
            .iter()
            .find(|(_, text)| text == caption)
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("the acid face paints {caption}"));
        let cell = l.knobs.cells[knob.index()];
        assert!(
            cell.contains_rect(rect),
            "{caption} {rect:?} should sit inside its moved cell {cell:?}"
        );
    }

    let cell = l.knobs.cells[Knob::Cutoff.index()];
    let start = cell.center();
    let end = start - egui::vec2(0.0, 18.0);
    let before = shared.cutoff.get();
    for events in [
        vec![],
        vec![
            egui::Event::PointerMoved(start),
            press(start, egui::Modifiers::default()),
        ],
        vec![egui::Event::PointerMoved(end)],
    ] {
        run_frame(&ctx, window, &mut panel, &shared, events);
    }
    assert!(
        (shared.cutoff.get() - before - 0.1).abs() < 0.02,
        "a drag from the moved cell moves CUT OFF: {} -> {}",
        before,
        shared.cutoff.get()
    );
}

/// Whether any painted circle is the automation accent ring centred on `centre`.
fn has_ring(shape: &egui::Shape, centre: egui::Pos2, radius: f32, accent: egui::Color32) -> bool {
    match shape {
        egui::Shape::Circle(circle) => {
            (circle.center - centre).length() < 0.5
                && (circle.radius - radius).abs() < 0.5
                && circle.stroke.color == accent
                && circle.stroke.width > 0.0
        }
        egui::Shape::Vec(inner) => inner
            .iter()
            .any(|shape| has_ring(shape, centre, radius, accent)),
        _ => false,
    }
}

#[test]
fn an_automated_dial_ignores_the_hand_while_an_unautomated_dial_still_turns() {
    use acid_app::arrangement::Arrangement;
    use acid_app::automation::{AutomationLane, AutomationTarget, Curve, shown_automation};
    use acid_app::device::{Rack, Transport};
    use acid_app::persist::SavedState;
    use acid_app::song::{PlaybackSource, SongSync};

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    acid_app::automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let shared = rack.state_arc();
    let mut panel = PanelState {
        automation: shown_automation(&rack),
        ..PanelState::default()
    };
    let window = screen();
    let s = layout::scale(window);
    let l = layout::layout(window);
    let tone = acid_app::ui::knob::tone_face_in(
        l.knobs.cells[Knob::Cutoff.index()],
        l.knobs.area.height(),
        s,
    );
    let ctx = egui::Context::default();
    let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    let accent = acid_app::ui::theme::BLACK.led_accent;
    let ring_radius = tone.face.width() * 0.5 + 2.0 * s;
    assert!(
        output.shapes.iter().any(|clipped| has_ring(
            &clipped.shape,
            tone.face.center(),
            ring_radius,
            accent
        )),
        "the automated dial paints an accent ring around its face"
    );
    let manual_cutoff = shared.cutoff.get();
    let manual_decay = shared.decay.get();
    drag_knob(&shared, &mut panel, Knob::Cutoff, 18.0);
    assert_eq!(
        shared.cutoff.get(),
        manual_cutoff,
        "the song drives CUT OFF"
    );
    drag_knob(&shared, &mut panel, Knob::Decay, 18.0);
    assert!(
        (shared.decay.get() - manual_decay - 0.1).abs() < 0.02,
        "an unautomated dial still moves during SONG playback"
    );
}

/// A rack playing a song whose Cutoff lane drives device 1 to 0.2, with the automation arm wired to `panel.record`.
fn cutoff_lane_panel(
    phase: acid_app::record::Phase,
    song: bool,
    clip: bool,
    arm_auto: bool,
) -> (
    acid_app::device::Rack,
    std::sync::Arc<SharedState>,
    PanelState,
) {
    use acid_app::arrangement::Arrangement;
    use acid_app::automation::{AutomationLane, AutomationTarget, Curve, shown_automation};
    use acid_app::device::{Rack, Transport};
    use acid_app::persist::SavedState;
    use acid_app::song::{PlaybackSource, SongSync};

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    acid_app::automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let shared = rack.state_arc();
    let mut panel = PanelState {
        automation: shown_automation(&rack),
        ..PanelState::default()
    };
    panel.record.phase = phase;
    panel.record.targets.song = song;
    panel.record.targets.clip = clip;
    panel.record.arms_mut(1).auto = arm_auto;
    (rack, shared, panel)
}

/// Press at `pos` and drag by `dy` pixels over three frames, keeping the button held.
fn press_and_drag(
    ctx: &egui::Context,
    panel: &mut PanelState,
    shared: &SharedState,
    pos: egui::Pos2,
    dy: f32,
) {
    let press = egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    };
    for events in [
        vec![],
        vec![egui::Event::PointerMoved(pos), press],
        vec![egui::Event::PointerMoved(pos - egui::vec2(0.0, dy))],
    ] {
        run_frame(ctx, screen(), panel, shared, events);
    }
}

#[test]
fn an_automated_dial_takes_the_hand_during_a_capturing_recording_pass() {
    use acid_app::automation::AutomationTarget;
    use acid_app::record::Phase;

    let (_rack, shared, mut panel) = cutoff_lane_panel(Phase::Recording, true, false, true);
    let window = screen();
    let s = layout::scale(window);
    let cells = layout::layout(window).knobs.cells;
    let pos = cells[Knob::Cutoff.index()].center();
    let target = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    };
    let tone = acid_app::ui::knob::tone_face_in(
        cells[Knob::Cutoff.index()],
        layout::layout(window).knobs.area.height(),
        s,
    );
    let ctx = egui::Context::default();
    // Recording is capturing the dial: it still wears the automation ring.
    let out = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    assert!(
        out.shapes.iter().any(|clipped| has_ring(
            &clipped.shape,
            tone.face.center(),
            tone.face.width() * 0.5 + 2.0 * s,
            acid_app::ui::theme::BLACK.led_accent
        )),
        "the automated dial keeps its accent ring"
    );
    assert!(!panel.dirty);

    // First drag frame writes the manual base from the value the face was showing (the lane's 0.2) and publishes it.
    press_and_drag(&ctx, &mut panel, &shared, pos, 18.0);
    assert!(
        (shared.cutoff.get() - 0.3).abs() < 0.03,
        "the hand took over from the shown lane value: {}",
        shared.cutoff.get()
    );
    assert_eq!(panel.automation_touch, Some(target));
    assert!(panel.dirty, "the takeover dirtied the session");

    // Held and dragged further: the face follows the hand, not the lane.
    let moved = pos - egui::vec2(0.0, 36.0);
    run_frame(
        &ctx,
        window,
        &mut panel,
        &shared,
        vec![egui::Event::PointerMoved(moved)],
    );
    assert!(
        (shared.cutoff.get() - 0.4).abs() < 0.03,
        "the held dial keeps following the hand: {}",
        shared.cutoff.get()
    );
    assert_eq!(panel.automation_touch, Some(target));

    // Release clears the touch and leaves the written base published.
    let written = shared.cutoff.get();
    run_frame(
        &ctx,
        window,
        &mut panel,
        &shared,
        vec![egui::Event::PointerButton {
            pos: moved,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }],
    );
    assert_eq!(panel.automation_touch, None, "release ends the touch");
    assert!((shared.cutoff.get() - written).abs() < 1e-6);

    // Back on the lane: the face shows the lane's value again while the base keeps what was written.
    let words = hover(&ctx, &mut panel, &shared, window, pos).join(" ");
    assert!(
        words.contains(&Knob::Cutoff.value_text(0.2)),
        "the released dial shows the lane's value again: {words}"
    );
    assert!(words.contains("(automated)"), "{words}");
    assert!(
        !words.contains(&Knob::Cutoff.value_text(written)),
        "the released dial does not show the written base: {words}"
    );
}

#[test]
fn an_automated_dial_stays_refused_unless_a_recording_pass_captures_it() {
    use acid_app::record::Phase;

    for (label, phase, song, clip, arm_auto) in [
        ("Armed", Phase::Armed, true, false, true),
        ("Idle", Phase::Idle, true, false, true),
        ("arm off", Phase::Recording, true, false, false),
        ("target off", Phase::Recording, false, false, true),
    ] {
        let (_rack, shared, mut panel) = cutoff_lane_panel(phase, song, clip, arm_auto);
        let window = screen();
        let pos = layout::layout(window).knobs.cells[Knob::Cutoff.index()].center();
        let ctx = egui::Context::default();
        let before = shared.cutoff.get();
        press_and_drag(&ctx, &mut panel, &shared, pos, 18.0);
        assert_eq!(
            shared.cutoff.get(),
            before,
            "{label}: an uncaptured automated dial refuses the hand"
        );
        assert_eq!(panel.automation_touch, None, "{label}");
        assert!(!panel.dirty, "{label}");
    }
}

#[test]
fn an_automated_volume_dial_takes_the_hand_during_a_capturing_recording_pass() {
    use acid_app::arrangement::Arrangement;
    use acid_app::automation::{AutomationLane, AutomationTarget, Curve, shown_automation};
    use acid_app::device::{Rack, Transport};
    use acid_app::persist::SavedState;
    use acid_app::record::Phase;
    use acid_app::song::{PlaybackSource, SongSync};

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Volume { device: 1 });
    acid_app::automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let shared = rack.state_arc();
    let mut panel = PanelState {
        automation: shown_automation(&rack),
        ..PanelState::default()
    };
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.arms_mut(1).auto = true;
    let window = screen();
    let pos = acid_app::ui::panel::volume_knob_rect(layout::layout(window).top).center();
    let ctx = egui::Context::default();
    let manual = shared.volume.get();
    press_and_drag(&ctx, &mut panel, &shared, pos, 18.0);
    assert!(
        (shared.volume.get() - 0.3).abs() < 0.03,
        "VOLUME took over from the lane's 0.2 instead of the manual {manual}: {}",
        shared.volume.get()
    );
    assert_eq!(
        panel.automation_touch,
        Some(AutomationTarget::Volume { device: 1 })
    );
    assert!(panel.dirty);
    run_frame(
        &ctx,
        window,
        &mut panel,
        &shared,
        vec![egui::Event::PointerButton {
            pos: pos - egui::vec2(0.0, 18.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }],
    );
    assert_eq!(panel.automation_touch, None);
}

#[test]
fn wheel_and_double_click_take_over_an_automated_dial_during_a_capturing_pass() {
    use acid_app::record::Phase;

    // Wheel: egui smooths the delta, but the takeover starts from the shown lane value 0.2 and writes up.
    let (_rack, shared, mut panel) = cutoff_lane_panel(Phase::Recording, true, false, true);
    let window = screen();
    let pos = layout::layout(window).knobs.cells[Knob::Cutoff.index()].center();
    let ctx = egui::Context::default();
    wheel_at(&ctx, &mut panel, &shared, pos, 100.0);
    let after = shared.cutoff.get();
    assert!(
        after > 0.22 && after < 0.4,
        "the wheel took over from the lane's 0.2: {after}"
    );
    assert_eq!(panel.automation_touch, None, "a wheel is not a held touch");
    assert!(panel.dirty, "the wheel takeover dirtied the session");

    // Double-click centres the automated dial at 0.5 during a capturing pass.
    let (_rack, shared, mut panel) = cutoff_lane_panel(Phase::Recording, true, false, true);
    let ctx = egui::Context::default();
    double_click_at(&ctx, &mut panel, &shared, pos, egui::Modifiers::default());
    assert!(
        (shared.cutoff.get() - 0.5).abs() < 1e-6,
        "double-click centres the automated dial: {}",
        shared.cutoff.get()
    );
    assert_eq!(
        panel.automation_touch, None,
        "a double-click is not a held touch"
    );
    assert!(panel.dirty, "the double-click takeover dirtied the session");
}

#[test]
fn wheel_and_double_click_stay_refused_on_an_automated_dial_outside_recording() {
    use acid_app::record::Phase;

    for (label, phase) in [("Armed", Phase::Armed), ("Idle", Phase::Idle)] {
        let (_rack, shared, mut panel) = cutoff_lane_panel(phase, true, false, true);
        let window = screen();
        let pos = layout::layout(window).knobs.cells[Knob::Cutoff.index()].center();
        let ctx = egui::Context::default();
        let before = shared.cutoff.get();
        wheel_at(&ctx, &mut panel, &shared, pos, 50.0);
        assert_eq!(
            shared.cutoff.get(),
            before,
            "{label}: the wheel leaves the base alone"
        );
        assert_eq!(panel.automation_touch, None, "{label}");
        double_click_at(&ctx, &mut panel, &shared, pos, egui::Modifiers::default());
        assert_eq!(
            shared.cutoff.get(),
            before,
            "{label}: double-click leaves the base alone"
        );
        assert_eq!(panel.automation_touch, None, "{label}");
        assert!(!panel.dirty, "{label}");
    }
}

#[test]
fn losing_recording_eligibility_mid_touch_stops_the_takeover() {
    use acid_app::automation::AutomationTarget;
    use acid_app::record::Phase;

    type Disarm = fn(&mut PanelState);
    let cases: [(&str, Disarm); 3] = [
        ("phase leaves Recording", |panel| {
            panel.record.phase = Phase::Armed;
        }),
        ("automation arm off", |panel| {
            panel.record.arms_mut(1).auto = false;
        }),
        ("song target off", |panel| {
            panel.record.targets.song = false;
        }),
    ];
    for (label, disarm) in cases {
        let (_rack, shared, mut panel) = cutoff_lane_panel(Phase::Recording, true, false, true);
        let window = screen();
        let pos = layout::layout(window).knobs.cells[Knob::Cutoff.index()].center();
        let ctx = egui::Context::default();
        press_and_drag(&ctx, &mut panel, &shared, pos, 18.0);
        assert_eq!(
            panel.automation_touch,
            Some(AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            }),
            "{label}: the takeover began"
        );
        let written = shared.cutoff.get();
        assert!(
            (written - 0.3).abs() < 0.03,
            "{label}: the takeover moved the base: {written}"
        );

        disarm(&mut panel);
        for dy in [24.0, 36.0] {
            run_frame(
                &ctx,
                window,
                &mut panel,
                &shared,
                vec![egui::Event::PointerMoved(pos - egui::vec2(0.0, dy))],
            );
            assert_eq!(panel.automation_touch, None, "{label}: the touch clears");
            assert_eq!(
                shared.cutoff.get(),
                written,
                "{label}: no base writes after eligibility is lost"
            );
        }
    }
}
