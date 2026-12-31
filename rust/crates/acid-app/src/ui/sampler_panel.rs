//! The sampler's face: the six tone dials and `ZONE`, the two LFOs' row, the shared `STRETCH` and `QUALITY` keys, and
//! the patch heading that opens the card.
//! Its LFO controls come from the shared `lfo_control` catalogue.
//!
//! The 303's rows are not reused. `row_knobs` is the *acid's* — it walks `Knob::ALL` and draws the `WAVEFORM` switch, which a
//! machine whose source is a recording has no control for — and its performance row is the pattern's (octave, clear, random,
//! shuffle, density, scale), where a sampler spends that band on the two LFOs. What the two faces *do* share is the six tone
//! dials' storage: they are `crate::knobs::Knob`'s six, because the sampler's tone is the 303's tone. Naming them again in a
//! `SamplerKnob` enum would be the renaming second list `AGENTS.md`'s sixth rule forbids.
//!
//! **The ADSR/LFO boxes share the row beneath the tone row, and the patch heading sits in the DEVICE box.**
//! The knob band has seven tone cells (six dials and `ZONE`) above three full-width effect boxes — `ADSR`, `LFO1`,
//! `LFO2` — like the three columns of the mixer's effects band. The patch select takes the top row of the `DEVICE`
//! section beneath `ADSR`, beside the transpose selector, while the shared controls stay in the same place on every
//! face.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use acid_core::sampler::{Loop, Region};

use crate::knobs::{Kind, Knob};
use crate::normalise::Normalise;
use crate::patch_library;
use crate::sampler_patches;
use crate::state::{AudioStatus, SharedState};

use super::{
    PanelState, device_box, display, face, knob, layout, learn, panel, row_env, row_lfo,
    row_perform, sample_stretch, stepper, text, theme, tips, transport,
};

use super::randomise::Rng;

/// The `ZONE` selector's stable interaction/focus id.
pub const ZONE_SELECTOR_ID: &str = "sampler-zone";

// `LfoControl` lives in `crate::lfo_control` so both faces, tips and the performance map derive from one catalogue;
// re-exported here for the callers and tests that name it through the face.
pub use crate::lfo_control::LfoControl;

/// The patch heading's cell: the DEVICE box's top-row heading button.
pub fn heading_cell(l: &layout::PanelLayout) -> Rect {
    device_box::layout(l).patch
}

/// The cell of one control of one LFO, derived from the knob band that holds the ADSR/LFO box row and the catalogue.
pub fn lfo_cell(knobs_area: Rect, lfo: usize, which: LfoControl) -> Rect {
    layout::knob_rows(knobs_area).lfo[lfo].cells[which.index()]
}

/// One of the edit card's four draggable handles.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Handle {
    Start,
    End,
    SustainStart,
    SustainEnd,
}

impl Handle {
    /// Every handle, in the order the card draws and selects them.
    pub const ALL: [Handle; 4] = [
        Handle::Start,
        Handle::End,
        Handle::SustainStart,
        Handle::SustainEnd,
    ];

    /// Where this handle sits in `ALL`, derived so a new variant cannot leave a gap.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|handle| *handle == self)
            .expect("every handle is in ALL")
    }

    /// The handles a region shows, filtered from `ALL`: sustain handles vanish when the region is one-shot.
    pub fn shown(region: Region) -> impl Iterator<Item = Handle> {
        let sustain = region.sustain.is_some();
        Self::ALL.into_iter().filter(move |handle| match handle {
            Handle::Start | Handle::End => true,
            Handle::SustainStart | Handle::SustainEnd => sustain,
        })
    }

    /// This handle's sample position in a region.
    pub fn value(self, region: Region) -> f32 {
        match self {
            Handle::Start => region.start,
            Handle::End => region.end,
            Handle::SustainStart => region
                .sustain
                .map(|sustain| sustain.start)
                .unwrap_or(region.start),
            Handle::SustainEnd => region
                .sustain
                .map(|sustain| sustain.end)
                .unwrap_or(region.end),
        }
    }

    /// A copy of `region` with this handle moved to `value`; the caller clamps through `Region::clamped`.
    pub fn set(self, mut region: Region, value: f32) -> Region {
        match self {
            Handle::Start => region.start = value,
            Handle::End => region.end = value,
            Handle::SustainStart => {
                if let Some(mut sustain) = region.sustain {
                    sustain.start = value;
                    region.sustain = Some(sustain);
                }
            }
            Handle::SustainEnd => {
                if let Some(mut sustain) = region.sustain {
                    sustain.end = value;
                    region.sustain = Some(sustain);
                }
            }
        }
        region
    }

    /// The word on this handle's selection key.
    pub fn label(self) -> &'static str {
        match self {
            Handle::Start => "START",
            Handle::End => "END",
            Handle::SustainStart => "SUS START",
            Handle::SustainEnd => "SUS END",
        }
    }

    /// The selection key's hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            Handle::Start => tips::Control::TrimStart,
            Handle::End => tips::Control::TrimEnd,
            Handle::SustainStart => tips::Control::TrimSustainStart,
            Handle::SustainEnd => tips::Control::TrimSustainEnd,
        }
    }
}

/// One of the edit card's keys.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TrimKey {
    Minus,
    Plus,
    Snap,
    Loop,
    Reset,
    Mash,
    NormaliseStd,
    NormaliseMax,
    Close,
}

impl TrimKey {
    /// Every key, in the order the row draws them.
    pub const ALL: [TrimKey; 9] = [
        TrimKey::Minus,
        TrimKey::Plus,
        TrimKey::Snap,
        TrimKey::Loop,
        TrimKey::Reset,
        TrimKey::Mash,
        TrimKey::NormaliseStd,
        TrimKey::NormaliseMax,
        TrimKey::Close,
    ];

    /// Where this key sits in `ALL`.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every key is in ALL")
    }

    /// The word on the key.
    pub fn label(self) -> &'static str {
        match self {
            TrimKey::Minus => "-",
            TrimKey::Plus => "+",
            TrimKey::Snap => "SNAP",
            TrimKey::Loop => "LOOP",
            TrimKey::Reset => "RESET",
            TrimKey::Mash => "MASH",
            TrimKey::NormaliseStd => "NORM STD",
            TrimKey::NormaliseMax => "NORM MAX",
            TrimKey::Close => "CLOSE",
        }
    }

    /// The key's hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            TrimKey::Minus => tips::Control::TrimMinus,
            TrimKey::Plus => tips::Control::TrimPlus,
            TrimKey::Snap => tips::Control::TrimSnap,
            TrimKey::Loop => tips::Control::TrimLoop,
            TrimKey::Reset => tips::Control::TrimReset,
            TrimKey::Mash => tips::Control::TrimMash,
            TrimKey::NormaliseStd => tips::Control::NormaliseStd,
            TrimKey::NormaliseMax => tips::Control::NormaliseMax,
            TrimKey::Close => tips::Control::CardClose,
        }
    }

    /// The key's stable interaction id. The pre-normalise keys keep the ids they had before the two normalise keys were
    /// inserted before `CLOSE`; the normalise keys carry named ids so no existing id moves. `CLOSE` deliberately keeps its
    /// historical `trim-key-6` rather than taking its new `ALL` index.
    pub fn id(self) -> String {
        match self {
            TrimKey::NormaliseStd => "sampler-edit-key-normalise-std".to_string(),
            TrimKey::NormaliseMax => "sampler-edit-key-normalise-max".to_string(),
            TrimKey::Close => "trim-key-6".to_string(),
            TrimKey::Minus
            | TrimKey::Plus
            | TrimKey::Snap
            | TrimKey::Loop
            | TrimKey::Reset
            | TrimKey::Mash => format!("trim-key-{}", self.index()),
        }
    }
}

/// A random trim for the selected zone, seeded so tests can reproduce a roll.
///
/// The playback region always keeps at least a quarter of the file and begins in its first half, so a roll never lands
/// on just the decaying tail; the sustain loop is rolled on or off, starts in the first half and keeps at least an eighth
/// of the file when present.
pub fn mashed_region(len: usize, seed: u64) -> Region {
    if len == 0 {
        return Region::whole(0);
    }
    let mut rng = Rng::new(seed);
    let quarter = (len / 4).max(1);
    let half = (len / 2).max(1);
    let start_limit = half.saturating_sub(1).min(len.saturating_sub(quarter));
    let start = rng.below(start_limit as u64 + 1) as usize;
    let end_min = (start + quarter).min(len);
    let end_range = len.saturating_sub(end_min);
    let end = (end_min + rng.below(end_range as u64 + 1) as usize).min(len);
    let sustain = if rng.below(2) == 0 {
        let min_loop = (len / 8).max(1);
        let loop_start_limit = half.saturating_sub(1).min(len.saturating_sub(min_loop));
        let loop_start = rng.below(loop_start_limit as u64 + 1) as usize;
        let loop_end_min = (loop_start + min_loop).min(len);
        let loop_range = len.saturating_sub(loop_end_min);
        let loop_end = (loop_end_min + rng.below(loop_range as u64 + 1) as usize).min(len);
        (loop_start < loop_end).then_some(Loop {
            start: loop_start as f32,
            end: loop_end as f32,
        })
    } else {
        None
    };
    Region {
        start: start as f32,
        end: end as f32,
        sustain,
    }
    .clamped(len)
}

/// The patch edit card's own state: which patch it edits, the zone list scroll, the rename field, the selected trim
/// handle and preview, and the two delete armings.
#[derive(Clone, Debug)]
pub struct EditState {
    /// The patch name this card was opened for. The card closes itself when the published patch no longer matches.
    pub patch: String,
    /// The stable number of the device this card was opened for; selecting another device closes the card.
    pub device: usize,
    /// First visible row of the zone list window.
    pub scroll: usize,
    /// The rename field while it is being typed into; `None` shows the `EDIT <name>` title.
    pub renaming: Option<String>,
    /// Whether the rename field still needs the keyboard focus (requested on the frame it appears).
    pub rename_focus: bool,
    /// Which trim handle is selected.
    pub handle: Handle,
    /// The zone the trim preview belongs to.
    pub zone: u8,
    /// The region being shown while a trim gesture is in flight or before the published patch catches up.
    pub preview: Option<Region>,
    /// The sustain pair remembered across a `LOOP` off/on while the card is open.
    pub last_loop: Option<Loop>,
    /// The last sample rate the stream ran at, for the readout and period step.
    pub rate: Option<f32>,
    /// Whether `DELETE ZONE` has been pressed once.
    pub delete_zone_armed: bool,
    /// Whether `DELETE PATCH` has been pressed once.
    pub delete_patch_armed: bool,
    /// Whether the draft has edits not yet written by `SAVE`.
    pub dirty: bool,
    /// The NOTE field's text: a note name or MIDI number, parsed on `PREVIEW` or Enter.
    pub preview_note: String,
    /// The selected handle's time in seconds while the TIME field is being typed into.
    pub trim_time: String,
    /// Whether the TIME field is owned by the player's typing rather than refreshed from the region.
    pub trim_editing: bool,
    /// The handle the TIME field edits while focused.
    pub trim_handle: Handle,
    /// Whether the NOTE field should re-take focus next frame after Enter previews in place.
    pub note_focus: bool,
    /// Whether Enter in the NOTE field is holding a preview.
    pub enter_preview: bool,
    /// Whether the PREVIEW key was held down last frame.
    pub button_preview: bool,
    /// The TIME field's text when it was focused, so leaving it untouched commits nothing.
    pub trim_baseline: String,
    /// A click the card could not answer in the frame a TIME edit committed; it goes out next frame.
    pub deferred: Option<EditAnswer>,
}

impl EditState {
    /// A freshly opened edit card on `name`, with nothing armed and no preview.
    pub fn open(name: &str, device: usize) -> Self {
        Self {
            patch: name.to_string(),
            device,
            scroll: 0,
            renaming: None,
            rename_focus: false,
            handle: Handle::Start,
            zone: 0,
            preview: None,
            last_loop: None,
            rate: None,
            delete_zone_armed: false,
            delete_patch_armed: false,
            dirty: false,
            preview_note: "C3".to_string(),
            trim_time: String::new(),
            trim_editing: false,
            trim_handle: Handle::Start,
            note_focus: false,
            enter_preview: false,
            button_preview: false,
            trim_baseline: String::new(),
            deferred: None,
        }
    }
}

/// How wide a handle's grab zone is, in design pixels, with a small floor at the smallest window.
const HANDLE_GRAB: f32 = 8.0;

/// Visible zone rows in the edit card's scroll window, at every window size the card fits.
pub const ZONE_ROWS: usize = 3;

/// How wide the edit card is, as a fraction of the panel's width, and its narrowest: wider than the patch card so a zone's
/// range, readouts and steppers fit in one row at 0.65x.
const EDIT_WIDTH: f32 = 0.62;
const EDIT_MIN_WIDTH: f32 = 420.0;
const CAPTION: f32 = 14.0;
const STEP_GAP: f32 = 2.0;
const STEP_KEY: f32 = 26.0;
const AUTO_KEY: f32 = 48.0;
const NOTE_CAPTION: f32 = 44.0;
const NOTE_FIELD: f32 = 140.0;
const TIME_FIELD: f32 = 110.0;
const TIME_CAPTION: f32 = 36.0;

/// The edit card's geometry: the card, title/rename row, zone window, zone/range/root/level keys, wave, readout and trim
/// keys. One layout function, so the face and the fit tests read the same arithmetic.
pub struct EditLayout {
    pub area: Rect,
    /// The `EDIT  <name>` text rect, left of `RENAME`.
    pub title: Rect,
    /// The `RENAME` key at the right of the title row.
    pub rename: Rect,
    /// The `CANCEL` key beside `RENAME`.
    pub cancel: Rect,
    /// The `SAVE` key at the right of the title row; lit while the draft is dirty.
    pub save: Rect,
    /// The rename text field that replaces the title row while typing.
    pub rename_field: Rect,
    pub zone_window: Rect,
    pub zone_caption: Rect,
    pub add_zone: Rect,
    pub delete_zone: Rect,
    pub delete_patch: Rect,
    pub low_value: Rect,
    pub low_minus: Rect,
    pub low_plus: Rect,
    pub low_auto: Rect,
    pub high_value: Rect,
    pub high_minus: Rect,
    pub high_plus: Rect,
    pub high_auto: Rect,
    pub root_value: Rect,
    pub root_minus: Rect,
    pub root_plus: Rect,
    pub level_value: Rect,
    pub level_minus: Rect,
    pub level_plus: Rect,
    /// The NOTE field's text rect, between the zone controls and the wave.
    pub note_field: Rect,
    /// The `PREVIEW` key beside the NOTE field.
    pub preview: Rect,
    pub wave: Rect,
    /// The four handle-selection keys in `Handle::ALL` order, in the trim row below the wave.
    handle_keys: [Rect; Handle::ALL.len()],
    /// The editable seconds field for the selected handle.
    pub time_field: Rect,
    zone_rows: [Rect; ZONE_ROWS],
    keys: [Rect; TrimKey::ALL.len()],
}

impl EditLayout {
    /// One trim key's rect.
    pub fn key(&self, key: TrimKey) -> Rect {
        self.keys[key.index()]
    }

    /// Every trim key's rect, in `TrimKey::ALL` order.
    pub fn key_rects(&self) -> impl Iterator<Item = Rect> + '_ {
        self.keys.iter().copied()
    }

    /// One handle-selection key's rect.
    pub fn handle_key(&self, handle: Handle) -> Rect {
        self.handle_keys[handle.index()]
    }

    /// Every handle-selection key's rect, in `Handle::ALL` order.
    pub fn handle_key_rects(&self) -> impl Iterator<Item = Rect> + '_ {
        self.handle_keys.iter().copied()
    }

    /// One visible zone-list row slot, if it exists.
    pub fn zone_row(&self, slot: usize) -> Option<Rect> {
        self.zone_rows.get(slot).copied()
    }

    /// Every visible zone-list row slot, in order.
    pub fn zone_rows(&self) -> impl Iterator<Item = Rect> + '_ {
        self.zone_rows.iter().copied()
    }

    /// The x coordinate in the wave for a sample position.
    pub fn x_of(&self, position: f32, len: usize) -> f32 {
        if len == 0 {
            return self.wave.left();
        }
        let fraction = (position.clamp(0.0, len as f32) / len as f32).clamp(0.0, 1.0);
        self.wave.left() + fraction * self.wave.width()
    }

    /// The sample position under an x coordinate in the wave.
    pub fn position_at(&self, x: f32, len: usize) -> f32 {
        if len == 0 {
            return 0.0;
        }
        let fraction = ((x - self.wave.left()) / self.wave.width().max(1.0)).clamp(0.0, 1.0);
        fraction * len as f32
    }
}

/// The edit card's rect inside `panel`: wider than the patch card so a zone's whole row fits at 0.65x.
pub fn edit_rect(panel: Rect, s: f32) -> Rect {
    let width = panel
        .width()
        .mul_add(EDIT_WIDTH, 0.0)
        .max(EDIT_MIN_WIDTH * s);
    let height = (panel.height() - 2.0 * MARGIN * s).min(MAX_HEIGHT * s);
    Rect::from_center_size(panel.center(), egui::vec2(width, height))
}

/// Lay the edit card out inside `panel`: title row, fixed-height zone window, add/delete row, range row, root/level row,
/// the remaining height for the wave (at least 190 design px at the card's tallest), readout and nine trim keys.
pub fn edit_layout(panel: Rect, s: f32) -> EditLayout {
    let area = edit_rect(panel, s);
    let left = area.left() + PADDING * s;
    let right = area.right() - PADDING * s;
    let width = (right - left).max(1.0);
    let gap = GAP * s;
    let row = ROW * s;
    let top = area.top() + PADDING * s;
    let title_h = TITLE * s;
    let key_w = (72.0 * s).min((width - gap * 2.0) / 4.0).max(1.0);
    let save = Rect::from_min_size(egui::pos2(right - key_w, top), egui::vec2(key_w, title_h));
    let cancel = Rect::from_min_size(
        egui::pos2(save.left() - gap - key_w, top),
        egui::vec2(key_w, title_h),
    );
    let rename = Rect::from_min_size(
        egui::pos2(cancel.left() - gap - key_w, top),
        egui::vec2(key_w, title_h),
    );
    let title_w = (rename.left() - gap - left).max(1.0);
    let title = Rect::from_min_size(egui::pos2(left, top), egui::vec2(title_w, title_h));
    let rename_field = Rect::from_min_size(egui::pos2(left, top), egui::vec2(width, title_h));
    let mut y = top + title_h + gap;

    let caption_h = CAPTION * s;
    let caption_gap = 4.0 * s;
    let rows_h = (ZONE_ROWS as f32) * row + ((ZONE_ROWS.saturating_sub(1)) as f32) * gap;
    let zone_h = caption_h + caption_gap + rows_h;
    let zone_window = Rect::from_min_size(egui::pos2(left, y), egui::vec2(width, zone_h));
    let zone_caption = Rect::from_min_size(
        egui::pos2(left + 4.0 * s, y + 2.0 * s),
        egui::vec2((width - 8.0 * s).max(1.0), caption_h),
    );
    let rows_top = y + caption_h + caption_gap;
    let zone_row_w = (width - 6.0 * s).max(1.0);
    let zone_rows = std::array::from_fn(|slot| {
        Rect::from_min_size(
            egui::pos2(left + 3.0 * s, rows_top + slot as f32 * (ROW + GAP) * s),
            egui::vec2(zone_row_w, row),
        )
    });
    y += zone_h + gap;

    let action_w = ((width - gap * 2.0) / 3.0).max(1.0);
    let add_zone = Rect::from_min_size(egui::pos2(left, y), egui::vec2(action_w, row));
    let delete_zone = Rect::from_min_size(
        egui::pos2(left + action_w + gap, y),
        egui::vec2(action_w, row),
    );
    let delete_patch = Rect::from_min_size(
        egui::pos2(left + 2.0 * (action_w + gap), y),
        egui::vec2(action_w, row),
    );
    y += row + gap;

    let half_w = ((width - gap) / 2.0).max(1.0);
    let step_w = STEP_KEY * s;
    let auto_w = AUTO_KEY * s;
    let inner = STEP_GAP * s;
    let range_value_w = (half_w - (step_w * 2.0 + auto_w + inner * 3.0)).max(1.0);
    let low_value = Rect::from_min_size(egui::pos2(left, y), egui::vec2(range_value_w, row));
    let low_minus = Rect::from_min_size(
        egui::pos2(low_value.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let low_plus = Rect::from_min_size(
        egui::pos2(low_minus.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let low_auto = Rect::from_min_size(
        egui::pos2(low_plus.right() + inner, y),
        egui::vec2(auto_w, row),
    );
    let high_x = left + half_w + gap;
    let high_value = Rect::from_min_size(egui::pos2(high_x, y), egui::vec2(range_value_w, row));
    let high_minus = Rect::from_min_size(
        egui::pos2(high_value.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let high_plus = Rect::from_min_size(
        egui::pos2(high_minus.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let high_auto = Rect::from_min_size(
        egui::pos2(high_plus.right() + inner, y),
        egui::vec2(auto_w, row),
    );
    y += row + gap;

    let level_value_w = (half_w - (step_w * 2.0 + inner * 2.0)).max(1.0);
    let root_value = Rect::from_min_size(egui::pos2(left, y), egui::vec2(level_value_w, row));
    let root_minus = Rect::from_min_size(
        egui::pos2(root_value.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let root_plus = Rect::from_min_size(
        egui::pos2(root_minus.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let level_value = Rect::from_min_size(egui::pos2(high_x, y), egui::vec2(level_value_w, row));
    let level_minus = Rect::from_min_size(
        egui::pos2(level_value.right() + inner, y),
        egui::vec2(step_w, row),
    );
    let level_plus = Rect::from_min_size(
        egui::pos2(level_minus.right() + inner, y),
        egui::vec2(step_w, row),
    );
    y += row + gap;
    let preview_w = (96.0 * s).min(width * 0.32).max(1.0);
    let note_label_w = (NOTE_CAPTION * s).min(width * 0.2).max(1.0);
    let note_field = Rect::from_min_size(
        egui::pos2(left + note_label_w, y),
        egui::vec2(
            (NOTE_FIELD * s).min((width - note_label_w - gap - preview_w).max(1.0)),
            row,
        ),
    );
    let preview = Rect::from_min_size(
        egui::pos2(note_field.right() + gap, y),
        egui::vec2(preview_w, row),
    );
    y += row + gap;

    let keys_y = area.bottom() - PADDING * s - row;
    let readout_y = keys_y - gap - row;
    let wave = Rect::from_min_max(
        egui::pos2(left, y),
        egui::pos2(right, (readout_y - gap).max(y + 1.0)),
    );
    let trim_row = Rect::from_min_size(egui::pos2(left, readout_y), egui::vec2(width, row));
    let time_w = (TIME_FIELD * s).min(width * 0.28).max(1.0);
    let time_caption_w = (TIME_CAPTION * s).min(width * 0.12).max(1.0);
    let time_field = Rect::from_min_size(
        egui::pos2(trim_row.right() - time_w, readout_y),
        egui::vec2(time_w, row),
    );
    let keys_w = (time_field.left() - gap - time_caption_w - gap - trim_row.left()).max(1.0);
    let handle_gap = STEP_GAP * s;
    let handle_count = Handle::ALL.len() as f32;
    let handle_w = ((keys_w - handle_gap * (handle_count - 1.0)) / handle_count).max(1.0);
    let handle_keys = std::array::from_fn(|slot| {
        Rect::from_min_size(
            egui::pos2(
                trim_row.left() + slot as f32 * (handle_w + handle_gap),
                readout_y,
            ),
            egui::vec2(handle_w, row),
        )
    });
    let count = TrimKey::ALL.len() as f32;
    let key_width = ((width - gap * (count - 1.0)) / count).max(1.0);
    let keys = std::array::from_fn(|slot| {
        Rect::from_min_size(
            egui::pos2(left + slot as f32 * (key_width + gap), keys_y),
            egui::vec2(key_width, row),
        )
    });
    EditLayout {
        area,
        title,
        rename,
        cancel,
        save,
        rename_field,
        zone_window,
        zone_caption,
        add_zone,
        delete_zone,
        delete_patch,
        low_value,
        low_minus,
        low_plus,
        low_auto,
        high_value,
        high_minus,
        high_plus,
        high_auto,
        root_value,
        root_minus,
        root_plus,
        level_value,
        level_minus,
        level_plus,
        note_field,
        preview,
        wave,
        handle_keys,
        time_field,
        zone_rows,
        keys,
    }
}

/// The tone row's cells on a split face (sampler, poly-sampler, FM): the seven tone/selector cells moved up.
pub fn tone_cells(l: &layout::PanelLayout) -> Vec<Rect> {
    layout::knob_rows(l.knobs.area).tone.cells
}

/// The `ADSR` box's four cells in the row beneath the tone row.
pub fn env_cells(l: &layout::PanelLayout) -> Vec<Rect> {
    layout::knob_rows(l.knobs.area).env.cells
}

/// The `ZONE` selector's cell: the seventh of the tone row, where the acid keeps its `ACCENT`.
pub fn zone_cell(l: &layout::PanelLayout) -> Rect {
    tone_cells(l)[Knob::ALL.len() - 1]
}

/// The six tone dials, in `Knob`'s own order: the catalogue minus the `WAVEFORM` switch.
///
/// One list, walked in drawing order, so the face cannot show a knob the catalogue does not have and the caption, the atomic
/// and the help all come from the knob itself.
pub fn dials() -> impl Iterator<Item = Knob> {
    Knob::ALL
        .into_iter()
        .filter(|knob| knob.kind() == Kind::Dial)
}

/// The patch the heading names: the published one, or the first that ships while the rate is still unknown.
fn patch_name(shared: &SharedState) -> String {
    shared
        .patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| sampler_patches::first_name().to_string())
}

/// How many zones the patch the machine is playing has — the steps of the `ZONE` selector.
///
/// Read off the **published** patch, which is the one the engine plays: the factory table answers for the sixteen and for
/// nothing else, so asking it here left `ZONE` a dead readout on every patch of the player's own.
fn zone_count(shared: &SharedState) -> usize {
    shared
        .patch()
        .map(|patch| patch.zones.len())
        .unwrap_or(1)
        .max(1)
}

/// The current zone as the ZONE tooltip shows it: its place in the patch and, when the patch is loaded, its root
/// frequency and key range.
fn zone_value_text(shared: &SharedState) -> String {
    let count = zone_count(shared);
    let current = usize::from(shared.zone()).min(count.saturating_sub(1));
    let Some(patch) = shared.patch() else {
        return format!("Zone {} of {}", current + 1, count);
    };
    let Some(zone) = patch.zones.get(current) else {
        return format!("Zone {} of {}", current + 1, count);
    };
    format!(
        "Zone {} of {}: keys {} - {}, root {:.1} Hz, level {:.0}%",
        current + 1,
        count,
        key_name(zone.key_low),
        key_name(zone.key_high),
        zone.root_hz,
        zone.level * 100.0
    )
}

/// How many zones of the playing patch have no sound behind them — a file that has gone, or one that cannot be read.
///
/// An empty sample *is* the missing zone (`patch_library::build_zones` publishes one), so the count is the patch's own; a
/// factory patch never has one.
fn missing_count(shared: &SharedState) -> usize {
    shared
        .patch()
        .map(|patch| {
            patch
                .zones
                .iter()
                .filter(|zone| zone.sample.is_empty())
                .count()
        })
        .unwrap_or(0)
}

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past the test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("sampler-knob", slot_index))
}
/// Draw the sampler's face: the tone row above the one ADSR/LFO box row, the shared performance row with the patch select in
/// its open middle, and the shared row's own controls.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let performance = std::sync::Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    // The knob band: six dials, then `ZONE`. Its cell count is the catalogue's, and the seventh is `ZONE`'s because the band
    // has exactly seven and this machine has exactly seven knobs.
    let tone_cells = tone_cells(l);
    for (slot, knob_of) in dials().enumerate() {
        let Some(cell) = tone_cells.get(slot).copied() else {
            break;
        };
        let slot_index = knob_of.index();
        let (shown, automated) = face::tone_value(state, knob_of);
        let before = state.knobs[slot_index];
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let mut scratch = shown;
        let value = if learning || automated {
            &mut scratch
        } else {
            &mut state.knobs[slot_index]
        };
        let response = knob::knob(
            &mut cell_ui,
            tone_knob_id(slot_index),
            knob_of.label(shared),
            value,
            diameter,
            p,
        );
        if automated {
            face::paint_automated(ui.painter(), tone.face, s, p);
        }
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob_of),
            target,
            || {
                format!(
                    "{}{}",
                    knob_of.value_text(shown),
                    if automated { " (automated)" } else { "" }
                )
            },
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-sampler-knob-{slot_index}"),
                cell,
                target,
            );
            continue;
        }
        if !automated {
            knob_of.publish(shared, state.knobs[slot_index]);
            if state.knobs[slot_index] != before {
                state.dirty = true;
            }
        }
    }
    draw_zone(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "sampler-amp-knob");

    // The ADSR/LFO boxes share the row under the tone dials; the patch heading sits in the DEVICE box's heading column.
    let heading = heading_cell(l);
    draw_heading(state, shared, ui, heading, s, p);
    row_lfo::draw(state, shared, ui, l, s, p, "sampler-lfo");
    // The three performance sections: A sampler plays the same `Pattern` and takes notes from the same keyboard, so
    // `OCT -`/`OCT +`, `CLEAR`, `RANDOM`, `SHUFFLE`, `DENSITY` and `SCALE` already mean something here.
    row_perform::draw(state, shared, ui, l, s, p);
    // The DEVICE box's top row holds the shared `STRETCH` and `QUALITY` keys.
    sample_stretch::draw(
        state,
        shared,
        ui,
        sample_stretch::stretch_cell(l),
        s,
        p,
        learning,
    );
    sample_stretch::draw_quality(
        state,
        shared,
        ui,
        sample_stretch::quality_cell(l),
        s,
        p,
        learning,
    );
}

/// The `ZONE` selector: which zone of the patch a key outside its map falls back to.
///
/// The value is read back from the state each frame and written on change, so a learned controller and the hand meet in one
/// place — the `ZONE` atomic — exactly as the `SHUFFLE` dial does. A one-zone patch has no travel, so the keys clamp and the
/// selector sits at `01`.
fn draw_zone(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = zone_cell(l);
    let count = zone_count(shared);
    let before = usize::from(shared.zone()).min(count.saturating_sub(1));
    let text = stepper::number_text(before);
    let learning = learn::active(state.learn);
    let device = state.face_device();
    let target = crate::midi::performance::PerformanceTarget::Zone { device };
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: ZONE_SELECTOR_ID,
            caption: "ZONE",
            control: tips::Control::SamplerZone,
            target: Some(target),
        },
        || zone_value_text(shared),
        |painter, rect| display::paint_display(painter, rect, &text, "", s, p),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = std::sync::Arc::clone(&state.performance);
        super::controls::learn_pick(ui, state, &performance, "learn-sampler-zone", cell, target);
    } else if let Some(delta) = delta {
        let next = stepper::stepped(before, delta, count);
        shared.set_zone(next as u8);
        if next != before {
            state.dirty = true;
        }
    }
}

/// What the heading says: the patch's name, and how many of its zones have no sound behind them.
///
/// A missing file is silence in the mix and one notice on the status line, which a player can be looking away from — so the
/// record of it stays on the face for as long as the hole does.
fn heading_text(shared: &SharedState) -> String {
    let name = patch_name(shared);
    match missing_count(shared) {
        0 => name,
        missing => format!("{name} ({missing} MISSING)"),
    }
}

/// The patch heading: the name of the patch playing, and the door to the card.
fn draw_heading(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    s: f32,
    p: &theme::Palette,
) {
    // Fitted to its cell rather than cut by the clip rect, and measured by the painter: this is one of the two users of the
    // bundled font's ellipsis, and a name too long for its cell is exactly what that mark is for.
    //
    // The plate is a key's face and the name is **not** a key's legend: `transport_button` draws a legend at `key_font`, which
    // is a word on a key and too large for a phrase on a ninth of the band. So the plate, the interact and the hover ring are
    // drawn here at the font the name was measured in, which is what makes fitting worth doing at all.
    let font = theme::legend(11.0 * s);
    let name = text::fit(
        ui.painter(),
        &heading_text(shared),
        font.clone(),
        cell.width() - 12.0 * s,
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        cell,
        transport::key_scale(cell),
        state.sampler_card,
        p,
    );
    painter.text(
        cell.center(),
        egui::Align2::CENTER_CENTER,
        &name,
        font,
        p.silkscreen,
    );
    let clicked = ui
        .interact(
            cell,
            ui.scope_id().with("sampler-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("sampler-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::SamplerPatch);
    if clicked {
        // There is room for one card, and opening this one puts the others away — the rule every card's door keeps.
        state.put_cards_away();
        state.sampler_card = true;
        state.sampler_card_scroll = 0;
        // The list of the player's own patches is `main`'s to read: it opens the card, so it is asked for here rather
        // than on every frame a card is up.
        state.sampler_refresh = true;
    }
}

/// The patch card's padding, row height, gap and title height, in design pixels — the device picker's proportions, because the
/// two cards answer the same shape of question ("which one of these?").
pub(crate) const PADDING: f32 = 12.0;
pub(crate) const ROW: f32 = 26.0;
pub(crate) const GAP: f32 = 6.0;
pub(crate) const TITLE: f32 = 26.0;
/// How wide the card is, as a fraction of the panel's width, and the narrowest it may get: wider than the device picker,
/// because a patch's name is a phrase rather than a kind's four letters.
const WIDTH: f32 = 0.46;
/// How far the card is kept from the panel's edges, and the tallest it may get: a card is a card, not the face.
const MARGIN: f32 = 18.0;
const MAX_HEIGHT: f32 = 520.0;
const MIN_WIDTH: f32 = 340.0;

/// The card's rect inside `panel`: centred, as wide as a patch name needs, and as tall as the panel allows.
///
/// The height is the **panel's** and not the row count's. A card sized to its rows cannot hold a list whose length is the
/// player's — and a list that scrolls needs a window of a fixed size to scroll inside. `MAX_HEIGHT` keeps a tall window
/// from putting a card over the whole face.
pub fn card_rect(panel: Rect, s: f32) -> Rect {
    let width = panel.width().mul_add(WIDTH, 0.0).max(MIN_WIDTH * s);
    let height = (panel.height() - 2.0 * MARGIN * s).min(MAX_HEIGHT * s);
    Rect::from_center_size(panel.center(), egui::vec2(width, height))
}

/// One row of the card, and what a click on it means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// One of the sixteen the binary carries.
    Factory(&'static str),
    /// One of the player's own, by name, with a pencil at its right edge.
    Yours(String),
    /// Start a patch from a sample — the card's `NEW PATCH FROM A SAMPLE`.
    NewFromWav,
}

/// What a click on the patch card asked for. The caller turns it into a `device::Request`.
#[derive(Clone, Debug, PartialEq)]
pub enum CardAnswer {
    Play(String),
    NewFromWav,
    /// The pencil on an owned row: adopt the patch and open its edit card.
    Edit(String),
}

/// What a click on the edit card asked for. The caller maps each onto one `device::Request`.
#[derive(Clone, Debug, PartialEq)]
pub enum EditAnswer {
    RenamePatch {
        old: String,
        typed: String,
    },
    AddZone,
    RemoveZone(u8),
    DeletePatch(String),
    SetZoneRange {
        zone: u8,
        edge: patch_library::RangeEdge,
        key: Option<u8>,
    },
    SetZoneRoot {
        zone: u8,
        root_hz: f32,
    },
    SetZoneLevel {
        zone: u8,
        level: f32,
    },
    Trim {
        zone: u8,
        region: Region,
    },
    /// Rewrite the selected zone's stored WAV in place through `normalise::apply`.
    Normalise {
        zone: u8,
        normalise: Normalise,
    },
    /// SAVE writes the draft once and keeps the card open clean.
    SavePatch,
    /// CANCEL dismisses the card and asks main to discard the draft.
    CancelPatch,
}

/// The visible rows, the card's `CLOSE` key, and the headphone button at its top right.
pub struct CardRows {
    pub rows: Vec<Rect>,
    pub prev: Rect,
    pub next: Rect,
    pub close: Rect,
    /// The sampler patch card's audition toggle: a small square key beside the title.
    pub preview: Rect,
    /// The shared synth/break card's filter field, between the title row and the voice rows; `None` on the sampler
    /// card, which keeps its own layout and row count.
    pub filter: Option<Rect>,
}

impl CardRows {
    /// How many whole rows this card has room for — the window the list scrolls inside.
    pub fn visible(&self) -> usize {
        self.rows.len()
    }

    /// Every rect the card draws, for a test that asks whether it fits: the rows, the foot keys, the headphone button
    /// and the filter field when the card has one.
    pub fn all(&self) -> impl Iterator<Item = Rect> + '_ {
        self.rows
            .iter()
            .copied()
            .chain([self.prev, self.next, self.close, self.preview])
            .chain(self.filter)
    }
}

/// Lay the card out: a window of rows, and `CLOSE` under them.
///
/// The count is the **window's** and not the list's: the list is the player's, the card is the panel's, and which rows are
/// drawn is the card's scroll offset, which the caller owns.
pub fn card_rows(area: Rect, s: f32) -> CardRows {
    card_rows_with_filter(area, s, false)
}

/// Lay the card out, optionally reserving a filter row between the title row and the voice rows.
///
/// The shared synth/break patch card reserves the filter row; the sampler's own card does not, so its geometry and
/// visible row count are unchanged.
pub fn card_rows_with_filter(area: Rect, s: f32, filter: bool) -> CardRows {
    let left = area.left() + PADDING * s;
    let width = area.width() - PADDING * 2.0 * s;
    let mut top = area.top() + (PADDING + TITLE) * s;
    let filter = if filter {
        let rect = Rect::from_min_size(egui::Pos2::new(left, top), egui::vec2(width, ROW * s));
        top = rect.bottom() + GAP * s;
        Some(rect)
    } else {
        None
    };
    let foot = area.top() + area.height() - PADDING * s - ROW * s;
    let fits = ((foot - top) / ((ROW + GAP) * s)).floor().max(1.0) as usize;
    let rows = (0..fits)
        .map(|slot| {
            Rect::from_min_size(
                egui::Pos2::new(left, top + slot as f32 * (ROW + GAP) * s),
                egui::vec2(width, ROW * s),
            )
        })
        .collect();
    let close = Rect::from_min_size(
        egui::Pos2::new(area.right() - PADDING * s - 80.0 * s, foot),
        egui::vec2(80.0 * s, ROW * s),
    );
    let prev = Rect::from_min_size(egui::Pos2::new(left, foot), egui::vec2(64.0 * s, ROW * s));
    let next = Rect::from_min_size(
        egui::Pos2::new(prev.right() + GAP * s, foot),
        egui::vec2(64.0 * s, ROW * s),
    );
    let preview = Rect::from_min_size(
        egui::Pos2::new(
            area.right() - PADDING * s - TITLE * s,
            area.top() + PADDING * s,
        ),
        egui::vec2(TITLE * s, (TITLE - GAP) * s),
    );
    CardRows {
        rows,
        prev,
        next,
        close,
        preview,
        filter,
    }
}

/// The pencil's hit rect at the right edge of an owned patch row.
pub fn pencil_rect(row: Rect, s: f32) -> Rect {
    let size = (row.height() * 0.62).max(6.0);
    let inset = (6.0 * s).min(row.width() * 0.2);
    Rect::from_center_size(
        egui::pos2(row.right() - inset - size / 2.0, row.center().y),
        egui::vec2(size, size),
    )
}

/// A small pencil, drawn with egui shapes and never a glyph: a diagonal body, a triangular tip and an eraser cap.
fn paint_pencil(painter: &egui::Painter, rect: Rect, s: f32, p: &theme::Palette) {
    let a = egui::pos2(
        rect.left() + rect.width() * 0.18,
        rect.bottom() - rect.height() * 0.18,
    );
    let b = egui::pos2(
        rect.right() - rect.width() * 0.28,
        rect.top() + rect.height() * 0.28,
    );
    let direction = (b - a).normalized();
    let side = egui::vec2(-direction.y, direction.x) * (rect.width() * 0.14);
    let stroke = egui::Stroke::new((1.5 * s).max(1.0), p.silkscreen);
    painter.add(eframe::egui::Shape::line_segment([a, b], stroke));
    let tip = b + direction * (rect.width() * 0.22);
    painter.add(eframe::egui::Shape::convex_polygon(
        vec![b - side, b + side, tip],
        p.silkscreen,
        egui::Stroke::NONE,
    ));
    painter.add(eframe::egui::Shape::line_segment(
        [a - side, a + side],
        stroke,
    ));
}

/// How many pages a list of `total` rows needs in a window of `fits` rows.
pub fn page_count(total: usize, fits: usize) -> usize {
    if fits == 0 {
        1
    } else {
        total.div_ceil(fits).max(1)
    }
}

/// Zero-based page index for a window that starts at `scroll`.
pub fn page_of(scroll: usize, fits: usize) -> usize {
    scroll.checked_div(fits).unwrap_or(0)
}

/// The window start of `page`, clamped to the last page.
pub fn page_start(page: usize, fits: usize, pages: usize) -> usize {
    page.min(pages.saturating_sub(1)) * fits
}

/// Move one page forward or back from the current window start.
pub fn turn_page(scroll: usize, fits: usize, pages: usize, forward: bool) -> usize {
    if pages <= 1 || fits == 0 {
        return 0;
    }
    let page = page_of(scroll, fits).min(pages - 1);
    let next = if forward {
        (page + 1).min(pages - 1)
    } else {
        page.saturating_sub(1)
    };
    page_start(next, fits, pages)
}

/// The card's page readout, one-based.
pub fn page_readout(ui: &Ui, label: Rect, page: usize, pages: usize, s: f32) {
    ui.painter().text(
        label.center(),
        egui::Align2::CENTER_CENTER,
        format!("PAGE {} / {}", page.min(pages - 1) + 1, pages),
        theme::legend(10.0 * s),
        theme::BLACK.silkscreen,
    );
}

/// Paint the patch picker and answer whatever a click meant. The caller turns an answer into a `device::Request`.
///
/// The list is your patches (each with a pencil), `NEW PATCH FROM A SAMPLE`, then the sixteen that ship. Its length is the
/// player's, so the card shows a **window** of it and the wheel moves that window. A row click picks the patch; a pencil
/// click asks `main` to adopt it and open the edit card.
#[must_use]
pub fn patch_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel: Rect,
    s: f32,
) -> Option<CardAnswer> {
    if !state.sampler_card {
        return None;
    }
    // The audition follows the row the pointer is on; a fresh frame off every row leaves no patch hovered.
    state.sampler_hover = None;
    let area = card_rect(panel, s);
    let rows = card_rows(area, s);
    let p = &theme::BLACK;
    let shield = super::modal::shield(ui, ui.max_rect(), "sampler-patch-shield");
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            egui::Pos2::new(area.left() + PADDING * s, area.top() + PADDING * s),
            egui::Align2::LEFT_TOP,
            "PATCH",
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }
    let audition = ui.interact(
        rows.preview,
        ui.scope_id().with("sampler-patch-audition"),
        egui::Sense::click(),
    );
    tips::hover(&audition, state.tooltips, tips::Control::SamplerAudition);
    if audition.clicked() {
        state.sampler_preview = !state.sampler_preview;
        if !state.sampler_preview {
            state.sampler_audition = None;
            state.global.set_preview(None);
        }
    }
    paint_headphones(ui.painter(), rows.preview, s, state.sampler_preview, p);
    if audition.hovered() {
        theme::key_ring(
            ui.painter(),
            rows.preview,
            transport::key_scale(rows.preview),
            state.sampler_preview,
            p,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let current = patch_name(shared);
    let mut list: Vec<Row> = state
        .sampler_patches
        .iter()
        .cloned()
        .map(Row::Yours)
        .collect();
    list.push(Row::NewFromWav);
    list.extend(
        sampler_patches::PATCHES
            .iter()
            .map(|spec| Row::Factory(spec.name)),
    );

    let fits = rows.visible();
    let pages = page_count(list.len(), fits);
    let last = page_start(pages - 1, fits, pages);
    state.sampler_card_scroll = state.sampler_card_scroll.min(last);
    if ui.rect_contains_pointer(area) {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let step: isize = if wheel > 0.0 { -1 } else { 1 };
            state.sampler_card_scroll =
                (state.sampler_card_scroll as isize + step).clamp(0, last as isize) as usize;
        }
    }
    let first = state.sampler_card_scroll;

    let mut answer = None;
    for (slot, rect) in rows.rows.iter().enumerate() {
        let Some(row) = list.get(first + slot) else {
            break;
        };
        let (label, id, lit) = match row {
            Row::Factory(name) => (
                (*name).to_string(),
                format!("sampler-patch-factory-{name}"),
                current.as_str() == *name,
            ),
            Row::Yours(name) => (
                name.clone(),
                format!("sampler-patch-yours-{name}"),
                current.as_str() == name.as_str(),
            ),
            Row::NewFromWav => (
                "NEW PATCH FROM A SAMPLE".to_string(),
                "sampler-patch-new".to_string(),
                false,
            ),
        };
        let key = transport::card_button(ui, &id, *rect, &label, lit);
        tips::hover_with(&key, state.tooltips, tips::Control::SamplerPatch, None);
        // Hovering a row records it for the audition's service half; it does not turn the audition on by itself, and
        // the import row is a door rather than a patch.
        if ui.rect_contains_pointer(*rect) {
            state.sampler_hover = match row {
                Row::Factory(name) => Some((*name).to_string()),
                Row::Yours(name) => Some(name.clone()),
                Row::NewFromWav => None,
            };
        }
        let mut pencil_clicked = false;
        if let Row::Yours(name) = row {
            let pencil = pencil_rect(*rect, s);
            paint_pencil(ui.painter(), pencil, s, p);
            let response = ui.interact(
                pencil,
                ui.scope_id().with(format!("sampler-patch-edit-{name}")),
                egui::Sense::click(),
            );
            tips::hover(&response, state.tooltips, tips::Control::SamplerEdit);
            if response.clicked() {
                pencil_clicked = true;
                answer = Some(CardAnswer::Edit(name.clone()));
            }
        }
        if key.clicked() && !pencil_clicked {
            answer = Some(match row {
                Row::Factory(name) => CardAnswer::Play((*name).to_string()),
                Row::Yours(name) => CardAnswer::Play(name.clone()),
                Row::NewFromWav => CardAnswer::NewFromWav,
            });
        }
    }

    let prev = transport::card_button(ui, "sampler-patch-prev", rows.prev, "PREV", false);
    tips::hover(&prev, state.tooltips, tips::Control::CardPrev);
    let next = transport::card_button(ui, "sampler-patch-next", rows.next, "NEXT", false);
    tips::hover(&next, state.tooltips, tips::Control::CardNext);
    let page_label = Rect::from_min_max(
        egui::Pos2::new(rows.next.right() + 4.0 * s, rows.next.top()),
        egui::Pos2::new(rows.close.left() - 4.0 * s, rows.next.bottom()),
    );
    page_readout(
        ui,
        page_label,
        page_of(state.sampler_card_scroll, fits),
        pages,
        s,
    );
    if prev.clicked() {
        state.sampler_card_scroll = turn_page(state.sampler_card_scroll, fits, pages, false);
    }
    if next.clicked() {
        state.sampler_card_scroll = turn_page(state.sampler_card_scroll, fits, pages, true);
    }
    let close = transport::card_button(ui, "sampler-patch-close", rows.close, "CLOSE", false);
    tips::hover(&close, state.tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        state.close_sampler_card();
        return None;
    }
    if answer.is_some() {
        state.close_sampler_card();
    }
    answer
}

/// The patch library's audition, the disk half `main` runs once a frame: while the card is up and its headphone button
/// is on, audition the patch row the pointer is on (`sampler_hover`, recorded by [`patch_card`]) and publish its first
/// sounding zone's sample as the preview. Switching the button off, leaving the rows, or closing the card clears it;
/// the same patch is not republished every frame.
///
/// Only that one zone is decoded, through [`patch_library::preview_sample_for_kind`], and the decoded `Arc` is cached per
/// patch name and rate on the panel, so sweeping the pointer across the list does not re-decode. A hovered patch that is
/// the loaded one reuses the loaded patch's own zone `Arc` instead. `dir` is the `<data>/patches` root.
pub fn service_preview(
    state: &mut PanelState,
    shared: &SharedState,
    rate: Option<f32>,
    dir: &Path,
) {
    let wanted = if state.sampler_card && state.sampler_preview {
        state.sampler_hover.clone()
    } else {
        None
    };
    if wanted == state.sampler_audition {
        return;
    }
    state.sampler_audition = wanted.clone();
    let Some(name) = wanted else {
        state.global.set_preview(None);
        return;
    };
    let Some(rate) = rate else {
        state.global.set_preview(None);
        return;
    };
    let sample = audition_sample(state, shared, &name, rate, dir);
    state.global.set_preview(sample);
}

/// The sample the audition publishes for `name`: the loaded patch's own first sounding zone `Arc` when `name` is the
/// loaded patch, else the cached decode for that name and rate, else one zone decoded through
/// [`patch_library::preview_sample_for_kind`] and cached. `dir` is the `<data>/patches` root.
fn audition_sample(
    state: &mut PanelState,
    shared: &SharedState,
    name: &str,
    rate: f32,
    dir: &Path,
) -> Option<Arc<[f32]>> {
    if let Some(patch) = shared.patch()
        && patch.name == name
        && let Some(sample) = first_sounding_zone(&patch)
    {
        return Some(sample);
    }
    let key = (name.to_string(), rate.to_bits());
    if let Some(sample) = state.sampler_audition_cache.get(&key) {
        return Some(Arc::clone(sample));
    }
    let mut problems = Vec::new();
    let sample =
        patch_library::preview_sample_for_kind(dir, shared.kind, name, rate, &mut problems);
    if let Some(sample) = &sample {
        state.sampler_audition_cache.insert(key, Arc::clone(sample));
    }
    sample
}

/// The first zone of `patch` with audio behind it — the sample the audition publishes for a loaded patch.
fn first_sounding_zone(patch: &acid_core::sampler::Patch) -> Option<Arc<[f32]>> {
    patch
        .zones
        .iter()
        .find(|zone| !zone.sample.is_empty())
        .map(|zone| Arc::clone(&zone.sample))
}

/// A small pair of headphones, drawn with egui shapes and never a glyph: an arched band and two ear cups.
fn paint_headphones(painter: &egui::Painter, rect: Rect, s: f32, lit: bool, p: &theme::Palette) {
    theme::key_face(painter, rect, transport::key_scale(rect), lit, p);
    let ink = if lit { p.lit_ink } else { p.silkscreen };
    let inset = rect.width() * 0.24;
    let left = rect.left() + inset;
    let right = rect.right() - inset;
    let radius = ((right - left) / 2.0).max(1.0);
    let cx = rect.center().x;
    let ear_top = rect.top() + rect.height() * 0.5;
    let ear_bottom = rect.bottom() - rect.height() * 0.2;
    let steps = 12;
    let band: Vec<egui::Pos2> = (0..=steps)
        .map(|step| {
            let angle = std::f32::consts::PI + std::f32::consts::PI * step as f32 / steps as f32;
            egui::pos2(cx + radius * angle.cos(), ear_top + radius * angle.sin())
        })
        .collect();
    painter.add(eframe::egui::Shape::line(
        band,
        egui::Stroke::new((1.5 * s).max(1.0), ink),
    ));
    for side in [-1.0_f32, 1.0] {
        let x = cx + side * radius;
        let cup = Rect::from_min_max(
            egui::pos2(x - radius * 0.3, ear_top - radius * 0.05),
            egui::pos2(x + radius * 0.3, ear_bottom),
        );
        painter.rect_filled(cup, 2.0 * s, ink);
    }
}

/// The nearest rising zero crossing to `position` within one period of `period`, or `None` when the wave has none.
fn nearest_rising(
    sample: &[f32],
    position: f32,
    period: f32,
    minimum: f32,
    maximum: f32,
) -> Option<f32> {
    if sample.len() < 2 {
        return None;
    }
    let radius = period.ceil() as i64;
    let centre = position.round() as i64;
    let low = (centre - radius).max(1);
    let high = (centre + radius).min(sample.len() as i64 - 1);
    let mut best: Option<f32> = None;
    let mut best_distance = f32::INFINITY;
    for at in low..=high {
        let at = at as usize;
        if sample[at - 1] <= 0.0 && sample[at] > 0.0 {
            let candidate = at as f32;
            if candidate >= minimum && candidate <= maximum {
                let distance = (candidate - position).abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Some(candidate);
                }
            }
        }
    }
    best
}

/// The patch edit card: title/`RENAME`, the zone list window, the add/delete row, the zone controls, the wave/readout and
/// the trim keys — one card and one layout for everything a patch of the player's owns.
#[must_use]
pub fn edit_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel: Rect,
    s: f32,
) -> Option<EditAnswer> {
    let open_name = state.sampler_edit.as_ref().map(|edit| edit.patch.clone())?;
    let device = state.sampler_edit.as_ref().expect("checked above").device;
    let selected_number = state
        .strip
        .cells
        .get(
            state
                .strip
                .selected
                .min(state.strip.cells.len().saturating_sub(1)),
        )
        .map(|cell| cell.number);
    let Some(patch) = shared.patch() else {
        state.close_edit_card();
        return Some(EditAnswer::CancelPatch);
    };
    if !state.showing_kind().has_patch()
        || patch.name != open_name
        || sampler_patches::ships(&patch.name)
        || selected_number != Some(device)
    {
        state.close_edit_card();
        return Some(EditAnswer::CancelPatch);
    }
    let layout = edit_layout(panel, s);
    let p = &theme::BLACK;
    let shield = super::modal::shield(ui, ui.max_rect(), "sampler-edit-shield");
    // A click on the card's non-control surface is the card's, not the shield's; later controls still win their own
    // clicks because they are registered after this one.
    let _card_surface = ui.interact(
        layout.area,
        ui.scope_id().with("sampler-edit-card-surface"),
        egui::Sense::click(),
    );
    let tooltips = state.tooltips;
    let mut answer = None;
    let mut close_requested = false;
    let mut notice: Option<String> = None;
    let mut preview_start: Option<String> = None;
    let mut preview_release = false;
    let zone_count = patch.zones.len();
    let selected = if zone_count == 0 {
        None
    } else {
        Some(usize::from(shared.zone()).min(zone_count - 1))
    };
    {
        let edit = state.sampler_edit.as_mut().expect("checked above");
        if let Some(selected) = selected {
            if usize::from(edit.zone) != selected {
                edit.zone = selected as u8;
                edit.preview = None;
                edit.last_loop = None;
                edit.delete_zone_armed = false;
                edit.trim_editing = false;
            }
        } else {
            edit.delete_zone_armed = false;
        }
        {
            let painter = ui.painter();
            theme::raised_face(painter, layout.area, theme::CARD_CORNER, s);
        }

        if edit.renaming.is_some() {
            {
                let painter = ui.painter();
                painter.rect_filled(layout.rename_field, 3.0 * s, p.well);
                painter.rect_stroke(
                    layout.rename_field,
                    3.0 * s,
                    p.silkscreen_stroke(s),
                    egui::StrokeKind::Inside,
                );
            }
            let field_id = ui.scope_id().with("sampler-edit-rename-field");
            let field = ui.put(
                layout.rename_field,
                egui::TextEdit::singleline(edit.renaming.as_mut().expect("checked above"))
                    .id(field_id)
                    .hint_text("patch name")
                    .frame(egui::Frame::NONE)
                    .text_color(p.text)
                    .align(egui::Align2::LEFT_CENTER)
                    .font(theme::legend(12.0 * s))
                    .margin(egui::Margin::symmetric(6, 2))
                    .desired_width(layout.rename_field.width()),
            );
            if edit.rename_focus && !field.has_focus() {
                field.request_focus();
                edit.rename_focus = false;
            }
            let enter = ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));
            let escape = ui.input(|input| input.key_pressed(eframe::egui::Key::Escape));
            if escape && (field.has_focus() || field.lost_focus()) {
                edit.renaming = None;
                edit.rename_focus = false;
            } else if field.lost_focus() || (field.has_focus() && enter) {
                let typed = edit.renaming.take().unwrap_or_default();
                edit.rename_focus = false;
                answer = Some(EditAnswer::RenamePatch {
                    old: edit.patch.clone(),
                    typed,
                });
            }
        } else {
            {
                let painter = ui.painter();
                let font = theme::legend(13.0 * s);
                let prefix = "EDIT  ";
                let measure = |line: &str| {
                    painter
                        .layout_no_wrap(line.to_string(), font.clone(), p.silkscreen)
                        .rect
                        .width()
                };
                let remaining = (layout.title.width() - measure(prefix)).max(0.0);
                let fitted = text::fit(painter, &edit.patch, font.clone(), remaining);
                painter.text(
                    egui::pos2(layout.title.left(), layout.title.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("{prefix}{fitted}"),
                    font,
                    p.silkscreen,
                );
            }
            let rename =
                transport::card_button(ui, "sampler-edit-rename", layout.rename, "RENAME", false);
            tips::hover(&rename, tooltips, tips::Control::SamplerRename);
            if rename.clicked() {
                edit.renaming = Some(edit.patch.clone());
                edit.rename_focus = true;
            }
            let cancel =
                transport::card_button(ui, "sampler-edit-cancel", layout.cancel, "CANCEL", false);
            tips::hover(&cancel, tooltips, tips::Control::SamplerCancel);
            if cancel.clicked() {
                answer = Some(EditAnswer::CancelPatch);
                close_requested = true;
            }
            let save =
                transport::card_button(ui, "sampler-edit-save", layout.save, "SAVE", edit.dirty);
            tips::hover(&save, tooltips, tips::Control::SamplerSave);
            if save.clicked() {
                answer = Some(EditAnswer::SavePatch);
            }
        }

        let max_scroll = zone_count.saturating_sub(ZONE_ROWS);
        edit.scroll = edit.scroll.min(max_scroll);
        if ui.rect_contains_pointer(layout.zone_window) {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel != 0.0 && max_scroll > 0 {
                let step: isize = if wheel > 0.0 { -1 } else { 1 };
                edit.scroll = (edit.scroll as isize + step).clamp(0, max_scroll as isize) as usize;
            }
        }
        {
            let painter = ui.painter();
            painter.rect_filled(layout.zone_window, 2.0 * s, p.well);
            painter.rect_stroke(
                layout.zone_window,
                2.0 * s,
                p.silkscreen_stroke(s),
                egui::StrokeKind::Inside,
            );
            painter.text(
                egui::pos2(layout.zone_caption.left(), layout.zone_caption.center().y),
                egui::Align2::LEFT_CENTER,
                "ZONES",
                theme::legend(10.0 * s),
                p.silkscreen_dim,
            );
        }
        if zone_count == 0 {
            let painter = ui.painter();
            painter.text(
                egui::pos2(
                    layout.zone_window.center().x,
                    layout.zone_window.center().y + layout.zone_caption.height() * 0.5,
                ),
                egui::Align2::CENTER_CENTER,
                "NO ZONES",
                theme::legend(10.0 * s),
                p.silkscreen_dim,
            );
        }
        let first = edit.scroll;
        for slot in 0..ZONE_ROWS {
            let Some(rect) = layout.zone_row(slot) else {
                break;
            };
            let Some((index, zone)) = patch.zones.iter().enumerate().skip(first).nth(slot) else {
                break;
            };
            let is_selected = selected == Some(index);
            {
                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    2.0 * s,
                    if is_selected {
                        p.panel_raised
                    } else {
                        p.key_face
                    },
                );
                painter.rect_stroke(
                    rect,
                    2.0 * s,
                    p.silkscreen_stroke(s),
                    egui::StrokeKind::Inside,
                );
                let label = format!(
                    "ZONE {}  {} - {}  {} {:.0} Hz  {:.0}%",
                    index + 1,
                    key_name(zone.key_low),
                    key_name(zone.key_high),
                    crate::pitch::note_name(zone.root_hz),
                    zone.root_hz,
                    zone.level * 100.0
                );
                let font = theme::legend(10.0 * s);
                let fitted = text::fit(
                    painter,
                    &label,
                    font.clone(),
                    (rect.width() - 8.0 * s).max(0.0),
                );
                painter.text(
                    egui::pos2(rect.left() + 4.0 * s, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    fitted,
                    font,
                    if is_selected { p.lit_ink } else { p.silkscreen },
                );
            }
            let response = ui.interact(
                rect,
                ui.scope_id().with(format!("sampler-edit-zone-{index}")),
                egui::Sense::click(),
            );
            if response.clicked() {
                shared.set_zone(index as u8);
                edit.delete_zone_armed = false;
            }
        }

        let add_zone = transport::card_button(
            ui,
            "sampler-edit-add-zone",
            layout.add_zone,
            "+ ADD A ZONE",
            false,
        );
        tips::hover(&add_zone, tooltips, tips::Control::SamplerAddZone);
        if add_zone.clicked() {
            answer = Some(EditAnswer::AddZone);
        }
        let delete_zone = transport::card_button(
            ui,
            "sampler-edit-delete-zone",
            layout.delete_zone,
            "DELETE ZONE",
            edit.delete_zone_armed,
        );
        tips::hover(&delete_zone, tooltips, tips::Control::SamplerDeleteZone);
        if delete_zone.clicked()
            && let Some(selected) = selected
        {
            if edit.delete_zone_armed {
                edit.delete_zone_armed = false;
                answer = Some(EditAnswer::RemoveZone(selected as u8));
            } else {
                edit.delete_zone_armed = true;
            }
        }

        let delete_patch = transport::card_button(
            ui,
            "sampler-edit-delete-patch",
            layout.delete_patch,
            "DELETE PATCH",
            edit.delete_patch_armed,
        );
        tips::hover(&delete_patch, tooltips, tips::Control::SamplerDeletePatch);
        if delete_patch.clicked() {
            if edit.delete_patch_armed {
                edit.delete_patch_armed = false;
                answer = Some(EditAnswer::DeletePatch(open_name.clone()));
                close_requested = true;
            } else {
                edit.delete_patch_armed = true;
            }
        }

        if let Some(selected) = selected {
            let zone = &patch.zones[selected];
            let zone_u8 = selected as u8;
            paint_edit_value(
                ui,
                layout.low_value,
                &format!("RANGE low {}", key_name(zone.key_low)),
                s,
                p,
            );
            paint_edit_value(
                ui,
                layout.high_value,
                &format!("high {}", key_name(zone.key_high)),
                s,
                p,
            );
            let low_fixed = zone.key_low == 0;
            let high_fixed = zone.key_high == 127;
            if edit_key(
                ui,
                "sampler-edit-low-minus",
                layout.low_minus,
                "-",
                false,
                tooltips,
                tips::Control::RangeLowMinus,
            ) && !low_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::Low,
                    key: Some(zone.key_low.saturating_sub(1)),
                });
            }
            if edit_key(
                ui,
                "sampler-edit-low-plus",
                layout.low_plus,
                "+",
                false,
                tooltips,
                tips::Control::RangeLowPlus,
            ) && !low_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::Low,
                    key: Some(zone.key_low.saturating_add(1).min(127)),
                });
            }
            if edit_key(
                ui,
                "sampler-edit-low-auto",
                layout.low_auto,
                "AUTO",
                false,
                tooltips,
                tips::Control::RangeLowAuto,
            ) && !low_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::Low,
                    key: None,
                });
            }
            if edit_key(
                ui,
                "sampler-edit-high-minus",
                layout.high_minus,
                "-",
                false,
                tooltips,
                tips::Control::RangeHighMinus,
            ) && !high_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::High,
                    key: Some(zone.key_high.saturating_sub(1)),
                });
            }
            if edit_key(
                ui,
                "sampler-edit-high-plus",
                layout.high_plus,
                "+",
                false,
                tooltips,
                tips::Control::RangeHighPlus,
            ) && !high_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::High,
                    key: Some(zone.key_high.saturating_add(1).min(127)),
                });
            }
            if edit_key(
                ui,
                "sampler-edit-high-auto",
                layout.high_auto,
                "AUTO",
                false,
                tooltips,
                tips::Control::RangeHighAuto,
            ) && !high_fixed
            {
                answer = Some(EditAnswer::SetZoneRange {
                    zone: zone_u8,
                    edge: patch_library::RangeEdge::High,
                    key: None,
                });
            }

            paint_edit_value(
                ui,
                layout.root_value,
                &format!(
                    "ROOT {} {:.0} Hz",
                    crate::pitch::note_name(zone.root_hz),
                    zone.root_hz
                ),
                s,
                p,
            );
            if edit_key(
                ui,
                "sampler-edit-root-minus",
                layout.root_minus,
                "-",
                false,
                tooltips,
                tips::Control::RootMinus,
            ) {
                answer = Some(EditAnswer::SetZoneRoot {
                    zone: zone_u8,
                    root_hz: zone.root_hz * 2f32.powf(-1.0 / 12.0),
                });
            }
            if edit_key(
                ui,
                "sampler-edit-root-plus",
                layout.root_plus,
                "+",
                false,
                tooltips,
                tips::Control::RootPlus,
            ) {
                answer = Some(EditAnswer::SetZoneRoot {
                    zone: zone_u8,
                    root_hz: zone.root_hz * 2f32.powf(1.0 / 12.0),
                });
            }

            paint_edit_value(
                ui,
                layout.level_value,
                &format!("LEVEL {:.0}%", zone.level * 100.0),
                s,
                p,
            );
            if edit_key(
                ui,
                "sampler-edit-level-minus",
                layout.level_minus,
                "-",
                false,
                tooltips,
                tips::Control::LevelMinus,
            ) {
                let next = (zone.level - 0.05).clamp(0.0, 1.0);
                if (next - zone.level).abs() > 1e-6 {
                    answer = Some(EditAnswer::SetZoneLevel {
                        zone: zone_u8,
                        level: next,
                    });
                }
            }
            if edit_key(
                ui,
                "sampler-edit-level-plus",
                layout.level_plus,
                "+",
                false,
                tooltips,
                tips::Control::LevelPlus,
            ) {
                let next = (zone.level + 0.05).clamp(0.0, 1.0);
                if (next - zone.level).abs() > 1e-6 {
                    answer = Some(EditAnswer::SetZoneLevel {
                        zone: zone_u8,
                        level: next,
                    });
                }
            }
        }

        {
            let painter = ui.painter();
            painter.text(
                egui::pos2(
                    layout.note_field.left() - 6.0 * s,
                    layout.note_field.center().y,
                ),
                egui::Align2::RIGHT_CENTER,
                "NOTE",
                theme::legend(10.0 * s),
                p.silkscreen,
            );
            painter.rect_filled(layout.note_field, 3.0 * s, p.well);
            painter.rect_stroke(
                layout.note_field,
                3.0 * s,
                p.silkscreen_stroke(s),
                egui::StrokeKind::Inside,
            );
        }
        let note_id = ui.scope_id().with("sampler-edit-note-field");
        let note_field = ui.put(
            layout.note_field,
            egui::TextEdit::singleline(&mut edit.preview_note)
                .id(note_id)
                .hint_text("C3")
                .frame(egui::Frame::NONE)
                .text_color(p.text)
                .align(egui::Align2::LEFT_CENTER)
                .font(theme::legend(12.0 * s))
                .margin(egui::Margin::symmetric(6, 2))
                .desired_width(layout.note_field.width()),
        );
        if edit.note_focus && !note_field.has_focus() {
            note_field.request_focus();
            edit.note_focus = false;
        }
        let enter_pressed = ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));
        let enter_down = ui.input(|input| input.key_down(eframe::egui::Key::Enter));
        if enter_pressed && (note_field.has_focus() || note_field.lost_focus()) {
            edit.enter_preview = true;
            edit.note_focus = true;
            preview_start = Some(edit.preview_note.clone());
        }
        if edit.enter_preview && !enter_down {
            edit.enter_preview = false;
            preview_release = true;
        }
        let preview =
            transport::card_button(ui, "sampler-edit-preview", layout.preview, "PREVIEW", false);
        tips::hover(&preview, tooltips, tips::Control::SamplerPreview);
        let preview_down = preview.is_pointer_button_down_on();
        if preview_down && !edit.button_preview {
            edit.button_preview = true;
            preview_start = Some(edit.preview_note.clone());
        } else if !preview_down && edit.button_preview {
            edit.button_preview = false;
            preview_release = true;
        }

        if let Some(selected) = selected {
            let zone = &patch.zones[selected];
            let zone_u8 = selected as u8;
            if edit.preview == Some(zone.region) {
                edit.preview = None;
            }
            let rate = match shared.status() {
                AudioStatus::Running { sample_rate, .. } => {
                    let rate = sample_rate as f32;
                    edit.rate = Some(rate);
                    rate
                }
                AudioStatus::Starting | AudioStatus::Failed { .. } => edit.rate.unwrap_or(48_000.0),
            };
            let len = zone.sample.len();
            let base = edit.preview.unwrap_or(zone.region);
            if !Handle::shown(base).any(|handle| handle.index() == edit.handle.index()) {
                edit.handle = Handle::Start;
            }
            let visible: Vec<Handle> = Handle::shown(base).collect();
            let grab_width = (HANDLE_GRAB * s).max(6.0);
            let mut order = visible.clone();
            order.sort_by_key(|handle| handle.index() == edit.handle.index());
            for handle in order {
                let x = layout.x_of(handle.value(base), len);
                let grab = Rect::from_center_size(
                    egui::pos2(x, layout.wave.center().y),
                    egui::vec2(grab_width, layout.wave.height()),
                );
                let response = ui.interact(
                    grab,
                    egui::Id::unique(("trim-handle", handle.index())),
                    egui::Sense::click_and_drag(),
                );
                if response.drag_started() {
                    edit.handle = handle;
                }
                if (response.dragged() || response.drag_stopped())
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let value = layout.position_at(pointer.x, len);
                    let current = edit.preview.unwrap_or(base);
                    let next = handle.set(current, value).clamped(len);
                    edit.preview = Some(next);
                    edit.handle = handle;
                }
                if response.drag_stopped()
                    && let Some(region) = edit.preview
                {
                    let region = region.clamped(len);
                    if region != zone.region {
                        answer = Some(EditAnswer::Trim {
                            zone: zone_u8,
                            region,
                        });
                    }
                }
                if response.clicked() {
                    let mut candidates: Vec<Handle> = visible
                        .iter()
                        .copied()
                        .filter(|other| {
                            (layout.x_of(other.value(base), len) - x).abs() <= grab_width * 0.5
                        })
                        .collect();
                    candidates.sort_by_key(|other| other.index());
                    if candidates.len() > 1 {
                        let at = candidates
                            .iter()
                            .position(|other| other.index() == edit.handle.index())
                            .unwrap_or(0);
                        edit.handle = candidates[(at + 1) % candidates.len()];
                    } else {
                        edit.handle = handle;
                    }
                }
            }

            let mut display = edit.preview.unwrap_or(zone.region);
            {
                let painter = ui.painter();
                painter.rect_filled(layout.wave, 2.0 * s, p.well);
                painter.rect_stroke(
                    layout.wave,
                    2.0 * s,
                    p.silkscreen_stroke(s),
                    egui::StrokeKind::Inside,
                );
                if len > 0 {
                    let columns = ((layout.wave.width() / s).round() as usize).max(1);
                    let half = (layout.wave.height() / 2.0 - 2.0 * s).max(0.0);
                    let middle = layout.wave.center().y;
                    let stroke = egui::Stroke::new(
                        (layout.wave.width() / columns as f32).max(1.0),
                        p.silkscreen,
                    );
                    for column in 0..columns {
                        let from = column * len / columns;
                        let to = ((column + 1) * len / columns).max(from + 1).min(len);
                        if from >= to {
                            continue;
                        }
                        let mut low = f32::INFINITY;
                        let mut high = f32::NEG_INFINITY;
                        for value in &zone.sample[from..to] {
                            low = low.min(*value);
                            high = high.max(*value);
                        }
                        let x = layout.wave.left()
                            + (column as f32 + 0.5) / columns as f32 * layout.wave.width();
                        let top = middle - high.clamp(-1.0, 1.0) * half;
                        let bottom = middle - low.clamp(-1.0, 1.0) * half;
                        painter.add(egui::Shape::line_segment(
                            [egui::pos2(x, top), egui::pos2(x, bottom)],
                            stroke,
                        ));
                    }
                }
                for handle in Handle::shown(display) {
                    let x = layout.x_of(handle.value(display), len);
                    let selected = handle.index() == edit.handle.index();
                    let colour = if selected {
                        p.led_accent
                    } else {
                        p.silkscreen_dim
                    };
                    let width = if selected { (2.0 * s).max(1.5) } else { 1.0 };
                    painter.add(egui::Shape::line_segment(
                        [
                            egui::pos2(x, layout.wave.top()),
                            egui::pos2(x, layout.wave.bottom()),
                        ],
                        egui::Stroke::new(width, colour),
                    ));
                }

                for handle in Handle::ALL {
                    let selected = edit.handle == handle
                        && Handle::shown(display).any(|shown| shown == handle);
                    let response = transport::card_button(
                        ui,
                        &format!("trim-handle-key-{}", handle.index()),
                        layout.handle_key(handle),
                        handle.label(),
                        selected,
                    );
                    tips::hover(&response, tooltips, handle.tip());
                    if response.clicked() && Handle::shown(display).any(|shown| shown == handle) {
                        edit.handle = handle;
                    }
                }
                let handle_seconds = edit.handle.value(display) / rate;
                if !edit.trim_editing {
                    edit.trim_time = format!("{handle_seconds:.3}");
                }
                {
                    let painter = ui.painter();
                    painter.text(
                        egui::pos2(
                            layout.time_field.left() - 6.0 * s,
                            layout.time_field.center().y,
                        ),
                        egui::Align2::RIGHT_CENTER,
                        "TIME",
                        theme::legend(10.0 * s),
                        p.silkscreen_dim,
                    );
                    painter.rect_filled(layout.time_field, 3.0 * s, p.well);
                    painter.rect_stroke(
                        layout.time_field,
                        3.0 * s,
                        p.silkscreen_stroke(s),
                        egui::StrokeKind::Inside,
                    );
                }
                let time_id = ui.scope_id().with("sampler-edit-time-field");
                let time_field = ui.put(
                    layout.time_field,
                    egui::TextEdit::singleline(&mut edit.trim_time)
                        .id(time_id)
                        .hint_text("0.000")
                        .frame(egui::Frame::NONE)
                        .text_color(p.text)
                        .align(egui::Align2::LEFT_CENTER)
                        .font(theme::legend(11.0 * s))
                        .margin(egui::Margin::symmetric(5, 2))
                        .desired_width(layout.time_field.width()),
                );
                if time_field.has_focus() && !edit.trim_editing {
                    edit.trim_editing = true;
                    edit.trim_handle = edit.handle;
                    edit.trim_baseline = edit.trim_time.clone();
                }
                let time_enter = ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));
                let commit_time = (time_field.has_focus() && time_enter) || time_field.lost_focus();
                if commit_time && edit.trim_editing {
                    let target = edit.trim_handle;
                    edit.trim_editing = false;
                    if edit.trim_time.trim() != edit.trim_baseline.trim() {
                        match edit.trim_time.trim().parse::<f32>() {
                            Ok(seconds) if seconds.is_finite() && seconds >= 0.0 => {
                                let current = edit.preview.unwrap_or(zone.region);
                                let next = target.set(current, seconds * rate).clamped(len);
                                if next != display {
                                    if let Some(previous) = answer.take() {
                                        edit.deferred = Some(previous);
                                    }
                                    edit.preview = Some(next);
                                    answer = Some(EditAnswer::Trim {
                                        zone: zone_u8,
                                        region: next,
                                    });
                                    display = next;
                                }
                            }
                            _ => {
                                notice = Some("that is not a time in seconds".to_string());
                            }
                        }
                    }
                }
            }

            for key in TrimKey::ALL {
                let lit = match key {
                    TrimKey::Loop => display.sustain.is_some(),
                    TrimKey::Minus
                    | TrimKey::Plus
                    | TrimKey::Snap
                    | TrimKey::Reset
                    | TrimKey::Mash
                    | TrimKey::NormaliseStd
                    | TrimKey::NormaliseMax
                    | TrimKey::Close => false,
                };
                let response = transport::transport_button_fitted(
                    ui,
                    &key.id(),
                    layout.key(key),
                    key.label(),
                    lit,
                    p,
                    None,
                );
                tips::hover(&response, tooltips, key.tip());
                if !response.clicked() {
                    continue;
                }
                let period = rate / zone.root_hz.max(1.0);
                let next = match key {
                    TrimKey::Minus | TrimKey::Plus => {
                        let delta = if key.index() == TrimKey::Minus.index() {
                            -period
                        } else {
                            period
                        };
                        let handle = edit.handle;
                        Some(
                            handle
                                .set(display, handle.value(display) + delta)
                                .clamped(len),
                        )
                    }
                    TrimKey::Snap => {
                        let handle = edit.handle;
                        let bounds = match handle {
                            Handle::Start => Some((0.0, display.end.next_down())),
                            Handle::End => Some((display.start.next_up(), len as f32)),
                            Handle::SustainStart => display
                                .sustain
                                .map(|sustain| (0.0, sustain.end.next_down())),
                            Handle::SustainEnd => display
                                .sustain
                                .map(|sustain| (sustain.start.next_up(), len as f32)),
                        };
                        bounds.and_then(|(low, high)| {
                            nearest_rising(&zone.sample, handle.value(display), period, low, high)
                                .map(|at| handle.set(display, at).clamped(len))
                        })
                    }
                    TrimKey::Loop => {
                        let next = if let Some(sustain) = display.sustain {
                            edit.last_loop = Some(sustain);
                            if edit.handle.index() == Handle::SustainStart.index()
                                || edit.handle.index() == Handle::SustainEnd.index()
                            {
                                edit.handle = Handle::Start;
                            }
                            Region {
                                sustain: None,
                                ..display
                            }
                        } else {
                            let whole = Loop {
                                start: display.start,
                                end: display.end,
                            };
                            let pair = edit
                                .last_loop
                                .filter(|pair| {
                                    pair.start >= display.start
                                        && pair.end <= display.end
                                        && pair.start < pair.end
                                })
                                .unwrap_or(whole);
                            if pair.start < pair.end {
                                edit.last_loop = None;
                                Region {
                                    sustain: Some(pair),
                                    ..display
                                }
                            } else {
                                display
                            }
                        };
                        Some(next.clamped(len))
                    }
                    TrimKey::Reset => {
                        let reset = if zone.sample.is_empty() {
                            Region::whole(0)
                        } else {
                            patch_library::imported_region(&zone.sample, rate, zone.root_hz)
                                .clamped(len)
                        };
                        edit.last_loop = reset.sustain;
                        Some(reset)
                    }
                    TrimKey::Mash => {
                        let seed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|elapsed| elapsed.as_nanos() as u64)
                            .unwrap_or(0);
                        let next = mashed_region(len, seed);
                        edit.last_loop = next.sustain;
                        Some(next)
                    }
                    TrimKey::NormaliseStd => {
                        answer = Some(EditAnswer::Normalise {
                            zone: zone_u8,
                            normalise: Normalise::Standard,
                        });
                        None
                    }
                    TrimKey::NormaliseMax => {
                        answer = Some(EditAnswer::Normalise {
                            zone: zone_u8,
                            normalise: Normalise::Max,
                        });
                        None
                    }
                    TrimKey::Close => {
                        close_requested = true;
                        None
                    }
                };
                if let Some(next) = next {
                    let next = next.clamped(len);
                    if next != display {
                        edit.preview = Some(next);
                        answer = Some(EditAnswer::Trim {
                            zone: zone_u8,
                            region: next,
                        });
                    }
                }
            }
        } else {
            let close = transport::card_button(
                ui,
                "sampler-edit-close",
                layout.key(TrimKey::Close),
                "CLOSE",
                false,
            );
            tips::hover(&close, tooltips, tips::Control::CardClose);
            if close.clicked() {
                close_requested = true;
            }
        }
    }
    if let Some(words) = notice {
        state.notify(words);
    }
    if preview_release {
        state.release_preview(shared);
    }
    if let Some(text) = preview_start {
        state.play_preview(shared, &text);
    }
    if shield.clicked() {
        close_requested = true;
    }
    if close_requested {
        state.close_edit_card();
        if !matches!(answer, Some(EditAnswer::DeletePatch(_))) {
            answer = Some(EditAnswer::CancelPatch);
        }
        return answer;
    }
    if let Some(current) = answer {
        return Some(current);
    }
    state
        .sampler_edit
        .as_mut()
        .and_then(|edit| edit.deferred.take())
}

/// The nearest note name for a compiled MIDI key, the way the range readout spells it.
fn key_name(midi: u8) -> String {
    crate::pitch::note_name(acid_core::pitch::midi_to_hz(f32::from(midi)))
}

/// Paint one readout (range, root, level) left-aligned inside its cell, fitted to the cell.
fn paint_edit_value(ui: &Ui, rect: Rect, text: &str, s: f32, p: &theme::Palette) {
    let painter = ui.painter();
    let font = theme::legend(9.5 * s);
    let fitted = text::fit(painter, text, font.clone(), rect.width().max(0.0));
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        fitted,
        font,
        p.silkscreen,
    );
}

/// Draw one edit-card key with its hover help and answer whether it was clicked.
fn edit_key(
    ui: &mut Ui,
    id: &str,
    rect: Rect,
    label: &str,
    lit: bool,
    tooltips: bool,
    tip: tips::Control,
) -> bool {
    let response = transport::card_button(ui, id, rect, label, lit);
    tips::hover(&response, tooltips, tip);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_knobs_keep_their_stable_egui_ids() {
        for slot in 0..Knob::ALL.len() {
            assert_eq!(tone_knob_id(slot), egui::Id::unique(("sampler-knob", slot)));
        }
    }

    #[test]
    fn the_normalise_keys_have_named_ids_and_close_keeps_its_historical_id() {
        assert_eq!(TrimKey::NormaliseStd.id(), "sampler-edit-key-normalise-std");
        assert_eq!(TrimKey::NormaliseMax.id(), "sampler-edit-key-normalise-max");
        assert_eq!(
            TrimKey::Close.id(),
            "trim-key-6",
            "CLOSE keeps the id it had before the normalise keys were inserted before it"
        );
        let ids: Vec<String> = TrimKey::ALL.iter().map(|key| key.id()).collect();
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        assert_eq!(
            distinct.len(),
            TrimKey::ALL.len(),
            "every trim key has its own id: {ids:?}"
        );
    }
}
