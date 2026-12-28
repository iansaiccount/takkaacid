use acid_core::ceazy::{Ceazy, CeazyMachine, PdOscillator, VibratoLfo, default_patch};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn count() -> usize {
    COUNT.with(|count| count.get())
}

fn reset() {
    COUNT.with(|count| count.set(0));
}

#[test]
fn ceazy_dsp_allocates_nothing_after_construction() {
    let patch = Arc::new(default_patch());
    let mut osc = PdOscillator::new(48_000.0);
    let mut vibrato = VibratoLfo::new(48_000.0);
    let mut machine = CeazyMachine::new(48_000.0, Arc::clone(&patch));
    let mut wrapper = Ceazy::new(48_000.0, patch);
    let mut out_l = vec![0.0f32; 512];
    let mut out_r = vec![0.0f32; 512];
    let mut out = vec![0.0f32; 512];
    let _ = osc.next_sample();
    reset();
    for _ in 0..20 {
        for sample in &mut out_l {
            *sample = osc.next_sample() + vibrato.next();
        }
        vibrato.trigger();
        machine.render(&mut out);
        machine.render_stereo(&mut out_l, &mut out_r);
        machine.note_on(60, 0.9);
        machine.note_off(60);
        machine.set_amp_env(acid_core::adsr::AmpEnvSettings::fm_launch());
        wrapper.render(&mut out);
        wrapper.note_on(60, 0.9);
        wrapper.note_off(60);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "CEAZY DSP allocated {allocated} times while rendering"
    );
}
