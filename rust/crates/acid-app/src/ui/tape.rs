//! The tape deck in the top band: six keys drawn as shapes, and the two tempo nudge keys beside the readout.
//!
//! Shapes, not characters: this face may not use a font glyph, so a play key is a triangle the painter builds rather than a
//! `▶` from whatever font the machine happens to have. The catalogue here is the same idea as `Knobs` or `Switch` — one place
//! that says which keys exist, in which order, and whether each is wired — and the layout's `TAPE_COUNT` derives from it, so a
//! seventh key is a variant and a cell, never a second positional list.

use eframe::egui::{self, Pos2, Rect, Shape, Stroke, StrokeKind};

use super::{learn, panel, theme, tips, transport};
use crate::midi::performance::PerformanceTarget;
use crate::state::SharedState;
use eframe::egui::Ui;

use super::PanelState;

/// The words the three unwired deck keys answer with, in one place.
///
/// The keyboard's shortcuts for the same three keys say the same thing, so they read these rather than repeating them: two
/// copies of a sentence drift, and the one nobody pins is the one that rots.
pub const BACK_NOT_WIRED: &str = "BACK IS NOT WIRED YET";
pub const FORWARD_NOT_WIRED: &str = "FORWARD IS NOT WIRED YET";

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

    /// What the key does, for a tooltip. A key that is not wired says so in its own words rather than promising.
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

    /// Whether pressing it does anything yet. The unwired three are drawn in the unlit face and their tip says "not wired".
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
            TapeKey::Back | TapeKey::Forward => None,
        }
    }

    /// The performance target a wired key teaches while LEARN is choosing, if any.
    pub fn performance_target(self) -> Option<PerformanceTarget> {
        match self {
            TapeKey::Play => Some(PerformanceTarget::Play),
            TapeKey::Pause => Some(PerformanceTarget::Pause),
            TapeKey::Stop => Some(PerformanceTarget::Stop),
            TapeKey::Panic => Some(PerformanceTarget::Panic),
            TapeKey::Back | TapeKey::Forward | TapeKey::Record => None,
        }
    }

    /// What a press says when it asks for nothing, or `None` for a key that is wired.
    ///
    /// `None` is the honest answer for a wired key: its notice never comes from here, and the alternative — a third string for
    /// "this cannot happen" — was a lie no compiler could see. The words themselves are the consts above, which the keyboard's
    /// shortcuts read too.
    pub fn notice(self) -> Option<&'static str> {
        match self {
            TapeKey::Back => Some(BACK_NOT_WIRED),
            TapeKey::Forward => Some(FORWARD_NOT_WIRED),
            TapeKey::Record => None,
            TapeKey::Play | TapeKey::Pause | TapeKey::Stop | TapeKey::Panic => None,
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
            // A key with nothing behind it still answers: a silent key reads as broken, and the notice is the promise being
            // honest. A wired key has a request, so it has no notice.
            if let Some(words) = key.notice() {
                state.notify(words);
            }
        }
    }

    let stepper = panel::tempo_stepper_cells(top);
    // One plate behind the pair and the number: the tempo is a section, not three keys that happen to be near each other.
    // An outline, not a fill: the number is painted by the display code before this runs, and a plate would bury it. The
    // stroke is what says the pair and the number are one section.
    ui.painter().rect_stroke(
        panel::tempo_section_rect(top),
        3.0 * scale,
        p.silkscreen_stroke(scale),
        StrokeKind::Inside,
    );
    for (which, rect) in [(0usize, stepper[0]), (2usize, stepper[2])] {
        let id = if which == 0 {
            "tape-tempo-down"
        } else {
            "tape-tempo-up"
        };
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        let painter = ui.painter();
        // The stepper's two keys are keys: the same face and the same radius as the deck's, drawn in the caller's palette.
        theme::key_face(painter, rect, scale, false, p);
        // A `−` and a `+` drawn as bars: two characters this face may not use, so they are strokes.
        let thick = 1.6 * scale;
        let arm = rect.width() * 0.28;
        painter.line_segment(
            [
                Pos2::new(rect.center().x - arm, rect.center().y),
                Pos2::new(rect.center().x + arm, rect.center().y),
            ],
            Stroke::new(thick, p.silkscreen),
        );
        if which == 2 {
            painter.line_segment(
                [
                    Pos2::new(rect.center().x, rect.center().y - arm),
                    Pos2::new(rect.center().x, rect.center().y + arm),
                ],
                Stroke::new(thick, p.silkscreen),
            );
        }
        if response.hovered() {
            theme::key_ring(painter, rect, scale, false, p);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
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
            } else {
                asked = Some(transport::Request::NudgeTempo(if which == 0 {
                    -1
                } else {
                    1
                }));
            }
        }
    }
    asked
}

/// One key: its face, its symbol, and the hover ring. The symbol is the only thing that says which key it is, so the three
/// unwired keys are drawn dim — a bright triangle that does nothing would be a promise.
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
        // The rest light nothing: `STOP` is where the transport is not, and the two unwired keys have no transport to
        // light from. A key lit by a state it does not drive would be the face telling the player it did something.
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
    fn the_two_unwired_keys_answer_with_their_words() {
        assert_eq!(TapeKey::Back.notice(), Some(BACK_NOT_WIRED));
        assert_eq!(TapeKey::Forward.notice(), Some(FORWARD_NOT_WIRED));
        assert_eq!(TapeKey::Record.notice(), None, "RECORD is wired now");
        for words in [BACK_NOT_WIRED, FORWARD_NOT_WIRED] {
            assert!(words.is_ascii(), "the face may not print a glyph");
        }
    }

    #[test]
    fn a_wired_key_has_no_notice() {
        // One keystroke away from a key that both plays and prints words: the notice belongs to the unwired three, and
        // `None` is what says so.
        for key in [TapeKey::Play, TapeKey::Pause, TapeKey::Stop, TapeKey::Panic] {
            assert_eq!(key.notice(), None, "{key:?} is wired");
            assert!(key.wired(), "{key:?} asks for something");
        }
    }
}
