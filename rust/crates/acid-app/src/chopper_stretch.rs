//! UI-thread preparation of the CHOPPER's pitch-preserving rendition.
//!
//! The audio callback never runs Signalsmith Stretch: [`render_break`] stretches the whole break here, on the UI
//! thread, and the result is published as an immutable `Arc` sample in [`crate::state::ChopperBreak::stretch`].
//! [`pump`] is called once a frame by `main` where the sample rate is known, and only refreshes the rendition when
//! `STRETCH` is on, `LIVE` is off, the break is non-empty and the tempo, `SPEED`, tuning or transpose key changed.

use std::sync::Arc;

use acid_core::chopper::{ChopperStretch, stretch_rate};
use acid_core::stretch::stretch_offline;
use acid_core::timing::clamp_bpm;

use crate::automation::{AutomationTarget, lane_value, shown_automation, tempo_from_lane};
use crate::device::{DeviceKind, Rack};
use crate::state::SharedState;

/// The pitch-preserving rendition of one break at `sample_rate` for the current controls.
///
/// `tempo_bpm`, `tuning_knob`, `transpose` and `speed` are stored with the sample so the engine can reject a stale
/// rendition; the voice reads the rendition at its tuning/transpose ratio, so tempo and `SPEED` scale duration and
/// transpose/tuning scale pitch independently.
pub fn render_break(
    sample: &[f32],
    sample_rate: f32,
    speed: u8,
    tempo_bpm: f32,
    tuning_knob: f32,
    transpose: i32,
) -> ChopperStretch {
    let rate = stretch_rate(tempo_bpm, speed, tuning_knob, transpose);
    let sample: Arc<[f32]> = Arc::from(stretch_offline(sample, sample_rate, rate));
    ChopperStretch {
        speed,
        tempo_bpm,
        tuning_knob,
        transpose,
        sample_rate,
        sample,
    }
}

/// Refresh and publish the rendition for `shared`'s break when `STRETCH` is on, `LIVE` is off and the current controls
/// need a new one. Answers whether a rendition was published.
///
/// UI thread only: `render_break` calls into Signalsmith Stretch, which is why the audio callback only ever reads the
/// published sample buffers.
pub fn prepare(shared: &SharedState, sample_rate: f32) -> bool {
    prepare_with_bpm(shared, sample_rate, clamp_bpm(shared.tempo_bpm.get()))
}

/// The same preparation at an explicit `bpm`, for a flat Tempo lane driving Song playback.
fn prepare_with_bpm(shared: &SharedState, sample_rate: f32, bpm: f32) -> bool {
    // `LIVE` runs WSOLA on the audio callback, so there is no rendition to prepare; a matching one already attached
    // stays in place and a key changed during `LIVE` is re-rendered on the next pump after switching back to `HI-Q`.
    if !shared.chopper_stretch() || shared.chopper_live() {
        return false;
    }
    let brk = shared.chopper_break();
    if brk.sample.is_empty() {
        return false;
    }
    let bpm = clamp_bpm(bpm);
    let tuning_knob = shared.tuning.get();
    let transpose = shared.transpose();
    let speed = shared.chopper_speed();
    if let Some(existing) = &brk.stretch
        && existing.matches(speed, bpm, tuning_knob, transpose, sample_rate)
    {
        return false;
    }
    let stretch = Arc::new(render_break(
        &brk.sample,
        sample_rate,
        speed,
        bpm,
        tuning_knob,
        transpose,
    ));
    shared.attach_chopper_stretch(&brk.sample, stretch)
}

/// How the playing Song's Tempo lane affects this frame's CHOPPER preparation.
#[derive(Copy, Clone, Debug, PartialEq)]
enum TempoDrive {
    /// No Tempo lane drives Song playback: the manual tempo applies.
    Manual,
    /// The lane is flat at the current playhead: prepare at this BPM.
    Flat(f32),
    /// The lane is moving: leave the attached rendition alone so a ramp does not re-render every frame.
    Moving,
}

fn tempo_drive(rack: &Rack) -> TempoDrive {
    let shown = shown_automation(rack);
    let Some(value) = shown.value_for(AutomationTarget::Tempo) else {
        return TempoDrive::Manual;
    };
    let tick = rack.song_runtime().playhead_tick().min(u64::from(u32::MAX)) as u32;
    let flat = match rack
        .arrangement()
        .rack_automation
        .iter()
        .find(|lane| lane.target == AutomationTarget::Tempo)
    {
        Some(lane) => match (
            lane_value(lane, tick),
            lane_value(lane, tick.saturating_add(1)),
        ) {
            (Some(now), Some(next)) => now == next,
            _ => true,
        },
        None => true,
    };
    if flat {
        TempoDrive::Flat(tempo_from_lane(value))
    } else {
        TempoDrive::Moving
    }
}

/// Prepare the rendition of every CHOPPER in `rack` that needs one. Answers whether anything was published.
pub fn pump(rack: &Rack, sample_rate: f32) -> bool {
    let drive = tempo_drive(rack);
    let mut published = false;
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::Chopper => {
                let prepared = match drive {
                    TempoDrive::Manual => prepare(&device.state, sample_rate),
                    TempoDrive::Flat(bpm) => prepare_with_bpm(&device.state, sample_rate, bpm),
                    TempoDrive::Moving => false,
                };
                if prepared {
                    published = true;
                }
            }
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer => {}
        }
    }
    published
}
