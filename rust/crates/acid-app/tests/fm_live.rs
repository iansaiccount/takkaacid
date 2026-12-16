//! The FM face, driven through `draw_panel`: its six dials and `ALGO`, the patch heading and its card.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::fm_panel;
use acid_app::ui::layout::{layout, roll_area, scale};
use acid_app::ui::roll;
use acid_app::ui::sampler_panel::{
    LfoControl, card_rect, card_rows, dials, heading_cell, lfo_cell,
};
use acid_app::ui::strip::StripCell;
use acid_app::ui::switches::{self, Switch};
use acid_app::ui::{dispatch, edit};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use eframe::egui::Key;
use eframe::egui::{Context, Event, Modifiers};

mod common;
use common::*;

fn an_fm() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(DeviceKind::Fm);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "FM 1".to_string(),
        kind: DeviceKind::Fm,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
    }];
    panel.strip.selected = 0;
    panel.selected = 0;
    (panel, shared)
}

#[test]
fn the_six_fm_dials_and_algo_write_their_atomics() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());

    let cells: Vec<_> = dials()
        .enumerate()
        .map(|(slot, knob)| (knob, l.knobs.cells[slot]))
        .collect();
    assert_eq!(cells.len(), 6);
    for (knob, cell) in cells {
        let before = knob.read(&shared);
        wheel_at(&ctx, &mut panel, &shared, cell.center(), 100.0);
        assert!((knob.read(&shared) - before).abs() > 0.05, "{knob:?} stuck");
    }

    let cell = fm_panel::algo_cell(&l);
    let face = painted_text(&paint(&ctx, &mut panel, &shared));
    for caption in [
        "TUNING",
        "CUT OFF",
        "RESONANCE",
        "ENV MOD",
        "DECAY",
        "ACCENT",
        "ALGO",
    ] {
        assert!(
            face.iter().any(|t| t == caption),
            "missing caption {caption}: {face:?}"
        );
    }
    assert!(
        !face.iter().any(|t| t == "ZONE"),
        "FM face must have no ZONE"
    );
    let keys = acid_app::ui::stepper::layout(cell, scale(screen()));
    assert_eq!(shared.fm_algo(), 0);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.fm_algo(), 1, "ALGO up key steps one algorithm");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.fm_algo(), 0, "ALGO down key steps back");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.fm_algo(), 31, "ALGO down at 01 wraps to 32");
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.fm_algo(), 0, "ALGO up at 32 wraps to 01");
}

#[test]
fn the_algo_selector_cycles_with_arrow_keys_when_selected() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let cell = fm_panel::algo_cell(&layout(screen()));
    let keys = acid_app::ui::stepper::layout(cell, scale(screen()));

    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.fm_algo(),
        0,
        "arrow keys leave the selector alone until it is selected"
    );

    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.fm_algo(), 31, "down at 01 wraps to 32");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.fm_algo(), 0, "up at 32 wraps to 01");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.fm_algo(), 1, "up steps to 02");

    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.fm_algo(),
        0,
        "clicking an arrow still steps and selects"
    );
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.fm_algo(),
        31,
        "the arrow key selection also drives the keyboard"
    );

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(
            Key::ArrowUp,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )],
    );
    assert_eq!(
        shared.fm_algo(),
        31,
        "shift+up stays the tempo shortcut, not the selector (tests/keys pins the tempo dispatch)"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(
            Key::ArrowUp,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )],
    );

    panel.help_visible = true;
    run_on(&ctx, &mut panel, &shared, vec![]);
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.fm_algo(),
        31,
        "a card blocks the selector's arrow keys"
    );
    panel.help_visible = false;

    let focus = acid_app::ui::stepper::focus_id(fm_panel::ALGO_SELECTOR_ID);
    click(
        &ctx,
        &mut panel,
        &shared,
        layout(screen()).knobs.cells[0].center(),
    );
    assert!(
        !ctx.memory(|memory| memory.has_focus(focus)),
        "clicking another control releases the selector"
    );
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.fm_algo(),
        31,
        "the arrow key is no longer the selector's after it loses focus"
    );
}

#[test]
fn the_fm_lfo_row_writes_shape_and_destination() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    let shape = lfo_cell(band, 0, LfoControl::Shape);
    let dest = lfo_cell(band, 0, LfoControl::Dest);
    let before = shared.lfo(0);
    click(&ctx, &mut panel, &shared, shape.center());
    assert_ne!(shared.lfo(0).shape, before.shape);
    let after_shape = shared.lfo(0);
    click(&ctx, &mut panel, &shared, dest.center());
    assert_ne!(shared.lfo(0).dest, after_shape.dest);
}

#[test]
fn the_fm_heading_opens_the_card_and_its_rows_answer_requests() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    click(&ctx, &mut panel, &shared, heading_cell(band).center());
    assert!(panel.fm_card, "the heading opens the FM patch card");
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "FM PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|t| t == "FM INIT"));

    let area = card_rect(common::panel(), scale_of());
    let rows = card_rows(area, scale_of());
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.fm_card);
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref name)) if name == "FM INIT"
    ));

    panel.fm_card = true;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = card_rows(card_rect(common::panel(), scale_of()), scale_of());
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(matches!(panel.device_request, Some(Request::ImportFmSysex)));
}

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> eframe::egui::FullOutput {
    common::run_frame(ctx, screen(), panel, shared, vec![])
}

#[test]
fn fm_shows_the_roll_switch_and_opens_the_piano_roll() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 0, 4))
        .expect("room for a note");
    shared.set_pattern(Arc::new(pattern));
    let l = layout(screen());
    let roll_at = switches::cell(DeviceKind::Fm, l.switches, Switch::Roll).center();
    let before = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(before.iter().any(|t| t == "ROLL"));
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll, "ROLL opens the FM roll");
    let during = painted_text(&paint(&ctx, &mut panel, &shared));
    let low = edit::pitch_name(edit::from_midi_note(24).0, edit::from_midi_note(24).1);
    assert!(
        during.iter().any(|t| t.as_str() == low),
        "FM roll gutter missing: {during:?}"
    );
    assert!(!during.iter().any(|t| t == "CUT OFF"));
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(!panel.roll);
    click(&ctx, &mut panel, &shared, l.steps.center());
    assert!(panel.roll, "clicking the FM preview opens the roll");
}

#[test]
fn fm_roll_click_adds_note_and_ctrl_z_undoes_it() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.roll = true;
    let _ = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len();
    let r = roll::layout(roll_area(&l), columns, s);
    let at = roll::cell_rect(&r, 2, columns, 12).center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(shared.pattern().note_count(), 1);
    let mut bank = PatternBank::new_empty();
    assert!(matches!(
        dispatch::handle(
            dispatch::KeyPress {
                key: Key::Z,
                shift: false,
                ctrl: true
            },
            &mut panel,
            &shared,
            &mut bank,
        ),
        dispatch::Handled::Selection
    ));
    assert_eq!(shared.pattern().note_count(), 0);
}

#[test]
fn fm_step_entry_records_the_dry_played_note_with_velocity_and_accent() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 1;
    panel.roll = true;
    shared.midi_accent.store(
        acid_app::midi::message::is_accent(110),
        std::sync::atomic::Ordering::Relaxed,
    );
    shared.notes.press(36);
    assert!(shared.waiting.push(36, 110));
    run_on(&ctx, &mut panel, &shared, vec![]);
    let note = *shared.pattern().notes().next().expect("note recorded");
    assert_eq!(
        (note.start, note.length, note.midi(), note.velocity),
        (1, 1, 36, 110)
    );
    assert!(note.accent);
    assert_eq!(panel.selected, 2);
}

#[test]
fn fm_random_generates_a_chord_progression() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    shared.set_pattern(Arc::new(Pattern::empty()));
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let at = acid_app::ui::perform::cell(l.perform.area, acid_app::ui::perform::Perform::Randomise)
        .center();
    click(&ctx, &mut panel, &shared, at);
    let after = *shared.pattern();
    assert!(
        after.note_count() >= 6,
        "FM RANDOM writes chords, not single notes"
    );
    let mut starts: Vec<u8> = after.notes().map(|note| note.start).collect();
    starts.sort_unstable();
    starts.dedup();
    assert!(starts.len() >= 2);
    for start in starts {
        let chord: Vec<_> = after.notes().filter(|note| note.start == start).collect();
        assert_eq!(chord.len(), 3, "each chord has three notes");
        assert!(chord.iter().all(|note| note.length > 1));
    }
}

#[test]
fn clicking_a_fm_roll_pitch_label_previews_the_note() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.roll = true;
    let _ = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len();
    let r = roll::layout(roll_area(&l), columns, s);
    let row = 12usize;
    let at = eframe::egui::Pos2::new(
        r.gutter.center().x,
        roll::cell_rect(&r, 0, columns, row).center().y,
    );
    let midi = roll::midi_of_row(panel.roll_low, row) as u8;
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    );
    assert_eq!(shared.notes.last(), Some(midi));
    run_on(&ctx, &mut panel, &shared, vec![release(at)]);
    assert_eq!(shared.notes.last(), None);
}
