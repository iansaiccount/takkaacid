//! The CHOPPER's break door and bar-marker break card, driven through `draw_panel` and the
//! `persist` break store: a break decodes whole and normalises to `CEILING`, the card's two handles
//! move `START`/`END` and re-slice the break the renderer plays, and a missing break reads `MISSING`
//! while staying silent.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::audio::renderer::AudioRenderer;
use acid_app::chopper_stretch;
use acid_app::device::{Device, DeviceKind, Rack, Scheme, Transport};
use acid_app::normalise::CEILING;
use acid_app::persist;
use acid_app::repeat_random::Runner;
use acid_app::state::{AtomicF32, AudioStatus, DEFAULT_BPM, SharedState};
use acid_app::ui::layout::{layout, roll_area, scale};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{
    PanelState, break_card, chopper_panel, device_box, dispatch, edit, knob, learn, panel,
    pattern_box, random_box, randomise, roll, stepper, theme,
};
use acid_app::wav;
use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::{dominant_hz, peak, rms};
use acid_core::chopper::SLICE_BASE;
use acid_core::pattern::{DEFAULT_VELOCITY, Grid, Note, Pattern, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, Key, Modifiers, Pos2};

mod common;
use common::*;

const RATE: f32 = 48_000.0;

/// A CHOPPER face with the audio stream's rate published, so the card maps waveform pixels to seconds.
fn a_chopper() -> (PanelState, Arc<SharedState>) {
    let (panel, shared) = face(DeviceKind::Chopper);
    shared.set_status(AudioStatus::Running {
        device: "test".to_string(),
        sample_rate: RATE as u32,
    });
    (panel, shared)
}

/// A drag from one point to another in one move frame, then release.
fn drag(ctx: &Context, panel: &mut PanelState, shared: &SharedState, from: Pos2, to: Pos2) {
    run_on(ctx, panel, shared, vec![]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(from)]);
    run_on(ctx, panel, shared, vec![press(from, Modifiers::default())]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(to)]);
    run_on(ctx, panel, shared, vec![release(to)]);
}

/// A 30-second WAV at a quarter scale: past the old ten-second cap so only the uncapped door keeps it whole.
fn long_quiet_wav(hz: f32, level: f32) -> Vec<u8> {
    let len = (30.0 * RATE) as usize;
    let samples: Vec<f32> = (0..len)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / RATE).sin() * level)
        .collect();
    wav::encode(&samples, RATE)
}

/// A two-second break whose first half is 220 Hz and second half is 880 Hz, so the first slice's pitch says
/// which section of the break the markers select.
fn two_tone_break() -> Vec<u8> {
    let len = (2.0 * RATE) as usize;
    let half = len / 2;
    let samples: Vec<f32> = (0..len)
        .map(|i| {
            let hz = if i < half { 220.0 } else { 880.0 };
            (std::f32::consts::TAU * hz * i as f32 / RATE).sin() * 0.5
        })
        .collect();
    wav::encode(&samples, RATE)
}

/// The frequency of the first slice a fresh renderer plays for this state: note C2 (MIDI 36) on step 0, with an
/// open filter so the break's own tone is what the analysis hears.
fn first_slice_hz(shared: &Arc<SharedState>) -> f32 {
    shared.cutoff.set(1.0);
    shared.resonance.set(0.0);
    shared.env_mod.set(0.0);
    shared.decay.set(1.0);
    shared.set_pattern(Arc::new(
        Pattern::from_steps([
            Step::note(Pitch::C, 2),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
        ])
        .notes_from_steps(),
    ));
    shared.tempo_bpm.set(DEFAULT_BPM);
    shared.set_transport(Transport::Playing);
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(shared), 256);
    let mut out = vec![0.0f32; 4_096];
    renderer.render_into(&mut out);
    dominant_hz(&out, RATE)
}

#[test]
fn importing_a_break_decodes_whole_and_normalises() {
    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("long-break.wav");
    std::fs::write(&source, long_quiet_wav(220.0, 0.25)).unwrap();

    let (mut panel, shared) = a_chopper();
    let name = break_card::land_break(&mut panel, &shared, &source, RATE, data.path())
        .expect("a 30-second WAV lands through the break door");
    assert_eq!(name, "long-break");

    let brk = shared.chopper_break();
    assert_eq!(brk.name, "long-break");
    assert_eq!(
        brk.sample.len(),
        30 * RATE as usize,
        "the break decodes whole, past the old ten-second cap"
    );
    let loudest = brk
        .sample
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    assert!(
        (loudest - CEILING).abs() < 1e-3,
        "the break is normalised to CEILING: peak {loudest}"
    );
    assert!(
        (brk.bar_start - 0.0).abs() < 1e-4,
        "a fresh break's START defaults to zero: {}",
        brk.bar_start
    );
    assert!(
        (brk.bar_end - 30.0).abs() < 0.01,
        "a fresh break's END defaults to the decoded duration: {}",
        brk.bar_end
    );
    assert!(panel.chopper_card, "landing a break opens the card");
    assert!(panel.dirty, "landing a break marks the session unsaved");

    // The stored WAV is mono, i16, under <data>/breaks/, and holds the normalised samples at the engine rate.
    let path = persist::break_path(data.path(), &name).expect("the name has a break path");
    assert!(
        path.is_file(),
        "the break is written under <data>/breaks/: {path:?}"
    );
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        bytes.starts_with(b"RIFF"),
        "the stored break is a RIFF/WAVE file"
    );
    assert_eq!(
        &bytes[22..24],
        &1u16.to_le_bytes(),
        "the stored break is mono"
    );
    let stored = wav::decode_full(&bytes, RATE).unwrap();
    assert_eq!(stored.len(), brk.sample.len());
    let stored_peak = stored
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    assert!(
        (stored_peak - CEILING).abs() < 1e-3,
        "the stored WAV keeps the CEILING peak: {stored_peak}"
    );

    // A different file with the same stem lands beside the taken name.
    let other = source_dir.path().join("other").join("long-break.wav");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, long_quiet_wav(330.0, 0.2)).unwrap();
    let second = break_card::land_break(&mut panel, &shared, &other, RATE, data.path())
        .expect("a second break lands beside the taken name");
    assert_eq!(second, "long-break-2");
    assert!(
        persist::break_path(data.path(), &second)
            .expect("a plain name has a path")
            .is_file(),
        "the second break is written beside the first"
    );
}

#[test]
fn the_break_card_sets_bar_markers_and_reslices() {
    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("two-tone.wav");
    std::fs::write(&source, two_tone_break()).unwrap();
    let (mut panel, shared) = a_chopper();
    break_card::land_break(&mut panel, &shared, &source, RATE, data.path())
        .expect("the two-tone break lands");
    assert!(panel.chopper_card, "the card opens on landing");

    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let card = break_card::break_card_layout(l.panel, s);
    for (what, rect) in [
        ("wave", card.wave),
        ("start field", card.start_field),
        ("end field", card.end_field),
        ("load", card.load),
        ("close", card.close),
    ] {
        assert!(
            card.area.contains_rect(rect) && l.panel.contains_rect(card.area),
            "the {what} sits inside the card inside the panel: {rect:?}"
        );
    }

    let x_at = |seconds: f32| {
        card.x_of(seconds, 2.0)
            .clamp(card.wave.left() + 1.0, card.wave.right() - 1.0)
    };
    let y = card.wave.center().y;

    // Before any drag, slice 0 is the first half of the 0..2 s break: 220 Hz.
    let before_hz = first_slice_hz(&shared);
    assert!(
        (before_hz - 220.0).abs() < 30.0,
        "slice 0 of the whole break is the 220 Hz half, got {before_hz}"
    );

    // Drag START to the middle: 1.0 s. END stays at the duration.
    panel.dirty = false;
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(0.0), y),
        Pos2::new(card.x_of(1.0, 2.0), y),
    );
    let brk = shared.chopper_break();
    assert!(
        (brk.bar_start - 1.0).abs() < 0.05,
        "dragging START to the middle sets 1.0 s: {}",
        brk.bar_start
    );
    assert!(
        (brk.bar_end - 2.0).abs() < 0.01,
        "END stays at the break's end: {}",
        brk.bar_end
    );
    assert!(panel.dirty, "dragging a handle marks the session unsaved");

    // Drag END to 1.5 s.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_end), y),
        Pos2::new(card.x_of(1.5, 2.0), y),
    );
    let brk = shared.chopper_break();
    assert!(
        (brk.bar_end - 1.5).abs() < 0.05,
        "dragging END sets END: {}",
        brk.bar_end
    );
    assert!(
        brk.bar_end > brk.bar_start,
        "the markers stay ordered: {}..{}",
        brk.bar_start,
        brk.bar_end
    );

    // Drag END left of START: END clamps to START and the span stays non-empty.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_end), y),
        Pos2::new(card.wave.left() - 80.0, y),
    );
    let brk = shared.chopper_break();
    assert!(
        brk.bar_start >= 0.0 && brk.bar_end > brk.bar_start,
        "END clamps to START without collapsing the span: {}..{}",
        brk.bar_start,
        brk.bar_end
    );
    assert!(
        (brk.bar_start - 1.0).abs() < 0.05,
        "START did not move: {}",
        brk.bar_start
    );

    // Drag START past the break's left edge: clamps to zero.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_start), y),
        Pos2::new(card.wave.left() - 80.0, y),
    );
    let brk = shared.chopper_break();
    assert!(
        brk.bar_start.abs() < 1e-4,
        "START clamps to zero: {}",
        brk.bar_start
    );

    // Drag START past the right edge: clamps to END, keeping the span.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_start), y),
        Pos2::new(card.wave.right() + 80.0, y),
    );
    let brk = shared.chopper_break();
    assert!(
        brk.bar_start < brk.bar_end && brk.bar_end <= 2.0 + 1e-4,
        "START clamps to END and the break: {}..{}",
        brk.bar_start,
        brk.bar_end
    );

    // Drag END past the right edge: clamps to the break's duration.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_end), y),
        Pos2::new(card.wave.right() + 80.0, y),
    );
    let brk = shared.chopper_break();
    assert!(
        (brk.bar_end - 2.0).abs() < 1e-4,
        "END clamps to the duration: {}",
        brk.bar_end
    );

    // Drag START back to 1.0 s: the bar is now 1.0..2.0 s, so slice 0 is the second half's 880 Hz.
    drag(
        &ctx,
        &mut panel,
        &shared,
        Pos2::new(x_at(brk.bar_start), y),
        Pos2::new(card.x_of(1.0, 2.0), y),
    );
    let brk = shared.chopper_break();
    assert!((brk.bar_start - 1.0).abs() < 0.05);
    assert!((brk.bar_end - 2.0).abs() < 1e-4);
    let after_hz = first_slice_hz(&shared);
    assert!(
        (after_hz - 880.0).abs() < 60.0,
        "after the marker move the renderer's slice 0 starts at 1.0 s and plays 880 Hz, got {after_hz}"
    );

    // The two marker fields accept a typed time and refuse a non-number with a notice.
    click(&ctx, &mut panel, &shared, card.start_field.center());
    assert!(
        panel.chopper_start_editing,
        "the START field takes the keyboard"
    );
    panel.chopper_start_text.clear();
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("1.25".to_string())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Enter, Modifiers::default())],
    );
    assert!(
        (shared.chopper_break().bar_start - 1.25).abs() < 1e-3,
        "typing 1.25 sets START: {}",
        shared.chopper_break().bar_start
    );
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, card.end_field.center());
    panel.chopper_end_text.clear();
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
        (shared.chopper_break().bar_end - 2.0).abs() < 1e-4,
        "an invalid END field writes nothing: {}",
        shared.chopper_break().bar_end
    );
    assert!(!panel.dirty, "a refused edit is not a change");
    let notice = panel
        .notice_now(std::time::Instant::now())
        .unwrap_or_default();
    assert!(
        notice.contains("not a time in seconds"),
        "an invalid field is a notice: {notice:?}"
    );

    // CLOSE puts the card away; the heading opens it again; Escape closes it.
    click(&ctx, &mut panel, &shared, card.close.center());
    assert!(!panel.chopper_card, "CLOSE dismisses the card");
    let heading = break_card::heading_cell(&l);
    click(&ctx, &mut panel, &shared, heading.center());
    assert!(panel.chopper_card, "the break heading opens the card");
    assert!(
        dispatch::escape(&mut panel, &shared),
        "Escape closes the break card"
    );
    assert!(!panel.chopper_card, "Escape dismissed the card");

    // LOAD opens the browser on the chopper's door.
    click(&ctx, &mut panel, &shared, heading.center());
    let card = break_card::break_card_layout(l.panel, s);
    click(&ctx, &mut panel, &shared, card.load.center());
    assert!(panel.sample_browser.open, "LOAD opens the sample browser");
    assert_eq!(
        panel.sample_door,
        Some(acid_app::ui::SampleDoor::Chopper(1)),
        "the browser knows which device's door opened it"
    );
}

#[test]
fn a_missing_break_shows_missing_and_stays_silent() {
    let data = tempfile::tempdir().unwrap();

    // A chopper that has never held a break reads NO BREAK.
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "NO BREAK"),
        "a fresh chopper paints NO BREAK: {text:?}"
    );

    // A saved break name whose file is gone leaves the machine silent and the face reading MISSING.
    shared.set_want_chopper_break(Some("gone.wav".to_string()));
    shared.set_chopper_break("gone.wav".to_string(), Arc::from(Vec::new()), 0.0, 0.0);
    use acid_app::device::Rack;
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    let rack_state = Arc::clone(&rack.devices()[index].state);
    rack_state.set_want_chopper_break(Some("gone.wav".to_string()));
    rack_state.set_chopper_break("gone.wav".to_string(), Arc::from(Vec::new()), 0.0, 0.0);
    let notices = persist::fill_chopper_breaks(&rack, RATE, data.path());
    assert!(
        notices.iter().any(|notice| notice.contains("gone.wav")),
        "a missing break is a notice: {notices:?}"
    );
    let loaded = rack_state.chopper_break();
    assert_eq!(loaded.name, "gone.wav");
    assert!(
        loaded.sample.is_empty(),
        "a missing break publishes no samples, so the machine stays silent"
    );
    assert_eq!(rack_state.want_chopper_break(), None);

    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "MISSING"),
        "a break name with no audio reads MISSING: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "NO BREAK"),
        "MISSING replaces NO BREAK: {text:?}"
    );

    // The renderer stays silent and does not panic on a missing break.
    shared.cutoff.set(1.0);
    shared.set_pattern(Arc::new(
        Pattern::from_steps([Step::note(Pitch::C, 2)]).notes_from_steps(),
    ));
    shared.set_transport(Transport::Playing);
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&shared), 256);
    let mut out = vec![0.0f32; 4_096];
    renderer.render_into(&mut out);
    assert!(
        peak(&out) == 0.0,
        "a missing break renders exact silence, got peak {}",
        peak(&out)
    );

    // The same through a rate-change republish: the name is kept, the sample stays empty, a notice says so.
    rack_state.set_chopper_break(
        "gone.wav".to_string(),
        Arc::from(vec![0.5f32; 8]),
        0.25,
        0.75,
    );
    let notices = persist::republish_chopper_breaks(&rack, RATE, data.path());
    assert!(
        notices.iter().any(|notice| notice.contains("gone.wav")),
        "republishing a gone break is a notice: {notices:?}"
    );
    let brk = rack_state.chopper_break();
    assert_eq!(brk.name, "gone.wav");
    assert!(brk.sample.is_empty(), "the missing break is silent");
    assert!(
        (brk.bar_start - 0.25).abs() < 1e-4 && (brk.bar_end - 0.75).abs() < 1e-4,
        "the markers are kept for a later repair: {}..{}",
        brk.bar_start,
        brk.bar_end
    );
}

#[test]
fn a_saved_break_loads_from_the_breaks_store_and_resolves_its_markers() {
    use acid_app::device::Rack;

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("saved.wav");
    std::fs::write(&source, two_tone_break()).unwrap();
    let (mut panel, shared) = a_chopper();
    let name = break_card::land_break(&mut panel, &shared, &source, RATE, data.path())
        .expect("the break lands");

    // A saved document names the stored break with bar_end 0.0 (the whole sample).
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_chopper_break(Some(name.clone()));
    state.set_chopper_break(name.clone(), Arc::from(Vec::new()), 0.0, 0.0);
    assert!(
        persist::fill_chopper_breaks(&rack, RATE, data.path()).is_empty(),
        "a stored break loads with no notice"
    );
    let brk = state.chopper_break();
    assert_eq!(brk.name, name);
    assert_eq!(brk.sample.len(), 2 * RATE as usize);
    assert!(
        brk.bar_start.abs() < 1e-4,
        "START stays at zero: {}",
        brk.bar_start
    );
    assert!(
        (brk.bar_end - 2.0).abs() < 0.01,
        "bar_end 0.0 resolves to the decoded duration: {}",
        brk.bar_end
    );

    // Stored markers past the duration are clamped into the break.
    state.set_want_chopper_break(Some(name.clone()));
    state.set_chopper_break(name.clone(), Arc::from(Vec::new()), 1.5, 9.0);
    persist::fill_chopper_breaks(&rack, RATE, data.path());
    let brk = state.chopper_break();
    assert!(
        (brk.bar_start - 1.5).abs() < 1e-3,
        "START is kept when it fits: {}",
        brk.bar_start
    );
    assert!(
        (brk.bar_end - 2.0).abs() < 0.01,
        "an overlong END clamps to the duration: {}",
        brk.bar_end
    );

    // A rate change re-decodes the break at the new rate and preserves the markers in seconds.
    state.set_chopper_break(name.clone(), Arc::from(Vec::new()), 0.25, 0.75);
    assert!(
        persist::republish_chopper_breaks(&rack, 44_100.0, data.path()).is_empty(),
        "the stored break re-decodes at the new rate"
    );
    let brk = state.chopper_break();
    assert!((brk.bar_start - 0.25).abs() < 1e-3);
    assert!((brk.bar_end - 0.75).abs() < 1e-3);
    let expected = (2.0 * 44_100.0) as usize;
    assert!(
        (brk.sample.len() as i64 - expected as i64).abs() <= 2,
        "the break is re-decoded at 44.1 kHz: {} samples",
        brk.sample.len()
    );
}

/// One frame at `screen()` with the panel painted, answering everything it drew.
fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> eframe::egui::FullOutput {
    run_frame(ctx, screen(), panel, shared, vec![])
}

/// A hand on a dial at `at`: a warm-up frame, the press, one move upward by `dy` pixels, and the release.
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
        vec![Event::PointerMoved(Pos2::new(at.x, at.y - dy))],
    );
    run_on(ctx, panel, shared, vec![release(at)]);
}

fn midi_press(shared: &SharedState, note: u8, velocity: u8) {
    shared.notes.press(note);
    assert!(shared.waiting.push(note, velocity), "the queue has room");
}

fn midi_release(shared: &SharedState, note: u8) {
    shared.notes.release(note);
    assert!(
        shared.waiting.push_release(note),
        "the queue has room for the release"
    );
}

#[test]
fn the_chopper_face_draws_its_dials_speed_adsr_lfos_and_keys() {
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let frame = paint(&ctx, &mut panel, &shared);
    let text = painted_text(&frame);
    for wanted in [
        "TUNING",
        "CUT OFF",
        "RESONANCE",
        "ENV MOD",
        "DECAY",
        "ACCENT",
        "SPEED",
        "NORM",
        "ADSR",
        "LFO1",
        "LFO2",
        "NO BREAK",
        "RANDOM",
        "REPEAT RANDOM",
        "AMOUNT",
        "BARS",
        "RESET",
        "NOW",
    ] {
        assert!(
            text.iter().any(|line| line == wanted),
            "the face paints {wanted:?}: {text:?}"
        );
    }
    let unwanted = ["ZONE", "PATCH", "HALF", "DOUBLE", "CHROM"];
    for absent in unwanted {
        assert!(
            !text.iter().any(|line| line == absent),
            "the chopper face paints no {absent:?}: {text:?}"
        );
    }

    // `SPEED` is the seventh tone cell; `STRETCH` and `QUALITY` fill the DEVICE box's two bottom-row key cells, while
    // `RESET` is the PATTERN box's second spare key and `REPEAT RANDOM`/`BARS` share the RANDOM box's top row;
    // `AMOUNT` sits in the shared row's `SCALE` cell where the other faces keep `CHROM`. The geometry holds at every
    // layout scale.
    for window in [screen(), design_screen()] {
        let l = layout(window);
        let s = scale(window);
        let speed = chopper_panel::speed_cell(&l);
        assert!(l.knobs.area.contains_rect(speed));
        let device = device_box::layout(&l);
        let keys = device_box::key_cells(&device, 2);
        let stretch = chopper_panel::stretch_cell(&l);
        let quality = chopper_panel::quality_cell(&l);
        let repeat = chopper_panel::repeat_random_rect(&l, s);
        let reset = chopper_panel::reset_cell(&l, DeviceKind::Chopper);
        let bars = chopper_panel::bars_cell(&l, s);
        let amount = chopper_panel::amount_cell(&l, s);
        let pattern = pattern_box::layout(&l, DeviceKind::Chopper);
        let random = random_box::layout(&l, DeviceKind::Chopper);
        assert_eq!(stretch, keys[0], "STRETCH is the first DEVICE key cell");
        assert_eq!(quality, keys[1], "QUALITY is the second DEVICE key cell");
        assert!(
            device.outer.contains_rect(stretch) && device.outer.contains_rect(quality),
            "STRETCH and QUALITY sit inside the DEVICE box"
        );
        assert_eq!(
            reset,
            pattern_box::layout(&l, DeviceKind::Chopper).reset,
            "RESET is the PATTERN box's second spare"
        );
        assert!(
            pattern.outer.contains_rect(reset),
            "RESET sits inside the PATTERN box: {reset:?}"
        );
        for (name, rect) in [("REPEAT RANDOM", repeat), ("BARS", bars)] {
            assert!(
                random.outer.contains_rect(rect),
                "{name} stays in the RANDOM box: {rect:?}"
            );
        }
        assert!(
            quality.width() > 0.0,
            "QUALITY keeps a positive width: {quality:?}"
        );
        assert!(
            quality.left() >= stretch.right(),
            "QUALITY starts at or right of STRETCH: {quality:?} vs {stretch:?}"
        );
        assert!(
            !quality.intersects(stretch),
            "QUALITY and STRETCH do not overlap"
        );
        assert!(
            !stretch.intersects(reset) && !quality.intersects(reset),
            "STRETCH and QUALITY are clear of RESET"
        );
        assert!(
            !stretch.intersects(repeat) && !stretch.intersects(bars),
            "STRETCH is clear of the right-hand cluster"
        );
        assert!(
            !quality.intersects(repeat) && !quality.intersects(bars),
            "QUALITY is clear of the right-hand cluster"
        );
        assert!(
            !repeat.intersects(bars),
            "REPEAT RANDOM and BARS do not overlap"
        );
        assert!(
            device.main_bottom.contains_rect(stretch)
                && device.main_bottom.contains_rect(quality)
                && !repeat.intersects(l.perform)
                && !bars.intersects(l.perform),
            "STRETCH/QUALITY sit in the DEVICE bottom row and REPEAT RANDOM/BARS clear the shared row"
        );
        assert_eq!(
            amount, random.scale,
            "AMOUNT sits in the RANDOM box's scale cell"
        );
    }
    assert_eq!(
        acid_app::ui::selector_ids(DeviceKind::Chopper),
        &[chopper_panel::SPEED_SELECTOR_ID],
        "the chopper face owns the SPEED selector's id"
    );
}

#[test]
fn speed_cycles_half_norm_double_and_persists() {
    // A `Device` holds the state the save path reads, so the value the face writes is checked all the way to a reload.
    let device = Device::new(DeviceKind::Chopper, 1);
    let shared = Arc::clone(&device.state);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "CHOPPER 1".to_string(),
        kind: DeviceKind::Chopper,
        number: 1,
        scheme: Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;

    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let selector = stepper::layout_in(chopper_panel::speed_cell(&l), l.knobs.area.height(), s);

    assert_eq!(shared.chopper_speed(), 1, "SPEED launches at NORM");
    let frame = paint(&ctx, &mut panel, &shared);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "NORM"),
        "the well reads NORM: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "HALF" || line == "DOUBLE"),
        "only the current detent is shown: {text:?}"
    );

    // Up cycles NORM -> DOUBLE -> HALF -> NORM: the detents run HALF, NORM, DOUBLE in that order.
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, selector.up.center());
    assert_eq!(shared.chopper_speed(), 2, "SPEED steps up to DOUBLE");
    assert!(panel.dirty, "moving SPEED marks the session unsaved");
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        text.iter().any(|line| line == "DOUBLE"),
        "the well reads DOUBLE: {text:?}"
    );

    click(&ctx, &mut panel, &shared, selector.up.center());
    assert_eq!(
        shared.chopper_speed(),
        0,
        "DOUBLE steps up and wraps to HALF"
    );
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        text.iter().any(|line| line == "HALF"),
        "the well reads HALF: {text:?}"
    );

    click(&ctx, &mut panel, &shared, selector.up.center());
    assert_eq!(shared.chopper_speed(), 1, "HALF steps up to NORM");

    // Down goes the other way and comes to rest on HALF.
    click(&ctx, &mut panel, &shared, selector.down.center());
    assert_eq!(shared.chopper_speed(), 0, "NORM steps down to HALF");

    let saved = persist::saved_device_from(&device);
    assert_eq!(
        saved.chopper.speed, 0,
        "the speed the face wrote is the speed the save reads"
    );
    let reloaded = persist::saved_device_to_shared(&saved, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(
        reloaded.chopper_speed(),
        0,
        "the saved speed reloads and the face reads it back"
    );
}

#[test]
fn the_chopper_face_has_a_stretch_key() {
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let l = layout(screen());
    let stretch = chopper_panel::stretch_cell(&l);

    let frame = paint(&ctx, &mut panel, &shared);
    let text = painted_text(&frame);
    assert!(
        !text.iter().any(|line| line == "STRETCH"),
        "the mode key reads SPEED while STRETCH is off: {text:?}"
    );
    assert!(
        text.iter().filter(|line| *line == "SPEED").count() >= 2,
        "both the SPEED selector and the mode key paint SPEED: {text:?}"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert!(!shared.chopper_stretch(), "STRETCH is off at launch");
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(
        shared.chopper_stretch(),
        "clicking the mode key turns STRETCH on"
    );
    assert!(panel.dirty, "toggling STRETCH marks the session unsaved");
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        text.iter().any(|line| line == "STRETCH"),
        "the mode key reads STRETCH while it is on: {text:?}"
    );
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(
        !shared.chopper_stretch(),
        "clicking the mode key again turns STRETCH off"
    );
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !text.iter().any(|line| line == "STRETCH"),
        "the mode key returns to SPEED when switched off: {text:?}"
    );
    let off = hover(&ctx, &mut panel, &shared, screen(), stretch.center()).join(" ");
    assert!(
        off.contains("SPEED MODE") && off.contains("Click to switch to STRETCH"),
        "the mode key's off tooltip describes SPEED mode and the switch: {off:?}"
    );
    click(&ctx, &mut panel, &shared, stretch.center());
    assert!(shared.chopper_stretch());
    let on = hover(&ctx, &mut panel, &shared, screen(), stretch.center()).join(" ");
    assert!(
        on.contains("STRETCH") && on.contains("Click to switch to tape-style SPEED"),
        "the mode key's on tooltip describes STRETCH mode and the switch: {on:?}"
    );
}

#[test]
fn the_chopper_face_has_a_quality_key() {
    use acid_app::stretch_quality::StretchQuality;

    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let l = layout(screen());
    let quality = chopper_panel::quality_cell(&l);
    assert!(matches!(StretchQuality::read(&shared), StretchQuality::HiQ));

    let frame = paint(&ctx, &mut panel, &shared);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "HI-Q"),
        "the quality key reads HI-Q at launch: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "LIVE"),
        "LIVE is not painted at launch: {text:?}"
    );
    assert!(!shared.chopper_live(), "quality launches on HI-Q");
    run_on(&ctx, &mut panel, &shared, vec![]);

    panel.dirty = false;
    click(&ctx, &mut panel, &shared, quality.center());
    assert!(
        shared.chopper_live(),
        "clicking the quality key switches to LIVE"
    );
    assert!(panel.dirty, "switching quality marks the session unsaved");
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        text.iter().any(|line| line == "LIVE"),
        "the quality key reads LIVE when lit: {text:?}"
    );
    assert!(
        !text.iter().any(|line| line == "HI-Q"),
        "HI-Q is not painted while LIVE: {text:?}"
    );

    let live_tip = hover(&ctx, &mut panel, &shared, screen(), quality.center()).join(" ");
    assert!(
        live_tip.contains("LIVE") && live_tip.contains("Click to switch to HI-Q"),
        "the lit key's tooltip describes LIVE and the switch: {live_tip:?}"
    );

    click(&ctx, &mut panel, &shared, quality.center());
    assert!(
        !shared.chopper_live(),
        "clicking the quality key again returns to HI-Q"
    );
    let text = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        text.iter().any(|line| line == "HI-Q"),
        "the quality key reads HI-Q again: {text:?}"
    );
    let dark_tip = hover(&ctx, &mut panel, &shared, screen(), quality.center()).join(" ");
    assert!(
        dark_tip.contains("HI-Q") && dark_tip.contains("Click to switch to LIVE"),
        "the dark key's tooltip describes HI-Q and the switch: {dark_tip:?}"
    );
}

#[test]
fn the_chopper_quality_key_is_not_learnable() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::ui::learn::Step;

    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let quality = chopper_panel::quality_cell(&l);
    let target_colour = theme::palette(Scheme::Black).learn_target;

    assert_eq!(
        ChopperControl::ALL.len(),
        4,
        "quality adds no learnable chopper control"
    );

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
        "the quality key wears no learn outline"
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
        !shared.chopper_live(),
        "clicking the quality key during LEARN changes nothing"
    );
}

#[test]
fn repeat_random_and_amount_change_state() {
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let l = layout(screen());
    let s = scale(screen());
    let repeat = chopper_panel::repeat_random_rect(&l, s);
    let amount = chopper_panel::amount_cell(&l, s);
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert!(!shared.repeat_random(), "REPEAT RANDOM is off at launch");
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, repeat.center());
    assert!(shared.repeat_random(), "REPEAT RANDOM flips on");
    assert!(panel.dirty, "toggling the key marks the session unsaved");
    click(&ctx, &mut panel, &shared, repeat.center());
    assert!(!shared.repeat_random(), "REPEAT RANDOM flips off");

    let before = shared.chopper_amount();
    assert!(
        (before - 0.25).abs() < 1e-6,
        "AMOUNT launches at a quarter: {before}"
    );
    let face = knob::small_face(amount, l.knobs.area.height(), s);
    panel.dirty = false;
    turn(&ctx, &mut panel, &shared, face.face.center(), 45.0);
    let after = shared.chopper_amount();
    assert!(
        after > before + 0.15,
        "dragging the AMOUNT dial up raises it: {before} -> {after}"
    );
    assert!(panel.dirty, "turning AMOUNT marks the session unsaved");

    // The face reads the atomic back, so a value written from outside its dial — a loaded song — is what it shows.
    shared.set_chopper_amount(0.75);
    run_on(&ctx, &mut panel, &shared, vec![]);
    turn(&ctx, &mut panel, &shared, face.face.center(), -45.0);
    assert!(
        shared.chopper_amount() < 0.75,
        "the dial continues from the atomic it read: {}",
        shared.chopper_amount()
    );
}

#[test]
fn the_roll_shows_exactly_the_slice_rows_from_midi_36() {
    let ctx = Context::default();
    let (mut panel, shared) = a_chopper();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.roll = true;
    let l = layout(screen());
    let s = scale(screen());

    for grid in [Grid::Sixteenth, Grid::EighthTriplet, Grid::ThirtySecond] {
        let pattern = Arc::new(Pattern::empty_in(grid));
        shared.set_pattern(Arc::clone(&pattern));
        let n = grid.steps_per_bar();
        let frame = paint(&ctx, &mut panel, &shared);
        let range = roll::range(DeviceKind::Chopper, grid, panel.roll_low);
        assert_eq!(range, roll::RollRange::slices(n), "{grid:?} slice range");
        assert_eq!(
            (range.low, range.rows),
            (36, n),
            "{grid:?} offers exactly its slice rows from MIDI 36"
        );

        // The gutter paints one slice-number label per slice row, and no note name.
        let columns = pattern.len();
        let r = roll::layout_rows(roll_area(&l), columns, n, s);
        let gutter_text: Vec<String> = painted_text_rects(&frame)
            .iter()
            .filter(|(rect, _)| r.gutter.intersects(*rect))
            .map(|(_, text)| text.clone())
            .collect();
        for row in 0..n {
            let label = (row + 1).to_string();
            assert!(
                gutter_text.contains(&label),
                "{grid:?} paints slice {row} ({label}): {gutter_text:?}"
            );
        }
        assert!(
            !gutter_text.iter().any(|line| line.contains(['C', '#'])),
            "{grid:?} paints no note name in the gutter: {gutter_text:?}"
        );

        // A note on the top slice row has a rect; one just past it has none.
        let (top_pitch, top_octave) = edit::from_midi_note(36 + n as u8 - 1);
        let top = Note::new(top_pitch, top_octave, 100, false, 0, 1);
        assert!(
            roll::note_rect(&r, &top, columns, 36).is_some(),
            "{grid:?}: the top slice row is inside the roll"
        );
        let (past_pitch, past_octave) = edit::from_midi_note(36 + n as u8);
        let past = Note::new(past_pitch, past_octave, 100, false, 0, 1);
        assert!(
            roll::note_rect(&r, &past, columns, 36).is_none(),
            "{grid:?}: a note past the slice rows is not drawn"
        );
    }

    // On the sixteenth grid, clicking the bottom row and the top row writes MIDI 36 and 36 + n - 1.
    let grid = Grid::Sixteenth;
    shared.set_pattern(Arc::new(Pattern::empty_in(grid)));
    let _ = paint(&ctx, &mut panel, &shared);
    let n = grid.steps_per_bar();
    let columns = n;
    let r = roll::layout_rows(roll_area(&l), columns, n, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 2, columns, 0).center(),
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        roll::cell_rect(&r, 4, columns, n - 1).center(),
    );
    let notes: Vec<(u8, i32)> = shared
        .pattern()
        .notes()
        .map(|note| (note.start, note.midi()))
        .collect();
    assert_eq!(
        notes,
        [(2, 36), (4, 36 + n as i32 - 1)],
        "the roll's rows are the slices from MIDI 36, not the full keyboard"
    );

    // The wheel does not scroll a chopper's slice rows.
    let low_before = panel.roll_low;
    wheel_at(&ctx, &mut panel, &shared, r.grid.center(), 120.0);
    assert_eq!(
        panel.roll_low, low_before,
        "the chopper's slice rows do not scroll"
    );
}

#[test]
fn random_on_a_chopper_fills_one_cell_slice_notes() {
    let device = Device::new(DeviceKind::Chopper, 1);
    let shared = Arc::clone(&device.state);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "CHOPPER 1".to_string(),
        kind: DeviceKind::Chopper,
        number: 1,
        scheme: Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    panel.pattern = shared.pattern();

    acid_app::ui::actions::randomise(&mut panel, &shared);

    let pattern = *shared.pattern();
    let n = pattern.len();
    let notes: Vec<Note> = pattern.notes().copied().collect();
    assert!(!notes.is_empty(), "a roll lands on at least one slice");
    for note in notes {
        assert!(
            usize::from(note.start) < n,
            "every slice note starts in the bar"
        );
        assert_eq!(note.length, 1, "every slice note is one cell");
        let slice = note.midi() - i32::from(SLICE_BASE);
        assert!((0..n as i32).contains(&slice), "slice {slice} in 0..{n}");
    }
}

#[test]
fn the_roll_refuses_a_note_outside_the_slice_rows() {
    let ctx = Context::default();
    let (mut panel, shared) = a_chopper();
    shared.set_pattern(Arc::new(Pattern::empty()));
    let _ = paint(&ctx, &mut panel, &shared);
    panel.roll = true;
    panel.step_mode = true;
    panel.selected = 3;
    let _ = paint(&ctx, &mut panel, &shared);

    // MIDI 60 is past a sixteenth grid's last slice (36..52): nothing is written and a notice says why.
    midi_press(&shared, 60, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 60);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "a note outside the slice rows is refused"
    );
    assert_eq!(
        panel.selected, 3,
        "a refused note does not walk the column on"
    );
    let notice = panel
        .notice_now(std::time::Instant::now())
        .unwrap_or_default();
    assert!(
        notice.contains("slice"),
        "the refusal is a notice on the status line: {notice:?}"
    );

    // A slice note (MIDI 36 + 4 = 40) lands on the selected column and walks.
    midi_press(&shared, 40, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);
    midi_release(&shared, 40);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let note = shared
        .pattern()
        .notes()
        .next()
        .copied()
        .expect("a slice note lands");
    assert_eq!((note.start, note.midi()), (3, 40));
    assert_eq!(
        panel.selected, 4,
        "step mode walks after writing a slice note"
    );
}

/// A rack holding one CHOPPER whose bank slot and live pattern both start on `pattern`, so a re-roll has a stored
/// pattern to leave alone.
fn chopper_rack(pattern: Pattern) -> (Rack, usize) {
    let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    rack.set_tempo_bpm(120.0);
    let device = rack.device_mut_at(index).expect("index in range");
    device.bank.replace(device.bank.current(), pattern);
    device.state.set_pattern(Arc::new(pattern));
    (rack, index)
}

/// One slice trigger on the first step, MIDI 36: slice 0.
fn slice_pattern() -> Pattern {
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, DEFAULT_VELOCITY, false, 0, 1))
        .expect("room for a note");
    pattern
}

/// Run the playhead through one whole bar, one frame per step, so the bar line comes round once.
fn run_bar(rack: &Rack, index: usize, runner: &mut Runner, seed: u64) {
    let state = &rack.devices()[index].state;
    for step in 0..state.pattern().len() {
        state.position.store(step, Ordering::Relaxed);
        runner.pump(rack, seed);
    }
}

/// One bar's `AMOUNT` roll at `amount`, seeded with `seed`: what the running CHOPPER publishes with REPEAT RANDOM on and
/// `BARS` one so the first bar fires.
fn roll_one_bar(seed: u64, amount: f32, start: Pattern) -> Pattern {
    let (rack, index) = chopper_rack(start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(1);
    state.set_chopper_amount(amount);
    let mut runner = Runner::new();
    run_bar(&rack, index, &mut runner, seed);
    *state.pattern()
}

#[test]
fn repeat_random_rerolls_at_each_bar_wrap_and_is_deterministic() {
    // The same seed and amount roll the same bar, bar after bar.
    let rolled = roll_one_bar(42, 1.0, slice_pattern());
    assert_eq!(
        rolled,
        roll_one_bar(42, 1.0, slice_pattern()),
        "seed + amount give the same roll"
    );
    // AMOUNT 0 is the identity: the bar comes back exactly as it went in.
    assert_eq!(
        roll_one_bar(42, 0.0, slice_pattern()),
        slice_pattern(),
        "AMOUNT 0 changes nothing"
    );
    // AMOUNT 1.0 re-decides every step, so the bar it started from makes no difference at all — whether it started
    // empty, with one slice, or with a different slice on every step.
    assert_eq!(
        rolled,
        roll_one_bar(42, 1.0, Pattern::empty()),
        "AMOUNT 1.0 re-rolls every step"
    );
    let mut full = Pattern::empty();
    for at in 0..16u8 {
        let (pitch, octave) = edit::from_midi_note(SLICE_BASE + at);
        full.add_note(Note::new(pitch, octave, DEFAULT_VELOCITY, false, at, 1))
            .expect("room for a note");
    }
    assert_eq!(
        rolled,
        roll_one_bar(42, 1.0, full),
        "AMOUNT 1.0 re-rolls every step, whatever the bar held"
    );

    // BARS = 1 fires every bar: the CHOPPER re-rolls slices at AMOUNT, and AMOUNT 0 is the identity.
    let cadence_roll = |seed: u64, amount: f32| {
        let (rack, index) = chopper_rack(slice_pattern());
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        state.set_repeat_random_bars(1);
        state.set_chopper_amount(amount);
        let mut runner = Runner::new();
        run_bar(&rack, index, &mut runner, seed);
        *state.pattern()
    };
    assert_eq!(
        cadence_roll(42, 0.75),
        randomise::rerolled_slices(slice_pattern(), 42, 0.75, 16),
        "BARS 1 rolls slices at AMOUNT"
    );
    assert_eq!(
        cadence_roll(42, 0.0),
        slice_pattern(),
        "AMOUNT 0 is the identity on a cadence bar"
    );

    // Every rolled slice is inside the slice notes `0..n`, on every grid, for every seed.
    for grid in Grid::ALL {
        let n = grid.steps_per_bar();
        for seed in [0u64, 1, 7, 42, 99] {
            let rolled = randomise::rerolled_slices(Pattern::empty_in(grid), seed, 1.0, n);
            for note in rolled.notes() {
                let midi = note.midi();
                assert!(
                    (i32::from(SLICE_BASE)..i32::from(SLICE_BASE) + n as i32).contains(&midi),
                    "{}: seed {seed} rolled MIDI {midi} outside the {n} slices",
                    grid.name()
                );
            }
        }
    }

    // The roll is a bar-line event: one roll per bar, however long the playhead rests on the last step.
    let (rack, index) = chopper_rack(slice_pattern());
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_chopper_amount(1.0);
    let mut runner = Runner::new();
    let mut rolls = 0;
    for step in [0usize, 1, 14, 15, 15, 15, 0, 14, 15] {
        state.position.store(step, Ordering::Relaxed);
        if !runner.pump(&rack, 42).published.is_empty() {
            rolls += 1;
        }
    }
    assert_eq!(
        rolls, 2,
        "the bar line rolls once per bar and never twice on a held last step"
    );
}

#[test]
fn repeat_random_never_writes_the_bank_pattern() {
    let start = slice_pattern();
    let (mut rack, index) = chopper_rack(start);
    let number = rack.devices()[index].number;
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    // `BARS` one so each of the three bars rolls slices at `AMOUNT`.
    state.set_repeat_random_bars(1);
    state.set_chopper_amount(1.0);
    let mut runner = Runner::new();

    // Three bars run past the bar line, a fresh seed each one: the live pattern walks away from the stored one.
    for seed in 1..=3u64 {
        run_bar(&rack, index, &mut runner, seed);
    }
    let live = *state.pattern();
    assert_ne!(live, start, "the live pattern evolved while the key was on");
    let bank = *rack.devices()[index].bank.current_pattern();
    assert_eq!(bank.grid, start.grid, "the bank's grid is untouched");
    assert_eq!(bank.steps, start.steps, "the bank's steps are untouched");
    assert_eq!(bank.notes, start.notes, "the bank's notes are untouched");

    // Turning the key off asks to commit the evolved pattern, and committing writes it into the bank like a hand edit.
    state.set_repeat_random(false);
    let pump = runner.pump(&rack, 4);
    assert_eq!(
        pump.commits,
        vec![number],
        "unticking REPEAT RANDOM asks to commit the evolved pattern"
    );
    assert!(
        acid_app::repeat_random::commit(&mut rack, number),
        "commit writes the evolved pattern into the bank"
    );
    let bank = *rack.devices()[index].bank.current_pattern();
    assert_eq!(bank, live, "the bank now holds the evolved pattern");
}

#[test]
fn a_chopper_control_can_be_learned_from_the_face() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::midi::performance::PerformanceTarget;
    use acid_app::ui::learn::Step;

    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let screen = design_screen();
    let l = layout(screen);
    let s = scale(screen);
    let device = panel.face_device();
    let target_colour = theme::palette(Scheme::Black).learn_target;

    for control in ChopperControl::ALL {
        let target = match control {
            ChopperControl::RepeatRandom => {
                acid_app::random_control::RandomBoxControl::RepeatRandom.learn_target(device)
            }
            ChopperControl::Speed | ChopperControl::Amount | ChopperControl::Stretch => {
                control.learn_target(device)
            }
        };
        let rect = match control {
            ChopperControl::Speed => chopper_panel::speed_cell(&l),
            ChopperControl::RepeatRandom => chopper_panel::repeat_random_rect(&l, s),
            ChopperControl::Amount => chopper_panel::amount_cell(&l, s),
            ChopperControl::Stretch => chopper_panel::stretch_cell(&l),
        };
        learn::cancel(&panel.performance);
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
        let expected = match control {
            ChopperControl::RepeatRandom => PerformanceTarget::RandomBox {
                device,
                control: acid_app::random_control::RandomBoxControl::RepeatRandom,
            },
            ChopperControl::Speed | ChopperControl::Amount | ChopperControl::Stretch => {
                PerformanceTarget::Chopper { device, control }
            }
        };
        assert_eq!(
            target, expected,
            "{control:?} teaches its target on the CHOPPER face"
        );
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

/// A one-second 600 Hz break whose pattern strikes slice 0 on step 0 and nothing else, with the tone open and the
/// amp envelope flat so the analysis hears the break's own pitch and the slice's own length.
fn chopper_playing_a_600hz_break(speed: u8, stretch: bool) -> Arc<SharedState> {
    let shared = SharedState::for_kind(DeviceKind::Chopper);
    let len = RATE as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    shared.set_chopper_break("tone.wav".to_string(), sample, 0.0, 1.0);
    shared.set_chopper_speed(speed);
    shared.set_chopper_stretch(stretch);
    shared.cutoff.set(1.0);
    shared.resonance.set(0.0);
    shared.env_mod.set(0.0);
    shared.decay.set(1.0);
    shared.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 1.0,
        sustain: 1.0,
        release: 0.0,
    });
    shared.set_pattern(Arc::new(
        Pattern::from_steps([
            Step::note(Pitch::C, 2),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
            Step::rest(),
        ])
        .notes_from_steps(),
    ));
    shared.tempo_bpm.set(DEFAULT_BPM);
    shared.set_transport(Transport::Playing);
    shared
}

/// Render `samples` through a fresh renderer at `RATE` for `shared`'s CHOPPER.
fn render_chopper(shared: &Arc<SharedState>, samples: usize) -> Vec<f32> {
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(shared), 256);
    let mut out = vec![0.0f32; samples];
    renderer.render_into(&mut out);
    out
}

/// The same open 600 Hz CHOPPER setup over a break `seconds` long, so a longer slice has room for pitch analysis
/// after SPEED DOUBLE and a tempo change.
fn chopper_playing_long_600hz_break(speed: u8, stretch: bool, seconds: f32) -> Arc<SharedState> {
    let shared = chopper_playing_a_600hz_break(speed, stretch);
    let len = (RATE * seconds) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    shared.set_chopper_break("tone.wav".to_string(), sample, 0.0, seconds);
    shared
}

#[test]
fn stretch_renditions_are_prepared_only_when_asked() {
    use acid_app::state::ChopperStretch;

    let len = (0.5 * RATE) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();

    // A CHOPPER in a rack with STRETCH off: a pump prepares nothing and leaves the break alone.
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    let shared = Arc::clone(&rack.devices()[index].state);
    shared.set_chopper_break("tone.wav".to_string(), Arc::clone(&sample), 0.0, 0.5);
    assert!(!shared.chopper_stretch(), "STRETCH launches off");
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "a pump with STRETCH off prepares nothing"
    );
    assert!(
        shared.chopper_break().stretch.is_none(),
        "no rendition was attached with STRETCH off"
    );
    assert!(
        !chopper_stretch::prepare(&shared, RATE),
        "prepare with STRETCH off does nothing"
    );
    assert!(shared.chopper_break().stretch.is_none());

    // An empty break with STRETCH on has nothing to stretch.
    let empty = SharedState::for_kind(DeviceKind::Chopper);
    empty.set_chopper_stretch(true);
    assert!(
        !chopper_stretch::prepare(&empty, RATE),
        "an empty break has nothing to stretch"
    );
    assert!(empty.chopper_break().stretch.is_none());

    // STRETCH on: NORM at the default tempo is the break's own length.
    shared.set_chopper_stretch(true);
    assert!(
        chopper_stretch::pump(&rack, RATE),
        "the pump prepares the rendition"
    );
    let brk = shared.chopper_break();
    let stretch = brk
        .stretch
        .as_ref()
        .expect("the break carries its rendition");
    assert!(
        Arc::ptr_eq(&brk.sample, &sample),
        "the break keeps its own sample Arc"
    );
    assert_eq!(brk.sample.len(), len, "the break's samples are untouched");
    assert_eq!(
        stretch.sample.len(),
        len,
        "NORM at the default tempo keeps the break's length"
    );
    assert_eq!(stretch.speed, 1);
    assert_eq!(stretch.tempo_bpm.to_bits(), DEFAULT_BPM.to_bits());
    // A second pump has nothing left to do: the rendition is already attached.
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "an already prepared break is not recomputed"
    );

    // `render_break` on a plain slice gives the same length without touching any state.
    let rendered: ChopperStretch =
        chopper_stretch::render_break(&sample, RATE, 1, DEFAULT_BPM, 0.5, 0);
    assert_eq!(rendered.sample.len(), len);
}

#[test]
fn stretch_rendition_recomputes_when_tempo_speed_tuning_or_transpose_changes() {
    let len = (0.5 * RATE) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    let shared = Arc::clone(&rack.devices()[index].state);
    shared.set_chopper_break("tone.wav".to_string(), sample, 0.0, 0.5);
    shared.set_chopper_stretch(true);
    assert!(chopper_stretch::pump(&rack, RATE));
    let first = shared.chopper_break().stretch.clone().expect("rendition");

    // SPEED HALF at the default tempo doubles the rendered length.
    shared.set_chopper_speed(0);
    assert!(chopper_stretch::pump(&rack, RATE));
    let half = shared.chopper_break().stretch.clone().expect("rendition");
    assert!(!Arc::ptr_eq(&first, &half));
    assert!((half.sample.len() as i64 - 2 * len as i64).abs() <= 2);
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "same key is not recomputed"
    );

    // Doubling the tempo with SPEED HALF cancels the half: tape speed 1 -> original length.
    shared.tempo_bpm.set(DEFAULT_BPM * 2.0);
    assert!(chopper_stretch::pump(&rack, RATE));
    let fast_half = shared.chopper_break().stretch.clone().expect("rendition");
    assert!((fast_half.sample.len() as i64 - len as i64).abs() <= 2);
    assert_eq!(fast_half.tempo_bpm.to_bits(), (DEFAULT_BPM * 2.0).to_bits());

    // TRANS +12 doubles pitch_ratio, so the pitch-preserving rendition is twice as long to keep the same duration.
    shared.set_transpose(12);
    assert!(chopper_stretch::pump(&rack, RATE));
    let transposed = shared.chopper_break().stretch.clone().expect("rendition");
    assert!((transposed.sample.len() as i64 - 2 * len as i64).abs() <= 2);
    assert_eq!(transposed.transpose, 12);

    // Tuning moves the same pitch ratio: at NORM and the default tempo, TUNING at the top (+12 st) doubles
    // pitch_ratio, so the pitch-preserving rendition is twice as long to keep the same duration.
    shared.set_transpose(0);
    shared.set_chopper_speed(1);
    shared.tempo_bpm.set(DEFAULT_BPM);
    shared.tuning.set(1.0);
    assert!(chopper_stretch::pump(&rack, RATE));
    let tuned = shared.chopper_break().stretch.clone().expect("rendition");
    assert_eq!(tuned.tuning_knob.to_bits(), 1.0f32.to_bits());
    assert!((tuned.sample.len() as i64 - 2 * len as i64).abs() <= 2);
}

#[test]
fn the_chopper_prepares_at_a_flat_tempo_lane_and_not_thrash_on_a_moving_one() {
    use acid_app::automation::{self, AutomationLane, AutomationTarget, Curve, tempo_to_lane};
    use acid_app::song::{PlaybackSource, SongSync};

    let sample: Arc<[f32]> = (0..(0.5 * RATE) as usize)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.set_tempo_bpm(120.0);
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    let shared = Arc::clone(&rack.devices()[index].state);
    shared.set_chopper_break("tone.wav".to_string(), sample, 0.0, 0.5);
    shared.set_chopper_stretch(true);
    shared.set_chopper_live(false);

    let mut arrangement = acid_app::arrangement::Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(&mut lane.points, 0, tempo_to_lane(180.0), Curve::Hold);
    arrangement.rack_automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);

    assert!(
        chopper_stretch::pump(&rack, RATE),
        "a flat Tempo lane prepares the rendition"
    );
    let flat = shared.chopper_break().stretch.clone().expect("rendition");
    assert!(
        (flat.tempo_bpm - 180.0).abs() < 1e-3,
        "prepared at the lane BPM, got {}",
        flat.tempo_bpm
    );
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "a flat lane at the same BPM does not re-render"
    );

    // A moving linear lane leaves the attached rendition in place: no per-frame re-render storm.
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(&mut lane.points, 0, tempo_to_lane(120.0), Curve::Linear);
    automation::set_point(&mut lane.points, 96, tempo_to_lane(240.0), Curve::Linear);
    rack.arrangement_mut().rack_automation = vec![lane];
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    for _ in 0..8 {
        assert!(
            !chopper_stretch::pump(&rack, RATE),
            "a moving tempo lane leaves the attached rendition alone"
        );
    }
    let moving = shared.chopper_break().stretch.clone().expect("rendition");
    assert!(
        Arc::ptr_eq(&flat, &moving),
        "no per-frame replacement while the lane moves"
    );
    assert_eq!(rack.tempo_bpm(), 120.0, "manual tempo unchanged");
}

#[test]
fn a_short_break_prepares_finite_renditions() {
    let sample: Arc<[f32]> = (0..128)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    let shared = SharedState::for_kind(DeviceKind::Chopper);
    shared.set_chopper_break("short.wav".to_string(), sample, 0.0, 128.0 / RATE);
    shared.set_chopper_stretch(true);
    shared.set_chopper_speed(0);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "a short break still prepares a rendition"
    );
    let brk = shared.chopper_break();
    let stretch = brk.stretch.as_ref().expect("the rendition is attached");
    assert!((stretch.sample.len() as i64 - 256).abs() <= 2);
    assert!(stretch.sample.iter().all(|s| s.is_finite()));
}

#[test]
fn marker_moves_keep_renditions_and_a_break_swap_clears_them() {
    let len = (0.5 * RATE) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    let shared = SharedState::for_kind(DeviceKind::Chopper);
    shared.set_chopper_stretch(true);
    shared.set_chopper_break("tone.wav".to_string(), Arc::clone(&sample), 0.0, 0.5);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the break's renditions are prepared"
    );
    let prepared = shared
        .chopper_break()
        .stretch
        .clone()
        .expect("the renditions are attached");

    // A marker move keeps the same sample Arc, so the prepared renditions stay attached by pointer.
    shared.set_chopper_break("tone.wav".to_string(), Arc::clone(&sample), 0.1, 0.4);
    let brk = shared.chopper_break();
    assert!(
        (brk.bar_start - 0.1).abs() < 1e-6 && (brk.bar_end - 0.4).abs() < 1e-6,
        "the markers moved: {}..{}",
        brk.bar_start,
        brk.bar_end
    );
    let kept = brk
        .stretch
        .clone()
        .expect("marker edits keep the renditions");
    assert!(
        Arc::ptr_eq(&prepared, &kept),
        "the same prepared renditions stay attached"
    );
    assert!(
        !chopper_stretch::prepare(&shared, RATE),
        "the kept renditions are not recomputed"
    );

    // A new sample — a break swap — drops the renditions and a stale attach of the old sample's renditions is ignored.
    let other: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 330.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    shared.set_chopper_break("other.wav".to_string(), Arc::clone(&other), 0.0, 0.5);
    assert!(
        shared.chopper_break().stretch.is_none(),
        "a new sample drops the renditions"
    );
    let stale = Arc::new(chopper_stretch::render_break(
        &sample,
        RATE,
        1,
        DEFAULT_BPM,
        0.5,
        0,
    ));
    assert!(
        !shared.attach_chopper_stretch(&sample, stale),
        "a stale sample Arc is ignored"
    );
    assert!(
        shared.chopper_break().stretch.is_none(),
        "the ignored attach leaves no renditions"
    );

    // prepare recomputes for the new sample rather than reusing the old renditions.
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the new sample is prepared"
    );
    let recomputed = shared
        .chopper_break()
        .stretch
        .clone()
        .expect("renditions for the new sample");
    assert!(
        !Arc::ptr_eq(&prepared, &recomputed),
        "the renditions were recomputed, not reused"
    );
    assert!(Arc::ptr_eq(&shared.chopper_break().sample, &other));

    // A rate change re-decodes the stored break at the new rate, publishing a new sample Arc and dropping them too.
    let data = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let path = source.path().join("stored.wav");
    std::fs::write(&path, two_tone_break()).unwrap();
    let (name, _stored) = persist::import_break(&path, "stored", RATE, data.path())
        .expect("the break imports to the store");
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    let rack_state = Arc::clone(&rack.devices()[index].state);
    rack_state.set_chopper_stretch(true);
    rack_state.set_want_chopper_break(Some(name.clone()));
    rack_state.set_chopper_break(name.clone(), Arc::from(Vec::new()), 0.0, 0.0);
    assert!(
        persist::fill_chopper_breaks(&rack, RATE, data.path()).is_empty(),
        "the stored break loads"
    );
    assert!(
        chopper_stretch::pump(&rack, RATE),
        "the decoded break's renditions are prepared"
    );
    assert!(rack_state.chopper_break().stretch.is_some());

    assert!(
        persist::republish_chopper_breaks(&rack, 44_100.0, data.path()).is_empty(),
        "the stored break re-decodes at the new rate"
    );
    let brk = rack_state.chopper_break();
    assert!(
        brk.stretch.is_none(),
        "a rate-change re-decode publishes a new sample and drops the renditions"
    );
    assert!(
        chopper_stretch::pump(&rack, 44_100.0),
        "the new rate's break is prepared"
    );
    let stretch = rack_state
        .chopper_break()
        .stretch
        .clone()
        .expect("renditions at the new rate");
    assert_eq!(
        stretch.sample.len(),
        brk.sample.len(),
        "the re-decoded break's rendition keeps its length at the default tempo"
    );
}

#[test]
fn stretch_mode_plays_half_speed_at_the_breaks_own_pitch() {
    let shared = chopper_playing_a_600hz_break(0, true);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the renditions are prepared for the break"
    );

    // A NORM slice is one sixteenth of a 1 s break: 3000 samples, silent by 3600.
    let norm = render_chopper(&chopper_playing_a_600hz_break(1, false), 7_000);
    assert!(
        rms(&norm[3_600..5_400]) < 0.005,
        "a NORM slice ends at its 3000-sample boundary, got {}",
        rms(&norm[3_600..5_400])
    );

    // STRETCH HALF keeps the 600 Hz pitch and lasts twice as long, still sounding where NORM has ended.
    let stretched = render_chopper(&shared, 7_000);
    let hz = dominant_hz(&stretched[100..1_300], RATE);
    assert!(
        (hz - 600.0).abs() < 20.0,
        "STRETCH HALF keeps the break's own 600 Hz pitch, got {hz}"
    );
    assert!(
        rms(&stretched[100..5_400]) > 0.1,
        "STRETCH HALF plays its twice-long slice, got {}",
        rms(&stretched[100..5_400])
    );
    assert!(
        rms(&stretched[3_600..5_400]) > 0.1,
        "STRETCH HALF still sounds in the slice's second half, got {}",
        rms(&stretched[3_600..5_400])
    );
    assert!(
        rms(&stretched[6_600..7_000]) < 0.005,
        "STRETCH HALF ends at the doubled slice boundary, got {}",
        rms(&stretched[6_600..7_000])
    );
}

#[test]
fn speed_mode_still_repitches_the_break() {
    let shared = chopper_playing_a_600hz_break(0, false);
    assert!(
        !chopper_stretch::prepare(&shared, RATE),
        "SPEED mode prepares no renditions"
    );
    assert!(
        shared.chopper_break().stretch.is_none(),
        "SPEED mode leaves the break with no renditions"
    );
    let tape = render_chopper(&shared, 7_000);
    let hz = dominant_hz(&tape[100..1_300], RATE);
    assert!(
        (hz - 300.0).abs() < 20.0,
        "SPEED HALF repitches the 600 Hz break an octave down, got {hz}"
    );
    assert!(
        rms(&tape[3_600..5_400]) > 0.1,
        "tape HALF also lasts twice the NORM slice, got {}",
        rms(&tape[3_600..5_400])
    );
    assert!(
        rms(&tape[6_600..7_000]) < 0.005,
        "tape HALF ends at the doubled slice boundary, got {}",
        rms(&tape[6_600..7_000])
    );
}

#[test]
fn tempo_is_extra_tape_pitch_in_speed_mode() {
    let base = chopper_playing_a_600hz_break(1, false);
    let base_out = render_chopper(&base, 4_096);
    let base_hz = dominant_hz(&base_out[100..1_300], RATE);
    assert!(
        (base_hz - 600.0).abs() < 20.0,
        "NORM at the default tempo keeps 600 Hz, got {base_hz}"
    );

    let fast = chopper_playing_a_600hz_break(1, false);
    fast.tempo_bpm.set(DEFAULT_BPM * 2.0);
    let fast_out = render_chopper(&fast, 4_096);
    let fast_hz = dominant_hz(&fast_out[100..1_300], RATE);
    assert!(
        (fast_hz - 1_200.0).abs() < 50.0,
        "tempo is extra: double tempo repitches NORM to 1200 Hz, got {fast_hz}"
    );

    let slow = chopper_playing_a_600hz_break(1, false);
    slow.tempo_bpm.set(DEFAULT_BPM / 2.0);
    let slow_out = render_chopper(&slow, 4_096);
    let slow_hz = dominant_hz(&slow_out[100..1_300], RATE);
    assert!(
        (slow_hz - 300.0).abs() < 25.0,
        "half tempo repitches NORM to 300 Hz, got {slow_hz}"
    );
}

#[test]
fn stretch_mode_tempo_scales_duration_only_and_transpose_pitches() {
    let shared = chopper_playing_long_600hz_break(2, true, 2.0);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the DOUBLE rendition is prepared"
    );
    let base = render_chopper(&shared, 4_096);
    let base_hz = dominant_hz(&base[100..1_300], RATE);
    assert!(
        (base_hz - 600.0).abs() < 20.0,
        "STRETCH DOUBLE at the default tempo keeps 600 Hz, got {base_hz}"
    );
    assert!(
        rms(&base[3_600..4_000]) < 0.005,
        "DOUBLE at the default tempo ends at 3000 samples, got {}",
        rms(&base[3_600..4_000])
    );

    shared.tempo_bpm.set(DEFAULT_BPM * 2.0);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the doubled-tempo rendition is prepared"
    );
    let fast = render_chopper(&shared, 4_096);
    let fast_hz = dominant_hz(&fast[100..1_300], RATE);
    assert!(
        (fast_hz - 600.0).abs() < 20.0,
        "STRETCH keeps 600 Hz when tempo is doubled, got {fast_hz}"
    );
    assert!(
        rms(&fast[1_800..2_400]) < 0.005,
        "DOUBLE at double tempo ends at 1500 samples, got {}",
        rms(&fast[1_800..2_400])
    );

    shared.set_transpose(12);
    assert!(
        chopper_stretch::prepare(&shared, RATE),
        "the transposed rendition is prepared"
    );
    let transposed = render_chopper(&shared, 4_096);
    let transposed_hz = dominant_hz(&transposed[100..1_300], RATE);
    assert!(
        (transposed_hz - 1_200.0).abs() < 50.0,
        "TRANS +12 raises STRETCH's pitch to 1200 Hz, got {transposed_hz}"
    );
    assert!(
        rms(&transposed[1_800..2_400]) < 0.005,
        "TRANS does not change STRETCH's duration, got {}",
        rms(&transposed[1_800..2_400])
    );
}

#[test]
fn stretch_is_learnable_and_toggles() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::midi::message::MidiEvent;
    use acid_app::midi::performance::{
        self, Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceTarget,
    };
    use acid_app::midi::route::InputFilter;
    use acid_app::midi::templates::{TemplateTarget, templates};
    use acid_app::persist::SavedState;

    for template in templates() {
        for binding in template.bindings {
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(target, PerformanceTarget::Chopper { .. }),
                "{} binds {target:?}",
                template.name
            );
        }
    }

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    let number = rack.devices()[index].number;
    let shared = Arc::clone(&rack.devices()[index].state);
    let target = PerformanceTarget::Chopper {
        device: DeviceScope::Device(number),
        control: ChopperControl::Stretch,
    };
    let install = |input: MidiInput| {
        rack.performance().install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input,
                target,
                source: None,
            }],
        });
    };
    let bus = rack.hold();

    // A learned CC toggles on the press edge.
    install(MidiInput::Cc {
        channel: None,
        cc: 44,
    });
    assert!(!shared.chopper_stretch(), "STRETCH launches off");
    let cc = |value: u8| {
        performance::apply(
            rack.performance(),
            &bus,
            "any",
            MidiEvent::ControlChange {
                channel: 0,
                cc: 44,
                value,
            },
        )
    };
    let _ = cc(127);
    assert!(shared.chopper_stretch(), "a learned CC toggles STRETCH on");
    let _ = cc(0);
    assert!(shared.chopper_stretch(), "releasing the CC does not toggle");
    let _ = cc(127);
    assert!(
        !shared.chopper_stretch(),
        "the next press toggles STRETCH off"
    );

    // A learned note toggles on the press edge too.
    install(MidiInput::Note {
        channel: None,
        note: 60,
    });
    let note_on = |velocity: u8| {
        performance::apply(
            rack.performance(),
            &bus,
            "any",
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity,
            },
        )
    };
    let note_off = || {
        performance::apply(
            rack.performance(),
            &bus,
            "any",
            MidiEvent::NoteOff {
                channel: 0,
                note: 60,
            },
        )
    };
    let _ = note_on(100);
    assert!(
        shared.chopper_stretch(),
        "a learned note toggles STRETCH on"
    );
    let _ = note_off();
    assert!(
        shared.chopper_stretch(),
        "releasing the note does not toggle"
    );
    let _ = note_on(100);
    assert!(
        !shared.chopper_stretch(),
        "the next note toggles STRETCH off"
    );
}

#[test]
fn clear_on_a_chopper_empties_the_pattern_like_every_device() {
    let shared = SharedState::for_kind(DeviceKind::Chopper);
    let mut panel = PanelState::default();
    let now = std::time::Instant::now();

    // A non-trivial pattern so CLEAR has something to replace.
    let mut scrambled = Pattern::empty_in(Grid::Sixteenth);
    scrambled.add_note(Note::new(Pitch::C, 3, DEFAULT_VELOCITY, false, 2, 1));
    shared.set_pattern(Arc::new(scrambled));

    acid_app::ui::actions::clear(&mut panel, &shared, now);
    assert!(panel.clear_armed_at.is_some(), "the first click arms");
    acid_app::ui::actions::clear(&mut panel, &shared, now);

    assert!(
        shared.pattern().notes().next().is_none(),
        "CLEAR empties a chopper like every other device"
    );
    assert!(panel.clear_armed_at.is_none(), "and disarms again");
}

#[test]
fn reset_on_a_chopper_restores_the_break_playing_in_order() {
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();

    // A non-default pattern so RESET has something to replace.
    let mut scrambled = Pattern::empty_in(Grid::Sixteenth);
    scrambled.add_note(Note::new(Pitch::C, 3, DEFAULT_VELOCITY, false, 2, 1));
    shared.set_pattern(Arc::new(scrambled));
    panel.pattern = shared.pattern();

    let l = layout(screen());
    let reset_rect = chopper_panel::reset_cell(&l, DeviceKind::Chopper);
    click(&ctx, &mut panel, &shared, reset_rect.center());

    assert_eq!(
        *shared.pattern(),
        acid_core::chopper::play_in_order(Grid::Sixteenth),
        "RESET restores the whole break in order"
    );
}

#[test]
fn a_live_chopper_prepares_no_rendition() {
    let len = (0.5 * RATE) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a CHOPPER");
    let shared = Arc::clone(&rack.devices()[index].state);
    shared.set_chopper_break("tone.wav".to_string(), sample, 0.0, 0.5);
    shared.set_chopper_stretch(true);
    shared.set_chopper_live(true);

    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "a LIVE chopper prepares no rendition"
    );
    assert!(
        shared.chopper_break().stretch.is_none(),
        "no rendition is attached while LIVE is selected"
    );

    // Switching to HI-Q prepares the rendition.
    shared.set_chopper_live(false);
    assert!(
        chopper_stretch::pump(&rack, RATE),
        "HI-Q prepares the rendition"
    );
    let prepared = shared
        .chopper_break()
        .stretch
        .clone()
        .expect("the break carries its rendition");

    // Switching back to LIVE leaves the matching rendition attached and prepares nothing.
    shared.set_chopper_live(true);
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "LIVE skips preparing even with a rendition attached"
    );
    let kept = shared
        .chopper_break()
        .stretch
        .clone()
        .expect("the prepared rendition stays attached");
    assert!(
        Arc::ptr_eq(&prepared, &kept),
        "the previously prepared rendition stays attached in LIVE"
    );

    // Back to HI-Q at the same key: the rendition already matches.
    shared.set_chopper_live(false);
    assert!(
        !chopper_stretch::pump(&rack, RATE),
        "a matching rendition is not recomputed"
    );
}

#[test]
fn live_mode_plays_half_speed_at_the_breaks_own_pitch() {
    let shared = chopper_playing_a_600hz_break(0, true);
    shared.set_chopper_live(true);
    assert!(
        !chopper_stretch::prepare(&shared, RATE),
        "a LIVE chopper prepares no rendition"
    );
    assert!(
        shared.chopper_break().stretch.is_none(),
        "the break has no prepared rendition in LIVE"
    );

    let live = render_chopper(&shared, 7_000);
    let hz = dominant_hz(&live[100..1_300], RATE);
    assert!(
        (hz - 600.0).abs() < 20.0,
        "LIVE HALF keeps the break's own 600 Hz pitch, got {hz}"
    );
    assert!(
        rms(&live[100..5_400]) > 0.1,
        "LIVE HALF plays its twice-long slice, got {}",
        rms(&live[100..5_400])
    );
    assert!(
        rms(&live[6_600..7_000]) < 0.005,
        "LIVE HALF ends at the doubled slice boundary, got {}",
        rms(&live[6_600..7_000])
    );
}

#[test]
fn live_mode_follows_automated_tuning_without_changing_duration() {
    use acid_app::automation::{AutomationPoint, AutomationTarget, ClipEnvelope, Curve};
    use acid_app::knobs::Knob;

    // A 2 s break on the 1/16 grid: slice 0 is 6000 samples, so the tuned run has room to reach its tail.
    let shared = chopper_playing_long_600hz_break(1, true, 2.0);
    shared.set_chopper_live(true);
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&shared), 256);
    renderer.set_device_number(1);

    // The slice starts at the break's own 600 Hz with the manual TUNING knob at rest.
    let mut out = vec![0.0f32; 7_000];
    renderer.render_into(&mut out[..1_500]);
    let before = dominant_hz(&out[100..1_300], RATE);
    assert!(
        (before - 600.0).abs() < 20.0,
        "the LIVE slice starts at the break's 600 Hz pitch, got {before}"
    );

    // Automated TUNING drives the sounding slice to the top (+12 st) without touching the manual knob.
    let manual = shared.tuning.get();
    shared.set_clip_envelopes(vec![ClipEnvelope {
        target: AutomationTarget::Knob {
            device: 1,
            knob: Knob::Tuning,
        },
        points: vec![AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: Curve::Hold,
        }],
    }]);
    renderer.render_into(&mut out[1_500..]);

    assert!(
        (shared.tuning.get() - manual).abs() < 1e-6,
        "automation leaves the manual TUNING atomic alone, got {}",
        shared.tuning.get()
    );
    let after = dominant_hz(&out[1_900..3_200], RATE);
    assert!(
        (after - 1_200.0).abs() < 50.0,
        "automated TUNING at the top raises the sounding LIVE slice to 1200 Hz, got {after}"
    );
    assert!(
        rms(&out[4_500..5_400]) > 0.05,
        "automated TUNING leaves the LIVE slice sounding to its original boundary, got {}",
        rms(&out[4_500..5_400])
    );
    assert!(
        rms(&out[6_200..7_000]) < 0.005,
        "automated TUNING leaves the LIVE slice ending at its original boundary, got {}",
        rms(&out[6_200..7_000])
    );
}
