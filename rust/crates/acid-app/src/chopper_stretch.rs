//! UI-thread preparation of the CHOPPER's pitch-preserving renditions.
//!
//! The audio callback never runs Signalsmith Stretch: [`render_break`] stretches the whole break to twice and half its
//! length here, on the UI thread, and the result is published as immutable `Arc` samples in
//! [`crate::state::ChopperBreak::stretch`]. [`pump`] is called once a frame by `main` where the sample rate is known,
//! and does nothing unless `STRETCH` is on, the break is non-empty and it has no renditions yet.

use std::sync::Arc;

use acid_core::stretch::stretch_offline;

use crate::device::{DeviceKind, Rack};
use crate::state::{ChopperStretch, SharedState};

/// Both stretched renditions of one break at `sample_rate`: `half` at twice its length (`playback_rate = 0.5`) and
/// `double` at half (`2.0`), both at the break's own pitch.
pub fn render_break(sample: &[f32], sample_rate: f32) -> ChopperStretch {
    let half: Arc<[f32]> = Arc::from(stretch_offline(sample, sample_rate, 0.5));
    let double: Arc<[f32]> = Arc::from(stretch_offline(sample, sample_rate, 2.0));
    ChopperStretch { half, double }
}

/// Prepare and publish the renditions for `shared`'s break when `STRETCH` is on, the break is non-empty and it has no
/// renditions yet. Answers whether renditions were published.
///
/// UI thread only: `render_break` calls into Signalsmith Stretch, which is why the audio callback only ever reads the
/// published sample buffers.
pub fn prepare(shared: &SharedState, sample_rate: f32) -> bool {
    if !shared.chopper_stretch() {
        return false;
    }
    let brk = shared.chopper_break();
    if brk.sample.is_empty() || brk.stretch.is_some() {
        return false;
    }
    let stretch = Arc::new(render_break(&brk.sample, sample_rate));
    shared.attach_chopper_stretch(&brk.sample, stretch)
}

/// Prepare the renditions of every CHOPPER in `rack` that needs them. Answers whether anything was published.
pub fn pump(rack: &Rack, sample_rate: f32) -> bool {
    let mut published = false;
    for device in rack.devices() {
        match device.kind() {
            DeviceKind::Chopper => {
                if prepare(&device.state, sample_rate) {
                    published = true;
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
