//! MIDI learn: press LEARN, click a control, move a controller — the controller is bound to that control.

use acid_app::device::{DeviceKind, GlobalMix};
use acid_app::knobs::Knob;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, DeviceScope, MidiInput, PerformanceState, PerformanceTarget,
};
use acid_app::midi::route::InputFilter;
use acid_app::sample_stretch_control;
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::learn::Step;
use acid_app::ui::pattern_box;
use acid_app::ui::replayer_panel;
use acid_app::ui::sample_stretch;
use acid_app::ui::switches;
use acid_app::ui::transport;
use acid_app::ui::{PanelState, panel};
use eframe::egui::{Context, Modifiers, Pos2};
use std::sync::Arc;

mod common;
use common::*;
// This file's window is the design size: the learn flow reads the knob row, the transport and the readouts, which are drawn
// at it. The alias says so once, where the harness is named.
use common::design_screen as screen;

fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

fn learn_centre() -> Pos2 {
    transport::cell(layout(screen()).transport, transport::Cell::Learn).center()
}

fn cutoff_centre() -> Pos2 {
    layout(screen()).knobs.cells[Knob::Cutoff.index()].center()
}

fn volume_centre() -> Pos2 {
    panel::volume_knob_rect(layout(screen()).top).center()
}

fn tempo_centre() -> Pos2 {
    panel::tempo_display_rect(layout(screen()).top).center()
}

fn pattern_centre() -> Pos2 {
    panel::pattern_display_rect(layout(screen()).top).center()
}

fn bus_for(
    shared: &Arc<SharedState>,
    performance: &Arc<PerformanceState>,
) -> acid_app::device::BusState {
    acid_app::device::BusState {
        slots: vec![Arc::clone(shared)],
        routes: vec![InputFilter::everything()],
        global: Arc::new(GlobalMix::default()),
        numbers: vec![1],
        performance: Arc::clone(performance),
        song: acid_app::song::SongRuntime::new(),
    }
}

fn send_cc(shared: &Arc<SharedState>, performance: &Arc<PerformanceState>, cc: u8, value: u8) {
    let bus = bus_for(shared, performance);
    let _ = performance::apply(
        performance,
        &bus,
        "test",
        MidiEvent::ControlChange {
            channel: 0,
            cc,
            value,
        },
    );
}

fn send_note(shared: &Arc<SharedState>, performance: &Arc<PerformanceState>, note: u8, on: bool) {
    let bus = bus_for(shared, performance);
    let event = if on {
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity: 100,
        }
    } else {
        MidiEvent::NoteOff { channel: 0, note }
    };
    let _ = performance::apply(performance, &bus, "test", event);
}

#[test]
fn learn_then_a_knob_then_a_controller_binds_it() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };
    let target = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: Knob::Cutoff,
    };

    click(&ctx, &mut panel, &shared, learn_centre());
    assert_eq!(panel.learn, Step::Choosing, "LEARN asks which control");

    click(&ctx, &mut panel, &shared, cutoff_centre());
    assert_eq!(panel.learn, Step::Listening(target));
    assert!(
        panel.performance.learning(),
        "the MIDI side must be listening"
    );

    // A controller arrives on the MIDI thread: it is recorded, not applied.
    send_cc(&shared, &panel.performance, 22, 90);
    run_in(&ctx, screen(), &mut panel, &shared, vec![]);

    assert_eq!(
        panel.learn,
        Step::Choosing,
        "the sticky session returns to Choosing after a bind"
    );
    assert!(
        !panel.performance.learning(),
        "MIDI capture stops until the next pick"
    );
    assert_eq!(
        panel.performance.map().input_for_target(target),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 22
        })
    );
    assert_eq!(
        panel.performance.map().target_for_input(MidiInput::Cc {
            channel: None,
            cc: 74
        }),
        Some(PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff,
        }),
        "the explicit face binding leaves the factory Focused binding untouched"
    );
    assert!(panel.dirty, "a learned mapping is worth saving");
}

#[test]
fn the_volume_knob_can_be_taught_too() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    click(&ctx, &mut panel, &shared, learn_centre());
    click(&ctx, &mut panel, &shared, volume_centre());

    let target = PerformanceTarget::Volume {
        device: DeviceScope::Device(1),
    };
    assert_eq!(panel.learn, Step::Listening(target));
    assert!(panel.performance.learning());
}

#[test]
fn pressing_learn_again_gives_up() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    click(&ctx, &mut panel, &shared, learn_centre());
    click(&ctx, &mut panel, &shared, cutoff_centre());
    assert!(panel.performance.learning());

    click(&ctx, &mut panel, &shared, learn_centre());
    assert_eq!(panel.learn, Step::Idle);
    assert!(!panel.performance.learning(), "and stops listening");
}

#[test]
fn every_knob_in_the_row_can_be_taught_by_clicking_it() {
    for (cell, knob) in layout(screen()).knobs.cells.into_iter().zip(Knob::ALL) {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        click(&ctx, &mut panel, &shared, learn_centre());
        click(&ctx, &mut panel, &shared, cell.center());
        assert_eq!(
            panel.learn,
            Step::Listening(knob.learn_target(DeviceScope::Device(1))),
            "{knob:?} did not answer its own cell"
        );
    }
}

#[test]
fn the_tempo_and_pattern_readouts_can_be_taught() {
    let ctx = Context::default();
    let shared = SharedState::new();

    let mut idle = PanelState::default();
    click(&ctx, &mut idle, &shared, tempo_centre());
    click(&ctx, &mut idle, &shared, pattern_centre());
    assert_eq!(
        idle.learn,
        Step::Idle,
        "outside a learn the readouts are inert"
    );

    let mut panel = PanelState::default();
    click(&ctx, &mut panel, &shared, learn_centre());
    click(&ctx, &mut panel, &shared, tempo_centre());
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::Tempo));

    let mut panel = PanelState::default();
    click(&ctx, &mut panel, &shared, learn_centre());
    click(&ctx, &mut panel, &shared, pattern_centre());
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Pattern {
            device: DeviceScope::Device(1)
        })
    );

    let mut panel = PanelState::default();
    click(&ctx, &mut panel, &shared, learn_centre());
    let engraving = switches::cell(
        acid_app::device::DeviceKind::Acid,
        layout(screen()).switches,
        switches::Switch::Pattern,
    )
    .center();
    click(&ctx, &mut panel, &shared, engraving);
    assert_eq!(panel.learn, Step::Choosing);
}

#[test]
fn the_switches_row_has_no_reset_key() {
    assert_eq!(switches::Switch::ALL.len(), 10);
    for switch in switches::Switch::ALL {
        assert_ne!(switch.label(), "RESET", "{switch:?} is back");
    }
}

#[test]
fn clicking_the_shuffle_knob_while_choosing_asks_for_a_shuffle_fader() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let shuffle = pattern_box::layout(&layout(screen()), DeviceKind::Acid)
        .shuffle
        .center();

    click(&ctx, &mut panel, &shared, shuffle);
    assert_eq!(panel.learn, Step::Idle);

    click(&ctx, &mut panel, &shared, learn_centre());
    click(&ctx, &mut panel, &shared, shuffle);

    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Swing {
            device: DeviceScope::Device(1)
        })
    );
    assert_eq!(shared.swing.get(), 0.0, "picking a knob does not turn it");
}

#[test]
fn the_shuffle_knob_stays_on_the_panel_while_a_learn_is_choosing() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    click(&ctx, &mut panel, &shared, learn_centre());
    assert_eq!(panel.learn, Step::Choosing);

    let at = pattern_box::layout(&layout(screen()), DeviceKind::Acid)
        .shuffle
        .center();
    let output = run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![eframe::egui::Event::PointerMoved(at)],
    );

    assert_eq!(
        output.platform_output.cursor_icon,
        eframe::egui::CursorIcon::ResizeVertical,
        "the shuffle knob is not there to click"
    );

    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Swing {
            device: DeviceScope::Device(1)
        }),
        "the shuffle knob is the target a click on it picks"
    );
}

#[test]
fn a_chopper_control_can_be_learned() {
    use acid_app::chopper_control::ChopperControl;

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };
    for (slot, control) in ChopperControl::ALL.into_iter().enumerate() {
        let target = control.learn_target(DeviceScope::Device(1));
        assert_eq!(
            target,
            PerformanceTarget::Chopper {
                device: DeviceScope::Device(1),
                control,
            },
            "{control:?} teaches its own chopper target"
        );
        panel.learn = acid_app::ui::learn::choose(target, &panel.performance);
        assert!(
            panel.performance.learning(),
            "{control:?} must start listening when picked"
        );
        let cc = 40 + slot as u8;
        send_cc(&shared, &panel.performance, cc, 64);
        run_in(&ctx, screen(), &mut panel, &shared, vec![]);
        assert_eq!(
            panel.performance.map().input_for_target(target),
            Some(MidiInput::Cc {
                channel: Some(0),
                cc,
            }),
            "{control:?} did not bind the arriving CC"
        );
        assert_eq!(
            panel.learn,
            Step::Choosing,
            "the sticky session returns to Choosing after a bind"
        );
        assert!(
            !panel.performance.learning(),
            "MIDI capture stops until the next pick"
        );
    }
}

#[test]
fn a_random_box_control_can_be_learned() {
    use acid_app::random_control::RandomBoxControl;

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };
    for (slot, control) in RandomBoxControl::ALL.into_iter().enumerate() {
        let target = control.learn_target(DeviceScope::Device(1));
        assert_eq!(
            target,
            PerformanceTarget::RandomBox {
                device: DeviceScope::Device(1),
                control,
            },
            "{control:?} teaches its own RANDOM box target"
        );
        panel.learn = acid_app::ui::learn::choose(target, &panel.performance);
        assert!(
            panel.performance.learning(),
            "{control:?} must start listening when picked"
        );
        let cc = 70 + slot as u8;
        send_cc(&shared, &panel.performance, cc, 64);
        run_in(&ctx, screen(), &mut panel, &shared, vec![]);
        assert_eq!(
            panel.performance.map().input_for_target(target),
            Some(MidiInput::Cc {
                channel: Some(0),
                cc,
            }),
            "{control:?} did not bind the arriving CC"
        );
        assert_eq!(
            panel.learn,
            Step::Choosing,
            "the sticky session returns to Choosing after a bind"
        );
        assert!(
            !panel.performance.learning(),
            "MIDI capture stops until the next pick"
        );
    }
}

#[test]
fn no_shipped_template_binds_a_chopper_control() {
    use acid_app::midi::templates::{TemplateTarget, templates};

    for template in templates() {
        for binding in template.bindings {
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(target, PerformanceTarget::Chopper { .. }),
                "{} binds {target:?}",
                template.name
            );
        }
    }
}

#[test]
fn a_replayer_control_can_be_learned() {
    use acid_app::replayer_control::RePlayerControl;

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };
    for (slot, control) in RePlayerControl::ALL.into_iter().enumerate() {
        let target = control.learn_target(DeviceScope::Device(1));
        panel.learn = acid_app::ui::learn::choose(target, &panel.performance);
        assert!(
            panel.performance.learning(),
            "{control:?} must start listening when picked"
        );
        let cc = 10 + slot as u8;
        send_cc(&shared, &panel.performance, cc, 64);
        run_in(&ctx, screen(), &mut panel, &shared, vec![]);
        assert_eq!(
            panel.performance.map().input_for_target(target),
            Some(MidiInput::Cc {
                channel: Some(0),
                cc,
            }),
            "{control:?} did not bind the arriving CC"
        );
        assert_eq!(
            panel.learn,
            Step::Choosing,
            "the sticky session returns to Choosing after a bind"
        );
        assert!(
            !panel.performance.learning(),
            "MIDI capture stops until the next pick"
        );
    }
}

#[test]
fn sample_stretch_toggles_from_a_learned_cc_and_note() {
    let ctx = Context::default();
    let window = screen();
    let l = layout(window);

    // SAMPLER: learn a CC from the face; the CC's press edge toggles STRETCH.
    let (mut panel, shared) = face(DeviceKind::Sampler);
    panel.performance = Arc::new(PerformanceState::new());
    let target = sample_stretch_control::learn_target(panel.face_device());
    click(&ctx, &mut panel, &shared, learn_centre());
    assert_eq!(panel.learn, Step::Choosing, "LEARN asks which control");
    click(
        &ctx,
        &mut panel,
        &shared,
        sample_stretch::stretch_cell(&l, DeviceKind::Sampler).center(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(target),
        "clicking the sampler STRETCH key picks the shared target"
    );
    send_cc(&shared, &panel.performance, 22, 127);
    run_in(&ctx, window, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.performance.map().input_for_target(target),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 22,
        }),
        "the sampler STRETCH key learned the CC"
    );
    assert!(
        !shared.stretch(),
        "the exercise CC that bound the target did not toggle STRETCH"
    );
    send_cc(&shared, &panel.performance, 22, 127);
    assert!(
        shared.stretch(),
        "the learned CC toggles STRETCH on the press edge"
    );
    send_cc(&shared, &panel.performance, 22, 0);
    assert!(shared.stretch(), "the CC release does not toggle");
    send_cc(&shared, &panel.performance, 22, 127);
    assert!(!shared.stretch(), "the next press edge toggles STRETCH off");

    // RE-PLAYER: learn a note from the face; the note's press edge toggles STRETCH.
    let (mut panel, shared) = face(DeviceKind::RePlayer);
    panel.performance = Arc::new(PerformanceState::new());
    let target = sample_stretch_control::learn_target(panel.face_device());
    click(&ctx, &mut panel, &shared, learn_centre());
    click(
        &ctx,
        &mut panel,
        &shared,
        replayer_panel::stretch_rect(&l, DeviceKind::RePlayer).center(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(target),
        "clicking the RE-PLAYER STRETCH key picks the shared target"
    );
    send_note(&shared, &panel.performance, 60, true);
    run_in(&ctx, window, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.performance.map().input_for_target(target),
        Some(MidiInput::Note {
            channel: Some(0),
            note: 60,
        }),
        "the RE-PLAYER STRETCH key learned the note"
    );
    assert!(
        !shared.stretch(),
        "the exercise note that bound the target did not toggle STRETCH"
    );
    send_note(&shared, &panel.performance, 60, true);
    assert!(
        shared.stretch(),
        "the learned note toggles STRETCH on the press edge"
    );
    send_note(&shared, &panel.performance, 60, false);
    assert!(shared.stretch(), "note-off does not toggle");
    send_note(&shared, &panel.performance, 60, true);
    assert!(!shared.stretch(), "the next note-on toggles STRETCH off");
    send_note(&shared, &panel.performance, 60, false);
}
