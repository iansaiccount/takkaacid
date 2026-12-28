//! Restore on launch and the save debounce: a broken or hand-edited file must never stop the app opening.

use acid_app::persist::{
    AUTOSAVE_INTERVAL, Autosave, SAVE_VERSION, SavedState, clear_recovery, load_or_default,
    load_recovery, sanitize, save, save_recovery,
};
use std::time::Instant;

#[test]
fn an_empty_directory_gives_the_factory_state() {
    let dir = tempfile::tempdir().unwrap();
    let state = load_or_default(dir.path());
    assert_eq!(state, SavedState::default());
}

#[test]
fn a_hand_edited_file_is_clamped_into_range() {
    let dir = tempfile::tempdir().unwrap();
    let mut bad = SavedState {
        bpm: 9_000.0,
        ..Default::default()
    };
    bad.devices[0].swing = 4.0;
    bad.devices[0].knobs.cutoff = 3.5;
    bad.devices[0].knobs.waveform = 7;
    save(dir.path(), &bad).unwrap();
    let mut loaded = load_or_default(dir.path());
    sanitize(&mut loaded);
    assert_eq!(loaded.bpm, acid_core::timing::MAX_BPM);
    assert_eq!(loaded.devices[0].swing, 1.0);
    assert!((loaded.devices[0].knobs.cutoff - 1.0).abs() < 1e-6);
    // Four faces, not two: the switch's index is clipped to the last wave the build has.
    assert_eq!(
        loaded.devices[0].knobs.waveform,
        (acid_core::oscillator::Waveform::ALL.len() - 1) as u8
    );
}

#[test]
fn a_corrupt_file_falls_back_to_defaults_instead_of_crashing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), b"garbage").unwrap();
    assert_eq!(load_or_default(dir.path()), SavedState::default());
}

#[test]
fn recovery_snapshot_round_trips_without_touching_state_and_clears_idempotently() {
    let dir = tempfile::tempdir().unwrap();
    assert!(load_recovery(dir.path()).is_none());
    let mut state = SavedState {
        bpm: 133.0,
        ..Default::default()
    };
    state.devices[0].knobs.cutoff = 0.35;
    save_recovery(dir.path(), &state).unwrap();
    assert!(
        acid_app::persist::load(dir.path()).unwrap().is_none(),
        "the recovery snapshot never writes state.json"
    );
    let loaded = load_recovery(dir.path()).unwrap().unwrap();
    assert!((loaded.bpm - 133.0).abs() < 1e-6);
    assert!((loaded.devices[0].knobs.cutoff - 0.35).abs() < 1e-6);
    clear_recovery(dir.path()).unwrap();
    assert!(load_recovery(dir.path()).is_none());
    clear_recovery(dir.path()).unwrap();
}

#[test]
fn recovery_snapshot_is_sanitized_like_the_session_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut old = SavedState {
        version: 9,
        bpm: 9_000.0,
        ..Default::default()
    };
    old.devices[0].swing = 4.0;
    old.devices[0].knobs.cutoff = 3.5;
    old.devices[0].knobs.waveform = 7;
    std::fs::write(
        dir.path().join("recovery.json"),
        serde_json::to_vec(&old).unwrap(),
    )
    .unwrap();
    let loaded = load_recovery(dir.path()).unwrap().unwrap();
    assert_eq!(loaded.version, SAVE_VERSION);
    assert_eq!(loaded.bpm, acid_core::timing::MAX_BPM);
    assert_eq!(loaded.devices[0].swing, 1.0);
    assert!((loaded.devices[0].knobs.cutoff - 1.0).abs() < 1e-6);
    assert_eq!(
        loaded.devices[0].knobs.waveform,
        (acid_core::oscillator::Waveform::ALL.len() - 1) as u8
    );
}

#[test]
fn a_corrupt_recovery_snapshot_is_reported_and_clearable() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("recovery.json"), b"garbage").unwrap();
    assert!(load_recovery(dir.path()).unwrap().is_err());
    clear_recovery(dir.path()).unwrap();
    assert!(load_recovery(dir.path()).is_none());
}

#[test]
fn autosave_waits_for_the_interval_and_skips_when_clean() {
    let mut a = Autosave::new();
    let t0 = Instant::now();
    assert!(!a.should_save(false, t0));
    assert!(a.should_save(true, t0));
    assert!(!a.should_save(true, t0 + AUTOSAVE_INTERVAL / 2));
    assert!(a.should_save(true, t0 + AUTOSAVE_INTERVAL));
}

/// A save must survive the round trip through the file that `load_or_default` reads back.
#[test]
fn what_the_app_saves_is_what_it_restores() {
    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState {
        bpm: 121.0,
        ..Default::default()
    };
    saved.devices[0].knobs.resonance = 0.66;
    save(dir.path(), &saved).unwrap();
    let back = load_or_default(dir.path());
    assert!((back.bpm - 121.0).abs() < 1e-6);
    assert!((back.devices[0].knobs.resonance - 0.66).abs() < 1e-6);

    // The console's positions take the same road — a rack out, a document on disk, a rack back — which is the one `main`
    // travels. A mixer that forgot them would reopen every song with every fader at unity and every send shut.
    let rack = acid_app::device::Rack::from_saved(&SavedState::default());
    rack.devices()[0].state.pan.set(-0.5);
    rack.devices()[0].state.sends[0].set(0.7);
    rack.devices()[0]
        .state
        .sends_pre
        .store(true, std::sync::atomic::Ordering::Relaxed);
    rack.global_arc().master.set(0.5);
    let mut document = acid_app::persist::rack_to_saved(&rack);
    // `main` keeps the panel's own switches on the document it writes; the mix is the rack's and is already on it.
    document.bpm = 121.0;
    save(dir.path(), &document).unwrap();
    let reopened = acid_app::device::Rack::from_saved(&load_or_default(dir.path()));
    assert_eq!(reopened.devices()[0].state.pan.get(), -0.5);
    assert_eq!(reopened.devices()[0].state.sends[0].get(), 0.7);
    assert!(
        reopened.devices()[0]
            .state
            .sends_pre
            .load(std::sync::atomic::Ordering::Relaxed)
    );
    assert_eq!(reopened.global_arc().master.get(), 0.5);
}
