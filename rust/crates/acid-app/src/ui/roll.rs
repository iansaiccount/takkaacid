//! The piano roll: whole-bar pitch grid for a `PolySampler`, its preview, and pure geometry/hit helpers.

use eframe::egui::{Align2, Pos2, Rect, Stroke, StrokeKind, Ui};

use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::{NOTE_HIGH, NOTE_LOW};
use acid_core::sequencer::sounding_step;

use crate::state::SharedState;

use super::{PanelState, drum_panel, edit, theme, tips};

/// The pitch rows the roll shows at once: two octaves, enough at 0.65x that a row is still > 10 screen px.
pub const VISIBLE_ROWS: usize = 24;
/// The lowest visible MIDI note at launch: C1–B2, the window that shows the starter phrase.
pub const DEFAULT_ROLL_LOW: i32 = 24;

/// The resize handle's width, as a fraction of a row's height: 6 design px of a 17 design px row.
const RESIZE_EDGE_OF_ROW: f32 = 6.0 / 17.0;
const NOTE_CORNER: f32 = 2.0;
const ROW_LABEL_SIZE: f32 = 8.5;

/// Where the roll's gutter, grid and rows sit inside the area it is handed.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RollLayout {
    pub area: Rect,
    pub gutter: Rect,
    pub grid: Rect,
    pub row_height: f32,
}

/// Split `area` into the pitch-label gutter and the whole-bar grid.
pub fn layout(area: Rect, columns: usize, s: f32) -> RollLayout {
    debug_assert!(columns > 0, "a bar always has at least one column");
    let gutter_width = (52.0 * s).min(area.width() * 0.25).max(0.0);
    let gutter = Rect::from_min_max(
        area.min,
        Pos2::new(area.left() + gutter_width, area.bottom()),
    );
    let grid = Rect::from_min_max(Pos2::new(gutter.right(), area.top()), area.max);
    let row_height = (grid.height() / VISIBLE_ROWS as f32).max(0.0);
    RollLayout {
        area,
        gutter,
        grid,
        row_height,
    }
}

/// Keep the 24-row window inside the playable pitch range.
pub fn clamp_low(low: i32) -> i32 {
    low.clamp(NOTE_LOW, NOTE_HIGH + 1 - VISIBLE_ROWS as i32)
}

/// The MIDI note of a visible row: row 0 is the bottom, higher rows are higher pitches.
pub fn midi_of_row(low: i32, row: usize) -> i32 {
    low + row as i32
}

/// The visible row a MIDI note falls on, or `None` when it is outside the 24-row window.
pub fn row_of_midi(low: i32, midi: i32) -> Option<usize> {
    let offset = midi - low;
    (0..VISIBLE_ROWS as i32)
        .contains(&offset)
        .then_some(offset as usize)
}

/// The rect of one pitch row across the grid.
fn row_rect(r: &RollLayout, row: usize) -> Rect {
    let row = row.min(VISIBLE_ROWS - 1);
    let bottom = r.grid.bottom() - row as f32 * r.row_height;
    let top = if row + 1 == VISIBLE_ROWS {
        r.grid.top()
    } else {
        (bottom - r.row_height).max(r.grid.top())
    };
    Rect::from_min_max(
        Pos2::new(r.grid.left(), top),
        Pos2::new(r.grid.right(), bottom),
    )
}

/// The rect of one bar column across the grid.
fn column_rect(r: &RollLayout, at: usize, columns: usize) -> Rect {
    let columns = columns.max(1);
    let at = at.min(columns - 1);
    let width = r.grid.width() / columns as f32;
    let left = r.grid.left() + at as f32 * width;
    let right = if at + 1 >= columns {
        r.grid.right()
    } else {
        left + width
    };
    Rect::from_min_max(
        Pos2::new(left, r.grid.top()),
        Pos2::new(right, r.grid.bottom()),
    )
}

/// One bar cell: `at` from the left, `row` from the bottom.
pub fn cell_rect(r: &RollLayout, at: usize, columns: usize, row: usize) -> Rect {
    let column = column_rect(r, at, columns);
    let row = row_rect(r, row);
    Rect::from_min_max(column.min, Pos2::new(column.right(), row.bottom())).intersect(row)
}

/// The rect of a note block, or `None` when its pitch is outside the visible 24 rows or it starts past the bar.
pub fn note_rect(r: &RollLayout, note: &Note, columns: usize, low: i32) -> Option<Rect> {
    let columns = columns.max(1);
    let row = row_of_midi(low, note.midi())?;
    let start = usize::from(note.start);
    if start >= columns {
        return None;
    }
    let end = (start + usize::from(note.length.max(1))).min(columns);
    if end <= start {
        return None;
    }
    let row_box = row_rect(r, row);
    let left = column_rect(r, start, columns).left();
    let right = column_rect(r, end - 1, columns).right();
    Some(Rect::from_min_max(
        Pos2::new(left, row_box.top()),
        Pos2::new(right, row_box.bottom()),
    ))
}

/// What a pointer position over the roll lands on.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Hit {
    Empty { at: usize, midi: i32 },
    Note { slot: usize, edge: bool },
}

/// Hit-test the roll: notes first (with their right-edge resize handle), then an empty cell.
pub fn hit(r: &RollLayout, pattern: &Pattern, low: i32, pos: Pos2) -> Option<Hit> {
    if !r.grid.contains(pos) {
        return None;
    }
    let columns = pattern.len().max(1);
    for (slot, note) in pattern.notes.iter().enumerate() {
        let Some(note) = note else {
            continue;
        };
        let Some(rect) = note_rect(r, note, columns, low) else {
            continue;
        };
        if rect.contains(pos) {
            let edge = (rect.right() - pos.x) <= (r.row_height * RESIZE_EDGE_OF_ROW).max(1.0);
            return Some(Hit::Note { slot, edge });
        }
    }
    let width = r.grid.width() / columns as f32;
    let at = if width > 0.0 {
        (((pos.x - r.grid.left()) / width).floor() as isize).clamp(0, columns as isize - 1) as usize
    } else {
        0
    };
    let row = if r.row_height > 0.0 {
        (((r.grid.bottom() - pos.y) / r.row_height).floor() as isize)
            .clamp(0, VISIBLE_ROWS as isize - 1) as usize
    } else {
        0
    };
    Some(Hit::Empty {
        at,
        midi: midi_of_row(low, row),
    })
}

fn is_black_key(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Draw the roll into `area`: gutter labels, black/white row shading, beat columns, notes, selection and playhead.
pub fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let columns = state.pattern.len().max(1);
    state.roll_low = clamp_low(state.roll_low);
    if let Some(slot) = state.roll_selected
        && state
            .pattern
            .notes
            .get(slot)
            .and_then(|note| *note)
            .is_none()
    {
        state.roll_selected = None;
    }
    let r = layout(area, columns, s);
    let grid_response = ui.interact(
        r.grid,
        ui.scope_id().with(("roll-grid",)),
        eframe::egui::Sense::click_and_drag(),
    );
    let over = ui
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|at| r.grid.contains(at));
    if grid_response.hovered() || over {
        let scrolled = ui.input(|input| input.smooth_scroll_delta.y);
        if scrolled != 0.0 {
            let rows = (scrolled / r.row_height.max(1.0)).round() as i32;
            let rows = if rows == 0 {
                scrolled.signum() as i32
            } else {
                rows
            };
            state.roll_low = clamp_low(state.roll_low + rows);
        }
    }

    let painter = ui.painter();
    painter.rect_filled(r.gutter, 0.0, p.well);
    for row in 0..VISIBLE_ROWS {
        let midi = midi_of_row(state.roll_low, row);
        let row_box = row_rect(&r, row);
        let black = is_black_key(midi);
        let shade = if black { p.well } else { p.panel_raised };
        painter.rect_filled(row_box, 0.0, shade);
        let gutter_row = Rect::from_min_max(
            Pos2::new(r.gutter.left(), row_box.top()),
            Pos2::new(r.gutter.right(), row_box.bottom()),
        );
        painter.rect_filled(gutter_row, 0.0, shade);
        let (pitch, octave) = edit::from_midi_note(midi.clamp(0, 127) as u8);
        painter.text(
            Pos2::new(r.gutter.right() - 3.0 * s, row_box.center().y),
            Align2::RIGHT_CENTER,
            edit::pitch_name(pitch, octave),
            theme::legend(ROW_LABEL_SIZE * s),
            if black {
                p.silkscreen_dim
            } else {
                p.silkscreen
            },
        );
    }

    for col in 0..columns {
        if state.pattern.grid.is_beat(col) {
            let x = column_rect(&r, col, columns).left();
            painter.line_segment(
                [Pos2::new(x, r.grid.top()), Pos2::new(x, r.grid.bottom())],
                p.silkscreen_stroke(s),
            );
        }
    }

    for (slot, note) in state.pattern.notes.iter().enumerate() {
        let Some(note) = note else {
            continue;
        };
        let Some(rect) = note_rect(&r, note, columns, state.roll_low) else {
            continue;
        };
        let inner = rect.shrink(0.5 * s);
        let fill = if note.accent { p.led_accent } else { p.led_on };
        painter.rect_filled(inner, NOTE_CORNER * s, fill);
        if state.roll_selected == Some(slot) {
            painter.rect_stroke(
                inner,
                NOTE_CORNER * s,
                Stroke::new((2.0 * s).max(1.0), p.led_accent),
                StrokeKind::Inside,
            );
            let edge = (r.row_height * RESIZE_EDGE_OF_ROW).max(2.0 * s);
            let handle =
                Rect::from_min_max(Pos2::new(inner.right() - edge, inner.top()), inner.max);
            painter.rect_filled(handle, NOTE_CORNER * s, p.white_key);
        }
    }

    if state.playing {
        let sounding = sounding_step(state.position, shared.is_reverse_active(), columns);
        let column = column_rect(&r, sounding, columns);
        painter.rect_filled(column, 2.0 * s, drum_panel::playhead_fill(p));
    }
    painter.rect_stroke(r.grid, 0.0, p.silkscreen_stroke(s), StrokeKind::Inside);
}

/// The read-only mini preview in the step band of the control face: the bar's columns, its live notes compressed
/// into the band (at least 2 px tall), beat framing and the playhead wash. A click opens the roll.
pub fn preview(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let response = ui.interact(
        area,
        ui.scope_id().with(("roll-preview",)),
        eframe::egui::Sense::click(),
    );
    tips::hover(&response, state.help(), tips::Control::Roll);
    if response.clicked() {
        state.roll = true;
        state.mixer = false;
    }

    let painter = ui.painter();
    let columns = state.pattern.len().max(1);
    let column_width = area.width() / columns as f32;
    painter.rect_filled(area, 2.0 * s, p.well);

    for col in 0..columns {
        if state.pattern.grid.is_beat(col) {
            let x = area.left() + col as f32 * column_width;
            painter.line_segment(
                [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
                p.silkscreen_stroke(s),
            );
        }
    }

    let playable = |note: &&Note| note.audible() && usize::from(note.start) < columns;
    let mut min_midi = i32::MAX;
    let mut max_midi = i32::MIN;
    for note in state.pattern.notes().filter(playable) {
        let midi = note.midi();
        min_midi = min_midi.min(midi);
        max_midi = max_midi.max(midi);
    }
    if min_midi <= max_midi {
        let rows = (max_midi - min_midi + 1) as f32;
        let usable = (area.height() - 4.0 * s).max(1.0);
        let row_height = (usable / rows).max(2.0);
        let used = row_height * rows;
        let bottom_pad = (area.height() - used).clamp(0.0, area.height());
        for note in state.pattern.notes().filter(playable) {
            let start = usize::from(note.start);
            let end = (start + usize::from(note.length.max(1))).min(columns);
            let left = area.left() + start as f32 * column_width;
            let right = if end >= columns {
                area.right()
            } else {
                area.left() + end as f32 * column_width
            };
            let y = area.bottom() - bottom_pad - (note.midi() - min_midi) as f32 * row_height;
            let rect = Rect::from_min_size(
                Pos2::new(left + 0.5 * s, y + 0.5 * s),
                eframe::egui::vec2(
                    (right - left - 1.0 * s).max(1.0),
                    (row_height - 1.0 * s).max(2.0),
                ),
            )
            .intersect(area);
            painter.rect_filled(
                rect,
                1.0 * s,
                if note.accent { p.led_accent } else { p.led_on },
            );
        }
    }

    if state.playing {
        let sounding = sounding_step(state.position, shared.is_reverse_active(), columns);
        let left = area.left() + sounding as f32 * column_width;
        let right = if sounding + 1 >= columns {
            area.right()
        } else {
            left + column_width
        };
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(right, area.bottom())),
            2.0 * s,
            drum_panel::playhead_fill(p),
        );
    }
    painter.rect_stroke(area, 2.0 * s, p.silkscreen_stroke(s), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, Pitch};
    use egui::{Pos2, Rect, vec2};

    fn area_at(s: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(948.0 * s, 410.0 * s))
    }

    #[test]
    fn roll_layout_fills_the_area_at_one_and_sixty_five_percent() {
        for s in [1.0_f32, 0.65] {
            let area = area_at(s);
            let r = layout(area, 16, s);
            assert_eq!(r.area, area);
            assert!(
                (r.row_height - r.grid.height() / VISIBLE_ROWS as f32).abs() < 0.01,
                "the rows divide the grid's height at {s}x"
            );
            assert!(
                r.row_height > 10.0,
                "a 24-row window at {s}x leaves {:.1} screen px per row, too small to read",
                r.row_height
            );
            assert!(area.contains_rect(r.gutter));
            assert!(area.contains_rect(r.grid));
            assert!(
                r.gutter.right() <= r.grid.left() + 0.01,
                "gutter and grid overlap"
            );
            assert!((r.grid.top() - area.top()).abs() < 0.01);
            assert!((r.grid.right() - area.right()).abs() < 0.01);
            assert!((r.grid.bottom() - area.bottom()).abs() < 0.01);
        }
    }

    #[test]
    fn cells_and_notes_sit_inside_the_grid_without_overlap() {
        let r = layout(area_at(1.0), 16, 1.0);
        for row in [0usize, 1, 12, VISIBLE_ROWS - 1] {
            for at in 0..16 {
                let cell = cell_rect(&r, at, 16, row);
                assert!(
                    r.grid.contains_rect(cell),
                    "cell ({at},{row}) escapes the grid"
                );
                assert!(cell.width() > 0.0 && cell.height() > 0.0);
                if at > 0 {
                    let left = cell_rect(&r, at - 1, 16, row);
                    assert!(
                        left.right() <= cell.left() + 0.01,
                        "columns overlap at ({at},{row})"
                    );
                }
            }
            if row > 0 {
                let below = cell_rect(&r, 0, 16, row - 1);
                let here = cell_rect(&r, 0, 16, row);
                assert!(
                    below.top() >= here.bottom() - 0.01,
                    "rows overlap at row {row}"
                );
            }
        }

        let mut pattern = Pattern::empty();
        pattern
            .add_note(Note::new(Pitch::C, 2, 127, false, 2, 4))
            .unwrap();
        pattern
            .add_note(Note::new(Pitch::E, 2, 127, false, 6, 2))
            .unwrap();
        let mut notes = pattern.notes();
        let first = note_rect(&r, notes.next().unwrap(), 16, DEFAULT_ROLL_LOW).unwrap();
        let second = note_rect(&r, notes.next().unwrap(), 16, DEFAULT_ROLL_LOW).unwrap();
        assert!(r.grid.contains_rect(first));
        assert!(r.grid.contains_rect(second));
        assert!(!first.intersects(second), "two notes overlap on the grid");
    }

    #[test]
    fn higher_midi_is_higher_on_screen() {
        let r = layout(area_at(1.0), 16, 1.0);
        let low = DEFAULT_ROLL_LOW;
        assert!(midi_of_row(low, 5) > midi_of_row(low, 2));
        assert_eq!(midi_of_row(low, 0), low);
        assert!(
            cell_rect(&r, 4, 16, 5).center().y < cell_rect(&r, 4, 16, 2).center().y,
            "a higher row sits higher on screen"
        );
        for row in 0..VISIBLE_ROWS {
            let midi = midi_of_row(low, row);
            assert_eq!(row_of_midi(low, midi), Some(row));
        }
        assert_eq!(row_of_midi(low, low - 1), None);
        assert_eq!(row_of_midi(low, low + VISIBLE_ROWS as i32), None);
    }

    #[test]
    fn a_note_outside_the_visible_window_has_no_rect() {
        let r = layout(area_at(1.0), 16, 1.0);
        let low = DEFAULT_ROLL_LOW;
        let too_low = Note::new(Pitch::C, 0, 127, false, 0, 1);
        assert!(note_rect(&r, &too_low, 16, low).is_none());
        let too_high = Note::new(Pitch::C, 3, 127, false, 0, 1);
        assert!(note_rect(&r, &too_high, 16, low).is_none());
        let inside = Note::new(Pitch::C, 2, 127, false, 0, 1);
        assert!(note_rect(&r, &inside, 16, low).is_some());
        let past_bar = Note::new(Pitch::C, 2, 127, false, 16, 1);
        assert!(
            note_rect(&r, &past_bar, 16, low).is_none(),
            "a held note past the bar has no column"
        );
    }

    #[test]
    fn hit_finds_a_note_and_its_right_edge_before_an_empty_cell() {
        let r = layout(area_at(1.0), 16, 1.0);
        let low = DEFAULT_ROLL_LOW;
        let mut pattern = Pattern::empty();
        let note = Note::new(Pitch::C, 2, 127, false, 2, 4);
        pattern.add_note(note).unwrap();

        let rect = note_rect(&r, &note, 16, low).unwrap();
        assert_eq!(
            hit(&r, &pattern, low, rect.center()),
            Some(Hit::Note {
                slot: 0,
                edge: false
            })
        );
        let edge = Pos2::new(rect.right() - 0.5, rect.center().y);
        assert_eq!(
            hit(&r, &pattern, low, edge),
            Some(Hit::Note {
                slot: 0,
                edge: true
            }),
            "the right edge belongs to the resize handle, not the body"
        );
        let empty = cell_rect(&r, 0, 16, 0);
        assert_eq!(
            hit(&r, &pattern, low, empty.center()),
            Some(Hit::Empty { at: 0, midi: low })
        );
        assert_eq!(
            hit(
                &r,
                &pattern,
                low,
                Pos2::new(r.grid.right() + 1.0, r.grid.center().y)
            ),
            None,
            "outside the grid is no hit"
        );
    }

    #[test]
    fn clamp_low_keeps_a_24_row_window_inside_the_playable_range() {
        assert_eq!(clamp_low(-100), 0);
        assert_eq!(clamp_low(DEFAULT_ROLL_LOW), DEFAULT_ROLL_LOW);
        assert_eq!(clamp_low(1_000), NOTE_HIGH + 1 - VISIBLE_ROWS as i32);
        for low in -10..=100 {
            let clamped = clamp_low(low);
            assert!(midi_of_row(clamped, 0) >= NOTE_LOW);
            assert!(midi_of_row(clamped, VISIBLE_ROWS - 1) <= NOTE_HIGH);
        }
    }
}
