//! `REPEAT RANDOM`: the live per-bar re-roll on every non-drum device.
//!
//! A live mode: at each bar wrap the UI thread re-rolls the live pattern copy and publishes it, so the audio thread reads the
//! new snapshot and song record captures the evolution on the timeline. Every `BARS`-th wrap regenerates a whole fresh pattern
//! through the device's own kind of randomiser — `randomised` on the step face, `randomised_chords` on a roll face, or the
//! CHOPPER's `randomised_slices` — and the CHOPPER drifts its `AMOUNT` on the bars in between, while every other kind plays
//! the pattern unchanged until the next regeneration. The roll runs on the UI thread, exactly like the RANDOMISE key, so the
//! audio path still allocates nothing. The stored bank pattern is never written; turning the key off stops the roll and
//! leaves the evolved pattern in place to keep or record.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::device::{Device, DeviceKind, Rack};
use crate::state::SharedState;
use crate::ui::randomise;
use acid_core::pattern::Pattern;

/// What one device's last frame left behind: the step the panel saw, whether `REPEAT RANDOM` was on, and how many bar wraps
/// have passed since its last whole-pattern regeneration.
#[derive(Default)]
struct Memory {
    last_position: usize,
    was_on: bool,
    bars_run: u32,
}

/// The UI-thread runner for `REPEAT RANDOM`: one instance lives in `main` and is pumped once a frame, after the frame's
/// pattern drains and before the record controller reads the live pattern.
#[derive(Default)]
pub struct Runner {
    devices: BTreeMap<usize, Memory>,
}

/// Which randomiser a kind regenerates with at its `BARS` cadence.
#[derive(Copy, Clone)]
enum Roll {
    /// The CHOPPER's slice roll: `randomised_slices` on a cadence bar, `rerolled_slices` drift between.
    Slices,
    /// The step face's roll: `randomised`.
    Steps,
    /// The roll faces' chord roll: `randomised_chords`.
    Chords,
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
    /// each one instead of mistaking the re-roll for a manual edit. A single frame can wrap several devices at once.
    pub fn pump(&mut self, rack: &Rack, seed: u64) -> Pump {
        let mut pump = Pump::default();
        for device in rack.devices() {
            let action = match device.kind() {
                // Drum hits are not scale-based and the grid has no room for the controls this round.
                DeviceKind::Drums => None,
                DeviceKind::Chopper => self.pump_device(device, seed, Roll::Slices),
                DeviceKind::Acid => self.pump_device(device, seed, Roll::Steps),
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Juno
                | DeviceKind::Tx81z
                | DeviceKind::RePlayer => self.pump_device(device, seed, Roll::Chords),
            };
            match action {
                Some(Action::Publish(number, pattern)) => pump.published.push((number, pattern)),
                Some(Action::Commit(number)) => pump.commits.push(number),
                None => {}
            }
        }
        pump
    }

    /// One non-drum device's turn: the live pattern follows the key and the bar line, and the bank is only read. At every
    /// `BARS`-th bar wrap the device regenerates through its kind's full randomiser; the CHOPPER drifts on the bars between.
    /// Answers with the exact `Arc<Pattern>` it published, or a commit on untick.
    fn pump_device(&mut self, device: &Device, seed: u64, roll: Roll) -> Option<Action> {
        let state = &device.state;
        let on = state.repeat_random();
        let position = state.position.load(Ordering::Relaxed);
        let memory = self.devices.entry(device.number).or_default();
        let last_position = memory.last_position;
        let was_on = memory.was_on;
        memory.last_position = position;
        memory.was_on = on;

        if !on {
            memory.bars_run = 0;
            // Unticked: the evolved live pattern becomes the bank's, like a hand edit. A key flipped on and off
            // between two bar lines changed nothing, so it commits nothing.
            if was_on && *state.pattern() != *device.bank.current_pattern() {
                return Some(Action::Commit(device.number));
            }
            return None;
        }
        if !state.is_playing() {
            return None;
        }
        let live = state.pattern();
        let steps = live.len();
        if !bar_wrapped(position, last_position, steps) {
            return None;
        }
        let bars = state.repeat_random_bars() as u32;
        memory.bars_run += 1;
        if memory.bars_run >= bars {
            memory.bars_run = 0;
            let rolled = regenerate(*live, seed, roll, state);
            return Some(publish(state, device.number, rolled));
        }
        match roll {
            Roll::Slices => {
                let rolled = randomise::rerolled_slices(*live, seed, state.chopper_amount(), steps);
                Some(publish(state, device.number, rolled))
            }
            Roll::Steps | Roll::Chords => None,
        }
    }
}

/// Publish a rolled pattern to the device's live snapshot, answering the action the pump records.
fn publish(state: &SharedState, number: usize, rolled: Pattern) -> Action {
    let arc = Arc::new(rolled);
    state.set_pattern(Arc::clone(&arc));
    Action::Publish(number, arc)
}

/// A whole fresh pattern for a cadence bar, drawn from the device's mirrored `DENSITY` (and `SCALE` where the roll uses it).
fn regenerate(live: Pattern, seed: u64, roll: Roll, state: &SharedState) -> Pattern {
    let density = state.repeat_random_density();
    match roll {
        Roll::Slices => randomise::randomised_slices(live, seed, density, live.len()),
        Roll::Steps => randomise::randomised(live, seed, density, state.repeat_random_scale()),
        Roll::Chords => {
            randomise::randomised_chords(live, seed, density, state.repeat_random_scale())
        }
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
