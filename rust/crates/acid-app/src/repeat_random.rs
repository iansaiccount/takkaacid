//! `REPEAT RANDOM`: the CHOPPER's live per-bar re-roll.
//!
//! A live mode: at each bar wrap the UI thread re-rolls the slice triggers of the live pattern copy and publishes it, so
//! the audio thread reads the new snapshot and song record captures the evolution on the timeline. The re-roll runs on
//! the UI thread, exactly like the RANDOMISE key, so the audio path still allocates nothing. The stored bank pattern is
//! the source of truth and is never written; turning the key off re-publishes it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::device::{Device, DeviceKind, Rack};
use crate::ui::randomise;
use acid_core::pattern::Pattern;

/// What one device's last frame left behind: the step the panel saw, and whether `REPEAT RANDOM` was on.
#[derive(Default)]
struct Memory {
    last_position: usize,
    was_on: bool,
}

/// The UI-thread runner for `REPEAT RANDOM`: one instance lives in `main` and is pumped once a frame, after the frame's
/// pattern drains and before the record controller reads the live pattern.
#[derive(Default)]
pub struct Runner {
    devices: BTreeMap<usize, Memory>,
}

impl Runner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Once a frame on the UI thread. `seed` is this frame's roll seed, so a caller can replay a roll in a test.
    /// Lists every live pattern published this frame with the device it belongs to, so the record controller can adopt
    /// each one instead of mistaking the re-roll for a manual edit. A single frame can wrap several CHOPPERs at once.
    pub fn pump(&mut self, rack: &Rack, seed: u64) -> Vec<(usize, Arc<Pattern>)> {
        let mut published = Vec::new();
        for device in rack.devices() {
            match device.kind() {
                DeviceKind::Chopper => {
                    if let Some(published_device) = self.pump_chopper(device, seed) {
                        published.push(published_device);
                    }
                }
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Juno
                | DeviceKind::Tx81z
                | DeviceKind::RePlayer => {}
            }
        }
        published
    }

    /// One CHOPPER's turn: the live pattern follows the key and the bar line, and the bank is only read. Answers with
    /// the device number and the exact `Arc<Pattern>` it published, if it published one.
    fn pump_chopper(&mut self, device: &Device, seed: u64) -> Option<(usize, Arc<Pattern>)> {
        let state = &device.state;
        let on = state.chopper_repeat_random();
        let position = state.position.load(Ordering::Relaxed);
        let memory = self.devices.entry(device.number).or_default();
        let last_position = memory.last_position;
        let was_on = memory.was_on;
        memory.last_position = position;
        memory.was_on = on;

        if was_on && !on {
            // The key turned off: the stored pattern is the source of truth again. Nothing is published when the live
            // pattern is still the bank's, so a key flipped on and off between two bar lines costs nothing.
            let bank = *device.bank.current_pattern();
            if *state.pattern() != bank {
                let arc = Arc::new(bank);
                state.set_pattern(Arc::clone(&arc));
                return Some((device.number, arc));
            }
            return None;
        }
        if !on || !state.is_playing() {
            return None;
        }
        let live = state.pattern();
        let steps = live.len();
        if !bar_wrapped(position, last_position, steps) {
            return None;
        }
        let rolled = randomise::rerolled_slices(
            *live,
            seed,
            state.chopper_amount(),
            // One slice per grid step: `steps_per_bar()` slices, which is the bar's own length.
            steps,
        );
        let arc = Arc::new(rolled);
        state.set_pattern(Arc::clone(&arc));
        Some((device.number, arc))
    }
}

/// Whether the playhead has just crossed a bar line between two frames: the last step was reached, or the count went
/// backwards without passing it (a fast bar crossed between two frames). Resting on the last step rolls once, not
/// every frame, and the roll lands on the last step so the next bar's first trigger is the new pattern.
fn bar_wrapped(position: usize, last_position: usize, steps: usize) -> bool {
    let steps = steps.max(1);
    let at_last = position + 1 >= steps;
    let was_at_last = last_position + 1 >= steps;
    (at_last && !was_at_last) || (position < last_position && !was_at_last)
}
