//! The rack-level performance map: one table of MIDI inputs to performance targets, with focus, learn and one-shot
//! requests for the UI thread.
//!
//! The map is read on the MIDI thread without a lock; continuous targets and effect resolution allocate nothing, while a
//! solo, mute or lock chain press stores a new chain `Vec` (MIDI thread, not the audio callback). The map is replaced on
//! the UI thread through an `ArcSwap`. The `Vec`-returning [`resolve_devices`] and [`resolve_effects`] helpers build a
//! snapshot for callers that need one (tests today); the production paths use the allocation-free visitor forms.
//! Continuous targets write the same atomics the mouse writes; button targets act on the press edge; actions the UI
//! thread owns leave lock-free request cells for `main` to drain once a frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};

use acid_core::bank::PATTERNS_PER_BANK;
use acid_core::drums::{Drum, FilterKind};
use acid_core::junior::Wave;
use acid_core::lfo::{Dest, Shape};
use acid_core::sampler::LFOS;
use arc_swap::ArcSwap;

use crate::amp_env::AmpEnvControl;
use crate::chopper_control::{ChopperControl, SPEED_CAPTIONS, speed_position};
use crate::device::{BusState, DeviceKind, GlobalMix, chain_after_click, mute_after_click};
use crate::drum_dial::Dial;
use crate::junior_knobs::{JuniorKnob, chorus, set_chorus, set_wave, wave};
use crate::knobs::Knob;
use crate::lfo_control::{LfoControl, dest_at_on, dest_count_on, dest_position_on};
use crate::midi::message::MidiEvent;
use crate::random_control::RandomBoxControl;
use crate::repeat_random_control::{BARS_COUNT, MIN_BARS};
use crate::replayer_control::RePlayerControl;
use crate::state::{ALGO_COUNT, Pickup, SharedState, TEXZY_ALGO_COUNT};
use crate::ui::drum_panel::selected_voice;
use crate::ui::scale::Scale;

/// The most bindings one map may hold. The lookup is a linear scan over at most this many entries on the MIDI thread.
pub const MAX_BINDINGS: usize = 256;
/// Most controller layers one rack keeps: the seven shipped templates and custom layers with headroom.
pub const MAX_LAYERS: usize = 16;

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

    /// The message this input names, without a channel: what two bindings on the same controller message share.
    fn message_key(self) -> (bool, u8) {
        match self {
            MidiInput::Cc { cc, .. } => (false, cc),
            MidiInput::Note { note, .. } => (true, note),
        }
    }

    /// The channel scope this input carries.
    fn channel_scope(self) -> Option<u8> {
        match self {
            MidiInput::Cc { channel, .. } | MidiInput::Note { channel, .. } => channel,
        }
    }

    /// The message a binding follows, for the map card: `CC 74 CH 1`, `NOTE 36 CH 2`, and `ANY` for a channel-less input.
    pub fn label(self) -> String {
        let (word, value, channel) = match self {
            MidiInput::Cc { channel, cc } => ("CC", cc, channel),
            MidiInput::Note { channel, note } => ("NOTE", note, channel),
        };
        match channel {
            Some(channel) => format!("{word} {value} CH {}", channel + 1),
            None => format!("{word} {value} ANY"),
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

/// Which device a target acts on.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DeviceScope {
    /// The selected machine, resolved through the rack's published list of device numbers.
    Focused,
    /// One device by its stable number, which is what a v29 per-device map migrates into, what a face or mixer pick
    /// teaches, and what a template's track placement resolves to.
    Device(usize),
}

/// Which effect (or EQ) an effect target acts on.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum EffectScope {
    /// The runtime `EffectFocus`, the v30/template/card behaviour.
    Focused,
    /// One device's effect slot (`0` or `1`).
    TrackFx { device: DeviceScope, slot: u8 },
    /// One device's three-band EQ.
    TrackEq { device: DeviceScope },
    /// The rack's effect slot (`0` or `1`).
    GlobalFx { slot: u8 },
    /// The rack's three-band EQ.
    GlobalEq,
}

/// Which effect (or EQ) the focused-effect controls act on.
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
            .unwrap_or_default()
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
    /// A discrete position with takeover: CC is absolute, Note cycles to the next entry.
    Selector,
    /// A two-state control that toggles on the press edge.
    Toggle,
    /// A one-shot action that fires on the press edge.
    Trigger,
}

/// Which section of the mapping browser a target belongs to. One catalogue, one place: the card filters with it and the
/// guide names the same four sections.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MappingSection {
    Device,
    Pattern,
    Mixer,
    Transport,
}

impl MappingSection {
    pub const ALL: [Self; 4] = [Self::Device, Self::Pattern, Self::Mixer, Self::Transport];

    /// The dropdown label and the guide's section heading.
    pub fn label(self) -> &'static str {
        match self {
            MappingSection::Device => "DEVICE MAPPINGS",
            MappingSection::Pattern => "PATTERN MAPPINGS",
            MappingSection::Mixer => "MIXER MAPPINGS",
            MappingSection::Transport => "TRANSPORT MAPPINGS",
        }
    }

    /// Explicit comparison, so a new section fails to compile where it is compared.
    pub fn same(self, other: Self) -> bool {
        match self {
            MappingSection::Device => matches!(other, MappingSection::Device),
            MappingSection::Pattern => matches!(other, MappingSection::Pattern),
            MappingSection::Mixer => matches!(other, MappingSection::Mixer),
            MappingSection::Transport => matches!(other, MappingSection::Transport),
        }
    }
}

/// Everything the rack's performance surface can be bound to.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PerformanceTarget {
    Knob {
        device: DeviceScope,
        knob: Knob,
    },
    Volume {
        device: DeviceScope,
    },
    Swing {
        device: DeviceScope,
    },
    Pattern {
        device: DeviceScope,
    },
    Pan {
        device: DeviceScope,
    },
    Send {
        device: DeviceScope,
        slot: u8,
    },
    GlobalSend {
        device: DeviceScope,
        slot: u8,
    },
    SendPre {
        device: DeviceScope,
    },
    Solo {
        device: DeviceScope,
    },
    Mute {
        device: DeviceScope,
    },
    KeyboardLock {
        device: DeviceScope,
    },
    AutomationLock {
        device: DeviceScope,
    },

    DrumDial {
        device: DeviceScope,
        dial: Dial,
    },
    DrumFilter {
        device: DeviceScope,
    },
    DrumHit {
        device: DeviceScope,
    },
    DrumVoice {
        device: DeviceScope,
    },
    DrumVoiceMute {
        device: DeviceScope,
    },

    Zone {
        device: DeviceScope,
    },
    Algo {
        device: DeviceScope,
    },
    JuniorKnob {
        device: DeviceScope,
        knob: JuniorKnob,
    },
    JuniorWave {
        device: DeviceScope,
    },
    JuniorChorus {
        device: DeviceScope,
    },
    AmpEnv {
        device: DeviceScope,
        control: AmpEnvControl,
    },
    Lfo {
        device: DeviceScope,
        lfo: u8,
        control: LfoControl,
    },
    RePlayer {
        device: DeviceScope,
        control: RePlayerControl,
    },
    Chopper {
        device: DeviceScope,
        control: ChopperControl,
    },
    /// The pitched sample players' shared `STRETCH` toggle, valid on `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`.
    Stretch {
        device: DeviceScope,
    },
    /// One control in the `RANDOM` box: `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE` or the roll-mode key.
    RandomBox {
        device: DeviceScope,
        control: RandomBoxControl,
    },

    EffectKnob {
        scope: EffectScope,
        index: u8,
    },
    EffectSwitch {
        scope: EffectScope,
        index: u8,
    },
    EffectOn {
        scope: EffectScope,
    },

    Tempo,
    TempoDown,
    TempoUp,
    MasterVolume,

    FocusDevice(usize),
    FocusNext,
    FocusPrev,
    FocusEffect(EffectFocus),
    EffectNext,
    EffectPrev,
    PatternNext {
        device: DeviceScope,
    },
    PatternPrev {
        device: DeviceScope,
    },
    PatternSlot {
        device: DeviceScope,
        slot: usize,
    },
    Play,
    Pause,
    Stop,
    Panic,
    Record,
    ArmNote {
        device: DeviceScope,
    },
    ArmAuto {
        device: DeviceScope,
    },
    BarBack,
    BarForward,
    Reverse {
        device: DeviceScope,
    },
    TransposeUp {
        device: DeviceScope,
    },
    TransposeDown {
        device: DeviceScope,
    },
    OctaveUp {
        device: DeviceScope,
    },
    OctaveDown {
        device: DeviceScope,
    },
    StepMode,
    RollFace,
    MixFace,
    NoteFocus,
}

impl PerformanceTarget {
    /// The action targets that have no face key (or whose readout is the only way to reach them), in the order the
    /// PERFORMANCE card lists them.
    pub fn action_targets() -> Vec<PerformanceTarget> {
        let focused = DeviceScope::Focused;
        let mut targets = vec![
            PerformanceTarget::Play,
            PerformanceTarget::Pause,
            PerformanceTarget::Stop,
            PerformanceTarget::Panic,
            PerformanceTarget::Record,
            PerformanceTarget::BarBack,
            PerformanceTarget::BarForward,
            PerformanceTarget::ArmNote { device: focused },
            PerformanceTarget::ArmAuto { device: focused },
            PerformanceTarget::TempoDown,
            PerformanceTarget::TempoUp,
            PerformanceTarget::Reverse { device: focused },
            PerformanceTarget::TransposeDown { device: focused },
            PerformanceTarget::TransposeUp { device: focused },
            PerformanceTarget::OctaveDown { device: focused },
            PerformanceTarget::OctaveUp { device: focused },
            PerformanceTarget::StepMode,
            PerformanceTarget::RollFace,
            PerformanceTarget::MixFace,
            PerformanceTarget::FocusPrev,
            PerformanceTarget::FocusNext,
        ];
        for slot in 0..crate::device::MAX_DEVICES {
            targets.push(PerformanceTarget::FocusDevice(slot));
        }
        targets.push(PerformanceTarget::EffectPrev);
        targets.push(PerformanceTarget::EffectNext);
        for focus in EffectFocus::ALL {
            targets.push(PerformanceTarget::FocusEffect(focus));
        }
        for slot in 0..PATTERNS_PER_BANK {
            targets.push(PerformanceTarget::PatternSlot {
                device: focused,
                slot,
            });
        }
        targets.push(PerformanceTarget::PatternPrev { device: focused });
        targets.push(PerformanceTarget::PatternNext { device: focused });
        targets.push(PerformanceTarget::NoteFocus);
        targets
    }

    /// The mapping browser section this target belongs to. Written out in full: a new target must choose a section.
    pub fn section(self) -> MappingSection {
        match self {
            PerformanceTarget::Knob { .. }
            | PerformanceTarget::DrumDial { .. }
            | PerformanceTarget::DrumFilter { .. }
            | PerformanceTarget::DrumHit { .. }
            | PerformanceTarget::DrumVoice { .. }
            | PerformanceTarget::DrumVoiceMute { .. }
            | PerformanceTarget::Zone { .. }
            | PerformanceTarget::Algo { .. }
            | PerformanceTarget::JuniorKnob { .. }
            | PerformanceTarget::JuniorWave { .. }
            | PerformanceTarget::JuniorChorus { .. }
            | PerformanceTarget::AmpEnv { .. }
            | PerformanceTarget::Lfo { .. }
            | PerformanceTarget::RePlayer { .. }
            | PerformanceTarget::Chopper { .. }
            | PerformanceTarget::Stretch { .. } => MappingSection::Device,
            PerformanceTarget::RandomBox { .. }
            | PerformanceTarget::Swing { .. }
            | PerformanceTarget::Pattern { .. }
            | PerformanceTarget::PatternNext { .. }
            | PerformanceTarget::PatternPrev { .. }
            | PerformanceTarget::PatternSlot { .. }
            | PerformanceTarget::Reverse { .. }
            | PerformanceTarget::TransposeUp { .. }
            | PerformanceTarget::TransposeDown { .. }
            | PerformanceTarget::OctaveUp { .. }
            | PerformanceTarget::OctaveDown { .. }
            | PerformanceTarget::StepMode => MappingSection::Pattern,
            PerformanceTarget::Volume { .. }
            | PerformanceTarget::Pan { .. }
            | PerformanceTarget::Send { .. }
            | PerformanceTarget::GlobalSend { .. }
            | PerformanceTarget::SendPre { .. }
            | PerformanceTarget::Mute { .. }
            | PerformanceTarget::Solo { .. }
            | PerformanceTarget::KeyboardLock { .. }
            | PerformanceTarget::AutomationLock { .. }
            | PerformanceTarget::MasterVolume
            | PerformanceTarget::EffectKnob { .. }
            | PerformanceTarget::EffectSwitch { .. }
            | PerformanceTarget::EffectOn { .. } => MappingSection::Mixer,
            PerformanceTarget::Tempo
            | PerformanceTarget::TempoDown
            | PerformanceTarget::TempoUp
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::Record
            | PerformanceTarget::ArmNote { .. }
            | PerformanceTarget::ArmAuto { .. }
            | PerformanceTarget::BarBack
            | PerformanceTarget::BarForward
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::NoteFocus => MappingSection::Transport,
        }
    }

    /// Whether this target is a dial, a selector, a toggle or a one-shot trigger.
    pub fn kind(self) -> TargetKind {
        match self {
            PerformanceTarget::Knob { .. }
            | PerformanceTarget::JuniorKnob { .. }
            | PerformanceTarget::AmpEnv { .. }
            | PerformanceTarget::Volume { .. }
            | PerformanceTarget::Swing { .. }
            | PerformanceTarget::Pattern { .. }
            | PerformanceTarget::Pan { .. }
            | PerformanceTarget::Send { .. }
            | PerformanceTarget::GlobalSend { .. }
            | PerformanceTarget::DrumDial { .. }
            | PerformanceTarget::Lfo {
                control: LfoControl::Rate,
                ..
            }
            | PerformanceTarget::Lfo {
                control: LfoControl::Depth,
                ..
            }
            | PerformanceTarget::Lfo {
                control: LfoControl::Retrig,
                ..
            }
            | PerformanceTarget::RePlayer {
                control: RePlayerControl::Start,
                ..
            }
            | PerformanceTarget::Chopper {
                control: ChopperControl::Amount,
                ..
            }
            | PerformanceTarget::RandomBox {
                control: RandomBoxControl::Density,
                ..
            }
            | PerformanceTarget::EffectKnob { .. }
            | PerformanceTarget::Tempo
            | PerformanceTarget::MasterVolume => TargetKind::Dial,
            PerformanceTarget::DrumFilter { .. }
            | PerformanceTarget::DrumVoice { .. }
            | PerformanceTarget::Zone { .. }
            | PerformanceTarget::Algo { .. }
            | PerformanceTarget::JuniorWave { .. }
            | PerformanceTarget::Lfo {
                control: LfoControl::Shape,
                ..
            }
            | PerformanceTarget::Lfo {
                control: LfoControl::Dest,
                ..
            }
            | PerformanceTarget::Chopper {
                control: ChopperControl::Speed,
                ..
            }
            | PerformanceTarget::RandomBox {
                control: RandomBoxControl::Bars | RandomBoxControl::Scale,
                ..
            } => TargetKind::Selector,
            PerformanceTarget::JuniorChorus { .. }
            | PerformanceTarget::SendPre { .. }
            | PerformanceTarget::Mute { .. }
            | PerformanceTarget::Solo { .. }
            | PerformanceTarget::KeyboardLock { .. }
            | PerformanceTarget::AutomationLock { .. }
            | PerformanceTarget::DrumVoiceMute { .. }
            | PerformanceTarget::EffectSwitch { .. }
            | PerformanceTarget::EffectOn { .. }
            | PerformanceTarget::ArmNote { .. }
            | PerformanceTarget::ArmAuto { .. }
            | PerformanceTarget::RePlayer {
                control: RePlayerControl::Repitch | RePlayerControl::Restart,
                ..
            }
            | PerformanceTarget::Chopper {
                control: ChopperControl::RepeatRandom | ChopperControl::Stretch,
                ..
            }
            | PerformanceTarget::Stretch { .. }
            | PerformanceTarget::RandomBox {
                control:
                    RandomBoxControl::RepeatRandom
                    | RandomBoxControl::Mode
                    | RandomBoxControl::Swap
                    | RandomBoxControl::Key,
                ..
            }
            | PerformanceTarget::Lfo {
                control: LfoControl::On,
                ..
            }
            | PerformanceTarget::NoteFocus => TargetKind::Toggle,
            PerformanceTarget::DrumHit { .. }
            | PerformanceTarget::TempoDown
            | PerformanceTarget::TempoUp
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::PatternNext { .. }
            | PerformanceTarget::PatternPrev { .. }
            | PerformanceTarget::PatternSlot { .. }
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::Reverse { .. }
            | PerformanceTarget::TransposeUp { .. }
            | PerformanceTarget::TransposeDown { .. }
            | PerformanceTarget::OctaveUp { .. }
            | PerformanceTarget::OctaveDown { .. }
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::Record
            | PerformanceTarget::BarBack
            | PerformanceTarget::BarForward
            | PerformanceTarget::RandomBox {
                control:
                    RandomBoxControl::Now | RandomBoxControl::SwapReset | RandomBoxControl::ForceNow,
                ..
            } => TargetKind::Trigger,
        }
    }

    /// Whether a continuous target needs the pickup rule. Waveform snaps to a face and needs no pickup; every other
    /// dial and every selector follows the existing takeover rule.
    pub fn takes_pickup(self) -> bool {
        match self {
            PerformanceTarget::Knob {
                knob: Knob::Waveform,
                ..
            } => false,
            PerformanceTarget::Knob { .. }
            | PerformanceTarget::JuniorKnob { .. }
            | PerformanceTarget::JuniorWave { .. }
            | PerformanceTarget::AmpEnv { .. }
            | PerformanceTarget::Volume { .. }
            | PerformanceTarget::Swing { .. }
            | PerformanceTarget::Pattern { .. }
            | PerformanceTarget::Pan { .. }
            | PerformanceTarget::Send { .. }
            | PerformanceTarget::GlobalSend { .. }
            | PerformanceTarget::DrumDial { .. }
            | PerformanceTarget::DrumFilter { .. }
            | PerformanceTarget::DrumVoice { .. }
            | PerformanceTarget::Zone { .. }
            | PerformanceTarget::Algo { .. }
            | PerformanceTarget::Lfo {
                control:
                    LfoControl::Shape
                    | LfoControl::Dest
                    | LfoControl::Rate
                    | LfoControl::Depth
                    | LfoControl::Retrig,
                ..
            }
            | PerformanceTarget::RePlayer {
                control: RePlayerControl::Start,
                ..
            }
            | PerformanceTarget::Chopper {
                control: ChopperControl::Speed | ChopperControl::Amount,
                ..
            }
            | PerformanceTarget::RandomBox {
                control:
                    RandomBoxControl::Bars | RandomBoxControl::Scale | RandomBoxControl::Density,
                ..
            }
            | PerformanceTarget::EffectKnob { .. }
            | PerformanceTarget::Tempo
            | PerformanceTarget::MasterVolume => true,
            PerformanceTarget::JuniorChorus { .. }
            | PerformanceTarget::SendPre { .. }
            | PerformanceTarget::Mute { .. }
            | PerformanceTarget::Solo { .. }
            | PerformanceTarget::KeyboardLock { .. }
            | PerformanceTarget::AutomationLock { .. }
            | PerformanceTarget::DrumHit { .. }
            | PerformanceTarget::DrumVoiceMute { .. }
            | PerformanceTarget::EffectSwitch { .. }
            | PerformanceTarget::EffectOn { .. }
            | PerformanceTarget::TempoDown
            | PerformanceTarget::TempoUp
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::PatternNext { .. }
            | PerformanceTarget::PatternPrev { .. }
            | PerformanceTarget::PatternSlot { .. }
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::Reverse { .. }
            | PerformanceTarget::TransposeUp { .. }
            | PerformanceTarget::TransposeDown { .. }
            | PerformanceTarget::OctaveUp { .. }
            | PerformanceTarget::OctaveDown { .. }
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::Record
            | PerformanceTarget::ArmNote { .. }
            | PerformanceTarget::ArmAuto { .. }
            | PerformanceTarget::BarBack
            | PerformanceTarget::BarForward
            | PerformanceTarget::RePlayer {
                control: RePlayerControl::Repitch | RePlayerControl::Restart,
                ..
            }
            | PerformanceTarget::Chopper {
                control: ChopperControl::RepeatRandom | ChopperControl::Stretch,
                ..
            }
            | PerformanceTarget::Stretch { .. }
            | PerformanceTarget::RandomBox {
                control:
                    RandomBoxControl::RepeatRandom
                    | RandomBoxControl::Mode
                    | RandomBoxControl::Now
                    | RandomBoxControl::Swap
                    | RandomBoxControl::SwapReset
                    | RandomBoxControl::Key
                    | RandomBoxControl::ForceNow,
                ..
            }
            | PerformanceTarget::Lfo {
                control: LfoControl::On,
                ..
            }
            | PerformanceTarget::NoteFocus => false,
        }
    }

    /// The device scope this target carries explicitly or through its focused effect, for the mapping card and the
    /// routing gate. Global/rack targets have none.
    pub fn device_scope(self, effect_focus: EffectFocus) -> Option<DeviceScope> {
        match self {
            PerformanceTarget::Knob { device, .. }
            | PerformanceTarget::Volume { device }
            | PerformanceTarget::Swing { device }
            | PerformanceTarget::Pattern { device }
            | PerformanceTarget::Pan { device }
            | PerformanceTarget::Send { device, .. }
            | PerformanceTarget::GlobalSend { device, .. }
            | PerformanceTarget::SendPre { device }
            | PerformanceTarget::Mute { device }
            | PerformanceTarget::Solo { device }
            | PerformanceTarget::KeyboardLock { device }
            | PerformanceTarget::AutomationLock { device }
            | PerformanceTarget::DrumDial { device, .. }
            | PerformanceTarget::DrumFilter { device }
            | PerformanceTarget::DrumHit { device }
            | PerformanceTarget::DrumVoice { device }
            | PerformanceTarget::DrumVoiceMute { device }
            | PerformanceTarget::Zone { device }
            | PerformanceTarget::Algo { device }
            | PerformanceTarget::JuniorKnob { device, .. }
            | PerformanceTarget::JuniorWave { device }
            | PerformanceTarget::JuniorChorus { device }
            | PerformanceTarget::Lfo { device, .. }
            | PerformanceTarget::AmpEnv { device, .. }
            | PerformanceTarget::RePlayer { device, .. }
            | PerformanceTarget::Chopper { device, .. }
            | PerformanceTarget::Stretch { device }
            | PerformanceTarget::RandomBox { device, .. }
            | PerformanceTarget::PatternNext { device }
            | PerformanceTarget::PatternPrev { device }
            | PerformanceTarget::PatternSlot { device, .. }
            | PerformanceTarget::Reverse { device }
            | PerformanceTarget::TransposeUp { device }
            | PerformanceTarget::TransposeDown { device }
            | PerformanceTarget::OctaveUp { device }
            | PerformanceTarget::OctaveDown { device }
            | PerformanceTarget::ArmNote { device }
            | PerformanceTarget::ArmAuto { device } => Some(device),
            PerformanceTarget::EffectKnob { scope, .. }
            | PerformanceTarget::EffectSwitch { scope, .. }
            | PerformanceTarget::EffectOn { scope } => match scope {
                EffectScope::Focused => match effect_focus {
                    EffectFocus::TrackFx0 | EffectFocus::TrackFx1 | EffectFocus::TrackEq => {
                        Some(DeviceScope::Focused)
                    }
                    EffectFocus::GlobalFx0 | EffectFocus::GlobalFx1 | EffectFocus::GlobalEq => None,
                },
                EffectScope::TrackFx { device, .. } | EffectScope::TrackEq { device } => {
                    Some(device)
                }
                EffectScope::GlobalFx { .. } | EffectScope::GlobalEq => None,
            },
            PerformanceTarget::Tempo
            | PerformanceTarget::TempoDown
            | PerformanceTarget::TempoUp
            | PerformanceTarget::MasterVolume
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::Record
            | PerformanceTarget::BarBack
            | PerformanceTarget::BarForward
            | PerformanceTarget::NoteFocus => None,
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
            PerformanceTarget::Solo { device } => scoped("SOLO", device),
            PerformanceTarget::KeyboardLock { device } => scoped("KEY LOCK", device),
            PerformanceTarget::AutomationLock { device } => scoped("AUTO LOCK", device),
            PerformanceTarget::DrumDial { device, dial } => {
                scoped(&format!("DRUM {}", dial.label()), device)
            }
            PerformanceTarget::DrumFilter { device } => scoped("DRUM FILTER", device),
            PerformanceTarget::DrumHit { device } => scoped("DRUM HIT", device),
            PerformanceTarget::DrumVoice { device } => scoped("DRUM VOICE", device),
            PerformanceTarget::DrumVoiceMute { device } => scoped("DRUM VOICE MUTE", device),
            PerformanceTarget::Zone { device } => scoped("ZONE", device),
            PerformanceTarget::Algo { device } => scoped("ALGO", device),
            PerformanceTarget::JuniorKnob { device, knob } => {
                scoped(&format!("JUNIOR {}", knob.caption()), device)
            }
            PerformanceTarget::JuniorWave { device } => scoped("JUNIOR WAVE", device),
            PerformanceTarget::JuniorChorus { device } => scoped("JUNIOR CHORUS", device),
            PerformanceTarget::AmpEnv { device, control } => {
                scoped(&format!("AMP {}", control.caption()), device)
            }
            PerformanceTarget::Lfo {
                device,
                lfo,
                control,
            } => scoped(
                &format!("LFO {} {}", u16::from(lfo) + 1, control.label()),
                device,
            ),
            PerformanceTarget::RePlayer { device, control } => scoped(control.label(), device),
            PerformanceTarget::Chopper { device, control } => scoped(
                match control {
                    ChopperControl::Speed | ChopperControl::Amount | ChopperControl::Stretch => {
                        control.label()
                    }
                    ChopperControl::RepeatRandom => "CHOPPER REPEAT",
                },
                device,
            ),
            PerformanceTarget::Stretch { device } => {
                scoped(crate::sample_stretch_control::target_label(), device)
            }
            PerformanceTarget::RandomBox { device, control } => scoped(control.label(), device),
            PerformanceTarget::EffectKnob { scope, index } => {
                effect_scope_label(scope, &format!("KNOB {}", usize::from(index) + 1))
            }
            PerformanceTarget::EffectSwitch { scope, index } => {
                effect_scope_label(scope, &format!("SWITCH {}", usize::from(index) + 1))
            }
            PerformanceTarget::EffectOn { scope } => effect_scope_label(scope, "ON"),
            PerformanceTarget::Tempo => "TEMPO".to_string(),
            PerformanceTarget::TempoDown => "TEMPO -".to_string(),
            PerformanceTarget::TempoUp => "TEMPO +".to_string(),
            PerformanceTarget::MasterVolume => "MASTER".to_string(),
            PerformanceTarget::FocusDevice(slot) => format!("DEVICE {}", slot + 1),
            PerformanceTarget::FocusNext => "DEVICE NEXT".to_string(),
            PerformanceTarget::FocusPrev => "DEVICE PREV".to_string(),
            PerformanceTarget::FocusEffect(focus) => format!("EFFECT {}", focus.label()),
            PerformanceTarget::EffectNext => "EFFECT NEXT".to_string(),
            PerformanceTarget::EffectPrev => "EFFECT PREV".to_string(),
            PerformanceTarget::PatternNext { device } => scoped("PATTERN NEXT", device),
            PerformanceTarget::PatternPrev { device } => scoped("PATTERN PREV", device),
            PerformanceTarget::PatternSlot { device, slot } => {
                scoped(&format!("PATTERN {}", slot + 1), device)
            }
            PerformanceTarget::Play => "PLAY".to_string(),
            PerformanceTarget::Pause => "PAUSE".to_string(),
            PerformanceTarget::Stop => "STOP".to_string(),
            PerformanceTarget::Panic => "PANIC".to_string(),
            PerformanceTarget::Record => "RECORD".to_string(),
            PerformanceTarget::ArmNote { device } => scoped("ARM NOTE", device),
            PerformanceTarget::ArmAuto { device } => scoped("ARM AUTO", device),
            PerformanceTarget::BarBack => "BAR BACK".to_string(),
            PerformanceTarget::BarForward => "BAR FORWARD".to_string(),
            PerformanceTarget::Reverse { device } => scoped("REVERSE", device),
            PerformanceTarget::TransposeUp { device } => scoped("TRANS +", device),
            PerformanceTarget::TransposeDown { device } => scoped("TRANS -", device),
            PerformanceTarget::OctaveUp { device } => scoped("OCT +", device),
            PerformanceTarget::OctaveDown { device } => scoped("OCT -", device),
            PerformanceTarget::StepMode => "STEP".to_string(),
            PerformanceTarget::RollFace => "ROLL".to_string(),
            PerformanceTarget::MixFace => "MIX".to_string(),
            PerformanceTarget::NoteFocus => "NOTE FOCUS".to_string(),
        }
    }

    /// The label the mapping browser shows: a focused target says so, and an explicit device resolves to its name when the
    /// panel knows one. Effect, track, drum, LFO and selector labels come from [`Self::label`] so there is one caption per
    /// target.
    pub fn mapping_label(self, name_of: impl Fn(usize) -> Option<String>) -> String {
        let base = self.label();
        let (focused, explicit) = match self {
            PerformanceTarget::Knob { device, .. }
            | PerformanceTarget::Volume { device }
            | PerformanceTarget::Swing { device }
            | PerformanceTarget::Pattern { device }
            | PerformanceTarget::Pan { device }
            | PerformanceTarget::Send { device, .. }
            | PerformanceTarget::GlobalSend { device, .. }
            | PerformanceTarget::SendPre { device }
            | PerformanceTarget::Mute { device }
            | PerformanceTarget::Solo { device }
            | PerformanceTarget::KeyboardLock { device }
            | PerformanceTarget::AutomationLock { device }
            | PerformanceTarget::DrumDial { device, .. }
            | PerformanceTarget::DrumFilter { device }
            | PerformanceTarget::DrumHit { device }
            | PerformanceTarget::DrumVoice { device }
            | PerformanceTarget::DrumVoiceMute { device }
            | PerformanceTarget::Zone { device }
            | PerformanceTarget::Algo { device }
            | PerformanceTarget::JuniorKnob { device, .. }
            | PerformanceTarget::JuniorWave { device }
            | PerformanceTarget::JuniorChorus { device }
            | PerformanceTarget::AmpEnv { device, .. }
            | PerformanceTarget::Lfo { device, .. }
            | PerformanceTarget::RePlayer { device, .. }
            | PerformanceTarget::Chopper { device, .. }
            | PerformanceTarget::Stretch { device }
            | PerformanceTarget::RandomBox { device, .. }
            | PerformanceTarget::PatternNext { device }
            | PerformanceTarget::PatternPrev { device }
            | PerformanceTarget::PatternSlot { device, .. }
            | PerformanceTarget::Reverse { device }
            | PerformanceTarget::TransposeUp { device }
            | PerformanceTarget::TransposeDown { device }
            | PerformanceTarget::OctaveUp { device }
            | PerformanceTarget::OctaveDown { device }
            | PerformanceTarget::ArmNote { device }
            | PerformanceTarget::ArmAuto { device } => match device {
                DeviceScope::Focused => (true, None),
                DeviceScope::Device(number) => (false, Some(number)),
            },
            PerformanceTarget::EffectKnob { scope, .. }
            | PerformanceTarget::EffectSwitch { scope, .. }
            | PerformanceTarget::EffectOn { scope } => match scope {
                EffectScope::Focused => (true, None),
                EffectScope::TrackFx { device, .. } | EffectScope::TrackEq { device } => {
                    match device {
                        DeviceScope::Focused => (true, None),
                        DeviceScope::Device(number) => (false, Some(number)),
                    }
                }
                EffectScope::GlobalFx { .. } | EffectScope::GlobalEq => (false, None),
            },
            PerformanceTarget::Tempo
            | PerformanceTarget::TempoDown
            | PerformanceTarget::TempoUp
            | PerformanceTarget::MasterVolume
            | PerformanceTarget::FocusDevice(_)
            | PerformanceTarget::FocusNext
            | PerformanceTarget::FocusPrev
            | PerformanceTarget::FocusEffect(_)
            | PerformanceTarget::EffectNext
            | PerformanceTarget::EffectPrev
            | PerformanceTarget::Play
            | PerformanceTarget::Pause
            | PerformanceTarget::Stop
            | PerformanceTarget::Panic
            | PerformanceTarget::StepMode
            | PerformanceTarget::RollFace
            | PerformanceTarget::MixFace
            | PerformanceTarget::Record
            | PerformanceTarget::BarBack
            | PerformanceTarget::BarForward
            | PerformanceTarget::NoteFocus => (false, None),
        };
        if let Some(number) = explicit {
            if let Some(name) = name_of(number) {
                let prefix = format!("DEV {number}");
                if let Some(rest) = base.strip_prefix(&prefix) {
                    return format!("{prefix} {name}{rest}");
                }
            }
            return base;
        }
        if focused {
            format!("FOCUSED {base}")
        } else {
            base
        }
    }
}
fn scoped(word: &str, device: DeviceScope) -> String {
    match device {
        DeviceScope::Focused => word.to_string(),
        DeviceScope::Device(number) => format!("DEV {number} {word}"),
    }
}

/// The words for one effect control on a scope. `Focused` keeps the v30 labels; an explicit scope names the track or
/// the rack it belongs to, so two rows in the mapping card cannot read alike.
fn effect_scope_label(scope: EffectScope, what: &str) -> String {
    match scope {
        EffectScope::Focused => format!("FX {what}"),
        EffectScope::TrackFx { device, slot } => scoped(
            &format!("TRACK FX {} {what}", usize::from(slot) + 1),
            device,
        ),
        EffectScope::TrackEq { device } => scoped(&format!("TRACK EQ {what}"), device),
        EffectScope::GlobalFx { slot } => {
            format!("GLOBAL FX {} {what}", usize::from(slot) + 1)
        }
        EffectScope::GlobalEq => format!("GLOBAL EQ {what}"),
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

/// One binding: which input, what it drives, and which controller source it came from (for the browser's source column).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub input: MidiInput,
    pub target: PerformanceTarget,
    pub source: Option<String>,
}

impl Binding {
    /// The controller source to show in the mapping browser: stored per binding when known, otherwise the layer's
    /// template or port match, otherwise `CUSTOM / ANY`.
    pub fn source_label(&self, layer: &PerformanceMap) -> String {
        self.source
            .clone()
            .filter(|source| !source.is_empty())
            .or_else(|| layer.template.clone())
            .or_else(|| layer.port_match.clone())
            .unwrap_or_else(|| "CUSTOM / ANY".to_string())
    }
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
                    source: None,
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
            .find(|binding| binding.target == target)
            .cloned()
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

    /// Teach `target` to follow `input`, replacing any binding with the same target or the same input, overlapping a
    /// channel-agnostic binding with a channel-specific one, and marking the map custom. Targets and inputs stay unique;
    /// exceeding `MAX_BINDINGS` drops the oldest binding.
    pub fn bind(&mut self, input: MidiInput, target: PerformanceTarget) {
        self.bind_capture(input, target, true);
    }

    /// Teach `target` to follow `input`, recording whether the arriving port matched the map's old `port_match`. A
    /// binding learned from a port the old map did not accept clears `port_match` so the new binding actually works;
    /// binding from a matching port keeps it. Either way the map becomes custom.
    pub fn bind_capture(
        &mut self,
        input: MidiInput,
        target: PerformanceTarget,
        port_matched: bool,
    ) {
        self.bind_capture_with_source(input, target, port_matched, None);
    }

    /// The same as [`Self::bind_capture`], carrying the controller source the row should show (the template name when the
    /// input came from the template's own port, otherwise the arriving port name).
    pub fn bind_capture_with_source(
        &mut self,
        input: MidiInput,
        target: PerformanceTarget,
        port_matched: bool,
        source: Option<String>,
    ) {
        let inherited = self.template.clone();
        let message = input.message_key();
        let specific = input.channel_scope().is_some();
        let target_index = self
            .bindings
            .iter()
            .position(|binding| binding.target == target);
        let mut index = 0usize;
        self.bindings.retain(|binding| {
            let current = index;
            index += 1;
            if Some(current) == target_index {
                return true;
            }
            if binding.input == input || binding.target == target {
                return false;
            }
            // A channel-specific learn resolves the ambiguous overlap a template's channel-agnostic binding would create:
            // both would match the same message, so the newly learned one wins.
            if specific
                && binding.input.channel_scope().is_none()
                && binding.input.message_key() == message
            {
                return false;
            }
            true
        });
        self.materialize_template_source();
        if target_index.is_some()
            && let Some(placed) = self
                .bindings
                .iter()
                .position(|binding| binding.target == target)
        {
            self.bindings[placed].input = input;
            if let Some(source) = source {
                self.bindings[placed].source = Some(source);
            }
        } else {
            if self.bindings.len() >= MAX_BINDINGS {
                self.bindings.remove(0);
            }
            self.bindings.push(Binding {
                input,
                target,
                source: source.or(inherited),
            });
        }
        self.template = None;
        if !port_matched {
            self.port_match = None;
        }
    }

    /// Give every binding in a template layer the template's controller name before the layer's template name is cleared
    /// by an edit, so the source column and the save keep the controller.
    fn materialize_template_source(&mut self) {
        if let Some(template) = self.template.clone() {
            for binding in &mut self.bindings {
                if binding
                    .source
                    .as_deref()
                    .is_none_or(|source| source.is_empty())
                {
                    binding.source = Some(template.clone());
                }
            }
        }
    }

    /// Remove one binding by its position in map order, marking the map custom. Keeps `port_match` unless the caller
    /// clears it (which `CLEAR` and a non-matching-port learn do).
    pub fn remove_at(&mut self, index: usize) -> bool {
        if index >= self.bindings.len() {
            return false;
        }
        self.materialize_template_source();
        self.bindings.remove(index);
        self.template = None;
        true
    }

    /// Move the existing binding on `input` to `target` through the same replacement rules `bind` uses. Used by the
    /// mapping card's `CHANGE TARGET`: the input is already known, so no port-match ruling is applied.
    pub fn retarget(&mut self, input: MidiInput, target: PerformanceTarget) {
        if let Some(index) = self
            .bindings
            .iter()
            .position(|binding| binding.input == input)
        {
            if self.bindings[index].target == target {
                return;
            }
            self.materialize_template_source();
            let mut current = 0usize;
            self.bindings.retain(|binding| {
                let keep = current == index || binding.target != target;
                current += 1;
                keep
            });
            if let Some(index) = self
                .bindings
                .iter()
                .position(|binding| binding.input == input)
            {
                self.bindings[index].target = target;
            }
            self.template = None;
        } else {
            self.bind(input, target);
        }
    }

    /// Clear every binding and return the map to a custom, unbound state.
    pub fn clear(&mut self) {
        self.bindings.clear();
        self.template = None;
        self.port_match = None;
        self.note_focus = false;
    }
}

/// Resolve one device scope against the live focused device number.
fn concrete_device(device: DeviceScope, focused: usize) -> DeviceScope {
    match device {
        DeviceScope::Focused => DeviceScope::Device(focused),
        DeviceScope::Device(number) => DeviceScope::Device(number),
    }
}

/// Resolve one effect scope against the live focused device and effect focus.
fn concrete_effect_scope(scope: EffectScope, focused: usize, focus: EffectFocus) -> EffectScope {
    match scope {
        EffectScope::Focused => match focus {
            EffectFocus::TrackFx0 => EffectScope::TrackFx {
                device: DeviceScope::Device(focused),
                slot: 0,
            },
            EffectFocus::TrackFx1 => EffectScope::TrackFx {
                device: DeviceScope::Device(focused),
                slot: 1,
            },
            EffectFocus::GlobalFx0 => EffectScope::GlobalFx { slot: 0 },
            EffectFocus::GlobalFx1 => EffectScope::GlobalFx { slot: 1 },
            EffectFocus::TrackEq => EffectScope::TrackEq {
                device: DeviceScope::Device(focused),
            },
            EffectFocus::GlobalEq => EffectScope::GlobalEq,
        },
        EffectScope::TrackFx { device, slot } => EffectScope::TrackFx {
            device: concrete_device(device, focused),
            slot,
        },
        EffectScope::TrackEq { device } => EffectScope::TrackEq {
            device: concrete_device(device, focused),
        },
        EffectScope::GlobalFx { slot } => EffectScope::GlobalFx { slot },
        EffectScope::GlobalEq => EffectScope::GlobalEq,
    }
}

/// Turn every live-focus scope in a target into the concrete device/scope it currently names, so a focused factory
/// binding and an explicit `DEV n` face or mixer target can be compared as the same control. A lock target's own
/// `Focused` scope is the selected machine, matching `apply_button`; other focused scopes follow the automation lock.
fn concrete_target(
    target: PerformanceTarget,
    selected: usize,
    focused: usize,
    focus: EffectFocus,
) -> PerformanceTarget {
    use PerformanceTarget as P;
    match target {
        P::Knob { device, knob } => P::Knob {
            device: concrete_device(device, focused),
            knob,
        },
        P::Volume { device } => P::Volume {
            device: concrete_device(device, focused),
        },
        P::Swing { device } => P::Swing {
            device: concrete_device(device, focused),
        },
        P::Pattern { device } => P::Pattern {
            device: concrete_device(device, focused),
        },
        P::Pan { device } => P::Pan {
            device: concrete_device(device, focused),
        },
        P::Send { device, slot } => P::Send {
            device: concrete_device(device, focused),
            slot,
        },
        P::GlobalSend { device, slot } => P::GlobalSend {
            device: concrete_device(device, focused),
            slot,
        },
        P::SendPre { device } => P::SendPre {
            device: concrete_device(device, focused),
        },
        P::Solo { device } => P::Solo {
            device: concrete_device(device, focused),
        },
        P::Mute { device } => P::Mute {
            device: concrete_device(device, focused),
        },
        P::KeyboardLock { device } => P::KeyboardLock {
            device: concrete_device(device, selected),
        },
        P::AutomationLock { device } => P::AutomationLock {
            device: concrete_device(device, selected),
        },
        P::DrumDial { device, dial } => P::DrumDial {
            device: concrete_device(device, focused),
            dial,
        },
        P::DrumFilter { device } => P::DrumFilter {
            device: concrete_device(device, focused),
        },
        P::DrumHit { device } => P::DrumHit {
            device: concrete_device(device, focused),
        },
        P::DrumVoice { device } => P::DrumVoice {
            device: concrete_device(device, focused),
        },
        P::DrumVoiceMute { device } => P::DrumVoiceMute {
            device: concrete_device(device, focused),
        },
        P::Zone { device } => P::Zone {
            device: concrete_device(device, focused),
        },
        P::Algo { device } => P::Algo {
            device: concrete_device(device, focused),
        },
        P::JuniorKnob { device, knob } => P::JuniorKnob {
            device: concrete_device(device, focused),
            knob,
        },
        P::JuniorWave { device } => P::JuniorWave {
            device: concrete_device(device, focused),
        },
        P::JuniorChorus { device } => P::JuniorChorus {
            device: concrete_device(device, focused),
        },
        P::AmpEnv { device, control } => P::AmpEnv {
            device: concrete_device(device, focused),
            control,
        },
        P::Lfo {
            device,
            lfo,
            control,
        } => P::Lfo {
            device: concrete_device(device, focused),
            lfo,
            control,
        },
        P::RePlayer { device, control } => P::RePlayer {
            device: concrete_device(device, focused),
            control,
        },
        P::Chopper { device, control } => P::Chopper {
            device: concrete_device(device, focused),
            control,
        },
        P::Stretch { device } => P::Stretch {
            device: concrete_device(device, focused),
        },
        P::RandomBox { device, control } => P::RandomBox {
            device: concrete_device(device, focused),
            control,
        },
        P::EffectKnob { scope, index } => P::EffectKnob {
            scope: concrete_effect_scope(scope, focused, focus),
            index,
        },
        P::EffectSwitch { scope, index } => P::EffectSwitch {
            scope: concrete_effect_scope(scope, focused, focus),
            index,
        },
        P::EffectOn { scope } => P::EffectOn {
            scope: concrete_effect_scope(scope, focused, focus),
        },
        P::PatternNext { device } => P::PatternNext {
            device: concrete_device(device, focused),
        },
        P::PatternPrev { device } => P::PatternPrev {
            device: concrete_device(device, focused),
        },
        P::PatternSlot { device, slot } => P::PatternSlot {
            device: concrete_device(device, focused),
            slot,
        },
        P::Reverse { device } => P::Reverse {
            device: concrete_device(device, focused),
        },
        P::TransposeUp { device } => P::TransposeUp {
            device: concrete_device(device, focused),
        },
        P::TransposeDown { device } => P::TransposeDown {
            device: concrete_device(device, focused),
        },
        P::OctaveUp { device } => P::OctaveUp {
            device: concrete_device(device, focused),
        },
        P::OctaveDown { device } => P::OctaveDown {
            device: concrete_device(device, focused),
        },
        P::ArmNote { device } => P::ArmNote {
            device: concrete_device(device, focused),
        },
        P::ArmAuto { device } => P::ArmAuto {
            device: concrete_device(device, focused),
        },
        P::Tempo
        | P::TempoDown
        | P::TempoUp
        | P::MasterVolume
        | P::FocusDevice(_)
        | P::FocusNext
        | P::FocusPrev
        | P::FocusEffect(_)
        | P::EffectNext
        | P::EffectPrev
        | P::Play
        | P::Pause
        | P::Stop
        | P::Panic
        | P::StepMode
        | P::RollFace
        | P::MixFace
        | P::Record
        | P::BarBack
        | P::BarForward
        | P::NoteFocus => target,
    }
}

/// The rack's active controller layers. One layer is a custom map or one shipped template; several layers let a rack
/// listen to more than one controller at once, each with its own port match and bindings.
/// The longest non-empty `port_match` that matches `port`, if any specific layer matches it. Untagged layers
/// (`port_match: None`) answer every port and do not compete with a specific match.
fn best_port_match_len(set: &PerformanceSet, port: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    for layer in &set.layers {
        if let Some(wanted) = &layer.port_match
            && !wanted.is_empty()
            && layer.matches_port(port)
        {
            best = Some(best.map_or(wanted.len(), |current| current.max(wanted.len())));
        }
    }
    best
}

/// Whether this layer answers `port`: a layer with no port match always does; a named layer answers only when its match is
/// the longest specific match for the port, so `APC40 mkII` is not also driven by an `APC40` Mk1 layer.
fn layer_matches_port(layer: &PerformanceMap, port: &str, best_specific: Option<usize>) -> bool {
    match &layer.port_match {
        None => true,
        Some(wanted) if wanted.is_empty() => true,
        Some(_) => {
            layer.matches_port(port) && best_specific == layer.port_match.as_ref().map(String::len)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PerformanceSet {
    pub layers: Vec<Arc<PerformanceMap>>,
}

impl PerformanceSet {
    /// One layer: the ordinary custom or single-template map.
    pub fn one(map: PerformanceMap) -> Self {
        Self {
            layers: vec![Arc::new(map)],
        }
    }

    /// Wrap a list of maps as layers.
    pub fn from_maps(maps: Vec<PerformanceMap>) -> Self {
        Self {
            layers: maps.into_iter().map(Arc::new).collect(),
        }
    }

    /// The active template names, in layer order.
    pub fn active_templates(&self) -> Vec<String> {
        self.layers
            .iter()
            .filter_map(|layer| layer.template.clone())
            .collect()
    }

    /// Whether the named template is one of the active layers.
    pub fn has_template(&self, name: &str) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.template.as_deref() == Some(name))
    }

    /// Total bindings across all layers; always at most `MAX_BINDINGS`.
    pub fn binding_count(&self) -> usize {
        self.layers.iter().map(|layer| layer.bindings.len()).sum()
    }

    /// A flattened single-map view of the layers, for old callers and help lines.
    pub fn combined(&self, note_focus: bool) -> PerformanceMap {
        let mut bindings = Vec::new();
        for layer in &self.layers {
            for binding in &layer.bindings {
                if bindings.len() >= MAX_BINDINGS {
                    break;
                }
                bindings.push(binding.clone());
            }
        }
        let template = if self.layers.len() == 1 {
            self.layers[0].template.clone()
        } else {
            None
        };
        let port_match = if self.layers.len() == 1 {
            self.layers[0].port_match.clone()
        } else {
            None
        };
        PerformanceMap {
            template,
            port_match,
            note_focus,
            bindings,
        }
    }
}

/// What the UI thread asked `main` to do after draining the MIDI thread's one-shot requests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Requests {
    pub play: bool,
    pub pause: bool,
    pub stop: bool,
    pub panic: bool,
    pub tempo_down: bool,
    pub tempo_up: bool,
    pub reverse: Option<DeviceScope>,
    pub transpose_up: Option<DeviceScope>,
    pub transpose_down: Option<DeviceScope>,
    pub step_mode: bool,
    pub roll_face: bool,
    pub mix_face: bool,
    pub pattern_next: Option<DeviceScope>,
    pub pattern_prev: Option<DeviceScope>,
    pub pattern_slot: Option<(DeviceScope, usize)>,
    pub device_slot: Option<usize>,
    pub effect: Option<EffectFocus>,
    pub record: bool,
    pub bar_back: bool,
    pub bar_forward: bool,
    pub arm_note: Option<DeviceScope>,
    pub arm_auto: Option<DeviceScope>,
    pub randomise: Option<DeviceScope>,
    pub force_now: Option<DeviceScope>,
}

const REQ_PLAY: u64 = 1 << 0;
const REQ_PAUSE: u64 = 1 << 1;
const REQ_STOP: u64 = 1 << 2;
const REQ_PANIC: u64 = 1 << 3;
const REQ_TEMPO_DOWN: u64 = 1 << 4;
const REQ_TEMPO_UP: u64 = 1 << 5;
const REQ_STEP_MODE: u64 = 1 << 7;
const REQ_ROLL: u64 = 1 << 8;
const REQ_MIX: u64 = 1 << 9;
const REQ_RECORD: u64 = 1 << 10;
const REQ_BAR_BACK: u64 = 1 << 11;
const REQ_BAR_FORWARD: u64 = 1 << 12;

/// A slot/device cell that holds no request.
const REQ_NONE: usize = usize::MAX;
/// Packed pattern-slot request sentinel and layout: scope code in the high bits, slot in the low byte.
const PATTERN_SLOT_NONE: usize = usize::MAX;
const PATTERN_SLOT_SLOT_MASK: usize = 0xFF;
const PATTERN_SLOT_SCOPE_SHIFT: usize = 8;
/// A request cell naming the selected device rather than a stable number.
const REQ_FOCUSED: usize = usize::MAX - 1;
const NO_SLOT: usize = REQ_NONE;

const LEARN_OFF: u8 = 0;
const LEARN_DIAL: u8 = 1;
const LEARN_BUTTON: u8 = 2;
const LEARN_SELECTOR: u8 = 3;

const CAPTURE_VALID: u64 = 1 << 63;
const CAPTURE_PORT_MATCHED: u64 = 1 << 14;
const CAPTURE_LAYER_SHIFT: u64 = 16;
/// Longest controller port name recorded by learn capture, in bytes. MIDI port names are short ASCII names; copying into
/// this fixed atomic buffer keeps the MIDI thread allocation-free.
const CAPTURE_PORT_CAP: usize = 64;

/// One controller input captured while listening, with whether the arriving port matched a layer, which layer it was,
/// and the arriving controller port name (for the source column after re-mapping).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LearnedInput {
    pub input: MidiInput,
    pub port_matched: bool,
    pub layer: Option<usize>,
    pub source: Option<String>,
}

fn encode_scope(scope: DeviceScope) -> usize {
    match scope {
        DeviceScope::Focused => REQ_FOCUSED,
        DeviceScope::Device(number) => number,
    }
}

fn decode_scope(cell: usize) -> Option<DeviceScope> {
    match cell {
        REQ_NONE => None,
        REQ_FOCUSED => Some(DeviceScope::Focused),
        number => Some(DeviceScope::Device(number)),
    }
}

/// Pack a device scope and pattern slot into one atomic word so a drain cannot see half a pair.
fn encode_pattern_slot(scope: DeviceScope, slot: usize) -> usize {
    let scope_code = match scope {
        DeviceScope::Focused => 0,
        DeviceScope::Device(number) => number + 1,
    };
    (scope_code << PATTERN_SLOT_SCOPE_SHIFT) | (slot % PATTERNS_PER_BANK)
}

fn decode_pattern_slot(packed: usize) -> Option<(DeviceScope, usize)> {
    if packed == PATTERN_SLOT_NONE {
        return None;
    }
    let slot = packed & PATTERN_SLOT_SLOT_MASK;
    let scope_code = packed >> PATTERN_SLOT_SCOPE_SHIFT;
    let scope = match scope_code {
        0 => DeviceScope::Focused,
        number => DeviceScope::Device(number - 1),
    };
    Some((scope, slot))
}

/// The shared performance surface: the map, pickups, button press state, focus, learn capture and one-shot requests.
#[derive(Debug)]
pub struct PerformanceState {
    maps: ArcSwap<PerformanceSet>,
    pickup: [Pickup; MAX_BINDINGS],
    pressed: [AtomicBool; MAX_BINDINGS],
    learn_mode: AtomicU8,
    learn_gate: AtomicUsize,
    learn_layer: AtomicUsize,
    learn_claim: AtomicBool,
    learn_capture: AtomicU64,
    capture_port: [AtomicU8; CAPTURE_PORT_CAP],
    capture_port_len: AtomicU8,
    focus_device: AtomicUsize,
    /// The devices the controller and computer-keyboard notes are pinned to, in click order; empty means none.
    keyboard_locks: ArcSwap<Vec<usize>>,
    /// The devices focused performance mappings resolve to, in click order; empty means the selected device.
    automation_locks: ArcSwap<Vec<usize>>,
    effect_focus: AtomicU8,
    note_focus: AtomicBool,
    requests: AtomicU64,
    device_slot_request: AtomicUsize,
    reverse_request: AtomicUsize,
    transpose_up_request: AtomicUsize,
    transpose_down_request: AtomicUsize,
    pattern_next_request: AtomicUsize,
    pattern_prev_request: AtomicUsize,
    pattern_slot_request: AtomicUsize,
    effect_request: AtomicU8,
    arm_note_request: AtomicUsize,
    arm_auto_request: AtomicUsize,
    randomise_request: AtomicUsize,
    force_now_request: AtomicUsize,
}

impl Default for PerformanceState {
    fn default() -> Self {
        Self::new()
    }
}

impl PerformanceState {
    pub fn new() -> Self {
        Self {
            maps: ArcSwap::from_pointee(PerformanceSet::one(PerformanceMap::default())),
            pickup: std::array::from_fn(|_| Pickup::new()),
            pressed: std::array::from_fn(|_| AtomicBool::new(false)),
            learn_mode: AtomicU8::new(LEARN_OFF),
            learn_gate: AtomicUsize::new(REQ_NONE),
            learn_layer: AtomicUsize::new(NO_SLOT),
            learn_claim: AtomicBool::new(false),
            learn_capture: AtomicU64::new(0),
            capture_port: std::array::from_fn(|_| AtomicU8::new(0)),
            capture_port_len: AtomicU8::new(0),
            focus_device: AtomicUsize::new(1),
            keyboard_locks: ArcSwap::from_pointee(Vec::new()),
            automation_locks: ArcSwap::from_pointee(Vec::new()),
            effect_focus: AtomicU8::new(EffectFocus::TrackFx0.index() as u8),
            note_focus: AtomicBool::new(false),
            requests: AtomicU64::new(0),
            device_slot_request: AtomicUsize::new(NO_SLOT),
            reverse_request: AtomicUsize::new(REQ_NONE),
            transpose_up_request: AtomicUsize::new(REQ_NONE),
            transpose_down_request: AtomicUsize::new(REQ_NONE),
            pattern_next_request: AtomicUsize::new(REQ_NONE),
            pattern_prev_request: AtomicUsize::new(REQ_NONE),
            pattern_slot_request: AtomicUsize::new(PATTERN_SLOT_NONE),
            effect_request: AtomicU8::new(u8::MAX),
            arm_note_request: AtomicUsize::new(REQ_NONE),
            arm_auto_request: AtomicUsize::new(REQ_NONE),
            randomise_request: AtomicUsize::new(REQ_NONE),
            force_now_request: AtomicUsize::new(REQ_NONE),
        }
    }

    /// The current map as one layer, or a flattened snapshot when several controller layers are active.
    pub fn map(&self) -> Arc<PerformanceMap> {
        let set = self.maps.load();
        if set.layers.len() == 1 {
            return Arc::clone(&set.layers[0]);
        }
        Arc::new(set.combined(self.note_focus()))
    }

    /// The active controller layers; one lock-free load.
    pub fn layers(&self) -> Arc<PerformanceSet> {
        self.maps.load_full()
    }

    /// The active template names, in layer order.
    pub fn active_templates(&self) -> Vec<String> {
        self.maps.load().active_templates()
    }

    /// Whether the named template is active in one of the layers.
    pub fn template_active(&self, name: &str) -> bool {
        self.maps.load().has_template(name)
    }

    /// Whether any active layer maps `target`, resolving focused device and effect scopes against the live focus.
    pub fn is_mapped(&self, target: PerformanceTarget) -> bool {
        let selected = self.focus_device();
        let focused = self.automation_device();
        let focus = self.effect_focus();
        let wanted = concrete_target(target, selected, focused, focus);
        let set = self.maps.load();
        set.layers.iter().any(|layer| {
            layer
                .bindings
                .iter()
                .any(|binding| concrete_target(binding.target, selected, focused, focus) == wanted)
        })
    }

    /// Every active binding that maps `target`, rendered for a learn-mode tooltip. Empty when unmapped.
    pub fn mapped_detail(&self, target: PerformanceTarget) -> Option<String> {
        let selected = self.focus_device();
        let focused = self.automation_device();
        let focus = self.effect_focus();
        let wanted = concrete_target(target, selected, focused, focus);
        let set = self.maps.load();
        let mut entries = Vec::new();
        for layer in &set.layers {
            for binding in &layer.bindings {
                if concrete_target(binding.target, selected, focused, focus) == wanted {
                    entries.push(format!(
                        "{} ({})",
                        binding.source_label(layer),
                        binding.input.label()
                    ));
                }
            }
        }
        (!entries.is_empty()).then(|| format!("Mapped: {}", entries.join("; ")))
    }

    /// The flattened position of a target in layer order, for the mapping card's scroll window.
    pub fn locate_target(&self, target: PerformanceTarget) -> Option<usize> {
        let set = self.maps.load();
        let mut offset = 0usize;
        for layer in &set.layers {
            if let Some(position) = layer
                .bindings
                .iter()
                .position(|binding| binding.target == target)
            {
                return Some(offset + position);
            }
            offset += layer.bindings.len();
        }
        None
    }

    /// Replace the map with a single layer, resetting pickups and press edges. A map replacement is a new arrangement, so
    /// a fader that happened to be parked where an old binding was must meet its new knob again.
    pub fn install(&self, map: PerformanceMap) {
        let focus = map.note_focus;
        self.install_set(PerformanceSet::one(map), focus);
    }

    /// Replace all controller layers, deriving the note-focus master from their defaults.
    pub fn install_layers(&self, maps: Vec<PerformanceMap>) {
        let focus = maps.iter().any(|map| map.note_focus);
        self.install_layers_with_note_focus(maps, focus);
    }

    /// Replace all controller layers with an explicit note-focus master (the value a saved file carried).
    pub fn install_layers_with_note_focus(&self, maps: Vec<PerformanceMap>, note_focus: bool) {
        let maps: Vec<PerformanceMap> = maps.into_iter().take(MAX_LAYERS).collect();
        let mut set = if maps.is_empty() {
            PerformanceSet::one(PerformanceMap {
                template: None,
                port_match: None,
                note_focus: false,
                bindings: Vec::new(),
            })
        } else {
            PerformanceSet::from_maps(maps)
        };
        let mut remaining = MAX_BINDINGS;
        for layer in &mut set.layers {
            let map = Arc::make_mut(layer);
            if map.bindings.len() > remaining {
                map.bindings.truncate(remaining);
            }
            remaining = remaining.saturating_sub(map.bindings.len());
        }
        self.install_set(set, note_focus);
    }

    fn install_set(&self, set: PerformanceSet, note_focus: bool) {
        self.note_focus.store(note_focus, Ordering::Relaxed);
        self.maps.store(Arc::new(set));
        for pickup in &self.pickup {
            pickup.reset();
        }
        for pressed in &self.pressed {
            pressed.store(false, Ordering::Relaxed);
        }
    }

    /// Teach `target` to follow `input`, marking the active map custom. The port-match ruling is the matching-port one.
    pub fn bind(&self, input: MidiInput, target: PerformanceTarget) {
        self.bind_capture(input, target, true);
    }

    /// Teach `target` to follow `input`, applying the learn port-match ruling: a binding learned from a port that did
    /// not match the old `port_match` clears it so the binding works.
    pub fn bind_capture(&self, input: MidiInput, target: PerformanceTarget, port_matched: bool) {
        self.bind_capture_on(None, input, target, port_matched, None);
    }

    /// Bind `target` to `input` in an explicit controller layer, or the layer that owns the target, or a custom layer.
    /// `source` is the controller port name that supplied the input when learned from MIDI; template bindings keep the
    /// template name when the port matches that layer's own gate.
    pub fn bind_capture_on(
        &self,
        layer: Option<usize>,
        input: MidiInput,
        target: PerformanceTarget,
        port_matched: bool,
        source: Option<&str>,
    ) {
        let set = self.maps.load_full();
        let mut maps: Vec<PerformanceMap> = set.layers.iter().map(|map| (**map).clone()).collect();
        if maps.is_empty() {
            maps.push(PerformanceMap {
                template: None,
                port_match: None,
                note_focus: false,
                bindings: Vec::new(),
            });
        }
        let count = maps.len();
        let chosen = layer
            .filter(|index| *index < count)
            .or_else(|| (count == 1).then_some(0))
            .or_else(|| {
                if port_matched {
                    maps.iter()
                        .position(|map| map.bindings.iter().any(|binding| binding.target == target))
                        .or(Some(0))
                } else {
                    maps.iter()
                        .position(|map| map.template.is_none() && map.port_match.is_none())
                        .or_else(|| {
                            maps.push(PerformanceMap {
                                template: None,
                                port_match: None,
                                note_focus: false,
                                bindings: Vec::new(),
                            });
                            Some(maps.len() - 1)
                        })
                }
            })
            .unwrap_or(0);
        let chosen_was_empty = maps[chosen].bindings.is_empty();
        let layer_source = maps[chosen]
            .template
            .clone()
            .or_else(|| maps[chosen].port_match.clone());
        let binding_source = match source {
            Some(port) => {
                let same_controller = match maps[chosen].port_match.as_deref() {
                    Some(wanted) if !wanted.is_empty() => maps[chosen].matches_port(port),
                    _ => false,
                };
                if same_controller {
                    layer_source.or_else(|| Some(port.to_string()))
                } else {
                    Some(port.to_string())
                }
            }
            None => layer_source,
        };
        maps[chosen].bind_capture_with_source(input, target, port_matched, binding_source);
        // The cap is across the whole set, not per layer. `bind_capture` already trimmed the chosen layer if it alone
        // was full; if the set is full, drop the oldest bindings across layers so the newly learned one survives. A new
        // binding in an empty chosen layer sits at index 0, so skip it while another layer has an older binding.
        let mut total: usize = maps.iter().map(|map| map.bindings.len()).sum();
        while total > MAX_BINDINGS {
            let victim = maps
                .iter()
                .enumerate()
                .find_map(|(index, map)| {
                    if map.bindings.is_empty() {
                        return None;
                    }
                    if chosen_was_empty && index == chosen && map.bindings.len() == 1 {
                        return None;
                    }
                    Some(index)
                })
                .or_else(|| maps.iter().position(|map| !map.bindings.is_empty()));
            let Some(index) = victim else {
                break;
            };
            maps[index].bindings.remove(0);
            total -= 1;
        }
        let focus = self.note_focus();
        self.install_layers_with_note_focus(maps, focus);
    }

    /// Remove one binding by flattened map order, keeping `port_match` and marking that layer custom.
    pub fn remove_binding(&self, index: usize) -> bool {
        let set = self.maps.load_full();
        let mut maps: Vec<PerformanceMap> = set.layers.iter().map(|map| (**map).clone()).collect();
        let mut offset = 0usize;
        for map in &mut maps {
            if index < offset + map.bindings.len() {
                if !map.remove_at(index - offset) {
                    return false;
                }
                let focus = self.note_focus();
                self.install_layers_with_note_focus(maps, focus);
                return true;
            }
            offset += map.bindings.len();
        }
        false
    }

    /// Move the binding on `input` in an explicit layer (or the first layer holding it) to `target`.
    pub fn retarget_on(&self, layer: Option<usize>, input: MidiInput, target: PerformanceTarget) {
        let set = self.maps.load_full();
        let mut maps: Vec<PerformanceMap> = set.layers.iter().map(|map| (**map).clone()).collect();
        let count = maps.len();
        let chosen = layer
            .filter(|index| *index < count)
            .or_else(|| {
                maps.iter()
                    .position(|map| map.bindings.iter().any(|binding| binding.input == input))
            })
            .unwrap_or(0);
        if let Some(map) = maps.get_mut(chosen) {
            map.retarget(input, target);
        }
        let focus = self.note_focus();
        self.install_layers_with_note_focus(maps, focus);
    }

    /// Whether notes from `port` go only to the focused machine: the master switch is on and a matching layer asks for
    /// focus. If no layer carries an individual flag, the master switch applies to every matching layer.
    pub fn focuses_port(&self, port: &str) -> bool {
        if !self.note_focus() {
            return false;
        }
        let set = self.maps.load();
        let best = best_port_match_len(&set, port);
        if set.layers.iter().any(|layer| layer.note_focus) {
            set.layers
                .iter()
                .any(|layer| layer.note_focus && layer_matches_port(layer, port, best))
        } else {
            set.layers
                .iter()
                .any(|layer| layer_matches_port(layer, port, best))
        }
    }

    /// Start listening for a control of `target`'s kind. A dial accepts CC only; a selector/toggle/trigger accepts CC or
    /// Note. The pending target's machine route is stored so learn capture follows the same `PORTS`/`CHANNEL` gate.
    pub fn learn_start(&self, target: PerformanceTarget) {
        self.learn_start_on(None, target);
    }

    /// Start listening for `target`, ruling the arriving port against `layer` when the mapping card is re-learning a
    /// row of a specific controller layer. `None` uses the first layer whose port matches.
    pub fn learn_start_on(&self, layer: Option<usize>, target: PerformanceTarget) {
        let mode = match target.kind() {
            TargetKind::Dial => LEARN_DIAL,
            TargetKind::Selector => LEARN_SELECTOR,
            TargetKind::Toggle | TargetKind::Trigger => LEARN_BUTTON,
        };
        let gate = match target.device_scope(self.effect_focus()) {
            None => REQ_NONE,
            Some(DeviceScope::Focused) => REQ_FOCUSED,
            Some(DeviceScope::Device(number)) => number,
        };
        self.learn_capture.store(0, Ordering::Release);
        self.learn_claim.store(false, Ordering::Release);
        self.capture_port_len.store(0, Ordering::Relaxed);
        self.learn_layer
            .store(layer.unwrap_or(NO_SLOT), Ordering::Relaxed);
        self.learn_gate.store(gate, Ordering::Relaxed);
        self.learn_mode.store(mode, Ordering::Relaxed);
    }

    /// Stop listening, dropping any captured input.
    pub fn cancel_learn(&self) {
        self.learn_mode.store(LEARN_OFF, Ordering::Relaxed);
        self.learn_gate.store(REQ_NONE, Ordering::Relaxed);
        self.learn_layer.store(NO_SLOT, Ordering::Relaxed);
        self.learn_capture.store(0, Ordering::Release);
        self.learn_claim.store(false, Ordering::Release);
        self.capture_port_len.store(0, Ordering::Relaxed);
    }

    /// Whether a learn is listening.
    pub fn learning(&self) -> bool {
        self.learn_mode.load(Ordering::Relaxed) != LEARN_OFF
    }

    /// The first eligible input captured since [`Self::learn_start`], if any.
    pub fn heard(&self) -> Option<MidiInput> {
        self.heard_capture().map(|heard| heard.input)
    }

    /// The first eligible input captured since [`Self::learn_start`], with whether the arriving port matched the map's
    /// old `port_match`.
    pub fn heard_capture(&self) -> Option<LearnedInput> {
        let packed = self.learn_capture.load(Ordering::Acquire);
        if packed & CAPTURE_VALID == 0 {
            return None;
        }
        let data = (packed & 0xFF) as u8;
        let channel = ((packed >> 8) & 0x0F) as u8;
        let is_note = (packed >> 15) & 1 == 1;
        let port_matched = packed & CAPTURE_PORT_MATCHED != 0;
        let layer = if port_matched {
            Some(((packed >> CAPTURE_LAYER_SHIFT) & 0xFF) as usize)
        } else {
            None
        };
        let input = if is_note {
            MidiInput::Note {
                channel: Some(channel),
                note: data,
            }
        } else {
            MidiInput::Cc {
                channel: Some(channel),
                cc: data,
            }
        };
        let len = usize::from(self.capture_port_len.load(Ordering::Relaxed)).min(CAPTURE_PORT_CAP);
        let bytes: Vec<u8> = (0..len)
            .map(|index| self.capture_port[index].load(Ordering::Relaxed))
            .collect();
        let source = (len > 0).then(|| String::from_utf8_lossy(&bytes).into_owned());
        Some(LearnedInput {
            input,
            port_matched,
            layer,
            source,
        })
    }

    pub fn focus_device(&self) -> usize {
        self.focus_device.load(Ordering::Relaxed)
    }

    pub fn set_focus_device(&self, number: usize) {
        self.focus_device.store(number, Ordering::Relaxed);
    }

    /// The devices the controller and computer-keyboard notes are pinned to, in click order.
    pub fn keyboard_locks(&self) -> Arc<Vec<usize>> {
        self.keyboard_locks.load_full()
    }

    pub fn set_keyboard_locks(&self, numbers: Vec<usize>) {
        self.keyboard_locks.store(Arc::new(numbers));
    }

    /// Whether `number` is in the keyboard chain.
    pub fn keyboard_locked(&self, number: usize) -> bool {
        self.keyboard_locks.load().contains(&number)
    }

    /// The devices focused mappings resolve to, in click order.
    pub fn automation_locks(&self) -> Arc<Vec<usize>> {
        self.automation_locks.load_full()
    }

    pub fn set_automation_locks(&self, numbers: Vec<usize>) {
        self.automation_locks.store(Arc::new(numbers));
    }

    /// Whether `number` is in the automation chain.
    pub fn automation_locked(&self, number: usize) -> bool {
        self.automation_locks.load().contains(&number)
    }

    /// The device `DeviceScope::Focused` resolves to: the first automation lock, else the selected device.
    pub fn automation_device(&self) -> usize {
        self.automation_locks
            .load()
            .first()
            .copied()
            .unwrap_or_else(|| self.focus_device())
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
        let set = self.maps.load_full();
        let mut next = (*set).clone();
        for layer in &mut next.layers {
            Arc::make_mut(layer).note_focus = on;
        }
        self.maps.store(Arc::new(next));
    }

    /// Bring the layers' note-focus flags up to date after a MIDI toggle changed the live atomic. This clones, so call
    /// it from the UI thread only.
    pub fn publish_note_focus(&self) {
        let on = self.note_focus();
        let set = self.maps.load();
        let any = set.layers.iter().any(|layer| layer.note_focus);
        if any == on {
            return;
        }
        let mut next = (**set).clone();
        for layer in &mut next.layers {
            Arc::make_mut(layer).note_focus = on;
        }
        self.maps.store(Arc::new(next));
    }

    /// Drain the one-shot request cells: called once a frame by the UI thread.
    pub fn take_requests(&self) -> Requests {
        let bits = self.requests.swap(0, Ordering::Relaxed);
        let device_slot = self.device_slot_request.swap(NO_SLOT, Ordering::Relaxed);
        let reverse = self.reverse_request.swap(REQ_NONE, Ordering::Relaxed);
        let transpose_up = self.transpose_up_request.swap(REQ_NONE, Ordering::Relaxed);
        let transpose_down = self
            .transpose_down_request
            .swap(REQ_NONE, Ordering::Relaxed);
        let pattern_next = self.pattern_next_request.swap(REQ_NONE, Ordering::Relaxed);
        let pattern_prev = self.pattern_prev_request.swap(REQ_NONE, Ordering::Relaxed);
        let pattern_slot = self
            .pattern_slot_request
            .swap(PATTERN_SLOT_NONE, Ordering::Relaxed);
        let effect_index = self.effect_request.swap(u8::MAX, Ordering::Relaxed);
        let arm_note = self.arm_note_request.swap(REQ_NONE, Ordering::Relaxed);
        let arm_auto = self.arm_auto_request.swap(REQ_NONE, Ordering::Relaxed);
        let randomise = self.randomise_request.swap(REQ_NONE, Ordering::Relaxed);
        let force_now = self.force_now_request.swap(REQ_NONE, Ordering::Relaxed);
        Requests {
            play: bits & REQ_PLAY != 0,
            pause: bits & REQ_PAUSE != 0,
            stop: bits & REQ_STOP != 0,
            panic: bits & REQ_PANIC != 0,
            tempo_down: bits & REQ_TEMPO_DOWN != 0,
            tempo_up: bits & REQ_TEMPO_UP != 0,
            reverse: decode_scope(reverse),
            transpose_up: decode_scope(transpose_up),
            transpose_down: decode_scope(transpose_down),
            step_mode: bits & REQ_STEP_MODE != 0,
            roll_face: bits & REQ_ROLL != 0,
            mix_face: bits & REQ_MIX != 0,
            pattern_next: decode_scope(pattern_next),
            pattern_prev: decode_scope(pattern_prev),
            pattern_slot: decode_pattern_slot(pattern_slot),
            device_slot: (device_slot != NO_SLOT).then_some(device_slot),
            effect: (effect_index != u8::MAX)
                .then(|| EffectFocus::from_index(usize::from(effect_index))),
            record: bits & REQ_RECORD != 0,
            bar_back: bits & REQ_BAR_BACK != 0,
            bar_forward: bits & REQ_BAR_FORWARD != 0,
            arm_note: decode_scope(arm_note),
            arm_auto: decode_scope(arm_auto),
            randomise: decode_scope(randomise),
            force_now: decode_scope(force_now),
        }
    }

    fn request(&self, bit: u64) {
        self.requests.fetch_or(bit, Ordering::Relaxed);
    }

    fn request_device_slot(&self, slot: usize) {
        self.device_slot_request.store(slot, Ordering::Relaxed);
    }

    fn request_scope(cell: &AtomicUsize, scope: DeviceScope) {
        cell.store(encode_scope(scope), Ordering::Relaxed);
    }

    fn request_pattern_slot(&self, scope: DeviceScope, slot: usize) {
        self.pattern_slot_request
            .store(encode_pattern_slot(scope, slot), Ordering::Relaxed);
    }

    fn request_effect(&self, focus: EffectFocus) {
        self.effect_request
            .store(focus.index() as u8, Ordering::Relaxed);
    }
}

fn device_by_number(bus: &BusState, number: usize) -> Option<&SharedState> {
    let index = bus.numbers.iter().position(|each| *each == number)?;
    bus.slots.get(index).map(Arc::as_ref)
}

/// Visit every state a device scope names, without allocating. An explicit `Device(n)` is at most one; a `Focused`
/// scope fans out to every automation-locked device present in `BusState::numbers`, or to the selected device when the
/// chain is empty.
fn for_each_device<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: DeviceScope,
    mut visit: impl FnMut(&'a SharedState),
) {
    match scope {
        DeviceScope::Device(number) => {
            if let Some(shared) = device_by_number(bus, number) {
                visit(shared);
            }
        }
        DeviceScope::Focused => {
            let locks = state.automation_locks.load();
            if locks.is_empty() {
                if let Some(shared) = device_by_number(bus, state.focus_device()) {
                    visit(shared);
                }
            } else {
                for number in locks.iter() {
                    if let Some(shared) = device_by_number(bus, *number) {
                        visit(shared);
                    }
                }
            }
        }
    }
}

/// Mark every device a matched binding's scope resolves to, without allocating. Rack/global targets have no device scope
/// and mark nobody; a `Focused` scope fans across the automation chain (or the selected device), an explicit device touches
/// at most one and only while it is in the automation chain when the chain is non-empty, and a track effect/EQ scope
/// counts while a global one does not.
fn mark_target_devices(state: &PerformanceState, bus: &BusState, target: PerformanceTarget) {
    let Some(scope) = target.device_scope(state.effect_focus()) else {
        return;
    };
    if let DeviceScope::Device(number) = scope {
        let locks = state.automation_locks.load();
        if !locks.is_empty() && !locks.contains(&number) {
            return;
        }
    }
    for_each_device(state, bus, scope, |shared| shared.mark_midi_input());
}

/// Resolve a device scope to one state in the published bus: the first state [`resolve_devices`] names, without
/// allocating. `Focused` uses the first automation-locked device present in `BusState::numbers`, else the selected one
/// when the chain is empty.
pub fn resolve_device<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: DeviceScope,
) -> Option<&'a SharedState> {
    let mut first = None;
    for_each_device(state, bus, scope, |shared| {
        if first.is_none() {
            first = Some(shared);
        }
    });
    first
}

/// Resolve a device scope to every state in the published bus it names. An explicit `Device(n)` is at most one; a
/// `Focused` scope fans out to every automation-locked device, or to the selected device when the chain is empty.
pub fn resolve_devices<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: DeviceScope,
) -> Vec<&'a SharedState> {
    let mut devices = Vec::new();
    for_each_device(state, bus, scope, |shared| devices.push(shared));
    devices
}

/// Whether the machine a scope names hears `port` on `channel`: its device `PORTS`/`CHANNEL` filter, with the role
/// deliberately ignored because a `ControlOnly` machine still hears controllers and button triggers.
fn device_hears(
    state: &PerformanceState,
    bus: &BusState,
    scope: DeviceScope,
    port: &str,
    channel: u8,
) -> bool {
    let number = match scope {
        DeviceScope::Focused => state.automation_device(),
        DeviceScope::Device(number) => number,
    };
    let Some(index) = bus.numbers.iter().position(|each| *each == number) else {
        return false;
    };
    bus.routes
        .get(index)
        .is_some_and(|filter| filter.hears(port, channel))
}

/// Whether `scope` names the selected machine, which always accepts the focused performance layer.
fn scope_is_focused(state: &PerformanceState, scope: DeviceScope) -> bool {
    match scope {
        DeviceScope::Focused => true,
        DeviceScope::Device(number) => number == state.focus_device(),
    }
}

/// Whether a target may act on a message from `port` on `channel`. Rack/global targets always pass; a target on the
/// selected machine passes without its device filter; an explicit target on an unselected machine applies its
/// `PORTS`/`CHANNEL` filter.
fn target_passes_gate(
    state: &PerformanceState,
    bus: &BusState,
    port: &str,
    channel: u8,
    target: PerformanceTarget,
) -> bool {
    match target.device_scope(state.effect_focus()) {
        None => true,
        Some(scope) if scope_is_focused(state, scope) => true,
        Some(scope) => device_hears(state, bus, scope, port, channel),
    }
}

/// The focused slot's effect (or EQ), or the rack's for a global focus. Returned as a reference to the two pieces the
/// caller needs through a small enum so both `apply` and the UI readback use the same resolution rule.
pub enum ResolvedEffect<'a> {
    Slot(&'a crate::state::EffectSlot),
    TrackEq(&'a SharedState),
    GlobalEq(&'a GlobalMix),
}

/// Visit every slot or EQ a focused effect names, without allocating: one rack target for a global focus, and every
/// resolved device's slot or track EQ for a focused track target.
fn for_each_effect_focus<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    focus: EffectFocus,
    mut visit: impl FnMut(ResolvedEffect<'a>),
) {
    if focus.is_global() {
        if let Some(slot) = focus.slot() {
            visit(ResolvedEffect::Slot(&bus.global.slots[slot]));
        } else if focus.is_eq() {
            visit(ResolvedEffect::GlobalEq(&bus.global));
        }
        return;
    }
    if let Some(slot) = focus.slot() {
        for_each_device(state, bus, DeviceScope::Focused, |shared| {
            visit(ResolvedEffect::Slot(&shared.slots[slot]));
        });
    } else if focus.is_eq() {
        for_each_device(state, bus, DeviceScope::Focused, |shared| {
            visit(ResolvedEffect::TrackEq(shared));
        });
    }
}

/// Resolve a focused effect (or EQ) to every state it names: one rack target for a global focus, and every resolved
/// device's slot or track EQ for a focused track target.
pub fn resolve_effects<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    focus: EffectFocus,
) -> Vec<ResolvedEffect<'a>> {
    let mut effects = Vec::new();
    for_each_effect_focus(state, bus, focus, |effect| effects.push(effect));
    effects
}

/// Visit every slot or EQ an effect scope names, without allocating, fanning a focused device scope out across the
/// automation chain while an explicit device or rack scope stays on its single target.
fn for_each_effect_scope<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: EffectScope,
    mut visit: impl FnMut(ResolvedEffect<'a>),
) {
    match scope {
        EffectScope::Focused => for_each_effect_focus(state, bus, state.effect_focus(), visit),
        EffectScope::TrackFx { device, slot } => {
            for_each_device(state, bus, device, |shared| {
                visit(ResolvedEffect::Slot(
                    &shared.slots[usize::from(slot).min(1)],
                ));
            });
        }
        EffectScope::TrackEq { device } => {
            for_each_device(state, bus, device, |shared| {
                visit(ResolvedEffect::TrackEq(shared));
            });
        }
        EffectScope::GlobalFx { slot } => {
            visit(ResolvedEffect::Slot(
                &bus.global.slots[usize::from(slot).min(1)],
            ));
        }
        EffectScope::GlobalEq => visit(ResolvedEffect::GlobalEq(&bus.global)),
    }
}

/// Resolve one effect scope to its slot or EQ, whether focused, an explicit track, or the rack.
pub fn resolve_effect_scope<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: EffectScope,
) -> Option<ResolvedEffect<'a>> {
    let mut first = None;
    for_each_effect_scope(state, bus, scope, |effect| {
        if first.is_none() {
            first = Some(effect);
        }
    });
    first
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

fn selector_index(value: u8, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (usize::from(value) * len / 128).min(len - 1)
}

fn selector_zone(index: usize, len: usize) -> f32 {
    if len == 0 {
        return 0.0;
    }
    (index as f32 + 0.5) / len as f32
}

fn pattern_number(value: u8) -> usize {
    selector_index(value, PATTERNS_PER_BANK)
}

fn pattern_zone(index: usize) -> f32 {
    selector_zone(pattern_number_of(index), PATTERNS_PER_BANK)
}

fn pattern_number_of(index: usize) -> usize {
    usize::from(acid_core::bank::PatternBank::id_of(index).number)
}

fn zone_count(shared: &SharedState) -> usize {
    shared
        .patch()
        .map(|patch| patch.zones.len())
        .unwrap_or(1)
        .max(1)
}

/// How many `ALGO` positions a device offers: eight for a TEXZY, the DX7's thirty-two for every other machine.
fn algo_count(kind: DeviceKind) -> usize {
    match kind {
        DeviceKind::Texzy => TEXZY_ALGO_COUNT,
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => ALGO_COUNT,
    }
}

/// The `ALGO` position of a device, read from whichever machine's atomic it drives.
fn algo_value(shared: &SharedState) -> usize {
    match shared.kind {
        DeviceKind::Texzy => usize::from(shared.texzy_algo()),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => usize::from(shared.fm_algo()),
    }
}

/// Set a device's `ALGO` position on whichever machine's atomic it drives, clamped to that machine's count.
fn set_algo_value(shared: &SharedState, index: usize) {
    match shared.kind {
        DeviceKind::Texzy => shared.set_texzy_algo(index.min(TEXZY_ALGO_COUNT - 1) as u8),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => shared.set_fm_algo(index.min(ALGO_COUNT - 1) as u8),
    }
}

fn selector_len(state: &PerformanceState, bus: &BusState, target: PerformanceTarget) -> usize {
    match target {
        PerformanceTarget::DrumFilter { .. } => FilterKind::ALL.len(),
        PerformanceTarget::Chopper { control, .. } => match control {
            ChopperControl::Speed => SPEED_CAPTIONS.len(),
            ChopperControl::RepeatRandom | ChopperControl::Amount | ChopperControl::Stretch => 1,
        },
        PerformanceTarget::DrumVoice { .. } => Drum::ALL.len(),
        PerformanceTarget::Zone { device } => resolve_device(state, bus, device)
            .map(zone_count)
            .unwrap_or(1),
        PerformanceTarget::Algo { device } => resolve_device(state, bus, device)
            .map(|shared| algo_count(shared.kind))
            .unwrap_or(ALGO_COUNT),
        PerformanceTarget::JuniorWave { .. } => Wave::ALL.len(),
        PerformanceTarget::RandomBox { control, .. } => match control {
            RandomBoxControl::Bars => BARS_COUNT,
            RandomBoxControl::Scale => Scale::ALL.len(),
            RandomBoxControl::RepeatRandom
            | RandomBoxControl::Now
            | RandomBoxControl::Density
            | RandomBoxControl::Mode
            | RandomBoxControl::Swap
            | RandomBoxControl::SwapReset
            | RandomBoxControl::Key
            | RandomBoxControl::ForceNow => 1,
        },
        PerformanceTarget::Lfo {
            control: LfoControl::Shape,
            ..
        } => Shape::ALL.len(),
        PerformanceTarget::Lfo {
            lfo,
            control: LfoControl::Dest,
            ..
        } => dest_count_on(usize::from(lfo).min(LFOS - 1)),
        PerformanceTarget::Knob { .. }
        | PerformanceTarget::JuniorKnob { .. }
        | PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::AmpEnv { .. }
        | PerformanceTarget::RePlayer { .. }
        | PerformanceTarget::Stretch { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pattern { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumDial { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::Lfo {
            control: LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig | LfoControl::On,
            ..
        }
        | PerformanceTarget::EffectKnob { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::Tempo
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::MasterVolume
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
        | PerformanceTarget::NoteFocus => 1,
    }
}

fn knob_position(shared: &SharedState, knob: Knob) -> f32 {
    knob.read(shared)
}

fn drum_filter_zone(shared: &SharedState) -> f32 {
    let index = shared.kit().voices[selected_voice(shared).index()]
        .filter
        .index();
    selector_zone(index, FilterKind::ALL.len())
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
        PerformanceTarget::DrumDial { device, dial } => {
            resolve_device(state, bus, device).map(|shared| {
                let kit = shared.kit();
                dial.read(&kit.voices[selected_voice(shared).index()])
            })
        }
        PerformanceTarget::DrumFilter { device } => {
            resolve_device(state, bus, device).map(drum_filter_zone)
        }
        PerformanceTarget::DrumVoice { device } => resolve_device(state, bus, device)
            .map(|shared| selector_zone(shared.drum_voice().index(), Drum::ALL.len())),
        PerformanceTarget::Zone { device } => resolve_device(state, bus, device).map(|shared| {
            let count = zone_count(shared);
            selector_zone(usize::from(shared.zone()).min(count - 1), count)
        }),
        PerformanceTarget::Algo { device } => resolve_device(state, bus, device)
            .map(|shared| selector_zone(algo_value(shared), algo_count(shared.kind))),
        PerformanceTarget::JuniorKnob { device, knob } => {
            resolve_device(state, bus, device).map(|shared| knob.read(shared))
        }
        PerformanceTarget::JuniorWave { device } => resolve_device(state, bus, device)
            .map(|shared| selector_zone(wave(shared).index(), Wave::ALL.len())),
        PerformanceTarget::AmpEnv { device, control } => {
            resolve_device(state, bus, device).map(|shared| shared.amp_env_control(control))
        }
        PerformanceTarget::Lfo {
            device,
            lfo,
            control,
        } => resolve_device(state, bus, device).map(|shared| {
            let lfo_idx = usize::from(lfo).min(LFOS - 1);
            let setting = shared.lfo(lfo_idx);
            match control {
                LfoControl::Rate => setting.rate,
                LfoControl::Depth => setting.depth,
                LfoControl::Retrig => acid_core::lfo::retrigger_position(setting.retrigger),
                LfoControl::Shape => selector_zone(setting.shape.index(), Shape::ALL.len()),
                LfoControl::Dest => selector_zone(
                    dest_position_on(lfo_idx, setting.dest),
                    dest_count_on(lfo_idx),
                ),
                LfoControl::On => {
                    if setting.on {
                        1.0
                    } else {
                        0.0
                    }
                }
            }
        }),
        PerformanceTarget::RePlayer { device, control } => {
            resolve_device(state, bus, device).map(|shared| match control {
                RePlayerControl::Start => shared
                    .replayer_sound()
                    .map(|sound| sound.duration_seconds)
                    .filter(|duration| duration.is_finite() && *duration > 0.0)
                    .map(|duration| (shared.replayer_start() / duration).clamp(0.0, 1.0))
                    .unwrap_or(0.0),
                RePlayerControl::Repitch => {
                    if shared.replayer_repitch() {
                        1.0
                    } else {
                        0.0
                    }
                }
                RePlayerControl::Restart => {
                    if shared.replayer_restart() {
                        1.0
                    } else {
                        0.0
                    }
                }
            })
        }
        PerformanceTarget::Chopper { device, control } => {
            resolve_device(state, bus, device).map(|shared| match control {
                ChopperControl::Speed => selector_zone(
                    usize::from(shared.chopper_speed()).min(SPEED_CAPTIONS.len() - 1),
                    SPEED_CAPTIONS.len(),
                ),
                ChopperControl::RepeatRandom | ChopperControl::Amount | ChopperControl::Stretch => {
                    control.read(shared)
                }
            })
        }
        PerformanceTarget::Stretch { device } => resolve_device(state, bus, device).map(|shared| {
            if crate::sample_stretch_control::read(shared) {
                1.0
            } else {
                0.0
            }
        }),
        PerformanceTarget::RandomBox { device, control } => resolve_device(state, bus, device)
            .and_then(|shared| match control {
                RandomBoxControl::RepeatRandom => {
                    Some(if shared.repeat_random() { 1.0 } else { 0.0 })
                }
                RandomBoxControl::Bars => Some(selector_zone(
                    shared
                        .repeat_random_bars()
                        .saturating_sub(MIN_BARS)
                        .min(BARS_COUNT - 1),
                    BARS_COUNT,
                )),
                RandomBoxControl::Now => None,
                RandomBoxControl::Density => Some(shared.random_density()),
                RandomBoxControl::Scale => Some(selector_zone(
                    shared.random_scale().index(),
                    Scale::ALL.len(),
                )),
                RandomBoxControl::Mode => Some(if shared.random_mode().mono() {
                    1.0
                } else {
                    0.0
                }),
                RandomBoxControl::Swap => match shared.kind {
                    DeviceKind::Drums => Some(if shared.drum_swap_mode() { 1.0 } else { 0.0 }),
                    DeviceKind::Acid
                    | DeviceKind::Sampler
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::Junior
                    | DeviceKind::Texzy
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy
                    | DeviceKind::Corgy => None,
                },
                RandomBoxControl::SwapReset => None,
                RandomBoxControl::Key => Some(if shared.force_key_active() { 1.0 } else { 0.0 }),
                RandomBoxControl::ForceNow => None,
            }),
        PerformanceTarget::EffectKnob { scope, index } => {
            let index = usize::from(index);
            match resolve_effect_scope(state, bus, scope)? {
                // A slot has nine knobs; an EQ has three bands. Clamp to the target's own count, not a shared one.
                ResolvedEffect::Slot(slot) => {
                    Some(slot.knob(index.min(crate::state::FX_KNOBS - 1)))
                }
                ResolvedEffect::TrackEq(shared) => Some(match index.min(2) {
                    0 => shared.eq_low.get(),
                    1 => shared.eq_mid.get(),
                    _ => shared.eq_high.get(),
                }),
                ResolvedEffect::GlobalEq(global) => Some(match index.min(2) {
                    0 => global.eq_low.get(),
                    1 => global.eq_mid.get(),
                    _ => global.eq_high.get(),
                }),
            }
        }
        PerformanceTarget::Tempo => bus
            .slots
            .first()
            .map(|shared| crate::automation::tempo_to_lane(shared.tempo_bpm.get())),
        PerformanceTarget::MasterVolume => Some(bus.global.master.get()),
        PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
        | PerformanceTarget::NoteFocus => None,
    }
}

/// Apply one MIDI event against the performance map. Returns true when the event was consumed by the performance surface
/// (a matching CC, a button Note, or a learn capture); false leaves it for note routing or drops it.
pub fn apply(state: &PerformanceState, bus: &BusState, port: &str, event: MidiEvent) -> bool {
    let set = state.maps.load();
    // Learn captures the first eligible input and consumes it rather than applying it. Capture does not require the
    // map's old port_match; it records whether the port matched so the UI's bind can keep or clear it. The selected
    // machine always captures; an unselected explicit device still follows its `PORTS`/`CHANNEL` filter.
    if state.learning() {
        let mode = state.learn_mode.load(Ordering::Relaxed);
        let eligible = match event {
            MidiEvent::ControlChange { .. } => {
                mode == LEARN_DIAL || mode == LEARN_BUTTON || mode == LEARN_SELECTOR
            }
            MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. } => {
                mode == LEARN_BUTTON || mode == LEARN_SELECTOR
            }
            MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => false,
        };
        if eligible && let Some(input) = MidiInput::from_event(event) {
            let channel = event.channel().unwrap_or(0);
            let gate = state.learn_gate.load(Ordering::Relaxed);
            let gate_ok = match gate {
                REQ_NONE => true,
                REQ_FOCUSED => true,
                number => {
                    number == state.focus_device()
                        || device_hears(state, bus, DeviceScope::Device(number), port, channel)
                }
            };
            if gate_ok {
                if state
                    .learn_claim
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    let intended = match state.learn_layer.load(Ordering::Relaxed) {
                        NO_SLOT => None,
                        layer => Some(layer),
                    };
                    let best = best_port_match_len(&set, port);
                    let matched_layer = match intended {
                        Some(layer) if layer < set.layers.len() => {
                            layer_matches_port(&set.layers[layer], port, best).then_some(layer)
                        }
                        Some(_) => None,
                        None => set
                            .layers
                            .iter()
                            .position(|layer| layer_matches_port(layer, port, best)),
                    };
                    let layer_bits = matched_layer
                        .map(|index| ((index as u64).min(0xFF)) << CAPTURE_LAYER_SHIFT)
                        .unwrap_or(0);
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
                    } | if matched_layer.is_some() {
                        CAPTURE_PORT_MATCHED
                    } else {
                        0
                    } | layer_bits;
                    let port_bytes = port.as_bytes();
                    let port_len = port_bytes.len().min(CAPTURE_PORT_CAP);
                    for (index, byte) in port_bytes[..port_len].iter().enumerate() {
                        state.capture_port[index].store(*byte, Ordering::Relaxed);
                    }
                    state
                        .capture_port_len
                        .store(port_len as u8, Ordering::Relaxed);
                    state.learn_capture.store(packed, Ordering::Release);
                }
                return true;
            }
        }
    }

    let best = best_port_match_len(&set, port);
    if !set
        .layers
        .iter()
        .any(|layer| layer_matches_port(layer, port, best))
    {
        return false;
    }

    match event {
        MidiEvent::ControlChange { channel, value, .. } => {
            let mut consumed = false;
            let mut slot = 0usize;
            for layer in &set.layers {
                let matches = layer_matches_port(layer, port, best);
                for binding in &layer.bindings {
                    let current = slot;
                    slot += 1;
                    if current >= MAX_BINDINGS {
                        break;
                    }
                    if !matches
                        || !binding.input.matches_event(event)
                        || !target_passes_gate(state, bus, port, channel, binding.target)
                    {
                        continue;
                    }
                    consumed = true;
                    mark_target_devices(state, bus, binding.target);
                    match binding.target.kind() {
                        TargetKind::Dial => apply_dial(state, bus, current, binding.target, value),
                        TargetKind::Selector => {
                            apply_selector_absolute(state, bus, current, binding.target, value)
                        }
                        TargetKind::Toggle | TargetKind::Trigger => {
                            let pressed = value >= 64;
                            let was = state.pressed[current].swap(pressed, Ordering::Relaxed);
                            if pressed && !was {
                                apply_button(state, bus, binding.target);
                            }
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
            let channel = event.channel().unwrap_or(0);
            let mut consumed = false;
            let mut slot = 0usize;
            for layer in &set.layers {
                let matches = layer_matches_port(layer, port, best);
                for binding in &layer.bindings {
                    let current = slot;
                    slot += 1;
                    if current >= MAX_BINDINGS {
                        break;
                    }
                    if !matches
                        || !binding.input.matches_event(event)
                        || !target_passes_gate(state, bus, port, channel, binding.target)
                    {
                        continue;
                    }
                    consumed = true;
                    mark_target_devices(state, bus, binding.target);
                    match binding.target.kind() {
                        TargetKind::Toggle | TargetKind::Trigger => {
                            let was = state.pressed[current].swap(pressed, Ordering::Relaxed);
                            if pressed && !was {
                                apply_button(state, bus, binding.target);
                            }
                        }
                        TargetKind::Selector => {
                            let was = state.pressed[current].swap(pressed, Ordering::Relaxed);
                            if pressed && !was {
                                apply_selector_next(state, bus, binding.target);
                            }
                        }
                        TargetKind::Dial => {}
                    }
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
        // Selector targets dispatch through `apply_selector_absolute`, never here; their arms are grouped with the
        // continuous fallback only so this match stays exhaustive without duplicating selector rules.
        PerformanceTarget::DrumFilter { .. }
        | PerformanceTarget::DrumVoice { .. }
        | PerformanceTarget::Zone { .. }
        | PerformanceTarget::Algo { .. }
        | PerformanceTarget::JuniorWave { .. }
        | PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::Lfo {
            control: LfoControl::Shape | LfoControl::Dest,
            ..
        }
        | PerformanceTarget::Knob { .. }
        | PerformanceTarget::JuniorKnob { .. }
        | PerformanceTarget::AmpEnv { .. }
        | PerformanceTarget::RePlayer { .. }
        | PerformanceTarget::Chopper { .. }
        | PerformanceTarget::Stretch { .. }
        | PerformanceTarget::RandomBox { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::DrumDial { .. }
        | PerformanceTarget::Lfo { .. }
        | PerformanceTarget::EffectKnob { .. }
        | PerformanceTarget::Tempo
        | PerformanceTarget::MasterVolume
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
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
            for_each_device(state, bus, device, |shared| {
                which.publish(shared, knob);
            });
        }
        PerformanceTarget::JuniorKnob {
            device,
            knob: which,
        } => {
            for_each_device(state, bus, device, |shared| {
                which.publish(shared, knob);
            });
        }
        PerformanceTarget::AmpEnv { device, control } => {
            for_each_device(state, bus, device, |shared| {
                shared.set_amp_env_control(control, knob);
            });
        }
        PerformanceTarget::Volume { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.volume.set(knob);
            });
        }
        PerformanceTarget::Swing { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.swing.set(knob.clamp(0.0, 1.0));
            });
        }
        PerformanceTarget::Pattern { device } => {
            let number = pattern_number(value);
            for_each_device(state, bus, device, |shared| {
                let bank = shared.pattern_index() / PATTERNS_PER_BANK;
                shared.pattern_request.store(
                    (bank * PATTERNS_PER_BANK + number) as i32,
                    Ordering::Relaxed,
                );
            });
        }
        PerformanceTarget::Pan { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.pan.set(knob * 2.0 - 1.0);
            });
        }
        PerformanceTarget::Send { device, slot } => {
            for_each_device(state, bus, device, |shared| {
                if let Some(cell) = shared.sends.get(usize::from(slot)) {
                    cell.set(knob);
                }
            });
        }
        PerformanceTarget::GlobalSend { device, slot } => {
            for_each_device(state, bus, device, |shared| {
                if let Some(cell) = shared.global_sends.get(usize::from(slot)) {
                    cell.set(knob);
                }
            });
        }
        PerformanceTarget::DrumDial { device, dial } => {
            for_each_device(state, bus, device, |shared| {
                // MIDI thread: no kit clone. Leave the captured mapped voice and value for the UI thread's edit seam.
                shared.request_drum_dial(selected_voice(shared), dial, knob);
            });
        }
        PerformanceTarget::Lfo {
            device,
            lfo,
            control,
        } => {
            let lfo = usize::from(lfo).min(LFOS - 1);
            for_each_device(state, bus, device, |shared| match control {
                LfoControl::Rate => shared.set_lfo_rate(lfo, knob),
                LfoControl::Depth => shared.set_lfo_depth(lfo, knob),
                LfoControl::Retrig => {
                    shared.set_lfo_retrigger(lfo, acid_core::lfo::retrigger_from_position(knob));
                }
                LfoControl::Shape | LfoControl::Dest | LfoControl::On => {}
            });
        }
        PerformanceTarget::RePlayer { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                RePlayerControl::Start => {
                    let duration = shared
                        .replayer_sound()
                        .map(|sound| sound.duration_seconds)
                        .filter(|duration| duration.is_finite() && *duration > 0.0)
                        .unwrap_or(0.0);
                    shared.set_replayer_start(knob.clamp(0.0, 1.0) * duration);
                }
                RePlayerControl::Repitch | RePlayerControl::Restart => {}
            });
        }
        PerformanceTarget::Chopper { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                ChopperControl::Amount => shared.set_chopper_amount(knob),
                ChopperControl::Speed | ChopperControl::RepeatRandom | ChopperControl::Stretch => {}
            });
        }
        PerformanceTarget::RandomBox { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                RandomBoxControl::Density => shared.set_random_density(knob),
                RandomBoxControl::RepeatRandom
                | RandomBoxControl::Bars
                | RandomBoxControl::Now
                | RandomBoxControl::Scale
                | RandomBoxControl::Mode
                | RandomBoxControl::Swap
                | RandomBoxControl::SwapReset
                | RandomBoxControl::Key
                | RandomBoxControl::ForceNow => {}
            });
        }
        PerformanceTarget::EffectKnob { scope, index } => {
            let index = usize::from(index);
            for_each_effect_scope(state, bus, scope, |effect| {
                // A slot has nine knobs; an EQ has three bands. Clamp to the target's own count, not a shared one.
                match effect {
                    ResolvedEffect::Slot(slot) => {
                        slot.set_knob(index.min(crate::state::FX_KNOBS - 1), knob);
                    }
                    ResolvedEffect::TrackEq(shared) => match index.min(2) {
                        0 => shared.eq_low.set(knob),
                        1 => shared.eq_mid.set(knob),
                        _ => shared.eq_high.set(knob),
                    },
                    ResolvedEffect::GlobalEq(global) => match index.min(2) {
                        0 => global.eq_low.set(knob),
                        1 => global.eq_mid.set(knob),
                        _ => global.eq_high.set(knob),
                    },
                }
            });
        }
        PerformanceTarget::Tempo => {
            if let Some(shared) = bus.slots.first() {
                shared
                    .tempo_bpm
                    .set(crate::automation::tempo_from_lane(knob));
                for slot in &bus.slots {
                    slot.tempo_written.store(true, Ordering::Relaxed);
                }
            }
        }
        PerformanceTarget::MasterVolume => bus.global.master.set(knob),
        PerformanceTarget::DrumFilter { .. }
        | PerformanceTarget::DrumVoice { .. }
        | PerformanceTarget::Zone { .. }
        | PerformanceTarget::Algo { .. }
        | PerformanceTarget::JuniorWave { .. }
        | PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
        | PerformanceTarget::Stretch { .. }
        | PerformanceTarget::NoteFocus => {}
    }
}

/// A selector's CC position: absolute selection with the same pickup rule as a dial, using the `(index + 0.5) / len`
/// zone the pattern selector already uses.
fn apply_selector_absolute(
    state: &PerformanceState,
    bus: &BusState,
    slot: usize,
    target: PerformanceTarget,
    value: u8,
) {
    let len = selector_len(state, bus, target);
    let index = selector_index(value, len);
    let written = selector_zone(index, len);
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
    apply_selector_index(state, bus, target, index);
}

/// A selector's Note press edge: move to the next entry in its catalogue.
fn apply_selector_next(state: &PerformanceState, bus: &BusState, target: PerformanceTarget) {
    if let PerformanceTarget::Lfo {
        device,
        lfo,
        control: LfoControl::Dest,
    } = target
    {
        let lfo_idx = usize::from(lfo).min(LFOS - 1);
        for_each_device(state, bus, device, |shared| {
            let next = Dest::next_on(lfo_idx, shared.lfo(lfo_idx).dest);
            shared.set_lfo_dest(lfo_idx, next);
        });
        return;
    }
    if let Some(index) = selector_next_index(state, bus, target) {
        apply_selector_index(state, bus, target, index);
    }
}

/// The next index for a selector target, or `None` for a target that is not a selector. The LFO destination's next
/// entry is resolved in `apply_selector_next` through `Dest::next_on`, because its allowed list skips `Lfo2Rate`.
fn selector_next_index(
    state: &PerformanceState,
    bus: &BusState,
    target: PerformanceTarget,
) -> Option<usize> {
    let len = selector_len(state, bus, target);
    match target {
        PerformanceTarget::DrumFilter { device } => {
            let current = resolve_device(state, bus, device)
                .map(|shared| {
                    shared.kit().voices[selected_voice(shared).index()]
                        .filter
                        .index()
                })
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::DrumVoice { device } => {
            let current = resolve_device(state, bus, device)
                .map(|shared| shared.drum_voice().index())
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::Zone { device } => {
            let current = resolve_device(state, bus, device)
                .map(|shared| usize::from(shared.zone()).min(zone_count(shared) - 1))
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::Algo { device } => {
            let current = resolve_device(state, bus, device)
                .map(|shared| algo_value(shared).min(algo_count(shared.kind) - 1))
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::JuniorWave { device } => {
            let current = resolve_device(state, bus, device)
                .map(|shared| wave(shared).index())
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::Lfo {
            device,
            lfo,
            control: LfoControl::Shape,
        } => {
            let lfo_idx = usize::from(lfo).min(LFOS - 1);
            let current = resolve_device(state, bus, device)
                .map(|shared| shared.lfo(lfo_idx).shape.index())
                .unwrap_or(0);
            Some((current + 1) % len)
        }
        PerformanceTarget::Chopper { device, control } => match control {
            ChopperControl::Speed => {
                let current = resolve_device(state, bus, device)
                    .map(|shared| usize::from(shared.chopper_speed()).min(len - 1))
                    .unwrap_or(0);
                Some((current + 1) % len)
            }
            ChopperControl::RepeatRandom | ChopperControl::Amount | ChopperControl::Stretch => None,
        },
        PerformanceTarget::RandomBox { device, control } => match control {
            RandomBoxControl::Bars => {
                let current = resolve_device(state, bus, device)
                    .map(|shared| {
                        shared
                            .repeat_random_bars()
                            .saturating_sub(MIN_BARS)
                            .min(BARS_COUNT - 1)
                    })
                    .unwrap_or(0);
                Some((current + 1) % len)
            }
            RandomBoxControl::Scale => {
                let current = resolve_device(state, bus, device)
                    .map(|shared| shared.random_scale().index())
                    .unwrap_or(0);
                Some((current + 1) % len)
            }
            RandomBoxControl::RepeatRandom
            | RandomBoxControl::Now
            | RandomBoxControl::Density
            | RandomBoxControl::Mode
            | RandomBoxControl::Swap
            | RandomBoxControl::SwapReset
            | RandomBoxControl::Key
            | RandomBoxControl::ForceNow => None,
        },
        PerformanceTarget::Lfo {
            control: LfoControl::Dest,
            ..
        }
        | PerformanceTarget::RePlayer { .. }
        | PerformanceTarget::Stretch { .. }
        | PerformanceTarget::Knob { .. }
        | PerformanceTarget::JuniorKnob { .. }
        | PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::AmpEnv { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pattern { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumDial { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::Lfo {
            control: LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig | LfoControl::On,
            ..
        }
        | PerformanceTarget::EffectKnob { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::Tempo
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::MasterVolume
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
        | PerformanceTarget::NoteFocus => None,
    }
}

fn apply_selector_index(
    state: &PerformanceState,
    bus: &BusState,
    target: PerformanceTarget,
    index: usize,
) {
    match target {
        PerformanceTarget::DrumFilter { device } => {
            let kind = FilterKind::ALL[index.min(FilterKind::ALL.len() - 1)];
            for_each_device(state, bus, device, |shared| {
                shared.request_drum_filter(selected_voice(shared), kind);
            });
        }
        PerformanceTarget::DrumVoice { device } => {
            let drum = Drum::ALL[index.min(Drum::ALL.len() - 1)];
            for_each_device(state, bus, device, |shared| {
                shared.set_drum_voice(drum);
            });
        }
        PerformanceTarget::Zone { device } => {
            for_each_device(state, bus, device, |shared| {
                let count = zone_count(shared);
                shared.set_zone(index.min(count - 1) as u8);
            });
        }
        PerformanceTarget::Algo { device } => {
            for_each_device(state, bus, device, |shared| {
                set_algo_value(shared, index);
            });
        }
        PerformanceTarget::JuniorWave { device } => {
            let wave = Wave::from_index(index.min(Wave::ALL.len() - 1));
            for_each_device(state, bus, device, |shared| {
                set_wave(shared, wave);
            });
        }
        PerformanceTarget::Lfo {
            device,
            lfo,
            control,
        } => {
            let lfo_idx = usize::from(lfo).min(LFOS - 1);
            for_each_device(state, bus, device, |shared| match control {
                LfoControl::Shape => {
                    let shape = Shape::from_index(index.min(Shape::ALL.len() - 1));
                    shared.set_lfo_shape(lfo_idx, shape);
                }
                LfoControl::Dest => {
                    let dest = dest_at_on(lfo_idx, index);
                    shared.set_lfo_dest(lfo_idx, dest);
                }
                LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig | LfoControl::On => {}
            });
        }
        PerformanceTarget::Chopper { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                ChopperControl::Speed => {
                    ChopperControl::Speed.publish(shared, speed_position(index));
                }
                ChopperControl::RepeatRandom | ChopperControl::Amount | ChopperControl::Stretch => {
                }
            });
        }
        PerformanceTarget::RandomBox { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                RandomBoxControl::Bars => {
                    shared.set_repeat_random_bars(index.min(BARS_COUNT - 1) + MIN_BARS)
                }
                RandomBoxControl::Scale => {
                    shared.set_random_scale(Scale::ALL[index.min(Scale::ALL.len() - 1)])
                }
                RandomBoxControl::RepeatRandom
                | RandomBoxControl::Now
                | RandomBoxControl::Density
                | RandomBoxControl::Mode
                | RandomBoxControl::Swap
                | RandomBoxControl::SwapReset
                | RandomBoxControl::Key
                | RandomBoxControl::ForceNow => {}
            });
        }
        PerformanceTarget::Knob { .. }
        | PerformanceTarget::JuniorKnob { .. }
        | PerformanceTarget::JuniorChorus { .. }
        | PerformanceTarget::AmpEnv { .. }
        | PerformanceTarget::RePlayer { .. }
        | PerformanceTarget::Stretch { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pattern { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::SendPre { .. }
        | PerformanceTarget::Mute { .. }
        | PerformanceTarget::Solo { .. }
        | PerformanceTarget::KeyboardLock { .. }
        | PerformanceTarget::AutomationLock { .. }
        | PerformanceTarget::DrumDial { .. }
        | PerformanceTarget::DrumHit { .. }
        | PerformanceTarget::DrumVoiceMute { .. }
        | PerformanceTarget::EffectKnob { .. }
        | PerformanceTarget::EffectSwitch { .. }
        | PerformanceTarget::EffectOn { .. }
        | PerformanceTarget::Tempo
        | PerformanceTarget::TempoDown
        | PerformanceTarget::TempoUp
        | PerformanceTarget::MasterVolume
        | PerformanceTarget::FocusDevice(_)
        | PerformanceTarget::FocusNext
        | PerformanceTarget::FocusPrev
        | PerformanceTarget::FocusEffect(_)
        | PerformanceTarget::EffectNext
        | PerformanceTarget::EffectPrev
        | PerformanceTarget::PatternNext { .. }
        | PerformanceTarget::PatternPrev { .. }
        | PerformanceTarget::PatternSlot { .. }
        | PerformanceTarget::Play
        | PerformanceTarget::Pause
        | PerformanceTarget::Stop
        | PerformanceTarget::Panic
        | PerformanceTarget::Reverse { .. }
        | PerformanceTarget::TransposeUp { .. }
        | PerformanceTarget::TransposeDown { .. }
        | PerformanceTarget::OctaveUp { .. }
        | PerformanceTarget::OctaveDown { .. }
        | PerformanceTarget::StepMode
        | PerformanceTarget::RollFace
        | PerformanceTarget::MixFace
        | PerformanceTarget::Record
        | PerformanceTarget::ArmNote { .. }
        | PerformanceTarget::ArmAuto { .. }
        | PerformanceTarget::BarBack
        | PerformanceTarget::BarForward
        | PerformanceTarget::NoteFocus => {}
    }
}

fn apply_button(state: &PerformanceState, bus: &BusState, target: PerformanceTarget) {
    match target {
        PerformanceTarget::SendPre { device } => {
            for_each_device(state, bus, device, |shared| {
                let now = shared.sends_pre.load(Ordering::Relaxed);
                shared.sends_pre.store(!now, Ordering::Relaxed);
            });
        }
        PerformanceTarget::Solo { device } => {
            let number = match device {
                DeviceScope::Focused => state.automation_device(),
                DeviceScope::Device(number) => number,
            };
            if !bus.numbers.contains(&number) {
                return;
            }
            let current: Vec<usize> = bus
                .slots
                .iter()
                .zip(&bus.numbers)
                .filter(|(slot, _)| slot.is_soloed())
                .map(|(_, number)| *number)
                .collect();
            let next = chain_after_click(&current, number, false);
            let active = !next.is_empty();
            for (slot, slot_number) in bus.slots.iter().zip(&bus.numbers) {
                slot.set_solo(active, next.contains(slot_number));
            }
        }
        PerformanceTarget::Mute { device } => {
            let number = match device {
                DeviceScope::Focused => state.automation_device(),
                DeviceScope::Device(number) => number,
            };
            if !bus.numbers.contains(&number) {
                return;
            }
            let current: Vec<usize> = bus
                .slots
                .iter()
                .zip(&bus.numbers)
                .filter(|(slot, _)| slot.is_muted())
                .map(|(_, number)| *number)
                .collect();
            // MIDI has no Shift, so a MUTE press is always the normal mute click: it toggles only the pressed
            // device and leaves every other muted device as it was.
            let next = mute_after_click(&current, number, false);
            for (slot, slot_number) in bus.slots.iter().zip(&bus.numbers) {
                slot.set_mute(next.contains(slot_number));
            }
        }
        // A lock target's own `Focused` scope is the selected device, not the automation lock's: toggling a lock must
        // never look at the lock it is about to change.
        PerformanceTarget::KeyboardLock { device } => {
            let number = match device {
                DeviceScope::Focused => state.focus_device(),
                DeviceScope::Device(number) => number,
            };
            if !bus.numbers.contains(&number) {
                return;
            }
            let current = state.keyboard_locks();
            let next = chain_after_click(&current, number, false);
            state.set_keyboard_locks(next);
        }
        PerformanceTarget::AutomationLock { device } => {
            let number = match device {
                DeviceScope::Focused => state.focus_device(),
                DeviceScope::Device(number) => number,
            };
            if !bus.numbers.contains(&number) {
                return;
            }
            let current = state.automation_locks();
            let next = chain_after_click(&current, number, false);
            state.set_automation_locks(next);
        }
        PerformanceTarget::DrumHit { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.request_audition(shared.drum_voice());
            });
        }
        PerformanceTarget::DrumVoiceMute { device } => {
            for_each_device(state, bus, device, |shared| {
                let bit = u32::from(selected_voice(shared).bit());
                let now = shared.drum_mute.load(Ordering::Relaxed);
                shared.drum_mute.store(now ^ bit, Ordering::Relaxed);
            });
        }
        PerformanceTarget::EffectSwitch { scope, index } => {
            let index = usize::from(index).min(1);
            for_each_effect_scope(state, bus, scope, |effect| {
                if let ResolvedEffect::Slot(slot) = effect {
                    let now = slot.switch(index);
                    slot.set_switch(index, !now);
                }
            });
        }
        PerformanceTarget::EffectOn { scope } => {
            for_each_effect_scope(state, bus, scope, |effect| match effect {
                ResolvedEffect::Slot(slot) => {
                    let now = slot.is_on();
                    slot.set_on(!now);
                }
                ResolvedEffect::TrackEq(shared) => {
                    let now = shared.eq_on.load(Ordering::Relaxed);
                    shared.eq_on.store(!now, Ordering::Relaxed);
                }
                ResolvedEffect::GlobalEq(global) => {
                    let now = global.eq_on.load(Ordering::Relaxed);
                    global.eq_on.store(!now, Ordering::Relaxed);
                }
            });
        }
        PerformanceTarget::RePlayer { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                RePlayerControl::Repitch => {
                    let on = shared.replayer_repitch();
                    shared.set_replayer_repitch(!on);
                }
                RePlayerControl::Restart => {
                    let on = shared.replayer_restart();
                    shared.set_replayer_restart(!on);
                }
                RePlayerControl::Start => {}
            });
        }
        PerformanceTarget::Chopper { device, control } => {
            for_each_device(state, bus, device, |shared| match control {
                ChopperControl::RepeatRandom => {
                    let on = shared.repeat_random();
                    shared.set_repeat_random(!on);
                }
                ChopperControl::Stretch => {
                    let on = shared.chopper_stretch();
                    shared.set_chopper_stretch(!on);
                }
                ChopperControl::Speed | ChopperControl::Amount => {}
            });
        }
        PerformanceTarget::Stretch { device } => {
            for_each_device(state, bus, device, |shared| {
                let on = crate::sample_stretch_control::read(shared);
                crate::sample_stretch_control::publish(shared, !on);
            });
        }
        PerformanceTarget::RandomBox { device, control } => match control {
            RandomBoxControl::RepeatRandom => {
                for_each_device(state, bus, device, |shared| {
                    let on = shared.repeat_random();
                    shared.set_repeat_random(!on);
                });
            }
            RandomBoxControl::Mode => {
                for_each_device(state, bus, device, |shared| {
                    shared.set_random_mode(shared.random_mode().other());
                });
            }
            RandomBoxControl::Now => {
                PerformanceState::request_scope(&state.randomise_request, device);
            }
            RandomBoxControl::Key => {
                for_each_device(state, bus, device, |shared| {
                    if shared.kind.has_song_key() && shared.song_key().is_some() {
                        shared.set_force_key(!shared.force_key());
                    }
                });
            }
            RandomBoxControl::ForceNow => {
                PerformanceState::request_scope(&state.force_now_request, device);
            }
            RandomBoxControl::Swap => {
                for_each_device(state, bus, device, |shared| match shared.kind {
                    DeviceKind::Drums => shared.set_drum_swap_mode(!shared.drum_swap_mode()),
                    DeviceKind::Acid
                    | DeviceKind::Sampler
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::Junior
                    | DeviceKind::Texzy
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy
                    | DeviceKind::Corgy => {}
                });
            }
            RandomBoxControl::SwapReset => {
                for_each_device(state, bus, device, |shared| match shared.kind {
                    DeviceKind::Drums => shared.reset_drum_swap(),
                    DeviceKind::Acid
                    | DeviceKind::Sampler
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::Junior
                    | DeviceKind::Texzy
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy
                    | DeviceKind::Corgy => {}
                });
            }
            RandomBoxControl::Bars | RandomBoxControl::Density | RandomBoxControl::Scale => {}
        },
        PerformanceTarget::Lfo {
            device,
            lfo,
            control,
        } => {
            let lfo = usize::from(lfo).min(LFOS - 1);
            for_each_device(state, bus, device, |shared| match control {
                LfoControl::On => {
                    let on = shared.lfo_on(lfo);
                    shared.set_lfo_on(lfo, !on);
                }
                LfoControl::Shape
                | LfoControl::Dest
                | LfoControl::Rate
                | LfoControl::Depth
                | LfoControl::Retrig => {}
            });
        }
        PerformanceTarget::NoteFocus => {
            // MIDI thread: update the live atomic only, never clone the map. The UI thread publishes it to the map and save.
            let now = state.note_focus();
            state.note_focus.store(!now, Ordering::Relaxed);
        }
        PerformanceTarget::JuniorChorus { device } => {
            for_each_device(state, bus, device, |shared| {
                set_chorus(shared, chorus(shared).next());
            });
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
        PerformanceTarget::PatternNext { device } => {
            PerformanceState::request_scope(&state.pattern_next_request, device)
        }
        PerformanceTarget::PatternPrev { device } => {
            PerformanceState::request_scope(&state.pattern_prev_request, device)
        }
        PerformanceTarget::PatternSlot { device, slot } => state.request_pattern_slot(device, slot),
        PerformanceTarget::Play => state.request(REQ_PLAY),
        PerformanceTarget::Pause => state.request(REQ_PAUSE),
        PerformanceTarget::Stop => state.request(REQ_STOP),
        PerformanceTarget::Panic => state.request(REQ_PANIC),
        PerformanceTarget::TempoDown => state.request(REQ_TEMPO_DOWN),
        PerformanceTarget::TempoUp => state.request(REQ_TEMPO_UP),
        PerformanceTarget::Reverse { device } => {
            PerformanceState::request_scope(&state.reverse_request, device)
        }
        PerformanceTarget::TransposeUp { device } => {
            PerformanceState::request_scope(&state.transpose_up_request, device)
        }
        PerformanceTarget::TransposeDown { device } => {
            PerformanceState::request_scope(&state.transpose_down_request, device)
        }
        PerformanceTarget::OctaveUp { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.add_octave_delta(1);
            });
        }
        PerformanceTarget::OctaveDown { device } => {
            for_each_device(state, bus, device, |shared| {
                shared.add_octave_delta(-1);
            });
        }
        PerformanceTarget::StepMode => state.request(REQ_STEP_MODE),
        PerformanceTarget::RollFace => state.request(REQ_ROLL),
        PerformanceTarget::MixFace => state.request(REQ_MIX),
        PerformanceTarget::Record => state.request(REQ_RECORD),
        PerformanceTarget::BarBack => state.request(REQ_BAR_BACK),
        PerformanceTarget::BarForward => state.request(REQ_BAR_FORWARD),
        PerformanceTarget::ArmNote { device } => {
            PerformanceState::request_scope(&state.arm_note_request, device)
        }
        PerformanceTarget::ArmAuto { device } => {
            PerformanceState::request_scope(&state.arm_auto_request, device)
        }
        // Dials and selectors are not buttons; a press edge on one takes its own path in `apply`.
        PerformanceTarget::Knob { .. }
        | PerformanceTarget::JuniorKnob { .. }
        | PerformanceTarget::JuniorWave { .. }
        | PerformanceTarget::Volume { .. }
        | PerformanceTarget::Swing { .. }
        | PerformanceTarget::Pattern { .. }
        | PerformanceTarget::Pan { .. }
        | PerformanceTarget::Send { .. }
        | PerformanceTarget::GlobalSend { .. }
        | PerformanceTarget::DrumDial { .. }
        | PerformanceTarget::DrumFilter { .. }
        | PerformanceTarget::DrumVoice { .. }
        | PerformanceTarget::Zone { .. }
        | PerformanceTarget::Algo { .. }
        | PerformanceTarget::AmpEnv { .. }
        | PerformanceTarget::EffectKnob { .. }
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
        for knob in JuniorKnob::ALL {
            targets.push(PerformanceTarget::JuniorKnob {
                device: DeviceScope::Focused,
                knob,
            });
        }
        targets.extend([
            PerformanceTarget::JuniorWave {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::JuniorChorus {
                device: DeviceScope::Focused,
            },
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
            PerformanceTarget::Solo {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Solo {
                device: DeviceScope::Device(2),
            },
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Device(2),
            },
            PerformanceTarget::AutomationLock {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::AutomationLock {
                device: DeviceScope::Device(2),
            },
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 0,
            },
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 1,
            },
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 2,
            },
            PerformanceTarget::EffectSwitch {
                scope: EffectScope::Focused,
                index: 0,
            },
            PerformanceTarget::EffectSwitch {
                scope: EffectScope::Focused,
                index: 1,
            },
            PerformanceTarget::EffectOn {
                scope: EffectScope::Focused,
            },
            PerformanceTarget::Tempo,
            PerformanceTarget::MasterVolume,
        ]);
        for dial in Knob::ALL.map(Dial::for_knob) {
            targets.push(PerformanceTarget::DrumDial {
                device: DeviceScope::Focused,
                dial,
            });
        }
        targets.extend([
            PerformanceTarget::DrumFilter {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::DrumHit {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::DrumVoice {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::DrumVoiceMute {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Zone {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Algo {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::EffectKnob {
                scope: EffectScope::TrackFx {
                    device: DeviceScope::Device(1),
                    slot: 1,
                },
                index: 1,
            },
            PerformanceTarget::EffectSwitch {
                scope: EffectScope::GlobalFx { slot: 1 },
                index: 0,
            },
            PerformanceTarget::EffectOn {
                scope: EffectScope::TrackEq {
                    device: DeviceScope::Device(1),
                },
            },
            PerformanceTarget::EffectOn {
                scope: EffectScope::GlobalEq,
            },
        ]);
        for control in AmpEnvControl::ALL {
            targets.push(PerformanceTarget::AmpEnv {
                device: DeviceScope::Focused,
                control,
            });
        }
        for lfo in 0..LFOS as u8 {
            for control in LfoControl::ALL {
                targets.push(PerformanceTarget::Lfo {
                    device: DeviceScope::Focused,
                    lfo,
                    control,
                });
            }
        }
        for control in RePlayerControl::ALL {
            targets.push(PerformanceTarget::RePlayer {
                device: DeviceScope::Focused,
                control,
            });
        }
        for control in ChopperControl::ALL {
            targets.push(PerformanceTarget::Chopper {
                device: DeviceScope::Focused,
                control,
            });
        }
        targets.extend([
            PerformanceTarget::Stretch {
                device: DeviceScope::Focused,
            },
            PerformanceTarget::Stretch {
                device: DeviceScope::Device(2),
            },
        ]);
        for control in RandomBoxControl::ALL {
            targets.push(PerformanceTarget::RandomBox {
                device: DeviceScope::Focused,
                control,
            });
        }
        for target in &targets {
            let label = target.label();
            if matches!(
                target,
                PerformanceTarget::DrumFilter { .. }
                    | PerformanceTarget::DrumVoice { .. }
                    | PerformanceTarget::Zone { .. }
                    | PerformanceTarget::Algo { .. }
                    | PerformanceTarget::JuniorWave { .. }
                    | PerformanceTarget::Lfo {
                        control: LfoControl::Shape | LfoControl::Dest,
                        ..
                    }
                    | PerformanceTarget::Chopper {
                        control: ChopperControl::Speed,
                        ..
                    }
                    | PerformanceTarget::RandomBox {
                        control: RandomBoxControl::Bars | RandomBoxControl::Scale,
                        ..
                    }
            ) {
                assert!(
                    matches!(target.kind(), TargetKind::Selector),
                    "{label} should be a Selector"
                );
            }
        }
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
    fn record_arm_and_bar_targets_carry_their_kind_section_and_scope() {
        let cases = [
            (
                PerformanceTarget::Record,
                "RECORD",
                TargetKind::Trigger,
                None,
            ),
            (
                PerformanceTarget::BarBack,
                "BAR BACK",
                TargetKind::Trigger,
                None,
            ),
            (
                PerformanceTarget::BarForward,
                "BAR FORWARD",
                TargetKind::Trigger,
                None,
            ),
            (
                PerformanceTarget::ArmNote {
                    device: DeviceScope::Focused,
                },
                "ARM NOTE",
                TargetKind::Toggle,
                Some(DeviceScope::Focused),
            ),
            (
                PerformanceTarget::ArmAuto {
                    device: DeviceScope::Focused,
                },
                "ARM AUTO",
                TargetKind::Toggle,
                Some(DeviceScope::Focused),
            ),
        ];
        for (target, label, kind, scope) in cases {
            assert_eq!(target.label(), label);
            assert_eq!(target.section(), MappingSection::Transport);
            assert_eq!(target.kind(), kind);
            assert_eq!(target.device_scope(EffectFocus::TrackFx0), scope);
            assert!(!target.takes_pickup());
        }
        assert_eq!(
            PerformanceTarget::ArmNote {
                device: DeviceScope::Device(2)
            }
            .device_scope(EffectFocus::TrackFx0),
            Some(DeviceScope::Device(2)),
            "an explicit arm target keeps its device"
        );
        let actions = PerformanceTarget::action_targets();
        for target in cases.map(|case| case.0) {
            assert!(
                actions.contains(&target),
                "{target:?} is listed in the PERFORMANCE card and target picker"
            );
        }
    }
    #[test]
    fn stretch_target_is_a_device_toggle_with_no_pickup_and_unit_selector() {
        let focused = PerformanceTarget::Stretch {
            device: DeviceScope::Focused,
        };
        assert_eq!(
            focused.label(),
            crate::sample_stretch_control::target_label()
        );
        assert_eq!(focused.label(), "STRETCH MODE");
        assert_eq!(
            PerformanceTarget::Stretch {
                device: DeviceScope::Device(2),
            }
            .label(),
            "DEV 2 STRETCH MODE"
        );
        assert_eq!(focused.mapping_label(|_| None), "FOCUSED STRETCH MODE");
        assert_eq!(focused.section(), MappingSection::Device);
        assert_eq!(focused.kind(), TargetKind::Toggle);
        assert!(!focused.takes_pickup());
        assert_eq!(
            focused.device_scope(EffectFocus::TrackFx0),
            Some(DeviceScope::Focused)
        );
        let state = PerformanceState::new();
        let bus = bus_with(2);
        assert_eq!(selector_len(&state, &bus, focused), 1);
        state.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 1,
                },
                target: focused,
                source: None,
            }],
        });
        let shared = &bus.slots[0];
        assert!(!shared.stretch());
        assert!(apply(&state, &bus, "any", cc(0, 1, 127)));
        assert!(shared.stretch(), "STRETCH toggles on the press edge");
        assert!(apply(&state, &bus, "any", cc(0, 1, 0)));
        assert!(shared.stretch(), "releasing does not toggle back");
        assert!(apply(&state, &bus, "any", cc(0, 1, 127)));
        assert!(!shared.stretch());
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
                source: None,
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
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: Some(1),
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[1]),
                    },
                    source: None,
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
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 7,
                    },
                    target: PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[1]),
                    },
                    source: None,
                },
            ],
        });
        assert!(apply(&legacy, &bus, "p", cc(0, 7, 0)));
        assert!(apply(&legacy, &bus, "p", cc(0, 7, 127)));
        assert!((bus.slots[0].volume.get() - 1.0).abs() < 1e-3);
        assert!((bus.slots[1].volume.get() - 1.0).abs() < 1e-3);
    }

    fn activity(bus: &BusState) -> Vec<u64> {
        bus.slots.iter().map(|slot| slot.midi_activity()).collect()
    }

    fn bind_cc(input: u8, target: PerformanceTarget) -> Binding {
        Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: input,
            },
            target,
            source: None,
        }
    }

    #[test]
    fn a_matched_cc_marks_only_the_device_its_target_scope_names() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![bind_cc(
                7,
                PerformanceTarget::Volume {
                    device: DeviceScope::Device(bus.numbers[1]),
                },
            )],
        });

        // The first value is only pickup: the target ignores it, but the binding still matched and marked its device.
        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert_eq!(activity(&bus), vec![0, 1]);
        assert!(apply(&perf, &bus, "p", cc(0, 7, 127)));
        assert_eq!(activity(&bus), vec![0, 2]);
    }

    #[test]
    fn a_focused_cc_marks_the_selected_device_or_every_automation_locked_device() {
        let bus = bus_with(3);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![bind_cc(
                7,
                PerformanceTarget::Volume {
                    device: DeviceScope::Focused,
                },
            )],
        });

        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert_eq!(activity(&bus), vec![1, 0, 0]);

        perf.set_automation_locks(vec![bus.numbers[1], bus.numbers[2]]);
        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert_eq!(activity(&bus), vec![1, 1, 1]);
    }

    #[test]
    fn an_explicit_device_cc_marks_only_while_it_is_in_the_automation_chain() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                bind_cc(
                    7,
                    PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[0]),
                    },
                ),
                bind_cc(
                    8,
                    PerformanceTarget::Volume {
                        device: DeviceScope::Device(bus.numbers[1]),
                    },
                ),
                bind_cc(9, PerformanceTarget::Tempo),
            ],
        });

        // No chain: every explicit binding marks its own device.
        assert!(apply(&perf, &bus, "p", cc(0, 7, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 7, 127)));
        assert!(apply(&perf, &bus, "p", cc(0, 8, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 8, 127)));
        assert_eq!(activity(&bus), vec![2, 2]);

        // With a chain set, an explicit binding outside the chain stays dark but still moves its own device.
        perf.set_automation_locks(vec![bus.numbers[1]]);
        assert!(apply(&perf, &bus, "p", cc(0, 7, 64)));
        assert_eq!(
            activity(&bus),
            vec![2, 2],
            "an explicit out-of-chain device marks nobody"
        );
        assert!(
            (bus.slots[0].volume.get() - cc_value(64)).abs() < 1e-3,
            "the out-of-chain explicit binding still drives its own device"
        );

        // An explicit binding inside the chain marks its own device only.
        assert!(apply(&perf, &bus, "p", cc(0, 8, 127)));
        assert_eq!(
            activity(&bus),
            vec![2, 3],
            "an explicit in-chain device marks itself only"
        );

        // A rack/global target carries no device scope and marks nobody even with a chain set.
        assert!(apply(&perf, &bus, "p", cc(0, 9, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 9, 127)));
        assert_eq!(activity(&bus), vec![2, 3]);
    }

    #[test]
    fn track_effect_scopes_mark_their_device_while_rack_targets_mark_nobody() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                bind_cc(
                    10,
                    PerformanceTarget::EffectKnob {
                        scope: EffectScope::TrackFx {
                            device: DeviceScope::Device(bus.numbers[1]),
                            slot: 0,
                        },
                        index: 0,
                    },
                ),
                bind_cc(
                    11,
                    PerformanceTarget::EffectKnob {
                        scope: EffectScope::GlobalFx { slot: 0 },
                        index: 0,
                    },
                ),
                bind_cc(12, PerformanceTarget::Tempo),
                bind_cc(13, PerformanceTarget::MasterVolume),
                bind_cc(
                    14,
                    PerformanceTarget::EffectKnob {
                        scope: EffectScope::Focused,
                        index: 0,
                    },
                ),
                bind_cc(
                    15,
                    PerformanceTarget::EffectOn {
                        scope: EffectScope::TrackEq {
                            device: DeviceScope::Device(bus.numbers[1]),
                        },
                    },
                ),
                bind_cc(
                    16,
                    PerformanceTarget::EffectOn {
                        scope: EffectScope::GlobalEq,
                    },
                ),
            ],
        });

        assert!(apply(&perf, &bus, "p", cc(0, 10, 0)));
        assert_eq!(
            activity(&bus),
            vec![0, 1],
            "a track effect targets its device"
        );
        assert!(apply(&perf, &bus, "p", cc(0, 11, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 12, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 13, 0)));
        assert_eq!(activity(&bus), vec![0, 1], "rack targets mark nobody");

        // A focused effect target counts as a device target only while the focus is a track effect/EQ.
        perf.set_effect_focus(EffectFocus::TrackEq);
        assert!(apply(&perf, &bus, "p", cc(0, 14, 0)));
        assert_eq!(activity(&bus), vec![1, 1]);
        perf.set_effect_focus(EffectFocus::GlobalFx0);
        assert!(apply(&perf, &bus, "p", cc(0, 14, 0)));
        assert_eq!(activity(&bus), vec![1, 1], "a global focus marks nobody");

        // An explicit track EQ targets its device; the rack's EQ marks nobody.
        assert!(apply(&perf, &bus, "p", cc(0, 15, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 16, 0)));
        assert_eq!(
            activity(&bus),
            vec![1, 2],
            "a track EQ marks its device while the global EQ marks nobody"
        );
    }

    #[test]
    fn a_binding_rejected_by_the_route_gate_marks_nobody() {
        let mut bus = bus_with(2);
        bus.routes[1].channel = crate::midi::route::Channel::One(4);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![bind_cc(
                7,
                PerformanceTarget::Volume {
                    device: DeviceScope::Device(bus.numbers[1]),
                },
            )],
        });

        assert!(!apply(&perf, &bus, "p", cc(0, 7, 127)));
        assert_eq!(
            activity(&bus),
            vec![0, 0],
            "a matched binding its device's route filter rejects marks nobody"
        );
    }

    #[test]
    fn an_unmapped_cc_and_the_clock_mark_nobody() {
        let bus = bus_with(2);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![bind_cc(
                7,
                PerformanceTarget::Volume {
                    device: DeviceScope::Focused,
                },
            )],
        });

        assert!(!apply(&perf, &bus, "p", cc(0, 20, 127)));
        assert!(!apply(&perf, &bus, "p", MidiEvent::Clock));
        assert!(!apply(&perf, &bus, "p", MidiEvent::Start));
        assert!(!apply(&perf, &bus, "p", MidiEvent::Stop));
        assert!(!apply(&perf, &bus, "p", MidiEvent::Continue));
        assert_eq!(activity(&bus), vec![0, 0]);
    }

    #[test]
    fn a_button_bound_note_marks_its_scoped_device() {
        let bus = bus_with(3);
        let perf = PerformanceState::new();
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Note {
                    channel: None,
                    note: 36,
                },
                target: PerformanceTarget::Mute {
                    device: DeviceScope::Device(bus.numbers[1]),
                },
                source: None,
            }],
        });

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
        assert_eq!(activity(&bus), vec![0, 1, 0]);
        assert!(apply(
            &perf,
            &bus,
            "p",
            MidiEvent::NoteOff {
                channel: 0,
                note: 36
            }
        ));
        assert_eq!(activity(&bus), vec![0, 2, 0]);
        assert!(bus.slots.iter().all(|slot| slot.notes.is_empty()));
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
                source: None,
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
        let bind = |input: MidiInput, target: PerformanceTarget| Binding {
            input,
            target,
            source: None,
        };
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
    fn junior_dials_wave_and_chorus_write_the_focused_patch() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        let bind = |cc: u8, target: PerformanceTarget| Binding {
            input: MidiInput::Cc { channel: None, cc },
            target,
            source: None,
        };
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                bind(
                    10,
                    PerformanceTarget::JuniorKnob {
                        device: DeviceScope::Focused,
                        knob: JuniorKnob::Cutoff,
                    },
                ),
                bind(
                    11,
                    PerformanceTarget::JuniorWave {
                        device: DeviceScope::Focused,
                    },
                ),
                bind(
                    12,
                    PerformanceTarget::JuniorChorus {
                        device: DeviceScope::Focused,
                    },
                ),
            ],
        });
        // A dial and a selector take pickup; a sweep reaches the far end.
        apply(&perf, &bus, "p", cc(0, 10, 0));
        assert!(apply(&perf, &bus, "p", cc(0, 10, 127)));
        assert!(
            (JuniorKnob::Cutoff.read(&bus.slots[0]) - 1.0).abs() < 1e-3,
            "the cutoff dial wrote its patch field"
        );
        assert_eq!(wave(&bus.slots[0]), Wave::Saw);
        apply(&perf, &bus, "p", cc(0, 11, 0));
        assert!(apply(&perf, &bus, "p", cc(0, 11, 127)));
        assert_eq!(wave(&bus.slots[0]), Wave::Pulse);
        // The chorus toggle fires on the press edge and cycles through the three states.
        assert_eq!(chorus(&bus.slots[0]), acid_core::junior::Chorus::Off);
        for expected in [
            acid_core::junior::Chorus::One,
            acid_core::junior::Chorus::Two,
            acid_core::junior::Chorus::Off,
        ] {
            assert!(apply(&perf, &bus, "p", cc(0, 12, 127)));
            assert_eq!(chorus(&bus.slots[0]), expected);
            assert!(apply(&perf, &bus, "p", cc(0, 12, 0)));
            assert_eq!(chorus(&bus.slots[0]), expected, "release does not fire");
        }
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
                target: PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 0,
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 11,
                },
                target: PerformanceTarget::EffectSwitch {
                    scope: EffectScope::Focused,
                    index: 0,
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 12,
                },
                target: PerformanceTarget::EffectOn {
                    scope: EffectScope::Focused,
                },
                source: None,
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
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 10,
                    },
                    target: PerformanceTarget::EffectKnob {
                        scope: EffectScope::Focused,
                        index: 1,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 11,
                    },
                    target: PerformanceTarget::EffectSwitch {
                        scope: EffectScope::Focused,
                        index: 0,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 12,
                    },
                    target: PerformanceTarget::EffectOn {
                        scope: EffectScope::Focused,
                    },
                    source: None,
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
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 21,
                    },
                    target: PerformanceTarget::Mute {
                        device: DeviceScope::Focused,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Note {
                        channel: None,
                        note: 36,
                    },
                    target: PerformanceTarget::Play,
                    source: None,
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
    fn record_arm_and_bar_targets_raise_their_one_shot_requests() {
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
                    target: PerformanceTarget::Record,
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 21,
                    },
                    target: PerformanceTarget::BarBack,
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 22,
                    },
                    target: PerformanceTarget::BarForward,
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 23,
                    },
                    target: PerformanceTarget::ArmNote {
                        device: DeviceScope::Focused,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 24,
                    },
                    target: PerformanceTarget::ArmAuto {
                        device: DeviceScope::Device(1),
                    },
                    source: None,
                },
            ],
        });
        assert!(apply(&perf, &bus, "p", cc(0, 20, 127)));
        let requests = perf.take_requests();
        assert!(requests.record);
        assert!(!requests.bar_back && !requests.bar_forward);
        assert_eq!((requests.arm_note, requests.arm_auto), (None, None));

        assert!(apply(&perf, &bus, "p", cc(0, 21, 127)));
        assert!(perf.take_requests().bar_back);
        assert!(apply(&perf, &bus, "p", cc(0, 22, 127)));
        assert!(perf.take_requests().bar_forward);

        assert!(apply(&perf, &bus, "p", cc(0, 23, 127)));
        assert_eq!(perf.take_requests().arm_note, Some(DeviceScope::Focused));
        assert!(apply(&perf, &bus, "p", cc(0, 24, 127)));
        assert_eq!(perf.take_requests().arm_auto, Some(DeviceScope::Device(1)));
        assert_eq!(
            perf.take_requests(),
            Requests::default(),
            "the drain clears every new request cell"
        );
        // Releases do not re-fire the one-shot triggers.
        assert!(apply(&perf, &bus, "p", cc(0, 20, 0)));
        assert!(!perf.take_requests().record);
    }

    #[test]
    fn random_box_now_raises_a_scope_request_and_toggles_flip_the_device() {
        let bus = bus_with(1);
        let perf = PerformanceState::new();
        perf.set_focus_device(bus.numbers[0]);
        let shared = &bus.slots[0];
        perf.install(PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 31,
                    },
                    target: PerformanceTarget::RandomBox {
                        device: DeviceScope::Device(1),
                        control: RandomBoxControl::Now,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 32,
                    },
                    target: PerformanceTarget::RandomBox {
                        device: DeviceScope::Focused,
                        control: RandomBoxControl::Mode,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 33,
                    },
                    target: PerformanceTarget::RandomBox {
                        device: DeviceScope::Device(1),
                        control: RandomBoxControl::ForceNow,
                    },
                    source: None,
                },
                Binding {
                    input: MidiInput::Cc {
                        channel: None,
                        cc: 34,
                    },
                    target: PerformanceTarget::RandomBox {
                        device: DeviceScope::Focused,
                        control: RandomBoxControl::Key,
                    },
                    source: None,
                },
            ],
        });

        assert!(apply(&perf, &bus, "p", cc(0, 31, 127)));
        assert_eq!(perf.take_requests().randomise, Some(DeviceScope::Device(1)));
        assert_eq!(
            perf.take_requests(),
            Requests::default(),
            "the drain clears the randomise cell"
        );
        assert!(apply(&perf, &bus, "p", cc(0, 31, 0)));
        assert_eq!(perf.take_requests().randomise, None);
        assert!(apply(&perf, &bus, "p", cc(0, 31, 127)));
        assert_eq!(
            perf.take_requests().randomise,
            Some(DeviceScope::Device(1)),
            "a second press raises the request again"
        );

        let mode = shared.random_mode();
        assert!(apply(&perf, &bus, "p", cc(0, 32, 127)));
        assert_eq!(shared.random_mode(), mode.other());
        assert!(apply(&perf, &bus, "p", cc(0, 32, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 32, 127)));
        assert_eq!(shared.random_mode(), mode);

        // FORCE NOW is a one-shot scope request, drained and re-fireable on the next press.
        assert!(apply(&perf, &bus, "p", cc(0, 33, 127)));
        assert_eq!(perf.take_requests().force_now, Some(DeviceScope::Device(1)));
        assert_eq!(
            perf.take_requests(),
            Requests::default(),
            "the drain clears the force_now cell"
        );
        assert!(apply(&perf, &bus, "p", cc(0, 33, 0)));
        assert_eq!(perf.take_requests().force_now, None);
        assert!(apply(&perf, &bus, "p", cc(0, 33, 127)));
        assert_eq!(
            perf.take_requests().force_now,
            Some(DeviceScope::Device(1)),
            "a second press raises the request again"
        );

        // KEY toggles only when a song key is set.
        assert!(apply(&perf, &bus, "p", cc(0, 34, 127)));
        assert!(
            !shared.force_key(),
            "with no song key KEY leaves force_key alone"
        );
        assert!(apply(&perf, &bus, "p", cc(0, 34, 0)));
        shared.set_song_key(Some(crate::song_key::SongKey::ALL[0]));
        assert!(apply(&perf, &bus, "p", cc(0, 34, 127)));
        assert!(shared.force_key());
        assert!(apply(&perf, &bus, "p", cc(0, 34, 0)));
        assert!(apply(&perf, &bus, "p", cc(0, 34, 127)));
        assert!(!shared.force_key());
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
    fn tempo_dial_agrees_with_the_shared_lane_mapping() {
        let bus = bus_with(1);
        let state = PerformanceState::new();
        let start = 120.0f32;
        bus.slots[0].tempo_bpm.set(start);
        let current = target_current(&state, &bus, PerformanceTarget::Tempo).unwrap();
        assert!((current - crate::automation::tempo_to_lane(start)).abs() < 1e-5);
        let value = 39u8;
        assert!(apply(&state, &bus, "any", cc(0, 72, value)));
        let expected = crate::automation::tempo_from_lane(cc_value(value));
        assert!((bus.slots[0].tempo_bpm.get() - expected).abs() < 1e-3);
        let read = target_current(&state, &bus, PerformanceTarget::Tempo).unwrap();
        assert!((read - cc_value(value)).abs() < 1e-3);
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
            song: crate::song::SongRuntime::new(),
        }
    }
}
