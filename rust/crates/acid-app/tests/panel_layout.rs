//! The assembled panel: nothing overlaps anything at any size someone would actually use.
//!
//! The plan's version of the first test compared *every* rect against every other, which includes a band
//! against the cells it contains — an intersection that is the whole point of a band. This version checks
//! the pairs an overlap would be a bug in: bands against each other, cells within a row, and the knob row
//! against the step row.

use acid_app::ui::layout::{
    KNOB_BAND_HEIGHT, MIXER_STRIP_HEIGHT, box_columns, drum_boxes, knob_rows, layout, master_cell,
    mixer_areas, mixer_column_width, mixer_strip_cells, perform_rows, roll_area, roll_preview_band,
    step_cells, timeline_area,
};
use acid_app::ui::theme;
use egui::{Pos2, Rect};

#[test]
fn the_panel_never_overlaps_itself_at_any_reasonable_size() {
    for (w, h) in [
        (700.0, 400.0),
        (980.0, 560.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
    ] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h)));

        // Bands must stack without touching each other.
        let bands = [l.top, l.knobs.area, l.perform, l.steps, l.actions];
        for (i, a) in bands.iter().enumerate() {
            for b in bands.iter().skip(i + 1) {
                assert!(!a.intersects(*b), "bands {} overlap at {w}x{h}", i);
            }
        }

        // Cells inside a row must not overlap their neighbours.
        for (i, a) in l.knobs.cells.iter().enumerate() {
            for b in l.knobs.cells.iter().skip(i + 1) {
                assert!(!a.intersects(*b), "knob cells overlap at {w}x{h}");
            }
            assert!(
                l.knobs.area.contains_rect(*a),
                "knob cell escapes its row at {w}x{h}"
            );
        }
        let keys = step_cells(l.steps, acid_core::pattern::Grid::Sixteenth.steps_per_bar());
        for (i, a) in keys.iter().enumerate() {
            for b in keys.iter().skip(i + 1) {
                assert!(!a.intersects(*b), "step keys overlap at {w}x{h}");
            }
            assert!(
                l.steps.contains_rect(*a),
                "step key escapes its row at {w}x{h}"
            );
        }

        // The two dense rows must never reach into each other.
        for knob in &l.knobs.cells {
            for key in &keys {
                assert!(
                    !knob.intersects(*key),
                    "a knob cell reaches into the step row at {w}x{h}"
                );
            }
        }
    }
}
#[test]
fn timeline_area_covers_the_knob_step_and_performance_bands() {
    for (w, h) in [
        (700.0, 400.0),
        (980.0, 670.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
    ] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h)));
        let scale = l.panel.height() / acid_app::ui::theme::DESIGN_SIZE.y;
        let a = timeline_area(&l);
        assert!((a.top() - l.knobs.area.top()).abs() < 0.01);
        assert!((a.bottom() - drum_boxes(&l).bottom()).abs() < 0.01);
        assert!((l.actions.top() - a.bottom() - 6.0 * scale).abs() < 0.05);
        assert!((a.left() - l.knobs.area.left()).abs() < 0.01);
        assert!((a.right() - l.knobs.area.right()).abs() < 0.01);
        assert!(!a.intersects(l.actions));
    }
}

/// The bottom action band is 32 design px tall, ends at 649 and clears the frame and corner screws at every scale and
/// at the smallest window the panel draws.
#[test]
fn the_action_band_ends_at_649_clear_of_the_frame_and_screws() {
    use acid_app::ui::layout::{ACTION_BAND_HEIGHT, PanelLayout};
    fn check(l: &PanelLayout, window: Rect, label: &str) {
        let scale = l.panel.height() / theme::DESIGN_SIZE.y;
        let [_, inner] = acid_app::ui::panel::frame_lines(l.panel);
        assert!(
            inner.contains_rect(l.actions),
            "{label}: actions band bleeds past the frame"
        );
        assert!(
            (l.actions.height() - ACTION_BAND_HEIGHT * scale).abs() < 0.05,
            "{label}: actions height {}",
            l.actions.height()
        );
        assert!(
            ((l.actions.bottom() - l.panel.top()) / scale - 649.0).abs() < 0.5,
            "{label}: actions end at {}",
            (l.actions.bottom() - l.panel.top()) / scale
        );
        assert!(
            (l.actions.left() - l.panel.left() - 16.0 * scale).abs() < 0.5
                && (l.actions.right() - l.panel.right() + 16.0 * scale).abs() < 0.5,
            "{label}: actions are not the full content width"
        );
        let radius = theme::SCREW_RADIUS * (l.panel.width() / theme::DESIGN_SIZE.x);
        for pos in acid_app::ui::panel::screw_positions(l.panel) {
            let screw = Rect::from_center_size(pos, egui::vec2(radius * 2.0, radius * 2.0));
            assert!(
                !l.actions.intersects(screw),
                "{label}: actions band overlaps a corner screw"
            );
        }
        assert!(
            !l.actions.intersects(l.steps),
            "{label}: actions overlap steps"
        );
        assert!(
            window.contains_rect(l.actions),
            "{label}: actions escape window"
        );
    }
    check(
        &layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0))),
        Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0)),
        "700x400",
    );
    for scale in [0.65, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
        check(&layout(window), window, &format!("{scale}x"));
    }
}

/// The performance band keeps the shared controls on its **bottom** row at the full 62 design px, and the upper
/// row takes the remaining 44 px above the 6 px gap. Both scale with the band's own design height, so 0.65× and 1.6×
/// split the same way.
#[test]
fn the_performance_band_keeps_the_shared_row_at_the_bottom() {
    let band = Rect::from_min_max(Pos2::new(16.0, 499.0), Pos2::new(964.0, 611.0));
    let rows = perform_rows(band);
    assert!(band.contains_rect(rows.top) && band.contains_rect(rows.shared));
    assert!(!rows.top.intersects(rows.shared), "the two rows overlap");
    assert!(
        (rows.top.top() - band.top()).abs() < 0.01
            && (rows.shared.bottom() - band.bottom()).abs() < 0.01,
        "the rows must reach the band's own edges: {:?} / {:?} in {band:?}",
        rows.top,
        rows.shared
    );
    assert!(
        (rows.shared.height() - 62.0).abs() < 0.01,
        "the shared row keeps its 62 design px: {}",
        rows.shared.height()
    );
    assert!(
        (rows.top.height() - 44.0).abs() < 0.01,
        "the upper row is 44 design px: {}",
        rows.top.height()
    );
    assert!(
        (rows.shared.top() - rows.top.bottom() - theme::GAP).abs() < 0.01,
        "the rows are one gap apart"
    );

    for scale in [0.65, 1.6] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale));
        let rows = perform_rows(l.perform_top.union(l.perform));
        assert!(
            (rows.shared.height() - 62.0 * scale).abs() < 0.05,
            "the shared row scales at {scale}x: {}",
            rows.shared.height()
        );
        assert!(
            (rows.top.height() - 44.0 * scale).abs() < 0.05,
            "the upper row scales at {scale}x: {}",
            rows.top.height()
        );
        assert!(
            (rows.shared.top() - rows.top.bottom() - theme::GAP * scale).abs() < 0.05,
            "the gap scales at {scale}x"
        );
    }
}

#[test]
fn the_layout_gives_the_shared_row_the_bottom_of_the_band() {
    for (w, h) in [(700.0, 400.0), (980.0, 670.0), (1920.0, 1080.0)] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h)));
        assert!(
            l.perform.top() > l.perform_top.top(),
            "the shared row is below the band's top row at {w}x{h}"
        );
        assert!(
            !l.perform_top.intersects(l.perform),
            "the band's two rows overlap at {w}x{h}"
        );
        assert!(
            l.perform_top.bottom() <= l.perform.top(),
            "the top row reaches into the shared row at {w}x{h}"
        );
    }
}

#[test]
fn knob_hit_targets_stay_usable_at_the_smallest_size() {
    let l = layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0)));
    assert!(
        l.knobs
            .cells
            .iter()
            .all(|r| r.width() >= 40.0 && r.height() >= 40.0)
    );
}

/// The roll face's mini preview fills the band from ten design px below the knob band to ten design px above the three
/// boxes, at the full content width and every scale, while the monophonic step keyboard keeps the shorter step band.
#[test]
fn the_roll_preview_band_fills_the_space_above_the_boxes_with_equal_gaps() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let factor = l.panel.height() / theme::DESIGN_SIZE.y;
        let preview = roll_preview_band(&l);
        let top = |rect: Rect| (rect.top() - l.panel.top()) / factor;
        let bottom = |rect: Rect| (rect.bottom() - l.panel.top()) / factor;
        assert!((preview.left() - l.knobs.area.left()).abs() < 0.01);
        assert!((preview.right() - l.knobs.area.right()).abs() < 0.01);
        assert!(
            (top(preview) - 325.0).abs() < 0.5,
            "preview top at {factor}x"
        );
        assert!(
            (bottom(preview) - 489.0).abs() < 0.5,
            "preview bottom at {factor}x"
        );
        assert!((preview.height() - 164.0 * factor).abs() < 0.05);
        let top_gap = (preview.top() - l.knobs.area.bottom()) / factor;
        let bottom_gap = (drum_boxes(&l).top() - preview.bottom()) / factor;
        assert!(
            (top_gap - 10.0).abs() < 0.05,
            "preview top gap at {factor}x"
        );
        assert!(
            (bottom_gap - 10.0).abs() < 0.05,
            "preview bottom gap at {factor}x"
        );
        assert!(
            (top_gap - bottom_gap).abs() < 0.05,
            "preview gaps differ at {factor}x: {top_gap} vs {bottom_gap}"
        );
        assert!(preview.contains_rect(l.steps));
        assert!((l.steps.height() - 80.0 * factor).abs() < 0.05);
        assert!(!preview.intersects(drum_boxes(&l)));
        assert!(!preview.intersects(l.actions));
    }
}

/// The roll takes over the knob and step bands at both ends of the scale clamp, stopping above the three boxes so
/// they stay visible and interactive while the roll editor is open.
#[test]
fn roll_area_is_the_knob_and_step_bands_above_the_boxes() {
    for (factor, window) in [
        (1.0, acid_app::ui::theme::DESIGN_SIZE),
        (0.65, acid_app::ui::theme::DESIGN_SIZE * 0.65),
    ] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, window));
        let roll = roll_area(&l);
        let top = |rect: Rect| (rect.top() - l.panel.top()) / factor;
        let bottom = |rect: Rect| (rect.bottom() - l.panel.top()) / factor;
        assert!((roll.left() - l.knobs.area.left()).abs() < 0.01);
        assert!((roll.right() - l.knobs.area.right()).abs() < 0.01);
        assert!((roll.top() - l.knobs.area.top()).abs() < 0.01);
        assert!((roll.bottom() - l.steps.bottom()).abs() < 0.01);
        assert!((top(roll) - 151.0).abs() < 0.05, "roll top at {factor}x");
        assert!(
            (bottom(roll) - 489.0).abs() < 0.05,
            "roll bottom at {factor}x"
        );
        assert!(roll.contains_rect(l.knobs.area));
        assert!(roll.contains_rect(l.steps));
        assert!(!roll.intersects(drum_boxes(&l)));
        assert!(!roll.intersects(l.perform_top));
        assert!(!roll.intersects(l.perform));
        assert!(!roll.intersects(l.top));
        assert!(!roll.intersects(l.actions));
        assert!(roll.width() > 0.0 && roll.height() > 0.0);
    }
}

#[test]
fn the_mixer_scales_with_the_knob_band_it_is_drawn_over() {
    // A stale `MIXER_UNIT_HEIGHT` is invisible: every mixer test derives its unit from the rect it is handed. The strips start at
    // the knob band's top and end 4 design px above the band; the band ends 4 design px above the action row. The strip height is
    // derived from the bands and the two gaps, so the design constant and the layout cannot disagree.
    for factor in [0.65, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, acid_app::ui::theme::DESIGN_SIZE * factor);
        let l = layout(window);
        let areas = mixer_areas(&l);
        let near = |value: f32, expected: f32| (value - expected).abs() < 0.1;
        let top = |rect: Rect| (rect.top() - l.panel.top()) / factor;
        let bottom = |rect: Rect| (rect.bottom() - l.panel.top()) / factor;
        assert!(near(l.knobs.area.height() / factor, KNOB_BAND_HEIGHT));
        assert!(
            near(areas.strips.height() / factor, MIXER_STRIP_HEIGHT),
            "the mixer's strips are {} design px at {factor}x, not {MIXER_STRIP_HEIGHT}",
            areas.strips.height() / factor
        );
        assert!(near(MIXER_STRIP_HEIGHT, 322.0));
        assert!(near(top(areas.strips), 151.0), "strips top at {factor}x");
        assert!(
            near(bottom(areas.strips), 473.0),
            "strips bottom at {factor}x"
        );
        assert!(near(top(areas.band), 477.0), "band top at {factor}x");
        assert!(near(bottom(areas.band), 613.0), "band bottom at {factor}x");
        assert!(
            near((areas.band.top() - areas.strips.bottom()) / factor, 4.0),
            "the band sits 4 design px below the strips at {factor}x"
        );
        assert!(
            near((l.actions.top() - areas.band.bottom()) / factor, 4.0),
            "the band ends 4 design px above the action row at {factor}x"
        );
        assert!(near(areas.band.width(), l.knobs.area.width()));
        assert!(near(areas.band.left(), l.knobs.area.left()));
        let card = areas.card_panel();
        assert!(near(card.top(), areas.strips.top()));
        assert!(near(card.bottom(), areas.band.bottom()));
        assert!(near(card.left(), areas.strips.left()));
        assert!(near(card.right(), areas.strips.right()));
    }
}

/// The console is `MAX_DEVICES + 1` columns — one per channel plus the master — with `MAX_DEVICES` gaps between them, and the
/// column width is derived from that formula rather than kept as a constant beside it.
#[test]
fn the_mixer_columns_are_derived_from_max_devices() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let areas = mixer_areas(&l);
        assert!(
            areas.band.top() > areas.strips.bottom(),
            "the effects band stays below the strips"
        );
        let unit = areas.strips.height() / MIXER_STRIP_HEIGHT;
        let max = acid_app::device::MAX_DEVICES;
        let design_width = areas.strips.width() / unit;
        let expected = (design_width - max as f32 * theme::GAP) / (max + 1) as f32;
        let column = mixer_column_width(areas.strips);
        assert!(
            (column - expected * unit).abs() < 0.01,
            "column width {} is not the derived {} design px",
            column / unit,
            expected
        );
        let cells = mixer_strip_cells(areas.strips, max);
        assert_eq!(cells.len(), max, "one column per device");
        assert!((cells[0].left() - areas.strips.left()).abs() < 0.01);
        for pair in cells.windows(2) {
            assert!(
                (pair[1].left() - pair[0].right() - theme::GAP * unit).abs() < 0.01,
                "columns are one gap apart: {pair:?}"
            );
        }
        let master = master_cell(areas.strips);
        assert!(
            (master.left() - cells[max - 1].right() - theme::GAP * unit).abs() < 0.01,
            "the master is one gap right of the last channel"
        );
        assert!((master.width() - column).abs() < 0.01);
        assert!(
            (master.right() - areas.strips.right()).abs() < 0.01,
            "the master is pinned to the right wall"
        );
    }
}

#[test]
fn the_knob_band_splits_into_tone_and_amp_rows_at_every_scale() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 340.0)),
        Rect::from_min_size(Pos2::ZERO, acid_app::ui::theme::DESIGN_SIZE),
        Rect::from_min_size(Pos2::ZERO, egui::vec2(1600.0, 1040.0)),
    ] {
        let l = layout(window);
        let s = acid_app::ui::layout::scale(window);
        let rows = acid_app::ui::layout::knob_rows(l.knobs.area);
        assert!(l.knobs.area.contains_rect(rows.tone.area));
        assert!(l.knobs.area.contains_rect(rows.env.area));
        assert!(!rows.tone.area.intersects(rows.env.area));
        assert_eq!(rows.tone.cells.len(), 7);
        assert_eq!(
            rows.env.cells.len(),
            acid_app::amp_env::AmpEnvControl::ALL.len()
        );
        for cell in &rows.tone.cells {
            assert!(rows.tone.area.contains_rect(*cell));
            let face = acid_app::ui::knob::tone_face_in(*cell, l.knobs.area.height(), s);
            assert!(cell.contains_rect(face.rect));
        }
        let box_rects = acid_app::ui::boxed::rects(rows.env.area);
        for cell in &rows.env.cells {
            assert!(rows.env.area.contains_rect(*cell));
            assert!(cell.width() > 0.0 && cell.height() > 0.0);
        }
        assert_eq!(rows.env.cells[3], box_rects.right);
    }
}

/// The acid's seven tone cells are the shared top tone row the other faces draw in, while `knobs.area` stays the full
/// knob band and the shared performance row remains beneath the moved row.
#[test]
fn the_acid_tone_row_sits_in_the_shared_top_row_at_every_scale() {
    for scale in [0.65, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
        let l = layout(window);
        let rows = acid_app::ui::layout::knob_rows(l.knobs.area);
        assert_eq!(
            l.knobs.cells, rows.tone.cells,
            "the acid cells are the shared tone row at {scale}x"
        );
        assert_eq!(l.knobs.cells.len(), acid_app::ui::layout::KNOB_COUNT);
        assert!(
            (l.knobs.area.height() - KNOB_BAND_HEIGHT * scale).abs() < 0.05,
            "knobs.area is still the whole knob band at {scale}x: {}",
            l.knobs.area.height()
        );
        assert!(l.knobs.area.contains_rect(rows.tone.area));
        assert!(l.knobs.area.contains_rect(rows.env.area));
        assert!(rows.tone.area.bottom() < rows.env.area.top());
        for cell in &l.knobs.cells {
            assert!(
                (cell.top() - l.knobs.area.top()).abs() < 0.01,
                "the tone cells start at the top of the knob band at {scale}x"
            );
            assert!(cell.bottom() <= rows.tone.area.bottom() + 0.01);
            assert!(
                cell.bottom() <= l.perform_top.top(),
                "the acid performance row stays below the tone row at {scale}x"
            );
        }
        assert!(l.perform.top() > l.knobs.cells[0].bottom());
    }
}

#[test]
fn the_sample_face_keys_fit_at_every_scale() {
    use acid_app::device::DeviceKind;
    use acid_app::ui::{
        chopper_panel, device_box, pattern_box, random_box, replayer_panel, sample_stretch,
        section_box,
    };

    for window in [
        Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let factor = window.width() / theme::DESIGN_SIZE.x;
        let band = l.perform_top.union(l.perform);

        // THE SAMPLER AND POLY-SAMPLER keep `STRETCH` and `QUALITY` in the DEVICE box's two bottom-row key cells.
        for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
            let device = device_box::layout(&l);
            let cells = device_box::key_cells(&device, 2);
            let stretch = sample_stretch::stretch_cell(&l);
            let quality = sample_stretch::quality_cell(&l);
            assert_eq!(stretch, cells[0], "{kind:?} at {factor}x");
            assert_eq!(quality, cells[1], "{kind:?} at {factor}x");
            assert!(
                device.outer.contains_rect(stretch) && device.outer.contains_rect(quality),
                "{kind:?} at {factor}x: a key escapes the DEVICE box"
            );
            assert!(
                !stretch.intersects(quality)
                    && quality.left() >= stretch.right()
                    && device.main_bottom.contains_rect(stretch)
                    && device.main_bottom.contains_rect(quality),
                "{kind:?} at {factor}x: STRETCH/QUALITY overlap or escape the DEVICE bottom row"
            );
            let pattern = pattern_box::layout(&l, kind);
            let random = random_box::layout(&l, kind);
            assert!(
                band.contains_rect(device.outer)
                    && !device.outer.intersects(pattern.outer)
                    && !device.outer.intersects(random.outer),
                "{kind:?} at {factor}x: the DEVICE box escapes or overlaps a neighbour"
            );
        }

        // The CHOPPER's STRETCH and QUALITY share the same two key cells; RESET is the PATTERN box's third spare.
        let kind = DeviceKind::Chopper;
        let device = device_box::layout(&l);
        let cells = device_box::key_cells(&device, 2);
        let chopper_stretch = chopper_panel::stretch_cell(&l);
        let chopper_quality = chopper_panel::quality_cell(&l);
        assert_eq!(chopper_stretch, cells[0], "CHOPPER at {factor}x");
        assert_eq!(chopper_quality, cells[1], "CHOPPER at {factor}x");
        let chopper_reset = chopper_panel::reset_cell(&l, kind);
        let spare = section_box::section(&l, section_box::Column::Pattern).spares[2];
        assert_eq!(chopper_reset, spare);
        let pattern = pattern_box::layout(&l, kind);
        let random = random_box::layout(&l, kind);
        assert!(
            pattern.outer.contains_rect(chopper_reset)
                && !chopper_reset.intersects(device.outer)
                && !chopper_reset.intersects(random.outer)
                && band.contains_rect(chopper_reset),
            "CHOPPER RESET at {factor}x: escapes the PATTERN box or overlaps a neighbour"
        );

        // The RE-PLAYER's four keys fill the DEVICE box's `key_cells(4)` in order.
        let kind = DeviceKind::RePlayer;
        let device = device_box::layout(&l);
        let cells = device_box::key_cells(&device, 4);
        let keys = [
            ("REPITCH", replayer_panel::repitch_rect(&l)),
            ("RESTART", replayer_panel::restart_rect(&l)),
            ("STRETCH", replayer_panel::stretch_rect(&l)),
            ("QUALITY", replayer_panel::quality_rect(&l)),
        ];
        for (index, (label, rect)) in keys.iter().enumerate() {
            assert_eq!(*rect, cells[index], "RE-PLAYER {label} at {factor}x");
            assert!(
                device.outer.contains_rect(*rect),
                "RE-PLAYER {label} escapes the DEVICE box at {factor}x: {rect:?}"
            );
            assert!(
                device.main_bottom.contains_rect(*rect),
                "RE-PLAYER {label} escapes the DEVICE bottom row at {factor}x: {rect:?}"
            );
            for (other_label, other) in keys.iter().skip(index + 1) {
                assert!(
                    !rect.intersects(*other),
                    "RE-PLAYER {label} and {other_label} overlap at {factor}x"
                );
            }
        }
        assert!(!device.outer.intersects(pattern_box::layout(&l, kind).outer));
        assert!(!device.outer.intersects(random_box::layout(&l, kind).outer));
    }
}

/// The three-box band every face shares: 112 design px tall at `499..611`, the gap above the 32 px action row, over
/// the same three columns as the knob band, ten design px under the step band, and clear of the frame and corner screws
/// at every scale and at the smallest window.
#[test]
fn the_boxes_band_sits_above_the_action_row_and_clears_the_frame() {
    fn check(l: &acid_app::ui::layout::PanelLayout, label: &str) {
        let scale = l.panel.height() / theme::DESIGN_SIZE.y;
        let band = drum_boxes(l);
        assert!(
            (band.height() - 112.0 * scale).abs() < 0.05,
            "{label}: drum boxes height {}",
            band.height()
        );
        assert_eq!(
            band,
            l.perform_top.union(l.perform),
            "{label}: the boxes band is the performance band"
        );
        assert!(
            (band.top() - l.steps.bottom() - 10.0 * scale).abs() < 0.05,
            "{label}: the step band ends 10 design px above the boxes: {} vs {} (scale {scale})",
            l.steps.bottom(),
            band.top()
        );
        assert!(
            ((band.top() - l.panel.top()) / scale - 499.0).abs() < 0.5,
            "{label}: drum boxes top {}",
            (band.top() - l.panel.top()) / scale
        );
        assert!(
            ((band.bottom() - l.panel.top()) / scale - 611.0).abs() < 0.5,
            "{label}: drum boxes bottom {}",
            (band.bottom() - l.panel.top()) / scale
        );
        assert!(
            (l.actions.top() - band.bottom() - theme::GAP * scale).abs() < 0.05,
            "{label}: the drum boxes sit one gap above the action row"
        );
        assert!((band.left() - l.actions.left()).abs() < 0.01);
        assert!((band.right() - l.actions.right()).abs() < 0.01);
        assert!(!band.intersects(l.actions));
        let [_, inner] = acid_app::ui::panel::frame_lines(l.panel);
        assert!(
            inner.contains_rect(band),
            "{label}: drum boxes bleed past the frame"
        );
        let radius = theme::SCREW_RADIUS * (l.panel.width() / theme::DESIGN_SIZE.x);
        for pos in acid_app::ui::panel::screw_positions(l.panel) {
            let screw = Rect::from_center_size(pos, egui::vec2(radius * 2.0, radius * 2.0));
            assert!(
                !band.intersects(screw),
                "{label}: drum boxes overlap a corner screw"
            );
        }
        let rows = knob_rows(l.knobs.area);
        let columns = box_columns(band);
        for (column, knob_box) in
            columns
                .into_iter()
                .zip([rows.env.area, rows.lfo[0].area, rows.lfo[1].area])
        {
            assert!(
                (column.left() - knob_box.left()).abs() < 0.05
                    && (column.width() - knob_box.width()).abs() < 0.05,
                "{label}: a drum box column does not align with its knob-band box"
            );
        }
    }
    check(
        &layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0))),
        "700x400",
    );
    for scale in [0.65, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
        check(&layout(window), &format!("{scale}x"));
    }
}
