//! The poly sampler's face and roll, driven through `draw_panel`.

use std::sync::Arc;

use acid_app::clipboard::{self, Clip};
use acid_app::device::{DeviceKind, Request, Scheme, Transport};
use acid_app::state::SharedState;
use acid_app::ui::layout::{drum_boxes, layout, roll_area, roll_preview_band, scale, step_cells};
use acid_app::ui::random_box;
use acid_app::ui::sample_stretch;
use acid_app::ui::strip::StripCell;
use acid_app::ui::theme;
use acid_app::ui::{
    PanelState, bottom_row, device_box, dispatch, drum_panel, edit, panel, pattern_box, roll,
    section_box,
};
use acid_core::bank::PatternBank;
use acid_core::pattern::{DEFAULT_VELOCITY, Grid, Note, PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::{NOTE_HIGH, Pitch};
use acid_core::sequencer::sounding_step;
use eframe::egui::{Context, Event, FullOutput, Key, Modifiers, Pos2, Rect};

mod common;
use common::*;

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run_frame(ctx, screen(), panel, shared, vec![])
}

fn note_pattern() -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 0, 4))
        .expect("room for a note");
    Arc::new(pattern)
}

/// The first frame lays the device's editor down; then open the roll, so the next frames draw it.
fn open_roll(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    let _ = paint(ctx, panel, shared);
    panel.roll = true;
    let _ = paint(ctx, panel, shared);
}

/// A drag through `draw_panel` over the design window: pointer there, press, two moves, release.
fn drag_at(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    from: Pos2,
    to: Pos2,
    mods: Modifiers,
) {
    run_on(ctx, panel, shared, vec![Event::PointerMoved(from)]);
    run_on(ctx, panel, shared, vec![press(from, mods)]);
    let mid = from + (to - from) * 0.5;
    run_on(ctx, panel, shared, vec![Event::PointerMoved(mid)]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(to)]);
    run_on(ctx, panel, shared, vec![release(to)]);
}

fn midi_press(shared: &SharedState, note: u8, velocity: u8) {
    shared.midi_accent.store(
        acid_app::midi::message::is_accent(velocity),
        std::sync::atomic::Ordering::Relaxed,
    );
    shared.notes.press(note);
    assert!(shared.waiting.push(note, velocity), "the queue has room");
}

fn midi_release(shared: &SharedState, note: u8) {
    shared.notes.release(note);
    assert!(
        shared.waiting.push_release(note),
        "the queue has room for the release"
    );
}

fn midi_note(shared: &SharedState, note: u8, velocity: u8) {
    midi_press(shared, note, velocity);
    midi_release(shared, note);
}

fn roll_geometry(panel: &PanelState) -> (roll::RollLayout, usize) {
    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len();
    (roll::layout(roll_area(&l), columns, s), columns)
}

/// Type `text` into the roll header's `NOTE LEN` field and commit it with Enter.
fn type_note_len(ctx: &Context, panel: &mut PanelState, shared: &SharedState, text: &str) {
    let l = layout(screen());
    let field = roll::note_len_rects(roll_area(&l), scale(screen()))
        .field
        .center();
    click(ctx, panel, shared, field);
    panel.roll_len_text.clear();
    run_on(ctx, panel, shared, vec![Event::Text(text.to_string())]);
    run_on(
        ctx,
        panel,
        shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    run_on(
        ctx,
        panel,
        shared,
        vec![key_release(Key::Enter, Modifiers::default())],
    );
}

fn press_ctrl_z(panel: &mut PanelState, shared: &SharedState) -> dispatch::Handled {
    let mut bank = PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::Z,
            shift: false,
            ctrl: true,
        },
        panel,
        shared,
        &mut bank,
    )
}

#[test]
fn roll_switch_appears_only_on_a_poly_sampler() {
    let ctx = Context::default();

    let (mut poly, poly_shared) = face(DeviceKind::PolySampler);
    let output = paint(&ctx, &mut poly, &poly_shared);
    assert!(
        painted_text(&output).iter().any(|text| text == "ROLL"),
        "a poly sampler's bottom row shows ROLL: {:?}",
        painted_text(&output)
    );

    let (mut acid, acid_shared) = face(DeviceKind::Acid);
    let output = paint(&ctx, &mut acid, &acid_shared);
    assert!(
        painted_text(&output).iter().any(|text| text == "ROLL"),
        "the 303 face still draws ROLL, greyed out"
    );
    let at = bottom_row::cell(layout(screen()).actions, bottom_row::Action::Roll).center();
    click(&ctx, &mut acid, &acid_shared, at);
    assert!(!acid.roll, "the disabled ROLL does nothing on the 303");
}

#[test]
fn roll_mode_swaps_the_middle_bands_and_alternates_with_mix() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let l = layout(screen());
    let roll_at = bottom_row::cell(l.actions, bottom_row::Action::Roll).center();
    let mix_at = bottom_row::cell(l.actions, bottom_row::Action::Mix).center();

    let before = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !before.iter().any(|text| text == "C1"),
        "the control face does not draw the roll's gutter labels"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll && !panel.mixer, "ROLL opens the roll");
    let during = painted_text(&paint(&ctx, &mut panel, &shared));
    let low_label = edit::pitch_name(edit::from_midi_note(24).0, edit::from_midi_note(24).1);
    assert!(
        during.iter().any(|text| text == low_label),
        "the roll draws its gutter labels ({low_label}): {during:?}"
    );
    assert!(
        !during.iter().any(|text| text == "CUT OFF"),
        "the roll replaces the sampler's knob band: {during:?}"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(!panel.roll, "ROLL again brings the control face back");
    let back = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        back.iter().any(|text| text == "CUT OFF"),
        "the control face is back: {back:?}"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll);
    click(&ctx, &mut panel, &shared, mix_at);
    assert!(panel.mixer && !panel.roll, "MIX closes the roll");
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll && !panel.mixer, "ROLL closes the console");
}

#[test]
fn the_boxes_stay_painted_and_interactive_while_the_roll_is_open() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    open_roll(&ctx, &mut panel, &shared);
    assert!(panel.roll, "the roll editor is open");
    let l = layout(screen());
    let output = paint(&ctx, &mut panel, &shared);

    // The three boxes stay painted in the band below the roll area, titles in their headings.
    let placed = painted_text_rects(&output);
    for (column, title) in [
        (section_box::Column::Device, "DEVICE"),
        (section_box::Column::Pattern, "PATTERN"),
        (section_box::Column::Random, "RANDOM"),
    ] {
        let s = section_box::section(&l, column);
        assert!(
            placed
                .iter()
                .any(|(rect, text)| text == title && s.heading.contains_rect(*rect)),
            "{title} title is not painted while the roll is open: {placed:?}"
        );
    }

    // The boxes stay hit-testable: PATTERN's GRID arrow, RANDOM's REPEAT RANDOM and DEVICE's transpose arrow all
    // answer a click while the roll is up.
    let pattern = pattern_box::layout(&l, DeviceKind::PolySampler);
    assert_eq!(shared.pattern().grid, Grid::Sixteenth);
    click(&ctx, &mut panel, &shared, pattern.grid_up.center());
    assert_eq!(
        shared.pattern().grid,
        Grid::ThirtySecond,
        "GRID is clickable while the roll is open"
    );
    assert!(panel.roll, "the roll stays open");

    let random = random_box::layout(&l, DeviceKind::PolySampler);
    let before_repeat = shared.repeat_random();
    click(&ctx, &mut panel, &shared, random.repeat_random.center());
    assert_eq!(
        shared.repeat_random(),
        !before_repeat,
        "REPEAT RANDOM is clickable while the roll is open"
    );

    let device = device_box::layout(&l, DeviceKind::PolySampler);
    panel.transport_request = None;
    click(&ctx, &mut panel, &shared, device.trans_up.center());
    assert_eq!(
        panel.transport_request,
        Some(acid_app::ui::transport::Request::Transpose(1)),
        "transpose is clickable while the roll is open"
    );
    assert!(panel.roll, "the roll is still open");
}

#[test]
fn the_face_without_roll_draws_the_preview_and_no_step_keys() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let output = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let fills = painted_rects(&output);
    let led = theme::BLACK.led_on;
    assert!(
        fills.iter().any(|(rect, colour)| *colour == led
            && l.steps.contains_rect(*rect)
            && rect.height() >= 2.0),
        "the mini preview draws the note as a block inside the step band"
    );
    assert!(
        !fills
            .iter()
            .any(|(rect, colour)| *colour == theme::BLACK.white_key
                && l.steps.contains(rect.center())),
        "the poly sampler face draws no step keys"
    );
    let texts = painted_text_rects(&output);
    assert!(
        !texts
            .iter()
            .any(|(rect, text)| l.steps.contains(rect.center())
                && text.chars().all(|c| c.is_ascii_digit())),
        "the mini preview has no step numbers"
    );
}

#[test]
fn the_mini_preview_fills_the_band_between_the_knobs_and_the_boxes_with_equal_gaps() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let output = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let factor = l.panel.height() / theme::DESIGN_SIZE.y;
    let preview = roll_preview_band(&l);
    let top_gap = (preview.top() - l.knobs.area.bottom()) / factor;
    let bottom_gap = (drum_boxes(&l).top() - preview.bottom()) / factor;
    assert!((top_gap - 10.0).abs() < 0.05, "preview top gap: {top_gap}");
    assert!(
        (bottom_gap - 10.0).abs() < 0.05,
        "preview bottom gap: {bottom_gap}"
    );
    assert!(
        (top_gap - bottom_gap).abs() < 0.05,
        "the preview's top and bottom gaps differ: {top_gap} vs {bottom_gap}"
    );
    assert!((preview.height() / factor - 164.0).abs() < 0.05);
    assert!((preview.left() - l.knobs.area.left()).abs() < 0.01);
    assert!((preview.right() - l.knobs.area.right()).abs() < 0.01);
    assert!(
        painted_rects(&output)
            .iter()
            .any(|(rect, colour)| *colour == theme::BLACK.well && *rect == preview),
        "the preview paints its well over the full taller band"
    );

    // The monophonic step keyboard keeps the shorter `l.steps` band.
    let (mut mono, mono_shared) = face(DeviceKind::Sampler);
    let mono_output = paint(&ctx, &mut mono, &mono_shared);
    let cells = step_cells(l.steps, mono.pattern.len());
    let keycaps = painted_rects(&mono_output)
        .iter()
        .filter(|(rect, colour)| {
            *colour == theme::BLACK.white_key && cells.iter().any(|cell| cell.contains_rect(*rect))
        })
        .count();
    assert_eq!(
        keycaps,
        cells.len(),
        "the mono step keyboard draws one keycap per step inside l.steps"
    );
    assert!(
        !painted_rects(&mono_output).iter().any(|(rect, colour)| {
            *colour == theme::BLACK.white_key
                && rect.center().y > preview.top()
                && rect.center().y < l.steps.top()
        }),
        "no mono step key reaches into the taller preview band above l.steps"
    );
}

#[test]
fn clicking_the_preview_opens_the_roll() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let l = layout(screen());
    assert!(!panel.roll);
    click(&ctx, &mut panel, &shared, l.steps.center());
    assert!(panel.roll, "clicking the mini preview opens the roll");
}

#[test]
fn the_roll_playhead_follows_position_and_reverse() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let _ = paint(&ctx, &mut panel, &shared); // the first frame lays the device's editor down
    panel.roll = true;
    shared.set_pattern(Arc::new(Pattern::empty()));
    let l = layout(screen());
    let s = scale(screen());
    let r = roll::layout(roll_area(&l), 16, s);
    let wash = drum_panel::playhead_fill(theme::palette(Scheme::Black));
    let columns = 16;

    let playhead_column = |panel: &mut PanelState, shared: &SharedState| {
        let output = paint(&ctx, panel, shared);
        let filled: Vec<Rect> = painted_rects(&output)
            .into_iter()
            .filter(|(_, colour)| *colour == wash)
            .map(|(rect, _)| rect)
            .collect();
        assert_eq!(filled.len(), 1, "one playhead wash");
        (0..columns)
            .find(|at| {
                let cell = roll::cell_rect(&r, *at, columns, 0);
                filled[0].center().x >= cell.left() && filled[0].center().x <= cell.right()
            })
            .expect("the wash sits over a column")
    };

    let position = 3;
    shared.set_reversed(false);
    shared
        .reverse_active
        .store(false, std::sync::atomic::Ordering::Relaxed);
    shared
        .position
        .store(position, std::sync::atomic::Ordering::Relaxed);
    shared.set_transport(Transport::Playing);
    assert_eq!(
        playhead_column(&mut panel, &shared),
        sounding_step(position, false, columns),
        "forwards, the wash is on the sounding column"
    );

    shared
        .reverse_active
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        playhead_column(&mut panel, &shared),
        sounding_step(position, true, columns),
        "reversed, the wash follows the sounding column, not the clock"
    );
}

#[test]
fn the_wheel_scrolls_the_pitch_window_and_clamps() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let _ = paint(&ctx, &mut panel, &shared); // the first frame lays the device's editor down
    panel.roll = true;
    shared.set_pattern(Arc::new(Pattern::empty()));
    let l = layout(screen());
    let s = scale(screen());
    let grid = roll::layout(roll_area(&l), 16, s).grid;
    let at = grid.center();
    assert_eq!(panel.roll_low, roll::DEFAULT_ROLL_LOW);

    wheel_at(&ctx, &mut panel, &shared, at, 120.0);
    assert!(
        panel.roll_low > roll::DEFAULT_ROLL_LOW,
        "the wheel moved the pitch window: {}",
        panel.roll_low
    );

    for _ in 0..40 {
        wheel_at(&ctx, &mut panel, &shared, at, -120.0);
    }
    assert_eq!(panel.roll_low, 0, "the window stops at the lowest pitch");

    for _ in 0..40 {
        wheel_at(&ctx, &mut panel, &shared, at, 120.0);
    }
    assert_eq!(
        panel.roll_low,
        acid_core::pitch::NOTE_HIGH + 1 - roll::VISIBLE_ROWS as i32,
        "the window stops at the highest pitch"
    );
}

#[test]
fn clicking_an_empty_cell_adds_a_length_one_note_at_that_row_and_column() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let row = 12;
    let at = roll::cell_rect(&r, 2, columns, row).center();
    let midi = roll::midi_of_row(panel.roll_low, row);
    panel.clear_armed_at = Some(std::time::Instant::now());
    let before = shared.pattern();

    click(&ctx, &mut panel, &shared, at);

    let pattern = shared.pattern();
    assert!(
        !Arc::ptr_eq(&before, &pattern),
        "the edit publishes a new Arc"
    );
    assert_eq!(pattern.note_count(), 1);
    let note = *pattern.notes().next().unwrap();
    assert_eq!((note.start, note.length), (2, 1));
    assert_eq!(note.midi(), midi);
    assert_eq!(note.velocity, DEFAULT_VELOCITY);
    assert!(!note.accent);
    assert_eq!(panel.roll_selected, Some(0));
    assert_eq!(panel.selected, 2);
    let (pitch, octave) = edit::from_midi_note(midi as u8);
    assert_eq!((panel.last_pitch, panel.last_octave), (pitch, octave));
    assert!(panel.dirty);
    assert_eq!(panel.clear_armed_at, None, "an edit disarms CLEAR");
}

#[test]
fn dragging_a_note_moves_it_in_cells_and_semitones_and_clamps() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let rect = roll::note_rect(&r, &note, columns, panel.roll_low).unwrap();
    let cell_width = r.grid.width() / columns as f32;
    let from = rect.center();
    let to = Pos2::new(from.x + 2.0 * cell_width, from.y - r.row_height);

    drag_at(&ctx, &mut panel, &shared, from, to, Modifiers::default());

    let moved = *shared.pattern().notes().next().unwrap();
    assert_eq!(
        (moved.start, moved.length),
        (4, 2),
        "two cells right, length kept"
    );
    assert_eq!((moved.pitch, moved.octave_offset), (Pitch::CSharp, 2));
    assert_eq!(panel.roll_selected, Some(0));

    // Drag it far past the right wall and above the playable top: both clamp.
    let (r, columns) = {
        let _ = paint(&ctx, &mut panel, &shared);
        roll_geometry(&panel)
    };
    let rect = roll::note_rect(&r, &moved, columns, panel.roll_low).unwrap();
    let from = rect.center();
    let to = Pos2::new(from.x + 10_000.0, from.y - 10_000.0);
    drag_at(&ctx, &mut panel, &shared, from, to, Modifiers::default());
    let clamped = *shared.pattern().notes().next().unwrap();
    assert_eq!(
        clamped.start,
        (columns - usize::from(clamped.length)) as u8,
        "the start clamps so the note stays in the bar"
    );
    assert_eq!(clamped.midi(), NOTE_HIGH, "the pitch clamps to the range");
    assert!((clamped.pitch, clamped.octave_offset) != (Pitch::CHigh, 0));
}

#[test]
fn dragging_the_right_edge_resizes_and_clamps_to_the_bar() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let rect = roll::note_rect(&r, &note, columns, panel.roll_low).unwrap();
    let cell_width = r.grid.width() / columns as f32;
    let from = Pos2::new(rect.right() - 1.0, rect.center().y);
    let to = Pos2::new(from.x + 3.0 * cell_width, from.y);

    drag_at(&ctx, &mut panel, &shared, from, to, Modifiers::default());

    let resized = *shared.pattern().notes().next().unwrap();
    assert_eq!(
        (resized.start, resized.length),
        (2, 5),
        "the body does not move; the right edge adds three cells"
    );

    let (r, columns) = {
        let _ = paint(&ctx, &mut panel, &shared);
        roll_geometry(&panel)
    };
    let rect = roll::note_rect(&r, &resized, columns, panel.roll_low).unwrap();
    let from = Pos2::new(rect.right() - 1.0, rect.center().y);
    let to = Pos2::new(from.x + 10_000.0, from.y);
    drag_at(&ctx, &mut panel, &shared, from, to, Modifiers::default());
    assert_eq!(
        shared.pattern().notes().next().unwrap().length,
        (columns - 2) as u16,
        "the length clamps to the cells left in the bar"
    );
}

#[test]
fn note_len_field_edits_the_highlighted_notes_length_past_the_bar() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let no_note = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !no_note.iter().any(|text| text == "NOTE LEN"),
        "NOTE LEN is absent without a highlighted note: {no_note:?}"
    );

    let (r, columns) = roll_geometry(&panel);
    let at = roll::cell_rect(&r, 2, columns, 12).center();
    panel.clear_armed_at = Some(std::time::Instant::now());
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(panel.roll_selected, Some(0));
    let with_note = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        with_note.iter().any(|text| text == "NOTE LEN"),
        "NOTE LEN appears for the highlighted note: {with_note:?}"
    );

    type_note_len(&ctx, &mut panel, &shared, "40");
    let note = *shared.pattern().notes().next().unwrap();
    assert_eq!((note.start, note.length), (2, 40));
    assert!(panel.dirty);
    assert_eq!(panel.clear_armed_at, None, "a field edit disarms CLEAR");

    // Selecting another note restores the field's text from that note.
    let (r, columns) = {
        let _ = paint(&ctx, &mut panel, &shared);
        roll_geometry(&panel)
    };
    let second = roll::cell_rect(&r, 6, columns, 8).center();
    click(&ctx, &mut panel, &shared, second);
    let _ = paint(&ctx, &mut panel, &shared);
    assert_eq!(panel.roll_selected, Some(1));
    assert!(
        !panel.roll_len_editing,
        "losing the field clears its editing state"
    );
    assert_eq!(
        panel.roll_len_text, "1",
        "the field shows the newly selected note's length"
    );

    // Closing the roll clears the transient field state.
    panel.roll = false;
    let _ = paint(&ctx, &mut panel, &shared);
    assert!(!panel.roll_len_editing);
    assert!(panel.roll_len_text.is_empty());
}

#[test]
fn note_len_field_commits_on_lost_focus_and_restores_for_a_new_selection() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let at = roll::note_rect(&r, &note, columns, panel.roll_low)
        .unwrap()
        .center();
    click(&ctx, &mut panel, &shared, at);
    let l = layout(screen());
    let field = roll::note_len_rects(roll_area(&l), scale(screen()))
        .field
        .center();
    click(&ctx, &mut panel, &shared, field);
    panel.roll_len_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("40".to_string())],
    );
    assert_eq!(
        shared.pattern().notes[0].unwrap().length,
        2,
        "typing alone does not write the pattern"
    );

    let second = roll::cell_rect(&r, 6, columns, 8).center();
    click(&ctx, &mut panel, &shared, second);
    let _ = paint(&ctx, &mut panel, &shared);
    assert_eq!(
        shared.pattern().notes[0].unwrap().length,
        40,
        "leaving the field commits the typed length"
    );
    assert_eq!(panel.roll_selected, Some(1));
    assert!(!panel.roll_len_editing);
    assert_eq!(
        panel.roll_len_text, "1",
        "the new selection shows its own length"
    );
}

#[test]
fn note_len_field_rejects_bad_text_with_a_notice() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let at = roll::note_rect(&r, &note, columns, panel.roll_low)
        .unwrap()
        .center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(panel.roll_selected, Some(0));

    for bad in ["0", "wat"] {
        type_note_len(&ctx, &mut panel, &shared, bad);
        assert_eq!(
            shared.pattern().notes[0].unwrap().length,
            2,
            "{bad:?} leaves the note's length unchanged"
        );
        assert_eq!(
            panel.notice_now(std::time::Instant::now()),
            Some("that is not a note length in cells"),
            "{bad:?} is refused with the note-length notice"
        );
    }
}

#[test]
fn note_len_edit_is_one_undo_step() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let at = roll::note_rect(&r, &note, columns, panel.roll_low)
        .unwrap()
        .center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(panel.roll_selected, Some(0));

    type_note_len(&ctx, &mut panel, &shared, "40");
    assert_eq!(shared.pattern().notes[0].unwrap().length, 40);
    assert_eq!(panel.roll_undo.len(), 1, "the field edit is one undo step");

    assert!(matches!(
        press_ctrl_z(&mut panel, &shared),
        dispatch::Handled::Selection
    ));
    assert_eq!(
        shared.pattern().notes[0].unwrap().length,
        2,
        "undo restores the original length"
    );
    assert_eq!(panel.roll_selected, Some(0), "and keeps the selection");
    assert!(panel.roll_undo.is_empty(), "the edit is one undo step only");
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(shared.pattern().notes[0].unwrap().length, 2);
}

#[test]
fn a_note_past_the_bar_gets_a_continuation_marker() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    let short = Note::new(Pitch::C, 2, 127, false, 4, 4);
    pattern.add_note(short).unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let s = scale(screen());
    let (r, columns) = roll_geometry(&panel);
    let short_rect = roll::note_rect(&r, &short, columns, panel.roll_low).unwrap();
    let short_output = paint(&ctx, &mut panel, &shared);
    assert!(
        !painted_paths(&short_output).iter().any(|points| {
            let count = points.len().max(1) as f32;
            let x = points.iter().map(|p| p.x).sum::<f32>() / count;
            let y = points.iter().map(|p| p.y).sum::<f32>() / count;
            short_rect.contains(Pos2::new(x, y))
        }),
        "a note inside the bar has no continuation marker"
    );

    let long = Note {
        length: 40,
        ..short
    };
    shared.set_note(0, Some(long));
    let output = paint(&ctx, &mut panel, &shared);
    let block = roll::note_rect(&r, &long, columns, panel.roll_low).unwrap();
    assert!(
        (block.right() - r.grid.right()).abs() < 0.5,
        "the note block ends at the bar's right edge"
    );
    assert!(roll::note_continues_past_bar(&long, columns));
    let marker = painted_paths(&output).into_iter().any(|points| {
        let count = points.len().max(1) as f32;
        let center = Pos2::new(
            points.iter().map(|p| p.x).sum::<f32>() / count,
            points.iter().map(|p| p.y).sum::<f32>() / count,
        );
        block.contains(center) && center.x >= r.grid.right() - 10.0 * s
    });
    assert!(
        marker,
        "a note past the bar draws a shape marker at the bar's right edge"
    );
}

#[test]
fn double_click_deletes_and_clears_selection() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let note = *shared.pattern().notes().next().unwrap();
    let at = roll::note_rect(&r, &note, columns, panel.roll_low)
        .unwrap()
        .center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(panel.roll_selected, Some(0));
    panel.clear_armed_at = Some(std::time::Instant::now());

    double_click_at(&ctx, &mut panel, &shared, at, Modifiers::default());

    assert_eq!(shared.pattern().note_count(), 0, "the note is gone");
    assert_eq!(panel.roll_selected, None, "and its selection too");
    assert_eq!(panel.clear_armed_at, None);
    assert!(panel.dirty);
}

#[test]
fn shift_clicking_a_note_toggles_accent() {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    for accent in [false, true] {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        let mut pattern = Pattern::empty();
        pattern
            .add_note(Note::new(Pitch::C, 2, 127, accent, 2, 2))
            .unwrap();
        shared.set_pattern(Arc::new(pattern));
        open_roll(&ctx, &mut panel, &shared);
        let (r, columns) = roll_geometry(&panel);
        let note = *shared.pattern().notes().next().unwrap();
        let at = roll::note_rect(&r, &note, columns, panel.roll_low)
            .unwrap()
            .center();

        click_with(&ctx, &mut panel, &shared, at, shift);
        assert_eq!(
            shared.pattern().notes().next().unwrap().accent,
            !accent,
            "shift+click toggles the note's accent"
        );
        assert_eq!(panel.roll_selected, Some(0));
        assert_eq!(shared.pattern().note_count(), 1, "and does not add a note");
    }
}

#[test]
fn arrow_keys_walk_the_column_nudge_and_toggle_or_delete_the_selected_note() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 100, false, 2, 2))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    panel.selected = 2;
    panel.roll_selected = Some(0);
    let mut bank = PatternBank::new_empty();
    let mut press = |key: Key, shift: bool, panel: &mut PanelState| {
        dispatch::handle(
            dispatch::KeyPress {
                key,
                shift,
                ctrl: false,
            },
            panel,
            &shared,
            &mut bank,
        )
    };

    assert!(matches!(
        press(Key::ArrowRight, false, &mut panel),
        dispatch::Handled::Selection
    ));
    assert_eq!(panel.selected, 3, "right walks the selected column");
    press(Key::ArrowLeft, false, &mut panel);
    press(Key::ArrowLeft, false, &mut panel);
    assert_eq!(panel.selected, 1, "left walks back");
    press(Key::ArrowRight, false, &mut panel);
    assert_eq!(panel.selected, 2);

    press(Key::ArrowUp, false, &mut panel);
    let raised = *shared.pattern().notes().next().unwrap();
    assert_eq!((raised.pitch, raised.octave_offset), (Pitch::CSharp, 2));
    assert_eq!((raised.start, raised.length), (2, 2));
    assert!(panel.dirty);
    press(Key::ArrowDown, false, &mut panel);
    let back = *shared.pattern().notes().next().unwrap();
    assert_eq!((back.pitch, back.octave_offset), (Pitch::C, 2));

    // With no note selected, up/down nudges the pitch a new note would take.
    panel.roll_selected = None;
    panel.last_pitch = Pitch::C;
    panel.last_octave = 0;
    press(Key::ArrowUp, false, &mut panel);
    assert_eq!((panel.last_pitch, panel.last_octave), (Pitch::CSharp, 0));
    assert_eq!(shared.pattern().note_count(), 1);

    // Enter toggles a length-1 note at the selected column and last pitch.
    panel.selected = 4;
    panel.last_pitch = Pitch::C;
    panel.last_octave = 2;
    press(Key::Enter, false, &mut panel);
    assert_eq!(shared.pattern().note_count(), 2);
    let added = shared
        .pattern()
        .notes()
        .find(|note| note.start == 4)
        .copied()
        .expect("the toggled note landed at the selected column");
    assert_eq!((added.length, added.midi()), (1, 36));
    assert_eq!(panel.roll_selected, Some(1));
    press(Key::Enter, false, &mut panel);
    assert_eq!(
        shared.pattern().note_count(),
        1,
        "Enter again removes the note"
    );

    // Delete removes the selected note.
    panel.roll_selected = Some(0);
    press(Key::Delete, false, &mut panel);
    assert_eq!(shared.pattern().note_count(), 0);
    assert_eq!(panel.roll_selected, None);
}

#[test]
fn step_entry_writes_a_note_only_while_the_roll_is_open_and_walks() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 1;

    // ROLL closed: the queue is drained and nothing invisible is written.
    midi_note(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().note_count(), 0);
    assert_eq!(panel.selected, 1, "nothing was written and nothing walked");

    panel.roll = true;
    midi_press(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "the note waits for its release"
    );
    assert_eq!(panel.selected, 1);
    midi_release(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let pattern = shared.pattern();
    assert_eq!(pattern.note_count(), 1);
    let note = *pattern.notes().next().unwrap();
    assert_eq!((note.start, note.length), (1, 1));
    assert_eq!(note.midi(), 36);
    assert_eq!(note.velocity, 110);
    assert!(note.accent, "a hard hit accents the note");
    assert_eq!(panel.roll_selected, Some(0));
    assert_eq!(panel.selected, 2, "step mode walks the column right");

    midi_press(&shared, 40, 30);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.pattern().note_count(),
        1,
        "the second note waits for its release too"
    );
    assert_eq!(panel.selected, 2);
    midi_release(&shared, 40);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let soft = shared
        .pattern()
        .notes()
        .find(|note| note.start == 2)
        .copied()
        .expect("the soft note landed at the walked column");
    assert_eq!(soft.velocity, 30);
    assert!(!soft.accent, "a soft hit does not accent");
    assert_eq!(panel.selected, 3);

    // The computer keyboard's step entry uses the same column, length and pitch, and commits on release.
    panel.step_mode = true;
    panel.selected = 4;
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::A, Modifiers::default())],
    );
    assert_eq!(
        shared.pattern().note_count(),
        2,
        "the key waits for release"
    );
    assert_eq!(panel.selected, 4);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::A, Modifiers::default())],
    );
    let typed = shared
        .pattern()
        .notes()
        .find(|note| note.start == 4)
        .copied()
        .expect("the computer key wrote a note at the selected column");
    assert_eq!((typed.length, typed.velocity), (1, DEFAULT_VELOCITY));
    assert_eq!(panel.selected, 5, "the release walked the column");
}

#[test]
fn typing_the_same_pitch_keeps_the_notes_velocity_accent_and_length() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.roll = true;
    panel.selected = 1;
    let key_a = |pressed: bool| Event::Key {
        key: Key::A,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    run_on(&ctx, &mut panel, &shared, vec![key_a(true)]);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "the key waits for its release"
    );
    run_on(&ctx, &mut panel, &shared, vec![key_a(false)]);
    let typed = *shared
        .pattern()
        .notes()
        .next()
        .expect("the computer key wrote a note");
    let shaped = Note::new(typed.pitch, typed.octave_offset, 50, true, typed.start, 3);
    shared.set_note(0, Some(shaped));
    panel.selected = 1;

    run_on(&ctx, &mut panel, &shared, vec![key_a(true), key_a(false)]);
    let after = *shared
        .pattern()
        .notes()
        .next()
        .expect("the note is still there");
    assert_eq!(after.velocity, 50, "typing keeps the velocity it had");
    assert!(after.accent, "and keeps the accent");
    assert_eq!(after.length, 3, "and keeps its length");
}

#[test]
fn arrow_keys_transpose_an_out_of_range_note_without_clamping_it_back() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 6, DEFAULT_VELOCITY, false, 1, 1))
        .unwrap();
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    panel.roll_selected = Some(0);
    let mut bank = PatternBank::new_empty();
    let _ = dispatch::handle(
        dispatch::KeyPress {
            key: Key::ArrowUp,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    let after = *shared.pattern().notes().next().unwrap();
    assert_eq!(
        after.midi(),
        85,
        "the up arrow moves the out-of-range note up, not back down"
    );
    assert_eq!((after.pitch, after.octave_offset), (Pitch::CSharp, 6));
}

#[test]
fn a_selection_cannot_survive_a_removed_note() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    open_roll(&ctx, &mut panel, &shared);
    panel.roll_selected = Some(0);
    shared.remove_note(0);
    let _ = paint(&ctx, &mut panel, &shared);
    assert_eq!(
        panel.roll_selected, None,
        "a selection whose note is gone is dropped"
    );
}

#[test]
fn roll_edits_disarm_clear_and_dirty_the_session() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    panel.dirty = false;
    panel.clear_armed_at = Some(std::time::Instant::now());
    let at = roll::cell_rect(&r, 1, columns, 5).center();

    click(&ctx, &mut panel, &shared, at);
    assert!(panel.dirty, "adding a note dirties the session");
    assert_eq!(panel.clear_armed_at, None, "and disarms CLEAR");

    panel.dirty = false;
    panel.clear_armed_at = Some(std::time::Instant::now());
    let note = *shared.pattern().notes().next().unwrap();
    let rect = roll::note_rect(&r, &note, columns, panel.roll_low).unwrap();
    drag_at(
        &ctx,
        &mut panel,
        &shared,
        rect.center(),
        Pos2::new(
            rect.center().x + r.grid.width() / columns as f32,
            rect.center().y,
        ),
        Modifiers::default(),
    );
    assert!(panel.dirty, "dragging a note dirties the session");
    assert_eq!(panel.clear_armed_at, None, "and disarms CLEAR");
    assert_eq!(shared.pattern().note_count(), 1);
}

#[test]
fn the_roll_keyboard_keys_are_claimed_only_while_the_roll_is_open() {
    assert!(dispatch::is_panel_key(
        Key::ArrowLeft,
        DeviceKind::PolySampler,
        true,
        false,
        false
    ));
    assert!(!dispatch::is_panel_key(
        Key::ArrowLeft,
        DeviceKind::PolySampler,
        false,
        false,
        false
    ));
    assert!(!dispatch::is_panel_key(
        Key::Delete,
        DeviceKind::PolySampler,
        false,
        false,
        false
    ));
    assert!(!dispatch::is_panel_key(
        Key::Delete,
        DeviceKind::Sampler,
        true,
        false,
        false
    ));
}

#[test]
fn random_on_a_poly_sampler_writes_a_chord_progression() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut source = Pattern::empty();
    source.steps[0] = Step::note(Pitch::C, 0);
    source.steps[1] = Step::note(Pitch::E, 1);
    source
        .add_note(Note::new(Pitch::G, 0, 40, true, 0, 4))
        .expect("room");
    shared.set_pattern(Arc::new(source));
    // The first frame focuses the device and loads its default editor, so the dials are set after that frame.
    let _ = paint(&ctx, &mut panel, &shared);
    shared.set_random_density(1.0);
    shared.set_random_scale(acid_app::ui::scale::Scale::Chromatic);
    panel.clear_armed_at = Some(std::time::Instant::now());

    let l = layout(screen());
    let at = random_box::layout(&l, DeviceKind::PolySampler).now.center();
    click(&ctx, &mut panel, &shared, at);

    let after = *shared.pattern();
    assert_eq!(
        after.steps, source.steps,
        "RANDOM on a PolySampler leaves the step half untouched"
    );
    assert_eq!(
        after.note_count(),
        3 * after.len(),
        "full density writes a triad on every cell"
    );
    let mut starts: Vec<u8> = after.notes().map(|note| note.start).collect();
    starts.sort_unstable();
    starts.dedup();
    assert_eq!(
        starts.len(),
        after.len(),
        "full density fills the grid with one chord per cell"
    );
    for start in &starts {
        let chord: Vec<_> = after.notes().filter(|note| note.start == *start).collect();
        assert_eq!(chord.len(), 3, "each chord has three notes");
        assert!(
            chord.iter().all(|note| note.length == 1),
            "a cell-wide chord fills its cell"
        );
    }
    for note in after.notes() {
        assert_eq!(note.velocity, DEFAULT_VELOCITY);
        assert!(!note.accent);
        assert!(usize::from(note.start) < after.len());
        assert!(note.audible());
    }
    assert!(panel.dirty, "rolling the notes dirties the session");
    assert_eq!(
        panel.clear_armed_at, None,
        "and spends an armed CLEAR, as every pattern edit does"
    );
}

#[test]
fn oct_transposes_the_roll_notes() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut source = Pattern::empty();
    source
        .add_note(Note::new(Pitch::C, 2, 100, false, 0, 3))
        .expect("room");
    shared.set_pattern(Arc::new(source));
    let before = *shared.pattern().notes().next().expect("a note");
    let l = layout(screen());

    let up = pattern_box::layout(&l, DeviceKind::PolySampler)
        .octave_up
        .center();
    click(&ctx, &mut panel, &shared, up);
    let lifted = *shared.pattern().notes().next().expect("a note");
    assert_eq!(lifted.midi(), before.midi() + 12);
    assert_eq!(
        (lifted.start, lifted.length),
        (before.start, before.length),
        "transposing moves the pitch, not where or how long the note is"
    );

    let down = pattern_box::layout(&l, DeviceKind::PolySampler)
        .octave_down
        .center();
    click(&ctx, &mut panel, &shared, down);
    let back = *shared.pattern().notes().next().expect("a note");
    assert_eq!(back, before, "OCT - brings it back");
}

#[test]
fn clear_empties_poly_notes_on_the_second_click() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut source = Pattern::empty_in(Grid::ThirtySecond);
    source.steps[0] = Step::note(Pitch::C, 0);
    source
        .add_note(Note::new(Pitch::G, 1, 90, true, 2, 4))
        .expect("room");
    shared.set_pattern(Arc::new(source));
    let l = layout(screen());
    let at = pattern_box::layout(&l, DeviceKind::PolySampler)
        .clear
        .center();

    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        shared.pattern().note_count(),
        1,
        "the first click only arms CLEAR"
    );
    assert!(panel.clear_armed_at.is_some());

    click(&ctx, &mut panel, &shared, at);
    let after = *shared.pattern();
    assert_eq!(after.note_count(), 0, "the second click empties the notes");
    assert!(after.steps.iter().all(|step| !step.on), "and the steps too");
    assert_eq!(
        after.grid,
        Grid::ThirtySecond,
        "CLEAR keeps the bar it was on"
    );
    assert_eq!(panel.clear_armed_at, None);
    assert!(panel.dirty);
}

#[test]
fn grid_narrowing_holds_poly_notes_and_reports_the_note_count() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut source = Pattern::empty_in(Grid::ThirtySecond);
    source
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 1))
        .expect("room");
    source
        .add_note(Note::new(Pitch::E, 2, 127, false, 20, 1))
        .expect("room");
    source
        .add_note(Note::new(Pitch::G, 2, 127, false, 21, 1))
        .expect("room");
    shared.set_pattern(Arc::new(source));
    let l = layout(screen());
    let at = pattern_box::layout(&l, DeviceKind::PolySampler)
        .grid_up
        .center();

    click(&ctx, &mut panel, &shared, at);

    let after = *shared.pattern();
    assert_eq!(after.grid, Grid::EighthTriplet);
    assert_eq!(
        after.note_count(),
        3,
        "a narrower grid holds the notes instead of deleting them"
    );
    assert_eq!(after.held_notes_beyond(Grid::EighthTriplet), 2);
    let said = panel
        .notice
        .as_ref()
        .map(|(said, _)| said.as_str())
        .unwrap_or_default();
    assert_eq!(
        said, "32 TO 12 STEPS, 2 HELD",
        "the status line counts the held notes, not the held steps"
    );
}

#[test]
fn widening_brings_held_poly_notes_back() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut source = Pattern::empty_in(Grid::EighthTriplet);
    source
        .add_note(Note::new(Pitch::F, 1, 110, false, 14, 2))
        .expect("room for a note outside the triplet bar");
    shared.set_pattern(Arc::new(source));
    let l = layout(screen());
    let at = pattern_box::layout(&l, DeviceKind::PolySampler)
        .grid_up
        .center();

    click(&ctx, &mut panel, &shared, at);

    let after = *shared.pattern();
    assert_eq!(after.grid, Grid::Sixteenth);
    assert_eq!(
        after.held_notes_beyond(Grid::Sixteenth),
        0,
        "the widening bar plays the note again"
    );
    let held = after
        .notes()
        .find(|note| note.start == 14)
        .copied()
        .expect("the held note was kept and now plays");
    assert_eq!(held.length, 2);
    let said = panel
        .notice
        .as_ref()
        .map(|(said, _)| said.as_str())
        .unwrap_or_default();
    assert_eq!(said, "12 TO 16 STEPS");
}

#[test]
fn pasting_a_mono_pattern_onto_a_poly_sampler_yields_notes() {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[0] = Step {
        accent: true,
        velocity: 60,
        ..Step::note(Pitch::C, 0)
    };
    steps[4] = Step {
        length: 2,
        ..Step::note(Pitch::G, 1)
    };
    let mono = Pattern::from_steps(steps);
    assert_eq!(mono.note_count(), 0, "a mono pattern has no notes");

    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut bank = PatternBank::new_empty();
    let clip = clipboard::encode(&Clip::Pattern {
        pattern: mono,
        from: Some("A1".to_string()),
    });
    let returned =
        dispatch::clipboard(&[Event::Paste(clip)], false, &mut panel, &shared, &mut bank);
    assert_eq!(returned, None);

    let after = *shared.pattern();
    assert_eq!(
        after.steps, mono.steps,
        "the conversion leaves the incoming step half alone"
    );
    assert_eq!(after.note_count(), 2);
    let notes: Vec<Note> = after.notes().copied().collect();
    assert_eq!(
        (
            notes[0].start,
            notes[0].length,
            notes[0].velocity,
            notes[0].accent
        ),
        (0, 1, 60, true)
    );
    assert_eq!((notes[0].pitch, notes[0].octave_offset), (Pitch::C, 0));
    assert_eq!(
        (
            notes[1].start,
            notes[1].length,
            notes[1].velocity,
            notes[1].accent
        ),
        (4, 2, DEFAULT_VELOCITY, false)
    );
    assert_eq!((notes[1].pitch, notes[1].octave_offset), (Pitch::G, 1));
    let said = panel
        .notice
        .as_ref()
        .map(|(said, _)| said.as_str())
        .unwrap_or_default();
    assert!(
        said.starts_with("pasted A1 into "),
        "the paste still names its source and slot: {said:?}"
    );
}

#[test]
fn copying_and_pasting_a_poly_pattern_round_trips_notes_and_lengths() {
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty_in(Grid::ThirtySecond);
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 1, 4))
        .expect("room");
    pattern
        .add_note(Note::new(Pitch::FSharp, 1, 80, true, 6, 2))
        .expect("room");
    shared.set_pattern(Arc::new(pattern));
    let mut bank = PatternBank::new_empty();
    let text = dispatch::clipboard(&[Event::Copy], false, &mut panel, &shared, &mut bank)
        .expect("a copy hands back clipboard text");
    match clipboard::decode(&text) {
        Some(Clip::Pattern {
            pattern: decoded, ..
        }) => assert_eq!(decoded, pattern, "the clipboard carries the whole pattern"),
        other => panic!("the copy decoded to {other:?}"),
    }

    let (mut panel2, shared2) = face(DeviceKind::PolySampler);
    let mut bank2 = PatternBank::new_empty();
    let returned = dispatch::clipboard(
        &[Event::Paste(text)],
        false,
        &mut panel2,
        &shared2,
        &mut bank2,
    );
    assert_eq!(returned, None);
    assert_eq!(*shared2.pattern(), pattern);
    assert_eq!(
        shared2
            .pattern()
            .notes()
            .map(|note| (note.start, note.length))
            .collect::<Vec<_>>(),
        vec![(1, 4), (6, 2)],
        "the note lengths survive the round trip"
    );
    assert!(
        bank2.current_pattern() == &pattern,
        "the pasted slot holds the same whole pattern"
    );
}

#[test]
fn the_patch_card_and_edit_card_open_on_a_poly_sampler() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_patch(acid_app::sampler_patches::silent("MY POLY"));
    let first = paint(&ctx, &mut panel, &shared);
    let heading = painted_text_rects(&first)
        .into_iter()
        .find(|(_, text)| text == "MY POLY")
        .map(|(rect, _)| rect)
        .expect("the patch heading paints the patch's name");
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(
        panel.sampler_card,
        "the patch heading opens the patch card on a PolySampler"
    );
    let card = paint(&ctx, &mut panel, &shared);
    let words = painted_text(&card);
    assert!(
        words.iter().any(|word| word == "PATCH"),
        "the patch card is drawn: {words:?}"
    );

    panel.sampler_card = false;
    panel.open_edit_card("MY POLY");
    let edit = paint(&ctx, &mut panel, &shared);
    assert!(
        panel.sampler_edit.is_some(),
        "the edit card stays open on a PolySampler"
    );
    let words = painted_text(&edit);
    assert!(
        words
            .iter()
            .any(|word| word.contains("EDIT") && word.contains("MY POLY")),
        "the edit card names the patch it edits: {words:?}"
    );
}

#[test]
fn a_poly_sampler_mutes_and_pans_in_the_mixer() {
    use acid_app::ui::mixer_panel;

    let ctx = Context::default();
    let shared = SharedState::for_kind(DeviceKind::PolySampler);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let screen = design_screen();
    let l = layout(screen);
    let strips = mixer_panel::strip_rects(acid_app::ui::layout::mixer_areas(&l).strips, 1);
    let strip = &strips[0];

    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        strip.mute.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickMute {
            index: 0,
            chain: false
        }),
        "the strip's mute key addresses the PolySampler"
    );
    panel.device_request = None;
    shared.set_mute(true);
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        strip.mute.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickMute {
            index: 0,
            chain: false
        })
    );

    let pan = strip.pan.center();
    run_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(pan)],
    );
    run_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![press(pan, Modifiers::NONE)],
    );
    for step in 1..=3 {
        let moved = Pos2::new(pan.x, pan.y - 6.0 * step as f32);
        run_in(
            &ctx,
            screen,
            &mut panel,
            &shared,
            vec![Event::PointerMoved(moved)],
        );
    }
    run_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![release(Pos2::new(pan.x, pan.y - 18.0))],
    );
    assert!(
        shared.pan.get() > 0.0,
        "dragging the strip's pan knob up moves the PolySampler's pan: {}",
        shared.pan.get()
    );
}

#[test]
fn ctrl_z_undoes_roll_edits_in_order_and_stops_at_the_start() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 1, 1))
        .unwrap();
    pattern
        .add_note(Note::new(Pitch::E, 2, 127, false, 3, 2))
        .unwrap();
    pattern
        .add_note(Note::new(Pitch::G, 2, 127, false, 5, 1))
        .unwrap();
    let original = pattern;
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let low = panel.roll_low;
    let row = |midi| roll::row_of_midi(low, midi).unwrap();

    let note3 = *shared
        .pattern()
        .notes()
        .find(|note| note.start == 3)
        .unwrap();
    let rect3 = roll::note_rect(&r, &note3, columns, panel.roll_low).unwrap();
    click(&ctx, &mut panel, &shared, rect3.center());
    double_click_at(
        &ctx,
        &mut panel,
        &shared,
        rect3.center(),
        Modifiers::default(),
    );
    assert_eq!(shared.pattern().note_count(), 2, "double-click deletes");

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 7, columns, row(43)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 3, "click adds a note");

    let note1 = *shared
        .pattern()
        .notes()
        .find(|note| note.start == 1)
        .unwrap();
    let rect1 = roll::note_rect(&r, &note1, columns, panel.roll_low).unwrap();
    click_with(
        &ctx,
        &mut panel,
        &shared,
        rect1.center(),
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert!(
        shared
            .pattern()
            .notes()
            .find(|note| note.start == 1)
            .unwrap()
            .accent
    );

    assert!(matches!(
        press_ctrl_z(&mut panel, &shared),
        dispatch::Handled::Selection
    ));
    assert!(
        !shared
            .pattern()
            .notes()
            .find(|note| note.start == 1)
            .unwrap()
            .accent,
        "the first undo restores the accent"
    );
    press_ctrl_z(&mut panel, &shared);
    assert!(
        !shared.pattern().notes().any(|note| note.start == 7),
        "the second undo removes the added note"
    );
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        3,
        "the third undo restores the double-clicked note"
    );
    assert!(
        shared.pattern().notes().any(|note| note.start == 3),
        "and it is the same note"
    );
    assert_eq!(*shared.pattern(), original);
    assert_eq!(*panel.pattern, *shared.pattern());
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        *shared.pattern(),
        original,
        "the session starts at the pattern the roll opened on; an empty stack is a no-op"
    );
}

#[test]
fn a_roll_drag_is_one_undo_entry() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let original = *note_pattern();
    shared.set_pattern(Arc::new(original));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let col_width = r.grid.width() / columns as f32;
    let note = *shared.pattern().notes().next().unwrap();
    let rect = roll::note_rect(&r, &note, columns, panel.roll_low).unwrap();

    drag_at(
        &ctx,
        &mut panel,
        &shared,
        rect.center(),
        Pos2::new(rect.center().x + 2.0 * col_width, rect.center().y),
        Modifiers::default(),
    );
    let moved = *shared.pattern().notes().next().unwrap();
    assert_eq!(moved.start, note.start + 2, "the drag moved the note");
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        *shared.pattern(),
        original,
        "one undo restores the pre-move note"
    );

    let note = *shared.pattern().notes().next().unwrap();
    let rect = roll::note_rect(&r, &note, columns, panel.roll_low).unwrap();
    let edge = Pos2::new(rect.right() - 1.0, rect.center().y);
    drag_at(
        &ctx,
        &mut panel,
        &shared,
        edge,
        Pos2::new(edge.x + 2.0 * col_width, edge.y),
        Modifiers::default(),
    );
    let resized = *shared.pattern().notes().next().unwrap();
    assert_eq!(resized.length, note.length + 2, "the drag resized the note");
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        *shared.pattern(),
        original,
        "one undo restores the pre-resize note"
    );
}

#[test]
fn step_entry_is_one_undo_entry() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 1;
    midi_press(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().note_count(), 0);
    midi_release(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().note_count(), 1);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "one undo removes the MIDI-entered note"
    );

    panel.step_mode = true;
    panel.selected = 2;
    let key_a = |pressed: bool| Event::Key {
        key: Key::A,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    run_on(&ctx, &mut panel, &shared, vec![key_a(true)]);
    assert_eq!(shared.pattern().note_count(), 0);
    run_on(&ctx, &mut panel, &shared, vec![key_a(false)]);
    assert_eq!(shared.pattern().note_count(), 1);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "one undo removes the computer-key note"
    );
}

#[test]
fn a_midi_chord_waits_for_the_last_release_and_lands_on_one_step() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 1;

    midi_press(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_press(&shared, 40, 30);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_press(&shared, 43, 120);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 40);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "a note still held keeps the whole chord pending"
    );
    assert_eq!(panel.selected, 1, "holding the chord does not walk");

    midi_release(&shared, 43);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let pattern = shared.pattern();
    assert_eq!(pattern.note_count(), 3);
    let notes: Vec<_> = pattern
        .notes()
        .map(|note| {
            (
                note.start,
                note.midi(),
                note.velocity,
                note.accent,
                note.length,
            )
        })
        .collect();
    assert_eq!(
        notes,
        vec![
            (1, 36, 110, true, 1),
            (1, 40, 30, false, 1),
            (1, 43, 120, true, 1),
        ],
        "the chord lands at the captured column with each note's velocity and accent"
    );
    assert_eq!(panel.selected, 2, "the chord walks the column once");
    assert_eq!(panel.roll_selected, Some(2));

    let after = shared.pattern();
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern(), after);
    assert_eq!(panel.selected, 2, "a second frame writes and walks nothing");
}

#[test]
fn a_computer_key_chord_waits_for_the_last_release_and_walks_once() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 1;
    let plain = Modifiers::default();
    let octave = shared.octave.load(std::sync::atomic::Ordering::Relaxed);

    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, plain)]);
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::D, plain)]);
    assert_eq!(shared.pattern().note_count(), 0);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A, plain)]);
    assert_eq!(shared.pattern().note_count(), 0);
    assert_eq!(panel.selected, 1);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::D, plain)]);
    let notes: Vec<_> = shared
        .pattern()
        .notes()
        .map(|note| {
            (
                note.start,
                note.midi(),
                note.length,
                note.velocity,
                note.accent,
            )
        })
        .collect();
    assert_eq!(
        notes,
        vec![
            (
                1u8,
                i32::from(acid_app::ui::keys::key_midi(Pitch::C, octave)),
                1u16,
                DEFAULT_VELOCITY,
                false,
            ),
            (
                1u8,
                i32::from(acid_app::ui::keys::key_midi(Pitch::E, octave)),
                1u16,
                DEFAULT_VELOCITY,
                false,
            ),
        ]
    );
    assert_eq!(panel.selected, 2, "one walk after the last release");
    let after = shared.pattern();
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern(), after);

    // Shift-only: the chord writes at the captured column and does not walk. The release order is reversed.
    panel.step_mode = false;
    panel.selected = 4;
    shared.set_pattern(Arc::new(Pattern::empty()));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::D, shift)]);
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, shift)]);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::D, plain)]);
    assert_eq!(shared.pattern().note_count(), 0);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A, plain)]);
    assert_eq!(shared.pattern().note_count(), 2);
    assert!(
        shared
            .pattern()
            .notes()
            .all(|note| note.start == 4 && note.length == 1),
        "both notes landed at the captured column"
    );
    assert_eq!(panel.selected, 4, "shift-only does not walk");
}

#[test]
fn a_cancelled_card_roll_or_device_change_writes_no_partial_chord() {
    let plain = Modifiers::default();

    // A card opens over the face while the chord is held.
    {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        shared.set_pattern(Arc::new(Pattern::empty()));
        open_roll(&ctx, &mut panel, &shared);
        panel.step_mode = true;
        panel.selected = 2;
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::A, plain), key_press(Key::D, plain)],
        );
        panel.help_visible = true;
        run_on(&ctx, &mut panel, &shared, vec![]);
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::A, plain), key_release(Key::D, plain)],
        );
        panel.help_visible = false;
        run_on(&ctx, &mut panel, &shared, vec![]);
        assert_eq!(shared.pattern().note_count(), 0);
        assert_eq!(panel.selected, 2);
        assert!(panel.roll_entry.is_none());
    }

    // The roll closes while the chord is held.
    {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        shared.set_pattern(Arc::new(Pattern::empty()));
        open_roll(&ctx, &mut panel, &shared);
        panel.step_mode = true;
        panel.selected = 2;
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::A, plain), key_press(Key::D, plain)],
        );
        let roll_at = bottom_row::cell(layout(screen()).actions, bottom_row::Action::Roll).center();
        click(&ctx, &mut panel, &shared, roll_at);
        assert!(!panel.roll);
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::A, plain), key_release(Key::D, plain)],
        );
        panel.roll = true;
        run_on(&ctx, &mut panel, &shared, vec![]);
        assert_eq!(shared.pattern().note_count(), 0);
        assert_eq!(panel.selected, 2);
        assert!(panel.roll_entry.is_none());
    }

    // Another device is selected while the chord is held.
    {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        panel.strip.cells.push(StripCell {
            name: "POLYSAMPLER 2".to_string(),
            kind: DeviceKind::PolySampler,
            number: 2,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        });
        shared.set_pattern(Arc::new(Pattern::empty()));
        open_roll(&ctx, &mut panel, &shared);
        panel.step_mode = true;
        panel.selected = 2;
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::A, plain), key_press(Key::D, plain)],
        );
        panel.strip.selected = 1;
        run_on(&ctx, &mut panel, &shared, vec![]);
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::A, plain), key_release(Key::D, plain)],
        );
        panel.strip.selected = 0;
        run_on(&ctx, &mut panel, &shared, vec![]);
        assert_eq!(shared.pattern().note_count(), 0);
        assert_eq!(panel.selected, 2);
        assert!(panel.roll_entry.is_none());
    }
}

#[test]
fn the_len_selector_cycles_the_length_and_new_chord_notes_use_it() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut initial = Pattern::empty();
    initial
        .add_note(Note::new(Pitch::C, 2, 50, true, 1, 2))
        .unwrap();
    shared.set_pattern(Arc::new(initial));
    open_roll(&ctx, &mut panel, &shared);
    let area = roll_area(&layout(screen()));
    let s = scale(screen());
    let len = roll::length_rects(area, s);

    let first = paint(&ctx, &mut panel, &shared);
    let painted = painted_text(&first);
    assert!(
        painted.iter().any(|text| text == "LEN"),
        "the roll header paints the LEN caption: {painted:?}"
    );
    let well_text = |output: &FullOutput| -> Vec<String> {
        painted_text_rects(output)
            .into_iter()
            .filter(|(rect, _)| len.display.contains(rect.center()))
            .map(|(_, text)| text)
            .collect()
    };
    let text_one = well_text(&first);
    assert!(
        text_one.iter().any(|text| text == "01"),
        "the LEN well paints 01: {text_one:?}"
    );
    let words = hover(&ctx, &mut panel, &shared, screen(), len.display.center());
    assert!(
        words.iter().any(|line| line.contains("LEN")),
        "the LEN selector has help: {words:?}"
    );
    assert!(
        words.iter().any(|line| line.contains("Value: 1 cell")),
        "the tooltip shows the selected length: {words:?}"
    );

    click(&ctx, &mut panel, &shared, len.up.center());
    assert_eq!(panel.roll_step_length, 2);
    let second = paint(&ctx, &mut panel, &shared);
    let text_two = well_text(&second);
    assert!(
        text_two.iter().any(|text| text == "02"),
        "the LEN well repaints 02 when LEN changes: {text_two:?}"
    );
    assert!(
        !text_two.iter().any(|text| text == "01"),
        "the old LEN value is gone: {text_two:?}"
    );
    click(&ctx, &mut panel, &shared, len.up.center());
    assert_eq!(panel.roll_step_length, 4);

    panel.step_mode = true;
    panel.selected = 1;
    midi_press(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_press(&shared, 40, 30);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 40);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let chord = shared.pattern();
    let existing = chord
        .notes()
        .find(|note| note.midi() == 36)
        .copied()
        .expect("the existing pitch is in the chord");
    assert_eq!(
        existing.length, 2,
        "an existing same-pitch note keeps its length 2"
    );
    let added = chord
        .notes()
        .find(|note| note.midi() == 40)
        .copied()
        .expect("the new pitch is in the chord");
    assert_eq!(added.length, 4, "a new MIDI chord note uses LEN 4");
    assert_eq!(added.velocity, 30);
    assert!(!added.accent);

    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        *shared.pattern(),
        initial,
        "one undo restores the pre-chord pattern"
    );

    panel.step_mode = true;
    panel.selected = 3;
    let plain = Modifiers::default();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::A, plain), key_press(Key::D, plain)],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::A, plain), key_release(Key::D, plain)],
    );
    let computer: Vec<_> = shared
        .pattern()
        .notes()
        .filter(|note| note.start == 3)
        .copied()
        .collect();
    assert_eq!(computer.len(), 2, "the computer chord landed");
    assert!(
        computer
            .iter()
            .all(|note| { note.length == 4 && note.velocity == DEFAULT_VELOCITY && !note.accent })
    );

    click(&ctx, &mut panel, &shared, len.up.center());
    click(&ctx, &mut panel, &shared, len.up.center());
    assert_eq!(panel.roll_step_length, 16);
    acid_app::ui::actions::grid(&mut panel, &shared);
    assert_eq!(shared.pattern().grid, Grid::ThirtySecond);
    acid_app::ui::actions::grid(&mut panel, &shared);
    assert_eq!(shared.pattern().grid, Grid::EighthTriplet);
    assert_eq!(
        panel.roll_step_length, 12,
        "a 12-step bar clamps LEN 16 to the bar's own length"
    );
    let (choices, count) = roll::step_length_choices(shared.pattern().len());
    assert_eq!(&choices[..count], &[1, 2, 4, 8, 12]);

    let fresh = PanelState::default();
    assert_eq!(
        fresh.roll_step_length, 1,
        "a fresh session starts with length one"
    );
}

#[test]
fn a_grid_change_keeps_an_in_bar_pending_chord_and_cancels_an_out_of_bar_one() {
    let plain = Modifiers::default();

    {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        shared.set_pattern(Arc::new(Pattern::empty()));
        open_roll(&ctx, &mut panel, &shared);
        panel.step_mode = true;
        panel.selected = 3;
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::A, plain), key_press(Key::D, plain)],
        );
        acid_app::ui::actions::grid(&mut panel, &shared);
        acid_app::ui::actions::grid(&mut panel, &shared);
        assert_eq!(shared.pattern().grid, Grid::EighthTriplet);
        assert_eq!(
            panel.selected, 3,
            "a grid change keeps a captured column still inside the bar"
        );
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::A, plain), key_release(Key::D, plain)],
        );
        assert_eq!(shared.pattern().note_count(), 2);
        assert!(shared.pattern().notes().all(|note| note.start == 3));
        assert_eq!(panel.selected, 4, "the surviving chord walks once");
    }

    {
        let ctx = Context::default();
        let (mut panel, shared) = face(DeviceKind::PolySampler);
        shared.set_pattern(Arc::new(Pattern::empty()));
        open_roll(&ctx, &mut panel, &shared);
        panel.step_mode = true;
        panel.selected = 14;
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::A, plain), key_press(Key::D, plain)],
        );
        acid_app::ui::actions::grid(&mut panel, &shared);
        acid_app::ui::actions::grid(&mut panel, &shared);
        assert_eq!(shared.pattern().grid, Grid::EighthTriplet);
        assert_eq!(panel.selected, 11, "the grid clamps the visible selection");
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::A, plain), key_release(Key::D, plain)],
        );
        assert_eq!(
            shared.pattern().note_count(),
            0,
            "a captured column outside the new bar cancels instead of writing hidden"
        );
        assert_eq!(panel.selected, 11, "a cancelled chord does not walk");
        assert!(panel.roll_entry.is_none());
    }
}

#[test]
fn a_lost_focus_cancels_a_pending_roll_chord() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    panel.step_mode = true;
    panel.selected = 2;
    let plain = Modifiers::default();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::A, plain), key_press(Key::D, plain)],
    );
    run_unfocused(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::A, plain), key_release(Key::D, plain)],
    );
    assert!(panel.roll_entry.is_none());
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().note_count(), 0);
    assert_eq!(panel.selected, 2);
}

#[test]
fn a_device_switch_keeps_each_devices_len_choice() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    panel.strip.cells.push(StripCell {
        name: "POLYSAMPLER 2".to_string(),
        kind: DeviceKind::PolySampler,
        number: 2,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    });
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let area = roll_area(&layout(screen()));
    let s = scale(screen());
    let len = roll::length_rects(area, s);

    click(&ctx, &mut panel, &shared, len.up.center());
    click(&ctx, &mut panel, &shared, len.up.center());
    assert_eq!(panel.roll_step_length, 4);
    panel.strip.selected = 1;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.roll_step_length, 1,
        "a fresh device starts at length one"
    );
    panel.roll = true;
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, len.up.center());
    assert_eq!(panel.roll_step_length, 2);
    panel.strip.selected = 0;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.roll_step_length, 4,
        "the first device keeps the length choice it left with"
    );
}

#[test]
fn arrow_keys_toggle_and_delete_are_undoable() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 100, false, 2, 2))
        .unwrap();
    let original = pattern;
    shared.set_pattern(Arc::new(pattern));
    open_roll(&ctx, &mut panel, &shared);
    panel.selected = 2;
    panel.roll_selected = Some(0);
    let mut bank = PatternBank::new_empty();
    let mut press = |key: Key, panel: &mut PanelState| {
        dispatch::handle(
            dispatch::KeyPress {
                key,
                shift: false,
                ctrl: false,
            },
            panel,
            &shared,
            &mut bank,
        )
    };

    press(Key::ArrowUp, &mut panel);
    assert_eq!(
        shared.pattern().notes().next().unwrap().pitch,
        Pitch::CSharp
    );
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(*shared.pattern(), original, "arrow transpose undoes");

    panel.roll_selected = None;
    panel.selected = 4;
    panel.last_pitch = Pitch::C;
    panel.last_octave = 2;
    press(Key::Enter, &mut panel);
    assert_eq!(shared.pattern().note_count(), 2);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        1,
        "Enter's added note undoes"
    );
    assert_eq!(*shared.pattern(), original);

    panel.roll_selected = Some(0);
    press(Key::Delete, &mut panel);
    assert_eq!(shared.pattern().note_count(), 0);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(*shared.pattern(), original, "Delete undoes");
}

#[test]
fn a_rejected_roll_key_is_not_undoable() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let low = panel.roll_low;
    let row = roll::row_of_midi(low, 36).unwrap();
    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 1, columns, row).center(),
    );
    let with_note = *shared.pattern();

    let mut bank = PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::ArrowRight,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        panel.selected, 2,
        "walking the column is not a pattern edit"
    );
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "the undo goes to the last edit, not the selection walk"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 1, columns, row).center(),
    );
    assert_eq!(*shared.pattern(), with_note);
    panel.help_visible = true;
    assert!(matches!(
        press_ctrl_z(&mut panel, &shared),
        dispatch::Handled::Refused
    ));
    assert_eq!(
        *shared.pattern(),
        with_note,
        "a card refuses the undo without spending the history"
    );
    panel.help_visible = false;
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(shared.pattern().note_count(), 0);
    assert_eq!(panel.roll_selected, None);
}

#[test]
fn ctrl_z_is_claimed_only_on_a_poly_sampler_roll() {
    assert!(dispatch::is_panel_key(
        Key::Z,
        DeviceKind::PolySampler,
        true,
        false,
        true
    ));
    assert!(
        !dispatch::is_panel_key(Key::Z, DeviceKind::PolySampler, false, false, true),
        "Ctrl+Z outside the roll is not a roll key"
    );
    assert!(
        !dispatch::is_panel_key(Key::Z, DeviceKind::PolySampler, true, false, false),
        "plain Z stays the keyboard octave key"
    );
    assert!(!dispatch::is_panel_key(
        Key::Z,
        DeviceKind::Sampler,
        true,
        false,
        true
    ));
    assert!(!dispatch::is_panel_key(
        Key::Z,
        DeviceKind::Acid,
        true,
        false,
        true
    ));
    let events = vec![Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            ..Default::default()
        },
    }];
    assert_eq!(
        dispatch::presses(&events, DeviceKind::PolySampler, true).len(),
        1
    );
    assert_eq!(
        dispatch::presses(&events, DeviceKind::PolySampler, false).len(),
        0
    );
}

#[test]
fn end_roll_session_abandons_an_in_progress_drag() {
    let mut panel = PanelState {
        roll_undo: vec![Pattern::empty()],
        roll_drag_before: Some(Pattern::empty()),
        roll_drag: Some(roll::Drag {
            slot: 0,
            mode: roll::DragMode::Move,
            orig: Note::default(),
            from: Pos2::ZERO,
        }),
        ..PanelState::default()
    };
    panel.end_roll_session();
    assert!(panel.roll_undo.is_empty());
    assert!(panel.roll_drag_before.is_none());
    assert!(
        panel.roll_drag.is_none(),
        "ending the session abandons the drag"
    );
}

#[test]
fn closing_the_roll_clears_its_undo_history() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    let l = layout(screen());
    let roll_at = bottom_row::cell(l.actions, bottom_row::Action::Roll).center();
    let mix_at = bottom_row::cell(l.actions, bottom_row::Action::Mix).center();
    let save_at = bottom_row::cell(l.actions, bottom_row::Action::Save).center();
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let low = panel.roll_low;
    let row = |midi| roll::row_of_midi(low, midi).unwrap();

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 1, columns, row(36)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 1);
    panel.roll_drag = Some(roll::Drag {
        slot: 0,
        mode: roll::DragMode::Move,
        orig: Note::default(),
        from: Pos2::ZERO,
    });
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(!panel.roll, "ROLL closes the roll");
    assert!(
        panel.roll_drag.is_none(),
        "closing the roll abandons an in-progress drag"
    );
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll, "and opens a fresh session");
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        1,
        "closing the roll accepts the edits and clears the history"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 3, columns, row(40)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 2);
    click(&ctx, &mut panel, &shared, mix_at);
    assert!(panel.mixer && !panel.roll);
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll && !panel.mixer);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        2,
        "opening MIX ended the roll session"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 5, columns, row(43)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 3);
    click(&ctx, &mut panel, &shared, save_at);
    assert!(panel.save_requested);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        2,
        "saving with the roll open does not clear the history"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 7, columns, row(43)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 3);
    let bank = PatternBank::new_empty();
    acid_app::ui::pattern_swap::adopt(&mut panel, &shared, &bank);
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        3,
        "a pattern change clears the roll history"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 9, columns, row(43)).center(),
    );
    assert_eq!(shared.pattern().note_count(), 4);
    panel.strip.cells.push(StripCell {
        name: "POLYSAMPLER 2".to_string(),
        kind: DeviceKind::PolySampler,
        number: 2,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    });
    panel.strip.selected = 1;
    let _ = paint(&ctx, &mut panel, &shared);
    panel.strip.selected = 0;
    let _ = paint(&ctx, &mut panel, &shared);
    assert!(panel.roll, "the first device's roll came back");
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(
        shared.pattern().note_count(),
        4,
        "a device switch clears the roll history"
    );
}

#[test]
fn grid_and_paste_while_the_roll_is_open_are_undoable() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let mut original = Pattern::empty_in(Grid::Sixteenth);
    original
        .add_note(Note::new(Pitch::C, 2, 127, false, 2, 1))
        .unwrap();
    original
        .add_note(Note::new(Pitch::E, 2, 127, false, 20, 1))
        .unwrap();
    shared.set_pattern(Arc::new(original));
    open_roll(&ctx, &mut panel, &shared);
    let before_grid = *shared.pattern();

    // The roll takes over the knob and step bands; the PATTERN box stays up in the band below, so its GRID arrow
    // is directly clickable while the roll is open.
    let l = layout(screen());
    let pattern = pattern_box::layout(&l, DeviceKind::PolySampler);
    click(&ctx, &mut panel, &shared, pattern.grid_up.center());
    assert_eq!(shared.pattern().grid, Grid::ThirtySecond);

    panel.selected = 20;
    press_ctrl_z(&mut panel, &shared);
    assert_eq!(*shared.pattern(), before_grid, "GRID undoes");
    assert_eq!(
        panel.selected, 15,
        "the selected column clamps into the restored 16-step bar"
    );

    let mut pasted = Pattern::empty();
    pasted
        .add_note(Note::new(Pitch::G, 3, 90, true, 6, 2))
        .unwrap();
    let before_paste = *shared.pattern();
    let mut bank = PatternBank::new_empty();
    let clip = clipboard::encode(&Clip::Pattern {
        pattern: pasted,
        from: Some("B2".to_string()),
    });
    let returned =
        dispatch::clipboard(&[Event::Paste(clip)], false, &mut panel, &shared, &mut bank);
    assert_eq!(returned, None);
    assert_eq!(*shared.pattern(), pasted, "the paste lands in the roll");
    assert!(panel.roll);
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::Z,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(*shared.pattern(), before_paste, "the paste undoes");
    assert_eq!(
        *bank.current_pattern(),
        before_paste,
        "the bank follows the undone paste"
    );
}

#[test]
fn clicking_a_roll_pitch_label_previews_that_note_while_held() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    open_roll(&ctx, &mut panel, &shared);
    let (r, columns) = roll_geometry(&panel);
    let row = 12usize;
    let at = Pos2::new(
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
    assert_eq!(
        shared.notes.last(),
        Some(midi),
        "gutter press previews the pitch"
    );
    assert_eq!(panel.roll_preview, Some(midi));
    assert_eq!(shared.pattern().note_count(), 0, "preview writes no note");

    let row2 = 15usize;
    let at2 = Pos2::new(
        r.gutter.center().x,
        roll::cell_rect(&r, 0, columns, row2).center().y,
    );
    let midi2 = roll::midi_of_row(panel.roll_low, row2) as u8;
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at2)]);
    assert_eq!(
        shared.notes.last(),
        Some(midi2),
        "moving over labels changes the preview"
    );

    let grid = r.grid.center();
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(grid)]);
    assert_eq!(
        shared.notes.last(),
        None,
        "leaving the gutter stops the preview while held"
    );
    assert_eq!(panel.roll_preview, None);

    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at2)]);
    assert_eq!(shared.notes.last(), Some(midi2));
    run_on(&ctx, &mut panel, &shared, vec![release(at2)]);
    assert_eq!(shared.notes.last(), None, "release stops the preview");
    assert_eq!(panel.roll_preview, None);
    assert_eq!(shared.pattern().note_count(), 0);

    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    );
    assert_eq!(shared.notes.last(), Some(midi));
    panel.roll = false;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.notes.last(),
        None,
        "closing the roll releases the preview"
    );
    assert_eq!(panel.roll_preview, None);
    run_on(&ctx, &mut panel, &shared, vec![release(at)]);
}

// The live audio path: renderer blocks drive the poly sampler with the shared `STRETCH` toggle.

#[test]
fn stretch_poly_sampler_chord_ends_together_at_different_pitches() {
    let shared = stretch_sampler_shared(DeviceKind::PolySampler, true, 130.0);
    shared.notes.press(48);
    shared.notes.press(60);
    shared.notes.press(72);
    let buf = render_audio(&shared, 36_000);
    for (hz, name) in [(300.0f32, "48"), (600.0, "60"), (1_200.0, "72")] {
        assert!(
            amplitude_at(&buf[4_000..12_000], hz) > 0.05,
            "chord key {name} sounds at {hz} Hz"
        );
    }
    let low_end = last_audible_at(&buf, 300.0);
    let high_end = last_audible_at(&buf, 1_200.0);
    assert!(low_end > 12_000, "the low voice sounds, end {low_end}");
    assert!(
        low_end.abs_diff(high_end) <= 960,
        "stretched chord voices end together: low {low_end}, high {high_end}"
    );
}

#[test]
fn the_poly_sampler_face_has_a_stretch_key() {
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let ctx = Context::default();
    let l = layout(screen());
    let stretch = sample_stretch::stretch_cell(&l, DeviceKind::PolySampler);
    let device = device_box::layout(&l, DeviceKind::PolySampler);
    let top = device_box::key_cells(&device, 2);
    let b = random_box::layout(&l, DeviceKind::PolySampler);

    assert_eq!(stretch, top[0], "STRETCH is the first DEVICE key cell");
    assert!(
        device.outer.contains_rect(stretch),
        "STRETCH sits inside the DEVICE box: {stretch:?}"
    );
    assert!(
        !stretch.intersects(b.outer) && device.main_bottom.contains_rect(stretch),
        "STRETCH clears the RANDOM box and sits in the DEVICE bottom row"
    );

    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "TAPE"),
        "the poly sampler face paints TAPE while STRETCH is off: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "STRETCH"),
        "the poly sampler face does not paint STRETCH while it is off: {text:?}"
    );
    let palette = theme::palette(Scheme::Black);
    let colour_of = |frame: &FullOutput, label: &str| {
        painted_text_colours(frame)
            .into_iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("{label} painted"))
            .1
    };
    assert_eq!(
        colour_of(&frame, "TAPE"),
        palette.silkscreen,
        "TAPE is unlit at launch"
    );

    assert!(!shared.stretch(), "STRETCH is off at launch");
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(shared.stretch(), "clicking STRETCH turns it on");
    assert!(panel.dirty, "toggling STRETCH marks the session unsaved");
    let lit = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let lit_text = painted_text(&lit);
    assert!(
        lit_text.iter().any(|line| line == "STRETCH"),
        "the poly sampler face paints STRETCH while it is on: {lit_text:?}"
    );
    assert!(
        !lit_text.iter().any(|line| line == "TAPE"),
        "the poly sampler face no longer paints TAPE while STRETCH is on: {lit_text:?}"
    );
    assert_eq!(
        colour_of(&lit, "STRETCH"),
        palette.lit_ink,
        "STRETCH turns lit after the click"
    );
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(!shared.stretch(), "clicking STRETCH again turns it off");
    assert!(
        panel.dirty,
        "toggling STRETCH off marks the session unsaved"
    );
}

#[test]
fn the_poly_sampler_face_has_a_quality_key() {
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let ctx = Context::default();
    let screen = screen();
    let l = layout(screen);
    let quality = sample_stretch::quality_cell(&l, DeviceKind::PolySampler);
    let stretch = sample_stretch::stretch_cell(&l, DeviceKind::PolySampler);
    let device = device_box::layout(&l, DeviceKind::PolySampler);
    let top = device_box::key_cells(&device, 2);
    let b = random_box::layout(&l, DeviceKind::PolySampler);

    assert_eq!(quality, top[1], "QUALITY is the second DEVICE key cell");
    assert!(
        device.outer.contains_rect(quality),
        "QUALITY sits inside the DEVICE box: {quality:?}"
    );
    assert!(
        quality.left() >= stretch.right() && !quality.intersects(stretch),
        "QUALITY sits immediately right of STRETCH: {quality:?} vs {stretch:?}"
    );
    assert!(
        !quality.intersects(b.outer) && device.main_bottom.contains_rect(quality),
        "QUALITY clears the RANDOM box and sits in the DEVICE bottom row"
    );
    assert_eq!(
        acid_app::sample_stretch_control::quality_control_id(DeviceKind::PolySampler),
        Some("poly-sampler-quality"),
        "the poly sampler quality key keeps its stable face id"
    );

    let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "LIVE"),
        "the poly sampler face paints LIVE: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "HI-Q"),
        "HI-Q is not painted while LIVE is selected: {text:?}"
    );
    let palette = theme::palette(Scheme::Black);
    let colour_of = |frame: &FullOutput, label: &str| {
        painted_text_colours(frame)
            .into_iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("{label} painted"))
            .1
    };
    assert_eq!(
        colour_of(&frame, "LIVE"),
        palette.lit_ink,
        "LIVE is lit at launch"
    );
    assert!(shared.stretch_live(), "the sample player launches LIVE");

    let live_tip = hover(&ctx, &mut panel, &shared, screen, quality.center()).join(" ");
    for word in [
        "LIVE STRETCH",
        "default",
        "lighter",
        "strings",
        "pads",
        "Click to switch to HI-Q",
    ] {
        assert!(
            live_tip.contains(word),
            "the LIVE tooltip says {word:?}: {live_tip:?}"
        );
    }

    panel.dirty = false;
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert!(!shared.stretch_live(), "clicking QUALITY switches to HI-Q");
    assert!(panel.dirty, "switching QUALITY marks the session unsaved");
    let hi = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let hi_text = painted_text(&hi);
    assert!(
        hi_text.iter().any(|line| line == "HI-Q"),
        "the poly sampler face paints HI-Q after the click: {hi_text:?}"
    );
    assert!(
        !hi_text.iter().any(|line| line == "LIVE"),
        "LIVE is not painted while HI-Q is selected: {hi_text:?}"
    );
    assert_eq!(
        painted_text_colours(&hi)
            .into_iter()
            .find(|(text, _)| text == "HI-Q")
            .expect("HI-Q painted")
            .1,
        palette.silkscreen,
        "HI-Q is dark"
    );
    let hi_tip = hover(&ctx, &mut panel, &shared, screen, quality.center()).join(" ");
    for word in [
        "HI-Q STRETCH",
        "strings",
        "pads",
        "performance",
        "Click to switch to LIVE",
    ] {
        assert!(
            hi_tip.contains(word),
            "the HI-Q tooltip says {word:?}: {hi_tip:?}"
        );
    }

    panel.dirty = false;
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert!(
        shared.stretch_live(),
        "clicking QUALITY again returns to LIVE"
    );
    assert!(panel.dirty, "switching back marks the session unsaved");
}

#[test]
fn the_poly_sampler_quality_key_is_not_learnable() {
    use acid_app::chopper_control::ChopperControl;

    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let ctx = Context::default();
    let screen = screen();
    let l = layout(screen);
    let s = scale(screen);
    let quality = sample_stretch::quality_cell(&l, DeviceKind::PolySampler);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    assert_eq!(
        ChopperControl::ALL.len(),
        4,
        "quality adds no learnable chopper control"
    );

    acid_app::ui::learn::cancel(&panel.performance);
    panel.learn = acid_app::ui::learn::Step::Choosing;
    let frame = run_frame(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(quality.center())],
    );
    let bounds = panel::learn_highlight_bounds(quality, s);
    assert!(
        !painted_strokes(&frame).iter().any(|(drawn, stroke)| {
            stroke.color == target_colour
                && (drawn.center() - bounds.center()).length() < 1.0
                && (drawn.width() - bounds.width()).abs() < 1.0
                && (drawn.height() - bounds.height()).abs() < 1.0
        }),
        "the quality key wears no learn outline while choosing"
    );
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Choosing,
        "clicking the quality key does not pick a learn target"
    );
    assert!(
        !panel.performance.learning(),
        "the quality key does not start listening for a controller"
    );
    assert!(
        shared.stretch_live(),
        "clicking the quality key during LEARN changes nothing"
    );
}

// The live audio path with HI-Q selected: the renderer passes the shared quality to the polyphonic machine.

#[test]
fn hi_q_poly_sampler_chord_renders_stretched_audio_through_the_renderer() {
    let render = |live: bool| {
        let shared = stretch_sampler_shared(DeviceKind::PolySampler, true, 130.0);
        shared.set_stretch_live(live);
        shared.notes.press(48);
        shared.notes.press(60);
        shared.notes.press(72);
        render_audio(&shared, 36_000)
    };
    let live = render(true);
    let hi_q = render(false);
    assert!(
        hi_q.iter().all(|value| value.is_finite()),
        "HI-Q chord output is finite"
    );
    for (hz, name) in [(300.0f32, "48"), (600.0, "60"), (1_200.0, "72")] {
        assert!(
            amplitude_at(&hi_q[4_000..12_000], hz) > 0.05,
            "HI-Q chord key {name} sounds at {hz} Hz"
        );
    }
    let low_end = last_audible_at(&hi_q, 300.0);
    let high_end = last_audible_at(&hi_q, 1_200.0);
    assert!(low_end > 12_000, "the HI-Q low voice sounds, end {low_end}");
    assert!(
        high_end > 12_000,
        "the HI-Q high voice sounds, end {high_end}"
    );
    assert!(
        low_end.abs_diff(high_end) <= 960,
        "HI-Q stretched chord voices end together: low {low_end}, high {high_end}"
    );
    assert!(
        hi_q != live,
        "HI-Q renders the chord through the spectral engine, not WSOLA"
    );
}
