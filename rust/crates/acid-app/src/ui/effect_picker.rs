//! The effect picker: the card that chooses what one slot is.
//!
//! It is the device picker's shape because it is the same question — a card with a title, one row per catalogue entry and one
//! key — and it is a card rather than a popup under the heading because a row that opened below the band would be clipped by
//! the window's own edge.
//!
//! **It writes and closes itself.** A row is the answer the card asked for, so `draw` hands the kind back and the caller writes
//! it to the slot the target names; nothing here reads the machine, and there is no mirror to drop (unlike the device card).

use eframe::egui::{self, Align2, Pos2, Rect, Ui};

use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};

use super::{PanelState, SlotTarget, modal, theme, tips, transport};

/// The card's padding, row height, gap and title, in design pixels: the device picker's own measurements, so two cards that
/// offer a list of rows read as the same object.
const PADDING: f32 = 12.0;
const ROW: f32 = 22.0;
const GAP: f32 = 2.0;
const TITLE: f32 = 18.0;
/// How wide the card is, as a fraction of the area it opens over, and the narrowest it may get. Narrower than the device
/// picker: a kind's name is one word — the longest is `COMPRESSOR`, and the retaken picture shows it fitting — and nothing sits
/// under the rows but the one key.
const WIDTH: f32 = 0.32;
const MIN_WIDTH: f32 = 280.0;

/// The kinds this card offers for `global` and `device`: everything audio, plus MIDI kinds on pitched track rows only.
pub fn offered(global: bool, device: DeviceKind) -> Vec<EffectKind> {
    EffectKind::ALL
        .into_iter()
        .filter(|kind| kind.offered_for(global, device))
        .collect()
}

/// Whether a card's target has the SEND/INSERT radio pair at all: a track slot that can use both does, a MIDI slot does not, and
/// the rack's two do not — they are fed by every strip's global send and sit at the master, so there is no channel for an insert to
/// sit in. `PUMP` is a channel duck and always plays inserted, so it has no radio pair either.
///
/// One answer, because the card's **height** and its **layout** must agree: asked twice, the two could disagree and `CLOSE` would
/// land on a kind's row. The same question is why a `GLOBAL` row offers no radios in the picker at all.
fn has_routing(target: SlotTarget, current: Option<EffectKind>) -> bool {
    if target.global {
        return false;
    }
    match current {
        None => true,
        Some(
            EffectKind::Pump | EffectKind::MidiDelay | EffectKind::Chord | EffectKind::Arpeggiator,
        ) => false,
        Some(
            EffectKind::Reverb
            | EffectKind::Delay
            | EffectKind::Chorus
            | EffectKind::Drive
            | EffectKind::Phaser
            | EffectKind::Crush
            | EffectKind::Compressor,
        ) => true,
    }
}

/// The card's rect inside `panel`: centred, and as tall as its rows, its routing radio pair and its one answer key need.
///
/// `panel` is the band the card opens from rather than the whole face, so the card stands over the console's effects and the
/// heading that opened it is behind it. The count comes from the offered rows, so a filtered picker is a shorter card.
pub fn picker_rect(
    panel: Rect,
    s: f32,
    target: SlotTarget,
    device: DeviceKind,
    current: Option<EffectKind>,
) -> Rect {
    let rows = offered(target.global, device).len();
    let foot = usize::from(has_routing(target, current));
    let height = PADDING + TITLE + (rows + foot) as f32 * (ROW + GAP) + ROW + PADDING;
    Rect::from_center_size(
        panel.center(),
        egui::vec2(
            panel.width().mul_add(WIDTH, 0.0).max(MIN_WIDTH * s),
            height * s,
        ),
    )
}

/// The two routing choices side by side under the kind rows: a radio pair, so both `SEND` and `INSERT` are visible and only
/// the active one is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutingRects {
    pub send: Rect,
    pub insert: Rect,
}

impl RoutingRects {
    /// The rect for one choice. Written out so a routing added to the catalogue fails to compile here.
    pub fn rect(&self, routing: Routing) -> Rect {
        match routing {
            Routing::Send => self.send,
            Routing::Insert => self.insert,
        }
    }
}

/// One rect per offered kind, in catalogue order, the routing radio pair under them, and the CLOSE key under that.
pub struct PickerRows {
    pub kinds: Vec<Rect>,
    /// The `SEND`/`INSERT` radio pair for a track slot that can use both. `None` on a `GLOBAL` target, a MIDI slot or `PUMP` —
    /// none of those has a choice of routing.
    pub routing: Option<RoutingRects>,
    pub close: Rect,
}

/// Lay the card out. The count comes from the offered kinds, so filtering is a shorter list and no row moves secretly.
pub fn picker_rows(
    area: Rect,
    s: f32,
    target: SlotTarget,
    device: DeviceKind,
    current: Option<EffectKind>,
) -> PickerRows {
    let offered = offered(target.global, device);
    let left = area.left() + PADDING * s;
    let width = area.width() - PADDING * 2.0 * s;
    let top = area.top() + (PADDING + TITLE) * s;
    let kinds: Vec<Rect> = (0..offered.len())
        .map(|index| {
            Rect::from_min_size(
                Pos2::new(left, top + index as f32 * (ROW + GAP) * s),
                egui::vec2(width, ROW * s),
            )
        })
        .collect();
    let routing = if !has_routing(target, current) {
        None
    } else {
        let top = top + offered.len() as f32 * (ROW + GAP) * s;
        let half = (width - GAP * s) / 2.0;
        Some(RoutingRects {
            send: Rect::from_min_size(Pos2::new(left, top), egui::vec2(half, ROW * s)),
            insert: Rect::from_min_size(
                Pos2::new(left + half + GAP * s, top),
                egui::vec2(half, ROW * s),
            ),
        })
    };
    let close = Rect::from_min_size(
        Pos2::new(
            area.right() - PADDING * s - 80.0 * s,
            area.top() + area.height() - PADDING * s - ROW * s,
        ),
        egui::vec2(80.0 * s, ROW * s),
    );
    PickerRows {
        kinds,
        routing,
        close,
    }
}

/// What the card is about, in the device picker's voice: `TRACK EFFECT 1`, `GLOBAL EFFECT 2`.
fn title(target: SlotTarget) -> String {
    let row = match target.global {
        true => "GLOBAL",
        false => "TRACK",
    };
    format!("{row} EFFECT {}", target.slot + 1)
}

/// Paint the card and answer what the player picked: `Some` is a row, and the caller writes it to the slot.
#[must_use]
pub fn draw(ui: &mut Ui, state: &mut PanelState, panel: Rect, s: f32) -> Option<EffectKind> {
    let target = state.effect_picker?;
    let device = if target.global {
        DeviceKind::Acid
    } else {
        state
            .strip
            .cells
            .get(state.strip.selected)
            .map(|cell| cell.kind)
            .unwrap_or(DeviceKind::Acid)
    };
    let current = target.slot(state).map(|slot| (slot.kind(), slot.routing()));
    let current_kind = current.map(|(kind, _)| kind);
    let area = picker_rect(panel, s, target, device, current_kind);
    let rows = picker_rows(area, s, target, device, current_kind);
    let shield = modal::shield(ui, ui.max_rect(), "effect-picker-shield");
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            Pos2::new(area.left() + PADDING * s, area.top() + PADDING * s),
            Align2::LEFT_TOP,
            title(target),
            theme::legend(13.0 * s),
            theme::BLACK.silkscreen,
        );
    }

    let mut picked: Option<EffectKind> = None;
    let mut rerouted: Option<Routing> = None;
    let inserted_row = target.slot(state).is_some_and(|slot| {
        if target.global || slot.kind().is_midi() {
            return false;
        }
        match slot.play_routing() {
            Routing::Send => false,
            Routing::Insert => true,
        }
    });
    for (index, kind) in offered(target.global, device).into_iter().enumerate() {
        let Some(rect) = rows.kinds.get(index).copied() else {
            continue;
        };
        let lit = current.is_some_and(|(now, _)| now.index() == kind.index());
        let label = if lit && inserted_row {
            format!("{} (INS)", kind.label())
        } else {
            kind.label().to_string()
        };
        let key = transport::card_button(
            ui,
            &format!("effect-picker-kind-{}", kind.index()),
            rect,
            &label,
            lit,
        );
        tips::hover_with(
            &key,
            state.tooltips,
            tips::Control::EffectKind,
            Some(kind.says()),
        );
        if key.clicked() {
            state
                .performance
                .set_effect_focus(crate::midi::performance::EffectFocus::for_slot(
                    target.global,
                    target.slot,
                ));
            picked = Some(kind);
        }
    }

    if let (Some(rects), Some((_, routing))) = (rows.routing, current) {
        for option in Routing::ALL {
            let rect = rects.rect(option);
            let lit = match (routing, option) {
                (Routing::Send, Routing::Send) | (Routing::Insert, Routing::Insert) => true,
                (Routing::Send, Routing::Insert) | (Routing::Insert, Routing::Send) => false,
            };
            let detail = match option {
                Routing::Send => {
                    "Beside the channel: the knob is how much of the strip goes into a fully wet effect, returned at the master."
                }
                Routing::Insert => {
                    "In the channel, after the EQ and before the mute: the knob is the wet/dry mix and the fader rides it."
                }
            };
            let id = match option {
                Routing::Send => "effect-picker-routing-send",
                Routing::Insert => "effect-picker-routing-insert",
            };
            let key = transport::card_button(ui, id, rect, option.label(), lit);
            tips::hover_with(&key, state.tooltips, tips::Control::Routing, Some(detail));
            if key.clicked() {
                rerouted = Some(option);
            }
        }
    }

    let close = transport::card_button(ui, "effect-picker-close", rows.close, "CLOSE", false);
    tips::hover(&close, state.tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        state.effect_picker = None;
        return None;
    }
    if let Some(routing) = rerouted {
        if let Some(slot) = target.slot(state) {
            slot.set_routing(routing);
        }
        state.dirty = true;
    } else if picked.is_some() {
        state.effect_picker = None;
    }
    picked
}
