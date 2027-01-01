//! The piano roll: whole-bar pitch grid for a `PolySampler`, its preview, and pure geometry/hit helpers.

use eframe::egui::{Align2, Key, Pos2, Rect, Shape, Stroke, StrokeKind, Ui};

use acid_core::pattern::{DEFAULT_VELOCITY, Grid, MAX_NOTES, Note, Pattern};
use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, step_midi};
use acid_core::sequencer::sounding_step;

use crate::device::DeviceKind;
use crate::midi::message::is_accent;
use crate::state::SharedState;

use super::{PanelState, clear, display, drum_panel, edit, stepper, theme, tips};

/// The pitch rows the scrolling roll shows at once: two octaves, enough at 0.65x that a row is still > 10 screen px
/// for the full-keyboard roll. A chopper's roll shows its slice rows instead, which can be as many as a 1/32 bar's 32.
pub const VISIBLE_ROWS: usize = 24;
/// The lowest visible MIDI note at launch: C1–B2, the window that shows the starter phrase.
pub const DEFAULT_ROLL_LOW: i32 = 24;

/// The pitch rows a roll face offers: the visible window and the pitches a note may be written on.
///
/// The scrolling roll shows a 24-row window over the whole keyboard; the CHOPPER's roll shows exactly its slice rows
/// (`Grid::steps_per_bar()` rows from MIDI `SLICE_BASE`) and writes no other pitch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RollRange {
    /// Lowest visible MIDI note.
    pub low: i32,
    /// How many pitch rows are visible.
    pub rows: usize,
    /// The inclusive MIDI notes this face writes, when it is not the whole keyboard; `None` on a scrolling roll.
    pub limits: Option<(i32, i32)>,
}

impl RollRange {
    /// The scrolling 24-row window with `low` at the bottom.
    pub fn full(low: i32) -> Self {
        Self {
            low: clamp_low(low),
            rows: VISIBLE_ROWS,
            limits: None,
        }
    }

    /// The CHOPPER's slice rows: exactly `n` rows from MIDI `SLICE_BASE`.
    pub fn slices(n: usize) -> Self {
        let rows = n.max(1);
        let low = i32::from(acid_core::chopper::SLICE_BASE);
        Self {
            low,
            rows,
            limits: Some((low, low + rows as i32 - 1)),
        }
    }

    /// Whether the wheel scrolls this window. The chopper's slice rows are fixed.
    pub fn scrolls(self) -> bool {
        self.limits.is_none()
    }

    /// Whether `midi` is a pitch this face will write.
    pub fn accepts(self, midi: i32) -> bool {
        match self.limits {
            Some((low, high)) => (low..=high).contains(&midi),
            None => (0..=127).contains(&midi),
        }
    }

    /// The pitch a drag or a move clamps `midi` onto: the slice rows on a chopper, the playable range on a scrolling
    /// roll.
    pub fn clamp_bounds(self) -> (i32, i32) {
        self.limits.unwrap_or((NOTE_LOW, NOTE_HIGH))
    }

    /// The pitch, clamped onto [`RollRange::clamp_bounds`].
    pub fn clamp(self, midi: i32) -> i32 {
        let (low, high) = self.clamp_bounds();
        midi.clamp(low, high)
    }
}

/// The pitch range a roll face of `kind` offers over a bar on `grid`, with the scrolling window at `low`.
///
/// Written out, so a new device kind says here whether its roll is the full keyboard or a bounded set of rows.
pub fn range(kind: DeviceKind, grid: Grid, low: i32) -> RollRange {
    match kind {
        DeviceKind::Chopper => RollRange::slices(grid.steps_per_bar()),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Drums
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => RollRange::full(low),
    }
}

/// The resize handle's width, as a fraction of a row's height: 6 design px of a 17 design px row.
const RESIZE_EDGE_OF_ROW: f32 = 6.0 / 17.0;
const NOTE_CORNER: f32 = 2.0;
const ROW_LABEL_SIZE: f32 = 8.5;
/// The compact `LEN` header above the pitch grid, in design pixels.
const HEADER_HEIGHT: f32 = 28.0;
const LENGTH_CAPTION_W: f32 = 26.0;
const LENGTH_KEY_W: f32 = 16.0;
const LENGTH_DISPLAY_W: f32 = 30.0;
const LENGTH_GAP: f32 = 3.0;
const LENGTH_MARGIN: f32 = 6.0;
/// The highlighted-note `NOTE LEN` field in the header's left space, in design pixels.
const NOTE_LEN_CAPTION_W: f32 = 54.0;
const NOTE_LEN_FIELD_W: f32 = 44.0;

/// Where the roll's gutter, grid and rows sit inside the area it is handed.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RollLayout {
    pub area: Rect,
    pub gutter: Rect,
    pub grid: Rect,
    pub row_height: f32,
    /// Pitch rows shown: `VISIBLE_ROWS` on the scrolling roll, the slice count on a chopper.
    pub rows: usize,
}

/// The roll's header row above the pitch grid.
pub fn header_rect(area: Rect, s: f32) -> Rect {
    let height = (HEADER_HEIGHT * s).min(area.height()).max(0.0);
    Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + height))
}

/// The rects of the compact `LEN` selector in the roll header: caption, up key, value well and down key.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LengthRects {
    pub caption: Rect,
    pub up: Rect,
    pub down: Rect,
    pub display: Rect,
}

/// Lay the `LEN` selector into the right end of the roll header.
pub fn length_rects(area: Rect, s: f32) -> LengthRects {
    let header = header_rect(area, s);
    let margin = (LENGTH_MARGIN * s).min(header.width() * 0.25).max(0.0);
    let gap = (LENGTH_GAP * s).max(0.0);
    let pad_y = (4.0 * s).min(header.height() * 0.5).max(0.0);
    let height = (header.height() - 2.0 * pad_y).max(1.0);
    let key_w = (LENGTH_KEY_W * s).min(height * 0.9).max(1.0);
    let display_w = (LENGTH_DISPLAY_W * s).max(1.0);
    let caption_w = (LENGTH_CAPTION_W * s).max(1.0);
    let total = caption_w + gap + key_w + gap + display_w + gap + key_w;
    let left = (header.right() - margin - total).max(header.left());
    let y = header.center().y - height * 0.5;
    let mut x = left;
    let caption = Rect::from_min_size(Pos2::new(x, y), eframe::egui::vec2(caption_w, height));
    x += caption_w + gap;
    let up = Rect::from_min_size(Pos2::new(x, y), eframe::egui::vec2(key_w, height));
    x += key_w + gap;
    let display = Rect::from_min_size(Pos2::new(x, y), eframe::egui::vec2(display_w, height));
    x += display_w + gap;
    let down = Rect::from_min_size(Pos2::new(x, y), eframe::egui::vec2(key_w, height));
    LengthRects {
        caption,
        up,
        down,
        display,
    }
}

/// The rects of the `NOTE LEN` field in the roll header: caption and editable numeric well.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NoteLenRects {
    pub caption: Rect,
    pub field: Rect,
}

/// Lay the `NOTE LEN` field into the left space of the roll header, clear of the right-side `LEN` selector.
pub fn note_len_rects(area: Rect, s: f32) -> NoteLenRects {
    let header = header_rect(area, s);
    let margin = (LENGTH_MARGIN * s).min(header.width() * 0.25).max(0.0);
    let gap = (LENGTH_GAP * s).max(0.0);
    let pad_y = (4.0 * s).min(header.height() * 0.5).max(0.0);
    let height = (header.height() - 2.0 * pad_y).max(1.0);
    let caption_w = (NOTE_LEN_CAPTION_W * s).max(1.0);
    let field_w = (NOTE_LEN_FIELD_W * s).max(1.0);
    let y = header.center().y - height * 0.5;
    let caption = Rect::from_min_size(
        Pos2::new(header.left() + margin, y),
        eframe::egui::vec2(caption_w, height),
    );
    let field = Rect::from_min_size(
        Pos2::new(caption.right() + gap, y),
        eframe::egui::vec2(field_w, height),
    );
    NoteLenRects { caption, field }
}

/// Parse a highlighted note's length in cells: decimal digits only, `1..=65535`.
pub fn parse_note_length(text: &str) -> Option<u16> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u16>().ok().filter(|length| *length > 0)
}

/// Whether a note's length carries it past the end of the bar.
pub fn note_continues_past_bar(note: &Note, columns: usize) -> bool {
    usize::from(note.start) + usize::from(note.length) > columns
}

/// Set one note's length through the roll's publish and undo path: one `Arc<Pattern>` publish, one undo entry, dirty and
/// `CLEAR` disarmed. A missing slot or an unchanged length writes nothing and adds no history.
pub fn set_note_length(
    panel: &mut PanelState,
    shared: &SharedState,
    slot: usize,
    length: u16,
) -> bool {
    let Some(note) = shared.pattern().notes.get(slot).and_then(|note| *note) else {
        return false;
    };
    let length = length.max(1);
    if note.length == length {
        return false;
    }
    let before = *shared.pattern();
    let updated = Note { length, ..note };
    shared.set_note(slot, Some(updated));
    panel.pattern = shared.pattern();
    panel.roll_selected = Some(slot);
    panel.selected = usize::from(note.start);
    panel.dirty = true;
    clear::disarm(panel);
    remember_edit(panel, before, shared);
    true
}

/// The allowed step lengths for a bar of `columns` grid cells: powers of two up to the bar, plus the bar length itself
/// when it is not already a power of two.
pub fn step_length_choices(columns: usize) -> ([u8; 7], usize) {
    let columns = columns.max(1);
    let mut values = [0u8; 7];
    let mut count = 0;
    for power in [1u8, 2, 4, 8, 16, 32] {
        if usize::from(power) <= columns {
            values[count] = power;
            count += 1;
        }
    }
    let bar = columns.min(usize::from(u8::MAX)) as u8;
    if (count == 0 || values[count - 1] != bar) && count < values.len() {
        values[count] = bar;
        count += 1;
    }
    (values, count)
}

/// Land `current` on the nearest allowed length for a bar of `columns` cells; zero and omitted values land on one.
pub fn clamp_step_length(current: u8, columns: usize) -> u8 {
    let (choices, count) = step_length_choices(columns);
    let target = i32::from(current);
    choices[..count]
        .iter()
        .copied()
        .min_by_key(|choice| (i32::from(*choice) - target).abs())
        .unwrap_or(1)
}

/// Split `area` into the header, pitch-label gutter and the whole-bar grid below it, for the full 24-row window.
pub fn layout(area: Rect, columns: usize, s: f32) -> RollLayout {
    layout_rows(area, columns, VISIBLE_ROWS, s)
}

/// Split `area` into the header, pitch-label gutter and the whole-bar grid below it, showing `rows` pitch rows.
pub fn layout_rows(area: Rect, columns: usize, rows: usize, s: f32) -> RollLayout {
    debug_assert!(columns > 0, "a bar always has at least one column");
    let rows = rows.max(1);
    let header = header_rect(area, s);
    let body = Rect::from_min_max(Pos2::new(area.left(), header.bottom()), area.max);
    let gutter_width = (52.0 * s).min(area.width() * 0.25).max(0.0);
    let gutter = Rect::from_min_max(
        body.min,
        Pos2::new(body.left() + gutter_width, body.bottom()),
    );
    let grid = Rect::from_min_max(Pos2::new(gutter.right(), body.top()), body.max);
    let row_height = (grid.height() / rows as f32).max(0.0);
    RollLayout {
        area,
        gutter,
        grid,
        row_height,
        rows,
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

/// The visible row a MIDI note falls on in a window of `rows` rows from `low`, or `None` when it is outside it.
pub fn row_of_midi_in(low: i32, rows: usize, midi: i32) -> Option<usize> {
    let offset = midi - low;
    (0..rows as i32)
        .contains(&offset)
        .then_some(offset as usize)
}

/// The visible row a MIDI note falls on, or `None` when it is outside the 24-row window.
pub fn row_of_midi(low: i32, midi: i32) -> Option<usize> {
    row_of_midi_in(low, VISIBLE_ROWS, midi)
}

/// The rect of one pitch row across the grid.
fn row_rect(r: &RollLayout, row: usize) -> Rect {
    let rows = r.rows.max(1);
    let row = row.min(rows - 1);
    let bottom = r.grid.bottom() - row as f32 * r.row_height;
    let top = if row + 1 == rows {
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

/// The rect of a note block, or `None` when its pitch is outside the visible rows or it starts past the bar.
pub fn note_rect(r: &RollLayout, note: &Note, columns: usize, low: i32) -> Option<Rect> {
    let columns = columns.max(1);
    let row = row_of_midi_in(low, r.rows.max(1), note.midi())?;
    let start = usize::from(note.start);
    if start >= columns {
        return None;
    }
    let end = usize::from(note.end()).min(columns);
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
///
/// `draw` routes note interactions through per-note widgets so a drag stays owned by its slot; it uses this only for
/// empty cells. The full answer is kept as the tested pure contract in `hit`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Hit {
    Empty { at: usize, midi: i32 },
    Note { slot: usize, edge: bool },
}

/// How wide the right-edge resize handle is for this roll's row height: one answer for hit-testing, drag start and paint.
fn resize_edge(r: &RollLayout) -> f32 {
    (r.row_height * RESIZE_EDGE_OF_ROW).max(1.0)
}

/// The visible row under `pos`, clamped to the visible window.
fn row_at(r: &RollLayout, pos: Pos2) -> usize {
    let rows = r.rows.max(1);
    if r.row_height > 0.0 {
        (((r.grid.bottom() - pos.y) / r.row_height).floor() as isize).clamp(0, rows as isize - 1)
            as usize
    } else {
        0
    }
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
            let edge = (rect.right() - pos.x) <= resize_edge(r);
            return Some(Hit::Note { slot, edge });
        }
    }
    let width = r.grid.width() / columns as f32;
    let at = if width > 0.0 {
        (((pos.x - r.grid.left()) / width).floor() as isize).clamp(0, columns as isize - 1) as usize
    } else {
        0
    };
    Some(Hit::Empty {
        at,
        midi: midi_of_row(low, row_at(r, pos)),
    })
}

/// Which gesture a note drag is doing: moving the body or resizing its right edge.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DragMode {
    Move,
    Resize,
}

/// A note drag in progress: the slot it owns, the original note, and where the press landed.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Drag {
    pub slot: usize,
    pub mode: DragMode,
    pub orig: Note,
    pub from: Pos2,
}

/// What a key does to the roll.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum KeyAction {
    SelectPrev,
    SelectNext,
    NoteUp,
    NoteDown,
    Toggle,
    Delete,
}

/// The roll's keyboard map: plain arrows walk/nudge, Enter toggles, Delete/Backspace removes. Shifted arrows are the
/// rack's (pattern/tempo shortcuts), so they are not claimed here.
pub fn edit_key(key: Key, shift: bool) -> Option<KeyAction> {
    match (key, shift) {
        (Key::ArrowLeft, false) => Some(KeyAction::SelectPrev),
        (Key::ArrowRight, false) => Some(KeyAction::SelectNext),
        (Key::ArrowUp, false) => Some(KeyAction::NoteUp),
        (Key::ArrowDown, false) => Some(KeyAction::NoteDown),
        (Key::Enter, _) => Some(KeyAction::Toggle),
        (Key::Delete | Key::Backspace, _) => Some(KeyAction::Delete),
        _ => None,
    }
}

/// A note moved by whole cells and semitones, clamped inside the bar and the given inclusive pitch limits.
pub fn settled_move(
    orig: Note,
    dx_cells: i32,
    dy_semitones: i32,
    columns: usize,
    limits: (i32, i32),
) -> Note {
    let columns = columns.max(1);
    let length = orig.length.max(1).min(columns as u16);
    let max_start = columns - usize::from(length);
    let start = (i32::from(orig.start) + dx_cells).clamp(0, max_start as i32) as u8;
    let midi = (orig.midi() + dy_semitones).clamp(limits.0, limits.1);
    let (pitch, octave_offset) = edit::from_midi_note(midi as u8);
    Note::new(
        pitch,
        octave_offset,
        orig.velocity,
        orig.accent,
        start,
        length,
    )
}

/// A note resized from its right edge, `1..=columns - start` cells long.
pub fn settled_resize(orig: Note, dx_cells: i32, columns: usize) -> Note {
    let columns = columns.max(1);
    let start = usize::from(orig.start).min(columns - 1);
    let max_length = (columns - start).max(1) as i32;
    let length = (i32::from(orig.length.max(1)) + dx_cells).clamp(1, max_length) as u16;
    Note {
        start: start as u8,
        length,
        ..orig
    }
}

/// Record the pattern as it was before one completed roll edit. A no-op edit leaves no undo entry.
pub fn remember_edit(panel: &mut PanelState, before: Pattern, shared: &SharedState) {
    if before != *shared.pattern() {
        panel.roll_undo.push(before);
    }
}

/// Undo the last edit of the current roll session: restore the pattern, keep the selection only if that note still
/// exists, clamp the selected column into the restored bar, mark the session dirty and disarm `CLEAR`.
pub fn undo(panel: &mut PanelState, shared: &SharedState) -> bool {
    let Some(previous) = panel.roll_undo.pop() else {
        return false;
    };
    shared.set_pattern(std::sync::Arc::new(previous));
    panel.pattern = shared.pattern();
    if let Some(slot) = panel.roll_selected
        && panel
            .pattern
            .notes
            .get(slot)
            .and_then(|note| *note)
            .is_none()
    {
        panel.roll_selected = None;
    }
    panel.selected = panel.selected.min(panel.pattern.len().saturating_sub(1));
    panel.dirty = true;
    clear::disarm(panel);
    true
}

/// One note waiting in a roll step chord.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct PendingNote {
    pub midi: u8,
    pub velocity: Option<u8>,
}

/// Which input owns a pending note and will release it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum StepSource {
    Midi(u8),
    Key(Key),
}

/// One pitch in a pending step-entry chord.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct StepEntryNote {
    pub note: PendingNote,
    pub held: bool,
    pub source: StepSource,
}

/// A held chord waiting for its last release before it is written to the roll.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepEntry {
    pub at: usize,
    pub notes: Vec<StepEntryNote>,
}

/// Add a pressed note to the pending roll chord, or re-arm it if it is already present.
pub fn step_press(panel: &mut PanelState, source: StepSource, midi: u8, velocity: Option<u8>) {
    if panel.roll_entry.is_none() {
        let at = panel.selected;
        panel.roll_entry = Some(StepEntry {
            at,
            notes: vec![StepEntryNote {
                note: PendingNote { midi, velocity },
                held: true,
                source,
            }],
        });
        return;
    }
    let entry = panel.roll_entry.as_mut().expect("checked above");
    if let Some(existing) = entry.notes.iter_mut().find(|note| note.source == source) {
        existing.held = true;
        return;
    }
    entry.notes.push(StepEntryNote {
        note: PendingNote { midi, velocity },
        held: true,
        source,
    });
}

/// Mark the matching pending note released; other notes in the chord stay held.
pub fn step_release(panel: &mut PanelState, source: StepSource) {
    if let Some(entry) = panel.roll_entry.as_mut()
        && let Some(note) = entry.notes.iter_mut().find(|note| note.source == source)
    {
        note.held = false;
    }
}

/// Throw the pending chord away without writing anything.
pub fn cancel_step_entry(panel: &mut PanelState) {
    panel.roll_entry = None;
}

/// Write the pending chord once its last note has been released, then walk once if step mode is on.
pub fn commit_step_entry(panel: &mut PanelState, shared: &SharedState) {
    let Some(entry) = panel.roll_entry.as_ref() else {
        return;
    };
    if entry.notes.iter().any(|note| note.held) {
        return;
    }
    let entry = panel.roll_entry.take().expect("checked above");
    let notes: Vec<PendingNote> = entry.notes.iter().map(|note| note.note).collect();
    let length = panel.roll_step_length;
    if place_step_chord(panel, shared, entry.at, &notes, length).is_some() && panel.step_mode {
        let count = panel.pattern.len();
        super::selection::walk(panel, count);
    }
}

/// Write a played chord into the roll at `at`: merge existing pitches keeping their length (and their velocity/accent
/// for computer-key entries), add new ones with `length` clamped to the bar, publish one pattern and record one undo
/// entry. Other notes in the column stay untouched.
pub fn place_step_chord(
    panel: &mut PanelState,
    shared: &SharedState,
    at: usize,
    notes: &[PendingNote],
    length: u8,
) -> Option<usize> {
    let pattern = shared.pattern();
    let columns = pattern.len().max(1);
    if notes.is_empty() || at >= columns {
        return None;
    }
    let range = range(panel.showing_kind(), pattern.grid, panel.roll_low);
    let before = *pattern;
    let mut next = before;
    let mut last_slot = None;
    let mut last_midi = None;
    let mut overflow = false;
    let mut refused = false;
    for pending in notes {
        let raw = i32::from(pending.midi);
        if !range.accepts(raw) {
            refused = true;
            continue;
        }
        let midi = range.clamp(raw) as u8;
        let (pitch, octave) = edit::from_midi_note(midi);
        let existing = next.notes.iter().enumerate().find_map(|(slot, slot_note)| {
            let note = (*slot_note)?;
            (usize::from(note.start) == at && note.midi() == i32::from(midi))
                .then_some((slot, note))
        });
        let slot = match existing {
            Some((slot, old)) => {
                let updated = Note::new(
                    pitch,
                    octave,
                    pending.velocity.unwrap_or(old.velocity),
                    pending.velocity.map(is_accent).unwrap_or(old.accent),
                    at as u8,
                    old.length,
                );
                next.set_note(slot, Some(updated));
                slot
            }
            None => {
                let available = columns - at;
                let clamped = usize::from(length.max(1)).min(available).max(1) as u16;
                let note = Note::new(
                    pitch,
                    octave,
                    pending.velocity.unwrap_or(DEFAULT_VELOCITY),
                    pending.velocity.is_some_and(is_accent),
                    at as u8,
                    clamped,
                );
                match next.add_note(note) {
                    Some(slot) => slot,
                    None => {
                        overflow = true;
                        break;
                    }
                }
            }
        };
        last_slot = Some(slot);
        last_midi = Some(midi);
    }
    if let Some(slot) = last_slot {
        shared.set_pattern(std::sync::Arc::new(next));
        panel.pattern = shared.pattern();
        panel.roll_selected = Some(slot);
        if let Some(midi) = last_midi {
            let (pitch, octave) = edit::from_midi_note(midi);
            panel.last_pitch = pitch;
            panel.last_octave = octave;
        }
        panel.dirty = true;
        clear::disarm(panel);
        remember_edit(panel, before, shared);
    }
    if overflow {
        panel.notify("the roll is full: the chord stopped at the note limit");
    }
    if refused {
        panel.notify("the CHOPPER's roll offers only its slice notes");
    }
    last_slot
}

/// Apply one roll key action to the panel and pattern.
pub fn apply_key(action: KeyAction, panel: &mut PanelState, shared: &SharedState) {
    let pattern = shared.pattern();
    let before = *pattern;
    let columns = pattern.len().max(1);
    let range = range(panel.showing_kind(), pattern.grid, panel.roll_low);
    let index = panel.selected.min(columns - 1);
    let selected = panel
        .roll_selected
        .filter(|slot| pattern.notes.get(*slot).and_then(|note| *note).is_some());
    match action {
        KeyAction::SelectPrev => {
            panel.selected = super::selection::move_selection(index, -1, columns);
        }
        KeyAction::SelectNext => {
            panel.selected = super::selection::move_selection(index, 1, columns);
        }
        KeyAction::NoteUp | KeyAction::NoteDown => {
            let semitones: i8 = if matches!(action, KeyAction::NoteUp) {
                1
            } else {
                -1
            };
            if let Some(slot) = selected {
                let note = pattern.notes[slot].expect("filtered to a live note");
                let moved = note.transposed(semitones);
                // A bounded roll (the CHOPPER's slices) stops at the edge of its rows; the full keyboard keeps its
                // existing habit of walking an out-of-range note rather than clamping it back.
                let updated = if range.scrolls() || range.accepts(moved.midi()) {
                    moved
                } else {
                    note
                };
                if updated != note {
                    shared.set_note(slot, Some(updated));
                    panel.pattern = shared.pattern();
                    panel.last_pitch = updated.pitch;
                    panel.last_octave = updated.octave_offset;
                    panel.dirty = true;
                    clear::disarm(panel);
                }
            } else {
                let (pitch, octave) =
                    edit::transpose(panel.last_pitch, panel.last_octave, semitones);
                if range.scrolls() || range.accepts(step_midi(pitch, octave)) {
                    panel.last_pitch = pitch;
                    panel.last_octave = octave;
                }
            }
        }
        KeyAction::Toggle => {
            let midi = step_midi(panel.last_pitch, panel.last_octave);
            let existing = pattern.notes.iter().position(|slot| {
                slot.is_some_and(|note| usize::from(note.start) == index && note.midi() == midi)
            });
            if let Some(slot) = existing {
                shared.remove_note(slot);
                if panel.roll_selected == Some(slot) {
                    panel.roll_selected = None;
                }
            } else {
                let midi = midi.clamp(NOTE_LOW, NOTE_HIGH) as u8;
                place_step_chord(
                    panel,
                    shared,
                    index,
                    &[PendingNote {
                        midi,
                        velocity: None,
                    }],
                    1,
                );
                return;
            }
            panel.pattern = shared.pattern();
            panel.dirty = true;
            clear::disarm(panel);
        }
        KeyAction::Delete => {
            if let Some(slot) = selected {
                shared.remove_note(slot);
                if panel.roll_selected == Some(slot) {
                    panel.roll_selected = None;
                }
                panel.pattern = shared.pattern();
                panel.dirty = true;
                clear::disarm(panel);
            }
        }
    }
    remember_edit(panel, before, shared);
}

fn pointer_position(ui: &Ui) -> Option<Pos2> {
    ui.input(|input| {
        input
            .pointer
            .interact_pos()
            .or_else(|| input.pointer.hover_pos())
    })
}

fn apply_drag(
    drag: Drag,
    r: &RollLayout,
    columns: usize,
    limits: (i32, i32),
    panel: &mut PanelState,
    shared: &SharedState,
    pos: Pos2,
) {
    let Some(current) = shared.pattern().notes.get(drag.slot).and_then(|note| *note) else {
        return;
    };
    let column_width = (r.grid.width() / columns.max(1) as f32).max(1.0);
    let dx_cells = ((pos.x - drag.from.x) / column_width).round() as i32;
    let dy_semitones = (-(pos.y - drag.from.y) / r.row_height.max(1.0)).round() as i32;
    let updated = match drag.mode {
        DragMode::Move => settled_move(drag.orig, dx_cells, dy_semitones, columns, limits),
        DragMode::Resize => settled_resize(drag.orig, dx_cells, columns),
    };
    if updated != current {
        shared.set_note(drag.slot, Some(updated));
        panel.pattern = shared.pattern();
        panel.roll_selected = Some(drag.slot);
        if matches!(drag.mode, DragMode::Move) {
            panel.selected = usize::from(updated.start);
        }
        panel.dirty = true;
        clear::disarm(panel);
    }
}

/// Whether `midi` is a piano keyboard's black key: C#, D#, F#, G#, A#. The full-keyboard roll dims their rows and the
/// piano-roll tests need the same answer as the panel.
pub fn is_black_key(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

fn length_value_text(cells: u8) -> String {
    if cells == 1 {
        "1 cell".to_string()
    } else {
        format!("{cells} cells")
    }
}

/// The compact `LEN` header and selector: caption, shape-drawn up/down keys and a recessed value well.
fn draw_length_header(
    ui: &mut Ui,
    state: &mut PanelState,
    area: Rect,
    s: f32,
    p: &theme::Palette,
    columns: usize,
) {
    state.roll_step_length = clamp_step_length(state.roll_step_length, columns);
    let header = header_rect(area, s);
    let rects = length_rects(area, s);
    let (choices, count) = step_length_choices(columns);
    let current = usize::from(state.roll_step_length);
    let index = choices[..count]
        .iter()
        .position(|choice| usize::from(*choice) == current)
        .unwrap_or(0);
    let up = ui.interact(
        rects.up,
        ui.scope_id().with("roll-len-up"),
        eframe::egui::Sense::click(),
    );
    let down = ui.interact(
        rects.down,
        ui.scope_id().with("roll-len-down"),
        eframe::egui::Sense::click(),
    );
    let display_response = ui.interact(
        rects.display,
        ui.scope_id().with("roll-len-display"),
        eframe::egui::Sense::hover(),
    );
    let caption_response = ui.interact(
        rects.caption,
        ui.scope_id().with("roll-len-caption"),
        eframe::egui::Sense::hover(),
    );
    let help = state.help();
    let shown = length_value_text(state.roll_step_length);
    for response in [&up, &down, &display_response, &caption_response] {
        tips::hover_value(response, help, tips::Control::RollLength, || shown.clone());
    }
    if up.clicked() || down.clicked() {
        let delta = if up.clicked() { 1 } else { -1 };
        let next = stepper::stepped(index, delta, count);
        state.roll_step_length = choices[next];
    }
    if up.hovered() || down.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    painter.rect_filled(header, 0.0, p.well);
    painter.text(
        rects.caption.center(),
        Align2::CENTER_CENTER,
        "LEN",
        theme::legend(ROW_LABEL_SIZE * s),
        p.silkscreen,
    );
    for (response, rect, is_up) in [(&up, rects.up, true), (&down, rects.down, false)] {
        let key_scale = super::transport::key_scale(rect);
        theme::key_face(painter, rect, key_scale, false, p);
        stepper::paint_arrow(painter, rect, is_up, p.silkscreen);
        if response.hovered() {
            theme::key_ring(painter, rect, key_scale, false, p);
        }
    }
    display::paint_display(
        painter,
        rects.display,
        &format!("{:02}", state.roll_step_length),
        "",
        s,
        p,
    );
}

/// The roll header's `NOTE LEN` field for the highlighted note: restored from the note while unfocused, committed on Enter
/// or focus loss, and refused with the panel's notice when the text is not a length in cells.
fn draw_note_len_field(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let Some(slot) = state.roll_selected else {
        state.roll_len_editing = false;
        state.roll_len_text.clear();
        return;
    };
    let Some(note) = state.pattern.notes.get(slot).and_then(|note| *note) else {
        state.roll_len_editing = false;
        state.roll_len_text.clear();
        return;
    };
    if !state.roll_len_editing {
        state.roll_len_text = note.length.to_string();
    }
    let rects = note_len_rects(area, s);
    {
        let painter = ui.painter();
        painter.text(
            rects.caption.center(),
            Align2::CENTER_CENTER,
            "NOTE LEN",
            theme::legend(ROW_LABEL_SIZE * s),
            p.silkscreen_dim,
        );
        painter.rect_filled(rects.field, 3.0 * s, p.well);
        painter.rect_stroke(
            rects.field,
            3.0 * s,
            p.silkscreen_stroke(s),
            StrokeKind::Inside,
        );
    }
    let caption_response = ui.interact(
        rects.caption,
        ui.scope_id().with("roll-note-len-caption"),
        eframe::egui::Sense::hover(),
    );
    let help = state.help();
    tips::hover(&caption_response, help, tips::Control::RollNoteLength);
    let field_id = ui.scope_id().with("roll-note-len");
    let field = ui.put(
        rects.field,
        egui::TextEdit::singleline(&mut state.roll_len_text)
            .id(field_id)
            .frame(egui::Frame::NONE)
            .text_color(p.text)
            .align(Align2::LEFT_CENTER)
            .font(theme::legend(ROW_LABEL_SIZE * s))
            .margin(egui::Margin::symmetric(4, 1))
            .desired_width(rects.field.width()),
    );
    tips::hover(&field, help, tips::Control::RollNoteLength);
    if field.has_focus() && !state.roll_len_editing {
        state.roll_len_editing = true;
    }
    let enter = ui.input(|input| input.key_pressed(Key::Enter));
    let commit = (field.has_focus() && enter) || field.lost_focus();
    if commit && state.roll_len_editing {
        state.roll_len_editing = false;
        let text = std::mem::take(&mut state.roll_len_text);
        match parse_note_length(&text) {
            Some(length) => {
                set_note_length(state, shared, slot, length);
            }
            None => {
                state.notify("that is not a note length in cells");
            }
        }
        let current = shared
            .pattern()
            .notes
            .get(slot)
            .and_then(|note| *note)
            .map_or(note.length, |note| note.length);
        state.roll_len_text = current.to_string();
    }
}

/// Draw the egui-shape continuation marker at the bar's right edge for a note that runs past the bar: a small
/// right-pointing triangle inside the note block, no font glyph.
fn draw_continuation_marker(
    painter: &eframe::egui::Painter,
    rect: Rect,
    p: &theme::Palette,
    s: f32,
) {
    let width = (rect.height() * 0.45)
        .clamp(3.0 * s, 8.0 * s)
        .min(rect.width());
    let half = (rect.height() * 0.28).max(1.0 * s);
    let tip = Pos2::new(rect.right() - 1.5 * s, rect.center().y);
    let base = (tip.x - width).max(rect.left());
    painter.add(Shape::convex_polygon(
        vec![
            tip,
            Pos2::new(base, tip.y - half),
            Pos2::new(base, tip.y + half),
        ],
        p.white_key,
        Stroke::NONE,
    ));
}

/// Draw the roll into `area`: header, gutter labels, black/white row shading, beat columns, notes, selection and playhead.
pub fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let learning = super::learn::active(state.learn);
    if learning {
        state.roll_drag = None;
        state.roll_drag_before = None;
    }
    let columns = state.pattern.len().max(1);
    let range = range(state.showing_kind(), state.pattern.grid, state.roll_low);
    let mut low = range.low;
    if range.scrolls() {
        state.roll_low = low;
    }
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
    let r = layout_rows(area, columns, range.rows, s);
    draw_length_header(ui, state, area, s, p, columns);
    draw_note_len_field(ui, state, shared, area, s, p);
    let grid_response = ui.interact(
        r.grid,
        ui.scope_id().with(("roll-grid",)),
        eframe::egui::Sense::click_and_drag(),
    );
    let gutter_response = ui.interact(
        r.gutter,
        ui.scope_id().with(("roll-gutter",)),
        eframe::egui::Sense::click_and_drag(),
    );
    if gutter_response.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    // A label in the gutter auditions its pitch while held; the grid is untouched, so no note is written by a preview.
    if gutter_response.is_pointer_button_down_on()
        && let Some(pos) = ui.input(|input| input.pointer.interact_pos())
        && r.gutter.contains(pos)
    {
        let midi = midi_of_row(low, row_at(&r, pos)).clamp(0, 127) as u8;
        if state.roll_preview != Some(midi) {
            state.play_preview_midi(shared, midi);
            state.roll_preview = Some(midi);
        }
    } else if state.roll_preview.take().is_some() {
        state.release_preview(shared);
    }
    let over = ui
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|at| r.grid.contains(at));
    if range.scrolls() && (grid_response.hovered() || over) {
        let scrolled = ui.input(|input| input.smooth_scroll_delta.y);
        if scrolled != 0.0 {
            let rows = (scrolled / r.row_height.max(1.0)).round() as i32;
            let rows = if rows == 0 {
                scrolled.signum() as i32
            } else {
                rows
            };
            state.roll_low = clamp_low(state.roll_low + rows);
            low = state.roll_low;
        }
    }

    // An in-progress drag is applied from the pointer before the frame's hit-testing, so a note that moves out of its
    // original rect keeps its gesture until the button comes up.
    if let Some(drag) = state.roll_drag.take() {
        let pos = pointer_position(ui).unwrap_or(drag.from);
        apply_drag(drag, &r, columns, range.clamp_bounds(), state, shared, pos);
        if ui.input(|input| input.pointer.primary_down()) {
            state.roll_drag = Some(drag);
        } else if let Some(before) = state.roll_drag_before.take() {
            remember_edit(state, before, shared);
        }
    }

    let snapshot = *state.pattern;
    let mut handled_note = false;
    let edge_of_row = resize_edge(&r);
    for slot in 0..MAX_NOTES {
        let Some(note) = snapshot.notes[slot] else {
            continue;
        };
        let Some(rect) = note_rect(&r, &note, columns, low) else {
            continue;
        };
        let response = ui.interact(
            rect,
            ui.scope_id().with(("roll-note", slot)),
            eframe::egui::Sense::click_and_drag(),
        );
        if learning {
            continue;
        }
        if response.drag_started() {
            handled_note = true;
            let origin = ui
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
                .unwrap_or(rect.center());
            let mode = if rect.right() - origin.x <= edge_of_row {
                DragMode::Resize
            } else {
                DragMode::Move
            };
            let drag = Drag {
                slot,
                mode,
                orig: note,
                from: origin,
            };
            state.roll_drag_before = Some(*state.pattern);
            state.roll_drag = Some(drag);
            state.roll_selected = Some(slot);
            state.selected = usize::from(note.start);
            if let Some(pos) = pointer_position(ui) {
                apply_drag(drag, &r, columns, range.clamp_bounds(), state, shared, pos);
            }
            continue;
        }
        if response.double_clicked() {
            handled_note = true;
            let before = *state.pattern;
            shared.remove_note(slot);
            if state.roll_selected == Some(slot) {
                state.roll_selected = None;
            }
            state.roll_drag = None;
            state.roll_drag_before = None;
            state.pattern = shared.pattern();
            state.dirty = true;
            clear::disarm(state);
            remember_edit(state, before, shared);
            continue;
        }
        if response.clicked() {
            handled_note = true;
            let shift = ui.input(|input| input.modifiers.shift);
            if shift {
                let before = *state.pattern;
                let toggled = Note {
                    accent: !note.accent,
                    ..note
                };
                shared.set_note(slot, Some(toggled));
                state.pattern = shared.pattern();
                state.dirty = true;
                clear::disarm(state);
                remember_edit(state, before, shared);
            }
            state.roll_selected = Some(slot);
            state.selected = usize::from(note.start);
        }
    }
    if state.roll_drag.is_some() && !ui.input(|input| input.pointer.primary_down()) {
        state.roll_drag = None;
        if let Some(before) = state.roll_drag_before.take() {
            remember_edit(state, before, shared);
        }
    }
    if !handled_note
        && grid_response.clicked()
        && !learning
        && let Some(pos) = grid_response.interact_pointer_pos()
        && let Some(Hit::Empty { at, midi }) = hit(&r, &state.pattern, low, pos)
    {
        let midi = midi.clamp(NOTE_LOW, NOTE_HIGH) as u8;
        if place_step_chord(
            state,
            shared,
            at,
            &[PendingNote {
                midi,
                velocity: None,
            }],
            1,
        )
        .is_some()
        {
            state.selected = at;
        }
    }

    let painter = ui.painter();
    painter.rect_filled(r.gutter, 0.0, p.well);
    let song_key = shared.song_key();
    for row in 0..r.rows {
        let midi = midi_of_row(low, row);
        let row_box = row_rect(&r, row);
        // A chopper's rows are slices, not piano keys: no black keys, and the label is the slice number.
        let black = range.limits.is_none() && is_black_key(midi);
        let in_key = range.limits.is_none() && song_key.is_some_and(|key| key.contains(midi));
        let shade = if black { p.well } else { p.panel_raised };
        painter.rect_filled(row_box, 0.0, shade);
        let gutter_row = Rect::from_min_max(
            Pos2::new(r.gutter.left(), row_box.top()),
            Pos2::new(r.gutter.right(), row_box.bottom()),
        );
        painter.rect_filled(gutter_row, 0.0, shade);
        if in_key {
            let marker = Rect::from_min_max(
                Pos2::new(gutter_row.left() + 2.0 * s, gutter_row.top() + 1.0 * s),
                Pos2::new(
                    gutter_row.left() + 4.0 * s,
                    (gutter_row.bottom() - 1.0 * s).max(gutter_row.top() + 1.0 * s),
                ),
            );
            painter.rect_filled(marker, 0.0, p.led_accent);
        }
        let label = if range.limits.is_some() {
            (row + 1).to_string()
        } else {
            let (pitch, octave) = edit::from_midi_note(midi.clamp(0, 127) as u8);
            edit::pitch_name(pitch, octave).to_string()
        };
        painter.text(
            Pos2::new(r.gutter.right() - 3.0 * s, row_box.center().y),
            Align2::RIGHT_CENTER,
            label,
            theme::legend(ROW_LABEL_SIZE * s),
            if in_key {
                p.led_accent
            } else if black {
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
        let Some(rect) = note_rect(&r, note, columns, low) else {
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
            let edge = resize_edge(&r);
            let handle =
                Rect::from_min_max(Pos2::new(inner.right() - edge, inner.top()), inner.max);
            painter.rect_filled(handle, NOTE_CORNER * s, p.white_key);
        }
        if note_continues_past_bar(note, columns) && usize::from(note.start) < columns {
            draw_continuation_marker(painter, inner, p, s);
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
            let end = usize::from(note.end()).min(columns);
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
            let header = header_rect(area, s);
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
            assert!((r.grid.top() - header.bottom()).abs() < 0.01);
            assert!((r.gutter.top() - header.bottom()).abs() < 0.01);
            assert!((header.top() - area.top()).abs() < 0.01);
            assert!((r.grid.right() - area.right()).abs() < 0.01);
            assert!((r.grid.bottom() - area.bottom()).abs() < 0.01);
        }
    }

    #[test]
    fn header_and_length_selector_stay_above_the_grid_at_every_scale() {
        for s in [0.65_f32, 1.0, 1.6] {
            let area = area_at(s);
            let header = header_rect(area, s);
            let r = layout(area, 16, s);
            let selector = length_rects(area, s);
            assert!(area.contains_rect(header));
            assert!((header.height() - HEADER_HEIGHT * s).abs() < 0.01);
            assert!((r.grid.top() - header.bottom()).abs() < 0.01);
            assert!(
                (r.grid.height() - (area.height() - header.height())).abs() < 0.01,
                "the grid takes the area below the header"
            );
            for rect in [
                selector.caption,
                selector.up,
                selector.down,
                selector.display,
            ] {
                assert!(
                    header.contains_rect(rect),
                    "a selector rect escapes the header at {s}x: {rect:?} in {header:?}"
                );
            }
            assert!(
                selector.caption.left() > header.center().x,
                "the LEN selector sits at the header's right at {s}x"
            );
            assert!(selector.up.right() <= selector.display.left() + 0.01);
            assert!(selector.display.right() <= selector.down.left() + 0.01);
            let mut total = 0.0;
            for row in 0..VISIBLE_ROWS {
                let rect = row_rect(&r, row);
                assert!((rect.height() - r.row_height).abs() < 0.05);
                total += rect.height();
            }
            assert!(
                (total - r.grid.height()).abs() < 0.05,
                "the 24 rows partition the remaining grid height at {s}x"
            );
        }
    }

    #[test]
    fn length_choices_cover_powers_of_two_and_the_bar() {
        for (columns, expected) in [
            (16usize, vec![1u8, 2, 4, 8, 16]),
            (12, vec![1, 2, 4, 8, 12]),
            (32, vec![1, 2, 4, 8, 16, 32]),
        ] {
            let (choices, count) = step_length_choices(columns);
            assert_eq!(&choices[..count], expected.as_slice(), "{columns} steps");
        }
        assert_eq!(clamp_step_length(0, 16), 1, "zero lands on one");
        assert_eq!(clamp_step_length(1, 16), 1);
        assert_eq!(clamp_step_length(3, 16), 2, "nearest allowed");
        assert_eq!(clamp_step_length(5, 12), 4);
        assert_eq!(clamp_step_length(7, 12), 8);
        assert_eq!(
            clamp_step_length(16, 12),
            12,
            "a grid change clamps onto the bar's own length"
        );
        assert_eq!(clamp_step_length(32, 12), 12);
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

    #[test]
    fn a_slice_range_shows_and_accepts_only_its_rows_from_midi_36() {
        let slice_range = RollRange::slices(12);
        assert_eq!((slice_range.low, slice_range.rows), (36, 12));
        assert!(
            !slice_range.scrolls(),
            "a chopper's slice rows do not scroll"
        );
        assert!(slice_range.accepts(36));
        assert!(slice_range.accepts(47));
        assert!(!slice_range.accepts(35));
        assert!(!slice_range.accepts(48));
        assert_eq!(slice_range.clamp(10), 36);
        assert_eq!(slice_range.clamp(100), 47);

        // The full roll keeps its 24-row window over the whole keyboard and still scrolls.
        let full = RollRange::full(DEFAULT_ROLL_LOW);
        assert_eq!((full.low, full.rows), (DEFAULT_ROLL_LOW, VISIBLE_ROWS));
        assert!(full.scrolls());
        assert_eq!(full.clamp_bounds(), (NOTE_LOW, NOTE_HIGH));

        // Only the chopper's roll is bounded; every other face keeps the full range.
        assert_eq!(
            range(DeviceKind::Chopper, Grid::EighthTriplet, DEFAULT_ROLL_LOW),
            RollRange::slices(12)
        );
        for kind in [
            DeviceKind::Acid,
            DeviceKind::Sampler,
            DeviceKind::PolySampler,
            DeviceKind::Drums,
            DeviceKind::Fm,
            DeviceKind::Junior,
            DeviceKind::Texzy,
            DeviceKind::Ceazy,
            DeviceKind::RePlayer,
        ] {
            assert_eq!(
                range(kind, Grid::Sixteenth, DEFAULT_ROLL_LOW),
                RollRange::full(DEFAULT_ROLL_LOW),
                "{kind:?} keeps the full keyboard"
            );
        }

        // A 12-row layout holds the 12 slices from MIDI 36 and nothing above or below.
        let r = layout_rows(area_at(1.0), 16, slice_range.rows, 1.0);
        assert_eq!(r.rows, 12);
        let (low_pitch, low_octave) = edit::from_midi_note(36);
        let bottom = Note::new(low_pitch, low_octave, 100, false, 0, 1);
        let (high_pitch, high_octave) = edit::from_midi_note(47);
        let top = Note::new(high_pitch, high_octave, 100, false, 0, 1);
        assert!(note_rect(&r, &bottom, 16, slice_range.low).is_some());
        assert!(note_rect(&r, &top, 16, slice_range.low).is_some());
        let (below_pitch, below_octave) = edit::from_midi_note(35);
        let below = Note::new(below_pitch, below_octave, 100, false, 0, 1);
        let (above_pitch, above_octave) = edit::from_midi_note(48);
        let above = Note::new(above_pitch, above_octave, 100, false, 0, 1);
        assert!(note_rect(&r, &below, 16, slice_range.low).is_none());
        assert!(note_rect(&r, &above, 16, slice_range.low).is_none());
        assert_eq!(
            hit(
                &r,
                &Pattern::empty(),
                slice_range.low,
                cell_rect(&r, 0, 16, 11).center()
            ),
            Some(Hit::Empty { at: 0, midi: 47 }),
            "the top row of the slice roll is MIDI 47"
        );
    }

    #[test]
    fn settled_move_clamps_start_length_and_pitch() {
        let orig = Note::new(Pitch::C, 2, 100, true, 14, 2);
        let moved = settled_move(orig, 10, 0, 16, (NOTE_LOW, NOTE_HIGH));
        assert_eq!(
            (moved.start, moved.length),
            (14, 2),
            "start stays in the bar"
        );
        assert_eq!(moved.midi(), orig.midi());
        assert_eq!((moved.velocity, moved.accent), (100, true));

        let left = settled_move(orig, -100, 0, 16, (NOTE_LOW, NOTE_HIGH));
        assert_eq!(left.start, 0);

        let up = settled_move(orig, 0, 100, 16, (NOTE_LOW, NOTE_HIGH));
        assert_eq!(up.midi(), NOTE_HIGH, "pitch clamps to the top of the range");
        assert!(up.audible());
        let down = settled_move(orig, 0, -100, 16, (NOTE_LOW, NOTE_HIGH));
        assert_eq!(down.midi(), NOTE_LOW, "pitch clamps to the bottom");
        assert!(down.audible());

        let long = Note::new(Pitch::C, 2, 127, false, 0, 32);
        let on_narrow = settled_move(long, 0, 0, 12, (NOTE_LOW, NOTE_HIGH));
        assert!(
            usize::from(on_narrow.start) + usize::from(on_narrow.length) <= 12,
            "a note moved onto a narrower bar stays inside it"
        );
    }

    #[test]
    fn parse_note_length_accepts_decimal_cells_and_rejects_bad_text() {
        assert_eq!(parse_note_length("1"), Some(1));
        assert_eq!(parse_note_length("40"), Some(40));
        assert_eq!(parse_note_length("65535"), Some(65535));
        assert_eq!(parse_note_length("  40  "), Some(40));
        for bad in ["0", "-1", "abc", "65536", "", "  ", "1.5", "+4"] {
            assert_eq!(parse_note_length(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn note_continues_past_bar_checks_end_against_the_columns() {
        let note = |start, length| Note::new(Pitch::C, 2, 127, false, start, length);
        assert!(!note_continues_past_bar(&note(14, 2), 16));
        assert!(note_continues_past_bar(&note(14, 4), 16));
        assert!(!note_continues_past_bar(&note(8, 8), 16));
        assert!(note_continues_past_bar(&note(0, 32), 16));
    }

    #[test]
    fn note_len_field_is_placed_in_the_header() {
        for s in [0.65_f32, 1.0, 1.6] {
            let area = area_at(s);
            let header = header_rect(area, s);
            let rects = note_len_rects(area, s);
            let selector = length_rects(area, s);
            for rect in [rects.caption, rects.field] {
                assert!(
                    header.contains_rect(rect),
                    "a NOTE LEN rect escapes the header at {s}x: {rect:?} in {header:?}"
                );
            }
            assert!(rects.caption.right() <= rects.field.left() + 0.01);
            assert!(!rects.caption.intersects(selector.caption));
            assert!(!rects.field.intersects(selector.caption));
            assert!(
                rects.field.right() <= selector.caption.left() + 0.01,
                "NOTE LEN overlaps the LEN selector at {s}x"
            );
        }
    }

    #[test]
    fn settled_resize_still_clamps_inside_the_bar_and_set_note_length_reaches_past_it() {
        let shared = SharedState::new();
        let mut pattern = Pattern::empty();
        pattern
            .add_note(Note::new(Pitch::C, 2, 127, false, 2, 2))
            .unwrap();
        shared.set_pattern(std::sync::Arc::new(pattern));
        let mut panel = PanelState::default();
        assert!(set_note_length(&mut panel, &shared, 0, 40));
        let long = shared.pattern().notes[0].unwrap();
        assert_eq!(long.length, 40);
        assert!(note_continues_past_bar(&long, 16));
        assert_eq!(panel.roll_undo.len(), 1, "one undo entry");
        assert!(panel.dirty);
        assert!(
            !set_note_length(&mut panel, &shared, 0, 40),
            "setting the same length is a no-op"
        );
        assert_eq!(panel.roll_undo.len(), 1);
        assert!(
            !set_note_length(&mut panel, &shared, 9, 3),
            "a missing slot is a no-op"
        );
        let resized = settled_resize(long, 100, 16);
        assert_eq!(
            resized.length, 14,
            "the right-edge drag still clamps inside the bar"
        );
        let moved = settled_move(long, 0, 0, 16, (NOTE_LOW, NOTE_HIGH));
        assert!(usize::from(moved.start) + usize::from(moved.length) <= 16);
    }

    #[test]
    fn settled_resize_clamps_length_to_the_cells_left() {
        let orig = Note::new(Pitch::C, 2, 127, false, 10, 2);
        let longer = settled_resize(orig, 3, 16);
        assert_eq!((longer.start, longer.length), (10, 5));
        let capped = settled_resize(orig, 100, 16);
        assert_eq!(capped.length, 6, "the bar leaves six cells from step 11");
        let shortest = settled_resize(orig, -100, 16);
        assert_eq!(shortest.length, 1, "a note is never shorter than one cell");
    }

    #[test]
    fn a_single_note_chord_uses_the_first_free_slot_and_default_shaping() {
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        let notes = [PendingNote {
            midi: 60,
            velocity: None,
        }];
        let slot = place_step_chord(&mut panel, &shared, 3, &notes, 1).expect("room for a note");
        assert_eq!(slot, 0);
        let note = *shared.pattern().notes().next().unwrap();
        assert_eq!(
            (
                note.start,
                note.length,
                note.midi(),
                note.velocity,
                note.accent
            ),
            (3, 1, 60, DEFAULT_VELOCITY, false)
        );

        let mut pattern = Pattern::empty();
        pattern
            .add_note(Note::new(Pitch::C, 2, 127, false, 1, 1))
            .unwrap();
        shared.set_pattern(std::sync::Arc::new(pattern));
        place_step_chord(&mut panel, &shared, 2, &notes, 1);
        let reused = shared
            .pattern()
            .notes()
            .find(|note| note.start == 2)
            .copied()
            .expect("the second single note lands");
        assert_eq!(reused.midi(), 60);
        assert_eq!(
            shared.pattern().note_count(),
            2,
            "the first free slot is reused"
        );
    }

    #[test]
    fn placing_a_chord_merges_existing_pitches_and_keeps_their_shaping() {
        let shared = SharedState::new();
        let mut pattern = Pattern::empty();
        pattern
            .add_note(Note::new(Pitch::C, 2, 50, true, 2, 2))
            .unwrap();
        pattern
            .add_note(Note::new(Pitch::E, 2, 77, false, 2, 3))
            .unwrap();
        pattern
            .add_note(Note::new(Pitch::G, 2, 77, false, 2, 3))
            .unwrap();
        shared.set_pattern(std::sync::Arc::new(pattern));
        let mut panel = PanelState::default();

        let notes = [
            PendingNote {
                midi: 36,
                velocity: None,
            },
            PendingNote {
                midi: 40,
                velocity: Some(110),
            },
            PendingNote {
                midi: 48,
                velocity: Some(30),
            },
        ];
        let last = place_step_chord(&mut panel, &shared, 2, &notes, 4).expect("the chord lands");
        let after = shared.pattern();
        let first = after.notes[0].unwrap();
        assert_eq!(
            (first.length, first.velocity, first.accent),
            (2, 50, true),
            "a computer-entry chord keeps the existing note's length, velocity and accent"
        );
        let second = after.notes[1].unwrap();
        assert_eq!(
            (second.length, second.velocity, second.accent),
            (3, 110, true),
            "a MIDI chord replaces velocity and accent and keeps the existing length"
        );
        let other = after.notes[2].unwrap();
        assert_eq!(
            (other.length, other.velocity, other.accent),
            (3, 77, false),
            "another note on the column stays untouched"
        );
        let added = after.notes[3].unwrap();
        assert_eq!(
            (
                added.start,
                added.length,
                added.midi(),
                added.velocity,
                added.accent
            ),
            (2, 4, 48, 30, false),
            "a new note takes the selected length and MIDI shaping"
        );
        assert_eq!(panel.roll_selected, Some(last));
        assert_eq!(panel.roll_selected, Some(3));
        assert_eq!(
            (panel.last_pitch, panel.last_octave),
            edit::from_midi_note(48)
        );

        // Bar-end length clamps to the cells left in the bar.
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        let bar_end = [PendingNote {
            midi: 60,
            velocity: Some(100),
        }];
        place_step_chord(&mut panel, &shared, 14, &bar_end, 4).expect("the bar-end note lands");
        let clamped = *shared.pattern().notes().next().unwrap();
        assert_eq!((clamped.start, clamped.length), (14, 2));
    }

    #[test]
    fn a_chord_is_one_pattern_publish_and_one_undo_entry() {
        let shared = SharedState::new();
        let before = Pattern::empty();
        let before_arc = std::sync::Arc::new(before);
        shared.set_pattern(before_arc.clone());
        let mut panel = PanelState::default();
        let notes = [
            PendingNote {
                midi: 36,
                velocity: Some(100),
            },
            PendingNote {
                midi: 40,
                velocity: Some(80),
            },
            PendingNote {
                midi: 43,
                velocity: None,
            },
        ];

        let last = place_step_chord(&mut panel, &shared, 1, &notes, 1).expect("the chord lands");
        let after = shared.pattern();
        assert!(!std::sync::Arc::ptr_eq(&before_arc, &after));
        assert_eq!(after.note_count(), 3);
        assert_eq!(
            panel.roll_undo,
            vec![before],
            "one undo entry for the chord"
        );
        assert_eq!(panel.roll_selected, Some(last));
        assert!(panel.dirty);
    }

    #[test]
    fn a_chord_stops_at_note_capacity_with_a_notice() {
        let shared = SharedState::new();
        let mut full = Pattern::empty();
        while full
            .add_note(Note::new(Pitch::C, 2, 127, false, 0, 1))
            .is_some()
        {}
        shared.set_pattern(std::sync::Arc::new(full));
        let mut panel = PanelState::default();
        let notes = [PendingNote {
            midi: 60,
            velocity: Some(100),
        }];

        assert_eq!(place_step_chord(&mut panel, &shared, 5, &notes, 1), None);
        assert_eq!(shared.pattern().note_count(), acid_core::pattern::MAX_NOTES);
        assert!(panel.notice.is_some(), "a full table says so");
    }

    #[test]
    fn a_pending_chord_captures_the_column_and_waits_for_every_release() {
        let mut panel = PanelState {
            selected: 3,
            ..PanelState::default()
        };
        step_press(&mut panel, StepSource::Midi(36), 36, Some(100));
        step_press(&mut panel, StepSource::Midi(40), 40, Some(110));
        let entry = panel.roll_entry.as_ref().expect("a chord is pending");
        assert_eq!(entry.at, 3);
        assert_eq!(entry.notes.len(), 2);
        assert!(entry.notes.iter().all(|note| note.held));

        // A duplicate NoteOn re-arms nothing and keeps the first velocity.
        step_press(&mut panel, StepSource::Midi(36), 36, Some(20));
        let entry = panel.roll_entry.as_ref().unwrap();
        assert_eq!(entry.notes.len(), 2);
        assert_eq!(entry.notes[0].note.velocity, Some(100));

        step_press(&mut panel, StepSource::Key(Key::A), 45, None);
        step_release(&mut panel, StepSource::Midi(36));
        let entry = panel.roll_entry.as_ref().unwrap();
        assert!(!entry.notes[0].held);
        assert!(entry.notes[1].held);
        assert!(entry.notes[2].held);
        step_release(&mut panel, StepSource::Midi(40));
        step_release(&mut panel, StepSource::Key(Key::A));
        assert!(
            panel
                .roll_entry
                .as_ref()
                .unwrap()
                .notes
                .iter()
                .all(|note| !note.held)
        );

        cancel_step_entry(&mut panel);
        assert!(panel.roll_entry.is_none());
    }

    #[test]
    fn remember_edit_skips_no_ops() {
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        let before = *shared.pattern();
        remember_edit(&mut panel, before, &shared);
        assert!(panel.roll_undo.is_empty(), "no change adds no history");

        let mut next = before;
        next.add_note(Note::new(Pitch::C, 3, 127, false, 1, 1))
            .unwrap();
        shared.set_pattern(std::sync::Arc::new(next));
        remember_edit(&mut panel, before, &shared);
        assert_eq!(panel.roll_undo, vec![before]);
    }
}
