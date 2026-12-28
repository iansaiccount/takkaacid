//! The performance row: octave transpose, shuffle and randomise, driven through the panel.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::layout;
use acid_app::ui::pattern_box;
use acid_app::ui::perform;
use acid_app::ui::random_box;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, Modifiers, Pos2, vec2};

mod common;
use common::*;

/// The centre of one control in the `PATTERN` box, asked for by name.
fn cell(which: perform::Perform) -> Pos2 {
    let b = pattern_box::layout(&layout(screen()), DeviceKind::Acid);
    match which {
        perform::Perform::OctaveDown => b.octave_down,
        perform::Perform::OctaveReadout => b.octave_readout,
        perform::Perform::OctaveUp => b.octave_up,
        perform::Perform::Clear => b.clear,
        perform::Perform::Shuffle => b.shuffle,
    }
    .center()
}

/// The `RANDOM` box on the default acid face.
fn box_layout() -> random_box::RandomBoxLayout {
    random_box::layout(&layout(screen()), DeviceKind::Acid)
}

/// The centre of the box's `NOW` key.
fn now_centre() -> Pos2 {
    box_layout().now.center()
}

fn lit_shared() -> std::sync::Arc<SharedState> {
    let shared = SharedState::new();
    for index in [0, 2, 4, 6] {
        shared.set_step(index, Step::note(Pitch::C, 1));
    }
    shared
}

#[test]
fn the_octave_keys_move_the_whole_pattern_and_back() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let before = shared.pattern();
    let midi_before = before.steps[0].midi();

    click(&ctx, &mut panel, &shared, cell(perform::Perform::OctaveUp));
    assert_eq!(shared.pattern().steps[0].midi(), midi_before + 12);
    assert_eq!(
        panel.pattern.steps[0].midi(),
        midi_before + 12,
        "the panel draws what it published"
    );
    assert!(panel.dirty, "a transposed pattern is worth saving");

    click(
        &ctx,
        &mut panel,
        &shared,
        cell(perform::Perform::OctaveDown),
    );
    assert_eq!(shared.pattern().steps, before.steps, "and back is exact");
}

#[test]
fn the_shuffle_knob_writes_the_swing_the_clock_uses() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let at = cell(perform::Perform::Shuffle);
    assert_eq!(shared.swing.get(), 0.0);

    // A hand on the knob: a warm-up frame, the press, then the move.
    let press = press(at, Modifiers::default());
    run_on(&ctx, &mut panel, &shared, vec![]);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(at), press],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(at - vec2(0.0, 30.0))],
    );

    assert!(shared.swing.get() > 0.0, "the knob should have turned");
    assert!(panel.dirty);
}

#[test]
fn randomise_rerolls_the_whole_pattern() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let before = shared.pattern();

    click(&ctx, &mut panel, &shared, now_centre());
    let after = shared.pattern();

    assert_ne!(after, before, "nothing was randomised");
    assert!(
        after.steps.iter().any(|step| step.on),
        "a jump start must leave something sounding"
    );
    assert!(
        after
            .steps
            .iter()
            .filter(|step| step.on)
            .all(|step| step.audible()),
        "a randomise must not write a silent step"
    );
    // The player's touch survives: accents and slides are not the randomiser's to move.
    for index in 0..Grid::Sixteenth.steps_per_bar() {
        assert_eq!(after.steps[index].accent, before.steps[index].accent);
        assert_eq!(after.steps[index].slide, before.steps[index].slide);
    }
    assert!(panel.dirty);
}

#[test]
fn an_empty_pattern_survives_the_octave_keys() {
    // Nothing to transpose is not an error: the rests keep the notes they carry, so up and back is still exact.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    click(&ctx, &mut panel, &shared, cell(perform::Perform::OctaveUp));
    assert!(
        shared.pattern().steps.iter().all(|step| !step.on),
        "an empty pattern stays silent"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        cell(perform::Perform::OctaveDown),
    );
    assert_eq!(*shared.pattern(), Pattern::empty());
}

/// Drag a knob in a performance cell: a warm-up frame, the press, then the move.
fn drag(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    run_on(ctx, panel, shared, vec![]);
    run_on(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(at), press(at, Modifiers::default())],
    );
    run_on(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(at - vec2(0.0, dy))],
    );
    // Let go: a snapping knob only lands on its detent on the frame after the hand comes off.
    run_on(ctx, panel, shared, vec![release(at)]);
}

#[test]
fn the_density_knob_sets_how_full_a_roll_is() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    assert_eq!(panel.density, acid_app::ui::randomise::DEFAULT_DENSITY);

    drag(
        &ctx,
        &mut panel,
        &shared,
        box_layout().density.center(),
        30.0,
    );
    assert!(
        panel.density > 0.5,
        "the knob should have turned up: {}",
        panel.density
    );
    assert!(panel.dirty);

    // Dense enough to fill the pattern: every step sounds.
    panel.density = 1.0;
    click(&ctx, &mut panel, &shared, now_centre());
    assert!(shared.pattern().iter().all(|step| step.on));
}

#[test]
fn the_scale_knob_snaps_to_a_catalogue_entry() {
    use acid_app::ui::scale::{Scale, scale_position};

    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    assert_eq!(panel.scale, Scale::Chromatic);

    drag(&ctx, &mut panel, &shared, box_layout().scale.center(), 30.0);
    assert_ne!(panel.scale, Scale::Chromatic, "the knob should have moved");
    // The face rests on a detent, never between two scales.
    assert_eq!(panel.scale_knob, scale_position(panel.scale));
    assert!(panel.dirty);
}

#[test]
fn randomise_obeys_the_density_and_scale() {
    use acid_app::ui::scale::Scale;

    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    // Both setters keep the knob and the setting in step; setting the field alone is undone on the next frame.
    panel.set_density(0.0);
    panel.set_scale(Scale::MinorPentatonic);

    click(&ctx, &mut panel, &shared, now_centre());
    let after = shared.pattern();
    let sounding: Vec<_> = after.steps.iter().filter(|step| step.on).collect();
    assert_eq!(
        sounding.len(),
        1,
        "zero density leaves only the guaranteed step"
    );
    assert!(
        Scale::MinorPentatonic
            .members()
            .contains(&sounding[0].pitch.semitones()),
        "the roll strayed outside the chosen scale"
    );
}

#[test]
fn the_octave_readout_sits_between_the_keys_and_follows_the_pattern() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let b = pattern_box::layout(&layout(screen()), DeviceKind::Acid);
    let down = b.octave_down;
    let readout = b.octave_readout;
    let up = b.octave_up;
    assert!(down.right() <= readout.left() && readout.right() <= up.left());

    let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&output);
    assert!(
        text.iter().any(|line| line == "+1"),
        "readout shows +1: {text:?}"
    );

    click(&ctx, &mut panel, &shared, up.center());
    let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(painted_text(&output).iter().any(|line| line == "+2"));

    // The well is not a key: clicking it changes nothing.
    let before = *shared.pattern();
    click(&ctx, &mut panel, &shared, readout.center());
    assert_eq!(*shared.pattern(), before);
    assert_eq!(perform::octave_value(&Pattern::empty(), false), None);
}
