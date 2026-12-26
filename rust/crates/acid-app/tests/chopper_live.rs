//! The CHOPPER's break door and bar-marker break card, driven through `draw_panel` and the
//! `persist` break store: a break decodes whole and normalises to `CEILING`, the card's two handles
//! move `START`/`END` and re-slice the break the renderer plays, and a missing break reads `MISSING`
//! while staying silent.

use std::sync::Arc;

use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{DeviceKind, Transport};
use acid_app::normalise::CEILING;
use acid_app::persist;
use acid_app::state::{AudioStatus, SharedState};
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::{PanelState, break_card, dispatch};
use acid_app::wav;
use acid_core::analysis::{dominant_hz, peak};
use acid_core::pattern::{Pattern, Step};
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
    shared.tempo_bpm.set(120.0);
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
    let heading = break_card::heading_cell(l.perform.area);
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
