//! The sampler's face, driven through `draw_panel`: its six dials and `ZONE`, the two LFOs' row, the patch heading and the
//! card behind it.
//!
//! Every position comes from the panel's own geometry (`ui::layout` and `ui::sampler_panel`), never from a number written here:
//! a row that moves must move these tests with it rather than fail them for the wrong reason.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::midi::performance::PerformanceTarget;
use acid_app::normalise::Normalise;
use acid_app::patch_library;
use acid_app::sample_stretch_control;
use acid_app::sampler_banks;
use acid_app::sampler_patches;
use acid_app::state::{AudioStatus, SharedState};
use acid_app::ui::device_box;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::patch_card;
use acid_app::ui::pattern_box;
use acid_app::ui::random_box;
use acid_app::ui::sample_browser;
use acid_app::ui::sample_stretch;
use acid_app::ui::sampler_panel::{self, LfoControl, dials};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, SampleDoor, panel, theme};
use acid_app::wav;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::pattern::{Pattern, Step};
use acid_core::pitch::Pitch;
use acid_core::sampler::{Loop, Region, Tone};
use eframe::egui::{Context, Event, FullOutput, Key, Modifiers, Pos2, vec2};

mod common;
use common::*;

/// A panel showing one sampler, and the state that machine reads.
///
/// The strip's cell is what decides which face draws (`PanelState::showing_kind`), and the shared state's kind is what the
/// engine builds — a sampler on the panel and a 303 behind it is a bug this helper cannot express.
fn a_sampler() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "SAMPLER 1".to_string(),
        kind: DeviceKind::Sampler,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    panel.selected = 0;
    (panel, shared)
}

/// One frame, its paint dropped.
fn run(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
}

#[test]
fn the_six_sampler_dials_write_their_atomics() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let l = layout(screen());

    // One dial per catalogue entry that is a dial, in the face's own order — six of the acid's seven, without the switch.
    let tone_cells = sampler_panel::tone_cells(&l);
    let cells: Vec<_> = dials()
        .enumerate()
        .map(|(slot, knob)| {
            assert_eq!(knob.kind(), acid_app::knobs::Kind::Dial);
            (knob, tone_cells[slot])
        })
        .collect();
    assert_eq!(cells.len(), 6, "the sampler has six tone dials");

    for (knob, cell) in cells {
        let before = knob.read(&shared);
        wheel_at(&ctx, &mut panel, &shared, cell.center(), 100.0);
        let after = knob.read(&shared);
        assert!(
            (after - before).abs() > 0.05,
            "{knob:?} did not move: {before} -> {after}"
        );
    }
}

#[test]
fn the_lfo_row_writes_shape_and_destination() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let band = layout(screen()).knobs.area;
    let dest = sampler_panel::lfo_cell(band, 0, LfoControl::Dest);
    let shape = sampler_panel::lfo_cell(band, 1, LfoControl::Shape);

    // A click takes the next destination in the catalogue, and the catalogue is the only list of them.
    let first = shared.lfo(0).dest;
    click(&ctx, &mut panel, &shared, dest.center());
    let second = shared.lfo(0).dest;
    assert_eq!(
        second,
        Dest::ALL[(first.index() + 1) % Dest::ALL.len()],
        "the DEST key walks the destination catalogue"
    );
    click(&ctx, &mut panel, &shared, dest.center());
    assert_eq!(
        shared.lfo(0).dest,
        Dest::ALL[(second.index() + 1) % Dest::ALL.len()],
        "and again on the next click"
    );

    // The second LFO's SHAPE key is the same rule on the shape catalogue.
    let before = shared.lfo(1).shape;
    click(&ctx, &mut panel, &shared, shape.center());
    assert_eq!(
        shared.lfo(1).shape,
        Shape::ALL[(before.index() + 1) % Shape::ALL.len()],
        "the SHAPE key walks the shape catalogue"
    );
    assert_eq!(
        shared.lfo(0).shape,
        Setting::default().shape,
        "and it moved only its own LFO"
    );
}

#[test]
fn the_lfo_row_puts_shape_and_dest_left_dials_in_the_middle_and_on_right() {
    let band = layout(screen()).knobs.area;
    let rows = acid_app::ui::layout::knob_rows(band);
    for lfo in 0..acid_core::sampler::LFOS {
        let box_rects = acid_app::ui::boxed::rects(rows.lfo[lfo].area);
        let rect = |which| sampler_panel::lfo_cell(band, lfo, which);
        let rate = rect(LfoControl::Rate);
        let depth = rect(LfoControl::Depth);
        let retrig = rect(LfoControl::Retrig);
        let shape = rect(LfoControl::Shape);
        let dest = rect(LfoControl::Dest);
        let on = rect(LfoControl::On);
        assert_eq!(
            shape, box_rects.extras[0],
            "LFO {lfo}: shape in the heading's first extra"
        );
        assert_eq!(
            dest, box_rects.extras[1],
            "LFO {lfo}: dest in the heading's second extra"
        );
        assert_eq!(on, box_rects.key, "LFO {lfo}: on/off in the right-hand key");
        assert!(
            shape.center().x < dest.center().x,
            "LFO {lfo}: shape left of dest"
        );
        assert!(
            dest.right() < rate.left(),
            "LFO {lfo}: keys left of the dials"
        );
        assert!(
            rate.center().x < depth.center().x,
            "LFO {lfo}: rate left of depth"
        );
        assert!(
            depth.center().x < retrig.center().x,
            "LFO {lfo}: depth left of retrig"
        );
        assert!(
            retrig.right() < on.left(),
            "LFO {lfo}: dials left of the ON key"
        );
        assert!(
            shape != box_rects.keys[0] && dest != box_rects.keys[1],
            "LFO {lfo}: the keys no longer use the stacked right column"
        );
    }
}

#[test]
fn the_lfo_row_writes_retrigger_detent_and_off() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        painted_text(&painted)
            .iter()
            .any(|text| text == "RETRIG OFF"),
        "the fresh dial reads OFF: {:?}",
        painted_text(&painted)
    );
    assert!(LfoControl::Retrig.is_dial());
    assert_eq!(LfoControl::Retrig.label(), "RETRIG");
    assert_eq!(LfoControl::Retrig.tip().tip().title, "RETRIG");

    let band = layout(screen()).knobs.area;
    let retrig0 = sampler_panel::lfo_cell(band, 0, LfoControl::Retrig);
    let retrig1 = sampler_panel::lfo_cell(band, 1, LfoControl::Retrig);
    assert_eq!(shared.lfo(0).retrigger, 0);
    assert_eq!(shared.lfo(1).retrigger, 0);

    let from = retrig0.center();
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(from)],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(from, Modifiers::default())],
    ));
    for step in 1..=3 {
        drop(run_frame(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            vec![Event::PointerMoved(Pos2::new(
                from.x,
                from.y - 30.0 * step as f32,
            ))],
        ));
    }
    let end = Pos2::new(from.x, from.y - 90.0);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(end)],
    ));
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let lifted = shared.lfo(0).retrigger;
    assert_eq!(lifted, 32, "half the travel snaps to detent 32");
    assert_eq!(shared.lfo(1).retrigger, 0, "the second LFO is unchanged");
    assert_eq!(
        panel.lfo_retrig_knob[0],
        acid_core::lfo::retrigger_position(lifted),
        "release snaps the dial's scratch position to the lifted detent"
    );
    assert!(
        painted_text(&frame)
            .iter()
            .any(|text| text == &format!("RETRIG {lifted}")),
        "the caption prints the step count: {:?}",
        painted_text(&frame)
    );

    wheel_at(&ctx, &mut panel, &shared, retrig1.center(), 100.0);
    let second = shared.lfo(1).retrigger;
    assert!(
        (1..=acid_core::lfo::RETRIGGER_MAX).contains(&second),
        "the second LFO's dial moves to a whole step count: {second}"
    );
    assert_eq!(
        shared.lfo(0).retrigger,
        lifted,
        "and leaves the first LFO alone"
    );

    wheel_at(&ctx, &mut panel, &shared, retrig0.center(), -10_000.0);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(shared.lfo(0).retrigger, 0, "the wheel to the bottom is OFF");
    assert!(
        painted_text(&frame).iter().any(|text| text == "RETRIG OFF"),
        "and the caption says OFF again: {:?}",
        painted_text(&frame)
    );
}

#[test]
fn hiding_the_lfo_row_spends_an_ongoing_retrigger_drag() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let retrig0 =
        sampler_panel::lfo_cell(layout(screen()).knobs.area, 0, LfoControl::Retrig).center();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(retrig0)],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![press(retrig0, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(Pos2::new(retrig0.x, retrig0.y - 60.0))],
    );
    assert_eq!(panel.lfo_retrig_dragging, Some(0), "the drag is in flight");
    panel.mixer = true;
    run(&ctx, &mut panel, &shared);
    assert_eq!(
        panel.lfo_retrig_dragging, None,
        "hiding the LFO row forgets the drag in progress"
    );
}

#[test]
fn double_click_centres_the_retrigger_dial() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let retrig0 =
        sampler_panel::lfo_cell(layout(screen()).knobs.area, 0, LfoControl::Retrig).center();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(retrig0)],
    );
    double_click_at(&ctx, &mut panel, &shared, retrig0, Modifiers::default());
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        shared.lfo(0).retrigger,
        acid_core::lfo::RETRIGGER_MAX / 2,
        "double-click puts the detent dial at half travel, step 32"
    );
    assert!(
        painted_text(&frame).iter().any(|text| text == "RETRIG 32"),
        "and the caption prints it: {:?}",
        painted_text(&frame)
    );
}

#[test]
fn the_retrigger_caption_fits_its_cell_at_the_smallest_window() {
    let window =
        eframe::egui::Rect::from_min_size(Pos2::ZERO, acid_app::ui::theme::DESIGN_SIZE * 0.65);
    let l = layout(window);
    let retrig = sampler_panel::lfo_cell(l.knobs.area, 0, LfoControl::Retrig);
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    let (rect, text) = painted_text_rects(&frame)
        .into_iter()
        .find(|(_, text)| text.contains("RETRIG"))
        .expect("the retrigger caption is painted at 0.65x");
    assert!(
        retrig.expand(1.0).contains_rect(rect),
        "the caption {text:?} at {rect:?} fits its cell {retrig:?}"
    );
}

#[test]
fn the_dest_key_walks_eight_on_lfo_one_and_seven_on_lfo_two() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let band = layout(screen()).knobs.area;
    for (lfo, expected) in [(0usize, 8usize), (1usize, 7usize)] {
        let cell = sampler_panel::lfo_cell(band, lfo, LfoControl::Dest);
        let before = shared.lfo(lfo).dest;
        assert_eq!(
            before.index(),
            Dest::ALL[0].index(),
            "a fresh LFO starts on the catalogue's home"
        );
        let mut visited = vec![before.index()];
        for _ in 0..expected {
            let current = shared.lfo(lfo).dest;
            click(&ctx, &mut panel, &shared, cell.center());
            let now = shared.lfo(lfo).dest;
            assert_eq!(
                now.index(),
                Dest::next_on(lfo, current).index(),
                "LFO {lfo} walks the destination catalogue allowed on it"
            );
            if lfo == 1 {
                assert!(
                    !matches!(now, Dest::Lfo2Rate),
                    "LFO 2 never cycles onto LFO 2"
                );
            }
            let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
            assert!(
                painted_text(&frame).iter().any(|text| text == now.name()),
                "the key paints {:?}: {:?}",
                now.name(),
                painted_text(&frame)
            );
            visited.push(now.index());
        }
        assert_eq!(
            shared.lfo(lfo).dest.index(),
            Dest::Pitch.index(),
            "a full cycle returns to the catalogue's home"
        );
        visited.sort_unstable();
        visited.dedup();
        assert_eq!(
            visited.len(),
            expected,
            "LFO {lfo} visited every allowed destination once"
        );
    }
}

#[test]
fn every_destination_caption_fits_its_cell_at_the_smallest_window() {
    let window =
        eframe::egui::Rect::from_min_size(Pos2::ZERO, acid_app::ui::theme::DESIGN_SIZE * 0.65);
    let l = layout(window);
    let lfo_box = acid_app::ui::layout::knob_rows(l.knobs.area).lfo[0].area;
    let cell = sampler_panel::lfo_cell(l.knobs.area, 0, LfoControl::Dest);
    for dest in Dest::ALL {
        let (mut panel, shared) = a_sampler();
        shared.set_lfo(
            0,
            Setting {
                dest,
                depth: 1.0,
                ..Setting::default()
            },
        );
        let other = if matches!(dest, Dest::Pan) {
            Dest::Amp
        } else {
            Dest::Pan
        };
        shared.set_lfo(
            1,
            Setting {
                dest: other,
                ..Setting::default()
            },
        );
        let ctx = Context::default();
        let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let mut found = false;
        for (rect, text) in painted_text_rects(&frame) {
            if text == dest.name() && lfo_box.contains_rect(rect) {
                found = true;
                assert!(
                    cell.expand(1.0).contains_rect(rect),
                    "caption {text:?} at {rect:?} overflows its cell {cell:?} at 0.65x"
                );
            }
        }
        assert!(found, "the caption {:?} was not painted", dest.name());
    }
}

#[test]
fn a_loaded_lfo_two_with_lfo_two_rate_falls_back_to_pitch() {
    let (mut panel, shared) = a_sampler();
    shared.set_lfo(
        0,
        Setting {
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            ..Setting::default()
        },
    );
    shared.set_lfo(
        1,
        Setting {
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            ..Setting::default()
        },
    );
    assert_eq!(
        shared.lfo(0).dest.index(),
        Dest::Lfo2Rate.index(),
        "LFO 1 may still name LFO 2's rate"
    );
    assert_eq!(
        shared.lfo(1).dest.index(),
        Dest::Pitch.index(),
        "LFO 2 never keeps a self-modulation destination"
    );

    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert_eq!(
        text.iter().filter(|line| *line == "LFO 2").count(),
        1,
        "only LFO 1's key paints LFO 2: {text:?}"
    );
}

#[test]
fn the_patch_heading_opens_the_list_and_a_row_asks_for_it() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    // The heading names the patch the machine is playing, which is the first one while no rate has compiled anything.
    assert!(
        painted_text(&painted)
            .iter()
            .any(|text| text.contains("SAMPLER INIT")),
        "the heading names the patch: {:?}",
        painted_text(&painted)
    );

    let heading = sampler_panel::heading_cell(&layout(screen()));
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.patch_card.open, "the heading opened the card");
    assert_eq!(panel.patch_card.bank, sampler_banks::TAKKA_BANK);

    // One row per patch that ships — the table's count, not a literal — and the card says what it is.
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&painted);
    assert!(text.iter().any(|line| line.contains("PATCH")), "{text:?}");
    let s = scale(screen());
    // The rect the frame paints the card over — the same call `draw_panel` makes, so the rows a test clicks are the rows the
    // player sees. It is the **panel**: sixteen rows are taller than the mixer's band, and a card centred on the band puts its
    // last rows under the window.
    let panel_rect = acid_app::ui::layout::layout(screen()).panel;
    let rows = patch_card::patch_card_rows(sampler_panel::card_rect(panel_rect, s), s);
    for row in &rows.rows {
        assert!(
            panel_rect.contains_rect(*row),
            "every row of the card is on the panel, or it cannot be clicked: {row:?} in {panel_rect:?}"
        );
    }
    // The card shows a **window** of the list, so what a test can hold is the window's size: a card that fits fewer than
    // ten rows cannot reach the sixteen a player picks between without a scroll they cannot see.
    assert!(
        rows.visible() >= 10,
        "the card shows only {} rows",
        rows.visible()
    );

    // A row is the answer, and it is a request: compiling a patch needs the sample rate, which this panel never sees.
    // In `TakkaSampler` row 0 is `SAMPLER INIT`; the import door is the title-row key.
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPatch(
            acid_app::sampler_patches::first_name().to_string()
        )),
        "a row asks the rack for that patch"
    );
    assert!(!panel.patch_card.open, "and the card goes with its answer");
}

/// A zone whose file has gone is silence in the mix and one notice on the status line — so the heading keeps the count, because
/// a notice clears in three seconds and a hole in a patch does not.
#[test]
fn the_heading_counts_the_zones_with_no_sound() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        !painted_text(&painted)
            .iter()
            .any(|text| text.contains("MISSING")),
        "a patch whose files are all there says nothing about missing ones"
    );

    // An empty sample *is* the missing zone: `patch_library::build_zones` publishes one for a file it could not read.
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample: Arc::from(Vec::new()),
            root_hz: 220.0,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: acid_core::sampler::Region::whole(0),
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&painted);
    assert!(
        // The cell is a ninth of the band, so `text::fit` cuts the word: what has to be there is the count, and the ellipsis
        // says the rest was cut, which is the one place this book allows that mark.
        text.iter().any(|line| line.starts_with("MY PIANO (1")),
        "the heading counts the hole: {text:?}"
    );
}

/// The pick's own half, tested where it lives: `main` is what turns a `SetPatch` into these two calls, and neither needs a
/// sample rate. The launch moves the six knobs; the LFOs and the volume are nobody's but the hand's.
#[test]
fn a_patch_hands_over_its_launch_and_leaves_the_lfos_alone() {
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let routed = Setting {
        rate: 0.7,
        shape: Shape::Square,
        dest: Dest::Cutoff,
        depth: 0.6,
        retrigger: 0,
        on: true,
    };
    shared.set_lfo(1, routed);
    shared.volume.set(0.42);

    let name = acid_app::sampler_patches::first_name();
    let launch = acid_app::sampler_patches::launch(name).expect("the first patch ships");
    shared.seed_tone(launch);

    assert!((shared.cutoff.get() - launch.cutoff).abs() < 1e-6);
    assert!((shared.resonance.get() - launch.resonance).abs() < 1e-6);
    assert_eq!(shared.lfo(1), routed, "a patch does not route the LFOs");
    assert!((shared.volume.get() - 0.42).abs() < 1e-6, "nor the fader");
}

#[test]
fn the_sampler_face_fits_the_smallest_window() {
    // The design size shrunk to the clamp: the smallest window the panel is ever laid out in.
    let window = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        acid_app::ui::theme::DESIGN_SIZE * 0.65,
    );
    assert!((scale(window) - 0.65).abs() < 1e-6, "the clamp is the case");
    let l = layout(window);

    // The ADSR/LFO row: three effect boxes across the knob band, all inside it; the patch select in the open middle of
    // the shared performance row, clear of every shared control.
    let rows = acid_app::ui::layout::knob_rows(l.knobs.area);
    let boxes = [rows.env.area, rows.lfo[0].area, rows.lfo[1].area];
    for cell in boxes {
        assert!(
            l.knobs.area.contains_rect(cell),
            "box escapes the knob band at 0.65x: {cell:?} in {:?}",
            l.knobs.area
        );
    }
    for row in &rows.lfo {
        assert_eq!(row.cells.len(), LfoControl::ALL.len());
        for cell in &row.cells {
            assert!(
                row.area.contains_rect(*cell),
                "LFO cell escapes its box at 0.65x: {cell:?} in {:?}",
                row.area
            );
        }
    }
    let band = l.perform_top.union(l.perform);
    let device = device_box::layout(&l);
    let pattern = pattern_box::layout(&l, DeviceKind::Sampler);
    let patch = device.patch;
    assert!(
        band.contains_rect(device.outer) && band.contains_rect(pattern.outer),
        "a performance box escapes the band at 0.65x"
    );
    assert!(
        device.outer.contains_rect(patch),
        "patch select escapes the DEVICE box at 0.65x: {patch:?}"
    );
    assert!(!device.outer.intersects(pattern.outer));
    for cell in [
        pattern.clear,
        pattern.grid_selector,
        pattern.grid_down,
        pattern.grid_display,
        pattern.grid_up,
        pattern.octave_selector,
        pattern.octave_down,
        pattern.octave_display,
        pattern.octave_up,
        pattern.shuffle,
        pattern.reverse,
    ] {
        assert!(
            pattern.outer.contains_rect(cell),
            "a PATTERN control escapes its box at 0.65x: {cell:?}"
        );
    }
    assert!(
        !l.perform_top.intersects(l.perform),
        "the band's two rows overlap at 0.65x"
    );

    // And the seven knob cells are the six dials and `ZONE`, all inside their band.
    // And the tone row is the six dials and `ZONE`; the amp row sits beneath it. Both stay inside the band.
    let tone = sampler_panel::tone_cells(&l);
    let env = sampler_panel::env_cells(&l);
    assert_eq!(sampler_panel::dials().count() + 1, tone.len());
    let zone = sampler_panel::zone_cell(&l);
    assert!(
        l.knobs.area.contains_rect(zone),
        "ZONE escapes the knob band"
    );
    assert_eq!(env.len(), acid_app::amp_env::AmpEnvControl::ALL.len());
    for cell in tone.iter().chain(env.iter()) {
        assert!(l.knobs.area.contains_rect(*cell));
    }

    // And a real frame at that size paints it: a face that only lays out is not a face.
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    drop(run_frame(&ctx, window, &mut panel, &shared, vec![]));
    let heading = sampler_panel::heading_cell(&l);
    click_in(
        &ctx,
        window,
        &mut panel,
        &shared,
        heading.center(),
        eframe::egui::Modifiers::default(),
    );
    assert!(
        panel.patch_card.open,
        "the heading is reachable at the smallest window"
    );
    let s = scale(window);
    let card = sampler_panel::card_rect(l.panel, s);
    assert!(
        l.panel.contains_rect(card),
        "the card must fit the panel at 0.65x: {card:?} in {:?}",
        l.panel
    );
    // And every row with it: a card that fits while its sixteenth row hangs off the bottom is a patch nobody can pick.
    let rows = patch_card::patch_card_rows(card, s);
    assert!(
        rows.visible() >= 10,
        "the smallest card shows {} rows",
        rows.visible()
    );
    for (index, row) in rows.all().enumerate() {
        assert!(
            l.panel.contains_rect(row),
            "patch row {index} escapes the panel at 0.65x: {row:?} in {:?}",
            l.panel
        );
    }
    assert!(
        l.panel.contains_rect(rows.close),
        "the card's CLOSE escapes the panel at 0.65x"
    )
}

/// The sampler's `PATTERN` box at the test's window.
fn pattern() -> pattern_box::PatternBoxLayout {
    pattern_box::layout(&layout(screen()), DeviceKind::Sampler)
}

/// A sampler whose pattern has four notes in it, so a transpose or a roll has something to act on.
fn a_sampler_with_notes() -> (PanelState, Arc<SharedState>) {
    let (panel, shared) = a_sampler();
    for index in [0, 2, 4, 6] {
        shared.set_step(index, Step::note(Pitch::C, 1));
    }
    (panel, shared)
}

/// A hand on a knob at `at`: a warm-up frame, the press, the move, and the release that lands a detent.
fn turn(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    run_on(ctx, panel, shared, vec![]);
    run_on(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(at), press(at, Modifiers::default())],
    );
    run_on(
        ctx,
        panel,
        shared,
        vec![Event::PointerMoved(at - vec2(0.0, dy))],
    );
    run_on(ctx, panel, shared, vec![release(at)]);
}

#[test]
fn the_octave_keys_transpose_a_samplers_pattern() {
    // `OCT -` and `OCT +` are the pattern's, not the keyboard's: a sampler plays the same `Pattern`, so they mean the same thing.
    let (mut panel, shared) = a_sampler_with_notes();
    let ctx = Context::default();
    let before = shared.pattern().steps[0].midi();

    click(&ctx, &mut panel, &shared, pattern().octave_up.center());
    assert_eq!(
        shared.pattern().steps[0].midi(),
        before + 12,
        "OCT + transposes the sampler's pattern an octave up"
    );
    click(&ctx, &mut panel, &shared, pattern().octave_down.center());
    assert_eq!(
        shared.pattern().steps[0].midi(),
        before,
        "and back is exact"
    );
}

#[test]
fn randomise_rolls_a_samplers_pattern() {
    let (mut panel, shared) = a_sampler_with_notes();
    let ctx = Context::default();
    let before = shared.pattern();

    let l = layout(screen());
    let at = random_box::layout(&l, DeviceKind::Sampler).now.center();
    click(&ctx, &mut panel, &shared, at);
    let after = shared.pattern();
    assert_ne!(
        after.steps, before.steps,
        "the sampler's RANDOM rerolls its steps"
    );
    assert_eq!(
        after.notes, before.notes,
        "the sampler's RANDOM leaves the note half untouched"
    );
    assert!(panel.dirty);
}

#[test]
fn clear_empties_a_samplers_pattern_on_the_second_click() {
    let (mut panel, shared) = a_sampler_with_notes();
    let ctx = Context::default();
    let at = pattern().clear.center();

    click(&ctx, &mut panel, &shared, at);
    assert!(panel.clear_armed_at.is_some(), "the first click arms");
    assert!(
        shared.pattern().iter().any(|step| step.on),
        "an armed CLEAR has not cleared yet"
    );

    click(&ctx, &mut panel, &shared, at);
    assert!(
        shared.pattern().iter().all(|step| !step.on),
        "the second click clears"
    );
    assert!(panel.clear_armed_at.is_none(), "and it disarms itself");
}

#[test]
fn the_shuffle_knob_turns_on_a_sampler() {
    let (mut panel, shared) = a_sampler_with_notes();
    let ctx = Context::default();
    assert_eq!(shared.swing.get(), 0.0);

    turn(&ctx, &mut panel, &shared, pattern().shuffle.center(), 30.0);
    assert!(
        shared.swing.get() > 0.0,
        "the sampler's own swing should turn"
    );
}

#[test]
fn shuffle_turns_at_each_faces_placed_control_and_shared_cells_fit_the_rich_faces() {
    // The acid now draws SHUFFLE in the PATTERN box; the sampler still draws the old left cluster. Proven end to end:
    // the drag on each face's own SHUFFLE turns the swing.
    let l = layout(screen());
    let ctx = Context::default();
    let (mut acid_panel, acid_shared) = (PanelState::default(), SharedState::new());
    turn(
        &ctx,
        &mut acid_panel,
        &acid_shared,
        pattern_box::layout(&l, DeviceKind::Acid).shuffle.center(),
        30.0,
    );
    assert!(
        acid_shared.swing.get() > 0.0,
        "SHUFFLE in the PATTERN box turns the acid's swing"
    );

    let (mut sampler_panel, sampler_shared) = a_sampler_with_notes();
    turn(
        &ctx,
        &mut sampler_panel,
        &sampler_shared,
        pattern().shuffle.center(),
        30.0,
    );
    assert!(
        sampler_shared.swing.get() > 0.0,
        "the sampler's own swing should turn"
    );

    // And structurally on the rich faces: every PATTERN control is inside its box and clear of the DEVICE box.
    let pattern = pattern_box::layout(&l, DeviceKind::Sampler);
    let device = device_box::layout(&l);
    for cell in [
        pattern.clear,
        pattern.grid_selector,
        pattern.grid_down,
        pattern.grid_display,
        pattern.grid_up,
        pattern.octave_selector,
        pattern.octave_down,
        pattern.octave_display,
        pattern.octave_up,
        pattern.shuffle,
        pattern.reverse,
    ] {
        assert!(pattern.outer.contains_rect(cell));
        assert!(!cell.intersects(device.outer));
    }
}

#[test]
fn a_303s_click_in_the_empty_patch_cell_does_nothing() {
    // The acid's DEVICE top row holds no patch heading left of the transpose selector, so a click in that open cell
    // must do nothing rather than land on a control nobody drew.
    let l = layout(screen());
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let at = device_box::layout(&l).patch.center();
    let pattern = shared.pattern();
    let octave = shared.octave.load(std::sync::atomic::Ordering::Relaxed);

    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        shared.pattern(),
        pattern,
        "a click in the reserved row changed the pattern"
    );
    assert_eq!(
        shared.octave.load(std::sync::atomic::Ordering::Relaxed),
        octave,
        "a click in the reserved row changed the octave"
    );
    assert_eq!(
        panel.transport_request, None,
        "a click in the empty patch cell did not step the transpose"
    );
    assert!(!panel.dirty, "a click in the reserved row is not an edit");
}

#[test]
fn a_303s_top_row_paints_the_three_boxes_and_repeat_random() {
    // The band's top row carries the three box titles, the PATTERN octave row, the DEVICE transpose selector and the
    // right-aligned REPEAT RANDOM/BARS cluster; no face's own heading (the acid has none) and no AMOUNT.
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    let painted: Vec<String> = painted_text_rects(&frame)
        .into_iter()
        .filter(|(rect, _)| rect.intersects(band))
        .map(|(_, text)| text)
        .collect();
    for legend in [
        "DEVICE",
        "PATTERN",
        "RANDOM",
        "REPEAT RANDOM",
        "BARS",
        "OCT",
        "+0",
    ] {
        assert!(
            painted.iter().any(|line| line == legend),
            "the 303's top row paints {legend}: {painted:?}"
        );
    }
    assert!(
        !painted.iter().any(|line| line == "AMOUNT"),
        "the 303's top row has no AMOUNT: {painted:?}"
    );
    assert!(
        painted.iter().all(|line| line.is_ascii()),
        "the 303's top row paints ASCII only: {painted:?}"
    );
}

/// A sampler playing one of the player's own patches, with the card open and `names` in the library — the state every
/// test below starts from. With patches of the player's the card opens on `Your Patches`; with none it opens on
/// `TakkaSampler`.
fn a_card_with(shared: &Arc<SharedState>, names: &[&str]) -> PanelState {
    let (mut panel, _) = a_sampler();
    panel.sampler_patches = names.iter().map(|name| (*name).to_string()).collect();
    panel.patch_card.banks = sampler_banks::banks(&panel.sampler_patches);
    panel.patch_card.open = true;
    panel.patch_card.bank = if names.is_empty() {
        sampler_banks::TAKKA_BANK.to_string()
    } else {
        sampler_banks::USER_BANK.to_string()
    };
    let patch = Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    });
    shared.set_patch(patch);
    panel
}

/// The player's own patches live in the `Your Patches` bank, and switching to `TakkaSampler` still lists the sixteen.
#[test]
fn the_card_lists_your_patches_in_their_own_bank() {
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let shared = Arc::new(shared);
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("Your Patches")),
        "the bank selector names the player's bank: {text:?}"
    );
    assert!(
        text.iter().any(|line| line.contains("MY PIANO")),
        "{text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("SAMPLER INIT")),
        "the factory bank is not mixed into the player's: {text:?}"
    );

    let s = scale(screen());
    let rows = patch_card::patch_card_rows(sampler_panel::card_rect(layout(screen()).panel, s), s);
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPatch("MY PIANO".to_string())),
        "the first row of the player's bank is their own patch"
    );

    // On the factory bank, the sixteen ship as before.
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.bank = sampler_banks::TAKKA_BANK.to_string();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("SAMPLER INIT")),
        "TakkaSampler lists its sixteen: {text:?}"
    );
}

/// A card another synth left open rebuilds the sampler's banks on the first frame: no FM or break voice shows, the
/// default returns to `TakkaSampler`, and a requested factory or user bank survives until `main` refreshes.
#[test]
fn a_stale_bank_list_is_rebuilt_on_the_first_sampler_card_frame() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let (mut panel, _) = a_sampler();
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "SAMPLER INIT".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    let stale = || {
        vec![
            acid_app::patch::PatchBank {
                key: "rom1a".to_string(),
                title: "FM BANK".to_string(),
                voices: vec!["FM VOICE".to_string()],
            },
            acid_app::patch::PatchBank {
                key: "breaks".to_string(),
                title: "Breaks".to_string(),
                voices: vec!["BREAK ONE".to_string()],
            },
        ]
    };
    let ctx = Context::default();

    panel.patch_card.banks = stale();
    panel.patch_card.bank = sampler_banks::TAKKA_BANK.to_string();
    panel.patch_card.open = true;
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.patch_card.bank, sampler_banks::TAKKA_BANK);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("TakkaSampler")),
        "the rebuilt list shows TakkaSampler: {text:?}"
    );
    assert!(
        text.iter().any(|line| line == "SAMPLER INIT"),
        "the rebuilt list shows the sampler's first patch: {text:?}"
    );
    assert!(
        !text
            .iter()
            .any(|line| line == "FM VOICE" || line == "BREAK ONE"),
        "no other synth's voices leak into the sampler card: {text:?}"
    );

    // A requested factory bank is kept across that first rebuild.
    panel.patch_card.banks = stale();
    panel.patch_card.bank = "acoustic".to_string();
    panel.patch_card.open = true;
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        panel.patch_card.bank, "acoustic",
        "the requested factory bank is not reset to TakkaSampler"
    );
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("Acoustic")),
        "the card keeps the requested bank: {text:?}"
    );
    assert!(
        text.iter().any(|line| line == "GRAND PIANO"),
        "the acoustic rows replace the stale FM rows: {text:?}"
    );
    assert!(
        !text
            .iter()
            .any(|line| line == "FM VOICE" || line == "BREAK ONE"),
        "no stale voices remain: {text:?}"
    );

    // A just-chosen `Your Patches` survives until `main` refreshes the cached user list.
    panel.patch_card.banks = stale();
    panel.patch_card.bank = sampler_banks::USER_BANK.to_string();
    panel.patch_card.open = true;
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(
        panel.patch_card.bank,
        sampler_banks::USER_BANK,
        "the user bank is not overwritten before main adds it"
    );
}

/// The bank selector lists the factory banks, switches to `Acoustic`, and a filtered pick answers with that patch.
#[test]
fn the_bank_selector_lists_the_factory_banks_and_picks_from_acoustic() {
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let shared = Arc::new(shared);
    let mut panel = a_card_with(&shared, &[]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let bank = patch_card::bank_rect(card, s);
    // The sampler card reserves the audition and import keys on the right, so the selector lives at the bank rect's left.
    let selector = egui::pos2(bank.left() + 8.0 * s, bank.center().y);
    click(&ctx, &mut panel, &shared, selector);
    assert!(panel.patch_card.bank_open, "the click opens the bank menu");

    let menu_frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let menu_text = painted_text(&menu_frame);
    for title in ["TakkaSampler", "Acoustic"] {
        assert!(
            menu_text.iter().any(|line| line == title),
            "the bank menu lists {title}: {menu_text:?}"
        );
    }
    let menu = patch_card::bank_menu_rect(card, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        patch_card::bank_option_rect(menu, s, 1).center(),
    );
    assert_eq!(panel.patch_card.bank, "acoustic");

    let rows = patch_card::patch_card_rows(card, s);
    let filter = rows.filter.expect("the shared card reserves a filter row");
    click(&ctx, &mut panel, &shared, filter.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("PIANO".to_string())],
    );
    assert_eq!(panel.patch_card.filter, "PIANO");

    let filtered = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&filtered);
    assert!(
        text.iter().any(|line| line == "GRAND PIANO"),
        "the acoustic filter shows the piano patches: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "NYLON GUITAR"),
        "non-matching acoustic patches are hidden: {text:?}"
    );
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPatch("GRAND PIANO".to_string())),
        "picking the first filtered acoustic row asks for that patch"
    );
    assert!(!panel.patch_card.open, "a pick closes the card");
}

/// The import door is the title-row key, and clicking it opens the shared sample browser with the sampler's door
/// recorded — nothing is imported by the face.
#[test]
fn the_new_patch_key_opens_the_sample_browser() {
    let shared = SharedState::for_kind(DeviceKind::Sampler);
    let shared = Arc::new(shared);
    let mut panel = a_card_with(&shared, &[]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let import = patch_card::import_rect_for(card, s, 176.0);
    click(&ctx, &mut panel, &shared, import.center());
    assert!(
        panel.sample_browser.open,
        "the import key opens the sample browser"
    );
    assert!(
        panel.sample_browser.dir.is_dir(),
        "the browser starts on an existing folder: {:?}",
        panel.sample_browser.dir
    );
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::SamplerImport),
        "the door remembers which import opened it"
    );
    assert_eq!(
        panel.device_request, None,
        "the browser is the door; the face asks main for no dialog"
    );
}

/// The import label fits the sampler's 176 px key at every scale, and its text stays inside the key.
#[test]
fn the_sampler_import_label_fits_its_wide_key_at_every_scale() {
    for factor in [0.65_f32, 1.0, 1.6] {
        let window = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            acid_app::ui::theme::DESIGN_SIZE * factor,
        );
        let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
        let mut panel = a_card_with(&shared, &[]);
        let ctx = Context::default();
        let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let s = scale(window);
        assert!((s - factor).abs() < 1e-4, "scale {s} is {factor}");
        let l = layout(window);
        let card = sampler_panel::card_rect(l.panel, s);
        let import = patch_card::import_rect_for(card, s, 176.0);
        let painted = painted_text_rects(&frame);
        let label = painted
            .iter()
            .find(|(_, text)| text.contains("NEW PATCH FROM A SAMPLE"))
            .unwrap_or_else(|| panic!("the import label is painted at {factor}x: {painted:?}"));
        assert!(
            import.contains_rect(label.0),
            "the import label fits its wide key at {factor}x: {:?} in {import:?}",
            label.0
        );
    }
}

/// The edit card's two normalise keys paint, and each sends `NormaliseZone` for the selected zone with its own mode.
#[test]
fn the_sampler_edit_card_offers_both_normalise_actions() {
    let zones = vec![
        a_tone_zone(220.0, 0, 60, 1.0),
        a_tone_zone(440.0, 61, 127, 0.8),
    ];
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    shared.set_zone(1);
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let words = painted_text(&frame);
    for label in ["NORM STD", "NORM MAX"] {
        assert!(
            words.iter().any(|line| line == label),
            "the edit card paints {label:?}: {words:?}"
        );
    }
    let layout = edit_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::NormaliseStd).center(),
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseZone {
            zone: 1,
            normalise: Normalise::Standard,
        }),
        "NORM STD asks main to normalise the selected zone to Standard"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::NormaliseMax).center(),
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseZone {
            zone: 1,
            normalise: Normalise::Max,
        }),
        "NORM MAX asks main to normalise the selected zone to Max"
    );
}

/// `+ ADD A ZONE` closes the card for the browser, and the staging path reopens it on the draft with its dirty flag.
#[test]
fn add_a_zone_returns_to_the_edit_card_after_the_browser() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = edit_layout();
    click(&ctx, &mut panel, &shared, layout.add_zone.center());
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::DraftZone),
        "ADD A ZONE opens the draft-zone door"
    );
    assert!(panel.sample_browser.open, "the sample browser opens");
    assert!(
        panel.sampler_edit.is_none(),
        "the edit card closes while the browser is up"
    );

    // What main runs after the browser's LOAD stages a zone: the card returns on the open draft, dirtied by the new zone.
    panel.reopen_sampler_edit("MY PIANO", true);
    assert!(panel.sampler_edit.is_some(), "the edit card reopens");
    let edit = panel.sampler_edit.as_ref().expect("open");
    assert_eq!(edit.patch, "MY PIANO", "the card names the draft");
    assert!(edit.dirty, "the card mirrors the draft's dirty flag");
    assert!(!panel.sample_browser.open, "the card takes the panel back");
}

/// A learn mode chooses face targets only; the edit card's normalise keys still answer their click.
#[test]
fn learn_mode_does_not_swallow_the_edit_cards_normalise_keys() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    panel.learn = acid_app::ui::learn::Step::Choosing;
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = edit_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::NormaliseMax).center(),
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseZone {
            zone: 0,
            normalise: Normalise::Max,
        }),
        "the card key is not a learn target"
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Choosing,
        "the learn stays choosing"
    );
}

/// The edit card's nine trim keys fit inside the card without overlap, and every label fits its key, at every scale.
#[test]
fn the_edit_cards_nine_trim_keys_fit_at_every_scale() {
    assert_eq!(sampler_panel::TrimKey::ALL.len(), 9, "nine trim keys");
    for factor in [0.65_f32, 1.0, 1.6] {
        let window = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            acid_app::ui::theme::DESIGN_SIZE * factor,
        );
        let l = layout(window);
        let s = scale(window);
        assert!((s - factor).abs() < 1e-4, "scale {s} is {factor}");
        let edit = sampler_panel::edit_layout(l.panel, s);
        let keys: Vec<_> = edit.key_rects().collect();
        assert_eq!(keys.len(), 9, "one rect per trim key");
        for key in &keys {
            assert!(
                edit.area.contains_rect(*key),
                "a trim key escapes the card at {factor}x: {key:?} in {:?}",
                edit.area
            );
        }
        for a in 0..keys.len() {
            for b in a + 1..keys.len() {
                assert!(
                    !keys[a].intersects(keys[b]),
                    "trim keys {a} and {b} overlap at {factor}x: {:?} over {:?}",
                    keys[a],
                    keys[b]
                );
            }
        }
        let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
        let ctx = Context::default();
        let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let painted = painted_text_rects(&frame);
        for key in sampler_panel::TrimKey::ALL {
            let label = key.label();
            let key_rect = edit.key(key);
            let rect = painted
                .iter()
                .filter(|(_, text)| text == label)
                .map(|(rect, _)| *rect)
                .min_by(|one, other| {
                    (one.center() - key_rect.center())
                        .length()
                        .partial_cmp(&(other.center() - key_rect.center()).length())
                        .expect("finite distances")
                })
                .unwrap_or_else(|| panic!("{label:?} is painted at {factor}x"));
            assert!(
                (rect.center() - key_rect.center()).length() < 1.0,
                "{label:?} is drawn on its trim key at {factor}x: {rect:?} against {key_rect:?}"
            );
            assert!(
                key_rect.contains_rect(rect),
                "{label:?} at {rect:?} fits its key {key_rect:?} at {factor}x"
            );
        }
    }
}

/// The `DETECT` key's label fits the key and is centred in it at every scale, and the `ROOT` readout still fits its cell.
#[test]
fn the_root_detect_label_fits_its_key_at_every_scale() {
    for factor in [0.65_f32, 1.0, 1.6] {
        let window = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            acid_app::ui::theme::DESIGN_SIZE * factor,
        );
        let l = layout(window);
        let s = scale(window);
        let edit = sampler_panel::edit_layout(l.panel, s);
        assert!(
            edit.area.contains_rect(edit.root_detect),
            "DETECT escapes the card at {factor}x: {:?} in {:?}",
            edit.root_detect,
            edit.area
        );
        let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
        let ctx = Context::default();
        let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let painted = painted_text_rects(&frame);
        let nearest = |rect: eframe::egui::Rect, label: &str| {
            painted
                .iter()
                .filter(|(_, text)| text == label)
                .map(|(rect, _)| *rect)
                .min_by(|one, other| {
                    (one.center() - rect.center())
                        .length()
                        .partial_cmp(&(other.center() - rect.center()).length())
                        .expect("finite distances")
                })
                .unwrap_or_else(|| panic!("{label:?} is painted at {factor}x"))
        };
        let detect = nearest(edit.root_detect, "DETECT");
        assert!(
            (detect.center() - edit.root_detect.center()).length() < 1.0,
            "DETECT is drawn on its key at {factor}x: {detect:?} against {:?}",
            edit.root_detect
        );
        assert!(
            edit.root_detect.contains_rect(detect),
            "DETECT at {detect:?} fits its key {:?} at {factor}x",
            edit.root_detect
        );
        let (root, root_text) = painted
            .iter()
            .find(|(_, text)| text.contains("ROOT "))
            .map(|(rect, text)| (*rect, text.as_str()))
            .unwrap_or_else(|| panic!("ROOT is painted at {factor}x: {painted:?}"));
        assert!(
            edit.root_value.contains_rect(root),
            "ROOT at {root:?} fits its cell {:?} at {factor}x",
            edit.root_value
        );
        assert!(
            root_text.contains("ROOT A3 220 Hz") && !root_text.contains('…'),
            "ROOT readout is complete at {factor}x: {root_text:?}"
        );
        for other in [
            edit.root_value,
            edit.root_minus,
            edit.root_plus,
            edit.level_value,
            edit.level_minus,
            edit.level_plus,
        ] {
            assert!(
                !edit.root_detect.intersects(other),
                "DETECT overlaps {other:?} at {factor}x"
            );
        }
    }
}

/// A duplicate root marks the later zone's row and shows the count when the clean zone is selected, the exact shared
/// warning when the warned zone is selected, and the count again when selection returns.
#[test]
fn the_edit_card_marks_a_shared_root_zone_and_shows_its_warning() {
    let (mut panel, shared) = a_edit_panel(
        "DUP",
        vec![
            a_tone_zone(220.0, 0, 127, 1.0),
            a_tone_zone(220.0, 0, 127, 1.0),
        ],
    );
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.starts_with("ZONE 1")),
        "the clean first zone row has no marker: {text:?}"
    );
    assert!(
        text.iter().any(|line| line.starts_with("! ZONE 2")),
        "the warned second zone row is marked: {text:?}"
    );
    assert!(
        text.iter().any(|line| line == "! 1 ROOT WARNING"),
        "the clean zone selection shows the warning count: {text:?}"
    );

    let edit = edit_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        edit.zone_row(1).expect("the second row fits").center(),
    );
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter()
            .any(|line| line == "! ZONE 2 ROOT A3 SHARED WITH ZONE 1"),
        "the warned zone shows the exact shared-root detail: {text:?}"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        edit.zone_row(0).expect("the first row fits").center(),
    );
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "! 1 ROOT WARNING"),
        "selecting the clean zone again shows the count: {text:?}"
    );
}

/// Two warned zones pluralise the caption count.
#[test]
fn the_edit_card_pluralises_multiple_root_warnings() {
    let (mut panel, shared) = a_edit_panel(
        "DUP",
        vec![
            a_tone_zone(220.0, 0, 127, 1.0),
            a_tone_zone(220.0, 0, 127, 1.0),
            a_tone_zone(220.0, 0, 127, 1.0),
        ],
    );
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "! 2 ROOT WARNINGS"),
        "two warned zones show the plural count: {text:?}"
    );
    assert_eq!(
        text.iter()
            .filter(|line| line.starts_with("! ZONE "))
            .count(),
        2,
        "both later duplicate rows carry the marker: {text:?}"
    );
}

/// A root outside the keyboard marks its row and shows the exact outside-keyboard warning when selected.
#[test]
fn the_edit_card_warns_about_a_root_outside_the_keyboard() {
    let (mut panel, shared) = a_edit_panel(
        "OUT",
        vec![a_tone_zone(
            acid_core::pitch::midi_to_hz(140.0),
            0,
            127,
            1.0,
        )],
    );
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.starts_with("! ZONE 1")),
        "the outside-keyboard zone row is marked: {text:?}"
    );
    assert!(
        text.iter()
            .any(|line| line == "! ZONE 1 ROOT OUTSIDE KEYBOARD"),
        "the selected zone shows the outside-keyboard warning: {text:?}"
    );
}

/// A clean patch paints no warning marker or caption text anywhere.
#[test]
fn the_edit_card_paints_no_root_warning_when_the_map_is_clean() {
    let (mut panel, shared) = a_edit_panel(
        "CLEAN",
        vec![
            a_tone_zone(220.0, 0, 59, 1.0),
            a_tone_zone(440.0, 60, 127, 1.0),
        ],
    );
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        !text.iter().any(|line| line.contains('!')),
        "a clean map paints no warning marker: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("ROOT WARNING")
            || line.contains("SHARED")
            || line.contains("OUTSIDE")),
        "a clean map paints no warning caption: {text:?}"
    );
}

/// The marked zone row and the caption warning fit their rects at 0.65x, 1x and 1.6x, and the caption warning stays clear
/// of the left `ZONES` label.
#[test]
fn the_root_warning_text_fits_its_row_and_caption_at_every_scale() {
    let cases = [
        (
            "DUP",
            vec![
                a_tone_zone(220.0, 0, 127, 1.0),
                a_tone_zone(220.0, 0, 127, 1.0),
            ],
            1usize,
            "! ZONE 2 ROOT A3 SHARED WITH ZONE 1",
        ),
        (
            "OUT",
            vec![a_tone_zone(
                acid_core::pitch::midi_to_hz(140.0),
                0,
                127,
                1.0,
            )],
            0,
            "! ZONE 1 ROOT OUTSIDE KEYBOARD",
        ),
    ];
    for (name, zones, warned, expected) in cases {
        for factor in [0.65_f32, 1.0, 1.6] {
            let window = eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                acid_app::ui::theme::DESIGN_SIZE * factor,
            );
            let l = layout(window);
            let s = scale(window);
            let edit = sampler_panel::edit_layout(l.panel, s);
            let (mut panel, shared) = a_edit_panel(name, zones.clone());
            shared.set_zone(warned as u8);
            let ctx = Context::default();
            let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
            let painted = painted_text_rects(&frame);

            let row = edit.zone_row(warned).expect("the warned row is visible");
            let (row_rect, _) = painted
                .iter()
                .find(|(rect, text)| row.contains_rect(*rect) && text.starts_with("! ZONE "))
                .unwrap_or_else(|| {
                    panic!("{name}: the warned row is painted with its marker at {factor}x: {painted:?}")
                });
            assert!(
                row.contains_rect(*row_rect),
                "{name}: the marked row label fits its row at {factor}x: {row_rect:?} in {row:?}"
            );

            let (zones_rect, _) = painted
                .iter()
                .find(|(rect, text)| edit.zone_caption.contains_rect(*rect) && text == "ZONES")
                .unwrap_or_else(|| panic!("{name}: ZONES is painted at {factor}x: {painted:?}"));
            let (warning_rect, warning_text) = painted
                .iter()
                .find(|(rect, text)| {
                    edit.zone_caption.contains_rect(*rect) && text.starts_with("! ")
                })
                .unwrap_or_else(|| {
                    panic!("{name}: the caption warning is painted at {factor}x: {painted:?}")
                });
            assert_eq!(
                warning_text, expected,
                "{name}: the caption warning is complete at {factor}x"
            );
            assert!(
                edit.zone_caption.contains_rect(*warning_rect),
                "{name}: the caption warning fits its caption at {factor}x: {warning_rect:?} in {:?}",
                edit.zone_caption
            );
            assert!(
                !zones_rect.intersects(*warning_rect),
                "{name}: the caption warning stays clear of ZONES at {factor}x: {zones_rect:?} over {warning_rect:?}"
            );
        }
    }
}

/// A file chosen in the browser the import row opened lands as a patch through the existing import body.
#[test]
fn a_chosen_file_imports_a_new_patch_from_the_browser() {
    const RATE: f32 = 48_000.0;
    let source_dir = tempfile::tempdir().unwrap();
    let patches = tempfile::tempdir().unwrap();
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(
        source_dir.path().join("tone.wav"),
        wav::encode(&samples, RATE),
    )
    .unwrap();

    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &[]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let import = patch_card::import_rect_for(card, s, 176.0);
    click(&ctx, &mut panel, &shared, import.center());
    assert!(
        panel.sample_browser.open,
        "the import key opens the browser"
    );

    // Point the door's browser at the fixture folder, then pick and LOAD the file the way a player would.
    panel.sample_browser.dir = source_dir.path().to_path_buf();
    panel.sample_browser.refresh = true;
    sample_browser::service(&mut panel, Some(RATE));
    let l = layout(screen());
    let browser = sample_browser::rows(
        l.panel,
        scale(screen()),
        source_dir.path(),
        &panel.sample_browser.starts,
    );
    let index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "tone.wav")
        .expect("the fixture is listed");
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        browser.entries[index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    assert!(
        panel.global.preview().is_some(),
        "selecting the file previews it"
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        browser.load.center(),
        Modifiers::NONE,
    );
    let path = panel
        .sample_browser
        .loaded
        .take()
        .expect("LOAD hands the chosen path back");
    assert_eq!(path, source_dir.path().join("tone.wav"));
    assert!(panel.global.preview().is_none(), "LOAD clears the preview");
    let door = panel.sample_door.take();
    assert!(
        matches!(door, Some(SampleDoor::SamplerImport)),
        "the import door stays recorded, got {door:?}"
    );

    // The body `main` runs on that path: import the file as a new patch and land it on the machine.
    let done = patch_library::import_sample(&path, patches.path(), RATE, Tone::LAUNCH)
        .expect("the chosen file imports");
    sampler_patches::land_import(&shared, &done);
    assert_eq!(done.name, "TONE");
    assert_eq!(
        patch_library::list_patches(patches.path()),
        vec!["TONE".to_string()]
    );
    assert_eq!(shared.patch().expect("the new patch landed").name, "TONE");
    assert!(!done.patch.zones[0].sample.is_empty());
}

/// A short sine tone written as a WAV at `path`.
fn write_tone(path: &std::path::Path, rate: f32, hz: f32, seconds: f32) {
    let samples: Vec<f32> = (0..(rate * seconds) as usize)
        .map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / rate).sin())
        .collect();
    std::fs::write(path, wav::encode(&samples, rate)).unwrap();
}

/// Hovering a patch row asks for nothing: audition belongs to the card's headphone button, not the pointer.
#[test]
fn hovering_a_patch_row_does_not_publish_a_preview() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let patches = root.path().join("patches");
    let source = root.path().join("tone.wav");
    write_tone(&source, RATE, 220.0, 0.4);
    let imported = patch_library::import_sample(&source, &patches, RATE, Tone::LAUNCH)
        .expect("an import for the library");
    let name = imported.name;

    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &[&name]);
    shared.set_patch(Arc::new(imported.patch.clone()));
    let ctx = Context::default();
    let s = scale(screen());
    let rows = patch_card::patch_card_rows(sampler_panel::card_rect(layout(screen()).panel, s), s);
    run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rows.rows[0].center())],
    );
    assert_eq!(
        panel.sampler_hover.as_deref(),
        Some(name.as_str()),
        "the row under the pointer is recorded for the audition"
    );
    assert!(
        !panel.sampler_preview,
        "hovering does not turn the audition on"
    );
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(
        panel.global.preview().is_none(),
        "the hovered row publishes no preview while the button is off"
    );
    assert!(panel.sampler_audition.is_none());
}

/// One imported patch fixture: its name and the compiled patch.
type PatchFixture = (String, Arc<acid_core::sampler::Patch>);

/// Two imported patches in distinct registers, for the tests that prove the audition follows the hovered row rather
/// than the loaded one.
fn two_patches(root: &std::path::Path) -> (std::path::PathBuf, PatchFixture, PatchFixture) {
    const RATE: f32 = 48_000.0;
    let patches = root.join("patches");
    let low_source = root.join("low.wav");
    let high_source = root.join("high.wav");
    write_tone(&low_source, RATE, 220.0, 0.4);
    write_tone(&high_source, RATE, 330.0, 0.4);
    let low = patch_library::import_sample(&low_source, &patches, RATE, Tone::LAUNCH)
        .expect("a low import");
    let high = patch_library::import_sample(&high_source, &patches, RATE, Tone::LAUNCH)
        .expect("a high import");
    (
        patches,
        (low.name, Arc::new(low.patch)),
        (high.name, Arc::new(high.patch)),
    )
}

/// The headphone button auditions the patch row the pointer is on, not the loaded patch; leaving the row clears it,
/// and re-hovering reuses the cached decode rather than decoding the patch again.
#[test]
fn the_headphone_button_auditions_the_hovered_patch_not_the_loaded_one() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let (patches, (low_name, low_patch), (high_name, high_patch)) = two_patches(root.path());

    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let (mut panel, _) = a_sampler();
    panel.sampler_patches = vec![low_name.clone(), high_name.clone()];
    panel.patch_card.banks = sampler_banks::banks(&panel.sampler_patches);
    panel.patch_card.open = true;
    panel.patch_card.bank = sampler_banks::USER_BANK.to_string();
    shared.set_patch(Arc::clone(&low_patch));
    let ctx = Context::default();
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let rows = patch_card::patch_card_rows(card, s);
    let preview_key = patch_card::preview_rect(card, s, 176.0);

    click(&ctx, &mut panel, &shared, preview_key.center());
    assert!(panel.sampler_preview, "the headphone button turns on");

    // The pointer rests on the HIGH row (the second owned row), while LOW is the loaded patch.
    for _ in 0..2 {
        run_frame(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rows.rows[1].center())],
        );
    }
    assert_eq!(
        panel.sampler_hover.as_deref(),
        Some(high_name.as_str()),
        "the pointer is over HIGH"
    );
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    let preview = panel
        .global
        .preview()
        .expect("the hovered patch publishes a preview");
    assert!(
        preview == high_patch.zones[0].sample,
        "the preview is the hovered patch's sample"
    );
    assert!(
        preview != low_patch.zones[0].sample,
        "and not the loaded patch's"
    );

    // Leaving every row clears the preview; the panel keeps the decode in its cache.
    run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rows.close.center())],
    );
    assert!(panel.sampler_hover.is_none(), "no row is hovered");
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(
        panel.global.preview().is_none(),
        "leaving the row silences the audition"
    );

    // Coming back to the same row publishes the cached `Arc` — the same decode, not a second one.
    for _ in 0..2 {
        run_frame(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rows.rows[1].center())],
        );
    }
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    let again = panel
        .global
        .preview()
        .expect("re-hovering publishes the preview again");
    assert!(
        Arc::ptr_eq(&preview, &again),
        "re-hovering reuses the cached decode rather than decoding again"
    );
}

/// Hovering the patch that is already loaded reuses the loaded patch's own zone `Arc`: no decode, no cache entry.
#[test]
fn hovering_the_loaded_patch_reuses_its_loaded_sample() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let (patches, (low_name, low_patch), _) = two_patches(root.path());

    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let (mut panel, _) = a_sampler();
    panel.sampler_patches = vec![low_name];
    panel.patch_card.banks = sampler_banks::banks(&panel.sampler_patches);
    panel.patch_card.open = true;
    panel.patch_card.bank = sampler_banks::USER_BANK.to_string();
    shared.set_patch(Arc::clone(&low_patch));
    let ctx = Context::default();
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let rows = patch_card::patch_card_rows(card, s);
    let preview_key = patch_card::preview_rect(card, s, 176.0);

    click(&ctx, &mut panel, &shared, preview_key.center());
    for _ in 0..2 {
        run_frame(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rows.rows[0].center())],
        );
    }
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    let preview = panel.global.preview().expect("the loaded patch previews");
    assert!(
        Arc::ptr_eq(&preview, &low_patch.zones[0].sample),
        "the audition reuses the loaded patch's zone Arc"
    );
    assert!(
        panel.sampler_audition_cache.is_empty(),
        "nothing was decoded for the loaded patch"
    );

    // A second click turns the audition off and silences it.
    click(&ctx, &mut panel, &shared, preview_key.center());
    assert!(!panel.sampler_preview, "the headphone button turns off");
    assert!(
        panel.global.preview().is_none(),
        "turning the audition off clears the preview"
    );
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(panel.global.preview().is_none());

    // And closing the card clears an audition that was still sounding, putting the toggle back off.
    click(&ctx, &mut panel, &shared, preview_key.center());
    for _ in 0..2 {
        run_frame(
            &ctx,
            screen(),
            &mut panel,
            &shared,
            vec![Event::PointerMoved(rows.rows[0].center())],
        );
    }
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(panel.global.preview().is_some());
    click(&ctx, &mut panel, &shared, rows.close.center());
    assert!(!panel.patch_card.open, "CLOSE puts the card away");
    assert!(panel.global.preview().is_none(), "and stops the audition");
    assert!(!panel.sampler_preview, "and puts the toggle back off");
    assert!(
        panel.sampler_audition_cache.is_empty(),
        "closing the card drops the audition's cache"
    );
}

/// With the headphone button on but the pointer on no patch row, the audition stays silent even with a loaded patch.
#[test]
fn the_headphone_button_publishes_nothing_without_a_hovered_row() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let (patches, (low_name, low_patch), _) = two_patches(root.path());
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let (mut panel, _) = a_sampler();
    panel.sampler_patches = vec![low_name];
    panel.patch_card.banks = sampler_banks::banks(&panel.sampler_patches);
    panel.patch_card.open = true;
    panel.patch_card.bank = sampler_banks::USER_BANK.to_string();
    shared.set_patch(low_patch);
    let ctx = Context::default();
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let preview_key = patch_card::preview_rect(card, s, 176.0);
    click(&ctx, &mut panel, &shared, preview_key.center());
    assert!(panel.sampler_preview, "the headphone button turns on");
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(
        panel.global.preview().is_none(),
        "no hovered row publishes nothing"
    );
}

/// Closing the shared card through any path stops the audition, clears hover, audition and cache, and leaves no stale
/// global preview or hover on the next frame.
#[test]
fn closing_the_card_by_any_path_clears_the_sampler_audition() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let (patches, (low_name, low_patch), (high_name, _high_patch)) = two_patches(root.path());

    let assert_clean = |panel: &PanelState| {
        assert!(!panel.patch_card.open, "the card is closed");
        assert!(!panel.sampler_preview, "the audition toggle is off");
        assert!(panel.sampler_hover.is_none(), "the hovered row is cleared");
        assert!(panel.sampler_audition.is_none(), "the audition is cleared");
        assert!(
            panel.sampler_audition_cache.is_empty(),
            "the audition cache is cleared"
        );
        assert!(
            panel.global.preview().is_none(),
            "no stale global preview is left behind"
        );
    };

    let build = || {
        let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
        let (mut panel, _) = a_sampler();
        panel.sampler_patches = vec![low_name.clone(), high_name.clone()];
        panel.patch_card.banks = sampler_banks::banks(&panel.sampler_patches);
        panel.patch_card.open = true;
        panel.patch_card.bank = sampler_banks::USER_BANK.to_string();
        shared.set_patch(Arc::clone(&low_patch));
        let ctx = Context::default();
        let s = scale(screen());
        let card = sampler_panel::card_rect(layout(screen()).panel, s);
        let rows = patch_card::patch_card_rows(card, s);
        let preview_key = patch_card::preview_rect(card, s, 176.0);
        drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
        click(&ctx, &mut panel, &shared, preview_key.center());
        for _ in 0..2 {
            run_frame(
                &ctx,
                screen(),
                &mut panel,
                &shared,
                vec![Event::PointerMoved(rows.rows[1].center())],
            );
        }
        assert_eq!(
            panel.sampler_hover.as_deref(),
            Some(high_name.as_str()),
            "the pointer is over the non-loaded row, so its decode is cached"
        );
        sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
        assert!(panel.global.preview().is_some(), "the audition is sounding");
        assert!(
            !panel.sampler_audition_cache.is_empty(),
            "the audition cached the hovered decode"
        );
        (panel, shared, ctx, rows)
    };

    // CLOSE key.
    let (mut panel, shared, ctx, rows) = build();
    click(&ctx, &mut panel, &shared, rows.close.center());
    assert_clean(&panel);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rows.rows[1].center())],
    ));
    assert!(panel.sampler_hover.is_none(), "no stale hover next frame");

    // Outside click.
    let (mut panel, shared, ctx, rows) = build();
    click(&ctx, &mut panel, &shared, Pos2::new(4.0, 4.0));
    assert_clean(&panel);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rows.rows[1].center())],
    ));
    assert!(panel.sampler_hover.is_none(), "no stale hover next frame");

    // Escape.
    let (mut panel, shared, ctx, rows) = build();
    assert!(
        acid_app::ui::dispatch::escape(&mut panel, &shared),
        "Escape gives up the patch card"
    );
    assert_clean(&panel);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(rows.rows[1].center())],
    ));
    assert!(panel.sampler_hover.is_none(), "no stale hover next frame");

    // Row pick.
    let (mut panel, shared, ctx, rows) = build();
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPatch(high_name.clone())),
        "the row pick asks for the hovered patch"
    );
    assert_clean(&panel);

    // Import door.
    let (mut panel, shared, ctx, _rows) = build();
    let s = scale(screen());
    let card = sampler_panel::card_rect(layout(screen()).panel, s);
    let import = patch_card::import_rect_for(card, s, 176.0);
    click(&ctx, &mut panel, &shared, import.center());
    assert!(
        panel.sample_browser.open,
        "the import key opens the browser"
    );
    assert_clean(&panel);
}

/// A sampler auditions a patch that lives only in the polysampler's folder through kind-aware fallback, without
/// copying the folder into the sampler's own.
#[test]
fn the_audition_falls_back_to_a_patch_in_the_other_kinds_folder() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let patches = root.path().join("patches");
    let poly =
        patch_library::kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let source = root.path().join("piano.wav");
    write_tone(&source, RATE, 220.0, 0.4);
    let imported = patch_library::import_sample(&source, &poly, RATE, Tone::LAUNCH)
        .expect("a polysampler-only import");
    let name = imported.name;

    let (mut panel, shared) = a_sampler();
    panel.sampler_patches = vec![name.clone()];
    panel.patch_card.open = true;
    panel.sampler_preview = true;
    panel.sampler_hover = Some(name.clone());
    sampler_panel::service_preview(&mut panel, &shared, Some(RATE), &patches);
    assert!(
        panel.global.preview().is_some(),
        "the other kind's patch previews"
    );
    let sampler = patch_library::kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    assert!(
        !sampler.join(&name).exists(),
        "previewing copies nothing into the sampler's folder"
    );
}

/// The door takes more than a WAV now, and the row says so: a word the player reads must not promise a format the door
/// refuses, which is why phase 17 asked for this label rather than inventing it.
#[test]
fn the_new_patch_row_reads_from_a_sample() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &[]);
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter()
            .any(|line| line.contains("NEW PATCH FROM A SAMPLE")),
        "the row names what it takes: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("FROM A WAV")),
        "and it no longer promises a WAV: {text:?}"
    );
}

/// `ADD A ZONE` is only drawn for a patch the player brought in: a factory patch is code, and nothing can be added to it.
#[test]
fn the_patch_card_has_no_trim_add_zone_or_delete_rows() {
    let ctx = Context::default();
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter()
            .any(|line| line.contains("NEW PATCH FROM A SAMPLE")),
        "the picker keeps its new-patch door: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.trim() == "TRIM"),
        "the flat TRIM row is gone: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("ADD A ZONE")),
        "ADD A ZONE moved into the edit card: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("DELETE")),
        "DELETE moved into the edit card: {text:?}"
    );
}

/// `DELETE PATCH` takes two clicks inside the edit card, and the second one asks the rack to remove the patch.
#[test]
fn deleting_a_patch_takes_two_clicks() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.open = false;
    panel.open_edit_card("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let edit = sampler_panel::edit_layout(layout(screen()).panel, s);

    click(&ctx, &mut panel, &shared, edit.delete_patch.center());
    assert_eq!(
        panel.device_request, None,
        "the first click only arms the key"
    );
    assert!(
        panel
            .sampler_edit
            .as_ref()
            .is_some_and(|edit| edit.delete_patch_armed),
        "and the key says it is armed"
    );
    assert!(panel.sampler_edit.is_some(), "the card is still up");

    click(&ctx, &mut panel, &shared, edit.delete_patch.center());
    assert_eq!(
        panel.device_request,
        Some(Request::DeletePatch("MY PIANO".to_string())),
        "the second click asks for the delete"
    );
    assert!(
        panel.sampler_edit.is_none(),
        "and the card goes with its answer"
    );
}

/// Eight patches of the player's at the smallest window: the card is inside the panel and its rows do not overlap.
#[test]
fn the_card_fits_the_smallest_window_with_your_patches() {
    let window = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        acid_app::ui::theme::DESIGN_SIZE * 0.65,
    );
    let l = layout(window);
    let s = scale(window);
    let card = sampler_panel::card_rect(l.panel, s);
    assert!(
        l.panel.contains_rect(card),
        "the card fits the panel at 0.65x: {card:?} in {:?}",
        l.panel
    );
    let rows = patch_card::patch_card_rows(card, s);
    let mut seen: Vec<eframe::egui::Rect> = Vec::new();
    for rect in rows.all() {
        assert!(
            l.panel.contains_rect(rect),
            "a card rect escapes the panel at 0.65x: {rect:?}"
        );
        for other in &seen {
            assert!(
                !other.intersects(rect),
                "two card rects overlap at 0.65x: {rect:?} over {other:?}"
            );
        }
        seen.push(rect);
    }

    // And with eight of the player's patches the card is still a card: the window is bounded and the list scrolls.
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(
        &shared,
        &[
            "ONE TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE",
        ],
    );
    let ctx = Context::default();
    let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    let painted = painted_text_rects(&frame);
    for (rect, text) in painted {
        assert!(
            l.panel.contains_rect(rect),
            "the card paints {text:?} outside the panel at 0.65x: {rect:?}"
        );
    }
}

/// One sampler playing a patch of the player's with one 2 s 220 Hz zone, its edit card open and the stream at 48 kHz.
fn a_trim_panel(name: &str) -> (PanelState, Arc<SharedState>) {
    let (mut panel, shared) = a_sampler();
    shared.set_status(AudioStatus::Running {
        device: "test".to_string(),
        sample_rate: 48_000,
    });
    let len = (48_000.0 * 2.0) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / 48_000.0).sin())
        .collect::<Vec<_>>()
        .into();
    let region = Region {
        start: 0.4 * 48_000.0,
        end: 1.6 * 48_000.0,
        sustain: Some(Loop {
            start: 0.6 * 48_000.0,
            end: 1.4 * 48_000.0,
        }),
    };
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: name.to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: 220.0,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region,
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    panel.open_edit_card(name);
    (panel, shared)
}

fn trim_layout() -> sampler_panel::EditLayout {
    let l = layout(screen());
    sampler_panel::edit_layout(l.panel, scale(screen()))
}

#[test]
fn the_patch_card_offers_a_pencil_on_every_patch() {
    let ctx = Context::default();
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let rows = patch_card::patch_card_rows(sampler_panel::card_rect(layout(screen()).panel, s), s);
    let yours = patch_card::pencil_rect(rows.rows[0], s);

    let words = hover(&ctx, &mut panel, &shared, screen(), yours.center());
    let edit_help = acid_app::ui::tips::Control::SamplerEdit.tip();
    assert!(
        words
            .iter()
            .any(|line| line.contains(edit_help.title) || line.contains(edit_help.what)),
        "a patch of the player's has a pencil with EDIT help: {words:?}"
    );

    // Switch to the factory bank: its rows carry the pencil too, because a factory patch exports a copy.
    panel.patch_card.bank = sampler_banks::TAKKA_BANK.to_string();
    let factory = patch_card::pencil_rect(rows.rows[0], s);
    let factory_ctx = Context::default();
    let words = hover(
        &factory_ctx,
        &mut panel,
        &shared,
        screen(),
        factory.center(),
    );
    assert!(
        words
            .iter()
            .any(|line| line.contains(edit_help.title) || line.contains(edit_help.what)),
        "a factory patch has a pencil with EDIT help: {words:?}"
    );
}

#[test]
fn clicking_the_pencil_picks_the_patch_and_opens_the_edit_card() {
    let ctx = Context::default();
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let rows = patch_card::patch_card_rows(sampler_panel::card_rect(layout(screen()).panel, s), s);

    // Row click is still a pick.
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPatch("MY PIANO".to_string()))
    );
    assert!(!panel.patch_card.open);

    // Pencil click asks main to adopt the patch and open its edit card.
    panel.device_request = None;
    panel.patch_card.open = true;
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    click(
        &ctx,
        &mut panel,
        &shared,
        patch_card::pencil_rect(rows.rows[0], s).center(),
    );
    assert_eq!(
        panel.device_request,
        Some(Request::EditPatch("MY PIANO".to_string()))
    );
    assert!(
        !panel.patch_card.open,
        "the patch card goes with its answer"
    );

    // A factory row's pencil asks main to export a pending copy.
    panel.device_request = None;
    panel.patch_card.open = true;
    panel.patch_card.bank = sampler_banks::TAKKA_BANK.to_string();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    click(
        &ctx,
        &mut panel,
        &shared,
        patch_card::pencil_rect(rows.rows[0], s).center(),
    );
    assert_eq!(
        panel.device_request,
        Some(Request::EditPatch(
            acid_app::sampler_patches::first_name().to_string()
        ))
    );

    // The flow main runs after EditPatch: adopt already happened, and the card opens on that name.
    panel.device_request = None;
    panel.open_edit_card("MY PIANO");
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter()
            .any(|line| line.contains("EDIT") && line.contains("MY PIANO")),
        "the edit card names what it edits: {text:?}"
    );
    assert!(
        text.iter().any(|line| line.trim() == "RENAME"),
        "the title row offers RENAME: {text:?}"
    );
}

#[test]
fn a_factory_copy_opens_with_the_rename_field_focused_and_save_lit() {
    let (mut panel, shared) = a_sampler();
    let factory = sampler_patches::named("GRAND PIANO", 48_000.0).expect("a factory patch");
    let copy_name = "GRAND PIANO (2)";
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: copy_name.to_string(),
        zones: factory.zones.clone(),
        launch: factory.launch,
    }));
    let ctx = Context::default();
    panel.open_factory_copy_card(copy_name);
    let edit = panel.sampler_edit.as_ref().expect("the edit card opens");
    assert_eq!(edit.patch, copy_name);
    assert_eq!(edit.renaming.as_deref(), Some(copy_name));
    assert!(edit.rename_focus, "the rename field asks for focus");
    assert!(edit.dirty, "the pending copy lights SAVE");

    let l = sampler_panel::edit_layout(layout(screen()).panel, scale(screen()));
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let painted = painted_text(&frame);
    assert!(
        painted.iter().any(|line| line.contains(copy_name)),
        "the focused rename field paints the suggested name: {painted:?}"
    );
    click(&ctx, &mut panel, &shared, l.rename_field.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::RenamePatch {
            old: copy_name.to_string(),
            typed: copy_name.to_string(),
        }),
        "Enter commits the focused rename field"
    );
    assert!(
        panel
            .sampler_edit
            .as_ref()
            .expect("open")
            .renaming
            .is_none(),
        "the title row returns after the rename"
    );
    assert!(panel.sampler_edit.as_ref().expect("open").dirty);
    panel.sampler_edit.as_mut().expect("open").dirty = false;
    let clean = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let clean_fill = painted_rects(&clean)
        .into_iter()
        .find(|(rect, _)| *rect == l.save)
        .map(|(_, fill)| fill)
        .expect("the SAVE key has a face");
    panel.sampler_edit.as_mut().expect("open").dirty = true;
    let dirty = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let dirty_fill = painted_rects(&dirty)
        .into_iter()
        .find(|(rect, _)| *rect == l.save)
        .map(|(_, fill)| fill)
        .expect("the SAVE key has a face");
    assert_ne!(
        clean_fill, dirty_fill,
        "SAVE is lit while the pending copy is dirty"
    );
    let words = painted_text(&dirty);
    assert!(
        words.iter().any(|line| line.trim() == "RENAME"),
        "RENAME remains available on the pending copy: {words:?}"
    );
    click(&ctx, &mut panel, &shared, l.save.center());
    assert_eq!(panel.device_request.take(), Some(Request::SavePatch));
}

#[test]
fn the_edit_card_closes_if_the_published_patch_changes() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.open = false;
    let ctx = Context::default();
    panel.open_edit_card("MY PIANO");
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(panel.sampler_edit.is_some());

    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "OTHER".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        panel.sampler_edit.is_none(),
        "a published patch that no longer matches the open name closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "a published-patch mismatch asks main to cancel the draft"
    );

    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    panel.open_edit_card("MY PIANO");
    panel.strip.cells[0].kind = DeviceKind::Acid;
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        panel.sampler_edit.is_none(),
        "a selected device that is not a sampler closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "a non-sampler selected device asks main to cancel the draft"
    );
}

#[test]
fn renaming_in_the_card_asks_for_the_new_name_once() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.open = false;
    panel.open_edit_card("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let l = sampler_panel::edit_layout(layout(screen()).panel, s);
    click(&ctx, &mut panel, &shared, l.rename.center());
    assert_eq!(
        panel
            .sampler_edit
            .as_ref()
            .expect("the card stays up")
            .renaming
            .as_deref(),
        Some("MY PIANO"),
        "RENAME swaps the title row for the prefilled field"
    );
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    click(&ctx, &mut panel, &shared, l.rename_field.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Key {
            key: eframe::egui::Key::End,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text(" 2".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Key {
            key: eframe::egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::RenamePatch {
            old: "MY PIANO".to_string(),
            typed: "MY PIANO 2".to_string(),
        }),
        "Enter asks once for the typed name"
    );
    assert!(
        panel
            .sampler_edit
            .as_ref()
            .expect("the card stays up")
            .renaming
            .is_none(),
        "the field drops back to the title"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.device_request, None,
        "a committed rename is not asked again a frame later"
    );
}

#[test]
fn escape_cancels_the_rename_field_before_closing_the_edit_card() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.open = false;
    panel.open_edit_card("MY PIANO");
    panel.sampler_edit.as_mut().expect("open").renaming = Some("X".to_string());
    assert!(acid_app::ui::dispatch::escape(&mut panel, &shared));
    assert!(panel.sampler_edit.is_some(), "the card stays up");
    assert!(
        panel
            .sampler_edit
            .as_ref()
            .expect("open")
            .renaming
            .is_none(),
        "Escape cancels the field first"
    );
    assert_eq!(
        panel.device_request, None,
        "a field cancel asks main for nothing"
    );
    assert!(acid_app::ui::dispatch::escape(&mut panel, &shared));
    assert!(
        panel.sampler_edit.is_none(),
        "the next Escape closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "closing the card asks main to cancel the draft"
    );
}

#[test]
fn dragging_the_start_handle_moves_the_start() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let len = 96_000;
    let from = Pos2::new(layout.x_of(0.4 * 48_000.0, len), layout.wave.center().y);
    let target = 0.9 * 48_000.0;
    let to = Pos2::new(layout.x_of(target, len), layout.wave.center().y);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(from)],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(from, Modifiers::default())],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(to)],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(to)],
    ));
    let request = panel
        .device_request
        .take()
        .expect("the drag commits on release");
    let Request::TrimZone { zone, region } = request else {
        panic!("the drag asked for a trim, not {request:?}");
    };
    assert_eq!(zone, 0);
    assert!(
        (region.start - target).abs() < 10.0,
        "the start handle followed the pointer: {} vs {target}",
        region.start
    );
    assert_eq!(
        region.clamped(len),
        region,
        "the committed region is clamped"
    );
}

#[test]
fn the_period_keys_move_by_one_period() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let old = panel
        .sampler_edit
        .as_ref()
        .expect("open")
        .preview
        .unwrap_or(shared.patch().expect("a patch").zones[0].region);
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Plus).center(),
    );
    let request = panel.device_request.take().expect("+ asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("+ asked for a trim: {request:?}");
    };
    let moved = (region.start - old.start).abs();
    assert!(
        (moved - 48_000.0 / 220.0).abs() < 1.0,
        "the handle moved one period of the 220 Hz root: {moved} samples"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Minus).center(),
    );
    let request = panel.device_request.take().expect("- asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("- asked for a trim: {request:?}");
    };
    assert!(
        (region.start - old.start).abs() < 1.0,
        "- moved the handle back one period: {} vs {}",
        region.start,
        old.start
    );
}

#[test]
fn snap_moves_a_loop_handle_to_a_rising_crossing() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    // Park the loop start mid-slope, clear of the region's own handles.
    let mut zone_region = shared.patch().expect("a patch").zones[0].region;
    let parked = 0.6 * 48_000.0 + 50.0;
    zone_region.sustain = Some(Loop {
        start: parked,
        end: zone_region.sustain.expect("sustain").end,
    });
    let patch = Arc::new({
        let mut patch = (*shared.patch().expect("a patch")).clone();
        patch.zones[0].region = zone_region;
        patch
    });
    shared.set_patch(patch);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let handle_pos = Pos2::new(layout.x_of(parked, 96_000), layout.wave.center().y);
    click(&ctx, &mut panel, &shared, handle_pos);
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::SustainStart,
        "a click selected the loop handle"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Snap).center(),
    );
    let request = panel.device_request.take().expect("SNAP asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("SNAP asked for a trim: {request:?}");
    };
    let sustain = region.sustain.expect("the loop survives SNAP");
    let at = sustain.start.round() as usize;
    let sample = &shared.patch().expect("a patch").zones[0].sample;
    assert!(
        sample[at - 1] <= 0.0 && sample[at] > 0.0,
        "SNAP landed on a rising crossing at sample {at}: {} then {}",
        sample[at - 1],
        sample[at]
    );
    assert!(
        (sustain.start - parked).abs() <= 48_000.0 / 220.0,
        "SNAP stays within one period"
    );
}

#[test]
fn loop_toggles_without_losing_the_pair() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let pair = Loop {
        start: 0.6 * 48_000.0,
        end: 1.4 * 48_000.0,
    };
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Loop).center(),
    );
    let request = panel.device_request.take().expect("LOOP asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("LOOP asked for a trim: {request:?}");
    };
    assert_eq!(region.sustain, None, "the first LOOP makes it one-shot");
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Loop).center(),
    );
    let request = panel.device_request.take().expect("LOOP asks again");
    let Request::TrimZone { region, .. } = request else {
        panic!("LOOP asked for a trim: {request:?}");
    };
    assert_eq!(
        region.sustain,
        Some(pair),
        "the second LOOP restores the same pair"
    );
}

#[test]
fn dragging_commits_once_and_not_once_a_frame() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let from = Pos2::new(layout.x_of(0.4 * 48_000.0, 96_000), layout.wave.center().y);
    let to = Pos2::new(layout.x_of(0.9 * 48_000.0, 96_000), layout.wave.center().y);
    let mut asks = Vec::new();
    let mut step = |panel: &mut PanelState, events: Vec<Event>| {
        drop(run_frame(&ctx, screen(), panel, &shared, events));
        if let Some(request) = panel.device_request.take() {
            asks.push(request);
        }
    };
    step(&mut panel, vec![Event::PointerMoved(from)]);
    step(&mut panel, vec![press(from, Modifiers::default())]);
    for frame in 1..=10 {
        let t = frame as f32 / 10.0;
        let at = Pos2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        step(&mut panel, vec![Event::PointerMoved(at)]);
    }
    step(&mut panel, vec![release(to)]);
    assert_eq!(
        asks.len(),
        1,
        "ten frames of a held drag and one release ask for exactly one trim: {asks:?}"
    );
    assert!(matches!(asks[0], Request::TrimZone { .. }));
}

#[test]
fn the_edit_card_fits_the_smallest_window() {
    let window = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        acid_app::ui::theme::DESIGN_SIZE * 0.65,
    );
    let l = layout(window);
    let s = scale(window);
    let edit = sampler_panel::edit_layout(l.panel, s);
    assert!(
        l.panel.contains_rect(edit.area),
        "the edit card fits the panel at 0.65x: {:?} in {:?}",
        edit.area,
        l.panel
    );
    let mut leaves = vec![
        edit.title,
        edit.rename,
        edit.cancel,
        edit.save,
        edit.note_field,
        edit.preview,
        edit.add_zone,
        edit.delete_zone,
        edit.delete_patch,
        edit.low_value,
        edit.low_minus,
        edit.low_plus,
        edit.low_auto,
        edit.high_value,
        edit.high_minus,
        edit.high_plus,
        edit.high_auto,
        edit.root_value,
        edit.root_minus,
        edit.root_plus,
        edit.root_detect,
        edit.level_value,
        edit.level_minus,
        edit.level_plus,
        edit.wave,
        edit.time_field,
    ];
    leaves.extend(edit.zone_rows());
    leaves.extend(edit.key_rects());
    leaves.extend(edit.handle_key_rects());
    assert!(edit.zone_window.contains_rect(edit.zone_caption));
    for row in edit.zone_rows() {
        assert!(
            edit.zone_window.contains_rect(row),
            "a zone row escapes the zone window: {row:?} in {:?}",
            edit.zone_window
        );
    }
    assert_eq!(edit.zone_rows().count(), sampler_panel::ZONE_ROWS);
    for rect in &leaves {
        assert!(
            edit.area.contains_rect(*rect),
            "an edit rect escapes the card at 0.65x: {rect:?} in {:?}",
            edit.area
        );
        assert!(
            l.panel.contains_rect(*rect),
            "an edit rect escapes the panel at 0.65x: {rect:?}"
        );
    }
    for a in 0..leaves.len() {
        for b in a + 1..leaves.len() {
            assert!(
                !leaves[a].intersects(leaves[b]),
                "two edit rects overlap at 0.65x: {:?} over {:?}",
                leaves[a],
                leaves[b]
            );
        }
    }
    assert!(
        edit.wave.height() / s >= 120.0,
        "the wave keeps a usable height at 0.65x: {} design px",
        edit.wave.height() / s
    );
    assert!(
        edit.note_field.width() / s <= 160.0,
        "the NOTE field stays compact at 0.65x: {} design px",
        edit.note_field.width() / s
    );

    // Three zones under a long name: every painted text rect is inside the panel.
    let zones = vec![
        a_tone_zone(220.0, 0, 60, 1.0),
        a_tone_zone(440.0, 61, 100, 0.8),
        a_tone_zone(880.0, 101, 127, 0.5),
    ];
    let long_name = "A REALLY LONG PATCH NAME THAT MUST BE CUT";
    let (mut panel, shared) = a_edit_panel(long_name, zones);
    let ctx = Context::default();
    let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    for (rect, text) in painted_text_rects(&frame) {
        assert!(
            l.panel.contains_rect(rect),
            "the edit card paints {text:?} outside the panel at 0.65x: {rect:?}"
        );
    }
    let words = painted_text(&frame);
    assert!(
        words.iter().any(|line| line.contains("RENAME")),
        "RENAME is painted: {words:?}"
    );
    assert!(
        words.iter().any(|line| line.trim() == "CANCEL"),
        "CANCEL is painted: {words:?}"
    );
    assert!(
        words.iter().any(|line| line.trim() == "SAVE"),
        "SAVE is painted: {words:?}"
    );
    for handle in sampler_panel::Handle::ALL {
        assert!(
            words.iter().any(|line| line == handle.label()),
            "the {} handle key is painted: {words:?}",
            handle.label()
        );
    }
    assert!(
        words.iter().any(|line| line.trim() == "TIME"),
        "TIME is painted: {words:?}"
    );
    assert!(
        words.iter().filter(|line| line.trim() == "AUTO").count() >= 2,
        "both AUTO keys are painted: {words:?}"
    );
    for key in sampler_panel::TrimKey::ALL {
        assert!(
            words.iter().any(|line| line == key.label()),
            "the {} key is painted: {words:?}",
            key.label()
        );
    }
    for caption in ["RANGE", "ROOT", "LEVEL"] {
        assert!(
            words.iter().any(|line| line.contains(caption)),
            "{caption} is painted: {words:?}"
        );
    }
    assert!(
        words.iter().any(|line| line.trim() == "DETECT"),
        "DETECT is painted: {words:?}"
    );

    // Zero zones: the same card fits and still offers the add door.
    let (mut panel, shared) = a_edit_panel(long_name, Vec::new());
    let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    for (rect, text) in painted_text_rects(&frame) {
        assert!(
            l.panel.contains_rect(rect),
            "a zero-zone edit card paints {text:?} outside the panel at 0.65x: {rect:?}"
        );
    }
    let words = painted_text(&frame);
    assert!(words.iter().any(|line| line.contains("ADD A ZONE")));
    assert!(words.iter().any(|line| line.contains("RENAME")));
    assert!(words.iter().any(|line| line == "CLOSE"));
    assert!(
        !words.iter().any(|line| line.contains("ROOT")),
        "ROOT is absent with no zone to edit: {words:?}"
    );
    assert!(
        !words.iter().any(|line| line.contains("DETECT")),
        "DETECT is absent with no zone to edit: {words:?}"
    );
}

#[test]
fn reset_restores_the_region_the_import_recorded() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let zone = &shared.patch().expect("a patch").zones[0];
    let expected = acid_app::patch_library::imported_region(&zone.sample, 48_000.0, zone.root_hz);
    assert_ne!(expected, zone.region, "the fixture is already trimmed");
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Reset).center(),
    );
    let request = panel
        .device_request
        .take()
        .expect("RESET asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("RESET asked for a trim: {request:?}");
    };
    assert_eq!(
        region, expected,
        "RESET restores the region the import would record from the whole file"
    );
}

#[test]
fn the_trim_card_keeps_the_running_rate_when_the_stream_fails() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    shared.set_status(AudioStatus::Running {
        device: "test".to_string(),
        sample_rate: 44_100,
    });
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    shared.set_status(AudioStatus::Failed {
        reason: "device gone".to_string(),
    });
    let layout = trim_layout();
    let old = shared.patch().expect("a patch").zones[0].region;
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Plus).center(),
    );
    let request = panel.device_request.take().expect("+ asks for one trim");
    let Request::TrimZone { region, .. } = request else {
        panic!("+ asked for a trim: {request:?}");
    };
    let moved = (region.start - old.start).abs();
    assert!(
        (moved - 44_100.0 / 220.0).abs() < 1.0,
        "the period follows the rate the samples were compiled at, not 48 kHz: {moved} samples"
    );
}

#[test]
fn every_handle_in_the_catalogue_is_shown_when_it_applies() {
    let looped = Region {
        start: 0.0,
        end: 100.0,
        sustain: Some(Loop {
            start: 10.0,
            end: 80.0,
        }),
    };
    let shown: Vec<_> = sampler_panel::Handle::shown(looped).collect();
    assert_eq!(
        shown.len(),
        sampler_panel::Handle::ALL.len(),
        "a looped region shows every handle in the catalogue"
    );
    for handle in sampler_panel::Handle::ALL {
        assert!(shown.contains(&handle), "{handle:?} is not shown");
    }
    let one_shot = Region {
        sustain: None,
        ..looped
    };
    let shown: Vec<_> = sampler_panel::Handle::shown(one_shot).collect();
    assert_eq!(
        shown.len(),
        sampler_panel::Handle::ALL.len() - 2,
        "a one-shot region hides its two sustain handles"
    );
    for handle in shown {
        assert!(matches!(
            handle,
            sampler_panel::Handle::Start | sampler_panel::Handle::End
        ));
    }
}

#[test]
fn snap_cannot_collapse_a_region_or_drop_its_loop() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    // One isolated rising crossing at exactly sample 5000; nothing else rises in a period of it.
    let sample: Arc<[f32]> = (0..10_000)
        .map(|i| if i == 5_000 { 0.5 } else { -0.5 })
        .collect::<Vec<_>>()
        .into();
    let region = Region {
        start: 4_990.0,
        end: 5_000.0,
        sustain: Some(Loop {
            start: 4_995.0,
            end: 5_000.0,
        }),
    };
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: 220.0,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region,
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();

    panel.sampler_edit.as_mut().expect("open").handle = sampler_panel::Handle::Start;
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Snap).center(),
    );
    assert_eq!(
        panel.device_request, None,
        "SNAP with only the opposite boundary crossing cannot collapse the region"
    );

    panel.sampler_edit.as_mut().expect("open").handle = sampler_panel::Handle::SustainStart;
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Snap).center(),
    );
    assert_eq!(
        panel.device_request, None,
        "SNAP with only the loop end crossing cannot drop the sustain pair"
    );
}

#[test]
fn dragging_commits_at_the_release_position() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let from = Pos2::new(layout.x_of(0.4 * 48_000.0, 96_000), layout.wave.center().y);
    let middle = Pos2::new(layout.x_of(0.6 * 48_000.0, 96_000), layout.wave.center().y);
    let target = 0.8 * 48_000.0;
    let to = Pos2::new(layout.x_of(target, 96_000), layout.wave.center().y);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(from)],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(from, Modifiers::default())],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(middle)],
    ));
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(to), release(to)],
    ));
    let request = panel.device_request.take().expect("the release commits");
    let Request::TrimZone { region, .. } = request else {
        panic!("the drag asked for a trim: {request:?}");
    };
    assert!(
        (region.start - target).abs() < 10.0,
        "the commit uses the pointer position on the release frame: {} vs {target}",
        region.start
    );
}

#[test]
fn turning_the_loop_off_keeps_a_visible_selection() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    panel.sampler_edit.as_mut().expect("open").handle = sampler_panel::Handle::SustainStart;
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Loop).center(),
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::Start,
        "turning LOOP off moves the selection off a handle that is no longer shown"
    );
}

fn a_tone_zone(root_hz: f32, key_low: u8, key_high: u8, level: f32) -> acid_core::sampler::Zone {
    let len = (48_000.0 * 0.25) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| 0.5 * (core::f32::consts::TAU * root_hz * i as f32 / 48_000.0).sin())
        .collect::<Vec<_>>()
        .into();
    acid_core::sampler::Zone {
        sample,
        root_hz,
        key_low,
        key_high,
        level,
        region: Region::whole(len),
    }
}

/// A sampler playing one of the player's patches with the edit card open, at 48 kHz.
fn a_edit_panel(
    name: &str,
    zones: Vec<acid_core::sampler::Zone>,
) -> (PanelState, Arc<SharedState>) {
    let (mut panel, shared) = a_sampler();
    shared.set_status(AudioStatus::Running {
        device: "test".to_string(),
        sample_rate: 48_000,
    });
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: name.to_string(),
        zones,
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    panel.sampler_patches = vec![name.to_string()];
    panel.open_edit_card(name);
    (panel, shared)
}

fn edit_layout() -> sampler_panel::EditLayout {
    let l = layout(screen());
    sampler_panel::edit_layout(l.panel, scale(screen()))
}

#[test]
fn the_edit_card_lists_zones_and_selects_the_shared_zone() {
    let zones = vec![
        a_tone_zone(220.0, 0, 60, 1.0),
        a_tone_zone(440.0, 61, 100, 0.8),
        a_tone_zone(880.0, 101, 127, 0.5),
    ];
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    let at = |needle: &str| {
        text.iter()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} was not painted: {text:?}"))
    };
    let (one, two, three) = (at("ZONE 1"), at("ZONE 2"), at("ZONE 3"));
    assert!(
        one < two && two < three,
        "the zone rows paint in document order: {one}, {two}, {three}"
    );

    let layout = edit_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.zone_row(1).expect("the second row fits").center(),
    );
    assert_eq!(
        shared.zone(),
        1,
        "clicking the second zone row writes the shared ZONE atomic"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").zone,
        1,
        "the card follows the shared zone"
    );
}

#[test]
fn the_zone_list_scrolls_with_the_wheel() {
    let zones: Vec<_> = (0..5)
        .map(|index| {
            let root = 220.0 * 2f32.powf((index * 5) as f32 / 12.0);
            let low = index as u8 * 25;
            a_tone_zone(root, low, (low + 24).min(127), 1.0)
        })
        .collect();
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(panel.sampler_edit.as_ref().expect("open").scroll, 0);
    wheel_at(&ctx, &mut panel, &shared, layout.zone_window.center(), -6.0);
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").scroll,
        1,
        "a wheel over the zone window scrolls the list one row"
    );
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("ZONE 4")),
        "the scrolled window shows the fourth zone: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("ZONE 1  ")),
        "the first row scrolled out of the window: {text:?}"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.zone_row(0).expect("a row fits").center(),
    );
    assert_eq!(
        shared.zone(),
        1,
        "the first visible row after one scroll is document zone 2"
    );
}

#[test]
fn editing_a_key_edge_asks_for_one_boundary_change() {
    let zones = vec![
        a_tone_zone(220.0, 0, 60, 1.0),
        a_tone_zone(880.0, 61, 127, 1.0),
    ];
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));

    click(&ctx, &mut panel, &shared, layout.high_minus.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::SetZoneRange {
            zone: 0,
            edge: acid_app::patch_library::RangeEdge::High,
            key: Some(59),
        }),
        "HIGH - lowers the slot's high boundary by one key"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.device_request, None,
        "one click asks for one boundary change, not one a frame"
    );

    click(&ctx, &mut panel, &shared, layout.high_auto.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::SetZoneRange {
            zone: 0,
            edge: acid_app::patch_library::RangeEdge::High,
            key: None,
        }),
        "HIGH AUTO clears that edge's override"
    );

    // The first slot's low edge sits at the keyboard's fixed end.
    click(&ctx, &mut panel, &shared, layout.low_plus.center());
    assert_eq!(
        panel.device_request, None,
        "the first slot's low 0 cannot move"
    );

    // LOW on the second zone edits the previous pitch slot's high.
    shared.set_zone(1);
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, layout.low_plus.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::SetZoneRange {
            zone: 1,
            edge: acid_app::patch_library::RangeEdge::Low,
            key: Some(62),
        }),
        "LOW + asks for the new low edge, which moves the previous slot's high"
    );
    click(&ctx, &mut panel, &shared, layout.high_plus.center());
    assert_eq!(
        panel.device_request, None,
        "the last slot's high 127 is fixed"
    );
}

#[test]
fn root_and_level_steppers_ask_for_one_edit_per_press() {
    let zones = vec![a_tone_zone(220.0, 0, 127, 1.0)];
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));

    click(&ctx, &mut panel, &shared, layout.root_plus.center());
    let Some(Request::SetZoneRoot { zone, root_hz }) = panel.device_request.take() else {
        panic!("ROOT + asks for a root edit");
    };
    assert_eq!(zone, 0);
    let expected_up = 220.0 * 2f32.powf(1.0 / 12.0);
    assert!(
        (root_hz - expected_up).abs() < 0.01,
        "ROOT + moves a semitone up: {root_hz} vs {expected_up}"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.device_request, None,
        "one press is one request, not one a frame"
    );

    click(&ctx, &mut panel, &shared, layout.root_minus.center());
    let Some(Request::SetZoneRoot { root_hz, .. }) = panel.device_request.take() else {
        panic!("ROOT - asks for a root edit");
    };
    let expected_down = 220.0 * 2f32.powf(-1.0 / 12.0);
    assert!(
        (root_hz - expected_down).abs() < 0.01,
        "ROOT - moves a semitone down: {root_hz} vs {expected_down}"
    );

    click(&ctx, &mut panel, &shared, layout.level_minus.center());
    let Some(Request::SetZoneLevel { zone, level }) = panel.device_request.take() else {
        panic!("LEVEL - asks for a level edit");
    };
    assert_eq!(zone, 0);
    assert!(
        (level - 0.95).abs() < 1e-5,
        "LEVEL - steps by 5% from 100%: {level}"
    );
}

#[test]
fn detect_root_key_asks_for_one_detection_per_press() {
    let zones = vec![
        a_tone_zone(220.0, 0, 60, 1.0),
        a_tone_zone(880.0, 61, 127, 1.0),
    ];
    let (mut panel, shared) = a_edit_panel("MY PIANO", zones);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));

    click(&ctx, &mut panel, &shared, layout.root_detect.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::DetectZoneRoot { zone: 0 }),
        "DETECT asks for the selected zone's root"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.device_request, None,
        "one click asks for one detection, not one a frame"
    );

    shared.set_zone(1);
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, layout.root_detect.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::DetectZoneRoot { zone: 1 }),
        "DETECT follows the selected zone"
    );

    let tip = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        layout.root_detect.center(),
    )
    .join(" ");
    assert!(
        tip.contains("ROOT DETECT"),
        "DETECT's hover help titles it ROOT DETECT: {tip:?}"
    );
    assert!(
        tip.contains("playback region"),
        "DETECT's hover help names the current playback region: {tip:?}"
    );
}

#[test]
fn deleting_a_zone_takes_two_clicks_and_leaves_the_wav() {
    let first = a_tone_zone(220.0, 0, 60, 1.0);
    let second = a_tone_zone(880.0, 61, 127, 1.0);
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![first.clone(), second.clone()]);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));

    click(&ctx, &mut panel, &shared, layout.delete_zone.center());
    assert_eq!(
        panel.device_request, None,
        "the first click only arms DELETE ZONE"
    );
    assert!(
        panel.sampler_edit.as_ref().expect("open").delete_zone_armed,
        "the key says it is armed"
    );
    assert!(panel.sampler_edit.is_some(), "the card stays up");

    click(&ctx, &mut panel, &shared, layout.delete_zone.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::RemoveZone { zone: 0 }),
        "the second click removes the selected zone"
    );
    assert!(
        panel.sampler_edit.is_some(),
        "the card stays open on removal"
    );

    // The answer publishes the remaining zone; the card still offers the last removal.
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: vec![second],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    run_on(&ctx, &mut panel, &shared, vec![]);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(text.iter().any(|line| line.contains("ZONE 1")), "{text:?}");
    assert!(!text.iter().any(|line| line.contains("ZONE 2")), "{text:?}");

    click(&ctx, &mut panel, &shared, layout.delete_zone.center());
    assert_eq!(panel.device_request, None, "the last zone arms first");
    click(&ctx, &mut panel, &shared, layout.delete_zone.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::RemoveZone { zone: 0 }),
        "the last removal is not refused"
    );

    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "MY PIANO".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(
        panel.sampler_edit.is_some(),
        "a zero-zone patch keeps the card"
    );
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        painted_text(&frame)
            .iter()
            .any(|line| line.contains("ADD A ZONE")),
        "a silent patch still has the add door"
    );
}

#[test]
fn the_edit_card_lists_a_zero_zone_patch_and_accepts_a_zone() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", Vec::new());
    let ctx = Context::default();
    let layout = edit_layout();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line.contains("ADD A ZONE")),
        "a zero-zone patch still offers ADD A ZONE: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("ZONE 1")),
        "there are no zone rows: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.trim() == "RANGE"),
        "RANGE is absent with no zone to edit: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("ROOT")),
        "ROOT is absent with no zone to edit: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("DETECT")),
        "DETECT is absent with no zone to edit: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line.contains("LEVEL")),
        "LEVEL is absent with no zone to edit: {text:?}"
    );
    assert!(
        !text
            .iter()
            .any(|line| line == "SNAP" || line == "LOOP" || line == "RESET"),
        "the trim keys are absent with no zone to edit: {text:?}"
    );
    click(&ctx, &mut panel, &shared, layout.delete_zone.center());
    assert_eq!(
        panel.device_request, None,
        "DELETE ZONE does nothing with no zone to remove"
    );
    click(&ctx, &mut panel, &shared, layout.add_zone.center());
    assert!(
        panel.sample_browser.open,
        "ADD A ZONE opens the sample browser"
    );
    assert!(
        panel.sample_browser.dir.is_dir(),
        "the browser starts on an existing folder: {:?}",
        panel.sample_browser.dir
    );
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::DraftZone),
        "the door remembers which draft zone opened it"
    );
    assert_eq!(
        panel.device_request, None,
        "the browser is the door; the face asks main for no dialog"
    );
    assert!(
        panel.sampler_edit.is_none(),
        "the browser replaces the edit card without cancelling the draft"
    );
}

/// A file chosen in the browser `+ ADD A ZONE` opened stages a zone into the open draft through the existing staging body.
#[test]
fn a_chosen_file_stages_a_zone_into_the_open_draft_from_the_browser() {
    const RATE: f32 = 48_000.0;
    let root = tempfile::tempdir().unwrap();
    let patches = root.path().join("patches");
    let samples = root.path().join("samples");
    std::fs::create_dir(&samples).unwrap();
    let tone_samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(samples.join("piano.wav"), wav::encode(&tone_samples, RATE)).unwrap();
    std::fs::write(samples.join("extra.wav"), wav::encode(&tone_samples, RATE)).unwrap();
    let imported =
        patch_library::import_sample(&samples.join("piano.wav"), &patches, RATE, Tone::LAUNCH)
            .expect("an import for the draft");
    assert_eq!(imported.name, "PIANO");
    let (mut draft, _) = patch_library::open_draft(&patches, "PIANO", RATE).expect("a draft opens");

    let (mut panel, shared) = a_edit_panel("PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let edit = edit_layout();
    click(&ctx, &mut panel, &shared, edit.add_zone.center());
    assert!(panel.sample_browser.open, "ADD A ZONE opens the browser");

    // Point the door's browser at the fixture folder, then pick and LOAD the file the way a player would.
    panel.sample_browser.dir = samples.clone();
    panel.sample_browser.refresh = true;
    sample_browser::service(&mut panel, Some(RATE));
    let l = layout(screen());
    let browser = sample_browser::rows(
        l.panel,
        scale(screen()),
        &samples,
        &panel.sample_browser.starts,
    );
    let index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "extra.wav")
        .expect("the fixture is listed");
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        browser.entries[index].center(),
        Modifiers::NONE,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        browser.load.center(),
        Modifiers::NONE,
    );
    let path = panel
        .sample_browser
        .loaded
        .take()
        .expect("LOAD hands the chosen path back");
    assert_eq!(path, samples.join("extra.wav"));
    let door = panel.sample_door.take();
    assert_eq!(
        door,
        Some(SampleDoor::DraftZone),
        "the draft-zone door stays recorded, got {door:?}"
    );

    // The body `main` runs on that path: stage it into the open draft as a new zone.
    let added = patch_library::draft_stage_zone(&mut draft, &path, RATE)
        .expect("the chosen file stages a zone");
    assert_eq!(added.patch.zones.len(), 2);
    assert_eq!(draft.document.zones.len(), 2);
    assert_eq!(draft.staged, vec!["extra.wav".to_string()]);
    assert!(draft.dirty);
}

#[test]
fn leaving_the_card_while_renaming_discards_the_draft() {
    let shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    let mut panel = a_card_with(&shared, &["MY PIANO"]);
    panel.patch_card.open = false;
    panel.open_edit_card("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let s = scale(screen());
    let l = sampler_panel::edit_layout(layout(screen()).panel, s);
    click(&ctx, &mut panel, &shared, l.rename.center());
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    click(&ctx, &mut panel, &shared, l.rename_field.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text(" 2".to_string())],
    );
    // Clicking outside takes the field's focus and closes the card: the whole-card draft is discarded, so the pending
    // rename is not committed and main is asked to cancel the draft.
    click(&ctx, &mut panel, &shared, Pos2::new(4.0, 4.0));
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "closing from outside cancels the draft instead of committing the typed rename"
    );
    assert!(panel.sampler_edit.is_none(), "the card closes from outside");
}

#[test]
fn save_and_cancel_ask_for_the_draft_actions() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    let layout = edit_layout();
    let clean = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&clean);
    assert!(
        text.iter().any(|line| line.trim() == "SAVE"),
        "SAVE is painted: {text:?}"
    );
    assert!(
        text.iter().any(|line| line.trim() == "CANCEL"),
        "CANCEL is painted: {text:?}"
    );
    let clean_fill = painted_rects(&clean)
        .into_iter()
        .find(|(rect, _)| *rect == layout.save)
        .map(|(_, fill)| fill)
        .expect("the SAVE key has a face");
    panel.sampler_edit.as_mut().expect("open").dirty = true;
    let dirty = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let dirty_fill = painted_rects(&dirty)
        .into_iter()
        .find(|(rect, _)| *rect == layout.save)
        .map(|(_, fill)| fill)
        .expect("the SAVE key has a face");
    assert_ne!(
        clean_fill, dirty_fill,
        "SAVE is lit while the draft is dirty"
    );

    click(&ctx, &mut panel, &shared, layout.save.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::SavePatch),
        "SAVE asks main to save the draft once"
    );
    assert!(panel.sampler_edit.is_some(), "SAVE keeps the card open");

    click(&ctx, &mut panel, &shared, layout.cancel.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "CANCEL asks main to cancel the draft"
    );
    assert!(panel.sampler_edit.is_none(), "CANCEL closes the card");
}

#[test]
fn closing_the_edit_card_asks_main_to_cancel_the_draft() {
    let ctx = Context::default();

    // CLOSE key.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = edit_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Close).center(),
    );
    assert!(panel.sampler_edit.is_none(), "CLOSE closes the card");
    assert_eq!(panel.device_request.take(), Some(Request::CancelPatch));

    // Outside click.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    click(&ctx, &mut panel, &shared, Pos2::new(4.0, 4.0));
    assert!(
        panel.sampler_edit.is_none(),
        "an outside click closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "an outside click asks main to cancel the draft"
    );

    // Escape, not in a field.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    assert!(acid_app::ui::dispatch::escape(&mut panel, &shared));
    assert!(panel.sampler_edit.is_none(), "Escape closes the card");
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "Escape asks main to cancel the draft"
    );

    // Published-patch mismatch.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "OTHER".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        panel.sampler_edit.is_none(),
        "a changed published patch closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "a mismatch asks main to cancel the draft"
    );

    // Escape in the rename field only cancels the field.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    panel.sampler_edit.as_mut().expect("open").renaming = Some("X".to_string());
    assert!(acid_app::ui::dispatch::escape(&mut panel, &shared));
    assert!(
        panel.sampler_edit.is_some(),
        "the field cancel keeps the card"
    );
    assert_eq!(
        panel.device_request, None,
        "a field cancel asks main for nothing"
    );
}

#[test]
fn the_edit_card_closes_if_another_device_is_selected() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").device,
        1,
        "the card records the selected device's stable number"
    );
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    // Another sampler playing the same patch name: its stable number is what the guard reads.
    panel.strip.cells[0].number = 2;
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        panel.sampler_edit.is_none(),
        "a different selected device closes the card"
    );
    assert_eq!(
        panel.device_request.take(),
        Some(Request::CancelPatch),
        "a selected-device mismatch asks main to cancel the draft"
    );
}

fn note_key(key: eframe::egui::Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn previewing_a_typed_note_holds_while_preview_or_enter_is_held() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    let layout = edit_layout();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").preview_note,
        "C3",
        "the NOTE field opens on C3"
    );
    assert_eq!(shared.notes.last(), None, "nothing sounds before PREVIEW");

    // Holding PREVIEW down holds the note; releasing it stops the note.
    let at = layout.preview.center();
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    ));
    assert_eq!(shared.notes.last(), Some(48), "C3 is MIDI 48 on press");
    assert!(panel.preview_note.is_some(), "the preview is held");
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(
        shared.notes.last(),
        Some(48),
        "the note holds while PREVIEW is held"
    );
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(at)],
    ));
    assert_eq!(
        shared.notes.last(),
        None,
        "releasing PREVIEW stops the note"
    );
    assert!(panel.preview_note.is_none(), "the preview slot clears");

    // Enter in the NOTE field holds the note while Enter is down, and keeps the field focused.
    click(&ctx, &mut panel, &shared, layout.note_field.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::Enter, true)],
    );
    assert_eq!(
        shared.notes.last(),
        Some(48),
        "Enter in the NOTE field starts the preview"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.notes.last(),
        Some(48),
        "the note holds while Enter is held"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::End, true)],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("4".to_string())],
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").preview_note,
        "C34",
        "the NOTE field keeps focus after Enter"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::Enter, false)],
    );
    assert_eq!(shared.notes.last(), None, "releasing Enter stops the note");
    assert!(panel.preview_note.is_none());

    // Closing the card while a preview is held releases it immediately.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    ));
    assert_eq!(shared.notes.last(), Some(48));
    panel.close_edit_card();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert_eq!(
        shared.notes.last(),
        None,
        "closing the card releases the held preview"
    );
    run_on(&ctx, &mut panel, &shared, vec![release(at)]);

    // Invalid text is a notice and plays nothing.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    panel.sampler_edit.as_mut().expect("open").preview_note = "H9".to_string();
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    ));
    assert_eq!(shared.notes.last(), None, "an invalid note plays nothing");
    let notice = panel.notice_now(std::time::Instant::now()).unwrap_or("");
    assert!(
        notice.contains("not a note name"),
        "invalid text is a notice: {notice:?}"
    );
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(at)],
    ));
}

#[test]
fn keyboard_keys_preview_while_the_edit_card_is_open() {
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(panel.sampler_edit.is_some(), "the edit card is open");

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::A, true)],
    );
    assert!(
        shared.notes.last().is_some(),
        "a keyboard key sounds the published draft while the card is open"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::A, false)],
    );
    assert_eq!(
        shared.notes.last(),
        None,
        "the key release removes what the press added"
    );

    // With a text field focused, the same key types instead of sounding.
    let layout = edit_layout();
    click(&ctx, &mut panel, &shared, layout.note_field.center());
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::A, true)],
    );
    assert_eq!(
        shared.notes.last(),
        None,
        "typing in the NOTE field does not play a note"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::A, false)],
    );
}

#[test]
fn a_preview_is_released_on_the_device_it_started_on_after_a_device_switch() {
    let (mut panel, old_shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &old_shared, vec![]));
    let layout = edit_layout();
    let at = layout.preview.center();
    run_on(&ctx, &mut panel, &old_shared, vec![Event::PointerMoved(at)]);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &old_shared,
        vec![press(at, Modifiers::default())],
    ));
    assert_eq!(old_shared.notes.last(), Some(48), "C3 is held on device 1");
    let new_shared = Arc::new(SharedState::for_kind(DeviceKind::Sampler));
    panel.strip.cells[0].number = 2;
    drop(run_frame(&ctx, screen(), &mut panel, &new_shared, vec![]));
    assert!(
        panel.sampler_edit.is_none(),
        "selecting another device closes the card"
    );
    assert_eq!(
        panel.take_preview_release(),
        Some((1, 48)),
        "the release names the device the preview started on"
    );
}

#[test]
fn clicking_inside_the_edit_card_does_not_close_it() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(&ctx, &mut panel, &shared, layout.title.center());
    assert!(
        panel.sampler_edit.is_some(),
        "a click on the title text leaves the card up"
    );
    assert_eq!(panel.device_request, None, "and asks nothing of main");
    click(&ctx, &mut panel, &shared, layout.wave.center());
    assert!(
        panel.sampler_edit.is_some(),
        "a click on the wave background leaves the card up"
    );
    assert_eq!(
        panel.device_request, None,
        "and a non-editable section asks nothing"
    );
    click(&ctx, &mut panel, &shared, Pos2::new(4.0, 4.0));
    assert!(
        panel.sampler_edit.is_none(),
        "an outside click still closes the card"
    );
    assert_eq!(panel.device_request.take(), Some(Request::CancelPatch));
}

#[test]
fn handle_keys_select_the_sustain_loop_and_typed_time_moves_it() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();

    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainStart)
            .center(),
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::SustainStart,
        "the SUS START key selects the sustain start handle"
    );
    assert_eq!(
        panel.device_request, None,
        "selecting a handle asks for no trim"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainEnd)
            .center(),
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::SustainEnd,
        "the SUS END key selects the sustain end handle"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainStart)
            .center(),
    );

    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("0.700".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::Enter, true)],
    );
    let request = panel.device_request.take().expect("a trim request");
    let Request::TrimZone { zone, region } = request else {
        panic!("expected a trim request, got {request:?}");
    };
    assert_eq!(zone, 0);
    let sustain = region.sustain.expect("the sustain loop stays on");
    assert!(
        (sustain.start - 0.700 * 48_000.0).abs() <= 1.0,
        "typed sustain start: {}",
        sustain.start
    );
    assert!(
        (sustain.end - 1.400 * 48_000.0).abs() <= 1.0,
        "the other sustain edge stays: {}",
        sustain.end
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::SustainStart
    );

    // Invalid text is a notice and asks for nothing.
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time = "nope".to_string();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![note_key(eframe::egui::Key::Enter, true)],
    );
    assert_eq!(
        panel.device_request, None,
        "an invalid time asks for no trim"
    );
    let notice = panel.notice_now(std::time::Instant::now()).unwrap_or("");
    assert!(
        notice.contains("not a time in seconds"),
        "invalid time is a notice: {notice:?}"
    );

    // A one-shot region ignores the sustain handle keys until LOOP turns the loop on.
    let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainStart)
            .center(),
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::Start,
        "a one-shot region has no sustain handle to select"
    );
}

#[test]
fn typing_time_then_clicking_a_trim_key_applies_both() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("0.600".to_string())],
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Minus).center(),
    );
    let request = panel.device_request.take().expect("a trim request");
    let Request::TrimZone { region, .. } = request else {
        panic!("expected a trim request, got {request:?}");
    };
    let expected = 0.600 * 48_000.0 - 48_000.0 / 220.0;
    assert!(
        (region.start - expected).abs() <= 2.0,
        "typed time then '-' moves start to {expected} samples, got {}",
        region.start
    );
}

#[test]
fn typing_time_then_clicking_save_commits_and_saves() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("0.500".to_string())],
    );
    let at = layout.save.center();
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    let mut asks = Vec::new();
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    ));
    if let Some(request) = panel.device_request.take() {
        asks.push(request);
    }
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(at)],
    ));
    if let Some(request) = panel.device_request.take() {
        asks.push(request);
    }
    run_on(&ctx, &mut panel, &shared, vec![]);
    if let Some(request) = panel.device_request.take() {
        asks.push(request);
    }
    assert_eq!(
        asks.len(),
        2,
        "the commit and the SAVE both arrive: {asks:?}"
    );
    match &asks[0] {
        Request::TrimZone { region, .. } => {
            assert!((region.start - 0.500 * 48_000.0).abs() <= 1.0);
        }
        other => panic!("expected the TIME commit first, got {other:?}"),
    }
    assert_eq!(
        asks[1],
        Request::SavePatch,
        "the SAVE click follows the committed trim"
    );
}

#[test]
fn typing_time_then_holding_preview_does_not_leave_the_note_stuck() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("0.500".to_string())],
    );
    let at = layout.preview.center();
    run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![press(at, Modifiers::default())],
    ));
    assert_eq!(shared.notes.last(), Some(48), "PREVIEW starts while held");
    drop(run_frame(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        vec![release(at)],
    ));
    assert_eq!(
        shared.notes.last(),
        None,
        "releasing PREVIEW stops the note even when TIME commits in the same frame"
    );
}

#[test]
fn clicking_a_handle_key_keeps_the_typed_time() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainStart)
            .center(),
    );
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    panel.sampler_edit.as_mut().expect("open").trim_time.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("0.700".to_string())],
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainEnd)
            .center(),
    );
    let request = panel
        .device_request
        .take()
        .expect("the typed time commits before the selection moves");
    let Request::TrimZone { region, .. } = request else {
        panic!("expected a trim request, got {request:?}");
    };
    let sustain = region.sustain.expect("sustain stays on");
    assert!(
        (sustain.start - 0.700 * 48_000.0).abs() <= 1.0,
        "the typed sustain start: {}",
        sustain.start
    );
    assert_eq!(
        panel.sampler_edit.as_ref().expect("open").handle,
        sampler_panel::Handle::SustainEnd,
        "and the clicked handle is selected"
    );
}

#[test]
fn visiting_time_without_editing_does_not_trim_or_dirty() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    let mut region = shared.patch().expect("a patch").zones[0].region;
    // A sub-millisecond sample position: 12312 / 48000 = 0.2565 s, displayed as 0.257.
    region.start = 12_312.0;
    panel.sampler_edit.as_mut().expect("open").preview = Some(region);
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    click(&ctx, &mut panel, &shared, layout.time_field.center());
    click(&ctx, &mut panel, &shared, layout.title.center());
    assert_eq!(
        panel.device_request, None,
        "visiting TIME and leaving without typing moves nothing"
    );
    let edit = panel.sampler_edit.as_ref().expect("open");
    assert_eq!(edit.preview, Some(region), "the handle stays where it was");
    assert!(!edit.dirty, "and no edit is marked");
}

#[test]
fn keyboard_card_doors_cancel_an_open_edit_draft() {
    let keys = [
        eframe::egui::Key::F1,
        eframe::egui::Key::F2,
        eframe::egui::Key::F3,
    ];
    for key in keys {
        let (mut panel, shared) = a_edit_panel("MY PIANO", vec![a_tone_zone(220.0, 0, 127, 1.0)]);
        let mut bank = acid_core::bank::PatternBank::new_empty();
        acid_app::ui::dispatch::handle(
            acid_app::ui::dispatch::KeyPress {
                key,
                shift: false,
                ctrl: false,
            },
            &mut panel,
            &shared,
            &mut bank,
        );
        assert!(
            panel.sampler_edit.is_none(),
            "{key:?} puts the edit card away"
        );
        assert_eq!(
            panel.device_request,
            Some(Request::CancelPatch),
            "{key:?} asks main to cancel the draft it closed"
        );
    }
}

#[test]
fn a_sustain_loop_can_start_at_the_end_point_and_run_to_the_sample_end() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    drop(run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    let layout = trim_layout();
    let set_time = |panel: &mut PanelState, text: &str| {
        click(&ctx, panel, &shared, layout.time_field.center());
        panel.sampler_edit.as_mut().expect("open").trim_time.clear();
        run_on(&ctx, panel, &shared, vec![Event::Text(text.to_string())]);
        run_on(
            &ctx,
            panel,
            &shared,
            vec![note_key(eframe::egui::Key::Enter, true)],
        );
        let request = panel.device_request.take().expect("typed time commits");
        run_on(
            &ctx,
            panel,
            &shared,
            vec![note_key(eframe::egui::Key::Enter, false)],
        );
        let Request::TrimZone { region, .. } = request else {
            panic!("expected a trim request, got {request:?}");
        };
        region
    };

    // Playback ends at 1.000 s; the sustain starts at that end point and runs to the sample end.
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.handle_key(sampler_panel::Handle::End).center(),
    );
    let region = set_time(&mut panel, "1.000");
    assert!((region.end - 1.000 * 48_000.0).abs() <= 1.0);
    assert!((region.start - 0.400 * 48_000.0).abs() <= 1.0);
    let sustain = region.sustain.expect("the existing loop survives");
    assert!((sustain.start - 0.600 * 48_000.0).abs() <= 1.0);
    assert!(
        (sustain.end - 1.400 * 48_000.0).abs() <= 1.0,
        "the loop end stays independent of the playback end: {}",
        sustain.end
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainStart)
            .center(),
    );
    let region = set_time(&mut panel, "1.000");
    let sustain = region.sustain.expect("sustain start at the end point");
    assert!((sustain.start - 1.000 * 48_000.0).abs() <= 1.0);
    assert!((sustain.end - 1.400 * 48_000.0).abs() <= 1.0);
    assert!((region.end - 1.000 * 48_000.0).abs() <= 1.0);

    click(
        &ctx,
        &mut panel,
        &shared,
        layout
            .handle_key(sampler_panel::Handle::SustainEnd)
            .center(),
    );
    let region = set_time(&mut panel, "1.900");
    let sustain = region.sustain.expect("sustain end at the sample end");
    assert!((sustain.start - 1.000 * 48_000.0).abs() <= 1.0);
    assert!((sustain.end - 1.900 * 48_000.0).abs() <= 1.0);
    assert!((region.start - 0.400 * 48_000.0).abs() <= 1.0);
    assert!((region.end - 1.000 * 48_000.0).abs() <= 1.0);
}

#[test]
fn mash_rolls_a_sound_region_within_the_sample() {
    let len = 96_000usize;
    let max = len as f32;
    let quarter = (len / 4).max(1) as f32;
    let eighth = (len / 8).max(1) as f32;
    let half = (len / 2).max(1) as f32;
    let mut saw_loop = false;
    let mut saw_one_shot = false;
    for seed in 1..=200u64 {
        let region = sampler_panel::mashed_region(len, seed);
        assert!(region.start >= 0.0 && region.end <= max);
        assert!(region.start < region.end, "seed {seed}: {region:?}");
        assert!(
            region.start < half,
            "seed {seed}: starts in the body, not the tail: {region:?}"
        );
        assert!(
            region.end - region.start >= quarter - 1.0,
            "seed {seed}: the region keeps at least a quarter of the file: {region:?}"
        );
        assert_eq!(
            region,
            region.clamped(len),
            "seed {seed}: the rolled region holds every invariant"
        );
        if let Some(sustain) = region.sustain {
            saw_loop = true;
            assert!(sustain.start >= 0.0 && sustain.end <= max);
            assert!(sustain.start < half);
            assert!(
                sustain.end - sustain.start >= eighth - 1.0,
                "seed {seed}: the loop keeps an audible span: {sustain:?}"
            );
        } else {
            saw_one_shot = true;
        }
        assert_eq!(
            region,
            sampler_panel::mashed_region(len, seed),
            "seed {seed}: MASH is seeded and reproducible"
        );
    }
    assert!(saw_loop, "some rolls loop");
    assert!(saw_one_shot, "and some roll one-shot");
}

#[test]
fn mash_tiny_and_empty_samples_stay_valid() {
    for len in [0usize, 1, 2, 3, 7] {
        let half = (len / 2).max(1) as f32;
        for seed in 1..=20u64 {
            let region = sampler_panel::mashed_region(len, seed);
            if len == 0 {
                assert_eq!(region, Region::whole(0));
                continue;
            }
            assert!(region.start >= 0.0 && region.end <= len as f32);
            assert!(
                region.start < region.end,
                "len {len} seed {seed}: {region:?}"
            );
            assert!(region.start < half, "len {len} seed {seed}: {region:?}");
            assert_eq!(region, region.clamped(len));
            if let Some(sustain) = region.sustain {
                assert!(sustain.start >= 0.0 && sustain.end <= len as f32);
                assert!(sustain.start < sustain.end);
                assert!(sustain.start < half);
            }
        }
    }
}

#[test]
fn mash_button_rolls_a_trim_in_the_edit_card() {
    let (mut panel, shared) = a_trim_panel("MY PIANO");
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let words = painted_text(&frame);
    assert!(
        words.iter().any(|line| line.trim() == "MASH"),
        "MASH is painted in the trim row: {words:?}"
    );
    let layout = trim_layout();
    let old = shared.patch().expect("a patch").zones[0].region;
    click(
        &ctx,
        &mut panel,
        &shared,
        layout.key(sampler_panel::TrimKey::Mash).center(),
    );
    let request = panel.device_request.take().expect("MASH asks for a trim");
    let Request::TrimZone { zone, region } = request else {
        panic!("expected a trim request, got {request:?}");
    };
    assert_eq!(zone, 0);
    assert_ne!(region, old, "MASH changes the region");
    assert_eq!(
        region,
        region.clamped(96_000),
        "the rolled region holds every invariant"
    );
    assert!(region.end - region.start >= 0.25 * 96_000.0 - 1.0);
    assert!(region.start < 0.5 * 96_000.0);
    let edit = panel
        .sampler_edit
        .as_ref()
        .expect("the edit card stays open");
    assert_eq!(
        edit.preview,
        Some(region),
        "MASH previews the rolled region"
    );
    assert_eq!(
        edit.last_loop, region.sustain,
        "MASH remembers the rolled sustain pair"
    );
}

/// An acid panel, beside the sampler helper above, for the "Acid ignores length" case.
fn an_acid() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "ACID 1".to_string(),
        kind: DeviceKind::Acid,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    (panel, shared)
}

fn step_with(index: usize, step: Step) -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    pattern.steps[index] = step;
    Arc::new(pattern)
}

/// Drag step key `index` from its centre by `(dx, dy)` pixels through `draw_panel`.
fn drag_step_by(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    index: usize,
    dx: f32,
    dy: f32,
    mods: Modifiers,
) {
    let cells = acid_app::ui::layout::step_cells(layout(screen()).steps, panel.pattern.len());
    let from = cells[index].center();
    let to = Pos2::new(from.x + dx, from.y + dy);
    if mods != Modifiers::default() {
        run_on(ctx, panel, shared, vec![Event::ModifiersChanged(mods)]);
    }
    run_on(ctx, panel, shared, vec![Event::PointerMoved(from)]);
    run_on(ctx, panel, shared, vec![press(from, mods)]);
    for step in 1..=3 {
        let at = Pos2::new(
            from.x + dx * step as f32 / 3.0,
            from.y + dy * step as f32 / 3.0,
        );
        run_on(ctx, panel, shared, vec![Event::PointerMoved(at)]);
    }
    run_on(ctx, panel, shared, vec![release(to)]);
}

#[test]
fn dragging_a_lit_sampler_step_sideways_sets_its_length_and_clamps_at_the_bar() {
    let ctx = Context::default();
    let (mut panel, shared) = a_sampler();
    shared.set_pattern(step_with(2, Step::note(Pitch::C, 2)));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let cells = acid_app::ui::layout::step_cells(layout(screen()).steps, 16);
    let key_width = cells[2].width();

    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        2,
        3.0 * key_width,
        0.0,
        Modifiers::default(),
    );
    let step = shared.pattern().steps[2];
    assert_eq!(step.length, 4, "three cells right of length one is four");
    assert_eq!(
        (step.pitch, step.octave_offset),
        (Pitch::C, 2),
        "the sideways drag did not repitch it"
    );

    // A step near the right wall clamps to the cells left in the bar.
    shared.set_step(14, Step::note(Pitch::E, 2));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        14,
        10.0 * key_width,
        0.0,
        Modifiers::default(),
    );
    assert_eq!(
        shared.pattern().steps[14].length,
        2,
        "two cells left in a sixteen-step bar"
    );
}

#[test]
fn a_sideways_drag_does_not_repitch_and_a_vertical_drag_does() {
    let ctx = Context::default();
    let (mut panel, shared) = a_sampler();
    shared.set_pattern(step_with(2, Step::note(Pitch::C, 2)));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let cells = acid_app::ui::layout::step_cells(layout(screen()).steps, 16);
    let key_width = cells[2].width();

    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        2,
        2.0 * key_width,
        0.0,
        Modifiers::default(),
    );
    let sideways = shared.pattern().steps[2];
    assert_eq!((sideways.pitch, sideways.octave_offset), (Pitch::C, 2));
    assert_eq!(sideways.length, 3);

    shared.set_step(2, Step::note(Pitch::C, 2));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        2,
        0.0,
        -24.0,
        Modifiers::default(),
    );
    let vertical = shared.pattern().steps[2];
    assert_eq!(
        (vertical.pitch, vertical.octave_offset),
        (Pitch::D, 2),
        "two semitones up from C2"
    );
    assert_eq!(vertical.length, 1, "a pitch drag leaves the length alone");
}

#[test]
fn shift_drag_is_still_fine_pitch_on_a_sampler() {
    let ctx = Context::default();
    let (mut panel, shared) = a_sampler();
    shared.set_pattern(step_with(2, Step::note(Pitch::C, 2)));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    drag_step_by(&ctx, &mut panel, &shared, 2, 0.0, -48.0, shift);
    let step = shared.pattern().steps[2];
    assert_eq!(
        (step.pitch, step.octave_offset),
        (Pitch::CSharp, 2),
        "forty-eight pixels with shift is one semitone"
    );
    assert_eq!(step.length, 1, "and the length is untouched");
}

#[test]
fn an_acid_step_row_does_not_change_length_sideways() {
    let ctx = Context::default();
    let (mut panel, shared) = an_acid();
    shared.set_pattern(step_with(2, Step::note(Pitch::C, 2)));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let cells = acid_app::ui::layout::step_cells(layout(screen()).steps, 16);
    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        2,
        4.0 * cells[2].width(),
        0.0,
        Modifiers::default(),
    );
    let step = shared.pattern().steps[2];
    assert_eq!(step.length, 1, "the 303 ignores lengths");
    assert_eq!(
        (step.pitch, step.octave_offset),
        (Pitch::C, 2),
        "and a sideways drag did not repitch it either"
    );
}

#[test]
fn a_rested_step_is_not_lengthened_by_a_sideways_drag() {
    let ctx = Context::default();
    let (mut panel, shared) = a_sampler();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let cells = acid_app::ui::layout::step_cells(layout(screen()).steps, 16);
    drag_step_by(
        &ctx,
        &mut panel,
        &shared,
        2,
        3.0 * cells[2].width(),
        0.0,
        Modifiers::default(),
    );
    let step = shared.pattern().steps[2];
    assert_eq!(
        step.length, 1,
        "a rest uses the pitch axis, so a sideways drag never lengthens it"
    );
    assert_eq!(
        (step.pitch, step.octave_offset),
        (Pitch::C, 0),
        "the sideways drag did not repitch it either"
    );
    assert!(
        step.on,
        "a sideways drag on a rest is a pitch drag, which brings it in at its stored pitch"
    );
}

#[test]
fn the_step_length_tail_paints_across_the_keys_it_covers() {
    let ctx = Context::default();
    let (mut panel, shared) = a_sampler();
    shared.set_pattern(step_with(
        2,
        Step {
            length: 3,
            ..Step::note(Pitch::C, 2)
        },
    ));
    let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let l = layout(screen());
    let cells = acid_app::ui::layout::step_cells(l.steps, 16);
    let s = scale(screen());
    let tail = painted_rects(&output).into_iter().find(|(rect, colour)| {
        *colour == acid_app::ui::theme::BLACK.led_on
            && l.steps.contains_rect(*rect)
            && rect.height() <= 8.0 * s
            && rect.left() <= cells[2].left() + 1.0
            && rect.right() >= cells[4].right() - 1.0
    });
    assert!(
        tail.is_some(),
        "a thin bar spans steps 3–5 over the three keys: {:?}",
        painted_rects(&output)
            .into_iter()
            .filter(|(rect, _)| l.steps.contains_rect(*rect))
            .collect::<Vec<_>>()
    );
}

fn a_two_zone_sampler() -> (PanelState, Arc<SharedState>, Context) {
    let (panel, shared) = a_sampler();
    let zone = a_tone_zone(220.0, 0, 127, 1.0);
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "TWO ZONES".to_string(),
        zones: vec![zone.clone(), zone],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    (panel, shared, Context::default())
}

#[test]
fn the_zone_up_and_down_keys_step_and_wrap() {
    let (mut panel, shared, ctx) = a_two_zone_sampler();
    run(&ctx, &mut panel, &shared);
    let keys = acid_app::ui::stepper::layout_in(
        sampler_panel::zone_cell(&layout(screen())),
        layout(screen()).knobs.area.height(),
        scale(screen()),
    );
    assert_eq!(shared.zone(), 0);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.zone(), 1, "ZONE up steps to the next zone");
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.zone(), 0, "ZONE up at the last zone wraps to 01");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.zone(), 1, "ZONE down at 01 wraps to the last zone");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.zone(), 0, "ZONE down steps back");

    let solo = a_tone_zone(220.0, 0, 127, 1.0);
    shared.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "ONE ZONE".to_string(),
        zones: vec![solo],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    run(&ctx, &mut panel, &shared);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.zone(), 0, "a one-zone patch stays at 01");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.zone(), 0, "a one-zone patch stays at 01");
    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.zone(), 0, "a one-zone patch cycles nowhere");
}

#[test]
fn the_zone_selector_cycles_with_arrow_keys_when_selected() {
    let (mut panel, shared, ctx) = a_two_zone_sampler();
    run(&ctx, &mut panel, &shared);
    let keys = acid_app::ui::stepper::layout_in(
        sampler_panel::zone_cell(&layout(screen())),
        layout(screen()).knobs.area.height(),
        scale(screen()),
    );
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.zone(),
        0,
        "arrow keys leave the selector alone until it is selected"
    );

    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.zone(), 1);
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.zone(), 0, "up at the last zone wraps to 01");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.zone(), 1, "down at 01 wraps to the last zone");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.zone(), 0);

    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.zone(),
        1,
        "clicking an arrow still steps and selects"
    );
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.zone(),
        0,
        "the arrow key selection also drives the keyboard"
    );
}

// The live audio path: renderer blocks drive a sampler whose `STRETCH` toggle lives in the shared state.

#[test]
fn stretch_sampler_keeps_duration_across_keys() {
    let root = stretch_sampler_shared(DeviceKind::Sampler, true, 130.0);
    root.notes.press(60);
    let root_buf = render_audio(&root, 36_000);
    let root_len = last_audible(&root_buf, 1e-3);
    let root_hz = pitch_of(&root_buf);
    assert!(
        (root_hz - 600.0).abs() < 20.0,
        "the root key plays the file's 600 Hz, got {root_hz}"
    );
    assert!(
        root_len.abs_diff(24_000) <= 2_500,
        "the root key spans the half-second file, got {root_len}"
    );

    let high = stretch_sampler_shared(DeviceKind::Sampler, true, 130.0);
    high.notes.press(72);
    let high_buf = render_audio(&high, 36_000);
    let high_len = last_audible(&high_buf, 1e-3);
    let high_hz = pitch_of(&high_buf);
    assert!(
        (high_hz - 1_200.0).abs() < 40.0,
        "an octave up doubles the pitch to 1200 Hz, got {high_hz}"
    );
    assert!(
        high_len.abs_diff(root_len) <= 1_000,
        "STRETCH keeps the duration across keys: root {root_len}, high {high_len}"
    );

    let tape = stretch_sampler_shared(DeviceKind::Sampler, false, 130.0);
    tape.notes.press(72);
    let tape_buf = render_audio(&tape, 36_000);
    let tape_len = last_audible(&tape_buf, 1e-3);
    let tape_hz = pitch_of(&tape_buf);
    assert!(
        (tape_hz - 1_200.0).abs() < 40.0,
        "tape playback an octave up is 1200 Hz, got {tape_hz}"
    );
    assert!(
        tape_len + 6_000 < high_len,
        "with STRETCH off the octave-up note is shorter: tape {tape_len}, stretch {high_len}"
    );
}

#[test]
fn stretch_sampler_follows_tempo_without_repitching() {
    let duration_at = |bpm: f32| {
        let shared = stretch_sampler_shared(DeviceKind::Sampler, true, bpm);
        shared.notes.press(60);
        let buf = render_audio(&shared, 60_000);
        let hz = pitch_of(&buf);
        assert!(
            (hz - 600.0).abs() < 20.0,
            "bpm {bpm}: pitch must stay at 600 Hz, got {hz}"
        );
        last_audible(&buf, 1e-3)
    };
    let at_130 = duration_at(130.0);
    let at_260 = duration_at(260.0);
    let at_65 = duration_at(65.0);
    assert!(
        at_260.abs_diff(at_130 / 2) <= 1_500,
        "260 BPM halves the duration: 130 {at_130}, 260 {at_260}"
    );
    assert!(
        at_65.abs_diff(at_130 * 2) <= 2_000,
        "65 BPM doubles the duration: 130 {at_130}, 65 {at_65}"
    );
}

#[test]
fn sampler_stretch_off_stays_tape() {
    let root = stretch_sampler_shared(DeviceKind::Sampler, false, 130.0);
    assert!(!root.stretch(), "STRETCH is off");
    root.notes.press(60);
    let root_buf = render_audio(&root, 36_000);
    assert!(
        last_audible(&root_buf, 1e-3).abs_diff(24_000) <= 1_000,
        "at the root key tape plays the half-second file"
    );
    assert!(
        (pitch_of(&root_buf) - 600.0).abs() < 20.0,
        "at the root key tape plays 600 Hz"
    );

    let high = stretch_sampler_shared(DeviceKind::Sampler, false, 130.0);
    high.notes.press(72);
    let high_buf = render_audio(&high, 36_000);
    let high_len = last_audible(&high_buf, 1e-3);
    assert!(
        high_len.abs_diff(12_000) <= 1_000,
        "with STRETCH off an octave-up key is half as long, got {high_len}"
    );
    assert!(
        (pitch_of(&high_buf) - 1_200.0).abs() < 40.0,
        "with STRETCH off an octave-up key plays 1200 Hz"
    );
}

#[test]
fn the_sampler_face_has_a_stretch_key() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let l = layout(screen());
    let stretch = sample_stretch::stretch_cell(&l);
    let device = device_box::layout(&l);
    let top = device_box::key_cells(&device, 2);
    let b = random_box::layout(&l, DeviceKind::Sampler);

    assert_eq!(stretch, top[0], "STRETCH is the first DEVICE key cell");
    assert!(
        device.outer.contains_rect(stretch),
        "STRETCH sits inside the DEVICE box: {stretch:?}"
    );
    assert!(
        !stretch.intersects(b.outer) && device.main_bottom.contains_rect(stretch),
        "STRETCH clears the RANDOM box and sits in the DEVICE bottom row"
    );

    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "TAPE"),
        "the sampler face paints TAPE while STRETCH is off: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "STRETCH"),
        "the sampler face does not paint STRETCH while it is off: {text:?}"
    );
    let palette = theme::palette(Scheme::Black);
    let colour_of = |frame: &FullOutput, label: &str| {
        painted_text_colours(frame)
            .into_iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("{label} painted"))
            .1
    };
    assert_eq!(
        colour_of(&frame, "TAPE"),
        palette.silkscreen,
        "TAPE is unlit at launch"
    );

    assert!(!shared.stretch(), "STRETCH is off at launch");
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(shared.stretch(), "clicking STRETCH turns it on");
    assert!(panel.dirty, "toggling STRETCH marks the session unsaved");
    let lit = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let lit_text = painted_text(&lit);
    assert!(
        lit_text.iter().any(|line| line == "STRETCH"),
        "the sampler face paints STRETCH while it is on: {lit_text:?}"
    );
    assert!(
        !lit_text.iter().any(|line| line == "TAPE"),
        "the sampler face no longer paints TAPE while STRETCH is on: {lit_text:?}"
    );
    assert_eq!(
        colour_of(&lit, "STRETCH"),
        palette.lit_ink,
        "STRETCH turns lit after the click"
    );
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(!shared.stretch(), "clicking STRETCH again turns it off");
    assert!(
        panel.dirty,
        "toggling STRETCH off marks the session unsaved"
    );
}

#[test]
fn a_sample_stretch_control_can_be_learned_from_the_face() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let device = panel.face_device();
    let target = sample_stretch_control::learn_target(device);
    assert_eq!(
        target,
        PerformanceTarget::Stretch { device },
        "the face teaches the shared device-scoped STRETCH target"
    );
    let stretch = sample_stretch::stretch_cell(&l);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    acid_app::ui::learn::cancel(&panel.performance);
    panel.learn = acid_app::ui::learn::Step::Choosing;
    let frame = run_frame(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(stretch.center())],
    );
    let bounds = panel::learn_highlight_bounds(stretch, s);
    assert!(
        painted_strokes(&frame).iter().any(|(drawn, stroke)| {
            stroke.color == target_colour
                && (drawn.center() - bounds.center()).length() < 1.0
                && (drawn.width() - bounds.width()).abs() < 1.0
                && (drawn.height() - bounds.height()).abs() < 1.0
        }),
        "STRETCH wears its learn outline while choosing"
    );
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        stretch.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(target),
        "clicking STRETCH picks its performance target"
    );
    assert!(
        panel.performance.learning(),
        "STRETCH starts listening for a controller"
    );

    acid_app::ui::learn::cancel(&panel.performance);
    panel.learn = acid_app::ui::learn::Step::Idle;
    let tip = hover(&ctx, &mut panel, &shared, screen, stretch.center()).join(" ");
    assert!(
        tip.contains("STRETCH MODE"),
        "STRETCH's hover help titles it STRETCH MODE: {tip:?}"
    );
}

#[test]
fn the_sampler_face_has_a_quality_key() {
    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let screen = screen();
    let l = layout(screen);
    let quality = sample_stretch::quality_cell(&l);
    let stretch = sample_stretch::stretch_cell(&l);
    let device = device_box::layout(&l);
    let top = device_box::key_cells(&device, 2);
    let b = random_box::layout(&l, DeviceKind::Sampler);

    assert_eq!(quality, top[1], "QUALITY is the second DEVICE key cell");
    assert!(
        device.outer.contains_rect(quality),
        "QUALITY sits inside the DEVICE box: {quality:?}"
    );
    assert!(
        quality.left() >= stretch.right() && !quality.intersects(stretch),
        "QUALITY sits immediately right of STRETCH: {quality:?} vs {stretch:?}"
    );
    assert!(
        !quality.intersects(b.outer) && device.main_bottom.contains_rect(quality),
        "QUALITY clears the RANDOM box and sits in the DEVICE bottom row"
    );
    assert_eq!(
        sample_stretch_control::quality_control_id(DeviceKind::Sampler),
        Some("sampler-quality"),
        "the sampler quality key keeps its stable face id"
    );

    let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "LIVE"),
        "the sampler face paints LIVE: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "HI-Q"),
        "HI-Q is not painted while LIVE is selected: {text:?}"
    );
    let palette = theme::palette(Scheme::Black);
    let colour_of = |frame: &FullOutput, label: &str| {
        painted_text_colours(frame)
            .into_iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("{label} painted"))
            .1
    };
    assert_eq!(
        colour_of(&frame, "LIVE"),
        palette.lit_ink,
        "LIVE is lit at launch"
    );
    assert!(shared.stretch_live(), "the sample player launches LIVE");

    let live_tip = hover(&ctx, &mut panel, &shared, screen, quality.center()).join(" ");
    for word in [
        "LIVE STRETCH",
        "default",
        "lighter",
        "strings",
        "pads",
        "Click to switch to HI-Q",
    ] {
        assert!(
            live_tip.contains(word),
            "the LIVE tooltip says {word:?}: {live_tip:?}"
        );
    }

    panel.dirty = false;
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert!(!shared.stretch_live(), "clicking QUALITY switches to HI-Q");
    assert!(panel.dirty, "switching QUALITY marks the session unsaved");
    let hi = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let hi_text = painted_text(&hi);
    assert!(
        hi_text.iter().any(|line| line == "HI-Q"),
        "the sampler face paints HI-Q after the click: {hi_text:?}"
    );
    assert!(
        !hi_text.iter().any(|line| line == "LIVE"),
        "LIVE is not painted while HI-Q is selected: {hi_text:?}"
    );
    assert_eq!(
        painted_text_colours(&hi)
            .into_iter()
            .find(|(text, _)| text == "HI-Q")
            .expect("HI-Q painted")
            .1,
        palette.silkscreen,
        "HI-Q is dark"
    );
    let hi_tip = hover(&ctx, &mut panel, &shared, screen, quality.center()).join(" ");
    for word in [
        "HI-Q STRETCH",
        "strings",
        "pads",
        "performance",
        "Click to switch to LIVE",
    ] {
        assert!(
            hi_tip.contains(word),
            "the HI-Q tooltip says {word:?}: {hi_tip:?}"
        );
    }

    panel.dirty = false;
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert!(
        shared.stretch_live(),
        "clicking QUALITY again returns to LIVE"
    );
    assert!(panel.dirty, "switching back marks the session unsaved");
}

#[test]
fn the_sampler_quality_key_is_not_learnable() {
    use acid_app::chopper_control::ChopperControl;

    let (mut panel, shared) = a_sampler();
    let ctx = Context::default();
    let screen = screen();
    let l = layout(screen);
    let s = scale(screen);
    let quality = sample_stretch::quality_cell(&l);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    assert_eq!(
        ChopperControl::ALL.len(),
        4,
        "quality adds no learnable chopper control"
    );

    acid_app::ui::learn::cancel(&panel.performance);
    panel.learn = acid_app::ui::learn::Step::Choosing;
    let frame = run_frame(
        &ctx,
        screen,
        &mut panel,
        &shared,
        vec![Event::PointerMoved(quality.center())],
    );
    let bounds = panel::learn_highlight_bounds(quality, s);
    assert!(
        !painted_strokes(&frame).iter().any(|(drawn, stroke)| {
            stroke.color == target_colour
                && (drawn.center() - bounds.center()).length() < 1.0
                && (drawn.width() - bounds.width()).abs() < 1.0
                && (drawn.height() - bounds.height()).abs() < 1.0
        }),
        "the quality key wears no learn outline while choosing"
    );
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        quality.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Choosing,
        "clicking the quality key does not pick a learn target"
    );
    assert!(
        !panel.performance.learning(),
        "the quality key does not start listening for a controller"
    );
    assert!(
        shared.stretch_live(),
        "clicking the quality key during LEARN changes nothing"
    );
}

// The live audio path with HI-Q selected: the renderer passes the shared quality to the machine.

#[test]
fn hi_q_sampler_renders_stretched_audio_through_the_renderer() {
    let render = |live: bool| {
        let shared = stretch_sampler_shared(DeviceKind::Sampler, true, 130.0);
        shared.set_stretch_live(live);
        shared.notes.press(72);
        render_audio(&shared, 36_000)
    };
    let live = render(true);
    let hi_q = render(false);
    for (name, buf) in [("LIVE", &live), ("HI-Q", &hi_q)] {
        assert!(
            buf.iter().all(|value| value.is_finite()),
            "{name} output is finite"
        );
        let hz = pitch_of(buf);
        assert!(
            (hz - 1_200.0).abs() < 60.0,
            "{name} plays the octave-up 1200 Hz, got {hz}"
        );
        let len = last_audible(buf, 1e-3);
        assert!(
            len.abs_diff(24_000) <= 2_500,
            "{name} keeps the stretched duration, got {len}"
        );
    }
    assert!(
        hi_q.iter().any(|value| value.abs() > 0.05),
        "HI-Q produces audible audio through the renderer"
    );
    assert!(
        hi_q != live,
        "HI-Q renders through the spectral engine, not WSOLA"
    );
}

/// A 1 s pad-like chord (220, 277.18 and 329.63 Hz, four harmonics each) rooted at middle C.
fn renderer_pad_partials() -> Vec<f32> {
    [220.0f32, 277.18, 329.63]
        .iter()
        .flat_map(|fundamental| (1..=4).map(move |harmonic| fundamental * harmonic as f32))
        .collect()
}

fn renderer_pad_patch() -> acid_core::sampler::Patch {
    let partials = renderer_pad_partials();
    let sample: Arc<[f32]> = (0..common::AUDIO_RATE as usize)
        .map(|i| {
            let t = i as f32 / common::AUDIO_RATE;
            let mut value = 0.0f32;
            for &hz in &partials {
                value += (std::f32::consts::TAU * hz * t).sin();
            }
            value / partials.len() as f32
        })
        .collect::<Vec<_>>()
        .into();
    acid_core::sampler::Patch {
        name: "PAD".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: acid_core::pitch::midi_to_hz(60.0),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(common::AUDIO_RATE as usize),
        }],
        launch: Tone {
            tuning: 0.5,
            cutoff: 1.0,
            resonance: 0.0,
            env_mod: 0.0,
            decay: 1.0,
            accent: 0.0,
        },
    }
}

/// RMS of what remains after removing the best fit at each partial, relative to the buffer's own RMS.
fn out_of_partial_energy(buf: &[f32], partials: &[f32]) -> f32 {
    let mut residual = buf.to_vec();
    for &hz in partials {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (index, &sample) in residual.iter().enumerate() {
            let phase = std::f64::consts::TAU * f64::from(hz) * index as f64
                / f64::from(common::AUDIO_RATE);
            re += f64::from(sample) * phase.cos();
            im += f64::from(sample) * phase.sin();
        }
        let scale = 2.0 / residual.len() as f64;
        let cosine = re * scale;
        let sine = im * scale;
        for (index, sample) in residual.iter_mut().enumerate() {
            let phase = std::f64::consts::TAU * f64::from(hz) * index as f64
                / f64::from(common::AUDIO_RATE);
            *sample -= (cosine * phase.cos() + sine * phase.sin()) as f32;
        }
    }
    let rms = |samples: &[f32]| -> f32 {
        let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
        (sum / samples.len().max(1) as f64).sqrt() as f32
    };
    rms(&residual) / rms(buf).max(1e-6)
}

#[test]
fn hi_q_sampler_has_lower_stretch_artifacts_than_live_through_the_renderer() {
    let partials = renderer_pad_partials();
    let artifact = |live: bool| {
        let shared = SharedState::for_kind(DeviceKind::Sampler);
        open_sampler_window(&shared);
        shared.tempo_bpm.set(65.0);
        shared.set_stretch(true);
        shared.set_stretch_live(live);
        shared.set_patch(Arc::new(renderer_pad_patch()));
        shared.notes.press(60);
        let buf = render_audio(&shared, 60_000);
        out_of_partial_energy(&buf[8_000..23_360], &partials)
    };
    let live = artifact(true);
    let hi_q = artifact(false);
    assert!(
        live > 0.05 && hi_q > 0.0,
        "both engines produce measurable energy: LIVE {live}, HI-Q {hi_q}"
    );
    assert!(
        hi_q < live * 0.5,
        "HI-Q has lower out-of-band artifact energy through the renderer: HI-Q {hi_q}, LIVE {live}"
    );
}
