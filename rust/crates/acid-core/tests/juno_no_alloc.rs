use acid_core::juno::{Dco, JunoChorus, JunoMachine, default_patch};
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

#[test]
fn juno_dsp_allocates_nothing_after_construction() {
    let mut dco = Dco::new(48_000.0);
    let mut chorus = JunoChorus::new(48_000.0);
    let mut machine = JunoMachine::new(48_000.0, Arc::new(default_patch()));
    let mut input = vec![0.25f32; 512];
    let mut out_l = vec![0.0f32; 512];
    let mut out_r = vec![0.0f32; 512];
    let _ = dco.next_sample();
    let before = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..20 {
        for sample in &mut input {
            *sample = dco.next_sample();
        }
        chorus.process(&input, &mut out_l, &mut out_r);
        machine.render(&mut input);
        machine.note_on(60, 0.9);
        machine.note_off(60);
    }
    let after = ALLOCS.load(Ordering::Relaxed);
    assert_eq!(
        after,
        before,
        "Juno DSP allocated {} times while rendering",
        after - before
    );
}
