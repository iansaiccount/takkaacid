//! `REPEAT RANDOM` on every kind: every `BARS` bars rolls the live pattern from the device's mirrored `DENSITY`,
//! `SCALE` and `MONO`/`POLY` mode, or the CHOPPER's slices through `AMOUNT`; the bars in between play unchanged and the
//! face keeps the focused device's mirror current.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::device::{DeviceKind, Rack, Transport};
use acid_app::persist::SavedState;
use acid_app::repeat_random::{Runner, commit};
use acid_app::song_key::{KeyMode, PitchSet, SongKey};
use acid_app::ui::layout::layout;
use acid_app::ui::randomise::RandomMode;
use acid_app::ui::scale::Scale;
use acid_app::ui::strip::StripCell;
use acid_app::ui::{
    PanelState, arrow_selector, boxed, pattern_box, random_box, randomise, replayer_panel,
    section_box, theme,
};
use acid_core::chopper::SLICE_BASE;
use acid_core::pattern::{DEFAULT_VELOCITY, Grid, Note, Pattern};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Pos2, Rect};

mod common;
use common::*;

/// A rack holding one device of `kind` at the returned index, its bank slot and live pattern both on `start`, at 120 BPM.
fn rack_with(kind: DeviceKind, start: Pattern) -> (Rack, usize) {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let index = match kind {
        DeviceKind::Acid => 0,
        DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => rack.add(kind).expect("room for the device"),
    };
    let device = rack.device_mut_at(index).expect("index in range");
    device.bank.replace(device.bank.current(), start);
    device.state.set_pattern(Arc::new(start));
    (rack, index)
}

/// A sixteenth bar with a note on every fourth cell, so a roll has notes to replace and gates to keep.
fn start_pattern() -> Pattern {
    let mut pattern = Pattern::empty();
    for at in [0u8, 4, 8, 12] {
        pattern
            .add_note(Note::new(Pitch::C, 2, DEFAULT_VELOCITY, false, at, 1))
            .expect("room for a note");
    }
    pattern
}

/// The whole fresh pattern a cadence bar publishes for `kind`, drawn from the mirrored `density`, `scale` and `mode`.
fn expected_roll(
    kind: DeviceKind,
    live: Pattern,
    seed: u64,
    density: f32,
    scale: Scale,
    mode: RandomMode,
) -> Pattern {
    match kind {
        DeviceKind::Acid | DeviceKind::Sampler => randomise::randomised(live, seed, density, scale),
        DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => match mode {
            RandomMode::Poly => randomise::randomised_chords(live, seed, density, scale),
            RandomMode::Mono => randomise::randomised_mono(live, seed, density, scale),
        },
        DeviceKind::Chopper => {
            panic!(
                "Chopper rolls slices at AMOUNT; see chopper_bars_cadence_and_amount_apply_every_n_bars"
            )
        }
        DeviceKind::Drums => randomise::randomised_hits(live, seed, density),
    }
}

/// Run the playhead through one whole bar, one frame per step, so the bar line comes round once. Answers the pattern the
/// device published this bar, if any.
fn run_bar(rack: &Rack, index: usize, runner: &mut Runner, seed: u64) -> Option<Arc<Pattern>> {
    let state = &rack.devices()[index].state;
    let number = rack.devices()[index].number;
    let steps = state.pattern().len();
    let mut published = None;
    for step in 0..steps {
        state.position.store(step, Ordering::Relaxed);
        for (device, pattern) in runner.pump(rack, seed).published {
            if device == number {
                published = Some(pattern);
            }
        }
    }
    published
}

/// A panel focused on `index`, so a frame draws that device's face and mirrors the panel's dials into its `SharedState`.
fn focused_panel(rack: &Rack, index: usize) -> PanelState {
    let device = &rack.devices()[index];
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: device.name.clone(),
        kind: device.kind(),
        number: device.number,
        scheme: device.scheme,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    panel.selected = 0;
    panel
}

#[test]
fn every_kind_rerolls_at_a_bar_wrap_with_its_randomiser() {
    for kind in DeviceKind::ALL {
        let start = start_pattern();
        let (rack, index) = rack_with(kind, start);
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        state.set_random_density(0.75);
        state.set_random_scale(Scale::Minor);
        state.set_chopper_amount(1.0);
        let mut runner = Runner::new();
        let published = run_bar(&rack, index, &mut runner, 42);
        match kind {
            DeviceKind::Drums => {
                let rolled =
                    published.expect("the drum machine publishes its hit roll at the bar wrap");
                assert_eq!(
                    *rolled,
                    randomise::randomised_hits(start, 42, 0.75),
                    "DRUMS rolls hit masks at the mirrored density"
                );
                assert_eq!(
                    *state.pattern(),
                    *rolled,
                    "the live pattern is the published drum roll"
                );
            }
            DeviceKind::Acid | DeviceKind::Sampler => {
                let rolled = published.expect("a step face publishes at the bar wrap");
                assert_eq!(
                    *rolled,
                    randomise::randomised(start, 42, 0.75, Scale::Minor),
                    "{kind:?} uses the step randomiser at the mirrored density and scale"
                );
                assert_eq!(
                    *state.pattern(),
                    *rolled,
                    "the live pattern is the published roll"
                );

                // The scale control is read too: a chromatic device rolls a different pattern from the minor one.
                let (chromatic_rack, chromatic_index) = rack_with(DeviceKind::Acid, start);
                let chromatic = &chromatic_rack.devices()[chromatic_index].state;
                chromatic.set_transport(Transport::Playing);
                chromatic.set_repeat_random(true);
                chromatic.set_random_density(0.75);
                chromatic.set_random_scale(Scale::Chromatic);
                let mut chromatic_runner = Runner::new();
                let chromatic_roll =
                    run_bar(&chromatic_rack, chromatic_index, &mut chromatic_runner, 42)
                        .expect("Acid publishes at the bar wrap");
                assert_eq!(
                    *chromatic_roll,
                    randomise::randomised(start, 42, 0.75, Scale::Chromatic)
                );
                assert_ne!(
                    *chromatic_roll, *rolled,
                    "the mirrored scale shapes the roll"
                );
            }
            DeviceKind::Chopper => {
                let rolled = published.expect("Chopper publishes at the bar wrap");
                assert_eq!(
                    *rolled,
                    randomise::rerolled_slices(start, 42, 1.0, start.len()),
                    "Chopper BARS = 1 re-rolls slices at AMOUNT"
                );
                assert_eq!(
                    *state.pattern(),
                    *rolled,
                    "the live pattern is the published roll"
                );
            }
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => {
                let rolled = published.expect("a roll face publishes at the bar wrap");
                assert_eq!(
                    *rolled,
                    randomise::randomised_chords(start, 42, 0.75, Scale::Minor),
                    "{kind:?} uses the chord randomiser at the mirrored density and scale"
                );
                assert_eq!(
                    *state.pattern(),
                    *rolled,
                    "the live pattern is the published roll"
                );
            }
        }
    }
}

#[test]
fn chord_kinds_reroll_chords_or_mono_from_their_own_mode() {
    for kind in [
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
        DeviceKind::RePlayer,
    ] {
        for mode in RandomMode::ALL {
            let start = start_pattern();
            let (rack, index) = rack_with(kind, start);
            let state = &rack.devices()[index].state;
            state.set_transport(Transport::Playing);
            state.set_repeat_random(true);
            state.set_random_density(0.75);
            state.set_random_scale(Scale::Minor);
            state.set_random_mode(mode);
            let mut runner = Runner::new();
            let published = run_bar(&rack, index, &mut runner, 42).expect("the bar wrap publishes");
            let expected = match mode {
                RandomMode::Poly => randomise::randomised_chords(start, 42, 0.75, Scale::Minor),
                RandomMode::Mono => randomise::randomised_mono(start, 42, 0.75, Scale::Minor),
            };
            assert_eq!(*published, expected, "{kind:?} in {mode:?}");
            assert_eq!(
                *state.pattern(),
                *published,
                "{kind:?} publishes its roll live"
            );
        }
    }
}

#[test]
fn repeat_random_reads_each_devices_own_mode() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let start = start_pattern();
    let mut devices = Vec::new();
    for (kind, mode) in [
        (DeviceKind::PolySampler, RandomMode::Poly),
        (DeviceKind::Fm, RandomMode::Mono),
    ] {
        let index = rack.add(kind).expect("room for the device");
        devices.push((index, mode));
    }
    let mut numbers = Vec::new();
    for (index, mode) in devices {
        let device = rack.device_mut_at(index).expect("index in range");
        device.bank.replace(device.bank.current(), start);
        device.state.set_pattern(Arc::new(start));
        device.state.set_repeat_random(true);
        device.state.set_random_density(0.75);
        device.state.set_random_scale(Scale::Minor);
        device.state.set_random_mode(mode);
        device.state.set_transport(Transport::Playing);
        numbers.push((device.number, mode));
    }
    let mut runner = Runner::new();
    let mut published = std::collections::BTreeMap::new();
    for step in 0..start.len() {
        for device in rack.devices() {
            device.state.position.store(step, Ordering::Relaxed);
        }
        for (number, pattern) in runner.pump(&rack, 42).published {
            published.insert(number, pattern);
        }
    }
    assert_eq!(published.len(), numbers.len(), "both devices rolled");
    for (number, mode) in numbers {
        let rolled = published.get(&number).expect("each device publishes");
        let expected = match mode {
            RandomMode::Poly => randomise::randomised_chords(start, 42, 0.75, Scale::Minor),
            RandomMode::Mono => randomise::randomised_mono(start, 42, 0.75, Scale::Minor),
        };
        assert_eq!(**rolled, expected, "device {number} in {mode:?}");
    }
}

#[test]
fn repeat_random_off_keeps_the_pattern() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler, DeviceKind::Chopper] {
        let start = start_pattern();
        let (rack, index) = rack_with(kind, start);
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        let mut runner = Runner::new();
        for seed in 1..=3u64 {
            assert!(
                run_bar(&rack, index, &mut runner, seed).is_none(),
                "{kind:?} publishes nothing with REPEAT RANDOM off"
            );
        }
        assert_eq!(*state.pattern(), start, "{kind:?} keeps its live pattern");
        let bank = *rack.devices()[index].bank.current_pattern();
        assert_eq!(bank, start, "{kind:?} keeps its bank pattern");
    }
}

#[test]
fn bank_is_untouched_while_on_and_committed_on_untick() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let start = start_pattern();
        let (mut rack, index) = rack_with(kind, start);
        let number = rack.devices()[index].number;
        let state = Arc::clone(&rack.devices()[index].state);
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        state.set_random_density(0.75);
        let mut runner = Runner::new();
        for seed in 1..=3u64 {
            assert!(
                run_bar(&rack, index, &mut runner, seed).is_some(),
                "{kind:?} rolls each bar"
            );
        }
        let live = *state.pattern();
        assert_ne!(
            live, start,
            "{kind:?}: the live pattern evolved while the key was on"
        );
        let bank = *rack.devices()[index].bank.current_pattern();
        assert_eq!(
            bank, start,
            "{kind:?}: the bank is untouched while REPEAT RANDOM is on"
        );

        state.set_repeat_random(false);
        let pump = runner.pump(&rack, 4);
        assert_eq!(
            pump.commits,
            vec![number],
            "{kind:?}: unticking asks to commit the evolved pattern"
        );
        assert!(
            commit(&mut rack, number),
            "{kind:?}: commit writes the evolved pattern into the bank"
        );
        assert_eq!(*rack.devices()[index].bank.current_pattern(), live);
        assert!(
            !commit(&mut rack, number),
            "{kind:?}: a second commit changes nothing"
        );
    }

    // A key flipped on and off between two bar lines changed nothing, so it commits nothing.
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Acid, start);
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_transport(Transport::Playing);
    let mut runner = Runner::new();
    state.set_repeat_random(true);
    assert!(
        runner.pump(&rack, 1).published.is_empty(),
        "no wrap, no roll"
    );
    state.set_repeat_random(false);
    assert!(
        runner.pump(&rack, 2).commits.is_empty(),
        "on then off with no roll commits nothing"
    );
}

#[test]
fn bars_regenerates_every_n_bars_and_resets_its_counter() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let start = start_pattern();
        let (rack, index) = rack_with(kind, start);
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        state.set_repeat_random_bars(4);
        state.set_random_density(0.75);
        state.set_random_scale(Scale::Minor);
        assert_eq!(state.repeat_random_bars(), 4);
        let mut runner = Runner::new();
        for bar in 1..=8u64 {
            let before = *state.pattern();
            let published = run_bar(&rack, index, &mut runner, bar);
            if bar % 4 == 0 {
                let rolled =
                    published.unwrap_or_else(|| panic!("{kind:?} regenerates on bar {bar}"));
                assert_eq!(
                    *rolled,
                    expected_roll(kind, before, bar, 0.75, Scale::Minor, state.random_mode()),
                    "{kind:?}: bar {bar} is a regeneration"
                );
            } else {
                assert!(published.is_none(), "{kind:?}: bar {bar} plays unchanged");
                assert_eq!(
                    *state.pattern(),
                    before,
                    "{kind:?}: bar {bar} plays unchanged"
                );
            }
        }
    }

    // BARS = 1 regenerates on every wrap.
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Acid, start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(1);
    let mut runner = Runner::new();
    let mut live = start;
    for bar in 1..=3u64 {
        let published =
            run_bar(&rack, index, &mut runner, bar).expect("BARS 1 regenerates every bar");
        assert_eq!(
            *published,
            randomise::randomised(live, bar, 0.5, Scale::Chromatic)
        );
        live = *published;
    }
}

#[test]
fn chopper_bars_cadence_and_amount_apply_every_n_bars() {
    let steps = start_pattern().len();

    // BARS = 4: the first three wraps play unchanged; the fourth rolls slices by AMOUNT and resets the counter.
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Chopper, start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(4);
    state.set_chopper_amount(0.5);
    let mut runner = Runner::new();
    for bar in 1..=3u64 {
        assert!(
            run_bar(&rack, index, &mut runner, bar).is_none(),
            "bar {bar} between rolls publishes nothing"
        );
        assert_eq!(*state.pattern(), start, "bar {bar} plays unchanged");
    }
    let published = run_bar(&rack, index, &mut runner, 4).expect("the fourth wrap publishes");
    let expected = randomise::rerolled_slices(start, 4, 0.5, steps);
    assert_eq!(
        *published, expected,
        "BARS 4 fires rerolled_slices at AMOUNT on the fourth wrap"
    );
    assert_ne!(expected, start, "AMOUNT 0.5 changes the pattern");
    for bar in 5..=7u64 {
        assert!(
            run_bar(&rack, index, &mut runner, bar).is_none(),
            "bar {bar} between the next rolls publishes nothing"
        );
        assert_eq!(*state.pattern(), expected, "bar {bar} plays unchanged");
    }
    let second = run_bar(&rack, index, &mut runner, 8).expect("the eighth wrap publishes");
    assert_eq!(
        *second,
        randomise::rerolled_slices(expected, 8, 0.5, steps),
        "the counter reset so the eighth wrap fires again"
    );

    // BARS = 1 fires every wrap: AMOUNT 0 is the identity, and AMOUNT 1 re-decides every step.
    for (amount, expected) in [
        (0.0f32, start),
        (1.0, randomise::rerolled_slices(start, 9, 1.0, steps)),
    ] {
        let (rack, index) = rack_with(DeviceKind::Chopper, start);
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        state.set_repeat_random_bars(1);
        state.set_random_density(0.75);
        state.set_chopper_amount(amount);
        let mut runner = Runner::new();
        let published = run_bar(&rack, index, &mut runner, 9).expect("BARS 1 publishes");
        assert_eq!(
            *published, expected,
            "BARS 1 rolls rerolled_slices at AMOUNT {amount}"
        );
    }

    // On a narrow grid with an out-of-range note, the cadence roll clamps every in-bar note to the slice rows.
    let mut wide = Pattern::empty_in(Grid::ThirtySecond);
    let (pitch, octave) = acid_app::ui::edit::from_midi_note(SLICE_BASE + 20);
    wide.add_note(Note::new(pitch, octave, DEFAULT_VELOCITY, false, 0, 1))
        .expect("room for a note");
    let narrow = wide.with_grid(Grid::Sixteenth);
    let narrow_steps = narrow.len();
    let (rack, index) = rack_with(DeviceKind::Chopper, narrow);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(1);
    state.set_chopper_amount(0.0);
    let mut runner = Runner::new();
    let published = run_bar(&rack, index, &mut runner, 11).expect("the cadence bar publishes");
    let notes: Vec<Note> = published.notes().copied().collect();
    assert!(!notes.is_empty(), "the kept note survives the narrow grid");
    for note in notes {
        let midi = note.midi();
        assert!(
            (i32::from(SLICE_BASE)..i32::from(SLICE_BASE) + narrow_steps as i32).contains(&midi),
            "a kept note outside the slices was not squashed: MIDI {midi}"
        );
        assert!(
            usize::from(note.start) < narrow_steps,
            "every note starts in the bar"
        );
    }
}

#[test]
fn rerolls_do_not_double_fire_on_a_held_last_step() {
    for kind in [DeviceKind::Acid, DeviceKind::Chopper] {
        let (rack, index) = rack_with(kind, start_pattern());
        let state = &rack.devices()[index].state;
        state.set_transport(Transport::Playing);
        state.set_repeat_random(true);
        let mut runner = Runner::new();
        let mut rolls = 0;
        for step in [0usize, 1, 14, 15, 15, 15, 0, 14, 15] {
            state.position.store(step, Ordering::Relaxed);
            rolls += runner.pump(&rack, 42).published.len();
        }
        assert_eq!(
            rolls, 2,
            "{kind:?}: the bar line rolls once per bar and never twice on a held last step"
        );
    }
}

#[test]
fn density_and_scale_live_on_the_device_and_the_runner_follows_them() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let start = start_pattern();
        let (rack, index) = rack_with(kind, start);
        let shared = Arc::clone(&rack.devices()[index].state);
        let mut panel = focused_panel(&rack, index);
        let ctx = Context::default();

        // A frame draws the face from the device's own density and scale and leaves them where they were.
        run_on(&ctx, &mut panel, &shared, vec![]);
        shared.set_random_density(0.75);
        shared.set_random_scale(Scale::Minor);
        run_on(&ctx, &mut panel, &shared, vec![]);
        assert!(
            (shared.random_density() - 0.75).abs() < 1e-6,
            "{kind:?}: drawing the face does not overwrite the device's density"
        );
        assert_eq!(
            shared.random_scale(),
            Scale::Minor,
            "{kind:?}: drawing the face does not overwrite the device's scale"
        );

        // The runner's roll reads the device's own values, and a change on the device is picked up without the panel.
        shared.set_random_density(0.25);
        shared.set_transport(Transport::Playing);
        shared.set_repeat_random(true);
        let mut runner = Runner::new();
        let published = run_bar(&rack, index, &mut runner, 5).expect("the bar wrap publishes");
        assert_eq!(
            *published,
            expected_roll(kind, start, 5, 0.25, Scale::Minor, shared.random_mode()),
            "{kind:?}: the roll follows the device's density and scale"
        );
    }
}

#[test]
fn every_kind_paints_repeat_random_and_bars() {
    for kind in DeviceKind::ALL {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let band = acid_app::ui::layout::drum_boxes(&layout(screen()));
        let top_row: Vec<String> = painted_text_rects(&frame)
            .into_iter()
            .filter(|(rect, _)| rect.intersects(band))
            .map(|(_, line)| line)
            .collect();
        assert!(
            top_row.iter().all(|line| line.is_ascii()),
            "{kind:?} paints a non-ASCII upper-row line: {top_row:?}"
        );
        let text = painted_text(&frame);
        let has = |wanted: &str| text.iter().any(|line| line == wanted);
        match kind {
            DeviceKind::Drums => {
                assert!(has("REPEAT RANDOM"), "DRUMS paints REPEAT RANDOM: {text:?}");
                assert!(has("BARS"), "DRUMS paints BARS: {text:?}");
                assert!(!has("AMOUNT"), "DRUMS must not paint AMOUNT: {text:?}");
            }
            DeviceKind::Chopper => {
                assert!(
                    has("REPEAT RANDOM"),
                    "CHOPPER paints REPEAT RANDOM: {text:?}"
                );
                assert!(has("BARS"), "CHOPPER paints BARS: {text:?}");
                assert!(has("AMOUNT"), "CHOPPER keeps AMOUNT: {text:?}");
            }
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => {
                assert!(
                    has("REPEAT RANDOM"),
                    "{kind:?} paints REPEAT RANDOM: {text:?}"
                );
                assert!(has("BARS"), "{kind:?} paints BARS: {text:?}");
                assert!(!has("AMOUNT"), "{kind:?} must not paint AMOUNT: {text:?}");
            }
        }
    }
}

#[test]
fn the_repeat_random_cluster_fits_the_random_box_at_every_scale() {
    for factor in [0.65f32, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
        let l = layout(window);
        let band = acid_app::ui::layout::drum_boxes(&l);
        for kind in DeviceKind::ALL {
            let b = random_box::layout(&l, kind);
            let rows = acid_app::ui::layout::perform_rows(band);
            let (repeat, bars) = (b.repeat_random, b.bars);
            assert!(
                b.outer.contains_rect(repeat) && b.outer.contains_rect(bars),
                "{kind:?} at {factor}x: cluster escapes the RANDOM box: {repeat:?}, {bars:?}"
            );
            for top_cell in [repeat, bars] {
                assert!(
                    band.contains_rect(top_cell),
                    "{kind:?} at {factor}x: cluster escapes the performance band"
                );
                assert!(
                    (top_cell.top() - b.outer.top() - boxed::DIAL_INSET * factor).abs() < 0.01,
                    "{kind:?} at {factor}x: cluster is not on the LFO dial inset"
                );
                assert!(
                    (top_cell.height() - boxed::DIAL_BAND_HEIGHT * factor).abs() < 0.01,
                    "{kind:?} at {factor}x: cluster is not the LFO dial band height"
                );
            }
            assert!(
                repeat.bottom() <= rows.shared.top() + 0.01
                    && bars.bottom() <= rows.shared.top() + 0.01,
                "{kind:?} at {factor}x: cluster reaches the shared row"
            );
            assert!(
                !repeat.intersects(bars),
                "{kind:?} at {factor}x: REPEAT RANDOM overlaps BARS"
            );
            assert!(
                !repeat.intersects(l.perform) && !bars.intersects(l.perform),
                "{kind:?} at {factor}x: cluster reaches the shared performance row"
            );
            if let DeviceKind::Chopper = kind {
                let reset = pattern_box::layout(&l, kind).reset;
                let amount = b.scale;
                let spare = section_box::section(&l, section_box::Column::Pattern).spares[2];
                assert_eq!(
                    reset, spare,
                    "CHOPPER at {factor}x: RESET is the PATTERN box's third spare"
                );
                assert!(
                    pattern_box::layout(&l, kind).outer.contains_rect(reset),
                    "CHOPPER at {factor}x: RESET escapes the PATTERN box: {reset:?}"
                );
                assert!(
                    !reset.intersects(b.outer)
                        && !reset.intersects(repeat)
                        && !reset.intersects(bars),
                    "CHOPPER at {factor}x: RESET overlaps the RANDOM box or cluster"
                );
                assert!(
                    (amount.right() - bars.right()).abs() < 0.01,
                    "CHOPPER at {factor}x: AMOUNT ends at the BARS wall"
                );
            }
            if let DeviceKind::RePlayer = kind {
                let repitch = replayer_panel::repitch_rect(&l);
                let restart = replayer_panel::restart_rect(&l);
                for (name, key) in [("REPITCH", repitch), ("RESTART", restart)] {
                    assert!(
                        !repeat.intersects(key)
                            && !bars.intersects(key)
                            && !b.outer.intersects(key),
                        "RePlayer at {factor}x: cluster overlaps {name}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_repeat_random_toggle_and_bars_stepper_drive_state_on_every_face() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let l = layout(screen());
        let b = random_box::layout(&l, kind);
        let toggle = b.repeat_random;
        run_on(&ctx, &mut panel, &shared, vec![]);
        assert!(
            !shared.repeat_random(),
            "{kind:?}: REPEAT RANDOM starts off"
        );
        panel.dirty = false;
        click(&ctx, &mut panel, &shared, toggle.center());
        assert!(
            shared.repeat_random(),
            "{kind:?}: clicking the toggle turns REPEAT RANDOM on"
        );
        assert!(
            panel.dirty,
            "{kind:?}: toggling REPEAT RANDOM marks the panel dirty"
        );
        panel.dirty = false;
        click(&ctx, &mut panel, &shared, toggle.center());
        assert!(
            !shared.repeat_random(),
            "{kind:?}: clicking the toggle turns REPEAT RANDOM off"
        );
        assert!(
            panel.dirty,
            "{kind:?}: toggling REPEAT RANDOM off marks the panel dirty"
        );
    }

    for kind in [DeviceKind::Acid, DeviceKind::Chopper] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let l = layout(screen());
        let b = random_box::layout(&l, kind);
        let cell = b.bars;
        assert!(
            (cell.height() - b.repeat_random.height()).abs() < 0.01,
            "{kind:?}: BARS is the same height as the REPEAT RANDOM button"
        );
        let selector = arrow_selector::layout(cell);
        assert!(
            (selector.display.height() - cell.height()).abs() < 0.01,
            "{kind:?}: the BARS well fills the button height"
        );
        let shows = |frame: &eframe::egui::FullOutput, value: usize| {
            let wanted = value.to_string();
            painted_text_rects(frame)
                .iter()
                .any(|(rect, text)| selector.display.intersects(*rect) && *text == wanted)
        };
        let shows_label = |frame: &eframe::egui::FullOutput| {
            painted_text_rects(frame).iter().any(|(rect, text)| {
                text == "BARS"
                    && selector.display.intersects(*rect)
                    && rect.center().x > selector.display.center().x
            })
        };
        let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        assert_eq!(shared.repeat_random_bars(), 1);
        assert!(shows(&frame, 1), "{kind:?}: the BARS well paints 1");
        assert!(
            shows_label(&frame),
            "{kind:?}: the word BARS is inside the value display, right-aligned"
        );
        for expected in 2usize..=16 {
            panel.dirty = false;
            click(&ctx, &mut panel, &shared, selector.up.center());
            assert_eq!(
                shared.repeat_random_bars(),
                expected,
                "{kind:?}: BARS steps one bar up"
            );
            assert!(panel.dirty, "{kind:?}: stepping BARS marks the panel dirty");
            let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
            assert!(
                shows(&frame, expected),
                "{kind:?}: the BARS well paints {expected}"
            );
            assert!(shows_label(&frame));
        }
        panel.dirty = false;
        click(&ctx, &mut panel, &shared, selector.up.center());
        assert_eq!(
            shared.repeat_random_bars(),
            1,
            "{kind:?}: BARS up wraps from 16 to 1"
        );
        assert!(panel.dirty, "{kind:?}: wrapping BARS marks the panel dirty");
        click(&ctx, &mut panel, &shared, selector.down.center());
        assert_eq!(
            shared.repeat_random_bars(),
            16,
            "{kind:?}: BARS down wraps from 1 to 16"
        );
        click(&ctx, &mut panel, &shared, selector.down.center());
        assert_eq!(
            shared.repeat_random_bars(),
            15,
            "{kind:?}: BARS continues one bar down"
        );
    }
}

#[test]
fn drum_hit_rolls_keep_the_bank_until_untick_commits_the_evolved_pattern() {
    let start = start_pattern();
    let (mut rack, index) = rack_with(DeviceKind::Drums, start);
    let number = rack.devices()[index].number;
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_random_density(0.75);
    let mut runner = Runner::new();
    let live = run_bar(&rack, index, &mut runner, 42).expect("the drum bar wrap publishes");
    assert_eq!(*live, randomise::randomised_hits(start, 42, 0.75));
    assert_eq!(
        *rack.devices()[index].bank.current_pattern(),
        start,
        "the drum bank is untouched while REPEAT RANDOM is on"
    );
    assert_ne!(*live, start, "the hit roll changed the live pattern");

    state.set_repeat_random(false);
    let pump = runner.pump(&rack, 43);
    assert_eq!(
        pump.commits,
        vec![number],
        "unticking asks to commit the evolved drum pattern"
    );
    assert!(commit(&mut rack, number));
    assert_eq!(*rack.devices()[index].bank.current_pattern(), *live);
}

#[test]
fn drum_bars_cadence_rolls_hits_every_n_bars() {
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Drums, start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(4);
    state.set_random_density(0.5);
    let mut runner = Runner::new();
    for bar in 1..=3u64 {
        assert!(
            run_bar(&rack, index, &mut runner, bar).is_none(),
            "bar {bar} between rolls publishes nothing"
        );
        assert_eq!(*state.pattern(), start, "bar {bar} plays unchanged");
    }
    let published = run_bar(&rack, index, &mut runner, 4).expect("the fourth wrap rolls hits");
    assert_eq!(*published, randomise::randomised_hits(start, 4, 0.5));
    assert_eq!(*state.pattern(), *published);
}

#[test]
fn drum_repeat_random_with_swap_reshuffles_the_mapping_and_leaves_the_pattern_alone() {
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Drums, start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(1);
    state.set_random_density(1.0);
    state.set_drum_swap_mode(true);
    assert_eq!(state.drum_mapping(), acid_core::drums::Drum::ALL);
    let mut runner = Runner::new();
    let published = run_bar(&rack, index, &mut runner, 42);
    assert!(published.is_none(), "SWAP mode publishes no hit roll");
    assert_eq!(
        *state.pattern(),
        start,
        "SWAP mode leaves the pattern alone"
    );
    assert_eq!(
        state.drum_mapping(),
        randomise::shuffled_mapping(42),
        "the cadence reshuffled the mapping from its seed"
    );
    assert_eq!(
        *rack.devices()[index].bank.current_pattern(),
        start,
        "the bank pattern is untouched"
    );
    // A permutation by construction: every voice once.
    let mut seen = 0u32;
    for drum in state.drum_mapping() {
        let bit = 1u32 << drum.index();
        assert_eq!(seen & bit, 0, "SWAP repeated a voice");
        seen |= bit;
    }
    assert_eq!(seen, u32::from(u16::MAX));

    // Unticking commits nothing because SWAP left the pattern equal to the bank.
    state.set_repeat_random(false);
    let pump = runner.pump(&rack, 43);
    assert!(pump.commits.is_empty(), "no hit roll, no commit on untick");
}

#[test]
fn drum_repeat_random_with_swap_honours_bars_and_resets_its_mapping_cadence() {
    let start = start_pattern();
    let (rack, index) = rack_with(DeviceKind::Drums, start);
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(4);
    state.set_drum_swap_mode(true);
    let mut runner = Runner::new();
    for bar in 1..=3u64 {
        assert!(run_bar(&rack, index, &mut runner, bar).is_none());
        assert_eq!(
            state.drum_mapping(),
            acid_core::drums::Drum::ALL,
            "bar {bar} leaves the identity mapping alone"
        );
        assert_eq!(*state.pattern(), start);
    }
    let _ = run_bar(&rack, index, &mut runner, 4);
    assert_eq!(
        state.drum_mapping(),
        randomise::shuffled_mapping(4),
        "the fourth wrap reshuffles the mapping"
    );
    assert_eq!(*state.pattern(), start);
}

#[test]
fn repeat_random_follows_the_song_key_when_key_is_forced() {
    let key = SongKey {
        root: Pitch::D,
        mode: KeyMode::Major,
    };
    let start = start_pattern();

    // KEY on: D major drives the roll and the stored chromatic scale is ignored.
    let (rack, index) = rack_with(DeviceKind::Acid, start);
    rack.set_song_key(Some(key));
    let state = &rack.devices()[index].state;
    state.set_transport(Transport::Playing);
    state.set_repeat_random(true);
    state.set_random_density(1.0);
    state.set_random_scale(Scale::Chromatic);
    state.set_force_key(true);
    let mut runner = Runner::new();
    let published = run_bar(&rack, index, &mut runner, 42).expect("Acid publishes at the bar wrap");
    assert_eq!(
        *published,
        randomise::randomised(start, 42, 1.0, PitchSet::of_key(key)),
        "KEY on rolls from the song key's root and mode"
    );
    for step in published.iter().filter(|step| step.on) {
        assert!(
            key.contains(step.midi()),
            "MIDI {} left D major",
            step.midi()
        );
    }
    assert_ne!(
        *published,
        randomise::randomised(start, 42, 1.0, Scale::Chromatic),
        "the stored scale is ignored while KEY is on"
    );

    // KEY off: the stored scale shapes the roll exactly as before, even with a song key set.
    let (plain_rack, plain_index) = rack_with(DeviceKind::Acid, start);
    plain_rack.set_song_key(Some(key));
    let plain = &plain_rack.devices()[plain_index].state;
    plain.set_transport(Transport::Playing);
    plain.set_repeat_random(true);
    plain.set_random_density(1.0);
    plain.set_random_scale(Scale::Chromatic);
    plain.set_force_key(false);
    let mut plain_runner = Runner::new();
    let plain_published = run_bar(&plain_rack, plain_index, &mut plain_runner, 42)
        .expect("Acid publishes at the bar wrap");
    assert_eq!(
        *plain_published,
        randomise::randomised(start, 42, 1.0, Scale::Chromatic),
        "with KEY off the stored scale shapes the roll"
    );
}
