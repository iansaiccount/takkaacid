use acid_core::fm::{FmMachine, FmPatch, Operator};
use acid_core::lfo::Setting;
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

fn test_patch() -> Arc<FmPatch> {
    let mut ops = [Operator::default(); 6];
    for op in &mut ops {
        op.rates = [99, 70, 50, 70];
        op.levels = [99, 70, 40, 0];
        op.output_level = 90;
        op.freq_coarse = 1;
        op.detune = 7;
    }
    Arc::new(FmPatch {
        name: "NO ALLOC".to_string(),
        operators: ops,
        pitch_rates: [99; 4],
        pitch_levels: [50; 4],
        algorithm: 0,
        feedback: 0,
        osc_key_sync: false,
        lfo_speed: 0,
        lfo_delay: 0,
        lfo_pmd: 0,
        lfo_amd: 0,
        lfo_sync: false,
        lfo_waveform: 0,
        pitch_mod_sensitivity: 0,
        transpose: 24,
    })
}

#[test]
fn fm_machine_allocates_nothing_while_rendering_and_handling_events() {
    let p = test_patch();
    let mut m = FmMachine::new(48_000.0, p.clone());
    m.set_params(Tone::LAUNCH, [Setting::default(); 2], p.algorithm);
    let mut out = vec![0.0f32; 512];
    m.note_on(60, 0.9);
    let _ = m.strike(64, 0.8, true);
    reset();
    for _ in 0..20 {
        m.render(&mut out);
        m.midi_note_on(67, 100, false);
        m.midi_note_off(67);
        m.note_off(60);
        m.note_on(60, 0.9);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "FM render/event path allocated {allocated} times"
    );
}
