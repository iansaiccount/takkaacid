//! The panel's shared face actions: one writer for a button click and its keyboard shortcut.
//!
//! A button and a chord must do the same thing for the same reason — clear still arms on the first press and clears on the
//! second inside its window, RANDOM seeds from the clock, grid changes disarm CLEAR and refresh the mirror, and roll/mix
//! toggles close the other face and end the roll session. Each action lives here once so the draw code and `dispatch`
//! cannot drift apart.

use std::sync::Arc;
use std::time::Instant;

use acid_core::pattern::{Grid, Pattern};

use crate::device::{DeviceKind, PatternLanguage};
use crate::song_key::{PitchSet, snap_pattern};
use crate::state::SharedState;
use crate::ui::randomise::RandomMode;

use super::{PanelState, clear, learn, mapping_card, randomise, transport};

/// One CLEAR press: arm on the first press, empty the pattern on the second inside the window.
pub fn clear(state: &mut PanelState, shared: &SharedState, now: Instant) {
    match clear::click(state.clear_armed_at, now) {
        clear::Click::Armed => state.clear_armed_at = Some(now),
        clear::Click::Cleared => {
            clear::disarm(state);
            // CLEAR empties the bar without leaving it: a key a player meets in the first minute must not
            // silently turn thirty-two keys into sixteen.
            let empty = Arc::new(Pattern::empty_in(shared.pattern().grid));
            shared.set_pattern(Arc::clone(&empty));
            state.pattern = empty;
            super::roll::cancel_step_entry(state);
            state.dirty = true;
        }
    }
}

/// The pattern one `NOW` press writes for `kind`: the randomiser that face uses, at the device's density, pitch set
/// and `MONO`/`POLY` mode.
fn roll_for(
    kind: DeviceKind,
    pattern: Pattern,
    seed: u64,
    density: f32,
    set: PitchSet,
    mode: RandomMode,
) -> Pattern {
    match kind.pattern_language() {
        PatternLanguage::Slices => {
            randomise::randomised_slices(pattern, seed, density, pattern.grid.steps_per_bar())
        }
        PatternLanguage::Steps => randomise::randomised(pattern, seed, density, set),
        PatternLanguage::Notes => match mode {
            RandomMode::Poly => randomise::randomised_chords(pattern, seed, density, set),
            RandomMode::Mono => randomise::randomised_mono(pattern, seed, density, set),
        },
        PatternLanguage::Hits => randomise::randomised_hits(pattern, seed, density),
    }
}

/// Roll a fresh pattern for `shared` from `seed`, using that device's own kind, density, pitch set and roll mode.
///
/// The one randomise rule shared by the face's `NOW` key and a learned MIDI `NOW` trigger: the seed is a parameter so a
/// test can replay a roll, and the caller owns publishing the result. On a drum device with `SWAP` lit, `NOW` reshuffles
/// the voice mapping instead and answers `None`: the pattern is left alone and nothing is dirtied.
pub fn randomise_shared(shared: &SharedState, seed: u64) -> Option<Pattern> {
    let swap = match shared.kind.pattern_language() {
        PatternLanguage::Hits => shared.drum_swap_mode(),
        PatternLanguage::Steps | PatternLanguage::Slices | PatternLanguage::Notes => false,
    };
    if swap {
        shared.set_drum_mapping(randomise::shuffled_mapping(seed));
        return None;
    }
    Some(roll_for(
        shared.kind,
        *shared.pattern(),
        seed,
        shared.random_density(),
        shared.random_pitch_set(),
        shared.random_mode(),
    ))
}

/// `FORCE NOW`: snap every pitch in the displayed pattern into the song key, preserving timing, lengths, accents,
/// slides, velocities and rests. Answers whether the pattern changed; with no song key, a kind that has none (DRUMS,
/// CHOPPER), or nothing out of key, it is a no-op and marks nothing dirty.
pub fn force_now(state: &mut PanelState, shared: &SharedState) -> bool {
    if !shared.kind.has_song_key() {
        return false;
    }
    let Some(key) = shared.song_key() else {
        return false;
    };
    let before = shared.pattern();
    let snapped = snap_pattern(*before, key);
    if snapped == *before {
        return false;
    }
    shared.set_pattern(Arc::new(snapped));
    state.pattern = shared.pattern();
    // The border is clamped into the bar, like a grid change, so a selection past the bar cannot outlive the snap.
    state.selected = state.selected.min(state.pattern.len() - 1);
    clear::disarm(state);
    super::roll::cancel_step_entry(state);
    state.dirty = true;
    true
}

/// RANDOM: roll a fresh pattern from the clock's seed, then disarm a pending CLEAR.
pub fn randomise(state: &mut PanelState, shared: &SharedState) {
    // Seeded from the clock: a randomiser that repeats is a bug, and the seed is there for the tests.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(1);
    let Some(rolled) = randomise_shared(shared, seed) else {
        // SWAP mode reshuffled the drum mapping: the pattern did not move, so nothing is dirty and CLEAR stays armed.
        return;
    };
    state.pattern = Arc::new(rolled);
    shared.set_pattern(Arc::clone(&state.pattern));
    super::roll::cancel_step_entry(state);
    state.dirty = true;
    // A roll changes the pattern, so an armed CLEAR is stale: the second click would empty the line that just landed
    // rather than the one the player armed it against.
    clear::disarm(state);
}

/// REPEAT RANDOM: toggle the focused device's live re-roll key, exactly as the face toggle does.
pub fn repeat_random(state: &mut PanelState, shared: &SharedState) {
    shared.set_repeat_random(!shared.repeat_random());
    state.dirty = true;
}

/// GRID: cycle the displayed pattern's grid forward through `Grid::ALL`, count what the shorter bar drops, and keep the
/// mirror and roll history in step.
pub fn grid(state: &mut PanelState, shared: &SharedState) {
    apply_grid(state, shared, shared.pattern().grid.next());
}

/// GRID back: step the displayed pattern's grid to the previous entry in `Grid::ALL`, the PATTERN box's down arrow.
pub fn grid_previous(state: &mut PanelState, shared: &SharedState) {
    apply_grid(state, shared, shared.pattern().grid.previous());
}

/// Put the displayed pattern on `next`, counting what the change drops and keeping the mirror, roll history, selection
/// and armed CLEAR in step. One writer so the transport-row key, the shortcut and the PATTERN selector's arrows cannot
/// drift apart.
fn apply_grid(state: &mut PanelState, shared: &SharedState, next: Grid) {
    // What the press costs is counted on the pattern that is going, before it goes: the shorter bar rests the steps
    // it cannot hold, and the status line says how many of them had sound.
    let before = shared.pattern();
    let note_face = state.showing_kind().has_roll();
    let held = if note_face {
        before.held_notes_beyond(next)
    } else {
        before.held_steps_beyond(next)
    };
    shared.set_grid(next);
    state.pattern = shared.pattern();
    state.roll_step_length =
        super::roll::clamp_step_length(state.roll_step_length, state.pattern.len());
    // A grid change made while the roll is open is part of that roll session's edits.
    if state.roll && note_face {
        super::roll::remember_edit(state, *before, shared);
    }
    // The border is clamped into the bar that just arrived: a press that narrows thirty-two steps to twelve with the
    // border on step 21 would leave no key outlined at all, and the keyboard's next write would land somewhere the
    // face is not pointing at.
    state.selected = state.selected.min(state.pattern.len() - 1);
    // A pending `CLEAR` was armed against the pattern as it was, and this press may have rested steps inside it.
    clear::disarm(state);
    state.dirty = true;
    let notice = transport::grid_notice(before.len(), state.pattern.len(), held);
    state.notify(notice);
}

/// REVERSE: ask the rack to run the displayed device backwards from the next bar.
pub fn reverse(state: &mut PanelState, shared: &SharedState) {
    // Not `dirty`: the direction lives in `SharedState` and no save file has a field for it. The transpose keys
    // beside it do not dirty for the same reason, and one of them dirtying is a file written for nothing.
    state.transport_request = Some(transport::Request::Reverse(!shared.is_reversed()));
}

/// STEP: flip the step-mode switch.
pub fn step(state: &mut PanelState) {
    state.step_mode = !state.step_mode;
}

/// ROLL: toggle the roll face on a machine that has one, closing MIX and ending the roll session.
pub fn roll(state: &mut PanelState) {
    if !state.showing_kind().has_roll() {
        return;
    }
    let opening = !state.roll;
    state.roll = opening;
    if opening {
        state.mixer = false;
        state.timeline = false;
    }
    state.end_roll_session();
}

/// MIX: toggle the console, closing ROLL and ending its session when the console opens.
pub fn mix(state: &mut PanelState) {
    let opening = !state.mixer;
    state.mixer = opening;
    if opening {
        state.roll = false;
        state.timeline = false;
        state.end_roll_session();
    }
}

/// BANKS: toggle the bank browser, reading the libraries on the rising edge.
/// SONG: toggle the timeline face, closing MIX and ROLL and ending the roll session when it opens.
pub fn timeline(state: &mut PanelState) {
    if state.bar_edit.is_some() {
        state.timeline_request = Some(super::timeline::Request::CloseBar);
        state.timeline = true;
        state.mixer = false;
        state.roll = false;
        state.end_roll_session();
        return;
    }
    let opening = !state.timeline;
    state.timeline = opening;
    if opening {
        state.mixer = false;
        state.roll = false;
        state.end_roll_session();
    }
}

pub fn banks(state: &mut PanelState) {
    super::open_banks(state);
}

/// SAVE: ask `main` to write the session now.
pub fn save(state: &mut PanelState) {
    state.save_requested = true;
}

/// LEARN: toggle the sticky learn session off and on, cancelling a pending card target pick or listen first.
pub fn learn_toggle(state: &mut PanelState) {
    if state.mapping_card.change.is_some() {
        mapping_card::cancel_change(state);
        return;
    }
    if state.mapping_card.listen.is_some() {
        mapping_card::cancel_listen(state);
        return;
    }
    state.learn = match state.learn {
        learn::Step::Idle => learn::Step::Choosing,
        learn::Step::Choosing | learn::Step::Listening(_) => learn::Step::Idle,
    };
    learn::cancel(&state.performance);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scale::Scale;
    use acid_core::pattern::Grid;

    #[test]
    fn each_kind_and_mode_rolls_with_its_own_randomiser() {
        let pattern = Pattern::empty();
        let (seed, density, scale) = (42, 0.75, Scale::Minor);
        for kind in DeviceKind::ALL {
            for mode in RandomMode::ALL {
                let rolled = roll_for(
                    kind,
                    pattern,
                    seed,
                    density,
                    PitchSet::of_scale(scale),
                    mode,
                );
                let expected = match kind {
                    DeviceKind::Chopper => randomise::randomised_slices(
                        pattern,
                        seed,
                        density,
                        pattern.grid.steps_per_bar(),
                    ),
                    DeviceKind::Acid | DeviceKind::Sampler => {
                        randomise::randomised(pattern, seed, density, scale)
                    }
                    DeviceKind::Drums => randomise::randomised_hits(pattern, seed, density),
                    DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::Junior
                    | DeviceKind::Texzy
                    | DeviceKind::Ceazy
                    | DeviceKind::Corgy
                    | DeviceKind::RePlayer => match mode {
                        RandomMode::Poly => {
                            randomise::randomised_chords(pattern, seed, density, scale)
                        }
                        RandomMode::Mono => {
                            randomise::randomised_mono(pattern, seed, density, scale)
                        }
                    },
                };
                assert_eq!(rolled, expected, "{kind:?} in {mode:?}");
            }
        }
    }

    #[test]
    fn force_now_leaves_kinds_without_a_song_key_alone() {
        use crate::song_key::SongKey;
        use acid_core::pattern::Step;
        use acid_core::pitch::Pitch;

        let mut steps = [Step::rest(); 16];
        steps[0] = Step::note(Pitch::CSharp, 3);
        let out_of_key = Pattern::from_steps(steps);
        let c_major = SongKey::ALL[0];
        assert_eq!(c_major.label(), "C MAJ");
        for kind in DeviceKind::ALL {
            let shared = SharedState::for_kind(kind);
            shared.set_song_key(Some(c_major));
            shared.set_force_key(true);
            shared.set_pattern(Arc::new(out_of_key));
            let mut state = PanelState {
                pattern: shared.pattern(),
                ..PanelState::default()
            };
            state.dirty = false;
            let changed = force_now(&mut state, &shared);
            if kind.has_song_key() {
                assert!(changed, "{kind:?}: an out-of-key pattern snaps");
                assert_ne!(*shared.pattern(), out_of_key, "{kind:?}");
                assert_eq!(
                    *state.pattern,
                    *shared.pattern(),
                    "{kind:?}: the mirror follows"
                );
                assert!(state.dirty, "{kind:?}: a snap marks the session dirty");
            } else {
                assert!(
                    !changed,
                    "{kind:?}: FORCE NOW is inert on a kind without a song key"
                );
                assert_eq!(*shared.pattern(), out_of_key, "{kind:?}");
                assert_eq!(*state.pattern, out_of_key, "{kind:?}");
                assert!(!state.dirty, "{kind:?}: nothing changed, nothing dirtied");
            }
        }
    }

    /// In a key that excludes C, an all-rest bar still moves: FORCE NOW snaps each in-bar rest's stored C pitch, so
    /// the session is dirtied even though no note is switched on. The slots above the bar stay canonical.
    #[test]
    fn force_now_in_d_major_snaps_in_bar_rest_pitches_and_dirties() {
        use crate::song_key::{KeyMode, SongKey};
        use acid_core::pattern::Step;
        use acid_core::pitch::Pitch;

        let shared = SharedState::for_kind(DeviceKind::Acid);
        let d_major = SongKey {
            root: Pitch::D,
            mode: KeyMode::Major,
        };
        shared.set_song_key(Some(d_major));
        shared.set_force_key(true);
        shared.set_pattern(Arc::new(Pattern::empty_in(Grid::Sixteenth)));
        let mut state = PanelState {
            pattern: shared.pattern(),
            ..PanelState::default()
        };
        state.dirty = false;

        assert!(
            force_now(&mut state, &shared),
            "an all-rest bar snaps its stored rest pitches in D major"
        );
        let snapped = shared.pattern();
        assert_eq!(
            snapped.steps[0].pitch,
            Pitch::B,
            "the in-bar rest's stored C snaps to B"
        );
        assert!(!snapped.steps[0].on, "the rest is still silent");
        assert!(
            snapped.steps[16..].iter().all(|step| *step == Step::rest()),
            "the slots above the bar stay canonical rests"
        );
        assert_eq!(*state.pattern, *snapped, "the panel mirror follows");
        assert!(
            state.dirty,
            "a pitch in the pattern moved, so FORCE NOW marks the session dirty"
        );

        state.dirty = false;
        assert!(
            !force_now(&mut state, &shared),
            "a second press finds every pitch already in key"
        );
        assert!(!state.dirty, "a no-op snap does not dirty");
    }

    #[test]
    fn chord_faces_roll_chords_in_poly_and_a_mono_line_in_mono() {
        let pattern = Pattern::empty_in(Grid::Sixteenth);
        for kind in DeviceKind::ALL {
            if !kind.random_chords() {
                continue;
            }
            let poly = roll_for(
                kind,
                pattern,
                42,
                1.0,
                PitchSet::of_scale(Scale::Major),
                RandomMode::Poly,
            );
            let mono = roll_for(
                kind,
                pattern,
                42,
                1.0,
                PitchSet::of_scale(Scale::Major),
                RandomMode::Mono,
            );
            assert_ne!(poly, mono, "{kind:?}: the mode must choose the randomiser");
            assert!(poly.note_count() >= 3, "{kind:?}: POLY writes chords");
            assert_eq!(
                mono.note_count(),
                pattern.len(),
                "{kind:?}: MONO writes one note per cell at full density"
            );
        }
    }
}
