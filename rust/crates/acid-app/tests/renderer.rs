//! The renderer: one block of audio, driven by whatever the UI has published.
//!
//! `apply` is the single place parameters reach the engine; `AudioRenderer` reads a snapshot once per block,
//! swaps the pattern only when it actually changed, and copies the mono result to every channel.

use acid_app::audio::renderer::{AudioRenderer, apply};
use acid_app::state::SharedState;
use acid_core::analysis::peak;
use acid_core::oscillator::Waveform;
use acid_core::pattern::Grid;

/// The step the renderer last published into the state: the number the panel's chase reads, so a test reads the bar the way
/// a player does rather than reaching into whichever machine rendered it.
fn step(state: &SharedState) -> usize {
    state.position.load(std::sync::atomic::Ordering::Relaxed)
}

#[test]
fn applying_parameters_reaches_the_engine_knobs() {
    let s = SharedState::new();
    s.set_waveform(Waveform::Square);
    s.tuning.set(0.75);
    s.cutoff.set(0.9);
    let mut e = acid_core::engine::Engine::new(48_000.0);
    apply(&s.snapshot(), &mut e);
    // The engine exposes readback for every knob it stores:
    assert_eq!(e.waveform(), Waveform::Square);
    assert!((e.tuning() - 0.75).abs() < 1e-6);
    assert!((e.cutoff() - 0.9).abs() < 1e-6);
}

#[test]
fn stopped_transport_renders_silence_into_every_channel() {
    let s = SharedState::new();
    let mut r = AudioRenderer::new(48_000.0, 2, s, 2_048);
    let mut out = vec![1.0f32; 4_096]; // stereo
    r.render_into(&mut out);
    assert_eq!(peak(&out), 0.0);
}

#[test]
fn playing_duplicates_the_mono_signal_to_both_channels() {
    let s = SharedState::new();
    s.set_transport(acid_app::device::Transport::Playing);
    s.tempo_bpm.set(120.0);
    s.set_pattern(std::sync::Arc::new(
        acid_core::pattern::Pattern::from_steps(
            [acid_core::pattern::Step::note(acid_core::pitch::Pitch::A, -1); 16],
        ),
    ));
    let mut r = AudioRenderer::new(48_000.0, 2, s, 2_048);
    let mut out = vec![0.0f32; 8_192];
    r.render_into(&mut out);
    for i in (0..8_192).step_by(2) {
        assert_eq!(out[i], out[i + 1], "channels differ at {i}");
    }
    assert!(peak(&out) > 0.01);
}

/// Nothing about a block depends on its size: the same second of audio in one call or many is identical.
#[test]
fn block_size_never_changes_what_the_renderer_produces() {
    let make = || {
        let s = SharedState::new();
        s.set_transport(acid_app::device::Transport::Playing);
        s.tempo_bpm.set(137.0);
        s.set_pattern(std::sync::Arc::new(
            acid_core::pattern::Pattern::from_steps(
                [acid_core::pattern::Step::note(acid_core::pitch::Pitch::E, 0); 16],
            ),
        ));
        AudioRenderer::new(44_100.0, 1, s, 4_096)
    };

    let mut one = make();
    let mut a = vec![0.0f32; 44_100];
    one.render_into(&mut a);

    let mut many = make();
    let mut b = Vec::with_capacity(44_100);
    for n in [1usize, 7, 511, 997, 4_096, 38_488] {
        let mut chunk = vec![0.0f32; n];
        many.render_into(&mut chunk);
        b.extend_from_slice(&chunk);
    }
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert!((x - y).abs() < 1e-6, "sample {i}: {x} vs {y}");
    }
}

/// A keyboard note has to be audible even with the transport stopped and no pattern.
#[test]
fn a_midi_note_sounds_and_releases_over_a_silent_pattern() {
    let s = SharedState::new();
    s.notes.press(57); // A3, 220 Hz in the panel's register
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);

    let mut buf = vec![0.0f32; 24_000];
    r.render_into(&mut buf);
    assert!(peak(&buf) > 0.01, "the held MIDI note never sounded");

    s.notes.release_all();
    let mut tail = vec![0.0f32; 24_000];
    r.render_into(&mut tail);
    assert!(
        peak(&tail[4_800..]) < 0.001,
        "the note should have released"
    );
}

#[test]
fn a_soft_midi_note_auditions_at_the_velocity_it_will_be_written_with() {
    // What the player hears has to match the step that gets written. A key struck softly used to audition at full level
    // and then save itself 12 dB quieter, which is exactly the mismatch the pitch change had already fixed.
    let level = |velocity: u32| {
        let s = SharedState::new();
        s.notes.press_with_velocity(57, velocity as u8);
        let mut r = AudioRenderer::new(48_000.0, 1, s, 2_048);
        let mut buf = vec![0.0f32; 12_000];
        r.render_into(&mut buf);
        peak(&buf[1_000..])
    };

    let soft = level(30);
    let hard = level(127);
    assert!(soft > 0.0, "a soft note still has to sound");
    assert!(
        soft < hard * 0.5,
        "velocity 30 ({soft}) should be clearly quieter than 127 ({hard})"
    );
}

/// A pause through the whole seam — `SharedState` → `Parameters` → `settle_transport` — keeps the bar, and a resume carries on.
///
/// Half a step at a time, and the resume buffer is *more* than half: a `settle_transport` that treated a pause as a play would
/// call `start`, and the position would be back at zero; one that treated the resume as a start would take the next step. The
/// extra samples are what tell a restarted clock from a merely-short block.
#[test]
fn a_pause_through_the_seam_keeps_the_bar_and_a_resume_carries_on() {
    use acid_app::device::Transport;
    use acid_core::timing;

    let s = SharedState::new();
    s.tempo_bpm.set(130.0);
    s.set_pattern(std::sync::Arc::new(
        acid_core::pattern::Pattern::from_steps(
            [acid_core::pattern::Step::note(acid_core::pitch::Pitch::A, -1); 16],
        ),
    ));
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 4_096);

    // Play, and get halfway into a step.
    s.set_transport(Transport::Playing);
    let half =
        (timing::step_duration_samples(0, 130.0, 48_000.0, 0.0, Grid::Sixteenth.steps_per_bar())
            / 2.0)
            .round() as usize;
    let mut block = vec![0.0; half];
    r.render_into(&mut block);
    let held = step(&s);

    // Pause: silent, and the step stays where it was.
    s.set_transport(Transport::Paused);
    let mut quiet = vec![1.0; 4_096];
    r.render_into(&mut quiet);
    assert_eq!(step(&s), held, "a pause keeps the bar");
    assert_eq!(peak(&quiet[2_048..]), 0.0, "and is silent");

    // Resume: still the same step, and a whole step later it has moved on.
    s.set_transport(Transport::Playing);
    let mut again = vec![0.0; half + 64];
    r.render_into(&mut again);
    assert_eq!(
        step(&s),
        held,
        "a resume carries on from the step the pause kept"
    );
    let mut rest = vec![0.0; half * 2];
    r.render_into(&mut rest);
    assert_ne!(step(&s), held, "and then the bar goes on");
}

/// The panel draws its playhead on the step that *sounds*, so it needs the direction the line is **playing**, not the one the
/// player asked for. `reversed` flips the moment `REVERSE` is pressed and a running sequencer takes it at the bar line, so a
/// marker reading the request would jump a bar ahead of the audio — the same class of bug as one that ignores the direction.
///
/// Both machines, because the answer is the *machine's*: `Machine::is_reverse` has an arm per kind, and a face on the drums has
/// as much need of it as one on the 303.
#[test]
fn the_published_direction_waits_for_the_bar_line() {
    use acid_app::device::{DeviceKind, Transport};
    use acid_core::pattern::Grid;
    use acid_core::timing;

    for kind in [DeviceKind::Acid, DeviceKind::Drums] {
        let s = SharedState::for_kind(kind);
        s.tempo_bpm.set(120.0);
        let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 4_096);

        // Under way, so the request lands mid-bar and the sequencer defers it.
        s.set_transport(Transport::Playing);
        let mut block = vec![0.0; 2_048];
        r.render_into(&mut block);
        s.set_reversed(true);
        r.render_into(&mut block);
        assert!(
            s.is_reversed(),
            "{kind:?}: the cell says what was asked for"
        );
        assert!(
            !s.is_reverse_active(),
            "{kind:?}: and the line is still running forward"
        );

        // One bar and a step, so the wrap is behind us: the next bar begins in the new direction.
        let step =
            timing::step_duration_samples(0, 120.0, 48_000.0, 0.0, Grid::Sixteenth.steps_per_bar())
                as usize;
        let mut bar_and_a_bit = vec![0.0; step * (Grid::Sixteenth.steps_per_bar() + 1)];
        r.render_into(&mut bar_and_a_bit);
        assert!(
            s.is_reverse_active(),
            "{kind:?}: the bar line takes it, and only then may the marker turn"
        );
        assert!(
            s.is_reversed(),
            "{kind:?}: the request is unchanged by the bar it waited for"
        );
    }
}

#[test]
fn a_poly_sampler_gets_its_patch_plays_a_chord_and_reports_its_mix_state() {
    use acid_app::device::{DeviceKind, Rack, Transport};
    use acid_app::persist::SavedState;
    use acid_app::sampler_patches;
    use acid_core::lfo::{Dest, Setting, Shape};
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::Pitch;

    let s = SharedState::for_kind(DeviceKind::PolySampler);
    assert!(
        sampler_patches::fill_if_silent(&s, 48_000.0, std::path::Path::new(""), &mut Vec::new()),
        "the app's own path gives a poly sampler its patch"
    );
    assert!(s.patch().is_some());

    let mut pattern = Pattern::empty();
    for (pitch, octave) in [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3)] {
        pattern
            .add_note(Note::new(pitch, octave, 127, false, 0, 4))
            .expect("room in the note table");
    }
    s.set_pattern(std::sync::Arc::new(pattern));
    s.set_transport(Transport::Playing);
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
    let mut buf = vec![0.0f32; 4_096];
    r.render_into(&mut buf);
    assert!(peak(&buf) > 0.001, "the poly sampler plays the chord");
    assert!(!r.is_quiet(), "a sounding chord is not quiet");
    assert_eq!(r.pan(), 0.0, "a pan LFO is the only thing that moves pan");

    s.set_lfo(
        0,
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Pan,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
    );
    let mut sweep = vec![0.0f32; 24_000];
    r.render_into(&mut sweep);
    assert!(
        r.pan().abs() > 1e-4,
        "a routed pan LFO is read from the poly sampler"
    );

    // Keyboard notes reach a poly sampler through the same `follow_keys` path.
    let keyboard = SharedState::for_kind(DeviceKind::PolySampler);
    assert!(sampler_patches::fill_if_silent(
        &keyboard,
        48_000.0,
        std::path::Path::new(""),
        &mut Vec::new()
    ));
    keyboard.notes.press(60);
    keyboard.notes.press(64);
    let mut keys = AudioRenderer::new(48_000.0, 1, keyboard, 2_048);
    let mut keys_buf = vec![0.0f32; 24_000];
    keys.render_into(&mut keys_buf);
    assert!(
        peak(&keys_buf) > 0.001,
        "keyboard notes reach the poly sampler through follow_keys"
    );

    // A rate change re-resolves the patch the poly sampler is playing.
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::PolySampler).expect("room");
    let state = std::sync::Arc::clone(&rack.devices()[index].state);
    assert!(sampler_patches::fill_if_silent(
        &state,
        48_000.0,
        std::path::Path::new(""),
        &mut Vec::new()
    ));
    assert!(
        sampler_patches::republish_samplers(&rack, 44_100.0, std::path::Path::new("")) >= 1,
        "a rate change reloads the poly sampler's patch"
    );
}

#[test]
fn midi_effects_see_live_edges_and_pattern_events_and_are_block_size_independent() {
    use acid_app::device::Transport;
    use acid_app::effects::EffectKind;
    use acid_core::analysis::rms;
    use acid_core::delay::{Division, position_of};
    use acid_core::pattern::{Pattern, Step};
    use acid_core::pitch::Pitch;
    use std::sync::Arc;

    fn one_step() -> Arc<Pattern> {
        let mut steps = [Step::rest(); 16];
        steps[0] = Step::note(Pitch::A, 1);
        Arc::new(Pattern::from_steps(steps))
    }

    fn delayed() -> Arc<SharedState> {
        let s = SharedState::new();
        s.tempo_bpm.set(120.0);
        s.set_pattern(one_step());
        s.slots[0].set_kind(EffectKind::MidiDelay);
        s.slots[0].set_on(true);
        s.slots[0].set_knob(0, position_of(Division::Sixteenth, &Division::ALL));
        s.slots[0].set_knob(1, 0.8);
        s.slots[0].set_knob(2, 0.5);
        s
    }

    fn render(s: Arc<SharedState>, chunk: usize) -> Vec<f32> {
        s.set_transport(Transport::Playing);
        let mut r = AudioRenderer::new(48_000.0, 1, s, 2_048);
        let mut out = Vec::with_capacity(14_400);
        let mut left = 14_400usize;
        while left > 0 {
            let n = left.min(chunk);
            let mut buf = vec![0.0f32; n];
            r.render_into(&mut buf);
            out.extend_from_slice(&buf);
            left -= n;
        }
        out
    }

    let baseline = render(
        {
            let s = SharedState::new();
            s.tempo_bpm.set(120.0);
            s.set_pattern(one_step());
            s
        },
        2_048,
    );
    let audio_kind = render(
        {
            let s = SharedState::new();
            s.tempo_bpm.set(120.0);
            s.set_pattern(one_step());
            s.slots[0].set_kind(EffectKind::Reverb);
            s.slots[0].set_on(true);
            s
        },
        2_048,
    );
    assert_eq!(
        baseline, audio_kind,
        "an audio slot leaves the note path bit-identical"
    );

    let wet = render(delayed(), 2_048);
    assert!(
        rms(&wet[7_000..8_500]) > 0.002,
        "the pattern step echoed through the track slot: {}",
        rms(&wet[7_000..8_500])
    );
    assert!(
        rms(&baseline[7_000..8_500]) < 1e-4,
        "the dry track is silent there: {}",
        rms(&baseline[7_000..8_500])
    );

    // A live key is an edge into the same chain, and its echo survives the release.
    let live = delayed();
    live.set_transport(Transport::Stopped);
    live.notes.press_with_velocity(33, 127);
    let mut r = AudioRenderer::new(48_000.0, 1, live.clone(), 2_048);
    let mut out = vec![0.0f32; 100];
    r.render_into(&mut out);
    let mut tail = vec![0.0f32; 12_000];
    live.notes.release_all();
    r.render_into(&mut tail);
    let total = out.iter().chain(tail.iter()).copied().collect::<Vec<_>>();
    assert!(
        rms(&total[7_000..8_500]) > 0.002,
        "the live key echoed: {}",
        rms(&total[7_000..8_500])
    );

    // Block size does not move the echo or any sample.
    let one = render(delayed(), 14_400);
    let small = render(delayed(), 17);
    let block = render(delayed(), 64);
    for (label, other) in [("17", small), ("64", block)] {
        let diff = one
            .iter()
            .zip(&other)
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(
            diff < 1e-5,
            "chunk {label} differed from one block by {diff}"
        );
    }
}

#[test]
fn bypassing_a_midi_slot_keeps_a_held_key_sounding_on_the_dry_path() {
    use acid_app::device::Transport;
    use acid_app::effects::EffectKind;

    let s = SharedState::new();
    s.tempo_bpm.set(120.0);
    s.slots[0].set_kind(EffectKind::MidiDelay);
    s.slots[0].set_on(true);
    s.set_transport(Transport::Playing);
    s.notes.press_with_velocity(57, 127);
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
    let mut before = vec![0.0f32; 1_024];
    r.render_into(&mut before);
    assert!(
        peak(&before[128..]) > 0.01,
        "the held key sounds through the MIDI slot"
    );

    s.slots[0].set_on(false);
    s.slots[0].set_on(false);
    let mut after = vec![0.0f32; 4_096];
    r.render_into(&mut after);
    assert!(
        peak(&after[1_500..3_000]) > 0.01,
        "bypass leaves the held key sounding on the dry path: {}",
        peak(&after[1_500..3_000])
    );
}

#[test]
fn resuming_after_pause_reseeds_a_held_key_into_the_arp() {
    use acid_app::device::Transport;
    use acid_app::effects::EffectKind;
    use acid_core::delay::{Division, position_of};

    let s = SharedState::new();
    s.tempo_bpm.set(120.0);
    s.slots[0].set_kind(EffectKind::Arpeggiator);
    s.slots[0].set_on(true);
    s.slots[0].set_knob(0, position_of(Division::Sixteenth, &Division::ALL));
    s.set_transport(Transport::Playing);
    s.notes.press_with_velocity(57, 127);
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
    let mut running = vec![0.0f32; 1_024];
    r.render_into(&mut running);
    assert!(peak(&running[64..]) > 0.01, "the live key seeded the arp");

    s.set_transport(Transport::Paused);
    let mut paused = vec![0.0f32; 4_096];
    r.render_into(&mut paused);
    assert!(
        peak(&paused[2_000..]) < 0.001,
        "paused arp is silent: {}",
        peak(&paused[2_000..])
    );

    s.set_transport(Transport::Playing);
    let mut resumed = vec![0.0f32; 1_024];
    r.render_into(&mut resumed);
    assert!(
        peak(&resumed[64..]) > 0.01,
        "resume re-seeds the still-held key into a fresh arp phase: {}",
        peak(&resumed[64..])
    );
}

/// Every machine's clock follows the rack's tempo and swing, not the launch clock's 130 BPM straight grid.
///
/// The roll machines (`Sampler`, `PolySampler`, `Fm`) own the same `Sequencer` as the 303 and drums, but if the
/// renderer does not push the parameters into them they stay at `Clock::new`'s defaults and drift from the step
/// machines after the downbeat even when every note is written on the grid.
#[test]
fn every_machine_uses_the_rack_tempo_and_swing() {
    use acid_app::device::{DeviceKind, Transport};
    use acid_app::fm_banks::FmVoice;
    use acid_app::fm_patches;
    use acid_core::drums::{Drum, default_kit};
    use acid_core::pattern::{Note, PATTERN_SLOTS, Pattern, Step};
    use acid_core::pitch::Pitch;
    use acid_core::sampler::{Patch, Region, Tone, Zone};
    use acid_core::timing::samples_per_step;
    use std::sync::Arc;

    const RATE: f32 = 48_000.0;

    fn synthetic_patch() -> Arc<Patch> {
        let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
        Arc::new(Patch {
            name: "TEST".into(),
            zones: vec![Zone {
                sample,
                root_hz: 440.0,
                key_low: 0,
                key_high: 127,
                level: 1.0,
                region: Region::whole(2_400),
            }],
            launch: Tone::LAUNCH,
        })
    }

    fn state_for(kind: DeviceKind, at: usize) -> Arc<SharedState> {
        let s = SharedState::for_kind(kind);
        match kind {
            DeviceKind::Acid => {
                let mut steps = [Step::rest(); PATTERN_SLOTS];
                steps[at] = Step::note(Pitch::A, -1);
                s.set_pattern(Arc::new(Pattern::from_steps(steps)));
            }
            DeviceKind::Sampler => {
                let mut steps = [Step::rest(); PATTERN_SLOTS];
                steps[at] = Step::note(Pitch::A, -1);
                s.set_pattern(Arc::new(Pattern::from_steps(steps)));
                s.adopt_patch(synthetic_patch());
            }
            DeviceKind::Drums => {
                let mut kit = default_kit();
                kit.name = "TEST".into();
                let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
                for drum in Drum::ALL {
                    let voice = &mut kit.voices[drum.index()];
                    voice.sample = Arc::clone(&sample);
                    voice.attack_ms = 0.0;
                    voice.decay_ms = 100.0;
                    voice.sustain = 1.0;
                    voice.release_ms = 1.0;
                    voice.cutoff = 1.0;
                }
                s.adopt_kit(kit);
                let mut steps = [Step::rest(); PATTERN_SLOTS];
                steps[at].hit(Drum::Kick, false);
                s.set_pattern(Arc::new(Pattern::from_steps(steps)));
            }
            DeviceKind::PolySampler => {
                s.adopt_patch(synthetic_patch());
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, at as u8, 1))
                    .expect("room for the test note");
                s.set_pattern(Arc::new(pattern));
            }
            DeviceKind::Fm => {
                s.set_fm_patch(
                    fm_patches::takka_first(),
                    FmVoice::takka(fm_patches::takka_first_name()),
                );
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, at as u8, 1))
                    .expect("room for the test note");
                s.set_pattern(Arc::new(pattern));
            }
            DeviceKind::Junior | DeviceKind::Texzy | DeviceKind::Ceazy => {
                // A Junior, TEXZY or CEAZY state is seeded with its init voice by `for_kind`, so only the roll note is
                // owed.
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, at as u8, 1))
                    .expect("room for the test note");
                s.set_pattern(Arc::new(pattern));
            }
            DeviceKind::Corgy => {
                assert!(
                    acid_app::corgy_samples::fill_bank(&s, RATE),
                    "the CORGY sample bank fills at the test rate"
                );
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, at as u8, 1))
                    .expect("room for the test note");
                s.set_pattern(Arc::new(pattern));
            }
            DeviceKind::RePlayer => {
                let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
                s.set_replayer_sound("TEST".into(), sample, 2_400.0 / RATE);
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, at as u8, 1))
                    .expect("room for the test note");
                s.set_pattern(Arc::new(pattern));
            }
            // The CHOPPER's clock is the same `Sequencer`; it has no break until its state half lands, so its
            // onset is not measured here.
            DeviceKind::Chopper => {
                s.set_pattern(Arc::new(Pattern::empty_in(Grid::Sixteenth)));
            }
        }
        s
    }

    fn onset_at(kind: DeviceKind, at: usize, bpm: f32, swing: f32, expected: usize) -> usize {
        let s = state_for(kind, at);
        s.tempo_bpm.set(bpm);
        s.swing.set(swing);
        s.set_transport(Transport::Playing);
        let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&s), 2_048);
        let mut buf = vec![0.0f32; expected + 160];
        renderer.render_into(&mut buf);
        assert!(
            buf[..expected].iter().all(|sample| *sample == 0.0),
            "{kind:?}: the rest before the event must be exact silence"
        );
        buf[expected..]
            .iter()
            .position(|sample| sample.abs() > 1e-5)
            .map_or_else(
                || panic!("{kind:?}: no sound at or after sample {expected}"),
                |offset| expected + offset,
            )
    }

    for kind in DeviceKind::ALL
        .into_iter()
        .filter(|kind| !matches!(kind, DeviceKind::Chopper))
    {
        // 100 BPM: a 16th is 7,200 samples, so step 4 is at 28,800. The launch clock's 130 BPM would put it near 22,154.
        let steps = Grid::Sixteenth.steps_per_bar();
        let tempo_at = (4.0 * samples_per_step(100.0, RATE, steps)) as usize;
        assert_eq!(tempo_at, 28_800);
        let onset = onset_at(kind, 4, 100.0, 0.0, tempo_at);
        assert!(
            onset < tempo_at + 128,
            "{kind:?}: step 4 landed at sample {onset}, not near {tempo_at}"
        );

        // With full swing, step 0 is 1.5 times its straight 7,200 samples, so step 1 begins at 10,800, not 7,200.
        let swung_at = (1.5 * samples_per_step(100.0, RATE, steps)) as usize;
        assert_eq!(swung_at, 10_800);
        let onset = onset_at(kind, 1, 100.0, 1.0, swung_at);
        assert!(
            onset < swung_at + 128,
            "{kind:?}: swung step 1 landed at sample {onset}, not near {swung_at}"
        );
    }
}

/// The MIDI-effect bridge inside each roll machine is retuned by the same tempo push, so a timed effect schedules its
/// echoes at the rack's tempo rather than the launch clock's.
#[test]
fn roll_machine_midi_delay_uses_the_rack_tempo() {
    use acid_app::device::{DeviceKind, Transport};
    use acid_app::effects::EffectKind;
    use acid_app::fm_banks::FmVoice;
    use acid_app::fm_patches;
    use acid_core::delay::{Division, position_of};
    use acid_core::pattern::{Note, PATTERN_SLOTS, Pattern, Step};
    use acid_core::pitch::Pitch;
    use acid_core::sampler::{Patch, Region, Tone, Zone};
    use std::sync::Arc;

    const RATE: f32 = 48_000.0;

    fn state_for(kind: DeviceKind) -> Arc<SharedState> {
        let s = SharedState::for_kind(kind);
        let pattern = match kind {
            DeviceKind::Sampler => {
                let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
                s.adopt_patch(Arc::new(Patch {
                    name: "TEST".into(),
                    zones: vec![Zone {
                        sample,
                        root_hz: 440.0,
                        key_low: 0,
                        key_high: 127,
                        level: 1.0,
                        region: Region::whole(2_400),
                    }],
                    launch: Tone::LAUNCH,
                }));
                let mut steps = [Step::rest(); PATTERN_SLOTS];
                steps[0] = Step::note(Pitch::A, -1);
                Arc::new(Pattern::from_steps(steps))
            }
            DeviceKind::PolySampler => {
                let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
                s.adopt_patch(Arc::new(Patch {
                    name: "TEST".into(),
                    zones: vec![Zone {
                        sample,
                        root_hz: 440.0,
                        key_low: 0,
                        key_high: 127,
                        level: 1.0,
                        region: Region::whole(2_400),
                    }],
                    launch: Tone::LAUNCH,
                }));
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::Fm => {
                s.set_fm_patch(
                    fm_patches::takka_first(),
                    FmVoice::takka(fm_patches::takka_first_name()),
                );
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::Junior | DeviceKind::Texzy | DeviceKind::Ceazy => {
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::Corgy => {
                assert!(acid_app::corgy_samples::fill_bank(&s, RATE));
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::RePlayer => {
                let sample: Arc<[f32]> = Arc::from(vec![1.0f32; 2_400]);
                s.set_replayer_sound("TEST".into(), sample, 2_400.0 / RATE);
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::Chopper => {
                // A slice trigger note; the break itself waits for the chopper half of the state.
                let mut pattern = Pattern::empty();
                pattern
                    .add_note(Note::new(Pitch::A, 0, 127, false, 0, 1))
                    .expect("room for the test note");
                Arc::new(pattern)
            }
            DeviceKind::Acid | DeviceKind::Drums => {
                unreachable!("only roll machines run this test")
            }
        };
        s.set_pattern(pattern);
        s
    }
    // The CHOPPER's notes are slice triggers with no MIDI-effect transform, and it has no break yet: it stays out
    // of the timed MIDI-delay check until its state half lands.
    for kind in DeviceKind::ALL
        .into_iter()
        .filter(|kind| kind.has_roll() && kind.accepts_midi_fx())
    {
        let s = state_for(kind);
        s.tempo_bpm.set(100.0);
        s.slots[0].set_kind(EffectKind::MidiDelay);
        s.slots[0].set_on(true);
        s.slots[0].set_knob(0, position_of(Division::Quarter, &Division::ALL));
        s.slots[0].set_knob(1, 0.8);
        s.slots[0].set_knob(2, 0.5);
        s.set_transport(Transport::Playing);
        let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&s), 2_048);
        let mut buf = vec![0.0f32; 32_000];
        renderer.render_into(&mut buf);

        // At 100 BPM a quarter note is 28,800 samples. The launch clock's 130 BPM would put the echo near 22,154.
        assert!(
            buf[23_000..28_800].iter().all(|sample| sample.abs() < 1e-4),
            "{kind:?}: the echo arrived before the quarter-note delay"
        );
        let onset = (28_800..buf.len())
            .find(|&index| buf[index].abs() > 1e-4)
            .unwrap_or_else(|| panic!("{kind:?}: no echo at the quarter-note delay"));
        assert!(
            onset < 28_800 + 256,
            "{kind:?}: the echo landed at sample {onset}, not near 28,800"
        );
    }
}

#[test]
fn shared_state_initialises_and_renderer_carries_the_amp_env() {
    use acid_app::device::DeviceKind;
    use acid_core::adsr::AmpEnvSettings;
    use acid_core::param;
    use std::sync::Arc;

    for kind in [
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::RePlayer,
    ] {
        let s = SharedState::for_kind(kind);
        let launch = if matches!(
            kind,
            DeviceKind::Sampler | DeviceKind::PolySampler | DeviceKind::RePlayer
        ) {
            AmpEnvSettings::sampler_launch()
        } else {
            AmpEnvSettings::fm_launch()
        };
        assert_eq!(s.amp_env(), launch, "{kind:?} launch");
        assert_eq!(s.snapshot().amp_env, launch, "{kind:?} snapshot");
    }

    let render = |kind: DeviceKind, env: AmpEnvSettings| {
        let s = SharedState::for_kind(kind);
        match kind {
            DeviceKind::Sampler | DeviceKind::PolySampler => {
                assert!(
                    acid_app::sampler_patches::fill_if_silent(
                        &s,
                        48_000.0,
                        std::path::Path::new(""),
                        &mut Vec::new(),
                    ),
                    "the sampler has a patch"
                );
            }
            DeviceKind::Fm => {
                assert!(acid_app::fm_banks::fill_if_silent_with(&s, &[]));
            }
            DeviceKind::RePlayer => {
                let sample: Arc<[f32]> = Arc::from(vec![0.5f32; 24_000]);
                s.set_replayer_sound("TEST".into(), sample, 0.5);
            }
            // A Junior, TEXZY or CEAZY state is seeded with its init voice, so there is nothing to fill before a note can
            // sound.
            DeviceKind::Junior | DeviceKind::Texzy | DeviceKind::Ceazy => {}
            DeviceKind::Acid | DeviceKind::Drums | DeviceKind::Corgy | DeviceKind::Chopper => {
                unreachable!()
            }
        }
        s.set_amp_env(env);
        s.notes.press(60);
        let mut renderer = AudioRenderer::new(48_000.0, 1, Arc::clone(&s), 2_048);
        let mut out = vec![0.0f32; 4_096];
        renderer.render_into(&mut out);
        out
    };
    let active = AmpEnvSettings {
        attack: param::amp_env_position_ms(80.0),
        decay: 0.0,
        sustain: 0.4,
        release: param::amp_env_position_ms(50.0),
    };
    for kind in [
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::RePlayer,
    ] {
        let launch = if matches!(
            kind,
            DeviceKind::Sampler | DeviceKind::PolySampler | DeviceKind::RePlayer
        ) {
            AmpEnvSettings::sampler_launch()
        } else {
            AmpEnvSettings::fm_launch()
        };
        let plain = render(kind, launch);
        let shaped = render(kind, active);
        assert_ne!(
            plain, shaped,
            "{kind:?}: the renderer should carry the amp envelope to the machine"
        );
    }
}

/// A two-half marker sample: the first half is `+0.25`, the second `-0.25`. A start offset, a pitch ratio or a restart
/// shows as the sign of the output, so a renderer test can see which part of the file a note is reading.
fn replayer_marker(rate: f32) -> std::sync::Arc<[f32]> {
    let half = (rate * 1.0) as usize;
    let mut samples = vec![0.25f32; half];
    samples.extend(std::iter::repeat_n(-0.25f32, half));
    std::sync::Arc::from(samples)
}

fn replayer_state(
    start: f32,
    repitch: bool,
    restart: bool,
    transpose: i32,
) -> std::sync::Arc<SharedState> {
    use acid_app::device::DeviceKind;

    let rate = 48_000.0;
    let s = SharedState::for_kind(DeviceKind::RePlayer);
    let sample = replayer_marker(rate);
    let duration = sample.len() as f32 / rate;
    s.set_replayer_sound("marker".to_string(), sample, duration);
    s.set_replayer_start(start);
    s.set_replayer_repitch(repitch);
    s.set_replayer_restart(restart);
    s.transpose
        .store(transpose, std::sync::atomic::Ordering::Relaxed);
    s
}

fn mean_tail(samples: &[f32], count: usize) -> f32 {
    let tail = &samples[samples.len() - count..];
    tail.iter().sum::<f32>() / tail.len() as f32
}

#[test]
fn a_replayer_machine_renders_a_loaded_sample_and_follows_controls() {
    use acid_app::device::Transport;

    // Start 0 reads the positive half, start 1.0 s reads the negative half from the first sample on.
    for (start, positive) in [(0.0f32, true), (1.0, false)] {
        let s = replayer_state(start, true, true, 0);
        s.notes.press(48);
        let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
        let mut out = vec![0.0f32; 4_096];
        r.render_into(&mut out);
        assert!(
            out.iter().all(|sample| sample.is_finite()),
            "finite at start {start}"
        );
        assert!(
            peak(&out) > 0.01,
            "the loaded sample sounds at start {start}"
        );
        assert!(!r.is_quiet(), "a sounding RE-PLAYER is not quiet");
        let first = out
            .iter()
            .copied()
            .find(|sample| sample.abs() > 1e-6)
            .unwrap();
        if positive {
            assert!(first > 0.0, "start 0 reads the + half first, got {first}");
        } else {
            assert!(first < 0.0, "start 1.0 reads the - half first, got {first}");
        }
        assert_eq!(r.pan(), 0.0);
    }

    // The keyboard follows keys on the shared path; an empty pattern with the transport playing stays silent otherwise.
    let s = replayer_state(0.0, true, true, 0);
    s.set_transport(Transport::Playing);
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
    let mut empty = vec![0.0f32; 4_096];
    r.render_into(&mut empty);
    assert!(
        empty.iter().all(|sample| *sample == 0.0),
        "an empty roll is silent"
    );

    // REPITCH on: middle C plays native (60 is an octave up), so the half boundary arrives at 0.5 s = 24 000 samples.
    let repitched = replayer_state(0.0, true, true, 0);
    repitched.notes.press(60);
    let mut r = AudioRenderer::new(48_000.0, 1, repitched, 2_048);
    let mut on = vec![0.0f32; 30_000];
    r.render_into(&mut on);
    assert!(mean_tail(&on, 1_000) < 0.0, "REPITCH on doubles the speed");

    // REPITCH off: the same key reads the file at native speed and stays in the positive half.
    let plain = replayer_state(0.0, false, true, 0);
    plain.notes.press(60);
    let mut r = AudioRenderer::new(48_000.0, 1, plain, 2_048);
    let mut off = vec![0.0f32; 30_000];
    r.render_into(&mut off);
    assert!(
        mean_tail(&off, 1_000) > 0.0,
        "REPITCH off stays at native speed"
    );

    // Transpose is heard at once: +12 doubles the speed even with REPITCH off.
    let transposed = replayer_state(0.0, false, true, 12);
    transposed.notes.press(48);
    let mut r = AudioRenderer::new(48_000.0, 1, transposed, 2_048);
    let mut transposed_out = vec![0.0f32; 30_000];
    r.render_into(&mut transposed_out);
    assert!(
        mean_tail(&transposed_out, 1_000) < 0.0,
        "TRANS +12 doubles the playback rate"
    );

    // RESTART on vs off on a second key while the first is still held: restart rewinds to +, continue stays in -.
    let render_second_note = |restart: bool| {
        let s = replayer_state(0.0, true, restart, 0);
        s.notes.press(48);
        let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
        let mut first = vec![0.0f32; 52_800]; // 1.1 s: the sample is in its negative half
        r.render_into(&mut first);
        assert!(
            mean_tail(&first, 1_000) < 0.0,
            "the note reached the negative half"
        );
        s.notes.press(50);
        let mut second = vec![0.0f32; 4_096];
        r.render_into(&mut second);
        mean_tail(&second, 1_000)
    };
    let restarted = render_second_note(true);
    let continued = render_second_note(false);
    assert!(
        restarted > 0.0,
        "RESTART on rewinds the new note to START (+), got {restarted}"
    );
    assert!(
        continued < 0.0,
        "RESTART off keeps the held note's position (-), got {continued}"
    );
}

#[test]
fn a_replayer_state_defaults_silent() {
    use acid_app::device::DeviceKind;
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::Pitch;

    let s = SharedState::for_kind(DeviceKind::RePlayer);
    assert!(
        s.replayer_sound().is_none(),
        "a new RE-PLAYER has no sample"
    );
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 3, 127, false, 0, 4))
        .expect("room for the note");
    s.set_pattern(std::sync::Arc::new(pattern));
    s.set_transport(acid_app::device::Transport::Playing);
    s.notes.press(48);
    let mut r = AudioRenderer::new(48_000.0, 1, s, 2_048);
    let mut out = vec![1.0f32; 4_096];
    r.render_into(&mut out);
    assert!(
        out.iter().all(|sample| *sample == 0.0),
        "no sample renders zeros"
    );
    assert!(r.is_quiet(), "a RE-PLAYER with no sample is quiet");
}

/// A CHOPPER device is built and driven like the other roll machines: its clock follows the rack's tempo, and with
/// no break loaded it renders exact silence and reports itself quiet.
#[test]
fn a_chopper_device_runs_its_clock_and_stays_silent_without_a_break() {
    use acid_app::device::{DeviceKind, Transport};
    use acid_core::pattern::Pattern;
    use acid_core::timing;

    let s = SharedState::for_kind(DeviceKind::Chopper);
    s.tempo_bpm.set(100.0);
    s.set_pattern(std::sync::Arc::new(Pattern::empty_in(Grid::Sixteenth)));
    s.set_transport(Transport::Playing);
    let mut r = AudioRenderer::new(48_000.0, 1, s.clone(), 2_048);
    let step_samples =
        timing::step_duration_samples(0, 100.0, 48_000.0, 0.0, Grid::Sixteenth.steps_per_bar())
            as usize;
    let mut half = vec![0.0f32; step_samples / 2];
    r.render_into(&mut half);
    assert!(
        half.iter().all(|sample| *sample == 0.0),
        "no break renders exact silence"
    );
    assert!(r.is_quiet(), "a CHOPPER with no break is quiet");
    assert_eq!(step(&s), 0, "still on the downbeat halfway through step 0");
    let mut next = vec![0.0f32; step_samples];
    r.render_into(&mut next);
    assert_eq!(step(&s), 1, "the clock advances a step at 100 BPM");
}
