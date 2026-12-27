//! The help card: every gesture, key and controller the instrument answers to, on the panel itself.
//!
//! The rule for this phase is that nothing needs a manual, so the card is written in the panel's own words:
//! short, ASCII, and short enough to fit at 0.65x scale.

use std::sync::LazyLock;

use eframe::egui::{Align2, Painter, Pos2, Rect};

use crate::midi::performance::{PerformanceMap, PerformanceState};

use super::theme;

/// The card's line budget, in characters at 1x. A longer line runs out of the card at 0.65x, so the controller lines the
/// map emits are wrapped to it and the plain-ASCII test below holds every line to it.
pub const HELP_LINE_MAX: usize = 64;

/// Four sections: what the step keys do, what the keyboard does, what MIDI does, and the small print.
///
/// The controller lines inside `MIDI` are `performance::mapping_lines_for` rather than a copy of the map: the card is the
/// only manual, and a copy typed beside the map is the copy that goes stale. The prose around them is the card's own.
pub fn help_sections() -> &'static [(&'static str, Vec<String>)] {
    static SECTIONS: LazyLock<Vec<(&'static str, Vec<String>)>> =
        LazyLock::new(|| build_sections_for(&PerformanceMap::default()));
    &SECTIONS
}

fn build_sections_for(map: &PerformanceMap) -> Vec<(&'static str, Vec<String>)> {
    vec![
        (
            "STEPS",
            written(&[
                "click: select the step",
                "ctrl+click: note on or off",
                "shift+click: accent (louder, brighter)",
                "alt+click: slide (dim = next step rests)",
                "drag up or down: change pitch",
                "double click: clear the step",
                "CLEAR: empty the pattern (twice)",
                "a dim slide leads into a rest, so it cannot glide",
            ]),
        ),
        (
            "KEYBOARD",
            written(&[
                "A W S E D F T G Y H U J K: play notes",
                "Z / X: computer keyboard octave down / up",
                "SPACE: play or pause, same as PLAY / PAUSE",
                "shift+left / right: previous or next pattern",
                // The arrows split at the modifier, so the card shows them as two pairs: `shift` is the rack's — the pattern
                // and the tempo — and the plain pair is the face's. Same lines, same budget.
                "shift+up / down: tempo by 1 BPM",
                "left / right: move the selection, on either face",
                "up / down: note up or down; on drums, which voice",
                "STEP: key down writes, key up walks; roll waits for last release",
                "backspace: rest, shift+note: write where you are",
                "enter: note on or off; on drums write that voice; shift accents",
                // The drum face's own two keys: the hit and the filter's three letters.
                "h: strike the selected voice (HIT)",
                "l / b / p: the filter's low, band, high",
                "F1 or shift+?: this card, F2: settings, F3: the device card",
                "F3 then COLOUR: a device's face repaints in amber",
                "Ctrl+1..8: pick the device the panel shows",
                "Ctrl+C / Ctrl+V: copy or paste the pattern",
                "Ctrl+Z: undo the last roll edit while ROLL is open",
                "hover to read a control; tooltips and autosave are in settings",
            ]),
        ),
        ("MIDI", midi_section(map)),
        (
            "NOTES",
            written(&[
                "top strip names song; F2: tooltips, autosave, eco, MIDI in/out",
                "each device is one voice: MIDI and the keyboard share it",
                "the strip: click picks; S SOLO, M MUTE, KEY LOCK, AUTO LOCK",
                "eight devices, + adds, all saved; SAVE writes; amber unsaved",
                "RE-PLAYER: LOAD its card; REPITCH, RESTART, STRETCH, START",
                "CHOPPER: break card; STRETCH, SPEED, REPEAT RANDOM, AMOUNT",
                "BANKS: new, save, save a copy, import, export, load, delete",
                "LEARN: press it, click a knob, move a fader",
                "MIX or Shift+Tab: the console up or down",
                "a strip: fader, PAN, sends, PRE/POST, S/M, KEY LOCK, AUTO LOCK",
                "the band: SLOT 1, SLOT 2, EQ; a slot's heading picks its effect",
            ]),
        ),
    ]
}

/// The card's prose, as the owned lines the controller lines join when the card is built.
fn written(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_string()).collect()
}

/// The MIDI section: what the port and the clock are, then the active map itself, so the numbers and the words on the
/// card are the ones the app listens to.
fn midi_section(map: &PerformanceMap) -> Vec<String> {
    let mut lines = written(&[
        "MIDI in: notes play over the pattern",
        "F2: MIDI IN in the settings card chooses the input port",
        "clock: tempo follows a 24 ppqn source",
    ]);
    let mut mappings = crate::midi::performance::mapping_lines_for(map, HELP_LINE_MAX);
    let room =
        crate::midi::performance::mapping_lines_for(&PerformanceMap::default(), HELP_LINE_MAX)
            .len();
    if mappings.len() > room && room > 1 {
        let omitted = mappings.len() - (room - 1);
        mappings.truncate(room - 1);
        mappings.push(format!("+{omitted} more bindings"));
    }
    lines.extend(mappings);
    lines
}

/// How many lines the card has, headings excluded.
pub fn help_line_count() -> usize {
    help_sections().iter().map(|(_, lines)| lines.len()).sum()
}

/// Height the card's contents need at this scale — the card has to fit the panel at 0.65x and 1.6x.
pub fn help_content_height(scale: f32) -> f32 {
    content_height_for(help_sections(), scale)
}

fn content_height_for(sections: &[(&'static str, Vec<String>)], scale: f32) -> f32 {
    let heading_size = 13.0 * scale;
    let line_height = 13.0 * scale;
    let padding = 8.0 * scale;
    let mut height = padding;
    for (_, lines) in sections {
        height += heading_size + line_height * 0.4;
        height += line_height * lines.len() as f32;
        height += line_height * 0.5;
    }
    height + padding
}

/// The card's own rectangle: the panel, less a small inset so the card can be big — the panel is a fixed face
/// and the card is the one place with room to spare.
pub fn card_rect(panel: Rect, scale: f32) -> Rect {
    panel.shrink(CARD_INSET * scale)
}

/// How far the card is inset from the panel's edge, in design pixels.
pub const CARD_INSET: f32 = 4.0;

/// Draw the card inside `panel` with the active performance map's MIDI lines.
pub fn paint_help_for(painter: &Painter, panel: Rect, scale: f32, performance: &PerformanceState) {
    let map = performance.map();
    paint_sections(painter, panel, scale, &build_sections_for(&map));
}

/// Draw the card with the factory map's lines, for a caller with no live rack (tests, previews).
pub fn paint_help(painter: &Painter, panel: Rect, scale: f32) {
    paint_sections(painter, panel, scale, help_sections());
}

fn paint_sections(
    painter: &Painter,
    panel: Rect,
    scale: f32,
    sections: &[(&'static str, Vec<String>)],
) {
    let card = card_rect(panel, scale);
    theme::raised_face(painter, card, theme::CARD_CORNER, scale);

    let heading_size = 13.0 * scale;
    let body_size = 11.0 * scale;
    let line_height = 13.0 * scale;
    let padding = 8.0 * scale;
    let mut y = card.top() + padding;
    let left = card.left() + padding;

    for (heading, lines) in sections {
        painter.text(
            Pos2::new(left, y),
            Align2::LEFT_TOP,
            heading,
            theme::legend(heading_size),
            theme::BLACK.silkscreen,
        );
        y += heading_size + line_height * 0.4;
        for line in lines {
            painter.text(
                Pos2::new(left, y),
                Align2::LEFT_TOP,
                line.as_str(),
                theme::legend(body_size),
                theme::BLACK.text,
            );
            y += line_height;
        }
        y += line_height * 0.5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_card_names_every_gesture_and_shortcut() {
        let text: String = help_sections()
            .iter()
            .flat_map(|(_, lines)| lines.iter())
            .map(|line| line.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "click",
            "ctrl+click",
            "shift+click",
            "alt+click",
            "drag",
            "double",
            "SPACE",
            "PLAY",
            "F1",
            "Z",
            "X",
            "shift+left",
            "shift+up",
            "enter",
            "CLEAR",
            "BANKS",
            "unsaved",
            "LEARN",
            "RE-PLAYER",
            "CHOPPER",
            "MIDI",
            "clock",
            "CC",
        ] {
            assert!(text.contains(needle), "help is missing {needle:?}");
        }
        // The card is the only manual, so the two gestures that matter most are pinned word for word: a
        // stale "click: note on or off" would satisfy a loose needle and then mislead the user.
        assert!(
            text.contains("click: select the step"),
            "the card must say what a plain click does"
        );
        assert!(
            text.contains("ctrl+click: note on or off"),
            "the card must name the gesture that edits a note"
        );
        assert!(help_line_count() >= 12);
    }

    #[test]
    fn help_text_is_plain_ascii_so_the_panel_font_can_draw_it() {
        for (_, lines) in help_sections() {
            for line in lines {
                assert!(line.is_ascii(), "non-ascii help line: {line}");
                assert!(line.len() <= HELP_LINE_MAX, "help line too long: {line}");
            }
        }
    }

    #[test]
    fn the_card_draws_the_controller_lines_the_map_emits() {
        // Generated, not copied. Pinning the mapping number alone would let two swapped faders pass; pinning the emitted
        // lines is what says the card is the map rather than a copy of it.
        let midi = &help_sections()
            .iter()
            .find(|(heading, _)| *heading == "MIDI")
            .expect("the card has a MIDI section")
            .1;
        for line in crate::midi::performance::mapping_lines(HELP_LINE_MAX) {
            assert!(midi.contains(&line), "the card does not draw {line:?}");
        }
    }

    #[test]
    fn the_card_draws_the_active_maps_lines() {
        use crate::midi::performance::{Binding, MidiInput, PerformanceMap, PerformanceTarget};
        let map = PerformanceMap {
            template: Some("test".to_string()),
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 99,
                },
                target: PerformanceTarget::Play,
                source: None,
            }],
        };
        let lines = build_sections_for(&map);
        let midi = &lines
            .iter()
            .find(|(heading, _)| *heading == "MIDI")
            .expect("the MIDI section exists")
            .1;
        assert!(
            midi.iter()
                .any(|line| line.contains("CC 99") && line.contains("play")),
            "active map binding missing from help: {midi:?}"
        );
        for (_, line) in lines
            .iter()
            .flat_map(|(_, lines)| lines.iter())
            .map(|l| ((), l))
        {
            assert!(line.is_ascii());
            assert!(
                line.len() <= HELP_LINE_MAX,
                "active line too long: {line:?}"
            );
        }
    }

    #[test]
    fn the_card_fits_inside_the_panel_at_both_scale_extremes() {
        for scale in [0.65f32, 1.0, 1.6] {
            let panel = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let card = card_rect(panel, scale);
            let needed = help_content_height(scale);
            assert!(
                needed <= card.height(),
                "at {scale}x the card needs {needed} but has {}",
                card.height()
            );
        }
    }

    #[test]
    fn the_card_fits_with_every_shipped_template_active() {
        use crate::midi::performance::{Binding, PerformanceMap};
        use crate::midi::templates::{self, TemplateTarget};
        for template in templates::templates() {
            let map = PerformanceMap {
                template: Some(template.name.to_string()),
                port_match: template.port_match.map(str::to_string),
                note_focus: template.note_focus,
                bindings: template
                    .bindings
                    .iter()
                    .map(|binding| Binding {
                        input: binding.input,
                        target: match binding.target {
                            TemplateTarget::Direct(target) => target,
                            TemplateTarget::TrackAt { target, .. } => target,
                        },
                        source: None,
                    })
                    .collect(),
            };
            let sections = build_sections_for(&map);
            for scale in [0.65f32, 1.0, 1.6] {
                let panel = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
                let card = card_rect(panel, scale);
                let needed = content_height_for(&sections, scale);
                assert!(
                    needed <= card.height(),
                    "{} at {scale}x needs {needed} but has {}",
                    template.name,
                    card.height()
                );
            }
        }
    }

    /// The card must actually paint: a frame with it showing emits the frame, the headings and the lines.
    #[test]
    fn painting_the_card_emits_shapes() {
        let ctx = eframe::egui::Context::default();
        let mut output = ctx.run_ui(
            eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    eframe::egui::vec2(980.0, 560.0),
                )),
                ..Default::default()
            },
            |ui| {
                let panel = ui.max_rect();
                paint_help(ui.painter(), panel, 1.0);
            },
        );
        output.textures_delta.clear();
        let shapes = output.shapes.len();
        assert!(shapes > 20, "the card painted only {shapes} shapes");
    }
}
