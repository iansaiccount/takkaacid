//! The mutator's face, driven through real egui frames: its three pages of dials, the `ENV`/`GATE` key, the LFO
//! destination cycle key, the page key, its tooltips, its learn targets and its launch reset.
//!
//! Everything is measured at the design size, where the mixer's band rows are their design pixels, and every position comes
//! from `ui::mixer_panel::band_rects` — the same geometry the face paints with.

mod common;

use std::sync::Arc;

use acid_app::device::DeviceKind;
use acid_app::effects::EffectKind;
use acid_app::midi::performance::{DeviceScope, EffectScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::learn::Step;
use acid_app::ui::mixer_panel::{self, Column};
use acid_app::ui::{self, EffectPageKey, PanelState};
use acid_core::mutator::{Destination, Waveform};
use common::{click_in, design_screen, hover, painted_text, painted_text_rects, run_frame};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

/// The mixer band's geometry at the design size, where 56 px is 56 px.
fn upper_band() -> Rect {
    ui::layout::mixer_areas(&ui::layout::layout(design_screen())).band
}

/// The console's card anchor: the strips and band together, which the effect picker centres on.
fn card_panel() -> Rect {
    ui::layout::mixer_areas(&ui::layout::layout(design_screen())).card_panel()
}

/// The three knob cells and the three spare keys of the first slot's track row.
fn mutator_cells() -> mixer_panel::ColumnRects {
    let band = mixer_panel::band_rects(upper_band());
    let column = Column::Slot(0).index();
    mixer_panel::ColumnRects {
        cell: band.columns[column][0].cell,
        heading: band.columns[column][0].heading,
        knobs: band.columns[column][0].knobs,
        on: band.columns[column][0].on,
        routing: band.columns[column][0].routing,
        extras: band.columns[column][0].extras,
    }
}

/// A panel with the console up and the first slot a mutator, on both rows, on and at its launch positions.
fn mutator_panel() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Mutator);
    let panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.global.slots[0].set_kind(EffectKind::Mutator);
    for slot in [&shared.slots[0], &panel.global.slots[0]] {
        for (index, value) in EffectKind::Mutator.launch().into_iter().enumerate() {
            slot.set_knob(index, value);
        }
        slot.set_on(true);
    }
    (panel, shared)
}

/// A press, three moved frames and a release: the harness has no drag of its own, and a relative drag needs the frames
/// between the two ends to accumulate. `dy` is positive downward, as the pointer moves.
fn drag_knob(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![common::press(at, Modifiers::NONE)],
    );
    for step in 1..=3 {
        let moved = Pos2::new(at.x, at.y + dy * step as f32 / 3.0);
        common::run_in(
            ctx,
            design_screen(),
            panel,
            shared,
            vec![Event::PointerMoved(moved)],
        );
    }
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![common::release(Pos2::new(at.x, at.y + dy))],
    );
}

/// Every piece of text in the first slot's track row, with where it landed.
fn row_text_rects(
    output: &eframe::egui::FullOutput,
    cells: &mixer_panel::ColumnRects,
) -> Vec<(Rect, String)> {
    painted_text_rects(output)
        .into_iter()
        .filter(|(rect, _)| cells.cell.contains(rect.center()))
        .collect()
}

/// Every piece of text in the first slot's track row.
fn row_words(output: &eframe::egui::FullOutput, cells: &mixer_panel::ColumnRects) -> Vec<String> {
    row_text_rects(output, cells)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

/// The text rect a row painted a word in, which must exist and be unique in the row.
fn word_rect(rects: &[(Rect, String)], word: &str) -> Rect {
    let matches: Vec<Rect> = rects
        .iter()
        .filter(|(_, text)| text == word)
        .map(|(rect, _)| *rect)
        .collect();
    assert_eq!(matches.len(), 1, "the row paints {word:?} once: {rects:?}");
    matches[0]
}

/// The row's knobs, read back off the slot.
fn knobs(shared: &SharedState) -> [f32; acid_app::state::FX_KNOBS] {
    std::array::from_fn(|index| shared.slots[0].knob(index))
}

/// Open the slot 0 picker from its heading and click the row for `kind`.
fn pick_from_heading(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    heading: Pos2,
    kind: EffectKind,
) {
    click_in(
        ctx,
        design_screen(),
        panel,
        shared,
        heading,
        Modifiers::NONE,
    );
    let target = panel.effect_picker.expect("the heading opened the picker");
    let offered = ui::effect_picker::offered(false, DeviceKind::Acid);
    let position = offered
        .iter()
        .position(|each| *each == kind)
        .expect("the picker offers the kind");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    click_in(
        ctx,
        design_screen(),
        panel,
        shared,
        rows.kinds[position].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].kind(), kind);
    assert!(panel.effect_picker.is_none(), "picking closes the card");
}

#[test]
fn the_mutator_row_shows_three_pages_and_cycles_the_page_key() {
    let ctx = Context::default();
    let (mut panel, shared) = mutator_panel();
    let cells = mutator_cells();

    let page_one = row_text_rects(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    let words: Vec<String> = page_one.iter().map(|(_, text)| text.clone()).collect();
    for caption in [
        "CUTOFF", "RESO", "ENV SWP", "ENV", "VCF", "1/3", "ON", "SEND",
    ] {
        assert!(
            words.iter().any(|line| line == caption),
            "page 1 paints {caption}: {words:?}"
        );
    }
    for ghost in ["SENS", "ATTACK", "RELEASE", "RATE", "LFO DEP", "WAVE"] {
        assert!(
            !words.iter().any(|line| line == ghost),
            "page 1 hides {ghost}: {words:?}"
        );
    }
    let anchors = ["ENV", "VCF", "ON"].map(|word| (word, word_rect(&page_one, word)));

    // The page key in `extras[2]` advances 1/3 -> 2/3 -> 3/3 -> 1/3.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[2].center(),
        Modifiers::NONE,
    );
    let page_two = row_text_rects(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    let words: Vec<String> = page_two.iter().map(|(_, text)| text.clone()).collect();
    for caption in ["SENS", "ATTACK", "RELEASE", "2/3", "ENV", "VCF", "ON"] {
        assert!(
            words.iter().any(|line| line == caption),
            "page 2 paints {caption}: {words:?}"
        );
    }
    for ghost in [
        "CUTOFF", "RESO", "ENV SWP", "RATE", "LFO DEP", "WAVE", "1/3",
    ] {
        assert!(
            !words.iter().any(|line| line == ghost),
            "page 2 hides {ghost}: {words:?}"
        );
    }
    for (word, rect) in &anchors {
        assert_eq!(
            word_rect(&page_two, word),
            *rect,
            "the {word} key keeps its position on page 2"
        );
    }

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[2].center(),
        Modifiers::NONE,
    );
    let page_three = row_text_rects(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    let words: Vec<String> = page_three.iter().map(|(_, text)| text.clone()).collect();
    for caption in ["RATE", "LFO DEP", "WAVE", "3/3", "ENV", "VCF", "ON"] {
        assert!(
            words.iter().any(|line| line == caption),
            "page 3 paints {caption}: {words:?}"
        );
    }
    for ghost in [
        "CUTOFF", "RESO", "ENV SWP", "SENS", "ATTACK", "RELEASE", "2/3",
    ] {
        assert!(
            !words.iter().any(|line| line == ghost),
            "page 3 hides {ghost}: {words:?}"
        );
    }
    for (word, rect) in &anchors {
        assert_eq!(
            word_rect(&page_three, word),
            *rect,
            "the {word} key keeps its position on page 3"
        );
    }

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[2].center(),
        Modifiers::NONE,
    );
    let back = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    for caption in ["CUTOFF", "RESO", "ENV SWP", "1/3"] {
        assert!(
            back.iter().any(|line| line == caption),
            "a fourth click returns to page 1 ({caption}): {back:?}"
        );
    }

    // Dragging the page-2 middle cell writes knob 4 and leaves every other knob alone.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[2].center(),
        Modifiers::NONE,
    );
    let height = cells.knobs[0].height();
    let before = knobs(&shared);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[1].center(),
        -height * 0.2,
    );
    let after = knobs(&shared);
    assert!(
        after[4] > before[4],
        "the page-2 middle cell writes knob 4: {} -> {}",
        before[4],
        after[4]
    );
    for (index, (before, after)) in before.iter().zip(after.iter()).enumerate() {
        if index != 4 {
            assert_eq!(before, after, "page 2 leaves knob {index} alone");
        }
    }

    // Page 3's cells write knobs 6, 7 and 8; the waveform detent snaps on release.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[2].center(),
        Modifiers::NONE,
    );
    let before = knobs(&shared);
    for cell in 0..3 {
        drag_knob(
            &ctx,
            &mut panel,
            &shared,
            cells.knobs[cell].center(),
            -height * 0.4,
        );
    }
    let after = knobs(&shared);
    for index in 0..6 {
        assert_eq!(
            before[index], after[index],
            "page 3 leaves knob {index} alone"
        );
    }
    assert!(
        after[6] > before[6],
        "page 3's first cell writes knob 6: {} -> {}",
        before[6],
        after[6]
    );
    assert!(
        after[7] > before[7],
        "page 3's middle cell writes knob 7: {} -> {}",
        before[7],
        after[7]
    );
    assert!(
        (after[8] - Waveform::Square.position()).abs() < 1e-4,
        "page 3's last cell writes knob 8 and rests on a waveform detent: {}",
        after[8]
    );
}

#[test]
fn the_mutator_keys_write_gate_and_cycle_destination() {
    let ctx = Context::default();
    let (mut panel, shared) = mutator_panel();
    shared.slots[1].set_kind(EffectKind::Mutator);
    shared.slots[1].set_mode(Destination::Both.index() as u8);
    let cells = mutator_cells();

    // ENV/GATE is switch 0: the key reads ENV unlit and flips to GATE lit.
    assert!(!shared.slots[0].switch(0), "a fresh mutator follows ENV");
    let words = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    assert!(
        words.iter().any(|line| line == "ENV") && !words.iter().any(|line| line == "GATE"),
        "the unlit key reads ENV: {words:?}"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[0].center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[0].switch(0), "a click flips switch 0");
    let words = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    assert!(
        words.iter().any(|line| line == "GATE") && !words.iter().any(|line| line == "ENV"),
        "the lit key reads GATE: {words:?}"
    );
    assert!(
        !shared.slots[1].switch(0),
        "the second slot's switch is untouched"
    );

    // The destination key cycles mode 0 -> 1 -> 2 -> 0 and paints VCF -> BOTH -> VCA -> VCF.
    assert_eq!(shared.slots[0].mode(), Destination::Vcf.index() as u8);
    for (mode, label) in [
        (Destination::Both, "BOTH"),
        (Destination::Vca, "VCA"),
        (Destination::Vcf, "VCF"),
    ] {
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells.extras[1].center(),
            Modifiers::NONE,
        );
        assert_eq!(shared.slots[0].mode(), mode.index() as u8);
        let words = row_words(
            &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
            &cells,
        );
        assert!(
            words.iter().any(|line| line == label),
            "the destination key reads {label}: {words:?}"
        );
        assert_eq!(
            shared.slots[1].mode(),
            Destination::Both.index() as u8,
            "the second slot's mode is untouched"
        );
    }

    // ON toggles the slot.
    assert!(shared.slots[0].is_on());
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.on.center(),
        Modifiers::NONE,
    );
    assert!(!shared.slots[0].is_on());
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.on.center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[0].is_on());

    // With learn picking, the destination key is a door like the page key: it records nothing and changes nothing.
    panel.learn = Step::Choosing;
    let mode = shared.slots[0].mode();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].mode(), mode);
    assert_eq!(
        panel.learn,
        Step::Choosing,
        "the destination key is not a learn target"
    );
}

#[test]
fn picking_mutator_resets_its_launch_controls_and_page() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Delay);
    for (index, value) in [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.1]
        .into_iter()
        .enumerate()
    {
        shared.slots[0].set_knob(index, value);
    }
    shared.slots[0].set_switch(0, true);
    shared.slots[0].set_mode(2);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let cells = mutator_cells();

    pick_from_heading(
        &ctx,
        &mut panel,
        &shared,
        cells.heading.center(),
        EffectKind::Mutator,
    );
    let read = knobs(&shared);
    assert_eq!(read, EffectKind::Mutator.launch());
    assert!(!shared.slots[0].switch(0));
    assert!(!shared.slots[0].switch(1));
    assert_eq!(shared.slots[0].mode(), 0);
    let words = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    assert!(
        words.iter().any(|line| line == "1/3"),
        "a fresh pick starts on page 1: {words:?}"
    );

    // Moving a mutator to page 3 and leaving the kind returns to page 1 on the way back.
    for _ in 0..2 {
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells.extras[2].center(),
            Modifiers::NONE,
        );
    }
    let words = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    assert!(
        words.iter().any(|line| line == "3/3"),
        "page 3 is up before the kind changes: {words:?}"
    );
    pick_from_heading(
        &ctx,
        &mut panel,
        &shared,
        cells.heading.center(),
        EffectKind::Chorus,
    );
    pick_from_heading(
        &ctx,
        &mut panel,
        &shared,
        cells.heading.center(),
        EffectKind::Mutator,
    );
    let words = row_words(
        &run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]),
        &cells,
    );
    assert!(
        words.iter().any(|line| line == "1/3"),
        "the kind change resets the page to 1: {words:?}"
    );
}

#[test]
fn every_mutator_knob_is_learnable_and_the_destination_is_not() {
    let ctx = Context::default();
    let (mut panel, shared) = mutator_panel();
    let cells = mutator_cells();
    let scope = EffectScope::TrackFx {
        device: DeviceScope::Device(1),
        slot: 0,
    };
    let key = EffectPageKey::Track { device: 1, slot: 0 };
    for page in 1..=3usize {
        panel.set_effect_page(key, EffectKind::Mutator, page);
        for cell in 0..3usize {
            let index = (page - 1) * 3 + cell;
            panel.learn = Step::Choosing;
            click_in(
                &ctx,
                design_screen(),
                &mut panel,
                &shared,
                cells.knobs[cell].center(),
                Modifiers::NONE,
            );
            assert_eq!(
                panel.learn,
                Step::Listening(PerformanceTarget::EffectKnob {
                    scope,
                    index: index as u8,
                }),
                "page {page} cell {cell} teaches effect knob {index}"
            );
        }
    }

    // ENV/GATE teaches switch 0.
    panel.set_effect_page(key, EffectKind::Mutator, 1);
    panel.learn = Step::Choosing;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[0].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::EffectSwitch { scope, index: 0 }),
        "ENV/GATE teaches effect switch 0"
    );

    // The destination key records no target and writes no mode.
    panel.learn = Step::Choosing;
    let mode = shared.slots[0].mode();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(panel.learn, Step::Choosing);
    assert_eq!(shared.slots[0].mode(), mode);
}

#[test]
fn the_mutator_keys_and_pages_explain_themselves() {
    let ctx = Context::default();
    let (mut panel, shared) = mutator_panel();
    let cells = mutator_cells();
    let text = |words: Vec<String>| words.join("\n");

    let words = text(hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.extras[0].center(),
    ));
    for phrase in ["MUTATOR ENV/GATE", "ENV", "GATE", "sensitivity"] {
        assert!(
            words.contains(phrase),
            "the ENV/GATE key tip carries {phrase:?}: {words}"
        );
    }

    let words = text(hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.extras[1].center(),
    ));
    for phrase in ["MUTATOR LFO DEST", "VCF", "BOTH", "VCA"] {
        assert!(
            words.contains(phrase),
            "the destination key tip carries {phrase:?}: {words}"
        );
    }

    let words = text(hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.extras[2].center(),
    ));
    for phrase in ["EFFECT PAGE", "1/3", "2/3", "3/3"] {
        assert!(
            words.contains(phrase),
            "the page key tip carries {phrase:?}: {words}"
        );
    }

    let words = text(hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.heading.center(),
    ));
    assert!(
        words.contains("Now MUTATOR."),
        "the heading names the kind behind the door: {words}"
    );
    assert!(
        words.contains(EffectKind::Mutator.says()),
        "the heading carries the kind's sentence: {words}"
    );
}

#[test]
fn the_mutator_captions_fit_at_the_smallest_window() {
    let ctx = Context::default();
    let (mut panel, shared) = mutator_panel();
    let window = Rect::from_min_size(Pos2::ZERO, ui::theme::DESIGN_SIZE * 0.65);
    let track_key = EffectPageKey::Track { device: 1, slot: 0 };
    let global_key = EffectPageKey::Global { slot: 0 };
    for (page, captions, counter) in [
        (1usize, ["CUTOFF", "RESO", "ENV SWP"], "1/3"),
        (2, ["SENS", "ATTACK", "RELEASE"], "2/3"),
        (3, ["RATE", "LFO DEP", "WAVE"], "3/3"),
    ] {
        panel.set_effect_page(track_key, EffectKind::Mutator, page);
        panel.set_effect_page(global_key, EffectKind::Mutator, page);
        let painted = painted_text(&run_frame(&ctx, window, &mut panel, &shared, vec![]));
        for caption in captions {
            assert!(
                painted.iter().any(|text| text == caption),
                "page {page} paints {caption} in full at 0.65x: {painted:?}"
            );
        }
        assert!(
            painted.iter().any(|text| text == counter),
            "page {page} paints {counter} at 0.65x: {painted:?}"
        );
    }
}
