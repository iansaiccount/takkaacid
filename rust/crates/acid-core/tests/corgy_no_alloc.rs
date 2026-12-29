use acid_core::corgy::{Corgy, CorgyBank, CorgyMachine, default_patch};
use acid_core::sampler::{Loop, Region, Zone};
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

fn test_bank() -> Arc<CorgyBank> {
    let sample: Arc<[f32]> = (0..4_800)
        .map(|index| (std::f32::consts::TAU * index as f32 / 4_800.0).sin())
        .collect::<Vec<_>>()
        .into();
    let len = sample.len() as f32;
    let make = || Zone {
        sample: Arc::clone(&sample),
        root_hz: 261.625_56,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        region: Region {
            start: 0.0,
            end: len,
            sustain: Some(Loop {
                start: 0.0,
                end: len,
            }),
        },
    };
    Arc::new(CorgyBank::new(std::array::from_fn(|_| vec![make()])))
}

#[test]
fn corgy_dsp_allocates_nothing_after_construction() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CorgyBank>();
    assert_send_sync::<CorgyMachine>();
    assert_send_sync::<Corgy>();
    let patch = Arc::new(default_patch());
    let bank = test_bank();
    let mut machine = CorgyMachine::new(48_000.0, Arc::clone(&patch), Arc::clone(&bank));
    let mut wrapper = Corgy::new(48_000.0, patch, bank);
    let mut out_l = vec![0.0f32; 512];
    let mut out_r = vec![0.0f32; 512];
    let mut out = vec![0.0f32; 512];
    reset();
    for _ in 0..20 {
        machine.render(&mut out);
        machine.render_stereo(&mut out_l, &mut out_r);
        machine.note_on(60, 0.9);
        machine.note_off(60);
        machine.set_amp_env(acid_core::adsr::AmpEnvSettings::fm_launch());
        machine.panic();
        wrapper.render(&mut out);
        wrapper.note_on(60, 0.9);
        wrapper.note_off(60);
        let _ = wrapper.sounding();
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "CORGY DSP allocated {allocated} times while rendering"
    );
}
