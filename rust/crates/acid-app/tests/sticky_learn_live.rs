//! Sticky MIDI learn sessions, press edges, Escape precedence and port-match binding through real panel frames.

mod common;
use common::*;

use std::sync::Arc;

use acid_app::device::{BusState, DeviceKind, GlobalMix, Scheme};
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, DeviceScope, MidiInput, PerformanceMap, PerformanceState, PerformanceTarget,
};
use acid_app::midi::route::InputFilter;
use acid_app::state::SharedState;
use acid_app::ui::performance as card;
use acid_app::ui::settings;
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, dispatch, layout, pattern_box, switches, theme, transport};
use acid_core::pattern::Grid;
use eframe::egui::{Context, Modifiers, Pos2};

fn learn_centre() -> Pos2 {
    transport::cell(
        layout::layout(design_screen()).transport,
        transport::Cell::Learn,
    )
    .center()
}

fn cutoff_centre() -> Pos2 {
    layout::layout(design_screen()).knobs.cells[acid_app::knobs::Knob::Cutoff.index()].center()
}

fn resonance_centre() -> Pos2 {
    layout::layout(design_screen()).knobs.cells[acid_app::knobs::Knob::Resonance.index()].center()
}

fn bus_for(shared: &Arc<SharedState>, performance: &Arc<PerformanceState>) -> BusState {
    BusState {
        slots: vec![Arc::clone(shared)],
        routes: vec![InputFilter::everything()],
        global: Arc::new(GlobalMix::default()),
        numbers: vec![1],
        performance: Arc::clone(performance),
        song: acid_app::song::SongRuntime::new(),
    }
}

fn send_cc(performance: &PerformanceState, bus: &BusState, port: &str, cc: u8) {
    let _ = performance::apply(
        performance,
        bus,
        port,
        MidiEvent::ControlChange {
            channel: 0,
            cc,
            value: 100,
        },
    );
}

#[test]
fn a_sticky_session_binds_two_controls_without_pressing_learn_again() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance);

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    let resonance = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: acid_app::knobs::Knob::Resonance,
    };

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cutoff_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Listening(cutoff));
    send_cc(&performance, &bus, "controller", 40);
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Choosing,
        "the session stays live after one bind"
    );
    assert!(!performance.learning(), "capture waits for the next pick");

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        resonance_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Listening(resonance));
    send_cc(&performance, &bus, "controller", 41);
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    let map = performance.map();
    assert_eq!(
        map.input_for_target(cutoff),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 40
        })
    );
    assert_eq!(
        map.input_for_target(resonance),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 41
        })
    );
    assert_eq!(map.template, None, "binding makes the map CUSTOM");

    // Pressing LEARN again ends the session and stops any capture.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
    assert!(!performance.learning());
}

#[test]
fn a_sticky_session_survives_device_and_face_switch_and_card_closing() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        strip: acid_app::ui::strip::Strip {
            cells: vec![
                StripCell {
                    name: "ACID 1".into(),
                    kind: DeviceKind::Acid,
                    number: 1,
                    scheme: Scheme::Black,
                    running: false,
                    muted: false,
                    key_locked: false,
                    auto_locked: false,
                },
                StripCell {
                    name: "ACID 2".into(),
                    kind: DeviceKind::Acid,
                    number: 2,
                    scheme: Scheme::Black,
                    running: false,
                    muted: false,
                    key_locked: false,
                    auto_locked: false,
                },
            ],
            selected: 0,
        },
        ..PanelState::default()
    };
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);

    // A device switch (the frame after main fills the strip) keeps the session.
    panel.strip.selected = 1;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    panel.strip.selected = 0;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);

    // A face switch (Shift+Tab to MIX and back) keeps the session.
    let shared_for_dispatch = SharedState::new();
    let mut bank = acid_core::bank::PatternBank::factory();
    let _ = dispatch::handle(
        dispatch::KeyPress {
            key: eframe::egui::Key::Tab,
            shift: true,
            ctrl: false,
        },
        &mut panel,
        &shared_for_dispatch,
        &mut bank,
    );
    assert!(panel.mixer);
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    panel.mixer = false;

    // Opening and closing help (a non-mapping card) does not end it.
    panel.help_visible = true;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(!panel.help_visible);
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    assert!(
        dispatch::escape(&mut panel, &shared),
        "now the session ends"
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
}

#[test]
fn escape_closes_cards_before_the_learn_session() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    panel.settings_open = true;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(!panel.settings_open, "the topmost card closes first");
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Choosing,
        "the learn session survives the card's close"
    );
    assert!(dispatch::escape(&mut panel, &shared));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
}

#[test]
fn binding_from_a_non_matching_port_clears_the_maps_port_match() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance);
    performance.install(PerformanceMap {
        template: Some("Xboard".to_string()),
        port_match: Some("Xboard".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    });
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cutoff_centre(),
        Modifiers::default(),
    );
    send_cc(&performance, &bus, "Other Controller", 44);
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let map = performance.map();
    assert_eq!(
        map.port_match, None,
        "a learn from another port clears the old port gate so the binding works"
    );
    assert_eq!(map.template, None);
    assert!(
        map.binding_for_target(PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob: acid_app::knobs::Knob::Cutoff,
        })
        .is_some()
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
}

#[test]
fn controls_are_guarded_for_the_whole_session_and_clicking_another_switches_the_pick() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let layout = layout::layout(design_screen());
    let before = *shared.pattern();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_centre(),
        Modifiers::default(),
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cutoff_centre(),
        Modifiers::default(),
    );
    assert!(matches!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(_)
    ));

    // A non-learnable face control is guarded while listening.
    let clear = pattern_box::layout(&layout, DeviceKind::Acid)
        .clear
        .center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        clear,
        Modifiers::default(),
    );
    assert!(
        panel.clear_armed_at.is_none(),
        "CLEAR is guarded while listening"
    );
    assert_eq!(shared.pattern().len(), before.len());

    // A learnable control switches the pending pick without performing its action.
    let octave_up = pattern_box::layout(&layout, DeviceKind::Acid)
        .octave_up
        .center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        octave_up,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(PerformanceTarget::OctaveUp {
            device: DeviceScope::Device(1),
        })
    );
    assert_eq!(
        *shared.pattern(),
        before,
        "the octave key did not transpose"
    );

    // The switch keys are learnable too, but they do not toggle while picking.
    let step = switches::cell(DeviceKind::Acid, layout.switches, switches::Switch::Step).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        step,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(PerformanceTarget::StepMode)
    );
    assert!(!panel.step_mode);
    let _ = theme::BLACK;
    let _ = Grid::Sixteenth;
    let _ = InputFilter::everything();
}

#[test]
fn applying_a_template_or_clearing_the_map_ends_the_learn_session() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        settings_open: true,
        ..PanelState::default()
    };
    panel.settings.performance_open = true;
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let rows = settings::rows(l.panel, s, &panel.settings);

    panel.learn = acid_app::ui::learn::Step::Choosing;
    let template_index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Template("E-MU Xboard25")))
        .unwrap();
    let template_row = card::row_rect(rows.performance_panel, s, template_index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        template_row.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
    assert_eq!(
        panel.settings_request,
        Some(settings::Request::ApplyTemplate(
            "E-MU Xboard25".to_string()
        ))
    );

    panel.settings_request = None;
    panel.learn = acid_app::ui::learn::Step::Choosing;
    let clear_index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Clear))
        .unwrap();
    let clear_row = card::row_rect(rows.performance_panel, s, clear_index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        clear_row.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
    assert_eq!(
        panel.settings_request,
        Some(settings::Request::ClearPerformance)
    );
}
