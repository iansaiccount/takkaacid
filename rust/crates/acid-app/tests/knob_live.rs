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
