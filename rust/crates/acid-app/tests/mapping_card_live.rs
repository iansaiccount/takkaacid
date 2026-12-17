//! The mapping browser card, its row actions, scrolling and sticky-learn interaction through real egui frames.

mod common;
use common::*;

use std::sync::Arc;

use acid_app::device::{BusState, DeviceKind, GlobalMix, Scheme};
use acid_app::knobs::Knob;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, Binding, DeviceScope, EffectScope, MidiInput, PerformanceMap, PerformanceState,
    PerformanceTarget,
};
use acid_app::midi::route::{Channel, InputFilter, Ports, Role};
use acid_app::state::SharedState;
use acid_app::ui::learn::Step;
use acid_app::ui::mapping_card;
use acid_app::ui::performance as card;
use acid_app::ui::settings;
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, dispatch, layout, theme};
use acid_core::bank::PatternBank;
use eframe::egui::{Context, Event, Key, Modifiers, MouseWheelUnit, Pos2};

fn strip_cell(number: usize, name: &str, kind: DeviceKind) -> StripCell {
    StripCell {
        name: name.to_string(),
        kind,
        number,
        scheme: Scheme::Black,
        running: false,
        muted: false,
    }
}

fn rects() -> mapping_card::Rects {
    let l = layout::layout(design_screen());
    mapping_card::card_rects(l.panel, layout::scale(design_screen()))
}

fn painted(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
    painted_text(&run_frame(ctx, design_screen(), panel, shared, vec![]))
}

fn says(texts: &[String], needle: &str) -> bool {
    texts.iter().any(|line| line == needle)
}

fn bus_for(
    shared: &Arc<SharedState>,
    performance: &Arc<PerformanceState>,
    filter: InputFilter,
) -> BusState {
    BusState {
        slots: vec![Arc::clone(shared)],
        routes: vec![filter],
        global: Arc::new(GlobalMix::default()),
        numbers: vec![1],
        performance: Arc::clone(performance),
    }
}

fn open_with(panel: &mut PanelState) {
    mapping_card::open(panel);
}

#[test]
fn the_card_lists_status_and_every_binding_in_map_order() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![
        strip_cell(1, "ACID 1", DeviceKind::Acid),
        strip_cell(2, "BASS 2", DeviceKind::Acid),
    ];
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Focused,
        knob: Knob::Cutoff,
    };
    let waveform = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: Knob::Waveform,
    };
    let effect = PerformanceTarget::EffectKnob {
        scope: EffectScope::TrackFx {
            device: DeviceScope::Device(1),
            slot: 0,
        },
        index: 0,
    };
    let lfo = PerformanceTarget::Lfo {
        device: DeviceScope::Device(2),
        lfo: 1,
        control: acid_app::lfo_control::LfoControl::Rate,
    };
    panel.performance.install(PerformanceMap {
        template: Some("MINE".to_string()),
        port_match: Some("Xboard".to_string()),
        note_focus: true,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 74,
                },
                target: cutoff,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 20,
                },
                target: waveform,
            },
            Binding {
                input: MidiInput::Note {
                    channel: Some(1),
                    note: 36,
                },
                target: PerformanceTarget::Play,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 41,
                },
                target: effect,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: Some(2),
                    cc: 42,
                },
                target: lfo,
            },
        ],
    });
    open_with(&mut panel);
    let texts = painted(&ctx, &mut panel, &shared);
    for needle in [
        "MAPPINGS",
        "MAP: MINE",
        "PORT MATCH: Xboard",
        "NOTE FOCUS ON",
        "bindings 5 / 256",
        "CC 74 ANY",
        "FOCUSED CUT OFF",
        "CC 20 CH 1",
        "DEV 1 ACID 1 WAVEFORM",
        "NOTE 36 CH 2",
        "PLAY",
        "CC 41 CH 1",
        "DEV 1 ACID 1 TRACK FX 1 KNOB 1",
        "CC 42 CH 3",
        "DEV 2 BASS 2 LFO 2 RATE",
        "RE-LEARN INPUT",
        "CHANGE TARGET",
        "DELETE",
        "CLOSE",
    ] {
        assert!(says(&texts, needle), "missing {needle:?}: {texts:?}");
    }
}

#[test]
fn the_mapping_row_opens_the_card_and_ends_an_active_face_session() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        settings_open: true,
        learn: Step::Choosing,
        ..PanelState::default()
    };
    panel.settings.performance_open = true;
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let rows = settings::rows(l.panel, s, &panel.settings);
    let index = card::rows()
        .iter()
        .position(|row| matches!(row, card::Row::Mappings))
        .expect("MAPPINGS row is in the performance section");
    let row = card::row_rect(rows.performance_panel, s, index);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        row.center(),
        Modifiers::default(),
    );
    assert!(
        !panel.settings_open,
        "the settings card gives way to MAPPINGS"
    );
    assert!(panel.mapping_card.open);
    assert_eq!(
        panel.learn,
        Step::Idle,
        "opening MAPPINGS ends the face session"
    );
    assert!(!panel.performance.learning());
}

#[test]
fn scrolling_beyond_twelve_rows_reaches_and_actions_the_lower_window() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let bindings: Vec<Binding> = (0..20)
        .map(|cc| Binding {
            input: MidiInput::Cc {
                channel: Some(0),
                cc,
            },
            target: PerformanceTarget::Tempo,
        })
        .collect();
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings,
    });
    open_with(&mut panel);
    let rects = rects();
    wheel_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects.band.center(),
        -800.0,
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(panel.mapping_card.top > 0, "the wheel scrolls the band");
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(texts.iter().any(|line| line.contains("CC 19 CH 1")));
    let top = panel.mapping_card.top;
    let slot = 11;
    let index = top + slot;
    let removed = panel.performance.map().bindings[index].input;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects.delete(slot).center(),
        Modifiers::default(),
    );
    let map = panel.performance.map();
    assert_eq!(map.bindings.len(), 19);
    assert!(
        !map.bindings.iter().any(|binding| binding.input == removed),
        "DELETE acted on the row in the scrolled window"
    );
    assert!(panel.dirty);
}

#[test]
fn re_learn_input_waits_for_this_machines_channel_and_clears_a_nonmatching_port_match() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![strip_cell(1, "ACID 1", DeviceKind::Acid)];
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: Knob::Cutoff,
    };
    let tempo = PerformanceTarget::Tempo;
    let old = MidiInput::Cc {
        channel: None,
        cc: 74,
    };
    panel.performance.install(PerformanceMap {
        template: Some("OLD".to_string()),
        port_match: Some("Xboard".to_string()),
        note_focus: false,
        bindings: vec![
            Binding {
                input: old,
                target: cutoff,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 50,
                },
                target: tempo,
            },
        ],
    });
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(
        &shared,
        &performance,
        InputFilter {
            ports: Ports::Named(vec!["Xboard".to_string(), "Other".to_string()]),
            channel: Channel::One(0),
            role: Role::PlayAndControl,
        },
    );
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().relearn(0).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.listen, Some(cutoff));
    assert!(panel.performance.learning());
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "MOVE A CONTROL"));

    // Wrong channel is rejected by the target machine's gate.
    let _ = performance::apply(
        &performance,
        &bus,
        "Other",
        MidiEvent::ControlChange {
            channel: 1,
            cc: 50,
            value: 100,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.mapping_card.listen, Some(cutoff));
    assert_eq!(panel.performance.map().input_for_target(cutoff), Some(old));

    // Right channel, but a port the old map did not match: the learn captures and clears port_match/template, and the
    // channel-agnostic overlap on CC 50 goes.
    let _ = performance::apply(
        &performance,
        &bus,
        "Other",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 50,
            value: 100,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let map = panel.performance.map();
    assert_eq!(panel.mapping_card.listen, None);
    assert!(!panel.performance.learning());
    assert_eq!(
        map.input_for_target(cutoff),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 50
        })
    );
    assert_eq!(map.template, None);
    assert_eq!(map.port_match, None);
    assert!(
        map.target_for_input(MidiInput::Cc {
            channel: None,
            cc: 50
        })
        .is_none()
    );
    assert!(panel.dirty);
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "CC 50 CH 1"));
    assert!(!says(&texts, "MOVE A CONTROL"));
}

#[test]
fn change_target_picks_a_face_control_and_reopens_the_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![strip_cell(1, "ACID 1", DeviceKind::Acid)];
    let input = MidiInput::Cc {
        channel: Some(0),
        cc: 50,
    };
    panel.performance.install(PerformanceMap {
        template: Some("T".to_string()),
        port_match: Some("Keep".to_string()),
        note_focus: false,
        bindings: vec![Binding {
            input,
            target: PerformanceTarget::Tempo,
        }],
    });
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().change(0).center(),
        Modifiers::default(),
    );
    assert!(!panel.mapping_card.open);
    assert_eq!(panel.mapping_card.change, Some(input));
    assert_eq!(panel.learn, Step::Choosing);
    assert_eq!(
        panel
            .performance
            .map()
            .input_for_target(PerformanceTarget::Tempo),
        Some(input)
    );

    let l = layout::layout(design_screen());
    let knob = Knob::ALL
        .iter()
        .position(|knob| *knob == Knob::Cutoff)
        .expect("cutoff is in the knob catalogue");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        l.knobs.cells[knob].center(),
        Modifiers::default(),
    );
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: Knob::Cutoff,
    };
    let map = panel.performance.map();
    assert!(
        panel.mapping_card.open,
        "the card reopens with the updated row"
    );
    assert_eq!(panel.learn, Step::Idle);
    assert_eq!(panel.mapping_card.change, None);
    assert_eq!(map.input_for_target(cutoff), Some(input));
    assert!(
        map.binding_for_target(PerformanceTarget::Tempo).is_none(),
        "the old binding moved to the picked target"
    );
    assert_eq!(map.template, None);
    assert_eq!(map.port_match.as_deref(), Some("Keep"));
    assert!(panel.dirty);
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "DEV 1 ACID 1 CUT OFF"));
    assert!(says(&texts, "CC 50 CH 1"));
}

#[test]
fn escape_cancels_change_target_and_reopens_the_card_unchanged() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let input = MidiInput::Cc {
        channel: Some(0),
        cc: 50,
    };
    panel.performance.install(PerformanceMap {
        template: Some("T".to_string()),
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input,
            target: PerformanceTarget::Tempo,
        }],
    });
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().change(0).center(),
        Modifiers::default(),
    );
    assert!(!panel.mapping_card.open);
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(panel.mapping_card.open);
    assert_eq!(panel.mapping_card.change, None);
    assert_eq!(panel.learn, Step::Idle);
    assert!(!panel.performance.learning());
    let map = panel.performance.map();
    assert_eq!(
        map.input_for_target(PerformanceTarget::Tempo),
        Some(input),
        "the cancelled pick left the map alone"
    );
    assert_eq!(map.template.as_deref(), Some("T"));
    assert!(!panel.dirty);
}

#[test]
fn delete_keeps_port_match_marks_custom_and_updates_help_and_dirty() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let target = PerformanceTarget::FocusDevice(3);
    let input = MidiInput::Cc {
        channel: Some(0),
        cc: 99,
    };
    panel.performance.install(PerformanceMap {
        template: Some("T".to_string()),
        port_match: Some("Match".to_string()),
        note_focus: false,
        bindings: vec![Binding { input, target }],
    });
    // The help card is built from the live map; before the delete it names the binding.
    panel.help_visible = true;
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(
        texts.iter().any(|line| line.contains("CC 99 ch1 device 4")),
        "the help card shows the map before the delete: {texts:?}"
    );
    panel.help_visible = false;

    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().delete(0).center(),
        Modifiers::default(),
    );
    let map = panel.performance.map();
    assert!(map.bindings.is_empty());
    assert_eq!(map.template, None, "an edit makes the map custom");
    assert_eq!(
        map.port_match.as_deref(),
        Some("Match"),
        "delete keeps the port match"
    );
    assert!(panel.dirty);
    let saved = acid_app::persist::saved_performance_from_map(&map);
    assert!(
        saved.bindings.is_empty(),
        "a save writes the edited map, not the old one"
    );
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "bindings 0 / 256"));
    assert!(says(&texts, "NO BINDINGS"));

    assert!(dispatch::escape(&mut panel, &shared));
    panel.help_visible = true;
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(
        !texts.iter().any(|line| line.contains("CC 99 ch1 device 4")),
        "the help card no longer names the deleted binding: {texts:?}"
    );
}

#[test]
fn escape_cancels_a_card_listen_before_closing_the_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: Some(0),
                cc: 10,
            },
            target: PerformanceTarget::Tempo,
        }],
    });
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().relearn(0).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.listen, Some(PerformanceTarget::Tempo));
    assert!(panel.performance.learning());
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "MOVE A CONTROL"));

    assert!(dispatch::escape(&mut panel, &shared));
    assert!(
        panel.mapping_card.open,
        "Escape cancelled the listen, not the card"
    );
    assert_eq!(panel.mapping_card.listen, None);
    assert!(!panel.performance.learning());
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(!says(&texts, "MOVE A CONTROL"));

    assert!(dispatch::escape(&mut panel, &shared));
    assert!(!panel.mapping_card.open, "the next Escape closes the card");
}

#[test]
fn learn_toggle_cancels_a_card_listen_without_starting_a_hidden_face_session() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let old = MidiInput::Cc {
        channel: Some(0),
        cc: 10,
    };
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: old,
            target: PerformanceTarget::Tempo,
        }],
    });
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().relearn(0).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.listen, Some(PerformanceTarget::Tempo));
    assert!(panel.performance.learning());

    let mut bank = PatternBank::factory();
    let handled = dispatch::handle(
        dispatch::KeyPress {
            key: Key::L,
            shift: true,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        handled,
        dispatch::Handled::Shortcut(acid_app::ui::shortcuts::Shortcut::Learn)
    );
    assert!(
        panel.mapping_card.open,
        "LEARN cancels the card listen, not the card"
    );
    assert_eq!(panel.mapping_card.listen, None);
    assert_eq!(
        panel.learn,
        Step::Idle,
        "no hidden Choosing session is left behind"
    );
    assert!(!panel.performance.learning());
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(!says(&texts, "MOVE A CONTROL"));

    // The controller is no longer captured: a new CC leaves the old binding alone.
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance, InputFilter::everything());
    let _ = performance::apply(
        &performance,
        &bus,
        "controller",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 50,
            value: 100,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        panel
            .performance
            .map()
            .input_for_target(PerformanceTarget::Tempo),
        Some(old)
    );
}

fn open_many_bindings(panel: &mut PanelState, count: u8) {
    let bindings: Vec<Binding> = (0..count)
        .map(|cc| Binding {
            input: MidiInput::Cc {
                channel: Some(0),
                cc,
            },
            target: PerformanceTarget::Tempo,
        })
        .collect();
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings,
    });
    open_with(panel);
}

#[test]
fn a_click_on_the_cards_blank_face_keeps_it_open() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open_with(&mut panel);
    let l = layout::layout(design_screen());
    let card = mapping_card::card_rect(l.panel, layout::scale(design_screen()));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        card.center(),
        Modifiers::default(),
    );
    assert!(
        panel.mapping_card.open,
        "a click on the card's own blank face must not dismiss it"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        Pos2::new(4.0, 4.0),
        Modifiers::default(),
    );
    assert!(
        !panel.mapping_card.open,
        "a click outside the card still dismisses it"
    );
}

#[test]
fn small_trackpad_scroll_deltas_accumulate_and_scroll_the_rows() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open_many_bindings(&mut panel, 20);
    let rects = rects();
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rects.band.center())],
    );
    for _ in 0..20 {
        run_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: eframe::egui::vec2(0.0, -4.0),
                phase: eframe::egui::TouchPhase::Move,
                source: eframe::egui::MouseWheelSource::Trackpad,
                modifiers: Modifiers::default(),
            }],
        );
    }
    assert!(
        panel.mapping_card.top > 0,
        "small trackpad deltas must accumulate rather than round away: top={}",
        panel.mapping_card.top
    );
}

#[test]
fn the_scrollbar_is_wide_and_answers_clicks_and_drags() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open_many_bindings(&mut panel, 20);
    let band = rects().band;
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let palette = theme::palette(Scheme::Black);
    let track = painted_rects(&output)
        .into_iter()
        .filter(|(rect, fill)| {
            *fill == palette.well
                && (rect.height() - band.height()).abs() < 0.5
                && (rect.right() - band.right()).abs() < 0.5
        })
        .max_by(|a, b| {
            a.0.width()
                .partial_cmp(&b.0.width())
                .expect("finite widths")
        })
        .expect("the scrollbar track is painted");
    assert!(
        track.0.width() > 4.0,
        "the scrollbar must be wider than the old 4 px track: {:?}",
        track.0
    );

    let x = band.right() - track.0.width() / 2.0;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        Pos2::new(x, band.bottom() - 1.0),
        Modifiers::default(),
    );
    assert!(
        panel.mapping_card.open,
        "clicking the scrollbar keeps the card open"
    );
    assert_eq!(
        panel.mapping_card.top, 8,
        "clicking the bottom of the track jumps to the last page"
    );

    // Drag the thumb back to the top of the track.
    let thumb_height = band.height() * 12.0 / 20.0;
    let from = Pos2::new(x, band.bottom() - thumb_height / 2.0);
    let to = Pos2::new(x, band.top() + 1.0);
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(from)],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![press(from, Modifiers::default())],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(to)],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![release(to)],
    );
    assert_eq!(
        panel.mapping_card.top, 0,
        "dragging the thumb back to the top returns to the first page"
    );
}

#[test]
fn re_learn_keeps_the_row_in_place_and_unmaps_the_target_using_the_new_input() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let tempo = PerformanceTarget::Tempo;
    let play = PerformanceTarget::Play;
    let pause = PerformanceTarget::Pause;
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 10,
                },
                target: tempo,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 20,
                },
                target: play,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 30,
                },
                target: pause,
            },
        ],
    });
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance, InputFilter::everything());
    open_with(&mut panel);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().relearn(0).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.listen, Some(tempo));
    // Re-learn TEMPO with CC 20, which PLAY already owns.
    let _ = performance::apply(
        &performance,
        &bus,
        "controller",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 20,
            value: 100,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let map = panel.performance.layers();
    let layer = &map.layers[0];
    assert_eq!(
        layer.bindings[0],
        Binding {
            input: MidiInput::Cc {
                channel: Some(0),
                cc: 20
            },
            target: tempo
        },
        "the re-learned row keeps its place and takes the new input"
    );
    assert_eq!(
        layer.bindings.len(),
        2,
        "the target that owned CC 20 is removed"
    );
    assert!(
        layer.bindings.iter().all(|binding| binding.target != play),
        "the displaced target is unmapped"
    );
    assert_eq!(panel.mapping_card.top, 0);
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "TEMPO"), "the row is still visible: {texts:?}");
    assert!(says(&texts, "CC 20 CH 1"));
    assert!(
        !says(&texts, "PLAY"),
        "the displaced binding is gone: {texts:?}"
    );
}

fn two_layer_panel(panel: &mut PanelState) {
    panel.performance.install_layers(vec![
        PerformanceMap {
            template: Some("Akai APC40 Mk1".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 7,
                },
                target: PerformanceTarget::MasterVolume,
            }],
        },
        PerformanceMap {
            template: Some("E-MU Xboard25".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: true,
            bindings: vec![
                Binding {
                    input: MidiInput::Cc {
                        channel: Some(0),
                        cc: 23,
                    },
                    target: PerformanceTarget::Knob {
                        device: DeviceScope::Focused,
                        knob: Knob::Cutoff,
                    },
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 36,
                    },
                    target: PerformanceTarget::Tempo,
                },
            ],
        },
    ]);
}

#[test]
fn re_learning_a_non_first_layer_from_another_port_clears_that_layers_gate() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    two_layer_panel(&mut panel);
    let performance = Arc::clone(&panel.performance);
    let bus = bus_for(&shared, &performance, InputFilter::everything());
    open_with(&mut panel);
    // Row 0 is the APC layer's Master Volume; row 1 is the Xboard layer's Cut Off.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().relearn(1).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.listen_layer, Some(1));
    assert_eq!(
        panel.mapping_card.listen,
        Some(PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff
        })
    );
    // The new input arrives from the APC40 port, which does not match this Xboard layer's port gate.
    let _ = performance::apply(
        &performance,
        &bus,
        "APC40",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 20,
            value: 127,
        },
    );
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let set = panel.performance.layers();
    let xboard = &set.layers[1];
    assert_eq!(xboard.template, None, "the edited layer becomes custom");
    assert_eq!(
        xboard.port_match, None,
        "a non-matching port clears that layer's gate so the learned input works"
    );
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Focused,
        knob: Knob::Cutoff,
    };
    assert_eq!(
        xboard.input_for_target(cutoff),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 20
        })
    );
    let apc = &set.layers[0];
    assert_eq!(apc.template.as_deref(), Some("Akai APC40 Mk1"));
    assert_eq!(apc.port_match.as_deref(), Some("APC40"));
    // And routing now reaches the re-learned binding on the APC port.
    assert!(
        performance::apply(
            &performance,
            &bus,
            "APC40",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 20,
                value: 127,
            },
        ),
        "the learned binding is live on the APC port"
    );
    assert!(panel.dirty);
}

#[test]
fn change_target_and_delete_act_on_the_rows_own_layer() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![strip_cell(1, "ACID 1", DeviceKind::Acid)];
    two_layer_panel(&mut panel);
    let tempo = PerformanceTarget::Tempo;
    open_with(&mut panel);
    // Row 0 is the APC layer's Master Volume; row 1 is the Xboard layer's Cut Off.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().change(1).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.mapping_card.change_layer, Some(1));
    let l = layout::layout(design_screen());
    let knob = Knob::ALL
        .iter()
        .position(|knob| *knob == Knob::Resonance)
        .expect("resonance is in the knob catalogue");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        l.knobs.cells[knob].center(),
        Modifiers::default(),
    );
    let set = panel.performance.layers();
    assert_eq!(set.layers[0].bindings.len(), 1);
    assert_eq!(
        set.layers[0].bindings[0].target,
        PerformanceTarget::MasterVolume
    );
    assert_eq!(set.layers[1].bindings.len(), 2);
    assert_eq!(
        set.layers[1].bindings[0].target,
        PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob: Knob::Resonance
        },
        "the moved target uses the picked explicit device and stays in layer 1"
    );
    assert_eq!(
        set.layers[1].bindings[0].input,
        MidiInput::Cc {
            channel: Some(0),
            cc: 23
        },
        "the changed row keeps its input"
    );
    assert_eq!(set.layers[1].bindings[1].target, tempo);
    assert!(
        set.layers
            .iter()
            .all(|layer| layer.bindings.iter().all(|binding| binding.target
                != PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: Knob::Cutoff
                })),
        "the old target moved rather than copied"
    );
    open_with(&mut panel);
    let texts = painted(&ctx, &mut panel, &shared);
    assert!(says(&texts, "MAP: Akai APC40 Mk1 + CUSTOM"));
    // Delete the Xboard layer's edited row (row 1: DEV 1 ACID 1 RESONANCE).
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rects().delete(1).center(),
        Modifiers::default(),
    );
    let set = panel.performance.layers();
    assert_eq!(
        set.layers[0].bindings.len(),
        1,
        "the APC layer is untouched"
    );
    assert_eq!(set.layers[1].bindings.len(), 1);
    assert_eq!(
        set.layers[1].bindings[0].target, tempo,
        "the other row in the Xboard layer survived"
    );
}

#[test]
fn the_card_lists_bindings_from_every_active_controller_layer() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.performance.install_layers(vec![
        PerformanceMap {
            template: Some("Akai APC40 Mk1".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 7,
                },
                target: PerformanceTarget::MasterVolume,
            }],
        },
        PerformanceMap {
            template: Some("E-MU Xboard25".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: true,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 23,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: Knob::Cutoff,
                },
            }],
        },
    ]);
    open_with(&mut panel);
    let texts = painted(&ctx, &mut panel, &shared);
    for needle in [
        "MAP: Akai APC40 Mk1 + E-MU Xboard25",
        "PORT MATCH: APC40, Xboard25",
        "NOTE FOCUS ON",
        "bindings 2 / 256",
        "CC 7 CH 1",
        "MASTER",
        "CC 23 ANY",
        "FOCUSED CUT OFF",
    ] {
        assert!(says(&texts, needle), "missing {needle:?}: {texts:?}");
    }
}
