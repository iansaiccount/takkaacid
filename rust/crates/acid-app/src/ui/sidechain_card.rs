//! The sidechain card: which track a compressor's detector listens to.
//!
//! It is the effect picker's shape because it is the same kind of question — a card with a title, one row per answer — but the answers
//! are **tracks**, not effects: `SELF` first (the compressor's own sound, which is the same state as the `SC` key being dark), then every
//! other track by name. The track the card is open on is not offered: a compressor keyed to its own strip is a compressor with no key,
//! and `SELF` already says that once.
//!
//! **A row answers and closes the card**, like the device picker: the caller writes it to the slot the target names. The bottom row is
//! two kinds of key that do not: `PRE`/`POST` is a **mode** — it writes the slot's key tap and leaves the card up, as the picker's routing
//! key does — and `CLOSE` is the way out, with Escape and a click outside it.

use eframe::egui::{self, Align2, Pos2, Rect, Ui};

use super::{PanelState, SlotTarget, modal, text, theme, tips, transport};

/// The card's padding, row height, gap and title, in design pixels: the effect picker's own measurements, so two cards over the band read
/// as the same object.
const PADDING: f32 = 12.0;
const ROW: f32 = 22.0;
const GAP: f32 = 2.0;
/// Room for **two** title lines — `SIDECHAIN` at 13 and the slot's name at 10 — which is why it is taller than the effect
/// picker's one-line title. At 18 the subtitle's descenders ran under the first row.
const TITLE: f32 = 28.0;
/// The card is as wide as the effect picker's narrowest, so a track's name has room to be read.
const WIDTH: f32 = 0.28;
const MIN_WIDTH: f32 = 260.0;

/// Every answer this slot can give, in the order the card lists them: `(0, "SELF")` and then the other tracks, by device number and name.
///
/// A `GLOBAL` slot's list is every track — the rack has no track of its own to leave out — and a track's leaves out the strip the band is
/// showing, because `SELF` is that strip.
pub fn candidates(panel: &PanelState, target: SlotTarget) -> Vec<(usize, String)> {
    let own = match target.global {
        true => None,
        false => panel
            .strip
            .cells
            .get(panel.strip.selected)
            .map(|cell| cell.number),
    };
    let mut sources = vec![(0, "SELF".to_string())];
    for cell in &panel.strip.cells {
        if Some(cell.number) != own && !cell.name.is_empty() {
            sources.push((cell.number, cell.name.clone()));
        }
    }
    sources
}

/// The card's rect inside `panel`: centred, as tall as its rows and its one key need.
///
/// `panel` is the band the card opens from, like the effect picker's, so it stands over the console's effects and the row that opened it
/// is behind it.
pub fn picker_rect(panel: Rect, s: f32, count: usize) -> Rect {
    let height = PADDING + TITLE + count as f32 * (ROW + GAP) + ROW + PADDING;
    Rect::from_center_size(
        panel.center(),
        egui::vec2(
            panel.width().mul_add(WIDTH, 0.0).max(MIN_WIDTH * s),
            height * s,
        ),
    )
}

/// One rect per candidate, in [`candidates`] order, then the two mode keys and `CLOSE` under them.
///
/// `PRE` and `POST` are **one switch drawn twice**, as the strip's own send pair is: they sit side by side at the left of the bottom row,
/// and `CLOSE` stays at the right where it has always been. One of the two is lit — a tap is always one or the other.
pub struct SidechainRows {
    pub sources: Vec<Rect>,
    pub pre: Rect,
    pub post: Rect,
    pub close: Rect,
}

pub fn picker_rows(area: Rect, s: f32, count: usize) -> SidechainRows {
    let left = area.left() + PADDING * s;
    let width = area.width() - PADDING * 2.0 * s;
    let top = area.top() + (PADDING + TITLE) * s;
    let sources: Vec<Rect> = (0..count)
        .map(|index| {
            Rect::from_min_size(
                Pos2::new(left, top + index as f32 * (ROW + GAP) * s),
                egui::vec2(width, ROW * s),
            )
        })
        .collect();
    let row_top = area.top() + area.height() - PADDING * s - ROW * s;
    // The pair, left-aligned and side by side: one switch drawn twice, wide enough for `POST` at the card's own legend size.
    let key = 56.0 * s;
    let pre = Rect::from_min_size(Pos2::new(left, row_top), egui::vec2(key, ROW * s));
    let post = Rect::from_min_size(
        Pos2::new(left + key + GAP * s, row_top),
        egui::vec2(key, ROW * s),
    );
    let close = Rect::from_min_size(
        Pos2::new(area.right() - PADDING * s - 80.0 * s, row_top),
        egui::vec2(80.0 * s, ROW * s),
    );
    SidechainRows {
        sources,
        pre,
        post,
        close,
    }
}

/// What the card is about, in the effect picker's voice: `TRACK EFFECT 1`, `GLOBAL EFFECT 2`.
fn title(target: SlotTarget) -> String {
    let row = match target.global {
        true => "GLOBAL",
        false => "TRACK",
    };
    format!("{row} EFFECT {}", target.slot + 1)
}

/// Paint the card and answer what the player picked: `Some(source)` is a row, and the caller writes it to the slot.
///
/// The current source is lit, and `SELF` is lit when the slot has none. Every answer closes the card — a row, `CLOSE`, Escape (which
/// `dispatch` handles) or a click outside — so nothing here has to be dismissed.
#[must_use]
pub fn draw(ui: &mut Ui, state: &mut PanelState, panel: Rect, s: f32) -> Option<usize> {
    let target = state.sidechain_picker?;
    let sources = candidates(state, target);
    let area = picker_rect(panel, s, sources.len());
    let rows = picker_rows(area, s, sources.len());
    let shield = modal::shield(ui, ui.max_rect(), "sidechain-shield");
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            Pos2::new(area.left() + PADDING * s, area.top() + PADDING * s),
            Align2::LEFT_TOP,
            "SIDECHAIN",
            theme::legend(13.0 * s),
            theme::BLACK.silkscreen,
        );
        painter.text(
            Pos2::new(area.left() + PADDING * s, area.top() + (PADDING + 14.0) * s),
            Align2::LEFT_TOP,
            title(target),
            theme::legend(10.0 * s),
            theme::BLACK.silkscreen_dim,
        );
    }

    // What the slot listens to now, read before the rows so the borrow of the panel ends here.
    let current = target.slot(state).map(|slot| slot.sidechain());
    let mut picked: Option<usize> = None;
    for (index, (source, name)) in sources.iter().enumerate() {
        let rect = *rows.sources.get(index)?;
        let lit = current == Some(*source);
        let label = text::fit(ui.painter(), name, theme::legend(11.0 * s), rect.width());
        let key = transport::card_button(ui, &format!("sidechain-row-{index}"), rect, &label, lit);
        tips::hover_with(
            &key,
            state.tooltips,
            tips::Control::SidechainSource,
            Some(name.as_str()),
        );
        if key.clicked() {
            picked = Some(*source);
        }
    }
    // The tap's pair. `PRE` is the dark half and `POST` the lit one — one switch drawn twice — and a click writes the byte and **leaves
    // the card open**, because a tap is a mode rather than the answer the rows above are.
    let tap = target.slot(state).map(|slot| slot.key_pre());
    let pre = transport::card_button(ui, "sidechain-pre", rows.pre, "PRE", tap == Some(true));
    tips::hover(&pre, state.tooltips, tips::Control::SidechainTap);
    let post = transport::card_button(ui, "sidechain-post", rows.post, "POST", tap == Some(false));
    tips::hover(&post, state.tooltips, tips::Control::SidechainTap);
    if pre.clicked() || post.clicked() {
        let want = pre.clicked();
        if let Some(slot) = target.slot(state) {
            slot.set_key_pre(want);
        }
        state.dirty = true;
    }

    let close = transport::card_button(ui, "sidechain-close", rows.close, "CLOSE", false);
    if close.clicked() || shield.clicked() {
        state.sidechain_picker = None;
        return None;
    }
    if picked.is_some() {
        state.sidechain_picker = None;
    }
    picked
}
