use acid_core::adsr::AmpEnvSettings;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::replayer::RePlayer;
use acid_core::sampler::Tone;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static A: Counting = Counting;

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

    let before = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..20 {
        replayer.render(&mut out);
        replayer.note_on(60, 0.9);
        replayer.note_off(60);
        replayer.midi_note_on(67, 100, false);
        replayer.midi_note_off(67);
    }
    let after = ALLOCS.load(Ordering::Relaxed);
    assert_eq!(
        after,
        before,
        "RePlayer render/event path allocated {} times",
        after - before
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
    let before_fx = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..20 {
        replayer.render(&mut out);
        replayer.note_on(60, 0.9);
        replayer.note_off(60);
        replayer.midi_note_on(67, 100, false);
        replayer.midi_note_off(67);
    }
    let after_fx = ALLOCS.load(Ordering::Relaxed);
    assert_eq!(
        after_fx,
        before_fx,
        "RePlayer MIDI-effect path allocated {} times",
        after_fx - before_fx
    );
}
