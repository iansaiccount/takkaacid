//! The mix bus: one stream, a machine per device, one ceiling.
//!
//! `Rig` opens a stream once and calls whatever `RenderFn` it was handed, so the mixer *is* that closure. It loads
//! [`BusState`] once per block and keeps a [`Slot`] per published device — an [`AudioRenderer`], which owns that device's
//! machine (the 303's engine, or a drum machine and its gain), plus a mute ramp. The summing happens here rather than in the
//! operating system because that is where a DAW puts its mix bus, and because the app is the only thing that can hold a
//! ceiling over the sum.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_core::delay::{self, Delay};
use acid_core::eq::Eq;
use acid_core::limiter::Limiter;
use acid_core::param::{Smooth, master_volume};
use acid_core::reverb::{Reverb, SILENCE};
use arc_swap::ArcSwap;

use super::renderer::AudioRenderer;
use crate::device::{BusState, GlobalMix, MAX_DEVICES, Transport};
use crate::state::SharedState;
/// The time a delay's `TIME` knob means, in seconds: a detent of the divisions the line can hold when it is synced, a free
/// time when `FREE` is on. One function for a strip's delay and the rack's, so the two faces cannot disagree about what a
/// position means.
fn delay_seconds(knob: f32, free: bool, bpm: f32, line_seconds: f32) -> f32 {
    if free {
        acid_core::param::free_delay_seconds(knob)
    } else {
        // The detents are the divisions this line can actually hold, so a short (eco) line offers fewer and never promises
        // a `1/2` it cannot play.
        let catalogue = delay::affordable(line_seconds);
        delay::nearest(knob, catalogue).seconds(bpm)
    }
}

/// How fast a mute is a fade rather than a cut: the VOLUME knob's own ramp, so the two sound alike.
const MUTE_MS: f32 = acid_core::param::VOLUME_MS;

/// How long a removed device's reverb takes to fade its return to zero, while its tail keeps decaying.
///
/// Long enough that the removal is a ramp and not a chop, short enough that nothing hangs around behind a machine that is
/// already gone. A player who wants the room to keep ringing mutes the strip instead — the tail dies with the device because a
/// sound with nothing behind it is a ghost.
///
/// The number itself is `param::DYING_MS`, so a delay switching its own return off fades over the same fifty milliseconds and
/// the two cannot drift apart into a click. This name is kept because it says whose fade this is.
pub const REVERB_DYING_MS: f32 = acid_core::param::DYING_MS;

/// How long a delay line is, in seconds: enough for `1/2` at the slowest tempo the panel allows (3.0 s), with headroom so
/// the read pointer never touches the write pointer.
///
/// The length is not a knob. A shorter line would make a `1/2` detent silently not a `1/2`, which is the one thing the
/// division catalogue promises; the cost is memory, and this is the price of the detents being true.
pub const DELAY_SECONDS: f32 = 3.2;

/// The same line in **eco**: two seconds, about 6.8 MB across the rack instead of 11. It cannot hold `1/2` at 40 BPM —
/// nor `1/4.`, which is 2.25 s there — so the synced catalogue narrows to the five divisions it can play, and no detent
/// promises a time the line cannot give.
pub const ECO_DELAY_SECONDS: f32 = 2.0;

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
    /// This strip's reverb, and the three buffers it needs: the send it is fed from, and the two wet sides it returns. All of
    /// them are laid out with the slot, in `reconcile` — the one place that already allocates — and never per block.
    reverb: Reverb,
    /// The send amount, ramped like the fader so a knob turn does not step.
    verb: Smooth,
    send: Vec<f32>,
    wet_l: Vec<f32>,
    wet_r: Vec<f32>,
    /// This strip's own delay, taken from the pool at `reconcile` — the line itself was laid out in `Mixer::new`, so a
    /// device joining the rack moves one rather than allocating a megabyte and a fifth inside the callback. `None` only if
    /// the pool were empty, which four spares and four slots cannot make it.
    delay: Option<Delay>,
    /// How many blocks this strip's delay was actually run in. The gate that skips an idle delay is a cost and not a sound, so
    /// nothing audible can show it: `Mixer::delay_passes` sums these and a test reads the answer.
    delay_runs: usize,
    /// The delay's send amount, ramped like the reverb's, and the three buffers its return needs.
    delay_send: Smooth,
    delay_in: Vec<f32>,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    /// The global reverb's send amount from this strip, ramped like the track send. There is one global reverb for the rack, so
    /// this buffer is the only per-strip thing about it: the sound is summed into the mixer's own `global_send`.
    global: Smooth,
    /// The rack's delay's send amount from this strip, ramped like the other three. Same shape and same reason: one shared
    /// line, one send per strip.
    global_delay: Smooth,
    /// Whether this device is waiting to join a rack that is already playing. A waiting slot is not rendered at all, so its
    /// machine never starts, and it is released on the reference device's bar line — see [`Mixer::render`].
    waiting: bool,
    /// The strip's EQ, at the **top** of its chain: everything downstream is EQ'd, the pre-fader reverb tap included, which
    /// is what a channel EQ is. Its four controls are read once a block like every other parameter here.
    eq: Eq,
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

/// Render one slot into `frame` and add it to the two sums, under its fader, mute, pan and reverb.
///
/// The chain has one order: machine → EQ → mute → tap → fader → dry and meter, where the **tap** is the one place a strip's
/// sends can be taken: before the fader (`PRE`) or after it (`POST`), and **after the mute either way**. So a fader move takes a
/// `POST` send with it and leaves a `PRE` one where it is, while the mute takes them both — a muted strip is a strip nobody
/// hears, and it feeds nothing. Muting therefore stops a strip *feeding* a reverb without emptying one: the returns keep
/// sounding whatever tail is already in the room.
///
/// Answers the peak of what it added — the dry tap, after the mute and before the pan — which is what the strip's meter draws.
/// The caller keeps the largest of a block's chunks, so a device buffer longer than `MAX_BLOCK` still meters the block.
fn render_slot(
    slot: &mut Slot,
    frame: &mut [f32],
    left: &mut [f32],
    right: &mut [f32],
    global_send: &mut [f32],
    global_delay_send: &mut [f32],
) -> f32 {
    // Muting publishes nothing: the device's own atomic is read here, once per block.
    let target = if slot.state.is_muted() { 0.0 } else { 1.0 };
    // Asked **before** the machine renders. A block that starts the transport is already playing by the time
    // `render_mono` returns, so the snap would never be taken on the one block it exists for.
    let quiet = slot.renderer.is_quiet();
    slot.renderer.render_mono(frame);
    // The strip's EQ, first in its chain and so before the pre tap, the fader, the mute and every send. Its four controls
    // are read here once a block; a band that is settled at 0 dB leaves the block untouched.
    slot.eq.set(
        slot.state.eq_on.load(Ordering::Relaxed),
        [
            slot.state.eq_low.get(),
            slot.state.eq_mid.get(),
            slot.state.eq_high.get(),
        ],
    );
    slot.eq.process(frame);
    let gain = master_volume(slot.state.volume.get());
    let (left_gain, right_gain) = pan_gains(slot.state.pan.get());
    // The reverb's four controls, read once per block, and `set` before it is fed so a reverb switched off in this block is
    // already cleared rather than dumping the tail it was holding.
    let reverb_on = slot.state.reverb_on.load(Ordering::Relaxed);
    let sends_pre = slot.state.sends_pre.load(Ordering::Relaxed);
    let send_knob = slot.state.verb_send.get();
    let global_knob = slot.state.global_send.get();
    let global_delay_knob = slot.state.global_delay_send.get();
    slot.reverb.set(
        reverb_on,
        slot.state.reverb_size.get(),
        slot.state.reverb_damp.get(),
        slot.state.reverb_predelay.get(),
    );
    // The strip's delay: its five controls once a block, and its send taken at the strip's tap in the loop below. `TIME` is a
    // knob position in both modes — a detent of the catalogue when synced, a free time when `FREE` is on — so switching
    // between them keeps the knob where the hand left it instead of jumping to a remembered millisecond.
    let delay_on = slot.state.delay_on.load(Ordering::Relaxed);
    let delay_knob = slot.state.delay_send.get();
    if let Some(delay) = slot.delay.as_mut() {
        // The one function that answers "what time is this knob", shared with the rack's delay, so the two cannot disagree.
        let seconds = delay_seconds(
            slot.state.delay_time.get(),
            slot.state.delay_free.load(Ordering::Relaxed),
            slot.state.tempo_bpm.get(),
            delay.max_seconds(),
        );
        delay.set(
            delay_on,
            seconds,
            slot.state.delay_feedback.get(),
            slot.state.delay_tone.get(),
            slot.state.delay_pingpong.load(Ordering::Relaxed),
        );
    }
    // The two cases the smoother is not asked to ramp: nothing is sounding on this machine, so a fader moved on a stopped
    // 303 must reach the next hit whole; and a fader at zero is a mute, so it must be exact silence rather than an asymptote.
    let snap = quiet || gain == 0.0;
    if snap {
        slot.volume.snap(gain);
    }
    let n = left.len().min(right.len()).min(frame.len());
    let mut peak = 0.0f32;
    let mut feeding = false;
    let mut delay_feeding = false;
    for i in 0..n {
        let level = if snap {
            slot.volume.value()
        } else {
            slot.volume.process(gain)
        };
        // A one-pole only approaches its target, and a mute that never quite reaches zero leaves a denormal in every sample
        // of every muted strip for as long as it stays muted — and a send that never quite reaches zero keeps a reverb
        // running on nothing. Snap the last of it: a mute is silence, not a very small number.
        let fade = slot.mute.process(target);
        let fade = if target == 0.0 && fade < SILENCE {
            slot.mute.snap(0.0);
            0.0
        } else {
            fade
        };
        let pre = frame[i];
        // The dry tap is post-fader and post-mute, and the pan is the last thing done to it.
        let dry = pre * level * fade;
        peak = peak.max(dry.abs());
        // The tap: `PRE` is the strip before its **fader** — a fader move does not take a send with it — and **after** the mute,
        // because the mute is the switch that says this strip is silent, and a silent strip feeds nothing. `POST` is the dry tap.
        let tapped = if sends_pre { pre * fade } else { dry };
        let amount = tapped * slot.verb.process(send_knob);
        feeding |= amount.abs() >= SILENCE;
        slot.send[i] = amount;
        // The rack's reverb is fed at the same tap as the strip's own: one pair of keys decides every send the strip has.
        global_send[i] += tapped * slot.global.process(global_knob);
        // The delay's own send, taken at the same tap: a throw with the fader down is what a pre send is for, and the mute
        // still takes it away.
        let delay_amount = tapped * slot.delay_send.process(delay_knob);
        delay_feeding |= delay_amount.abs() >= SILENCE;
        slot.delay_in[i] = delay_amount;
        // And the rack's delay's, at the same tap: it goes into one line for the whole mix.
        global_delay_send[i] += tapped * slot.global_delay.process(global_delay_knob);
        left[i] += dry * left_gain;
        right[i] += dry * right_gain;
    }
    // The return. A reverb that is off, or whose send is shut and whose tail has died, is not run at all — which is what keeps
    // an effect that is doing nothing from costing anything.
    if reverb_on && (feeding || !slot.reverb.is_silent()) {
        slot.reverb
            .process(&slot.send[..n], &mut slot.wet_l[..n], &mut slot.wet_r[..n]);
        for i in 0..n {
            left[i] += slot.wet_l[i];
            right[i] += slot.wet_r[i];
        }
    }
    // The delay's return, after the reverb's: wide, and added to both sides as every return on this bus is. A delay that is
    // off but still fading its last repeat is run until it says it has nothing left, which is what makes `OFF` a fade rather
    // than a cut.
    // The same gate as the reverb's: a delay that is off, or whose send is shut and whose tail has died, is not run at all —
    // which is what keeps an effect that is doing nothing from costing anything. Nine lines is nine times the reason.
    if let Some(delay) = slot.delay.as_mut()
        && delay_on
        && (delay_feeding || !delay.is_silent())
    {
        slot.delay_runs += 1;
        delay.process(
            &slot.delay_in[..n],
            &mut slot.delay_l[..n],
            &mut slot.delay_r[..n],
        );
        for i in 0..n {
            left[i] += slot.delay_l[i];
            right[i] += slot.delay_r[i];
        }
    }
    peak
}

/// A strip's reverb after its device has gone.
///
/// A removed machine is silent instantly; a reverb hanging on after it would be a sound with nothing behind it. So the tail
/// keeps decaying while its **return** fades to zero over [`REVERB_DYING_MS`] and then the slot is cleared. A player who wants
/// the room to keep ringing mutes instead of removing, which is the control that exists for that.
struct Orphan {
    reverb: Reverb,
    /// The device's delay line, moved here beside the reverb: a throw already in it is part of the sound the device left
    /// behind, and it fades on the same gain as the room. `None` if the device had no line to move.
    delay: Option<Delay>,
    /// The return gain: `1.0` on the block the device went, and exactly `0.0` [`REVERB_DYING_MS`] later.
    gain: f32,
    /// How much `gain` falls per sample. Linear rather than a `Smooth`, because a one-pole only approaches zero and this has to
    /// *reach* it: past the fade there is nothing, not a very small tail.
    step: f32,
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
    /// The reverbs of devices that have gone, each fading its return to zero. Sized `MAX_DEVICES` at open and never grown, so a
    /// removal *moves* a reverb into it (a few `Vec` pointers) instead of allocating one.
    orphans: Vec<Option<Orphan>>,
    /// The delay lines that are not in a slot: `MAX_DEVICES` of them for strips, and `MAX_DEVICES` more for the tails of
    /// devices that have gone, so four strips can each be throwing echoes while four others fade behind them. Laid out at
    /// open — 3.2 s a line, about 1.23 MB each — because resizing one inside the callback is the allocation this round may
    /// not make. A slot takes one, and a dying device gives its own back when its fade ends.
    spares: Vec<Option<Delay>>,
    /// The orphan pass's own wet buffers, laid out once at open.
    /// The one global reverb, and the three buffers it needs. Laid out at open because it belongs to no slot.
    global: Reverb,
    global_send: Vec<f32>,
    global_wet_l: Vec<f32>,
    global_wet_r: Vec<f32>,
    /// The rack's own delay, the send every strip sums into, and the two buffers its return needs. One line for the whole
    /// mix, like the one global reverb: a second strip in it is a louder echo, not a second delay.
    global_delay: Delay,
    global_delay_send: Vec<f32>,
    global_delay_wet_l: Vec<f32>,
    global_delay_wet_r: Vec<f32>,
    /// The rack's EQ, one instance per side: the master is stereo where a strip is mono, so its three bands are two filters.
    /// Applied after every return and before the master fader.
    eq_l: Eq,
    eq_r: Eq,
    /// The master fader's smoother: one gain over both channels, after every return.
    master_fader: Smooth,
    /// The orphan pass's two returns: the reverb's and the delay's, each a stereo pair laid out once at open.
    orphan_l: Vec<f32>,
    orphan_r: Vec<f32>,
    orphan_delay_l: Vec<f32>,
    orphan_delay_r: Vec<f32>,
}

impl Mixer {
    /// A mixer at `sample_rate`. `eco` sizes the delay lines at 2 s instead of 3.2 s, which is a settings switch and not a
    /// mix control; it arrives here as an argument from the first strip effect so no call site has to move twice, and is
    /// spent when the delay pool is laid out.
    pub fn new(sample_rate: f32, max_block: usize, bus: Arc<ArcSwap<BusState>>, eco: bool) -> Self {
        let max_block = max_block.max(1);
        // Read before `bus` moves into the struct: a mixer built for a session already at half master must open at half.
        let master_now = master_volume(bus.load().global.master.get());
        Self {
            sample_rate,
            max_block,
            bus,
            slots: Vec::new(),
            scratch: vec![0.0; max_block],
            peaks: vec![0.0; MAX_DEVICES],
            master: Limiter::new(sample_rate),
            rebuilds: 0,
            orphans: (0..MAX_DEVICES).map(|_| None).collect(),
            // Every delay line the rack can need, laid out here: `MAX_DEVICES` for strips and `MAX_DEVICES` for the tails of
            // devices that go. Eco sizes them at two seconds instead, which is a settings switch about the machine and not a
            // control in the mix — and because this is where they are made, a session opened in eco never allocates the big
            // ones at all.
            spares: (0..2 * MAX_DEVICES)
                .map(|_| {
                    Some(Delay::new(
                        sample_rate,
                        if eco {
                            ECO_DELAY_SECONDS
                        } else {
                            DELAY_SECONDS
                        },
                    ))
                })
                .collect(),
            global: Reverb::new(sample_rate),
            global_send: vec![0.0; max_block],
            global_wet_l: vec![0.0; max_block],
            global_wet_r: vec![0.0; max_block],
            // The rack's delay, sized like the strips' — eco's shorter line applies here too, because it is the same switch.
            global_delay: Delay::new(
                sample_rate,
                if eco {
                    ECO_DELAY_SECONDS
                } else {
                    DELAY_SECONDS
                },
            ),
            global_delay_send: vec![0.0; max_block],
            global_delay_wet_l: vec![0.0; max_block],
            global_delay_wet_r: vec![0.0; max_block],
            // The rack's EQ: two instances, one per side, and a wire at the centre like a strip's.
            eq_l: Eq::new(sample_rate),
            eq_r: Eq::new(sample_rate),
            // Seeded where the bus's master fader is, like the strip faders: a mixer built for a session already at half master
            // must open at half, not ramp down to it over ten milliseconds.
            master_fader: Smooth::new(master_now, MUTE_MS, sample_rate),
            orphan_l: vec![0.0; max_block],
            orphan_r: vec![0.0; max_block],
            orphan_delay_l: vec![0.0; max_block],
            orphan_delay_r: vec![0.0; max_block],
        }
    }

    /// Slots being rendered. Agrees with the published list after the first block.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    pub fn rebuilds(&self) -> usize {
        self.rebuilds
    }

    /// How many blocks the strips' delays have been run in: nine lines are nine times the reason a delay whose send is shut is
    /// skipped, and a skip makes no sound, so this is how a test sees it.
    pub fn delay_passes(&self) -> usize {
        self.slots.iter().map(|slot| slot.delay_runs).sum()
    }

    /// How many dying reverbs the pool can hold. `MAX_DEVICES`, because a removal cannot take more than the rack has.
    pub fn orphan_capacity(&self) -> usize {
        self.orphans.len()
    }

    /// Move a removed device's reverb into the orphan pool, where its return fades over [`REVERB_DYING_MS`].
    ///
    /// Allocates nothing: the pool was laid out with the mixer, and this is a `Vec` moved into a slot that is already there. A
    /// pool with no free slot drops the tail instead — it cannot happen (at most `MAX_DEVICES` can go at once) and a ghost of a
    /// device nobody can name is worse than a tail that stops.
    fn bury(&mut self, reverb: Reverb, delay: Option<Delay>) {
        if let Some(free) = self.orphans.iter_mut().find(|slot| slot.is_none()) {
            let samples = (REVERB_DYING_MS * 0.001 * self.sample_rate).max(1.0);
            *free = Some(Orphan {
                reverb,
                delay,
                gain: 1.0,
                step: 1.0 / samples,
            });
        }
    }

    /// How many delay lines `Mixer::new` laid out: `MAX_DEVICES` for strips, `MAX_DEVICES` for the tails of devices that
    /// go, and the rack's own global line. Nine at four devices — about 11 MB at 3.2 s a line, and none of it allocated
    /// after this call.
    pub fn delay_pool_len(&self) -> usize {
        // `spares` plus the one held for the whole rack.
        self.spares.len() + 1
    }

    /// How long this mixer's delay lines are, in seconds: `3.2` on a full console and `2.0` in eco. What the panel's synced
    /// `TIME` detents are chosen against, so the knob offers only divisions the line can actually play.
    pub fn delay_seconds(&self) -> f32 {
        self.global_delay.max_seconds()
    }

    /// The rack's one delay: fed by every strip's `GDL` send — taken where that strip's `PRE`/`POST` says — and returned wide to
    /// both sides, after the strips and before the master's EQ.
    ///
    /// Extracted from `render` so the frame still reads as the chain it is — AGENTS.md's rule 12.
    fn render_global_delay(
        &mut self,
        global: &GlobalMix,
        bpm: f32,
        send: &mut [f32],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let n = send.len().min(left.len()).min(right.len());
        let on = global.delay_on.load(Ordering::Relaxed);
        let seconds = delay_seconds(
            global.delay_time.get(),
            global.delay_free.load(Ordering::Relaxed),
            bpm,
            self.global_delay.max_seconds(),
        );
        self.global_delay.set(
            on,
            seconds,
            global.delay_feedback.get(),
            global.delay_tone.get(),
            global.delay_pingpong.load(Ordering::Relaxed),
        );
        if !on && self.global_delay.is_silent() {
            return;
        }
        let mut wet_l = std::mem::take(&mut self.global_delay_wet_l);
        let mut wet_r = std::mem::take(&mut self.global_delay_wet_r);
        self.global_delay
            .process(&send[..n], &mut wet_l[..n], &mut wet_r[..n]);
        for i in 0..n {
            left[i] += wet_l[i];
            right[i] += wet_r[i];
        }
        self.global_delay_wet_l = wet_l;
        self.global_delay_wet_r = wet_r;
    }

    /// The rack's EQ, one instance per side, after every return and before the master fader.
    ///
    /// Where it sits is the whole difference between a master EQ and a fifth strip EQ: here it shapes the rooms and the
    /// echoes as well as the strips, and the fader and the ceiling stay the last things done to the mix.
    fn render_master_eq(&mut self, global: &GlobalMix, left: &mut [f32], right: &mut [f32]) {
        let knobs = [
            global.eq_low.get(),
            global.eq_mid.get(),
            global.eq_high.get(),
        ];
        let on = global.eq_on.load(Ordering::Relaxed);
        self.eq_l.set(on, knobs);
        self.eq_r.set(on, knobs);
        self.eq_l.process(left);
        self.eq_r.process(right);
    }

    /// Render one block of the stereo bus: every device, panned and summed, under one linked ceiling.
    ///
    /// `left` and `right` are the same length and are overwritten rather than added to. The machines are mono — that is what
    /// they are — so the stereo image is made here, from the pans and the wet returns.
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
            let n = lchunk.len();
            let frame = &mut scratch[..n];
            // The global reverb's send, summed from every strip and fed to the one instance after them all. Borrowed out of
            // `self` for the same reason `scratch` is: the loop calls `&mut self` methods while it writes here.
            let mut global_send = std::mem::take(&mut self.global_send);
            global_send[..n].fill(0.0);
            // And the rack's delay's send, summed the same way and fed to its one line after the strips.
            let mut global_delay_send = std::mem::take(&mut self.global_delay_send);
            global_delay_send[..n].fill(0.0);
            // The reference device renders first. Every playing device is in step with it, so its bar line is the rack's, and
            // a device waiting to join is released on it — in this same block, on the sample the bar turned.
            if let Some((reference, rest)) = self.slots.split_first_mut() {
                let peak = render_slot(
                    reference,
                    frame,
                    lchunk,
                    rchunk,
                    &mut global_send[..n],
                    &mut global_delay_send[..n],
                );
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
                    let peak = render_slot(
                        slot,
                        frame,
                        lchunk,
                        rchunk,
                        &mut global_send[..n],
                        &mut global_delay_send[..n],
                    );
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
            // The one global reverb: every strip's send at its own tap, summed. Its return is wide, so it is added to both sides.
            let global_on = published.global.reverb_on.load(Ordering::Relaxed);
            self.global.set(
                global_on,
                published.global.reverb_size.get(),
                published.global.reverb_damp.get(),
                published.global.reverb_predelay.get(),
            );
            let global_feeding = global_send[..n]
                .iter()
                .any(|amount| amount.abs() >= SILENCE);
            if global_on && (global_feeding || !self.global.is_silent()) {
                let mut wet_l = std::mem::take(&mut self.global_wet_l);
                let mut wet_r = std::mem::take(&mut self.global_wet_r);
                self.global
                    .process(&global_send[..n], &mut wet_l[..n], &mut wet_r[..n]);
                for i in 0..n {
                    lchunk[i] += wet_l[i];
                    rchunk[i] += wet_r[i];
                }
                self.global_wet_l = wet_l;
                self.global_wet_r = wet_r;
            }
            self.global_send = global_send;
            // The rack's own delay, fed by every strip's `GDL` send: one line, so a second strip in it is a louder echo
            // rather than a second effect. Every engine follows the rack's own tempo cell, so the first device's is the
            // rack's; a rack cannot be emptied, so `DEFAULT_BPM` is only the mixer-rendering-nothing fallback.
            let bpm = published
                .slots
                .first()
                .map_or(crate::state::DEFAULT_BPM, |state| state.tempo_bpm.get());
            self.render_global_delay(
                &published.global,
                bpm,
                &mut global_delay_send[..n],
                lchunk,
                rchunk,
            );
            self.global_delay_send = global_delay_send;
            // The tails of reverbs whose devices have gone: they keep decaying, and their return fades to zero over 50 ms.
            // Added before the ceiling, like every other sound on this bus.
            let mut wet_l = std::mem::take(&mut self.orphan_l);
            let mut wet_r = std::mem::take(&mut self.orphan_r);
            let mut delay_l = std::mem::take(&mut self.orphan_delay_l);
            let mut delay_r = std::mem::take(&mut self.orphan_delay_r);
            if self.orphans.iter().any(Option::is_some) {
                // A dying effect is fed silence: its device is gone, so nothing enters it and what leaves is its tail.
                frame.fill(0.0);
                for orphan in self.orphans.iter_mut().flatten() {
                    orphan
                        .reverb
                        .process(frame, &mut wet_l[..n], &mut wet_r[..n]);
                    // Its delay rides the same fade: a throw already in the line is part of what the device left behind, and
                    // the two die together because they were one device's sound.
                    if let Some(delay) = orphan.delay.as_mut()
                        && !delay.is_silent()
                    {
                        delay.process(frame, &mut delay_l[..n], &mut delay_r[..n]);
                        for i in 0..n {
                            wet_l[i] += delay_l[i];
                            wet_r[i] += delay_r[i];
                        }
                    }
                    let mut gain = orphan.gain;
                    for i in 0..n {
                        lchunk[i] += wet_l[i] * gain;
                        rchunk[i] += wet_r[i] * gain;
                        gain = (gain - orphan.step).max(0.0);
                    }
                    orphan.gain = gain;
                }
            }
            self.orphan_l = wet_l;
            self.orphan_r = wet_r;
            self.orphan_delay_l = delay_l;
            self.orphan_delay_r = delay_r;
            // The rack's tone, after every return and before the fader: the last thing that shapes the mix before it is
            // brought to level and held under the ceiling.
            self.render_master_eq(&published.global, lchunk, rchunk);
            // The master fader, after every return and before the ceiling: one gain over both channels.
            let master = master_volume(published.global.master.get());
            let master = if master == 0.0 {
                self.master_fader.snap(0.0);
                0.0
            } else {
                self.master_fader.process(master)
            };
            // One gain for both channels, from whichever side is louder at each sample: two limiters would move the image.
            for (l, r) in lchunk.iter_mut().zip(rchunk.iter_mut()) {
                let (held_l, held_r) = self.master.process_pair(*l * master, *r * master);
                *l = held_l;
                *r = held_r;
                master_peak = master_peak.max(held_l.abs()).max(held_r.abs());
            }
        }
        self.scratch = scratch;
        // A fading reverb that has reached zero is cleared: past the fade there is nothing, not a very small tail.
        for slot in self.orphans.iter_mut() {
            if slot.as_ref().is_some_and(|orphan| orphan.gain <= 0.0) {
                // The dying delay's line goes back into the pool rather than being dropped: it is the same megabyte the
                // next device to join will take, and a `Vec` freed here would be an allocation's worth of work on the
                // audio path the moment its memory is reused.
                if let Some(orphan) = slot.take()
                    && let Some(line) = orphan.delay
                    && let Some(free) = self.spares.iter_mut().find(|entry| entry.is_none())
                {
                    *free = Some(line);
                }
            }
        }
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
                    // The strip's reverb, laid out here. This is the allocation `reconcile` has always been allowed — it is the
                    // path a device add/remove already takes — and it is named rather than hidden: ~200 KB on a user gesture, not
                    // on a per-block path. A *removal* allocates nothing at all: the dying reverb moves to the orphan pool.
                    Slot {
                        state: Arc::clone(state),
                        renderer,
                        mute: Smooth::new(initial, MUTE_MS, self.sample_rate),
                        volume: fader,
                        reverb: Reverb::new(self.sample_rate),
                        verb: Smooth::new(state.verb_send.get(), MUTE_MS, self.sample_rate),
                        send: vec![0.0; self.max_block],
                        wet_l: vec![0.0; self.max_block],
                        wet_r: vec![0.0; self.max_block],
                        global: Smooth::new(state.global_send.get(), MUTE_MS, self.sample_rate),
                        global_delay: Smooth::new(
                            state.global_delay_send.get(),
                            MUTE_MS,
                            self.sample_rate,
                        ),
                        waiting,
                        // The strip's EQ, laid out with the slot: three biquads and no memory to speak of, but it belongs to
                        // the device so it moves with it.
                        eq: Eq::new(self.sample_rate),
                        // The delay line, taken out of the pool `Mixer::new` laid out. This is a *move* — a few pointers —
                        // where allocating one here would be a megabyte and a fifth inside the callback.
                        delay: self.spares.iter_mut().find_map(Option::take),
                        delay_runs: 0,
                        delay_send: Smooth::new(state.delay_send.get(), MUTE_MS, self.sample_rate),
                        delay_in: vec![0.0; self.max_block],
                        delay_l: vec![0.0; self.max_block],
                        delay_r: vec![0.0; self.max_block],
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
        // Whatever is left in `kept` has gone from the rack. A reverb whose device went does not stop dead: its tail moves to
        // the orphan pool, where its return fades over `REVERB_DYING_MS` while it keeps decaying, and is then dropped.
        for slot in kept.drain(..) {
            self.bury(slot.reverb, slot.delay);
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
