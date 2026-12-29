//! The knob: a painted 270° rotary control with vertical drag, shift-fine mode, wheel and double-click
//! reset.
//!
//! The pure parts (drag maths, angle, arc geometry) are tested; the painted result is checked by eye in the
//! assembled panel (Task 32). No font glyph is ever used as a knob's face — the indicator is a drawn line.

use egui::{Pos2, Rect, Response, vec2};

use super::{layout, theme};

/// The height of a main tone dial face and of the `ALGO`/`ZONE` selector block in the seven-cell tone row, in design pixels.
const TONE_FACE_HEIGHT: f32 = 78.0;
/// The height of a small dial face (ADSR, LFO, performance) in its row, in design pixels.
const SMALL_FACE_HEIGHT: f32 = 42.0;

/// Where one main tone control sits inside its cell: the dial face (or selector block), its caption line, and the
/// matching diameter/label height. The dial, the selector and the waveform detents all read this one geometry so the
/// three cannot drift off one another's baseline.
#[derive(Clone, Copy, Debug)]
pub struct ToneFace {
    pub rect: Rect,
    pub face: Rect,
    pub diameter: f32,
    pub label_height: f32,
}

/// The label band height for a tone dial of `diameter`.
fn label_height(diameter: f32) -> f32 {
    (diameter * 0.22).max(10.0)
}

/// Lay a main tone control into its cell: the dial and selector share one height, centred vertically with the caption
/// line underneath it. `cell` is the seven-cell row's cell; `s` is the panel scale for design constants.
pub fn tone_face(cell: Rect, s: f32) -> ToneFace {
    let inner = cell.shrink(2.0 * s);
    // Derived from the cell's own band scale rather than the font scale's 0.65..1.6 clamp: on a very large or unusually
    // small window the dial still scales with its band and never outgrows its cell.
    let unit = cell.height() / layout::KNOB_BAND_HEIGHT;
    let raw = (TONE_FACE_HEIGHT * unit)
        .min(inner.width().max(0.0))
        .min((inner.height().max(0.0) - 10.0).max(0.0));
    let diameter = raw;
    let label = label_height(diameter);
    let total = diameter + label;
    let top = inner.top() + ((inner.height() - total) * 0.5).max(0.0);
    let left = cell.center().x - diameter * 0.5;
    let rect = Rect::from_min_size(Pos2::new(left, top), vec2(diameter, total));
    ToneFace {
        rect,
        face: Rect::from_min_size(Pos2::new(left, top), vec2(diameter, diameter)),
        diameter,
        label_height: label,
    }
}

/// Lay a tone control into a split tone-row cell while keeping the dial's scale from the whole knob band.
pub fn tone_face_in(cell: Rect, band_height: f32, s: f32) -> ToneFace {
    face_in(cell, band_height, s, TONE_FACE_HEIGHT, 2.0)
}
/// Lay a small dial (ADSR, LFO or performance row) into its cell, scaled from the whole knob band. The cell is the
/// full group/row height (62 design px); its 42 px dial and 10 px caption are centred vertically inside it.
pub fn small_face(cell: Rect, band_height: f32, s: f32) -> ToneFace {
    face_in(cell, band_height, s, SMALL_FACE_HEIGHT, 0.0)
}

/// Shared face arithmetic for the split rows: the label gets its own line first, then the dial takes what is left of the
/// row height and the cell width.
fn face_in(cell: Rect, band_height: f32, s: f32, face_height: f32, shrink: f32) -> ToneFace {
    let inner = cell.shrink(shrink * s);
    let unit = band_height / layout::KNOB_BAND_HEIGHT;
    let max_diameter = (face_height * unit)
        .min(inner.width().max(0.0))
        .min(inner.height().max(0.0));
    let label = label_height(max_diameter);
    let diameter = max_diameter.min((inner.height() - label).max(0.0));
    let label = label_height(diameter);
    let total = diameter + label;
    let top = inner.top() + ((inner.height() - total) * 0.5).max(0.0);
    let left = cell.center().x - diameter * 0.5;
    let rect = Rect::from_min_size(Pos2::new(left, top), vec2(diameter, total));
    ToneFace {
        rect,
        face: Rect::from_min_size(Pos2::new(left, top), vec2(diameter, diameter)),
        diameter,
        label_height: label,
    }
}

/// Pixels of vertical drag for the full `0.0..=1.0` range.
pub fn knob_travel_pixels() -> f32 {
    180.0
}

/// A knob value moved by a vertical drag. Up is positive; `fine` divides the travel by ten.
pub fn value_from_drag(start: f32, dy_pixels: f32, fine: bool) -> f32 {
    let travel = knob_travel_pixels() * if fine { 10.0 } else { 1.0 };
    (start - dy_pixels / travel).clamp(0.0, 1.0)
}

/// The indicator angle in radians: `-135°` at 0.0, `0` at centre, `+135°` at 1.0.
pub fn angle_for(value: f32) -> f32 {
    (value.clamp(0.0, 1.0) - 0.5) * 270f32.to_radians()
}

/// One point on a circle in screen space, where angle 0 is 12 o'clock and positive is clockwise.
fn arc_point(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    Pos2::new(
        center.x + radius * angle.sin(),
        center.y - radius * angle.cos(),
    )
}

/// The value arc: from 7 o'clock round to wherever `value` puts the indicator.
pub fn arc_points(center: Pos2, radius: f32, value: f32) -> Vec<Pos2> {
    let start = -135f32.to_radians();
    let end = angle_for(value);
    let step = 9f32.to_radians();
    let segments = ((end - start) / step).ceil().max(1.0) as usize;
    (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            arc_point(center, radius, start + (end - start) * t)
        })
        .collect()
}

/// Paint a knob and handle its input: vertical drag (shift = fine), wheel, double-click to centre.
pub fn knob(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    value: &mut f32,
    diameter: f32,
    p: &theme::Palette,
) -> Response {
    knob_in(ui, id, label, value, diameter, p, true)
}

/// A dial drawn disabled: its face and caption are dimmed, its value arc is unlit, and drag, click and wheel are
/// ignored. The value is still painted, so a stored density a controller can write shows through the grey dial.
pub fn knob_disabled(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    value: f32,
    diameter: f32,
    p: &theme::Palette,
) -> Response {
    let mut held = value;
    knob_in(ui, id, label, &mut held, diameter, p, false)
}

fn knob_in(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    value: &mut f32,
    diameter: f32,
    p: &theme::Palette,
    enabled: bool,
) -> Response {
    let label_height = label_height(diameter);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(diameter, diameter + label_height),
        egui::Sense::hover(),
    );
    // The caller owns the identity, so seven knobs in a row stay distinguishable.
    // Click and drag: a drag-only sense never reports `double_clicked`, so double-click to centre would be dead.
    // A disabled knob only watches hover, so a face drag, click or wheel cannot move it.
    let sense = if enabled {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let center = Pos2::new(rect.center().x, rect.top() + diameter / 2.0);

    if enabled {
        if response.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            *value = value_from_drag(*value, response.drag_delta().y, fine);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                *value = (*value + scroll * 0.002).clamp(0.0, 1.0);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if response.double_clicked() {
            *value = 0.5;
        }
    }

    let painter = ui.painter();
    let radius = diameter / 2.0;
    let line = (radius * 0.12).max(2.0);
    painter.circle_filled(center, radius, p.well);
    painter.circle_filled(
        center,
        radius * 0.86,
        if enabled { p.panel_raised } else { p.panel },
    );
    painter.circle_stroke(center, radius * 0.58, egui::Stroke::new(line, p.panel));
    painter.add(egui::Shape::line(
        arc_points(center, radius * 0.95, 1.0),
        p.silkscreen_stroke(line * 0.8),
    ));
    let lit = arc_points(center, radius * 0.95, *value);
    if lit.len() > 1 {
        painter.add(egui::Shape::line(
            lit,
            egui::Stroke::new(line, if enabled { p.led_on } else { p.led_off }),
        ));
    }
    let angle = angle_for(*value);
    painter.line_segment(
        [
            arc_point(center, radius * 0.30, angle),
            arc_point(center, radius * 0.80, angle),
        ],
        egui::Stroke::new(
            line,
            if enabled {
                p.raised_ink
            } else {
                p.silkscreen_dim
            },
        ),
    );
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - label_height / 2.0),
        egui::Align2::CENTER_CENTER,
        label,
        theme::legend(label_height * 0.8),
        if enabled {
            p.silkscreen
        } else {
            p.silkscreen_dim
        },
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Knob;

    #[test]
    fn dragging_up_180_pixels_covers_the_whole_range() {
        assert!((value_from_drag(0.5, -180.0, false) - 1.0).abs() < 1e-5);
        assert!((value_from_drag(0.5, 180.0, false) - 0.0).abs() < 1e-5);
    }

    #[test]
    fn fine_mode_is_ten_times_gentler_and_never_leaves_the_range() {
        let coarse = value_from_drag(0.5, -18.0, false);
        let fine = value_from_drag(0.5, -18.0, true);
        assert!((coarse - 0.6).abs() < 1e-4);
        assert!((fine - 0.51).abs() < 1e-4);
        assert_eq!(value_from_drag(0.95, -500.0, false), 1.0);
        assert_eq!(value_from_drag(0.05, 500.0, false), 0.0);
    }

    #[test]
    fn the_arc_sweeps_270_degrees_from_seven_to_five_oclock() {
        assert!((angle_for(0.0) + 135f32.to_radians()).abs() < 1e-5);
        assert!(angle_for(0.5).abs() < 1e-5);
        assert!((angle_for(1.0) - 135f32.to_radians()).abs() < 1e-5);
        let points = arc_points(Pos2::new(100.0, 100.0), 40.0, 0.5);
        assert!(points.len() > 8);
        assert!(
            points
                .iter()
                .all(|p| (p.distance(Pos2::new(100.0, 100.0)) - 40.0).abs() < 0.01)
        );
    }

    #[test]
    fn the_knob_is_not_a_font_glyph() {
        // Guard from AGENTS.md: icons must be drawn or loaded, never a font glyph. The captions live in the catalogue
        // now, so the guard walks it: a knob cannot ship a legend the bundled font would draw as a box.
        let shared = crate::state::SharedState::new();
        for knob in Knob::ALL {
            let label = knob.label(&shared);
            assert!(label.is_ascii(), "knob label must be ASCII: {label}");
        }
        assert_eq!(Knob::ALL.len(), 7);
    }

    /// Drive one knob through a list of frames of raw input, returning the final value.
    fn drag_frames(events_per_frame: Vec<Vec<egui::Event>>, shift: bool, diameter: f32) -> f32 {
        let mut value = 0.5f32;
        let ctx = egui::Context::default();
        // A widget must exist for one frame before egui can route a press to it: interaction uses the
        // previous frame's widget rects.
        for events in core::iter::once(Vec::new()).chain(events_per_frame) {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400.0, 400.0),
                )),
                ..Default::default()
            };
            if shift {
                input
                    .events
                    .push(egui::Event::ModifiersChanged(egui::Modifiers {
                        shift: true,
                        ..Default::default()
                    }));
            }
            input.events.extend(events);
            let mut output = ctx.run_ui(input, |ui| {
                knob(
                    ui,
                    egui::Id::unique("test-knob"),
                    "TUNING",
                    &mut value,
                    diameter,
                    &theme::BLACK,
                );
            });
            output.textures_delta.clear();
        }
        value
    }

    fn press_at(pos: Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        }
    }

    #[test]
    fn a_drag_up_raises_the_value_and_a_drag_down_lowers_it() {
        let center = Pos2::new(30.0, 30.0);
        let up = drag_frames(
            vec![
                vec![egui::Event::PointerMoved(center), press_at(center)],
                vec![egui::Event::PointerMoved(center - egui::vec2(0.0, 18.0))],
            ],
            false,
            60.0,
        );
        assert!((up - 0.6).abs() < 0.02, "dragged up 18 px: {up}");

        let down = drag_frames(
            vec![
                vec![egui::Event::PointerMoved(center), press_at(center)],
                vec![egui::Event::PointerMoved(center + egui::vec2(0.0, 18.0))],
            ],
            false,
            60.0,
        );
        assert!((down - 0.4).abs() < 0.02, "dragged down 18 px: {down}");
    }

    #[test]
    fn shift_makes_the_same_drag_ten_times_gentler() {
        let center = Pos2::new(30.0, 30.0);
        let coarse = drag_frames(
            vec![
                vec![egui::Event::PointerMoved(center), press_at(center)],
                vec![egui::Event::PointerMoved(center - egui::vec2(0.0, 18.0))],
            ],
            false,
            60.0,
        );
        let fine = drag_frames(
            vec![
                vec![egui::Event::PointerMoved(center), press_at(center)],
                vec![egui::Event::PointerMoved(center - egui::vec2(0.0, 18.0))],
            ],
            true,
            60.0,
        );
        assert!(
            (coarse - 0.5).abs() > 0.05,
            "coarse drag should move it: {coarse}"
        );
        assert!(
            (fine - 0.5).abs() < 0.02,
            "fine drag should barely move it: {fine}"
        );
    }
    #[test]
    fn split_tone_and_env_faces_fit_their_rows_and_keep_acid_geometry() {
        for window in [
            Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
            Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE),
        ] {
            let l = layout::layout(window);
            let s = layout::scale(window);
            let rows = layout::knob_rows(l.knobs.area);
            for cell in &l.knobs.cells {
                let acid = tone_face(*cell, s);
                let same = tone_face_in(*cell, cell.height(), s);
                assert!((acid.rect.min - same.rect.min).length() < 0.01);
                assert!((acid.rect.max - same.rect.max).length() < 0.01);
            }
            for cell in &rows.tone.cells {
                let face = tone_face_in(*cell, l.knobs.area.height(), s);
                assert!(
                    cell.contains_rect(face.rect),
                    "split tone face escapes its cell: {face:?} in {cell:?}"
                );
            }
            assert!(rows.env.area.height() > 0.0);
            let box_rects = crate::ui::boxed::rects(rows.env.area);
            for cell in &rows.env.cells {
                assert!(rows.env.area.contains_rect(*cell));
                assert!(cell.width() > 0.0 && cell.height() > 0.0);
            }
            assert_eq!(rows.env.cells[3], box_rects.right);
        }
    }
    #[test]
    fn the_performance_small_face_is_42px_at_design_and_fits_its_cell_at_65_percent() {
        for (window, s) in [(theme::DESIGN_SIZE, 1.0), (theme::DESIGN_SIZE * 0.65, 0.65)] {
            let l = layout::layout(Rect::from_min_size(Pos2::ZERO, window));
            let box_rect = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
            let cells = vec![
                crate::ui::pattern_box::layout(&l, crate::device::DeviceKind::Acid).shuffle,
                box_rect.density,
                box_rect.scale,
            ];
            for cell in cells {
                let face = small_face(cell, l.knobs.area.height(), s);
                assert!(cell.contains_rect(face.rect), "{face:?} escapes {cell:?}");
                if s == 1.0 {
                    assert!((face.diameter - 42.0).abs() < 0.01, "{}", face.diameter);
                } else {
                    assert!(face.diameter >= 20.0, "{}", face.diameter);
                }
            }
        }
    }
}
