//! The CLEAR button: emptying the pattern is the one action on the panel with no undo, so it takes two clicks.

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::layout;
use acid_core::pattern::{Grid, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Modifiers, Pos2};

mod common;
use common::*;

/// CLEAR sits at the left cluster's end, beside the octave keys: asked for by name from the row's catalogue.
fn clear_centre() -> Pos2 {
    acid_app::ui::perform::cell(
        acid_app::ui::layout::layout(screen()).perform.area,
        acid_app::ui::perform::Perform::Clear,
    )
    .center()
}

fn step_centre(index: usize) -> Pos2 {
    acid_app::ui::layout::step_cells(layout(screen()).steps, Grid::Sixteenth.steps_per_bar())[index]
        .center()
}

fn lit_shared() -> std::sync::Arc<SharedState> {
    let shared = SharedState::new();
    for index in 0..Grid::Sixteenth.steps_per_bar() {
        shared.set_step(index, Step::note(Pitch::C, 0));
    }
    shared
}

#[test]
fn clearing_takes_two_clicks_and_empties_the_pattern() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();

    click_with(
        &ctx,
        &mut panel,
        &shared,
        clear_centre(),
        Modifiers::default(),
    );
    assert!(
        shared.pattern().steps.iter().any(|step| step.on),
        "one click must not empty the pattern"
    );
    assert!(
        panel.clear_armed_at.is_some(),
        "the first click arms the button"
    );

    click_with(
        &ctx,
        &mut panel,
        &shared,
        clear_centre(),
        Modifiers::default(),
    );
    assert!(
        shared.pattern().steps.iter().all(|step| !step.on),
        "the second click empties the pattern"
    );
    assert!(panel.clear_armed_at.is_none(), "and disarms again");
}

#[test]
fn a_step_edit_disarms_a_pending_clear() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();

    click_with(
        &ctx,
        &mut panel,
        &shared,
        clear_centre(),
        Modifiers::default(),
    );
    assert!(panel.clear_armed_at.is_some());

    // Any edit makes a pending clear stale, or the second click would throw away the edit as well.
    click_with(
        &ctx,
        &mut panel,
        &shared,
        step_centre(4),
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    );
    assert!(
        panel.clear_armed_at.is_none(),
        "editing a step must disarm the button"
    );
    assert!(
        shared.pattern().steps.iter().any(|step| step.on),
        "nothing was cleared"
    );
}

#[test]
fn a_click_on_the_panel_elsewhere_leaves_the_pattern_alone() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();

    click_with(
        &ctx,
        &mut panel,
        &shared,
        step_centre(4),
        Modifiers::default(),
    );
    assert!(panel.clear_armed_at.is_none(), "selecting is not clearing");
    assert!(shared.pattern().iter().all(|step| step.on));
}

#[test]
fn the_clear_button_sits_where_the_layout_says() {
    // Cheap guard for the harness: a button outside the window could never be clicked.
    let cell = acid_app::ui::perform::cell(
        acid_app::ui::layout::layout(screen()).perform.area,
        acid_app::ui::perform::Perform::Clear,
    );
    assert!(screen().contains_rect(cell));
    assert!(
        acid_app::ui::layout::layout(screen())
            .perform
            .area
            .contains_rect(cell),
        "CLEAR belongs to the performance row now"
    );
}

/// An armed CLEAR is disarmed by anything that changes the pattern. A roll is the one that costs most if it is not: the second
/// click would empty the line that has just landed rather than the one the player armed it against.
#[test]
fn a_roll_disarms_an_armed_clear() {
    let now = std::time::Instant::now();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    click_with(
        &ctx,
        &mut panel,
        &shared,
        clear_centre(),
        Modifiers::default(),
    );
    assert!(
        acid_app::ui::clear::is_armed(panel.clear_armed_at, now),
        "the first click arms it"
    );

    let l = acid_app::ui::layout::layout(screen());
    let randomise = acid_app::ui::layout::control_rect(
        acid_app::ui::random_box::layout(&l, acid_app::device::DeviceKind::Acid).now,
    )
    .center();
    click_with(&ctx, &mut panel, &shared, randomise, Modifiers::default());
    assert!(
        !acid_app::ui::clear::is_armed(panel.clear_armed_at, now),
        "a roll changes the pattern, so the arm is stale"
    );

    // The next CLEAR click arms again rather than emptying the line the roll just wrote.
    click_with(
        &ctx,
        &mut panel,
        &shared,
        clear_centre(),
        Modifiers::default(),
    );
    assert!(
        shared.pattern().steps.iter().any(|step| step.on),
        "the rolled line is still there"
    );
}
