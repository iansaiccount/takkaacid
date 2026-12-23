//! The vocoder's face, driven through real egui frames: its three knobs, its `MOD` door and the file-picker request.
//!
//! Everything is measured at the design size, where the mixer's band rows are their design pixels, and every position comes
//! from `ui::mixer_panel::band_rects` — the same geometry the face paints with.

mod common;

use std::sync::Arc;

use acid_app::device::DeviceKind;
use acid_app::effects::EffectKind;
use acid_app::state::SharedState;
use acid_app::ui::layout;
use acid_app::ui::mixer_panel::{self, Column};
use acid_app::ui::{self, PanelState, SlotTarget};
use acid_core::vocoder::ModSource;
use common::{click_in, design_screen, hover, painted_text_rects, run_frame};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

/// The mixer band's geometry at the design size, where 56 px is 56 px.
fn upper_band() -> Rect {
    layout::mixer_areas(layout::layout(design_screen()).knobs.area).band
}

/// The three knob cells and the two spare keys of the first slot's track row.
fn vocoder_cells() -> mixer_panel::ColumnRects {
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

/// A panel with the console up and the first slot a vocoder, on both rows.
fn vocoder_panel() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Vocoder);
    let panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.global.slots[0].set_kind(EffectKind::Vocoder);
    // `set_kind` keeps the outgoing kind's knob positions, so state what a fresh vocoder launches on.
    for slot in [&shared.slots[0], &panel.global.slots[0]] {
        for (index, value) in EffectKind::Vocoder.launch().into_iter().enumerate() {
            slot.set_knob(index, value);
        }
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

/// The knob position one catalogue entry rests at.
fn source_position(source: ModSource) -> f32 {
    source.index() as f32 / (ModSource::ALL.len() - 1) as f32
}

#[test]
fn the_vocoder_is_picked_from_the_effect_picker() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let heading = vocoder_cells().heading.center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        heading,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.effect_picker,
        Some(SlotTarget {
            slot: 0,
            global: false
        })
    );
    let target = panel.effect_picker.expect("the heading opened the picker");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(upper_band(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    let row = ui::effect_picker::offered(false, DeviceKind::Acid)
        .iter()
        .position(|kind| *kind == EffectKind::Vocoder)
        .expect("the picker offers the vocoder");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.kinds[row].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].kind(), EffectKind::Vocoder);
    assert!(panel.effect_picker.is_none(), "picking closes the card");
}

#[test]
fn the_vocoder_row_draws_its_captions_and_writes_its_slot_knobs() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let band = upper_band();
    let words: Vec<String> = painted_text_rects(&output)
        .into_iter()
        .filter(|(rect, _)| band.intersects(*rect))
        .map(|(_, text)| text)
        .collect();
    for caption in ["SOURCE", "MIX", "SHIFT"] {
        assert_eq!(
            words.iter().filter(|line| *line == caption).count(),
            2,
            "{caption} on the track's row and the rack's"
        );
    }
    assert_eq!(
        words.iter().filter(|line| *line == "MOD").count(),
        2,
        "the door on both rows"
    );

    let cells = vocoder_cells();
    let height = cells.knobs[1].height();
    let mix_before = shared.slots[0].knob(1);
    let rack_mix_before = panel.global.slots[0].knob(1);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[1].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(1) > mix_before,
        "MIX writes the slot's second knob: {} -> {}",
        mix_before,
        shared.slots[0].knob(1)
    );
    assert_eq!(
        panel.global.slots[0].knob(1),
        rack_mix_before,
        "and the rack's row keeps its own"
    );

    let shift_before = shared.slots[0].knob(2);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[2].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(2) > shift_before,
        "SHIFT writes the slot's third knob: {} -> {}",
        shift_before,
        shared.slots[0].knob(2)
    );
}

#[test]
fn the_source_knob_steps_through_its_sources_and_wraps() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let knob = vocoder_cells().knobs[0];
    let half = knob.height() * 0.5;
    let source = |shared: &SharedState| ModSource::from_position(shared.slots[0].knob(0));
    shared.slots[0].set_knob(0, source_position(ModSource::Own));
    assert_eq!(
        source(&shared),
        ModSource::Own,
        "a fresh vocoder listens to itself"
    );

    drag_knob(&ctx, &mut panel, &shared, knob.center(), -half);
    assert_eq!(source(&shared), ModSource::Sample);
    assert!(
        (shared.slots[0].knob(0) - source_position(ModSource::Sample)).abs() < 1e-4,
        "SOURCE rests on the SAMPLE detent"
    );
    drag_knob(&ctx, &mut panel, &shared, knob.center(), -half);
    assert_eq!(source(&shared), ModSource::Device);
    assert!(
        (shared.slots[0].knob(0) - source_position(ModSource::Device)).abs() < 1e-4,
        "SOURCE rests on the DEVICE detent"
    );

    // The ring closes: stepping back down wraps the source round to SELF.
    drag_knob(&ctx, &mut panel, &shared, knob.center(), half);
    assert_eq!(source(&shared), ModSource::Sample);
    drag_knob(&ctx, &mut panel, &shared, knob.center(), half);
    assert_eq!(source(&shared), ModSource::Own);
    assert!(
        shared.slots[0].knob(0).abs() < 1e-4,
        "SOURCE is back at the SELF detent"
    );
}

#[test]
fn the_mod_door_opens_the_file_picker_for_sample_and_is_inert_for_self() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let door = vocoder_cells().extras[1].center();

    // SELF has nothing to pick: the click leaves the door inert.
    shared.slots[0].set_knob(0, source_position(ModSource::Own));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        door,
        Modifiers::NONE,
    );
    assert_eq!(panel.vocoder_sample_request, None, "SELF opens nothing");

    // SAMPLE asks `main` for the file picker on this slot.
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        door,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.vocoder_sample_request,
        Some(SlotTarget {
            slot: 0,
            global: false
        })
    );
}

#[test]
fn the_mod_door_tip_names_what_it_opens_and_what_is_loaded() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let door = vocoder_cells().extras[1].center();

    // SAMPLE with no file loaded says so.
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("no sample")),
        "the dark sample door says there is no sample: {words:?}"
    );

    // Once a sample is loaded the same door says it is loaded.
    shared.slots[0].set_sample(Some(vec![0.1; 16].into()));
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("Sample loaded")),
        "the lit sample door says a sample is loaded: {words:?}"
    );

    // A keyed DEVICE door names the track it is keyed from.
    panel.strip.cells = (1..=2)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            number,
            kind: DeviceKind::Acid,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
        })
        .collect();
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(2);
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("ACID 2")),
        "the keyed door names its source track: {words:?}"
    );
}

#[test]
fn a_loaded_sample_lands_on_the_slot_the_door_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vowel.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&path, acid_app::wav::encode(&tone, 22_050.0)).unwrap();

    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vocoder_cells().extras[1].center(),
        Modifiers::NONE,
    );
    let target = panel
        .vocoder_sample_request
        .take()
        .expect("the MOD door asked for the picker");
    let sample = acid_app::persist::load_vocoder_sample(&path, 48_000.0)
        .expect("the WAV decodes at the engine rate");
    target
        .slot(&panel)
        .expect("the slot the door was clicked on is still there")
        .set_sample(Some(sample.clone()));

    let loaded = shared.slots[0]
        .sample()
        .expect("the slot holds the looped modulator");
    assert_eq!(loaded, sample);
    assert!(!loaded.is_empty(), "the decoded sample has frames");
}
