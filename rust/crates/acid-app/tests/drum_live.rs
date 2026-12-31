//! The drum machine's face: a grid of sixteen voices against the sixteen steps, the selected voice's dials, the filter key
//! and `HIT` — drawn on the panel in place of the 303's rows.
//!
//! Every test here drives the real `draw_panel` through `RawInput` frames, because the grid's behaviour *is* its geometry:
//! a click lands where the pointer is, and the dials turn the voice the label selected.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::knobs::Knob;
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::midi::route::InputFilter;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::dispatch::{self, Handled, KeyPress};
use acid_app::ui::drum_panel::{self, Dial, DrumKey};
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::learn::Step as LearnStep;
use acid_app::ui::shortcuts::Shortcut;
use acid_app::ui::strip::StripCell;
use acid_app::ui::theme::{self, DESIGN_SIZE};
use acid_app::ui::tips;
use acid_app::ui::{arrow_selector, device_box, pattern_box, random_box};
use acid_core::bank::PatternBank;
use acid_core::drums::{Drum, Drums, FilterKind, KitVoice};
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{self, Context, Event, FullOutput, Key, Modifiers, Pos2, Rect, Shape, vec2};

mod common;
use common::*;
// This file's window is the design size: the grid's behaviour is its geometry, and it is read off the picture.
use common::design_screen as screen;

fn run(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> FullOutput {
    run_frame(ctx, screen_rect, panel, shared, events)
}

/// A frame with nothing happening — the warm-up every first hit needs, and a way to paint a state.
fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run(ctx, screen(), panel, shared, vec![])
}

fn key_press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// The same press, flagged as the repeat a held key sends: `dispatch::presses` lets an arrow's repeat through, and a held
/// `down` is meant to keep walking the grid.
fn key_repeat(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers,
    }
}

fn key_release(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

/// One key press, through the two calls `main` makes: the frame's events become presses (`dispatch::presses`), and each
/// press is resolved (`dispatch::handle`). The shortcuts and the step editor do not run inside `draw_panel`, so this is the
/// seam a test presses — the same one `tests/settings_live.rs` uses.
fn voice_press(
    panel: &mut PanelState,
    shared: &SharedState,
    bank: &mut PatternBank,
    key: Key,
    shift: bool,
) -> Handled {
    let mut handled = Handled::Nothing;
    let kind = panel.showing_kind();
    for press in dispatch::presses(
        &[key_press(
            key,
            Modifiers {
                shift,
                ..Modifiers::default()
            },
        )],
        kind,
        false,
    ) {
        handled = dispatch::handle(press, panel, shared, bank);
    }
    handled
}

/// A settled pointer, a press and a release at the design size: the click `common` drives, at the window the grid is drawn in.
fn click_at_design(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    mods: Modifiers,
) {
    click_in(ctx, screen(), panel, shared, at, mods);
}

/// The filter picker's up or down arrow at the design size.
fn filter_arrow(up: bool) -> Pos2 {
    let arrows = arrow_selector::layout(drum_panel::filter_selector(&layout(screen())));
    if up { arrows.up } else { arrows.down }.center()
}
/// The panel showing one drum device: `main` fills the strip from the rack, so this is the same mirror it would fill.
fn drum_panel_state() -> PanelState {
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "DRUMS 1".to_string(),
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
        kind: DeviceKind::Drums,
    }];
    panel.strip.selected = 0;
    panel
}

/// The same panel showing an acid device, for the rows a drum face must not draw.
fn acid_panel_state() -> PanelState {
    let mut panel = drum_panel_state();
    panel.strip.cells[0].kind = DeviceKind::Acid;
    panel
}

/// Every filled rectangle and its colour: the face, the wells, the grid's squares, the plate.
fn fills(output: &FullOutput) -> Vec<(Rect, egui::Color32)> {
    fn walk(shape: &Shape, out: &mut Vec<(Rect, egui::Color32)>) {
        match shape {
            Shape::Rect(rect) if rect.fill != egui::Color32::TRANSPARENT => {
                out.push((rect.rect, rect.fill));
            }
            Shape::Circle(circle) => out.push((
                Rect::from_center_size(
                    circle.center,
                    vec2(circle.radius * 2.0, circle.radius * 2.0),
                ),
                circle.fill,
            )),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every stroked rectangle with the stroke it was drawn in, so a test can ask where one was drawn and in what ink.
fn strokes_with_ink(output: &FullOutput) -> Vec<(Rect, egui::Stroke)> {
    fn walk(shape: &Shape, out: &mut Vec<(Rect, egui::Stroke)>) {
        match shape {
            Shape::Rect(rect) if rect.fill == egui::Color32::TRANSPARENT => {
                out.push((rect.rect, rect.stroke))
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every stroked rectangle — a beat frame, a key's border — so a test can ask where one was drawn.
fn strokes(output: &FullOutput) -> Vec<Rect> {
    strokes_with_ink(output)
        .into_iter()
        .map(|(rect, _)| rect)
        .collect()
}

/// Whether a stroked rect is the one painted on `rect` (a shape may shrink by a pixel or two).
fn framed(stroked: &[Rect], rect: Rect) -> bool {
    stroked.iter().any(|painted| {
        (painted.center() - rect.center()).length() < 1.5
            && (painted.width() - rect.width()).abs() < 4.0
            && (painted.height() - rect.height()).abs() < 4.0
    })
}

/// Every line of text the face drew, with the colour it was drawn in.
fn texts(output: &FullOutput) -> Vec<(String, egui::Color32)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, egui::Color32)>) {
        match shape {
            Shape::Text(text) => out.push((text.galley.text().to_string(), text.fallback_color)),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The fill painted exactly on `rect`, if the frame painted one there.
fn fill_at(filled: &[(Rect, egui::Color32)], rect: Rect) -> Option<egui::Color32> {
    filled
        .iter()
        .find(|(painted, _)| {
            (painted.left() - rect.left()).abs() < 0.5
                && (painted.top() - rect.top()).abs() < 0.5
                && (painted.width() - rect.width()).abs() < 0.5
                && (painted.height() - rect.height()).abs() < 0.5
        })
        .map(|(_, colour)| *colour)
}

#[test]
fn the_face_names_the_kit_in_the_device_box_and_the_card_still_names_it() {
    // The kit picker in the DEVICE box's patch cell names the kit the machine plays, and the card's `KIT` row still names
    // it too. The face does not print a `KIT ...` caption over the dials.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    panel.kit_names.insert(1, shared.kit().name.clone());
    let fresh = shared.kit().name.clone();
    let placed = painted_text_rects(&paint(&ctx, &mut panel, &shared));
    let l = layout(screen());
    let picker = device_box::layout(&l).patch;
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == &fresh && picker.expand(1.0).contains_rect(*rect)),
        "the kit picker shows the current kit {fresh:?}: {placed:?}"
    );
    let painted = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !painted.iter().any(|text| text.starts_with("KIT ")),
        "the face paints a KIT caption: {painted:?}"
    );
    assert!(
        painted.iter().any(|text| text == "KICK"),
        "the selected voice's grid row still labels it: {painted:?}"
    );

    let kit = acid_app::kits::factory_kits(48_000.0)
        .into_iter()
        .next()
        .expect("the first factory kit");
    let name = kit.name.clone();
    shared.adopt_kit(kit);
    panel.kit_names.insert(1, name.clone());
    let placed = painted_text_rects(&paint(&ctx, &mut panel, &shared));
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == &name && picker.expand(1.0).contains_rect(*rect)),
        "the kit picker follows the adopted kit {name:?}: {placed:?}"
    );

    // The card's `KIT` row still names the kit the device plays.
    panel.device_card.open = Some(0);
    panel.device_card.offer(
        "DRUMS 1",
        DeviceKind::Drums,
        &InputFilter::everything(),
        Vec::new(),
    );
    panel.device_card.kit_from(&name);
    let painted = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        painted.iter().any(|text| text == "KIT"),
        "the card captions its kit row: {painted:?}"
    );
    assert!(
        painted.contains(&name),
        "the card's KIT row names {name}: {painted:?}"
    );
}

#[test]
fn the_grid_has_sixteen_labelled_rows_and_sixteen_cells() {
    // The grid is the catalogue's shape, not a second sixteen written down beside it.
    assert_eq!(Drum::ALL.len(), 16);
    assert_eq!(Grid::Sixteenth.steps_per_bar(), 16);

    let l = layout(screen());
    let grid = drum_panel::grid_area(&l);
    let mut rows: Vec<Rect> = Vec::new();
    for drum in Drum::ALL {
        let row = drum_panel::row_band(&l, drum);
        assert!(grid.contains_rect(row), "{drum:?}'s row escapes the grid");
        let label = drum_panel::label_rect(&l, drum);
        assert!(row.contains_rect(label), "{drum:?}'s label escapes its row");
        let group = drum_panel::group_rect(&l, drum);
        assert!(
            row.contains_rect(group),
            "{drum:?}'s group button escapes its row"
        );
        assert!(
            group.width() > 0.0 && group.height() > 0.0,
            "{drum:?}'s group button has no area: {group:?}"
        );
        assert!(
            group.right() < label.left(),
            "{drum:?}: the group button overlaps its label"
        );
        assert!(
            label.right()
                <= drum_panel::cell_rect(&l, drum, 0, Grid::Sixteenth.steps_per_bar()).left()
                    + 0.01,
            "{drum:?}'s label overlaps the first cell"
        );
        for step in 0..Grid::Sixteenth.steps_per_bar() {
            let cell = drum_panel::cell_rect(&l, drum, step, Grid::Sixteenth.steps_per_bar());
            assert!(
                row.contains_rect(cell),
                "{drum:?}'s step {step} escapes its row"
            );
            assert!(cell.width() > 0.0 && cell.height() > 0.0);
        }
        if let Some(previous) = rows.last() {
            assert!(
                previous.bottom() <= row.top() + 0.01,
                "two rows share a line"
            );
        }
        rows.push(row);
    }

    // And the frame paints every label once: with the caption gone, each voice is named only by its grid row.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let painted = painted_text(&paint(&ctx, &mut panel, &shared));
    for drum in Drum::ALL {
        let count = painted.iter().filter(|text| *text == drum.label()).count();
        assert_eq!(
            count, 1,
            "{drum:?} is labelled {count} times, not 1: {painted:?}"
        );
    }
}

#[test]
fn a_click_arms_a_voice_on_a_step() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::cell_rect(&l, Drum::Snare, 4, Grid::Sixteenth.steps_per_bar()).center(),
        Modifiers::default(),
    );

    let step = shared.pattern().steps[4];
    assert!(step.is_hit(Drum::Snare), "the voice is on the step");
    assert!(step.on, "a drum step sounds because a voice does");
    assert!(panel.dirty, "the pattern is in the save file");
}

#[test]
fn a_shift_click_accents_it() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::cell_rect(&l, Drum::Kick, 2, Grid::Sixteenth.steps_per_bar()).center(),
        shift,
    );

    let step = shared.pattern().steps[2];
    assert!(step.is_hit(Drum::Kick));
    assert!(step.is_accented(Drum::Kick), "shift is the accent gesture");
    assert!(
        !shared.pattern().steps[1].is_hit(Drum::Kick),
        "no neighbour moved"
    );
}

#[test]
fn clicking_a_voices_label_selects_without_sounding_it() {
    // The label selects the voice for the dials, and that is all: a selection is not a hit, and `HIT` is how a voice is
    // heard. (It used to audition, added when a machine could arrive with no kit and one click was the only way to find out
    // which row was silent; the kit arrives now, and the player hears an unsolicited hit on every row they click.)
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    shared.take_audition();

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Snare).center(),
        Modifiers::default(),
    );

    assert_eq!(panel.drum.selected, Drum::Snare, "the label still selects");
    assert_eq!(
        shared.take_audition(),
        None,
        "a selection is not a hit; `HIT` plays the selected voice"
    );

    // A `SHIFT`-click is still the mute: a mute is not a sound, and neither is a selection.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Clap).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(shared.take_audition(), None, "a mute is not a preview");
    assert_eq!(panel.drum.selected, Drum::Snare, "a mute does not select");
}

#[test]
fn clicking_a_label_selects_that_voice_for_the_knobs() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    // A value the Kick does not have, so the dials can only be reading the selected voice.
    let mut kit = (*shared.kit()).clone();
    kit.voices[Drum::Clap.index()].cutoff = 0.25;
    shared.set_kit(Arc::new(kit));

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Clap).center(),
        Modifiers::default(),
    );

    assert_eq!(
        panel.drum.selected,
        Drum::Clap,
        "the label selects the voice"
    );
    let kit = shared.kit();
    let voice = &kit.voices[Drum::Clap.index()];
    for knob in Knob::ALL {
        let dial = Dial::for_knob(knob);
        assert!(
            (panel.knobs[knob.index()] - dial.read(voice)).abs() < 1e-6,
            "{dial:?} does not show the clap's value"
        );
    }
    assert!(
        (panel.knobs[Knob::Decay.index()] - 0.25).abs() < 1e-6,
        "CUT OFF is the clap's own cutoff, at the 303's DECAY slot"
    );

    // The selected voice is named on its row; the caption over the dials is gone.
    let painted = painted_text(&paint(&ctx, &mut panel, &shared));
    assert_eq!(
        painted.iter().filter(|text| *text == "CLAP").count(),
        1,
        "the voice is named on its row only: {painted:?}"
    );
}

#[test]
fn a_shift_click_on_a_label_mutes_the_row_and_the_mask() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert_eq!(shared.drum_mute.load(Ordering::Relaxed), 0);
    // An accented clap on step 1, so the row has an accent to lose.
    let mut struck = shared.pattern().steps[0];
    struck.hit(Drum::Clap, true);
    shared.set_step(0, struck);
    let cell = drum_panel::cell_rect(&l, Drum::Clap, 0, Grid::Sixteenth.steps_per_bar());
    let accent = theme::palette(Scheme::Black).led_accent;
    let dim = theme::palette(Scheme::Black).silkscreen_dim;
    assert_eq!(
        fill_at(&fills(&paint(&ctx, &mut panel, &shared)), cell),
        Some(accent),
        "an accented strike is the accent before the mute"
    );

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Clap).center(),
        shift,
    );

    let bit = 1u32 << Drum::Clap.index();
    assert_eq!(
        shared.drum_mute.load(Ordering::Relaxed) & bit,
        bit,
        "the live mute is the state's mask"
    );
    assert_eq!(panel.drum.selected, Drum::Kick, "a mute does not select");
    assert!(
        !shared.kit().voices[Drum::Clap.index()].mute,
        "the kit's own mute is its starting mask, not the panel's mute"
    );

    // The row says it: a muted label prints dim, and its accented strike keeps its square but loses the accent.
    let output = paint(&ctx, &mut panel, &shared);
    let painted = texts(&output);
    let label = painted
        .iter()
        .find(|(text, _)| text == "CLAP")
        .unwrap_or_else(|| panic!("the row is labelled: {painted:?}"));
    assert_eq!(
        label.1,
        theme::palette(Scheme::Black).silkscreen_dim,
        "a muted voice's label is dim"
    );
    assert_eq!(
        fill_at(&fills(&output), cell),
        Some(dim),
        "a muted row keeps its strike readable and loses the accent"
    );
}

/// The text painted inside `rect` this frame, if any landed there.
fn text_in(output: &FullOutput, rect: Rect) -> Option<String> {
    let band = rect.expand(1.0);
    painted_text_rects(output)
        .into_iter()
        .find(|(painted, _)| band.contains_rect(*painted))
        .map(|(_, text)| text)
}

#[test]
fn the_group_button_cycles_off_1_2_3_4_and_copies_a_factory_kit() {
    // Every row has a group button on its left, showing `OFF` and cycling 1, 2, 3, 4 and back. The first click on a factory or
    // Init kit copies it under a free name through `kits::edit`, exactly like a dial move.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    // Another voice selected, so the click proves it does not move the selection.
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    shared.take_audition();
    let l = layout(screen());
    let button = drum_panel::group_rect(&l, Drum::Kick);
    let initial = shared.kit().name.clone();
    assert_eq!(
        text_in(&paint(&ctx, &mut panel, &shared), button).as_deref(),
        Some("OFF"),
        "a voice arrives ungrouped"
    );

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        button.center(),
        Modifiers::default(),
    );
    assert_eq!(shared.kit().voices[Drum::Kick.index()].group, 1);
    let copied = shared.kit().name.clone();
    assert_ne!(
        copied, initial,
        "the first click on a factory or Init kit copies it"
    );
    assert!(
        panel.kit_dirty.contains(&1),
        "the copy is owed a folder write"
    );
    assert!(panel.dirty, "the kit travelled into the session");
    assert_eq!(
        panel.drum.selected,
        Drum::Snare,
        "a group click does not select the row's voice"
    );
    assert_eq!(shared.drum_voice(), Drum::Snare);
    assert_eq!(shared.take_audition(), None, "a group click is not a hit");
    assert_eq!(
        text_in(&paint(&ctx, &mut panel, &shared), button).as_deref(),
        Some("1")
    );

    for (clicks, expected) in [(2u8, 2u8), (3, 3), (4, 4)] {
        click_at_design(
            &ctx,
            &mut panel,
            &shared,
            button.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.kit().voices[Drum::Kick.index()].group,
            expected,
            "click {clicks} lands on group {expected}"
        );
        assert_eq!(
            shared.kit().name,
            copied,
            "the copy already exists, so later clicks edit it in place"
        );
        let output = paint(&ctx, &mut panel, &shared);
        let shown = text_in(&output, button);
        assert_eq!(shown.as_deref(), Some(expected.to_string().as_str()));
    }

    // The fifth click wraps back to OFF rather than opening a fifth group.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        button.center(),
        Modifiers::default(),
    );
    assert_eq!(shared.kit().voices[Drum::Kick.index()].group, 0);
    assert_eq!(
        text_in(&paint(&ctx, &mut panel, &shared), button).as_deref(),
        Some("OFF")
    );
}

#[test]
fn the_group_button_edits_the_mapped_voice_of_its_row() {
    // Like the label's mute and the dials, the group button resolves the row through the SWAP mapping.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    shared.set_drum_mapping(swapped_mapping(Drum::Kick, Drum::OpenHat));

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::group_rect(&l, Drum::Kick).center(),
        Modifiers::default(),
    );

    let kit = shared.kit();
    assert_eq!(
        kit.voices[Drum::OpenHat.index()].group,
        1,
        "row Kick plays OpenHat"
    );
    assert_eq!(
        kit.voices[Drum::Kick.index()].group,
        0,
        "the row's own voice is untouched"
    );
}

#[test]
fn a_learn_in_progress_does_not_turn_the_group_button() {
    // `LEARN` asks for a control to teach, and the group button is not learnable: a click neither cycles the group nor copies
    // a factory kit nor picks a target, and it leaves the session waiting for a control.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let button = drum_panel::group_rect(&l, Drum::Kick);
    let before_group = shared.kit().voices[Drum::Kick.index()].group;
    let before_name = shared.kit().name.clone();
    let before_dirty = panel.dirty;
    // Warm up one frame with the pointer over the button, so egui has seen it hovered.
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(button.center())],
    );
    panel.learn = LearnStep::Choosing;

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        button.center(),
        Modifiers::default(),
    );

    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].group,
        before_group,
        "a learn in progress wrote a group"
    );
    assert_eq!(shared.kit().name, before_name, "a learn copied the kit");
    assert_eq!(panel.dirty, before_dirty, "and marked the session unsaved");
    assert_eq!(
        panel.learn,
        LearnStep::Choosing,
        "the group button is not a learn target"
    );
}

#[test]
fn the_face_paints_from_the_palette() {
    let shared = SharedState::new();
    let l = layout(screen());
    let accent_cell = drum_panel::cell_rect(&l, Drum::Kick, 0, Grid::Sixteenth.steps_per_bar());
    shared.set_step(0, {
        let mut step = shared.pattern().steps[0];
        step.hit(Drum::Kick, true);
        step
    });

    let painted = |scheme: Scheme| {
        let mut panel = drum_panel_state();
        panel.scheme = scheme;
        let ctx = Context::default();
        let output = paint(&ctx, &mut panel, &shared);
        let colour = fill_at(&fills(&output), accent_cell)
            .unwrap_or_else(|| panic!("the accented cell was not painted in {scheme:?}"));
        (colour, theme::palette(scheme).led_accent)
    };

    let (dark, dark_accent) = painted(Scheme::Black);
    let (light, light_accent) = painted(Scheme::ChoirPastel);
    assert_eq!(dark, dark_accent, "the strike uses the face's accent");
    assert_eq!(light, light_accent, "and the light scheme's own");
    assert_ne!(
        dark, light,
        "the same frame under two schemes must paint different ink"
    );
}

#[test]
fn the_selected_row_is_plated() {
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    panel.drum.selected = Drum::Kick;
    shared.set_drum_voice(Drum::Kick);
    let l = layout(screen());
    let ctx = Context::default();
    let output = paint(&ctx, &mut panel, &shared);
    let painted = fills(&output);
    let accent = theme::palette(Scheme::Black).led_accent;

    assert_eq!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Kick)),
        Some(accent),
        "the selected voice's label is a lit plate"
    );
    assert_ne!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Snare)),
        Some(accent),
        "and no other row's label is"
    );
    // The row itself carries a faint band of the same accent, derived from the palette at a fraction of its opacity.
    let band = egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
    assert_eq!(
        fill_at(&painted, drum_panel::row_band(&l, Drum::Kick)),
        Some(band),
        "the selected row is banded"
    );
    assert_ne!(
        fill_at(&painted, drum_panel::row_band(&l, Drum::Snare)),
        Some(band),
        "and no other row is"
    );
}

/// The grid's beat frames: every fourth column outlined, so a player finds the beat without counting squares.
#[test]
fn every_fourth_column_is_framed() {
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let ctx = Context::default();
    let stroked = strokes(&paint(&ctx, &mut panel, &shared));

    assert!(
        framed(
            &stroked,
            drum_panel::cell_rect(&l, Drum::Kick, 0, Grid::Sixteenth.steps_per_bar())
        ),
        "the downbeat is framed"
    );
    assert!(
        framed(
            &stroked,
            drum_panel::cell_rect(&l, Drum::Snare, 4, Grid::Sixteenth.steps_per_bar())
        ),
        "and every fourth column on every row is"
    );
    assert!(
        !framed(
            &stroked,
            drum_panel::cell_rect(&l, Drum::Kick, 1, Grid::Sixteenth.steps_per_bar())
        ),
        "an off-beat cell is not framed"
    );
}

#[test]
fn a_click_lands_on_the_step_under_the_pointer_while_the_line_runs() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());

    // One painted frame, so the panel's mirror is a frame behind what follows.
    let _ = paint(&ctx, &mut panel, &shared);
    // The line is on step 8, and the engine has just put a kick on step 4 — the step the pointer is over. The panel's
    // mirror still says step 4 is empty, which is what makes this the input class the happy path never reaches.
    shared.position.store(7, Ordering::Relaxed);
    let mut engine_step = shared.pattern().steps[3];
    engine_step.hit(Drum::Kick, false);
    shared.set_step(3, engine_step);

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::cell_rect(&l, Drum::Snare, 3, Grid::Sixteenth.steps_per_bar()).center(),
        Modifiers::default(),
    );

    let pattern = shared.pattern();
    assert!(
        pattern.steps[3].is_hit(Drum::Snare),
        "the hit landed on the step under the pointer"
    );
    assert!(
        pattern.steps[3].is_hit(Drum::Kick),
        "the write started from the pattern as it is, not the stale mirror"
    );
    assert!(
        !pattern.steps[7].is_hit(Drum::Snare),
        "nothing was written where the chase had moved to"
    );
}

#[test]
fn the_grid_stays_hittable_at_both_scale_extremes() {
    for factor in [0.65f32, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, DESIGN_SIZE * factor);
        assert!(
            (scale(window) - factor).abs() < 1e-5,
            "{factor}x is not the panel's own clamp"
        );
        let l = layout(window);
        let grid = drum_panel::grid_area(&l);
        assert!(grid.width() > 0.0 && grid.height() > 0.0);
        let mut rows: Vec<Rect> = Vec::new();
        for drum in Drum::ALL {
            let row = drum_panel::row_band(&l, drum);
            assert!(
                grid.contains_rect(row),
                "{factor}x: {drum:?}'s row escapes the grid"
            );
            let label = drum_panel::label_rect(&l, drum);
            assert!(
                row.contains_rect(label),
                "{factor}x: {drum:?}'s label escapes its row"
            );
            let group = drum_panel::group_rect(&l, drum);
            assert!(
                row.contains_rect(group),
                "{factor}x: {drum:?}'s group button escapes its row"
            );
            assert!(
                group.width() > 0.0 && group.height() > 0.0,
                "{factor}x: {drum:?}'s group button has no area: {group:?}"
            );
            assert!(
                group.right() < label.left(),
                "{factor}x: {drum:?}: the group button overlaps its label"
            );
            let first = drum_panel::cell_rect(&l, drum, 0, Grid::Sixteenth.steps_per_bar());
            assert!(
                label.right() <= first.left() + 0.01
                    || label.top() >= first.bottom()
                    || label.bottom() <= first.top(),
                "{factor}x: {drum:?}'s label overlaps the cell beside it"
            );
            for step in 0..Grid::Sixteenth.steps_per_bar() {
                let cell = drum_panel::cell_rect(&l, drum, step, Grid::Sixteenth.steps_per_bar());
                assert!(
                    row.contains_rect(cell),
                    "{factor}x: {drum:?}'s step {step} escapes its row"
                );
                assert!(
                    cell.width() > 8.0 && cell.height() > 8.0,
                    "{factor}x: {drum:?}'s step {step} is too small to hit: {cell:?}"
                );
            }
            if let Some(previous) = rows.last() {
                assert!(
                    previous.bottom() <= row.top() + 0.01,
                    "{factor}x: two rows overlap"
                );
                for step in 0..Grid::Sixteenth.steps_per_bar() {
                    assert!(
                        !label.intersects(drum_panel::cell_rect(
                            &l,
                            Drum::ALL[rows.len() - 1],
                            step,
                            Grid::Sixteenth.steps_per_bar()
                        )),
                        "{factor}x: a label sits on the row above's cells"
                    );
                }
            }
            rows.push(row);
        }
    }
}

#[test]
fn turning_attack_edits_the_selected_voice() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    // Every one of the 303's atomics, so a dial that published through its slot instead of the kit cannot pass by writing a
    // different one than the test happened to watch.
    let atomics: Vec<f32> = Knob::ALL.iter().map(|knob| knob.read(&shared)).collect();
    let before = shared.kit().voices[Drum::Kick.index()].attack_ms;

    let attack = drum_panel::dial_cells(&l)[Knob::Tuning.index()].center();
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(attack)],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(attack, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(attack - vec2(0.0, 18.0))],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(attack - vec2(0.0, 18.0))],
    );

    let voice = shared.kit().voices[Drum::Kick.index()].clone();
    assert!(
        voice.attack_ms > before,
        "dragging ATTACK up must lengthen the hit: {} -> {}",
        before,
        voice.attack_ms
    );
    for (knob, was) in Knob::ALL.iter().zip(atomics) {
        assert!(
            (knob.read(&shared) - was).abs() < 1e-6,
            "the drum's ATTACK wrote the 303's {knob:?}: {was} -> {}",
            knob.read(&shared)
        );
    }
}

#[test]
fn a_learn_in_progress_turns_no_drum_dial() {
    // `LEARN` is on every face and asks the player to click a control. The drum face now has selectable `PerformanceTarget`s,
    // but while a learn pick is in progress its controls must not *turn*: on a factory kit an edit copies the kit under a
    // new name, and a hand that meant to learn must not end up with `808 (2)` and an unsaved session.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let before = shared.kit().voices[Drum::Kick.index()].clone();
    let name = shared.kit().name.clone();
    let attack = drum_panel::dial_cells(&layout(screen()))[Knob::Tuning.index()].center();
    // The first frame settles which device the editor is on, and a device arriving cancels any learn (`draw_panel`), so the
    // `LEARN` is started on the frame after it — which is the order a player's hands arrive in too.
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(attack)],
    );
    panel.learn = acid_app::ui::learn::Step::Choosing;
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(attack, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(attack - vec2(0.0, 24.0))],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(attack - vec2(0.0, 24.0))],
    );
    // The filter key is the other voice edit on that face, and it copies a factory kit for the same reason.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        filter_arrow(true),
        Modifiers::default(),
    );
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        before.filter,
        "a learn in progress switched the voice's filter"
    );

    // ...and the drum `SHUFFLE`, which *can* be taught: it picks the controller instead of turning the swing.
    let swing = shared.swing.get();
    let shuffle = pattern_box::layout(&layout(screen()), DeviceKind::Drums)
        .shuffle
        .center();
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(shuffle)],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(shuffle, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(shuffle - vec2(0.0, 24.0))],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(shuffle - vec2(0.0, 24.0))],
    );
    assert_eq!(
        shared.swing.get(),
        swing,
        "a learn in progress turned the drum SHUFFLE"
    );
    let after = shared.kit().voices[Drum::Kick.index()].clone();
    assert_eq!(
        (after.attack_ms, after.decay_ms, after.cutoff),
        (before.attack_ms, before.decay_ms, before.cutoff),
        "a learn in progress turned the voice"
    );
    assert_eq!(
        shared.kit().name,
        name,
        "a learn in progress copied the kit"
    );
    assert!(
        !panel.dirty,
        "a learn in progress marked the session unsaved"
    );
}

#[test]
fn the_filter_picker_cycles_wraps_and_shows_its_label_and_caption() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    shared.set_drum_voice(Drum::Kick);
    let l = layout(screen());
    let selector = arrow_selector::layout(drum_panel::filter_selector(&l));

    // The picker starts on the voice's filter; up steps LP -> BP -> HP -> LP, wrapping.
    let start = shared.kit().voices[Drum::Kick.index()].filter;
    let mut expected = start;
    for _ in 0..FilterKind::ALL.len() {
        expected = FilterKind::ALL[(expected.index() + 1) % FilterKind::ALL.len()];
        click_at_design(
            &ctx,
            &mut panel,
            &shared,
            selector.up.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.kit().voices[Drum::Kick.index()].filter,
            expected,
            "up steps to the next filter side"
        );
    }
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        start,
        "stepping through every side wraps back to the start"
    );
    // Down steps the other way and wraps too.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        selector.down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        FilterKind::ALL[(start.index() + FilterKind::ALL.len() - 1) % FilterKind::ALL.len()],
        "down from the start wraps to the last side"
    );
    // The value well prints the current label in the accent ink and its caption in the dim silk.
    let current = shared.kit().voices[Drum::Kick.index()].filter;
    let output = paint(&ctx, &mut panel, &shared);
    let placed = painted_text_rects(&output);
    assert!(
        placed.iter().any(|(rect, text)| text == current.label()
            && selector.display.expand(1.0).contains_rect(*rect)),
        "the well shows the current filter label: {placed:?}"
    );
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == "FLT" && selector.display.expand(1.0).contains_rect(*rect)),
        "the well shows the FLT caption: {placed:?}"
    );
    let inks = painted_text_inks(&output);
    assert!(
        inks.iter().any(|(rect, text, ink)| text == current.label()
            && *ink == theme::palette(Scheme::Black).led_accent
            && selector.display.expand(1.0).contains_rect(*rect)),
        "the filter value is in the accent ink: {inks:?}"
    );
    assert!(
        inks.iter().any(|(rect, text, ink)| text == "FLT"
            && *ink == theme::palette(Scheme::Black).silkscreen_dim
            && selector.display.expand(1.0).contains_rect(*rect)),
        "the FLT caption is the dim silk: {inks:?}"
    );
}

#[test]
fn the_filter_picker_wears_a_learn_outline_and_picks_its_target() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    shared.set_drum_voice(Drum::Kick);
    let l = layout(screen());
    let picker = drum_panel::filter_selector(&l);
    let arrows = arrow_selector::layout(picker);
    panel.learn = LearnStep::Choosing;

    let painted = paint(&ctx, &mut panel, &shared);
    let palette = theme::palette(Scheme::Black);
    let bounds = acid_app::ui::panel::learn_highlight_bounds(picker, 1.0);
    assert!(
        strokes_with_ink(&painted).iter().any(|(rect, stroke)| {
            stroke.color == palette.learn_target
                && (rect.min - bounds.min).length() < 1.0
                && (rect.max - bounds.max).length() < 1.0
        }),
        "the filter selector wears its learn outline"
    );

    let before = shared.kit().voices[Drum::Kick.index()].filter;
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        arrows.up.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        LearnStep::Listening(PerformanceTarget::DrumFilter {
            device: DeviceScope::Device(1),
        }),
        "clicking the filter arrow while choosing picks DrumFilter"
    );
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        before,
        "picking the filter target does not switch the voice's filter"
    );
    panel.learn = LearnStep::Idle;
}

#[test]
fn l_b_and_p_choose_the_filter_side() {
    // The filter is one three-way key and each side has a letter under it: `l`, `b` and `p` are the click without the
    // pointer. `h` is the hit's key (the player kept it), so `HP` cannot have its own letter and takes `p`.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    shared.take_audition();

    for (key, kind) in [
        (Key::L, FilterKind::Low),
        (Key::B, FilterKind::Band),
        (Key::P, FilterKind::High),
    ] {
        assert_eq!(
            voice_press(&mut panel, &shared, &mut bank, key, false),
            Handled::Selection,
            "{key:?} is the drum face's key"
        );
        assert_eq!(
            shared.kit().voices[Drum::Snare.index()].filter,
            kind,
            "{key:?} does not pick {kind:?}"
        );
    }
    assert_eq!(
        shared.take_audition(),
        None,
        "choosing a side is an edit, not a sound"
    );

    // The pointer's way to the same key: `click` settles a frame first, so the segment exists before it is hit. One writer,
    // so the two cannot disagree.
    let ctx = Context::default();
    let mut clicked = drum_panel_state();
    clicked.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    click_at_design(
        &ctx,
        &mut clicked,
        &shared,
        filter_arrow(true),
        Modifiers::default(),
    );
    assert_eq!(
        shared.kit().voices[Drum::Snare.index()].filter,
        FilterKind::Low,
        "the click and the letter are one gesture"
    );

    // A learn in progress is picking a control, not turning one: a letter writes nothing, the guard the click keeps. A write
    // of the side the voice already has would still copy a factory kit, so the kit's name is watched as well as its filter.
    let name = shared.kit().name.clone();
    let dirty = panel.dirty;
    panel.learn = acid_app::ui::learn::Step::Choosing;
    for key in [Key::L, Key::B, Key::P] {
        assert_eq!(
            voice_press(&mut panel, &shared, &mut bank, key, false),
            Handled::Refused,
            "{key:?} is still a press the face owns"
        );
        assert_eq!(
            shared.kit().voices[Drum::Snare.index()].filter,
            FilterKind::Low,
            "{key:?} wrote a filter during a learn"
        );
    }
    assert_eq!(shared.kit().name, name, "a learn copied the kit");
    assert_eq!(panel.dirty, dirty, "and marked the session unsaved");
    assert_eq!(
        shared.take_audition(),
        None,
        "and it sounded nothing either"
    );
}

#[test]
fn the_hit_key_auditions_the_selected_voice() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    let l = layout(screen());

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::key_cell(&l, DrumKey::Hit).center(),
        Modifiers::default(),
    );

    assert_eq!(
        shared.take_audition(),
        Some(Drum::Snare),
        "HIT asks for the voice the label selected"
    );
}

#[test]
fn a_drained_hit_lights_the_triggered_row_and_expires() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    // One painted frame first: the first frame that shows a device loads its editor slot and drains stale hits.
    paint(&ctx, &mut panel, &shared);
    let accent = theme::palette(Scheme::Black).led_accent;

    shared.note_drum_hits(Drum::Clap.bit());
    let output = paint(&ctx, &mut panel, &shared);
    let painted = fills(&output);
    assert!(
        panel.drum.flashing(Drum::Clap, Instant::now()),
        "the drained hit flashes the triggered row"
    );
    assert_eq!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Clap)),
        Some(accent),
        "the triggered row's label is a lit accent plate even on an unselected row"
    );
    let row = drum_panel::row_band(&l, Drum::Clap);
    let stroked = strokes_with_ink(&output);
    assert!(
        stroked
            .iter()
            .any(|(rect, stroke)| *rect == row && stroke.color == accent),
        "the triggered row is outlined in the accent: {stroked:?}"
    );
    let bright = egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64);
    assert_eq!(
        fill_at(&painted, row),
        Some(bright),
        "the triggered row band brightens"
    );
    assert_ne!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Snare)),
        Some(accent),
        "an untriggered row keeps its normal label"
    );

    // Expire the pulse: the accent plate and outline go and the row returns to its normal face.
    panel.drum.flash_until[Drum::Clap.index()] = None;
    let output = paint(&ctx, &mut panel, &shared);
    assert!(!panel.drum.flashing(Drum::Clap, Instant::now()));
    let painted = fills(&output);
    assert_ne!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Clap)),
        Some(accent),
        "the expired row's label is no longer the accent plate"
    );
    assert!(
        !strokes_with_ink(&output)
            .iter()
            .any(|(rect, stroke)| *rect == row && stroke.color == accent),
        "the accent row outline is gone"
    );
    assert_ne!(
        fill_at(&painted, drum_panel::label_rect(&l, Drum::Snare)),
        Some(accent),
        "the untriggered row is still its normal face"
    );
}

#[test]
fn hits_while_mixer_or_timeline_hides_the_grid_do_not_flash_on_return() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    paint(&ctx, &mut panel, &shared);
    let accent = theme::palette(Scheme::Black).led_accent;

    // A hit that lands while the mixer covers the grid is discarded, not held until the grid returns.
    shared.note_drum_hits(Drum::Clap.bit());
    panel.mixer = true;
    panel.states = vec![Arc::clone(&shared)];
    paint(&ctx, &mut panel, &shared);
    panel.mixer = false;
    let output = paint(&ctx, &mut panel, &shared);
    assert!(
        !panel.drum.any_flashing(Instant::now()),
        "a hit taken while the mixer hid the grid does not flash on return"
    );
    assert_ne!(
        fill_at(&fills(&output), drum_panel::label_rect(&l, Drum::Clap)),
        Some(accent),
        "the discarded row's label is not the accent plate"
    );
    let clap_row = drum_panel::row_band(&l, Drum::Clap);
    assert!(
        !strokes_with_ink(&output)
            .iter()
            .any(|(rect, stroke)| *rect == clap_row && stroke.color == accent),
        "the discarded row is not outlined in the accent"
    );

    // And the same when the timeline covers the grid, on a different row.
    shared.note_drum_hits(Drum::Cowbell.bit());
    panel.timeline = true;
    paint(&ctx, &mut panel, &shared);
    panel.timeline = false;
    let output = paint(&ctx, &mut panel, &shared);
    assert!(
        !panel.drum.any_flashing(Instant::now()),
        "a hit taken while the timeline hid the grid does not flash on return"
    );
    assert_ne!(
        fill_at(&fills(&output), drum_panel::label_rect(&l, Drum::Cowbell)),
        Some(accent),
        "the discarded row's label is not the accent plate"
    );
    let cowbell_row = drum_panel::row_band(&l, Drum::Cowbell);
    assert!(
        !strokes_with_ink(&output)
            .iter()
            .any(|(rect, stroke)| *rect == cowbell_row && stroke.color == accent),
        "the discarded row is not outlined in the accent"
    );
}

#[test]
fn switching_drum_devices_clears_the_outgoing_flash() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    panel.strip.cells.push(StripCell {
        name: "DRUMS 2".to_string(),
        number: 2,
        ..panel.strip.cells[0].clone()
    });
    let l = layout(screen());
    // One painted frame first, so device 1's editor slot is loaded before the switch.
    paint(&ctx, &mut panel, &shared);
    let accent = theme::palette(Scheme::Black).led_accent;

    shared.note_drum_hits(Drum::Clap.bit());
    let _ = paint(&ctx, &mut panel, &shared);
    assert!(
        panel.drum.flashing(Drum::Clap, Instant::now()),
        "device 1's hit flashes while it is the shown device"
    );

    panel.strip.selected = 1;
    let output = paint(&ctx, &mut panel, &shared);
    assert!(
        !panel.drum.any_flashing(Instant::now()),
        "the device switch clears the outgoing machine's flash"
    );
    assert_ne!(
        fill_at(&fills(&output), drum_panel::label_rect(&l, Drum::Clap)),
        Some(accent),
        "no stale accent plate carries over to the arriving device"
    );
    let clap_row = drum_panel::row_band(&l, Drum::Clap);
    assert!(
        !strokes_with_ink(&output)
            .iter()
            .any(|(rect, stroke)| *rect == clap_row && stroke.color == accent),
        "no stale accent row outline carries over to the arriving device"
    );
}

#[test]
fn hitting_or_pressing_h_flashes_the_selected_row() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let l = layout(screen());
    paint(&ctx, &mut panel, &shared);
    panel.drum.selected = Drum::Kick;
    shared.set_drum_voice(Drum::Kick);
    shared.take_audition();

    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::key_cell(&l, DrumKey::Hit).center(),
        Modifiers::default(),
    );
    assert!(
        panel.drum.flashing(Drum::Kick, Instant::now()),
        "HIT flashes the selected row at once"
    );
    assert_eq!(
        shared.take_audition(),
        Some(Drum::Kick),
        "the audition is still requested"
    );

    let accent = theme::palette(Scheme::Black).led_accent;
    let output = paint(&ctx, &mut panel, &shared);
    let row = drum_panel::row_band(&l, Drum::Kick);
    assert!(
        strokes_with_ink(&output)
            .iter()
            .any(|(rect, stroke)| *rect == row && stroke.color == accent),
        "the hit row is outlined in the accent"
    );

    // `h` is the same hit: it flashes the selected row too.
    panel.drum.clear_flash();
    shared.take_audition();
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::H, false),
        Handled::Hit
    );
    assert!(
        panel.drum.flashing(Drum::Kick, Instant::now()),
        "`h` flashes the selected row"
    );
    assert_eq!(shared.take_audition(), Some(Drum::Kick));
}

#[test]
fn a_midi_note_flashes_its_drum_row() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    paint(&ctx, &mut panel, &shared);
    let accent = theme::palette(Scheme::Black).led_accent;

    assert!(shared.waiting.push(Drum::Snare.midi_note(), 100));
    let output = paint(&ctx, &mut panel, &shared);
    assert!(
        panel.drum.flashing(Drum::Snare, Instant::now()),
        "a GM drum note flashes its row"
    );
    assert_eq!(
        fill_at(&fills(&output), drum_panel::label_rect(&l, Drum::Snare)),
        Some(accent),
        "a live GM drum note lights its row's label"
    );

    // A note outside the GM table flashes no row.
    panel.drum.clear_flash();
    assert!(shared.waiting.push(60, 100));
    let output = paint(&ctx, &mut panel, &shared);
    assert!(
        !panel.drum.any_flashing(Instant::now()),
        "an unknown MIDI note flashes no row"
    );
    assert_ne!(
        fill_at(&fills(&output), drum_panel::label_rect(&l, Drum::Snare)),
        Some(accent)
    );
}

#[test]
fn a_drum_device_does_not_draw_the_303_rows() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.cutoff.set(0.2);
    let mut panel = drum_panel_state();

    let painted = painted_text(&paint(&ctx, &mut panel, &shared));
    for gone in [
        "OCT -", "OCT +", "ENV MOD", "ACCENT", "SCALE", "POLY", "MONO", "AMOUNT",
    ] {
        assert!(
            !painted.iter().any(|text| text == gone),
            "{gone} is a 303-only control and must be gone, not inert: {painted:?}"
        );
    }

    // The step row would paint sixteen keycaps, each a note or `--`: a drum face has no step row at all.
    assert!(
        !painted.iter().any(|text| text == "--"),
        "the 303's step row is on the drum face: {painted:?}"
    );

    // The 303's own atomics do not reach a drum face: the dial at the 303's RESONANCE slot shows the voice's sustain.
    assert!(
        (panel.knobs[Knob::Resonance.index()] - shared.kit().voices[Drum::Kick.index()].sustain)
            .abs()
            < 1e-6,
        "a drum face reads the kit, not the 303's atomics"
    );

    // The acid face still draws them, so this is a branch and not a removal.
    let mut acid = acid_panel_state();
    let painted = painted_text(&paint(&ctx, &mut acid, &shared));
    assert!(painted.iter().any(|text| text == "ENV MOD"));
    assert!(painted.iter().any(|text| text == "NOW"));
    assert!(
        painted.iter().any(|text| text == "RANDOM"),
        "the RANDOM section heading is painted"
    );
    assert_eq!(
        painted.iter().filter(|text| *text == "--").count(),
        Grid::Sixteenth.steps_per_bar(),
        "and its own step row: one keycap per step"
    );
}

/// The face's own reading of a voice: the dial positions are the engine's fields, mapped one way and back.
#[test]
fn every_dial_reads_and_writes_its_own_field() {
    for dial in Knob::ALL.map(Dial::for_knob) {
        let mut voice = KitVoice::default();
        let before = dial.read(&voice);
        let others: Vec<f32> = Knob::ALL
            .map(Dial::for_knob)
            .iter()
            .filter(|other| **other != dial)
            .map(|other| other.read(&voice))
            .collect();
        assert!(
            (0.0..=1.0).contains(&before),
            "{dial:?} reads outside the knob's travel: {before}"
        );
        dial.write(&mut voice, 0.8);
        assert!(
            (dial.read(&voice) - 0.8).abs() < 1e-4,
            "{dial:?} does not read back what it wrote: {}",
            dial.read(&voice)
        );
        // One dial, one field: nothing else in the voice moved.
        for (other, was) in Knob::ALL
            .map(Dial::for_knob)
            .iter()
            .filter(|other| **other != dial)
            .zip(others)
        {
            assert!(
                (other.read(&voice) - was).abs() < 1e-6,
                "{dial:?} moved {other:?}: {was} -> {}",
                other.read(&voice)
            );
        }
    }
}

/// The dial order is a face decision: each 303 slot is repurposed, left to right, as the spec's mockup draws them.
#[test]
fn the_seven_dials_are_labelled_in_the_order_the_face_draws_them() {
    assert_eq!(
        Knob::ALL.map(|knob| Dial::for_knob(knob).label()),
        [
            "ATTACK",
            "DECAY",
            "SUSTAIN",
            "RELEASE",
            "CUT OFF",
            "RESONANCE",
            "TUNE"
        ],
        "the 303's slots, relabelled left to right"
    );
    // One dial per 303 slot, taken from the catalogue: a second `Dial::ALL` is the list this face deliberately does not keep.
    for dial in Knob::ALL.map(Dial::for_knob) {
        assert!(dial.label().is_ascii(), "{dial:?} is not ASCII");
    }
}

/// `SHUFFLE` is the device's swing, not the voice's: the same atomic the 303's performance row writes, so both machines hear
/// one shuffle.
#[test]
fn the_shuffle_dial_writes_the_devices_swing() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let shuffle = pattern_box::layout(&l, DeviceKind::Drums).shuffle.center();
    assert_eq!(shared.swing.get(), 0.0);

    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(shuffle)],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(shuffle, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(shuffle - vec2(0.0, 18.0))],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(shuffle - vec2(0.0, 18.0))],
    );

    assert!(
        shared.swing.get() > 0.05,
        "the drum face's SHUFFLE moves the device's swing: {}",
        shared.swing.get()
    );
}

/// A drum device answers no 303 editor key and places no 303 note — the grid is its editor.
///
/// Trap 4 of the handover: `CLEAR`, `RANDOM`, the octave keys and the step shortcuts all run per device in `main`, and the
/// note paths run inside `draw_panel`, so removing the rows alone would leave every one of them writing 303 fields into a
/// drum pattern. A GM drum note with `STEP` lit is the drum face's `STEP` entry (see `tests/step_mode_live.rs`); the
/// computer keyboard stays MIDI-only and a note outside the GM table is ignored.
#[test]
fn a_drum_device_ignores_the_keyboard_and_unknown_midi_notes() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    // One painted frame first: the first frame that shows a device loads its editor slot, and that load resets `step_mode`
    // to the slot's default. A player's STEP click lands on an established frame; this does the same.
    let before = shared.pattern();
    paint(&ctx, &mut panel, &shared);
    // Step mode is the loudest setting for the step editor: with it on, an acid face writes a step for `A` and places a
    // MIDI note.
    panel.step_mode = true;

    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![key_press(Key::A, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![key_release(Key::A)],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    assert!(shared.waiting.push(60, 100), "the queue has room");
    run(&ctx, screen(), &mut panel, &shared, vec![]);

    assert_eq!(
        shared.pattern().steps,
        before.steps,
        "a drum face's keyboard and unknown MIDI notes write nothing"
    );
    assert!(
        shared.waiting.is_empty(),
        "the note queue is still drained, so nothing lands later"
    );
    assert!(shared.notes.is_empty(), "and no audition was sounded");

    // The dispatcher answers the drum face's own keys: `enter` writes the selected voice into the selected step, and it
    // writes no 303 note with it. (A step's `on` bit follows its drum mask, which is `Step::hit`'s own rule and the click's
    // before this round; the note's pitch, level and shaping are what this asserts.)
    let mut bank = PatternBank::new_empty();
    let step = panel.selected.min(Grid::Sixteenth.steps_per_bar() - 1);
    let note = shared.pattern().steps[step];
    let enter = KeyPress {
        key: Key::Enter,
        shift: false,
        ctrl: false,
    };
    assert_eq!(
        dispatch::handle(enter, &mut panel, &shared, &mut bank),
        Handled::Selection,
        "Enter writes the selected voice on a drum face"
    );
    let written = shared.pattern().steps[step];
    assert!(
        written.is_hit(panel.drum.selected),
        "the voice landed on the selected step"
    );
    assert_eq!(
        (
            written.pitch,
            written.octave_offset,
            written.velocity,
            written.accent,
            written.slide
        ),
        (
            note.pitch,
            note.octave_offset,
            note.velocity,
            note.accent,
            note.slide
        ),
        "and no 303 note was written with it"
    );
    let after_write = shared.pattern();

    let space = KeyPress {
        key: Key::Space,
        shift: false,
        ctrl: false,
    };
    assert_eq!(
        dispatch::handle(space, &mut panel, &shared, &mut bank),
        Handled::Shortcut(Shortcut::PlayStop),
        "the transport shortcuts are the drum machine's too"
    );
    assert_eq!(
        shared.pattern(),
        after_write,
        "and the transport changed no step"
    );
}

#[test]
fn plain_up_and_down_walk_the_selected_voice() {
    // The grid is the drum face's editor, so the arrows walk its rows the way they walk the 303's steps: `down` is the row
    // below, `up` the row above. A walk is a selection and nothing more — no voice sounds as it passes, because `HIT` is how a
    // voice is heard.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let pattern = shared.pattern();
    shared.take_audition();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowDown, false),
        Handled::Selection
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Snare,
        "down the grid is the next voice"
    );
    assert_eq!(
        shared.take_audition(),
        None,
        "the walk itself makes no sound; `HIT` plays the voice"
    );

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, false),
        Handled::Selection
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Kick,
        "up the grid is the previous one"
    );
    assert_eq!(shared.take_audition(), None, "and going back is silent too");

    // Both ends clamp, the rule the 303's step border keeps: a walk past the first row or the last is the same selection,
    // not a jump to the other end of the grid.
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, false),
        Handled::Selection
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Kick,
        "the top row is the top row"
    );

    // A held key repeats, and the walk is meant to carry on: `dispatch::presses` lets an arrow's repeat through, so holding
    // `down` walks row after row, silently.
    let mut repeated = Handled::Nothing;
    for press in dispatch::presses(
        &[key_repeat(Key::ArrowDown, Modifiers::default())],
        panel.showing_kind(),
        false,
    ) {
        repeated = dispatch::handle(press, &mut panel, &shared, &mut bank);
    }
    assert_eq!(repeated, Handled::Selection, "a repeat is still a walk");
    assert_eq!(panel.drum.selected, Drum::Snare, "and it walks on");
    assert_eq!(shared.take_audition(), None, "a held key sounds nothing");
    for _ in 0..Drum::ALL.len() + 4 {
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowDown, false);
    }
    assert_eq!(
        panel.drum.selected,
        Drum::Shaker,
        "and the bottom row is the bottom"
    );

    // A selection is not an edit, and the shifted arrows are the tempo's.
    assert_eq!(shared.pattern(), pattern, "no step changed");
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, true),
        Handled::Shortcut(Shortcut::TempoUp),
        "shift+up is the tempo, and it moved no voice"
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Shaker,
        "and the tempo's arrow walked no voice"
    );
}

#[test]
fn a_card_refuses_the_voice_keys() {
    // A card over the face is modal for the keyboard as well as the pointer — the rule `selection::dispatch` keeps for the
    // step editor — so a walk aimed at a grid nobody can see lands nowhere and sounds nothing.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.help_visible = true;
    shared.take_audition();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowDown, false),
        Handled::Refused,
        "the help card is up"
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Kick,
        "a refused press moves nothing"
    );
    assert_eq!(shared.take_audition(), None, "and sounds nothing");

    // The rack is not behind the card, so the tempo still nudges, exactly as `space` still stops the transport.
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, true),
        Handled::Shortcut(Shortcut::TempoUp),
        "a shifted arrow is the rack's, and the card leaves it working"
    );
    assert_eq!(panel.drum.selected, Drum::Kick, "and it walks no voice");

    // The filter's letters are the face's edits too, so the card is modal for them as well: the voice under it must not
    // change. `B` is the side a fresh voice does not have, so a write would show.
    let filter = shared.kit().voices[Drum::Kick.index()].filter;
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::B, false),
        Handled::Refused,
        "a card refuses the filter's letters"
    );
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        filter,
        "and a refused letter writes nothing"
    );
}

#[test]
fn the_voice_keys_leave_the_acid_note_alone() {
    // The two faces read the same keys differently: plain `up`/`down` move the acid note and, on the drum face, the voice;
    // `shift+up`/`shift+down` are the rack's tempo on both. One mapping must not swallow the other.
    let shared = SharedState::new();
    shared.set_step(0, Step::note(Pitch::E, 0));
    let mut panel = acid_panel_state();
    let mut bank = PatternBank::new_empty();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowDown, false),
        Handled::Selection
    );
    let nudged = shared.pattern().steps[0];
    assert!(nudged.on, "the nudge leaves the step sounding");
    assert_eq!(
        (nudged.pitch, nudged.octave_offset),
        (Pitch::DSharp, 0),
        "down on an acid face moves the note down a semitone"
    );
    assert_eq!(
        panel.drum.selected,
        Drum::Kick,
        "and it moved no drum voice"
    );
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, true),
        Handled::Shortcut(Shortcut::TempoUp),
        "shift+up is the tempo on an acid face too"
    );
    let after = shared.pattern().steps[0];
    assert_eq!(
        (after.pitch, after.octave_offset),
        (Pitch::DSharp, 0),
        "and the tempo moved no note"
    );
}

#[test]
fn h_strikes_the_selected_voice() {
    // `HIT` is a click; `h` is the same hit from the keyboard, so a kit can be walked with the arrows and heard with one key.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    shared.take_audition();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::H, false),
        Handled::Hit,
        "the hit key answers as a hit"
    );
    assert_eq!(
        shared.take_audition(),
        Some(Drum::Snare),
        "and asks for the voice the dials are on"
    );
    assert_eq!(panel.drum.selected, Drum::Snare, "a hit is not a selection");

    // A card is modal for selections and edits, not for auditions: the 303's letters already play through one.
    panel.help_visible = true;
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::H, false),
        Handled::Hit
    );
    assert_eq!(shared.take_audition(), Some(Drum::Snare));

    // On an acid panel `h` is a note, and the press is not the dispatcher's to act on: it has to reach `play_computer_keys`.
    let mut acid = acid_panel_state();
    let acid_shared = SharedState::new();
    acid_shared.take_audition();
    assert_eq!(
        voice_press(&mut acid, &acid_shared, &mut bank, Key::H, false),
        Handled::Nothing,
        "`h` is one of the 303's notes"
    );
    assert_eq!(
        acid_shared.take_audition(),
        None,
        "and it struck no drum voice"
    );
}

#[test]
fn the_selected_step_is_painted() {
    // A drum face has no step row, so the selection has to be on the grid itself: one column, stroked in the accent.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    // The first frame loads this device's editor slot, which starts the step at 0; a hand sets it on a settled frame.
    paint(&ctx, &mut panel, &shared);
    // Six is not a multiple of four, so the beat frame is not what this finds by accident.
    panel.selected = 6;
    let painted = paint(&ctx, &mut panel, &shared);

    let accent = theme::palette(Scheme::Black).led_accent;
    let selected = drum_panel::column_rect(&l, 6, Grid::Sixteenth.steps_per_bar());
    assert!(
        strokes_with_ink(&painted)
            .iter()
            .any(|(rect, stroke)| *rect == selected && stroke.color == accent),
        "the selected step's column is not stroked in the accent"
    );
    assert!(
        !strokes_with_ink(&painted).iter().any(|(rect, stroke)| *rect
            == drum_panel::column_rect(&l, 7, Grid::Sixteenth.steps_per_bar())
            && stroke.color == accent),
        "a column that is not selected is stroked"
    );

    // A literal colour would pass above, because in the black scheme `led_accent` and `lit_ink` are the same value; the
    // light scheme's accent is not, so painting the same frame again in it is what proves the ink comes from the palette.
    panel.scheme = Scheme::ChoirPastel;
    let light = paint(&ctx, &mut panel, &shared);
    let light_accent = theme::palette(Scheme::ChoirPastel).led_accent;
    assert!(
        strokes_with_ink(&light)
            .iter()
            .any(|(rect, stroke)| *rect == selected && stroke.color == light_accent),
        "the column does not follow the face's scheme"
    );
}

#[test]
fn the_arrows_move_the_selected_step_on_a_drum_face() {
    // The 303's plain arrows, on the drum face: the step the grid will write to, clamped at both ends.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let pattern = shared.pattern();
    let voice = panel.drum.selected;
    panel.selected = 0;

    for (key, expected) in [
        (Key::ArrowRight, 1),
        (Key::ArrowRight, 2),
        (Key::ArrowLeft, 1),
    ] {
        assert_eq!(
            voice_press(&mut panel, &shared, &mut bank, key, false),
            Handled::Selection,
            "{key:?}"
        );
        assert_eq!(panel.selected, expected, "{key:?}");
    }

    panel.selected = 0;
    voice_press(&mut panel, &shared, &mut bank, Key::ArrowLeft, false);
    assert_eq!(panel.selected, 0, "the first step is the first");
    panel.selected = Grid::Sixteenth.steps_per_bar() - 1;
    voice_press(&mut panel, &shared, &mut bank, Key::ArrowRight, false);
    assert_eq!(
        panel.selected,
        Grid::Sixteenth.steps_per_bar() - 1,
        "and the last is the last"
    );

    assert_eq!(
        panel.drum.selected, voice,
        "a step move is not a voice move"
    );
    assert_eq!(shared.pattern(), pattern, "and not an edit");
    // The shifted arrows are the tempo's, and they move no step.
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowUp, true),
        Handled::Shortcut(Shortcut::TempoUp)
    );
    assert_eq!(panel.selected, Grid::Sixteenth.steps_per_bar() - 1);
}

/// A triplet bar is twelve columns, the walk stops at its last (the face clamps, it does not wrap — the same rule the
/// 303's border keeps), and the beat frame follows the grid: every third column, never every fourth.
#[test]
fn a_twelve_step_bar_has_twelve_columns() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.set_pattern(Arc::new(Pattern::empty_in(Grid::EighthTriplet)));
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let l = layout(screen());
    let count = shared.pattern().len();
    assert_eq!(count, 12, "twelve eighth-triplets to the bar");

    // The first frame loads this device's editor slot; a hand settles the step after that.
    paint(&ctx, &mut panel, &shared);
    assert_eq!(drum_panel::row_cells(&l, Drum::Kick, count).len(), 12);
    for step in 0..count {
        let cell = drum_panel::cell_rect(&l, Drum::Kick, step, count);
        assert!(
            drum_panel::grid_area(&l).contains_rect(cell),
            "column {step} escapes the grid"
        );
    }

    panel.selected = 0;
    for _ in 0..(count - 1) {
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowRight, false);
    }
    assert_eq!(
        panel.selected,
        count - 1,
        "the walk reaches the twelfth column"
    );
    voice_press(&mut panel, &shared, &mut bank, Key::ArrowRight, false);
    assert_eq!(
        panel.selected,
        count - 1,
        "and stops there: this face clamps, it does not wrap"
    );

    // The beat is the grid's: a triplet bar frames every third column, so column 4 is not a beat and column 3 is.
    let stroked = strokes(&paint(&ctx, &mut panel, &shared));
    for step in 0..count {
        assert_eq!(
            framed(&stroked, drum_panel::cell_rect(&l, Drum::Kick, step, count)),
            Grid::EighthTriplet.is_beat(step),
            "column {step} is framed as {} says",
            Grid::EighthTriplet.name()
        );
    }
}

/// The columns are the bar: a thirty-second pattern has thirty-two of them, every one inside the grid area, and the
/// keyboard's walk reaches the last — which is the column the face marks as selected.
#[test]
fn a_thirty_second_bar_has_thirty_two_columns() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.set_pattern(Arc::new(Pattern::empty_in(Grid::ThirtySecond)));
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let l = layout(screen());
    let count = shared.pattern().len();
    assert_eq!(count, 32, "thirty-two steps to the bar");

    let cells = drum_panel::row_cells(&l, Drum::Kick, count);
    assert_eq!(cells.len(), 32, "a column per step of the bar");
    for (index, cell) in cells.iter().enumerate() {
        assert!(
            drum_panel::grid_area(&l).contains_rect(*cell),
            "column {index} escapes the grid: {cell:?}"
        );
    }

    // The first frame loads this device's editor slot, which starts the step at 0; a hand settles it after that.
    paint(&ctx, &mut panel, &shared);
    panel.selected = 0;
    for _ in 0..(count - 1) {
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowRight, false);
    }
    assert_eq!(
        panel.selected,
        count - 1,
        "the walk reaches the last column"
    );

    let painted = paint(&ctx, &mut panel, &shared);
    let accent = theme::palette(Scheme::Black).led_accent;
    assert!(
        strokes_with_ink(&painted).iter().any(|(rect, stroke)| *rect
            == drum_panel::column_rect(&l, count - 1, count)
            && stroke.color == accent),
        "the selected column is not the one the walk reached"
    );

    // The wash follows the published position at thirty-two as it does at sixteen: the step the line is on, not a fold
    // back onto the first sixteen.
    shared.set_transport(acid_app::device::Transport::Playing);
    shared.position.store(20, Ordering::Relaxed);
    let painted = paint(&ctx, &mut panel, &shared);
    assert_eq!(
        fill_at(&fills(&painted), drum_panel::column_rect(&l, 20, count)),
        Some(drum_panel::playhead_fill(theme::palette(Scheme::Black))),
        "the wash is not on the column the position names"
    );
}

#[test]
fn enter_writes_the_selected_voice_into_the_selected_step() {
    // Silent, like the 303's step writes: `h` is how a voice is heard, `enter` is how it is written.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    panel.selected = 2;
    shared.take_audition();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::Enter, false),
        Handled::Selection
    );
    let step = shared.pattern().steps[2];
    assert!(step.is_hit(Drum::Snare), "the voice landed on the step");
    assert!(
        !step.is_accented(Drum::Snare),
        "a plain write is not accented"
    );
    assert!(
        !shared.pattern().steps[1].is_hit(Drum::Snare),
        "and no other step moved"
    );
    assert_eq!(
        shared.take_audition(),
        None,
        "a write is silent: `HIT` is how a voice is heard"
    );
    assert!(panel.dirty, "a write is a save the session owes");
    assert_eq!(panel.drum.selected, Drum::Snare, "and it moved no voice");
    assert_eq!(
        panel.selected, 2,
        "nor the step: a drum step holds many voices"
    );

    // A second enter takes it off again, the 303's toggle.
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::Enter, false),
        Handled::Selection
    );
    assert!(!shared.pattern().steps[2].is_hit(Drum::Snare));
}

#[test]
fn shift_enter_is_the_accent_gesture() {
    // The grid's shift-click, from the keyboard: empty takes an accented hit, a plain strike is accented, an accented one is
    // taken off.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.drum.selected = Drum::Clap;
    shared.set_drum_voice(Drum::Clap);

    panel.selected = 3;
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::Enter, true),
        Handled::Selection
    );
    assert!(
        shared.pattern().steps[3].is_accented(Drum::Clap),
        "an empty cell takes an accented hit"
    );

    let mut plain = shared.pattern().steps[4];
    plain.hit(Drum::Clap, false);
    shared.set_step(4, plain);
    panel.selected = 4;
    voice_press(&mut panel, &shared, &mut bank, Key::Enter, true);
    assert!(
        shared.pattern().steps[4].is_accented(Drum::Clap),
        "a plain strike is accented"
    );
    voice_press(&mut panel, &shared, &mut bank, Key::Enter, true);
    assert!(
        !shared.pattern().steps[4].is_hit(Drum::Clap),
        "an accented hit is taken off"
    );
}

#[test]
fn the_keyboard_and_the_pointer_write_the_same_step() {
    // One writer, two hands: the SHIFT-click and shift+enter must leave the same step.
    let l = layout(screen());
    let clicked = {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = drum_panel_state();
        // The first frame loads the editor slot; a click lands on a settled frame.
        paint(&ctx, &mut panel, &shared);
        click_at_design(
            &ctx,
            &mut panel,
            &shared,
            drum_panel::cell_rect(&l, Drum::Clap, 3, Grid::Sixteenth.steps_per_bar()).center(),
            Modifiers::SHIFT,
        );
        shared.pattern().steps[3]
    };
    let keyed = {
        let shared = SharedState::new();
        let mut panel = drum_panel_state();
        let mut bank = PatternBank::new_empty();
        panel.drum.selected = Drum::Clap;
        shared.set_drum_voice(Drum::Clap);
        panel.selected = 3;
        voice_press(&mut panel, &shared, &mut bank, Key::Enter, true);
        shared.pattern().steps[3]
    };
    assert_eq!(keyed, clicked, "the click and shift+enter are one gesture");
}

#[test]
fn a_card_refuses_the_write_and_still_allows_the_hit() {
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let pattern = shared.pattern();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    panel.selected = 2;
    panel.help_visible = true;
    shared.take_audition();

    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::Enter, false),
        Handled::Refused
    );
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::ArrowRight, false),
        Handled::Refused,
        "the step arrow is refused too: a card is modal"
    );
    assert_eq!(panel.selected, 2, "a refused step move moves nothing");
    assert_eq!(shared.pattern(), pattern, "and no step was written");
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::H, false),
        Handled::Hit,
        "a hit is a sound, not an edit"
    );
    assert_eq!(shared.take_audition(), Some(Drum::Snare));
}

#[test]
fn a_write_disarms_a_pending_clear() {
    // The drum face draws no CLEAR, but an arm made on the 303 survives a device switch, so a write here has to spend it —
    // and a hit must not, because an audition is not an edit.
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    panel.drum.selected = Drum::Snare;
    shared.set_drum_voice(Drum::Snare);
    panel.selected = 2;

    panel.clear_armed_at = Some(std::time::Instant::now());
    voice_press(&mut panel, &shared, &mut bank, Key::H, false);
    assert!(panel.clear_armed_at.is_some(), "a hit is not an edit");

    voice_press(&mut panel, &shared, &mut bank, Key::Enter, false);
    assert!(
        panel.clear_armed_at.is_none(),
        "a write makes a pending CLEAR stale"
    );
}

/// Every line segment the frame painted, with the stroke it was drawn in: an underline is a shape, not a font style.
fn lines(output: &FullOutput) -> Vec<(Pos2, Pos2, egui::Stroke)> {
    fn walk(shape: &Shape, out: &mut Vec<(Pos2, Pos2, egui::Stroke)>) {
        match shape {
            Shape::LineSegment { points, stroke } => out.push((points[0], points[1], *stroke)),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn the_hit_carries_its_underline() {
    // The letter that presses a key is underlined on it, so the face's keyboard can be learned by eye. The mark is an egui
    // line in the palette's ink — not a glyph, and not a literal colour — and it sits under that one glyph, which is what
    // makes it the mnemonic rather than a line across the key. The filter letters live in its tooltip now that the filter is
    // an arrow picker.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let painted = lines(&paint(&ctx, &mut panel, &shared));
    let palette = theme::palette(Scheme::Black);

    // The mark the frame paints under the `letter` of `label`, if its glyph's own box has one in `ink`: nothing else in the
    // frame satisfies the box, which is what makes the mark the mnemonic rather than a line that happens to be there.
    let under = |painted: &[(Pos2, Pos2, egui::Stroke)],
                 rect: Rect,
                 label: &str,
                 letter: char,
                 font: &egui::FontId,
                 ink: egui::Color32| {
        let size = ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(label.to_string(), font.clone(), egui::Color32::PLACEHOLDER)
                .rect
                .size()
        });
        let text = Rect::from_center_size(rect.center(), size);
        // The glyph's own box, measured by the font that draws it: everything before the letter, then the letter.
        let (from, to) = ctx.fonts_mut(|fonts| {
            let mut width = |text: &str| {
                fonts
                    .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER)
                    .rect
                    .width()
            };
            let start = label
                .find(letter)
                .expect("the label prints the letter it is pressed by");
            let end = start + letter.len_utf8();
            (
                width(&label[..start]),
                width(&label[..start]) + width(&label[start..end]),
            )
        });
        painted
            .iter()
            .find(|(start, end, stroke)| {
                stroke.color == ink
                    && (start.y - end.y).abs() < 0.01
                    && text.y_range().contains(start.y)
                    && (start.x.min(end.x) - (text.left() + from)).abs() < 1.0
                    && (start.x.max(end.x) - (text.left() + to)).abs() < 1.0
            })
            .map(|(start, end, _)| (*start, *end))
    };

    let hit = drum_panel::key_cell(&l, DrumKey::Hit);
    let cases = [(
        hit,
        "HIT",
        'H',
        acid_app::ui::transport::key_font(hit),
        palette.silkscreen,
        theme::palette(Scheme::ChoirPastel).silkscreen,
    )];

    for (rect, label, letter, font, ink, _) in &cases {
        let (start, end) =
            under(&painted, *rect, label, *letter, font, *ink).unwrap_or_else(|| {
                panic!(
                    "{label}'s {letter} is not underlined under its own glyph; painted: {painted:?}"
                )
            });
        assert!(
            rect.contains_rect(Rect::from_points(&[start, end]).expand(1.0)),
            "{label}'s underline escapes its key: {start:?}-{end:?} in {rect:?}"
        );
    }

    // The same mark in the other scheme, looked for in that scheme's own ink. A literal copy of the black scheme's ink
    // passes the loop above and fails here — which is the check, because the whole frame is full of other lines (the tempo
    // stepper's `-` and `+`) and an `any line in the palette` walk would pass with no underline at all.
    panel.scheme = Scheme::ChoirPastel;
    let light = lines(&paint(&ctx, &mut panel, &shared));
    let light_palette = theme::palette(Scheme::ChoirPastel);
    assert_ne!(
        light_palette.silkscreen, palette.silkscreen,
        "the two schemes must paint different ink for this to prove anything"
    );
    for (rect, label, letter, font, _, light_ink) in &cases {
        assert!(
            under(&light, *rect, label, *letter, font, *light_ink).is_some(),
            "{label}'s {letter} does not follow the face's scheme; painted: {light:?}"
        );
    }
}

#[test]
fn every_drum_control_explains_itself() {
    let l = layout(screen());
    let mut cases: Vec<(Rect, tips::Control)> = Knob::ALL
        .iter()
        .map(|knob| {
            (
                drum_panel::dial_cells(&l)[knob.index()],
                tips::Control::for_dial(Dial::for_knob(*knob)),
            )
        })
        .collect();
    // One tip for the filter picker: arrows, well and all share one control, and its words name all three sides.
    cases.push((
        drum_panel::filter_selector(&l),
        tips::Control::for_drum_key(DrumKey::Filter),
    ));
    cases.push((
        drum_panel::key_cell(&l, DrumKey::Hit),
        tips::Control::for_drum_key(DrumKey::Hit),
    ));
    // The grid row's group button: hovered, but not a dial-row key and not learnable, so it has its own entry.
    cases.push((
        drum_panel::group_rect(&l, Drum::Kick),
        tips::Control::DrumGroup,
    ));

    // One frame per second with the pointer settled after the first, the way `tests/tips_live.rs` does it: egui waits for the
    // hand to stop moving before it shows a tip, so a `PointerMoved` every frame keeps it away.
    let hover = |at: Pos2, tooltips: bool| {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = drum_panel_state();
        panel.tooltips = tooltips;
        common::hover(&ctx, &mut panel, &shared, screen(), at)
    };

    for (rect, control) in cases {
        let seen = hover(rect.center(), true);
        assert!(
            seen.iter().any(|text| text.contains(control.tip().what)),
            "{control:?} showed no help on hover; painted: {seen:?}"
        );
    }

    // The switch is the panel's, not the 303's: with help turned off the same hover says nothing. `tests/tips_live.rs` proves
    // the readouts' half of the rule; this proves the drum face reads the same flag.
    let seen = hover(
        drum_panel::dial_cells(&l)[Knob::Tuning.index()].center(),
        false,
    );
    assert!(
        !seen
            .iter()
            .any(|text| text.contains(tips::Control::DrumAttack.tip().what)),
        "help that is turned off must not talk on the drum face: {seen:?}"
    );
}

#[test]
fn the_voice_dials_keep_their_size_and_the_grid_keeps_its_floor() {
    // Phases 15 and 60 shortened the knob band, and the dial row is a fraction of it, so the dials are smaller than they
    // were (77.8 -> 58.8 px). Dropping the caption keeps the dial diameter near 59 px and hands the grid ~263 px above the
    // three box band; the grid still clears its 8 px hit floor at 0.65x.
    let l = layout(screen());
    let cells = drum_panel::dial_cells(&l);
    assert_eq!(cells.len(), Knob::ALL.len() + DrumKey::ALL.len());
    assert_eq!(cells.len(), 9);
    let cell = cells[0];
    let diameter = drum_panel::dial_diameter(cell);
    assert!(
        diameter >= 58.0,
        "the voice dials are {diameter} px across, under the 58 px floor: the dial row is {} px",
        drum_panel::dial_area(&l).height()
    );
    let filter_cell = drum_panel::key_cell(&l, DrumKey::Filter);
    let picker = drum_panel::filter_selector(&l);
    assert!(
        (picker.height() - diameter).abs() < 0.01
            && (picker.height() - drum_panel::dial_diameter(filter_cell)).abs() < 0.01,
        "the filter picker is {} px tall, not the dials' {diameter} px",
        picker.height()
    );
    assert!(
        (picker.center().y - filter_cell.center().y).abs() < 0.01
            && (picker.width() - filter_cell.width()).abs() < 0.01
            && filter_cell.contains_rect(picker),
        "the filter picker is not centred at full width in its cell: {picker:?} in {filter_cell:?}"
    );
    let row = drum_panel::dial_area(&l);
    assert!(
        drum_panel::grid_area(&l).top() >= row.bottom() - 0.01,
        "the grid starts inside the dial row"
    );
    let boxes = acid_app::ui::layout::drum_boxes(&l);
    assert!(
        (drum_panel::grid_area(&l).bottom() - (boxes.top() - 10.0)).abs() < 0.01,
        "the grid ends ten px above the drum box band: {}",
        drum_panel::grid_area(&l).bottom()
    );
    assert!(
        (drum_panel::grid_area(&l).height() - (boxes.top() - 10.0 - row.bottom())).abs() < 0.01,
        "the grid fills the space below the dial row to ten px above the boxes: {} px",
        drum_panel::grid_area(&l).height()
    );
    assert!(
        (drum_panel::grid_area(&l).height() - 262.56).abs() < 0.1,
        "the grid should be ~262.6 px tall: {} px",
        drum_panel::grid_area(&l).height()
    );
    let small = layout(Rect::from_min_size(Pos2::ZERO, DESIGN_SIZE * 0.65));
    let cell = drum_panel::cell_rect(&small, Drum::Kick, 0, Grid::Sixteenth.steps_per_bar());
    assert!(
        cell.width() > 8.0 && cell.height() > 8.0,
        "a grid cell at 0.65x is below the 8 px floor: {cell:?}"
    );
}

/// Swap two trigger rows' voices, leaving the other fourteen identity.
fn swapped_mapping(first: Drum, second: Drum) -> [Drum; Drum::ALL.len()] {
    let mut mapping = Drum::identity_mapping();
    mapping[first.index()] = second;
    mapping[second.index()] = first;
    mapping
}

#[test]
fn the_face_paints_mapped_labels_and_reads_the_mapped_voice() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    shared.set_drum_mapping(swapped_mapping(Drum::Kick, Drum::Snare));
    shared.set_drum_voice(Drum::Kick);
    // Values only the mapped voice (Snare) holds, so the dials can only be reading the target.
    let mut kit = (*shared.kit()).clone();
    kit.voices[Drum::Snare.index()].cutoff = 0.25;
    kit.voices[Drum::Snare.index()].filter = FilterKind::Band;
    shared.set_kit(Arc::new(kit));

    let output = paint(&ctx, &mut panel, &shared);
    let placed = painted_text_rects(&output);
    let label_at = |row: Drum| -> Option<String> {
        let band = drum_panel::label_rect(&l, row).expand(2.0);
        placed
            .iter()
            .find(|(rect, _)| band.contains_rect(*rect))
            .map(|(_, text)| text.clone())
    };
    assert_eq!(
        label_at(Drum::Kick).as_deref(),
        Some("SNR"),
        "row Kick prints the voice it plays"
    );
    assert_eq!(
        label_at(Drum::Snare).as_deref(),
        Some("KICK"),
        "row Snare prints the voice it plays"
    );
    assert_eq!(
        label_at(Drum::Clap).as_deref(),
        Some("CLAP"),
        "an unmapped row keeps its own label"
    );

    let kit = shared.kit();
    let voice = &kit.voices[Drum::Snare.index()];
    for knob in Knob::ALL {
        let dial = Dial::for_knob(knob);
        assert!(
            (panel.knobs[knob.index()] - dial.read(voice)).abs() < 1e-6,
            "{dial:?} does not show the mapped voice's value"
        );
    }
    let selector = arrow_selector::layout(drum_panel::filter_selector(&l));
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == "BP" && selector.display.expand(1.0).contains_rect(*rect)),
        "the filter well shows the mapped voice's filter: {placed:?}"
    );

    // Selecting row Snare makes the dials read the voice that row now plays (Kick), not the row's own kit entry.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Snare).center(),
        Modifiers::default(),
    );
    assert_eq!(panel.drum.selected, Drum::Snare);
    assert_eq!(shared.drum_voice(), Drum::Snare);
    paint(&ctx, &mut panel, &shared);
    let kit = shared.kit();
    let voice = &kit.voices[Drum::Kick.index()];
    for knob in Knob::ALL {
        let dial = Dial::for_knob(knob);
        assert!(
            (panel.knobs[knob.index()] - dial.read(voice)).abs() < 1e-6,
            "{dial:?} does not show the newly selected row's mapped voice"
        );
    }
}

#[test]
fn dial_filter_mute_and_hit_edits_resolve_the_mapped_voice() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let mut bank = PatternBank::new_empty();
    let l = layout(screen());
    shared.set_drum_mapping(swapped_mapping(Drum::Kick, Drum::Snare));
    shared.set_drum_voice(Drum::Kick);
    // Snare starts on a filter side the `l` key will move.
    let mut kit = (*shared.kit()).clone();
    kit.voices[Drum::Snare.index()].filter = FilterKind::High;
    shared.set_kit(Arc::new(kit));

    // A dial drag edits the mapped voice and leaves the trigger row's own voice alone.
    let before_snare = shared.kit().voices[Drum::Snare.index()].clone();
    let before_kick = shared.kit().voices[Drum::Kick.index()].clone();
    let cell = drum_panel::dial_cells(&l)[Knob::Tuning.index()].center();
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(cell)],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(cell, Modifiers::default())],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(cell - vec2(0.0, 18.0))],
    );
    run(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(cell - vec2(0.0, 18.0))],
    );
    let kit = shared.kit();
    assert!(
        kit.voices[Drum::Snare.index()].attack_ms > before_snare.attack_ms,
        "the drag edited the mapped voice"
    );
    assert_eq!(
        kit.voices[Drum::Kick.index()].attack_ms,
        before_kick.attack_ms,
        "and not the trigger row's own voice"
    );

    // The filter key edits the mapped voice.
    assert_eq!(
        voice_press(&mut panel, &shared, &mut bank, Key::L, false),
        Handled::Selection
    );
    assert_eq!(
        shared.kit().voices[Drum::Snare.index()].filter,
        FilterKind::Low,
        "the filter key wrote the mapped voice"
    );
    assert_eq!(
        shared.kit().voices[Drum::Kick.index()].filter,
        before_kick.filter,
        "and left the trigger row's own voice alone"
    );

    // A shift-click mutes the mapped voice's bit.
    shared.drum_mute.store(0, Ordering::Relaxed);
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Kick).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        shared.drum_mute.load(Ordering::Relaxed),
        u32::from(Drum::Snare.bit()),
        "the mute went to the mapped voice"
    );

    // HIT asks for the selected trigger row; the engine plays the mapped voice's sample.
    let mut kit = (*shared.kit()).clone();
    kit.voices[Drum::Snare.index()].sample = (0..4_800)
        .map(|i| (i as f32 * std::f32::consts::TAU * 1_000.0 / 48_000.0).sin())
        .collect::<Vec<f32>>()
        .into();
    shared.set_kit(Arc::new(kit));
    shared.take_audition();
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::key_cell(&l, DrumKey::Hit).center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.take_audition(),
        Some(Drum::Kick),
        "HIT names the selected trigger row"
    );
    let mut drums = Drums::new(48_000.0, shared.kit());
    drums.set_mapping(shared.drum_mapping());
    drums.audition(Drum::Kick);
    let mut buf = vec![0.0; 4_800];
    drums.render(&mut buf);
    assert!(
        buf.iter().any(|sample| sample.abs() > 0.05),
        "the mapped voice's sample played for HIT"
    );

    let mut midi = Drums::new(48_000.0, shared.kit());
    midi.set_mapping(shared.drum_mapping());
    assert!(midi.midi_note_on(Drum::Kick.midi_note(), false));
    let mut buf = vec![0.0; 4_800];
    midi.render(&mut buf);
    assert!(
        buf.iter().any(|sample| sample.abs() > 0.05),
        "a GM kick note played the mapped voice"
    );
}

#[test]
fn reset_returns_labels_dials_and_mutes_to_identity() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = drum_panel_state();
    let l = layout(screen());
    let b = random_box::layout(&l, DeviceKind::Drums);
    shared.set_drum_mapping(swapped_mapping(Drum::Kick, Drum::Snare));
    shared.set_drum_voice(Drum::Kick);
    let mut kit = (*shared.kit()).clone();
    kit.voices[Drum::Snare.index()].cutoff = 0.25;
    kit.voices[Drum::Kick.index()].cutoff = 0.75;
    shared.set_kit(Arc::new(kit));
    let mut step = Step::rest();
    step.hit(Drum::Kick, true);
    step.hit(Drum::Snare, true);
    shared.set_step(0, step);

    let palette = theme::palette(Scheme::Black);
    let count = Grid::Sixteenth.steps_per_bar();
    let kick_cell = drum_panel::cell_rect(&l, Drum::Kick, 0, count);
    let snare_cell = drum_panel::cell_rect(&l, Drum::Snare, 0, count);
    let dim_fill = |output: &FullOutput, cell: Rect| fill_at(&fills(output), cell);

    // Mute the mapped voice (Snare) by shift-clicking row Kick: row Kick loses its accent, row Snare keeps it.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        drum_panel::label_rect(&l, Drum::Kick).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        shared.drum_mute.load(Ordering::Relaxed),
        u32::from(Drum::Snare.bit())
    );
    let output = paint(&ctx, &mut panel, &shared);
    assert_eq!(
        dim_fill(&output, kick_cell),
        Some(palette.silkscreen_dim),
        "row Kick plays the muted Snare, so its accent loses the accent colour"
    );
    assert_eq!(
        dim_fill(&output, snare_cell),
        Some(palette.led_accent),
        "row Snare plays the unmuted Kick, so its accent reads as an accent"
    );
    let placed = painted_text_rects(&output);
    let label_at = |placed: &[(Rect, String)], row: Drum| -> Option<String> {
        let band = drum_panel::label_rect(&l, row).expand(2.0);
        placed
            .iter()
            .find(|(rect, _)| band.contains_rect(*rect))
            .map(|(_, text)| text.clone())
    };
    assert_eq!(label_at(&placed, Drum::Kick).as_deref(), Some("SNR"));
    assert_eq!(label_at(&placed, Drum::Snare).as_deref(), Some("KICK"));

    // RESET restores identity: labels, dials and mute bits all follow their own rows again.
    click_at_design(
        &ctx,
        &mut panel,
        &shared,
        b.swap_reset.center(),
        Modifiers::default(),
    );
    assert_eq!(shared.drum_mapping(), Drum::identity_mapping());
    let output = paint(&ctx, &mut panel, &shared);
    let placed = painted_text_rects(&output);
    assert_eq!(label_at(&placed, Drum::Kick).as_deref(), Some("KICK"));
    assert_eq!(label_at(&placed, Drum::Snare).as_deref(), Some("SNR"));
    assert_eq!(
        dim_fill(&output, kick_cell),
        Some(palette.led_accent),
        "row Kick's own voice is unmuted again"
    );
    assert_eq!(
        dim_fill(&output, snare_cell),
        Some(palette.silkscreen_dim),
        "the muted Snare is now row Snare's own strike losing its accent"
    );
    let kit = shared.kit();
    let voice = &kit.voices[Drum::Kick.index()];
    for knob in Knob::ALL {
        let dial = Dial::for_knob(knob);
        assert!(
            (panel.knobs[knob.index()] - dial.read(voice)).abs() < 1e-6,
            "{dial:?} does not show the Kick's own value again"
        );
    }
}
