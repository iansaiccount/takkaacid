//! The assembled panel: nothing overlaps anything at any size someone would actually use.
//!
//! The plan's version of the first test compared *every* rect against every other, which includes a band
//! against the cells it contains — an intersection that is the whole point of a band. This version checks
//! the pairs an overlap would be a bug in: bands against each other, cells within a row, and the knob row
//! against the step row.

use acid_app::ui::layout::{
    KNOB_BAND_HEIGHT, MIXER_STRIP_HEIGHT, layout, master_cell, mixer_areas, mixer_column_width,
    mixer_strip_cells, perform_rows, roll_area, step_cells,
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
        let bands = [
            l.top,
            l.knobs.area,
            l.perform.area,
            l.steps,
            l.switches,
            l.transport,
        ];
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
/// The performance band keeps the shared controls on its **bottom** row at the full 62 design px, and the upper
/// row takes the remaining 44 px above the 6 px gap. Both scale with the band's own design height, so 0.65× and 1.6×
/// split the same way.
#[test]
fn the_performance_band_keeps_the_shared_row_at_the_bottom() {
    let band = Rect::from_min_max(Pos2::new(16.0, 322.0), Pos2::new(964.0, 434.0));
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
        let rows = perform_rows(l.perform_top.union(l.perform.area));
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
            l.perform.area.top() > l.perform_top.top(),
            "the shared row is below the band's top row at {w}x{h}"
        );
        assert!(
            !l.perform_top.intersects(l.perform.area),
            "the band's two rows overlap at {w}x{h}"
        );
        assert!(
            l.perform_top.bottom() <= l.perform.area.top(),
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

/// The roll takes over the same five middle bands `MIX` does, at both ends of the scale clamp.
#[test]
fn roll_area_is_the_five_middle_bands() {
    for window in [
        acid_app::ui::theme::DESIGN_SIZE,
        acid_app::ui::theme::DESIGN_SIZE * 0.65,
    ] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, window));
        let roll = roll_area(&l);
        assert!((roll.left() - l.knobs.area.left()).abs() < 0.01);
        assert!((roll.right() - l.knobs.area.right()).abs() < 0.01);
        assert!((roll.top() - l.knobs.area.top()).abs() < 0.01);
        assert!((roll.bottom() - l.steps.bottom()).abs() < 0.01);
        assert!(roll.contains_rect(l.knobs.area));
        assert!(roll.contains_rect(l.perform_top));
        assert!(roll.contains_rect(l.perform.area));
        assert!(roll.contains_rect(l.steps));
        assert!(!roll.intersects(l.top));
        assert!(!roll.intersects(l.switches));
        assert!(!roll.intersects(l.transport));
        assert!(roll.width() > 0.0 && roll.height() > 0.0);
    }
}

#[test]
fn the_mixer_scales_with_the_knob_band_it_is_drawn_over() {
    // A stale `MIXER_UNIT_HEIGHT` is invisible: every mixer test derives its unit from the rect it is handed. At the design size the
    // strips must be their own design height, which is only true while the constant and the knob band agree.
    let l = layout(Rect::from_min_size(
        Pos2::ZERO,
        acid_app::ui::theme::DESIGN_SIZE,
    ));
    let areas = mixer_areas(l.knobs.area);
    assert!((l.knobs.area.height() - KNOB_BAND_HEIGHT).abs() < 0.01);
    assert!(
        (areas.strips.height() - MIXER_STRIP_HEIGHT).abs() < 0.01,
        "the mixer's strips are {} px at the design size, not {MIXER_STRIP_HEIGHT}",
        areas.strips.height()
    );
    // The console's 234 px strips, 8 px gap and 136 px effects band fill the roll area's 378 px exactly.
    assert!(
        (areas.band.bottom() - l.steps.bottom()).abs() < 0.01,
        "the mixer's band ends where the steps begin: {} vs {}",
        areas.band.bottom(),
        l.steps.bottom()
    );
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
        let areas = mixer_areas(l.knobs.area);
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
        assert!(l.perform.area.top() > l.knobs.cells[0].bottom());
    }
}

#[test]
fn the_sample_face_keys_fit_at_every_scale() {
    use acid_app::device::DeviceKind;
    use acid_app::ui::{
        chopper_panel, random_box, replayer_panel, row_repeat_random, sample_stretch,
    };

    for window in [
        Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let s = acid_app::ui::layout::scale(window);
        let factor = window.width() / theme::DESIGN_SIZE.x;

        // THE SAMPLER AND POLY-SAMPLER share the left cell of the performance band's upper row.
        let stretch = sample_stretch::stretch_cell(&l, s);
        assert!(
            l.perform_top.contains_rect(stretch),
            "sampler STRETCH fits the upper row at {factor}x: {stretch:?}"
        );
        assert!(
            !stretch.intersects(l.perform.area),
            "sampler STRETCH clears the shared row at {factor}x"
        );
        for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
            let b = random_box::layout(&l, kind);
            assert!(
                !stretch.intersects(b.repeat_random)
                    && !stretch.intersects(b.bars)
                    && !stretch.intersects(b.outer),
                "sampler STRETCH clears the RANDOM box at {factor}x"
            );
        }
        let quality = sample_stretch::quality_cell(&l, s);
        assert!(
            l.perform_top.contains_rect(quality),
            "sampler QUALITY fits the upper row at {factor}x: {quality:?}"
        );
        assert!(
            !quality.intersects(l.perform.area),
            "sampler QUALITY clears the shared row at {factor}x"
        );
        assert!(
            quality.left() >= stretch.right() && !quality.intersects(stretch),
            "sampler QUALITY sits immediately right of STRETCH at {factor}x: {quality:?} vs {stretch:?}"
        );
        for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
            let b = random_box::layout(&l, kind);
            assert!(
                !quality.intersects(b.repeat_random)
                    && !quality.intersects(b.bars)
                    && !quality.intersects(b.outer),
                "sampler QUALITY clears the RANDOM box at {factor}x"
            );
        }

        // The CHOPPER's STRETCH and QUALITY keys fit left of its right cluster without overlapping each other.
        let chopper_stretch = chopper_panel::stretch_cell(&l, s);
        let chopper_quality = chopper_panel::quality_cell(&l, s);
        let chopper_box = random_box::layout(&l, DeviceKind::Chopper);
        let chopper_repeat = chopper_box.repeat_random;
        let chopper_reset = row_repeat_random::reset_cell(&l, s);
        let chopper_bars = chopper_box.bars;
        for (label, rect) in [("STRETCH", chopper_stretch), ("QUALITY", chopper_quality)] {
            assert!(
                l.perform_top.contains_rect(rect),
                "CHOPPER {label} fits the upper row at {factor}x: {rect:?}"
            );
            assert!(
                !rect.intersects(l.perform.area),
                "CHOPPER {label} clears the shared row at {factor}x"
            );
            assert!(
                !rect.intersects(chopper_repeat)
                    && !rect.intersects(chopper_reset)
                    && !rect.intersects(chopper_bars)
                    && !rect.intersects(chopper_box.outer),
                "CHOPPER {label} clears the RANDOM box at {factor}x"
            );
        }
        assert!(
            !chopper_stretch.intersects(chopper_quality),
            "CHOPPER STRETCH and QUALITY do not overlap at {factor}x"
        );
        assert!(
            chopper_reset.right() <= chopper_box.outer.left() + 0.01,
            "CHOPPER RESET stays left of the RANDOM box at {factor}x"
        );

        // The RE-PLAYER's four upper-row keys fit left of the right cluster without overlapping each other.
        let keys = [
            ("REPITCH", replayer_panel::repitch_rect(&l, s)),
            ("RESTART", replayer_panel::restart_rect(&l, s)),
            ("STRETCH", replayer_panel::stretch_rect(&l, s)),
            ("QUALITY", replayer_panel::quality_rect(&l, s)),
        ];
        let replayer_box = random_box::layout(&l, DeviceKind::RePlayer);
        let repeat = replayer_box.repeat_random;
        let bars = replayer_box.bars;
        for (index, (label, rect)) in keys.iter().enumerate() {
            assert!(
                l.perform_top.contains_rect(*rect),
                "RE-PLAYER {label} fits the upper row at {factor}x: {rect:?}"
            );
            assert!(
                !rect.intersects(l.perform.area),
                "RE-PLAYER {label} clears the shared row at {factor}x"
            );
            assert!(
                !rect.intersects(repeat)
                    && !rect.intersects(bars)
                    && !rect.intersects(replayer_box.outer),
                "RE-PLAYER {label} clears the RANDOM box at {factor}x"
            );
            for (other_label, other) in keys.iter().skip(index + 1) {
                assert!(
                    !rect.intersects(*other),
                    "RE-PLAYER {label} and {other_label} overlap at {factor}x"
                );
            }
        }
    }
}
