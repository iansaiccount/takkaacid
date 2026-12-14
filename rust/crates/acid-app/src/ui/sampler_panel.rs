//! The sampler's face: the six tone dials and `ZONE`, the two LFOs' row, and the patch heading that opens the card.
//!
//! The 303's rows are not reused. `row_knobs` is the *acid's* — it walks `Knob::ALL` and draws the `WAVEFORM` switch, which a
//! machine whose source is a recording has no control for — and its performance row is the pattern's (octave, clear, random,
//! shuffle, density, scale), where a sampler spends that band on the two LFOs. What the two faces *do* share is the six tone
//! dials' storage: they are `crate::knobs::Knob`'s six, because the sampler's tone is the 303's tone. Naming them again in a
//! `SamplerKnob` enum would be the renaming second list `AGENTS.md`'s sixth rule forbids.
//!
//! **The heading lives in the LFO row's first cell.** The knob band has exactly seven cells and the sampler exactly seven knobs
//! (six dials and `ZONE`), the top band is the instrument's (volume, wordmark, the session, the deck), and the step and switch
//! bands are the pattern's. So the row of controls becomes nine cells — the heading, then four per LFO — which moves nothing that
//! already exists and reads the way the drum face's key row does.

use eframe::egui::{Rect, Ui};

use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::sampler::LFOS;

use crate::knobs::{Kind, Knob};
use crate::sampler_patches;
use crate::state::SharedState;

use super::{PanelState, knob, layout, row_perform, text, theme, tips, transport};

/// One control of one LFO, in the order the row draws them.
///
/// A catalogue, with its order derived and every `match` over it written out: a fifth control would fail to compile in the two
/// places that decide what it is — whether it is a dial and what its help says.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LfoControl {
    /// The destination key: a click cycles `lfo::Dest::ALL`.
    Dest,
    /// The rate dial, the `RATE` knob position.
    Rate,
    /// The shape key: a click cycles `lfo::Shape::ALL`.
    Shape,
    /// The depth dial, the `DEPTH` knob position.
    Depth,
}

impl LfoControl {
    /// Every control of one LFO, in the order the row draws them.
    pub const ALL: [LfoControl; 4] = [
        LfoControl::Dest,
        LfoControl::Rate,
        LfoControl::Shape,
        LfoControl::Depth,
    ];

    /// Where this control sits inside an LFO's four cells.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every control is in ALL")
    }

    /// The caption printed under the cell: the row's four words, the same for both LFOs.
    pub fn label(self) -> &'static str {
        match self {
            LfoControl::Dest => "DEST",
            LfoControl::Rate => "RATE",
            LfoControl::Shape => "SHAPE",
            LfoControl::Depth => "DEPTH",
        }
    }

    /// Whether this control is a dial. Written out, so a control added here says what it is.
    pub fn is_dial(self) -> bool {
        match self {
            LfoControl::Dest | LfoControl::Shape => false,
            LfoControl::Rate | LfoControl::Depth => true,
        }
    }

    /// Its hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            LfoControl::Dest => tips::Control::SamplerLfoDest,
            LfoControl::Rate => tips::Control::SamplerLfoRate,
            LfoControl::Shape => tips::Control::SamplerLfoShape,
            LfoControl::Depth => tips::Control::SamplerLfoDepth,
        }
    }
}

/// How many cells the LFO row has: the patch heading, then one LFO's four controls for each of them.
pub fn lfo_row_len() -> usize {
    1 + LFOS * LfoControl::ALL.len()
}

/// The LFO row's cells, as equal cells across the band the acid gives its performance row.
pub fn lfo_row_cells(area: Rect) -> Vec<Rect> {
    layout::knob_cells(area, lfo_row_len())
}

/// The patch heading's cell — the row's first.
pub fn heading_cell(area: Rect) -> Rect {
    lfo_row_cells(area)[0]
}

/// The cell of one control of one LFO. Derived from the catalogue and `LFOS`, so a second LFO or a fifth control moves the row
/// rather than needing this arithmetic edited.
pub fn lfo_cell(area: Rect, lfo: usize, which: LfoControl) -> Rect {
    lfo_row_cells(area)[1 + lfo * LfoControl::ALL.len() + which.index()]
}

/// The `ZONE` knob's cell: the seventh of the knob band, where the acid keeps its `ACCENT`.
pub fn zone_cell(l: &layout::PanelLayout) -> Rect {
    l.knobs.cells[Knob::ALL.len() - 1]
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

/// How many zones the patch the machine is playing has — the travel of the `ZONE` knob.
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

/// Draw the sampler's face: the patch heading and the two LFOs in the performance band, the six dials and `ZONE` above them.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // The knob band: six dials, then `ZONE`. Its cell count is the catalogue's, and the seventh is `ZONE`'s because the band
    // has exactly seven and this machine has exactly seven knobs.
    for (slot, knob_of) in dials().enumerate() {
        let Some(cell) = l.knobs.cells.get(slot).copied() else {
            break;
        };
        let slot_index = knob_of.index();
        let before = state.knobs[slot_index];
        let diameter = cell.width().min(cell.height() * 0.78);
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(cell.shrink(2.0 * s)));
        cell_ui.set_clip_rect(cell);
        let response = knob::knob(
            &mut cell_ui,
            egui::Id::unique(("sampler-knob", slot_index)),
            knob_of.label(shared),
            &mut state.knobs[slot_index],
            diameter,
            p,
        );
        tips::hover(&response, state.help(), tips::Control::for_knob(knob_of));
        knob_of.publish(shared, state.knobs[slot_index]);
        if state.knobs[slot_index] != before {
            state.dirty = true;
        }
    }
    draw_zone(state, shared, ui, l, s, p);

    // The band's top row: the heading, then `DEST`, `RATE`, `SHAPE`, `DEPTH` for each LFO. The band's *bottom* row is the shared
    // performance row — `row_perform::draw` paints it below, over the same rects the 303 draws it in, which is what makes a shared
    // button sit in the same place on either machine.
    let area = l.perform_top;
    let heading = heading_cell(area);
    draw_heading(state, shared, ui, heading, s, p);

    let mut chosen: Option<(usize, Setting)> = None;
    for lfo in 0..LFOS {
        let mut setting = shared.lfo(lfo);
        for which in LfoControl::ALL {
            let cell = lfo_cell(area, lfo, which);
            let id = format!("sampler-lfo-{lfo}-{}", which.index());
            if which.is_dial() {
                let value = match which {
                    LfoControl::Rate => &mut setting.rate,
                    LfoControl::Depth => &mut setting.depth,
                    // A key's two arms are above; this is unreachable by construction, and written out because a new dial
                    // must not silently take a key's cell.
                    LfoControl::Dest | LfoControl::Shape => continue,
                };
                let before = *value;
                let response = row_knob(ui, cell, &id, which.label(), value, p);
                tips::hover(&response, state.help(), which.tip());
                *value = value.clamp(0.0, 1.0);
                if *value != before {
                    chosen = Some((lfo, setting));
                }
                continue;
            }
            // A key: what it is set to, and a click takes the next one in its catalogue.
            let (caption, lit) = match which {
                LfoControl::Dest => (setting.dest.name(), setting.dest != Dest::ALL[0]),
                LfoControl::Shape => (setting.shape.name(), setting.shape != Shape::ALL[0]),
                LfoControl::Rate | LfoControl::Depth => continue,
            };
            if transport::transport_button(ui, &id, cell, caption, lit, p, None).clicked() {
                match which {
                    LfoControl::Dest => {
                        setting.dest = next(&Dest::ALL, setting.dest.index());
                        chosen = Some((lfo, setting));
                    }
                    LfoControl::Shape => {
                        setting.shape = next(&Shape::ALL, setting.shape.index());
                        chosen = Some((lfo, setting));
                    }
                    LfoControl::Rate | LfoControl::Depth => {}
                }
            }
            let response =
                ui.interact(cell, ui.scope_id().with((&id, "tip")), egui::Sense::hover());
            tips::hover(&response, state.help(), which.tip());
        }
    }
    if let Some((lfo, setting)) = chosen {
        shared.set_lfo(lfo, setting);
        state.dirty = true;
    }

    // The shared performance row, in the band's bottom row: the acid's own row, drawn by the acid's own function, over the same rects.
    // A sampler plays the same `Pattern` and takes notes from the same keyboard, so `OCT -`/`OCT +`, `CLEAR`, `RANDOM`, `SHUFFLE`,
    // `DENSITY` and `SCALE` already mean something here; what it lacked was a row to draw them in.
    row_perform::draw(state, shared, ui, l, s, p);
}

/// The cell after `now` in a catalogue, wrapping: the rule both cycled keys share, derived from the catalogue's length.
fn next<T: Copy>(all: &[T], now: usize) -> T {
    all[(now + 1) % all.len()]
}

/// The `ZONE` knob: which zone of the patch a key outside its map falls back to.
///
/// The position is read back from the state each frame and written on change, so a learned controller and the hand meet in one
/// place — the `ZONE` atomic — exactly as the `SHUFFLE` dial does. A one-zone patch has no travel, so the knob is still and the
/// cell still says which zone the machine is on.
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
    let mut position = match count {
        0 | 1 => 0.0,
        count => f32::from(shared.zone()) / (count - 1) as f32,
    };
    let before = position;
    let diameter = cell.width().min(cell.height() * 0.78);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(cell.shrink(2.0 * s)));
    cell_ui.set_clip_rect(cell);
    let response = knob::knob(
        &mut cell_ui,
        egui::Id::unique("sampler-zone"),
        "ZONE",
        &mut position,
        diameter,
        p,
    );
    tips::hover(&response, state.help(), tips::Control::SamplerZone);
    if count <= 1 {
        return;
    }
    // Snapped on every frame: `ZONE` is a chooser of eight detents, like the waveform switch, not a continuous control.
    let snapped = (position.clamp(0.0, 1.0) * (count - 1) as f32).round() as u8;
    shared.set_zone(snapped);
    if position != before {
        state.dirty = true;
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
        // The list of the player's own patches is `main`'s to read: it opens the card, so it is asked for here rather
        // than on every frame a card is up.
        state.sampler_refresh = true;
    }
}

/// A dial in a row cell: a circle in the middle of the cell, with its caption under it. The same shape
/// `row_perform::perform_knob` draws, which is why the two rows read as one face.
fn row_knob(
    ui: &mut Ui,
    cell: Rect,
    id: &str,
    label: &str,
    value: &mut f32,
    p: &theme::Palette,
) -> egui::Response {
    let diameter = cell.height() * 0.78;
    let square = Rect::from_center_size(cell.center(), egui::vec2(diameter, cell.height()));
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(square));
    cell_ui.set_clip_rect(cell);
    knob::knob(
        &mut cell_ui,
        egui::Id::unique(id),
        label,
        value,
        diameter,
        p,
    )
}

/// The patch card's padding, row height, gap and title height, in design pixels — the device picker's proportions, because the
/// two cards answer the same shape of question ("which one of these?").
const PADDING: f32 = 12.0;
const ROW: f32 = 26.0;
const GAP: f32 = 6.0;
const TITLE: f32 = 26.0;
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
    /// One of the player's own, by name.
    Yours(String),
    /// Start a patch from a sample — the card's `NEW PATCH FROM A SAMPLE`.
    NewFromWav,
    /// Add a file to the patch playing now — offered only when that patch is one of the player's.
    AddZone,
}

/// What a click on the card asked for. The caller turns it into a `device::Request`: a patch needs a sample rate to
/// compile and a folder to write, and the face has neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(String),
    NewFromWav,
    AddZone,
    Delete(String),
}

/// The visible rows, and the card's two foot keys.
pub struct CardRows {
    pub rows: Vec<Rect>,
    pub close: Rect,
    pub delete: Rect,
}

impl CardRows {
    /// How many whole rows this card has room for — the window the list scrolls inside.
    pub fn visible(&self) -> usize {
        self.rows.len()
    }

    /// Every rect the card draws, for a test that asks whether it fits: the rows and the two foot keys.
    pub fn all(&self) -> impl Iterator<Item = Rect> + '_ {
        self.rows.iter().copied().chain([self.delete, self.close])
    }
}

/// Lay the card out: a window of rows, and `DELETE` and `CLOSE` under them.
///
/// The count is the **window's** and not the list's: the list is the player's, the card is the panel's, and which rows are
/// drawn is the card's scroll offset, which the caller owns.
pub fn card_rows(area: Rect, s: f32) -> CardRows {
    let left = area.left() + PADDING * s;
    let width = area.width() - PADDING * 2.0 * s;
    let top = area.top() + (PADDING + TITLE) * s;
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
    let delete = Rect::from_min_size(egui::Pos2::new(left, foot), egui::vec2(90.0 * s, ROW * s));
    let close = Rect::from_min_size(
        egui::Pos2::new(area.right() - PADDING * s - 80.0 * s, foot),
        egui::vec2(80.0 * s, ROW * s),
    );
    CardRows {
        rows,
        close,
        delete,
    }
}

/// Paint the card and answer whatever a click meant. The caller turns an answer into a `device::Request`: a patch needs
/// the sample rate to compile and a folder to write, and the face has neither.
///
/// The list is built from `state.sampler_patches` — the names `main` read — plus the two doors and the sixteen the binary
/// carries. Its length is the player's, so the card shows a **window** of it and the wheel moves that window.
///
/// The card closes on every answer — a row, `DELETE`, `CLOSE`, Escape (`dispatch` handles it) or a click outside — so
/// nothing here has to be dismissed. The patch playing is lit, which is the whole of "this is the one": there is no tick,
/// because a tick is a character from a font this panel does not ship.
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
    let area = card_rect(panel, s);
    let rows = card_rows(area, s);
    let shield = super::modal::shield(ui, ui.max_rect(), "sampler-patch-shield");
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            egui::Pos2::new(area.left() + PADDING * s, area.top() + PADDING * s),
            egui::Align2::LEFT_TOP,
            "PATCH",
            theme::legend(13.0 * s),
            theme::BLACK.silkscreen,
        );
    }
    let current = patch_name(shared);
    let mut list: Vec<Row> = state
        .sampler_patches
        .iter()
        .cloned()
        .map(Row::Yours)
        .collect();
    list.push(Row::NewFromWav);
    // A factory patch is code, so there is nothing an import could add to it; the row only exists for the player's own.
    let yours_playing = !current.is_empty() && !sampler_patches::ships(&current);
    if yours_playing {
        list.push(Row::AddZone);
    }
    list.extend(
        sampler_patches::PATCHES
            .iter()
            .map(|spec| Row::Factory(spec.name)),
    );

    let fits = rows.visible();
    let last = list.len().saturating_sub(fits);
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
            Row::AddZone => (
                "ADD A ZONE".to_string(),
                "sampler-patch-add".to_string(),
                false,
            ),
        };
        let key = transport::card_button(ui, &id, *rect, &label, lit);
        tips::hover_with(&key, state.tooltips, tips::Control::SamplerPatch, None);
        if key.clicked() {
            answer = Some(match row {
                Row::Factory(name) => CardAnswer::Play((*name).to_string()),
                Row::Yours(name) => CardAnswer::Play(name.clone()),
                Row::NewFromWav => CardAnswer::NewFromWav,
                Row::AddZone => CardAnswer::AddZone,
            });
        }
    }

    // `DELETE` is the patch **playing**, and only when it is the player's own. A key per row would need a second column of
    // geometry for a gesture nobody means to make twice; "delete the one I am hearing" is the question a player asks, and
    // it takes two clicks, like `CLEAR`.
    if yours_playing {
        let key = transport::card_button(
            ui,
            "sampler-patch-delete",
            rows.delete,
            "DELETE",
            state.sampler_delete_armed,
        );
        tips::hover_with(&key, state.tooltips, tips::Control::SamplerPatch, None);
        if key.clicked() {
            if state.sampler_delete_armed {
                answer = Some(CardAnswer::Delete(current.clone()));
            } else {
                state.sampler_delete_armed = true;
            }
        }
    }

    let close = transport::card_button(ui, "sampler-patch-close", rows.close, "CLOSE", false);
    tips::hover(&close, state.tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        state.sampler_card = false;
        state.sampler_delete_armed = false;
        return None;
    }
    if answer.is_some() {
        state.sampler_card = false;
        state.sampler_delete_armed = false;
    }
    answer
}
