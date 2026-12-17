//! The rack-level performance map: one table of MIDI inputs to performance targets, with focus, learn and one-shot
//! requests for the UI thread.
//!
//! The map is read on the MIDI thread (a short linear scan, no lock and no allocation) and replaced on the UI thread through
//! an `ArcSwap`. Continuous targets write the same atomics the mouse writes; button targets act on the press edge; actions
//! the UI thread owns leave lock-free request cells for `main` to drain once a frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

use acid_core::bank::PATTERNS_PER_BANK;
use acid_core::timing::{MAX_BPM, MIN_BPM, clamp_bpm};
use arc_swap::ArcSwap;

use crate::device::{BusState, GlobalMix};
use crate::knobs::Knob;
use crate::midi::message::MidiEvent;
use crate::state::{Pickup, SharedState};

/// The most bindings one map may hold. The lookup is a linear scan over at most this many entries on the MIDI thread.
pub const MAX_BINDINGS: usize = 64;

/// How close a controller has to be to the knob to count as already on it: two and a half of its 128 steps.
pub const PICKUP_TOLERANCE: f32 = 0.02;

/// One MIDI input that can be bound to a performance target.
///
/// `channel` is the wire channel `0..=15`; `None` matches any channel. New learn records the arriving channel as
/// `Some(channel)`; templates for single-channel controllers use `None` where their CCs do not repeat.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
pub enum MidiInput {
    Cc { channel: Option<u8>, cc: u8 },
    Note { channel: Option<u8>, note: u8 },
}

impl MidiInput {
    /// Whether `channel` satisfies the binding's channel filter.
    pub fn channel_matches(self, channel: u8) -> bool {
        match self {
            MidiInput::Cc { channel: only, .. } | MidiInput::Note { channel: only, .. } => {
                only.is_none_or(|one| one == channel)
            }
        }
    }

    /// The message a binding follows, for the map card: `CC 74`, `NOTE 36`, and only a channel suffix when it is not the
    /// first channel.
    pub fn label(self) -> String {
        let (word, value, channel) = match self {
            MidiInput::Cc { channel, cc } => ("CC", cc, channel),
            MidiInput::Note { channel, note } => ("NOTE", note, channel),
        };
        match channel {
            Some(channel) if channel != 0 => format!("{word} {value} CH {}", channel + 1),
            _ => format!("{word} {value}"),
        }
    }

    fn from_event(event: MidiEvent) -> Option<MidiInput> {
        match event {
            MidiEvent::ControlChange { channel, cc, .. } => Some(MidiInput::Cc {
                channel: Some(channel),
                cc,
            }),
            MidiEvent::NoteOn { channel, note, .. } | MidiEvent::NoteOff { channel, note, .. } => {
                Some(MidiInput::Note {
                    channel: Some(channel),
                    note,
                })
            }
            MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => None,
        }
    }

    fn matches_event(self, event: MidiEvent) -> bool {
        let Some(got_channel) = event.channel() else {
            return false;
        };
        if !self.channel_matches(got_channel) {
            return false;
        }
        match (self, event) {
            (MidiInput::Cc { cc, .. }, MidiEvent::ControlChange { cc: gcc, .. }) => cc == gcc,
            (MidiInput::Note { note, .. }, MidiEvent::NoteOn { note: gnote, .. })
            | (MidiInput::Note { note, .. }, MidiEvent::NoteOff { note: gnote, .. }) => {
                note == gnote
            }
            (MidiInput::Cc { .. }, MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. })
            | (
                MidiInput::Note { .. },
                MidiEvent::ControlChange { .. }
                | MidiEvent::Clock
                | MidiEvent::Start
                | MidiEvent::Stop
                | MidiEvent::Continue,
            )
            | (
                MidiInput::Cc { .. },
                MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue,
            ) => false,
        }
    }
}

/// Which device a focused-device target acts on.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DeviceScope {
    /// The selected machine, resolved through the rack's published list of device numbers.
    Focused,
    /// One device by its stable number, which is what a v29 per-device map migrates into and what a template's track
    /// placement resolves to.
    Device(usize),
}

/// Which effect (or EQ) the six focused-effect controls act on.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum EffectFocus {
    TrackFx0,
    TrackFx1,
    GlobalFx0,
    GlobalFx1,
    TrackEq,
    GlobalEq,
}

impl EffectFocus {
    /// Every focus, in the order the map card and the `EFFECT NEXT` action walk.
    pub const ALL: [EffectFocus; 6] = [
        EffectFocus::TrackFx0,
        EffectFocus::TrackFx1,
        EffectFocus::GlobalFx0,
        EffectFocus::GlobalFx1,
        EffectFocus::TrackEq,
        EffectFocus::GlobalEq,
    ];

    /// Where this focus sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|focus| *focus == self)
            .expect("every focus is in ALL")
    }

    /// The focus at `index`, clamped into the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The word the map card and the `EFFECT` focus readback print.
    pub fn label(self) -> &'static str {
        match self {
            EffectFocus::TrackFx0 => "TRACK FX 1",
            EffectFocus::TrackFx1 => "TRACK FX 2",
            EffectFocus::GlobalFx0 => "GLOBAL FX 1",
            EffectFocus::GlobalFx1 => "GLOBAL FX 2",
            EffectFocus::TrackEq => "TRACK EQ",
            EffectFocus::GlobalEq => "GLOBAL EQ",
        }
    }

    fn is_global(self) -> bool {
        match self {
            EffectFocus::TrackFx0 | EffectFocus::TrackFx1 | EffectFocus::TrackEq => false,
            EffectFocus::GlobalFx0 | EffectFocus::GlobalFx1 | EffectFocus::GlobalEq => true,
        }
    }

    fn is_eq(self) -> bool {
        match self {
            EffectFocus::TrackEq | EffectFocus::GlobalEq => true,
            EffectFocus::TrackFx0
            | EffectFocus::TrackFx1
            | EffectFocus::GlobalFx0
            | EffectFocus::GlobalFx1 => false,
        }
    }

    fn slot(self) -> Option<usize> {
        match self {
            EffectFocus::TrackFx0 | EffectFocus::GlobalFx0 => Some(0),
            EffectFocus::TrackFx1 | EffectFocus::GlobalFx1 => Some(1),
            EffectFocus::TrackEq | EffectFocus::GlobalEq => None,
        }
    }

    /// A band slot row, by whether it is a rack row and which slot column it is.
    pub fn for_slot(global: bool, slot: usize) -> Self {
        match (global, slot == 0) {
            (false, true) => EffectFocus::TrackFx0,
            (false, false) => EffectFocus::TrackFx1,
            (true, true) => EffectFocus::GlobalFx0,
            (true, false) => EffectFocus::GlobalFx1,
        }
    }

    /// The EQ band row, by whether it is the rack's or the selected strip's.
    pub fn for_eq(global: bool) -> Self {
        if global {
            EffectFocus::GlobalEq
        } else {
            EffectFocus::TrackEq
        }
    }
}

/// What sort of performance control a target is.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TargetKind {
    /// A continuous dial or fader, with takeover.
    Dial,
    /// A two-state control that toggles on the press edge.
    Toggle,
    /// A one-shot action that fires on the press edge.
    Trigger,
}

/// Everything the rack's performance surface can be bound to.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PerformanceTarget {
    Knob { device: DeviceScope, knob: Knob },
    Volume { device: DeviceScope },
    Swing { device: DeviceScope },
    Pattern { device: DeviceScope },
    Pan { device: DeviceScope },
    Send { device: DeviceScope, slot: u8 },
    GlobalSend { device: DeviceScope, slot: u8 },
    SendPre { device: DeviceScope },
    Mute { device: DeviceScope },

    EffectKnob(u8),
    EffectSwitch(u8),
    EffectOn,

    Tempo,
    MasterVolume,

    FocusDevice(usize),
    FocusNext,
    FocusPrev,
    FocusEffect(EffectFocus),
    EffectNext,
    EffectPrev,
    PatternNext,
    PatternPrev,
    PatternSlot(usize),
    Play,
    Pause,
    Stop,
    Panic,
    Reverse,
    TransposeUp,
    TransposeDown,
    StepMode,
    RollFace,
    MixFace,
    NoteFocus,
}

impl PerformanceTarget {
    /// The action targets that have no face key, in the order the PERFORMANCE card lists them.
    pub fn action_targets() -> Vec<PerformanceTarget> {
        let mut targets = vec![
            PerformanceTarget::Play,
            PerformanceTarget::Pause,
            PerformanceTarget::Stop,
            PerformanceTarget::Panic,
            PerformanceTarget::Reverse,
            PerformanceTarget::TransposeDown,
            PerformanceTarget::TransposeUp,
            PerformanceTarget::StepMode,
            PerformanceTarget::RollFace,
            PerformanceTarget::MixFace,
            PerformanceTarget::FocusPrev,
            PerformanceTarget::FocusNext,
        ];
        for slot in 0..4 {
            targets.push(PerformanceTarget::FocusDevice(slot));
        }
        targets.push(PerformanceTarget::EffectPrev);
        targets.push(PerformanceTarget::EffectNext);
        for focus in EffectFocus::ALL {
            targets.push(PerformanceTarget::FocusEffect(focus));
        }
        for slot in 0..PATTERNS_PER_BANK {
            targets.push(PerformanceTarget::PatternSlot(slot));
        }
        targets.push(PerformanceTarget::PatternPrev);
        targets.push(PerformanceTarget::PatternNext);
        targets.push(PerformanceTarget::NoteFocus);
        targets
    }

    /// Whether this target is continuous (a dial), a toggle or a one-shot trigger.
    pub fn kind(self) -> TargetKind {
        match self {
            PerformanceTarget::Knob { .. }
            | PerformanceTarget::Volume { .. }
            | PerformanceTarget::Swing { .. }
            | PerformanceTarget::Pattern { .. }
            | PerformanceTarget::Pan { .. }
            | PerformanceTarget::Send { .. }
            | PerformanceTarget::GlobalSend { .. }
            | PerformanceTarget::EffectKnob(_)
            | PerformanceTarget::Tempo
            | PerformanceTarget::MasterVolume => TargetKind::Dial,
            PerformanceTarget::SendPre { .. }
            | PerformanceTarget::Mute { .. }
            | PerformanceTarget::EffectSwitch(_)
            | PerformanceTarget::EffectOn
            | PerformanceTarget::NoteFocus => TargetKind::Toggle,
            PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::PatternNext
            | PerformanceTarget::PatternPrev
            | PerformanceTarget::PatternSlot(_)
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::Reverse
            | PerformanceTarget::TransposeUp
            | PerformanceTarget::TransposeDown
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace => TargetKind::Trigger,
        }
    }

    /// Whether a continuous target needs the pickup rule. Waveform snaps to a face and needs no pickup; every other dial
    /// (including the pattern selector) follows the existing takeover rule.
    pub fn takes_pickup(self) -> bool {
        match self {
            PerformanceTarget::Knob {
                knob: Knob::Waveform,
                ..
            } => false,
            PerformanceTarget::Knob { .. }
            | PerformanceTarget::Volume { .. }
            | PerformanceTarget::Swing { .. }
            | PerformanceTarget::Pattern { .. }
            | PerformanceTarget::Pan { .. }
            | PerformanceTarget::Send { .. }
            | PerformanceTarget::GlobalSend { .. }
            | PerformanceTarget::EffectKnob(_)
            | PerformanceTarget::Tempo
            | PerformanceTarget::MasterVolume => true,
            PerformanceTarget::SendPre { .. }
            | PerformanceTarget::Mute { .. }
            | PerformanceTarget::EffectSwitch(_)
            | PerformanceTarget::EffectOn
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::PatternNext
            | PerformanceTarget::PatternPrev
            | PerformanceTarget::PatternSlot(_)
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::Reverse
            | PerformanceTarget::TransposeUp
            | PerformanceTarget::TransposeDown
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::NoteFocus => false,
        }
    }

    /// The caption the performance card shows and the help card uses.
    pub fn label(self) -> String {
        match self {
            PerformanceTarget::Knob { device, knob } => match device {
                DeviceScope::Focused => knob.caption().to_string(),
                DeviceScope::Device(number) => format!("DEV {number} {}", knob.caption()),
            },
            PerformanceTarget::Volume { device } => scoped("VOLUME", device),
            PerformanceTarget::Swing { device } => scoped("SWING", device),
            PerformanceTarget::Pattern { device } => scoped("PATTERN", device),
            PerformanceTarget::Pan { device } => scoped("PAN", device),
            PerformanceTarget::Send { device, slot } => {
                scoped(&format!("SEND {}", usize::from(slot) + 1), device)
            }
            PerformanceTarget::GlobalSend { device, slot } => {
                scoped(&format!("GLOBAL SEND {}", usize::from(slot) + 1), device)
            }
            PerformanceTarget::SendPre { device } => scoped("SEND PRE", device),
            PerformanceTarget::Mute { device } => scoped("MUTE", device),
            PerformanceTarget::EffectKnob(index) => format!("FX KNOB {}", usize::from(index) + 1),
            PerformanceTarget::EffectSwitch(index) => {
                format!("FX SWITCH {}", usize::from(index) + 1)
            }
            PerformanceTarget::EffectOn => "FX ON".to_string(),
            PerformanceTarget::Tempo => "TEMPO".to_string(),
            PerformanceTarget::MasterVolume => "MASTER".to_string(),
            PerformanceTarget::FocusDevice(slot) => format!("DEVICE {}", slot + 1),
            PerformanceTarget::FocusNext => "DEVICE NEXT".to_string(),
            PerformanceTarget::FocusPrev => "DEVICE PREV".to_string(),
            PerformanceTarget::FocusEffect(focus) => format!("EFFECT {}", focus.label()),
            PerformanceTarget::EffectNext => "EFFECT NEXT".to_string(),
            PerformanceTarget::EffectPrev => "EFFECT PREV".to_string(),
            PerformanceTarget::PatternNext => "PATTERN NEXT".to_string(),
            PerformanceTarget::PatternPrev => "PATTERN PREV".to_string(),
            PerformanceTarget::PatternSlot(slot) => format!("PATTERN {}", slot + 1),
            PerformanceTarget::Play => "PLAY".to_string(),
            PerformanceTarget::Pause => "PAUSE".to_string(),
            PerformanceTarget::Stop => "STOP".to_string(),
            PerformanceTarget::Panic => "PANIC".to_string(),
            PerformanceTarget::Reverse => "REVERSE".to_string(),
            PerformanceTarget::TransposeUp => "TRANS +".to_string(),
            PerformanceTarget::TransposeDown => "TRANS -".to_string(),
            PerformanceTarget::StepMode => "STEP".to_string(),
            PerformanceTarget::RollFace => "ROLL".to_string(),
            PerformanceTarget::MixFace => "MIX".to_string(),
            PerformanceTarget::NoteFocus => "NOTE FOCUS".to_string(),
        }
    }
}

fn scoped(word: &str, device: DeviceScope) -> String {
    match device {
        DeviceScope::Focused => word.to_string(),
        DeviceScope::Device(number) => format!("DEV {number} {word}"),
    }
}

/// One slot of the legacy eleven-CC map, in the order v29 files and the factory pairing use. The catalogue emits the
/// factory CCs, the default focused map and the v29 explicit-device migration from one table.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LegacySlot {
    Knob(Knob),
    Volume,
    Tempo,
    Pattern,
    Swing,
}

impl LegacySlot {
    pub const ALL: [LegacySlot; 11] = [
        LegacySlot::Knob(Knob::Waveform),
        LegacySlot::Knob(Knob::Tuning),
        LegacySlot::Knob(Knob::Cutoff),
        LegacySlot::Knob(Knob::Resonance),
        LegacySlot::Knob(Knob::EnvMod),
        LegacySlot::Knob(Knob::Decay),
        LegacySlot::Knob(Knob::Accent),
        LegacySlot::Volume,
        LegacySlot::Tempo,
        LegacySlot::Pattern,
        LegacySlot::Swing,
    ];

    /// The factory controller for this slot.
    pub const fn cc(self) -> u8 {
        match self {
            LegacySlot::Knob(Knob::Waveform) => 20,
            LegacySlot::Knob(Knob::Tuning) => 3,
            LegacySlot::Knob(Knob::Cutoff) => 74,
            LegacySlot::Knob(Knob::Resonance) => 71,
            LegacySlot::Knob(Knob::EnvMod) => 76,
            LegacySlot::Knob(Knob::Decay) => 75,
            LegacySlot::Knob(Knob::Accent) => 5,
            LegacySlot::Volume => 7,
            LegacySlot::Tempo => 72,
            LegacySlot::Pattern => 21,
            LegacySlot::Swing => 73,
        }
    }

    /// What the slot drives on `device`. Tempo is the rack cell, so its device scope is ignored.
    pub const fn target(self, device: DeviceScope) -> PerformanceTarget {
        match self {
            LegacySlot::Knob(knob) => PerformanceTarget::Knob { device, knob },
            LegacySlot::Volume => PerformanceTarget::Volume { device },
            LegacySlot::Tempo => PerformanceTarget::Tempo,
            LegacySlot::Pattern => PerformanceTarget::Pattern { device },
            LegacySlot::Swing => PerformanceTarget::Swing { device },
        }
    }
}

/// The legacy factory CCs in [`LegacySlot::ALL`] order.
pub const fn legacy_factory_ccs() -> [u8; 11] {
    let mut ccs = [0u8; 11];
    let mut index = 0;
    while index < LegacySlot::ALL.len() {
        ccs[index] = LegacySlot::ALL[index].cc();
        index += 1;
    }
    ccs
}

/// One binding: which input, and what it drives.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub input: MidiInput,
    pub target: PerformanceTarget,
}

/// The active map: an ordered list of bindings, plus the template it came from and an optional port-name substring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerformanceMap {
    pub template: Option<String>,
    pub port_match: Option<String>,
    pub note_focus: bool,
    pub bindings: Vec<Binding>,
}

impl Default for PerformanceMap {
    /// The factory pairing of a new session: the seven tone knobs, volume, tempo, pattern and swing on the controllers
    /// every earlier build listened to, acting on the focused machine.
    fn default() -> Self {
        Self {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: LegacySlot::ALL
                .into_iter()
                .map(|slot| Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: slot.cc(),
                    },
                    target: slot.target(DeviceScope::Focused),
                })
                .collect(),
        }
    }
}

impl PerformanceMap {
    /// The word for a target in help lines: the card's caption in lowercase prose.
    pub fn word(target: PerformanceTarget) -> String {
        target.label().to_ascii_lowercase()
    }

    /// Whether `port` names the controller this map was made for. Substring, case-insensitive; `None` matches every port.
    /// Allocation-free because the MIDI thread calls it on every message.
    pub fn matches_port(&self, port: &str) -> bool {
        match &self.port_match {
            None => true,
            Some(wanted) => {
                let needle = wanted.as_bytes();
                if needle.is_empty() {
                    return true;
                }
                port.as_bytes()
                    .windows(needle.len())
                    .any(|window| window.eq_ignore_ascii_case(needle))
            }
        }
    }

    /// The binding for a target, if any.
    pub fn binding_for_target(&self, target: PerformanceTarget) -> Option<Binding> {
        self.bindings
            .iter()
            .copied()
            .find(|binding| binding.target == target)
    }

    /// The input currently bound to a target, for the map card.
    pub fn input_for_target(&self, target: PerformanceTarget) -> Option<MidiInput> {
        self.binding_for_target(target).map(|binding| binding.input)
    }

    /// The target bound to an input, if any. With duplicate legacy inputs, the first in map order wins for readback.
    pub fn target_for_input(&self, input: MidiInput) -> Option<PerformanceTarget> {
        self.bindings
            .iter()
            .find(|binding| binding.input == input)
            .map(|binding| binding.target)
    }

    /// Teach `target` to follow `input`, replacing any binding with the same target or the same input and marking the map
    /// custom. Targets and inputs stay unique; exceeding `MAX_BINDINGS` drops the oldest binding.
    pub fn bind(&mut self, input: MidiInput, target: PerformanceTarget) {
        self.bindings
            .retain(|binding| binding.input != input && binding.target != target);
        if self.bindings.len() >= MAX_BINDINGS {
            self.bindings.remove(0);
        }
        self.bindings.push(Binding { input, target });
        self.template = None;
    }

    /// Clear every binding and return the map to a custom, unbound state.
    pub fn clear(&mut self) {
        self.bindings.clear();
        self.template = None;
        self.port_match = None;
        self.note_focus = false;
    }
}

/// What the UI thread asked `main` to do after draining the MIDI thread's one-shot requests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Requests {
    pub play: bool,
    pub pause: bool,
    pub stop: bool,
    pub panic: bool,
    pub reverse: bool,
    pub transpose_up: bool,
    pub transpose_down: bool,
    pub step_mode: bool,
    pub roll_face: bool,
    pub mix_face: bool,
    pub pattern_next: bool,
    pub pattern_prev: bool,
    pub pattern_slot: Option<usize>,
    pub device_slot: Option<usize>,
    pub effect: Option<EffectFocus>,
}

const REQ_PLAY: u64 = 1 << 0;
const REQ_PAUSE: u64 = 1 << 1;
const REQ_STOP: u64 = 1 << 2;
const REQ_PANIC: u64 = 1 << 3;
const REQ_REVERSE: u64 = 1 << 4;
const REQ_TRANSPOSE_UP: u64 = 1 << 5;
const REQ_TRANSPOSE_DOWN: u64 = 1 << 6;
const REQ_STEP_MODE: u64 = 1 << 7;
const REQ_ROLL: u64 = 1 << 8;
const REQ_MIX: u64 = 1 << 9;
const REQ_PATTERN_NEXT: u64 = 1 << 10;
const REQ_PATTERN_PREV: u64 = 1 << 11;
const NO_SLOT: usize = usize::MAX;

const LEARN_OFF: u8 = 0;
const LEARN_DIAL: u8 = 1;
const LEARN_BUTTON: u8 = 2;

const CAPTURE_VALID: u64 = 1 << 63;

/// The shared performance surface: the map, pickups, button press state, focus, learn capture and one-shot requests.
#[derive(Debug)]
pub struct PerformanceState {
    map: ArcSwap<PerformanceMap>,
    pickup: [Pickup; MAX_BINDINGS],
    pressed: [AtomicBool; MAX_BINDINGS],
    learn_mode: AtomicU8,
    learn_capture: AtomicU64,
    focus_device: AtomicUsize,
    effect_focus: AtomicU8,
    note_focus: AtomicBool,
    requests: AtomicU64,
    device_slot_request: AtomicUsize,
    pattern_slot_request: AtomicUsize,
    effect_request: AtomicU8,
}

impl Default for PerformanceState {
    fn default() -> Self {
        Self::new()
    }
}

impl PerformanceState {
    pub fn new() -> Self {
        Self {
            map: ArcSwap::from_pointee(PerformanceMap::default()),
            pickup: std::array::from_fn(|_| Pickup::new()),
            pressed: std::array::from_fn(|_| AtomicBool::new(false)),
            learn_mode: AtomicU8::new(LEARN_OFF),
            learn_capture: AtomicU64::new(0),
            focus_device: AtomicUsize::new(1),
            effect_focus: AtomicU8::new(EffectFocus::TrackFx0.index() as u8),
            note_focus: AtomicBool::new(false),
            requests: AtomicU64::new(0),
            device_slot_request: AtomicUsize::new(NO_SLOT),
            pattern_slot_request: AtomicUsize::new(NO_SLOT),
            effect_request: AtomicU8::new(u8::MAX),
        }
    }

    /// The current map.
    pub fn map(&self) -> Arc<PerformanceMap> {
        self.map.load_full()
    }

    /// Replace the map, resetting every pickup and every button's press state. A map replacement is a new arrangement, so
    /// a fader that happened to be parked where an old binding was must meet its new knob again.
    pub fn install(&self, map: PerformanceMap) {
        self.note_focus.store(map.note_focus, Ordering::Relaxed);
        self.map.store(Arc::new(map));
        for pickup in &self.pickup {
            pickup.reset();
        }
        for pressed in &self.pressed {
            pressed.store(false, Ordering::Relaxed);
        }
    }

    /// Teach `target` to follow `input`, marking the active map custom.
    pub fn bind(&self, input: MidiInput, target: PerformanceTarget) {
        let mut map = (*self.map.load_full()).clone();
        map.bind(input, target);
        self.install(map);
    }

    /// Start listening for a control of `target`'s kind. A dial accepts CC only; a toggle or trigger accepts CC or Note.
    pub fn learn_start(&self, target: PerformanceTarget) {
        let mode = match target.kind() {
            TargetKind::Dial => LEARN_DIAL,
            TargetKind::Toggle | TargetKind::Trigger => LEARN_BUTTON,
        };
        self.learn_capture.store(0, Ordering::Relaxed);
        self.learn_mode.store(mode, Ordering::Relaxed);
    }

    /// Stop listening, dropping any captured input.
    pub fn cancel_learn(&self) {
        self.learn_mode.store(LEARN_OFF, Ordering::Relaxed);
        self.learn_capture.store(0, Ordering::Relaxed);
    }

    /// Whether a learn is listening.
    pub fn learning(&self) -> bool {
        self.learn_mode.load(Ordering::Relaxed) != LEARN_OFF
    }

    /// The first eligible input captured since [`Self::learn_start`], if any.
    pub fn heard(&self) -> Option<MidiInput> {
        let packed = self.learn_capture.load(Ordering::Relaxed);
        if packed & CAPTURE_VALID == 0 {
            return None;
        }
        let data = (packed & 0xFF) as u8;
        let channel = ((packed >> 8) & 0x0F) as u8;
        let is_note = (packed >> 15) & 1 == 1;
        Some(if is_note {
            MidiInput::Note {
                channel: Some(channel),
                note: data,
            }
        } else {
            MidiInput::Cc {
                channel: Some(channel),
                cc: data,
            }
        })
    }

    pub fn focus_device(&self) -> usize {
        self.focus_device.load(Ordering::Relaxed)
    }

    pub fn set_focus_device(&self, number: usize) {
        self.focus_device.store(number, Ordering::Relaxed);
    }

    pub fn effect_focus(&self) -> EffectFocus {
        EffectFocus::from_index(usize::from(self.effect_focus.load(Ordering::Relaxed)))
    }

    pub fn set_effect_focus(&self, focus: EffectFocus) {
        self.effect_focus
            .store(focus.index() as u8, Ordering::Relaxed);
    }

    pub fn note_focus(&self) -> bool {
        self.note_focus.load(Ordering::Relaxed)
    }

    /// Set the live keyboard-focus mode and keep the map's saved flag in step. Called from the UI thread.
    pub fn set_note_focus(&self, on: bool) {
        self.note_focus.store(on, Ordering::Relaxed);
        self.publish_note_focus();
    }

    /// Bring the map's saved flag up to date with the live atomic. This clones, so call it from the UI thread only.
    pub fn publish_note_focus(&self) {
        let on = self.note_focus();
        let map = self.map.load();
        if map.note_focus != on {
            let mut next = (**map).clone();
            next.note_focus = on;
            self.map.store(Arc::new(next));
        }
    }

    /// Drain the one-shot request cells: called once a frame by the UI thread.
    pub fn take_requests(&self) -> Requests {
        let bits = self.requests.swap(0, Ordering::Relaxed);
        let device_slot = self.device_slot_request.swap(NO_SLOT, Ordering::Relaxed);
        let pattern_slot = self.pattern_slot_request.swap(NO_SLOT, Ordering::Relaxed);
        let effect_index = self.effect_request.swap(u8::MAX, Ordering::Relaxed);
        Requests {
            play: bits & REQ_PLAY != 0,
            pause: bits & REQ_PAUSE != 0,
            stop: bits & REQ_STOP != 0,
            panic: bits & REQ_PANIC != 0,
            reverse: bits & REQ_REVERSE != 0,
            transpose_up: bits & REQ_TRANSPOSE_UP != 0,
            transpose_down: bits & REQ_TRANSPOSE_DOWN != 0,
            step_mode: bits & REQ_STEP_MODE != 0,
            roll_face: bits & REQ_ROLL != 0,
            mix_face: bits & REQ_MIX != 0,
            pattern_next: bits & REQ_PATTERN_NEXT != 0,
            pattern_prev: bits & REQ_PATTERN_PREV != 0,
            pattern_slot: (pattern_slot != NO_SLOT).then_some(pattern_slot),
            device_slot: (device_slot != NO_SLOT).then_some(device_slot),
            effect: (effect_index != u8::MAX)
                .then(|| EffectFocus::from_index(usize::from(effect_index))),
        }
    }

    fn request(&self, bit: u64) {
        self.requests.fetch_or(bit, Ordering::Relaxed);
    }

    fn request_device_slot(&self, slot: usize) {
        self.device_slot_request.store(slot, Ordering::Relaxed);
    }

    fn request_pattern_slot(&self, slot: usize) {
        self.pattern_slot_request.store(slot, Ordering::Relaxed);
    }

    fn request_effect(&self, focus: EffectFocus) {
        self.effect_request
            .store(focus.index() as u8, Ordering::Relaxed);
    }
}

/// Resolve a device scope to one state in the published bus. `Focused` uses the stable device number stored on the
/// performance state, matched against `BusState::numbers`.
pub fn resolve_device<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: DeviceScope,
) -> Option<&'a SharedState> {
    let number = match scope {
        DeviceScope::Focused => state.focus_device(),
        DeviceScope::Device(number) => number,
    };
    let index = bus.numbers.iter().position(|each| *each == number)?;
    bus.slots.get(index).map(Arc::as_ref)
}

/// The focused slot's effect (or EQ), or the rack's for a global focus. Returned as a reference to the two pieces the
/// caller needs through a small enum so both `apply` and the UI readback use the same resolution rule.
pub enum ResolvedEffect<'a> {
    Slot(&'a crate::state::EffectSlot),
    TrackEq(&'a SharedState),
    GlobalEq(&'a GlobalMix),
}

pub fn resolve_effect<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    focus: EffectFocus,
) -> Option<ResolvedEffect<'a>> {
    if focus.is_eq() {
        return Some(if focus.is_global() {
            ResolvedEffect::GlobalEq(&bus.global)
        } else {
            ResolvedEffect::TrackEq(resolve_device(state, bus, DeviceScope::Focused)?)
        });
    }
    let slot = focus.slot()?;
    if focus.is_global() {
        Some(ResolvedEffect::Slot(&bus.global.slots[slot]))
    } else {
        let shared = resolve_device(state, bus, DeviceScope::Focused)?;
        Some(ResolvedEffect::Slot(&shared.slots[slot]))
    }
}

/// How close a controller has to be to a knob to take it over, and whether it now owns the knob.
pub fn takeover(last: Option<f32>, engaged: bool, sent: f32, current: f32) -> bool {
    if engaged {
        return last.is_some_and(|last| (current - last).abs() <= PICKUP_TOLERANCE);
    }
    match last {
        None => (sent - current).abs() <= PICKUP_TOLERANCE,
        Some(last) => {
            let before = last - current;
            let now = sent - current;
            before * now <= 0.0 && (sent - last).abs() > 0.0
        }
    }
}

/// A controller value as a knob position, `0.0..=1.0`.
pub fn cc_value(value: u8) -> f32 {
    f32::from(value) / 127.0
}

fn pattern_number(value: u8) -> usize {
    let zone = f32::from(value) / 128.0 * PATTERNS_PER_BANK as f32;
    (zone as usize).min(PATTERNS_PER_BANK - 1)
}

fn pattern_zone(index: usize) -> f32 {
    (pattern_number_of(index) as f32 + 0.5) / PATTERNS_PER_BANK as f32
}

fn pattern_number_of(index: usize) -> usize {
    usize::from(acid_core::bank::PatternBank::id_of(index).number)
}

fn knob_position(shared: &SharedState, knob: Knob) -> f32 {
    knob.read(shared)
}

fn target_current(
    state: &PerformanceState,
    bus: &BusState,
    target: PerformanceTarget,
) -> Option<f32> {
    match target {
        PerformanceTarget::Knob { device, knob } => {
            resolve_device(state, bus, device).map(|shared| knob_position(shared, knob))
        }
        PerformanceTarget::Volume { device } => {
            resolve_device(state, bus, device).map(|shared| shared.volume.get())
        }
        PerformanceTarget::Swing { device } => {
            resolve_device(state, bus, device).map(|shared| shared.swing.get())
        }
        PerformanceTarget::Pattern { device } => {
            resolve_device(state, bus, device).map(|shared| pattern_zone(shared.pattern_selected()))
        }
        PerformanceTarget::Pan { device } => {
            resolve_device(state, bus, device).map(|shared| (shared.pan.get() + 1.0) * 0.5)
        }
        PerformanceTarget::Send { device, slot } => resolve_device(state, bus, device)
            .and_then(|shared| shared.sends.get(usize::from(slot)).map(|cell| cell.get())),
        PerformanceTarget::GlobalSend { device, slot } => resolve_device(state, bus, device)
            .and_then(|shared| {
                shared
                    .global_sends
                    .get(usize::from(slot))
                    .map(|cell| cell.get())
            }),
        PerformanceTarget::EffectKnob(index) => {
            let index = usize::from(index).min(2);
            match resolve_effect(state, bus, state.effect_focus())? {
                ResolvedEffect::Slot(slot) => Some(slot.knob(index)),
                ResolvedEffect::TrackEq(shared) => Some(match index {
                    0 => shared.eq_low.get(),
                    1 => shared.eq_mid.get(),
                    _ => shared.eq_high.get(),
                }),
                ResolvedEffect::GlobalEq(global) => Some(match index {
                    0 => global.eq_low.get(),
                    1 => global.eq_mid.get(),
                    _ => global.eq_high.get(),
                }),
            }
        }
        PerformanceTarget::Tempo => bus
            .slots
            .first()
            .map(|shared| (shared.tempo_bpm.get() - MIN_BPM) / (MAX_BPM - MIN_BPM)),
        PerformanceTarget::MasterVolume => Some(bus.global.master.get()),
        PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::EffectSwitch(_)
        | PerformanceTarget::EffectOn
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext
        | PerformanceTarget::PatternPrev
        | PerformanceTarget::PatternSlot(_)
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse
        | PerformanceTarget::TransposeUp
        | PerformanceTarget::TransposeDown
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::NoteFocus => None,
    }
}

/// Apply one MIDI event against the performance map. Returns true when the event was consumed by the performance surface
/// (a matching CC, a button Note, or a learn capture); false leaves it for note routing or drops it.
pub fn apply(state: &PerformanceState, bus: &BusState, port: &str, event: MidiEvent) -> bool {
    // Learn captures the first eligible input and consumes it rather than applying it.
    if state.learning() {
        let mode = state.learn_mode.load(Ordering::Relaxed);
        let eligible = match event {
            MidiEvent::ControlChange { .. } => true,
            MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. } => mode == LEARN_BUTTON,
            MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => false,
        };
        if eligible && let Some(input) = MidiInput::from_event(event) {
            let packed = match input {
                MidiInput::Cc { channel, cc } => {
                    CAPTURE_VALID | (u64::from(channel.unwrap_or(0)) << 8) | u64::from(cc)
                }
                MidiInput::Note { channel, note } => {
                    CAPTURE_VALID
                        | (1 << 15)
                        | (u64::from(channel.unwrap_or(0)) << 8)
                        | u64::from(note)
                }
            };
            let _ = state.learn_capture.compare_exchange(
                0,
                packed,
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
            return true;
        }
        // A dial learning only a CC ignores a note entirely, so the note still reaches its ordinary routing rather than
        // triggering whatever note button the old map happened to hold.
        if state.learning() {
            return false;
        }
    }

    let map = state.map.load();
    if !map.matches_port(port) {
        return false;
    }

    match event {
        MidiEvent::ControlChange { value, .. } => {
            let mut consumed = false;
            for (slot, binding) in map.bindings.iter().enumerate().take(MAX_BINDINGS) {
                if !binding.input.matches_event(event) {
                    continue;
                }
                consumed = true;
                match binding.target.kind() {
                    TargetKind::Dial => apply_dial(state, bus, slot, binding.target, value),
                    TargetKind::Toggle | TargetKind::Trigger => {
                        let pressed = value >= 64;
                        let was = state.pressed[slot].swap(pressed, Ordering::Relaxed);
                        if pressed && !was {
                            apply_button(state, bus, binding.target);
                        }
                    }
                }
            }
            consumed
        }
        MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. } => {
            let pressed = match event {
                MidiEvent::NoteOn { velocity, .. } => velocity > 0,
                MidiEvent::NoteOff { .. } => false,
                _ => false,
            };
            let mut consumed = false;
            for (slot, binding) in map.bindings.iter().enumerate().take(MAX_BINDINGS) {
                if !binding.input.matches_event(event) {
                    continue;
                }
                consumed = true;
                match binding.target.kind() {
                    TargetKind::Toggle | TargetKind::Trigger => {
                        let was = state.pressed[slot].swap(pressed, Ordering::Relaxed);
                        if pressed && !was {
                            apply_button(state, bus, binding.target);
                        }
                    }
                    TargetKind::Dial => {}
                }
            }
            consumed
        }
        MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => false,
    }
}

fn apply_dial(
    state: &PerformanceState,
    bus: &BusState,
    slot: usize,
    target: PerformanceTarget,
    value: u8,
) {
    let knob = cc_value(value);
    let written = match target {
        PerformanceTarget::Pattern { .. } => pattern_zone(pattern_number(value)),
        PerformanceTarget::Knob { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::EffectKnob(_)
        | PerformanceTarget::Tempo
        | PerformanceTarget::MasterVolume
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::EffectSwitch(_)
        | PerformanceTarget::EffectOn
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext
        | PerformanceTarget::PatternPrev
        | PerformanceTarget::PatternSlot(_)
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse
        | PerformanceTarget::TransposeUp
        | PerformanceTarget::TransposeDown
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::NoteFocus => knob,
    };
    if target.takes_pickup()
        && let Some(current) = target_current(state, bus, target)
    {
        let pickup = &state.pickup[slot.min(MAX_BINDINGS - 1)];
        let engaged = takeover(pickup.last(), pickup.engaged(), written, current);
        pickup.record(written, engaged);
        if !engaged {
            return;
        }
    }

    match target {
        PerformanceTarget::Knob {
            device,
            knob: which,
        } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                which.publish(shared, knob);
            }
        }
        PerformanceTarget::Volume { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                shared.volume.set(knob);
            }
        }
        PerformanceTarget::Swing { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                shared.swing.set(knob.clamp(0.0, 1.0));
            }
        }
        PerformanceTarget::Pattern { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                let number = pattern_number(value);
                let bank = shared.pattern_index() / PATTERNS_PER_BANK;
                shared.pattern_request.store(
                    (bank * PATTERNS_PER_BANK + number) as i32,
                    Ordering::Relaxed,
                );
            }
        }
        PerformanceTarget::Pan { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                shared.pan.set(knob * 2.0 - 1.0);
            }
        }
        PerformanceTarget::Send { device, slot } => {
            if let Some(shared) = resolve_device(state, bus, device)
                && let Some(cell) = shared.sends.get(usize::from(slot))
            {
                cell.set(knob);
            }
        }
        PerformanceTarget::GlobalSend { device, slot } => {
            if let Some(shared) = resolve_device(state, bus, device)
                && let Some(cell) = shared.global_sends.get(usize::from(slot))
            {
                cell.set(knob);
            }
        }
        PerformanceTarget::EffectKnob(index) => {
            let index = usize::from(index).min(2);
            match resolve_effect(state, bus, state.effect_focus()) {
                Some(ResolvedEffect::Slot(slot)) => slot.set_knob(index, knob),
                Some(ResolvedEffect::TrackEq(shared)) => match index {
                    0 => shared.eq_low.set(knob),
                    1 => shared.eq_mid.set(knob),
                    2 => shared.eq_high.set(knob),
                    _ => {}
                },
                Some(ResolvedEffect::GlobalEq(global)) => match index {
                    0 => global.eq_low.set(knob),
                    1 => global.eq_mid.set(knob),
                    2 => global.eq_high.set(knob),
                    _ => {}
                },
                None => {}
            }
        }
        PerformanceTarget::Tempo => {
            if let Some(shared) = bus.slots.first() {
                shared
                    .tempo_bpm
                    .set(clamp_bpm(MIN_BPM + knob * (MAX_BPM - MIN_BPM)));
                for slot in &bus.slots {
                    slot.tempo_written.store(true, Ordering::Relaxed);
                }
            }
        }
        PerformanceTarget::MasterVolume => bus.global.master.set(knob),
        PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::EffectSwitch(_)
        | PerformanceTarget::EffectOn
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext
        | PerformanceTarget::PatternPrev
        | PerformanceTarget::PatternSlot(_)
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse
        | PerformanceTarget::TransposeUp
        | PerformanceTarget::TransposeDown
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::NoteFocus => {}
    }
}

fn apply_button(state: &PerformanceState, bus: &BusState, target: PerformanceTarget) {
    match target {
        PerformanceTarget::SendPre { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                let now = shared.sends_pre.load(Ordering::Relaxed);
                shared.sends_pre.store(!now, Ordering::Relaxed);
            }
        }
        PerformanceTarget::Mute { device } => {
            if let Some(shared) = resolve_device(state, bus, device) {
                let now = shared.is_muted();
                shared.set_mute(!now);
            }
        }
        PerformanceTarget::EffectSwitch(index) => {
            let index = usize::from(index).min(1);
            if let Some(ResolvedEffect::Slot(slot)) =
                resolve_effect(state, bus, state.effect_focus())
            {
                let now = slot.switch(index);
                slot.set_switch(index, !now);
            }
        }
        PerformanceTarget::EffectOn => match resolve_effect(state, bus, state.effect_focus()) {
            Some(ResolvedEffect::Slot(slot)) => {
                let now = slot.is_on();
                slot.set_on(!now);
            }
            Some(ResolvedEffect::TrackEq(shared)) => {
                let now = shared.eq_on.load(Ordering::Relaxed);
                shared.eq_on.store(!now, Ordering::Relaxed);
            }
            Some(ResolvedEffect::GlobalEq(global)) => {
                let now = global.eq_on.load(Ordering::Relaxed);
                global.eq_on.store(!now, Ordering::Relaxed);
            }
            None => {}
        },
        PerformanceTarget::NoteFocus => {
            // MIDI thread: update the live atomic only, never clone the map. The UI thread publishes it to the map and save.
            let now = state.note_focus();
            state.note_focus.store(!now, Ordering::Relaxed);
        }
        PerformanceTarget::FocusDevice(slot) => {
            if let Some(&number) = bus.numbers.get(slot) {
                state.set_focus_device(number);
            }
            state.request_device_slot(slot);
        }
        PerformanceTarget::FocusNext => {
            let Some(index) = bus
                .numbers
                .iter()
                .position(|number| *number == state.focus_device())
            else {
                return;
            };
            let next = (index + 1) % bus.numbers.len();
            state.set_focus_device(bus.numbers[next]);
            state.request_device_slot(next);
        }
        PerformanceTarget::FocusPrev => {
            let Some(index) = bus
                .numbers
                .iter()
                .position(|number| *number == state.focus_device())
            else {
                return;
            };
            let next = if index == 0 {
                bus.numbers.len() - 1
            } else {
                index - 1
            };
            state.set_focus_device(bus.numbers[next]);
            state.request_device_slot(next);
        }
        PerformanceTarget::FocusEffect(focus) => {
            state.set_effect_focus(focus);
            state.request_effect(focus);
        }
        PerformanceTarget::EffectNext => {
            let next = (state.effect_focus().index() + 1) % EffectFocus::ALL.len();
            let focus = EffectFocus::ALL[next];
            state.set_effect_focus(focus);
            state.request_effect(focus);
        }
        PerformanceTarget::EffectPrev => {
            let current = state.effect_focus().index();
            let prev = if current == 0 {
                EffectFocus::ALL.len() - 1
            } else {
                current - 1
            };
            let focus = EffectFocus::ALL[prev];
            state.set_effect_focus(focus);
            state.request_effect(focus);
        }
        PerformanceTarget::PatternNext => state.request(REQ_PATTERN_NEXT),
        PerformanceTarget::PatternPrev => state.request(REQ_PATTERN_PREV),
        PerformanceTarget::PatternSlot(slot) => {
            state.request_pattern_slot(slot % PATTERNS_PER_BANK)
        }
        PerformanceTarget::Play => state.request(REQ_PLAY),
        PerformanceTarget::Pause => state.request(REQ_PAUSE),
        PerformanceTarget::Stop => state.request(REQ_STOP),
        PerformanceTarget::Panic => state.request(REQ_PANIC),
        PerformanceTarget::Reverse => state.request(REQ_REVERSE),
        PerformanceTarget::TransposeUp => state.request(REQ_TRANSPOSE_UP),
        PerformanceTarget::TransposeDown => state.request(REQ_TRANSPOSE_DOWN),
        PerformanceTarget::StepMode => state.request(REQ_STEP_MODE),
        PerformanceTarget::RollFace => state.request(REQ_ROLL),
        PerformanceTarget::MixFace => state.request(REQ_MIX),
        // Dials are not buttons; a Note or CC press edge on a dial is ignored rather than pretending to be an action.
        PerformanceTarget::Knob { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pattern { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::EffectKnob(_)
        | PerformanceTarget::Tempo
        | PerformanceTarget::MasterVolume => {}
    }
}

/// The active map's bindings as help-card lines, grouped no wider than `width`.
pub fn mapping_lines_for(map: &PerformanceMap, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for binding in &map.bindings {
        let input = match binding.input {
            MidiInput::Cc { channel: None, cc } => format!("CC {cc}"),
            MidiInput::Cc {
                channel: Some(channel),
                cc,
            } => format!("CC {cc} ch{}", channel + 1),
            MidiInput::Note {
                channel: None,
                note,
            } => format!("NOTE {note}"),
            MidiInput::Note {
                channel: Some(channel),
                note,
            } => format!("NOTE {note} ch{}", channel + 1),
        };
        let piece = format!("{input} {}", PerformanceMap::word(binding.target));
        let piece = if line.is_empty() {
            piece
        } else if let Some(rest) = piece.strip_prefix("CC ") {
            rest.to_string()
        } else {
            piece
        };
        if !line.is_empty() && line.len() + 2 + piece.len() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push_str(", ");
        }
        line.push_str(&piece);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The default map's help-card lines, for the static help tests.
pub fn mapping_lines(width: usize) -> Vec<String> {
    mapping_lines_for(&PerformanceMap::default(), width)
}

#[cfg(test)]
mod tests {
    use super::rule_tests::bus_with;
    use super::*;

    fn cc(channel: u8, cc: u8, value: u8) -> MidiEvent {
        MidiEvent::ControlChange { channel, cc, value }
    }

    #[test]
    fn catalogue_labels_are_ascii_and_distinct_and_kinds_cover_every_target() {
        let mut targets = Vec::new();
        for knob in Knob::ALL {
            targets.push(PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob,
            });
        }
        targets.extend([
            PerformanceTarget::Volume {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Swing {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Pattern {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Pan {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Send {
                device: DeviceScope::Focused,
                slot: 0,
            },
            PerformanceTarget::Send {
                device: DeviceScope::Focused,
                slot: 1,
            },
            PerformanceTarget::GlobalSend {
                device: DeviceScope::Focused,
                slot: 0,
            },
            PerformanceTarget::GlobalSend {
                device: DeviceScope::Focused,
                slot: 1,
            },
            PerformanceTarget::SendPre {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Mute {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::EffectKnob(0),
            PerformanceTarget::EffectKnob(1),
            PerformanceTarget::EffectKnob(2),
            PerformanceTarget::EffectSwitch(0),
            PerformanceTarget::EffectSwitch(1),
            PerformanceTarget::EffectOn,
            PerformanceTarget::Tempo,
            PerformanceTarget::MasterVolume,
        ]);
        targets.extend(PerformanceTarget::action_targets());
        let mut labels = Vec::new();
        for target in &targets {
            let label = target.label();
            assert!(label.is_ascii(), "label {label:?} is not ASCII");
            assert!(!label.is_empty());
            assert!(!labels.contains(&label), "duplicate label {label:?}");
            labels.push(label);
            let _ = target.kind();
            let _ = target.takes_pickup();
        }
        for focus in EffectFocus::ALL {
            assert_eq!(EffectFocus::from_index(focus.index()), focus);
            assert!(focus.label().is_ascii());
        }
        for variant in [
            EffectFocus::TrackFx0,
            EffectFocus::TrackFx1,
            EffectFocus::GlobalFx0,
            EffectFocus::GlobalFx1,
            EffectFocus::TrackEq,
            EffectFocus::GlobalEq,
        ] {
            assert!(EffectFocus::ALL.contains(&variant));
        }
    }

    #[test]
    fn a_cc_moves_the_focused_machine_and_leaves_its_neighbour_alone() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 74,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: Knob::Cutoff,
                },
            }],
        });
        perf.set_focus_device(bus.numbers[0]);
        bus.slots[0].cutoff.set(0.2);
        bus.slots[1].cutoff.set(0.2);
        let _ = apply(&perf, &bus, "any", cc(0, 74, 0));
        let _ = apply(&perf, &bus, "any", cc(0, 74, 127));
        assert!((bus.slots[0].cutoff.get() - 1.0).abs() < 1e-3);
        assert!(
            (bus.slots[1].cutoff.get() - 0.2).abs() < 1e-3,
            "neighbour moved"
        );

        perf.set_focus_device(bus.numbers[1]);
        bus.slots[0].cutoff.set(0.2);
        let _ = apply(&perf, &bus, "any", cc(0, 74, 0));
        let _ = apply(&perf, &bus, "any", cc(0, 74, 127));
        assert!((bus.slots[1].cutoff.get() - 1.0).abs() < 1e-3);
        assert!((bus.slots[0].cutoff.get() - 0.2).abs() < 1e-3);
    }

    #[test]
    fn channel_scoped_bindings_keep_two_faders_with_one_cc_apart() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                Binding {
                    input: MidiInput::Cc {
                        channel: Some(0),
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[0]),
                    },
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: Some(1),
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[1]),
                    },
                },
            ],
        });
        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 7, 127)));
        assert!(apply(&perf, &bus, "p", cc(1, 7, 0)));
        assert!(apply(&perf, &bus, "p", cc(1, 7, 127)));
        assert!((bus.slots[0].volume.get() - 1.0).abs() < 1e-3);
        assert!((bus.slots[1].volume.get() - 1.0).abs() < 1e-3);
        bus.slots[0].volume.set(0.1);
        bus.slots[1].volume.set(0.1);
        assert!(
            !apply(&perf, &bus, "p", cc(2, 7, 127)),
            "channel 2 matches neither"
        );

        // Legacy duplicate-input case: a None-channel binding applies to every matching binding for the same input.
        let legacy = PerformanceState::new();
        legacy.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[0]),
                    },
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[1]),
                    },
                },
            ],
        });
        assert!(apply(&legacy, &bus, "p", cc(0, 7, 0)));
        assert!(apply(&legacy, &bus, "p", cc(0, 7, 127)));
        assert!((bus.slots[0].volume.get() - 1.0).abs() < 1e-3);
        assert!((bus.slots[1].volume.get() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_dial_takes_pickup_and_a_map_replacement_resets_it() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 74,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: Knob::Cutoff,
                },
            }],
        });
        perf.set_focus_device(bus.numbers[0]);
        bus.slots[0].cutoff.set(0.8);
        assert!(apply(&perf, &bus, "p", cc(0, 74, 0)));
        assert!(
            (bus.slots[0].cutoff.get() - 0.8).abs() < 1e-3,
            "parked fader jumped"
        );
        assert!(apply(&perf, &bus, "p", cc(0, 74, 127)));
        assert!((bus.slots[0].cutoff.get() - 1.0).abs() < 1e-3);
        bus.slots[0].cutoff.set(0.8);
        let map = (*perf.map()).clone();
        perf.install(map);
        assert!(apply(&perf, &bus, "p", cc(0, 74, 0)));
        assert!(
            (bus.slots[0].cutoff.get() - 0.8).abs() < 1e-3,
            "pickup not reset"
        );
    }

    #[test]
    fn waveform_and_pattern_snap_and_track_controls_write_their_atomics() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        let bind = |input: MidiInput, target: PerformanceTarget| Binding { input, target };
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 1,
                    },
                    PerformanceTarget::Knob {
                        device: DeviceScope::Focused,
                        knob: Knob::Waveform,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 2,
                    },
                    PerformanceTarget::Pattern {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 3,
                    },
                    PerformanceTarget::Volume {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 4,
                    },
                    PerformanceTarget::Pan {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 5,
                    },
                    PerformanceTarget::Send {
                        device: DeviceScope::Focused,
                        slot: 0,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 6,
                    },
                    PerformanceTarget::GlobalSend {
                        device: DeviceScope::Focused,
                        slot: 1,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 7,
                    },
                    PerformanceTarget::Mute {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: None,
                        cc: 8,
                    },
                    PerformanceTarget::SendPre {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    MidiInput::Cc {
                        channel: Some(0),
                        cc: 9,
                    },
                    PerformanceTarget::MasterVolume,
                ),
            ],
        });
        assert!(apply(&perf, &bus, "p", cc(0, 1, 127)));
        assert_eq!(
            bus.slots[0].waveform(),
            acid_core::oscillator::Waveform::from_position(1.0)
        );
        bus.slots[0].pattern_index.store(1, Ordering::Relaxed);
        assert!(apply(&perf, &bus, "p", cc(0, 2, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 2, 127)));
        assert_eq!(
            bus.slots[0].take_pattern_request(),
            Some(PATTERNS_PER_BANK - 1)
        );
        let sweep = |perf: &PerformanceState, bus: &BusState, number: u8| {
            apply(perf, bus, "p", cc(0, number, 0));
            apply(perf, bus, "p", cc(0, number, 127));
        };
        sweep(&perf, &bus, 3);
        assert!((bus.slots[0].volume.get() - 1.0).abs() < 1e-3);
        sweep(&perf, &bus, 4);
        assert!((bus.slots[0].pan.get() - 1.0).abs() < 1e-3);
        sweep(&perf, &bus, 5);
        assert!((bus.slots[0].sends[0].get() - 1.0).abs() < 1e-3);
        sweep(&perf, &bus, 6);
        assert!((bus.slots[0].global_sends[1].get() - 1.0).abs() < 1e-3);
        // Toggles fire on the press edge.
        assert!(apply(&perf, &bus, "p", cc(0, 7, 127)));
        assert!(bus.slots[0].is_muted());
        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert!(bus.slots[0].is_muted());
        assert!(apply(&perf, &bus, "p", cc(0, 8, 127)));
        assert!(bus.slots[0].sends_pre.load(Ordering::Relaxed));
        sweep(&perf, &bus, 9);
        assert!((bus.global.master.get() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_effect_six_control_the_focused_slot_and_eq() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        let mut bindings = vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 10,
                },
                target: PerformanceTarget::EffectKnob(0),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 11,
                },
                target: PerformanceTarget::EffectSwitch(0),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 12,
                },
                target: PerformanceTarget::EffectOn,
            },
        ];
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: std::mem::take(&mut bindings),
        });
        assert_eq!(perf.effect_focus(), EffectFocus::TrackFx0);
        apply(&perf, &bus, "p", cc(0, 10, 0));
        apply(&perf, &bus, "p", cc(0, 10, 127));
        assert!((bus.slots[0].slots[0].knob(0) - 1.0).abs() < 1e-3);
        apply(&perf, &bus, "p", cc(0, 11, 127));
        assert!(bus.slots[0].slots[0].switch(0));
        apply(&perf, &bus, "p", cc(0, 12, 127));
        assert!(bus.slots[0].slots[0].is_on());

        // FocusEffect is a trigger target on a button input.
        let perf2 = PerformanceState::new();
        perf2.set_focus_device(bus.numbers[0]);
        perf2.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                Binding {
                    input: MidiInput::Note {
                        channel: None,
                        note: 40,
                    },
                    target: PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1),
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 10,
                    },
                    target: PerformanceTarget::EffectKnob(1),
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 11,
                    },
                    target: PerformanceTarget::EffectSwitch(0),
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 12,
                    },
                    target: PerformanceTarget::EffectOn,
                },
            ],
        });
        assert!(apply(
            &perf2,
            &bus,
            "p",
            MidiEvent::NoteOn {
                channel: 0,
                note: 40,
                velocity: 127
            }
        ));
        assert_eq!(perf2.effect_focus(), EffectFocus::GlobalFx1);
        apply(&perf2, &bus, "p", cc(0, 10, 0));
        apply(&perf2, &bus, "p", cc(0, 10, 127));
        assert!((bus.global.slots[1].knob(1) - 1.0).abs() < 1e-3);
        apply(&perf2, &bus, "p", cc(0, 11, 0));
        apply(&perf2, &bus, "p", cc(0, 11, 127));
        assert!(bus.global.slots[1].switch(0));
        apply(&perf2, &bus, "p", cc(0, 12, 0));
        apply(&perf2, &bus, "p", cc(0, 12, 127));
        assert!(bus.global.slots[1].is_on());

        // Track EQ uses the three knobs and ON; switches are no-ops.
        perf2.set_effect_focus(EffectFocus::TrackEq);
        apply(&perf2, &bus, "p", cc(0, 10, 0));
        apply(&perf2, &bus, "p", cc(0, 10, 127));
        assert!((bus.slots[0].eq_mid.get() - 1.0).abs() < 1e-3);
        apply(&perf2, &bus, "p", cc(0, 11, 0));
        apply(&perf2, &bus, "p", cc(0, 11, 127));
        assert!(!bus.slots[0].sends_pre.load(Ordering::Relaxed));
        apply(&perf2, &bus, "p", cc(0, 12, 0));
        apply(&perf2, &bus, "p", cc(0, 12, 127));
        assert!(bus.slots[0].eq_on.load(Ordering::Relaxed));

        perf2.set_effect_focus(EffectFocus::GlobalEq);
        apply(&perf2, &bus, "p", cc(0, 10, 0));
        apply(&perf2, &bus, "p", cc(0, 10, 127));
        assert!((bus.global.eq_mid.get() - 1.0).abs() < 1e-3);
        apply(&perf2, &bus, "p", cc(0, 12, 0));
        apply(&perf2, &bus, "p", cc(0, 12, 127));
        assert!(bus.global.eq_on.load(Ordering::Relaxed));
    }

    #[test]
    fn buttons_fire_on_the_press_edge_for_cc_and_notes() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 20,
                    },
                    target: PerformanceTarget::Play,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 21,
                    },
                    target: PerformanceTarget::Mute {
                        device: DeviceScope::Focused,
                    },
                },
                Binding {
                    input: MidiInput::Note {
                        channel: None,
                        note: 36,
                    },
                    target: PerformanceTarget::Play,
                },
            ],
        });
        assert!(apply(&perf, &bus, "p", cc(0, 20, 127)));
        assert!(perf.take_requests().play);
        assert!(!perf.take_requests().play, "one press is one action");
        assert!(apply(&perf, &bus, "p", cc(0, 20, 0)));
        assert!(!perf.take_requests().play);
        assert!(apply(&perf, &bus, "p", cc(0, 20, 127)));
        assert!(perf.take_requests().play);

        assert!(apply(&perf, &bus, "p", cc(0, 21, 127)));
        assert!(bus.slots[0].is_muted());
        assert!(apply(&perf, &bus, "p", cc(0, 21, 0)));
        assert!(bus.slots[0].is_muted(), "release does not toggle back");
        assert!(apply(&perf, &bus, "p", cc(0, 21, 127)));
        assert!(!bus.slots[0].is_muted());

        assert!(apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOn {
                channel: 0,
                note: 36,
                velocity: 100
            }
        ));
        assert!(perf.take_requests().play);
        assert!(bus.slots[0].notes.is_empty(), "consumed note does not play");
        assert!(bus.slots[0].waiting.is_empty(), "nor write a step");
        // Button NoteOn consumed means NoteOff is consumed too, without starting anything.
        assert!(apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOff {
                channel: 0,
                note: 36
            }
        ));
        assert!(!perf.take_requests().play);
        // Unmapped note is not consumed.
        assert!(!apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100
            }
        ));
    }

    #[test]
    fn learn_accepts_cc_for_dials_and_cc_or_note_for_buttons_and_replaces_both_ends() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.learn_start(PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff,
        });
        assert!(!apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOn {
                channel: 0,
                note: 36,
                velocity: 100
            }
        ));
        assert_eq!(perf.heard(), None, "a dial does not learn a note");
        assert!(apply(&perf, &bus, "p", cc(3, 22, 100)));
        assert_eq!(
            perf.heard(),
            Some(MidiInput::Cc {
                channel: Some(3),
                cc: 22
            })
        );
        perf.cancel_learn();
        assert_eq!(perf.heard(), None);

        perf.learn_start(PerformanceTarget::Play);
        assert!(apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOn {
                channel: 1,
                note: 40,
                velocity: 100
            }
        ));
        assert_eq!(
            perf.heard(),
            Some(MidiInput::Note {
                channel: Some(1),
                note: 40
            })
        );
        perf.cancel_learn();

        // Bind replaces both ends and makes the map custom.
        let mut map = (*perf.map()).clone();
        map.template = Some("T".to_string());
        perf.install(map);
        perf.bind(
            MidiInput::Cc {
                channel: Some(0),
                cc: 30,
            },
            PerformanceTarget::Play,
        );
        let map = perf.map();
        assert_eq!(map.template, None);
        assert!(map.binding_for_target(PerformanceTarget::Play).is_some());
        let old_input = MidiInput::Cc {
            channel: Some(0),
            cc: 20,
        };
        assert!(map.target_for_input(old_input) != Some(PerformanceTarget::Play));
    }

    #[test]
    fn v29_maps_migrate_to_explicit_device_targets_and_collapse_tempo_duplicates() {
        let mut saved = crate::persist::SavedState {
            version: 29,
            ..Default::default()
        };
        saved.devices.clear();
        // Sanitize/upgrade are tested more fully in persist; here pin the map-level result.
        let migrated = crate::persist::migrate_v29_performance(&saved);
        assert_eq!(
            migrated
                .bindings
                .iter()
                .filter(|b| b.target == PerformanceTarget::Tempo)
                .count(),
            1,
            "four identical tempo maps collapse to one"
        );
    }

    #[test]
    fn labels_are_ascii_and_help_lines_fit() {
        for line in mapping_lines(64) {
            assert!(line.is_ascii());
            assert!(line.len() <= 64, "{line:?}");
        }
    }
}

#[cfg(test)]
pub(crate) mod rule_tests {
    use super::*;
    use crate::device::GlobalMix;
    use crate::midi::route::InputFilter;
    use std::sync::Arc;

    /// A published bus of `count` acid devices, numbered 1..=count, each hearing everything.
    pub fn bus_with(count: usize) -> BusState {
        let slots = (0..count).map(|_| SharedState::new()).collect();
        let routes = (0..count).map(|_| InputFilter::everything()).collect();
        BusState {
            slots,
            routes,
            global: Arc::new(GlobalMix::default()),
            numbers: (1..=count).collect(),
            performance: Arc::new(PerformanceState::new()),
        }
    }
}
