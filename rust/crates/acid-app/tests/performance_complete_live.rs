//! Complete performance learn across the machine faces and mixer, driven through real egui frames.

mod common;
use common::*;

use std::sync::Arc;

use acid_app::device::{BusState, DeviceKind, GlobalMix, Rack, Scheme};
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, DeviceScope, EffectScope, MidiInput, PerformanceMap, PerformanceState, PerformanceTarget,
};
use acid_app::midi::route::InputFilter;
use acid_app::persist::SavedState;
use acid_app::state::SharedState;
use acid_app::ui::drum_panel::{self, Dial};
use acid_app::ui::fm_panel;
use acid_app::ui::learn::Step;
use acid_app::ui::mixer_panel::{self, Column};
use acid_app::ui::performance as card;
use acid_app::ui::sampler_panel;
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, dispatch, layout, settings, tape, theme, transport};
use acid_core::drums::{Drum, FilterKind};
use acid_core::lfo::{Dest, Shape};
use eframe::egui::{Context, Key, Modifiers, Pos2};

fn learn_cell() -> Pos2 {
    transport::cell(
        layout::layout(design_screen()).transport,
        transport::Cell::Learn,
    )
    .center()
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

/// Every stroke painted in the learn "already mapped" colour.
fn mapped_strokes(output: &eframe::egui::FullOutput) -> usize {
    output
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(
                &clipped.shape,
                eframe::egui::Shape::Rect(rect) if rect.stroke.color == theme::BLACK.learn_mapped
            )
        })
        .count()
}
fn face_panel(kind: DeviceKind, number: usize) -> PanelState {
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: format!("{kind:?} {number}"),
        kind,
        number,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    panel
}

fn learn_strokes(output: &eframe::egui::FullOutput) -> usize {
    painted_strokes(output)
        .into_iter()
        .filter(|(_, stroke)| {
            stroke.color == theme::BLACK.learn_target || stroke.color == theme::BLACK.learn_mapped
        })
        .count()
}

#[test]
fn sampler_face_highlights_and_learns_dials_zone_and_lfo_controls() {
    let ctx = Context::default();
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let mut panel = face_panel(DeviceKind::Sampler, 1);
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance);
    let l = layout::layout(design_screen());

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    assert!(matches!(panel.learn, Step::Choosing));
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(
        learn_strokes(&output) >= 6 + 1 + 10,
        "six dials, ZONE and both LFO rows should highlight: {}",
        learn_strokes(&output)
    );

    // A tone dial teaches its explicit device target.
    let knob = sampler_panel::dials().next().unwrap();
    let dial_cell = sampler_panel::tone_cells(&l)[0].center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        dial_cell,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob,
        })
    );

    // Clicking another learnable control while listening switches the pending target.
    let zone = sampler_panel::zone_cell(&l).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        zone,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Zone {
            device: DeviceScope::Device(1),
        })
    );

    // A learned LFO control drives only its field.
    let lfo_rate =
        sampler_panel::lfo_cell(l.knobs.area, 0, acid_app::lfo_control::LfoControl::Rate);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        lfo_rate.center(),
        Modifiers::default(),
    );
    let rate_target = PerformanceTarget::Lfo {
        device: DeviceScope::Device(1),
        lfo: 0,
        control: acid_app::lfo_control::LfoControl::Rate,
    };
    assert_eq!(panel.learn, Step::Listening(rate_target));
    let _ = performance::apply(
        &performance,
        &bus,
        "controller",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 40,
            value: 90,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, Step::Choosing, "sticky session stays live");
    let _ = performance::apply(
        &performance,
        &bus,
        "controller",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 40,
            value: 0,
        },
    );
    let _ = performance::apply(
        &performance,
        &bus,
        "controller",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 40,
            value: 127,
        },
    );
    assert!((shared.lfo(0).rate - 1.0).abs() < 1e-3);
    assert_eq!(shared.lfo(0).depth, 0.0, "only the rate field moved");
    assert_eq!(shared.lfo(0).shape, Shape::Sine);
}

#[test]
fn sampler_face_learns_lfo_on_and_a_cc_toggles_the_switch() {
    let ctx = Context::default();
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let mut panel = face_panel(DeviceKind::Sampler, 1);
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance);
    let l = layout::layout(design_screen());
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    assert!(matches!(panel.learn, Step::Choosing));
    let on_cell = sampler_panel::lfo_cell(l.knobs.area, 0, acid_app::lfo_control::LfoControl::On);
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let s = acid_app::ui::layout::scale(design_screen());
    let outline = on_cell.expand(2.5 * s);
    assert!(
        painted_strokes(&output).iter().any(|(rect, stroke)| {
            stroke.color == theme::BLACK.learn_target
                && (rect.min - outline.min).length() < 0.6
                && (rect.max - outline.max).length() < 0.6
        }),
        "the LFO ON key paints a learn outline"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        on_cell.center(),
        Modifiers::default(),
    );
    let target = PerformanceTarget::Lfo {
        device: DeviceScope::Device(1),
        lfo: 0,
        control: acid_app::lfo_control::LfoControl::On,
    };
    assert_eq!(panel.learn, Step::Listening(target));

    let cc = |value| {
        performance::apply(
            &performance,
            &bus,
            "controller",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 41,
                value,
            },
        );
    };
    cc(90);
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, Step::Choosing, "sticky session stays live");
    assert!(shared.lfo_on(0), "capturing the CC does not toggle yet");
    cc(0);
    cc(127);
    assert!(!shared.lfo_on(0), "a CC press edge switches LFO 1 off");
    assert!(shared.lfo_on(1), "only LFO 1 moves");
    cc(0);
    cc(127);
    assert!(shared.lfo_on(0), "the next press edge switches it back on");
}

#[test]
fn fm_face_learns_algo_and_lfo_shape_and_dest() {
    let ctx = Context::default();
    let shared = SharedState::for_kind(DeviceKind::Fm);
    let mut panel = face_panel(DeviceKind::Fm, 1);
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance);
    let l = layout::layout(design_screen());

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    let algo = fm_panel::algo_cell(&l).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        algo,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Algo {
            device: DeviceScope::Device(1),
        })
    );

    let shape_cell =
        sampler_panel::lfo_cell(l.knobs.area, 1, acid_app::lfo_control::LfoControl::Shape);
    let dest_cell =
        sampler_panel::lfo_cell(l.knobs.area, 0, acid_app::lfo_control::LfoControl::Dest);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        shape_cell.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Lfo {
            device: DeviceScope::Device(1),
            lfo: 1,
            control: acid_app::lfo_control::LfoControl::Shape,
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        dest_cell.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Lfo {
            device: DeviceScope::Device(1),
            lfo: 0,
            control: acid_app::lfo_control::LfoControl::Dest,
        })
    );
    let _ = performance;
    let _ = bus;
}

#[test]
fn drum_face_learns_selected_voice_controls_and_syncs_the_shared_voice() {
    let ctx = Context::default();
    let shared = SharedState::for_kind(DeviceKind::Drums);
    shared.set_drum_voice(Drum::Snare);
    let mut panel = face_panel(DeviceKind::Drums, 1);
    let l = layout::layout(design_screen());
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        panel.drum.selected,
        Drum::Snare,
        "face follows the shared voice"
    );

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(learn_strokes(&output) > 0, "drum controls highlight");

    let dial_cell = drum_panel::dial_cells(&l)[0].center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        dial_cell,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::DrumDial {
            device: DeviceScope::Device(1),
            dial: Dial::Attack,
        })
    );

    let filter = drum_panel::filter_cell(&l, FilterKind::Band).center();
    let before_filter = shared.kit().voices[Drum::Snare.index()].filter;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        filter,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::DrumFilter {
            device: DeviceScope::Device(1),
        })
    );
    assert_eq!(
        shared.kit().voices[Drum::Snare.index()].filter,
        before_filter,
        "picking while listening must not perform the normal edit"
    );

    let label = drum_panel::label_rect(&l, Drum::Snare).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        label,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::DrumVoice {
            device: DeviceScope::Device(1),
        })
    );
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let before_mute = shared.drum_mute.load(std::sync::atomic::Ordering::Relaxed);
    click_in(&ctx, design_screen(), &mut panel, &shared, label, shift);
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::DrumVoiceMute {
            device: DeviceScope::Device(1),
        })
    );
    assert_eq!(
        shared.drum_mute.load(std::sync::atomic::Ordering::Relaxed),
        before_mute,
        "shift-click while listening picks mute instead of muting"
    );

    let hit = drum_panel::key_cell(&l, drum_panel::DrumKey::Hit).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        hit,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::DrumHit {
            device: DeviceScope::Device(1),
        })
    );
    let shuffle = drum_panel::key_cell(&l, drum_panel::DrumKey::Shuffle).center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        shuffle,
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Swing {
            device: DeviceScope::Device(1),
        })
    );

    // Keyboard voice walk keeps the shared atomic in step too.
    panel.learn = Step::Idle;
    let mut bank = acid_core::bank::PatternBank::factory();
    let _ = dispatch::handle(
        dispatch::KeyPress {
            key: Key::ArrowDown,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_ne!(shared.drum_voice(), Drum::Snare);
    assert_eq!(panel.drum.selected, shared.drum_voice());
}

#[test]
fn unpicked_second_drum_machine_hears_a_channel_routed_voice_selector() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Drums).unwrap();
    let drum_number = rack.devices()[1].number;
    rack.set_inputs(
        1,
        InputFilter {
            ports: acid_app::midi::route::Ports::Named(vec!["ctrl".into()]),
            channel: acid_app::midi::route::Channel::One(3),
            role: acid_app::midi::route::Role::PlayAndControl,
        },
    );
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![acid_app::midi::performance::Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 1,
            },
            target: PerformanceTarget::DrumVoice {
                device: DeviceScope::Device(drum_number),
            },
            source: None,
        }],
    });
    let bus = rack.hold();
    for value in [0u8, 127] {
        let _ = performance::apply(
            rack.performance(),
            &bus,
            "ctrl",
            MidiEvent::ControlChange {
                channel: 3,
                cc: 1,
                value,
            },
        );
    }
    assert_eq!(rack.devices()[0].state.drum_voice(), Drum::Kick);
    assert_eq!(
        rack.devices()[1].state.drum_voice(),
        *Drum::ALL.last().unwrap()
    );
}

fn two_device_mixer() -> PanelState {
    let shared = SharedState::new();
    let neighbour = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared), Arc::clone(&neighbour)],
        global: Arc::new(GlobalMix::default()),
        ..PanelState::default()
    };
    panel.strip.cells = vec![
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
    ];
    panel.performance.set_focus_device(1);
    panel
}

#[test]
fn mixer_strip_and_band_teach_explicit_device_and_scope_targets() {
    let ctx = Context::default();
    let mut panel = two_device_mixer();
    let shared = SharedState::new();
    let l = layout::layout(design_screen());
    let strips = layout::mixer_areas(l.knobs.area).strips;
    let band = layout::mixer_areas(l.knobs.area).band;

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    let strip_rects = mixer_panel::strip_rects(strips, 2);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip_rects[1].fader.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Volume {
            device: DeviceScope::Device(2),
        }),
        "clicking strip 2 teaches strip 2, not the selected strip 1"
    );
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(
        learn_strokes(&output) > 0,
        "mixer controls wear the learn ring"
    );

    // Band controls carry explicit track/global scopes for the selected strip's device.
    let columns = mixer_panel::band_rects(band);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        columns.columns[Column::Slot(0).index()][0].knobs[0].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::EffectKnob {
            scope: EffectScope::TrackFx {
                device: DeviceScope::Device(1),
                slot: 0,
            },
            index: 0,
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        columns.columns[Column::Slot(1).index()][1].extras[0].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::EffectSwitch {
            scope: EffectScope::GlobalFx { slot: 1 },
            index: 0,
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        columns.columns[Column::Eq.index()][0].knobs[1].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::EffectKnob {
            scope: EffectScope::TrackEq {
                device: DeviceScope::Device(1),
            },
            index: 1,
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        columns.columns[Column::Eq.index()][1].on.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::EffectOn {
            scope: EffectScope::GlobalEq,
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip_rects[1].solo.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Solo {
            device: DeviceScope::Device(2),
        })
    );
    assert!(
        panel.device_request.is_none(),
        "picking does not toggle SOLO"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip_rects[0].mute.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Mute {
            device: DeviceScope::Device(1),
        })
    );
    assert!(
        panel.device_request.is_none(),
        "picking does not toggle MUTE"
    );
}

#[test]
fn top_strip_switches_and_transport_teach_their_explicit_targets() {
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
    let l = layout::layout(design_screen());
    let strip_cells = layout::strip_cells(l.strip);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    // Strip cell 2 picks FocusDevice(1), and MUTE picks that cell's device.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        acid_app::ui::strip::name_rect(strip_cells[1]).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::FocusDevice(1))
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        acid_app::ui::strip::mute_rect(strip_cells[0]).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Mute {
            device: DeviceScope::Device(1),
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        acid_app::ui::strip::solo_rect(strip_cells[1]).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Solo {
            device: DeviceScope::Device(2),
        })
    );

    let transport_cells = l.transport;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        transport::cell(transport_cells, transport::Cell::Reverse).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Reverse {
            device: DeviceScope::Device(1),
        })
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        transport::cell(transport_cells, transport::Cell::TransposeDown).center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::TransposeDown {
            device: DeviceScope::Device(1),
        })
    );
    // STEP and MIX switch keys are learnable; SAVE/COPY/PASTE/BANKS are not.
    let step = acid_app::ui::switches::cell(
        DeviceKind::Acid,
        l.switches,
        acid_app::ui::switches::Switch::Step,
    )
    .center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        step,
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::StepMode));
    let mix = acid_app::ui::switches::cell(
        DeviceKind::Acid,
        l.switches,
        acid_app::ui::switches::Switch::Mix,
    )
    .center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        mix,
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::MixFace));
    assert!(!panel.mixer, "picking MIX does not open the console");

    // Tempo nudge keys are learnable too.
    let stepper = acid_app::ui::panel::tempo_stepper_cells(l.top);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        stepper[0].center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::TempoDown));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        stepper[2].center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::TempoUp));

    // LEARN itself does not become a learn target: clicking it toggles the session off.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Idle);
}

#[test]
fn the_settings_performance_rows_remain_action_targets_with_new_rows() {
    assert!(
        card::rows()
            .iter()
            .any(|row| matches!(row, card::Row::Target(PerformanceTarget::TempoUp)))
    );
    assert!(
        card::rows()
            .iter()
            .any(|row| matches!(row, card::Row::Target(PerformanceTarget::TempoDown)))
    );
    let _ = tape::TapeKey::Play;
    let _ = (
        settings::Request::ClearPerformance,
        Dest::Pitch,
        MixOverrideMarker,
    );
}

/// A marker to keep the imports honest only if a future test needs them; not used on the face.
struct MixOverrideMarker;

#[test]
fn sampler_poly_and_fm_amp_env_knobs_learn_explicit_device_targets() {
    use acid_app::amp_env::AmpEnvControl;
    use acid_core::adsr::AmpEnvSettings;
    let ctx = Context::default();
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let shared = SharedState::for_kind(kind);
        let mut panel = face_panel(kind, 1);
        let performance = Arc::clone(&panel.performance);
        let bus = bus_for(&shared, &performance);
        let l = layout::layout(design_screen());
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            learn_cell(),
            Modifiers::default(),
        );
        assert!(matches!(panel.learn, Step::Choosing));
        let choosing = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let mapped_before = mapped_strokes(&choosing);
        let cell =
            layout::knob_rows(l.knobs.area).env.cells[AmpEnvControl::Attack.index()].center();
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cell,
            Modifiers::default(),
        );
        let target = PerformanceTarget::AmpEnv {
            device: DeviceScope::Device(1),
            control: AmpEnvControl::Attack,
        };
        assert_eq!(panel.learn, Step::Listening(target), "{kind:?}");
        let _ = performance::apply(
            &performance,
            &bus,
            "controller",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 40,
                value: 90,
            },
        );
        let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert_eq!(panel.learn, Step::Choosing, "{kind:?}");
        let mapped = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert_eq!(
            mapped_strokes(&mapped),
            mapped_before + 1,
            "{kind:?}: the learned amp knob should wear the mapped outline"
        );
        let _ = performance::apply(
            &performance,
            &bus,
            "controller",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 40,
                value: 0,
            },
        );
        let _ = performance::apply(
            &performance,
            &bus,
            "controller",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 40,
                value: 127,
            },
        );
        let launch = if matches!(kind, DeviceKind::Fm) {
            AmpEnvSettings::fm_launch()
        } else {
            AmpEnvSettings::sampler_launch()
        };
        let settings = shared.amp_env();
        assert!(
            (settings.attack - 1.0).abs() < 1e-3,
            "{kind:?}: learned attack should reach 1.0: {}",
            settings.attack
        );
        assert_eq!(settings.decay, launch.decay, "{kind:?}");
        assert_eq!(settings.sustain, launch.sustain, "{kind:?}");
        assert_eq!(settings.release, launch.release, "{kind:?}");
    }
}
