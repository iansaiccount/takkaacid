//! The mix bus: one stream, a machine per device, one ceiling.
//!
//! `Rig` opens a stream once and calls whatever `RenderFn` it was handed, so the mixer *is* that closure. It loads
//! [`BusState`] once per block and keeps a [`Slot`] per published device — an [`AudioRenderer`], which owns that device's
//! machine (the 303's engine, or a drum machine and its gain), plus a mute ramp. The summing happens here rather than in the
//! operating system because that is where a DAW puts its mix bus, and because the app is the only thing that can hold a
//! ceiling over the sum.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_core::chorus::Chorus;
use acid_core::compressor::Compressor;
use acid_core::crush::Crush;
use acid_core::delay::{self, Delay};
use acid_core::effect::{Effect, EffectCtx, EffectParams};
use acid_core::effects::amp::Amp;
use acid_core::eq::Eq;
use acid_core::limiter::Limiter;
use acid_core::mutator::Mutator;
use acid_core::param::{Smooth, master_volume};
use acid_core::phaser::Phaser;
use acid_core::pump::{Beat, Pump};
use acid_core::reverb::{Reverb, SILENCE};
use acid_core::robot::Robot;
use acid_core::shaper::Shaper;
use acid_core::vocoder::Vocoder;
use arc_swap::ArcSwap;

use super::renderer::AudioRenderer;
use crate::device::{BusState, GlobalMix, MAX_DEVICES, Transport};
use crate::effects::{EffectKind, Routing};
use crate::song::PlaybackSource;
use crate::state::{EffectSlot, FX_KNOBS, SharedState, a_live_source};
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

/// One effect's engine, in the one shape a slot can hold.
///
/// The variants are `EffectKind`'s, one for one, and the match below is written out in full so a new kind fails to compile where
/// a decision is owed. A slot does not know which it holds: it is fed, told its knobs, gated on silence and cleared through these
/// four calls, and `reconcile` replaces the engine when the slot's kind changes.
// The engines hold their fixed tables inline — the amp's `Cab` impulse and history are the largest — so the audio thread never
// allocates to switch a slot; the enum is built once on the allocating path and only ever borrowed in the render loop.
#[allow(clippy::large_enum_variant)]
enum Engine {
    Reverb(Reverb),
    Delay(Delay),
    Chorus(Chorus),
    Drive(Shaper),
    Phaser(Phaser),
    Crush(Crush),
    Compressor(Compressor),
    Pump(Pump),
    Amp(Amp),
    Vocoder(Vocoder),
    Robot(Robot),
    Mutator(Mutator),
}

impl Engine {
    /// The kind this engine is, which is how a slot's state and its engine are compared.
    fn kind(&self) -> EffectKind {
        match self {
            Engine::Reverb(_) => EffectKind::Reverb,
            Engine::Delay(_) => EffectKind::Delay,
            Engine::Chorus(_) => EffectKind::Chorus,
            Engine::Drive(_) => EffectKind::Drive,
            Engine::Phaser(_) => EffectKind::Phaser,
            Engine::Crush(_) => EffectKind::Crush,
            Engine::Compressor(_) => EffectKind::Compressor,
            Engine::Pump(_) => EffectKind::Pump,
            Engine::Amp(_) => EffectKind::Amp,
            Engine::Vocoder(_) => EffectKind::Vocoder,
            Engine::Robot(_) => EffectKind::Robot,
            Engine::Mutator(_) => EffectKind::Mutator,
        }
    }

    /// Whether this engine holds a delay — the one kind whose line has to go back to the pool when the slot changes. A `match`
    /// written out, not a comparison: a seventh kind has to decide here.
    fn is_delay(&self) -> bool {
        match self {
            Engine::Reverb(_) => false,
            Engine::Delay(_) => true,
            Engine::Chorus(_) => false,
            Engine::Drive(_) => false,
            Engine::Phaser(_) => false,
            Engine::Crush(_) => false,
            Engine::Compressor(_) => false,
            Engine::Pump(_) => false,
            Engine::Amp(_) => false,
            Engine::Vocoder(_) => false,
            Engine::Robot(_) => false,
            Engine::Mutator(_) => false,
        }
    }

    /// Read the slot's controls and hand them to the engine. Called once a block, before the engine is fed, so an effect
    /// switched off in this block is already cleared rather than dumping the tail it was holding.
    fn set(&mut self, slot: &ResolvedSlot, bpm: f32) {
        match self {
            Engine::Reverb(e) => {
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Delay(e) => {
                // The one function that answers "what time is this knob", shared with the rack's delay: a synced `TIME` is a
                // detent of the division catalogue, `FREE` a millisecond count, and one knob position means one thing.
                let seconds = delay_seconds(slot.knob(0), slot.switch(0), bpm, e.max_seconds());
                let mut params = slot.params();
                params.knobs[0] = seconds;
                Effect::set(e, &params);
            }
            Engine::Chorus(e) => {
                // Three positions and no switch: `RATE` is hertz, `DEPTH` the swing, `TONE` the wet path's filter.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Drive(e) => {
                // `DRIVE`, `TONE`, `BIAS`, in the order the column draws them.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Phaser(e) => {
                // `RATE`, `DEPTH`, `FDBK` — the same three positions in the column's order.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Crush(e) => {
                // `BITS`, `RATE`, `TONE` — the column's order, which is not the delay's.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Compressor(e) => {
                // `THRESH`, `RATIO`, `RELEASE`, `MAKEUP` and the `FAST`/`SLOW` key. The `SC` key is the slot's byte, carried to
                // `process` as the key slice when a live track owns it.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Pump(e) => {
                // `INTENSITY`, `OFFSET`, `MAKEUP` in the column's order; the beat arrives with `process`.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Amp(e) => {
                // All six live positions, raw: `GAIN`, `BASS`, `MID`, `TREBLE`, `PRESENCE`, `MASTER` in the column's order. The
                // amp's `impl Effect::set` reads the same six in the same order.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Vocoder(e) => {
                // `SOURCE`, `MIX`, `SHIFT`, `RELEASE`, in the column's order. The looped sample is refreshed separately, from the
                // slot's `ArcSwap`, so it is not part of `EffectParams`.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Robot(e) => {
                // `SOURCE`, `MIX`, `SHIFT` in the same three positions the vocoder reads; the robot's fixed tuning ignores the
                // rest. The looped sample is refreshed separately, from the slot's `ArcSwap`.
                let params = slot.params();
                Effect::set(e, &params);
            }
            Engine::Mutator(e) => {
                // All nine positions, the `ENV`/`GATE` switch and the destination mode byte, in the column's order.
                let params = slot.params();
                Effect::set(e, &params);
            }
        }
    }

    /// Refresh a vocoder or robot's looped modulator from the slot's sample handle when the `Arc` pointer changed: the
    /// same `Arc` must not call `set_sample` every block, because that would restart the loop forever.
    fn refresh_sample(&mut self, slot: &EffectSlot, seen: &mut Option<Arc<[f32]>>) {
        match self {
            Engine::Vocoder(vocoder) => refresh_engine_sample(slot, seen, |sample| {
                vocoder.set_sample(sample);
            }),
            Engine::Robot(robot) => refresh_engine_sample(slot, seen, |sample| {
                robot.set_sample(sample);
            }),
            Engine::Reverb(_)
            | Engine::Delay(_)
            | Engine::Chorus(_)
            | Engine::Drive(_)
            | Engine::Phaser(_)
            | Engine::Crush(_)
            | Engine::Compressor(_)
            | Engine::Pump(_)
            | Engine::Amp(_)
            | Engine::Mutator(_) => {}
        }
    }

    /// Feed one block. `key` is the sidechain's signal — empty for every kind but a compressor, and for a compressor that is not keyed;
    /// a compressor measures it instead of the input when it is there. `beat` is the rack's shared beat clock, read only by a pump.
    fn process(
        &mut self,
        input: &[f32],
        key: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        beat: Beat,
    ) {
        let ctx = EffectCtx { key, beat };
        match self {
            Engine::Reverb(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Delay(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Chorus(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Drive(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Phaser(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Crush(e) => Effect::process(e, input, out_l, out_r, &ctx),
            // The one kind with a second input: `key` is the source's tap, or empty for `SELF` — which is the compressor's own.
            Engine::Compressor(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Pump(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Amp(e) => Effect::process(e, input, out_l, out_r, &ctx),
            // The vocoder's `Device` modulator is the same key slice (empty falls back to self-modulation); `Sample`
            // ignores it.
            Engine::Vocoder(e) => Effect::process(e, input, out_l, out_r, &ctx),
            // The robot forwards the same key slice to its vocoder; an empty key falls back to self-modulation.
            Engine::Robot(e) => Effect::process(e, input, out_l, out_r, &ctx),
            Engine::Mutator(e) => Effect::process(e, input, out_l, out_r, &ctx),
        }
    }

    fn is_silent(&self) -> bool {
        match self {
            Engine::Reverb(reverb) => reverb.is_silent(),
            Engine::Delay(delay) => delay.is_silent(),
            Engine::Chorus(chorus) => chorus.is_silent(),
            Engine::Drive(shaper) => shaper.is_silent(),
            Engine::Phaser(phaser) => phaser.is_silent(),
            Engine::Crush(crush) => crush.is_silent(),
            Engine::Compressor(compressor) => compressor.is_silent(),
            Engine::Pump(pump) => pump.is_silent(),
            Engine::Amp(amp) => amp.is_silent(),
            Engine::Vocoder(vocoder) => vocoder.is_silent(),
            Engine::Robot(robot) => robot.is_silent(),
            Engine::Mutator(mutator) => mutator.is_silent(),
        }
    }

    /// Silence the engine and drop what it was holding. The cut a kind change makes: no ghost of the old effect is left to
    /// return when the slot comes back to it.
    fn clear(&mut self) {
        match self {
            Engine::Reverb(reverb) => reverb.clear(),
            Engine::Delay(delay) => delay.clear(),
            Engine::Chorus(chorus) => chorus.clear(),
            Engine::Drive(shaper) => shaper.clear(),
            Engine::Phaser(phaser) => phaser.clear(),
            Engine::Crush(crush) => crush.clear(),
            Engine::Compressor(compressor) => compressor.clear(),
            Engine::Pump(pump) => pump.clear(),
            Engine::Amp(amp) => amp.clear(),
            Engine::Vocoder(vocoder) => vocoder.clear(),
            Engine::Robot(robot) => robot.clear(),
            Engine::Mutator(mutator) => mutator.clear(),
        }
    }

    /// The line, if this engine is a delay: how a dropped engine gives its megabyte back to the pool.
    ///
    /// A chorus has a line too, but it is two kilobytes and its own — it is laid out with the engine and dies with it, so
    /// there is nothing to hand back.
    fn take_line(self) -> Option<Delay> {
        match self {
            Engine::Reverb(_) => None,
            Engine::Chorus(_) => None,
            Engine::Drive(_) => None,
            Engine::Phaser(_) => None,
            Engine::Crush(_) => None,
            Engine::Compressor(_) => None,
            Engine::Pump(_) => None,
            Engine::Amp(_) => None,
            Engine::Vocoder(_) => None,
            Engine::Robot(_) => None,
            Engine::Mutator(_) => None,
            Engine::Delay(delay) => Some(delay),
        }
    }
}

/// Hand `slot`'s looped sample to one engine only when the slot's `Arc` pointer changed, so the same sample does not
/// restart its loop every block.
fn refresh_engine_sample(
    slot: &EffectSlot,
    seen: &mut Option<Arc<[f32]>>,
    set: impl FnOnce(Option<Arc<[f32]>>),
) {
    let sample = slot.sample();
    let changed = match (seen.as_ref(), sample.as_ref()) {
        (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
        (None, None) => false,
        (Some(_), None) | (None, Some(_)) => true,
    };
    if changed {
        set(sample.clone());
        *seen = sample;
    }
}

/// Build `kind`'s engine, taking a line out of the pool when it is a delay — a *move*, not an allocation, because the lines
/// were laid out in `Mixer::new`. `None` only if the pool were empty, which its size is chosen so that it cannot be.
fn build_engine(
    kind: EffectKind,
    sample_rate: f32,
    spares: &mut [Option<Delay>],
) -> Option<Engine> {
    match kind {
        EffectKind::Reverb => Some(Engine::Reverb(Reverb::new(sample_rate))),
        EffectKind::Delay => spares.iter_mut().find_map(Option::take).map(Engine::Delay),
        // A chorus lays its two kilobytes out here, on the path that already allocates — never in the render loop.
        EffectKind::Chorus => Some(Engine::Chorus(Chorus::new(sample_rate))),
        // A drive holds no buffers at all: it is filters and arithmetic, so building one is a few dozen bytes.
        EffectKind::Drive => Some(Engine::Drive(Shaper::new(sample_rate))),
        // A phaser holds no buffers either: eight state words per side and some arithmetic.
        EffectKind::Phaser => Some(Engine::Phaser(Phaser::new(sample_rate))),
        // A crush holds one sample and one filter word; nothing to lay out.
        EffectKind::Crush => Some(Engine::Crush(Crush::new(sample_rate))),
        // A compressor holds no buffers at all: a detector's level and a gain, so building one is a few dozen bytes.
        EffectKind::Compressor => Some(Engine::Compressor(Compressor::new(sample_rate))),
        // A pump holds a handful of controls and a quiet counter; its curve is arithmetic on the beat clock.
        EffectKind::Pump => Some(Engine::Pump(Pump::new())),
        // An amp holds three stages laid out once — a drive, a tone stack and a cab — and nothing per block.
        EffectKind::Amp => Some(Engine::Amp(Amp::new(sample_rate))),
        // A vocoder lays out its two 16-band banks and envelope followers once, at the allocation a kind change already is.
        EffectKind::Vocoder => Some(Engine::Vocoder(Vocoder::new(sample_rate))),
        // The robot wraps one vocoder, laying out the same two 16-band banks at the allocation a kind change already is.
        EffectKind::Robot => Some(Engine::Robot(Robot::new(sample_rate))),
        // A mutator is two ladder filters, a follower and an LFO: no buffers, just state words.
        EffectKind::Mutator => Some(Engine::Mutator(Mutator::new(sample_rate))),
        // A MIDI effect lives in the note path, not in an audio engine: the mixer builds nothing for it.
        EffectKind::MidiDelay | EffectKind::Chord | EffectKind::Arpeggiator => None,
    }
}

/// Put a dropped engine's line back where the next device can take it.
fn give_back(line: Option<Delay>, spares: &mut [Option<Delay>]) {
    if let Some(line) = line
        && let Some(free) = spares.iter_mut().find(|entry| entry.is_none())
    {
        *free = Some(line);
    }
}

/// Where a slot's sound goes, as the pair the mixer works in: whether the engine is fed from the strip's channel, and the share of
/// its output that stays in the channel (`0` for a send, `1` for an insert).
///
/// Written out as a `match` rather than compared with `==`, so a third routing fails to compile here — the one place the audio path
/// turns a routing byte into a path. `Routing`'s own `label` is the face's word for the same thing.
fn routing_path(routing: Routing) -> (bool, f32) {
    match routing {
        Routing::Send => (false, 0.0),
        Routing::Insert => (true, 1.0),
    }
}

/// One of a strip's two effects: the engine, the send it is fed from, and the buffers its return needs.
///
/// Everything here is laid out when the device joins the rack or when its slot changes kind — `reconcile`, the one path that
/// already allocates — and never per block.
struct StripEffect {
    /// `None` before the first reconcile, and only if the pool were empty. A slot with no engine makes no sound and costs
    /// nothing until `reconcile` builds it.
    engine: Option<Engine>,
    /// The knob's amount, ramped like the fader so a knob turn does not step. In `SEND` it is how much of the tap goes into a
    /// 100 %-wet engine; in `INSERT` it is the same engine's wet/dry mix in the strip's channel. One smoother, two readings.
    send: Smooth,
    /// Where this slot's engine sends its sound, as a gain: `1` while inserted, `0` while sent. A routing change moves this one
    /// number, so the same sound crosses from one destination to the other instead of being cut.
    routing_gain: Smooth,
    /// Which side the engine was fed from this block — the channel when it is inserted, the tap when it is sent. The last routing
    /// the engine saw, read by the loops below so a block cannot feed one path and sum the other.
    inserting: bool,
    /// The send, one block of it, the two wet sides the return writes, and the routing gain this block walked through.
    ///
    /// `input` is the engine's own input for the block: the tap on a send, the strip's channel on an insert, and a blend of the two
    /// while a routing change is in flight — so it is written before the engine runs and read by nobody after. `mix` keeps that
    /// walk, because the mixing loop needs the same number the input was scaled by.
    input: Vec<f32>,
    wet_l: Vec<f32>,
    wet_r: Vec<f32>,
    mix: Vec<f32>,
    /// Whether anything was sent this block. The gate that skips an idle effect is a cost and not a sound, so nothing audible
    /// can show it — `Mixer::delay_passes` sums the runs and a test reads the answer.
    feeding: bool,
    /// How many blocks this effect was actually run in.
    runs: usize,
    /// The vocoder or robot sample `Arc` the engine currently holds, so a block can compare pointers instead of resetting the loop.
    modulator_sample: Option<Arc<[f32]>>,
}

/// One of the rack's two effects: the engine, the send every strip sums into, and the two wet sides it returns.
struct RackEffect {
    engine: Option<Engine>,
    wet_l: Vec<f32>,
    wet_r: Vec<f32>,
    /// How many blocks this effect was actually run in, counted for the same reason a strip's is: a skip makes no sound, so
    /// nothing audible can show it.
    runs: usize,
    /// The vocoder or robot sample `Arc` the engine currently holds, for the same pointer comparison a strip's slot does.
    modulator_sample: Option<Arc<[f32]>>,
}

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
    /// This strip's two effects, in slot order: `effects[0]` feeds the band's left column and `effects[1]` the middle one. The
    /// engines are built and replaced in `reconcile` — the one path that already allocates — and never per block.
    effects: [StripEffect; 2],
    /// This strip's two sends into the rack's two slots, ramped like the fader so a knob turn does not step. One smoother each,
    /// and one buffer in the mixer: a second strip in the rack's room is a louder room, not a second one.
    global_sends: [Smooth; 2],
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

/// The key a slot can listen to: the **previous block's** tap for every strip, and the device numbers that name them.
///
/// Double-buffered rather than read in rack order, so the latency is one block for every source — a key from a strip that sorts *after*
/// the one it ducks is not a block fresher than one from a strip before it. `&[]` is "no key": `SELF`, a source the rack has lost, and a
/// track's own number, all decided by [`a_live_source`] so the mixer cannot answer that question differently from the file.
struct Taps<'a> {
    /// The strips as of the last block, two answers per device: what each one **sounds like** (`prev_post`, after its fader) and the
    /// same strip **before its fader** (`prev_pre`). Both are taken **before the mute**, so a muted source still keys; a keyed
    /// slot takes whichever its own byte asks for, so two duckers may listen to one track at different taps.
    prev_post: &'a [Vec<f32>],
    prev_pre: &'a [Vec<f32>],
    numbers: &'a [usize],
}

impl Taps<'_> {
    /// The key for `slot`, whose owner is at `owner` — `None` for one of the rack's slots, which has no track of its own. The
    /// key is the source strip's pre-mute tap: `key_pre` picks before or after its fader, and neither sees the mute.
    fn key_for(&self, slot: &EffectSlot, owner: Option<usize>) -> &[f32] {
        let own = owner.and_then(|position| self.numbers.get(position).copied());
        let source = a_live_source(slot.sidechain(), self.numbers, own);
        if source == 0 {
            return &[];
        }
        let taps = match slot.key_pre() {
            true => self.prev_pre,
            false => self.prev_post,
        };
        self.numbers
            .iter()
            .position(|number| *number == source)
            .and_then(|position| taps.get(position))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

/// Render one slot into `frame` and add it to the two sums, under its fader, mute, pan and its two effects.
///
/// The chain has one order: machine → EQ → mute → tap → fader → dry and meter, where the **tap** is the one place a strip's
/// sends can be taken: before the fader (`PRE`) or after it (`POST`), and **after the mute either way**. So a fader move takes a
/// `POST` send with it and leaves a `PRE` one where it is, while the mute takes them both — a muted strip is a strip nobody
/// hears, and it feeds nothing. Muting therefore stops a strip *feeding* an effect without emptying one: the returns keep
/// sounding whatever tail is already in the room.
///
/// The tap feeds all four sends — the strip's own two, into its own slots, and the rack's two, into `rack_sends`. One pair of
/// keys decides every send this strip has, which is why they are read once and used four times.
///
/// Answers the peak of what it added — the dry tap, after the mute and before the pan — which is what the strip's meter draws.
/// The caller keeps the largest of a block's chunks, so a device buffer longer than `MAX_BLOCK` still meters the block.
#[derive(Copy, Clone, Default)]
struct ResolvedSlot {
    on: bool,
    knobs: [f32; FX_KNOBS],
    switches: [bool; 2],
    mode: u8,
}

impl ResolvedSlot {
    fn knob(&self, index: usize) -> f32 {
        self.knobs[index]
    }
    fn switch(&self, index: usize) -> bool {
        self.switches[index]
    }
    /// The one shape the effect trait reads, so a kind that adds a control is added here once.
    fn params(&self) -> EffectParams {
        EffectParams {
            on: self.on,
            knobs: self.knobs,
            switches: self.switches,
            mode: self.mode,
        }
    }
}

#[derive(Copy, Clone, Default)]
struct ResolvedStrip {
    volume: f32,
    pan: f32,
    mute: bool,
    sends_pre: bool,
    sends: [f32; 2],
    global_sends: [f32; 2],
    eq_on: bool,
    eq: [f32; 3],
    slots: [ResolvedSlot; 2],
}

#[derive(Copy, Clone, Default)]
struct ResolvedRack {
    master: f32,
    /// The Tempo lane's block BPM when a Tempo lane drives this block, already converted from its normalised
    /// value; `None` means the manual tempo applies.
    tempo_bpm: Option<f32>,
    eq_on: bool,
    eq: [f32; 3],
    slots: [ResolvedSlot; 2],
}

fn resolve_slot(slot: &EffectSlot, ov: crate::automation::SlotOverrides) -> ResolvedSlot {
    let pick = |o: Option<f32>, base: f32| o.unwrap_or(base);
    ResolvedSlot {
        on: pick(ov.on, if slot.is_on() { 1.0 } else { 0.0 }) >= 0.5,
        knobs: std::array::from_fn(|index| pick(ov.knobs[index], slot.knob(index))),
        switches: [
            pick(ov.switches[0], if slot.switch(0) { 1.0 } else { 0.0 }) >= 0.5,
            pick(ov.switches[1], if slot.switch(1) { 1.0 } else { 0.0 }) >= 0.5,
        ],
        mode: slot.mode(),
    }
}

fn resolve_strip(
    state: &SharedState,
    song: Option<&crate::arrangement::CompiledSong>,
    source: PlaybackSource,
    number: usize,
    tick: Option<u32>,
) -> ResolvedStrip {
    let ov = match (song, tick) {
        (Some(song), Some(tick)) => {
            let placement = song.placement_at(number, tick / crate::arrangement::TICKS_PER_BAR);
            let clip = crate::automation::ClipContext {
                envelopes: placement
                    .map(|placement| placement.envelopes.as_slice())
                    .unwrap_or(&[]),
                tick: tick % crate::arrangement::TICKS_PER_BAR,
            };
            crate::automation::strip_overrides(Some(song), &clip, number, tick)
        }
        (None, _) if matches!(source, PlaybackSource::Pattern) && state.is_playing() => {
            let envelopes = state.clip_envelopes.load();
            let clip_tick = crate::arrangement::tick_of_step(
                state.position.load(Ordering::Relaxed),
                state.pattern().grid,
            );
            let clip = crate::automation::ClipContext {
                envelopes: &envelopes[..],
                tick: clip_tick,
            };
            crate::automation::strip_overrides(None, &clip, number, clip_tick)
        }
        _ => crate::automation::StripOverrides::default(),
    };
    let pick = |o: Option<f32>, base: f32| o.unwrap_or(base);
    ResolvedStrip {
        volume: pick(ov.volume, state.volume.get()),
        pan: pick(ov.pan, state.pan.get()),
        mute: if let Some(muted) = state.solo_mutes() {
            muted
        } else {
            pick(ov.mute, if state.is_muted() { 1.0 } else { 0.0 }) >= 0.5
        },
        sends_pre: pick(
            ov.sends_pre,
            if state.sends_pre.load(Ordering::Relaxed) {
                1.0
            } else {
                0.0
            },
        ) >= 0.5,
        sends: [
            pick(ov.sends[0], state.sends[0].get()),
            pick(ov.sends[1], state.sends[1].get()),
        ],
        global_sends: [
            pick(ov.global_sends[0], state.global_sends[0].get()),
            pick(ov.global_sends[1], state.global_sends[1].get()),
        ],
        eq_on: pick(
            ov.eq_on,
            if state.eq_on.load(Ordering::Relaxed) {
                1.0
            } else {
                0.0
            },
        ) >= 0.5,
        eq: [
            pick(ov.eq[0], state.eq_low.get()),
            pick(ov.eq[1], state.eq_mid.get()),
            pick(ov.eq[2], state.eq_high.get()),
        ],
        slots: [
            resolve_slot(&state.slots[0], ov.slots[0]),
            resolve_slot(&state.slots[1], ov.slots[1]),
        ],
    }
}

fn resolve_rack(
    global: &GlobalMix,
    song: Option<&crate::arrangement::CompiledSong>,
    tick: Option<u32>,
) -> ResolvedRack {
    let ov = match (song, tick) {
        (Some(song), Some(tick)) => crate::automation::rack_overrides(Some(song), tick),
        _ => crate::automation::RackOverrides::default(),
    };
    let pick = |o: Option<f32>, base: f32| o.unwrap_or(base);
    ResolvedRack {
        master: pick(ov.master, global.master.get()),
        tempo_bpm: ov.tempo.map(crate::automation::tempo_from_lane),
        eq_on: pick(
            ov.eq_on,
            if global.eq_on.load(Ordering::Relaxed) {
                1.0
            } else {
                0.0
            },
        ) >= 0.5,
        eq: [
            pick(ov.eq[0], global.eq_low.get()),
            pick(ov.eq[1], global.eq_mid.get()),
            pick(ov.eq[2], global.eq_high.get()),
        ],
        slots: [
            resolve_slot(&global.slots[0], ov.slots[0]),
            resolve_slot(&global.slots[1], ov.slots[1]),
        ],
    }
}

// The strip's channel, in one place and in signal order: splitting it to satisfy the count would hide the order it exists to keep.
#[allow(clippy::too_many_arguments)]
fn render_slot(
    slot: &mut Slot,
    strip: &ResolvedStrip,
    frame: &mut [f32],
    left: &mut [f32],
    right: &mut [f32],
    rack_sends: [&mut [f32]; 2],
    taps: &Taps,
    beat: Beat,
    // The Tempo lane's block override for the renderer, and the effective block tempo for this strip's effects.
    tempo_override: Option<f32>,
    bpm: f32,
    // This strip's position in the rack, so a slot keyed to its own device resolves to `SELF`.
    position: usize,
    // Where this strip's two taps are written: its post-fader and pre-fader sound, both before the mute, each for another slot
    // to key on.
    key_out: (&mut [f32], &mut [f32]),
) -> f32 {
    // Muting publishes nothing: the device's own atomic is read here, once per block.
    let target = if strip.mute { 0.0 } else { 1.0 };
    // Asked **before** the machine renders. A block that starts the transport is already playing by the time
    // `render_mono` returns, so the snap would never be taken on the one block it exists for.
    let quiet = slot.renderer.is_quiet();
    slot.renderer.render_mono_at(frame, tempo_override);
    // The strip's EQ, first in its chain and so before the pre tap, the fader, the mute and every send. Its four controls
    // are read here once a block; a band that is settled at 0 dB leaves the block untouched.
    slot.eq.set(strip.eq_on, strip.eq);
    slot.eq.process(frame);
    let gain = master_volume(strip.volume);
    // The pan control the strip carries, plus whatever the machine's own `PAN`-routed LFO asks for this block: one hand's
    // position and one sweep, summed and clamped, so a sampler panned left by hand still sweeps. Read **after** the render,
    // because that is the block whose LFO value it is — reading before it would apply the previous block's.
    let pan = (strip.pan + slot.renderer.pan()).clamp(-1.0, 1.0);
    let (left_gain, right_gain) = pan_gains(pan);
    // Both engines' five controls, read once per block, and `set` before they are fed so an effect switched off in this block
    // is already cleared rather than dumping the tail it was holding.
    for (index, effect) in slot.effects.iter_mut().enumerate() {
        if let Some(engine) = effect.engine.as_mut() {
            engine.set(&strip.slots[index], bpm);
            engine.refresh_sample(&slot.state.slots[index], &mut effect.modulator_sample);
        }
        effect.feeding = false;
    }
    let sends_pre = strip.sends_pre;
    let send_knobs = strip.sends;
    let global_knobs = strip.global_sends;
    // The two cases the smoother is not asked to ramp: nothing is sounding on this machine, so a fader moved on a stopped
    // 303 must reach the next hit whole; and a fader at zero is a mute, so it must be exact silence rather than an asymptote.
    let snap = quiet || gain == 0.0;
    if snap {
        slot.volume.snap(gain);
    }
    let n = left.len().min(right.len()).min(frame.len());
    // The two taps this strip publishes, borrowed out of the pair so the per-sample loop below writes both without a tuple index.
    let (post_out, pre_out) = key_out;

    // The inserts, in column order and so in signal order: a slot routed into the channel runs over the strip after its EQ and
    // mixes its **mono fold** back with the dry, before the mute, the meter, the tap and the fader see the block. Two inserts are
    // therefore a chain — slot 2 processes what slot 1 left — which is the band's left-to-right order promising the same thing.
    for (index, (effect, slot_state)) in slot
        .effects
        .iter_mut()
        .zip(slot.state.slots.iter())
        .enumerate()
    {
        let (inserted, target) = routing_path(slot_state.play_routing());
        // The key this slot listens to — `&[]` for `SELF`, for a source the rack has lost, and for the strip's own device.
        let key = taps.key_for(slot_state, Some(position));
        // The engine is fed the channel while the sound is still in it: a slot walking *out* of `INSERT` keeps its input here
        // until the gain has finished moving, so the block that ends the blend hands the return the same sound it has been getting.
        // A settled slot reads its own routing byte and nothing else.
        let on_channel = inserted || effect.routing_gain.value() > 0.0;
        effect.inserting = on_channel;
        if !on_channel {
            continue;
        }
        // `ON` off is a **bypass**, not silence: the wet is 0 and the dry passes at unity, so the strip is the strip without this
        // effect. A mix of 0 is the same bypass. The engine is still **run** while it holds something, though: a delay's fade and
        // its clear live in `process`, so a bypass that skipped the engine would freeze the line and switching the effect back on
        // would replay the tail it was holding — the one thing the delay's own contract forbids.
        let knob = send_knobs[index];
        let shut = !strip.slots[index].on || (knob <= 0.0 && effect.send.value() <= SILENCE);
        let Some(engine) = effect.engine.as_mut() else {
            continue;
        };
        if shut && engine.is_silent() {
            continue;
        }
        effect.runs += 1;
        if shut {
            // Bypassed: nothing of the engine reaches the block — the dry already passes at unity and the crossfade has landed in the
            // channel — so its input need not be blended. The engine is run only so that it can finish fading and empty itself.
            engine.process(
                &frame[..n],
                &[],
                &mut effect.wet_l[..n],
                &mut effect.wet_r[..n],
                beat,
            );
            continue;
        }
        // The engine's input walks from the tap to the channel as the routing gain walks. The two are the same signal at two levels —
        // the tap is the channel scaled by the mute, and at `POST` by the fader — which is what makes this a level and not a second
        // path. A step here is what an **instantaneous** wet (a drive, a crusher) would make audible, and no amount of output
        // crossfade could hide it.
        let tap_level = if sends_pre {
            slot.mute.value()
        } else {
            slot.mute.value() * slot.volume.value()
        };
        for (i, (sample, input)) in frame.iter().zip(effect.input.iter_mut()).enumerate() {
            // The gain walks one sample at a time, over the mute's ramp, and snaps at its ends like the mute does: a settled slot
            // costs no smoothing arithmetic, and a `Send` really is a send rather than a very small insert.
            let mut walked = effect.routing_gain.process(target);
            if (walked - target).abs() < SILENCE {
                effect.routing_gain.snap(target);
                walked = target;
            }
            effect.mix[i] = walked;
            *input = sample * (walked + (1.0 - walked) * tap_level);
        }
        // The engine reads the input the loop above just wrote — the channel after this block's EQ and the inserts before it, walked
        // towards the tap — so an insert processes the sound it replaces and not the mix it is about to make.
        engine.process(
            &effect.input[..n],
            key,
            &mut effect.wet_l[..n],
            &mut effect.wet_r[..n],
            beat,
        );
        let wet_l = &effect.wet_l[..n];
        let wet_r = &effect.wet_r[..n];
        for (i, ((sample, out_l), out_r)) in frame
            .iter_mut()
            .zip(left.iter_mut())
            .zip(right.iter_mut())
            .enumerate()
        {
            let gain = effect.mix[i];
            // The channel's share: the dry is pulled down by the same amount the folded return is mixed in, so the knob is a
            // wet/dry control and not a level.
            let wet = effect.send.process(knob) * gain;
            *sample = *sample * (1.0 - wet) + 0.5 * (wet_l[i] + wet_r[i]) * wet;
            // And the share still on its way out of the channel goes to the return it is leaving — one engine, two destinations,
            // so a flip moves the sound instead of doubling or dropping it at the seam.
            *out_l += wet_l[i] * (1.0 - gain);
            *out_r += wet_r[i] * (1.0 - gain);
        }
    }
    let mut peak = 0.0f32;
    for i in 0..n {
        let level = if snap {
            slot.volume.value()
        } else {
            slot.volume.process(gain)
        };
        // A one-pole only approaches its target, and a mute that never quite reaches zero leaves a denormal in every sample
        // of every muted strip for as long as it stays muted — and a send that never quite reaches zero keeps an effect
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
        // The strip's two key taps, for another slot to key on: post-fader, pre-pan (because where a strip sits is not how loud it
        // is) and pre-fader (so pulling the source's fader down does not take the duck with it). Both are taken **before the mute**:
        // a muted source still keys, so a modulation source does not have to be heard.
        post_out[i] = pre * level;
        pre_out[i] = pre;
        peak = peak.max(dry.abs());
        // The tap: `PRE` is the strip before its **fader** — a fader move does not take a send with it — and **after** the mute,
        // because the mute is the switch that says this strip is silent, and a silent strip feeds nothing. `POST` is the dry tap.
        let tapped = if sends_pre { pre * fade } else { dry };
        // Four sends from one tap: the strip's own two, into its own slots, and the rack's two. Each has its own smoother, so
        // a knob turn ramps rather than steps.
        for index in 0..slot.effects.len() {
            let effect = &mut slot.effects[index];
            // A slot whose engine was fed from the channel has already run, on the input the pre-pass wrote, and its sound is in the
            // block; nothing here reads `input` for it again, because the returns loop skips it. A sending slot's input is written
            // here, from the tap.
            if effect.inserting {
                effect.input[i] = 0.0;
            } else {
                let amount = tapped * effect.send.process(send_knobs[index]);
                effect.feeding |= amount.abs() >= SILENCE;
                effect.input[i] = amount;
            }
            rack_sends[index][i] += tapped * slot.global_sends[index].process(global_knobs[index]);
        }
        left[i] += dry * left_gain;
        right[i] += dry * right_gain;
    }
    // The returns, in slot order. A slot is skipped when it has nothing to say: no input (its `ON` is off, or its send is shut)
    // and no tail left to return. The input term is gated on `ON` because a slot that is off is not fed, and the tail term is not
    // — the delay's `ON` off starts a fifty-millisecond fade of its return, and that fade only happens if the engine keeps being
    // processed. Every other kind clears itself in `set` and reports silence at once, so the tail term skips it.
    for index in 0..slot.effects.len() {
        let on = strip.slots[index].on;
        let effect = &mut slot.effects[index];
        // A slot the pre-pass fed from the channel has already run, and its sound — its channel share and its return share —
        // is in the block. The rack's two slots are not here at all: they have no channel, and `render_rack` reads no routing.
        if effect.inserting {
            continue;
        }
        let Some(engine) = effect.engine.as_mut() else {
            continue;
        };
        if !((on && effect.feeding) || !engine.is_silent()) {
            continue;
        }
        // The key this slot listens to, resolved the same way the pre-pass does.
        let key = taps.key_for(&slot.state.slots[index], Some(position));
        effect.runs += 1;
        engine.process(
            &effect.input[..n],
            key,
            &mut effect.wet_l[..n],
            &mut effect.wet_r[..n],
            beat,
        );
        for i in 0..n {
            left[i] += effect.wet_l[i];
            right[i] += effect.wet_r[i];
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
    /// Both of the device's engines, moved here: a throw already in a line and a room already ringing are part of the sound the
    /// device left behind, and they fade on the same gain. A slot that was not a delay is not here — it was dropped, and its
    /// line went back to the pool.
    engines: [Option<Engine>; 2],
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
    /// How long every line in the pool is: `DELAY_SECONDS`, or `ECO_DELAY_SECONDS` in eco. One number for the whole pool, kept
    /// so the panel's synced `TIME` detents never promise a division the line cannot hold.
    line_seconds: f32,
    bus: Arc<ArcSwap<BusState>>,
    slots: Vec<Slot>,
    /// One block of scratch, sized once at open, so a block never allocates.
    scratch: Vec<f32>,
    /// One peak per slot, accumulated over the block's chunks so a meter reads the block and not its last chunk. Sized
    /// `MAX_DEVICES` at open, which no rack can outgrow, so nothing here allocates per block.
    peaks: Vec<f32>,
    /// Every strip's post-fader key tap as of the **last** block, and the block being built: one `Vec` per device, laid out at open,
    /// so a key is a slice of one and a tap is a copy. Double-buffered, because a strip cannot see another's block as it is being
    /// built — the key is always one block old, whichever side of the ducked strip the source sorts on. Both key taps are taken
    /// before the mute.
    keys: Vec<Vec<f32>>,
    next_keys: Vec<Vec<f32>>,
    /// The same two rows for the **other** tap: each strip before its own fader, also before the mute. A keyed slot reads whichever
    /// pair its `key_pre` byte asks for; a second pair is the whole cost of a tap that belongs to the listener rather than to the
    /// source.
    keys_pre: Vec<Vec<f32>>,
    next_keys_pre: Vec<Vec<f32>>,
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
    /// Every delay line the console can need, in one pool that strips and the rack both draw on: two per strip (both of its
    /// slots can be delays), the rack's two, and two per device for the tails of devices that have gone — 34 at eight
    /// devices, about 42 MB at 3.2 s a line (26 MB in eco). Laid out at open, because resizing one inside the callback is the
    /// allocation this round may not make. A slot takes one when its kind becomes a delay, and hands it back when the kind
    /// changes or the device goes.
    spares: Vec<Option<Delay>>,
    /// The orphan pass's own wet buffers, laid out once at open.
    /// The rack's two effects, and the send buffer every strip sums into for each. Built in `reconcile` like a strip's, because
    /// their kinds are state and a delay takes a line out of the pool.
    rack: [RackEffect; 2],
    /// The rack's two send buffers, laid out at open so a block never allocates. Taken out of `self` for the duration of a
    /// chunk, the way `scratch` is.
    rack_sends: [Vec<f32>; 2],
    /// The rack's EQ, one instance per side: the master is stereo where a strip is mono, so its three bands are two filters.
    /// Applied after every return and before the master fader.
    eq_l: Eq,
    eq_r: Eq,
    /// The master fader's smoother: one gain over both channels, after every return.
    master_fader: Smooth,
    /// The pump clock: one beat per quarter note, shared by every pump instance, with phase in `0..1` where `0` is the
    /// downbeat. A stopped→playing edge resets it to the downbeat; while stopped the step is zero and the phase holds.
    pump_phase: f64,
    /// Whether the first slot was playing last block, so the start edge can be told from a continuing run.
    transport_was_playing: bool,
    /// The panic generation last applied; a new one cuts every slot and effect before the block renders.
    panic_seen: u64,
    /// Where the sample browser's preview sits in its sample, carried across blocks and wrapped at its length. A plain
    /// `usize` because the audio path may not divide by a length it can hold in a register, and owned here so the
    /// preview loops without the panel republishing it.
    preview_playhead: usize,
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
        let panic_seen = bus.load().global.panic_epoch();
        Self {
            sample_rate,
            max_block,
            line_seconds: if eco {
                ECO_DELAY_SECONDS
            } else {
                DELAY_SECONDS
            },
            bus,
            slots: Vec::new(),
            scratch: vec![0.0; max_block],
            peaks: vec![0.0; MAX_DEVICES],
            keys: (0..MAX_DEVICES).map(|_| vec![0.0; max_block]).collect(),
            next_keys: (0..MAX_DEVICES).map(|_| vec![0.0; max_block]).collect(),
            keys_pre: (0..MAX_DEVICES).map(|_| vec![0.0; max_block]).collect(),
            next_keys_pre: (0..MAX_DEVICES).map(|_| vec![0.0; max_block]).collect(),
            master: Limiter::new(sample_rate),
            rebuilds: 0,
            orphans: (0..MAX_DEVICES).map(|_| None).collect(),
            // Every delay line the rack can need, laid out here: two per strip (`MAX_DEVICES`), the rack's two, and two per
            // device for the tails of devices that go (`MAX_DEVICES`) — 34 at eight devices. Eco sizes them at two seconds
            // instead, which is a settings switch about the machine and not a control in the mix — and because this is where
            // they are made, a session opened in eco never allocates the big ones at all.
            spares: (0..4 * MAX_DEVICES + 2)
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
            // The rack's two effects are built on the first reconcile, like a strip's: their kinds live on the bus and a delay
            // needs a line from the pool below.
            rack: [
                RackEffect {
                    engine: None,
                    wet_l: vec![0.0; max_block],
                    wet_r: vec![0.0; max_block],
                    runs: 0,
                    modulator_sample: None,
                },
                RackEffect {
                    engine: None,
                    wet_l: vec![0.0; max_block],
                    wet_r: vec![0.0; max_block],
                    runs: 0,
                    modulator_sample: None,
                },
            ],
            rack_sends: [vec![0.0; max_block], vec![0.0; max_block]],
            // The rack's EQ: two instances, one per side, and a wire at the centre like a strip's.
            eq_l: Eq::new(sample_rate),
            eq_r: Eq::new(sample_rate),
            // Seeded where the bus's master fader is, like the strip faders: a mixer built for a session already at half master
            // must open at half, not ramp down to it over ten milliseconds.
            master_fader: Smooth::new(master_now, MUTE_MS, sample_rate),
            pump_phase: 0.0,
            transport_was_playing: false,
            panic_seen,
            preview_playhead: 0,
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

    /// How many blocks a strip's delay has been run in: a delay whose send is shut and whose tail has died is skipped, and a
    /// skip makes no sound, so this is how a test sees it.
    pub fn delay_passes(&self) -> usize {
        let strips = self
            .slots
            .iter()
            .flat_map(|slot| slot.effects.iter())
            .filter(|effect| {
                effect
                    .engine
                    .as_ref()
                    .is_some_and(|engine| engine.is_delay())
            })
            .map(|effect| effect.runs);
        let rack = self
            .rack
            .iter()
            .filter(|effect| {
                effect
                    .engine
                    .as_ref()
                    .is_some_and(|engine| engine.is_delay())
            })
            .map(|effect| effect.runs);
        strips.chain(rack).sum()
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
    fn bury(&mut self, engines: [Option<Engine>; 2]) {
        if engines.iter().all(Option::is_none) {
            return;
        }
        if let Some(free) = self.orphans.iter_mut().find(|slot| slot.is_none()) {
            let samples = (REVERB_DYING_MS * 0.001 * self.sample_rate).max(1.0);
            *free = Some(Orphan {
                engines,
                gain: 1.0,
                step: 1.0 / samples,
            });
        }
    }

    /// How many delay lines `Mixer::new` laid out: two per strip, two for the rack, and two per device for the tails of devices
    /// that go. Thirty-four at eight devices, which is one more than every slot can need.
    pub fn delay_pool_len(&self) -> usize {
        self.spares.len()
    }

    /// How long this mixer's delay lines are, in seconds: `3.2` on a full console and `2.0` in eco. What the panel's synced
    /// `TIME` detents are chosen against, so the knob offers only divisions the line can actually play.
    pub fn delay_seconds(&self) -> f32 {
        self.line_seconds
    }

    /// The rack's two effects, in slot order: fed by every strip's send for that slot — taken where that strip's `PRE`/`POST`
    /// says — and returned wide to both sides, after the strips and before the master's EQ.
    ///
    /// Extracted from `render` so the frame still reads as the chain it is — AGENTS.md's rule 12.
    #[allow(clippy::too_many_arguments)]
    fn render_rack(
        &mut self,
        global: &GlobalMix,
        resolved: &ResolvedRack,
        bpm: f32,
        sends: [&mut [f32]; 2],
        left: &mut [f32],
        right: &mut [f32],
        taps: &Taps,
        beat: Beat,
    ) {
        for (index, (effect, (slot, rslot))) in self
            .rack
            .iter_mut()
            .zip(global.slots.iter().zip(resolved.slots.iter()))
            .enumerate()
        {
            let on = rslot.on;
            // One of the rack's slots: no track of its own, so a key is any track the byte names.
            let key = taps.key_for(slot, None);
            let Some(engine) = effect.engine.as_mut() else {
                continue;
            };
            engine.set(rslot, bpm);
            engine.refresh_sample(slot, &mut effect.modulator_sample);
            let n = sends[index].len().min(left.len()).min(right.len());
            // The same gate a strip's return has, and the reason an idle room costs nothing: an effect that is off, or whose
            // send is shut and whose tail has died, is not run at all. A reverb left running on a shut send is not merely
            // wasted work — it asymptotes through its own denormals and puts a 1e-19 on the bus, which is a send that is
            // supposed to be silent.
            let feeding = sends[index][..n]
                .iter()
                .any(|amount| amount.abs() >= SILENCE);
            if !on || (!feeding && engine.is_silent()) {
                continue;
            }
            effect.runs += 1;
            engine.process(
                &sends[index][..n],
                key,
                &mut effect.wet_l[..n],
                &mut effect.wet_r[..n],
                beat,
            );
            for i in 0..n {
                left[i] += effect.wet_l[i];
                right[i] += effect.wet_r[i];
            }
        }
    }

    /// Loop the sample browser's preview into both sides of the bus: one mono sample folded to L and R, its playhead
    /// carried across blocks and wrapped at the sample's length. A cleared or empty preview contributes nothing.
    ///
    /// Called after every return and before the ceiling, so no strip's mute or send and no rack effect can gate it — the
    /// browser is auditioning a file, not sending it through the mix — while the master still holds it under the
    /// ceiling.
    fn render_preview(&mut self, preview: Option<&[f32]>, left: &mut [f32], right: &mut [f32]) {
        let Some(samples) = preview.filter(|samples| !samples.is_empty()) else {
            self.preview_playhead = 0;
            return;
        };
        // A new sample may be shorter than where the old playhead stood, so start over rather than index past it.
        if self.preview_playhead >= samples.len() {
            self.preview_playhead = 0;
        }
        let n = left.len().min(right.len());
        let mut playhead = self.preview_playhead;
        for i in 0..n {
            let value = samples[playhead];
            left[i] += value;
            right[i] += value;
            playhead += 1;
            if playhead >= samples.len() {
                playhead = 0;
            }
        }
        self.preview_playhead = playhead;
    }

    /// The rack's EQ, one instance per side, after every return and before the master fader.
    ///
    /// Where it sits is the whole difference between a master EQ and a fifth strip EQ: here it shapes the rooms and the
    /// echoes as well as the strips, and the fader and the ceiling stay the last things done to the mix.
    fn render_master_eq(&mut self, on: bool, knobs: [f32; 3], left: &mut [f32], right: &mut [f32]) {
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
        // The browser's preview is read once a block, like the bus it travels on; the audio path never sees the swap again.
        let preview = published.global.preview();
        let compiled = published.song.compiled_guard();
        let source = published.song.source();
        let auto_tick = crate::automation::playback_tick(
            source,
            published.slots.first().is_some_and(|s| s.is_playing()),
            published.song.playhead_tick(),
        );
        let song_ref: &crate::arrangement::CompiledSong = &compiled;
        let song_opt = if auto_tick.is_some() {
            Some(song_ref)
        } else {
            None
        };
        let rack_resolved = resolve_rack(&published.global, song_opt, auto_tick);
        let epoch = published.global.panic_epoch();
        if epoch != self.panic_seen {
            self.panic_seen = epoch;
            self.apply_panic();
        }
        self.reconcile(&published);
        if let Some(tick) = published.song.take_seek() {
            for slot in &mut self.slots {
                slot.renderer.song_seek(tick);
            }
            published.song.publish_playhead(tick);
        }

        // The pump clock: one beat per quarter note, read once a block and shared by every pump instance. A stopped→playing
        // edge starts on the downbeat; while not playing the step is zero, so the phase holds until the next start.
        let playing = published
            .slots
            .first()
            .is_some_and(|state| state.is_playing());
        if playing && !self.transport_was_playing {
            self.pump_phase = 0.0;
        }
        self.transport_was_playing = playing;
        let rack_bpm = published
            .slots
            .first()
            .map_or(crate::state::DEFAULT_BPM, |state| state.tempo_bpm.get());
        // One effective BPM for the block: the Tempo lane's override while the Song plays, otherwise the manual cell.
        let effective_bpm = rack_resolved.tempo_bpm.unwrap_or(rack_bpm);
        let pump_step = if playing {
            f64::from(effective_bpm) / 60.0 / f64::from(self.sample_rate)
        } else {
            0.0
        };
        // The meters are the block's peak, not its last chunk's, so they are accumulated here and published once at the end.
        self.peaks.fill(0.0);
        let mut master_peak = 0.0f32;
        let mut clipped = false;
        // Borrowed out of `self` so the loop can call `&mut self` methods while it reads here — the same trick
        // `AudioRenderer::render_into` uses.
        let mut scratch = std::mem::take(&mut self.scratch);
        // The key taps, double-buffered: `keys` is what this block's slots listen to (the block before) and `next_keys` is what the
        // strips write as they render, so every key is exactly one block old whichever side of its ducked strip the source is on.
        let mut keys = std::mem::take(&mut self.keys);
        let mut next_keys = std::mem::take(&mut self.next_keys);
        let mut keys_pre = std::mem::take(&mut self.keys_pre);
        let mut next_keys_pre = std::mem::take(&mut self.next_keys_pre);
        // This callback's taps start silent: a strip that is not rendered — a waiting one, or none — hands nobody a stale block. Once
        // per callback rather than once per chunk, because the swap below is once per callback: a zeroing inside the chunk loop would be
        // overwritten by the next chunk's writes and left at the wrong granularity.
        for key in next_keys.iter_mut().chain(next_keys_pre.iter_mut()) {
            key.fill(0.0);
        }
        for (lchunk, rchunk) in left
            .chunks_mut(self.max_block)
            .zip(right.chunks_mut(self.max_block))
        {
            lchunk.fill(0.0);
            rchunk.fill(0.0);
            let n = lchunk.len();
            let frame = &mut scratch[..n];
            let beat = Beat {
                phase: self.pump_phase,
                step: pump_step,
            };
            let taps = Taps {
                prev_post: &keys,
                prev_pre: &keys_pre,
                numbers: &published.numbers,
            };
            // The global reverb's send, summed from every strip and fed to the one instance after them all. Borrowed out of
            // `self` for the same reason `scratch` is: the loop calls `&mut self` methods while it writes here.
            let mut rack_sends = std::mem::take(&mut self.rack_sends);
            for send in rack_sends.iter_mut() {
                send[..n].fill(0.0);
            }
            let [send0, send1] = &mut rack_sends;
            // The reference device renders first. Every playing device is in step with it, so its bar line is the rack's, and
            // a device waiting to join is released on it — in this same block, on the sample the bar turned.
            if let Some((reference, rest)) = self.slots.split_first_mut() {
                let strip = published
                    .numbers
                    .first()
                    .copied()
                    .map(|number| {
                        resolve_strip(&reference.state, song_opt, source, number, auto_tick)
                    })
                    .unwrap_or_default();
                let peak = render_slot(
                    reference,
                    &strip,
                    frame,
                    lchunk,
                    rchunk,
                    [&mut send0[..n], &mut send1[..n]],
                    &taps,
                    beat,
                    rack_resolved.tempo_bpm,
                    effective_bpm,
                    0,
                    (&mut next_keys[0], &mut next_keys_pre[0]),
                );
                if let Some(held) = self.peaks.first_mut() {
                    *held = held.max(peak);
                }
                let bar = reference.renderer.bar_line();
                let reference_song_bar = reference.renderer.song_bar();
                for (index, slot) in rest.iter_mut().enumerate() {
                    if slot.waiting {
                        match bar {
                            Some(at) => {
                                if matches!(source, PlaybackSource::Song) {
                                    slot.renderer.start_song_bar(0, at, reference_song_bar);
                                } else {
                                    slot.renderer.start_later(0, at);
                                }
                                slot.waiting = false;
                            }
                            // No bar line in this block: it keeps waiting, and keeps making no sound.
                            None => continue,
                        }
                    }
                    let strip = published
                        .numbers
                        .get(index + 1)
                        .copied()
                        .map(|number| {
                            resolve_strip(&slot.state, song_opt, source, number, auto_tick)
                        })
                        .unwrap_or_default();
                    let peak = render_slot(
                        slot,
                        &strip,
                        frame,
                        lchunk,
                        rchunk,
                        [&mut send0[..n], &mut send1[..n]],
                        &taps,
                        beat,
                        rack_resolved.tempo_bpm,
                        effective_bpm,
                        index + 1,
                        (&mut next_keys[index + 1], &mut next_keys_pre[index + 1]),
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
            // The rack's two effects, fed by every strip's send for that slot at the strip's own tap, summed. Each return is
            // wide, so it is added to both sides. Every engine follows the rack's own tempo cell, so the first device's is the
            // rack's; a rack cannot be emptied, so `DEFAULT_BPM` is only the mixer-rendering-nothing fallback.
            self.render_rack(
                &published.global,
                &rack_resolved,
                effective_bpm,
                [&mut send0[..n], &mut send1[..n]],
                lchunk,
                rchunk,
                &taps,
                beat,
            );
            self.rack_sends = rack_sends;
            self.pump_phase = (self.pump_phase + pump_step * n as f64) % 1.0;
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
                    // Both engines are fed the same silence and ride the same fade: a throw already in a line and a room
                    // already ringing are part of what the device left behind, so they die together.
                    let [first, second] = &mut orphan.engines;
                    if let Some(engine) = first.as_mut() {
                        engine.process(
                            frame,
                            &[],
                            &mut wet_l[..n],
                            &mut wet_r[..n],
                            Beat::default(),
                        );
                    } else if second.is_some() {
                        // Nothing in the first slot: the second's return is the whole of it, so start from silence rather
                        // than from the last orphan's tail.
                        wet_l[..n].fill(0.0);
                        wet_r[..n].fill(0.0);
                    }
                    if let Some(engine) = second.as_mut() {
                        engine.process(
                            frame,
                            &[],
                            &mut delay_l[..n],
                            &mut delay_r[..n],
                            Beat::default(),
                        );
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
            self.render_preview(preview.as_deref(), lchunk, rchunk);
            // The rack's tone, after every return and before the fader: the last thing that shapes the mix before it is
            // brought to level and held under the ceiling.
            self.render_master_eq(rack_resolved.eq_on, rack_resolved.eq, lchunk, rchunk);
            // The master fader, after every return and before the ceiling: one gain over both channels.
            let master = master_volume(rack_resolved.master);
            let master = if master == 0.0 {
                self.master_fader.snap(0.0);
                0.0
            } else {
                self.master_fader.process(master)
            };
            // One gain for both channels, from whichever side is louder at each sample: two limiters would move the image.
            for (l, r) in lchunk.iter_mut().zip(rchunk.iter_mut()) {
                let pre_l = *l * master;
                let pre_r = *r * master;
                if pre_l.abs() > 1.0 || pre_r.abs() > 1.0 {
                    clipped = true;
                }
                let (held_l, held_r) = self.master.process_pair(pre_l, pre_r);
                *l = held_l;
                *r = held_r;
                master_peak = master_peak.max(held_l.abs()).max(held_r.abs());
            }
        }
        self.scratch = scratch;
        // This block's taps become the ones the next block listens to.
        std::mem::swap(&mut keys, &mut next_keys);
        std::mem::swap(&mut keys_pre, &mut next_keys_pre);
        self.keys = keys;
        self.next_keys = next_keys;
        self.keys_pre = keys_pre;
        self.next_keys_pre = next_keys_pre;
        // A fading reverb that has reached zero is cleared: past the fade there is nothing, not a very small tail.
        for slot in self.orphans.iter_mut() {
            if slot.as_ref().is_some_and(|orphan| orphan.gain <= 0.0) {
                // The dying delay's line goes back into the pool rather than being dropped: it is the same megabyte the
                // next device to join will take, and a `Vec` freed here would be an allocation's worth of work on the
                // audio path the moment its memory is reused.
                if let Some(orphan) = slot.take() {
                    for engine in orphan.engines.into_iter().flatten() {
                        give_back(engine.take_line(), &mut self.spares);
                    }
                }
            }
        }
        // Published once per block, four relaxed stores: the panel applies the fall-off, so the ballistics cost the audio
        // thread nothing at all.
        for (slot, peak) in self.slots.iter().zip(self.peaks.iter()) {
            slot.state.peak.set(*peak);
        }
        published.global.master_peak.set(master_peak);
        if clipped {
            published.global.clip.store(true, Ordering::Relaxed);
        }
        if let Some(first) = self.slots.first() {
            if let Some(tick) = first.renderer.song_tick() {
                published.song.publish_playhead(tick);
            }
            if first.renderer.song_finished() {
                published.song.set_finished(true);
            }
        }
    }

    /// Apply a panic generation: cut every slot's machine, every effect engine and the master limiter to silence now.
    /// Called on the audio thread before the block renders, so the panic block is already silent.
    fn apply_panic(&mut self) {
        for slot in &mut self.slots {
            slot.renderer.panic();
            slot.waiting = false;
            for effect in &mut slot.effects {
                if let Some(engine) = effect.engine.as_mut() {
                    engine.clear();
                }
            }
        }
        for effect in &mut self.rack {
            if let Some(engine) = effect.engine.as_mut() {
                engine.clear();
            }
        }
        for orphan in self.orphans.iter_mut().flatten() {
            for engine in orphan.engines.iter_mut().flatten() {
                engine.clear();
            }
            orphan.gain = 0.0;
        }
        self.master.clear();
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
            self.sync_engines(published);
            return;
        }

        // The taps are positional — one row per rack position — and the list just changed, so the previous block's rows may belong to a
        // machine that has moved or gone. A keyed slot would read the machine that used to stand there for one block; one silent block
        // is cheaper than an aliased duck.
        for key in self
            .keys
            .iter_mut()
            .chain(self.next_keys.iter_mut())
            .chain(self.keys_pre.iter_mut())
            .chain(self.next_keys_pre.iter_mut())
        {
            key.fill(0.0);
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
                    let initial = if state.is_silenced() { 0.0 } else { 1.0 };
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
                        effects: [self.strip_effect(state, 0), self.strip_effect(state, 1)],
                        global_sends: [
                            Smooth::new(state.global_sends[0].get(), MUTE_MS, self.sample_rate),
                            Smooth::new(state.global_sends[1].get(), MUTE_MS, self.sample_rate),
                        ],
                        waiting,
                        // The strip's EQ, laid out with the slot: three biquads and no memory to speak of, but it belongs to
                        // the device so it moves with it.
                        eq: Eq::new(self.sample_rate),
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
            // Both engines, and the lines they hold, move to the orphan pool: a throw already in a line is part of what the
            // device left behind, so it fades rather than being cut.
            let [first, second] = slot.effects.map(|effect| effect.engine);
            self.bury([first, second]);
        }
        self.slots = slots;
        self.sync_engines(published);
    }

    /// One of a strip's two effects, laid out for a device that is joining: the engine its kind asks for, the knob it is fed or
    /// mixed by, and the buffers its return needs.
    fn strip_effect(&mut self, state: &SharedState, which: usize) -> StripEffect {
        let rate = self.sample_rate;
        let block = self.max_block;
        // A slot that is already inserted starts there rather than ramping in from `SEND`: the device is joining with a routing the
        // file gave it, and there is no earlier block to blend from.
        let (inserting, gain) = routing_path(state.slots[which].play_routing());
        StripEffect {
            engine: build_engine(state.slots[which].kind(), rate, &mut self.spares),
            send: Smooth::new(state.sends[which].get(), MUTE_MS, rate),
            routing_gain: Smooth::new(gain, MUTE_MS, rate),
            inserting,
            input: vec![0.0; block],
            wet_l: vec![0.0; block],
            wet_r: vec![0.0; block],
            mix: vec![0.0; block],
            feeding: false,
            runs: 0,
            modulator_sample: None,
        }
    }

    /// Build, replace and drop engines until every slot — the strips' and the rack's — holds the kind its state says.
    ///
    /// Runs on the fast path too, because a pick changes no slot list. This is where a kind change's work happens: the
    /// allocation is the engine's buffers, which is the same exception a device joining already is, and a delay's line is a
    /// *move* out of the pool. The outgoing engine is cleared before it is dropped, which is the cut this console makes on a
    /// pick — a fade would need a second orphan pool and a second way to lose a tail, and the design chose the cut.
    fn sync_engines(&mut self, published: &BusState) {
        let rate = self.sample_rate;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(&number) = published.numbers.get(index) {
                slot.renderer.set_device_number(number);
            }
            let state = &published.slots[index];
            for (which, effect) in slot.effects.iter_mut().enumerate() {
                let kind = state.slots[which].kind();
                if effect.engine.as_ref().map(Engine::kind) == Some(kind) {
                    continue;
                }
                if let Some(mut old) = effect.engine.take() {
                    old.clear();
                    give_back(old.take_line(), &mut self.spares);
                }
                effect.engine = build_engine(kind, rate, &mut self.spares);
                // A new engine starts holding nothing: its first `set` pass refreshes the sample from the slot, even if the
                // slot's `Arc` is the same one the old engine last saw.
                effect.modulator_sample = None;
            }
        }
        for which in 0..self.rack.len() {
            let kind = published.global.slots[which].kind();
            let effect = &mut self.rack[which];
            if effect.engine.as_ref().map(Engine::kind) == Some(kind) {
                continue;
            }
            if let Some(mut old) = effect.engine.take() {
                old.clear();
                give_back(old.take_line(), &mut self.spares);
            }
            effect.engine = build_engine(kind, rate, &mut self.spares);
            effect.modulator_sample = None;
        }
    }
}

/// Where the reference device is, at the moment a new slot is built.
#[derive(Copy, Clone)]
struct Journey {
    step: usize,
    transport: Transport,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vocoder_engine_builds_and_refreshes_its_sample() {
        let mut spares: [Option<Delay>; 0] = [];
        let slot = EffectSlot::new(EffectKind::Vocoder);
        let mut engine = build_engine(EffectKind::Vocoder, 48_000.0, &mut spares)
            .expect("a vocoder engine builds");
        assert_eq!(engine.kind(), EffectKind::Vocoder);
        assert!(!engine.is_delay());

        let mut seen = None;
        engine.refresh_sample(&slot, &mut seen);
        assert!(seen.is_none(), "an empty slot leaves no sample seen");
        let sample: Arc<[f32]> = Arc::from(vec![0.5f32; 32]);
        slot.set_sample(Some(Arc::clone(&sample)));
        engine.refresh_sample(&slot, &mut seen);
        assert!(
            seen.as_ref().is_some_and(|held| Arc::ptr_eq(held, &sample)),
            "the mixer remembers the slot's sample pointer"
        );
        slot.set_sample(None);
        engine.refresh_sample(&slot, &mut seen);
        assert!(seen.is_none(), "clearing the slot clears the engine's copy");
    }

    #[test]
    fn all_devices_and_synced_effects_use_the_effective_block_tempo() {
        // ResolvedRack carries the Tempo lane as BPM and nothing while the song is not playing.
        let rack = crate::device::Rack::from_saved(&crate::persist::SavedState::default());
        rack.set_tempo_bpm(120.0);
        let global = rack.global_arc();
        let mut compiled = crate::arrangement::CompiledSong::default();
        let mut lane =
            crate::automation::AutomationLane::new(crate::automation::AutomationTarget::Tempo);
        crate::automation::set_point(
            &mut lane.points,
            0,
            crate::automation::tempo_to_lane(240.0),
            crate::automation::Curve::Hold,
        );
        compiled.rack_automation.push(lane);
        let resolved = resolve_rack(&global, Some(&compiled), Some(0));
        let bpm = resolved.tempo_bpm.expect("the tempo lane resolves to BPM");
        assert!((bpm - 240.0).abs() < 1e-3, "lane BPM is 240, got {bpm}");
        assert_eq!(resolve_rack(&global, Some(&compiled), None).tempo_bpm, None);
        assert_eq!(resolve_rack(&global, None, Some(0)).tempo_bpm, None);

        // The block BPM reaches a synced delay's engine.set: a quarter note echoes at 12k samples at 240 BPM and
        // 24k at 120.
        let echo_at = |bpm: f32| -> usize {
            let mut spares = vec![Some(Delay::new(48_000.0, DELAY_SECONDS))];
            let mut engine =
                build_engine(EffectKind::Delay, 48_000.0, &mut spares).expect("a delay builds");
            let mut slot = ResolvedSlot {
                on: false,
                knobs: [
                    acid_core::delay::position_of(
                        acid_core::delay::Division::Quarter,
                        acid_core::delay::affordable(DELAY_SECONDS),
                    ),
                    0.0,
                    0.5,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ],
                switches: [false, false],
                mode: 0,
            };
            engine.set(&slot, bpm);
            slot.on = true;
            engine.set(&slot, bpm);
            let n = 30_000;
            let mut input = vec![0.0f32; n];
            input[0] = 1.0;
            let mut left = vec![0.0f32; n];
            let mut right = vec![0.0f32; n];
            engine.process(&input, &[], &mut left, &mut right, Beat::default());
            left.iter()
                .enumerate()
                .skip(50)
                .find(|(_, sample)| sample.abs() > 1e-5)
                .map(|(index, _)| index)
                .expect("the delay echoes")
        };
        let fast = echo_at(240.0);
        let slow = echo_at(120.0);
        assert!(
            (11_900..=12_100).contains(&fast),
            "a quarter at 240 BPM echoes after 12k samples: {fast}"
        );
        assert!(
            (23_900..=24_100).contains(&slow),
            "a quarter at 120 BPM echoes after 24k samples: {slow}"
        );
    }

    #[test]
    fn resolve_rack_carries_the_tempo_lane_as_bpm() {
        let rack = crate::device::Rack::from_saved(&crate::persist::SavedState::default());
        rack.set_tempo_bpm(120.0);
        let global = rack.global_arc();
        let mut compiled = crate::arrangement::CompiledSong::default();
        let mut lane =
            crate::automation::AutomationLane::new(crate::automation::AutomationTarget::Tempo);
        crate::automation::set_point(
            &mut lane.points,
            0,
            crate::automation::tempo_to_lane(240.0),
            crate::automation::Curve::Hold,
        );
        compiled.rack_automation.push(lane);
        let resolved = resolve_rack(&global, Some(&compiled), Some(0));
        let bpm = resolved.tempo_bpm.expect("the tempo lane resolves to BPM");
        assert!((bpm - 240.0).abs() < 1e-3, "lane BPM is 240, got {bpm}");
        assert_eq!(
            resolve_rack(&global, Some(&compiled), None).tempo_bpm,
            None,
            "no playback tick means the manual tempo applies"
        );
        assert_eq!(
            resolve_rack(&global, None, Some(0)).tempo_bpm,
            None,
            "no song means the manual tempo applies"
        );
    }

    #[test]
    fn a_mutator_engine_builds() {
        let mut spares: [Option<Delay>; 0] = [];
        let engine = build_engine(EffectKind::Mutator, 48_000.0, &mut spares)
            .expect("a mutator engine builds");
        assert_eq!(engine.kind(), EffectKind::Mutator);
        assert!(!engine.is_delay());
    }

    #[test]
    fn a_robot_engine_builds_and_refreshes_its_sample() {
        let mut spares: [Option<Delay>; 0] = [];
        let slot = EffectSlot::new(EffectKind::Robot);
        let mut engine =
            build_engine(EffectKind::Robot, 48_000.0, &mut spares).expect("a robot engine builds");
        assert_eq!(engine.kind(), EffectKind::Robot);
        assert!(!engine.is_delay());

        let mut seen = None;
        engine.refresh_sample(&slot, &mut seen);
        assert!(seen.is_none(), "an empty slot leaves no sample seen");
        let sample: Arc<[f32]> = Arc::from(vec![0.5f32; 32]);
        slot.set_sample(Some(Arc::clone(&sample)));
        engine.refresh_sample(&slot, &mut seen);
        assert!(
            seen.as_ref().is_some_and(|held| Arc::ptr_eq(held, &sample)),
            "the mixer remembers the slot's sample pointer"
        );
        slot.set_sample(None);
        engine.refresh_sample(&slot, &mut seen);
        assert!(seen.is_none(), "clearing the slot clears the engine's copy");
    }
}
