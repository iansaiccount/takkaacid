use acid_core::adsr::AmpEnvSettings;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::replayer::RePlayer;
use acid_core::sampler::Tone;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

thread_local! {
    /// Allocations this thread made. `const`-initialised, so reaching it from inside `alloc` cannot itself allocate.
    /// The counter is per thread on purpose: the test harness's bookkeeping thread allocates a handful of times while a
    /// test runs, and a process-wide counter would measure it instead of the code under test.
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // `try_with`, not `with`: during thread teardown the slot is gone, and an allocator may not panic.
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// The allocations this thread has made since the last [`reset`].
fn count() -> usize {
    COUNT.with(|count| count.get())
}

fn reset() {
    COUNT.with(|count| count.set(0));
}

const SR: f32 = 48_000.0;

fn open_tone() -> Tone {
    Tone {
        tuning: 0.5,
        cutoff: 1.0,
        resonance: 0.0,
        env_mod: 0.0,
        decay: 1.0,
        accent: 0.0,
    }
}

fn flat() -> Setting {
    Setting {
        rate: 0.0,
        shape: Shape::Sine,
        dest: Dest::Amp,
        depth: 0.0,
        retrigger: 0,
    }
}

fn pattern_with(notes: &[Note]) -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    for note in notes {
        pattern.add_note(*note).expect("room in the note table");
    }
    Arc::new(pattern)
}

#[test]
fn replayer_allocates_nothing_while_rendering_and_handling_events() {
    let sample: Arc<[f32]> = (0..(SR as usize * 2))
        .map(|i| (core::f32::consts::TAU * 440.0 * i as f32 / SR).sin())
        .collect::<Vec<_>>()
        .into();
    let mut replayer = RePlayer::new(SR);
    replayer.set_sample(sample);
    replayer.set_params(open_tone(), [flat(), flat()], 0.0, true, true);
    replayer.set_amp_env(AmpEnvSettings::sampler_launch());
    replayer.set_bpm(150.0);
    replayer.set_pattern(pattern_with(&[Note::new(Pitch::C, 3, 127, false, 0, 4)]));
    replayer.start();
    let mut out = vec![0.0f32; 512];

    reset();
    for _ in 0..20 {
        replayer.render(&mut out);
        replayer.note_on(60, 0.9);
        replayer.note_off(60);
        replayer.midi_note_on(67, 100, false);
        replayer.midi_note_off(67);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "RePlayer render/event path allocated {allocated} times"
    );

    replayer.set_midi_fx([
        Some(midi_fx::Setting::chord(
            midi_fx::ChordType::Fifth,
            midi_fx::ChordSpread::Close,
            0.0,
            false,
        )),
        None,
    ]);
    reset();
    for _ in 0..20 {
        replayer.render(&mut out);
        replayer.note_on(60, 0.9);
        replayer.note_off(60);
        replayer.midi_note_on(67, 100, false);
        replayer.midi_note_off(67);
    }
    let allocated_fx = count();
    assert_eq!(
        allocated_fx, 0,
        "RePlayer MIDI-effect path allocated {allocated_fx} times"
    );
}
