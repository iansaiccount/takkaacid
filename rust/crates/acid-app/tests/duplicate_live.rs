//! `DUPLICATE` on the device card: the key asks the rack for a copy of the machine the card is about, and the card's second
//! key row fits — every key inside the card, and the word inside its key — at the design size and at the smallest window the
//! panel draws (`scale` clamps at 0.65).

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
    // The pointer settles on the widget a frame before the press: egui only reports a click on a widget it had already seen
    // hovered.
    drop(run(
        ctx,
        panel,
        shared,
        at,
        vec![
            Event::PointerMoved(pos),
            Event::ModifiersChanged(Modifiers::default()),
        ],
    ));
    drop(run(
        ctx,
        panel,
        shared,
        at,
        vec![press(pos, Modifiers::default())],
    ));
    drop(run(ctx, panel, shared, at, vec![release(pos)]));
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

/// The second key row, at both sizes: every key inside the card, `DUPLICATE` and `CLOSE` on the row below `MUTE`/`REMOVE`,
/// and the word inside the key it is drawn on — a caption wider than its key spills over its neighbours' faces.
#[test]
fn the_cards_keys_fit_at_the_design_size_and_at_the_smallest_window() {
    let shared = SharedState::new();
    for window in [
        theme::DESIGN_SIZE,
        vec2(theme::DESIGN_SIZE.x * 0.65, theme::DESIGN_SIZE.y * 0.65),
    ] {
        let at = Rect::from_min_size(Pos2::ZERO, window);
        for kind in DeviceKind::ALL {
            let panel = panel_with_card(0, kind);
            let (card, rows) = card_rows(&panel, at);
            let s = scale(at);

            let mut keys = vec![
                ("MUTE", rows.mute),
                ("REMOVE", rows.remove),
                ("DUPLICATE", rows.duplicate),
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

            // Every row, not only the keys: the extra row must not have pushed one out of the face.
            let mut rows_all = vec![
                ("NAME", rows.name),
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

            // The layout the design asks for: DUPLICATE left, CLOSE right, both under MUTE and REMOVE.
            assert_eq!(
                rows.duplicate.top(),
                rows.close.top(),
                "DUPLICATE and CLOSE share the second key row"
            );
            assert!(
                rows.duplicate.top() >= rows.mute.bottom(),
                "the second key row sits below the first"
            );
            assert!(
                rows.duplicate.left() < rows.close.left(),
                "DUPLICATE is at the left, CLOSE at the card's right edge"
            );
            assert!(
                (rows.close.right() - (card.right() - 12.0 * s)).abs() < 1.0,
                "CLOSE keeps the card's right end"
            );

            // The word has to fit the key it is drawn on: the caption is drawn at `key_font`, unshrunk.
            let ctx = Context::default();
            let mut panel = panel_with_card(0, kind);
            run(&ctx, &mut panel, &shared, at, vec![]);
            let (_, rows) = card_rows(&panel, at);
            let painted = run(&ctx, &mut panel, &shared, at, vec![]);
            let width =
                painted_width(&painted, "DUPLICATE").expect("the card draws the key's word");
            assert!(
                width <= rows.duplicate.width(),
                "DUPLICATE is {width} px wide on a {} px key at {window:?}",
                rows.duplicate.width()
            );
        }
    }
}
