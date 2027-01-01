//! `DUPLICATE` on the device card: the key asks the rack for a copy of the machine the card is about, and the card's one
//! key row (`DUPLICATE`, `REMOVE`, `CLOSE`) fits — every key inside the card, and the word inside its key — at the design
//! size and at the smallest window the panel draws (`scale` clamps at 0.65).

use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, device_card, theme};
use eframe::egui::{Context, Event, FullOutput, Modifiers, Pos2, Rect, vec2};

mod common;
use common::*;
// This file's window is the design size: the card is measured at it and at the smallest window the panel draws.
use common::design_screen as screen;

/// One frame of the card at `at`, answering everything it painted. The window is an argument here: this card is measured at
/// two sizes, so no file-level choice of window would do.
fn run(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Rect,
    events: Vec<Event>,
) -> FullOutput {
    run_frame(ctx, at, panel, shared, events)
}

/// Three frames, as the card's own tests do it: move, press, release. A click is never one frame in egui.
fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Rect, pos: Pos2) {
    click_in(ctx, at, panel, shared, pos, Modifiers::default());
}

/// A card open on one drum machine, with two ports so the rows are a real card's rather than the empty first run's.
fn panel_with_card(index: usize, kind: DeviceKind) -> PanelState {
    let mut panel = PanelState::default();
    // The card refuses to paint for an index the strip has no cell for — that is a card left over from a removal.
    panel.strip.cells = (1..=index + 1)
        .map(|number| StripCell {
            name: format!("ACID {number}"),
            kind: DeviceKind::Acid,
            number,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    panel.device_card.open = Some(index);
    panel.device_card.kind = kind;
    panel.device_card.name = "SECOND".to_string();
    panel.device_card.ports = vec![
        ("Launchkey MIDI".to_string(), true),
        ("nanoKONTROL".to_string(), false),
    ];
    panel
}

fn card_rows(panel: &PanelState, window: Rect) -> (Rect, device_card::Rows) {
    let s = scale(window);
    let area = device_card::card_rect(layout(window).panel, s, panel.device_card.kind);
    (area, device_card::rows(area, s, &panel.device_card))
}

/// How wide a word was drawn, read back off the frame: the galley a key's caption was shaped into, in paint order.
fn painted_width(output: &FullOutput, text: &str) -> Option<f32> {
    use eframe::egui::Shape;

    fn walk(shape: &Shape, text: &str, found: &mut Option<f32>) {
        match shape {
            Shape::Text(shaped) if shaped.galley.text() == text => {
                *found = Some(shaped.galley.size().x);
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, text, found)),
            _ => {}
        }
    }

    let mut found = None;
    for clipped in &output.shapes {
        walk(&clipped.shape, text, &mut found);
    }
    found
}

#[test]
fn duplicate_asks_for_a_copy_of_the_device_the_card_is_about() {
    let shared = SharedState::new();
    for index in [0usize, 2] {
        let mut panel = panel_with_card(index, DeviceKind::Drums);
        let ctx = Context::default();
        run(&ctx, &mut panel, &shared, screen(), vec![]);

        let (_, rows) = card_rows(&panel, screen());
        click(&ctx, &mut panel, &shared, screen(), rows.duplicate.center());
        assert_eq!(
            panel.device_request,
            Some(Request::Duplicate(index)),
            "the key carries the device the card was drawn for, not the one on the panel"
        );
        panel.device_request = None;
    }
}

/// The one key row, at both sizes: every key inside the card, `DUPLICATE`, `REMOVE` and `CLOSE` on one row (`REMOVE`
/// immediately beside `DUPLICATE`, `CLOSE` at the card's right end), no `MUTE` key or word, and the caption inside the key
/// it is drawn on — a caption wider than its key spills over its neighbours' faces.
#[test]
fn the_cards_keys_fit_at_the_design_size_and_at_the_smallest_window() {
    let shared = SharedState::new();
    for window in [
        theme::DESIGN_SIZE,
        vec2(theme::DESIGN_SIZE.x * 0.65, theme::DESIGN_SIZE.y * 0.65),
        vec2(theme::DESIGN_SIZE.x * 1.6, theme::DESIGN_SIZE.y * 1.6),
    ] {
        let at = Rect::from_min_size(Pos2::ZERO, window);
        for kind in DeviceKind::ALL {
            let panel = panel_with_card(0, kind);
            let (card, rows) = card_rows(&panel, at);
            let s = scale(at);

            let mut keys = vec![
                ("DUPLICATE", rows.duplicate),
                ("REMOVE", rows.remove),
                ("CLOSE", rows.close),
            ];
            if let Some(kit) = rows.kit {
                keys.push(("KIT", kit));
            }
            for (label, rect) in keys {
                assert!(
                    card.contains_rect(rect),
                    "{label} escapes the card at {window:?}: {rect:?} outside {card:?}"
                );
            }

            // Every row, not only the keys: the extra TYPE row must not have pushed one out of the face.
            let mut rows_all = vec![
                ("NAME", rows.name),
                ("TYPE", rows.kind),
                ("ROLE", rows.role),
                ("ALL PORTS", rows.all_ports),
                ("CHANNEL -", rows.channel_down),
                ("CHANNEL +", rows.channel_up),
                ("COLOUR", rows.scheme),
            ];
            rows_all.extend(rows.ports.iter().map(|port| ("PORT", *port)));
            for (label, rect) in rows_all {
                assert!(
                    card.contains_rect(rect),
                    "{label} escapes the card at {window:?}"
                );
            }

            // The layout the design asks for: DUPLICATE left, REMOVE immediately beside it, CLOSE right, one row.
            assert_eq!(
                rows.duplicate.top(),
                rows.remove.top(),
                "DUPLICATE and REMOVE share the one key row"
            );
            assert_eq!(
                rows.duplicate.top(),
                rows.close.top(),
                "and CLOSE is on the same row"
            );
            assert!(
                rows.duplicate.left() < rows.remove.left()
                    && rows.remove.left() < rows.close.left(),
                "DUPLICATE, then REMOVE, then CLOSE at the card's right edge"
            );
            assert!(
                rows.duplicate.right() <= rows.remove.left()
                    && rows.remove.right() <= rows.close.left(),
                "no key overlaps its neighbour"
            );
            assert!(
                (rows.remove.left() - rows.duplicate.right()).abs() <= 4.0 * s + 1.0,
                "REMOVE sits immediately beside DUPLICATE"
            );
            assert!(
                (rows.close.right() - (card.right() - 12.0 * s)).abs() < 1.0,
                "CLOSE keeps the card's right end"
            );

            // Neither the key nor its old word is painted on the card.
            let ctx = Context::default();
            let mut panel = panel_with_card(0, kind);
            run(&ctx, &mut panel, &shared, at, vec![]);
            let (_, rows) = card_rows(&panel, at);
            let painted = run(&ctx, &mut panel, &shared, at, vec![]);
            let said = painted_text(&painted);
            assert!(
                !said.iter().any(|text| text.contains("MUTE")),
                "the card paints no MUTE text at {window:?}: {said:?}"
            );
            // Every key's word has to fit the key it is drawn on: the caption is drawn at `key_font`, unshrunk.
            for (label, rect) in [
                ("DUPLICATE", rows.duplicate),
                ("REMOVE", rows.remove),
                ("CLOSE", rows.close),
            ] {
                let width =
                    painted_width(&painted, label).unwrap_or_else(|| panic!("{label} is drawn"));
                assert!(
                    width <= rect.width(),
                    "{label} is {width} px wide on a {} px key at {window:?}",
                    rect.width()
                );
            }
            let type_width = painted_width(&painted, kind.name())
                .unwrap_or_else(|| panic!("{} is drawn on the TYPE key", kind.name()));
            assert!(
                type_width <= rows.kind.width(),
                "{} is {type_width} px wide on a {} px TYPE key at {window:?}",
                kind.name(),
                rows.kind.width()
            );
        }
    }
}
