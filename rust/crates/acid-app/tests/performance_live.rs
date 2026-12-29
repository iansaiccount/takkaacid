//! The performance card, learn flow and effect focus ring, driven through real egui frames.

mod common;
use common::*;

use std::sync::Arc;

use acid_app::device::{BusState, DeviceKind, GlobalMix, Rack};
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, DeviceScope, EffectFocus, EffectScope, MidiInput, PerformanceState, PerformanceTarget,
};
use acid_app::midi::route::{InputFilter, Router};
use acid_app::midi::templates;
use acid_app::state::SharedState;
use acid_app::ui::learn::Step;
use acid_app::ui::mixer_panel::Column;
use acid_app::ui::performance as card;
use acid_app::ui::{PanelState, bottom_row, dispatch, layout, mixer_panel, settings, theme};
use eframe::egui::{Context, Modifiers, Pos2, Rect};

fn bus_for(slots: Vec<Arc<SharedState>>, performance: &Arc<PerformanceState>) -> BusState {
    let count = slots.len();
    BusState {
        slots,
        routes: (0..count).map(|_| InputFilter::everything()).collect(),
        global: Arc::new(GlobalMix::default()),
        numbers: (1..=count).collect(),
        performance: Arc::clone(performance),
        song: acid_app::song::SongRuntime::new(),
    }
}

fn send(performance: &PerformanceState, bus: &BusState, port: &str, event: MidiEvent) -> bool {
    performance::apply(performance, bus, port, event)
}

fn cc_event(channel: u8, cc: u8, value: u8) -> MidiEvent {
    MidiEvent::ControlChange { channel, cc, value }
}

fn strips_area() -> Rect {
    layout::mixer_areas(layout::layout(design_screen()).knobs.area).strips
}

fn band_area() -> Rect {
    layout::mixer_areas(layout::layout(design_screen()).knobs.area).band
}

fn mixer_panel(shared: &Arc<SharedState>, neighbour: &Arc<SharedState>) -> PanelState {
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(shared), Arc::clone(neighbour)],
        global: Arc::new(GlobalMix::default()),
        ..PanelState::default()
    };
    panel.performance.set_focus_device(1);
    panel.strip.cells = vec![
        acid_app::ui::strip::StripCell {
            name: "ACID 1".to_string(),
            kind: DeviceKind::Acid,
            number: 1,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
        acid_app::ui::strip::StripCell {
            name: "ACID 2".to_string(),
            kind: DeviceKind::Acid,
            number: 2,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
    ];
    panel.strip.selected = 0;
    panel
}

#[test]
fn learn_a_mixer_fader_and_an_effect_knob_from_the_face() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let neighbour = SharedState::new();
    let mut panel = mixer_panel(&shared, &neighbour);
    let performance_state = Arc::clone(&panel.performance);
    let bus = bus_for(
        vec![Arc::clone(&shared), Arc::clone(&neighbour)],
        &performance_state,
    );

    let learn_cell = bottom_row::cell(
        layout::layout(design_screen()).actions,
        bottom_row::Action::Learn,
    )
    .center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        learn_cell,
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Choosing);

    let fader_rect = mixer_panel::strip_rects(strips_area(), 2)[0].fader;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        fader_rect.center(),
        Modifiers::default(),
    );
    let volume_target = PerformanceTarget::Volume {
        device: DeviceScope::Device(1),
    };
    assert_eq!(panel.learn, Step::Listening(volume_target));

    let _ = send(&performance_state, &bus, "controller", cc_event(0, 40, 127));
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, Step::Choosing, "the sticky session stays live");
    assert_eq!(
        panel.performance.map().input_for_target(volume_target),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 40
        })
    );
    shared.volume.set(0.2);
    neighbour.volume.set(0.2);
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 40, 0));
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 40, 127));
    assert!((shared.volume.get() - 1.0).abs() < 1e-3);
    assert!(
        (neighbour.volume.get() - 0.2).abs() < 1e-3,
        "focused track only"
    );

    // Effect knob: pick the track slot 1 knob 1 from the band.
    let band = mixer_panel::band_rects(band_area());
    let knob_rect = band.columns[Column::Slot(0).index()][0].knobs[0];
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        knob_rect.center(),
        Modifiers::default(),
    );
    let effect_target = PerformanceTarget::EffectKnob {
        scope: EffectScope::TrackFx {
            device: DeviceScope::Device(1),
            slot: 0,
        },
        index: 0,
    };
    assert_eq!(panel.learn, Step::Listening(effect_target));
    assert_eq!(panel.performance.effect_focus(), EffectFocus::TrackFx0);

    let _ = send(&performance_state, &bus, "controller", cc_event(0, 41, 127));
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.learn, Step::Choosing);
    assert_eq!(
        panel.performance.map().input_for_target(effect_target),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 41
        })
    );
    let neighbour_knob = neighbour.slots[0].knob(0);
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 41, 0));
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 41, 127));
    assert!((shared.slots[0].knob(0) - 1.0).abs() < 1e-3);
    assert!((neighbour.slots[0].knob(0) - neighbour_knob).abs() < 1e-3);
}

#[test]
fn the_performance_card_lists_actions_and_teaches_play() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        settings_open: true,
        performance: Arc::new(PerformanceState::new()),
        ..PanelState::default()
    };
    panel.settings.performance_open = true;
    let performance_state = Arc::clone(&panel.performance);
    let bus = bus_for(vec![Arc::clone(&shared)], &performance_state);

    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let rows = settings::rows(l.panel, s, &panel.settings);
    let play_index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Target(PerformanceTarget::Play)))
        .unwrap();
    let play_row = card::row_rect(rows.performance_panel, s, play_index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        play_row.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::Play));

    // NoteOn channel 0 note 36 is captured, then bound on the next frame.
    let _ = send(
        &performance_state,
        &bus,
        "controller",
        MidiEvent::NoteOn {
            channel: 0,
            note: 36,
            velocity: 100,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        panel.learn,
        Step::Choosing,
        "the card row binds and stays in the session"
    );
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    assert!(
        texts.iter().any(|line| line == "PLAY  NOTE 36 CH 1"),
        "the action row shows its bound input: {texts:?}"
    );

    // Pressing the bound note requests Play once on the press edge.
    let _ = send(
        &performance_state,
        &bus,
        "controller",
        MidiEvent::NoteOn {
            channel: 0,
            note: 36,
            velocity: 100,
        },
    );
    assert!(panel.performance.take_requests().play);
    let _ = send(
        &performance_state,
        &bus,
        "controller",
        MidiEvent::NoteOff {
            channel: 0,
            note: 36,
        },
    );
    assert!(!panel.performance.take_requests().play);

    // Escape cancels a listening row.
    let pause_index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Target(PerformanceTarget::Pause)))
        .unwrap();
    let pause_row = card::row_rect(rows.performance_panel, s, pause_index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        pause_row.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(PerformanceTarget::Pause));
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(
        !panel.settings_open,
        "the card closes before the learn session"
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Pause),
        "the session is still listening behind the card"
    );
    assert!(dispatch::escape(&mut panel, &shared));
    assert_eq!(
        panel.learn,
        Step::Idle,
        "the next Escape ends the learn session"
    );
    assert!(!panel.performance.learning());
}

#[test]
fn effect_focus_ring_follows_the_band_heading_and_midi_focus_action() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let neighbour = SharedState::new();
    let mut panel = mixer_panel(&shared, &neighbour);
    let performance_state = Arc::clone(&panel.performance);
    let bus = bus_for(
        vec![Arc::clone(&shared), Arc::clone(&neighbour)],
        &performance_state,
    );
    let band = mixer_panel::band_rects(band_area());

    // Clicking a band heading focuses that row (and opens the picker for a slot).
    let global_fx2 = band.columns[Column::Slot(1).index()][1].heading.center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        global_fx2,
        Modifiers::default(),
    );
    assert_eq!(panel.performance.effect_focus(), EffectFocus::GlobalFx1);
    assert!(panel.effect_picker.is_some());
    panel.effect_picker = None;

    // A bound FocusEffect action changes the focus.
    panel
        .performance
        .install(acid_app::midi::performance::PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![acid_app::midi::performance::Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 50,
                },
                target: PerformanceTarget::FocusEffect(EffectFocus::TrackFx1),
                source: None,
            }],
        });
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 50, 127));
    assert_eq!(panel.performance.effect_focus(), EffectFocus::TrackFx1);
    let _ = send(&performance_state, &bus, "controller", cc_event(0, 50, 0));

    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let palette = theme::palette(panel.scheme);
    let scale = layout::scale(design_screen());
    let target_cell = band.columns[Column::Slot(1).index()][0].cell;
    let ring = painted_strokes(&output).into_iter().any(|(rect, stroke)| {
        (rect.min - target_cell.shrink(1.5 * scale).min).length() < 0.5
            && stroke.color == palette.led_accent
    });
    assert!(ring, "the focused band row wears the focus ring");
}

#[test]
fn a_port_match_restricts_a_template_map_and_its_keyboard_focus() {
    let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
    rack.add(DeviceKind::Acid).unwrap();
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    let tempo = rack.tempo_cell();
    let mut good = Router::new("Xboard25", Arc::clone(&tempo));
    let mut other = Router::new("Other", tempo);
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    let bus = rack.hold();
    good.on_message(&bus, &[0x90, 60, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(60));
    assert!(rack.devices()[1].state.notes.is_empty());
    other.on_message(&bus, &[0x90, 61, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(61));
    assert_eq!(rack.devices()[1].state.notes.last(), Some(61));
    // Unmapped CC from the non-matching port is ignored.
    let before = rack.devices()[0].state.cutoff.get();
    other.on_message(&bus, &[0xB0, 74, 0]);
    other.on_message(&bus, &[0xB0, 74, 127]);
    assert_eq!(rack.devices()[0].state.cutoff.get(), before);
    // Matching port moves the focused machine only.
    let neighbour = rack.devices()[1].state.cutoff.get();
    good.on_message(&bus, &[0xB0, 23, 0]);
    good.on_message(&bus, &[0xB0, 23, 127]);
    assert!((rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.cutoff.get() - neighbour).abs() < 1e-3);
}

#[test]
fn the_performance_section_fits_at_both_scale_ends_and_all_templates_scroll() {
    for scale in [0.65f32, 1.0, 1.6] {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = PanelState {
            settings_open: true,
            ..PanelState::default()
        };
        panel.settings.performance_open = true;
        let screen_rect = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
        let l = layout::layout(screen_rect);
        let rows = settings::rows(l.panel, scale, &panel.settings);
        assert!(
            rows.performance_panel.height() > 0.0,
            "at {scale}x the open performance section has room"
        );
        assert!(
            rows.performance_header.top() < rows.performance_panel.top()
                && rows.performance_panel.bottom() <= rows.midi_header.top() + 0.5,
            "at {scale}x the performance panel does not overlap MIDI IN"
        );
        assert!(rows.midi_header.top() < rows.sound_header.top());
        assert!(rows.sound_header.top() < rows.close.top());
        let output = run_frame(&ctx, screen_rect, &mut panel, &shared, vec![]);
        let texts = painted_text(&output);
        for needle in ["PERFORMANCE  [-]", "MIDI IN  [+]"] {
            assert!(
                texts.iter().any(|line| line == needle),
                "at {scale}x missing {needle:?}: {texts:?}"
            );
        }
        // Scroll through the list and collect every shipped template name.
        let mut seen: Vec<String> = texts;
        let at = rows.performance_panel.center();
        for _ in 0..40 {
            wheel_in(&ctx, screen_rect, &mut panel, &shared, at, -180.0);
            let output = run_frame(&ctx, screen_rect, &mut panel, &shared, vec![]);
            seen.extend(painted_text(&output));
        }
        for template in templates::templates() {
            assert!(
                seen.iter().any(|line| line.contains(template.name)),
                "at {scale}x template {:?} was unreachable: {seen:?}",
                template.name
            );
        }
    }
}

#[test]
fn the_template_card_applies_a_template_and_marks_the_name() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
    rack.add(DeviceKind::Acid).unwrap();
    let mut panel = PanelState {
        settings_open: true,
        performance: rack.performance_arc(),
        states: vec![
            Arc::clone(&rack.devices()[0].state),
            Arc::clone(&rack.devices()[1].state),
        ],
        ..PanelState::default()
    };
    panel.settings.performance_open = true;
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let rows = settings::rows(l.panel, s, &panel.settings);
    let target_index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Template("E-MU Xboard25")))
        .unwrap();
    let row = card::row_rect(rows.performance_panel, s, target_index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        row.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.settings_request,
        Some(settings::Request::ApplyTemplate(
            "E-MU Xboard25".to_string()
        ))
    );

    // What `main` does with that request: install the template, mark dirty, and let the next frame paint the active mark.
    rack.apply_template("E-MU Xboard25");
    panel.performance = rack.performance_arc();
    panel.dirty = true;
    panel.settings_request = None;
    assert!(panel.performance.note_focus());
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    assert!(texts.iter().any(|line| line == "[x] E-MU Xboard25"));
    assert!(texts.iter().any(|line| line == "MAP: E-MU Xboard25"));

    // A template CC now moves the focused machine: CC 23 is Xboard KNOB 3, CUT OFF.
    let bus = rack.hold();
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    rack.set_inputs(0, InputFilter::silent());
    rack.devices()[0].state.cutoff.set(0.2);
    let _ = send(rack.performance(), &bus, "Xboard25", cc_event(0, 23, 0));
    let _ = send(rack.performance(), &bus, "Xboard25", cc_event(0, 23, 127));
    assert!((rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3);
}

#[test]
fn performance_rows_show_record_arm_and_bar_targets_and_retarget_a_mapping() {
    use acid_app::midi::performance::{Binding, PerformanceMap};
    use acid_app::ui::learn::Step;

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        settings_open: true,
        ..PanelState::default()
    };
    panel.settings.performance_open = true;
    let input = MidiInput::Cc {
        channel: Some(0),
        cc: 50,
    };
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input,
            target: PerformanceTarget::Play,
            source: None,
        }],
    });
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let rows = settings::rows(l.panel, s, &panel.settings);
    let labels = ["RECORD", "BAR BACK", "BAR FORWARD", "ARM NOTE", "ARM AUTO"];
    let mut seen: Vec<String> = Vec::new();
    let mut last_note_y: Option<f32> = None;
    let mut arm_note_rect = None;
    for _ in 0..60 {
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let mut current_arm_note = None;
        for (rect, text) in painted_text_rects(&output) {
            if !rows.performance_panel.contains(rect.center()) {
                continue;
            }
            if labels
                .iter()
                .any(|label| text.starts_with(&format!("{label}  ")))
            {
                if text.starts_with("ARM NOTE  ") {
                    current_arm_note = Some(rect);
                }
                seen.push(text);
            }
        }
        let all_seen = labels.iter().all(|label| {
            seen.iter()
                .any(|line| line.starts_with(&format!("{label}  ")))
        });
        if let Some(rect) = current_arm_note {
            if all_seen && last_note_y.is_some_and(|y| (y - rect.center().y).abs() < 0.25) {
                arm_note_rect = Some(rect);
                break;
            }
            last_note_y = Some(rect.center().y);
        } else {
            last_note_y = None;
        }
        if !all_seen || current_arm_note.is_none() {
            wheel_in(
                &ctx,
                design_screen(),
                &mut panel,
                &shared,
                rows.performance_panel.center(),
                -180.0,
            );
        }
    }
    for label in labels {
        assert!(
            seen.iter()
                .any(|line| line.starts_with(&format!("{label}  "))),
            "missing {label:?} row while scrolling: {seen:?}"
        );
    }
    let rect = arm_note_rect.expect("ARM NOTE row was painted while scrolling");
    panel.mapping_card.change = Some(input);
    panel.learn = Step::Choosing;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rect.center(),
        Modifiers::default(),
    );
    let expected = PerformanceTarget::ArmNote {
        device: DeviceScope::Focused,
    };
    assert_eq!(
        panel.learn,
        Step::Idle,
        "clicking the ARM NOTE row answered in change-target mode"
    );
    assert_eq!(
        panel.performance.map().input_for_target(expected),
        Some(input),
        "the mapping card's target picker retargets to ARM NOTE"
    );
    assert!(
        panel
            .performance
            .map()
            .binding_for_target(PerformanceTarget::Play)
            .is_none(),
        "the old binding moved to the new target"
    );
    assert_eq!(panel.learn, Step::Idle);
    assert!(panel.dirty);
}

#[test]
fn drum_performance_targets_resolve_the_selected_rows_mapped_voice() {
    use std::sync::atomic::Ordering;

    use acid_app::drum_dial::Dial;
    use acid_app::midi::performance::{Binding, PerformanceMap};
    use acid_core::drums::{Drum, FilterKind};

    let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
    rack.add(DeviceKind::Drums).unwrap();
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    let shared = Arc::clone(&rack.devices()[0].state);
    let device = rack.devices()[0].number;
    let scope = DeviceScope::Device(device);
    let mut mapping = Drum::identity_mapping();
    mapping[Drum::Kick.index()] = Drum::Snare;
    mapping[Drum::Snare.index()] = Drum::Kick;
    shared.set_drum_mapping(mapping);
    shared.set_drum_voice(Drum::Kick);
    let bind = |cc, target| Binding {
        input: MidiInput::Cc { channel: None, cc },
        target,
        source: None,
    };
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            bind(
                1,
                PerformanceTarget::DrumDial {
                    device: scope,
                    dial: Dial::Cutoff,
                },
            ),
            bind(2, PerformanceTarget::DrumFilter { device: scope }),
            bind(3, PerformanceTarget::DrumVoiceMute { device: scope }),
            bind(4, PerformanceTarget::DrumHit { device: scope }),
            bind(5, PerformanceTarget::DrumVoice { device: scope }),
        ],
    });
    let bus = rack.hold();
    let sweep = |cc| {
        let _ = send(rack.performance(), &bus, "controller", cc_event(0, cc, 0));
        let _ = send(rack.performance(), &bus, "controller", cc_event(0, cc, 127));
    };

    // The dial and filter targets capture the mapped voice, while `drum_voice` stays the trigger row.
    sweep(1);
    assert_eq!(
        shared.take_drum_dial(Dial::Cutoff).map(|(voice, _)| voice),
        Some(Drum::Snare),
        "the dial target captured the mapped voice"
    );
    sweep(2);
    let (filter_voice, filter_kind) = shared.take_drum_filter().expect("filter request");
    assert_eq!(
        filter_voice,
        Drum::Snare,
        "the filter target captured the mapped voice"
    );
    assert_eq!(filter_kind, FilterKind::High);

    shared.drum_mute.store(0, Ordering::Relaxed);
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 3, 127));
    assert_eq!(
        shared.drum_mute.load(Ordering::Relaxed),
        u32::from(Drum::Snare.bit()),
        "the mute target toggled the mapped voice's bit"
    );

    shared.take_audition();
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 4, 127));
    assert_eq!(
        shared.take_audition(),
        Some(Drum::Kick),
        "HIT names the trigger row; the engine maps it to the played voice"
    );

    sweep(5);
    assert_eq!(
        shared.drum_voice(),
        *Drum::ALL.last().unwrap(),
        "the DrumVoice selector still walks the trigger rows"
    );
    assert_eq!(
        shared.drum_mapping(),
        mapping,
        "the selector did not change the mapping"
    );
    assert_eq!(shared.drum_voice().index(), Drum::ALL.len() - 1);
}

#[test]
fn drum_swap_and_reset_targets_toggle_reset_and_stay_inert_off_drums() {
    use acid_app::midi::performance::{Binding, PerformanceMap};
    use acid_app::persist::SavedState;
    use acid_app::random_control::RandomBoxControl;
    use acid_core::drums::Drum;

    let mut rack = Rack::from_saved(&SavedState::default());
    let drum_index = rack.add(DeviceKind::Drums).expect("room for drums");
    let acid_index = rack.add(DeviceKind::Acid).expect("room for acid");
    let drum = Arc::clone(&rack.devices()[drum_index].state);
    let acid = Arc::clone(&rack.devices()[acid_index].state);
    let drum_scope = DeviceScope::Device(rack.devices()[drum_index].number);
    let acid_scope = DeviceScope::Device(rack.devices()[acid_index].number);
    let mut mapping = Drum::ALL;
    mapping.rotate_right(3);
    drum.set_drum_mapping(mapping);
    acid.set_drum_mapping(mapping);

    let bind = |cc, target| Binding {
        input: MidiInput::Cc { channel: None, cc },
        target,
        source: None,
    };
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            bind(
                1,
                PerformanceTarget::RandomBox {
                    device: drum_scope,
                    control: RandomBoxControl::Swap,
                },
            ),
            bind(
                2,
                PerformanceTarget::RandomBox {
                    device: drum_scope,
                    control: RandomBoxControl::SwapReset,
                },
            ),
            bind(
                3,
                PerformanceTarget::RandomBox {
                    device: acid_scope,
                    control: RandomBoxControl::Swap,
                },
            ),
            bind(
                4,
                PerformanceTarget::RandomBox {
                    device: acid_scope,
                    control: RandomBoxControl::SwapReset,
                },
            ),
            bind(
                5,
                PerformanceTarget::RandomBox {
                    device: drum_scope,
                    control: RandomBoxControl::Density,
                },
            ),
        ],
    });
    let bus = rack.hold();

    // SWAP toggles on the press edge; a release leaves it as set.
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 1, 127));
    assert!(drum.drum_swap_mode(), "the learned SWAP target lit SWAP");
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 1, 0));
    assert!(
        drum.drum_swap_mode(),
        "releasing the SWAP controller does not toggle again"
    );

    // RESET restores identity and leaves SWAP lit.
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 2, 127));
    assert_eq!(drum.drum_mapping(), Drum::ALL, "RESET restored identity");
    assert!(drum.drum_swap_mode(), "RESET left SWAP as set");

    // The same targets on a non-drum device are inert.
    acid.set_drum_swap_mode(true);
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 3, 127));
    assert!(acid.drum_swap_mode(), "SWAP is inert on a non-drum device");
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 4, 127));
    assert_eq!(
        acid.drum_mapping(),
        mapping,
        "SWAP RESET is inert on a non-drum device"
    );

    // A learned DENSITY still writes stored density while SWAP is lit.
    drum.set_random_density(0.1);
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 5, 0));
    let _ = send(rack.performance(), &bus, "controller", cc_event(0, 5, 127));
    assert!(
        drum.random_density() > 0.1,
        "a learned density write reaches the stored value under SWAP: {}",
        drum.random_density()
    );
}
