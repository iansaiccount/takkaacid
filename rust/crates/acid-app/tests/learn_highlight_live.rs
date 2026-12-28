//! The highlight that says "this one can be taught", seen from a headless frame.
//!
//! egui hands back every shape it painted, so a colour that only a learn draws can be counted from a test: nothing else on
//! the panel uses it, which is the point of choosing it.

use acid_app::device::DeviceKind;
use acid_app::knobs::Knob;
use acid_app::midi::performance::{
    Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceTarget,
};
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::pattern_box;
use acid_app::ui::theme;
use acid_app::ui::transport;
use acid_app::ui::{PanelState, panel};
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, Rect};

mod common;
use common::*;
// This file's window is the design size: the transport's lit cells are read off the paint at the size a screenshot is taken at.
use common::design_screen as screen;
use eframe::egui::FullOutput;

/// Run the frames, dropping textures, and return the last frame's output. The context is this file's, so the frames continue
/// each other's clock; the frames themselves are `common`'s.
fn run(panel: &mut PanelState, shared: &SharedState, frames: Vec<Vec<Event>>) -> FullOutput {
    let ctx = Context::default();
    let mut frames = frames.into_iter();
    // The first frame always runs, so the caller can pass a bare event list for a single frame.
    let mut output = run_frame(
        &ctx,
        screen(),
        panel,
        shared,
        frames.next().unwrap_or_default(),
    );
    for events in frames {
        output = run_frame(&ctx, screen(), panel, shared, events);
    }
    output
}

/// Every stroke painted in one learn-outline colour.
fn strokes_in(output: &eframe::egui::FullOutput, colour: egui::Color32) -> usize {
    output
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.stroke.color == colour)
        })
        .count()
}

fn learn_strokes(output: &eframe::egui::FullOutput) -> usize {
    strokes_in(output, theme::BLACK.learn_target)
}

fn mapped_strokes(output: &eframe::egui::FullOutput) -> usize {
    strokes_in(output, theme::BLACK.learn_mapped)
}

/// One click: hover, press, release — three frames, because a press and a release in the same frame is not a click.
fn click(at: Pos2) -> Vec<Vec<Event>> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![
        vec![Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ]
}

fn learn_centre() -> Pos2 {
    transport::cell(layout(design_screen()).transport, transport::Cell::Learn).center()
}

#[test]
fn nothing_is_highlighted_when_no_learn_is_running() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let output = run(&mut panel, &shared, vec![vec![]]);
    assert_eq!(learn_strokes(&output), 0);
    assert_eq!(mapped_strokes(&output), 0);
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);
}

#[test]
fn every_teachable_control_wears_a_learn_outline_while_choosing() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    run(&mut panel, &shared, click(learn_centre()));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);

    let output = run(&mut panel, &shared, vec![vec![]]);
    // The factory map already binds the seven tone knobs, VOLUME, TEMPO, PATTERN and SHUFFLE: eleven mapped controls wear
    // the mapped cue; the remaining twenty-five controls wear the pick cue — including the `REVERSE` and transpose targets
    // that sit both in their new box and on the still-unchanged transport row (deliberate duplication until the drums
    // follow-up, so those targets outline in both places), and the RANDOM box's REPEAT RANDOM, two BARS arrows, NOW,
    // DENSITY and SCALE.
    assert_eq!(
        mapped_strokes(&output),
        11,
        "expected the eleven factory-mapped controls to wear the mapped outline"
    );
    assert_eq!(
        learn_strokes(&output),
        25,
        "expected every unmapped teachable control to wear the pick outline"
    );
    assert_eq!(
        learn_strokes(&output) + mapped_strokes(&output),
        36,
        "expected every teachable control to be outlined"
    );
}

#[test]
fn mapped_strip_controls_wear_the_mapped_outline_while_unmapped_ones_stay_pick() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![acid_app::ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 1,
                },
                target: PerformanceTarget::FocusDevice(0),
                source: Some("Xboard25".to_string()),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 2,
                },
                target: PerformanceTarget::Mute {
                    device: DeviceScope::Device(1),
                },
                source: Some("APC40".to_string()),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 3,
                },
                target: PerformanceTarget::Solo {
                    device: DeviceScope::Device(1),
                },
                source: Some("APC40".to_string()),
            },
        ],
    });
    run(&mut panel, &shared, click(learn_centre()));
    let output = run(&mut panel, &shared, vec![vec![]]);
    // The two strip controls wear the mapped cue; the other mapped/unmapped panel controls keep their own cues.
    assert!(
        mapped_strokes(&output) >= 3,
        "the strip's mapped controls held no mapped outline"
    );
}

#[test]
fn the_lock_keys_wear_the_mapped_cue_when_bound_and_the_pick_cue_otherwise() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![acid_app::ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.performance.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 1,
            },
            target: PerformanceTarget::KeyboardLock {
                device: DeviceScope::Device(1),
            },
            source: None,
        }],
    });
    run(&mut panel, &shared, click(learn_centre()));
    let output = run(&mut panel, &shared, vec![vec![]]);
    let cells = acid_app::ui::layout::strip_cells(acid_app::ui::layout::layout(screen()).strip);
    let key = acid_app::ui::strip::key_lock_rect(cells[0]);
    let auto = acid_app::ui::strip::auto_lock_rect(cells[0]);
    let stroke_at = |target: Rect, colour: eframe::egui::Color32| {
        common::painted_strokes(&output)
            .into_iter()
            .any(|(rect, stroke)| stroke.color == colour && rect.contains(target.center()))
    };
    assert!(
        stroke_at(key, theme::BLACK.learn_mapped),
        "a bound keyboard lock wears the mapped outline"
    );
    assert!(
        stroke_at(auto, theme::BLACK.learn_target),
        "an unbound automation lock wears the pick outline"
    );
}

#[test]
fn the_picked_control_keeps_its_border_while_listening() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    run(&mut panel, &shared, click(learn_centre()));

    // Pick the BPM readout: the "which one?" question is answered, and that readout alone keeps the border — it is the
    // control the next message from the controller will bind.
    let at = panel::tempo_display_rect(acid_app::ui::layout::layout(design_screen()).top).center();
    run(&mut panel, &shared, click(at));
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(acid_app::midi::performance::PerformanceTarget::Tempo)
    );
    let output = run(&mut panel, &shared, vec![vec![]]);
    assert_eq!(
        mapped_strokes(&output),
        1,
        "the already-mapped target keeps its mapped-colour border"
    );
    assert_eq!(learn_strokes(&output), 0);
}

#[test]
fn picking_an_unmapped_control_keeps_the_pick_colour_while_listening() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    run(&mut panel, &shared, click(learn_centre()));
    let reverse =
        transport::cell(layout(design_screen()).transport, transport::Cell::Reverse).center();
    run(&mut panel, &shared, click(reverse));
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(PerformanceTarget::Reverse {
            device: DeviceScope::Device(1)
        })
    );
    let output = run(&mut panel, &shared, vec![vec![]]);
    assert_eq!(
        learn_strokes(&output),
        2,
        "the unmapped target keeps its pick-colour border in both the PATTERN box and the transport row"
    );
    assert_eq!(mapped_strokes(&output), 0);
}

#[test]
fn hovering_a_mapped_key_in_learn_mode_uses_the_shared_key_tooltip() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.performance.install(PerformanceMap {
        template: Some("E-MU Xboard25".to_string()),
        port_match: Some("Xboard25".to_string()),
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 10,
            },
            target: PerformanceTarget::OctaveUp {
                device: DeviceScope::Device(1),
            },
            source: Some("Xboard25".to_string()),
        }],
    });
    run(&mut panel, &shared, click(learn_centre()));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    let l = layout(design_screen());
    let key = pattern_box::layout(&l, DeviceKind::Acid).octave_up.center();
    let _ = hover(&ctx, &mut panel, &shared, screen(), key);
    let seen = hover(&ctx, &mut panel, &shared, screen(), key);
    assert!(
        seen.iter()
            .any(|line| line.contains("Mapped: Xboard25 (CC 10 ANY)")),
        "a mapped key shares the mapped tooltip: {seen:?}"
    );
}

#[test]
fn hovering_a_mapped_control_in_learn_mode_lists_every_mapped_controller() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.performance.install_layers(vec![
        PerformanceMap {
            template: Some("E-MU Xboard25".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 23,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: Knob::Cutoff,
                },
                source: Some("E-MU Xboard25".to_string()),
            }],
        },
        PerformanceMap {
            template: Some("Akai APC40 Mk1".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 7,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Device(1),
                    knob: Knob::Cutoff,
                },
                source: Some("Akai APC40 Mk1".to_string()),
            }],
        },
    ]);
    let l = layout(design_screen());
    let cut = l.knobs.cells[Knob::Cutoff.index()].center();
    let resonance = l.knobs.cells[Knob::Resonance.index()].center();

    // Outside learn, the tip is the ordinary one: no mapped line.
    let idle = hover(&ctx, &mut panel, &shared, screen(), cut);
    assert!(!idle.iter().any(|line| line.contains("Mapped:")));

    // Enter learn: the mapped control names both controller sources and their inputs in the tooltip.
    run(&mut panel, &shared, click(learn_centre()));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    let seen = hover(&ctx, &mut panel, &shared, screen(), cut);
    assert!(
        seen.iter()
            .any(|line| line
                .contains("Mapped: E-MU Xboard25 (CC 23 ANY); Akai APC40 Mk1 (CC 7 CH 1)")),
        "the mapped tip names both controllers: {seen:?}"
    );
    // An unmapped control keeps the ordinary tip with no mapped line. Hover twice: the first run still paints the
    // previous control's tooltip on its unmoved frame, and the second starts with the pointer already settled on Resonance.
    let _ = hover(&ctx, &mut panel, &shared, screen(), resonance);
    let unmapped = hover(&ctx, &mut panel, &shared, screen(), resonance);
    assert!(
        unmapped.iter().any(|line| line.contains("RESONANCE")),
        "{unmapped:?}"
    );
    assert!(
        !unmapped.iter().any(|line| line.contains("Mapped:")),
        "unmapped tip had mapped detail: {unmapped:?}"
    );

    // With tooltips off, no mapped line is painted either.
    panel.tooltips = false;
    let off = hover(&ctx, &mut panel, &shared, screen(), cut);
    assert!(!off.iter().any(|line| line.contains("Mapped:")));
}
#[test]
fn the_pick_colour_is_not_one_of_the_panels_own_lights() {
    // It has to read as a different kind of light: far from amber, and never used for a lit key.
    let learn = theme::BLACK.learn_target;
    for own in [
        theme::BLACK.silkscreen,
        theme::BLACK.led_on,
        theme::BLACK.led_accent,
    ] {
        let distance = (i32::from(learn.r()) - i32::from(own.r())).abs()
            + (i32::from(learn.g()) - i32::from(own.g())).abs()
            + (i32::from(learn.b()) - i32::from(own.b())).abs();
        assert!(distance > 150, "too close to a panel light: {distance}");
    }
    let mapped = theme::BLACK.learn_mapped;
    let distance = (i32::from(mapped.r()) - i32::from(learn.r())).abs()
        + (i32::from(mapped.g()) - i32::from(learn.g())).abs()
        + (i32::from(mapped.b()) - i32::from(learn.b())).abs();
    assert!(
        distance > 150,
        "the mapped outline must differ from the pick outline: {distance}"
    );
    assert_ne!(mapped, theme::BLACK.silkscreen);
    assert_ne!(mapped, theme::BLACK.led_on);
    assert_ne!(mapped, theme::BLACK.led_accent);
    assert_ne!(theme::BLACK.learn_mapped, theme::BLACK.led_accent);
    // And the highlight is drawn outside the control, so it never covers what it points at.
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(40.0, 40.0));
    assert!(panel::learn_highlight_bounds(rect, 1.0).contains_rect(rect));
}
