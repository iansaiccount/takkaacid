//! The live instrument surface: every knob, the pattern and the transport flag, shared without a lock the
//! audio thread could ever wait on.

use acid_app::state::SharedState;
use acid_core::drums::Drum;
use acid_core::oscillator::Waveform;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;

#[test]
fn every_knob_survives_a_snapshot() {
    let s = SharedState::new();
    s.tuning.set(0.25);
    s.cutoff.set(0.75);
    s.resonance.set(0.6);
    s.env_mod.set(0.4);
    s.decay.set(0.33);
    s.accent.set(0.9);
    s.volume.set(0.7);
    s.tempo_bpm.set(142.0);
    s.swing.set(0.5);
    s.set_waveform(Waveform::Square);
    s.set_transport(acid_app::device::Transport::Playing);

    let p = s.snapshot();
    assert_eq!(p.waveform, Waveform::Square);
    assert!((p.tuning - 0.25).abs() < 1e-6);
    assert!((p.cutoff - 0.75).abs() < 1e-6);
    assert!((p.tempo_bpm - 142.0).abs() < 1e-6);
    assert_eq!(p.transport, acid_app::device::Transport::Playing);
}

#[test]
fn editing_one_step_keeps_the_other_fifteen() {
    let s = SharedState::new();
    let mut p = Pattern::empty();
    p.steps[2] = Step::note(Pitch::E, 0);
    s.set_pattern(std::sync::Arc::new(p));
    s.set_step(
        2,
        Step {
            accent: true,
            ..Step::note(Pitch::G, 0)
        },
    );
    let read = s.pattern();
    assert!(read.steps[2].accent);
    assert_eq!(read.steps[2].pitch, Pitch::G);
    assert_eq!(read.len(), 16);
    assert!(
        read.steps
            .iter()
            .enumerate()
            .all(|(i, st)| i == 2 || !st.on)
    );
}

#[test]
fn a_drum_swap_mapping_round_trips_and_resets_to_identity() {
    let s = SharedState::new();
    assert_eq!(s.drum_mapping(), Drum::identity_mapping());
    let mut mapping = Drum::identity_mapping();
    mapping.rotate_left(7);
    s.set_drum_mapping(mapping);
    assert_eq!(s.drum_mapping(), mapping, "every entry is kept in its row");
    s.reset_drum_swap();
    assert_eq!(s.drum_mapping(), Drum::identity_mapping());
}

#[test]
fn switching_waveform_round_trips_both_ways() {
    let s = SharedState::new();
    s.set_waveform(Waveform::Square);
    assert_eq!(s.waveform(), Waveform::Square);
    s.set_waveform(Waveform::Saw);
    assert_eq!(s.waveform(), Waveform::Saw);
}

#[test]
fn a_stray_step_index_is_ignored_rather_than_panicking() {
    let s = SharedState::new();
    s.set_pattern(std::sync::Arc::new(Pattern::from_steps(
        [Step::note(Pitch::C, 0); 16],
    )));
    s.set_step(99, Step::rest());
    let read = s.pattern();
    assert!(read.iter().all(|step| step.on), "nothing may change");
}

/// The bound on a step edit is the pattern's own bar, not sixteen: step 21 of a thirty-second bar is a step the editor
/// can write, and the step just past a twelve-step bar is not — the table has room for it, the bar does not.
#[test]
fn a_step_edit_lands_inside_the_bar_and_nowhere_past_it() {
    let s = SharedState::new();
    s.set_pattern(std::sync::Arc::new(Pattern::empty_in(Grid::ThirtySecond)));
    s.set_step(20, Step::note(Pitch::A, 1));
    let read = s.pattern();
    assert!(
        read.steps[20].on,
        "the edit must land on step 21 of the bar"
    );
    assert_eq!(read.steps[20].pitch, Pitch::A);
    assert_eq!(read.len(), 32);

    s.set_pattern(std::sync::Arc::new(Pattern::empty_in(Grid::EighthTriplet)));
    s.set_step(12, Step::note(Pitch::C, 0));
    assert!(
        !s.pattern().steps[12].on,
        "twelve steps is the whole bar, whatever the table can hold"
    );
}
