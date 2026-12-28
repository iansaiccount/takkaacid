//! The RE-PLAYER face and sample card, driven through `draw_panel`: its six tone dials and `START`, the `ADSR`/LFO
//! boxes, `REPITCH`/`RESTART`, the sample heading and the card behind it, and the import door's landing path.

use std::sync::Arc;

use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::midi::performance::PerformanceTarget;
use acid_app::normalise::Normalise;
use acid_app::replayer_control::RePlayerControl;
use acid_app::sample_stretch_control;
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::learn::Step;
use acid_app::ui::sampler_panel;
use acid_app::ui::theme;
use acid_app::ui::{self, PanelState, SampleDoor, dispatch, panel, replayer_panel};
use acid_app::ui::{device_box, random_box};
use acid_app::wav;
use acid_core::analysis::dominant_hz;
use eframe::egui::{Context, Event, FullOutput, Key, Modifiers, Pos2, vec2};

mod common;
use common::*;

const RATE: f32 = 48_000.0;

fn a_replayer() -> (PanelState, Arc<SharedState>) {
    face(DeviceKind::RePlayer)
}

fn run(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
}

/// A hand on a knob or dial at `at`: a warm-up frame, the press, the move, and the release.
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

/// A drag from one point to another in one move frame, then release.
fn drag(ctx: &Context, panel: &mut PanelState, shared: &SharedState, from: Pos2, to: Pos2) {
    run_on(ctx, panel, shared, vec![]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(from)]);
    run_on(ctx, panel, shared, vec![press(from, Modifiers::default())]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(to)]);
    run_on(ctx, panel, shared, vec![release(to)]);
}

fn sound(duration: f32) -> Arc<[f32]> {
    let len = (RATE * duration) as usize;
    Arc::from(
        (0..len)
            .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.25)
            .collect::<Vec<f32>>(),
    )
}

#[test]
fn the_replayer_face_draws_its_dials_adsr_lfos_and_controls() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    for wanted in [
        "TUNING",
        "CUT OFF",
        "RESONANCE",
        "ENV MOD",
        "DECAY",
        "ACCENT",
        "START",
        "ADSR",
        "LFO1",
        "LFO2",
        "NO SAMPLE",
        "REPITCH",
        "RESTART",
    ] {
        assert!(
            text.iter().any(|line| line == wanted),
            "the face paints {wanted:?}: {text:?}"
        );
    }
    assert!(shared.replayer_repitch(), "REPITCH defaults lit");
    assert!(shared.replayer_restart(), "RESTART defaults lit");
}

#[test]
fn clicking_repitch_and_restart_toggles_their_atomics_and_dirty() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let repitch = replayer_panel::repitch_rect(&l, DeviceKind::RePlayer);
    let restart = replayer_panel::restart_rect(&l, DeviceKind::RePlayer);
    let device = device_box::layout(&l, DeviceKind::RePlayer);
    let top = device_box::key_cells(&device, 4);
    assert_eq!(repitch, top[0], "REPITCH is the first DEVICE key cell");
    assert_eq!(restart, top[1], "RESTART is the second DEVICE key cell");
    assert!(
        device.outer.contains_rect(repitch) && device.outer.contains_rect(restart),
        "REPITCH and RESTART sit inside the DEVICE box"
    );
    assert!(!repitch.intersects(restart), "the two keys do not overlap");
    assert!(
        device.main_bottom.contains_rect(repitch) && device.main_bottom.contains_rect(restart),
        "the keys sit in the DEVICE box's bottom row"
    );

    panel.dirty = false;
    click(&ctx, &mut panel, &shared, repitch.center());
    assert!(!shared.replayer_repitch(), "REPITCH flips off");
    assert!(panel.dirty, "toggling a key marks the session unsaved");

    panel.dirty = false;
    click(&ctx, &mut panel, &shared, restart.center());
    assert!(!shared.replayer_restart(), "RESTART flips off");
    assert!(panel.dirty, "toggling a key marks the session unsaved");

    click(&ctx, &mut panel, &shared, repitch.center());
    assert!(shared.replayer_repitch(), "REPITCH flips back on");
}

#[test]
fn the_start_dial_and_sample_card_write_the_same_start_value() {
    let (mut panel, shared) = a_replayer();
    shared.set_replayer_sound("tone.wav".to_string(), sound(4.0), 4.0);
    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());

    // The sixth tone cell is `START`'s; the six tone dials keep cells 0..5.
    let start_cell = sampler_panel::tone_cells(&l)[sampler_panel::dials().count()];
    turn(&ctx, &mut panel, &shared, start_cell.center(), 90.0);
    assert!(
        (shared.replayer_start() - 2.0).abs() < 0.05,
        "dragging START halfway sets half the duration: {}",
        shared.replayer_start()
    );

    // The heading opens the sample card.
    let heading = replayer_panel::heading_cell(&l, DeviceKind::RePlayer);
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card, "the sample heading opens the card");

    let card = replayer_panel::sample_card_layout(l.panel, s);
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, card.start_field.center());
    assert!(
        panel.replayer_start_editing,
        "the START field takes the keyboard"
    );
    panel.replayer_start_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("1.5".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    assert!(
        (shared.replayer_start() - 1.5).abs() < 1e-4,
        "typing 1.5 in the card sets 1.5 seconds: {}",
        shared.replayer_start()
    );
    assert!(panel.dirty, "the card edit marks the session unsaved");

    // Invalid text is refused with a notice and leaves the start where it was.
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, card.start_field.center());
    panel.replayer_start_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("nope".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    assert!(
        (shared.replayer_start() - 1.5).abs() < 1e-4,
        "an invalid field writes nothing"
    );
    assert!(!panel.dirty, "a refused edit is not a change");
    let notice = panel
        .notice_now(std::time::Instant::now())
        .unwrap_or_default();
    assert!(
        notice.contains("not a time in seconds"),
        "an invalid field is a notice: {notice:?}"
    );

    // Out-of-range text is refused the same way.
    click(&ctx, &mut panel, &shared, card.start_field.center());
    panel.replayer_start_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("9.0".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    assert!(
        (shared.replayer_start() - 1.5).abs() < 1e-4,
        "a value past the duration writes nothing"
    );

    // CLOSE puts the card away.
    click(&ctx, &mut panel, &shared, card.close.center());
    assert!(!panel.replayer_card, "CLOSE dismisses the card");

    // A click outside dismisses it.
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card);
    click(&ctx, &mut panel, &shared, Pos2::new(20.0, 20.0));
    assert!(!panel.replayer_card, "a click outside closes the card");

    // Escape dismisses it too.
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card);
    assert!(
        dispatch::escape(&mut panel, &shared),
        "Escape closes the re-player sample card"
    );
    assert!(!panel.replayer_card, "Escape dismissed the card");
}

#[test]
fn the_sample_card_has_a_waveform_and_start_handle() {
    let (mut panel, shared) = a_replayer();
    shared.set_replayer_sound("tone.wav".to_string(), sound(4.0), 4.0);
    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let heading = replayer_panel::heading_cell(&l, DeviceKind::RePlayer);
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card);

    let card = replayer_panel::sample_card_layout(l.panel, s);
    assert!(
        l.panel.contains_rect(card.area),
        "the card fits the panel: {:?} in {:?}",
        card.area,
        l.panel
    );
    for (name, rect) in [
        ("wave", card.wave),
        ("start field", card.start_field),
        ("load", card.load),
        ("normalise std", card.normalise_std),
        ("normalise max", card.normalise_max),
        ("close", card.close),
    ] {
        assert!(
            card.area.contains_rect(rect),
            "the {name} sits inside the card: {rect:?} in {:?}",
            card.area
        );
    }
    assert!(
        card.wave.width() > 10.0 && card.wave.height() > 10.0,
        "the waveform has room to draw: {:?}",
        card.wave
    );

    panel.dirty = false;
    let start_handle = |seconds: f32| {
        Pos2::new(
            card.x_of(seconds, 4.0)
                .clamp(card.wave.left() + 1.0, card.wave.right() - 1.0),
            card.wave.center().y,
        )
    };
    // Initially at zero, drag the handle to the middle: two seconds.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(card.wave.left() + 1.0, card.wave.center().y),
        start_handle(2.0),
    );
    assert!(
        (shared.replayer_start() - 2.0).abs() < 0.05,
        "dragging the handle to the middle sets half the duration: {}",
        shared.replayer_start()
    );
    assert!(panel.dirty, "dragging the handle marks the session unsaved");

    // Past the right edge clamps to the duration, past the left to zero.
    drag(
        &ctx,
        &mut panel,
        &shared,
        start_handle(shared.replayer_start()),
        Pos2::new(card.wave.right() + 80.0, card.wave.center().y),
    );
    assert!(
        (shared.replayer_start() - 4.0).abs() < 1e-4,
        "the handle clamps to the sample's end: {}",
        shared.replayer_start()
    );
    drag(
        &ctx,
        &mut panel,
        &shared,
        start_handle(shared.replayer_start()),
        Pos2::new(card.wave.left() - 80.0, card.wave.center().y),
    );
    assert!(
        shared.replayer_start().abs() < 1e-4,
        "the handle clamps to zero: {}",
        shared.replayer_start()
    );

    // LOAD opens the browser with this face's door, closing the card.
    click(&ctx, &mut panel, &shared, card.load.center());
    assert!(panel.sample_browser.open, "LOAD opens the sample browser");
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::RePlayer(1)),
        "the browser knows which device's door opened it"
    );
    assert!(panel.sample_browser.dir.is_dir());
    assert!(!panel.replayer_card, "LOAD closes the card");

    // Without a sample the card still opens, the field is disabled at zero, and LOAD still works.
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card, "the card opens with no sample");
    let painted = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        painted_text(&painted).iter().any(|line| line == "0.000"),
        "the disabled field reads zero: {:?}",
        painted_text(&painted)
    );
    let card = replayer_panel::sample_card_layout(l.panel, s);
    click(&ctx, &mut panel, &shared, card.start_field.center());
    assert!(
        !panel.replayer_start_editing,
        "the start field is disabled without a sample"
    );
    click(&ctx, &mut panel, &shared, card.load.center());
    assert!(panel.sample_browser.open);
    assert_eq!(panel.sample_door, Some(SampleDoor::RePlayer(1)));
}

#[test]
fn a_missing_sample_shows_missing_and_a_notice() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert!(
        painted_text(&frame).iter().any(|line| line == "NO SAMPLE"),
        "no sound reads NO SAMPLE: {:?}",
        painted_text(&frame)
    );

    shared.set_replayer_sound("gone.wav".to_string(), Arc::from(Vec::<f32>::new()), 0.0);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "MISSING"),
        "an empty published sample reads MISSING: {text:?}"
    );

    shared.set_replayer_sound("tone.wav".to_string(), sound(0.25), 0.25);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "tone.wav"),
        "a real sample shows its name: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "MISSING"),
        "a real sample is not MISSING: {text:?}"
    );
}

#[test]
fn a_replayer_control_can_be_learned_from_the_face() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let device = panel.face_device();
    let start_cell = sampler_panel::tone_cells(&l)[sampler_panel::dials().count()];
    let target_colour = theme::palette(Scheme::Black).learn_target;

    for control in RePlayerControl::ALL {
        let target = control.learn_target(device);
        let rect = match control {
            RePlayerControl::Start => start_cell,
            RePlayerControl::Repitch => replayer_panel::repitch_rect(&l, DeviceKind::RePlayer),
            RePlayerControl::Restart => replayer_panel::restart_rect(&l, DeviceKind::RePlayer),
        };
        ui::learn::cancel(&panel.performance);
        panel.learn = Step::Choosing;
        let frame = run_frame(
            &ctx,
            screen,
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
            "{control:?} wears its learn outline while choosing"
        );
        assert_eq!(target, PerformanceTarget::RePlayer { device, control });
        click_in(
            &ctx,
            screen,
            &mut panel,
            &shared,
            rect.center(),
            Modifiers::NONE,
        );
        assert_eq!(
            panel.learn,
            Step::Listening(target),
            "clicking {control:?} picks its performance target"
        );
        assert!(
            panel.performance.learning(),
            "{control:?} starts listening for a controller"
        );
    }
}

#[test]
fn the_sample_door_lands_a_replayer_sample() {
    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let first = source_dir.path().join("old-tone.wav");
    std::fs::write(&first, wav::encode(&sound(0.5), RATE)).unwrap();

    let mut panel = PanelState::default();
    let shared = SharedState::for_kind(DeviceKind::RePlayer);
    shared.set_replayer_start(9.0);
    shared.set_want_replayer_sound(Some("old-tone".to_string()));

    let name = replayer_panel::land_replayer_sample(&mut panel, &shared, &first, RATE, data.path())
        .expect("the door lands a decodable WAV");
    assert_eq!(name, "old-tone");
    let landed = shared.replayer_sound().expect("a sound is published");
    assert_eq!(landed.name, "old-tone");
    assert!(!landed.sample.is_empty());
    assert!(
        (landed.duration_seconds - 0.5).abs() < 0.05,
        "the duration is the file's own length: {}",
        landed.duration_seconds
    );
    assert!(
        shared.replayer_start() <= landed.duration_seconds + 1e-4,
        "a start past the new file clamps to its end: {}",
        shared.replayer_start()
    );
    assert!(panel.dirty, "landing a sample marks the session unsaved");
    assert_eq!(
        shared.want_replayer_sound(),
        None,
        "the wait is cleared once the sample lands"
    );
    assert!(
        acid_app::persist::sound_path(data.path(), "old-tone")
            .expect("a plain name has a path")
            .is_file(),
        "the WAV is copied into the sounds store"
    );

    // A start still inside a longer new file is kept.
    shared.set_replayer_start(0.2);
    let second = source_dir.path().join("second.wav");
    std::fs::write(&second, wav::encode(&sound(1.0), RATE)).unwrap();
    panel.dirty = false;
    let name =
        replayer_panel::land_replayer_sample(&mut panel, &shared, &second, RATE, data.path())
            .expect("a second file lands");
    assert_eq!(name, "second");
    assert!(
        (shared.replayer_start() - 0.2).abs() < 1e-4,
        "start stays in range: {}",
        shared.replayer_start()
    );
    assert!(panel.dirty);

    // A bad file is refused and leaves the old sample and dirty flag alone.
    let bad = source_dir.path().join("bad.wav");
    std::fs::write(&bad, b"not audio at all").unwrap();
    panel.dirty = false;
    let before = shared.replayer_sound().expect("old sound").name.clone();
    assert!(
        replayer_panel::land_replayer_sample(&mut panel, &shared, &bad, RATE, data.path(),)
            .is_err(),
        "an undecodable file is refused"
    );
    assert_eq!(
        shared.replayer_sound().expect("old sound").name,
        before,
        "a failed import leaves the old sample intact"
    );
    assert!(!panel.dirty, "a failed import writes nothing");
}

/// A quiet 12-second tone with a few high peaks: a low body and tall spikes, so a later normalise lifts it.
fn quiet_crest_twelve_seconds() -> Vec<f32> {
    let len = (12.0 * RATE) as usize;
    let mut samples: Vec<f32> = (0..len)
        .map(|i| 0.02 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    let stride = len / 8;
    for k in 1..=8 {
        samples[k * stride - 1] = 0.5;
    }
    samples
}

#[test]
fn land_replayer_sample_reopens_the_sample_card_and_is_raw() {
    let source_dir = tempfile::tempdir().unwrap();
    let file = source_dir.path().join("quiet.wav");
    std::fs::write(&file, wav::encode(&quiet_crest_twelve_seconds(), RATE)).unwrap();
    let data = tempfile::tempdir().unwrap();
    let mut panel = PanelState::default();
    let shared = SharedState::for_kind(DeviceKind::RePlayer);

    let name = replayer_panel::land_replayer_sample(&mut panel, &shared, &file, RATE, data.path())
        .expect("the raw file lands");
    assert_eq!(name, "quiet");
    let landed = shared.replayer_sound().expect("a sound is published");
    assert_eq!(landed.sample.len(), 12 * RATE as usize);
    assert!(
        (landed.duration_seconds - 12.0).abs() < 0.01,
        "the duration is twelve seconds: {}",
        landed.duration_seconds
    );
    let peak = landed
        .sample
        .iter()
        .fold(0.0_f32, |loud, value| loud.max(value.abs()));
    assert!(
        (peak - 0.5).abs() < 1e-3,
        "the import stores the file raw, got {peak}"
    );

    // The stored WAV is what was published, in a folder of its own.
    let path =
        acid_app::persist::sound_path(data.path(), &name).expect("a stored sound has a path");
    assert!(path.is_file(), "the WAV lives in the sound's own folder");
    let stored = wav::decode_full(&std::fs::read(&path).unwrap(), RATE).unwrap();
    assert_eq!(stored.len(), landed.sample.len());
    let error = stored
        .iter()
        .zip(landed.sample.iter())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        error < 1e-3,
        "the stored WAV matches the published samples, lost {error}"
    );
    assert!(
        panel.replayer_card,
        "landing a sample reopens the sample card"
    );
}

/// The sample card's `NORM STD` / `NORM MAX` keys send their mode for this device, and answer nothing with no sample.
#[test]
fn sample_card_normalise_keys_send_their_mode_and_do_nothing_empty() {
    let (mut panel, shared) = a_replayer();
    shared.set_replayer_sound("tone.wav".to_string(), sound(0.5), 0.5);
    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let heading = replayer_panel::heading_cell(&l, DeviceKind::RePlayer);
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card, "the card opens");
    let card = replayer_panel::sample_card_layout(l.panel, s);
    let device = panel.face_device_number();

    click(&ctx, &mut panel, &shared, card.normalise_std.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseRePlayerSample {
            device,
            normalise: Normalise::Standard,
        }),
        "NORM STD asks main to normalise to Standard"
    );
    assert!(panel.replayer_card, "normalising leaves the card open");

    click(&ctx, &mut panel, &shared, card.normalise_max.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseRePlayerSample {
            device,
            normalise: Normalise::Max,
        }),
        "NORM MAX asks main to normalise to Max"
    );

    // With no sample the keys are inert: nothing is sent and the machine's empty sound is unchanged.
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.replayer_card, "the card opens with no sample");
    let card = replayer_panel::sample_card_layout(l.panel, s);
    for key in [card.normalise_std, card.normalise_max] {
        click(&ctx, &mut panel, &shared, key.center());
        assert_eq!(
            panel.device_request.take(),
            None,
            "an empty card sends no normalise request"
        );
    }
    assert!(
        shared.replayer_sound().is_none(),
        "the empty machine stays empty"
    );
    assert!(panel.replayer_card, "the card stays up");
}

/// The sample card's four bottom keys fit inside the card without overlap at every scale, and their labels fit.
#[test]
fn the_sample_cards_bottom_keys_fit_at_every_scale() {
    for factor in [0.65_f32, 1.0, 1.6] {
        let window = eframe::egui::Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
        let l = layout(window);
        let s = scale(window);
        assert!((s - factor).abs() < 1e-4, "scale {s} is {factor}");
        let card = replayer_panel::sample_card_layout(l.panel, s);
        let keys = [
            ("LOAD", card.load),
            ("NORM STD", card.normalise_std),
            ("NORM MAX", card.normalise_max),
            ("CLOSE", card.close),
        ];
        for (label, rect) in keys {
            assert!(
                card.area.contains_rect(rect),
                "{label} at {rect:?} sits inside the card at {factor}x: {:?}",
                card.area
            );
        }
        for a in 0..keys.len() {
            for b in a + 1..keys.len() {
                assert!(
                    !keys[a].1.intersects(keys[b].1),
                    "{} and {} overlap at {factor}x: {:?} over {:?}",
                    keys[a].0,
                    keys[b].0,
                    keys[a].1,
                    keys[b].1
                );
            }
        }
        let (mut panel, shared) = a_replayer();
        shared.set_replayer_sound("tone.wav".to_string(), sound(0.5), 0.5);
        panel.replayer_card = true;
        let ctx = Context::default();
        let frame = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let painted = painted_text_rects(&frame);
        for (label, key_rect) in keys {
            let rect = painted
                .iter()
                .find(|(_, text)| text == label)
                .map(|(rect, _)| *rect)
                .unwrap_or_else(|| panic!("{label:?} is painted at {factor}x"));
            assert!(
                key_rect.contains_rect(rect),
                "{label:?} at {rect:?} fits its key {key_rect:?} at {factor}x"
            );
        }
    }
}

/// Both modes rewrite the same stored WAV in place, keep the name, and `Max` lifts the body under the ceiling.
#[test]
fn normalise_replayer_sample_rewrites_in_place_for_both_modes() {
    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("quiet.wav");
    std::fs::write(&source, wav::encode(&quiet_crest_twelve_seconds(), RATE)).unwrap();
    let mut panel = PanelState::default();
    let shared = SharedState::for_kind(DeviceKind::RePlayer);
    let name =
        replayer_panel::land_replayer_sample(&mut panel, &shared, &source, RATE, data.path())
            .expect("the raw sound lands");
    let path = acid_app::persist::sound_path(data.path(), &name).expect("a stored path");
    let folder = acid_app::persist::sound_folder(data.path(), &name).expect("a stored folder");
    let rms = |samples: &[f32]| {
        (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
    };
    let raw_rms = rms(&shared.replayer_sound().expect("raw sound").sample);

    let standard_name = replayer_panel::normalise_replayer_sample(
        &mut panel,
        &shared,
        RATE,
        Normalise::Standard,
        data.path(),
    )
    .expect("Standard normalises");
    assert_eq!(standard_name, name, "the name is kept");
    let standard = shared.replayer_sound().expect("normalised sound");
    let standard_peak = standard
        .sample
        .iter()
        .fold(0.0_f32, |loud, value| loud.max(value.abs()));
    assert!(
        (standard_peak - acid_app::normalise::CEILING).abs() < 0.002,
        "Standard peaks at the ceiling: {standard_peak}"
    );
    assert!(
        standard_peak <= acid_app::normalise::CEILING + 1e-4,
        "the peak stays under the ceiling"
    );
    assert!(
        rms(&standard.sample) > raw_rms,
        "Standard lifts the quiet body"
    );
    assert_eq!(standard.name, name);
    assert!(path.is_file(), "the same stored path is rewritten");
    assert_eq!(
        std::fs::read_dir(&folder).expect("folder reads").count(),
        1,
        "no sibling WAV is created"
    );

    let max_name = replayer_panel::normalise_replayer_sample(
        &mut panel,
        &shared,
        RATE,
        Normalise::Max,
        data.path(),
    )
    .expect("Max normalises");
    assert_eq!(max_name, name, "Max keeps the same name");
    let maximum = shared.replayer_sound().expect("maximised sound");
    let max_peak = maximum
        .sample
        .iter()
        .fold(0.0_f32, |loud, value| loud.max(value.abs()));
    assert!(
        max_peak <= acid_app::normalise::CEILING + 1e-4,
        "Max never passes the ceiling: {max_peak}"
    );
    assert!(
        rms(&maximum.sample) > rms(&standard.sample) + 0.01,
        "Max lifts the body louder than Standard: {} vs {}",
        rms(&maximum.sample),
        rms(&standard.sample)
    );
    assert_eq!(maximum.name, name);
    assert!(
        path.is_file(),
        "the same path is still the only stored file"
    );
    assert_eq!(
        std::fs::read_dir(&folder).expect("folder reads").count(),
        1,
        "Max creates no copy either"
    );
    assert!(panel.dirty, "normalising marks the session unsaved");
}

/// A learn mode chooses face targets only; the sample card's normalise keys still answer their click.
#[test]
fn learn_mode_does_not_swallow_the_sample_cards_normalise_keys() {
    let (mut panel, shared) = a_replayer();
    shared.set_replayer_sound("tone.wav".to_string(), sound(0.5), 0.5);
    panel.learn = Step::Choosing;
    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let heading = replayer_panel::heading_cell(&l, DeviceKind::RePlayer);
    click(&ctx, &mut panel, &shared, heading.center());
    let card = replayer_panel::sample_card_layout(l.panel, s);
    let device = panel.face_device_number();
    click(&ctx, &mut panel, &shared, card.normalise_std.center());
    assert_eq!(
        panel.device_request.take(),
        Some(Request::NormaliseRePlayerSample {
            device,
            normalise: Normalise::Standard,
        }),
        "the card key is not a learn target"
    );
    assert_eq!(panel.learn, Step::Choosing, "the learn stays choosing");
}

// The live audio path: renderer blocks drive the RE-PLAYER with the shared `STRETCH` toggle and live tempo.

/// A half-second 440 Hz sound with the filter wide open and no envelope, ready for renderer blocks.
fn stretch_replayer_shared(stretch: bool, repitch: bool, bpm: f32) -> Arc<SharedState> {
    let shared = SharedState::for_kind(DeviceKind::RePlayer);
    open_sampler_window(&shared);
    shared.tempo_bpm.set(bpm);
    shared.set_stretch(stretch);
    shared.set_replayer_repitch(repitch);
    shared.set_replayer_sound("tone.wav".to_string(), stretch_sample(440.0, 0.5), 0.5);
    shared
}

#[test]
fn stretch_replayer_keeps_duration_across_keys_and_repitch_states() {
    // REPITCH on: key 48 plays native 440 Hz, key 60 the 880 Hz octave, both lasting the stretched file length.
    let low = stretch_replayer_shared(true, true, 130.0);
    low.notes.press(48);
    let low_buf = render_audio(&low, 36_000);
    let low_len = last_audible(&low_buf, 1e-3);
    let low_hz = pitch_of(&low_buf);
    assert!(
        (low_hz - 440.0).abs() < 20.0,
        "MIDI 48 plays the file at its native 440 Hz, got {low_hz}"
    );

    let high = stretch_replayer_shared(true, true, 130.0);
    high.notes.press(60);
    let high_buf = render_audio(&high, 36_000);
    let high_len = last_audible(&high_buf, 1e-3);
    let high_hz = pitch_of(&high_buf);
    assert!(
        (high_hz - 880.0).abs() < 30.0,
        "MIDI 60 plays an octave up at 880 Hz, got {high_hz}"
    );
    assert!(
        low_len.abs_diff(high_len) <= 1_000,
        "STRETCH keeps the duration across keys: 48 {low_len}, 60 {high_len}"
    );

    // REPITCH off: both keys keep the root pitch, while tempo still scales the duration.
    let root_48 = stretch_replayer_shared(true, false, 130.0);
    root_48.notes.press(48);
    let root_48_buf = render_audio(&root_48, 36_000);
    let root_48_len = last_audible(&root_48_buf, 1e-3);
    assert!(
        (pitch_of(&root_48_buf) - 440.0).abs() < 20.0,
        "REPITCH off leaves key 48 at 440 Hz"
    );

    let root_60 = stretch_replayer_shared(true, false, 130.0);
    root_60.notes.press(60);
    let root_60_buf = render_audio(&root_60, 36_000);
    let root_60_len = last_audible(&root_60_buf, 1e-3);
    assert!(
        (pitch_of(&root_60_buf) - 440.0).abs() < 20.0,
        "REPITCH off leaves key 60 at 440 Hz too"
    );
    assert!(
        root_48_len.abs_diff(root_60_len) <= 1_000,
        "REPITCH off keeps both keys at the same duration: 48 {root_48_len}, 60 {root_60_len}"
    );

    let fast = stretch_replayer_shared(true, false, 260.0);
    fast.notes.press(48);
    let fast_buf = render_audio(&fast, 36_000);
    let fast_len = last_audible(&fast_buf, 1e-3);
    assert!(
        (pitch_of(&fast_buf) - 440.0).abs() < 20.0,
        "tempo does not repitch with REPITCH off"
    );
    assert!(
        fast_len.abs_diff(root_48_len / 2) <= 1_500,
        "260 BPM halves the stretched duration: 130 {root_48_len}, 260 {fast_len}"
    );
}

#[test]
fn stretch_replayer_follows_live_tempo() {
    let shared = stretch_replayer_shared(true, true, 130.0);
    shared.notes.press(48);
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&shared), 1_024);
    let mut first = vec![0.0f32; 7_200]; // 0.15 s at 130 BPM
    renderer.render_into(&mut first);

    shared.tempo_bpm.set(260.0);
    let mut rest = vec![0.0f32; 48_000];
    renderer.render_into(&mut rest);

    let mut all = first;
    all.extend_from_slice(&rest);
    let late_hz = dominant_hz(&rest[2_000..9_000], RATE);
    assert!(
        (late_hz - 440.0).abs() < 20.0,
        "a live tempo change does not repitch the sounding note, got {late_hz}"
    );
    let end = last_audible(&all, 1e-3);
    // 0.15 s already played at speed 1, then the remaining 0.35 s of source at speed 2: 0.325 s total.
    assert!(
        end.abs_diff(15_600) <= 2_000,
        "the sounding note follows the tempo change from where it is: end {end}"
    );
    assert!(
        end + 4_000 < 24_000,
        "a live double tempo shortens the note instead of leaving it at 130 BPM: end {end}"
    );
}

#[test]
fn the_replayer_face_has_a_stretch_key() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let repitch = replayer_panel::repitch_rect(&l, DeviceKind::RePlayer);
    let restart = replayer_panel::restart_rect(&l, DeviceKind::RePlayer);
    let stretch = replayer_panel::stretch_rect(&l, DeviceKind::RePlayer);
    let device = device_box::layout(&l, DeviceKind::RePlayer);
    let top = device_box::key_cells(&device, 4);
    let b = random_box::layout(&l, DeviceKind::RePlayer);

    for (slot, (label, rect)) in [
        ("REPITCH", repitch),
        ("RESTART", restart),
        ("STRETCH", stretch),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(rect, top[slot], "{label} is DEVICE key cell {slot}");
        assert!(
            device.outer.contains_rect(rect),
            "{label} sits inside the DEVICE box: {rect:?}"
        );
        assert!(
            device.main_bottom.contains_rect(rect),
            "{label} sits in the DEVICE box's bottom row"
        );
        assert!(!rect.intersects(b.outer), "{label} clears the RANDOM box");
    }
    for (a_label, a, b_label, b) in [
        ("REPITCH", repitch, "RESTART", restart),
        ("REPITCH", repitch, "STRETCH", stretch),
        ("RESTART", restart, "STRETCH", stretch),
    ] {
        assert!(!a.intersects(b), "{a_label} and {b_label} do not overlap");
    }
    assert!(
        repitch.left() < restart.left() && restart.left() < stretch.left(),
        "the three keys run left to right REPITCH, RESTART, STRETCH"
    );

    let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "TAPE"),
        "the RE-PLAYER face paints TAPE while STRETCH is off: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "STRETCH"),
        "the RE-PLAYER face does not paint STRETCH while it is off: {text:?}"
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
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        stretch.center(),
        Modifiers::NONE,
    );
    assert!(shared.stretch(), "clicking STRETCH turns it on");
    assert!(panel.dirty, "toggling STRETCH marks the session unsaved");
    let lit = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let lit_text = painted_text(&lit);
    assert!(
        lit_text.iter().any(|line| line == "STRETCH"),
        "the RE-PLAYER face paints STRETCH while it is on: {lit_text:?}"
    );
    assert!(
        !lit_text.iter().any(|line| line == "TAPE"),
        "the RE-PLAYER face no longer paints TAPE while STRETCH is on: {lit_text:?}"
    );
    assert_eq!(
        colour_of(&lit, "STRETCH"),
        palette.lit_ink,
        "STRETCH turns lit after the click"
    );
    panel.dirty = false;
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        stretch.center(),
        Modifiers::NONE,
    );
    assert!(!shared.stretch(), "clicking STRETCH again turns it off");
    assert!(
        panel.dirty,
        "toggling STRETCH off marks the session unsaved"
    );
}

#[test]
fn the_replayer_stretch_can_be_learned_from_the_face() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let device = panel.face_device();
    let target = sample_stretch_control::learn_target(device);
    assert_eq!(
        target,
        PerformanceTarget::Stretch { device },
        "the RE-PLAYER teaches the shared device-scoped STRETCH target"
    );
    let stretch = replayer_panel::stretch_rect(&l, DeviceKind::RePlayer);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    ui::learn::cancel(&panel.performance);
    panel.learn = Step::Choosing;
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
        Step::Listening(target),
        "clicking STRETCH picks its performance target"
    );
    assert!(
        panel.performance.learning(),
        "STRETCH starts listening for a controller"
    );

    ui::learn::cancel(&panel.performance);
    panel.learn = Step::Idle;
    let tip = hover(&ctx, &mut panel, &shared, screen, stretch.center()).join(" ");
    assert!(
        tip.contains("STRETCH MODE"),
        "STRETCH's hover help titles it STRETCH MODE: {tip:?}"
    );
}

#[test]
fn the_replayer_face_has_a_quality_key() {
    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let repitch = replayer_panel::repitch_rect(&l, DeviceKind::RePlayer);
    let restart = replayer_panel::restart_rect(&l, DeviceKind::RePlayer);
    let stretch = replayer_panel::stretch_rect(&l, DeviceKind::RePlayer);
    let quality = replayer_panel::quality_rect(&l, DeviceKind::RePlayer);
    let device = device_box::layout(&l, DeviceKind::RePlayer);
    let top = device_box::key_cells(&device, 4);
    let b = random_box::layout(&l, DeviceKind::RePlayer);

    let keys = [
        ("REPITCH", repitch),
        ("RESTART", restart),
        ("STRETCH", stretch),
        ("QUALITY", quality),
    ];
    for (index, (label, rect)) in keys.iter().enumerate() {
        assert_eq!(*rect, top[index], "{label} is DEVICE key cell {index}");
        assert!(
            device.outer.contains_rect(*rect),
            "{label} sits inside the DEVICE box: {rect:?}"
        );
        assert!(
            device.main_bottom.contains_rect(*rect),
            "{label} sits in the DEVICE box's bottom row"
        );
        assert!(!rect.intersects(b.outer), "{label} clears the RANDOM box");
        for (other_label, other) in keys.iter().skip(index + 1) {
            assert!(
                !rect.intersects(*other),
                "{label} and {other_label} do not overlap"
            );
        }
    }
    assert!(
        repitch.left() < restart.left()
            && restart.left() < stretch.left()
            && stretch.left() < quality.left(),
        "the four keys run left to right REPITCH, RESTART, STRETCH, QUALITY"
    );
    assert_eq!(
        sample_stretch_control::quality_control_id(DeviceKind::RePlayer),
        Some("replayer-quality"),
        "the RE-PLAYER quality key keeps its stable face id"
    );

    let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "LIVE"),
        "the RE-PLAYER face paints LIVE: {text:?}"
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
        "the RE-PLAYER face paints HI-Q after the click: {hi_text:?}"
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
fn the_replayer_quality_key_is_not_learnable() {
    use acid_app::chopper_control::ChopperControl;

    let (mut panel, shared) = a_replayer();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let quality = replayer_panel::quality_rect(&l, DeviceKind::RePlayer);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    assert_eq!(
        ChopperControl::ALL.len(),
        4,
        "quality adds no learnable chopper control"
    );

    ui::learn::cancel(&panel.performance);
    panel.learn = Step::Choosing;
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
        Step::Choosing,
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

// The live audio path with HI-Q selected: the renderer passes the shared quality to the RE-PLAYER.

#[test]
fn hi_q_replayer_renders_stretched_audio_through_the_renderer() {
    let render = |live: bool| {
        let shared = stretch_replayer_shared(true, true, 130.0);
        shared.set_stretch_live(live);
        shared.notes.press(60);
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
            (hz - 880.0).abs() < 40.0,
            "{name} plays the octave-up 880 Hz, got {hz}"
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
