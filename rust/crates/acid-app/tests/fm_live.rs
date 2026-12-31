//! The FM face, driven through `draw_panel`: its six dials and `ALGO`, the patch heading and its card.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::fm_banks::{self, FmVoice};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::bottom_row;
use acid_app::ui::device_box;
use acid_app::ui::fm_panel;
use acid_app::ui::layout::{knob_rows, layout, roll_area, scale};
use acid_app::ui::patch_card::{
    bank_menu_next_rect, bank_menu_prev_rect, bank_menu_rect, bank_menu_rows, bank_option_rect,
    bank_rect, import_rect, patch_card_rows,
};
use acid_app::ui::roll;
use acid_app::ui::sampler_panel::{
    LfoControl, card_rect, dials, lfo_cell, page_count, page_of, page_start,
};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{dispatch, edit};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use eframe::egui::Key;
use eframe::egui::{Context, Event, Modifiers};

mod common;
use common::*;

/// The centre of the patch heading in the `DEVICE` box.
fn heading_centre() -> eframe::egui::Pos2 {
    device_box::layout(&layout(screen())).patch.center()
}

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
        key_locked: false,
        auto_locked: false,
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

    let tone_cells = knob_rows(l.knobs.area).tone.cells;
    let cells: Vec<_> = dials()
        .enumerate()
        .map(|(slot, knob)| (knob, tone_cells[slot]))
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
    let keys = acid_app::ui::stepper::layout_in(cell, l.knobs.area.height(), scale(screen()));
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
    let keys = acid_app::ui::stepper::layout_in(
        cell,
        layout(screen()).knobs.area.height(),
        scale(screen()),
    );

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
        knob_rows(layout(screen()).knobs.area).tone.cells[0].center(),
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
    let band = layout(screen()).knobs.area;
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
    click(&ctx, &mut panel, &shared, heading_centre());
    assert!(panel.patch_card.open, "the heading opens the FM patch card");
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "FM PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|t| t == "FM INIT"));
    assert!(rendered.iter().any(|t| t.contains("BANK: TakkaAcid")));

    let area = card_rect(common::panel(), scale_of());
    let rows = patch_card_rows(area, scale_of());
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(!panel.patch_card.open);
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref voice)) if voice == &FmVoice::takka("FM INIT")
    ));

    panel.patch_card.open = true;
    panel.patch_card.bank = "takka".to_string();
    panel.patch_card.bank_open = false;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(
        &ctx,
        &mut panel,
        &shared,
        import_rect(area, scale_of()).center(),
    );
    assert!(matches!(panel.device_request, Some(Request::ImportFmSysex)));
}

#[test]
fn the_fm_card_bank_dropdown_lists_takka_and_the_factory_rom_banks() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();

    let seen = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        bank_rect(area, s).center(),
    );
    assert!(
        seen.iter().any(|line| line.contains("FM BANK")),
        "bank selector has help: {seen:?}"
    );

    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(
        panel.patch_card.bank_open,
        "the bank selector opens the menu"
    );
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    let titles: Vec<String> = rendered
        .into_iter()
        .filter(|line| {
            [
                "TakkaAcid",
                "Master (EU/JP)",
                "Keyboard & Plucked",
                "Orchestral & Percussive",
                "Synth, Complex & Effects",
                "Master (US)",
                "Keyboard & Plucked (2)",
                "Orchestral & Percussive (2)",
                "Synth, Complex & Effects (2)",
            ]
            .contains(&line.as_str())
        })
        .collect();
    assert_eq!(
        titles,
        vec![
            "TakkaAcid",
            "Master (EU/JP)",
            "Keyboard & Plucked",
            "Orchestral & Percussive",
            "Synth, Complex & Effects",
            "Master (US)",
            "Keyboard & Plucked (2)",
            "Orchestral & Percussive (2)",
            "Synth, Complex & Effects (2)",
        ]
    );
}

#[test]
fn choosing_a_bank_scopes_the_voice_rows_and_choosing_a_voice_sends_its_bank() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    let rom2a = fm_banks::banks(&[])
        .iter()
        .position(|bank| bank.key == "rom2a")
        .unwrap();
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, rom2a).center(),
    );
    assert!(panel.patch_card.open, "choosing a bank keeps the card open");
    assert_eq!(panel.patch_card.bank, "rom2a");
    assert!(!panel.patch_card.bank_open);
    assert_eq!(panel.patch_card.scroll, 0);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "PICCOLO"));
    assert!(!rendered.iter().any(|t| t == "GLASS EP"));

    let rows = patch_card_rows(area, s);
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(!panel.patch_card.open);
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref voice))
            if voice.bank == "rom2a" && voice.name == "PICCOLO"
    ));
}

#[test]
fn duplicate_voice_names_keep_their_own_bank_in_the_request() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    let rows = patch_card_rows(area, s);

    // ROM1A's PIANO 1 first.
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, 1).center(),
    );
    let banks = fm_banks::banks(&[]);
    let index = banks[1]
        .voices
        .iter()
        .position(|name| name == "PIANO   1")
        .unwrap();
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[index].center());
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref voice))
            if voice.bank == "rom1a" && voice.name == "PIANO   1"
    ));

    // ROM3A's PIANO 1 next.
    panel.patch_card.open = true;
    panel.patch_card.bank_open = false;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, 5).center(),
    );
    assert_eq!(panel.patch_card.bank, "rom3a");
    let index = banks[5]
        .voices
        .iter()
        .position(|name| name == "PIANO   1")
        .unwrap();
    click(&ctx, &mut panel, &shared, rows.rows[index].center());
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref voice))
            if voice.bank == "rom3a" && voice.name == "PIANO   1"
    ));
}

#[test]
fn choosing_a_bank_from_a_later_page_resets_to_page_one_and_pages_its_voices() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    let rows = patch_card_rows(area, s);
    click(&ctx, &mut panel, &shared, rows.next.center());
    click(&ctx, &mut panel, &shared, rows.next.center());
    assert!(panel.patch_card.scroll > 0, "NEXT reaches a later page");
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, 2).center(),
    );
    assert_eq!(panel.patch_card.bank, "rom1b");
    assert_eq!(panel.patch_card.scroll, 0, "a new bank starts on page 1");
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t.contains("PAGE 1 /")));

    click(&ctx, &mut panel, &shared, rows.next.center());
    click(&ctx, &mut panel, &shared, rows.next.center());
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    let last = fm_banks::banks(&[])[2].voices.last().cloned().unwrap();
    assert!(
        rendered.iter().any(|t| t == &last),
        "the selected ROM bank pages to its last voice {last}: {rendered:?}"
    );
}

#[test]
fn clicking_outside_the_bank_menu_closes_it_without_changing_bank() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(panel.patch_card.bank_open);
    let rows = patch_card_rows(area, s);
    click(&ctx, &mut panel, &shared, rows.close.center());
    assert!(
        panel.patch_card.open,
        "clicking outside the menu does not close the card"
    );
    assert!(!panel.patch_card.bank_open);
    assert_eq!(panel.patch_card.bank, "takka");
}

#[test]
fn import_sysex_stays_available_from_every_bank() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    let menu = bank_menu_rect(area, s);
    let menu_rows = bank_menu_rows(menu, s);
    let banks = fm_banks::banks(&[]);
    for (index, bank) in banks.iter().enumerate() {
        panel.patch_card.open = true;
        panel.patch_card.bank_open = true;
        panel.patch_card.bank_scroll = page_start(
            page_of(index, menu_rows),
            menu_rows,
            page_count(banks.len(), menu_rows),
        );
        panel.device_request = None;
        run_on(&ctx, &mut panel, &shared, vec![]);
        let slot = index - panel.patch_card.bank_scroll;
        click(
            &ctx,
            &mut panel,
            &shared,
            bank_option_rect(menu, s, slot).center(),
        );
        assert_eq!(panel.patch_card.bank, bank.key);
        click(&ctx, &mut panel, &shared, import_rect(area, s).center());
        assert!(
            matches!(panel.device_request, Some(Request::ImportFmSysex)),
            "import is available from {}",
            bank.title
        );
    }
}

#[test]
fn opening_the_card_selects_the_bank_of_the_playing_voice() {
    let (mut panel, shared) = an_fm();
    let voice = FmVoice {
        bank: "rom3a".to_string(),
        name: "PIANO   1".to_string(),
    };
    shared.set_want_fm_patch(Some(voice.clone()));
    assert!(fm_banks::fill_if_silent_with(&shared, &[]));
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    assert_eq!(panel.patch_card.bank, "rom3a");
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t.contains("Master (US)")));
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
    let roll_at = bottom_row::cell(l.actions, bottom_row::Action::Roll).center();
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
fn fm_roll_note_len_field_edits_a_selected_note() {
    let ctx = Context::default();
    let (mut panel, shared) = an_fm();
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.roll = true;
    let _ = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len();
    let r = roll::layout(roll_area(&l), columns, s);
    let note = *shared.pattern().notes().next().unwrap();
    let at = roll::note_rect(&r, &note, columns, panel.roll_low)
        .unwrap()
        .center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(panel.roll_selected, Some(0));

    let field = roll::note_len_rects(roll_area(&l), s).field.center();
    click(&ctx, &mut panel, &shared, field);
    panel.roll_len_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("40".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::Enter, Modifiers::default())],
    );
    assert_eq!(
        shared.pattern().notes[0].unwrap().length,
        40,
        "the shared roll's NOTE LEN edit reaches past the bar on FM too"
    );
    assert!(panel.dirty);
    assert_eq!(panel.roll_undo.len(), 1);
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
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "the FM roll waits for the note's release"
    );
    shared.notes.release(36);
    assert!(shared.waiting.push_release(36));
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
    let at = acid_app::ui::random_box::layout(&l, DeviceKind::Fm)
        .now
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

#[test]
fn an_imported_bank_follows_the_builtins_in_the_dropdown_and_plays_its_voice() {
    let (mut panel, shared) = an_fm();
    let mut packed = acid_app::fm_patches::takka_first().to_packed();
    packed.0[118..128].fill(b' ');
    packed.0[118..128].copy_from_slice(b"USER VOICE");
    panel.patch_card.banks = fm_banks::banks(&[acid_app::persist::SavedFmBank {
        name: "MY BANK".to_string(),
        voices: vec![packed],
    }]);
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    let menu_rows = bank_menu_rows(menu, s);
    // The imported bank sits after the twenty-one built-ins, on a later menu page; scroll to it.
    let imported_index = panel.patch_card.banks.len() - 1;
    panel.patch_card.bank_scroll = page_start(
        page_of(imported_index, menu_rows),
        menu_rows,
        page_count(panel.patch_card.banks.len(), menu_rows),
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "MY BANK"));
    let slot = imported_index - panel.patch_card.bank_scroll;
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, slot).center(),
    );
    assert_eq!(panel.patch_card.bank, "user:MY BANK");
    let rows = patch_card_rows(area, s);
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref voice))
            if voice.bank == "user:MY BANK" && voice.name == "USER VOICE"
    ));
}

#[test]
fn the_bank_menu_pages_when_imported_banks_overflow_the_menu() {
    let (mut panel, shared) = an_fm();
    let mut imported = Vec::new();
    for index in 0..9u8 {
        let mut packed = acid_app::fm_patches::takka_first().to_packed();
        packed.0[118..128].fill(b' ');
        let name = format!("VOICE {index}");
        packed.0[118..118 + name.len()].copy_from_slice(name.as_bytes());
        imported.push(acid_app::persist::SavedFmBank {
            name: format!("IMPORT {index}"),
            voices: vec![packed],
        });
    }
    panel.patch_card.banks = fm_banks::banks(&imported);
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    let rows = bank_menu_rows(menu, s);
    let total = panel.patch_card.banks.len();
    let pages = page_count(total, rows);
    assert!(pages > 1, "test needs more banks than fit in one page");
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !rendered.iter().any(|t| t == "IMPORT 8"),
        "the last imported bank starts off the first menu page"
    );
    wheel_at(&ctx, &mut panel, &shared, menu.center(), -100.0);
    assert_eq!(
        panel.patch_card.bank_scroll, 1,
        "the wheel scrolls the bank menu"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_menu_next_rect(menu, s, rows).center(),
    );
    assert_eq!(
        panel.patch_card.bank_scroll,
        page_start(1, rows, pages),
        "NEXT moves to the second menu page"
    );
    for _ in 2..pages {
        click(
            &ctx,
            &mut panel,
            &shared,
            bank_menu_next_rect(menu, s, rows).center(),
        );
    }
    assert_eq!(
        panel.patch_card.bank_scroll,
        page_start(pages - 1, rows, pages),
        "NEXT walks to the last page"
    );
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "IMPORT 8"));
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_menu_prev_rect(menu, s, rows).center(),
    );
    assert_eq!(
        panel.patch_card.bank_scroll,
        page_start(pages - 2, rows, pages),
        "PREV moves back one menu page"
    );
    for _ in 1..pages - 1 {
        click(
            &ctx,
            &mut panel,
            &shared,
            bank_menu_prev_rect(menu, s, rows).center(),
        );
    }
    assert_eq!(
        panel.patch_card.bank_scroll, 0,
        "PREV returns to the first menu page"
    );
    for _ in 1..pages {
        click(
            &ctx,
            &mut panel,
            &shared,
            bank_menu_next_rect(menu, s, rows).center(),
        );
    }
    let last_slot = total - 1 - panel.patch_card.bank_scroll;
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, last_slot).center(),
    );
    assert_eq!(panel.patch_card.bank, "user:IMPORT 8");
}

#[test]
fn opening_the_card_on_an_imported_voice_keeps_its_bank_while_the_list_is_empty() {
    let (mut panel, shared) = an_fm();
    let mut packed = acid_app::fm_patches::takka_first().to_packed();
    packed.0[118..128].fill(b' ');
    packed.0[118..128].copy_from_slice(b"USER VOICE");
    let imported = acid_app::persist::SavedFmBank {
        name: "MY BANK".to_string(),
        voices: vec![packed],
    };
    let voice = FmVoice {
        bank: "user:MY BANK".to_string(),
        name: "USER VOICE".to_string(),
    };
    shared.set_want_fm_patch(Some(voice.clone()));
    assert!(fm_banks::fill_if_silent_with(
        &shared,
        std::slice::from_ref(&imported)
    ));
    assert!(
        panel.patch_card.banks.is_empty(),
        "card has not refreshed its bank list yet"
    );
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    assert_eq!(panel.patch_card.bank, "user:MY BANK");
}
