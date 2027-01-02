//! The strip: one cell per device above the top strip — its name, its external MIDI activity lamp, its KEY LOCK, AUTO
//! LOCK, SOLO and MUTE keys, and a border on the one the panel is showing — plus the `+` that adds another.
//!
//! The strip paints and asks; it never changes the rack. `main` fills `PanelState::strip` from the rack every frame and
//! drains `PanelState::device_request` after the frame, so the panel cannot index a device `main` has already removed.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Pos2, Rect, Sense};

use super::{PanelState, layout, learn, locks, panel, text, theme, tips, transport};
use crate::device::{DeviceKind, Request};

/// One device, as the strip shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StripCell {
    pub name: String,
    /// What kind of machine this is. The panel draws one face or the other from it, and the cell is the only place
    /// `draw_panel` can learn what it is showing: it knows `PanelState` and `SharedState`, never the rack.
    pub kind: DeviceKind,
    /// The device's number, which is stable for its life and never reused. The cell's *position* moves when a device
    /// before it is removed; anything the panel keeps per device — the editor slots — is keyed by this, not by the index.
    pub number: usize,
    /// Which way round that device paints its face. The cell wears it, so the strip reads as the legend of what is where.
    pub scheme: crate::device::Scheme,
    pub muted: bool,
    /// Whether this device is in the rack's keyboard-lock chain, mirrored from the performance state.
    pub key_locked: bool,
    /// Whether this device is in the rack's automation-lock chain, mirrored from the performance state.
    pub auto_locked: bool,
}

/// What the panel knows about the rack without owning it. `main` fills it every frame; the strip reads it and asks.
#[derive(Clone, Default, Debug)]
pub struct Strip {
    pub cells: Vec<StripCell>,
    /// Which cell is on the panel. `draw_panel` clamps it into range before anything draws, because `main` owns the list
    /// and the panel may be a frame behind a removal.
    pub selected: usize,
}

/// How long a cell's MIDI activity lamp stays lit after the counter advances, in milliseconds.
pub const MIDI_LAMP_HOLD_MS: u64 = 150;

/// Tracks each device's external MIDI activity counter and how long its lamp stays lit.
///
/// `main` fills `PanelState::states` from the rack and the MIDI thread increments each device's counter; the strip
/// painter feeds the counter here every frame. The tracker keeps only per-number bookkeeping, so nothing on the audio
/// path is involved and no allocation happens on the MIDI thread.
#[derive(Clone, Debug, Default)]
pub struct MidiLamps {
    devices: BTreeMap<usize, Lamp>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Lamp {
    seen: u64,
    lit_until: Option<Instant>,
}

impl MidiLamps {
    /// Light `number`'s lamp for the hold window when `counter` has advanced past what this tracker saw.
    ///
    /// A counter of zero with no advance never lights. A counter that goes backwards (the device state was replaced)
    /// resets the tracker and clears the lamp without lighting it.
    pub fn lit(&mut self, number: usize, counter: u64, now: Instant) -> bool {
        let lamp = self.devices.entry(number).or_default();
        if counter < lamp.seen {
            lamp.seen = counter;
            lamp.lit_until = None;
            return false;
        }
        if counter > lamp.seen {
            lamp.seen = counter;
            lamp.lit_until = Some(now + Duration::from_millis(MIDI_LAMP_HOLD_MS));
        }
        match lamp.lit_until {
            Some(until) if now < until => true,
            Some(_) => {
                lamp.lit_until = None;
                false
            }
            None => false,
        }
    }
}

/// The drag on the strip while one is up: the **number** of the machine being carried, and the cell it is over now.
///
/// A drag outlives the frame that started it, so it cannot hold a cell index: a removal moves every index after its own, and
/// the number is the identity that does not move. `main` is what resolves it against the rack, and it does that only when the
/// hand lets go.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct StripDrag {
    pub number: usize,
    pub over: usize,
}

/// A cell's padding, as a fraction of its height, so the strip's geometry is the same at every scale.
const PAD: f32 = 0.16;

/// Whether `at` is on one of the cell's own keys: `KEY LOCK`, `AUTO LOCK`, `SOLO`, `MUTE`, or the caret on the selected
/// cell. These keys are click-only and are registered after the cell, so a click on one is theirs — but egui hands a
/// *drag* to any widget under the pointer that has a drag sense, so the cell has to ask this before it picks a machine up.
fn on_a_key(cell: Rect, selected: bool, at: Pos2) -> bool {
    key_lock_rect(cell).contains(at)
        || auto_lock_rect(cell).contains(at)
        || solo_rect(cell).contains(at)
        || mute_rect(cell).contains(at)
        || (selected && caret_rect(cell).contains(at))
}

/// The marker line a drag paints, from the strip's cells as they are this frame: the vertical stroke at the near edge of the
/// cell the machine is over, or `None` when the drag would change nothing.
///
/// Moving toward the front means landing *before* the cell it is over, so the line is that cell's left edge; moving toward the
/// back means landing *after* it, so the line is its right edge. The stroke runs `3 * s` past the cell at each end, so it reads
/// against the shelf it is drawn on rather than only against the cell.
pub fn drop_marker(cells: &[Rect], from: usize, over: usize, s: f32) -> Option<[Pos2; 2]> {
    if from == over || from >= cells.len() {
        return None;
    }
    let target = *cells.get(over)?;
    let x = if over < from {
        target.left()
    } else {
        target.right()
    };
    Some([
        Pos2::new(x, target.top() - 3.0 * s),
        Pos2::new(x, target.bottom() + 3.0 * s),
    ])
}

/// The MIDI activity lamp: between the name and the lock keys, vertically centred. A circle, because the face may not use
/// a font glyph for "this one is receiving MIDI".
pub fn lamp_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let radius = cell.height() * PAD;
    let right = key_lock_rect(cell).left() - pad;
    Rect::from_center_size(
        Pos2::new(right - radius, cell.center().y),
        egui::vec2(radius * 2.0, radius * 2.0),
    )
}

/// The KEY LOCK key: left of AUTO LOCK. The two lock keys are half the width of `S`/`M` — icons, not captions — so the
/// two of them together take no more of the cell than one lettered key does.
pub fn key_lock_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let gap = pad * 0.5;
    let auto = auto_lock_rect(cell);
    let width = auto.width();
    Rect::from_min_max(
        Pos2::new(auto.left() - gap - width, auto.top()),
        Pos2::new(auto.left() - gap, auto.bottom()),
    )
}

/// The AUTO LOCK key: just left of SOLO, half SOLO's width so the pair of icon keys sits beside the `S`/`M` pair.
pub fn auto_lock_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let gap = pad * 0.5;
    let solo = solo_rect(cell);
    let width = solo.width() * 0.5;
    Rect::from_min_max(
        Pos2::new(solo.left() - gap - width, solo.top()),
        Pos2::new(solo.left() - gap, solo.bottom()),
    )
}

/// The MUTE key: the cell's right end. Narrower than it is tall, so a long name always loses the argument.
pub fn mute_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let width = (cell.width() * 0.26).min(cell.height() * 1.2);
    Rect::from_min_max(
        Pos2::new(cell.right() - pad - width, cell.top() + pad),
        Pos2::new(cell.right() - pad, cell.bottom() - pad),
    )
}

/// The SOLO key: just left of MUTE, the same size, so the cell reads S then M like the mixer's SOLO/MUTE pair.
pub fn solo_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let gap = pad * 0.5;
    let mute = mute_rect(cell);
    let width = mute.width();
    Rect::from_min_max(
        Pos2::new(mute.left() - gap - width, mute.top()),
        Pos2::new(mute.left() - gap, mute.bottom()),
    )
}

/// The caret at the selected cell's left end, before the name: the way into that device's card. Two strokes, not a font
/// glyph, and the space is reserved on every cell so a name never shifts when the selection moves.
pub fn caret_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    let width = pad * 2.0;
    Rect::from_min_max(
        Pos2::new(cell.left() + pad * 0.5, cell.top() + pad * 1.5),
        Pos2::new(cell.left() + pad * 0.5 + width, cell.bottom() - pad * 1.5),
    )
}

/// The name: everything from the caret to the lamp. A long name is cut by `text::fit` and never in the store.
pub fn name_rect(cell: Rect) -> Rect {
    let pad = cell.height() * PAD;
    Rect::from_min_max(
        Pos2::new(caret_rect(cell).right() + pad * 0.5, cell.top()),
        Pos2::new(lamp_rect(cell).left() - pad, cell.bottom()),
    )
}

/// Paint the band, and record what a click asked for in `state.device_request`.
pub fn paint(ui: &mut egui::Ui, state: &mut PanelState, area: Rect, s: f32, p: &theme::Palette) {
    if area.height() <= 0.0 {
        return;
    }
    // The shelf: a recessed well, so the strip reads as sitting above the face rather than as part of the top strip.
    ui.painter().rect_filled(area, 4.0 * s, p.well);

    let font = theme::legend(11.0 * s);
    let now = Instant::now();
    let learning = learn::active(state.learn);
    let performance = std::sync::Arc::clone(&state.performance);
    let cells = layout::strip_cells(area);
    let filled = &cells[..state.strip.cells.len().min(cells.len())];
    for (index, cell_rect) in cells.iter().copied().enumerate() {
        let Some(cell) = state.strip.cells.get(index).cloned() else {
            paint_empty(ui, state, cell_rect, index, s, p);
            continue;
        };
        let selected = index == state.strip.selected;
        let counter = state
            .states
            .get(index)
            .map_or(0, |shared| shared.midi_activity());
        let lamp_lit = state.midi_lamps.lit(cell.number, counter, now);
        let focus_target = crate::midi::performance::PerformanceTarget::FocusDevice(index);
        let mute_target = crate::midi::performance::PerformanceTarget::Mute {
            device: crate::midi::performance::DeviceScope::Device(cell.number),
        };
        let solo_target = crate::midi::performance::PerformanceTarget::Solo {
            device: crate::midi::performance::DeviceScope::Device(cell.number),
        };
        let key_lock_target = crate::midi::performance::PerformanceTarget::KeyboardLock {
            device: crate::midi::performance::DeviceScope::Device(cell.number),
        };
        let auto_lock_target = crate::midi::performance::PerformanceTarget::AutomationLock {
            device: crate::midi::performance::DeviceScope::Device(cell.number),
        };
        if let Some(outline) = learn::outline(state.learn, &state.performance, focus_target) {
            panel::learn_highlight(ui.painter(), cell_rect, s, p, outline);
        }
        if let Some(outline) = learn::outline(state.learn, &state.performance, key_lock_target) {
            panel::learn_highlight(ui.painter(), key_lock_rect(cell_rect), s, p, outline);
        }
        if let Some(outline) = learn::outline(state.learn, &state.performance, auto_lock_target) {
            panel::learn_highlight(ui.painter(), auto_lock_rect(cell_rect), s, p, outline);
        }
        if let Some(outline) = learn::outline(state.learn, &state.performance, mute_target) {
            panel::learn_highlight(ui.painter(), mute_rect(cell_rect), s, p, outline);
        }
        if let Some(outline) = learn::outline(state.learn, &state.performance, solo_target) {
            panel::learn_highlight(ui.painter(), solo_rect(cell_rect), s, p, outline);
        }
        // This cell's own palette: a cell wears its device's colours, so an amber machine is amber in the strip even while
        // the panel below shows a black one. The shelf above is the face's, because it is part of the face.
        let p = theme::palette(cell.scheme);
        {
            let painter = ui.painter();
            // The cell is a miniature of *its* face: filled with the face colour and lettered with that scheme's silkscreen,
            // so a yellow device reads as an amber chip with black letters. A raised chip would vanish, because the amber
            // scheme's legends are near-black — and a cell that cannot be read is not a legend.
            painter.rect_filled(cell_rect, 3.0 * s, p.panel);
            if selected {
                painter.rect_stroke(
                    cell_rect,
                    3.0 * s,
                    egui::Stroke::new(1.5 * s, p.led_accent),
                    egui::StrokeKind::Inside,
                );
            }
            let name = text::fit(
                painter,
                &cell.name,
                font.clone(),
                name_rect(cell_rect).width(),
            );
            painter.text(
                name_rect(cell_rect).left_center(),
                Align2::LEFT_CENTER,
                name,
                font.clone(),
                if selected {
                    p.silkscreen
                } else {
                    p.silkscreen_dim
                },
            );
            let lamp = lamp_rect(cell_rect);
            painter.circle_filled(
                lamp.center(),
                lamp.width() * 0.5,
                if lamp_lit { p.led_on } else { p.led_off },
            );
            locks::paint_lock_key(
                painter,
                key_lock_rect(cell_rect),
                locks::LockIcon::Keyboard,
                cell.key_locked,
                s,
                p,
            );
            locks::paint_lock_key(
                painter,
                auto_lock_rect(cell_rect),
                locks::LockIcon::Automation,
                cell.auto_locked,
                s,
                p,
            );
        }

        // The cell's own hit area, so a click cannot be stolen by the neighbour it overlaps by a pixel.
        //
        // **No tip on this widget.** It covers the cell's `S` and `M` keys and its caret, and egui allows one tooltip per layer which only
        // a widget that is a descendant of the holder may take over: a tip asked for here opens while the pointer is anywhere on
        // the cell and then blocks both keys. The words are on the name, which contains nothing else. The same fix, and the same
        // reason, as the mixer's strips (`ui::mixer_panel::draw_strip`).
        let response = ui.interact(
            cell_rect,
            ui.scope_id().with(format!("device-cell-{index}")),
            Sense::click_and_drag(),
        );
        // The name is the cell's words: click it and the device comes to the panel, then read it and you know what a cell is.
        // Click-only, so a drag that starts on the name is still the cell's — a press on `S`, `M` or the caret is refused below.
        let named = ui.interact(
            name_rect(cell_rect),
            ui.scope_id().with(format!("device-name-{index}")),
            Sense::click(),
        );
        let detail = state.device_detail(index);
        learn::hover_with(
            &named,
            state,
            tips::Control::DeviceCell,
            focus_target,
            detail.as_deref(),
        );
        if response.drag_stopped() {
            // Where the hand let go, read from this frame's cells: a release above or below the strip keeps the last cell it
            // was over, and a release on the machine's own slot asks nothing at all.
            let at = ui.input(|input| input.pointer.interact_pos());
            if let Some(drag) = state.strip_drag.take() {
                // An empty slot is not a drop target: `over` is looked up among the filled cells only, so a release over
                // an empty slot keeps the last filled cell the drag was over (or the machine's own slot, asking nothing).
                let over = at
                    .and_then(|at| filled.iter().position(|rect| rect.contains(at)))
                    .unwrap_or(drag.over);
                let from = state
                    .strip
                    .cells
                    .iter()
                    .position(|cell| cell.number == drag.number);
                if !filled.is_empty() && from != Some(over) {
                    state.device_request = Some(Request::MoveDevice {
                        number: drag.number,
                        to: over.min(filled.len() - 1),
                    });
                }
            }
        } else if response.drag_started() {
            // The pressed cell's **number**: a removal between the press and the release moves every index after its own, and
            // the number is the identity that survives it. A press on `SOLO`, `MUTE` or the caret belongs to that key — egui hands a
            // drag to any widget under the pointer that has a drag sense, so the cell has to say which part of itself a press
            // landed on.
            // The press, not where the pointer is now: egui starts a drag once the pointer has *moved*, so by this frame the
            // pointer may already be over another cell — and which part of the cell the hand pressed is the press's answer.
            let press = ui
                .input(|input| input.pointer.press_origin())
                .unwrap_or(cell_rect.center());
            // A card is modal by design: its shield wins the click, and a drag has to be refused here or it would reach the
            // rack behind a card — and the card is keyed by an index that a reorder changes under it.
            if !learning && !state.a_card_is_up() && !on_a_key(cell_rect, selected, press) {
                let at = ui
                    .input(|input| input.pointer.interact_pos())
                    .unwrap_or(press);
                let over = filled
                    .iter()
                    .position(|rect| rect.contains(at))
                    .unwrap_or(index);
                state.strip_drag = Some(StripDrag {
                    number: cell.number,
                    over,
                });
            }
        } else if response.dragged() {
            // A card opening mid-drag (F1–F3 on the keyboard) ends the gesture rather than letting it run on behind a shield.
            if state.a_card_is_up() {
                state.strip_drag = None;
            } else {
                let over = ui
                    .input(|input| input.pointer.interact_pos())
                    .and_then(|at| filled.iter().position(|rect| rect.contains(at)));
                if let (Some(over), Some(drag)) = (over, state.strip_drag.as_mut()) {
                    drag.over = over;
                }
            }
        }
        if response.clicked() || named.clicked() {
            if learning {
                learn::pick(state, &performance, focus_target);
            } else {
                state.device_request = Some(Request::Select(index));
            }
        }

        let soloed = state.solo.contains(&cell.number);
        let solo = transport::transport_button(
            ui,
            &format!("device-solo-{index}"),
            solo_rect(cell_rect),
            "S",
            soloed,
            p,
            None,
        );
        learn::hover(&solo, state, tips::Control::DeviceSolo, solo_target);
        if solo.clicked() {
            if learning {
                learn::pick(state, &performance, solo_target);
            } else {
                let chain = ui.input(|input| input.modifiers.shift);
                state.device_request = Some(Request::ClickSolo { index, chain });
            }
        }

        let mute = transport::transport_button(
            ui,
            &format!("device-mute-{index}"),
            mute_rect(cell_rect),
            "M",
            cell.muted,
            p,
            None,
        );
        learn::hover(&mute, state, tips::Control::DeviceMute, mute_target);
        if mute.clicked() {
            if learning {
                learn::pick(state, &performance, mute_target);
            } else {
                // The index it was drawn for, not the selected one: muting the device on the panel when another was clicked
                // is the bug this carries the index to avoid.
                let chain = ui.input(|input| input.modifiers.shift);
                state.device_request = Some(Request::ClickMute { index, chain });
            }
        }

        let key_lock = ui.interact(
            key_lock_rect(cell_rect),
            ui.scope_id().with(format!("device-key-lock-{index}")),
            Sense::click(),
        );
        learn::hover(
            &key_lock,
            state,
            tips::Control::DeviceKeyLock,
            key_lock_target,
        );
        if key_lock.clicked() {
            if learning {
                learn::pick(state, &performance, key_lock_target);
            } else {
                let chain = ui.input(|input| input.modifiers.shift);
                state.device_request = Some(Request::ClickKeyboardLock { index, chain });
            }
        }

        let auto_lock = ui.interact(
            auto_lock_rect(cell_rect),
            ui.scope_id().with(format!("device-auto-lock-{index}")),
            Sense::click(),
        );
        learn::hover(
            &auto_lock,
            state,
            tips::Control::DeviceAutoLock,
            auto_lock_target,
        );
        if auto_lock.clicked() {
            if learning {
                learn::pick(state, &performance, auto_lock_target);
            } else {
                let chain = ui.input(|input| input.modifiers.shift);
                state.device_request = Some(Request::ClickAutomationLock { index, chain });
            }
        }
        if selected {
            // The caret is drawn and registered after the cell's own hit area, so a click on the pixels they share is the
            // caret's: a later widget wins a hit-test tie. It writes `Open`, not `Select` — the device is already on the
            // panel, and what the click asks for is its card.
            let caret = caret_rect(cell_rect);
            let stroke = egui::Stroke::new(1.5 * s, p.led_accent);
            let middle = Pos2::new(caret.right(), caret.center().y);
            ui.painter()
                .line_segment([caret.left_top(), middle], stroke);
            ui.painter()
                .line_segment([middle, caret.left_bottom()], stroke);
            let response = ui.interact(
                caret,
                ui.scope_id().with(format!("device-caret-{index}")),
                Sense::click(),
            );
            tips::hover(&response, state.help(), tips::Control::DeviceCaret);
            if response.clicked() && !learning {
                state.device_request = Some(Request::Open(index));
            }
        }
    }

    // A drag in progress: the machine it carries lifts out of the shelf, and a line says the slot it would land in. Both are
    // strokes in the colours of the cells they are about, because the strip's cells wear their own devices' schemes.
    let drag = state.strip_drag;
    let from = drag.and_then(|drag| {
        state
            .strip
            .cells
            .iter()
            .position(|cell| cell.number == drag.number)
    });
    if let (Some(drag), Some(from)) = (drag, from)
        && let Some(landing_cell) = state.strip.cells.get(drag.over)
    {
        let lifted = theme::palette(state.strip.cells[from].scheme);
        ui.painter().rect_stroke(
            cells[from],
            3.0 * s,
            egui::Stroke::new(2.0 * s, lifted.led_accent),
            egui::StrokeKind::Inside,
        );
        if let Some([top, bottom]) = drop_marker(filled, from, drag.over, s) {
            let landing = theme::palette(landing_cell.scheme);
            ui.painter().line_segment(
                [top, bottom],
                egui::Stroke::new(2.0 * s, landing.led_accent),
            );
        }
    }

    paint_add(ui, state, area, s, p);
}

/// An empty slot in the strip: a recessed cell with a dim `EMPTY SLOT` caption, no keys, lamp or caret. It opens the
/// add-device picker on a click (unless a learn is choosing) and answers the pointer with the add key's own help.
fn paint_empty(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    cell: Rect,
    index: usize,
    s: f32,
    p: &theme::Palette,
) {
    let painter = ui.painter();
    painter.rect_filled(cell, 3.0 * s, p.well);
    painter.rect_stroke(
        cell,
        3.0 * s,
        p.silkscreen_stroke(s),
        egui::StrokeKind::Inside,
    );
    let font = theme::legend(11.0 * s);
    let caption = text::fit(painter, "EMPTY SLOT", font.clone(), cell.width() - 8.0 * s);
    painter.text(
        cell.center(),
        Align2::CENTER_CENTER,
        caption,
        font,
        p.silkscreen_dim,
    );
    let response = ui.interact(
        cell,
        ui.scope_id().with(format!("device-empty-{index}")),
        Sense::click(),
    );
    tips::hover(&response, state.help(), tips::Control::DeviceAdd);
    if response.clicked() && !learn::active(state.learn) {
        state.device_request = Some(Request::OpenPicker);
    }
}

/// The `+` at the strip's right wall: two strokes, greyed at the cap. It stays clickable when the rack is full — the
/// refusal is `Rack::add`'s to say, and a dead key would say nothing at all.
fn paint_add(ui: &mut egui::Ui, state: &mut PanelState, area: Rect, s: f32, p: &theme::Palette) {
    let add = layout::strip_add_rect(area);
    // The cap is the catalogue's answer, not a second comparison here: `+` greys when no kind can be added.
    let full = !DeviceKind::ALL
        .iter()
        .any(|kind| kind.enabled(state.strip.cells.len()));
    let colour = if full { p.led_off } else { p.silkscreen_dim };
    {
        let painter = ui.painter();
        let arm = add.width().min(add.height()) * 0.28;
        let middle = add.center();
        let stroke = egui::Stroke::new(2.0 * s, colour);
        painter.line_segment(
            [
                Pos2::new(middle.x - arm, middle.y),
                Pos2::new(middle.x + arm, middle.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(middle.x, middle.y - arm),
                Pos2::new(middle.x, middle.y + arm),
            ],
            stroke,
        );
    }
    let response = ui.interact(add, ui.scope_id().with("device-add"), Sense::click());
    tips::hover(&response, state.help(), tips::Control::DeviceAdd);
    if response.clicked() && !learn::active(state.learn) {
        // The picker offers every kind there is; `+` only opens it. It opens even at the cap — a dead key would say
        // nothing at all, and the picker's greyed rows are what say the rack is full.
        state.device_request = Some(Request::OpenPicker);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::MAX_DEVICES;

    fn area() -> Rect {
        Rect::from_min_size(Pos2::new(16.0, 0.0), egui::vec2(948.0, 62.0))
    }

    /// The strip is eight slots in two rows of four, inside the band at every scale; the keys stay clear of the name and
    /// the lamp in every cell, filled or not.
    #[test]
    fn the_strip_has_eight_slots_in_two_rows_at_every_scale() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE * scale);
            let strip_area = layout::layout(window).strip;
            let cells = layout::strip_cells(strip_area);
            assert_eq!(cells.len(), MAX_DEVICES);
            let columns = MAX_DEVICES.div_ceil(layout::STRIP_ROWS);
            for (index, cell) in cells.iter().enumerate() {
                assert!(
                    strip_area.contains_rect(*cell),
                    "slot {index} escapes at {scale}x"
                );
                let column = index % columns;
                let row = index / columns;
                assert_eq!(row, index / columns);
                assert!(
                    (cell.width() - cells[0].width()).abs() < 0.01,
                    "slots keep one width at {scale}x"
                );
                if column > 0 {
                    assert!(cells[index - 1].right() < cell.left());
                }
                if row > 0 {
                    assert!(cell.top() > cells[column].bottom());
                }
            }
            assert!(
                cells[columns].top() > cells[0].bottom(),
                "the second row starts under the first"
            );
            assert!(cells[MAX_DEVICES - 1].bottom() <= strip_area.bottom());
        }
    }

    #[test]
    fn a_cell_is_wide_enough_for_a_name_and_the_lamp_never_moves() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE * scale);
            let strip_area = layout::layout(window).strip;
            for cell in layout::strip_cells(strip_area) {
                // The keys sit at the cell's right edge, so a wide name eats the name, never the keys or the lamp.
                let lamp = lamp_rect(cell);
                let solo = solo_rect(cell);
                let mute = mute_rect(cell);
                assert!(lamp.right() <= cell.right());
                assert!(
                    solo.left() >= lamp.right(),
                    "the lamp and SOLO do not overlap at {scale}x"
                );
                assert!(
                    mute.left() >= solo.right(),
                    "SOLO and MUTE do not overlap at {scale}x"
                );
                assert!(
                    name_rect(cell).right() <= lamp.left(),
                    "a name can never be drawn over the lamp at {scale}x"
                );
                assert!(
                    name_rect(cell).width() > 0.0,
                    "a cell needs a name at {scale}x"
                );
                assert!(cell.contains_rect(solo));
                assert!(cell.contains_rect(mute));
            }
        }
    }

    /// The marker is the slot the machine would land in, and nothing at all when the drag would change nothing.
    #[test]
    fn a_drop_marker_names_the_edge_the_machine_would_land_on() {
        let slots = layout::strip_cells(area());
        let cells = &slots[..3];

        assert!(
            drop_marker(cells, 1, 1, 1.0).is_none(),
            "a drag that changes nothing has no marker"
        );
        assert!(
            drop_marker(cells, 0, 3, 1.0).is_none(),
            "and neither has one past the strip"
        );
        assert!(drop_marker(cells, 3, 0, 1.0).is_none());

        let forward = drop_marker(cells, 2, 0, 1.0).expect("toward the front");
        assert_eq!(
            forward[0].x,
            cells[0].left(),
            "it lands before the cell it is over"
        );
        assert!(
            forward[0].y < cells[0].top(),
            "the stroke runs past the cell"
        );
        assert!(forward[1].y > cells[0].bottom());

        let back = drop_marker(cells, 0, 2, 1.0).expect("toward the back");
        assert_eq!(
            back[0].x,
            cells[2].right(),
            "it lands after the cell it is over"
        );
    }

    /// The two lock keys sit left of SOLO, clear of the lamp and the name, and inside every slot cell at every scale.
    #[test]
    fn the_lock_keys_sit_left_of_solo_and_clear_the_lamp_and_name() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE * scale);
            let strip_area = layout::layout(window).strip;
            for cell in layout::strip_cells(strip_area) {
                let lamp = lamp_rect(cell);
                let key = key_lock_rect(cell);
                let auto = auto_lock_rect(cell);
                let solo = solo_rect(cell);
                let mute = mute_rect(cell);
                let name = name_rect(cell);
                assert!(
                    cell.contains_rect(key) && cell.contains_rect(auto),
                    "a lock key escapes its cell at {scale}x"
                );
                assert!(key.width() > 0.0 && key.height() > 0.0);
                assert!(auto.width() > 0.0 && auto.height() > 0.0);
                assert!(
                    lamp.right() <= key.left(),
                    "the lamp clears the lock keys at {scale}x"
                );
                assert!(
                    key.right() <= auto.left(),
                    "the lock keys do not overlap each other at {scale}x"
                );
                assert!(
                    auto.right() <= solo.left(),
                    "the lock keys sit left of SOLO at {scale}x"
                );
                assert!(solo.right() <= mute.left());
                for other in [lamp, solo, mute, name] {
                    assert!(
                        !key.intersects(other) && !auto.intersects(other),
                        "a lock key overlaps {other:?} at {scale}x"
                    );
                }
                assert!(
                    name.width() > 0.0,
                    "a cell still has room for its name at {scale}x"
                );
            }
        }
    }

    /// A zero counter never lights, and a counter advance lights for exactly the hold window before clearing.
    #[test]
    fn a_lamp_lights_on_advance_for_the_hold_then_clears() {
        let t0 = Instant::now();
        let mut lamps = MidiLamps::default();
        assert!(!lamps.lit(1, 0, t0), "an initial zero counter stays dark");
        assert!(
            !lamps.lit(1, 0, t0 + Duration::from_secs(1)),
            "and still dark however long the frame waits"
        );
        assert!(lamps.lit(1, 1, t0), "a counter advance lights the lamp");
        assert!(
            lamps.lit(1, 1, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS - 1)),
            "the same counter stays lit before the deadline"
        );
        assert!(
            !lamps.lit(1, 1, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "the lamp clears at the deadline"
        );
        assert!(
            !lamps.lit(1, 1, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS + 1)),
            "and stays dark after it"
        );
    }

    /// A second advance during the hold pushes the deadline out from the new message.
    #[test]
    fn a_new_counter_extends_the_hold() {
        let t0 = Instant::now();
        let mut lamps = MidiLamps::default();
        assert!(lamps.lit(1, 1, t0));
        let t1 = t0 + Duration::from_millis(100);
        assert!(
            lamps.lit(1, 2, t1),
            "the extension lights from the new message"
        );
        assert!(
            lamps.lit(1, 2, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS + 50)),
            "which holds past the first message's deadline"
        );
        assert!(
            !lamps.lit(1, 2, t1 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "and clears at the extended deadline"
        );
    }

    /// Each device has its own timer and its own seen counter.
    #[test]
    fn each_devices_lamp_is_independent() {
        let t0 = Instant::now();
        let mut lamps = MidiLamps::default();
        assert!(lamps.lit(1, 1, t0), "device 1 advances and lights");
        assert!(
            !lamps.lit(2, 0, t0),
            "device 2 has no activity and stays dark"
        );
        assert!(
            lamps.lit(1, 1, t0 + Duration::from_millis(100)),
            "device 1's own timer holds"
        );
        assert!(
            !lamps.lit(2, 0, t0 + Duration::from_millis(100)),
            "while device 2 stays dark"
        );
        assert!(
            !lamps.lit(1, 1, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "device 1 clears at its deadline"
        );
        assert!(
            lamps.lit(2, 1, t0 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "and device 2 advancing lights its own lamp"
        );
    }

    /// A lower counter means the device's state was replaced: the tracker resets silently and only a later advance lights.
    #[test]
    fn a_backwards_counter_resets_without_lighting() {
        let t0 = Instant::now();
        let mut lamps = MidiLamps::default();
        assert!(lamps.lit(1, 5, t0));
        let t1 = t0 + Duration::from_millis(10);
        assert!(
            !lamps.lit(1, 2, t1),
            "a lower counter resets the tracker without lighting"
        );
        assert!(
            !lamps.lit(1, 2, t1 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "and the reset state stays dark"
        );
        assert!(
            lamps.lit(1, 3, t1 + Duration::from_millis(MIDI_LAMP_HOLD_MS)),
            "a later advance above the reset counter lights again"
        );
    }

    /// A press on `SOLO`, `MUTE`, either lock key or the caret is that key's, and a press anywhere else in the cell is
    /// the machine's.
    #[test]
    fn the_cells_own_keys_hold_their_own_presses() {
        let cell = layout::strip_cells(area())[1];
        assert!(on_a_key(cell, false, key_lock_rect(cell).center()));
        assert!(on_a_key(cell, false, auto_lock_rect(cell).center()));
        assert!(on_a_key(cell, false, solo_rect(cell).center()));
        assert!(on_a_key(cell, false, mute_rect(cell).center()));
        assert!(!on_a_key(cell, false, caret_rect(cell).center()));
        assert!(on_a_key(cell, true, caret_rect(cell).center()));
        assert!(!on_a_key(cell, true, cell.left_center()));
        assert!(!on_a_key(cell, true, name_rect(cell).center()));
    }
}
