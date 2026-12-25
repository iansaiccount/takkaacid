//! The RE-PLAYER face and sample card, driven through `draw_panel`: its six tone dials and `START`, the `ADSR`/LFO
//! boxes, `REPITCH`/`RESTART`, the sample heading and the card behind it, and the import door's landing path.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::midi::performance::PerformanceTarget;
use acid_app::normalise::{self, Normalise};
use acid_app::replayer_control::RePlayerControl;
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::learn::Step;
use acid_app::ui::sampler_panel;
use acid_app::ui::theme;
use acid_app::ui::{self, PanelState, SampleDoor, dispatch, panel, replayer_panel};
use acid_app::wav;
use eframe::egui::{Context, Event, Key, Modifiers, Pos2, vec2};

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
    let s = scale(screen());
    let repitch = replayer_panel::repitch_rect(&l, s);
    let restart = replayer_panel::restart_rect(&l, s);
    assert!(
        l.perform_top.contains_rect(repitch),
        "REPITCH sits in the performance band's upper row: {repitch:?}"
    );
    assert!(
        l.perform_top.contains_rect(restart),
        "RESTART sits in the performance band's upper row: {restart:?}"
    );
    assert!(!repitch.intersects(restart), "the two keys do not overlap");
    assert!(
        !repitch.intersects(l.perform.area) && !restart.intersects(l.perform.area),
        "the upper row is clear of the shared performance row"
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
    let heading = replayer_panel::heading_cell(l.perform.area);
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
    let heading = replayer_panel::heading_cell(l.perform.area);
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
            RePlayerControl::Repitch => replayer_panel::repitch_rect(&l, s),
            RePlayerControl::Restart => replayer_panel::restart_rect(&l, s),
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

    let name = replayer_panel::land_replayer_sample(
        &mut panel,
        &shared,
        &first,
        RATE,
        Normalise::Standard,
        data.path(),
    )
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
    let name = replayer_panel::land_replayer_sample(
        &mut panel,
        &shared,
        &second,
        RATE,
        Normalise::Standard,
        data.path(),
    )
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
        replayer_panel::land_replayer_sample(
            &mut panel,
            &shared,
            &bad,
            RATE,
            Normalise::Standard,
            data.path(),
        )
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

/// A quiet 12-second tone with a few high peaks: after peak-normalising, its body sits well under the `MAX` RMS
/// target, so `MAX` lifts it while the limiter holds the peaks under the ceiling.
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
fn land_replayer_sample_with_max_stores_a_louder_sample_under_the_ceiling() {
    let source_dir = tempfile::tempdir().unwrap();
    let file = source_dir.path().join("quiet.wav");
    std::fs::write(&file, wav::encode(&quiet_crest_twelve_seconds(), RATE)).unwrap();

    let std_dir = tempfile::tempdir().unwrap();
    let max_dir = tempfile::tempdir().unwrap();
    let mut std_panel = PanelState::default();
    let mut max_panel = PanelState::default();
    let std_shared = SharedState::for_kind(DeviceKind::RePlayer);
    let max_shared = SharedState::for_kind(DeviceKind::RePlayer);

    let std_name = replayer_panel::land_replayer_sample(
        &mut std_panel,
        &std_shared,
        &file,
        RATE,
        Normalise::Standard,
        std_dir.path(),
    )
    .expect("Standard lands the WAV");
    let max_name = replayer_panel::land_replayer_sample(
        &mut max_panel,
        &max_shared,
        &file,
        RATE,
        Normalise::Max,
        max_dir.path(),
    )
    .expect("Max lands the WAV");
    assert_eq!(std_name, "quiet");
    assert_eq!(max_name, "quiet");

    let standard = std_shared
        .replayer_sound()
        .expect("Standard published a sound");
    let maximum = max_shared.replayer_sound().expect("Max published a sound");
    let rms = |samples: &[f32]| -> f32 {
        (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
    };
    let std_rms = rms(&standard.sample);
    let max_rms = rms(&maximum.sample);
    assert!(
        max_rms > std_rms + 0.05,
        "MAX lifts the RE-PLAYER sample: STD {std_rms}, MAX {max_rms}"
    );
    for landed in [standard.as_ref(), maximum.as_ref()] {
        assert!(landed.sample.iter().all(|value| value.is_finite()));
        let peak = landed
            .sample
            .iter()
            .fold(0.0_f32, |loud, value| loud.max(value.abs()));
        assert!(
            peak <= normalise::CEILING,
            "a sample reached {peak}, above {}",
            normalise::CEILING
        );
        assert!(
            (landed.duration_seconds - 12.0).abs() < 0.01,
            "the duration is twelve seconds: {}",
            landed.duration_seconds
        );
        assert_eq!(landed.sample.len(), 12 * RATE as usize);
    }

    // The stored WAV is the same level as what was published.
    let path = acid_app::persist::sound_path(max_dir.path(), &max_name)
        .expect("a stored sound has a path");
    let stored = wav::decode_full(&std::fs::read(&path).unwrap(), RATE).unwrap();
    assert_eq!(stored.len(), maximum.sample.len());
    let error = stored
        .iter()
        .zip(maximum.sample.iter())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        error < 1e-3,
        "the stored WAV matches the published samples, lost {error}"
    );
}
