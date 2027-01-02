//! State shared between the UI thread and the audio thread.
//!
//! Everything here is either an atomic or a short-lived mutex the audio thread never touches, so the
//! audio callback can never be blocked by the user moving a knob.

use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering,
};
use std::sync::{Arc, Mutex};

use crate::ceazy_banks::CeazyVoice;
use crate::corgy_banks::CorgyVoice;
use crate::device::DeviceKind;
use crate::drum_dial::Dial;
use crate::effects::{EffectKind, Routing};
use crate::junior_banks::JuniorVoice;
use crate::notes::NoteQueue;
use crate::repeat_random_control;
use crate::song_key::{PitchSet, SongKey};
use crate::texzy_banks::TexzyVoice;
use crate::ui::randomise::RandomMode;
use crate::ui::scale::Scale;

pub use acid_core::chopper::ChopperStretch;

use crate::amp_env::AmpEnvControl;
use acid_core::adsr::AmpEnvSettings;
use acid_core::drums::{Drum, FilterKind, Kit, default_kit};
use acid_core::engine::DEFAULT_TUNING_KNOB;
use acid_core::junior::JuniorPatch;
use acid_core::lfo::{Dest, Setting, Shape, clamp_retrigger};
use acid_core::oscillator::Waveform;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::sampler::{LFOS, Patch, Tone};
use acid_core::voice::{
    DEFAULT_ACCENT_KNOB, DEFAULT_CUTOFF_KNOB, DEFAULT_DECAY_KNOB, DEFAULT_ENV_MOD_KNOB,
    DEFAULT_RESONANCE_KNOB,
};
use arc_swap::{ArcSwap, ArcSwapOption};
/// Tempo used until the sequencer owns one (Phase 05's `timing` module takes this over).
pub const DEFAULT_BPM: f32 = 130.0;

/// How many DX7 algorithms the `ALGO` selector chooses, derived from the core's routing table.
pub const ALGO_COUNT: usize = acid_core::fm::ALGORITHMS.len();

/// How many TEXZY algorithms the TEXZY `ALGO` selector chooses, derived from the core's routing table.
pub const TEXZY_ALGO_COUNT: usize = acid_core::texzy::ALGORITHMS.len();

/// Packs a drum edit mailbox: bit 63 valid, then the captured voice and the value/kind.
const DRUM_REQUEST_VALID: u64 = 1 << 63;

/// Number of effect slots on a device or the rack mixer.
pub const FX_SLOTS: usize = 2;
/// Knob positions every effect slot offers, whatever its kind — the nine a three-page effect can use, shared with
/// [`acid_core::effect::MAX_KNOBS`] so the slot and the trait cannot disagree.
pub const FX_KNOBS: usize = acid_core::effect::MAX_KNOBS;
/// Switch positions every effect slot offers.
pub const FX_SWITCHES: usize = 2;

/// One effect slot: what it is, whether it is on, and the controls every kind has a use for.
///
/// One shape for every kind is the point of the round. A slot always offers nine knob positions and two switches, so
/// choosing a different effect redraws the captions and changes what the knobs mean — it never moves a control, and a knob
/// keeps the position the hand left it at. A three-knob kind uses the first three and leaves the rest inert; the amp uses
/// six over two pages, and a three-page effect fills all nine. `FREE`/`SYNC` is the same idiom inside one kind: one knob,
/// two readings. `mode` is a byte for a kind whose spare key picks one of a catalogue's states rather than a bool.
///
/// Everything here is an atomic written by the panel or the MIDI thread and read by the mixer once a block, like the knobs
/// beside it.
#[derive(Debug)]
pub struct EffectSlot {
    /// The kind, as its index in [`EffectKind::ALL`] — the same number the file stores, so a slot on the face and a slot in
    /// the document cannot disagree.
    kind: AtomicU8,
    /// Where it sits, as its index in [`Routing::ALL`] — the same number the file stores. Every slot is a `Send` until a player
    /// says otherwise; the rack's two are never anything else, because they have no channel to sit in.
    routing: AtomicU8,
    /// The **device number** a compressor's detector listens to instead of its own sound; `0` is `SELF`, which is every slot's
    /// default. A number rather than a rack position because positions move when a device is dragged and numbers never do.
    sidechain: AtomicUsize,
    /// Where the key is taken from that track: `false` is **after** its fader (the tap the compressor round shipped, and every slot's
    /// default), `true` is **before** the fader. Neither tap sees the mute, so a muted source still keys.
    key_pre: AtomicBool,
    on: AtomicBool,
    knobs: [AtomicF32; FX_KNOBS],
    switches: [AtomicBool; FX_SWITCHES],
    /// A small state a kind's mode key cycles through; `0` for every kind that has none.
    mode: AtomicU8,
    /// The looped modulator a vocoder slot plays, if a sample is loaded. Written by the panel (after the file picker has
    /// decoded it) and read by the mixer once a block, which swaps the engine's copy only when the `Arc` pointer moves.
    sample: ArcSwap<Option<Arc<[f32]>>>,
    /// The stored name of the sample [`Self::sample`] holds, in the vocoder sample store under the data directory. Written
    /// beside `set_sample` by the face and restored from the file; the save writes this name rather than the samples.
    sample_name: ArcSwap<Option<Arc<str>>>,
}

impl EffectSlot {
    /// A slot of `kind`, switched off, with its nine knobs at the kind's launch positions.
    pub fn new(kind: EffectKind) -> Self {
        let launch = kind.launch();
        Self {
            kind: AtomicU8::new(kind.index() as u8),
            routing: AtomicU8::new(Routing::Send.index() as u8),
            sidechain: AtomicUsize::new(0),
            key_pre: AtomicBool::new(false),
            on: AtomicBool::new(false),
            knobs: std::array::from_fn(|index| AtomicF32::new(launch[index])),
            switches: [AtomicBool::new(false), AtomicBool::new(false)],
            mode: AtomicU8::new(0),
            sample: ArcSwap::from_pointee(None),
            sample_name: ArcSwap::from_pointee(None),
        }
    }

    pub fn kind(&self) -> EffectKind {
        EffectKind::from_index(self.kind.load(Ordering::Relaxed))
    }

    /// Change what this slot is. The knobs, the switches and the mode byte stay where the previous kind left them, which is
    /// what makes a pick a change of character rather than a reset — except `PUMP`, `AMP`, `ROBOT` and `MUTATOR`, whose
    /// controls return to their launch defaults so picking one lands on its own sound, not another kind's positions. The
    /// mixer cuts the outgoing effect's tail — see `Mixer::reconcile`.
    pub fn set_kind(&self, kind: EffectKind) {
        let previous = self.kind();
        self.kind.store(kind.index() as u8, Ordering::Relaxed);
        // A kind that resets does so on every pick *into* it, except a re-pick of itself — the hand's positions stay. The
        // old guard (`!previous.resets_knobs()`) broke the `PUMP`→`AMP` hop: both reset, so neither ever did, and a fresh
        // `AMP` picked over `PUMP` inherited knobs 3–5 — never editable on a three-knob kind — so `MASTER` was 0, i.e. silent.
        if kind.resets_knobs() && previous != kind {
            let launch = kind.launch();
            for (knob, value) in self.knobs.iter().zip(launch) {
                knob.set(value);
            }
            self.switches[0].store(false, Ordering::Relaxed);
            self.switches[1].store(false, Ordering::Relaxed);
            self.mode.store(0, Ordering::Relaxed);
        }
    }

    /// Where this slot's sound goes: beside the channel, or in it. Read once a block by the mixer, like the kind.
    pub fn routing(&self) -> Routing {
        Routing::from_index(self.routing.load(Ordering::Relaxed))
    }

    /// Where this slot actually plays. A `PUMP` is a channel duck: a parallel copy beside the dry cannot duck the dry, so on a
    /// track it always sits in the channel and its send knob is the wet/dry mix, whatever routing byte an older session left
    /// behind. The stored routing is kept for the next kind picked into the slot.
    pub fn play_routing(&self) -> Routing {
        match self.kind() {
            EffectKind::Pump | EffectKind::Vocoder | EffectKind::Robot => Routing::Insert,
            EffectKind::Reverb
            | EffectKind::Delay
            | EffectKind::Chorus
            | EffectKind::Drive
            | EffectKind::Phaser
            | EffectKind::Crush
            | EffectKind::Compressor
            | EffectKind::Amp
            | EffectKind::Mutator
            | EffectKind::MidiDelay
            | EffectKind::Chord
            | EffectKind::Arpeggiator => self.routing(),
        }
    }

    /// Move the slot between the two paths. The engine is not cleared: the mixer blends it from one destination to the other over
    /// its mute's ramp, so a tail the player was hearing carries on instead of being cut. The rack's two slots are never written
    /// this way by the face — the card offers no key on a GLOBAL row — and `sanitize` repairs a file that tries.
    pub fn set_routing(&self, routing: Routing) {
        self.routing.store(routing.index() as u8, Ordering::Relaxed);
    }

    /// Which track this slot's detector listens to: `0` is `SELF` — its own sound, and every slot's default.
    pub fn sidechain(&self) -> usize {
        self.sidechain.load(Ordering::Relaxed)
    }

    /// Key this slot's compressor to another track, by that track's **device number**; `0` puts it back on itself. The source is
    /// resolved against the live rack when it is read, so a number nobody owns means `SELF` and never silence.
    pub fn set_sidechain(&self, source: usize) {
        self.sidechain.store(source, Ordering::Relaxed);
    }

    /// Where the key is taken from the track [`Self::sidechain`] names: `false` is **after** that track's fader — the tap every slot had
    /// before this existed — and `true` is **before** the fader, so a fader move does not take the key with it.
    ///
    /// Neither tap sees the mute: a muted source still keys, so a modulation source does not have to be heard.
    pub fn key_pre(&self) -> bool {
        self.key_pre.load(Ordering::Relaxed)
    }

    /// Take this slot's key before its source's fader, or put it back after it. One byte, and the face, the tip and the mixer all read it.
    pub fn set_key_pre(&self, pre: bool) {
        self.key_pre.store(pre, Ordering::Relaxed);
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    pub fn knob(&self, index: usize) -> f32 {
        self.knobs[index].get()
    }

    pub fn set_knob(&self, index: usize, value: f32) {
        self.knobs[index].set(value.clamp(0.0, 1.0));
    }

    /// The two spare keys' states. A kind that has no switch for one of them never reads it.
    pub fn switch(&self, index: usize) -> bool {
        self.switches[index].load(Ordering::Relaxed)
    }

    pub fn set_switch(&self, index: usize, value: bool) {
        self.switches[index].store(value, Ordering::Relaxed);
    }

    /// The slot's mode byte: the state a kind's cycling key selects, `0` when its kind does not use one.
    pub fn mode(&self) -> u8 {
        self.mode.load(Ordering::Relaxed)
    }

    pub fn set_mode(&self, mode: u8) {
        self.mode.store(mode, Ordering::Relaxed);
    }

    /// The looped modulator a vocoder or robot slot plays, if one is loaded. A clone of the `Arc`, not of the samples.
    pub fn sample(&self) -> Option<Arc<[f32]>> {
        self.sample.load().as_ref().clone()
    }

    /// Publish a decoded modulator sample for this slot, or clear it with `None`.
    pub fn set_sample(&self, sample: Option<Arc<[f32]>>) {
        self.sample.store(Arc::new(sample));
    }

    /// The stored name of the modulator sample this slot holds, if one has been named. A clone of the `Arc`, not of the
    /// string; `None` when no sample has been named yet. `VOCODER` and `ROBOT` share the field and its sample store.
    pub fn sample_name(&self) -> Option<Arc<str>> {
        self.sample_name.load().as_ref().clone()
    }

    /// Name the modulator sample this slot holds, for the save to write, or clear the name with `None`.
    pub fn set_sample_name(&self, name: Option<Arc<str>>) {
        self.sample_name.store(Arc::new(name));
    }
}

impl Default for EffectSlot {
    /// A fresh slot is a room: the first kind, and the one every song before the picker opened on.
    fn default() -> Self {
        Self::new(EffectKind::Reverb)
    }
}

/// Default master volume knob position.
pub const DEFAULT_VOLUME: f32 = 0.8;
/// The one answer to "is this sidechain source still one of ours": a source that names no device in `numbers`, or that is the owner's
/// own number, is `0` — which is `SELF`.
///
/// One function with three callers — the file's repair, the mixer's resolution and a removal's repair — because those three must not
/// answer it differently: a file that keeps a key the rack has lost and a face that still lights it is the "hidden setting" a sidechain
/// must never be.
pub fn a_live_source(source: usize, numbers: &[usize], own: Option<usize>) -> usize {
    if source == 0 || Some(source) == own || !numbers.contains(&source) {
        0
    } else {
        source
    }
}

/// An `f32` behind an atomic, for knobs read by the audio thread once per block.
#[derive(Debug, Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(value: f32) -> Self {
        Self(AtomicU32::new(value.to_bits()))
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// Controller take-over state for one learnable control: the last value a controller sent, and whether it owns the knob.
///
/// Two atomics rather than one packed word: the flag would have to hide inside the value's bits, and that trick costs
/// more in reading than the four bytes it saves.
#[derive(Debug)]
pub struct Pickup {
    /// The last value the controller sent, as f32 bits; `u32::MAX` until it sends one, because `0.0` is a real value.
    last: AtomicU32,
    /// True once the controller has reached the knob and may turn it.
    engaged: AtomicBool,
}

impl Pickup {
    pub const fn new() -> Self {
        Self {
            last: AtomicU32::new(u32::MAX),
            engaged: AtomicBool::new(false),
        }
    }

    pub fn last(&self) -> Option<f32> {
        match self.last.load(Ordering::Relaxed) {
            u32::MAX => None,
            bits => Some(f32::from_bits(bits)),
        }
    }

    pub fn engaged(&self) -> bool {
        self.engaged.load(Ordering::Relaxed)
    }

    /// Remember what the controller just sent, and whether that took the knob.
    pub fn record(&self, sent: f32, engaged: bool) {
        self.last.store(sent.to_bits(), Ordering::Relaxed);
        self.engaged.store(engaged, Ordering::Relaxed);
    }

    /// Forget the controller's last position and engagement, so a replaced map waits for pickup again.
    pub fn reset(&self) {
        self.last.store(u32::MAX, Ordering::Relaxed);
        self.engaged.store(false, Ordering::Relaxed);
    }
}

impl Default for Pickup {
    fn default() -> Self {
        Self::new()
    }
}

/// What the audio stream is doing, for the panel's status line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AudioStatus {
    Starting,
    Running { device: String, sample_rate: u32 },
    Failed { reason: String },
}
/// Every control in one `Copy` value: what the audio callback reads once per block.
#[derive(Copy, Clone, Debug)]
pub struct Parameters {
    pub waveform: Waveform,
    pub tuning: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub env_mod: f32,
    pub decay: f32,
    pub accent: f32,
    pub tempo_bpm: f32,
    pub swing: f32,
    pub transport: crate::device::Transport,
    /// The direction this device's line runs in — asked for, and taken at the bar line.
    pub reversed: bool,
    /// This device's performance transpose, on top of the saved TUNING knob. Deliberately not part of the patch.
    /// The sampler's two LFOs: rate, shape, one destination, depth and retrigger interval each. Flat on every other kind,
    /// and a sampler's own — they are the machine's, not the patch's.
    pub lfos: [Setting; LFOS],
    /// The sampler's `ZONE` selector: which zone a key outside the patch's map falls back to. Zero on every other kind.
    pub zone: u8,
    /// The two track slots as MIDI settings, built once per block from the slot catalogue; `None` for audio/off.
    pub midi_fx: [Option<acid_core::midi_fx::Setting>; 2],
    pub transpose: i32,
    /// The FM machine's `ALGO` selector, `0..31`.
    pub fm_algo: u8,
    /// The TEXZY machine's `ALGO` selector, `0..7`.
    pub texzy_algo: u8,
    /// The machine's ADSR amp envelope, in knob positions.
    pub amp_env: AmpEnvSettings,
}

impl Parameters {
    /// Apply automated overrides over the manual snapshot, leaving every absent field alone.
    pub fn apply_overrides(&mut self, overrides: &crate::automation::DeviceOverrides) {
        for knob in crate::knobs::Knob::ALL {
            if matches!(knob.kind(), crate::knobs::Kind::Dial)
                && let Some(value) = overrides.knob(knob)
            {
                knob.apply_parameter(self, value);
            }
        }
        if let Some(swing) = overrides.swing {
            self.swing = swing;
        }
    }
}

/// One LFO's six controls, as atomics: the panel writes them and the audio thread reads them once per block.
///
/// A struct rather than six parallel arrays on [`SharedState`], so "which shape is LFO 1's" is one field of one value
/// and a re-statement of the six cannot mix two LFOs' numbers. [`crate::state::SharedState::lfo`] is the only reader.
#[derive(Debug)]
pub struct LfoParams {
    rate: AtomicF32,
    /// `Shape::index()`.
    shape: AtomicU8,
    /// `Dest::index()`.
    dest: AtomicU8,
    depth: AtomicF32,
    /// Whole clock steps between phase resets; `RETRIGGER_OFF` is free-running.
    retrigger: AtomicU8,
    /// Whether this LFO modulates anything; off zeroes its output while its phase keeps running.
    on: AtomicBool,
}

impl LfoParams {
    fn new(setting: Setting) -> Self {
        Self {
            rate: AtomicF32::new(setting.rate),
            shape: AtomicU8::new(setting.shape.index() as u8),
            dest: AtomicU8::new(setting.dest.index() as u8),
            depth: AtomicF32::new(setting.depth),
            retrigger: AtomicU8::new(clamp_retrigger(setting.retrigger)),
            on: AtomicBool::new(setting.on),
        }
    }

    /// The six controls, as the machine takes them. The catalogue owns both byte fields, so a file from a newer build
    /// naming a shape or a destination this one does not have reads as the catalogue's last entry rather than panicking.
    fn get(&self) -> Setting {
        Setting {
            rate: self.rate.get(),
            shape: Shape::from_index(usize::from(self.shape.load(Ordering::Relaxed))),
            dest: Dest::from_index(usize::from(self.dest.load(Ordering::Relaxed))),
            depth: self.depth.get(),
            retrigger: clamp_retrigger(self.retrigger.load(Ordering::Relaxed)),
            on: self.on.load(Ordering::Relaxed),
        }
    }

    fn set(&self, setting: Setting) {
        self.rate.set(setting.rate);
        self.shape
            .store(setting.shape.index() as u8, Ordering::Relaxed);
        self.dest
            .store(setting.dest.index() as u8, Ordering::Relaxed);
        self.depth.set(setting.depth);
        self.retrigger
            .store(clamp_retrigger(setting.retrigger), Ordering::Relaxed);
        self.on.store(setting.on, Ordering::Relaxed);
    }
}

/// One machine's four amp-envelope controls, as atomics read once per block by the audio thread.
#[derive(Debug)]
pub struct AmpEnvParams {
    attack: AtomicF32,
    decay: AtomicF32,
    sustain: AtomicF32,
    release: AtomicF32,
}

impl AmpEnvParams {
    fn new(settings: AmpEnvSettings) -> Self {
        Self {
            attack: AtomicF32::new(settings.attack),
            decay: AtomicF32::new(settings.decay),
            sustain: AtomicF32::new(settings.sustain),
            release: AtomicF32::new(settings.release),
        }
    }

    fn get(&self) -> AmpEnvSettings {
        AmpEnvSettings {
            attack: self.attack.get(),
            decay: self.decay.get(),
            sustain: self.sustain.get(),
            release: self.release.get(),
        }
    }

    fn set(&self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        self.attack.set(settings.attack);
        self.decay.set(settings.decay);
        self.sustain.set(settings.sustain);
        self.release.set(settings.release);
    }

    fn control(&self, control: AmpEnvControl) -> f32 {
        match control {
            AmpEnvControl::Attack => self.attack.get(),
            AmpEnvControl::Decay => self.decay.get(),
            AmpEnvControl::Sustain => self.sustain.get(),
            AmpEnvControl::Release => self.release.get(),
        }
    }

    fn set_control(&self, control: AmpEnvControl, value: f32) {
        let value = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match control {
            AmpEnvControl::Attack => self.attack.set(value),
            AmpEnvControl::Decay => self.decay.set(value),
            AmpEnvControl::Sustain => self.sustain.set(value),
            AmpEnvControl::Release => self.release.set(value),
        }
    }
}

/// How many notes one device can hold at once: two hands, and a sequence's own note on top of them.
pub const NOTE_SLOTS: usize = 8;

/// The empty slot in [`Notes`]. `0xFF` is not a MIDI note, so it cannot be mistaken for one.
const NO_NOTE: u8 = 0xFF;
/// The low seven bits of a velocity slot carry the velocity.
const VELOCITY_MASK: u8 = 0x7F;
/// The top bit marks an accented live note (MIDI velocity at or above the accent threshold).
const ACCENT_BIT: u8 = 0x80;

/// The notes a device is holding, up to [`NOTE_SLOTS`], with a version that says whether anything moved.
///
/// Lock-free and allocation-free: the MIDI thread presses and releases, the audio thread reads [`Notes::last`] or
/// [`Notes::iter`], and neither waits. The slots are written round-robin from a free-running cursor, so the slot *at* the
/// cursor is the oldest held note and a ninth press takes it — one ring instead of a second table of ages.
pub struct Notes {
    /// The note this slot plays, or `NO_NOTE` when the slot is empty.
    slots: [AtomicU8; NOTE_SLOTS],
    /// Paired with `slots` by index: the raw key or note that started this slot. Presses may map an origin onto a
    /// different played note (song-key snapping); releases name the origin, so a key change while a note is held can
    /// never strand it.
    origins: [AtomicU8; NOTE_SLOTS],
    /// Paired with `slots` by index: velocity in the low seven bits, accent in the top bit.
    velocities: [AtomicU8; NOTE_SLOTS],
    /// Where the next press lands. Free-running and masked on use, like [`NoteQueue`]'s indices.
    next: AtomicU32,
    /// Bumped once per real change. A reader that sees the same version as last block does no work at all.
    version: AtomicU32,
}

impl Notes {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| AtomicU8::new(NO_NOTE)),
            origins: std::array::from_fn(|_| AtomicU8::new(NO_NOTE)),
            velocities: std::array::from_fn(|_| AtomicU8::new(0)),
            next: AtomicU32::new(0),
            version: AtomicU32::new(0),
        }
    }

    /// Hold `midi` at the default keyboard velocity, without an accent. The note is its own origin.
    pub fn press(&self, midi: u8) {
        self.press_mapped(midi, midi);
    }

    /// Hold `played` on behalf of the raw `origin` key at the default keyboard velocity, without an accent.
    pub fn press_mapped(&self, origin: u8, played: u8) {
        self.press_packed(origin, played, acid_core::pattern::DEFAULT_VELOCITY);
    }

    /// Hold `midi` at `velocity`; MIDI's accent threshold marks the stored note as accented. The note is its own origin.
    pub fn press_with_velocity(&self, midi: u8, velocity: u8) {
        self.press_with_velocity_mapped(midi, midi, velocity);
    }

    /// Hold `played` on behalf of the raw `origin` key at `velocity`; MIDI's accent threshold marks the stored note as
    /// accented.
    pub fn press_with_velocity_mapped(&self, origin: u8, played: u8, velocity: u8) {
        let velocity = velocity.min(127);
        let accent = if velocity >= acid_core::midi_fx::ACCENT_VELOCITY_THRESHOLD {
            ACCENT_BIT
        } else {
            0
        };
        self.press_packed(origin, played, velocity | accent);
    }

    fn press_packed(&self, origin: u8, played: u8, packed: u8) {
        if played == NO_NOTE
            || self.iter().any(|held| held == played)
            || self.played_for_origin(origin).is_some()
        {
            return;
        }
        let cursor = self.next.load(Ordering::Relaxed);
        let index = Self::index(cursor);
        self.slots[index].store(played, Ordering::Relaxed);
        self.origins[index].store(origin, Ordering::Relaxed);
        self.velocities[index].store(packed, Ordering::Relaxed);
        self.next.store(cursor.wrapping_add(1), Ordering::Relaxed);
        // `Release` pairs with the reader's `Acquire`: the slots are written before the version that announces them.
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Let the slot pressed by `origin` go, returning the note it was actually playing. A note that was never held
    /// changes nothing, so a stray note-off cannot wake the audio thread.
    pub fn release_origin(&self, origin: u8) -> Option<u8> {
        for index in 0..NOTE_SLOTS {
            if self.origins[index].load(Ordering::Relaxed) == origin {
                let played = self.slots[index].load(Ordering::Relaxed);
                self.slots[index].store(NO_NOTE, Ordering::Relaxed);
                self.origins[index].store(NO_NOTE, Ordering::Relaxed);
                self.velocities[index].store(0, Ordering::Relaxed);
                self.version.fetch_add(1, Ordering::Release);
                return (played != NO_NOTE).then_some(played);
            }
        }
        None
    }

    /// Let `origin` go. One-argument form for callers that do not need the played note back.
    pub fn release(&self, origin: u8) {
        self.release_origin(origin);
    }

    /// The note the slot pressed by `origin` is playing, while it is still held.
    pub fn played_for_origin(&self, origin: u8) -> Option<u8> {
        (0..NOTE_SLOTS)
            .find(|index| self.origins[*index].load(Ordering::Relaxed) == origin)
            .map(|index| self.slots[index].load(Ordering::Relaxed))
            .filter(|played| *played != NO_NOTE)
    }

    /// Let everything go: a window that lost the focus will never deliver its releases.
    pub fn release_all(&self) {
        let mut changed = false;
        for index in 0..NOTE_SLOTS {
            if self.slots[index].swap(NO_NOTE, Ordering::Relaxed) != NO_NOTE {
                changed = true;
            }
            self.origins[index].store(NO_NOTE, Ordering::Relaxed);
            self.velocities[index].store(0, Ordering::Relaxed);
        }
        if changed {
            self.version.fetch_add(1, Ordering::Release);
        }
    }

    /// The note to play on a machine that plays one at a time: the newest that is still held.
    pub fn last(&self) -> Option<u8> {
        self.last_with_velocity().map(|(note, _)| note)
    }

    /// The newest held note together with its velocity.
    pub fn last_with_velocity(&self) -> Option<(u8, u8)> {
        let cursor = self.next.load(Ordering::Acquire);
        for step in 1..=NOTE_SLOTS as u32 {
            let index = Self::index(cursor.wrapping_sub(step));
            let value = self.slots[index].load(Ordering::Relaxed);
            if value != NO_NOTE {
                return Some((value, self.velocity_at(index)));
            }
        }
        None
    }

    /// Every held note, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        self.iter_with_velocity().map(|(note, _)| note)
    }

    /// Every held note with its velocity, oldest first.
    pub fn iter_with_velocity(&self) -> impl Iterator<Item = (u8, u8)> + '_ {
        let cursor = self.next.load(Ordering::Acquire);
        (0..NOTE_SLOTS as u32).filter_map(move |step| {
            let index = Self::index(cursor.wrapping_add(step));
            let value = self.slots[index].load(Ordering::Relaxed);
            (value != NO_NOTE).then(|| (value, self.velocity_at(index)))
        })
    }

    /// `midi`'s velocity while held, or `None` when it is not.
    pub fn velocity(&self, midi: u8) -> Option<u8> {
        self.slot_of(midi).map(|index| self.velocity_at(index))
    }

    /// Whether `midi` is held with an accent, `false` when it is not held.
    pub fn accent(&self, midi: u8) -> bool {
        self.slot_of(midi)
            .is_some_and(|index| self.velocities[index].load(Ordering::Relaxed) & ACCENT_BIT != 0)
    }

    fn slot_of(&self, midi: u8) -> Option<usize> {
        (0..NOTE_SLOTS).find(|index| self.slots[*index].load(Ordering::Relaxed) == midi)
    }

    fn velocity_at(&self, index: usize) -> u8 {
        self.velocities[index].load(Ordering::Relaxed) & VELOCITY_MASK
    }

    /// Whether nothing is held. One `last` scan, so a caller need not allocate to ask.
    pub fn is_empty(&self) -> bool {
        self.last().is_none()
    }

    /// Changes whenever the set does. Cheap enough to read every block.
    pub fn version(&self) -> u32 {
        self.version.load(Ordering::Acquire)
    }

    fn index(cursor: u32) -> usize {
        (cursor as usize) % NOTE_SLOTS
    }
}

impl Default for Notes {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Notes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Notes({:?})", self.iter().collect::<Vec<_>>())
    }
}
/// The sound a RE-PLAYER device plays: the stored WAV's name, its decoded samples and their length in seconds.
///
/// One `Arc` so the UI thread, the save path and the audio renderer all name the same sample, and a swap is one pointer
/// change: the renderer compares the `Arc` per block and never reloads a file on the audio thread.
#[derive(Debug)]
pub struct RePlayerSound {
    pub name: String,
    pub sample: Arc<[f32]>,
    pub duration_seconds: f32,
}

/// The CHOPPER's launch values: `NORM` speed, `REPEAT RANDOM` off, `AMOUNT` at a quarter and `STRETCH` off.
pub const DEFAULT_CHOPPER_SPEED: u8 = 1;
pub const DEFAULT_CHOPPER_AMOUNT: f32 = 0.25;
/// The sample players' and CHOPPER's `STRETCH` launch value: off.
pub const DEFAULT_STRETCH: bool = false;
/// The CHOPPER's launch value for `STRETCH`, aliased to the shared sample-player flag.
pub const DEFAULT_CHOPPER_STRETCH: bool = DEFAULT_STRETCH;
/// The pitched sample players' launch stretch quality: `true` is `LIVE` (WSOLA), so existing sessions keep today's sound.
pub const DEFAULT_SAMPLE_LIVE: bool = true;
/// The CHOPPER's launch quality: `false` is `HI-Q` (the prepared Signalsmith rendition), `true` is `LIVE` (WSOLA).
pub const DEFAULT_CHOPPER_LIVE: bool = false;

/// The launch stretch quality for `kind`: `LIVE` on the three pitched sample players, `HI-Q` on the CHOPPER, and
/// `HI-Q` (false) on every kind that has no `STRETCH` quality.
pub fn default_stretch_live(kind: DeviceKind) -> bool {
    match kind {
        DeviceKind::Sampler | DeviceKind::PolySampler | DeviceKind::RePlayer => DEFAULT_SAMPLE_LIVE,
        DeviceKind::Chopper => DEFAULT_CHOPPER_LIVE,
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy => false,
    }
}

/// One CHOPPER break: its name, its decoded samples, the bar markers in seconds and the prepared stretch rendition.
///
/// One `Arc` so the UI thread, the save path and the audio renderer all see one break and one marker span, and a swap
/// is one pointer change: the renderer compares the `Arc` per block and never decodes a file on the audio thread.
#[derive(Debug)]
pub struct ChopperBreak {
    /// The break's name in the break store; empty when the device has no break.
    pub name: String,
    /// The break's decoded samples at the current rate; empty until the frame that knows the rate decodes it.
    pub sample: Arc<[f32]>,
    /// The bar's `START` marker in seconds.
    pub bar_start: f32,
    /// The bar's `END` marker in seconds; `0.0` means the whole sample.
    pub bar_end: f32,
    /// The prepared stretch rendition of `sample`, when `STRETCH` asked for it; `None` until the UI thread prepares
    /// it, and it is refreshed on a tempo/`SPEED`/`TUNING`/`TRANS` change and dropped on a break swap or rate change.
    pub stretch: Option<Arc<ChopperStretch>>,
}

impl Default for ChopperBreak {
    fn default() -> Self {
        Self {
            name: String::new(),
            sample: Arc::from(Vec::new()),
            bar_start: 0.0,
            bar_end: 0.0,
            stretch: None,
        }
    }
}

/// A CHOPPER marker in seconds, finite and non-negative: a bad number lands on `0.0`, which is a valid marker (`bar_end`
/// at zero meaning the whole sample) rather than an unplayable span.
pub(crate) fn chopper_marker(seconds: f32) -> f32 {
    if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    }
}

/// The seam between the two threads.
///
/// Every knob is an atomic read once per audio block; the pattern lives behind an `ArcSwap`, so an edit on
/// the UI thread publishes a new `Arc` and the audio thread's `load` never waits. `status` is a mutex, but
/// only the UI thread touches it.
#[derive(Debug)]
pub struct SharedState {
    /// Which machine this state drives. Chosen when the device is made and never changed, so the audio thread can build the
    /// right machine from the state alone — which is all an [`crate::audio::renderer::AudioRenderer`] is given. **The state
    /// does not carry it:** the kind is the device's, written per machine as `SavedDevice::kind` and read back by
    /// `DeviceKind::from_name`, so one state never has to say what it is to be loaded as.
    ///
    /// **The one answer to "what kind is this device".** `Device` keeps no field of its own beside this one — `Device::kind`
    /// reads it — so a device's face and its sound cannot disagree about which machine it is.
    pub kind: DeviceKind,
    /// The state this device is in. A device in a rack mirrors the rack's — `Rack::sync_transport` is its only writer — and
    /// a device on its own (every test, and the audio crate's own harness) owns its transport and moves it itself.
    pub transport: AtomicU8,
    /// A direction asked for: the engine's sequencer takes it at the bar line, so this is a request the audio thread reads.
    pub reversed: AtomicBool,
    /// The direction the sequencer is **playing**, published by the renderer each block. `reversed` is what the player asked
    /// for and a running line takes it at the bar line; this is what came of it. The panel draws its playhead from this one,
    /// because a marker on the request would jump a bar ahead of the sound. Never saved.
    pub reverse_active: AtomicBool,
    /// This device's performance transpose. Its own, never fanned out from another device, and never saved.
    pub transpose: std::sync::atomic::AtomicI32,
    /// True when the player has muted this device. A gain, not a stop: the audio thread reads it once per block and the
    /// sequencer keeps running underneath, so unmuting rejoins on the beat instead of restarting the pattern.
    pub mute: AtomicBool,
    /// Whether the rack has any solo active, and whether this device is in the rack's solo chain. Both false when no
    /// solo is on.
    pub solo_active: AtomicBool,
    pub solo_me: AtomicBool,
    /// Step the transport is on, `0..pattern.len()`, published by the audio thread for the LEDs.
    pub position: AtomicUsize,
    /// Whether a tempo was written by something other than the panel since the panel last looked. The learned tempo fader
    /// writes the cell from the MIDI thread and cannot touch panel state, and the tempo is in the save file: the panel takes
    /// this once a frame and marks the session unsaved, so a fader-moved tempo is written by `AUTOSAVE` like a key-moved one.
    pub tempo_written: AtomicBool,
    /// The tempo this state's engine follows. In a rack it is the rack's own cell — the same `Arc` in every device — so the
    /// panel, the MIDI thread and the fan-out-free engines all read and write one atomic. A state built on its own owns one.
    pub tempo_bpm: Arc<AtomicF32>,
    pub swing: AtomicF32,
    /// `0` = saw, `1` = square.
    pub waveform: AtomicUsize,
    pub tuning: AtomicF32,
    pub cutoff: AtomicF32,
    pub resonance: AtomicF32,
    pub env_mod: AtomicF32,
    pub decay: AtomicF32,
    pub accent: AtomicF32,
    /// The machine's ADSR amp envelope. Unused by acid and drums.
    pub amp_env: AmpEnvParams,
    pub volume: AtomicF32,
    /// Where this device sits in the stereo image: −1 hard left, 0 centre, +1 hard right. Mirrors a strip's `PAN`, and is the
    /// mixer's `pan_gains` input — unity in both channels at centre, so a song that has never touched it does not move.
    pub pan: AtomicF32,
    /// The peak of this strip's last block, after the mute and before the pan — what a meter draws. Written by the mixer,
    /// once per block; the panel applies the fall-off, so the ballistics cost the audio thread nothing.
    pub peak: AtomicF32,
    /// This strip's two effect slots, in the band's order: `slots[0]` is the left column and `slots[1]` the middle one. Each is
    /// a kind, an `ON`, three knob positions and two switches — one shape for every kind, so a pick changes the words and not
    /// the face.
    pub slots: [EffectSlot; 2],
    /// How much of this strip goes into the rack's first slot, `0.0..=1.0`, taken where `sends_pre` says. The rack's effect is
    /// fully wet, so this knob *is* that effect's mix.
    pub global_sends: [AtomicF32; 2],
    /// Whether **this strip's sends** are taken before its fader and after its mute (`true`) or after both (`false`).
    ///
    /// One switch for all four sends, because the strip has room for one pair of keys. `PRE` is *before the fader*, so a fader
    /// move does not take a send with it, and *after the mute*, because a muted strip is a strip nobody hears and it feeds
    /// nothing.
    pub sends_pre: AtomicBool,
    /// How much of this strip goes into its own slot `0` and slot `1`, `0.0..=1.0` each, taken where `sends_pre` says. Both
    /// slots' effects are fully wet, so the send *is* the mix.
    pub sends: [AtomicF32; 2],
    /// This strip's EQ: whether it is on, and its three gains as knob positions. `0.5` is 0 dB and is the launch
    /// position, so a session that has never touched them is filtered by nothing — the bands at the centre are a bypass,
    /// not a very small EQ.
    pub eq_on: AtomicBool,
    pub eq_low: AtomicF32,
    pub eq_mid: AtomicF32,
    pub eq_high: AtomicF32,
    /// The notes something is holding — a MIDI keyboard's, or the computer keyboard's — up to [`NOTE_SLOTS`] at once.
    ///
    /// One set per device rather than one note: a monophonic machine reads [`Notes::last`] out of it and is exactly the one
    /// note it always was, while a polyphonic one reads all of them. The MIDI thread writes it; the audio thread reads it.
    pub notes: Notes,
    /// True when the held note was struck hard enough to accent.
    pub midi_accent: AtomicBool,
    /// A free-running count of external MIDI messages addressed to this device. The MIDI thread increments it
    /// once per delivered note or matched mapped controller; the UI reads it to flash the device's activity lamp.
    pub midi_activity: AtomicU64,
    /// How hard the held note was struck, `0..=127`. The audition plays at this velocity, so what the player hears is
    /// what the step will carry.
    pub midi_velocity: AtomicU32,
    /// The computer keyboard's octave offset, `-2..=2`.
    pub octave: AtomicI32,
    /// Which of the 64 patterns is playing, `0..64`. `main` owns the bank, so it keeps this in step; the MIDI thread
    /// only reads it, to know which bank a pattern message is pointing into.
    pub pattern_index: AtomicI32,
    /// The pattern a learned controller has selected, `0..64`, or `-1` when the selection follows the sound. A pending
    /// swap lives here for one bar, so the pickup can measure against what the fader is holding.
    pub pattern_selected: AtomicI32,
    /// A pattern a controller asked for, as an absolute number; `-1` when there is nothing to do. The MIDI thread may
    /// not touch the bank, so it leaves this and `main` drains it.
    pub pattern_request: AtomicI32,
    /// The MIDI notes the panel has not placed yet, oldest first. A queue rather than one slot: two notes can land
    /// inside a single frame, and the later one must not overwrite the earlier one's pitch or velocity.
    pub waiting: NoteQueue,
    /// The note events waiting for a recorder: on/off with the tick they arrived at.
    pub record_events: crate::notes::RecordQueue,
    pub pattern: ArcSwap<Pattern>,
    /// Clip envelopes for the selected bank slot: what pattern-source playback reads.
    pub clip_envelopes: ArcSwap<Vec<crate::automation::ClipEnvelope>>,
    /// The kit this device plays. A whole kit is swapped at once, so the audio thread reads one kit or the next and never a
    /// voice table with half of a load applied to it.
    pub kit: ArcSwap<Kit>,
    /// The patch a sampler plays. A whole patch is swapped at once, as a kit is, so the audio thread reads one patch or the
    /// next and never a half-resolved zone table. `None` until the frame that knows the sample rate compiles the first one.
    pub patch: ArcSwapOption<Patch>,
    /// The FM voice a `DeviceKind::Fm` device plays (independent of the sampler's sample patch).
    pub fm_patch: ArcSwapOption<acid_core::fm::FmPatch>,
    /// The FM voice this device is meant to play, by bank and name, until the UI thread resolves it.
    want_fm_patch: Mutex<Option<crate::fm_banks::FmVoice>>,
    /// The bank-qualified FM voice last published into `fm_patch`; saved documents keep its bank.
    fm_voice: Mutex<Option<crate::fm_banks::FmVoice>>,
    /// The Junior patch a `DeviceKind::Junior` device plays (the Junior voice is its own patch, like FM's).
    pub junior_patch: ArcSwapOption<JuniorPatch>,
    /// The Junior voice this device is meant to play, by bank and name, until the UI thread resolves it.
    want_junior_patch: Mutex<Option<JuniorVoice>>,
    /// The bank-qualified Junior voice last published into `junior_patch`; saved documents keep its bank.
    junior_voice: Mutex<Option<JuniorVoice>>,
    /// The TEXZY patch a `DeviceKind::Texzy` device plays (the TEXZY voice is its own patch, like FM's and Junior's).
    pub texzy_patch: ArcSwapOption<acid_core::texzy::TexzyPatch>,
    /// The TEXZY voice this device is meant to play, by bank and name, until the UI thread resolves it.
    want_texzy_patch: Mutex<Option<TexzyVoice>>,
    /// The bank-qualified TEXZY voice last published into `texzy_patch`; saved documents keep its bank.
    texzy_voice: Mutex<Option<TexzyVoice>>,
    /// The CEAZY patch a `DeviceKind::Ceazy` device plays (the CEAZY voice is its own patch, like FM's, Junior's and TEXZY's).
    pub ceazy_patch: ArcSwapOption<acid_core::ceazy::CeazyPatch>,
    /// The CEAZY voice this device is meant to play, by bank and name, until the UI thread resolves it.
    want_ceazy_patch: Mutex<Option<CeazyVoice>>,
    /// The bank-qualified CEAZY voice last published into `ceazy_patch`; saved documents keep its bank.
    ceazy_voice: Mutex<Option<CeazyVoice>>,
    /// The CORGY patch a `DeviceKind::Corgy` device plays (the CORGY voice is its own patch, like CEAZY's).
    pub corgy_patch: ArcSwapOption<acid_core::corgy::CorgyPatch>,
    /// The CORGY voice this device is meant to play, by bank and name, until the UI thread resolves it.
    want_corgy_patch: Mutex<Option<CorgyVoice>>,
    /// The bank-qualified CORGY voice last published into `corgy_patch`; saved documents keep its bank.
    corgy_voice: Mutex<Option<CorgyVoice>>,
    /// The decoded CORGY sample bank this device plays, published once the sample rate is known.
    pub corgy_bank: ArcSwapOption<acid_core::corgy::CorgyBank>,
    /// The RE-PLAYER's one sample, named and length-stamped. `None` until a file is loaded: a new device is silent.
    replayer: ArcSwapOption<RePlayerSound>,
    /// The sample name this device is meant to play, until the frame that knows the rate decodes it.
    want_replayer_sound: Mutex<Option<String>>,
    /// The RE-PLAYER's `START` offset in seconds, clamped finite and non-negative; the machine clamps to the sample.
    pub replayer_start: AtomicF32,
    /// Whether a RE-PLAYER key tracks pitch; on by default.
    pub replayer_repitch: AtomicBool,
    /// Whether a new note restarts the sample at `START`; on by default.
    pub replayer_restart: AtomicBool,
    /// The CHOPPER's break and bar markers. One `Arc` swapped at once, so the audio thread reads one break or the next.
    chopper_break: ArcSwap<ChopperBreak>,
    /// The break name this device is meant to play, until the frame that knows the rate decodes it.
    want_chopper_break: Mutex<Option<String>>,
    /// The CHOPPER's `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
    pub chopper_speed: AtomicU8,
    /// Whether pitch-preserving `STRETCH` is on for this device's sample player (or the CHOPPER); off by default.
    pub stretch: AtomicBool,
    /// Whether this device's `STRETCH` uses the live WSOLA engine (`true`, `LIVE`) or the spectral/prepared `HI-Q`
    /// engine (`false`). `LIVE` by default on the three pitched sample players and `HI-Q` on the CHOPPER; initialised
    /// from [`default_stretch_live`].
    pub stretch_live: AtomicBool,
    /// Whether `REPEAT RANDOM` re-rolls the pattern each regeneration bar; off by default.
    pub repeat_random: AtomicBool,
    /// `REPEAT RANDOM`'s `BARS` cadence: how many bars pass between `REPEAT RANDOM`'s rolls, 1..=16, one by default.
    pub repeat_random_bars: AtomicU8,
    /// The density this device's `RANDOM` box draws patterns at, `0.0..=1.0`; one half by default.
    pub random_density: AtomicF32,
    /// The scale this device's `RANDOM` box draws from, as a `ui::scale::Scale` index; `0` (`CHROM`) by default.
    pub random_scale: AtomicU8,
    /// Whether this device's played notes and randomiser follow the song key: the `RANDOM` box's `KEY` toggle, off by
    /// default. Per device, like the density beside it; inert while the song key is `OFF`.
    pub force_key: AtomicBool,
    /// This device's roll mode, as a `ui::randomise::RandomMode` index; `POLY` by default.
    pub random_mode: AtomicU8,
    /// The per-step mutation probability of the CHOPPER's `REPEAT RANDOM`, `0.0..=1.0`; a quarter by default.
    pub chopper_amount: AtomicF32,
    /// The FM machine's `ALGO` selector, `0..31`.
    pub fm_algo: AtomicU8,
    /// Set by a saved-document load until the voice is resolved: the file's `ALGO` wins over the voice's stored algorithm.
    fm_algo_saved: AtomicBool,
    /// The TEXZY machine's `ALGO` selector, `0..7`.
    pub texzy_algo: AtomicU8,
    /// Set by a saved-document load until the TEXZY voice is resolved.
    texzy_algo_saved: AtomicBool,
    /// The patch this device is **meant** to be playing, by name, until the frame that knows the sample rate compiles it.
    ///
    /// A `Mutex` rather than an atomic because it holds a word: a document pours the name it carried here, and `main`'s
    /// once-a-frame fill reads it to decide *which* factory patch to resolve. Never touched by the audio thread, which reads
    /// the compiled [`SharedState::patch`] and nothing else — so it is UI-thread state that has to outlive a frame, like
    /// [`SharedState::status`]. `None` is "the first patch", the same as a `SavedDevice::sampler.patch` that names nothing.
    want_patch: Mutex<Option<String>>,
    /// The sampler's `ZONE` selector: which zone a key outside the patch's map falls back to. Read by no other kind.
    pub zone: AtomicU8,
    /// The sampler's two LFOs, in `RATE`/`SHAPE`/`DEST`/`DEPTH`/`RETRIG`/`ON` order. Read by no other kind, and flat (but on) until a hand routes one.
    pub lfos: [LfoParams; LFOS],
    /// Which voices start silent, in catalogue order: bit `Drum::index()` set means that voice is muted. `Kit::mute_mask` and
    /// `Kit::mute_mask` packs it, so the state and the kit cannot disagree about which voice a bit names; the mask is never
    /// unpacked back into a kit's flags — the kit's are the starting mask a load seeds, and an edit keeps them where they were
    /// (see `SharedState::adopt_kit` against `set_kit`).
    /// Sixteen voices fit a `u16`, so the high half of this word is unused: the one bridge back narrows with `as u16` rather
    /// than masking bits by hand.
    pub drum_mute: AtomicU32,
    /// The trigger-row hit bits from the audio thread, drained by [`crate::ui::PanelState::drain_drum_hits`] in both
    /// `main::logic` and `draw_panel` while the drum grid is drawn so the grid can flash the row that sounded, and
    /// discarded when the grid is hidden: bit `Drum::index()` set means that grid row was struck since the last take.
    /// One `u16` in a word, ORed by the renderer (and by a panel audition) with a relaxed fetch, so the audio path
    /// neither locks nor allocates.
    pub drum_hits: AtomicU32,
    /// This drum machine's selected voice, `Drum::index()` as a byte. A drum face reads and writes this atomic as the
    /// one truth, so a channel-routed controller on an unselected drum machine changes the voice its dials target.
    pub drum_voice: AtomicU8,
    /// The drum machine's performance mapping, four bits per trigger row: entry `i` is the voice a hit on row `i`
    /// plays. Runtime state only, default identity, never saved.
    pub drum_swap: AtomicU64,
    /// Whether the drum machine's `SWAP` mode is on. Runtime state only; a lit `SWAP` key toggles it without dirtying.
    pub drum_swap_mode: AtomicBool,
    /// Latest-value drum dial edits from the MIDI thread, one mailbox per dial. Packed as valid bit, captured voice and
    /// the `f32` value's bits; the UI thread drains them through `kits::edit` because the MIDI thread may not clone a kit.
    pub drum_dial_requests: [AtomicU64; Dial::COUNT],
    /// Latest-value drum filter edit from the MIDI thread, packed as valid bit, captured voice and filter index.
    pub drum_filter_request: AtomicU64,
    /// Signed octave steps a controller asked this device's pattern to move, drained by the UI thread once a frame.
    pub octave_delta: AtomicI32,
    /// A voice the panel asked to hear with the transport stopped, as `Drum::index()`; `-1` when nothing is waiting. A request
    /// the renderer drains, not a voice that is sounding.
    pub audition: AtomicI32,
    /// The rack's song runtime: the compiled arrangement snapshot, playback source and song playhead.
    pub song: Arc<crate::song::SongRuntime>,
    pub status: Mutex<AudioStatus>,
}

/// Bits one trigger row's mapped voice takes in [`SharedState::drum_swap`]: sixteen voices fit four bits each.
const DRUM_MAPPING_BITS: usize = 4;
const DRUM_MAPPING_MASK: u64 = (1 << DRUM_MAPPING_BITS) - 1;

/// The identity mapping packed for [`SharedState::drum_swap`]: trigger row `i` plays `Drum::ALL[i]`.
fn drum_identity_mapping() -> u64 {
    let mut packed = 0u64;
    for (slot, drum) in Drum::identity_mapping().iter().enumerate() {
        packed |= u64::from(drum.index() as u8) << (slot * DRUM_MAPPING_BITS);
    }
    packed
}

impl SharedState {
    /// A state with a tempo cell of its own: a device on its own, or a test.
    ///
    /// It is the **303's**, because a state built without being asked for a kind is the bass — every test in the workspace
    /// and the mixer's own harness build one this way. A machine of another kind is asked for by name:
    /// [`SharedState::for_kind`].
    pub fn new() -> Arc<Self> {
        Self::with_tempo(Arc::new(AtomicF32::new(DEFAULT_BPM)))
    }

    /// A state for a device of `kind`, on a tempo cell of its own.
    pub fn for_kind(kind: DeviceKind) -> Arc<Self> {
        Self::with_tempo_for(kind, Arc::new(AtomicF32::new(DEFAULT_BPM)))
    }

    /// A state sharing `tempo`: how a device joins a rack, where there is one tempo for every engine. The cell is the
    /// rack's, so a tempo the panel or the MIDI thread writes is there before the next block reads it, and nothing has to be
    /// fanned out into a copy that a frame could turn stale.
    ///
    /// The 303's, like [`SharedState::new`]; [`SharedState::with_tempo_for`] is the same with the kind named.
    pub fn with_tempo(tempo: Arc<AtomicF32>) -> Arc<Self> {
        Self::with_tempo_for(DeviceKind::Acid, tempo)
    }

    /// A state for a device of `kind` sharing the rack's tempo cell — how a device joins a rack.
    pub fn with_tempo_for(kind: DeviceKind, tempo: Arc<AtomicF32>) -> Arc<Self> {
        Self::with_tempo_song_for(kind, tempo, crate::song::SongRuntime::new())
    }

    /// A state for a device of `kind` sharing the rack's tempo cell and its song runtime.
    pub fn with_tempo_song_for(
        kind: DeviceKind,
        tempo: Arc<AtomicF32>,
        song: Arc<crate::song::SongRuntime>,
    ) -> Arc<Self> {
        // The kit this device holds and the mask it starts muted by are the same kit, packed here once so that a test and the
        // app cannot disagree about which kit a fresh device has.
        let kit = Arc::new(default_kit());
        let drum_mute = AtomicU32::new(u32::from(kit.mute_mask()));
        let amp_env = match kind {
            DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => AmpEnvSettings::sampler_launch(),
            // A fresh CEAZY device starts equal to `CEAZY INIT`'s seed so its 8-step DCA envelope plays from frame one.
            DeviceKind::Ceazy => crate::ceazy_patches::takka_first().amp_env(),
            // A fresh CORGY device starts equal to `CORGY INIT`'s seed so its native VDA EG plays from frame one.
            DeviceKind::Corgy => crate::corgy_patches::takka_first().amp_env(),
            DeviceKind::Fm
            | DeviceKind::Texzy
            | DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Junior => AmpEnvSettings::fm_launch(),
        };
        // A Junior device opens on the self-authored starter bank's first voice (`JUNIOR INIT`), so a machine added from the
        // picker is audible at once: its patch is code, unlike a sampler's or a drum machine's, which wait for a frame
        // that knows the sample rate. Every other kind starts with no Junior patch at all.
        let (junior_patch, junior_voice) = match kind {
            DeviceKind::Junior => {
                let patch = crate::junior_patches::takka_first();
                let voice = JuniorVoice::takka(patch.name.clone());
                (ArcSwapOption::new(Some(patch)), Some(voice))
            }
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => (ArcSwapOption::empty(), None),
        };
        // A TEXZY device opens on its init voice, as a Junior opens on `JUNIOR INIT`: its patch is code, so a machine added
        // from the picker is audible at once. Every other kind starts with no TEXZY patch at all.
        let (texzy_patch, texzy_voice) = match kind {
            DeviceKind::Texzy => {
                let patch = Arc::new(acid_core::texzy::default_patch());
                let voice = TexzyVoice::takka(patch.name.clone());
                (ArcSwapOption::new(Some(patch)), Some(voice))
            }
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => (ArcSwapOption::empty(), None),
        };
        // A CEAZY device opens on the starter bank's first voice (`CEAZY INIT`), as a Junior opens on `JUNIOR INIT` and a
        // TEXZY on `TEXZY INIT`: its patch is code, so a machine added from the picker is audible at once.
        let (ceazy_patch, ceazy_voice) = match kind {
            DeviceKind::Ceazy => {
                let patch = crate::ceazy_patches::takka_first();
                let voice = CeazyVoice::takka(patch.name.clone());
                (ArcSwapOption::new(Some(patch)), Some(voice))
            }
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Corgy => (ArcSwapOption::empty(), None),
        };
        // A CORGY device opens on the starter bank's first voice (`CORGY INIT`), as a CEAZY opens on `CEAZY INIT`.
        let (corgy_patch, corgy_voice) = match kind {
            DeviceKind::Corgy => {
                let patch = crate::corgy_patches::takka_first();
                let voice = CorgyVoice::takka(patch.name.clone());
                (ArcSwapOption::new(Some(patch)), Some(voice))
            }
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy => (ArcSwapOption::empty(), None),
        };
        Arc::new(Self {
            kind,
            transport: AtomicU8::new(crate::device::Transport::Stopped.byte()),
            reversed: AtomicBool::new(false),
            reverse_active: AtomicBool::new(false),
            transpose: std::sync::atomic::AtomicI32::new(0),
            mute: AtomicBool::new(false),
            solo_active: AtomicBool::new(false),
            solo_me: AtomicBool::new(false),
            position: AtomicUsize::new(0),
            tempo_written: AtomicBool::new(false),
            tempo_bpm: tempo,
            swing: AtomicF32::new(0.0),
            waveform: AtomicUsize::new(0),
            // The launch patch is the engine's, so the panel and the engine cannot disagree about it.
            tuning: AtomicF32::new(DEFAULT_TUNING_KNOB),
            cutoff: AtomicF32::new(DEFAULT_CUTOFF_KNOB),
            resonance: AtomicF32::new(DEFAULT_RESONANCE_KNOB),
            env_mod: AtomicF32::new(DEFAULT_ENV_MOD_KNOB),
            decay: AtomicF32::new(DEFAULT_DECAY_KNOB),
            accent: AtomicF32::new(DEFAULT_ACCENT_KNOB),
            amp_env: AmpEnvParams::new(amp_env),
            volume: AtomicF32::new(DEFAULT_VOLUME),
            pan: AtomicF32::new(0.0),
            peak: AtomicF32::new(0.0),
            slots: std::array::from_fn(|slot| EffectSlot::new(EffectKind::DEFAULT_SLOTS[slot])),
            global_sends: [AtomicF32::new(0.0), AtomicF32::new(0.0)],
            sends: [AtomicF32::new(0.0), AtomicF32::new(0.0)],
            // POST is the default because it is the one that follows the fader and the mute: a send nobody has thought about
            // should go quiet when the strip does.
            sends_pre: AtomicBool::new(false),
            // Flat and off: the three gains sit at the centre, which is a bypass, so a new device is unfiltered.
            eq_on: AtomicBool::new(false),
            eq_low: AtomicF32::new(0.5),
            eq_mid: AtomicF32::new(0.5),
            eq_high: AtomicF32::new(0.5),
            // A strip's delay starts silent, off, and where a dub echo starts: `1/4` on the synced knob, a third of the way
            // back from the top, so a repeat is audible the moment the send is opened. The keepers of these numbers are
            // `persist::Mix::default`, which `the_files_defaults_are_the_launch_position` holds to this list.
            pattern: ArcSwap::from_pointee(Pattern::empty()),
            clip_envelopes: ArcSwap::from_pointee(Vec::new()),
            kit: ArcSwap::from(kit),
            // A sampler's patch, empty until the frame that knows the rate compiles one: a state cannot decode a WAV, so a
            // device added from the picker arrives silent and `sampler_patches::fill_if_silent` is the half that fills it.
            patch: ArcSwapOption::empty(),
            fm_patch: ArcSwapOption::empty(),
            want_fm_patch: Mutex::new(None),
            fm_voice: Mutex::new(None),
            junior_patch,
            want_junior_patch: Mutex::new(None),
            junior_voice: Mutex::new(junior_voice),
            texzy_patch,
            want_texzy_patch: Mutex::new(None),
            texzy_voice: Mutex::new(texzy_voice),
            ceazy_patch,
            want_ceazy_patch: Mutex::new(None),
            ceazy_voice: Mutex::new(ceazy_voice),
            corgy_patch,
            want_corgy_patch: Mutex::new(None),
            corgy_voice: Mutex::new(corgy_voice),
            corgy_bank: ArcSwapOption::empty(),
            replayer: ArcSwapOption::empty(),
            want_replayer_sound: Mutex::new(None),
            replayer_start: AtomicF32::new(0.0),
            replayer_repitch: AtomicBool::new(true),
            replayer_restart: AtomicBool::new(true),
            chopper_break: ArcSwap::from_pointee(ChopperBreak::default()),
            want_chopper_break: Mutex::new(None),
            chopper_speed: AtomicU8::new(DEFAULT_CHOPPER_SPEED),
            stretch: AtomicBool::new(DEFAULT_STRETCH),
            stretch_live: AtomicBool::new(default_stretch_live(kind)),
            repeat_random: AtomicBool::new(false),
            repeat_random_bars: AtomicU8::new(repeat_random_control::DEFAULT_BARS as u8),
            random_density: AtomicF32::new(crate::ui::randomise::DEFAULT_DENSITY),
            random_scale: AtomicU8::new(Scale::Chromatic.index() as u8),
            force_key: AtomicBool::new(false),
            random_mode: AtomicU8::new(RandomMode::Poly.index() as u8),
            chopper_amount: AtomicF32::new(DEFAULT_CHOPPER_AMOUNT),
            fm_algo: AtomicU8::new(0),
            fm_algo_saved: AtomicBool::new(false),
            texzy_algo: AtomicU8::new(0),
            texzy_algo_saved: AtomicBool::new(false),
            // Nothing named yet: a device added from the picker opens on the first patch.
            want_patch: Mutex::new(None),
            // Flat, pitch-routed and no depth: a machine nobody has routed anything on is not modulated.
            lfos: std::array::from_fn(|_| LfoParams::new(Setting::default())),
            zone: AtomicU8::new(0),
            drum_voice: AtomicU8::new(Drum::Kick.index() as u8),
            drum_swap: AtomicU64::new(drum_identity_mapping()),
            drum_swap_mode: AtomicBool::new(false),
            drum_mute,
            drum_hits: AtomicU32::new(0),
            drum_dial_requests: std::array::from_fn(|_| AtomicU64::new(0)),
            drum_filter_request: AtomicU64::new(0),
            octave_delta: AtomicI32::new(0),
            audition: AtomicI32::new(-1),
            notes: Notes::new(),
            midi_accent: AtomicBool::new(false),
            midi_activity: AtomicU64::new(0),
            midi_velocity: AtomicU32::new(u32::from(acid_core::pattern::DEFAULT_VELOCITY)),
            octave: AtomicI32::new(0),
            pattern_index: AtomicI32::new(0),
            // Nothing is waiting for the bar, so the selection is the sound.
            pattern_selected: AtomicI32::new(-1),
            pattern_request: AtomicI32::new(-1),
            waiting: NoteQueue::new(),
            record_events: crate::notes::RecordQueue::new(),
            song,
            status: Mutex::new(AudioStatus::Starting),
        })
    }

    /// The state the rack is in, as this device last heard it.
    pub fn transport(&self) -> crate::device::Transport {
        crate::device::Transport::from_mirror(self.transport.load(Ordering::Relaxed))
    }

    pub fn set_transport(&self, transport: crate::device::Transport) {
        self.transport.store(transport.byte(), Ordering::Relaxed);
    }

    /// Whether the clock is running. A pause is not playing.
    pub fn is_playing(&self) -> bool {
        self.transport().is_playing()
    }

    /// The direction this device has been asked for: the sequencer applies it at the bar line, never mid-bar.
    pub fn is_reversed(&self) -> bool {
        self.reversed.load(Ordering::Relaxed)
    }

    /// Whether the line is actually playing backwards — the direction the renderer published, not the one asked for. A
    /// playhead drawn from [`SharedState::is_reversed`] would turn at the key press and leave the bar sounding the old way
    /// behind it.
    pub fn is_reverse_active(&self) -> bool {
        self.reverse_active.load(Ordering::Relaxed)
    }

    pub fn set_reversed(&self, reversed: bool) {
        self.reversed.store(reversed, Ordering::Relaxed);
    }

    /// The device's performance transpose, in semitones. Not part of the patch and not saved: it is the machine's own, so a
    /// second device on the rack keeps its own.
    pub fn transpose(&self) -> i32 {
        self.transpose.load(Ordering::Relaxed)
    }

    /// Move this device by a semitone, clamped to an octave.
    pub fn set_transpose(&self, semitones: i32) {
        self.transpose
            .store(semitones.clamp(-12, 12), Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.mute.load(Ordering::Relaxed)
    }

    /// Note that external MIDI addressed to this device arrived. Only atomics are touched, so the MIDI thread can call it
    /// without locking or allocating.
    pub fn mark_midi_input(&self) {
        self.midi_activity.fetch_add(1, Ordering::Relaxed);
    }

    /// How many external MIDI messages have reached this device. The panel compares successive reads to light the lamp.
    pub fn midi_activity(&self) -> u64 {
        self.midi_activity.load(Ordering::Relaxed)
    }

    /// Take the "a controller moved the tempo" flag, and answer whether it was set.
    ///
    /// The panel is the only reader, so this is a take rather than a read: a frame that finds nothing leaves `dirty` alone,
    /// and each write dirties exactly one frame. It lives here and not in the CC handler because of the three-thread rule —
    /// the MIDI thread writes atomics and never panel state.
    pub fn take_tempo_written(&self) -> bool {
        self.tempo_written.swap(false, Ordering::Relaxed)
    }
    pub fn set_mute(&self, muted: bool) {
        self.mute.store(muted, Ordering::Relaxed);
    }

    /// Whether the rack has solo active.
    pub fn solo_active(&self) -> bool {
        self.solo_active.load(Ordering::Relaxed)
    }

    /// Whether this device is in the rack's solo chain.
    pub fn is_soloed(&self) -> bool {
        self.solo_me.load(Ordering::Relaxed)
    }

    /// Set the rack's solo gate for this device: `active` when any solo is on, `me` when this one is in the chain.
    pub fn set_solo(&self, active: bool, me: bool) {
        if active {
            self.solo_me.store(me, Ordering::Relaxed);
            self.solo_active.store(true, Ordering::Relaxed);
        } else {
            self.solo_active.store(false, Ordering::Relaxed);
            self.solo_me.store(false, Ordering::Relaxed);
        }
    }

    /// Whether the mixer should silence this strip: a solo is active and this strip is not in the solo chain, or no solo
    /// is on and this one is muted by hand. A device in the solo chain is audible even if it was muted by hand; clearing
    /// solo restores the manual mute untouched.
    pub fn solo_mutes(&self) -> Option<bool> {
        self.solo_active().then_some(!self.is_soloed())
    }

    /// Whether the mixer should silence this strip: a solo is active and this strip is not in the solo chain, or no solo
    /// is on and this one is muted by hand. A device in the solo chain is audible even if it was muted by hand; clearing
    /// solo restores the manual mutes untouched.
    pub fn is_silenced(&self) -> bool {
        self.solo_mutes().unwrap_or_else(|| self.is_muted())
    }

    /// Every control the **machine** takes at once, as the audio callback wants them: one relaxed load each, no allocation.
    ///
    /// The console's numbers are deliberately not here. A strip's fader, pan, sends and reverb are read by the mixer off the same
    /// atomics with the mixer's own ramps (one `Smooth` per slot), because the pre/post tap has to be taken from the *ramped*
    /// fader — a second copy of those numbers in this struct would be a second answer to "how loud is this strip", which is the
    /// bug this round exists to remove.
    pub fn snapshot(&self) -> Parameters {
        Parameters {
            waveform: self.waveform(),
            tuning: self.tuning.get(),
            cutoff: self.cutoff.get(),
            resonance: self.resonance.get(),
            env_mod: self.env_mod.get(),
            decay: self.decay.get(),
            accent: self.accent.get(),
            tempo_bpm: self.tempo_bpm.get(),
            swing: self.swing.get(),
            transport: self.transport(),
            reversed: self.is_reversed(),
            transpose: self.transpose(),
            // The sampler's own: flat and zero on a machine of another kind, which is what its arms never read.
            lfos: std::array::from_fn(|index| self.lfo(index)),
            zone: self.zone(),
            midi_fx: std::array::from_fn(|index| {
                self.slots[index].kind().midi_setting(&self.slots[index])
            }),
            fm_algo: self.fm_algo(),
            texzy_algo: self.texzy_algo(),
            amp_env: self.amp_env.get(),
        }
    }

    /// The machine's ADSR amp envelope, in knob positions.
    pub fn amp_env(&self) -> AmpEnvSettings {
        self.amp_env.get()
    }

    /// Set the machine's ADSR amp envelope, clamped to valid knob positions.
    pub fn set_amp_env(&self, settings: AmpEnvSettings) {
        self.amp_env.set(settings);
    }

    /// One amp-envelope control's current position.
    pub fn amp_env_control(&self, control: AmpEnvControl) -> f32 {
        self.amp_env.control(control)
    }

    /// Move one amp-envelope control without touching the other three.
    pub fn set_amp_env_control(&self, control: AmpEnvControl, value: f32) {
        self.amp_env.set_control(control, value);
    }

    pub fn set_waveform(&self, waveform: Waveform) {
        // The catalogue owns the numbering, so adding a wave cannot leave a stale `match` behind.
        self.waveform.store(waveform.index(), Ordering::Relaxed);
    }

    pub fn waveform(&self) -> Waveform {
        Waveform::from_index(self.waveform.load(Ordering::Relaxed))
    }

    /// The tick a live note event is stamped with for recording: absolute song ticks in Song
    /// source, or the current bar step's tick in Pattern source.
    pub fn record_tick(&self) -> u32 {
        if self.song.source() == crate::song::PlaybackSource::Song {
            self.song.playhead_tick().min(u64::from(u32::MAX)) as u32
        } else {
            crate::arrangement::tick_of_step(
                self.position.load(Ordering::Relaxed),
                self.pattern().grid,
            )
        }
    }

    /// Publish a whole pattern. The audio thread sees either the old or the new one, never a half-built one.
    pub fn set_pattern(&self, pattern: Arc<Pattern>) {
        self.pattern.store(pattern);
    }

    /// Publish the selected slot's clip envelopes for pattern-source playback.
    pub fn set_clip_envelopes(&self, envelopes: Vec<crate::automation::ClipEnvelope>) {
        self.clip_envelopes.store(Arc::new(envelopes));
    }

    pub fn clip_envelopes(&self) -> Arc<Vec<crate::automation::ClipEnvelope>> {
        self.clip_envelopes.load_full()
    }
    pub fn pattern(&self) -> Arc<Pattern> {
        self.pattern.load_full()
    }

    /// The kit this device plays, read like [`SharedState::pattern`]: an owned `Arc` out of the swap, no lock and no allocation,
    /// so the audio thread can hold it for a whole block while the panel swaps another kit in.
    pub fn kit(&self) -> Arc<Kit> {
        self.kit.load_full()
    }

    /// Publish a whole kit — the drum face's clone-on-write edit, the way [`SharedState::set_step`] edits one step.
    ///
    /// One truth, not a second copy of a voice's envelope in the 303's atomics: the panel clones the kit on the UI thread
    /// (~1.5 KB, only while a hand is turning a dial), writes the one field, and swaps the whole table, so the audio thread
    /// reads either the old kit or the new one and never a half-edited voice.
    pub fn set_kit(&self, kit: Arc<Kit>) {
        self.kit.store(kit);
    }

    /// Take `kit` as the kit this device plays, **and seed the mute mask from it** — the load path, where [`SharedState::set_kit`]
    /// is the edit path.
    ///
    /// The two are different questions and must stay two methods. A loaded kit's `mute` flags are the kit's *starting* mask, so
    /// a kit that ships with its cowbell off arrives with the cowbell off. An edit must not do that: a dial turn would then
    /// undo the player's shift-click mutes on every frame of a drag, and the mask the engine reads is the panel's, not the
    /// kit's. `Kit::mute_mask` is the one pack, so the mask and the flags cannot disagree about which voice is bit five.
    pub fn adopt_kit(&self, kit: Kit) {
        self.drum_mute
            .store(u32::from(kit.mute_mask()), Ordering::Relaxed);
        self.kit.store(Arc::new(kit));
    }

    /// The patch this sampler plays, read like [`SharedState::kit`]: an owned `Arc` out of the swap, so the audio thread
    /// holds one for a whole block while the panel publishes another. `None` until the frame that knows the rate compiles
    /// the first one.
    pub fn patch(&self) -> Option<Arc<Patch>> {
        self.patch.load_full()
    }

    /// The patch name this device is meant to play, if a document or a pick named one.
    pub fn want_patch(&self) -> Option<String> {
        self.want_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Say which patch this device should play, until the frame that knows the rate can compile it. `None` is "the first
    /// patch"; a pick and a document both arrive here.
    pub fn set_want_patch(&self, name: Option<String>) {
        *self
            .want_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = name;
    }

    /// The FM voice a FM device plays, if one has been resolved.
    pub fn fm_patch(&self) -> Option<Arc<acid_core::fm::FmPatch>> {
        self.fm_patch.load_full()
    }

    /// The bank-qualified FM voice a document or a pick asked for.
    pub fn want_fm_patch(&self) -> Option<crate::fm_banks::FmVoice> {
        self.want_fm_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The bank-qualified FM voice last published into `fm_patch`.
    pub fn fm_voice(&self) -> Option<crate::fm_banks::FmVoice> {
        self.fm_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Mark the current `fm_algo` as a saved-file override, so resolving the saved voice does not overwrite it.
    pub fn mark_fm_algo_saved(&self) {
        self.fm_algo_saved.store(true, Ordering::Release);
    }

    /// Consume the saved-override marker: true once after a load, false otherwise.
    pub fn take_fm_algo_saved(&self) -> bool {
        self.fm_algo_saved.swap(false, Ordering::AcqRel)
    }

    /// Ask for an FM voice by bank and name; `None` means the first built-in voice.
    pub fn set_want_fm_patch(&self, voice: Option<crate::fm_banks::FmVoice>) {
        *self
            .want_fm_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = voice;
    }

    /// Publish a resolved FM voice and its bank-qualified identity together.
    pub fn set_fm_patch(
        &self,
        patch: Arc<acid_core::fm::FmPatch>,
        voice: crate::fm_banks::FmVoice,
    ) {
        self.fm_patch.store(Some(patch));
        *self
            .fm_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(voice);
    }

    /// The FM `ALGO` selector value, `0..ALGO_COUNT`.
    pub fn fm_algo(&self) -> u8 {
        self.fm_algo
            .load(Ordering::Relaxed)
            .min((ALGO_COUNT - 1) as u8)
    }

    /// Set the FM `ALGO` selector, clamped to `0..ALGO_COUNT`.
    pub fn set_fm_algo(&self, algo: u8) {
        self.fm_algo
            .store(algo.min((ALGO_COUNT - 1) as u8), Ordering::Relaxed);
    }

    /// The TEXZY patch a TEXZY device plays, if one has been resolved.
    pub fn texzy_patch(&self) -> Option<Arc<acid_core::texzy::TexzyPatch>> {
        self.texzy_patch.load_full()
    }

    /// The bank-qualified TEXZY voice a document or a pick asked for.
    pub fn want_texzy_patch(&self) -> Option<TexzyVoice> {
        self.want_texzy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The bank-qualified TEXZY voice last published into `texzy_patch`.
    pub fn texzy_voice(&self) -> Option<TexzyVoice> {
        self.texzy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Mark the current `texzy_algo` as a saved-file override, so resolving the saved voice does not overwrite it.
    pub fn mark_texzy_algo_saved(&self) {
        self.texzy_algo_saved.store(true, Ordering::Release);
    }

    /// Consume the saved-override marker: true once after a load, false otherwise.
    pub fn take_texzy_algo_saved(&self) -> bool {
        self.texzy_algo_saved.swap(false, Ordering::AcqRel)
    }

    /// Ask for a TEXZY voice by bank and name; `None` means the first built-in voice.
    pub fn set_want_texzy_patch(&self, voice: Option<TexzyVoice>) {
        *self
            .want_texzy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = voice;
    }

    /// Publish a resolved TEXZY voice and its bank-qualified identity together.
    pub fn set_texzy_patch(&self, patch: Arc<acid_core::texzy::TexzyPatch>, voice: TexzyVoice) {
        self.texzy_patch.store(Some(patch));
        *self
            .texzy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(voice);
    }

    /// The TEXZY `ALGO` selector value, `0..TEXZY_ALGO_COUNT`.
    pub fn texzy_algo(&self) -> u8 {
        self.texzy_algo
            .load(Ordering::Relaxed)
            .min((TEXZY_ALGO_COUNT - 1) as u8)
    }

    /// Set the TEXZY `ALGO` selector, clamped to `0..TEXZY_ALGO_COUNT`.
    pub fn set_texzy_algo(&self, algo: u8) {
        self.texzy_algo
            .store(algo.min((TEXZY_ALGO_COUNT - 1) as u8), Ordering::Relaxed);
    }

    /// The CEAZY patch a CEAZY device plays, if one has been resolved.
    pub fn ceazy_patch(&self) -> Option<Arc<acid_core::ceazy::CeazyPatch>> {
        self.ceazy_patch.load_full()
    }

    /// The bank-qualified CEAZY voice a document or a pick asked for.
    pub fn want_ceazy_patch(&self) -> Option<CeazyVoice> {
        self.want_ceazy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The bank-qualified CEAZY voice last published into `ceazy_patch`.
    pub fn ceazy_voice(&self) -> Option<CeazyVoice> {
        self.ceazy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Ask for a CEAZY voice by bank and name; `None` means the first built-in voice.
    pub fn set_want_ceazy_patch(&self, voice: Option<CeazyVoice>) {
        *self
            .want_ceazy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = voice;
    }

    /// Publish a resolved CEAZY voice and its bank-qualified identity together, seeding the shared `ADSR` box from the
    /// resolved patch's line-1 DCA envelope — the pick path. A saved-voice resolve in `fill_if_silent_with` preserves the
    /// device's already-applied `amp_env` only when it has been moved away from the current patch's seed.
    pub fn set_ceazy_patch(&self, patch: Arc<acid_core::ceazy::CeazyPatch>, voice: CeazyVoice) {
        self.amp_env.set(patch.amp_env());
        self.ceazy_patch.store(Some(patch));
        *self
            .ceazy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(voice);
    }

    /// Edit the live CEAZY patch and publish a fresh `Arc` so the audio thread adopts it.
    ///
    /// Keep the voice identity: a turn of a dial changes the sound, not which bank voice is loaded.
    pub fn edit_ceazy(&self, edit: impl FnOnce(&mut acid_core::ceazy::CeazyPatch)) {
        let mut patch = match self.ceazy_patch() {
            Some(patch) => (*patch).clone(),
            None => acid_core::ceazy::default_patch(),
        };
        edit(&mut patch);
        self.ceazy_patch.store(Some(Arc::new(patch)));
    }

    /// The CORGY patch a CORGY device plays, if one has been resolved.
    pub fn corgy_patch(&self) -> Option<Arc<acid_core::corgy::CorgyPatch>> {
        self.corgy_patch.load_full()
    }

    /// The bank-qualified CORGY voice a document or a pick asked for.
    pub fn want_corgy_patch(&self) -> Option<CorgyVoice> {
        self.want_corgy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The bank-qualified CORGY voice last published into `corgy_patch`.
    pub fn corgy_voice(&self) -> Option<CorgyVoice> {
        self.corgy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Ask for a CORGY voice by bank and name; `None` means the starter bank's first voice.
    pub fn set_want_corgy_patch(&self, voice: Option<CorgyVoice>) {
        *self
            .want_corgy_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = voice;
    }

    /// Publish a resolved CORGY voice and its bank-qualified identity together, seeding the shared `ADSR` box from the
    /// resolved patch's OSC1 VDA envelope — the pick path. A saved-voice resolve in `fill_if_silent_with` preserves the
    /// device's already-applied `amp_env` only when it has been moved away from the current patch's seed.
    pub fn set_corgy_patch(&self, patch: Arc<acid_core::corgy::CorgyPatch>, voice: CorgyVoice) {
        self.amp_env.set(patch.amp_env());
        self.corgy_patch.store(Some(patch));
        *self
            .corgy_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(voice);
    }

    /// Edit the live CORGY patch and publish a fresh `Arc` so the audio thread adopts it.
    ///
    /// Keep the voice identity: a turn of a dial changes the sound, not which bank voice is loaded.
    pub fn edit_corgy(&self, edit: impl FnOnce(&mut acid_core::corgy::CorgyPatch)) {
        let mut patch = match self.corgy_patch() {
            Some(patch) => (*patch).clone(),
            None => acid_core::corgy::default_patch(),
        };
        edit(&mut patch);
        self.corgy_patch.store(Some(Arc::new(patch)));
    }

    /// The published CORGY sample bank, or `None` until the frame that knows the sample rate fills it.
    pub fn corgy_bank(&self) -> Option<Arc<acid_core::corgy::CorgyBank>> {
        self.corgy_bank.load_full()
    }

    /// Publish the decoded CORGY sample bank for the audio thread to adopt.
    pub fn set_corgy_bank(&self, bank: Arc<acid_core::corgy::CorgyBank>) {
        self.corgy_bank.store(Some(bank));
    }

    /// The RE-PLAYER's published sound, read like [`SharedState::patch`]: one owned `Arc` out of the swap, so the audio
    /// thread holds one for a whole block while the UI thread publishes another.
    pub fn replayer_sound(&self) -> Option<Arc<RePlayerSound>> {
        self.replayer.load_full()
    }

    /// Publish the RE-PLAYER's sound. `duration_seconds` is the sample's own length at the rate it was decoded at; `START`
    /// is clamped to it so a shorter file cannot leave the offset past the end.
    pub fn set_replayer_sound(&self, name: String, sample: Arc<[f32]>, duration_seconds: f32) {
        let duration_seconds = if duration_seconds.is_finite() {
            duration_seconds.max(0.0)
        } else {
            0.0
        };
        self.replayer.store(Some(Arc::new(RePlayerSound {
            name,
            sample,
            duration_seconds,
        })));
        self.set_replayer_start(self.replayer_start().min(duration_seconds));
    }

    /// The sample name this device is meant to play, by name, until the frame that knows the rate decodes it.
    pub fn want_replayer_sound(&self) -> Option<String> {
        self.want_replayer_sound
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Say which sound this device should play, until the frame that knows the rate can load it.
    pub fn set_want_replayer_sound(&self, name: Option<String>) {
        *self
            .want_replayer_sound
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = name;
    }

    /// The RE-PLAYER's `START` offset in seconds.
    pub fn replayer_start(&self) -> f32 {
        self.replayer_start.get()
    }

    /// Set the RE-PLAYER's `START` offset in seconds, clamped finite and non-negative.
    pub fn set_replayer_start(&self, seconds: f32) {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        self.replayer_start.set(seconds);
    }

    /// Whether a RE-PLAYER key tracks pitch.
    pub fn replayer_repitch(&self) -> bool {
        self.replayer_repitch.load(Ordering::Relaxed)
    }

    /// Turn pitch tracking on or off.
    pub fn set_replayer_repitch(&self, on: bool) {
        self.replayer_repitch.store(on, Ordering::Relaxed);
    }

    /// Whether a new RE-PLAYER note restarts the sample at `START`.
    pub fn replayer_restart(&self) -> bool {
        self.replayer_restart.load(Ordering::Relaxed)
    }

    /// Turn restart-on-new-note on or off.
    pub fn set_replayer_restart(&self, on: bool) {
        self.replayer_restart.store(on, Ordering::Relaxed);
    }

    /// The CHOPPER's published break, read like [`SharedState::kit`]: one owned `Arc` out of the swap, so the audio
    /// thread holds one for a whole block while the UI thread publishes another.
    pub fn chopper_break(&self) -> Arc<ChopperBreak> {
        self.chopper_break.load_full()
    }

    /// Publish the CHOPPER's break and its bar markers. `bar_end` of `0.0` means the whole sample; the caller resolves
    /// it to the decoded duration when it knows one.
    ///
    /// The prepared stretch rendition survives a marker edit — the same sample `Arc` pointer-equal to the old one —
    /// and is dropped by a new sample (a break swap or a rate-change re-decode).
    pub fn set_chopper_break(
        &self,
        name: String,
        sample: Arc<[f32]>,
        bar_start: f32,
        bar_end: f32,
    ) {
        let previous = self.chopper_break.load_full();
        let stretch = if Arc::ptr_eq(&previous.sample, &sample) {
            previous.stretch.clone()
        } else {
            None
        };
        self.chopper_break.store(Arc::new(ChopperBreak {
            name,
            sample,
            bar_start: chopper_marker(bar_start),
            bar_end: chopper_marker(bar_end),
            stretch,
        }));
    }

    /// Attach a prepared stretch rendition to the published break when `source` is still the sample it describes.
    /// Answers whether it was attached: a stale `source` — the break swapped while the rendition was computed — is
    /// ignored, so a rendition never describes a different sample.
    pub fn attach_chopper_stretch(
        &self,
        source: &Arc<[f32]>,
        stretch: Arc<ChopperStretch>,
    ) -> bool {
        let current = self.chopper_break.load_full();
        if !Arc::ptr_eq(&current.sample, source) {
            return false;
        }
        self.chopper_break.store(Arc::new(ChopperBreak {
            name: current.name.clone(),
            sample: Arc::clone(&current.sample),
            bar_start: current.bar_start,
            bar_end: current.bar_end,
            stretch: Some(stretch),
        }));
        true
    }

    /// The break name this device is meant to play, until the frame that knows the rate decodes it.
    pub fn want_chopper_break(&self) -> Option<String> {
        self.want_chopper_break
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Say which break this device should play, until the frame that knows the rate can load it.
    pub fn set_want_chopper_break(&self, name: Option<String>) {
        *self
            .want_chopper_break
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = name;
    }

    /// The CHOPPER's `SPEED` detent, `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
    pub fn chopper_speed(&self) -> u8 {
        self.chopper_speed.load(Ordering::Relaxed).min(2)
    }

    /// Point the CHOPPER's `SPEED` detent, clamped to `0..=2`.
    pub fn set_chopper_speed(&self, speed: u8) {
        self.chopper_speed.store(speed.min(2), Ordering::Relaxed);
    }

    /// Whether this device's sample player (or the CHOPPER) is in pitch-preserving `STRETCH` mode.
    pub fn stretch(&self) -> bool {
        self.stretch.load(Ordering::Relaxed)
    }

    /// Turn pitch-preserving `STRETCH` mode on or off.
    pub fn set_stretch(&self, on: bool) {
        self.stretch.store(on, Ordering::Relaxed);
    }

    /// Whether the CHOPPER's `STRETCH` mode preserves pitch while `SPEED` changes duration.
    ///
    /// The CHOPPER shares the one backing atomic with the sample players, so its mode and theirs are one field.
    pub fn chopper_stretch(&self) -> bool {
        self.stretch()
    }

    /// Turn the CHOPPER's pitch-preserving `STRETCH` mode on or off.
    pub fn set_chopper_stretch(&self, on: bool) {
        self.set_stretch(on);
    }

    /// Whether this device's `STRETCH` uses the `LIVE` WSOLA engine (`true`) or the spectral/prepared `HI-Q` engine
    /// (`false`). `LIVE` by default on the sample players and `HI-Q` on the CHOPPER.
    pub fn stretch_live(&self) -> bool {
        self.stretch_live.load(Ordering::Relaxed)
    }

    /// Switch this device's `STRETCH` quality: `true` is `LIVE`, `false` is `HI-Q`.
    pub fn set_stretch_live(&self, live: bool) {
        self.stretch_live.store(live, Ordering::Relaxed);
    }

    /// Whether the CHOPPER's `STRETCH` uses the `LIVE` WSOLA engine (`true`) or the `HI-Q` prepared Signalsmith
    /// rendition (`false`); the CHOPPER's name for [`SharedState::stretch_live`].
    pub fn chopper_live(&self) -> bool {
        self.stretch_live()
    }

    /// Switch the CHOPPER's `STRETCH` quality: `true` is `LIVE`, `false` is `HI-Q`.
    pub fn set_chopper_live(&self, live: bool) {
        self.set_stretch_live(live);
    }

    /// Whether `REPEAT RANDOM` re-rolls the pattern each regeneration bar.
    pub fn repeat_random(&self) -> bool {
        self.repeat_random.load(Ordering::Relaxed)
    }

    /// Turn `REPEAT RANDOM` on or off.
    pub fn set_repeat_random(&self, on: bool) {
        self.repeat_random.store(on, Ordering::Relaxed);
    }

    /// The `BARS` cadence of `REPEAT RANDOM`, a whole number from 1 to 16.
    pub fn repeat_random_bars(&self) -> usize {
        usize::from(self.repeat_random_bars.load(Ordering::Relaxed))
    }

    /// Set the `BARS` cadence, clamped into `1..=16`.
    pub fn set_repeat_random_bars(&self, bars: usize) {
        let clamped = repeat_random_control::bars_clamped(bars);
        self.repeat_random_bars
            .store(clamped as u8, Ordering::Relaxed);
    }

    /// The density this device's `RANDOM` box draws at, `0.0..=1.0`.
    pub fn random_density(&self) -> f32 {
        self.random_density.get()
    }

    /// Set this device's `RANDOM` density, clamped to `0.0..=1.0`; a non-finite number lands on the launch default.
    pub fn set_random_density(&self, density: f32) {
        let density = if density.is_finite() {
            density.clamp(0.0, 1.0)
        } else {
            crate::ui::randomise::DEFAULT_DENSITY
        };
        self.random_density.set(density);
    }

    /// The scale this device's `RANDOM` box draws from. A byte past the catalogue reads as the last entry, as the
    /// catalogue does.
    pub fn random_scale(&self) -> Scale {
        Scale::from_index(usize::from(self.random_scale.load(Ordering::Relaxed)))
    }

    /// Set the scale this device's `RANDOM` box draws from.
    pub fn set_random_scale(&self, scale: Scale) {
        self.random_scale
            .store(scale.index() as u8, Ordering::Relaxed);
    }

    /// This device's roll mode. A byte past the catalogue reads as the last entry, as the catalogue does.
    pub fn random_mode(&self) -> RandomMode {
        RandomMode::from_index(usize::from(self.random_mode.load(Ordering::Relaxed)))
    }

    /// Set this device's roll mode.
    pub fn set_random_mode(&self, mode: RandomMode) {
        self.random_mode
            .store(mode.index() as u8, Ordering::Relaxed);
    }

    /// The song's key, read from the rack's shared song runtime; `None` is `OFF`.
    pub fn song_key(&self) -> Option<SongKey> {
        self.song.song_key()
    }

    /// Set the song's key on the rack's shared song runtime; `None` is `OFF`.
    pub fn set_song_key(&self, key: Option<SongKey>) {
        self.song.set_song_key(key);
    }

    /// Whether this device's `KEY` toggle is stored on, whether or not a song key is chosen.
    pub fn force_key(&self) -> bool {
        self.force_key.load(Ordering::Relaxed)
    }

    /// Set this device's `KEY` toggle.
    pub fn set_force_key(&self, on: bool) {
        self.force_key.store(on, Ordering::Relaxed);
    }

    /// Whether this device follows the song key: its kind has a scale, `KEY` is toggled on **and** a song key is
    /// chosen. A stored toggle with the key `OFF` is inert and resumes when a key is next set; DRUMS and CHOPPER have
    /// no song key (`DeviceKind::has_song_key`), so they never follow it.
    pub fn force_key_active(&self) -> bool {
        self.active_song_key().is_some()
    }

    /// The song key this device follows, loading the key once: `None` when the kind has no song key, `KEY` is off, or
    /// the key is `OFF`.
    ///
    /// Every accessor that needs both the `KEY` flag and the key goes through this, so a key set between two loads
    /// cannot make one decision from the old key and the next from the new one.
    fn active_song_key(&self) -> Option<SongKey> {
        if !self.kind.has_song_key() || !self.force_key() {
            return None;
        }
        self.song_key()
    }

    /// A played note snapped to the song key while this device follows it; unchanged when `KEY` is off, the key is
    /// `OFF`, or the kind has no song key. When the nearest in-key note falls outside MIDI's `0..=127`, the nearest
    /// in-key note inside the range is chosen instead, so clamping at the edge never lands on an out-of-key note.
    pub fn snap_note(&self, midi: u8) -> u8 {
        let Some(key) = self.active_song_key() else {
            return midi;
        };
        let midi = i32::from(midi);
        let snapped = key.snap_midi(midi);
        if (0..=127).contains(&snapped) {
            return snapped as u8;
        }
        // The nearest in-key note lies past a MIDI edge (e.g. C below an E-major key's C# would snap to B at -1).
        // Clamping that would land on an out-of-key endpoint, so walk outward for the nearest in-key note in range,
        // preferring the lower note on a tie as `snap_midi` does.
        for distance in 1..=127 {
            for candidate in [midi - distance, midi + distance] {
                if (0..=127).contains(&candidate) && key.contains(candidate) {
                    return candidate as u8;
                }
            }
        }
        midi as u8
    }

    /// The notes this device's randomiser draws from: the song key's set while `KEY` is active, the device's own scale
    /// otherwise.
    pub fn random_pitch_set(&self) -> PitchSet {
        match self.active_song_key() {
            Some(key) => PitchSet::of_key(key),
            None => PitchSet::of_scale(self.random_scale()),
        }
    }

    /// The per-step mutation probability of the CHOPPER's `REPEAT RANDOM`, `0.0..=1.0`.
    pub fn chopper_amount(&self) -> f32 {
        self.chopper_amount.get()
    }

    /// Set the `AMOUNT`, clamped to `0.0..=1.0`; a non-finite number lands on the launch default.
    pub fn set_chopper_amount(&self, amount: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            DEFAULT_CHOPPER_AMOUNT
        };
        self.chopper_amount.set(amount);
    }

    /// The Junior patch a Junior device plays, if one has been resolved.
    pub fn junior_patch(&self) -> Option<Arc<JuniorPatch>> {
        self.junior_patch.load_full()
    }

    /// The bank-qualified Junior voice a document or a pick asked for.
    pub fn want_junior_patch(&self) -> Option<JuniorVoice> {
        self.want_junior_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The bank-qualified Junior voice last published into `junior_patch`.
    pub fn junior_voice(&self) -> Option<JuniorVoice> {
        self.junior_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Ask for a Junior voice by bank and name; `None` means the first built-in voice.
    pub fn set_want_junior_patch(&self, voice: Option<JuniorVoice>) {
        *self
            .want_junior_patch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = voice;
    }

    /// Publish a resolved Junior patch and its bank-qualified identity together.
    pub fn set_junior_patch(&self, patch: Arc<JuniorPatch>, voice: JuniorVoice) {
        // Loading a voice moves the shared `ADSR` box to the envelope that voice launches on — the same seed the
        // engine applies from the patch — so the box shows the voice's own attack/decay/sustain/release and the
        // machine hears it. A dial turn afterwards is the live override, as `adopt_patch` seeds the tone knobs.
        self.amp_env.set(patch.amp_env());
        self.junior_patch.store(Some(patch));
        *self
            .junior_voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(voice);
    }

    /// Edit the live Junior patch and publish a fresh `Arc` so the audio thread adopts it.
    ///
    /// Keep the voice identity: a turn of a dial changes the sound, not which bank voice is loaded. Callers compare the
    /// value first — a frame that turns nothing must not re-seed the engine's voices.
    pub fn edit_junior(&self, edit: impl FnOnce(&mut JuniorPatch)) {
        let mut patch = match self.junior_patch() {
            Some(patch) => (*patch).clone(),
            None => acid_core::junior::default_patch(),
        };
        edit(&mut patch);
        self.junior_patch.store(Some(Arc::new(patch)));
    }

    /// Publish a whole patch, and nothing else — the **reload** path, for the rate change that re-decodes every device's
    /// samples. The player's six tone positions survive it, because a rate is not a sound.
    pub fn set_patch(&self, patch: Arc<Patch>) {
        self.patch.store(Some(patch));
    }

    /// Take `patch` as the patch this sampler plays, **and seed the six tone knobs from it** — the load and pick path, where
    /// [`SharedState::set_patch`] is the reload.
    ///
    /// The two are different questions and must stay two methods, as `adopt_kit`/`set_kit` are. A patch is a sound, not only
    /// a sample set: choosing one moves the six knobs to the positions it launches on, exactly where an effect's kind change
    /// puts its five. A *reload* must not, or every device change would undo a hand's work on the tone.
    pub fn adopt_patch(&self, patch: Arc<Patch>) {
        self.seed_tone(patch.launch);
        self.set_patch(patch);
    }

    /// Move the six tone knobs to a patch's launch positions, and nothing else.
    ///
    /// The half of [`SharedState::adopt_patch`] a pick needs **before** the rate is known: a launch is six numbers, while the
    /// patch's samples are the part that waits for the stream. One writer for "where a patch puts the knobs", so a pick and a
    /// load cannot land them differently.
    pub fn seed_tone(&self, launch: Tone) {
        let Tone {
            tuning,
            cutoff,
            resonance,
            env_mod,
            decay,
            accent,
        } = launch;
        self.tuning.set(tuning);
        self.cutoff.set(cutoff);
        self.resonance.set(resonance);
        self.env_mod.set(env_mod);
        self.decay.set(decay);
        self.accent.set(accent);
    }

    /// One of the sampler's two LFOs, as the machine takes it. An index past the end reads the last, as the catalogue does.
    pub fn lfo(&self, index: usize) -> Setting {
        self.lfos[index.min(LFOS - 1)].get()
    }

    /// Whether one of the sampler's two LFOs is on. An index past the end reads the last, as the catalogue does.
    pub fn lfo_on(&self, index: usize) -> bool {
        self.lfos[index.min(LFOS - 1)].on.load(Ordering::Relaxed)
    }

    /// Switch one of the sampler's two LFOs on or off. Off zeroes its output while its phase keeps running.
    pub fn set_lfo_on(&self, index: usize, on: bool) {
        self.lfos[index.min(LFOS - 1)]
            .on
            .store(on, Ordering::Relaxed);
    }

    /// Point one field of one of the sampler's two LFOs, leaving the other four alone: a learned controller writes
    /// only its own field, so a concurrent hand edit cannot be clobbered by a stale five-field snapshot.
    pub fn set_lfo_rate(&self, index: usize, rate: f32) {
        self.lfos[index.min(LFOS - 1)]
            .rate
            .set(rate.clamp(0.0, 1.0));
    }

    pub fn set_lfo_depth(&self, index: usize, depth: f32) {
        self.lfos[index.min(LFOS - 1)]
            .depth
            .set(depth.clamp(0.0, 1.0));
    }

    pub fn set_lfo_shape(&self, index: usize, shape: Shape) {
        self.lfos[index.min(LFOS - 1)]
            .shape
            .store(shape.index() as u8, Ordering::Relaxed);
    }

    pub fn set_lfo_dest(&self, index: usize, dest: Dest) {
        let index = index.min(LFOS - 1);
        let dest = if dest.allowed_on(index) {
            dest
        } else {
            Dest::Pitch
        };
        self.lfos[index]
            .dest
            .store(dest.index() as u8, Ordering::Relaxed);
    }

    pub fn set_lfo_retrigger(&self, index: usize, steps: u8) {
        self.lfos[index.min(LFOS - 1)]
            .retrigger
            .store(clamp_retrigger(steps), Ordering::Relaxed);
    }

    /// Point one of the sampler's two LFOs. An index past the end writes the last.
    pub fn set_lfo(&self, index: usize, mut setting: Setting) {
        let index = index.min(LFOS - 1);
        if !setting.dest.allowed_on(index) {
            setting.dest = Dest::Pitch;
        }
        self.lfos[index].set(setting);
    }

    /// The sampler's `ZONE` selector position.
    pub fn zone(&self) -> u8 {
        self.zone.load(Ordering::Relaxed)
    }

    /// Point the `ZONE` selector. A load's first caller: a document says which zone the selector was on.
    pub fn set_zone(&self, zone: u8) {
        self.zone.store(zone, Ordering::Relaxed);
    }

    /// This drum machine's selected voice.
    pub fn drum_voice(&self) -> Drum {
        Drum::ALL
            .get(usize::from(self.drum_voice.load(Ordering::Relaxed)))
            .copied()
            .unwrap_or(Drum::Kick)
    }

    /// Select this drum machine's voice: the face and a learned `DrumVoice` selector read the same cell.
    pub fn set_drum_voice(&self, drum: Drum) {
        self.drum_voice.store(drum.index() as u8, Ordering::Relaxed);
    }

    /// The drum machine's trigger-row to voice mapping, in `Drum::ALL` row order. Default identity.
    pub fn drum_mapping(&self) -> [Drum; Drum::ALL.len()] {
        let packed = self.drum_swap.load(Ordering::Relaxed);
        std::array::from_fn(|slot| {
            let index = ((packed >> (slot * DRUM_MAPPING_BITS)) & DRUM_MAPPING_MASK) as usize;
            Drum::ALL.get(index).copied().unwrap_or(Drum::Kick)
        })
    }

    /// Replace the drum machine's trigger-row to voice mapping. Runtime state only; not saved.
    pub fn set_drum_mapping(&self, mapping: [Drum; Drum::ALL.len()]) {
        let mut packed = 0u64;
        for (slot, drum) in mapping.iter().enumerate() {
            packed |= u64::from(drum.index() as u8) << (slot * DRUM_MAPPING_BITS);
        }
        self.drum_swap.store(packed, Ordering::Relaxed);
    }

    /// Restore the drum machine's identity mapping, leaving `SWAP` mode as set.
    pub fn reset_drum_swap(&self) {
        self.drum_swap
            .store(drum_identity_mapping(), Ordering::Relaxed);
    }

    /// Whether the drum machine's `SWAP` performance mode is on.
    pub fn drum_swap_mode(&self) -> bool {
        self.drum_swap_mode.load(Ordering::Relaxed)
    }

    /// Set the drum machine's `SWAP` performance mode. Runtime state only; not saved and does not dirty.
    pub fn set_drum_swap_mode(&self, on: bool) {
        self.drum_swap_mode.store(on, Ordering::Relaxed);
    }

    /// Leave the latest dial value for the UI thread's kit edit seam, capturing the selected voice at message time.
    pub fn request_drum_dial(&self, voice: Drum, dial: Dial, value: f32) {
        let packed = DRUM_REQUEST_VALID
            | ((voice.index() as u64) << 32)
            | u64::from(value.clamp(0.0, 1.0).to_bits());
        self.drum_dial_requests[dial.index()].store(packed, Ordering::Relaxed);
    }

    /// Take a pending drum dial edit, if any.
    pub fn take_drum_dial(&self, dial: Dial) -> Option<(Drum, f32)> {
        let packed = self.drum_dial_requests[dial.index()].swap(0, Ordering::Relaxed);
        if packed & DRUM_REQUEST_VALID == 0 {
            return None;
        }
        let voice = ((packed >> 32) & 0xFF) as usize;
        let value = f32::from_bits((packed & 0xFFFF_FFFF) as u32);
        Some((Drum::ALL.get(voice).copied()?, value))
    }

    /// Leave a pending drum filter edit for the UI thread, capturing the selected voice at message time.
    pub fn request_drum_filter(&self, voice: Drum, kind: FilterKind) {
        let packed = DRUM_REQUEST_VALID | ((voice.index() as u64) << 8) | kind.index() as u64;
        self.drum_filter_request.store(packed, Ordering::Relaxed);
    }

    /// Take a pending drum filter edit, if any.
    pub fn take_drum_filter(&self) -> Option<(Drum, FilterKind)> {
        let packed = self.drum_filter_request.swap(0, Ordering::Relaxed);
        if packed & DRUM_REQUEST_VALID == 0 {
            return None;
        }
        let voice = ((packed >> 8) & 0xFF) as usize;
        let kind = FilterKind::ALL.get((packed & 0xFF) as usize).copied()?;
        Some((Drum::ALL.get(voice).copied()?, kind))
    }

    /// Accumulate a learned octave step (positive up, negative down) for this device's pattern.
    pub fn add_octave_delta(&self, steps: i32) {
        self.octave_delta.fetch_add(steps, Ordering::Relaxed);
    }

    /// Take the accumulated octave steps, if any.
    pub fn take_octave_delta(&self) -> i32 {
        self.octave_delta.swap(0, Ordering::Relaxed)
    }

    /// Ask for a voice to be heard, stopped or running. The renderer drains it at the next block; the trigger row is also
    /// ORed into [`SharedState::drum_hits`] so the next frame lights the row at once rather than waiting for that block.
    pub fn request_audition(&self, drum: Drum) {
        // `Drum::index` is the only spelling of a voice's slot, and this is the one place it becomes the `-1`-sentinel number.
        self.audition.store(drum.index() as i32, Ordering::Relaxed);
        self.note_drum_hits(drum.bit());
    }

    /// Take the voice a panel asked to hear, if any: one swap, as [`SharedState::take_pattern_request`] does it.
    pub fn take_audition(&self) -> Option<Drum> {
        let requested = self.audition.swap(-1, Ordering::Relaxed);
        usize::try_from(requested)
            .ok()
            .and_then(|slot| Drum::ALL.get(slot).copied())
    }

    /// Publish the trigger rows a block struck: `rows` is a mask of [`Drum::bit`]s over the grid rows, ORed into the
    /// word [`crate::ui::PanelState::drain_drum_hits`] takes. Called by the renderer once a block that struck something,
    /// so it holds no lock and allocates nothing.
    pub fn note_drum_hits(&self, rows: u16) {
        self.drum_hits.fetch_or(u32::from(rows), Ordering::Relaxed);
    }

    /// Take the trigger rows hit since the last take, or `0`: one swap, so the panel sees each burst once.
    pub fn take_drum_hits(&self) -> u16 {
        self.drum_hits.swap(0, Ordering::Relaxed) as u16
    }

    /// Drop every held note, queued note and pending audition, for panic. The audio thread cuts its voices when the
    /// mixer sees the rack's panic generation.
    pub fn panic(&self) {
        self.notes.release_all();
        self.waiting.clear();
        self.audition.store(-1, Ordering::Relaxed);
        self.drum_hits.store(0, Ordering::Relaxed);
        self.midi_accent.store(false, Ordering::Relaxed);
    }

    /// Which pattern is playing, `0..64`; `main` keeps this in step with the bank.
    pub fn pattern_index(&self) -> usize {
        self.pattern_index.load(Ordering::Relaxed).max(0) as usize
    }

    pub fn set_pattern_index(&self, index: usize) {
        self.pattern_index.store(index as i32, Ordering::Relaxed);
    }

    /// Take the pattern a controller asked for, if any. Drained by `main`, which owns the bank.
    pub fn take_pattern_request(&self) -> Option<usize> {
        let requested = self.pattern_request.swap(-1, Ordering::Relaxed);
        (requested >= 0).then_some(requested as usize)
    }

    /// The pattern a learned controller has selected but not yet heard.
    ///
    /// The swap waits for the bar, so between messages the sounding pattern (`pattern_index`) is still the old one while
    /// the fader has already moved on. A controller's pickup has to measure against what it is holding — the selection —
    /// or the second message of a sweep would look like a hand on the knob and be dropped.
    pub fn pattern_selected(&self) -> usize {
        let selected = self.pattern_selected.load(Ordering::Relaxed);
        if selected >= 0 {
            selected as usize
        } else {
            self.pattern_index()
        }
    }

    /// Record the pattern a controller has selected. `main` sets this when it takes a request and when it adopts a
    /// pattern, so the selection and the sound never disagree for longer than a bar.
    pub fn set_pattern_selected(&self, index: usize) {
        self.pattern_selected.store(index as i32, Ordering::Relaxed);
    }

    /// Follow the sounding pattern again: nothing is waiting for the bar.
    pub fn clear_pattern_selected(&self) {
        self.pattern_selected.store(-1, Ordering::Relaxed);
    }

    /// Clone-on-write one step. Stray indices are ignored: this is reachable from the UI.
    pub fn set_step(&self, index: usize, step: Step) {
        if index >= self.pattern().len() {
            return;
        }
        self.pattern.rcu(|current| {
            let mut next = **current;
            next.steps[index] = step;
            Arc::new(next)
        });
    }

    /// Clone-on-write one note append into the first free slot. Returns the slot the note landed in, or `None` when
    /// the note is invalid or the table is full. Stray edits still publish only through the `ArcSwap`.
    pub fn add_note(&self, note: acid_core::pattern::Note) -> Option<usize> {
        let mut slot = None;
        self.pattern.rcu(|current| {
            let mut next = **current;
            slot = next.add_note(note);
            Arc::new(next)
        });
        slot
    }

    /// Clone-on-write one note slot, or clear it with `None`. A slot past the table is ignored.
    pub fn set_note(&self, slot: usize, note: Option<acid_core::pattern::Note>) {
        if slot >= acid_core::pattern::MAX_NOTES {
            return;
        }
        self.pattern.rcu(|current| {
            let mut next = **current;
            next.set_note(slot, note);
            Arc::new(next)
        });
    }

    /// Clone-on-write clearing one note slot. A slot past the table is ignored.
    pub fn remove_note(&self, slot: usize) {
        if slot >= acid_core::pattern::MAX_NOTES {
            return;
        }
        self.pattern.rcu(|current| {
            let mut next = **current;
            next.remove_note(slot);
            Arc::new(next)
        });
    }

    /// Change the pattern's grid, as the `GRID` key does: one copy-on-write of the whole pattern, the same seam
    /// `set_step` uses, so the audio thread hears it on its next block.
    ///
    /// A narrower bar **holds** the steps it cannot play — that rule is `Pattern::with_grid`'s, the one place it lives,
    /// and the caller counts what a press stops playing (`Pattern::held_steps_beyond`). Nothing is destroyed.
    pub fn set_grid(&self, grid: Grid) {
        self.pattern
            .rcu(|current| Arc::new((**current).with_grid(grid)));
    }

    pub fn status(&self) -> AudioStatus {
        match self.status.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn set_status(&self, status: AudioStatus) {
        match self.status.lock() {
            Ok(mut guard) => *guard = status,
            Err(poisoned) => *poisoned.into_inner() = status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_starts_unmuted_and_remembers_being_muted() {
        let s = SharedState::new();
        assert!(!s.is_muted(), "a fresh device is audible");
        s.set_mute(true);
        assert!(s.is_muted());
        s.set_mute(false);
        assert!(!s.is_muted());
    }

    #[test]
    fn midi_activity_starts_at_zero_and_counts_each_mark() {
        let s = SharedState::new();
        assert_eq!(s.midi_activity(), 0);
        s.mark_midi_input();
        assert_eq!(s.midi_activity(), 1);
        s.mark_midi_input();
        s.mark_midi_input();
        assert_eq!(s.midi_activity(), 3);
    }

    #[test]
    fn midi_activity_is_independent_per_state() {
        let a = SharedState::new();
        let b = SharedState::new();
        a.mark_midi_input();
        a.mark_midi_input();
        assert_eq!(a.midi_activity(), 2);
        assert_eq!(
            b.midi_activity(),
            0,
            "one device's activity does not touch another's"
        );
    }

    #[test]
    fn the_last_note_wins_and_a_release_frees_its_slot() {
        let notes = Notes::new();
        assert_eq!(notes.last(), None, "nothing is held");
        assert_eq!(notes.iter().count(), 0);

        notes.press(60);
        notes.press(64);
        assert_eq!(notes.last(), Some(64), "the newer note is the last one");
        assert_eq!(notes.iter().collect::<Vec<_>>(), vec![60, 64]);

        notes.release(64);
        assert_eq!(notes.last(), Some(60), "the older note is still held");
        assert_eq!(notes.iter().collect::<Vec<_>>(), vec![60]);

        notes.release(60);
        assert_eq!(notes.last(), None);
        assert_eq!(notes.iter().count(), 0, "a released slot is empty again");
    }

    #[test]
    fn notes_keep_each_notes_velocity_and_release_only_its_own() {
        let notes = Notes::new();
        notes.press_with_velocity(60, 100);
        notes.press_with_velocity(64, 30);
        assert_eq!(notes.velocity(60), Some(100));
        assert_eq!(notes.velocity(64), Some(30));
        assert_eq!(notes.velocity(72), None);
        assert_eq!(notes.last_with_velocity(), Some((64, 30)));
        assert_eq!(
            notes.iter_with_velocity().collect::<Vec<_>>(),
            vec![(60, 100), (64, 30)]
        );
        assert!(notes.accent(60));
        assert!(!notes.accent(64));

        notes.release(64);
        assert_eq!(
            notes.velocity(60),
            Some(100),
            "the other note keeps its velocity"
        );
        assert_eq!(notes.velocity(64), None);
        assert_eq!(
            notes.iter_with_velocity().collect::<Vec<_>>(),
            vec![(60, 100)]
        );

        notes.press(70);
        assert_eq!(notes.velocity(70), Some(127));
        assert!(!notes.accent(70), "a keyboard default is not an accent");
    }

    #[test]
    fn a_ninth_note_takes_the_oldest_slot() {
        let notes = Notes::new();
        for midi in 60..68 {
            notes.press(midi);
        }
        assert_eq!(notes.iter().count(), 8, "eight slots, and no more");

        notes.press(70);
        let held: Vec<u8> = notes.iter().collect();
        assert_eq!(held.len(), 8);
        assert!(!held.contains(&60), "the oldest note gave up its slot");
        assert!(held.contains(&70), "the newest note has one");
        assert_eq!(notes.last(), Some(70));
    }

    #[test]
    fn a_release_that_was_never_pressed_changes_nothing() {
        let notes = Notes::new();
        notes.press(60);
        let before = notes.version();
        notes.release(72);
        assert_eq!(notes.version(), before, "no change, no new version");
        assert_eq!(notes.iter().collect::<Vec<_>>(), vec![60]);
    }

    #[test]
    fn the_version_moves_on_every_change_and_only_then() {
        let notes = Notes::new();
        let start = notes.version();
        assert_eq!(notes.version(), start, "reading is not changing");

        notes.press(60);
        let pressed = notes.version();
        assert_ne!(pressed, start);

        notes.press(60);
        assert_eq!(
            notes.version(),
            pressed,
            "the same note again is not a change"
        );

        notes.release(60);
        assert_ne!(notes.version(), pressed);
        assert_eq!(notes.last(), None);
    }

    #[test]
    fn a_mapped_note_is_held_as_its_played_note_and_released_by_its_origin() {
        let notes = Notes::new();
        notes.press_mapped(61, 60);

        assert_eq!(
            notes.played_for_origin(61),
            Some(60),
            "the origin remembers the played note"
        );
        assert_eq!(notes.played_for_origin(60), None, "61 was the origin");
        assert_eq!(
            notes.iter().collect::<Vec<_>>(),
            vec![60],
            "iter reports the played note, not the origin"
        );
        assert_eq!(notes.last(), Some(60));
        assert_eq!(
            notes.velocity(60),
            Some(acid_core::pattern::DEFAULT_VELOCITY)
        );

        notes.release(60);
        assert_eq!(
            notes.last(),
            Some(60),
            "release is by origin, so releasing the played note leaves the slot held"
        );

        notes.release(61);
        assert_eq!(notes.last(), None);
        assert_eq!(notes.iter().count(), 0);
        assert_eq!(notes.played_for_origin(61), None);
    }

    #[test]
    fn a_mapped_press_keeps_velocity_and_accent_and_ignores_a_duplicate_played_note() {
        let notes = Notes::new();
        notes.press_with_velocity_mapped(61, 60, 100);
        assert_eq!(notes.velocity(60), Some(100));
        assert!(notes.accent(60));
        assert_eq!(notes.last_with_velocity(), Some((60, 100)));

        notes.press_mapped(62, 60);
        assert_eq!(
            notes.iter().collect::<Vec<_>>(),
            vec![60],
            "a second origin playing an already held note is ignored"
        );
        notes.release(62);
        assert_eq!(
            notes.played_for_origin(61),
            Some(60),
            "the ignored origin did not take the slot"
        );

        // The same origin pressed again while held never takes a second slot.
        notes.press_mapped(61, 62);
        assert_eq!(
            notes.iter().collect::<Vec<_>>(),
            vec![60],
            "one press per origin"
        );
        assert_eq!(notes.release_origin(61), Some(60));
    }

    #[test]
    fn release_origin_returns_the_played_note_and_release_all_clears_origins() {
        let notes = Notes::new();
        notes.press_mapped(61, 60);
        assert_eq!(notes.release_origin(61), Some(60));
        assert!(notes.is_empty());
        assert_eq!(notes.played_for_origin(61), None);
        assert_eq!(notes.release_origin(61), None, "nothing left to release");

        notes.press_mapped(61, 60);
        notes.press_mapped(63, 62);
        notes.release_all();
        assert!(notes.is_empty());
        assert_eq!(notes.played_for_origin(61), None);
        assert_eq!(notes.played_for_origin(63), None);
    }

    /// The mirror is a state, not a bool: a paused device is silent and is not playing, and the byte survives the round trip
    /// that `Rack::sync_transport` performs on it every time the rack moves.
    #[test]
    fn the_transport_mirror_carries_all_three_states() {
        use crate::device::Transport;

        let s = SharedState::new();
        assert_eq!(s.transport(), Transport::Stopped);
        assert!(!s.is_playing());

        for state in Transport::ALL {
            s.set_transport(state);
            assert_eq!(s.transport(), state, "{state:?} must survive the mirror");
            assert_eq!(s.is_playing(), state == Transport::Playing, "{state:?}");
        }

        // A byte nobody wrote reads as Stopped rather than as some third state: a transport is not a thing to guess at.
        s.set_transport(Transport::Paused);
        s.transport.store(9, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(s.transport(), Transport::Stopped);
    }

    #[test]
    fn status_round_trips() {
        let s = SharedState::new();
        assert_eq!(s.status(), AudioStatus::Starting);
        s.set_status(AudioStatus::Running {
            device: "PipeWire".to_string(),
            sample_rate: 48_000,
        });
        assert_eq!(
            s.status(),
            AudioStatus::Running {
                device: "PipeWire".to_string(),
                sample_rate: 48_000
            }
        );
    }

    #[test]
    fn defaults_sound_like_a_patch_not_a_silence() {
        let s = SharedState::new();
        assert!((s.tempo_bpm.get() - DEFAULT_BPM).abs() < 1e-6);
        assert!(s.volume.get() > 0.5);
    }

    #[test]
    fn repeat_random_defaults_and_bars_follow_the_catalogue() {
        for kind in DeviceKind::ALL.into_iter().filter(|kind| match kind {
            DeviceKind::Drums => false,
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => true,
        }) {
            let state = SharedState::for_kind(kind);
            assert!(
                !state.repeat_random(),
                "{kind:?} starts with REPEAT RANDOM off"
            );
            assert_eq!(state.repeat_random_bars(), 1, "{kind:?} starts at BARS 1");
        }

        let state = SharedState::new();
        state.set_repeat_random(true);
        assert!(state.repeat_random());
        state.set_repeat_random(false);
        assert!(!state.repeat_random());

        for (bars, expected) in [
            (0, 1),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (8, 8),
            (12, 12),
            (16, 16),
            (99, 16),
        ] {
            state.set_repeat_random_bars(bars);
            assert_eq!(
                state.repeat_random_bars(),
                expected,
                "bars {bars} clamps to {expected}"
            );
        }
    }

    /// The `RANDOM` box's dials and mode are per device, default to half-full `CHROM` `POLY`, and one device's edits
    /// never move another's.
    #[test]
    fn random_settings_are_per_device_and_follow_their_catalogues() {
        use crate::ui::randomise::{DEFAULT_DENSITY, RandomMode};

        for kind in DeviceKind::ALL {
            let state = SharedState::for_kind(kind);
            assert!(
                (state.random_density() - DEFAULT_DENSITY).abs() < 1e-6,
                "{kind:?} starts at density 0.5"
            );
            assert_eq!(
                state.random_scale(),
                Scale::Chromatic,
                "{kind:?} starts on CHROM"
            );
            assert_eq!(
                state.random_mode(),
                RandomMode::Poly,
                "{kind:?} starts in POLY"
            );
        }

        let state = SharedState::new();
        state.set_random_density(1.5);
        assert_eq!(state.random_density(), 1.0);
        state.set_random_density(-0.5);
        assert_eq!(state.random_density(), 0.0);
        state.set_random_density(f32::NAN);
        assert!(
            (state.random_density() - DEFAULT_DENSITY).abs() < 1e-6,
            "a non-finite density lands on the launch default"
        );
        state.set_random_density(0.25);
        assert_eq!(state.random_density(), 0.25);

        for scale in Scale::ALL {
            state.set_random_scale(scale);
            assert_eq!(state.random_scale(), scale);
        }
        state.random_scale.store(99, Ordering::Relaxed);
        assert_eq!(
            state.random_scale(),
            Scale::ALL[Scale::ALL.len() - 1],
            "a raw scale index past the catalogue clamps to the last"
        );

        for mode in RandomMode::ALL {
            state.set_random_mode(mode);
            assert_eq!(state.random_mode(), mode);
        }
        state.random_mode.store(99, Ordering::Relaxed);
        assert_eq!(
            state.random_mode(),
            RandomMode::ALL[RandomMode::ALL.len() - 1],
            "a raw mode index past the catalogue clamps to the last"
        );

        let first = SharedState::new();
        let second = SharedState::new();
        first.set_random_density(0.75);
        first.set_random_scale(Scale::Minor);
        first.set_random_mode(RandomMode::Mono);
        assert!((first.random_density() - 0.75).abs() < 1e-6);
        assert_eq!(first.random_scale(), Scale::Minor);
        assert_eq!(first.random_mode(), RandomMode::Mono);
        assert!(
            (second.random_density() - DEFAULT_DENSITY).abs() < 1e-6,
            "one device's density does not touch another's"
        );
        assert_eq!(second.random_scale(), Scale::Chromatic);
        assert_eq!(second.random_mode(), RandomMode::Poly);
    }

    /// A song key is shared by every machine on one song runtime, while `KEY` is each device's own; with `KEY` off, or the
    /// key OFF, played notes and the randomiser stay exactly as they were.
    #[test]
    fn the_song_key_and_force_key_snap_and_drive_the_randomiser() {
        use crate::song_key::{KeyMode, PitchSet, SongKey};
        use acid_core::pitch::Pitch;

        let state = SharedState::new();
        assert_eq!(state.song_key(), None, "a fresh device's song has no key");
        assert!(!state.force_key(), "a fresh device does not force the key");
        assert!(!state.force_key_active());
        assert_eq!(state.snap_note(61), 61, "with the key OFF nothing snaps");
        assert_eq!(
            state.random_pitch_set(),
            PitchSet::of_scale(Scale::Chromatic),
            "with the key OFF the randomiser draws from the device scale"
        );

        let c_maj = SongKey {
            root: Pitch::C,
            mode: KeyMode::Major,
        };
        state.set_song_key(Some(c_maj));
        assert_eq!(state.song_key(), Some(c_maj));
        assert!(!state.force_key_active(), "a key alone does not force it");
        assert_eq!(state.snap_note(61), 61, "KEY off leaves the note alone");
        assert_eq!(state.random_pitch_set().root(), 0);
        assert_eq!(state.random_pitch_set().scale(), Scale::Chromatic);

        state.set_force_key(true);
        assert!(state.force_key());
        assert!(state.force_key_active());
        assert_eq!(state.snap_note(61), 60, "C#4 snaps to C4");
        assert_eq!(state.snap_note(66), 65, "F#4 snaps to F4");
        let set = state.random_pitch_set();
        assert_eq!(set.root(), 0);
        assert_eq!(set.scale(), Scale::Major, "KEY on draws from the song key");

        state.set_random_scale(Scale::Minor);
        assert_eq!(
            state.random_pitch_set().scale(),
            Scale::Major,
            "the song key wins over the device scale while KEY is on"
        );

        state.set_force_key(false);
        assert_eq!(
            state.snap_note(61),
            61,
            "KEY off returns to unsnapped notes"
        );
        assert_eq!(
            state.random_pitch_set(),
            PitchSet::of_scale(Scale::Minor),
            "KEY off returns to the device scale"
        );

        // Stored KEY with the song key cleared is inert, and the stored flag stays on for when a key returns.
        state.set_force_key(true);
        state.set_song_key(None);
        assert!(state.force_key(), "the stored toggle is still on");
        assert!(
            !state.force_key_active(),
            "no song key means nothing to force"
        );
        assert_eq!(state.snap_note(61), 61);
        assert_eq!(
            state.random_pitch_set(),
            PitchSet::of_scale(Scale::Minor),
            "the device scale returns while the song key is OFF"
        );

        // One standalone state's key is not another's.
        let other = SharedState::new();
        assert_eq!(other.song_key(), None);
        assert!(!other.force_key());
        other.set_song_key(Some(c_maj));
        other.set_force_key(true);
        assert_eq!(other.snap_note(61), 60);
        assert_eq!(
            state.snap_note(61),
            61,
            "one state's key does not move another"
        );
    }

    /// Snapping must stay inside MIDI's range without clamping to an out-of-key endpoint: E major's nearest note to
    /// MIDI 0 (C) is B at -1, so the nearest in-key note inside the range (C# at 1) is chosen instead.
    #[test]
    fn snap_note_chooses_the_nearest_in_key_note_inside_midi_range() {
        use crate::song_key::{KeyMode, SongKey};
        use acid_core::pitch::Pitch;

        let state = SharedState::new();
        let e_major = SongKey {
            root: Pitch::E,
            mode: KeyMode::Major,
        };
        state.set_song_key(Some(e_major));
        state.set_force_key(true);
        assert_eq!(
            state.snap_note(0),
            1,
            "E MAJ C snaps up to C# instead of clamping -1 to out-of-key C"
        );
        assert_eq!(
            state.snap_note(127),
            126,
            "E MAJ G at the top edge snaps down to F#"
        );

        let d_minor = SongKey {
            root: Pitch::D,
            mode: KeyMode::Minor,
        };
        state.set_song_key(Some(d_minor));
        assert_eq!(
            state.snap_note(127),
            127,
            "D MIN G is in key at the top edge"
        );

        // Every key and every MIDI note lands on an in-key note inside the range.
        for key in SongKey::ALL {
            state.set_song_key(Some(key));
            for midi in 0..=127u8 {
                let snapped = state.snap_note(midi);
                assert!(
                    key.contains(i32::from(snapped)),
                    "{} snapped MIDI {midi} to out-of-key {snapped}",
                    key.label()
                );
            }
        }
    }

    /// Only the scale-bearing kinds follow the song key: DRUMS map GM percussion notes and CHOPPER maps slice numbers,
    /// so neither snaps a played note, forces the randomiser, nor reports `KEY` active even with a key chosen and the
    /// stored toggle on.
    #[test]
    fn a_kind_without_a_song_key_never_follows_it() {
        use crate::song_key::{KeyMode, SongKey};
        use acid_core::pitch::Pitch;

        let c_maj = SongKey {
            root: Pitch::C,
            mode: KeyMode::Major,
        };
        for kind in DeviceKind::ALL {
            let state = SharedState::for_kind(kind);
            state.set_song_key(Some(c_maj));
            state.set_force_key(true);
            assert_eq!(state.force_key_active(), kind.has_song_key(), "{kind:?}");
            if kind.has_song_key() {
                assert_eq!(state.snap_note(61), 60, "{kind:?}: C#4 snaps to C4");
                assert_eq!(state.random_pitch_set().scale(), Scale::Major, "{kind:?}");
            } else {
                assert_eq!(
                    state.snap_note(61),
                    61,
                    "{kind:?}: a percussion/slice note is never snapped"
                );
                assert_eq!(
                    state.random_pitch_set(),
                    PitchSet::of_scale(state.random_scale()),
                    "{kind:?}: the device scale stays"
                );
            }
        }
    }

    /// A fresh device is audible, and the mask it starts with agrees with the kit it holds. What this cannot show: the default
    /// kit mutes nothing, so a constructor that seeded a bare `0` would pass this too. The pack itself is pinned by
    /// `drums::tests::a_kit_packs_its_mutes_in_catalogue_order`; this catches a non-zero seed and a mask that disagrees with the
    /// kit in the swap.
    #[test]
    fn the_drum_mute_mask_starts_from_the_kit() {
        let s = SharedState::new();
        assert_eq!(
            s.drum_mute.load(Ordering::Relaxed),
            u32::from(s.kit().mute_mask()),
            "the mask the engine reads is the mutes of the kit the device holds"
        );
        assert_eq!(
            s.drum_mute.load(Ordering::Relaxed),
            0,
            "a fresh device mutes nothing"
        );
    }

    /// A loaded kit's mutes are the device's starting mask, and an edit's are not: the two are different questions, which is
    /// why `adopt_kit` and `set_kit` are two methods. A kit that ships with a voice muted has to arrive muted; a dial turn must
    /// not reset the mutes a player set by hand.
    #[test]
    fn a_loaded_kit_seeds_the_mute_mask_and_an_edit_does_not() {
        let s = SharedState::new();
        let mut kit = default_kit();
        kit.name = "Mine".to_string();
        kit.voices[Drum::Kick.index()].mute = true;
        kit.voices[Drum::Shaker.index()].mute = true;
        s.adopt_kit(kit);

        let expected = (1u32 << Drum::Kick.index()) | (1u32 << Drum::Shaker.index());
        assert_eq!(
            s.drum_mute.load(Ordering::Relaxed),
            expected,
            "a loaded kit's own mutes are the mask the engine reads"
        );
        assert_eq!(s.kit().name, "Mine");

        // An edit publishes a kit and leaves the mask alone: this is the dial-drag path.
        let mut edited = (*s.kit()).clone();
        edited.voices[Drum::Kick.index()].decay_ms = 111.0;
        s.set_kit(Arc::new(edited));
        assert_eq!(
            s.drum_mute.load(Ordering::Relaxed),
            expected,
            "an edit is not a load, so the player's mutes survive it"
        );
    }

    /// The drum hit mask is a burst of trigger rows from the audio thread: `note_drum_hits` ORs, one take drains
    /// every bit that landed since the last, and a panic drops a pending burst so the next frame does not flash a hit
    /// the player cut.
    #[test]
    fn the_drum_hit_mask_accumulates_and_panic_clears_it() {
        let s = SharedState::new();
        s.note_drum_hits(0b101);
        s.note_drum_hits(0b10);
        assert_eq!(s.take_drum_hits(), 0b111, "both bursts are in the one word");
        assert_eq!(s.take_drum_hits(), 0, "a take drains the mask");

        s.note_drum_hits(0b1010);
        s.panic();
        assert_eq!(s.take_drum_hits(), 0, "panic drops a pending hit mask");
    }

    /// The audition slot is a request, not a live voice: `-1` is the codebase's "nothing pending", and one swap drains it.
    #[test]
    fn nothing_is_auditioned_until_a_voice_asks() {
        let s = SharedState::new();
        assert_eq!(s.take_audition(), None, "-1 means nothing is waiting");

        s.request_audition(Drum::Kick);
        assert_eq!(
            s.take_audition(),
            Some(Drum::Kick),
            "the first voice is not a sentinel"
        );
        assert_eq!(s.take_audition(), None, "a request is drained once");

        s.request_audition(Drum::Shaker);
        assert_eq!(
            s.take_audition(),
            Some(Drum::Shaker),
            "the last voice is not past the end of the catalogue"
        );
        assert_eq!(s.take_audition(), None);
    }

    /// A panel audition is also a trigger-row note: the row lights on the next frame even before the renderer serves it.
    #[test]
    fn an_audition_request_notes_its_trigger_row() {
        let s = SharedState::new();
        s.request_audition(Drum::Snare);
        assert_eq!(s.take_drum_hits(), Drum::Snare.bit());
        s.request_audition(Drum::Kick);
        assert_eq!(
            s.take_drum_hits(),
            Drum::Kick.bit(),
            "each audition names its own row"
        );
    }

    #[test]
    fn a_fresh_slot_sends() {
        // A slot nobody has touched is a send: that is the console every song was written on.
        assert_eq!(EffectSlot::new(EffectKind::Reverb).routing(), Routing::Send);
        assert_eq!(
            EffectSlot::new(EffectKind::Pump).play_routing(),
            Routing::Insert
        );
        assert_eq!(
            EffectSlot::new(EffectKind::Vocoder).play_routing(),
            Routing::Insert,
            "a vocoder replaces the carrier, so it always sits in the channel"
        );
        assert_eq!(
            EffectSlot::new(EffectKind::Robot).play_routing(),
            Routing::Insert,
            "a robot is a vocoder too, so it always sits in the channel"
        );
        let mutator = EffectSlot::new(EffectKind::Mutator);
        assert_eq!(mutator.play_routing(), Routing::Send);
        mutator.set_routing(Routing::Insert);
        assert_eq!(
            mutator.play_routing(),
            Routing::Insert,
            "a mutator is wet-only, so it follows its stored routing"
        );
        assert_eq!(EffectSlot::default().routing(), Routing::Send);
    }

    #[test]
    fn a_slot_holds_nine_knobs_and_a_mode_byte() {
        assert_eq!(FX_KNOBS, 9);
        let slot = EffectSlot::new(EffectKind::Reverb);
        assert_eq!(slot.mode(), 0);
        slot.set_mode(2);
        assert_eq!(slot.mode(), 2);
        assert_eq!(slot.knob(8), 0.0);
    }

    #[test]
    fn picking_robot_brings_its_launch_positions() {
        let slot = EffectSlot::new(EffectKind::Vocoder);
        slot.set_knob(0, 1.0);
        slot.set_knob(3, 0.9);
        slot.set_kind(EffectKind::Robot);
        assert_eq!(
            [
                slot.knob(0),
                slot.knob(1),
                slot.knob(2),
                slot.knob(3),
                slot.knob(4),
                slot.knob(5),
                slot.knob(6),
                slot.knob(7),
                slot.knob(8),
            ],
            [0.0, 0.9, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "picking ROBOT lands on its own launch positions"
        );
        assert_eq!(slot.play_routing(), Routing::Insert);
    }

    #[test]
    fn picking_mutator_resets_nine_knobs_switches_and_mode() {
        let slot = EffectSlot::new(EffectKind::Delay);
        for index in 0..FX_KNOBS {
            slot.set_knob(index, 0.8);
        }
        slot.set_switch(0, true);
        slot.set_switch(1, true);
        slot.set_mode(2);
        slot.set_kind(EffectKind::Mutator);
        let knobs: [f32; FX_KNOBS] = std::array::from_fn(|index| slot.knob(index));
        assert_eq!(knobs, EffectKind::Mutator.launch());
        assert!(!slot.switch(0));
        assert!(!slot.switch(1));
        assert_eq!(slot.mode(), 0);

        slot.set_switch(0, true);
        slot.set_mode(1);
        slot.set_kind(EffectKind::Pump);
        assert!(!slot.switch(0));
        assert!(!slot.switch(1));
        assert_eq!(slot.mode(), 0, "every reset kind clears the mode byte too");
    }

    #[test]
    fn a_slots_sample_round_trips_and_starts_empty() {
        let slot = EffectSlot::new(EffectKind::Vocoder);
        assert!(slot.sample().is_none(), "a fresh vocoder has no sample");
        let sample: Arc<[f32]> = Arc::from(vec![0.25f32, -0.5, 0.75]);
        slot.set_sample(Some(Arc::clone(&sample)));
        let held = slot.sample().expect("the sample is held");
        assert!(Arc::ptr_eq(&held, &sample));
        assert_eq!(&*held, &[0.25, -0.5, 0.75]);
        slot.set_sample(None);
        assert!(slot.sample().is_none(), "clearing the sample leaves none");
    }

    #[test]
    fn picking_pump_brings_its_launch_positions_but_other_kinds_keep_theirs() {
        let slot = EffectSlot::new(EffectKind::Reverb);
        slot.set_knob(0, 0.2);
        slot.set_knob(1, 0.3);
        slot.set_knob(2, 0.4);
        slot.set_kind(EffectKind::Delay);
        assert_eq!([slot.knob(0), slot.knob(1), slot.knob(2)], [0.2, 0.3, 0.4]);

        slot.set_kind(EffectKind::Pump);
        assert_eq!(
            [
                slot.knob(0),
                slot.knob(1),
                slot.knob(2),
                slot.knob(3),
                slot.knob(4),
                slot.knob(5),
                slot.knob(6),
                slot.knob(7),
                slot.knob(8),
            ],
            EffectKind::Pump.launch()
        );
        slot.set_knob(0, 0.9);
        slot.set_kind(EffectKind::Pump);
        assert_eq!(slot.knob(0), 0.9, "re-picking the same kind is not a reset");
    }

    #[test]
    fn picking_amp_after_pump_resets_and_pump_after_amp_resets() {
        // Both kinds reset on pick, so the hop between them must reset too: a fresh AMP picked over a PUMP must land at
        // its launch (MASTER 0.7, not PUMP's knob 5 = 0.0 → silence), and a PUMP picked back must land on its own launch.
        let slot = EffectSlot::new(EffectKind::Pump);
        slot.set_kind(EffectKind::Amp);
        assert_eq!(
            [
                slot.knob(0),
                slot.knob(1),
                slot.knob(2),
                slot.knob(3),
                slot.knob(4),
                slot.knob(5),
                slot.knob(6),
                slot.knob(7),
                slot.knob(8),
            ],
            EffectKind::Amp.launch(),
            "picking AMP over PUMP resets all nine to launch"
        );

        slot.set_knob(0, 0.9);
        slot.set_kind(EffectKind::Amp);
        assert_eq!(
            slot.knob(0),
            0.9,
            "re-picking AMP keeps the hand's positions"
        );

        slot.set_kind(EffectKind::Pump);
        assert_eq!(
            [
                slot.knob(0),
                slot.knob(1),
                slot.knob(2),
                slot.knob(3),
                slot.knob(4),
                slot.knob(5),
                slot.knob(6),
                slot.knob(7),
                slot.knob(8),
            ],
            EffectKind::Pump.launch(),
            "picking PUMP back over AMP resets to PUMP's launch"
        );
    }

    #[test]
    fn a_fresh_slot_has_no_key() {
        // A slot nobody has touched compresses its own sound: `0` is SELF, and a fresh compressor starts there.
        assert_eq!(EffectSlot::new(EffectKind::Compressor).sidechain(), 0);
    }

    #[test]
    fn a_fresh_slot_keys_post_fader() {
        // A slot nobody has touched listens to its source after that track's fader — the tap the compressor round shipped — so an old
        // song and a zeroed byte mean the sound they already had.
        let slot = EffectSlot::new(EffectKind::Compressor);
        assert!(
            !slot.key_pre(),
            "a fresh key listens after the source fader"
        );
        slot.set_key_pre(true);
        assert!(slot.key_pre(), "and the byte is the only truth");
    }

    #[test]
    fn note_edits_are_clone_on_write_and_ignore_bad_slots() {
        use acid_core::pattern::Note;
        use acid_core::pitch::Pitch;

        let s = SharedState::for_kind(DeviceKind::PolySampler);
        let before = s.pattern();
        let note = Note::new(Pitch::C, 3, 100, false, 2, 3);
        let slot = s.add_note(note).expect("a free slot");
        let added = s.pattern();
        assert!(!Arc::ptr_eq(&before, &added), "an add publishes a new Arc");
        assert_eq!(slot, 0);
        assert_eq!(added.notes().collect::<Vec<_>>(), vec![&note]);

        let moved = Note::new(Pitch::C, 3, 90, true, 4, 1);
        s.set_note(slot, Some(moved));
        let edited = s.pattern();
        assert!(!Arc::ptr_eq(&added, &edited), "an edit publishes a new Arc");
        assert_eq!(edited.notes().collect::<Vec<_>>(), vec![&moved]);

        s.set_note(usize::MAX, Some(moved));
        s.remove_note(usize::MAX);
        assert!(
            Arc::ptr_eq(&edited, &s.pattern()),
            "a bad slot changes nothing"
        );

        s.remove_note(slot);
        let removed = s.pattern();
        assert!(
            !Arc::ptr_eq(&edited, &removed),
            "a remove publishes a new Arc"
        );
        assert_eq!(removed.note_count(), 0);

        let full = SharedState::for_kind(DeviceKind::PolySampler);
        for index in 0..acid_core::pattern::MAX_NOTES {
            let at = (index % acid_core::pattern::PATTERN_SLOTS) as u8;
            assert!(
                full.add_note(Note::new(Pitch::C, 3, 127, false, at, 1))
                    .is_some()
            );
        }
        assert!(
            full.add_note(Note::new(Pitch::C, 3, 127, false, 0, 1))
                .is_none(),
            "the table refuses when full"
        );
    }

    #[test]
    fn the_drum_mapping_defaults_to_identity_and_packs_every_voice_exactly() {
        let state = SharedState::new();
        assert_eq!(
            state.drum_mapping(),
            Drum::ALL,
            "a fresh drum machine plays each trigger row as its own voice"
        );
        assert!(!state.drum_swap_mode(), "SWAP starts off");

        // A permutation that moves every row, so a packer that drops or shifts one entry cannot pass.
        let mut mapping = Drum::ALL;
        mapping.rotate_left(5);
        state.set_drum_mapping(mapping);
        assert_eq!(
            state.drum_mapping(),
            mapping,
            "all sixteen four-bit entries round-trip through the packing"
        );

        state.set_drum_swap_mode(true);
        assert!(state.drum_swap_mode());
        state.reset_drum_swap();
        assert_eq!(
            state.drum_mapping(),
            Drum::ALL,
            "RESET restores the identity mapping"
        );
        assert!(state.drum_swap_mode(), "RESET leaves SWAP mode as set");
        state.set_drum_swap_mode(false);
        assert!(!state.drum_swap_mode());
    }

    #[test]
    fn lfos_start_on_and_round_trip_their_switch() {
        let state = SharedState::new();
        for index in 0..LFOS {
            assert!(state.lfo_on(index), "LFO {index} starts on");
            assert!(state.lfo(index).on, "LFO {index} reports on");
        }

        state.set_lfo_on(0, false);
        assert!(!state.lfo_on(0));
        assert!(!state.lfo(0).on, "lfo(0).on reflects the switch");
        assert!(state.lfo_on(1), "the other LFO is untouched");
        state.set_lfo_on(0, true);
        assert!(state.lfo_on(0));

        let mut setting = state.lfo(0);
        setting.on = false;
        state.set_lfo(0, setting);
        assert!(!state.lfo_on(0), "set_lfo writes the on flag");
        assert!(!state.lfo(0).on);
    }
}
