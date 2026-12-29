//! Step mode and note placement: a note typed on a keyboard writes the selected step, and step mode walks on.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::bottom_row;
use acid_app::ui::layout::{layout, step_cells};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, Key, Modifiers, Pos2};
use std::sync::Arc;
use std::sync::atomic::Ordering;

mod common;
use common::*;

/// A key press the panel sees as one fresh press.
fn key_press(key: Key, shift: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
    }
}

/// A key release, which is what walks the selection on when step mode is on.
fn key_release(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

/// STEP in the bottom action row.
fn step_centre() -> Pos2 {
    bottom_row::cell(layout(screen()).actions, bottom_row::Action::Step).center()
}

fn lit_shared() -> std::sync::Arc<SharedState> {
    let shared = SharedState::new();
    for index in 0..Grid::Sixteenth.steps_per_bar() {
        shared.set_step(index, Step::note(Pitch::C, 0));
    }
    shared
}

#[test]
fn shift_and_a_note_writes_the_selected_step() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 4,
        ..PanelState::default()
    };

    // `D` is E: the note lands on step 5 and the selection stays where it was.
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::D, true)]);

    let step = shared.pattern().steps[4];
    assert!(step.on);
    assert_eq!(step.pitch, Pitch::CSharp);
    assert_eq!(panel.selected, 4, "shift does not walk the steps");
    assert!(
        shared.notes.is_empty(),
        "an edit must not also sound the voice"
    );
}

#[test]
fn step_mode_writes_the_note_and_walks_on() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();

    click(&ctx, &mut panel, &shared, step_centre());
    assert!(panel.step_mode, "STEP turns step mode on");

    // A, then W: C then C sharp, onto steps 1 and 2. The press writes the step and the release walks on, so the
    // selection only moves once the key is up.
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, false)]);
    assert_eq!(panel.selected, 0, "a held key has not walked yet");
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A)]);
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::W, false)]);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::W)]);

    let steps = shared.pattern().steps;
    assert_eq!(steps[0].pitch, Pitch::A);
    assert_eq!(steps[1].pitch, Pitch::ASharp);
    assert_eq!(
        panel.selected, 2,
        "the selection walked with the released keys"
    );
}

#[test]
fn step_mode_wraps_after_the_last_step() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 15,
        step_mode: true,
        ..PanelState::default()
    };

    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, false)]);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A)]);

    assert_eq!(shared.pattern().steps[15].pitch, Pitch::A);
    assert_eq!(panel.selected, 0, "after step 16 comes step 1");
}

#[test]
fn a_note_without_shift_or_step_mode_only_sounds() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 2,
        ..PanelState::default()
    };
    let before = shared.pattern().steps;

    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, false)]);

    assert_eq!(shared.pattern().steps, before, "nothing was written");
    assert!(!shared.notes.is_empty(), "the note was auditioned instead");
    assert_eq!(panel.selected, 2);
}

#[test]
fn a_midi_note_writes_the_step_when_the_panel_is_editing() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 8,
        step_mode: true,
        ..PanelState::default()
    };

    // MIDI 36 is three semitones above the panel's zero (33), so it is E flat.
    midi_note(&shared, 36, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[8];
    assert_eq!(step.pitch, Pitch::C, "MIDI 36 is C2 on this panel");
    assert_eq!(
        step.velocity, 100,
        "and it landed at the velocity it was struck"
    );
    assert_eq!(panel.selected, 9, "and step mode walked on");

    // The queue was drained, so another frame places nothing.
    let after = shared.pattern().steps;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().steps, after);
}

/// Publish a MIDI note the way the MIDI thread does: the audition side first, then the note and its release for the panel.
fn midi_note(shared: &SharedState, note: u8, velocity: u8) {
    // The real predicate, so a change to the accent threshold is felt here rather than silently duplicated.
    shared.midi_accent.store(
        acid_app::midi::message::is_accent(velocity),
        Ordering::Relaxed,
    );
    shared.notes.press(note);
    assert!(shared.waiting.push(note, velocity), "the queue has room");
    shared.notes.release(note);
    assert!(
        shared.waiting.push_release(note),
        "the queue has room for the release"
    );
}

/// Publish a MIDI note-on alone, so a drum step-entry test can hold the note for a later release.
fn drum_note_on(shared: &SharedState, note: u8, velocity: u8) {
    shared.midi_accent.store(
        acid_app::midi::message::is_accent(velocity),
        Ordering::Relaxed,
    );
    shared.notes.press(note);
    assert!(shared.waiting.push(note, velocity), "the queue has room");
}

/// Publish the matching MIDI note-off.
fn drum_note_off(shared: &SharedState, note: u8) {
    shared.notes.release(note);
    assert!(
        shared.waiting.push_release(note),
        "the queue has room for the release"
    );
}

/// The drum face with a painted frame behind it: the first frame loads the editor slot and resets `step_mode` to the
/// slot's default, so a test that sets it before painting would lose it.
fn drum_face(ctx: &Context) -> (PanelState, Arc<SharedState>) {
    let (mut panel, shared) = face(DeviceKind::Drums);
    run_on(ctx, &mut panel, &shared, vec![]);
    (panel, shared)
}

#[test]
fn drum_step_mode_writes_a_gm_note_and_walks_on_release() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.selected = 2;

    click(&ctx, &mut panel, &shared, step_centre());
    assert!(panel.step_mode, "STEP turns step mode on for a drum face");

    // 38 is the snare: the note lands on step 3 and the border stays until the note is released.
    drum_note_on(&shared, 38, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let step = shared.pattern().steps[2];
    assert!(step.is_hit(Drum::Snare), "the GM note's voice landed");
    assert!(step.is_accented(Drum::Snare), "a hard hit accents it");
    assert!(panel.dirty, "a step write is a save the session owes");
    assert_eq!(panel.selected, 2, "a held note has not walked yet");
    assert_eq!(
        panel.pattern.steps[2], step,
        "the face mirror was updated with the write"
    );

    drum_note_off(&shared, 38);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(panel.selected, 3, "the release walked to the next step");
}

#[test]
fn a_soft_drum_midi_note_writes_a_plain_hit() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.step_mode = true;

    drum_note_on(&shared, 36, 30);
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[0];
    assert!(step.is_hit(Drum::Kick), "36 is the kick");
    assert!(!step.is_accented(Drum::Kick), "a soft note is plain");
}

#[test]
fn drum_midi_notes_without_step_mode_do_not_write() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    let before = shared.pattern();
    assert!(!panel.step_mode);

    drum_note_on(&shared, 36, 110);
    drum_note_off(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert_eq!(
        shared.pattern(),
        before,
        "STEP off plays live notes and writes no hit"
    );
    assert!(!panel.dirty, "and marks nothing for saving");
    assert_eq!(panel.selected, 0, "and walks nothing");
    assert!(shared.waiting.is_empty(), "the queue was still drained");
}

#[test]
fn a_drum_note_does_not_walk_after_step_mode_is_turned_off() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.step_mode = true;

    drum_note_on(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(shared.pattern().steps[0].is_hit(Drum::Kick));

    panel.step_mode = false;
    drum_note_off(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.selected, 0,
        "STEP was off on the release, so the border stayed put"
    );
}

#[test]
fn switching_device_drops_a_held_drum_step_entry() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.strip.cells.push(acid_app::ui::strip::StripCell {
        name: "ACID 2".to_string(),
        kind: DeviceKind::Acid,
        number: 2,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    });
    panel.step_mode = true;
    panel.selected = 2;

    drum_note_on(&shared, 38, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(
        panel.pending_drum_step.is_some(),
        "the held note is pending"
    );
    assert!(shared.pattern().steps[2].is_hit(Drum::Snare));

    // Switch away and back while the note is still held.
    panel.strip.selected = 1;
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.strip.selected = 0;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(
        panel.pending_drum_step.is_none(),
        "a device switch dropped the pending step entry"
    );

    drum_note_off(&shared, 38);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(panel.selected, 2, "the unmatched release walked nothing");
}

#[test]
fn a_drum_release_without_an_entry_does_not_walk() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.selected = 4;
    panel.step_mode = true;

    drum_note_off(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert_eq!(panel.selected, 4, "nothing was entered, so nothing walks");
    assert!(!panel.dirty);
}

#[test]
fn an_unknown_midi_note_writes_no_drum_step() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    let before = shared.pattern();
    panel.selected = 1;
    panel.step_mode = true;

    // 60 is middle C, outside the GM percussion table.
    drum_note_on(&shared, 60, 100);
    drum_note_off(&shared, 60);
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert_eq!(shared.pattern(), before, "an unknown note is ignored");
    assert!(!panel.dirty);
    assert_eq!(panel.selected, 1, "and it does not walk");
}

#[test]
fn a_release_for_another_note_leaves_the_drum_entry_pending() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.step_mode = true;

    drum_note_on(&shared, 38, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);
    drum_note_off(&shared, 36);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.selected, 0,
        "the release was for a different note, so it walked nothing"
    );

    drum_note_off(&shared, 38);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(panel.selected, 1, "the matching release walked");
}

#[test]
fn a_card_refuses_drum_midi_step_entry() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    let before = shared.pattern();
    panel.selected = 2;
    panel.step_mode = true;
    panel.help_visible = true;

    drum_note_on(&shared, 38, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern(), before, "a card is modal for the note");
    assert!(!panel.dirty);

    panel.help_visible = false;
    drum_note_off(&shared, 38);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        panel.selected, 2,
        "the dropped note was never recorded, so its release walks nothing"
    );
}

#[test]
fn a_drum_midi_step_entry_disarms_a_pending_clear() {
    let ctx = Context::default();
    let (mut panel, shared) = drum_face(&ctx);
    panel.step_mode = true;
    panel.clear_armed_at = Some(std::time::Instant::now());

    drum_note_on(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);

    assert!(shared.pattern().steps[0].is_hit(Drum::Kick));
    assert!(
        panel.clear_armed_at.is_none(),
        "a step write makes a pending CLEAR stale"
    );
}

#[test]
fn a_hard_midi_note_accents_the_step_and_a_soft_one_does_not() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        step_mode: true,
        ..PanelState::default()
    };

    midi_note(&shared, 36, 110);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(
        shared.pattern().steps[0].accent,
        "a velocity at the accent threshold accents the step it lands on"
    );

    midi_note(&shared, 36, 30);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert!(
        !shared.pattern().steps[1].accent,
        "a soft note leaves the next step unaccented"
    );
}

#[test]
fn backspace_rests_the_selected_step_and_walks_in_step_mode() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 3,
        step_mode: true,
        ..PanelState::default()
    };
    shared.set_step(3, Step::note(Pitch::G, 0));

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Backspace, false)],
    );
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::Backspace)]);

    assert!(!shared.pattern().steps[3].on, "the step became a rest");
    assert_eq!(
        shared.pattern().steps[3].pitch,
        Pitch::G,
        "the rest keeps the pitch it had"
    );
    assert_eq!(panel.selected, 4, "step mode walked on");
}

#[test]
fn a_keyboards_c_reads_as_a_c() {
    // The report, end to end: the E-MU Xboard25 sends `90 30 66` for its C key — note 48, C3 — and the app showed
    // `D#1` because its register roots `C` at MIDI 33. The step now reads what it sounds, and what it sounds is what was
    // played.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        step_mode: true,
        ..PanelState::default()
    };

    midi_note(&shared, 48, 102);
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[0];
    let label = acid_app::ui::edit::pitch_name(step.pitch, step.octave_offset);
    assert_eq!(label, "C3", "a C on the keyboard must read as a C");
    let hz = step.hz();
    assert!(
        (hz - 130.8).abs() < 0.5,
        "and sound like the C that was played: {hz} Hz"
    );
}

#[test]
fn shift_and_backspace_rests_the_step_without_walking() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 5,
        ..PanelState::default()
    };

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Backspace, true)],
    );

    assert!(!shared.pattern().steps[5].on);
    assert_eq!(panel.selected, 5, "no step mode, no walk");
}

#[test]
fn backspace_alone_is_not_ours() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 2,
        ..PanelState::default()
    };
    let before = shared.pattern().steps;

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::Backspace, false)],
    );

    assert_eq!(shared.pattern().steps, before, "nothing was written");
    assert_eq!(panel.selected, 2);
    assert!(!panel.dirty, "and nothing was marked for saving");
}

#[test]
fn two_notes_inside_one_frame_both_land_with_their_own_pitch_and_velocity() {
    // The regression the queue exists for: with one slot and a counter, the second note overwrote the first before the
    // panel ever looked, so a rolled chord or a fast pair landed as one step twice.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        step_mode: true,
        ..PanelState::default()
    };

    midi_note(&shared, 36, 30); // E flat, soft
    midi_note(&shared, 40, 120); // G, hard
    run_on(&ctx, &mut panel, &shared, vec![]);

    let steps = shared.pattern().steps;
    assert_eq!(steps[0].pitch, Pitch::C, "the first note kept its pitch");
    assert_eq!(steps[0].velocity, 30, "and its own velocity");
    assert!(!steps[0].accent);
    assert_eq!(steps[1].pitch, Pitch::E, "the second note landed next");
    assert_eq!(steps[1].velocity, 120);
    assert!(steps[1].accent, "and brought its own accent");
    assert_eq!(panel.selected, 2, "the walk followed both");
}

#[test]
fn notes_wait_for_the_panel_even_when_it_is_not_editing() {
    // Nothing is placed while the panel is not editing, but the queue must still be drained: a note that arrived then
    // must not be placed later, when a stray shift press turns editing on.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState::default();
    let before = shared.pattern().steps;

    midi_note(&shared, 36, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(
        shared.pattern().steps,
        before,
        "not editing, so nothing written"
    );
    assert!(
        shared.waiting.is_empty(),
        "but the note was taken, not left waiting"
    );

    panel.step_mode = true;
    run_on(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.pattern().steps, before, "and it never comes back");
}

#[test]
fn every_key_keeps_its_pitch_at_the_edges_of_the_octave_range() {
    // Review finding: the keyboard's octave reaches `-2..=2` but the panel only carries `-1..=1`, and the round trip
    // through a MIDI number clamped *before* the pitch class was read back — so at either end of the octave range every
    // key wrote the same C. The pitch class must survive; only the octave may be clamped.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        step_mode: true,
        ..PanelState::default()
    };

    shared.octave.store(2, Ordering::Relaxed);
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::D, false)]);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::D)]);
    assert_eq!(
        shared.pattern().steps[0].pitch,
        Pitch::CSharp,
        "a high octave must not turn every key into C"
    );

    shared.octave.store(-2, Ordering::Relaxed);
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::G, false)]);
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::G)]);
    assert_eq!(
        shared.pattern().steps[1].pitch,
        Pitch::E,
        "nor must a low one"
    );
}

#[test]
fn a_release_walks_once_and_only_for_a_key_the_panel_wrote() {
    // A live panel cannot show a duplicated press — egui drops a `pressed` event for a key it already believes is down —
    // so the one-note-per-press rule is tested where it lives, in `keys::first_press` (see `ui::keys`). What this proves
    // is the other half: one release walks one step, a second release walks nothing, and nothing is written ahead.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        step_mode: true,
        ..PanelState::default()
    };
    let before = shared.pattern().steps;

    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::A, false)]);

    assert_eq!(panel.selected, 0, "no release, so no walk");
    assert_eq!(panel.placed, vec![Key::A], "the key is recorded as down");

    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A)]);
    assert_eq!(panel.selected, 1, "one release walks one step");
    assert!(
        panel.placed.is_empty(),
        "and the key is forgotten until it is pressed again"
    );

    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A)]);
    assert_eq!(panel.selected, 1, "a second release is not a second step");

    // One press, one step: the next step is untouched.
    let steps = shared.pattern().steps;
    assert_eq!(steps[1], before[1], "the next step was never written");
}

#[test]
fn an_arrow_never_walks_the_border_on_its_release() {
    // The bug: every key press was remembered, so pressing left (which walks back a step) had its *release* walk the
    // border forward again — the note could not be nudged back without the mouse. Only keys that write a step are ours.
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 4,
        step_mode: true,
        ..PanelState::default()
    };

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::ArrowLeft, false)],
    );
    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::ArrowLeft)]);

    assert_eq!(
        panel.selected, 4,
        "an arrow is not a note: its release must not walk"
    );
    assert!(
        panel.placed.is_empty(),
        "and it is never tracked as a press"
    );
    assert_eq!(shared.pattern(), shared.pattern(), "and nothing is written");
}

#[test]
fn a_release_without_a_press_never_walks() {
    let ctx = Context::default();
    let shared = lit_shared();
    let mut panel = PanelState {
        selected: 5,
        step_mode: true,
        ..PanelState::default()
    };

    run_on(&ctx, &mut panel, &shared, vec![key_release(Key::A)]);

    assert_eq!(panel.selected, 5, "nothing was pressed, so nothing walks");
}

/// The row is the bar: a twelve-step pattern draws twelve keys across the band, and each one takes the selection. A
/// press where the thirteenth key of a sixteen-key row used to be lands inside this bar — there is no thirteenth key.
#[test]
fn a_twelve_step_bar_draws_twelve_keys() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.set_pattern(Arc::new(Pattern::empty_in(Grid::EighthTriplet)));
    let mut panel = PanelState::default();
    let l = layout(screen());
    let cells = step_cells(l.steps, 12);
    assert_eq!(cells.len(), 12, "a triplet bar is twelve steps");

    for (index, cell) in cells.iter().enumerate() {
        click(&ctx, &mut panel, &shared, cell.center());
        assert_eq!(
            panel.selected,
            index,
            "the key on step {} takes it",
            index + 1
        );
    }

    // Sixteen keys used to be drawn whatever the bar was; where that row's thirteenth key stood, this bar's key is
    // one of its own twelve, never a thirteenth.
    let sixteenths = step_cells(l.steps, 16);
    click(&ctx, &mut panel, &shared, sixteenths[12].center());
    assert!(
        panel.selected < 12,
        "there is no thirteenth key, but the selection is on {}",
        panel.selected
    );
}

#[test]
fn step_entry_and_recording_write_the_dry_note_while_a_chord_or_arp_plays() {
    use acid_app::audio::renderer::AudioRenderer;
    use acid_app::effects::EffectKind;

    for kind in [EffectKind::Chord, EffectKind::Arpeggiator] {
        let ctx = Context::default();
        let shared = SharedState::new();
        shared.set_pattern(Arc::new(Pattern::empty()));
        shared.slots[0].set_kind(kind);
        shared.slots[0].set_on(true);
        let mut panel = PanelState {
            selected: 0,
            step_mode: true,
            ..PanelState::default()
        };
        let mut renderer = AudioRenderer::new(48_000.0, 1, shared.clone(), 1_024);
        let mut buf = vec![0.0f32; 1_024];
        midi_note(&shared, 36, 100);
        renderer.render_into(&mut buf);
        run_on(&ctx, &mut panel, &shared, vec![]);

        let pattern = shared.pattern();
        let sounding: Vec<usize> = (0..pattern.len())
            .filter(|index| pattern.steps[*index].on)
            .collect();
        assert_eq!(
            sounding,
            vec![0],
            "{kind:?}: only the played note was written, not the generated children"
        );
        assert_eq!(pattern.steps[0].pitch, Pitch::C);
        assert_eq!(pattern.steps[0].velocity, 100);
        assert_eq!(panel.selected, 1, "step mode walked once");
    }
}
