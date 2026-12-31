//! The robot's face, driven through real egui frames: its one-page `SOURCE` key, `MIX`/`SHIFT` dials, `MOD` door, its
//! setup-hint tooltips, its learn targets and its launch reset.
//!
//! Everything is measured at the design size, where the mixer's band rows are their design pixels, and every position comes
//! from `ui::mixer_panel::band_rects` — the same geometry the face paints with.

mod common;

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::effects::EffectKind;
use acid_app::midi::performance::{DeviceScope, EffectScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::learn::Step;
use acid_app::ui::mixer_panel::{self, Column};
use acid_app::ui::{self, PanelState, SampleDoor, SlotTarget};
use acid_core::vocoder::ModSource;
use common::{click_in, design_screen, hover, painted_text_rects, run_frame};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

/// The mixer band's geometry at the design size, where 56 px is 56 px.
fn upper_band() -> Rect {
    ui::layout::mixer_areas(&ui::layout::layout(design_screen())).band
}

/// The console's card anchor: the strips and band together, which the effect picker centres on.
fn card_panel() -> Rect {
    ui::layout::mixer_areas(&ui::layout::layout(design_screen())).card_panel()
}

/// The three knob cells and the two spare keys of the first slot's track row.
fn robot_cells() -> mixer_panel::ColumnRects {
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

/// A panel with the console up and the first slot a robot, on both rows, at its launch positions.
fn robot_panel() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Robot);
    let panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.global.slots[0].set_kind(EffectKind::Robot);
    for slot in [&shared.slots[0], &panel.global.slots[0]] {
        for (index, value) in EffectKind::Robot.launch().into_iter().enumerate() {
            slot.set_knob(index, value);
        }
    }
    (panel, shared)
}

/// The robot panel with ACID 1..=3 on the strip — the shape the sidechain card lists.
fn three_track_robot_panel() -> (PanelState, Arc<SharedState>) {
    let (mut panel, shared) = robot_panel();
    panel.strip.cells = (1..=3)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            number,
            kind: DeviceKind::Acid,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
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
fn the_robot_is_picked_from_the_effect_picker_after_the_vocoder() {
    // The picker is the catalogue: Robot is offered after Vocoder at index 13, and picking its row makes the slot a Robot.
    let offered = ui::effect_picker::offered(false, DeviceKind::Acid);
    let position = offered
        .iter()
        .position(|kind| *kind == EffectKind::Robot)
        .expect("the picker offers the robot");
    assert_eq!(position, 13, "ROBOT is the fourteenth kind");
    assert_eq!(offered[position - 1], EffectKind::Vocoder);

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let heading = robot_cells().heading.center();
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
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.kinds[position].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].kind(), EffectKind::Robot);
    assert!(panel.effect_picker.is_none(), "picking closes the card");
    let knobs: Vec<f32> = (0..acid_app::state::FX_KNOBS)
        .map(|index| shared.slots[0].knob(index))
        .collect();
    assert_eq!(knobs, EffectKind::Robot.launch());
}

#[test]
fn the_robot_row_draws_its_captions_and_writes_its_slot_knobs() {
    let ctx = Context::default();
    let (mut panel, shared) = robot_panel();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let band = upper_band();
    let words: Vec<String> = painted_text_rects(&output)
        .into_iter()
        .filter(|(rect, _)| band.intersects(*rect))
        .map(|(_, text)| text)
        .collect();
    for caption in ["MIX", "SHIFT", "DEVICE", "MOD"] {
        assert_eq!(
            words.iter().filter(|line| *line == caption).count(),
            2,
            "{caption} on the track's row and the rack's"
        );
    }
    let cells = robot_cells();
    let row_words: Vec<String> = painted_text_rects(&output)
        .into_iter()
        .filter(|(rect, _)| cells.cell.contains(rect.center()))
        .map(|(_, text)| text)
        .collect();
    for caption in ["MIX", "SHIFT", "DEVICE", "MOD"] {
        assert_eq!(
            row_words.iter().filter(|line| *line == caption).count(),
            1,
            "the robot's track row paints {caption} once: {row_words:?}"
        );
    }
    for absent in ["RELEASE", "1/2", "SEND", "INSERT", "RES", "ATTACK"] {
        assert!(
            !row_words.iter().any(|line| line == absent),
            "the one-page robot row does not paint {absent}: {row_words:?}"
        );
    }
    let height = cells.knobs[0].height();
    let mix_before = shared.slots[0].knob(1);
    let rack_mix_before = panel.global.slots[0].knob(1);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[0].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(1) > mix_before,
        "the first cell's MIX dial writes the slot's second knob: {} -> {}",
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
        cells.knobs[1].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(2) > shift_before,
        "the second cell's SHIFT dial writes the slot's third knob: {} -> {}",
        shift_before,
        shared.slots[0].knob(2)
    );

    // The third cell is blank and inert: dragging it writes nothing at all.
    let untouched: Vec<f32> = (0..6).map(|index| shared.slots[0].knob(index)).collect();
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[2].center(),
        -height * 0.2,
    );
    let after: Vec<f32> = (0..6).map(|index| shared.slots[0].knob(index)).collect();
    assert_eq!(after, untouched, "the blank third cell writes no knob");
}

#[test]
fn the_source_key_cycles_through_its_sources_and_wraps() {
    let ctx = Context::default();
    let (mut panel, shared) = robot_panel();
    let key = robot_cells().extras[0].center();
    let source = |shared: &SharedState| ModSource::from_position(shared.slots[0].knob(0));
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    assert_eq!(
        source(&shared),
        ModSource::Device,
        "a fresh robot listens to its key (SELF until one is picked)"
    );

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::NONE,
    );
    assert_eq!(source(&shared), ModSource::Sample);
    assert!(
        (shared.slots[0].knob(0) - source_position(ModSource::Sample)).abs() < 1e-4,
        "SOURCE rests on the SAMPLE detent"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::NONE,
    );
    assert_eq!(source(&shared), ModSource::Device);
    assert!(
        shared.slots[0].knob(0).abs() < 1e-4,
        "SOURCE wraps back to the DEVICE detent"
    );
}

#[test]
fn the_mod_door_opens_the_sample_browser_for_sample() {
    let ctx = Context::default();
    let (mut panel, shared) = robot_panel();
    let door = robot_cells().extras[1].center();

    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        door,
        Modifiers::NONE,
    );
    assert!(
        panel.sample_browser.open,
        "the MOD door opens the sample browser"
    );
    assert!(
        panel.sample_browser.dir.is_dir(),
        "the browser starts on an existing folder: {:?}",
        panel.sample_browser.dir
    );
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::Vocoder(SlotTarget {
            slot: 0,
            global: false
        }))
    );
}

#[test]
fn the_mod_door_opens_the_sidechain_card_for_device_and_names_self() {
    let ctx = Context::default();
    let (mut panel, shared) = three_track_robot_panel();
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(0);
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        robot_cells().extras[1].center(),
    );
    assert!(
        words.iter().any(|line| line.contains("SELF"))
            && words.iter().any(|line| line.contains("its own sound")),
        "an unkeyed DEVICE door says SELF and its own sound: {words:?}"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        robot_cells().extras[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sidechain_picker,
        Some(SlotTarget {
            slot: 0,
            global: false
        }),
        "DEVICE opens the compressor's own sidechain card"
    );
}

#[test]
fn the_robot_source_and_mod_tips_carry_the_setup_hint() {
    let ctx = Context::default();
    let (mut panel, shared) = robot_panel();
    let cells = robot_cells();
    for (name, at) in [
        ("SOURCE", cells.extras[0].center()),
        ("MOD", cells.extras[1].center()),
    ] {
        let words = hover(&ctx, &mut panel, &shared, design_screen(), at);
        for phrase in ["dry spoken phrase", "hold a chord"] {
            assert!(
                words.iter().any(|line| line.contains(phrase)),
                "the robot {name} tip carries {phrase:?}: {words:?}"
            );
        }
    }

    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.knobs[0].center(),
    );
    assert!(
        words.iter().any(|line| line.contains("ROBOT MIX")),
        "the first dial is tipped ROBOT MIX: {words:?}"
    );
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        cells.knobs[1].center(),
    );
    assert!(
        words.iter().any(|line| line.contains("ROBOT SHIFT")),
        "the second dial is tipped ROBOT SHIFT: {words:?}"
    );
}

#[test]
fn the_robot_learns_source_mix_and_shift_and_never_mod() {
    let ctx = Context::default();
    let (mut panel, shared) = robot_panel();
    let cells = robot_cells();
    let scope = EffectScope::TrackFx {
        device: DeviceScope::Device(1),
        slot: 0,
    };
    for (cell, index) in [
        (cells.extras[0].center(), 0usize),
        (cells.knobs[0].center(), 1usize),
        (cells.knobs[1].center(), 2usize),
    ] {
        panel.learn = Step::Choosing;
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cell,
            Modifiers::NONE,
        );
        assert_eq!(
            panel.learn,
            Step::Listening(PerformanceTarget::EffectKnob {
                scope,
                index: index as u8,
            }),
            "cell {index} teaches the existing effect-knob target"
        );
    }

    // The MOD door is a door like SC, not a learn target: a pick click leaves the flow choosing.
    panel.learn = Step::Choosing;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells.extras[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        Step::Choosing,
        "the robot's MOD door is not learnable"
    );
    assert!(panel.sidechain_picker.is_none() && !panel.sample_browser.open);
}

#[test]
fn picking_the_robot_resets_the_six_knobs_to_launch() {
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Delay);
    for (index, value) in [0.2, 0.3, 0.4, 0.5, 0.6, 0.7].into_iter().enumerate() {
        shared.slots[0].set_knob(index, value);
    }
    shared.slots[0].set_kind(EffectKind::Robot);
    let knobs: Vec<f32> = (0..6).map(|index| shared.slots[0].knob(index)).collect();
    assert_eq!(knobs, vec![0.0, 0.9, 0.5, 0.0, 0.0, 0.0]);
}
