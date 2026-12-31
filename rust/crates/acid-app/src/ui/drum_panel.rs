//! The drum machine's face: the selected voice's seven dials, the filter picker, `HIT`, and the grid. `SHUFFLE` lives
//! in the `PATTERN` box, and the three performance boxes sit in [`layout::drum_boxes`] above the action row.
//!
//! The grid is the editor — a row per voice, a cell per step — and it takes the band the 303 spends on its step row, its
//! performance row and the lower half of its knob row. Everything here is derived from [`layout::PanelLayout`]'s bands, never
//! from design pixels, so the face is the same face at 0.65x and at 1.6x.
//!
//! The seven dials are the 303's seven slots, relabelled for the selected voice; their values live in the kit (one truth,
//! clone-on-write through [`crate::state::SharedState::set_kit`]) and never in the 303's atomics.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use acid_core::drums::{Drum, FilterKind, KitVoice, group_label, next_group};
use acid_core::pattern::Step;
use acid_core::sequencer::sounding_step;
use eframe::egui::{self, Align2, Pos2, Rect};

use crate::knobs::Knob;
use crate::state::SharedState;

use super::{PanelState, arrow_selector, kits, knob, layout, theme, tips, transport};

/// The slice of the 303's knob band the dials take: the rest goes to the grid. 0.46 of the 164 px band is 75.44 px,
/// which keeps the dial diameter at ~58.8 px now that the caption row above them is gone, and leaves the grid ~263 px —
/// above its 8 px hit floor at 0.65×.
///
/// **A fraction on purpose, and it costs the dials.** Phase 15 shortened the knob band 216 → 176 to pay for the performance band's second
/// row, and phase 60 shortened it again, 176 → 164, to align the performance band with the RANDOM box; the drum's voice
/// dials (and the two keys beside them) went from 77.8 px to 63.4 px and then to ~58.8 px. A fixed design height was
/// tried instead and made the grid 291 px tall, which puts a grid cell at 7.6 px on the 0.65× face: below the 8 px
/// `the_grid_stays_hittable_at_both_scale_extremes` floor. A drum grid a finger cannot hit is worse than a dial a fifth smaller, so the
/// dials pay.
const DIAL_BAND: f32 = 0.46;

/// The label gutter, as a fraction of the grid's width: four characters and the air around them.
const LABEL: f32 = 0.09;

/// The share of the label gutter the group button takes, on the left: it splits the gutter into the button and the voice
/// label beside it, so the label starts at the button's right edge and both fit inside the gutter the grid already paid for.
const GROUP_SHARE: f32 = 0.32;

/// How much of a row's pitch the band keeps, so sixteen rows read as rows and not as one slab.
const ROW_INSET: f32 = 0.10;

/// How long a triggered row stays lit: the pulse that makes the row that sounded visible.
const TRIGGER_FLASH: Duration = Duration::from_millis(140);

/// How much of a lamp's opacity the playhead's wash carries. Enough to catch at a glance as the line moves, faint enough that an
/// accent struck inside the column still reads as an accent: the wash is laid *over* the cells, so this is the one number that
/// decides whether the playhead hides the pattern or sits on it. The selected row's band is `led_accent` at 36.
pub const PLAYHEAD_ALPHA: u8 = 44;

pub use crate::drum_dial::{Dial, TUNE_RANGE_SEMITONES};

/// Which voice the dials are editing, and the trigger-row flash pulse. Panel state, not saved and never learnable: the
/// whole kit is in memory only this phase.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DrumView {
    pub selected: Drum,
    /// When each trigger row's flash ends, by [`Drum::index`]; `None` when the row is dark.
    pub flash_until: [Option<Instant>; Drum::ALL.len()],
}

impl Default for DrumView {
    fn default() -> Self {
        Self {
            selected: Drum::Kick,
            flash_until: [None; Drum::ALL.len()],
        }
    }
}

impl DrumView {
    /// Start a row's trigger flash and hold it for [`TRIGGER_FLASH`].
    pub fn flash(&mut self, drum: Drum, now: Instant) {
        self.flash_until[drum.index()] = Some(now + TRIGGER_FLASH);
    }

    /// Whether the row is still lit by a trigger flash.
    pub fn flashing(&self, drum: Drum, now: Instant) -> bool {
        self.flash_until[drum.index()].is_some_and(|until| now < until)
    }

    /// Whether any row is still lit by a trigger flash.
    pub fn any_flashing(&self, now: Instant) -> bool {
        self.flash_until
            .iter()
            .any(|until| until.is_some_and(|until| now < until))
    }

    /// End every running flash, so a machine switch does not show the outgoing machine's hits.
    pub fn clear_flash(&mut self) {
        self.flash_until = [None; Drum::ALL.len()];
    }
}

/// One key the drum face owns, and what it does.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FaceKey {
    /// Walk the dials up (`-1`) or down (`1`) the grid, in [`Drum::ALL`]'s order — the order the rows are drawn in. The
    /// caller clamps at the ends with [`super::selection::move_selection`], the rule the 303's step border already keeps.
    MoveVoice(i8),
    /// Move the step selection back (`-1`) or on (`1`), the 303's plain arrows. The caller clamps the same way.
    MoveStep(i8),
    /// Write the selected voice into the selected step, `enter` and `shift+enter`: the grid's own click gesture, and silent.
    Write { accented: bool },
    /// Strike the selected voice without writing it: `HIT`'s key, so a voice can be heard without the pointer.
    Hit,
    /// Choose a side of the selected voice's filter: `l`, `b` and `p`, the letters under the three segments. `h` is the hit's
    /// key, so the high side cannot have its own letter and takes `p`.
    Filter(FilterKind),
}

/// The filter's three sides and the key that presses each: one row per side, and the only place the pairing is written down.
///
/// Two questions are answered by the same row — which key picks a side, and which letter the face prints under it — because
/// the answer is the same letter. The letter is not the head of the segment's label: `HP` opens with `H`, which is `HIT`'s key,
/// and that collision is why the high side took `P`.
const FILTER_KEYS: [(FilterKind, egui::Key); 3] = [
    (FilterKind::Low, egui::Key::L),
    (FilterKind::Band, egui::Key::B),
    (FilterKind::High, egui::Key::P),
];

/// The side of the filter a key picks, if it is one of [`FILTER_KEYS`]' letters.
fn filter_kind(key: egui::Key) -> Option<FilterKind> {
    FILTER_KEYS
        .iter()
        .find(|(_, pressed)| *pressed == key)
        .map(|(kind, _)| *kind)
}

/// What a key does on the drum face, if anything.
///
/// One mapping for the face's keys: plain `left`/`right` move the step, plain `up`/`down` walk the voice, `enter` writes the
/// voice into the step (`shift` accents it), `h` strikes it, `l`/`b`/`p` choose a side of its filter — and `shift` on either
/// arrow pair is the rack's (the pattern on `left`/`right`, the tempo on `up`/`down`), so nothing here takes a shifted arrow.
pub fn face_key(key: egui::Key, shift: bool) -> Option<FaceKey> {
    match (key, shift) {
        (egui::Key::ArrowUp, false) => Some(FaceKey::MoveVoice(-1)),
        (egui::Key::ArrowDown, false) => Some(FaceKey::MoveVoice(1)),
        (egui::Key::ArrowLeft, false) => Some(FaceKey::MoveStep(-1)),
        (egui::Key::ArrowRight, false) => Some(FaceKey::MoveStep(1)),
        (egui::Key::Enter, _) => Some(FaceKey::Write { accented: shift }),
        (egui::Key::H, false) => Some(FaceKey::Hit),
        // The filter's letters are the face's only other unshifted keys: the table is where that choice lives, so a letter
        // moved to another side moves its underline with it.
        (key, false) => filter_kind(key).map(FaceKey::Filter),
        _ => None,
    }
}

/// The selected voice on one step, after the gesture the cell click and `enter` share: a plain gesture adds or takes the hit
/// off, an accented one adds an accent, accents a plain strike, or takes an accented one off.
///
/// This is the grid's whole editor, in one function, so the pointer and the keyboard cannot answer differently. It writes the
/// masks and `on`, through `Step`'s own writers; the 303's pitch and level on the step are left alone.
pub fn toggle_hit(mut step: Step, drum: Drum, accent: bool) -> Step {
    if step.is_hit(drum) {
        if accent && !step.is_accented(drum) {
            step.hit(drum, true);
        } else {
            step.clear_hit(drum);
        }
    } else {
        step.hit(drum, accent);
    }
    step
}

/// Write `drum` on `step`, through [`toggle_hit`]: the one writer the cell click and `enter` both use, so the pointer and
/// the keyboard cannot answer differently.
///
/// It reads the pattern from `SharedState` as it is this instant, never the frame's mirror — the engine may have written the
/// step since the panel last painted, and a write from a stale copy would silently undo it — then mirrors it for the face,
/// marks the session dirty and disarms a pending `CLEAR`, the rule every pattern edit keeps. The index is clamped, as every
/// index on this face is.
pub fn strike_step(
    state: &mut PanelState,
    shared: &SharedState,
    step: usize,
    drum: Drum,
    accent: bool,
) {
    if super::learn::active(state.learn) {
        return;
    }
    let index = step.min(shared.pattern().len() - 1);
    let updated = toggle_hit(shared.pattern().steps[index], drum, accent);
    shared.set_step(index, updated);
    state.pattern = shared.pattern();
    state.dirty = true;
    super::clear::disarm(state);
}

/// Write a GM drum step-entry hit into `step`: the note names the voice to strike, so a repeated note writes the same hit
/// rather than taking it off, and a step holding sixteen voices keeps the others.
///
/// This is the MIDI step-entry writer beside [`strike_step`]: it reads the pattern from `SharedState` as it is this
/// instant, mirrors it for the face, marks the session dirty and disarms a pending `CLEAR`, the rule every pattern edit
/// keeps. The drain in `ui::mod` owns the editing and `STEP` guards, as it does for the 303's MIDI arm.
pub fn place_hit(
    state: &mut PanelState,
    shared: &SharedState,
    step: usize,
    drum: Drum,
    accented: bool,
) {
    let index = step.min(shared.pattern().len() - 1);
    let mut updated = shared.pattern().steps[index];
    updated.hit(drum, accented);
    shared.set_step(index, updated);
    state.pattern = shared.pattern();
    state.dirty = true;
    super::clear::disarm(state);
}

/// The voice the selected trigger row plays under the current SWAP mapping.
///
/// `drum_voice` keeps naming the trigger row so the grid highlight and the `DrumVoice` selector stay anchored to it;
/// this is the voice whose kit entry, filter and mute bit the face reads and edits.
pub fn selected_voice(shared: &SharedState) -> Drum {
    shared.drum_mapping()[shared.drum_voice().index()]
}

/// Choose which side of the selected row's mapped voice's filter the sample passes: the pointer's click and the letter
/// under it are one gesture, and this is their one writer, so the two hands cannot answer differently.
///
/// Silent, like the click — a filter choice is an edit, not an audition — and it carries the click's `!choosing` guard: a
/// `LEARN` in progress asks the player to pick a control, and a voice switched under a hand that meant to teach the controller
/// would copy a factory kit for a move nobody asked for.
pub fn set_filter(state: &mut PanelState, shared: &SharedState, kind: FilterKind) {
    if super::learn::active(state.learn) {
        return;
    }
    state.drum.selected = shared.drum_voice();
    let drum = selected_voice(shared);
    edit_voice(state, shared, drum, |voice| voice.filter = kind);
}

// `Dial` lives in `crate::drum_dial` so the face, tips and performance map derive from one catalogue; re-exported here
// for the callers and tests that already name it through the face.

/// The two controls beside the dials: the filter picker and `HIT`.
///
/// A catalogue because the row's cells are counted from it — the dial row is `Knob::ALL`'s length plus this one's, and adding
/// a key without deciding where it sits fails to compile. `SHUFFLE` is not here: it moved to the `PATTERN` box.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DrumKey {
    Filter,
    Hit,
}

impl DrumKey {
    /// Every key, in drawing order: filter, then `HIT`.
    pub const ALL: [DrumKey; 2] = [DrumKey::Filter, DrumKey::Hit];

    /// Where the key sits after the dials.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every key is in ALL")
    }
}

/// The band the dials live in: the top of the 303's knob row.
pub fn dial_area(l: &layout::PanelLayout) -> Rect {
    let band = l.knobs.area;
    // Clamped to the band, so a face shorter than the row cannot make the dials overflow it.
    let height = band.height() * DIAL_BAND;
    Rect::from_min_max(band.min, Pos2::new(band.right(), band.top() + height))
}

/// The dials row: the 303's seven cells plus the two keys, in the whole dial band.
pub fn dial_cells(l: &layout::PanelLayout) -> Vec<Rect> {
    layout::knob_cells(dial_area(l), Knob::ALL.len() + DrumKey::ALL.len())
}

/// The grid's band: from under the dials down to ten design px above the drum box band, so the three performance
/// boxes have their own band above the action row.
pub fn grid_area(l: &layout::PanelLayout) -> Rect {
    let unit = (l.knobs.area.height() / layout::KNOB_BAND_HEIGHT).max(0.0);
    let bottom = (layout::drum_boxes(l).top() - 10.0 * unit).max(dial_area(l).bottom());
    Rect::from_min_max(
        Pos2::new(l.knobs.area.left(), dial_area(l).bottom()),
        Pos2::new(l.knobs.area.right(), bottom),
    )
}

/// One voice's visible row band, inset from its pitch so sixteen rows read apart.
pub fn row_band(l: &layout::PanelLayout, drum: Drum) -> Rect {
    let grid = grid_area(l);
    let pitch = grid.height() / Drum::ALL.len() as f32;
    let inset = pitch * ROW_INSET;
    let top = grid.top() + pitch * drum.index() as f32;
    Rect::from_min_max(
        Pos2::new(grid.left(), top + inset),
        Pos2::new(grid.right(), top + pitch - inset),
    )
}

/// The voice's group button, at the left of its row: the left [`GROUP_SHARE`] of the label gutter, the row's full height.
///
/// The button is the row's, like the label and the cells: the click resolves the mapped voice through the SWAP mapping.
pub fn group_rect(l: &layout::PanelLayout, drum: Drum) -> Rect {
    let row = row_band(l, drum);
    let width = grid_area(l).width() * LABEL * GROUP_SHARE;
    Rect::from_min_max(row.min, Pos2::new(row.left() + width, row.bottom()))
}

/// The voice's label, to the right of its group button: the rest of the gutter the caption and its plate live in.
pub fn label_rect(l: &layout::PanelLayout, drum: Drum) -> Rect {
    let row = row_band(l, drum);
    let gutter_right = (row.left() + grid_area(l).width() * LABEL).min(row.right());
    // A face too narrow to hold both keeps the label inside the row rather than letting it run over the first cell.
    let left = (group_rect(l, drum).right() + theme::GAP).min(gutter_right);
    Rect::from_min_max(
        Pos2::new(left, row.top()),
        Pos2::new(gutter_right, row.bottom()),
    )
}

/// One cell of the grid: a voice on a step.
pub fn cell_rect(l: &layout::PanelLayout, drum: Drum, step: usize, count: usize) -> Rect {
    row_cells(l, drum, count)[step.min(count.saturating_sub(1))]
}

/// One voice's step cells, in step order — the row's geometry, built once per row rather than once per cell.
///
/// Sixteen cells a row and sixteen rows is 256 rects a frame; building the row's `Vec` once per cell (as the first cut did)
/// was 256 transient allocations a frame on the UI thread, while a hand drags a dial. The count is the pattern's own bar,
/// so a thirty-second pattern draws thirty-two columns and a triplet one twelve.
pub fn row_cells(l: &layout::PanelLayout, drum: Drum, count: usize) -> Vec<Rect> {
    let row = row_band(l, drum);
    let label = label_rect(l, drum);
    let steps = Rect::from_min_max(
        Pos2::new(label.right() + theme::GAP, row.top()),
        Pos2::new(row.right(), row.bottom()),
    );
    layout::knob_cells(steps, count)
}

/// One step's column: the cells of every voice under each other, from the first row's band to the last's.
///
/// Derived from the rows rather than from the cells, so the column keeps the row inset's shape at every scale. It is the step
/// selection's mark, the way the 303's border is drawn round its step key — this face has no step row to put one in.
pub fn column_rect(l: &layout::PanelLayout, step: usize, count: usize) -> Rect {
    let step = step.min(count.saturating_sub(1));
    let first = cell_rect(l, Drum::ALL[0], step, count);
    let top = row_band(l, Drum::ALL[0]).top();
    let bottom = row_band(l, Drum::ALL[Drum::ALL.len() - 1]).bottom();
    Rect::from_min_max(
        Pos2::new(first.left(), top),
        Pos2::new(first.right(), bottom),
    )
}

/// One of the two keys beside the dials.
pub fn key_cell(l: &layout::PanelLayout, key: DrumKey) -> Rect {
    dial_cells(l)[Knob::ALL.len() + key.index()]
}

/// The diameter a voice dial takes up inside its cell: its full width up to 78% of the cell's height.
///
/// One helper for both the dials and the filter picker, so the picker's height matches the dials at every scale instead of
/// a fixed design height that fell short of them.
pub fn dial_diameter(cell: Rect) -> f32 {
    cell.width().min(cell.height() * 0.78)
}

/// The filter's arrow selector: as tall as the voice dials beside it, centred vertically in the filter cell, at the
/// cell's full width.
pub fn filter_selector(l: &layout::PanelLayout) -> Rect {
    let cell = key_cell(l, DrumKey::Filter);
    let height = dial_diameter(cell).min(cell.height());
    Rect::from_min_size(
        Pos2::new(cell.left(), cell.center().y - height * 0.5),
        egui::vec2(cell.width(), height),
    )
}

/// A palette colour at a fraction of its opacity: the row band's faint accent, derived from the palette and never a literal.
fn faint(colour: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
}

/// The brightened band of a row whose trigger just flashed: the accent at 64, brighter than the selected row's 36.
fn trigger_band(p: &theme::Palette) -> egui::Color32 {
    faint(p.led_accent, 64)
}

/// The playhead's wash: the palette's lit lamp at [`PLAYHEAD_ALPHA`].
///
/// Public, and the only place the colour is decided, so the face and the test that reads it back cannot drift apart over a
/// number — the reason the selected row's band is a `36` written twice is not one worth repeating.
pub fn playhead_fill(p: &theme::Palette) -> egui::Color32 {
    faint(p.led_on, PLAYHEAD_ALPHA)
}

/// Draw the whole drum face into the bands it owns.
pub fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // The grid is drawn first: a click on a label selects the voice, and the dials below must show the new voice in the frame
    // that selected it, not a frame later.
    draw_grid(state, shared, ui, l, s, p);
    draw_dials(state, shared, ui, l, s, p);
}

fn draw_grid(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let muted = shared.drum_mute.load(Ordering::Relaxed);
    let selected = shared.drum_voice();
    let mapping = shared.drum_mapping();
    state.drum.selected = selected;
    let learning = super::learn::active(state.learn);
    let device = state.face_device();
    let performance = std::sync::Arc::clone(&state.performance);
    let voice_target = crate::midi::performance::PerformanceTarget::DrumVoice { device };
    let mute_target = crate::midi::performance::PerformanceTarget::DrumVoiceMute { device };
    let now = Instant::now();
    let band = faint(p.led_accent, 36);
    let label_font = |row: Rect| theme::legend((row.height() * 0.72).max(6.0));
    // The columns are the bar: the count and the beat framing both come from the pattern's grid, so a thirty-second
    // pattern draws thirty-two columns and a triplet one twelve.
    let count = state.pattern.len();
    let grid = state.pattern.grid;
    let kit = shared.kit();
    for trigger in Drum::ALL {
        // The row is the trigger; the SWAP mapping decides which voice it plays, and the label, its mute state, its group
        // button and its hit cells all read that resolved voice.
        let drum = mapping[trigger.index()];
        let row = row_band(l, trigger);
        let label = label_rect(l, trigger);
        let is_selected = trigger == selected;
        let is_muted = muted & u32::from(drum.bit()) != 0;
        let flashing = state.drum.flashing(trigger, now);
        let group = kit.voices[drum.index()].group;

        if is_selected || flashing {
            ui.painter()
                .rect_filled(row, 2.0 * s, if flashing { trigger_band(p) } else { band });
            // The plate: accent fill, the face's own ink for the caption — the same drawing a lit key uses, which inverts
            // with the scheme because both colours come from the palette.
            ui.painter().rect_filled(label, 2.0 * s, p.led_accent);
        }

        // The group button: the row's own small well, the voice's group or `OFF` in the row's legend font, lit in the
        // accent when a group is set and dim when it is off. A click cycles the mapped voice's group; it neither selects the
        // row nor sounds it, and a learn in progress ignores it so it cannot pick a target or copy a factory kit.
        let group_button = group_rect(l, trigger);
        ui.painter().rect_filled(group_button, 1.5 * s, p.well);
        ui.painter().text(
            group_button.center(),
            Align2::CENTER_CENTER,
            group_label(group),
            label_font(row),
            if group != 0 {
                p.led_accent
            } else {
                p.silkscreen_dim
            },
        );
        let group_response = ui.interact(
            group_button,
            ui.scope_id().with(("drum-group", trigger.index())),
            egui::Sense::click(),
        );
        tips::hover(&group_response, state.help(), tips::Control::DrumGroup);
        if group_response.clicked() && !learning {
            edit_voice(state, shared, drum, |voice| {
                voice.group = next_group(voice.group);
            });
        }
        ui.painter().text(
            label.center(),
            Align2::CENTER_CENTER,
            drum.label(),
            label_font(row),
            if is_selected || flashing {
                p.panel
            } else if is_muted {
                p.silkscreen_dim
            } else {
                p.silkscreen
            },
        );

        let voice_outline = super::learn::outline(state.learn, &state.performance, voice_target);
        let mute_outline = super::learn::outline(state.learn, &state.performance, mute_target);
        let outline = match (voice_outline, mute_outline) {
            (Some(voice), Some(mute)) => {
                if matches!(voice, super::learn::Outline::Mapped)
                    || matches!(mute, super::learn::Outline::Mapped)
                {
                    Some(super::learn::Outline::Mapped)
                } else {
                    Some(super::learn::Outline::Pick)
                }
            }
            (Some(outline), None) | (None, Some(outline)) => Some(outline),
            (None, None) => None,
        };
        if let Some(outline) = outline {
            super::panel::learn_highlight(ui.painter(), label, s, p, outline);
        }
        let hit = ui.interact(
            label,
            ui.scope_id().with(("drum-label", trigger.index())),
            egui::Sense::click(),
        );
        super::learn::hover_details(&hit, state, &[voice_target, mute_target]);
        if hit.clicked() {
            let shift = ui.input(|input| input.modifiers.shift);
            if learning {
                let target = if shift { mute_target } else { voice_target };
                super::learn::pick(state, &performance, target);
            } else if shift {
                // The live mute is the state's mask, not the kit's flags: the kit's are the starting mask a load seeds, and
                // rewriting them would let the panel's mute travel into a saved kit. The bit is the mapped voice's, so the
                // mute follows what the row plays.
                let bit = u32::from(drum.bit());
                shared.drum_mute.store(muted ^ bit, Ordering::Relaxed);
            } else {
                shared.set_drum_voice(trigger);
                state.drum.selected = trigger;
                // A selection is not a hit. The label picks the voice the dials edit; `HIT` is how it is heard, and a
                // `SHIFT`-click is the mute — neither moves the pointer to the voice under it into a sound.
            }
        }

        for (step, cell) in row_cells(l, trigger, count).iter().enumerate() {
            let cell = *cell;
            let painted_step = state.pattern.steps[step];
            let struck = painted_step.is_hit(trigger);
            let accented = painted_step.is_accented(trigger);
            let fill = if struck {
                if accented && !is_muted {
                    p.led_accent
                } else {
                    // A muted row keeps its strikes readable and loses only the accent, so a muted voice can be found and
                    // unmuted by eye.
                    p.silkscreen_dim
                }
            } else {
                p.well
            };
            ui.painter().rect_filled(cell, 1.5 * s, fill);
            if grid.is_beat(step) {
                // Every beat column framed in silk: the beat is findable without counting the bar's squares. A beat is
                // every fourth step at `1/16`, every eighth at `1/32` and every third at `1/8T`.
                ui.painter().rect_stroke(
                    cell,
                    1.5 * s,
                    p.silkscreen_stroke(s),
                    egui::StrokeKind::Inside,
                );
            }

            let response = ui.interact(
                cell,
                // Ids are behaviour: a drag routed to a renamed cell would land on its neighbour. The voice and the step
                // are the cell's identity, so a renamed Id here is a face change and must be argued with.
                ui.scope_id().with(("drum-cell", trigger.index(), step)),
                egui::Sense::click(),
            );
            if response.clicked() && !learning {
                let shift = ui.input(|input| input.modifiers.shift);
                strike_step(state, shared, step, trigger, shift);
            }
        }
    }

    // The playhead: the column the line is on, washed in the lamp. The step that is **sounding**, not the one the clock is on —
    // under `REVERSE` the sequencer reads the bar from its other end, so the wash has to follow it — and the direction is the
    // one the audio thread published, never the key's request, which a running line takes at the bar line.
    //
    // One rect over the cells rather than a recolour of them, and drawn after them on purpose: a wash that replaced each cell's
    // fill would vanish on a column struck on all sixteen rows, which is exactly when the player wants to know where the line
    // is. This way the strikes show through it and the column is always visible. A stopped or paused machine has no playhead,
    // as the 303's LEDs go out; `column_rect` clamps, so a position a block behind cannot land outside the grid.
    if state.playing {
        let sounding = sounding_step(
            state.position,
            shared.is_reverse_active(),
            state.pattern.len(),
        );
        ui.painter()
            .rect_filled(column_rect(l, sounding, count), 2.0 * s, playhead_fill(p));
    }

    // The trigger outline: the row that just sounded gets an accent border, drawn over the playhead wash and under the step
    // selection so the selected column still reads on top of it.
    for trigger in Drum::ALL {
        if state.drum.flashing(trigger, now) {
            ui.painter().rect_stroke(
                row_band(l, trigger),
                2.0 * s,
                egui::Stroke::new(1.5 * s, p.led_accent),
                egui::StrokeKind::Inside,
            );
        }
    }

    // The step selection: one column, the mark the 303 draws round its step key. Drawn after both the cells and the playhead
    // so it reads over their edges. Two marks now share this rectangle, which is why they are drawn differently: the playhead
    // is a wash *in* the column and the selection is a border *round* it, so a step that is both still reads as both.
    let column = column_rect(l, state.selected, count);
    ui.painter().rect_stroke(
        column,
        2.0 * s,
        egui::Stroke::new(1.5 * s, p.led_accent),
        egui::StrokeKind::Inside,
    );
    // A gutter in the face's own colour outside the accent: an accented hit is filled with the same ink, so without this the
    // column's edge would vanish for the height of every accent it crossed.
    ui.painter().rect_stroke(
        column,
        2.0 * s,
        egui::Stroke::new(1.5 * s, p.panel),
        egui::StrokeKind::Outside,
    );

    // A pulse or a running line has to keep the face painting; a still, stopped face needs no timer.
    if state.drum.any_flashing(now) || state.playing {
        ui.ctx().request_repaint_after(super::repaint_after(true));
    }
}

fn draw_dials(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let selected_row = shared.drum_voice();
    state.drum.selected = selected_row;
    // The dials, filter and `HIT` resolve the selected trigger row through the SWAP mapping; `HIT` still names the row,
    // and the engine maps it to the played voice, so the key and a sequenced step take the same path.
    let selected = selected_voice(shared);
    let learning = super::learn::active(state.learn);
    let device = state.face_device();
    let performance = std::sync::Arc::clone(&state.performance);
    // A learn in progress is picking a control, not turning one: the 303's dials stand still and a click picks instead
    // (`row_knobs`), and a drum dial that turned here would copy a factory kit under a new name because the hand meant to
    // teach. The dial therefore holds its position and a click picks its `DrumDial` target instead.
    let choosing = learning;
    let kit = shared.kit();
    let voice = &kit.voices[selected.index()];
    let cells = dial_cells(l);
    for (knob, cell) in Knob::ALL.iter().zip(cells.iter()) {
        let knob = *knob;
        let dial = Dial::for_knob(knob);
        let slot = knob.index();
        // The dial's position is the selected voice's field, re-read every frame the way the 303's dials are re-read from
        // their atomics: the kit is the truth between frames, not this array.
        let before = dial.read(voice);
        state.knobs[slot] = before;
        let diameter = dial_diameter(*cell);
        let square = Rect::from_center_size(cell.center(), egui::vec2(diameter, cell.height()));
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(square));
        cell_ui.set_clip_rect(*cell);
        let mut value = before;
        let mut scratch = before;
        let response = knob::knob(
            &mut cell_ui,
            egui::Id::unique(("drum-dial", slot)),
            dial.label(),
            if choosing { &mut scratch } else { &mut value },
            diameter,
            p,
        );
        // One call: the tip is the table's, and the mapping from a dial to it is `for_dial`.
        let learn_target = crate::midi::performance::PerformanceTarget::DrumDial { device, dial };
        super::learn::hover_value(
            &response,
            state,
            tips::Control::for_dial(dial),
            learn_target,
            || dial.value_text(value),
        );
        if let Some(outline) = super::learn::outline(state.learn, &state.performance, learn_target)
        {
            super::panel::learn_highlight(ui.painter(), *cell, s, p, outline);
        }
        value = value.clamp(0.0, 1.0);
        state.knobs[slot] = value;
        if choosing {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-drum-dial-{slot}"),
                *cell,
                learn_target,
            );
        } else if (value - before).abs() > 1e-6 {
            edit_voice(state, shared, selected, |voice| dial.write(voice, value));
        }
    }

    // The filter picker: two stacked arrows wrap `FilterKind::ALL` and the well shows the current label and `FLT`. The
    // face's `L`/`B`/`P` keys still pick the three sides and their letters stay in the tooltip.
    let current = shared.kit().voices[selected.index()].filter;
    let filter_target = crate::midi::performance::PerformanceTarget::DrumFilter { device };
    let picker = filter_selector(l);
    let filter_tip = tips::Control::for_drum_key(DrumKey::Filter);
    let arrows = arrow_selector::layout(picker);
    for (step, rect, up, key_id) in [
        (1i8, arrows.up, true, "drum-filter-up"),
        (-1i8, arrows.down, false, "drum-filter-down"),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(key_id), egui::Sense::click());
        let key_scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), key_scale, p);
        super::learn::hover(&response, state, filter_tip, filter_target);
        if response.clicked() {
            if learning {
                super::learn::pick(state, &performance, filter_target);
            } else {
                let len = FilterKind::ALL.len() as isize;
                let next = (current.index() as isize + isize::from(step)).rem_euclid(len) as usize;
                set_filter(state, shared, FilterKind::ALL[next]);
            }
        }
    }
    let display_response = ui.interact(
        arrows.display,
        ui.scope_id().with("drum-filter-display"),
        egui::Sense::hover(),
    );
    super::learn::hover(&display_response, state, filter_tip, filter_target);
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    arrow_selector::paint_well(
        ui.painter(),
        arrows.display,
        current.label(),
        arrow_selector::value_ink(true, p),
        "FLT",
        s,
        p,
    );
    if let Some(outline) = super::learn::outline(state.learn, &state.performance, filter_target) {
        super::panel::learn_highlight(ui.painter(), picker, s, p, outline);
    }

    // HIT auditions the selected voice, stopped or running, and `h` on the keyboard is the same hit — so the key says which
    // letter presses it.
    let hit_rect = key_cell(l, DrumKey::Hit);
    let hit_target = crate::midi::performance::PerformanceTarget::DrumHit { device };
    if let Some(outline) = super::learn::outline(state.learn, &state.performance, hit_target) {
        super::panel::learn_highlight(ui.painter(), hit_rect, s, p, outline);
    }
    let hit = transport::transport_button(ui, "drum-hit", hit_rect, "HIT", false, p, Some('H'));
    super::learn::hover(
        &hit,
        state,
        tips::Control::for_drum_key(DrumKey::Hit),
        hit_target,
    );
    if hit.clicked() {
        if learning {
            super::learn::pick(state, &performance, hit_target);
        } else {
            state.drum.flash(selected_row, Instant::now());
            ui.ctx().request_repaint_after(super::repaint_after(true));
            shared.request_audition(selected_row);
        }
    }
}

/// Clone-on-write one voice, through the kit browser's one seam: the kit is the one truth, and the panel never keeps a
/// second copy of a voice's envelope.
///
/// A factory kit cannot be edited in place — it is compiled into the binary — so the first edit of one makes a copy under a
/// free name inside [`kits::edit`], once, however many frames a dial drag lasts.
fn edit_voice(
    state: &mut PanelState,
    shared: &SharedState,
    drum: Drum,
    edit: impl FnOnce(&mut KitVoice),
) {
    kits::edit(state, shared, |kit| edit(&mut kit.voices[drum.index()]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Scheme;
    use crate::ui::theme::DESIGN_SIZE;
    use acid_core::pattern::Grid;

    fn l() -> layout::PanelLayout {
        layout::layout(Rect::from_min_size(Pos2::ZERO, DESIGN_SIZE))
    }

    #[test]
    fn the_group_button_sits_left_of_every_label_inside_its_row() {
        let l = l();
        for drum in Drum::ALL {
            let row = row_band(&l, drum);
            let group = group_rect(&l, drum);
            let label = label_rect(&l, drum);
            assert!(
                row.contains_rect(group),
                "{drum:?}'s group button escapes its row"
            );
            assert!(row.contains_rect(label), "{drum:?}'s label escapes its row");
            assert!(
                group.right() < label.left(),
                "{drum:?}: group button overlaps the label"
            );
            assert!(
                label.right()
                    <= cell_rect(&l, drum, 0, Grid::Sixteenth.steps_per_bar()).left() + 0.01,
                "{drum:?}'s label overlaps the first cell"
            );
        }
    }

    #[test]
    fn a_trigger_flash_lasts_the_pulse_and_then_expires() {
        let now = Instant::now();
        let mut view = DrumView::default();
        assert!(!view.any_flashing(now), "a fresh face is dark");
        view.flash(Drum::Kick, now);
        assert!(view.flashing(Drum::Kick, now), "the row lights at once");
        assert!(
            !view.flashing(Drum::Kick, now + TRIGGER_FLASH),
            "the pulse ends at its full duration"
        );
        assert!(
            !view.any_flashing(now + TRIGGER_FLASH),
            "no row stays lit past the pulse"
        );
        assert!(
            !view.flashing(Drum::Snare, now),
            "a flash lights only the row it names"
        );
    }

    #[test]
    fn every_dial_maps_to_one_knob_and_one_voice_field() {
        // The face's order comes from `Knob::ALL` through the one mapping; a `Dial::ALL` beside it would be the second
        // positional list this repo has paid for twice.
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
            ]
        );
        for knob in Knob::ALL {
            let dial = Dial::for_knob(knob);
            assert!(dial.label().is_ascii(), "{dial:?} is not ASCII");
        }
    }

    #[test]
    fn the_tuning_dial_travels_the_whole_semitone_range() {
        let mut voice = KitVoice::default();
        Dial::Tune.write(&mut voice, 0.0);
        assert_eq!(voice.tune, -TUNE_RANGE_SEMITONES);
        Dial::Tune.write(&mut voice, 0.5);
        assert_eq!(voice.tune, 0.0, "centre is no detune");
        Dial::Tune.write(&mut voice, 1.0);
        assert_eq!(voice.tune, TUNE_RANGE_SEMITONES);
    }

    #[test]
    fn the_grid_is_derived_from_the_bands_and_the_dials_do_not_cover_it() {
        let l = l();
        let grid = grid_area(&l);
        assert!(grid.top() >= l.knobs.area.top());
        assert!((grid.top() - dial_area(&l).bottom()).abs() < 0.01);
        assert!((grid.bottom() - (layout::drum_boxes(&l).top() - 10.0)).abs() < 0.01);
        // The grid's first row starts under the dials, and still inside the knob band rather than below the whole of it.
        let first = row_band(&l, Drum::Kick);
        assert!(first.top() >= dial_area(&l).bottom());
        assert!(first.top() - l.knobs.area.top() > l.knobs.area.height() * 0.4);
        assert!(first.bottom() < l.knobs.area.bottom());
    }

    #[test]
    fn the_dials_take_the_whole_dial_band_and_leave_the_grid_its_height() {
        let l = l();
        let band = dial_area(&l);
        let cells = dial_cells(&l);
        assert!(
            (cells[0].top() - band.top()).abs() < 0.01
                && (cells[0].bottom() - band.bottom()).abs() < 0.01,
            "the dials sit in the whole dial band: no caption row above them"
        );
        for cell in &cells {
            assert!(band.contains_rect(*cell), "a dial escapes the dial band");
        }
        // 0.46 of the 164 px knob band leaves the grid the rest of the middle bands.
        assert!((band.height() - layout::KNOB_BAND_HEIGHT * DIAL_BAND).abs() < 0.01);
        let grid = grid_area(&l);
        assert!(
            (grid.height() - (layout::drum_boxes(&l).top() - 10.0 - band.bottom())).abs() < 0.01,
            "the grid is {} px tall",
            grid.height()
        );
    }

    #[test]
    fn the_two_keys_sit_after_the_seven_dials() {
        let l = l();
        let cells = dial_cells(&l);
        assert_eq!(cells.len(), Knob::ALL.len() + DrumKey::ALL.len());
        assert_eq!(cells.len(), 9);
        for (index, key) in DrumKey::ALL.iter().enumerate() {
            assert!(
                (key_cell(&l, *key).center().x - cells[Knob::ALL.len() + index].center().x).abs()
                    < 0.01
            );
        }
        // The filter is as tall as the voice dials, centred in its cell and never leaves it.
        let cell = key_cell(&l, DrumKey::Filter);
        let picker = filter_selector(&l);
        let diameter = dial_diameter(cells[0]);
        assert!(diameter >= 58.0, "the dials are {diameter} px across at 1x");
        assert!((picker.height() - diameter).abs() < 0.01);
        assert!((picker.height() - dial_diameter(cell)).abs() < 0.01);
        assert!((picker.center().y - cell.center().y).abs() < 0.01);
        assert!((picker.width() - cell.width()).abs() < 0.01);
        assert!(cell.contains_rect(picker));
        let arrows = arrow_selector::layout(picker);
        for piece in [arrows.up, arrows.down, arrows.display] {
            assert!(picker.contains_rect(piece));
        }
    }

    #[test]
    fn every_palette_colour_is_used_through_the_palette() {
        // A cheap guard against a literal: the face's three roles come from one scheme and the same frame in another scheme
        // must paint different ink. The live test proves it on shapes; this proves the table honours it.
        let black = theme::palette(Scheme::Black);
        let light = theme::palette(Scheme::ChoirPastel);
        assert_ne!(black.led_accent, light.led_accent);
        assert_ne!(faint(black.led_accent, 36), faint(light.led_accent, 36));
    }

    #[test]
    fn the_face_keys_are_the_walk_the_step_and_the_write() {
        // One mapping for the face's keyboard. Up the grid is one row earlier in `Drum::ALL`, which is the order the rows
        // are drawn in, so the sign and the catalogue cannot disagree; the plain arrows are the face's, `enter` writes with
        // shift as its accent, `h` strikes, `l`/`b`/`p` pick a side of the filter, and a `shift`ed arrow is the rack's.
        assert_eq!(
            face_key(egui::Key::ArrowUp, false),
            Some(FaceKey::MoveVoice(-1))
        );
        assert_eq!(
            face_key(egui::Key::ArrowDown, false),
            Some(FaceKey::MoveVoice(1))
        );
        assert_eq!(
            face_key(egui::Key::ArrowLeft, false),
            Some(FaceKey::MoveStep(-1))
        );
        assert_eq!(
            face_key(egui::Key::ArrowRight, false),
            Some(FaceKey::MoveStep(1))
        );
        assert_eq!(
            face_key(egui::Key::Enter, false),
            Some(FaceKey::Write { accented: false })
        );
        assert_eq!(
            face_key(egui::Key::Enter, true),
            Some(FaceKey::Write { accented: true }),
            "shift+enter is the accent gesture"
        );
        assert_eq!(face_key(egui::Key::H, false), Some(FaceKey::Hit));
        assert_eq!(face_key(egui::Key::H, true), None, "shift+h is not the hit");
        // The filter's letters are the face's other unshifted keys; which letter picks which side is
        // `the_filter_letters_are_the_keys_that_press_them`'s claim, because it is also the mark the face prints.
        assert_eq!(
            face_key(egui::Key::L, true),
            None,
            "a shifted letter is not a filter key"
        );
        assert_eq!(
            face_key(egui::Key::A, false),
            None,
            "the other letters are silent on this face"
        );
        assert_eq!(
            face_key(egui::Key::ArrowUp, true),
            None,
            "a shifted up arrow is the tempo's"
        );
        assert_eq!(
            face_key(egui::Key::ArrowDown, true),
            None,
            "and so is a shifted down arrow"
        );
        assert_eq!(
            face_key(egui::Key::ArrowLeft, true),
            None,
            "shift+left is the pattern's, not a second way to move the step"
        );
        assert_eq!(face_key(egui::Key::ArrowRight, true), None);
    }

    #[test]
    fn the_hit_gesture_adds_toggles_and_accents() {
        // The grid's whole editor, in one function: a plain gesture adds or takes off, a shifted one accents, and an
        // accented hit is taken off rather than accented twice.
        let empty = Step::rest();
        let plain = toggle_hit(empty, Drum::Snare, false);
        assert!(plain.is_hit(Drum::Snare));
        assert!(!plain.is_accented(Drum::Snare));
        assert!(!toggle_hit(plain, Drum::Snare, false).is_hit(Drum::Snare));

        let accented = toggle_hit(empty, Drum::Snare, true);
        assert!(accented.is_hit(Drum::Snare));
        assert!(accented.is_accented(Drum::Snare));
        let lifted = toggle_hit(accented, Drum::Snare, true);
        assert!(!lifted.is_hit(Drum::Snare), "a second shift takes it off");
        let from_plain = toggle_hit(plain, Drum::Snare, true);
        assert!(
            from_plain.is_hit(Drum::Snare) && from_plain.is_accented(Drum::Snare),
            "a shift on a plain strike accents it"
        );
    }

    #[test]
    fn the_filter_letters_are_the_keys_that_press_them() {
        // The key that presses each side is one row of the table; `HP` prints an `H` too, so "the label contains the
        // letter" is not the same claim as "the label's head is the letter", which is why the high side took `P`.
        for (kind, letter, key) in [
            (FilterKind::Low, 'L', egui::Key::L),
            (FilterKind::Band, 'B', egui::Key::B),
            (FilterKind::High, 'P', egui::Key::P),
        ] {
            assert_eq!(filter_kind(key), Some(kind), "{key:?} is the {kind:?} key");
            assert_eq!(face_key(key, false), Some(FaceKey::Filter(kind)));
            assert!(
                kind.label().contains(letter),
                "{} does not contain the letter that presses it",
                kind.label()
            );
        }
        assert_eq!(filter_kind(egui::Key::A), None, "not every key is a side");
    }

    #[test]
    fn the_column_is_one_step_wide_and_sixteen_rows_tall() {
        // The painted test compares against `column_rect`, so this is the one that says the rect is the column and not a
        // cell: one step wide, from the first row's band to the last's, clamped like every other index on the face.
        let l = l();
        let column = column_rect(&l, 6, Grid::Sixteenth.steps_per_bar());
        let first = cell_rect(&l, Drum::Kick, 6, Grid::Sixteenth.steps_per_bar());
        assert_eq!(column.left(), first.left());
        assert_eq!(column.right(), first.right());
        assert_eq!(column.top(), row_band(&l, Drum::Kick).top());
        assert_eq!(column.bottom(), row_band(&l, Drum::Shaker).bottom());
        assert_eq!(
            column_rect(&l, 99, Grid::Sixteenth.steps_per_bar()),
            column_rect(
                &l,
                Grid::Sixteenth.steps_per_bar() - 1,
                Grid::Sixteenth.steps_per_bar()
            )
        );
    }

    #[test]
    fn dial_value_text_reports_each_dials_own_units() {
        assert_eq!(Dial::Attack.value_text(0.5), "100 ms");
        assert_eq!(Dial::Decay.value_text(0.5), "1.00 s");
        assert_eq!(Dial::Sustain.value_text(0.5), "50%");
        assert_eq!(Dial::Release.value_text(0.5), "500 ms");
        assert!(Dial::Cutoff.value_text(0.5).ends_with(" Hz"));
        assert_eq!(Dial::Resonance.value_text(0.5), "50%");
        assert_eq!(Dial::Tune.value_text(0.5), "+0.0 st");
    }
}
