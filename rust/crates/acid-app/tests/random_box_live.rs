//! The bordered `RANDOM` section in the performance band: its geometry, its painted legs and its controls,
//! driven through `draw_panel`.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::layout::{self, layout, scale};
use acid_app::ui::{PanelState, arrow_selector, boxed, device_box, pattern_box, random_box, theme};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect, vec2};

mod common;
use common::*;

/// Whether this kind has the shared `RANDOM` box: every face except the drum machine.
fn has_random_box(kind: DeviceKind) -> bool {
    match kind {
        DeviceKind::Drums => false,
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => true,
    }
}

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
fn the_random_box_is_one_lfo_box_wide_and_two_tall_on_every_non_drum_face() {
    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let rows = layout::knob_rows(l.knobs.area);
    let lfo_width = rows.lfo[0].area.width();
    for kind in DeviceKind::ALL {
        let b = random_box::layout(&l, kind);
        if !has_random_box(kind) {
            assert_eq!(b.outer, Rect::NOTHING, "{kind:?} has no RANDOM box");
            assert_eq!(b.heading, Rect::NOTHING);
            assert_eq!(b.repeat_random, Rect::NOTHING);
            assert_eq!(b.bars, Rect::NOTHING);
            assert_eq!(b.now, Rect::NOTHING);
            assert_eq!(b.density, Rect::NOTHING);
            assert_eq!(b.scale, Rect::NOTHING);

            let (mut panel, shared) = face(kind);
            let ctx = Context::default();
            let output = frame_at(&ctx, screen_rect, &mut panel, &shared);
            let texts = painted_text(&output);
            for absent in ["RANDOM", "NOW", "REPEAT RANDOM", "BARS"] {
                assert!(
                    !texts.iter().any(|line| line == absent),
                    "{kind:?} paints no {absent:?}: {texts:?}"
                );
            }
            continue;
        }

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
        assert!((b.outer.right() - l.perform.right()).abs() < 0.01);
        assert!((b.outer.top() - l.perform_top.top()).abs() < 0.01);
        assert!((b.outer.bottom() - l.perform.bottom()).abs() < 0.01);
        assert!(
            (b.outer.left() - 652.0).abs() < 0.01,
            "{kind:?}: box left is {} not 652 design px",
            b.outer.left()
        );
        assert!(l.perform_top.union(l.perform).contains_rect(b.outer));

        // The cells sit in the two rows and clear of each other and the border.
        assert!(b.outer.contains_rect(b.heading));
        assert!(b.outer.contains_rect(b.repeat_random));
        assert!(b.outer.contains_rect(b.bars));
        assert!(b.outer.contains_rect(b.now));
        assert!(b.outer.contains_rect(b.density));
        assert!(b.outer.contains_rect(b.scale));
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
            DeviceKind::Chopper => assert!(
                centre_in(b.scale, "AMOUNT"),
                "CHOPPER: AMOUNT is not in the box's scale cell"
            ),
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Juno
            | DeviceKind::Tx81z
            | DeviceKind::RePlayer => assert!(
                centre_in(b.scale, shared.random_scale().name()),
                "{kind:?}: the scale caption is not in its bottom-row cell"
            ),
            DeviceKind::Drums => unreachable!(),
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
        let band = l.perform_top.union(l.perform);
        for kind in DeviceKind::ALL {
            let b = random_box::layout(&l, kind);
            if !has_random_box(kind) {
                assert_eq!(b.outer, Rect::NOTHING);
                continue;
            }
            let device = device_box::layout(&l, kind);
            let pattern = pattern_box::layout(&l, kind);
            let patch = device.patch;
            assert!(band.contains_rect(device.outer));
            assert!(band.contains_rect(pattern.outer));
            assert!(!pattern.outer.intersects(b.outer));
            assert!(!device.outer.intersects(b.outer));
            assert!(
                pattern.outer.contains_rect(pattern.octave_down)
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
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Juno
                | DeviceKind::Tx81z
                | DeviceKind::RePlayer => {}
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
                DeviceKind::Drums => unreachable!(),
            }
            if matches!(kind, DeviceKind::Sampler | DeviceKind::PolySampler) {
                let stretch = acid_app::ui::sample_stretch::stretch_cell(&l, kind);
                let quality = acid_app::ui::sample_stretch::quality_cell(&l, kind);
                assert!(
                    !stretch.intersects(b.outer) && !quality.intersects(b.outer),
                    "{kind:?} at {window:?}: STRETCH/QUALITY overlap the RANDOM box"
                );
            }
            match kind {
                DeviceKind::RePlayer => {
                    for key in [
                        acid_app::ui::replayer_panel::repitch_rect(&l, kind),
                        acid_app::ui::replayer_panel::restart_rect(&l, kind),
                    ] {
                        assert!(!key.intersects(b.outer));
                    }
                }
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Juno
                | DeviceKind::Tx81z
                | DeviceKind::Chopper => {}
                DeviceKind::Drums => unreachable!(),
            }
        }
    }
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
fn the_box_dials_write_the_focused_devices_density_and_scale() {
    let screen_rect = design_screen();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let b = random_box::layout(&layout(screen_rect), DeviceKind::Acid);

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
    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &shared,
        b.scale.center(),
        30.0,
    );
    assert_ne!(
        shared.random_scale(),
        before_scale,
        "the SCALE dial in the box turns the device"
    );
    assert!(panel.dirty);
    assert!(
        panel.scale_knob.is_none(),
        "once the hand lets go the knob rests on the device's snapped scale"
    );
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

    // Switch devices: the dials read the arriving device's own state and the scale knob starts at rest.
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
    assert!(
        panel.scale_knob.is_none(),
        "the arriving device's scale knob starts at rest"
    );

    drag(
        &ctx,
        screen_rect,
        &mut panel,
        &second,
        b.scale.center(),
        20.0,
    );
    assert_ne!(
        second.random_scale(),
        acid_app::ui::scale::Scale::Dorian,
        "the SCALE dial turns the focused device"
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
        .spares[1];
    assert_eq!(
        reset, spare,
        "CHOPPER RESET is the PATTERN box's second heading spare"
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
