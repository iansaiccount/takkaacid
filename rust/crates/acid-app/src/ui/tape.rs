//! The tape deck in the top band: six keys drawn as shapes, and the two tempo nudge keys beside the readout.
//!
//! Shapes, not characters: this face may not use a font glyph, so a play key is a triangle the painter builds rather than a
//! `▶` from whatever font the machine happens to have. The catalogue here is the same idea as `Knobs` or `Switch` — one place
//! that says which keys exist, in which order, and whether each is wired — and the layout's `TAPE_COUNT` derives from it, so a
//! seventh key is a variant and a cell, never a second positional list.

use eframe::egui::{self, Pos2, Rect, Shape, Stroke};

use super::{arrow_selector, face, learn, panel, theme, tips, transport};
use crate::automation::{AutomationTarget, tempo_to_lane};
use crate::midi::performance::PerformanceTarget;
use crate::song_key::SongKey;
use crate::state::SharedState;
use eframe::egui::Ui;

use super::PanelState;

/// The deck's keys, left to right, the way a tape deck reads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TapeKey {
    Back,
    Play,
    Pause,
    Stop,
    Forward,
    Record,
    /// Stop everything now and silence all sound, including effect tails.
    Panic,
}

impl TapeKey {
    pub const ALL: [TapeKey; 7] = [
        TapeKey::Back,
        TapeKey::Play,
        TapeKey::Pause,
        TapeKey::Stop,
        TapeKey::Forward,
        TapeKey::Record,
        TapeKey::Panic,
    ];

    /// What the key does, for a tooltip.
    pub fn tip(self) -> tips::Control {
        match self {
            TapeKey::Back => tips::Control::TapeBack,
            TapeKey::Play => tips::Control::TapePlay,
            TapeKey::Pause => tips::Control::TapePause,
            TapeKey::Stop => tips::Control::Stop,
            TapeKey::Forward => tips::Control::TapeForward,
            TapeKey::Record => tips::Control::TapeRecord,
            TapeKey::Panic => tips::Control::Panic,
        }
    }

    /// Whether pressing it asks the transport for something.
    pub fn wired(self) -> bool {
        // One answer, not two: a key is wired because it asks for something.
        self.request().is_some()
    }

    /// The request a press asks for, if it asks for one.
    fn request(self) -> Option<transport::Request> {
        match self {
            TapeKey::Play => Some(transport::Request::Play),
            TapeKey::Pause => Some(transport::Request::Pause),
            TapeKey::Stop => Some(transport::Request::Stop),
            TapeKey::Panic => Some(transport::Request::Panic),
            TapeKey::Record => Some(transport::Request::Record),
            TapeKey::Back => Some(transport::Request::StepBar(-1)),
            TapeKey::Forward => Some(transport::Request::StepBar(1)),
        }
    }

    /// The performance target a wired key teaches while LEARN is choosing, if any.
    pub fn performance_target(self) -> Option<PerformanceTarget> {
        match self {
            TapeKey::Play => Some(PerformanceTarget::Play),
            TapeKey::Pause => Some(PerformanceTarget::Pause),
            TapeKey::Stop => Some(PerformanceTarget::Stop),
            TapeKey::Panic => Some(PerformanceTarget::Panic),
            TapeKey::Record => Some(PerformanceTarget::Record),
            TapeKey::Back => Some(PerformanceTarget::BarBack),
            TapeKey::Forward => Some(PerformanceTarget::BarForward),
        }
    }
}

/// Paint the deck and the tempo stepper. Returns what a press asked for, if anything.
pub fn draw(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    top: Rect,
    scale: f32,
    p: &theme::Palette,
) -> Option<transport::Request> {
    let mut asked = None;
    let transport = shared.transport();
    let learning = learn::active(state.learn);
    let phase = state.record.phase;
    let performance = std::sync::Arc::clone(&state.performance);
    for (key, rect) in TapeKey::ALL.iter().zip(panel::tape_cells(top)) {
        let response = key_key(ui, *key, rect, scale, p, transport, phase);
        if let Some(target) = key.performance_target() {
            learn::hover(&response, state, key.tip(), target);
        } else {
            tips::hover(&response, state.help(), key.tip());
        }
        if let Some(target) = key.performance_target() {
            if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                panel::learn_highlight(ui.painter(), rect, scale, p, outline);
            }
            if response.clicked() {
                if learning {
                    learn::pick(state, &performance, target);
                } else {
                    asked = key.request();
                }
                continue;
            }
        }
        if response.clicked() {
            if learning {
                continue;
            }
            asked = key.request();
        }
    }

    let stepper = panel::tempo_stepper_cells(top);
    let tempo_editable = face::hand_begin(
        state,
        AutomationTarget::Tempo,
        tempo_to_lane(shared.tempo_bpm.get()),
        learning,
    )
    .editable;
    for (which, rect, up) in [(0usize, stepper[0], false), (2usize, stepper[2], true)] {
        let id = if which == 0 {
            "tape-tempo-down"
        } else {
            "tape-tempo-up"
        };
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        // The stacked arrow keys wear the same face and arrow as every other up/down selector.
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        let target = if which == 0 {
            PerformanceTarget::TempoDown
        } else {
            PerformanceTarget::TempoUp
        };
        learn::hover(
            &response,
            state,
            if which == 0 {
                tips::Control::TempoDown
            } else {
                tips::Control::TempoUp
            },
            target,
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, scale, p, outline);
        }
        if response.clicked() {
            if learning {
                learn::pick(state, &performance, target);
            } else if tempo_editable {
                asked = Some(transport::Request::NudgeTempo(if which == 0 {
                    -1
                } else {
                    1
                }));
            }
        }
    }
    draw_key_picker(ui, state, shared, top, scale, p);
    asked
}

/// The song key picker: the two arrows step through `OFF` and the twenty-four keys, the well shows the current one, and
/// nothing here is a learn target — a learn in progress ignores a click rather than picking or changing the key.
fn draw_key_picker(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    top: Rect,
    scale: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let current = shared.song_key();
    let cells = panel::key_stepper_cells(top);
    let mut step: i8 = 0;
    for (rect, up, id, delta) in [
        (cells[0], false, "tape-key-down", -1i8),
        (cells[2], true, "tape-key-up", 1i8),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        tips::hover(&response, state.help(), tips::Control::SongKey);
        if response.clicked() && !learning {
            step = delta;
        }
    }
    let display = ui.interact(
        cells[1],
        ui.scope_id().with("tape-key-display"),
        egui::Sense::hover(),
    );
    tips::hover(&display, state.help(), tips::Control::SongKey);
    let value = current
        .map(SongKey::label)
        .unwrap_or_else(|| "OFF".to_string());
    arrow_selector::paint_well(
        ui.painter(),
        cells[1],
        &value,
        arrow_selector::value_ink(current.is_some(), p),
        "KEY",
        scale,
        p,
    );
    if step != 0 {
        let index = current.map_or(0, SongKey::picker_index);
        let next =
            (index as isize + isize::from(step)).clamp(0, SongKey::ALL.len() as isize) as usize;
        let next = SongKey::from_picker_index(next);
        if next != current {
            shared.set_song_key(next);
            state.dirty = true;
        }
    }
}

/// One key: its face, its symbol, and the hover ring. A key with no request is drawn dim, so it cannot promise something it
/// does not drive.
fn key_key(
    ui: &mut Ui,
    key: TapeKey,
    rect: Rect,
    scale: f32,
    p: &theme::Palette,
    transport: crate::device::Transport,
    phase: crate::record::Phase,
) -> egui::Response {
    let id = format!("tape-{key:?}").to_lowercase();
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    let armed = matches!(phase, crate::record::Phase::Armed);
    let recording = matches!(phase, crate::record::Phase::Recording);
    let lit = match key {
        TapeKey::Play => matches!(transport, crate::device::Transport::Playing),
        TapeKey::Pause => matches!(transport, crate::device::Transport::Paused),
        TapeKey::Record => armed || recording,
        // The rest light nothing: `STOP` is where the transport is not, and the stepping keys are momentary with no
        // transport state of their own. A key lit by a state it does not drive would be the face telling the player it
        // did something.
        TapeKey::Stop | TapeKey::Back | TapeKey::Forward | TapeKey::Panic => false,
    };
    let ink = if !key.wired() {
        p.silkscreen_dim
    } else if matches!(key, TapeKey::Record) && armed {
        p.led_accent
    } else if matches!(key, TapeKey::Record) && recording {
        p.led_on
    } else if lit {
        p.lit_ink
    } else {
        p.silkscreen
    };
    let painter = ui.painter();
    theme::key_face(painter, rect, scale, lit, p);
    symbol(painter, key, rect, ink);
    if response.hovered() {
        theme::key_ring(painter, rect, scale, lit, p);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// The six symbols, drawn inside `rect`. Triangles for play and the two directions, bars for pause, a square for stop, a
/// filled circle for record — the shapes a deck has used for fifty years.
///
/// Every arrow goes through [`arrow`], which takes the direction as a sign: the first version built the two rewind/fast-forward
/// triangles by hand and drew them pointing the wrong way — the screenshot showed a deck whose back key pointed forward.
fn symbol(painter: &egui::Painter, key: TapeKey, rect: Rect, ink: egui::Color32) {
    let c = rect.center();
    let unit = rect.width() * 0.30;
    match key {
        TapeKey::Play => {
            painter.add(arrow(c.x + unit * 0.55, c.y, unit, 1.0, ink));
        }
        // Back and forward are the same arrow twice, pointing the way the key moves the playhead.
        // Two arrows make a pair `2 * unit * 1.05` wide, so a pair centred on the key starts half that from the centre.
        TapeKey::Back => {
            for shift in [-unit * 0.52, unit * 0.52] {
                painter.add(arrow(c.x + shift - unit * 0.5, c.y, unit, -1.0, ink));
            }
        }
        TapeKey::Forward => {
            for shift in [-unit * 0.52, unit * 0.52] {
                painter.add(arrow(c.x + shift + unit * 0.5, c.y, unit, 1.0, ink));
            }
        }
        TapeKey::Pause => {
            let w = unit * 0.42;
            for side in [-1.0f32, 1.0] {
                let x = c.x + side * unit * 0.45 - w * 0.5;
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x, c.y - unit), egui::vec2(w, unit * 2.0)),
                    0.0,
                    ink,
                );
            }
        }
        TapeKey::Stop => {
            painter.rect_filled(
                Rect::from_center_size(c, egui::vec2(unit * 1.6, unit * 1.6)),
                0.0,
                ink,
            );
        }
        TapeKey::Record => {
            painter.circle_filled(c, unit * 0.85, ink);
        }
        TapeKey::Panic => {
            // A closed outline triangle, an exclamation bar and a dot, built from strokes and a circle.
            let stroke = Stroke::new((unit * 0.17).max(1.0), ink);
            let top = Pos2::new(c.x, c.y - unit * 0.95);
            let left = Pos2::new(c.x - unit * 0.95, c.y + unit * 0.78);
            let right = Pos2::new(c.x + unit * 0.95, c.y + unit * 0.78);
            painter.add(Shape::line(vec![top, right, left, top], stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - unit * 0.38),
                    Pos2::new(c.x, c.y + unit * 0.16),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + unit * 0.47), unit * 0.11, ink);
        }
    }
}

/// One arrowhead with its apex at `x` and its body behind it, `direction` being `1.0` for "points right" and `-1.0` for
/// "points left". The sign is the only thing that decides which way it looks, so the two directions cannot disagree.
fn arrow(x: f32, y: f32, unit: f32, direction: f32, ink: egui::Color32) -> Shape {
    let apex = Pos2::new(x, y);
    let base = x - direction * unit * 0.95;
    Shape::convex_polygon(
        vec![
            apex,
            Pos2::new(base, y - unit * 0.8),
            Pos2::new(base, y + unit * 0.8),
        ],
        ink,
        Stroke::NONE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_deck_key_is_wired_and_asks_for_its_request() {
        for key in TapeKey::ALL {
            assert!(key.wired(), "{key:?} asks for something");
        }
        assert_eq!(
            TapeKey::Back.request(),
            Some(transport::Request::StepBar(-1))
        );
        assert_eq!(
            TapeKey::Forward.request(),
            Some(transport::Request::StepBar(1))
        );
    }
}
