//! The bordered `RANDOM` section in the performance band: its geometry, its painted legs and its controls,
//! driven through `draw_panel`.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::layout::{self, layout, scale};
use acid_app::ui::{
    PanelState, arrow_selector, boxed, device_box, panel, pattern_box, random_box, theme, transport,
};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect, vec2};

mod common;
use common::*;

fn frame_at(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
) -> eframe::egui::FullOutput {
    run_frame(ctx, screen_rect, panel, shared, vec![])
}

fn drag(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    dy: f32,
) {
    run_in(ctx, screen_rect, panel, shared, vec![]);
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::PointerMoved(at), press(at, Modifiers::default())],
    );
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::PointerMoved(at - vec2(0.0, dy))],
    );
    run_in(ctx, screen_rect, panel, shared, vec![release(at)]);
}

#[test]
fn the_random_box_is_one_lfo_box_wide_and_two_tall_on_every_face() {
    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let rows = layout::knob_rows(l.knobs.area);
    let lfo_width = rows.lfo[0].area.width();
    let band = layout::drum_boxes(&l);
    for kind in DeviceKind::ALL {
        let b = random_box::layout(&l, kind);
        assert!(
            (b.outer.width() - lfo_width).abs() < 0.01,
            "{kind:?}: box width {} is not one LFO box wide ({lfo_width})",
            b.outer.width()
        );
        assert!(
            (b.outer.width() - boxed::column_width(l.perform.width())).abs() < 0.01,
            "{kind:?}: box width is not the derived column width"
        );
        assert!(
            (b.outer.height() - 2.0 * boxed::BOX_HEIGHT).abs() < 0.01,
            "{kind:?}: box height {} is not two LFO boxes tall",
            b.outer.height()
        );
        assert!(
            (b.outer.width() - 312.0).abs() < 0.01,
            "{kind:?}: box width at design is {}",
            b.outer.width()
        );
        assert!((b.outer.right() - band.right()).abs() < 0.01);
        assert!((b.outer.top() - band.top()).abs() < 0.01);
        assert!((b.outer.bottom() - band.bottom()).abs() < 0.01);
        assert!((b.outer.top() - 499.0).abs() < 0.01, "{kind:?}: boxes top");
        assert!(
            (b.outer.bottom() - 611.0).abs() < 0.01,
            "{kind:?}: boxes bottom"
        );
        assert!(
            (b.outer.left() - 652.0).abs() < 0.01,
            "{kind:?}: box left is {} not 652 design px",
            b.outer.left()
        );
        assert!(band.contains_rect(b.outer));

        // The cells sit in the two rows and clear of each other and the border.
        assert!(b.outer.contains_rect(b.heading));
        assert!(b.outer.contains_rect(b.repeat_random));
        assert!(b.outer.contains_rect(b.bars));
        assert!(b.outer.contains_rect(b.now));
        assert!(b.outer.contains_rect(b.density));
        assert!(b.outer.contains_rect(b.scale));
        assert!(
            b.scale_picker == Rect::NOTHING || b.scale.contains_rect(b.scale_picker),
            "{kind:?}: the scale picker escapes its cell: {:?} in {:?}",
            b.scale_picker,
            b.scale
        );
        let lfo_extras = boxed::rects(rows.lfo[0].area).extras[0];
        let gap = theme::GAP;
        if kind.has_song_key() {
            assert!(
                (b.key.width() - lfo_extras.width()).abs() < 0.01,
                "{kind:?}: the KEY key is not the LFO spare key's width"
            );
            assert!(
                (b.key.height() - lfo_extras.height()).abs() < 0.01,
                "{kind:?}: the KEY key is not the LFO spare key's height"
            );
            assert!(
                (b.key.left() - b.heading.left()).abs() < 0.01,
                "{kind:?}: the KEY key is not at the heading column's left"
            );
            assert!(
                (b.key.bottom() - b.now.bottom()).abs() < 0.01,
                "{kind:?}: the KEY key does not bottom-align with NOW"
            );
            assert!(
                b.outer.contains_rect(b.key) && b.heading.contains_rect(b.key),
                "{kind:?}: the KEY key escapes the RANDOM box or its heading column"
            );
            assert!(
                !b.key.intersects(b.now)
                    && !b.key.intersects(b.density)
                    && !b.key.intersects(b.scale),
                "{kind:?}: the KEY key overlaps the bottom row"
            );
        } else {
            assert_eq!(b.key, Rect::NOTHING, "{kind:?} has no KEY key");
        }
        if kind.random_chords() {
            assert!(
                (b.mode.width() - lfo_extras.width()).abs() < 0.01,
                "{kind:?}: the mode key is not the LFO spare key's width"
            );
            assert!(
                (b.mode.height() - lfo_extras.height()).abs() < 0.01,
                "{kind:?}: the mode key is not the LFO spare key's height"
            );
            assert!(
                (b.mode.left() - b.key.right() - gap).abs() < 0.01,
                "{kind:?}: the mode key is not immediately right of KEY"
            );
            assert!(
                (rows.lfo[0].area.bottom() - lfo_extras.bottom() - boxed::SPARE_BOTTOM_INSET).abs()
                    < 0.01,
                "{kind:?}: the LFO spare keeps its 4 design px bottom inset"
            );
            assert!(
                (b.mode.bottom() - b.now.bottom()).abs() < 0.01,
                "{kind:?}: the mode key does not bottom-align with NOW"
            );
            assert!(
                (b.mode.bottom() - (b.outer.bottom() - 10.0)).abs() < 0.01,
                "{kind:?}: the mode key's bottom is not 10 design px above the box"
            );
            assert!(
                b.outer.contains_rect(b.mode) && b.heading.contains_rect(b.mode),
                "{kind:?}: the mode key escapes the RANDOM box or its heading column"
            );
            assert!(
                !b.mode.intersects(b.key)
                    && !b.mode.intersects(b.now)
                    && !b.mode.intersects(b.density)
                    && !b.mode.intersects(b.scale),
                "{kind:?}: the mode key overlaps another control"
            );
        } else {
            assert_eq!(b.mode, Rect::NOTHING, "{kind:?} has no mode key");
        }
        match kind {
            DeviceKind::Drums => {
                assert_eq!(b.scale_picker, Rect::NOTHING, "DRUMS has no scale picker");
                assert!(
                    b.scale.contains_rect(b.swap),
                    "DRUMS: SWAP escapes the bottom-right cell"
                );
                assert!(
                    (b.swap.height() - b.now.height()).abs() < 0.01,
                    "DRUMS: SWAP is not the height of NOW"
                );
                assert!(
                    (b.swap.center().y - b.scale.center().y).abs() < 0.01,
                    "DRUMS: SWAP is not centred in its cell"
                );
                assert!(
                    b.outer.contains_rect(b.swap_reset) && b.heading.contains_rect(b.swap_reset),
                    "DRUMS: RESET escapes the heading column"
                );
                assert!(
                    (b.swap_reset.width() - lfo_extras.width()).abs() < 0.01
                        && (b.swap_reset.height() - lfo_extras.height()).abs() < 0.01,
                    "DRUMS: RESET is not the LFO spare key's size"
                );
                assert!(
                    (b.swap_reset.bottom() - b.swap.bottom()).abs() < 0.01,
                    "DRUMS: RESET does not bottom-align with SWAP"
                );
                assert!(
                    (b.swap_reset.left() - b.heading.left()).abs() < 0.01,
                    "DRUMS: RESET stays at heading spare index 0"
                );
                assert!(
                    !b.swap.intersects(b.now)
                        && !b.swap.intersects(b.density)
                        && !b.swap_reset.intersects(b.swap),
                    "DRUMS: SWAP or RESET overlaps another control"
                );
            }
            DeviceKind::Acid
            | DeviceKind::Chopper
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => {
                assert_eq!(b.swap, Rect::NOTHING, "{kind:?} has no SWAP key");
                assert_eq!(b.swap_reset, Rect::NOTHING, "{kind:?} has no RESET key");
            }
        }
        for row in [
            [b.heading, b.repeat_random, b.bars],
            [b.now, b.density, b.scale],
        ] {
            for pair in row.windows(2) {
                assert!(!pair[0].intersects(pair[1]), "{kind:?}: row cells overlap");
            }
        }
        assert!(b.repeat_random.bottom() < b.now.top());
        assert!(b.bars.bottom() < b.now.top());
        assert!(
            (b.now.left() - b.repeat_random.left()).abs() < 0.01,
            "{kind:?}: NOW is not under REPEAT RANDOM"
        );
        assert!(
            (b.now.height() - b.repeat_random.height()).abs() < 0.01,
            "{kind:?}: NOW is not the height of REPEAT RANDOM"
        );
        assert!(
            (b.repeat_random.top() - b.outer.top() - boxed::DIAL_INSET).abs() < 0.01,
            "{kind:?}: REPEAT RANDOM is not inset from the box top like an LFO dial"
        );
        assert!(
            (b.repeat_random.height() - boxed::DIAL_BAND_HEIGHT).abs() < 0.01,
            "{kind:?}: REPEAT RANDOM is not the LFO dial band height"
        );
        assert!(
            (b.bars.top() - b.repeat_random.top()).abs() < 0.01
                && (b.bars.height() - b.repeat_random.height()).abs() < 0.01,
            "{kind:?}: BARS is not on the same top-row band as REPEAT RANDOM"
        );
        let selector = arrow_selector::layout(b.bars);
        for piece in [selector.up, selector.down, selector.display] {
            assert!(
                b.bars.contains_rect(piece),
                "{kind:?}: a BARS arrow/display escapes its cell: {piece:?} in {:?}",
                b.bars
            );
        }
        assert!(
            (b.scale.right() - b.bars.right()).abs() < 0.01,
            "{kind:?}: the bottom row is not flush with the box's inner right wall"
        );

        // The painted face: border at the outer rect, title top-left, rows labelled.
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = frame_at(&ctx, screen_rect, &mut panel, &shared);
        let border = theme::BLACK.silkscreen.gamma_multiply(0.7);
        assert!(
            painted_strokes(&output).iter().any(|(rect, stroke)| {
                stroke.color == border
                    && (rect.min - b.outer.min).length() < 0.5
                    && (rect.max - b.outer.max).length() < 0.5
            }),
            "{kind:?}: no border painted at the RANDOM box"
        );

        let placed = painted_text_rects(&output);
        let title_rect = placed
            .iter()
            .find(|(_, text)| text == "RANDOM")
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("{kind:?}: no RANDOM heading painted"));
        assert!(
            b.outer.contains_rect(title_rect),
            "{kind:?}: RANDOM title {title_rect:?} escapes the box {:?}",
            b.outer
        );
        assert!(
            title_rect.center().x < b.outer.center().x
                && title_rect.center().y < b.outer.center().y,
            "{kind:?}: RANDOM title is not in the top-left corner"
        );
        assert_eq!(
            placed.iter().filter(|(_, text)| text == "RANDOM").count(),
            1,
            "{kind:?}: there is one RANDOM heading and no old RANDOM button caption"
        );

        let centre_in = |cell: Rect, wanted: &str| {
            placed.iter().any(|(rect, text)| {
                text == wanted && cell.contains_rect(*rect) && rect.center().y <= cell.bottom()
            })
        };
        if kind.random_chords() {
            assert!(
                !title_rect.intersects(b.mode),
                "{kind:?}: the RANDOM title overlaps the mode key"
            );
            assert!(
                centre_in(b.mode, "POLY"),
                "{kind:?}: the mode key does not paint POLY at launch"
            );
            assert!(
                !placed
                    .iter()
                    .any(|(rect, text)| { text == "MONO" && b.outer.intersects(*rect) }),
                "{kind:?}: MONO is painted before the key is switched"
            );
            assert!(
                !painted_rects(&output).iter().any(|(rect, colour)| {
                    *colour == theme::BLACK.led_on
                        && (rect.center() - b.mode.center()).length() < 1.0
                }),
                "{kind:?}: the POLY mode key is lit at launch"
            );
        } else {
            assert!(
                !placed
                    .iter()
                    .any(|(_, text)| text == "POLY" || text == "MONO"),
                "{kind:?}: a non-chord face paints a roll mode caption"
            );
        }
        if kind.has_song_key() {
            assert!(
                !title_rect.intersects(b.key),
                "{kind:?}: the RANDOM title overlaps the KEY key"
            );
            assert!(
                centre_in(b.key, "KEY"),
                "{kind:?}: the KEY key is not painted in the heading column"
            );
        } else {
            assert!(
                !placed
                    .iter()
                    .any(|(rect, text)| text == "KEY" && b.outer.intersects(*rect)),
                "{kind:?}: a face without a song key paints KEY"
            );
        }
        assert!(
            centre_in(b.repeat_random, "REPEAT RANDOM"),
            "{kind:?}: REPEAT RANDOM is not in its top-row cell"
        );
        assert!(
            centre_in(b.bars, "BARS"),
            "{kind:?}: BARS is not in its top-row cell"
        );
        assert!(
            centre_in(b.now, "NOW"),
            "{kind:?}: NOW is not in its bottom-row cell"
        );
        assert!(
            placed
                .iter()
                .any(|(rect, text)| { b.density.contains_rect(*rect) && text.ends_with('%') }),
            "{kind:?}: the density dial's value is not in its bottom-row cell"
        );
        match kind {
            DeviceKind::Chopper => {
                assert_eq!(b.scale_picker, Rect::NOTHING);
                assert!(
                    centre_in(b.scale, "AMOUNT"),
                    "CHOPPER: AMOUNT is not in the box's scale cell"
                );
            }
            DeviceKind::Drums => {
                assert_eq!(b.scale_picker, Rect::NOTHING);
                assert!(
                    centre_in(b.swap, "SWAP"),
                    "DRUMS: SWAP is not in its bottom-row cell"
                );
                assert!(
                    centre_in(b.swap_reset, "RESET"),
                    "DRUMS: RESET is not in the heading column"
                );
                assert!(
                    !placed.iter().any(|(rect, text)| {
                        (text == "SCALE" || text == "POLY" || text == "MONO")
                            && b.outer.intersects(*rect)
                    }),
                    "DRUMS: the RANDOM box paints a scale or roll mode caption"
                );
                assert!(
                    !painted_rects(&output).iter().any(|(rect, colour)| {
                        *colour == theme::BLACK.led_on
                            && (rect.center() - b.swap.center()).length() < 1.0
                    }),
                    "DRUMS: SWAP is lit at launch"
                );
            }
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => {
                assert!(
                    centre_in(b.scale, shared.random_scale().name()),
                    "{kind:?}: the scale name is not in its bottom-row cell"
                );
                assert!(
                    placed.iter().any(|(rect, text)| {
                        text == "SCALE" && b.scale_picker.contains_rect(*rect)
                    }),
                    "{kind:?}: the SCALE caption is not in the picker well"
                );
            }
        }
        let in_box: Vec<String> = placed
            .iter()
            .filter(|(rect, _)| b.outer.intersects(*rect))
            .map(|(_, text)| text.clone())
            .collect();
        assert!(
            in_box.iter().all(|line| line.is_ascii()),
            "{kind:?}: the RANDOM box paints a non-ASCII line: {in_box:?}"
        );
    }
}

#[test]
fn the_random_box_fits_its_band_and_clears_its_neighbours_at_every_scale() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        design_screen(),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let rows = layout::knob_rows(l.knobs.area);
        let band = layout::drum_boxes(&l);
        for kind in DeviceKind::ALL {
            let b = random_box::layout(&l, kind);
            let device = device_box::layout(&l);
            let pattern = pattern_box::layout(&l, kind);
            let patch = device.patch;
            assert!(band.contains_rect(device.outer));
            assert!(band.contains_rect(pattern.outer));
            assert!(!pattern.outer.intersects(b.outer));
            assert!(!device.outer.intersects(b.outer));
            assert!(
                pattern.outer.contains_rect(pattern.grid_selector)
                    && pattern.outer.contains_rect(pattern.reverse)
            );
            assert!(
                band.contains_rect(b.outer),
                "{kind:?} at {window:?}: box escapes the performance band"
            );
            assert!((b.outer.right() - band.right()).abs() < 0.01);
            assert!((b.outer.top() - band.top()).abs() < 0.01);
            assert!((b.outer.bottom() - band.bottom()).abs() < 0.01);
            assert!(
                (b.outer.width() - rows.lfo[0].area.width()).abs() < 0.01,
                "{kind:?} at {window:?}: box is not one LFO box wide"
            );
            let lfo_extras = boxed::rects(rows.lfo[0].area).extras[0];
            let unit = band.height() / layout::PERFORM_BAND_HEIGHT;
            if kind.has_song_key() {
                assert!(
                    b.outer.contains_rect(b.key) && b.heading.contains_rect(b.key),
                    "{kind:?} at {window:?}: KEY escapes the RANDOM box or heading column"
                );
                assert!(
                    (b.key.width() - lfo_extras.width()).abs() < 0.05
                        && (b.key.height() - lfo_extras.height()).abs() < 0.05,
                    "{kind:?} at {window:?}: KEY is not the LFO spare key's size"
                );
                assert!(
                    (b.key.left() - b.heading.left()).abs() < 0.05,
                    "{kind:?} at {window:?}: KEY is not at heading spare index 0"
                );
                assert!(
                    (b.key.bottom() - b.now.bottom()).abs() < 0.05,
                    "{kind:?} at {window:?}: KEY does not bottom-align with NOW"
                );
                assert!(
                    !b.key.intersects(b.now)
                        && !b.key.intersects(b.density)
                        && !b.key.intersects(b.scale)
                        && !b.key.intersects(device.outer)
                        && !b.key.intersects(pattern.outer),
                    "{kind:?} at {window:?}: KEY overlaps another control or box"
                );
            } else {
                assert_eq!(
                    b.key,
                    Rect::NOTHING,
                    "{kind:?} at {window:?}: no KEY key without a song key"
                );
            }
            if kind.random_chords() {
                assert!(
                    b.outer.contains_rect(b.mode) && b.heading.contains_rect(b.mode),
                    "{kind:?} at {window:?}: mode key escapes the RANDOM box or heading column"
                );
                assert!(
                    (b.mode.width() - lfo_extras.width()).abs() < 0.05
                        && (b.mode.height() - lfo_extras.height()).abs() < 0.05,
                    "{kind:?} at {window:?}: mode key is not the LFO spare key's size"
                );
                assert!(
                    (b.mode.left() - b.key.right() - theme::GAP).abs() < 0.05,
                    "{kind:?} at {window:?}: mode key is not immediately right of KEY"
                );
                assert!(
                    (b.mode.bottom() - b.now.bottom()).abs() < 0.05,
                    "{kind:?} at {window:?}: mode key does not bottom-align with NOW"
                );
                assert!(
                    !b.mode.intersects(b.key)
                        && !b.mode.intersects(b.now)
                        && !b.mode.intersects(b.density)
                        && !b.mode.intersects(b.scale)
                        && !b.mode.intersects(device.outer)
                        && !b.mode.intersects(pattern.outer),
                    "{kind:?} at {window:?}: mode key overlaps another control or box"
                );
            } else {
                assert_eq!(
                    b.mode,
                    Rect::NOTHING,
                    "{kind:?} at {window:?}: no mode key on non-chord faces"
                );
            }
            assert!(
                (b.outer.height()
                    - 2.0 * boxed::BOX_HEIGHT * band.height() / layout::PERFORM_BAND_HEIGHT)
                    .abs()
                    < 0.05,
                "{kind:?} at {window:?}: box is not two LFO boxes tall"
            );
            assert!(!patch.intersects(b.outer));
            assert!(!patch.intersects(pattern.outer));
            match kind {
                DeviceKind::Drums => {
                    assert_eq!(
                        b.scale_picker,
                        Rect::NOTHING,
                        "DRUMS at {window:?}: no scale picker"
                    );
                    assert!(
                        b.outer.contains_rect(b.swap)
                            && b.scale.contains_rect(b.swap)
                            && b.heading.contains_rect(b.swap_reset),
                        "DRUMS at {window:?}: SWAP/RESET escape the RANDOM box"
                    );
                    assert!(
                        (b.swap.height() - 42.0 * unit).abs() < 0.05,
                        "DRUMS at {window:?}: SWAP is not 42 design px high"
                    );
                    assert!(
                        (b.swap_reset.width() - lfo_extras.width()).abs() < 0.05
                            && (b.swap_reset.height() - lfo_extras.height()).abs() < 0.05,
                        "DRUMS at {window:?}: RESET is not the LFO spare key's size"
                    );
                    assert!(
                        (b.swap_reset.bottom() - b.swap.bottom()).abs() < 0.05,
                        "DRUMS at {window:?}: RESET does not bottom-align with SWAP"
                    );
                    assert!(
                        (b.swap_reset.left() - b.heading.left()).abs() < 0.05,
                        "DRUMS at {window:?}: RESET stays at heading spare index 0"
                    );
                    assert!(
                        !b.swap.intersects(b.now) && !b.swap.intersects(b.density),
                        "DRUMS at {window:?}: SWAP overlaps the bottom row"
                    );
                }
                DeviceKind::Chopper => {
                    let reset = pattern_box::layout(&l, kind).reset;
                    assert!(
                        pattern.outer.contains_rect(reset),
                        "CHOPPER at {window:?}: RESET escapes the PATTERN box"
                    );
                    assert!(
                        !reset.intersects(b.outer),
                        "CHOPPER at {window:?}: RESET reaches the RANDOM box"
                    );
                }
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::RePlayer => {
                    assert_eq!(b.swap, Rect::NOTHING);
                    assert_eq!(b.swap_reset, Rect::NOTHING);
                }
            }
            if matches!(kind, DeviceKind::Sampler | DeviceKind::PolySampler) {
                let stretch = acid_app::ui::sample_stretch::stretch_cell(&l);
                let quality = acid_app::ui::sample_stretch::quality_cell(&l);
                assert!(
                    !stretch.intersects(b.outer) && !quality.intersects(b.outer),
                    "{kind:?} at {window:?}: STRETCH/QUALITY overlap the RANDOM box"
                );
            }
            match kind {
                DeviceKind::RePlayer => {
                    for key in [
                        acid_app::ui::replayer_panel::repitch_rect(&l),
                        acid_app::ui::replayer_panel::restart_rect(&l),
                    ] {
                        assert!(!key.intersects(b.outer));
                    }
                }
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::Chopper
                | DeviceKind::Drums => {}
            }
        }
    }
}

#[test]
fn the_mode_key_follows_the_focused_chord_devices_own_mode() {
    use acid_app::device::Scheme;
    use acid_app::ui::randomise::RandomMode;
    use acid_app::ui::strip::StripCell;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let first = SharedState::for_kind(DeviceKind::Fm);
    let second = SharedState::for_kind(DeviceKind::Junior);
    first.set_random_mode(RandomMode::Poly);
    second.set_random_mode(RandomMode::Mono);
    let cell = |number: usize, kind: DeviceKind, name: &str| StripCell {
        name: name.to_owned(),
        kind,
        number,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    };
    let mut panel = PanelState::default();
    panel.strip.cells = vec![
        cell(1, DeviceKind::Fm, "FM 1"),
        cell(2, DeviceKind::Junior, "JUNIOR 2"),
    ];
    panel.strip.selected = 0;
    let ctx = Context::default();
    let fm = random_box::layout(&l, DeviceKind::Fm);
    let junior = random_box::layout(&l, DeviceKind::Junior);
    let mode_caption =
        |frame: &eframe::egui::FullOutput, b: &random_box::RandomBoxLayout, label: &str| {
            painted_text_rects(frame)
                .iter()
                .any(|(rect, text)| text == label && b.mode.expand(1.0).contains_rect(*rect))
        };

    let frame = run_frame(&ctx, screen_rect, &mut panel, &first, vec![]);
    assert!(
        mode_caption(&frame, &fm, "POLY"),
        "the first chord device paints its own POLY caption"
    );

    panel.strip.selected = 1;
    let frame = run_frame(&ctx, screen_rect, &mut panel, &second, vec![]);
    assert!(
        mode_caption(&frame, &junior, "MONO"),
        "the arriving chord device paints its own MONO caption"
    );
    assert!(
        framed_rect_lit(&frame, &junior.mode),
        "the arriving device's MONO mode key is lit"
    );

    panel.strip.selected = 0;
    let frame = run_frame(&ctx, screen_rect, &mut panel, &first, vec![]);
    assert!(
        mode_caption(&frame, &fm, "POLY"),
        "switching back restores the first device's POLY caption"
    );
    assert!(
        !framed_rect_lit(&frame, &fm.mode),
        "switching back leaves the first device's POLY mode key dark"
    );
}

fn framed_rect_lit(frame: &eframe::egui::FullOutput, mode: &Rect) -> bool {
    painted_rects(frame).iter().any(|(rect, colour)| {
        *colour == theme::BLACK.panel_raised
            && (rect.center() - mode.center()).length() < 1.0
            && (rect.width() - mode.width()).abs() < 1.0
    })
}

#[test]
fn clicking_now_rerolls_the_pattern_on_acid_sampler_and_chopper() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler, DeviceKind::Chopper] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let screen_rect = design_screen();
        let b = random_box::layout(&layout(screen_rect), kind);
        let before = shared.pattern();
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.now.center(),
            Modifiers::default(),
        );
        assert_ne!(
            shared.pattern(),
            before,
            "{kind:?}: NOW rolls a fresh pattern"
        );
        assert!(panel.dirty, "{kind:?}: NOW marks the session unsaved");
    }
}

#[test]
fn repeat_random_and_bars_work_from_their_box_cells() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let screen_rect = design_screen();
        let b = random_box::layout(&layout(screen_rect), kind);
        run_in(&ctx, screen_rect, &mut panel, &shared, vec![]);
        assert!(!shared.repeat_random());
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.repeat_random.center(),
            Modifiers::default(),
        );
        assert!(
            shared.repeat_random(),
            "{kind:?}: REPEAT RANDOM toggles from its box cell"
        );
        assert!(panel.dirty);

        let selector = arrow_selector::layout(b.bars);
        assert_eq!(shared.repeat_random_bars(), 1);
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            selector.up.center(),
            Modifiers::default(),
        );
        assert_eq!(shared.repeat_random_bars(), 2);
    }
}

#[test]
fn the_box_controls_write_the_focused_devices_density_and_scale() {
    let screen_rect = design_screen();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let b = random_box::layout(&layout(screen_rect), DeviceKind::Acid);
    let scale_selector = arrow_selector::layout(b.scale_picker);

    let before_density = shared.random_density();
    panel.dirty = false;
    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.density.center(),
        30.0,
    );
    assert!(
        shared.random_density() > before_density,
        "the DENSITY dial in the box turns the device up"
    );
    assert!(panel.dirty);

    let before_scale = shared.random_scale();
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        scale_selector.up.center(),
        Modifiers::default(),
    );
    assert_ne!(
        shared.random_scale(),
        before_scale,
        "the SCALE picker in the box steps the device forward"
    );
    assert!(panel.dirty);
}

#[test]
fn the_box_dials_read_and_write_the_focused_devices_state() {
    use acid_app::device::Scheme;
    use acid_app::ui::strip::StripCell;

    let screen_rect = design_screen();
    let first = SharedState::for_kind(DeviceKind::Acid);
    let second = SharedState::for_kind(DeviceKind::Acid);
    first.set_random_density(0.25);
    first.set_random_scale(acid_app::ui::scale::Scale::Minor);
    second.set_random_density(0.75);
    second.set_random_scale(acid_app::ui::scale::Scale::Dorian);
    let cell = |number: usize| StripCell {
        name: format!("ACID {number}"),
        kind: DeviceKind::Acid,
        number,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    };
    let mut panel = PanelState::default();
    panel.strip.cells = vec![cell(1), cell(2)];
    panel.strip.selected = 0;
    let ctx = Context::default();
    let b = random_box::layout(&layout(screen_rect), DeviceKind::Acid);
    let scale_selector = arrow_selector::layout(b.scale_picker);

    let frame = run_frame(&ctx, screen_rect, &mut panel, &first, vec![]);
    let texts = painted_text(&frame);
    assert!(
        texts.iter().any(|line| line == "25%"),
        "the first device's density is on the dial: {texts:?}"
    );
    assert!(
        texts.iter().any(|line| line == "MINOR"),
        "the first device's scale is on the dial: {texts:?}"
    );

    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &first,
        b.density.center(),
        20.0,
    );
    assert!(
        first.random_density() > 0.25,
        "the DENSITY dial turns the focused device"
    );
    assert!(
        (second.random_density() - 0.75).abs() < 1e-6,
        "the other device's density stays put"
    );

    // Switch devices: the dials and picker read the arriving device's own state.
    panel.strip.selected = 1;
    let frame = run_frame(&ctx, screen_rect, &mut panel, &second, vec![]);
    let texts = painted_text(&frame);
    assert!(
        texts.iter().any(|line| line == "75%"),
        "the second device's density is on the dial: {texts:?}"
    );
    assert!(
        texts.iter().any(|line| line == "DORIAN"),
        "the second device's scale is on the dial: {texts:?}"
    );

    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &second,
        scale_selector.up.center(),
        Modifiers::default(),
    );
    assert_ne!(
        second.random_scale(),
        acid_app::ui::scale::Scale::Dorian,
        "the SCALE picker steps the focused device"
    );
    assert_eq!(
        first.random_scale(),
        acid_app::ui::scale::Scale::Minor,
        "the other device's scale stays put"
    );

    panel.strip.selected = 0;
    let frame = run_frame(&ctx, screen_rect, &mut panel, &first, vec![]);
    let texts = painted_text(&frame);
    assert!(
        texts.iter().any(|line| line == "MINOR"),
        "the first device kept its own scale: {texts:?}"
    );
}

#[test]
fn the_chopper_reset_sits_in_the_pattern_box_and_resets_the_break() {
    use acid_core::pattern::Grid;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Chopper);
    let pattern = pattern_box::layout(&l, DeviceKind::Chopper);
    let reset = pattern.reset;
    assert_eq!(reset, pattern_box::layout(&l, DeviceKind::Chopper).reset);
    assert!(
        pattern.outer.contains_rect(reset),
        "CHOPPER RESET lives in the PATTERN box"
    );
    let spare = acid_app::ui::section_box::section(&l, acid_app::ui::section_box::Column::Pattern)
        .spares[2];
    assert_eq!(
        reset, spare,
        "CHOPPER RESET is the PATTERN box's third heading spare"
    );
    assert!(!reset.intersects(b.outer));

    let (mut panel, shared) = face(DeviceKind::Chopper);
    let ctx = Context::default();
    let mut scrambled = acid_core::pattern::Pattern::empty_in(Grid::Sixteenth);
    scrambled.add_note(acid_core::pattern::Note::new(
        acid_core::pitch::Pitch::C,
        3,
        100,
        false,
        2,
        1,
    ));
    shared.set_pattern(std::sync::Arc::new(scrambled));
    panel.pattern = shared.pattern();
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        reset.center(),
        Modifiers::default(),
    );
    assert_eq!(
        *shared.pattern(),
        acid_core::chopper::play_in_order(Grid::Sixteenth),
        "RESET restores the whole break in order"
    );
}

#[test]
fn the_chopper_amount_dial_in_the_box_still_learns_and_changes_state() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::ui::learn::Step;
    use acid_app::ui::panel;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let s = scale(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Chopper);
    let target_colour = theme::palette(acid_app::device::Scheme::Black).learn_target;

    let (mut panel, shared) = face(DeviceKind::Chopper);
    let ctx = Context::default();
    let target = ChopperControl::Amount.learn_target(panel.face_device());
    panel.learn = Step::Choosing;
    let frame = run_frame(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(b.scale.center())],
    );
    let bounds = panel::learn_highlight_bounds(b.scale, s);
    assert!(
        painted_strokes(&frame).iter().any(|(drawn, stroke)| {
            stroke.color == target_colour
                && (drawn.center() - bounds.center()).length() < 1.0
                && (drawn.width() - bounds.width()).abs() < 1.0
                && (drawn.height() - bounds.height()).abs() < 1.0
        }),
        "CHOPPER AMOUNT wears its learn outline in the RANDOM box"
    );
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.scale.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(target),
        "clicking AMOUNT in the box picks its learn target"
    );
    acid_app::ui::learn::cancel(&panel.performance);
    panel.learn = Step::Idle;

    // And the dial writes the shared AMOUNT.
    let before = shared.chopper_amount();
    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.scale.center(),
        45.0,
    );
    assert!(
        (shared.chopper_amount() - before).abs() > 0.01,
        "turning AMOUNT changes the chopper's amount"
    );
}

#[test]
fn the_roll_mode_caption_fits_its_key_at_every_scale() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        design_screen(),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        for kind in [
            DeviceKind::PolySampler,
            DeviceKind::Fm,
            DeviceKind::Junior,
            DeviceKind::Texzy,
            DeviceKind::Ceazy,
            DeviceKind::Corgy,
            DeviceKind::RePlayer,
        ] {
            let (mut panel, shared) = face(kind);
            let ctx = Context::default();
            let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
            let b = random_box::layout(&l, kind);
            let placed = painted_text_rects(&output);
            assert!(
                placed
                    .iter()
                    .any(|(rect, text)| text == "POLY" && b.mode.expand(1.0).contains_rect(*rect)),
                "{kind:?} at {window:?}: POLY does not fit the mode key {:?}: {placed:?}",
                b.mode
            );
        }
    }
}

#[test]
fn the_roll_mode_key_appears_only_on_the_chord_faces_and_toggles_the_devices_mode() {
    use acid_app::ui::randomise::RandomMode;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    for kind in DeviceKind::ALL {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let b = random_box::layout(&l, kind);
        let output = run_frame(&ctx, screen_rect, &mut panel, &shared, vec![]);
        let texts = painted_text(&output);
        if !kind.random_chords() {
            assert_eq!(b.mode, Rect::NOTHING, "{kind:?}: no mode key");
            assert!(
                !texts.iter().any(|text| text == "POLY" || text == "MONO"),
                "{kind:?}: paints no roll mode caption: {texts:?}"
            );
            continue;
        }
        assert_ne!(b.mode, Rect::NOTHING, "{kind:?}: mode key rect is empty");
        assert_eq!(
            shared.random_mode(),
            RandomMode::Poly,
            "{kind:?}: launches POLY"
        );
        assert!(
            painted_text_rects(&output)
                .iter()
                .any(|(rect, text)| { text == "POLY" && b.mode.expand(1.0).contains_rect(*rect) }),
            "{kind:?}: the mode key does not paint POLY at launch"
        );
        assert!(
            painted_rects(&output).iter().any(|(rect, colour)| {
                *colour == theme::BLACK.key_face
                    && (rect.center() - b.mode.center()).length() < 1.0
                    && (rect.width() - b.mode.width()).abs() < 1.0
            }),
            "{kind:?}: the POLY mode key is not dark at launch"
        );
        assert!(
            painted_strokes(&output).iter().any(|(rect, stroke)| {
                stroke.color == theme::BLACK.silkscreen_dim
                    && (rect.center() - b.mode.center()).length() < 1.0
                    && (rect.width() - b.mode.width()).abs() < 1.0
            }),
            "{kind:?}: the POLY mode spare key is outlined, not the old flat key"
        );
        assert!(
            !painted_rects(&output).iter().any(|(rect, colour)| {
                *colour == theme::BLACK.panel_raised
                    && (rect.center() - b.mode.center()).length() < 1.0
            }),
            "{kind:?}: the POLY mode key is lit at launch"
        );

        let poly_seen = hover(&ctx, &mut panel, &shared, screen_rect, b.mode.center());
        let poly_tip = poly_seen.join(" ");
        assert!(
            poly_tip.contains("POLY")
                && poly_tip.contains("MONO")
                && poly_tip.contains("Click to switch to MONO"),
            "{kind:?}: POLY mode tip: {poly_tip:?}"
        );
        assert!(
            poly_seen
                .iter()
                .filter(|line| line.contains("In POLY") || line.as_str() == "POLY")
                .all(|line| line.is_ascii()),
            "{kind:?}: non-ASCII mode tip: {poly_seen:?}"
        );

        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.mode.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.random_mode(),
            RandomMode::Mono,
            "{kind:?}: clicking the key switches to MONO"
        );
        assert!(
            panel.dirty,
            "{kind:?}: switching mode marks the session dirty"
        );
        let output = run_frame(&ctx, screen_rect, &mut panel, &shared, vec![]);
        assert!(
            painted_text_rects(&output)
                .iter()
                .any(|(rect, text)| { text == "MONO" && b.mode.expand(1.0).contains_rect(*rect) }),
            "{kind:?}: the mode key does not paint MONO when lit"
        );
        assert!(
            painted_rects(&output).iter().any(|(rect, colour)| {
                *colour == theme::BLACK.panel_raised
                    && (rect.center() - b.mode.center()).length() < 1.0
                    && (rect.width() - b.mode.width()).abs() < 1.0
            }),
            "{kind:?}: the MONO mode key is not lit"
        );
        assert!(
            painted_strokes(&output).iter().any(|(rect, stroke)| {
                stroke.color == theme::BLACK.silkscreen_dim
                    && (rect.center() - b.mode.center()).length() < 1.0
            }),
            "{kind:?}: the lit MONO mode key keeps its outline"
        );
        let mono_tip = hover(&ctx, &mut panel, &shared, screen_rect, b.mode.center()).join(" ");
        assert!(
            mono_tip.contains("MONO")
                && mono_tip.contains("POLY")
                && mono_tip.contains("Click to switch to POLY"),
            "{kind:?}: MONO mode tip: {mono_tip:?}"
        );

        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.mode.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.random_mode(),
            RandomMode::Poly,
            "{kind:?}: clicking the key again returns to POLY"
        );
        assert!(
            panel.dirty,
            "{kind:?}: switching back marks the session dirty"
        );
    }
}

#[test]
fn the_roll_mode_key_wears_a_learn_outline_picks_its_target_and_does_not_toggle_while_choosing() {
    use acid_app::midi::performance::{Binding, MidiInput, PerformanceMap};
    use acid_app::random_control::RandomBoxControl;
    use acid_app::ui::learn::Step;
    use acid_app::ui::randomise::RandomMode;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let s = scale(screen_rect);
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let ctx = Context::default();
    let b = random_box::layout(&l, DeviceKind::PolySampler);
    let target_colour = theme::palette(acid_app::device::Scheme::Black).learn_target;
    let target = RandomBoxControl::Mode.learn_target(panel.face_device());

    panel.learn = Step::Choosing;
    let frame = run_frame(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(b.mode.center())],
    );
    let bounds = panel::learn_highlight_bounds(b.mode, s);
    assert!(
        painted_strokes(&frame).iter().any(|(drawn, stroke)| {
            stroke.color == target_colour
                && (drawn.center() - bounds.center()).length() < 1.0
                && (drawn.width() - bounds.width()).abs() < 1.0
                && (drawn.height() - bounds.height()).abs() < 1.0
        }),
        "the mode key wears a learn outline while choosing"
    );

    // With the target mapped, the dynamic mode tip names the controller during learn.
    panel.performance.install(PerformanceMap {
        template: Some("X".to_string()),
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 33,
            },
            target,
            source: Some("X".to_string()),
        }],
    });
    let _ = hover(&ctx, &mut panel, &shared, screen_rect, b.mode.center());
    let tip = hover(&ctx, &mut panel, &shared, screen_rect, b.mode.center()).join(" ");
    assert!(
        tip.contains("In POLY") && tip.contains("Mapped: X (CC 33 ANY)"),
        "the mode key tooltip keeps its dynamic words and mapped detail: {tip:?}"
    );

    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.mode.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(target),
        "clicking the mode key during LEARN picks its target"
    );
    assert!(
        panel.performance.learning(),
        "picking the mode key starts listening for a controller"
    );
    assert_eq!(
        shared.random_mode(),
        RandomMode::Poly,
        "clicking the mode key during LEARN changes no mode"
    );
    assert!(
        !panel.dirty,
        "clicking the mode key during LEARN marks nothing dirty"
    );
}

#[test]
fn every_random_box_control_wears_a_learn_outline_and_picks_without_acting() {
    use acid_app::midi::performance::PerformanceTarget;
    use acid_app::random_control::RandomBoxControl;
    use acid_app::ui::learn::{self, Step};
    use acid_app::ui::randomise::RandomMode;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let s = scale(screen_rect);
    let target_colour = theme::palette(acid_app::device::Scheme::Black).learn_target;
    let ctx = Context::default();

    // Generic controls on ACID: REPEAT RANDOM, BARS (both arrow keys), NOW, DENSITY, SCALE and KEY.
    let (mut panel, shared) = face(DeviceKind::Acid);
    let b = random_box::layout(&l, DeviceKind::Acid);
    let selector = arrow_selector::layout(b.bars);
    let scale_selector = arrow_selector::layout(b.scale_picker);
    let controls: Vec<(RandomBoxControl, Rect, f32, Pos2)> = vec![
        (
            RandomBoxControl::RepeatRandom,
            b.repeat_random,
            s,
            b.repeat_random.center(),
        ),
        (
            RandomBoxControl::Bars,
            selector.up,
            transport::key_scale(selector.up),
            selector.up.center(),
        ),
        (
            RandomBoxControl::Bars,
            selector.down,
            transport::key_scale(selector.down),
            selector.down.center(),
        ),
        (RandomBoxControl::Now, b.now, s, b.now.center()),
        (RandomBoxControl::Density, b.density, s, b.density.center()),
        (
            RandomBoxControl::Scale,
            b.scale_picker,
            s,
            scale_selector.up.center(),
        ),
        (RandomBoxControl::Key, b.key, s, b.key.center()),
    ];
    let pattern_before = shared.pattern();
    for (control, rect, rect_scale, at) in controls {
        let target = control.learn_target(panel.face_device());
        learn::cancel(&panel.performance);
        panel.learn = Step::Choosing;
        let frame = run_frame(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rect.center())],
        );
        let bounds = panel::learn_highlight_bounds(rect, rect_scale);
        assert!(
            painted_strokes(&frame).iter().any(|(drawn, stroke)| {
                stroke.color == target_colour
                    && (drawn.center() - bounds.center()).length() < 1.0
                    && (drawn.width() - bounds.width()).abs() < 1.0
                    && (drawn.height() - bounds.height()).abs() < 1.0
            }),
            "{control:?} at {rect:?} wears a learn outline while choosing"
        );
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            at,
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(target),
            "{control:?} picks its RANDOM box target"
        );
        assert!(
            panel.performance.learning(),
            "{control:?} starts listening for a controller"
        );
        assert!(
            !shared.repeat_random(),
            "{control:?}: the learn click did not toggle REPEAT RANDOM"
        );
        assert_eq!(
            shared.repeat_random_bars(),
            1,
            "{control:?}: the learn click did not step BARS"
        );
        assert_eq!(
            *shared.pattern(),
            *pattern_before,
            "{control:?}: the learn click did not roll the pattern"
        );
        assert!(
            (shared.random_density() - 0.5).abs() < 1e-6,
            "{control:?}: the learn click did not turn DENSITY"
        );
        assert!(
            !shared.force_key(),
            "{control:?}: the learn click did not toggle KEY"
        );
        assert_eq!(
            shared.random_scale(),
            acid_app::ui::scale::Scale::Chromatic,
            "{control:?}: the learn click did not turn SCALE"
        );
        assert!(
            !panel.dirty,
            "{control:?}: a learn pick marks nothing dirty"
        );
        assert!(matches!(target, PerformanceTarget::RandomBox { .. }));
    }

    // The roll-mode key on a chord face is its own learnable control.
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let chord = random_box::layout(&l, DeviceKind::PolySampler);
    let target = RandomBoxControl::Mode.learn_target(panel.face_device());
    panel.learn = Step::Choosing;
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        chord.mode.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Listening(target));
    assert_eq!(shared.random_mode(), RandomMode::Poly);
    assert!(!panel.dirty);
}

#[test]
fn random_box_hover_keeps_dynamic_tips_and_mapped_detail_during_learn() {
    use acid_app::midi::performance::{Binding, MidiInput, PerformanceMap, PerformanceTarget};
    use acid_app::random_control::RandomBoxControl;
    use acid_app::ui::learn::Step;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let b = random_box::layout(&l, DeviceKind::Acid);
    let selector = arrow_selector::layout(b.bars);
    let device = panel.face_device();
    let entries = [
        (
            RandomBoxControl::RepeatRandom,
            41u8,
            b.repeat_random.center(),
            "step pattern",
        ),
        (
            RandomBoxControl::Bars,
            42,
            selector.up.center(),
            "How many bars",
        ),
        (
            RandomBoxControl::Bars,
            42,
            selector.display.center(),
            "How many bars",
        ),
        (
            RandomBoxControl::Now,
            43,
            b.now.center(),
            "Generate a random step pattern",
        ),
        (
            RandomBoxControl::Density,
            44,
            b.density.center(),
            "How full NOW",
        ),
        (
            RandomBoxControl::Scale,
            45,
            b.scale_picker.center(),
            "Which notes NOW",
        ),
        (
            RandomBoxControl::Key,
            49,
            b.key.center(),
            "Choose KEY in the top band first",
        ),
    ];
    panel.performance.install(PerformanceMap {
        template: Some("X".to_string()),
        port_match: None,
        note_focus: false,
        bindings: RandomBoxControl::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, control)| !matches!(control, RandomBoxControl::Mode))
            .map(|(index, control)| Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 41 + index as u8,
                },
                target: control.learn_target(device),
                source: Some("X".to_string()),
            })
            .collect(),
    });
    panel.learn = Step::Choosing;
    for (control, cc, at, words) in entries {
        let target = PerformanceTarget::RandomBox { device, control };
        let _ = hover(&ctx, &mut panel, &shared, screen_rect, at);
        let seen = hover(&ctx, &mut panel, &shared, screen_rect, at).join(" ");
        assert!(
            seen.contains(words),
            "{control:?} keeps its dynamic tip: {seen:?}"
        );
        let mapped = format!("Mapped: X (CC {cc} ANY)");
        assert!(
            seen.contains(&mapped),
            "{control:?} shows mapped detail ({mapped}): {seen:?}"
        );
        assert_eq!(target.label(), format!("DEV 1 {}", control.label()));
    }
}

#[test]
fn the_scale_picker_is_a_42_design_px_arrow_selector_in_the_scale_cell_at_every_scale() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        design_screen(),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let band = l.perform_top.union(l.perform);
        let unit = band.height() / layout::PERFORM_BAND_HEIGHT;
        for kind in DeviceKind::ALL {
            let b = random_box::layout(&l, kind);
            match kind {
                DeviceKind::Drums | DeviceKind::Chopper => {
                    assert_eq!(
                        b.scale_picker,
                        Rect::NOTHING,
                        "{kind:?} at {window:?}: has no scale picker"
                    );
                }
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::RePlayer => {
                    assert!(
                        (b.scale_picker.height() - 42.0 * unit).abs() < 0.05,
                        "{kind:?} at {window:?}: the scale picker is {} high, not 42 design px",
                        b.scale_picker.height()
                    );
                    assert!(
                        (b.scale_picker.width() - b.scale.width()).abs() < 0.05,
                        "{kind:?} at {window:?}: the scale picker is not the cell's full width"
                    );
                    assert!(
                        (b.scale_picker.left() - b.scale.left()).abs() < 0.05
                            && (b.scale_picker.right() - b.scale.right()).abs() < 0.05,
                        "{kind:?} at {window:?}: the scale picker is not flush with its cell"
                    );
                    assert!(
                        (b.scale_picker.center().y - b.scale.center().y).abs() < 0.05,
                        "{kind:?} at {window:?}: the scale picker is not centred in its cell"
                    );
                    assert!(b.scale.contains_rect(b.scale_picker));
                    let selector = arrow_selector::layout(b.scale_picker);
                    for piece in [selector.up, selector.down, selector.display] {
                        assert!(
                            b.scale_picker.contains_rect(piece),
                            "{kind:?} at {window:?}: a scale arrow/well escapes the picker"
                        );
                    }
                    assert!(!selector.up.intersects(selector.down));
                    assert!(!selector.up.intersects(selector.display));
                    assert!(!selector.down.intersects(selector.display));
                }
            }
        }
    }
}

#[test]
fn the_scale_arrows_step_through_all_sixteen_scales_and_wrap() {
    use acid_app::ui::scale::Scale;

    let screen_rect = design_screen();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let b = random_box::layout(&layout(screen_rect), DeviceKind::Acid);
    let selector = arrow_selector::layout(b.scale_picker);
    run_in(&ctx, screen_rect, &mut panel, &shared, vec![]);

    assert_eq!(shared.random_scale(), Scale::Chromatic);
    for (step, expected) in Scale::ALL
        .iter()
        .cycle()
        .skip(1)
        .take(Scale::ALL.len())
        .enumerate()
    {
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            selector.up.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.random_scale(),
            *expected,
            "up step {step} lands on the next catalogue entry"
        );
        assert!(panel.dirty, "up step {step} marks the session dirty");
    }
    assert_eq!(
        shared.random_scale(),
        Scale::Chromatic,
        "stepping up through every scale wraps back to CHROM"
    );

    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        selector.down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.random_scale(),
        Scale::HalfWholeDiminished,
        "down from CHROM wraps to the last entry"
    );
    assert!(panel.dirty);
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        selector.down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.random_scale(),
        Scale::ALL[Scale::ALL.len() - 2],
        "a second down steps to the previous entry"
    );
}

#[test]
fn the_scale_well_paints_the_scale_name_and_the_scale_caption() {
    use acid_app::ui::scale::Scale;

    let screen_rect = design_screen();
    for kind in [
        DeviceKind::Acid,
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
        DeviceKind::RePlayer,
    ] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let b = random_box::layout(&layout(screen_rect), kind);
        shared.set_random_scale(Scale::Blues);
        let output = run_frame(&ctx, screen_rect, &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        let well = arrow_selector::layout(b.scale_picker).display;
        assert!(
            placed
                .iter()
                .any(|(rect, text)| text == "BLUES" && well.contains_rect(*rect)),
            "{kind:?}: the scale name is not painted in the picker well: {placed:?}"
        );
        assert!(
            placed
                .iter()
                .any(|(rect, text)| text == "SCALE" && well.contains_rect(*rect)),
            "{kind:?}: the SCALE caption is not painted in the picker well: {placed:?}"
        );
        let inks = painted_text_inks(&output);
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "BLUES"
                && *ink == theme::BLACK.led_accent
                && well.contains_rect(*rect)),
            "{kind:?}: the scale value is in the accent ink: {inks:?}"
        );
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "SCALE"
                && *ink == theme::BLACK.silkscreen_dim
                && well.contains_rect(*rect)),
            "{kind:?}: the SCALE caption is the dim silk: {inks:?}"
        );
    }
}

#[test]
fn the_bars_well_paints_its_value_in_the_accent_ink_and_its_caption_dim() {
    let screen_rect = design_screen();
    for kind in DeviceKind::ALL {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let b = random_box::layout(&layout(screen_rect), kind);
        let output = frame_at(&ctx, screen_rect, &mut panel, &shared);
        let well = arrow_selector::layout(b.bars).display;
        let value = shared.repeat_random_bars().to_string();
        let inks = painted_text_inks(&output);
        assert!(
            inks.iter().any(|(rect, text, ink)| *text == value
                && *ink == theme::BLACK.led_accent
                && well.contains_rect(*rect)),
            "{kind:?}: the BARS value is in the accent ink: {inks:?}"
        );
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "BARS"
                && *ink == theme::BLACK.silkscreen_dim
                && well.contains_rect(*rect)),
            "{kind:?}: the BARS caption is the dim silk: {inks:?}"
        );
    }
}

#[test]
fn the_drum_random_box_toggles_swap_and_resets_the_mapping_without_dirtying() {
    use acid_core::drums::Drum;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    assert!(!shared.drum_swap_mode(), "SWAP starts off");
    assert_eq!(
        shared.drum_mapping(),
        Drum::ALL,
        "the mapping starts identity"
    );

    let output = frame_at(&ctx, screen_rect, &mut panel, &shared);
    let placed = painted_text_rects(&output);
    for (cell, label) in [
        (b.repeat_random, "REPEAT RANDOM"),
        (b.bars, "BARS"),
        (b.now, "NOW"),
        (b.swap, "SWAP"),
        (b.swap_reset, "RESET"),
    ] {
        assert!(
            placed
                .iter()
                .any(|(rect, text)| text == label && cell.expand(1.0).contains_rect(*rect)),
            "DRUMS: {label} is not painted in its cell {cell:?}: {placed:?}"
        );
    }
    assert!(
        placed
            .iter()
            .any(|(rect, text)| b.density.contains_rect(*rect) && text.ends_with('%')),
        "DRUMS: the density dial still paints its value"
    );

    // SWAP toggles the runtime mode, lights the key, and does not dirty the session.
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.swap.center(),
        Modifiers::default(),
    );
    assert!(shared.drum_swap_mode(), "clicking SWAP turns the mode on");
    assert!(
        !panel.dirty,
        "toggling SWAP is runtime state, not a saved edit"
    );
    let lit = frame_at(&ctx, screen_rect, &mut panel, &shared);
    assert!(
        painted_rects(&lit).iter().any(|(rect, colour)| {
            *colour == theme::BLACK.panel_raised
                && (rect.center() - b.swap.center()).length() < 1.0
                && (rect.width() - b.swap.width()).abs() < 1.0
        }),
        "the SWAP key is lit while the mode is on"
    );
    assert!(
        painted_strokes(&lit).iter().any(|(rect, stroke)| {
            stroke.color == theme::BLACK.silkscreen_dim
                && (rect.center() - b.swap.center()).length() < 1.0
        }),
        "the lit SWAP key keeps its silkscreen outline"
    );

    // RESET restores identity, leaves SWAP as set, and does not dirty.
    let mut mapping = Drum::ALL;
    mapping.rotate_right(3);
    shared.set_drum_mapping(mapping);
    assert_ne!(shared.drum_mapping(), Drum::ALL);
    panel.dirty = false;
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.swap_reset.center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.drum_mapping(),
        Drum::ALL,
        "RESET restores the identity mapping"
    );
    assert!(shared.drum_swap_mode(), "RESET leaves SWAP mode as set");
    assert!(!panel.dirty, "RESET is runtime state, not a saved edit");

    // SWAP toggles back off.
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.swap.center(),
        Modifiers::default(),
    );
    assert!(!shared.drum_swap_mode(), "clicking SWAP again turns it off");
}

#[test]
fn the_drum_density_dial_is_dimmed_and_face_inert_while_swap_is_lit() {
    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    shared.set_random_density(0.25);
    shared.set_drum_swap_mode(true);
    run_in(&ctx, screen_rect, &mut panel, &shared, vec![]);

    let before = shared.random_density();
    panel.dirty = false;
    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.density.center(),
        30.0,
    );
    assert_eq!(
        shared.random_density(),
        before,
        "a face drag cannot turn the density dial while SWAP is lit"
    );
    click_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.density.center(),
        Modifiers::default(),
    );
    wheel_in(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.density.center(),
        120.0,
    );
    assert_eq!(
        shared.random_density(),
        before,
        "click and wheel cannot move the density dial while SWAP is lit"
    );
    assert!(!panel.dirty, "the inert dial marks nothing dirty");

    // The caption is drawn in the dim legend colour while SWAP is lit.
    let dimmed = frame_at(&ctx, screen_rect, &mut panel, &shared);
    assert!(
        painted_text_colours(&dimmed).iter().any(|(text, colour)| {
            text.ends_with('%') && *colour == theme::BLACK.silkscreen_dim
        }),
        "the disabled density caption is dimmed"
    );

    // Turning SWAP off returns the dial: normal caption and drag.
    shared.set_drum_swap_mode(false);
    let normal = frame_at(&ctx, screen_rect, &mut panel, &shared);
    assert!(
        painted_text_colours(&normal)
            .iter()
            .any(|(text, colour)| { text.ends_with('%') && *colour == theme::BLACK.silkscreen }),
        "the density caption returns to the normal legend colour"
    );
    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.density.center(),
        30.0,
    );
    assert!(
        shared.random_density() > before,
        "the density dial turns again once SWAP is off: {}",
        shared.random_density()
    );
    assert!(panel.dirty);
}

#[test]
fn the_drum_swap_and_reset_keys_wear_learn_outlines_pick_targets_and_do_not_act_while_choosing() {
    use acid_app::random_control::RandomBoxControl;
    use acid_app::ui::learn::{self, Step};
    use acid_core::drums::Drum;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let s = scale(screen_rect);
    let target_colour = theme::palette(acid_app::device::Scheme::Black).learn_target;
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let mut mapping = Drum::ALL;
    mapping.rotate_right(2);
    shared.set_drum_mapping(mapping);

    for (control, rect, at) in [
        (RandomBoxControl::Swap, b.swap, b.swap.center()),
        (
            RandomBoxControl::SwapReset,
            b.swap_reset,
            b.swap_reset.center(),
        ),
    ] {
        let target = control.learn_target(panel.face_device());
        learn::cancel(&panel.performance);
        panel.learn = Step::Choosing;
        let frame = run_frame(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rect.center())],
        );
        let bounds = panel::learn_highlight_bounds(rect, s);
        assert!(
            painted_strokes(&frame).iter().any(|(drawn, stroke)| {
                stroke.color == target_colour
                    && (drawn.center() - bounds.center()).length() < 1.0
                    && (drawn.width() - bounds.width()).abs() < 1.0
                    && (drawn.height() - bounds.height()).abs() < 1.0
            }),
            "{control:?} wears a learn outline while choosing"
        );
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            at,
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(target),
            "{control:?} picks its RANDOM box target"
        );
        assert!(panel.performance.learning());
        assert!(
            !shared.drum_swap_mode(),
            "{control:?}: the learn click did not toggle SWAP"
        );
        assert_eq!(
            shared.drum_mapping(),
            mapping,
            "{control:?}: the learn click did not reset the mapping"
        );
        assert!(
            !panel.dirty,
            "{control:?}: a learn pick marks nothing dirty"
        );
    }
}

#[test]
fn force_now_snaps_a_step_pattern_and_clears_stale_state() {
    use acid_app::song_key::{KeyMode, SongKey};
    use acid_app::ui::actions;
    use acid_core::pattern::{Pattern, Step};
    use acid_core::pitch::Pitch;
    use std::sync::Arc;

    let shared = SharedState::for_kind(DeviceKind::Acid);
    let mut steps = [Step::rest(); 16];
    steps[0] = Step::note(Pitch::CSharp, 3);
    steps[4] = Step::note(Pitch::FSharp, 3);
    steps[8] = Step::note(Pitch::ASharp, 3);
    let pattern = Pattern::from_steps(steps);
    shared.set_pattern(Arc::new(pattern));
    let mut panel = PanelState {
        pattern: shared.pattern(),
        selected: 20,
        clear_armed_at: Some(std::time::Instant::now()),
        roll_entry: Some(acid_app::ui::roll::StepEntry {
            at: 2,
            notes: vec![acid_app::ui::roll::StepEntryNote {
                note: acid_app::ui::roll::PendingNote {
                    midi: 61,
                    velocity: None,
                },
                held: true,
                source: acid_app::ui::roll::StepSource::Midi(61),
            }],
        }),
        ..PanelState::default()
    };

    let c_major = SongKey {
        root: Pitch::C,
        mode: KeyMode::Major,
    };
    shared.set_song_key(Some(c_major));

    panel.dirty = false;
    assert!(
        actions::force_now(&mut panel, &shared),
        "an out-of-key pattern snaps"
    );
    let snapped = shared.pattern();
    assert_eq!(snapped.steps[0].pitch, Pitch::C, "C# snaps to C");
    assert_eq!(snapped.steps[4].pitch, Pitch::F, "F# snaps to F");
    assert_eq!(snapped.steps[8].pitch, Pitch::A, "A# snaps to A");
    assert_eq!(
        *panel.pattern, *snapped,
        "the panel mirror follows the snap"
    );
    assert_eq!(panel.selected, snapped.len() - 1, "the border is clamped");
    assert!(
        panel.clear_armed_at.is_none(),
        "a pending CLEAR is disarmed"
    );
    assert!(
        panel.roll_entry.is_none(),
        "a pending roll step entry is cancelled"
    );
    assert!(panel.dirty, "the snap marks the session dirty");

    // A second press finds every note already in key and changes nothing.
    panel.dirty = false;
    assert!(
        !actions::force_now(&mut panel, &shared),
        "an in-key pattern is unchanged"
    );
    assert!(!panel.dirty, "a no-op snap does not dirty");
    assert_eq!(*shared.pattern(), *snapped, "and the pattern is untouched");

    // With the song key OFF, FORCE NOW leaves the pattern alone.
    shared.set_song_key(None);
    shared.set_pattern(Arc::new(pattern));
    panel.pattern = shared.pattern();
    panel.dirty = false;
    assert!(
        !actions::force_now(&mut panel, &shared),
        "with no song key there is nothing to snap to"
    );
    assert_eq!(*shared.pattern(), pattern, "the pattern is left alone");
    assert!(!panel.dirty, "nothing changed, nothing dirtied");
}

fn painted_ink_in(
    frame: &eframe::egui::FullOutput,
    rect: Rect,
    text: &str,
) -> Option<eframe::egui::Color32> {
    painted_text_inks(frame)
        .into_iter()
        .find(|(where_, painted, _)| painted == text && rect.expand(1.0).contains_rect(*where_))
        .map(|(_, _, colour)| colour)
}

fn clean_frame(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
) -> eframe::egui::FullOutput {
    let away = Pos2::new(screen_rect.left() + 1.0, screen_rect.top() + 1.0);
    let _ = run_frame(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::PointerMoved(away)],
    );
    run_frame(ctx, screen_rect, panel, shared, vec![])
}

#[test]
fn the_key_toggle_follows_the_song_key_and_replaces_scale_with_force_now() {
    use acid_app::random_control::RandomBoxControl;
    use acid_app::song_key::SongKey;
    use acid_app::ui::learn::{self, Step};
    use acid_app::ui::roll::{PendingNote, StepEntry, StepEntryNote, StepSource};
    use acid_core::pattern::{Pattern, Step as PatternStep};
    use acid_core::pitch::Pitch;
    use std::sync::Arc;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let ctx = Context::default();
    let palette = theme::palette(acid_app::device::Scheme::Black);
    let key = SongKey::ALL[0];

    for kind in [
        DeviceKind::Acid,
        DeviceKind::PolySampler,
        DeviceKind::Sampler,
    ] {
        let (mut panel, shared) = face(kind);
        let b = random_box::layout(&l, kind);
        let scale_name = shared.random_scale().name().to_string();

        // With the song key OFF, KEY is painted dim, face-inert, and still learnable.
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        assert_eq!(
            painted_ink_in(&frame, b.key, "KEY"),
            Some(palette.silkscreen_dim),
            "{kind:?}: KEY is painted dim while the song key is OFF"
        );
        assert!(
            painted_text_rects(&frame).iter().any(|(rect, text)| {
                text == scale_name.as_str() && b.scale_picker.contains_rect(*rect)
            }),
            "{kind:?}: the scale picker stays while KEY cannot be on"
        );
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert!(
            !shared.force_key(),
            "{kind:?}: a click with no song key leaves KEY off"
        );
        assert!(
            !panel.dirty,
            "{kind:?}: a refused KEY click marks nothing dirty"
        );
        let tip = hover(&ctx, &mut panel, &shared, screen_rect, b.key.center()).join(" ");
        assert!(
            tip.contains("Choose KEY") && tip.contains("song key"),
            "{kind:?}: the unavailable KEY tip says to choose the song key: {tip:?}"
        );
        let key_target = RandomBoxControl::Key.learn_target(panel.face_device());
        panel.learn = Step::Choosing;
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(key_target),
            "{kind:?}: KEY picks its learn target while the song key is OFF"
        );
        assert!(!shared.force_key());
        assert!(!panel.dirty);
        panel.learn = Step::Idle;
        learn::cancel(&panel.performance);

        // A set song key wakes KEY; picking it in LEARN still does not toggle it.
        shared.set_song_key(Some(key));
        panel.learn = Step::Choosing;
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert_eq!(panel.learn, Step::Listening(key_target));
        assert!(
            !shared.force_key(),
            "{kind:?}: a KEY learn pick does not toggle"
        );
        assert!(!panel.dirty);
        panel.learn = Step::Idle;
        learn::cancel(&panel.performance);

        // Toggling KEY on writes the flag and dirties without snapping the pattern.
        let mut steps = [PatternStep::rest(); 16];
        steps[0] = PatternStep::note(Pitch::CSharp, 3);
        let pattern = Pattern::from_steps(steps);
        shared.set_pattern(Arc::new(pattern));
        panel.pattern = shared.pattern();
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert!(shared.force_key(), "{kind:?}: clicking KEY turns it on");
        assert!(
            panel.dirty,
            "{kind:?}: toggling KEY marks the session dirty"
        );
        assert_eq!(
            *shared.pattern(),
            pattern,
            "{kind:?}: toggling KEY leaves the pattern alone"
        );
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        let texts = painted_text_rects(&frame);
        assert!(
            texts.iter().any(|(rect, text)| {
                text == "FORCE NOW" && b.scale_picker.expand(1.0).contains_rect(*rect)
            }),
            "{kind:?}: FORCE NOW replaces the scale picker while KEY is active"
        );
        assert!(
            !texts.iter().any(|(rect, text)| {
                (text == scale_name.as_str() || text == "SCALE") && b.scale_picker.intersects(*rect)
            }),
            "{kind:?}: the scale picker is gone while FORCE NOW is drawn"
        );
        assert_eq!(
            painted_ink_in(&frame, b.key, "KEY"),
            Some(palette.lit_ink),
            "{kind:?}: KEY is lit while active"
        );

        // FORCE NOW snaps the pattern and clears stale state.
        panel.dirty = false;
        panel.clear_armed_at = Some(std::time::Instant::now());
        panel.roll_entry = Some(StepEntry {
            at: 2,
            notes: vec![StepEntryNote {
                note: PendingNote {
                    midi: 61,
                    velocity: None,
                },
                held: true,
                source: StepSource::Midi(61),
            }],
        });
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.scale_picker.center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.pattern().steps[0].pitch,
            Pitch::C,
            "{kind:?}: FORCE NOW snaps C# to C in C major"
        );
        assert_eq!(
            *panel.pattern,
            *shared.pattern(),
            "{kind:?}: the panel mirror follows the snap"
        );
        assert!(
            panel.clear_armed_at.is_none(),
            "{kind:?}: CLEAR is disarmed"
        );
        assert!(
            panel.roll_entry.is_none(),
            "{kind:?}: pending roll entry is cancelled"
        );
        assert!(panel.dirty, "{kind:?}: FORCE NOW marks the session dirty");

        // FORCE NOW is learnable and picking it does not snap.
        shared.set_pattern(Arc::new(pattern));
        panel.pattern = shared.pattern();
        let force_target = RandomBoxControl::ForceNow.learn_target(panel.face_device());
        panel.learn = Step::Choosing;
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.scale_picker.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(force_target),
            "{kind:?}: FORCE NOW picks its learn target"
        );
        assert_eq!(
            *shared.pattern(),
            pattern,
            "{kind:?}: a FORCE NOW learn pick leaves the pattern alone"
        );
        assert!(!panel.dirty);
        panel.learn = Step::Idle;
        learn::cancel(&panel.performance);

        // Toggling KEY off restores the scale picker with its stored value, which still steps.
        let stored_scale = shared.random_scale();
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert!(
            !shared.force_key(),
            "{kind:?}: clicking KEY again turns it off"
        );
        assert!(panel.dirty);
        assert_eq!(
            shared.random_scale(),
            stored_scale,
            "{kind:?}: toggling KEY leaves the stored scale"
        );
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        let texts = painted_text_rects(&frame);
        assert!(
            texts.iter().any(|(rect, text)| {
                text == scale_name.as_str() && b.scale_picker.contains_rect(*rect)
            }),
            "{kind:?}: the scale picker returns when KEY turns off"
        );
        assert!(
            !texts
                .iter()
                .any(|(rect, text)| text == "FORCE NOW" && b.scale_picker.intersects(*rect)),
            "{kind:?}: FORCE NOW is gone when KEY turns off"
        );
        let selector = arrow_selector::layout(b.scale_picker);
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            selector.up.center(),
            Modifiers::default(),
        );
        assert_ne!(
            shared.random_scale(),
            stored_scale,
            "{kind:?}: the returned scale picker still steps"
        );

        // Clearing the song key while the stored flag is on: KEY goes dim, scale returns, and
        // setting the key again restores FORCE NOW without another click.
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.key.center(),
            Modifiers::default(),
        );
        assert!(shared.force_key());
        shared.set_song_key(None);
        assert!(!shared.force_key_active());
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        let scale_name = shared.random_scale().name().to_string();
        assert!(
            painted_text_rects(&frame).iter().any(|(rect, text)| {
                text == scale_name.as_str() && b.scale_picker.contains_rect(*rect)
            }),
            "{kind:?}: the scale picker returns when the song key is cleared"
        );
        assert_eq!(
            painted_ink_in(&frame, b.key, "KEY"),
            Some(palette.silkscreen_dim),
            "{kind:?}: KEY is dim while the song key is OFF"
        );
        let before_scale = shared.random_scale();
        let selector = arrow_selector::layout(b.scale_picker);
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            selector.up.center(),
            Modifiers::default(),
        );
        assert_ne!(
            shared.random_scale(),
            before_scale,
            "{kind:?}: the scale picker works while the song key is OFF"
        );
        shared.set_song_key(Some(key));
        assert!(
            shared.force_key_active(),
            "{kind:?}: the stored KEY resumes when a song key is set"
        );
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        assert!(
            painted_text_rects(&frame).iter().any(|(rect, text)| {
                text == "FORCE NOW" && b.scale_picker.expand(1.0).contains_rect(*rect)
            }),
            "{kind:?}: FORCE NOW returns with the song key without another click"
        );
    }
}

/// A dim `KEY` does not invite a click; the pointer hand appears only once a song key makes it available, or while a
/// learn is choosing (because KEY is still a learnable target either way).
#[test]
fn the_disabled_key_toggle_invites_no_click() {
    use acid_app::song_key::SongKey;
    use acid_app::ui::learn::Step;
    use eframe::egui::CursorIcon;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let b = random_box::layout(&l, DeviceKind::Acid);

    let hover_key = |ctx: &Context, panel: &mut PanelState, shared: &SharedState| {
        run_frame(
            ctx,
            screen_rect,
            panel,
            shared,
            vec![Event::PointerMoved(b.key.center())],
        )
        .platform_output
        .cursor_icon
    };

    assert_ne!(
        hover_key(&ctx, &mut panel, &shared),
        CursorIcon::PointingHand,
        "KEY is dim and face-inert while the song key is OFF"
    );
    shared.set_song_key(Some(SongKey::ALL[0]));
    assert_eq!(
        hover_key(&ctx, &mut panel, &shared),
        CursorIcon::PointingHand,
        "KEY invites a click once a song key makes it available"
    );
    shared.set_song_key(None);
    panel.learn = Step::Choosing;
    assert_eq!(
        hover_key(&ctx, &mut panel, &shared),
        CursorIcon::PointingHand,
        "a learn session may still pick the dim KEY target"
    );
}

#[test]
fn with_key_off_or_song_key_off_the_scale_picker_and_now_are_unchanged() {
    use acid_app::device::Scheme;
    use acid_app::song_key::SongKey;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let ctx = Context::default();
    let palette = theme::palette(Scheme::Black);
    for kind in [DeviceKind::Acid, DeviceKind::PolySampler] {
        let (mut panel, shared) = face(kind);
        let b = random_box::layout(&l, kind);
        let scale_name = shared.random_scale().name().to_string();

        // Song key OFF: the scale picker is drawn, NOW rolls, and KEY stays off.
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        let texts = painted_text_rects(&frame);
        assert!(
            texts.iter().any(|(rect, text)| {
                text == scale_name.as_str() && b.scale_picker.contains_rect(*rect)
            }),
            "{kind:?}: the scale name is painted with the song key OFF"
        );
        assert!(
            texts
                .iter()
                .any(|(rect, text)| text == "SCALE" && b.scale_picker.contains_rect(*rect)),
            "{kind:?}: the SCALE caption is painted with the song key OFF"
        );
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.now.center(),
            Modifiers::default(),
        );
        assert!(panel.dirty, "{kind:?}: NOW rolls with the song key OFF");
        assert!(!shared.force_key());

        // Song key set but KEY off: still the scale picker, NOW still rolls, KEY is unlit.
        shared.set_song_key(Some(SongKey::ALL[2]));
        assert!(!shared.force_key_active());
        let frame = clean_frame(&ctx, screen_rect, &mut panel, &shared);
        let texts = painted_text_rects(&frame);
        assert!(
            texts.iter().any(|(rect, text)| {
                text == scale_name.as_str() && b.scale_picker.contains_rect(*rect)
            }),
            "{kind:?}: the scale name is painted while KEY is off"
        );
        assert!(
            !texts
                .iter()
                .any(|(rect, text)| text == "FORCE NOW" && b.outer.intersects(*rect)),
            "{kind:?}: FORCE NOW needs KEY on as well as a song key"
        );
        assert_eq!(
            painted_ink_in(&frame, b.key, "KEY"),
            Some(palette.silkscreen),
            "{kind:?}: KEY is unlit but available once a song key is set"
        );
        panel.dirty = false;
        click_in(
            &ctx,
            screen_rect,
            &mut panel,
            &shared,
            b.now.center(),
            Modifiers::default(),
        );
        assert!(panel.dirty, "{kind:?}: NOW rolls with KEY off");
        assert!(!shared.force_key(), "{kind:?}: NOW does not toggle KEY");
        assert_eq!(
            shared.random_scale().name(),
            scale_name,
            "{kind:?}: NOW leaves SCALE alone"
        );
    }
}
