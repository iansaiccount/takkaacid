//! Hover help: on by default, and the controls that are teachable say so when the pointer rests on them.
//!
//! The TIPS and AUTO keys used to live in the top strip and were clicked from here. Both are now switches in the settings
//! card, and `settings_live` clicks them there; what stays here is that the help is on to begin with and the readouts
//! still answer the pointer.

use std::sync::Arc;

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use eframe::egui::Context;

mod common;
use common::*;

#[test]
fn the_help_is_on_when_the_app_opens() {
    assert!(
        PanelState::default().tooltips,
        "a player should not have to find the switch to be told what things do"
    );
}

/// `body` is a phrase from the tip's *body*, not its title: the panel paints `TEMPO -` and `TEMPO +` on its transport
/// keys, so matching the title alone proves nothing about a tooltip.
#[test]
fn the_two_readouts_answer_the_pointer() {
    // A readout is a control here — both are teachable — so both explain themselves on hover. The pointer settles on the
    // first frame and then stays: egui waits for the hand to stop moving before it shows a tooltip, so a PointerMoved
    // every frame at one position keeps it away (this test used to pass on the panel's own `TEMPO -` caption).
    let l = acid_app::ui::layout::layout(screen());
    for (rect, body) in [
        (
            acid_app::ui::panel::tempo_display_rect(l.top),
            "How fast the sequencer runs",
        ),
        (
            acid_app::ui::panel::pattern_display_rect(l.top),
            "Which pattern is playing",
        ),
    ] {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        let at = rect.center();
        let seen = hover(&ctx, &mut panel, &shared, screen(), at);
        assert!(
            seen.iter().any(|text| text.contains(body)),
            "the {body:?} readout showed no help; painted: {seen:?}"
        );
    }
}

/// The switch that silences the help lives in the settings card now. What this pins is what the switch *does*: with it
/// off, the readouts stop answering the pointer — same pointer, same frames, no tip. Whether the flag reaches disk is
/// `persist`'s business (`SavedState::tooltips`), not the panel's; the test this replaces asserted only the two fields it
/// had just set itself, which is no test at all.
#[test]
fn the_help_switch_silences_the_hints() {
    let l = acid_app::ui::layout::layout(screen());
    let at = acid_app::ui::panel::tempo_display_rect(l.top).center();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        tooltips: false,
        ..PanelState::default()
    };

    // The same hover technique as the test above, so this proves the switch is what silences the tip rather than the
    // pointer never having settled.
    let seen = hover(&ctx, &mut panel, &shared, screen(), at);

    assert!(
        !seen
            .iter()
            .any(|text| text.contains("How fast the sequencer runs")),
        "help that is turned off must not talk: {seen:?}"
    );
}

/// The strip's cell does two jobs — a click shows that device, a drag moves it — so its help has to say both. Round 05 taught
/// the cell the drag and left the words describing only the click, and the catalogue test alone cannot catch that: what a player
/// reads is what the panel *paints*, which is the tooltip layer, not the table.
#[test]
fn the_strip_cell_says_it_drags_as_well_as_clicks() {
    let l = acid_app::ui::layout::layout(screen());
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    // The strip paints a cell per device and the layout cannot know the count, so the panel declares one: a first run's rack.
    panel.strip.cells = vec![acid_app::ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
    }];
    let Some(cell) = acid_app::ui::layout::strip_cells(l.strip, 1)
        .first()
        .copied()
    else {
        panic!("the strip has a cell for one device");
    };
    let at = cell.center();

    let seen = hover(&ctx, &mut panel, &shared, screen(), at);

    let help = seen
        .iter()
        .find(|text| text.contains("DEVICE"))
        .unwrap_or_else(|| panic!("the strip cell showed no help; painted: {seen:?}"));
    assert!(help.contains("Click"), "the click is not named: {help:?}");
    assert!(help.contains("Drag"), "the drag is not named: {help:?}");
}

#[test]
fn the_midi_effect_row_answers_the_pointer() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(acid_app::effects::EffectKind::MidiDelay);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = acid_app::ui::mixer_panel::band_rects(
        acid_app::ui::layout::mixer_areas(acid_app::ui::layout::layout(design_screen()).knobs.area)
            .band,
    );
    let column = acid_app::ui::mixer_panel::Column::Slot(0).index();
    let at = band.columns[column][0].heading.center();
    let seen = hover(&ctx, &mut panel, &shared, design_screen(), at);
    assert!(
        seen.iter().any(|text| text.contains("EFFECT")),
        "the heading explains the picker door: {seen:?}"
    );
    assert!(
        seen.iter()
            .any(|text| text.contains(acid_app::effects::EffectKind::MidiDelay.says())),
        "and the kind's own sentence: {seen:?}"
    );
}
