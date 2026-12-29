//! The performance row: octave transpose, shuffle and randomise, driven through the panel.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::layout;
use acid_app::ui::pattern_box;
use acid_app::ui::random_box;
use acid_app::ui::randomise::RandomMode;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, Modifiers, Pos2, vec2};

mod common;
use common::*;

/// The `PATTERN` box on the default acid face.
fn pattern() -> pattern_box::PatternBoxLayout {
    pattern_box::layout(&layout(screen()), DeviceKind::Acid)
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

    click(&ctx, &mut panel, &shared, pattern().octave_up.center());
    assert_eq!(shared.pattern().steps[0].midi(), midi_before + 12);
    assert_eq!(
        panel.pattern.steps[0].midi(),
        midi_before + 12,
        "the panel draws what it published"
    );
    assert!(panel.dirty, "a transposed pattern is worth saving");

    click(&ctx, &mut panel, &shared, pattern().octave_down.center());
    assert_eq!(shared.pattern().steps, before.steps, "and back is exact");
}

#[test]
fn the_shuffle_knob_writes_the_swing_the_clock_uses() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let at = pattern().shuffle.center();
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

    click(&ctx, &mut panel, &shared, pattern().octave_up.center());
    assert!(
        shared.pattern().steps.iter().all(|step| !step.on),
        "an empty pattern stays silent"
    );

    click(&ctx, &mut panel, &shared, pattern().octave_down.center());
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
    assert_eq!(
        shared.random_density(),
        acid_app::ui::randomise::DEFAULT_DENSITY
    );

    drag(
        &ctx,
        &mut panel,
        &shared,
        box_layout().density.center(),
        30.0,
    );
    assert!(
        shared.random_density() > 0.5,
        "the knob should have turned up: {}",
        shared.random_density()
    );
    assert!(panel.dirty);

    // Dense enough to fill the pattern: every step sounds.
    shared.set_random_density(1.0);
    click(&ctx, &mut panel, &shared, now_centre());
    assert!(shared.pattern().iter().all(|step| step.on));
}

#[test]
fn the_scale_picker_steps_to_a_catalogue_entry() {
    use acid_app::ui::scale::Scale;

    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    assert_eq!(shared.random_scale(), Scale::Chromatic);

    let selector = acid_app::ui::arrow_selector::layout(box_layout().scale_picker);
    click(&ctx, &mut panel, &shared, selector.up.center());
    assert_ne!(
        shared.random_scale(),
        Scale::Chromatic,
        "the picker should have stepped"
    );
    assert!(panel.dirty);
}

#[test]
fn randomise_obeys_the_density_and_scale() {
    use acid_app::ui::scale::Scale;

    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    // The action reads the focused device's own density and scale.
    shared.set_random_density(0.0);
    shared.set_random_scale(Scale::MinorPentatonic);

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
fn now_on_a_chord_face_follows_the_device_mode() {
    use acid_app::ui::scale::Scale;

    for kind in [
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
        DeviceKind::RePlayer,
    ] {
        let ctx = Context::default();
        let (mut panel, shared) = face(kind);
        let at = random_box::layout(&layout(screen()), kind).now.center();
        run_on(&ctx, &mut panel, &shared, vec![]);
        shared.set_random_density(1.0);
        shared.set_random_scale(Scale::Chromatic);
        shared.set_random_mode(RandomMode::Mono);

        let before_steps = shared.pattern().steps;
        click(&ctx, &mut panel, &shared, at);
        let mono = *shared.pattern();
        assert_eq!(
            mono.steps, before_steps,
            "{kind:?}: MONO leaves the step half alone"
        );
        assert_eq!(
            mono.note_count(),
            mono.len(),
            "{kind:?}: MONO writes one note per cell at full density"
        );
        let mut starts = std::collections::BTreeSet::new();
        for note in mono.notes() {
            assert_eq!(note.length, 1, "{kind:?}: MONO notes are one cell");
            assert!(
                (36..=59).contains(&note.midi()),
                "{kind:?}: MONO wrote MIDI {} outside C2-B3",
                note.midi()
            );
            assert!(note.audible(), "{kind:?}: MONO wrote a silent note");
            assert!(
                starts.insert(note.start),
                "{kind:?}: two MONO notes start on cell {}",
                note.start
            );
        }
        assert_eq!(starts.len(), mono.len(), "{kind:?}: every cell sounds");

        shared.set_random_mode(RandomMode::Poly);
        click(&ctx, &mut panel, &shared, at);
        let poly = *shared.pattern();
        assert_eq!(
            poly.steps, before_steps,
            "{kind:?}: POLY leaves the step half alone"
        );
        assert_eq!(
            poly.note_count(),
            3 * poly.len(),
            "{kind:?}: POLY writes a triad per cell at full density"
        );
        for cell in 0..poly.len() {
            let chord: Vec<_> = poly
                .notes()
                .filter(|note| usize::from(note.start) == cell)
                .collect();
            assert_eq!(chord.len(), 3, "{kind:?}: cell {cell} is not a triad");
            assert!(
                chord.iter().all(|note| note.length == 1),
                "{kind:?}: cell {cell}'s chord does not fill the cell"
            );
            assert!(
                chord.iter().all(|note| note.audible()),
                "{kind:?}: cell {cell} wrote a silent chord tone"
            );
        }
    }
}

#[test]
fn the_octave_well_sits_right_of_the_arrows_and_follows_the_pattern() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let b = pattern_box::layout(&layout(screen()), DeviceKind::Acid);
    let down = b.octave_down;
    let readout = b.octave_display;
    let up = b.octave_up;
    assert_eq!(down.left(), up.left(), "the arrows share a column");
    assert!(!down.intersects(up), "the arrows are stacked");
    assert!(down.right() <= readout.left() && up.right() <= readout.left());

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
    assert_eq!(pattern_box::octave_value(&Pattern::empty(), false), None);
}

#[test]
fn drum_now_rolls_hits_or_reshuffles_the_mapping_under_swap() {
    use acid_core::drums::Drum;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    shared.set_pattern(std::sync::Arc::new(Pattern::empty()));

    // SWAP off: NOW rolls the bar's hit masks at DENSITY. Zero leaves the one guaranteed plain KICK on step 0.
    shared.set_random_density(0.0);
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.now.center(),
        Modifiers::default(),
    );
    let rolled = *shared.pattern();
    assert_eq!(
        rolled.steps[0].hits,
        Drum::Kick.bit(),
        "zero density leaves the guaranteed KICK on step 0"
    );
    assert_eq!(rolled.steps[0].accents, 0, "the guaranteed hit is plain");
    assert!(rolled.steps[0].on);
    assert!(
        rolled.steps[1..16]
            .iter()
            .all(|step| step.hits == 0 && !step.on),
        "nothing else landed at zero density"
    );
    assert!(panel.dirty, "a hit roll marks the session dirty");
    assert_eq!(
        shared.drum_mapping(),
        Drum::ALL,
        "a hit roll leaves the mapping alone"
    );

    // SWAP on: NOW reshuffles the mapping and leaves both the pattern and the dirty bit alone.
    shared.set_drum_swap_mode(true);
    panel.dirty = false;
    panel.clear_armed_at = Some(std::time::Instant::now());
    let before = *shared.pattern();
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.now.center(),
        Modifiers::default(),
    );
    assert_eq!(
        *shared.pattern(),
        before,
        "SWAP NOW leaves the pattern alone"
    );
    assert_ne!(
        shared.drum_mapping(),
        Drum::ALL,
        "SWAP NOW reshuffles the drum mapping"
    );
    assert!(!panel.dirty, "SWAP NOW is runtime state, not a saved edit");
    assert!(
        panel.clear_armed_at.is_some(),
        "SWAP NOW leaves an armed CLEAR alone"
    );
    let mut seen = 0u32;
    for drum in shared.drum_mapping() {
        let bit = 1u32 << drum.index();
        assert_eq!(seen & bit, 0, "SWAP NOW repeated a voice");
        seen |= bit;
    }
    assert_eq!(seen, u32::from(u16::MAX), "SWAP NOW maps every voice once");

    // SWAP off again: DENSITY 1 fills every voice on every step and dirties.
    shared.set_drum_swap_mode(false);
    shared.set_random_density(1.0);
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.now.center(),
        Modifiers::default(),
    );
    assert!(
        shared
            .pattern()
            .iter()
            .all(|step| step.hits == u16::MAX && step.on),
        "density 1 strikes every voice on every step"
    );
    assert!(panel.dirty);
}

#[test]
fn drum_now_with_swap_off_disarms_an_armed_clear() {
    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    shared.set_pattern(std::sync::Arc::new(Pattern::empty()));
    shared.set_drum_swap_mode(false);
    shared.set_random_density(0.0);
    panel.clear_armed_at = Some(std::time::Instant::now());

    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.now.center(),
        Modifiers::default(),
    );

    assert!(
        panel.clear_armed_at.is_none(),
        "a hit roll changed the pattern, so an armed CLEAR is stale"
    );
    assert!(panel.dirty, "the hit roll is a saved edit");
}
