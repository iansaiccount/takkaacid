//! The mix bus: one stream, a machine per device, one ceiling.
//!
//! `Rig` opens a stream once and calls whatever `RenderFn` it was handed, so the mixer *is* that closure. It loads
//! [`BusState`] once per block and keeps a [`Slot`] per published device — an [`AudioRenderer`], which owns that device's
//! machine (the 303's engine, or a drum machine and its gain), plus a mute ramp. The summing happens here rather than in the
//! operating system because that is where a DAW puts its mix bus, and because the app is the only thing that can hold a
//! ceiling over the sum.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_core::limiter::Limiter;
use acid_core::param::{Smooth, master_volume};
use arc_swap::ArcSwap;

use super::renderer::AudioRenderer;
use crate::device::{BusState, MAX_DEVICES, Transport};
use crate::state::SharedState;

/// How fast a mute is a fade rather than a cut: the VOLUME knob's own ramp, so the two sound alike.
const MUTE_MS: f32 = acid_core::param::VOLUME_MS;

/// One device as the audio thread holds it.
struct Slot {
    state: Arc<SharedState>,
    /// Owns this device's machine: the 303's engine (its sequencer, its clock, its drive and its own limiter), or a drum
    /// machine, which has no engine and no limiter at all — its sixteen voices can reach the ceiling by themselves.
    renderer: AudioRenderer,
    /// The mute gain. Ramped, so muting is a fade over `MUTE_MS` and not a click.
    mute: Smooth,
    /// The fader: the machine's own `VOLUME` knob, `param::master_volume`'d and ramped. It used to live inside the machine — in
    /// `Engine` for a 303, in the renderer for a drum machine — and it is here now because the strip is where a pre-fader send
    /// has to tap the machine, and because two levels for one device is the confusion this round exists to remove.
    volume: Smooth,
    /// Whether this device is waiting to join a rack that is already playing. A waiting slot is not rendered at all, so its
    /// machine never starts, and it is released on the reference device's bar line — see [`Mixer::render_mono`].
    waiting: bool,
}

/// The pan law, and the whole of it.
///
/// A **balance** law with unity at centre: `L = 1 - p` on the right, `R = 1 + p` on the left, so a centred strip is unity in
/// both channels and an existing song sums exactly as it did when the bus was mono. A hard pan gives one channel unity and
/// the other silence. The trade, stated: a hard-panned strip carries 3 dB less total power than a centred one — that is
/// physics, not a taper — and the alternative that avoids it (constant power, −3 dB at centre) would quietly quieten every
/// song that has never touched the control.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    (
        if p > 0.0 { 1.0 - p } else { 1.0 },
        if p < 0.0 { 1.0 + p } else { 1.0 },
    )
}

/// Render one slot into `frame` and add it to the two sums under its fader, mute and pan.
///
/// Answers the peak of what it added — the dry tap, after the mute and before the pan — which is what the strip's meter
/// draws. The caller keeps the largest of a block's chunks, so a device buffer longer than `MAX_BLOCK` still meters the block.
fn render_slot(slot: &mut Slot, frame: &mut [f32], left: &mut [f32], right: &mut [f32]) -> f32 {
    // Muting publishes nothing: the device's own atomic is read here, once per block.
    let target = if slot.state.is_muted() { 0.0 } else { 1.0 };
    // Asked **before** the machine renders. A block that starts the transport is already playing by the time
    // `render_mono` returns, so the snap would never be taken on the one block it exists for.
    let quiet = slot.renderer.is_quiet();
    slot.renderer.render_mono(frame);
    let gain = master_volume(slot.state.volume.get());
    let (left_gain, right_gain) = pan_gains(slot.state.pan.get());
    // The two cases the smoother is not asked to ramp: nothing is sounding on this machine, so a fader moved on a stopped
    // 303 must reach the next hit whole; and a fader at zero is a mute, so it must be exact silence rather than an asymptote.
    let snap = quiet || gain == 0.0;
    if snap {
        slot.volume.snap(gain);
    }
    let mut peak = 0.0f32;
    for ((l, r), device) in left.iter_mut().zip(right.iter_mut()).zip(frame.iter()) {
        let level = if snap {
            slot.volume.value()
        } else {
            slot.volume.process(gain)
        };
        // The dry tap is post-fader and post-mute, and the pan is the last thing done to it.
        let dry = device * level * slot.mute.process(target);
        peak = peak.max(dry.abs());
        *l += dry * left_gain;
        *r += dry * right_gain;
    }
    peak
}

/// Every device, rendered and summed.
pub struct Mixer {
    sample_rate: f32,
    max_block: usize,
    bus: Arc<ArcSwap<BusState>>,
    slots: Vec<Slot>,
    /// One block of scratch, sized once at open, so a block never allocates.
    scratch: Vec<f32>,
    /// One peak per slot, accumulated over the block's chunks so a meter reads the block and not its last chunk. Sized
    /// `MAX_DEVICES` at open, which no rack can outgrow, so nothing here allocates per block.
    peaks: Vec<f32>,
    /// The sum's ceiling. A 303's own limiter holds its own output and a drum machine has none, so two devices can reach
    /// twice this and one drum device can reach it with sixteen voices on one step.
    master: Limiter,
    /// How many *machines* have ever been built. A steady rack builds each device once: the reconcile keeps the renderer of
    /// every device that is still in the list, which is what stops an unrelated add from restarting a transport.
    ///
    rebuilds: usize,
}

impl Mixer {
    pub fn new(sample_rate: f32, max_block: usize, bus: Arc<ArcSwap<BusState>>) -> Self {
        let max_block = max_block.max(1);
        Self {
            sample_rate,
            max_block,
            bus,
            slots: Vec::new(),
            scratch: vec![0.0; max_block],
            peaks: vec![0.0; MAX_DEVICES],
            master: Limiter::new(sample_rate),
            rebuilds: 0,
        }
    }

    /// Slots being rendered. Agrees with the published list after the first block.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    pub fn rebuilds(&self) -> usize {
        self.rebuilds
    }

    /// Render one block of the stereo bus: every device, panned and summed, under one linked ceiling.
    ///
    /// `left` and `right` are the same length and are overwritten rather than added to. The machines are mono — that is what
    /// they are — so the stereo image is made here, from the pans and (from task 6) the wet returns.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let published = self.bus.load();
        self.reconcile(&published);

        // The meters are the block's peak, not its last chunk's, so they are accumulated here and published once at the end.
        self.peaks.fill(0.0);
        let mut master_peak = 0.0f32;
        // Borrowed out of `self` so the loop can call `&mut self` methods while it reads here — the same trick
        // `AudioRenderer::render_into` uses.
        let mut scratch = std::mem::take(&mut self.scratch);
        for (lchunk, rchunk) in left
            .chunks_mut(self.max_block)
            .zip(right.chunks_mut(self.max_block))
        {
            lchunk.fill(0.0);
            rchunk.fill(0.0);
            let frame = &mut scratch[..lchunk.len()];
            // The reference device renders first. Every playing device is in step with it, so its bar line is the rack's, and
            // a device waiting to join is released on it — in this same block, on the sample the bar turned.
            if let Some((reference, rest)) = self.slots.split_first_mut() {
                let peak = render_slot(reference, frame, lchunk, rchunk);
                if let Some(held) = self.peaks.first_mut() {
                    *held = held.max(peak);
                }
                let bar = reference.renderer.bar_line();
                for (index, slot) in rest.iter_mut().enumerate() {
                    if slot.waiting {
                        match bar {
                            Some(at) => {
                                slot.renderer.start_later(0, at);
                                slot.waiting = false;
                            }
                            // No bar line in this block: it keeps waiting, and keeps making no sound.
                            None => continue,
                        }
                    }
                    let peak = render_slot(slot, frame, lchunk, rchunk);
                    if let Some(held) = self.peaks.get_mut(index + 1) {
                        *held = held.max(peak);
                    }
                    // The release may not have taken — the device's own transport can stop between the reference's render
                    // and this slot's, in this block. The renderer keeps the start in that case, so the slot goes back to
                    // waiting and joins on the next bar line rather than playing from step 0 under a rack mid-bar.
                    slot.waiting = slot.renderer.has_pending_start();
                }
                // Slot 0 is rendered unconditionally, so `waiting` and a kept start are only managed for the slots after it. A
                // removal can promote a waiting slot to 0, and its kept start would then be consumed at the head of the block
                // rather than on a bar line. Reachable only in that window; noted rather than managed, because the alternative
                // is a second copy of this loop for one slot.
            }
            // One gain for both channels, from whichever side is louder at each sample: two limiters would move the image.
            for (l, r) in lchunk.iter_mut().zip(rchunk.iter_mut()) {
                let (held_l, held_r) = self.master.process_pair(*l, *r);
                *l = held_l;
                *r = held_r;
                master_peak = master_peak.max(held_l.abs()).max(held_r.abs());
            }
        }
        self.scratch = scratch;
        // Published once per block, four relaxed stores: the panel applies the fall-off, so the ballistics cost the audio
        // thread nothing at all.
        for (slot, peak) in self.slots.iter().zip(self.peaks.iter()) {
            slot.state.peak.set(*peak);
        }
        published.global.master_peak.set(master_peak);
    }

    /// Bring the slots in line with what the rack published.
    ///
    /// The fast path — same length, same devices, same order — is what a still rack costs: two comparisons per device. A
    /// mismatch rebuilds the list, which is the one allocation on the audio path; it is named here rather than hidden, the
    /// way `renderer.rs` names its retired `Arc`. A device that was already being rendered keeps its `AudioRenderer`, so an
    /// unrelated add does not restart its transport.
    fn reconcile(&mut self, published: &BusState) {
        if published.slots.len() == self.slots.len()
            && self
                .slots
                .iter()
                .zip(published.slots.iter())
                .all(|(slot, state)| Arc::ptr_eq(&slot.state, state))
        {
            return;
        }

        let reference = published.slots.first().map(|state| Journey {
            step: state.position.load(Ordering::Relaxed),
            transport: state.transport(),
        });
        let mut kept = std::mem::take(&mut self.slots);
        let mut slots = Vec::with_capacity(published.slots.len());
        for (index, state) in published.slots.iter().enumerate() {
            let existing = kept
                .iter()
                .position(|slot| Arc::ptr_eq(&slot.state, state))
                .map(|found| kept.remove(found));
            let slot = match existing {
                Some(slot) => slot,
                None => {
                    let mut renderer =
                        AudioRenderer::new(self.sample_rate, 1, Arc::clone(state), self.max_block);
                    // A device joining a *playing* rack waits for the bar line rather than starting on the step the rack
                    // is on: started at once, its clock would be a step out of phase and its bar would not be the others'.
                    let mut waiting = false;
                    if index > 0
                        && let Some(reference) = reference
                    {
                        match reference.transport {
                            Transport::Playing => waiting = true,
                            // A paused rack has no bar line to wait for. The joiner takes the step the resume will use, so
                            // the next play starts it with everyone else rather than at zero.
                            Transport::Paused => renderer.seek(reference.step),
                            Transport::Stopped => {}
                        }
                    }
                    self.rebuilds += 1;
                    let initial = if state.is_muted() { 0.0 } else { 1.0 };
                    // The fader starts where the knob is, so a device opened with the volume down makes no sound at its first
                    // block rather than ramping down into silence for ten milliseconds. This is the gain the machine used to
                    // seed for itself.
                    let fader = Smooth::new(
                        master_volume(state.volume.get()),
                        acid_core::param::VOLUME_MS,
                        self.sample_rate,
                    );
                    Slot {
                        state: Arc::clone(state),
                        renderer,
                        mute: Smooth::new(initial, MUTE_MS, self.sample_rate),
                        volume: fader,
                        waiting,
                    }
                }
            };
            slots.push(slot);
        }
        // A slot that has become the reference is rendered whatever this says — `waiting` is read only for the slots after
        // it — but the flag would be a lie on a device that is no longer waiting for anything.
        if let Some(first) = slots.first_mut() {
            first.waiting = false;
        }
        self.slots = slots;
    }
}

/// Where the reference device is, at the moment a new slot is built.
#[derive(Copy, Clone)]
struct Journey {
    step: usize,
    transport: Transport,
}
