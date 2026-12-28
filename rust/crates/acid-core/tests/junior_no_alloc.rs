use acid_core::junior::{Dco, JuniorChorus, JuniorMachine, default_patch};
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

#[test]
fn junior_dsp_allocates_nothing_after_construction() {
    let mut dco = Dco::new(48_000.0);
    let mut chorus = JuniorChorus::new(48_000.0);
    let mut machine = JuniorMachine::new(48_000.0, Arc::new(default_patch()));
    let mut input = vec![0.25f32; 512];
    let mut out_l = vec![0.0f32; 512];
    let mut out_r = vec![0.0f32; 512];
    let _ = dco.next_sample();
    reset();
    for _ in 0..20 {
        for sample in &mut input {
            *sample = dco.next_sample();
        }
        chorus.process(&input, &mut out_l, &mut out_r);
        machine.render(&mut input);
        machine.note_on(60, 0.9);
        machine.note_off(60);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "Junior DSP allocated {allocated} times while rendering"
    );
}
