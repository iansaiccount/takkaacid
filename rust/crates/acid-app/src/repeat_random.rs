//! `REPEAT RANDOM`: the CHOPPER's live per-bar re-roll.
//!
//! A live mode: at each bar wrap the UI thread re-rolls the slice triggers of the live pattern copy and publishes it, so
//! the audio thread reads the new snapshot and song record captures the evolution on the timeline. The re-roll runs on
//! the UI thread, exactly like the RANDOMISE key, so the audio path still allocates nothing. The stored bank pattern is
//! never written; turning the key off stops the roll and leaves the evolved pattern in place to keep or record.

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

/// What one device's turn asked for.
enum Action {
    /// Publish a rolled pattern to the live snapshot and the record controller.
    Publish(usize, Arc<Pattern>),
    /// Unticked: commit the live pattern to the bank, like a hand edit.
    Commit(usize),
}

/// What a frame's pump produced: the published patterns the record controller adopts, and the devices whose evolved
/// pattern should be committed to their bank slot.
#[derive(Default)]
pub struct Pump {
    pub published: Vec<(usize, Arc<Pattern>)>,
    pub commits: Vec<usize>,
}

impl Runner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Once a frame on the UI thread. `seed` is this frame's roll seed, so a caller can replay a roll in a test.
    /// Lists every live pattern published this frame with the device it belongs to, so the record controller can adopt
    /// each one instead of mistaking the re-roll for a manual edit. A single frame can wrap several CHOPPERs at once.
    pub fn pump(&mut self, rack: &Rack, seed: u64) -> Pump {
        let mut pump = Pump::default();
        for device in rack.devices() {
            match device.kind() {
                DeviceKind::Chopper => {
                    if let Some(action) = self.pump_chopper(device, seed) {
                        match action {
                            Action::Publish(number, pattern) => {
                                pump.published.push((number, pattern))
                            }
                            Action::Commit(number) => pump.commits.push(number),
                        }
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
        pump
    }

    /// One CHOPPER's turn: the live pattern follows the key and the bar line, and the bank is only read. Answers with
    /// the exact `Arc<Pattern>` it published, or a commit on untick.
    fn pump_chopper(&mut self, device: &Device, seed: u64) -> Option<Action> {
        let state = &device.state;
        let on = state.chopper_repeat_random();
        let position = state.position.load(Ordering::Relaxed);
        let memory = self.devices.entry(device.number).or_default();
        let last_position = memory.last_position;
        let was_on = memory.was_on;
        memory.last_position = position;
        memory.was_on = on;

        if was_on && !on {
            // Unticked: the evolved live pattern becomes the bank's, like a hand edit. A key flipped on and off
            // between two bar lines changed nothing, so it commits nothing.
            if *state.pattern() != *device.bank.current_pattern() {
                return Some(Action::Commit(device.number));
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
        Some(Action::Publish(device.number, arc))
    }
}

/// Commit a device's evolved live pattern into its bank slot, exactly as a hand edit would, so a save persists it.
/// Returns whether the bank actually changed.
pub fn commit(rack: &mut Rack, number: usize) -> bool {
    let Some(index) = rack
        .devices()
        .iter()
        .position(|device| device.number == number)
    else {
        return false;
    };
    let device = rack
        .device_mut_at(index)
        .expect("a reported number is in the rack");
    let live = *device.state.pattern();
    if live == *device.bank.current_pattern() {
        return false;
    }
    device.bank.replace(device.bank.current(), live);
    true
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
