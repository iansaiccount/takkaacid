//! Song automation: target catalogue, lanes, evaluation, overrides, and recording.

use std::collections::BTreeMap;

// (Pattern is used through Arrangement's lanes in this module's callers.)
use acid_core::timing::{MAX_BPM, MIN_BPM, clamp_bpm};
use serde::{Deserialize, Serialize};

use crate::arrangement::{Arrangement, CompiledSong, TICKS_PER_BAR};
use crate::device::{DeviceKind, Rack};
use crate::knobs::Knob;
use crate::record;
use crate::song::PlaybackSource;

/// One of the EQ's three bands, in the order the column draws them and `acid_core::eq` filters them.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum EqBand {
    Low,
    Mid,
    High,
}

impl EqBand {
    pub const ALL: [EqBand; 3] = [EqBand::Low, EqBand::Mid, EqBand::High];

    pub fn label(self) -> &'static str {
        match self {
            EqBand::Low => "LOW",
            EqBand::Mid => "MID",
            EqBand::High => "HIGH",
        }
    }

    pub fn index(self) -> usize {
        EqBand::ALL
            .iter()
            .position(|band| *band == self)
            .expect("every band is in ALL")
    }

    pub fn from_name(name: &str) -> Option<EqBand> {
        EqBand::ALL
            .iter()
            .copied()
            .find(|band| band.label() == name)
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ValueKind {
    Continuous,
    Switch,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Curve {
    Hold,
    #[default]
    Linear,
    Smooth,
}

impl Curve {
    pub const ALL: [Curve; 3] = [Curve::Hold, Curve::Linear, Curve::Smooth];

    pub fn label(self) -> &'static str {
        match self {
            Curve::Hold => "HOLD",
            Curve::Linear => "LINEAR",
            Curve::Smooth => "SMOOTH",
        }
    }

    pub fn next(self) -> Curve {
        match self {
            Curve::Hold => Curve::Linear,
            Curve::Linear => Curve::Smooth,
            Curve::Smooth => Curve::Hold,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum AutoMode {
    #[default]
    Touch,
    Latch,
}

impl AutoMode {
    pub const ALL: [AutoMode; 2] = [AutoMode::Touch, AutoMode::Latch];

    pub fn label(self) -> &'static str {
        match self {
            AutoMode::Touch => "TOUCH",
            AutoMode::Latch => "LATCH",
        }
    }

    pub fn toggle(self) -> AutoMode {
        match self {
            AutoMode::Touch => AutoMode::Latch,
            AutoMode::Latch => AutoMode::Touch,
        }
    }
}

/// The tick grid `SNAP` quantises automation edits and record points to: one 1/16 cell.
pub const SONG_SNAP_TICKS: u32 = 6;

/// A BPM as the Tempo lane's normalised `0..=1` value: the one `MIN_BPM..=MAX_BPM` conversion.
pub fn tempo_to_lane(bpm: f32) -> f32 {
    ((clamp_bpm(bpm) - MIN_BPM) / (MAX_BPM - MIN_BPM)).clamp(0.0, 1.0)
}

/// A Tempo lane's normalised `0..=1` value as BPM: the one `MIN_BPM..=MAX_BPM` conversion.
pub fn tempo_from_lane(value: f32) -> f32 {
    clamp_bpm(MIN_BPM + value.clamp(0.0, 1.0) * (MAX_BPM - MIN_BPM))
}

/// Seconds at `tick` under an optional Tempo lane: the linear `song_seconds` when no enabled, non-empty lane
/// drives, otherwise the integral of `2.5 / bpm` sampled at `SONG_SNAP_TICKS` midpoints.
pub fn seconds_at_tick(tick: u64, tempo: Option<&AutomationLane>, manual_bpm: f32) -> f32 {
    let Some(lane) = tempo else {
        return crate::ui::display::song_seconds(tick, manual_bpm);
    };
    if !lane.enabled || lane.points.is_empty() {
        return crate::ui::display::song_seconds(tick, manual_bpm);
    }
    let bpm_at = |at: u32| match lane_value(lane, at) {
        Some(value) => tempo_from_lane(value),
        None => clamp_bpm(manual_bpm),
    };
    let last_tick = lane.points.last().map_or(0, |point| point.tick);
    let horizon = tick.min(u64::from(last_tick));
    let step = u64::from(SONG_SNAP_TICKS);
    let mut seconds = 0.0f64;
    let mut at = 0u64;
    while at < horizon {
        let next = (at + step).min(horizon);
        let mid = at + (next - at) / 2;
        let mid_tick = mid.min(u64::from(u32::MAX)) as u32;
        seconds += (next - at) as f64 * 2.5 / f64::from(bpm_at(mid_tick));
        at = next;
    }
    if tick > horizon {
        seconds += (tick - horizon) as f64 * 2.5 / f64::from(bpm_at(last_tick));
    }
    seconds as f32
}
pub const TOUCH_HOLD_TICKS: u32 = 6;

#[derive(Copy, Clone, PartialEq, Debug)]
pub struct AutomationPoint {
    pub tick: u32,
    pub value: f32,
    pub curve: Curve,
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum AutomationTarget {
    Knob {
        device: usize,
        knob: Knob,
    },
    Volume {
        device: usize,
    },
    Pan {
        device: usize,
    },
    Swing {
        device: usize,
    },
    Mute {
        device: usize,
    },
    Send {
        device: usize,
        slot: u8,
    },
    GlobalSend {
        device: usize,
        slot: u8,
    },
    SendsPre {
        device: usize,
    },
    EqBand {
        device: usize,
        band: EqBand,
    },
    EqOn {
        device: usize,
    },
    EffectKnob {
        device: usize,
        slot: u8,
        knob: u8,
    },
    EffectSwitch {
        device: usize,
        slot: u8,
        which: u8,
    },
    EffectOn {
        device: usize,
        slot: u8,
    },
    Master,
    Tempo,
    RackEqBand {
        band: EqBand,
    },
    RackEqOn,
    RackEffectKnob {
        slot: u8,
        knob: u8,
    },
    RackEffectSwitch {
        slot: u8,
        which: u8,
    },
    RackEffectOn {
        slot: u8,
    },
    /// What an unknown or malformed document target deserialises as; sanitise drops it.
    Unknown,
}

impl AutomationTarget {
    pub fn value_kind(self) -> ValueKind {
        match self {
            AutomationTarget::Mute { .. }
            | AutomationTarget::SendsPre { .. }
            | AutomationTarget::EqOn { .. }
            | AutomationTarget::EffectSwitch { .. }
            | AutomationTarget::EffectOn { .. }
            | AutomationTarget::RackEqOn
            | AutomationTarget::RackEffectSwitch { .. }
            | AutomationTarget::RackEffectOn { .. } => ValueKind::Switch,
            AutomationTarget::Knob { .. }
            | AutomationTarget::Volume { .. }
            | AutomationTarget::Pan { .. }
            | AutomationTarget::Swing { .. }
            | AutomationTarget::Send { .. }
            | AutomationTarget::GlobalSend { .. }
            | AutomationTarget::EqBand { .. }
            | AutomationTarget::EffectKnob { .. }
            | AutomationTarget::Master
            | AutomationTarget::Tempo
            | AutomationTarget::RackEqBand { .. }
            | AutomationTarget::RackEffectKnob { .. }
            | AutomationTarget::Unknown => ValueKind::Continuous,
        }
    }

    /// Whether this target is a control automation may record and edit. The waveform is a
    /// categorical face switch, not a continuous or on/off parameter.
    pub fn is_automatable(self) -> bool {
        match self {
            AutomationTarget::Knob { knob, .. } => {
                matches!(knob.kind(), crate::knobs::Kind::Dial)
            }
            AutomationTarget::Unknown => false,
            AutomationTarget::Volume { .. }
            | AutomationTarget::Pan { .. }
            | AutomationTarget::Swing { .. }
            | AutomationTarget::Mute { .. }
            | AutomationTarget::Send { .. }
            | AutomationTarget::GlobalSend { .. }
            | AutomationTarget::SendsPre { .. }
            | AutomationTarget::EqBand { .. }
            | AutomationTarget::EqOn { .. }
            | AutomationTarget::EffectKnob { .. }
            | AutomationTarget::EffectSwitch { .. }
            | AutomationTarget::EffectOn { .. }
            | AutomationTarget::Master
            | AutomationTarget::Tempo
            | AutomationTarget::RackEqBand { .. }
            | AutomationTarget::RackEqOn
            | AutomationTarget::RackEffectKnob { .. }
            | AutomationTarget::RackEffectSwitch { .. }
            | AutomationTarget::RackEffectOn { .. } => true,
        }
    }

    pub fn device(self) -> Option<usize> {
        match self {
            AutomationTarget::Knob { device, .. }
            | AutomationTarget::Volume { device }
            | AutomationTarget::Pan { device }
            | AutomationTarget::Swing { device }
            | AutomationTarget::Mute { device }
            | AutomationTarget::Send { device, .. }
            | AutomationTarget::GlobalSend { device, .. }
            | AutomationTarget::SendsPre { device }
            | AutomationTarget::EqBand { device, .. }
            | AutomationTarget::EqOn { device }
            | AutomationTarget::EffectKnob { device, .. }
            | AutomationTarget::EffectSwitch { device, .. }
            | AutomationTarget::EffectOn { device, .. } => Some(device),
            AutomationTarget::Master
            | AutomationTarget::Tempo
            | AutomationTarget::RackEqBand { .. }
            | AutomationTarget::RackEqOn
            | AutomationTarget::RackEffectKnob { .. }
            | AutomationTarget::RackEffectSwitch { .. }
            | AutomationTarget::RackEffectOn { .. }
            | AutomationTarget::Unknown => None,
        }
    }

    pub fn param_label(self) -> String {
        match self {
            AutomationTarget::Knob { knob, .. } => knob.caption().to_string(),
            AutomationTarget::Volume { .. } => "VOLUME".to_string(),
            AutomationTarget::Pan { .. } => "PAN".to_string(),
            AutomationTarget::Swing { .. } => "SWING".to_string(),
            AutomationTarget::Mute { .. } => "MUTE".to_string(),
            AutomationTarget::Send { slot, .. } => format!("FX {} SEND", slot + 1),
            AutomationTarget::GlobalSend { slot, .. } => format!("GLB {} SEND", slot + 1),
            AutomationTarget::SendsPre { .. } => "SENDS PRE".to_string(),
            AutomationTarget::EqBand { band, .. } => format!("EQ {}", band.label()),
            AutomationTarget::EqOn { .. } => "EQ ON".to_string(),
            AutomationTarget::EffectKnob { slot, knob, .. } => {
                format!("FX {} KNOB {}", slot + 1, knob + 1)
            }
            AutomationTarget::EffectSwitch { slot, which, .. } => {
                format!("FX {} KEY {}", slot + 1, which + 1)
            }
            AutomationTarget::EffectOn { slot, .. } => format!("FX {} ON", slot + 1),
            AutomationTarget::Master => "MASTER".to_string(),
            AutomationTarget::Tempo => "TEMPO".to_string(),
            AutomationTarget::RackEqBand { band } => format!("RACK EQ {}", band.label()),
            AutomationTarget::RackEqOn => "RACK EQ ON".to_string(),
            AutomationTarget::RackEffectKnob { slot, knob } => {
                format!("RACK FX {} KNOB {}", slot + 1, knob + 1)
            }
            AutomationTarget::RackEffectSwitch { slot, which } => {
                format!("RACK FX {} KEY {}", slot + 1, which + 1)
            }
            AutomationTarget::RackEffectOn { slot } => format!("RACK FX {} ON", slot + 1),
            AutomationTarget::Unknown => "UNKNOWN".to_string(),
        }
    }

    /// Whether this target is the Tempo lane. Written out as a full match so a new catalogue variant fails to compile
    /// where the decision is owed.
    pub fn is_tempo(self) -> bool {
        match self {
            AutomationTarget::Tempo => true,
            AutomationTarget::Knob { .. }
            | AutomationTarget::Volume { .. }
            | AutomationTarget::Pan { .. }
            | AutomationTarget::Swing { .. }
            | AutomationTarget::Mute { .. }
            | AutomationTarget::Send { .. }
            | AutomationTarget::GlobalSend { .. }
            | AutomationTarget::SendsPre { .. }
            | AutomationTarget::EqBand { .. }
            | AutomationTarget::EqOn { .. }
            | AutomationTarget::EffectKnob { .. }
            | AutomationTarget::EffectSwitch { .. }
            | AutomationTarget::EffectOn { .. }
            | AutomationTarget::Master
            | AutomationTarget::RackEqBand { .. }
            | AutomationTarget::RackEqOn
            | AutomationTarget::RackEffectKnob { .. }
            | AutomationTarget::RackEffectSwitch { .. }
            | AutomationTarget::RackEffectOn { .. }
            | AutomationTarget::Unknown => false,
        }
    }

    /// The catalogue of valid targets for a track (device number and kind) or the rack (`None`).
    pub fn catalogue(device: Option<(usize, DeviceKind)>) -> Vec<AutomationTarget> {
        match device {
            Some((device, kind)) => {
                let mut out = Vec::new();
                if kind.has_tone_stage() {
                    for knob in Knob::ALL {
                        let target = AutomationTarget::Knob { device, knob };
                        if target.is_automatable() {
                            out.push(target);
                        }
                    }
                }
                out.push(AutomationTarget::Volume { device });
                out.push(AutomationTarget::Pan { device });
                out.push(AutomationTarget::Swing { device });
                out.push(AutomationTarget::Mute { device });
                for slot in 0..(crate::state::FX_SLOTS as u8) {
                    out.push(AutomationTarget::Send { device, slot });
                    out.push(AutomationTarget::GlobalSend { device, slot });
                }
                out.push(AutomationTarget::SendsPre { device });
                for band in EqBand::ALL {
                    out.push(AutomationTarget::EqBand { device, band });
                }
                out.push(AutomationTarget::EqOn { device });
                for slot in 0..(crate::state::FX_SLOTS as u8) {
                    for knob in 0..(crate::state::FX_KNOBS as u8) {
                        out.push(AutomationTarget::EffectKnob { device, slot, knob });
                    }
                    for which in 0..(crate::state::FX_SWITCHES as u8) {
                        out.push(AutomationTarget::EffectSwitch {
                            device,
                            slot,
                            which,
                        });
                    }
                    out.push(AutomationTarget::EffectOn { device, slot });
                }
                out
            }
            None => {
                let mut out = Vec::new();
                out.push(AutomationTarget::Master);
                out.push(AutomationTarget::Tempo);
                for band in EqBand::ALL {
                    out.push(AutomationTarget::RackEqBand { band });
                }
                out.push(AutomationTarget::RackEqOn);
                for slot in 0..(crate::state::FX_SLOTS as u8) {
                    for knob in 0..(crate::state::FX_KNOBS as u8) {
                        out.push(AutomationTarget::RackEffectKnob { slot, knob });
                    }
                    for which in 0..(crate::state::FX_SWITCHES as u8) {
                        out.push(AutomationTarget::RackEffectSwitch { slot, which });
                    }
                    out.push(AutomationTarget::RackEffectOn { slot });
                }
                out
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutomationLane {
    #[serde(flatten)]
    pub target: AutomationTarget,
    #[serde(default)]
    pub points: Vec<AutomationPoint>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl AutomationLane {
    pub fn new(target: AutomationTarget) -> Self {
        Self {
            target,
            points: Vec::new(),
            enabled: true,
        }
    }
}

/// A one-bar looping automation envelope carried by a clip (bank slot or owned clip).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipEnvelope {
    #[serde(flatten)]
    pub target: AutomationTarget,
    #[serde(default)]
    pub points: Vec<AutomationPoint>,
}

impl ClipEnvelope {
    pub fn new(target: AutomationTarget) -> Self {
        Self {
            target,
            points: Vec::new(),
        }
    }
}

/// A device slot's serialized/recorded clip envelope snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipEnvelopeSnapshot {
    pub device: usize,
    pub slot: u8,
    pub envelopes: Vec<ClipEnvelope>,
}

/// The clip playing a device at a moment: its envelopes and the bar-relative tick.
#[derive(Copy, Clone, Default, Debug)]
pub struct ClipContext<'a> {
    pub envelopes: &'a [ClipEnvelope],
    pub tick: u32,
}

impl AutomationTarget {
    /// The same device control re-addressed to `device`; rack targets have no device.
    pub fn with_device(self, device: usize) -> Option<AutomationTarget> {
        Some(match self {
            AutomationTarget::Knob { knob, .. } => AutomationTarget::Knob { device, knob },
            AutomationTarget::Volume { .. } => AutomationTarget::Volume { device },
            AutomationTarget::Pan { .. } => AutomationTarget::Pan { device },
            AutomationTarget::Swing { .. } => AutomationTarget::Swing { device },
            AutomationTarget::Mute { .. } => AutomationTarget::Mute { device },
            AutomationTarget::Send { slot, .. } => AutomationTarget::Send { device, slot },
            AutomationTarget::GlobalSend { slot, .. } => {
                AutomationTarget::GlobalSend { device, slot }
            }
            AutomationTarget::SendsPre { .. } => AutomationTarget::SendsPre { device },
            AutomationTarget::EqBand { band, .. } => AutomationTarget::EqBand { device, band },
            AutomationTarget::EqOn { .. } => AutomationTarget::EqOn { device },
            AutomationTarget::EffectKnob { slot, knob, .. } => {
                AutomationTarget::EffectKnob { device, slot, knob }
            }
            AutomationTarget::EffectSwitch { slot, which, .. } => AutomationTarget::EffectSwitch {
                device,
                slot,
                which,
            },
            AutomationTarget::EffectOn { slot, .. } => AutomationTarget::EffectOn { device, slot },
            AutomationTarget::Master
            | AutomationTarget::Tempo
            | AutomationTarget::RackEqBand { .. }
            | AutomationTarget::RackEqOn
            | AutomationTarget::RackEffectKnob { .. }
            | AutomationTarget::RackEffectSwitch { .. }
            | AutomationTarget::RackEffectOn { .. }
            | AutomationTarget::Unknown => return None,
        })
    }
}

/// Sanitise one device's clip envelopes: device-local targets only, first duplicate wins,
/// bar-relative ticks (wrapped modulo 96), clean points.
/// Sanitise envelopes kept in a portable bank document (device numbers are remapped on load).
pub fn sanitize_envelopes_for_bank(envelopes: &mut Vec<ClipEnvelope>) {
    let mut seen: Vec<AutomationTarget> = Vec::new();
    envelopes.retain_mut(|envelope| {
        if !envelope.target.is_automatable() || envelope.target.device().is_none() {
            return false;
        }
        if seen.contains(&envelope.target) {
            return false;
        }
        seen.push(envelope.target);
        clean_points_with(&mut envelope.points, Some(TICKS_PER_BAR));
        true
    });
}

pub fn sanitize_envelopes(
    envelopes: &mut Vec<ClipEnvelope>,
    device: usize,
    live_numbers: &[usize],
) {
    let mut seen: Vec<AutomationTarget> = Vec::new();
    envelopes.retain_mut(|envelope| {
        if !envelope.target.is_automatable()
            || envelope.target.device() != Some(device)
            || !live_numbers.contains(&device)
        {
            return false;
        }
        if seen.contains(&envelope.target) {
            return false;
        }
        seen.push(envelope.target);
        clean_points_with(&mut envelope.points, Some(TICKS_PER_BAR));
        true
    });
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PointWire {
    pub tick: u32,
    #[serde(deserialize_with = "de_f32")]
    pub value: f32,
    #[serde(default)]
    pub curve: Curve,
}

fn de_f32<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    f32::deserialize(deserializer)
}

impl Serialize for AutomationPoint {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        PointWire {
            tick: self.tick,
            value: self.value,
            curve: self.curve,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for AutomationPoint {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = PointWire::deserialize(deserializer)?;
        Ok(AutomationPoint {
            tick: wire.tick,
            value: wire.value,
            curve: wire.curve,
        })
    }
}

impl Serialize for Curve {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Curve::Hold => "hold",
            Curve::Linear => "linear",
            Curve::Smooth => "smooth",
        })
    }
}

impl<'de> Deserialize<'de> for Curve {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        match name.as_str() {
            "hold" => Ok(Curve::Hold),
            "linear" => Ok(Curve::Linear),
            "smooth" => Ok(Curve::Smooth),
            _ => Err(serde::de::Error::custom("unknown curve")),
        }
    }
}

/// Stable wire mirror for automation targets. Unknown controls/missing fields deserialise as
/// `AutomationTarget::Unknown`, which sanitise drops.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SavedTarget {
    #[serde(default)]
    control: String,
    #[serde(default)]
    device: Option<usize>,
    #[serde(default)]
    knob: Option<String>,
    #[serde(default)]
    slot: Option<u8>,
    #[serde(default)]
    which: Option<u8>,
    #[serde(default)]
    band: Option<String>,
}

impl Serialize for AutomationTarget {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut wire = SavedTarget::default();
        match *self {
            AutomationTarget::Knob { device, knob } => {
                wire.control = "knob".into();
                wire.device = Some(device);
                wire.knob = Some(knob.name().into());
            }
            AutomationTarget::Volume { device } => {
                wire.control = "volume".into();
                wire.device = Some(device);
            }
            AutomationTarget::Pan { device } => {
                wire.control = "pan".into();
                wire.device = Some(device);
            }
            AutomationTarget::Swing { device } => {
                wire.control = "swing".into();
                wire.device = Some(device);
            }
            AutomationTarget::Mute { device } => {
                wire.control = "mute".into();
                wire.device = Some(device);
            }
            AutomationTarget::Send { device, slot } => {
                wire.control = "send".into();
                wire.device = Some(device);
                wire.slot = Some(slot);
            }
            AutomationTarget::GlobalSend { device, slot } => {
                wire.control = "global_send".into();
                wire.device = Some(device);
                wire.slot = Some(slot);
            }
            AutomationTarget::SendsPre { device } => {
                wire.control = "sends_pre".into();
                wire.device = Some(device);
            }
            AutomationTarget::EqBand { device, band } => {
                wire.control = "eq_band".into();
                wire.device = Some(device);
                wire.band = Some(band.label().into());
            }
            AutomationTarget::EqOn { device } => {
                wire.control = "eq_on".into();
                wire.device = Some(device);
            }
            AutomationTarget::EffectKnob { device, slot, knob } => {
                wire.control = "effect_knob".into();
                wire.device = Some(device);
                wire.slot = Some(slot);
                wire.which = Some(knob);
            }
            AutomationTarget::EffectSwitch {
                device,
                slot,
                which,
            } => {
                wire.control = "effect_switch".into();
                wire.device = Some(device);
                wire.slot = Some(slot);
                wire.which = Some(which);
            }
            AutomationTarget::EffectOn { device, slot } => {
                wire.control = "effect_on".into();
                wire.device = Some(device);
                wire.slot = Some(slot);
            }
            AutomationTarget::Master => wire.control = "master".into(),
            AutomationTarget::Tempo => wire.control = "tempo".into(),
            AutomationTarget::RackEqBand { band } => {
                wire.control = "rack_eq_band".into();
                wire.band = Some(band.label().into());
            }
            AutomationTarget::RackEqOn => wire.control = "rack_eq_on".into(),
            AutomationTarget::RackEffectKnob { slot, knob } => {
                wire.control = "rack_effect_knob".into();
                wire.slot = Some(slot);
                wire.which = Some(knob);
            }
            AutomationTarget::RackEffectSwitch { slot, which } => {
                wire.control = "rack_effect_switch".into();
                wire.slot = Some(slot);
                wire.which = Some(which);
            }
            AutomationTarget::RackEffectOn { slot } => {
                wire.control = "rack_effect_on".into();
                wire.slot = Some(slot);
            }
            AutomationTarget::Unknown => wire.control = "unknown".into(),
        }
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for AutomationTarget {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = SavedTarget::deserialize(deserializer)?;
        let Some(device) = wire.device else {
            return Ok(match wire.control.as_str() {
                "master" => AutomationTarget::Master,
                "tempo" => AutomationTarget::Tempo,
                "rack_eq_on" => AutomationTarget::RackEqOn,
                "rack_eq_band" => wire
                    .band
                    .as_deref()
                    .and_then(EqBand::from_name)
                    .map(|band| AutomationTarget::RackEqBand { band })
                    .unwrap_or(AutomationTarget::Unknown),
                "rack_effect_knob" => match (wire.slot, wire.which) {
                    (Some(slot), Some(knob)) if slot < 2 && knob < crate::state::FX_KNOBS as u8 => {
                        AutomationTarget::RackEffectKnob { slot, knob }
                    }
                    _ => AutomationTarget::Unknown,
                },
                "rack_effect_switch" => match (wire.slot, wire.which) {
                    (Some(slot), Some(which)) if slot < 2 && which < 2 => {
                        AutomationTarget::RackEffectSwitch { slot, which }
                    }
                    _ => AutomationTarget::Unknown,
                },
                "rack_effect_on" => match wire.slot {
                    Some(slot) if slot < 2 => AutomationTarget::RackEffectOn { slot },
                    _ => AutomationTarget::Unknown,
                },
                "unknown" => AutomationTarget::Unknown,
                _ => AutomationTarget::Unknown,
            });
        };
        Ok(match wire.control.as_str() {
            "knob" => wire
                .knob
                .as_deref()
                .and_then(Knob::from_name)
                .map(|knob| AutomationTarget::Knob { device, knob })
                .unwrap_or(AutomationTarget::Unknown),
            "volume" => AutomationTarget::Volume { device },
            "pan" => AutomationTarget::Pan { device },
            "swing" => AutomationTarget::Swing { device },
            "mute" => AutomationTarget::Mute { device },
            "send" => match wire.slot {
                Some(slot) if slot < 2 => AutomationTarget::Send { device, slot },
                _ => AutomationTarget::Unknown,
            },
            "global_send" => match wire.slot {
                Some(slot) if slot < 2 => AutomationTarget::GlobalSend { device, slot },
                _ => AutomationTarget::Unknown,
            },
            "sends_pre" => AutomationTarget::SendsPre { device },
            "eq_band" => wire
                .band
                .as_deref()
                .and_then(EqBand::from_name)
                .map(|band| AutomationTarget::EqBand { device, band })
                .unwrap_or(AutomationTarget::Unknown),
            "eq_on" => AutomationTarget::EqOn { device },
            "effect_knob" => match (wire.slot, wire.which) {
                (Some(slot), Some(knob)) if slot < 2 && knob < crate::state::FX_KNOBS as u8 => {
                    AutomationTarget::EffectKnob { device, slot, knob }
                }
                _ => AutomationTarget::Unknown,
            },
            "effect_switch" => match (wire.slot, wire.which) {
                (Some(slot), Some(which)) if slot < 2 && which < 2 => {
                    AutomationTarget::EffectSwitch {
                        device,
                        slot,
                        which,
                    }
                }
                _ => AutomationTarget::Unknown,
            },
            "effect_on" => match wire.slot {
                Some(slot) if slot < 2 => AutomationTarget::EffectOn { device, slot },
                _ => AutomationTarget::Unknown,
            },
            _ => AutomationTarget::Unknown,
        })
    }
}

/// The value of a lane at `tick`, or `None` for a disabled or empty lane.
pub fn lane_value(lane: &AutomationLane, tick: u32) -> Option<f32> {
    if !lane.enabled || lane.points.is_empty() {
        return None;
    }
    Some(evaluate(&lane.points, tick))
}

/// Evaluate sorted breakpoints at `tick`.
pub fn evaluate(points: &[AutomationPoint], tick: u32) -> f32 {
    if points.is_empty() {
        return 0.0;
    }
    let first = points[0];
    if tick <= first.tick {
        return first.value.clamp(0.0, 1.0);
    }
    let last = *points.last().expect("non-empty");
    if tick >= last.tick {
        return last.value.clamp(0.0, 1.0);
    }
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if tick >= a.tick && tick <= b.tick {
            if tick == a.tick {
                return a.value.clamp(0.0, 1.0);
            }
            if tick == b.tick {
                return b.value.clamp(0.0, 1.0);
            }
            if b.tick <= a.tick {
                return b.value.clamp(0.0, 1.0);
            }
            let t = (tick - a.tick) as f32 / (b.tick - a.tick) as f32;
            let v = match a.curve {
                Curve::Hold => a.value,
                Curve::Linear => a.value + (b.value - a.value) * t,
                Curve::Smooth => {
                    let s = t * t * (3.0 - 2.0 * t);
                    a.value + (b.value - a.value) * s
                }
            };
            return v.clamp(0.0, 1.0);
        }
    }
    last.value.clamp(0.0, 1.0)
}

fn clean_points_with(points: &mut Vec<AutomationPoint>, wrap: Option<u32>) {
    points.retain(|point| point.value.is_finite());
    for point in points.iter_mut() {
        if let Some(wrap) = wrap {
            point.tick %= wrap;
        }
        point.value = point.value.clamp(0.0, 1.0);
    }
    points.sort_by_key(|point| point.tick);
    let mut deduped: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for point in points.drain(..) {
        if let Some(last) = deduped.last_mut()
            && last.tick == point.tick
        {
            *last = point;
        } else {
            deduped.push(point);
        }
    }
    *points = deduped;
}

fn clean_points(points: &mut Vec<AutomationPoint>) {
    clean_points_with(points, None);
}

/// Drop lanes that do not belong to their owner, duplicate targets, and clean point lists.
pub fn sanitize_lanes(
    lanes: &mut Vec<AutomationLane>,
    device: Option<usize>,
    live_numbers: &[usize],
) {
    let mut seen: Vec<AutomationTarget> = Vec::new();
    lanes.retain_mut(|lane| {
        let target = lane.target;
        if !target.is_automatable() {
            return false;
        }
        let valid = match device {
            Some(d) => target.device() == Some(d) && live_numbers.contains(&d),
            None => target.device().is_none(),
        };
        if !valid {
            return false;
        }
        if seen.contains(&target) {
            return false;
        }
        seen.push(target);
        clean_points(&mut lane.points);
        true
    });
}

pub fn set_point(points: &mut Vec<AutomationPoint>, tick: u32, value: f32, curve: Curve) {
    let point = AutomationPoint {
        tick,
        value: value.clamp(0.0, 1.0),
        curve,
    };
    if let Some(existing) = points.iter_mut().find(|p| p.tick == tick) {
        *existing = point;
    } else {
        points.push(point);
    }
    points.sort_by_key(|p| p.tick);
}

pub fn move_point(points: &mut Vec<AutomationPoint>, index: usize, tick: u32, value: f32) {
    if index >= points.len() {
        return;
    }
    let curve = points[index].curve;
    points.remove(index);
    set_point(points, tick, value, curve);
}

pub fn remove_point(points: &mut Vec<AutomationPoint>, index: usize) {
    if index < points.len() {
        points.remove(index);
    }
}

pub fn remove_points_between(points: &mut Vec<AutomationPoint>, from: u32, to: u32) {
    points.retain(|point| point.tick < from || point.tick > to);
}

/// The value a lane's target currently has in the manual atomics.
pub fn read_base(target: AutomationTarget, rack: &Rack) -> Option<f32> {
    if !target.is_automatable() {
        return None;
    }
    let device = rack.device_by_number(target.device()?)?;
    let state = &device.state;
    let value = match target {
        AutomationTarget::Knob { knob, .. } => knob.read(state),
        AutomationTarget::Volume { .. } => state.volume.get(),
        AutomationTarget::Pan { .. } => (state.pan.get() + 1.0) * 0.5,
        AutomationTarget::Swing { .. } => state.swing.get(),
        AutomationTarget::Mute { .. } => {
            if state.mute.load(std::sync::atomic::Ordering::Relaxed) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::Send { slot, .. } => {
            let slot = slot as usize;
            if slot >= crate::state::FX_SLOTS {
                return None;
            }
            state.sends[slot].get()
        }
        AutomationTarget::GlobalSend { slot, .. } => {
            let slot = slot as usize;
            if slot >= crate::state::FX_SLOTS {
                return None;
            }
            state.global_sends[slot].get()
        }
        AutomationTarget::SendsPre { .. } => {
            if state.sends_pre.load(std::sync::atomic::Ordering::Relaxed) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::EqBand { band, .. } => match band {
            EqBand::Low => state.eq_low.get(),
            EqBand::Mid => state.eq_mid.get(),
            EqBand::High => state.eq_high.get(),
        },
        AutomationTarget::EqOn { .. } => {
            if state.eq_on.load(std::sync::atomic::Ordering::Relaxed) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::EffectKnob { slot, knob, .. } => {
            let (slot, knob) = (slot as usize, knob as usize);
            if slot >= crate::state::FX_SLOTS || knob >= crate::state::FX_KNOBS {
                return None;
            }
            state.slots[slot].knob(knob)
        }
        AutomationTarget::EffectSwitch { slot, which, .. } => {
            let (slot, which) = (slot as usize, which as usize);
            if slot >= crate::state::FX_SLOTS || which >= crate::state::FX_SWITCHES {
                return None;
            }
            if state.slots[slot].switch(which) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::EffectOn { slot, .. } => {
            let slot = slot as usize;
            if slot >= crate::state::FX_SLOTS {
                return None;
            }
            if state.slots[slot].is_on() { 1.0 } else { 0.0 }
        }
        AutomationTarget::Master
        | AutomationTarget::Tempo
        | AutomationTarget::RackEqBand { .. }
        | AutomationTarget::RackEqOn
        | AutomationTarget::RackEffectKnob { .. }
        | AutomationTarget::RackEffectSwitch { .. }
        | AutomationTarget::RackEffectOn { .. }
        | AutomationTarget::Unknown => unreachable!("rack targets have no device"),
    };
    Some(value)
}

pub fn read_rack_base(target: AutomationTarget, rack: &Rack) -> Option<f32> {
    let global = rack.global_arc();
    let value = match target {
        AutomationTarget::Master => global.master.get(),
        AutomationTarget::Tempo => tempo_to_lane(rack.tempo_bpm()),
        AutomationTarget::RackEqBand { band } => match band {
            EqBand::Low => global.eq_low.get(),
            EqBand::Mid => global.eq_mid.get(),
            EqBand::High => global.eq_high.get(),
        },
        AutomationTarget::RackEqOn => {
            if global.eq_on.load(std::sync::atomic::Ordering::Relaxed) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::RackEffectKnob { slot, knob } => {
            let (slot, knob) = (slot as usize, knob as usize);
            if slot >= crate::state::FX_SLOTS || knob >= crate::state::FX_KNOBS {
                return None;
            }
            global.slots[slot].knob(knob)
        }
        AutomationTarget::RackEffectSwitch { slot, which } => {
            let (slot, which) = (slot as usize, which as usize);
            if slot >= crate::state::FX_SLOTS || which >= crate::state::FX_SWITCHES {
                return None;
            }
            if global.slots[slot].switch(which) {
                1.0
            } else {
                0.0
            }
        }
        AutomationTarget::RackEffectOn { slot } => {
            let slot = slot as usize;
            if slot >= crate::state::FX_SLOTS {
                return None;
            }
            if global.slots[slot].is_on() { 1.0 } else { 0.0 }
        }
        AutomationTarget::Knob { .. }
        | AutomationTarget::Volume { .. }
        | AutomationTarget::Pan { .. }
        | AutomationTarget::Swing { .. }
        | AutomationTarget::Mute { .. }
        | AutomationTarget::Send { .. }
        | AutomationTarget::GlobalSend { .. }
        | AutomationTarget::SendsPre { .. }
        | AutomationTarget::EqBand { .. }
        | AutomationTarget::EqOn { .. }
        | AutomationTarget::EffectKnob { .. }
        | AutomationTarget::EffectSwitch { .. }
        | AutomationTarget::EffectOn { .. }
        | AutomationTarget::Unknown => return None,
    };
    Some(value)
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct DeviceOverrides {
    pub swing: Option<f32>,
    pub knobs: [Option<f32>; Knob::ALL.len()],
}

impl DeviceOverrides {
    pub fn knob(&self, knob: Knob) -> Option<f32> {
        self.knobs[knob.index()]
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct SlotOverrides {
    pub on: Option<f32>,
    pub knobs: [Option<f32>; crate::state::FX_KNOBS],
    pub switches: [Option<f32>; crate::state::FX_SWITCHES],
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct StripOverrides {
    pub volume: Option<f32>,
    pub pan: Option<f32>,
    pub mute: Option<f32>,
    pub sends_pre: Option<f32>,
    pub sends: [Option<f32>; crate::state::FX_SLOTS],
    pub global_sends: [Option<f32>; crate::state::FX_SLOTS],
    pub eq_on: Option<f32>,
    pub eq: [Option<f32>; EqBand::ALL.len()],
    pub slots: [SlotOverrides; crate::state::FX_SLOTS],
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct RackOverrides {
    pub master: Option<f32>,
    pub tempo: Option<f32>,
    pub eq_on: Option<f32>,
    pub eq: [Option<f32>; EqBand::ALL.len()],
    pub slots: [SlotOverrides; crate::state::FX_SLOTS],
}

fn switch_value(v: f32) -> f32 {
    if v >= 0.5 { 1.0 } else { 0.0 }
}

fn apply_device_routing(
    target: AutomationTarget,
    value: f32,
    device: usize,
    out: &mut DeviceOverrides,
) {
    match target {
        AutomationTarget::Knob { device: d, knob }
            if d == device && matches!(knob.kind(), crate::knobs::Kind::Dial) =>
        {
            out.knobs[knob.index()] = Some(value);
        }
        AutomationTarget::Swing { device: d } if d == device => out.swing = Some(value),
        AutomationTarget::Knob { .. }
        | AutomationTarget::Swing { .. }
        | AutomationTarget::Volume { .. }
        | AutomationTarget::Pan { .. }
        | AutomationTarget::Mute { .. }
        | AutomationTarget::Send { .. }
        | AutomationTarget::GlobalSend { .. }
        | AutomationTarget::SendsPre { .. }
        | AutomationTarget::EqBand { .. }
        | AutomationTarget::EqOn { .. }
        | AutomationTarget::EffectKnob { .. }
        | AutomationTarget::EffectSwitch { .. }
        | AutomationTarget::EffectOn { .. }
        | AutomationTarget::Master
        | AutomationTarget::Tempo
        | AutomationTarget::RackEqBand { .. }
        | AutomationTarget::RackEqOn
        | AutomationTarget::RackEffectKnob { .. }
        | AutomationTarget::RackEffectSwitch { .. }
        | AutomationTarget::RackEffectOn { .. }
        | AutomationTarget::Unknown => {}
    }
}

fn apply_strip_routing(
    target: AutomationTarget,
    value: f32,
    device: usize,
    out: &mut StripOverrides,
) {
    match target {
        AutomationTarget::Volume { device: d } if d == device => out.volume = Some(value),
        AutomationTarget::Pan { device: d } if d == device => out.pan = Some(value * 2.0 - 1.0),
        AutomationTarget::Mute { device: d } if d == device => {
            out.mute = Some(switch_value(value));
        }
        AutomationTarget::SendsPre { device: d } if d == device => {
            out.sends_pre = Some(switch_value(value));
        }
        AutomationTarget::Send { device: d, slot }
            if d == device && (slot as usize) < crate::state::FX_SLOTS =>
        {
            out.sends[slot as usize] = Some(value);
        }
        AutomationTarget::GlobalSend { device: d, slot }
            if d == device && (slot as usize) < crate::state::FX_SLOTS =>
        {
            out.global_sends[slot as usize] = Some(value);
        }
        AutomationTarget::EqBand { device: d, band } if d == device => {
            out.eq[band.index()] = Some(value);
        }
        AutomationTarget::EqOn { device: d } if d == device => {
            out.eq_on = Some(switch_value(value));
        }
        AutomationTarget::EffectKnob {
            device: d,
            slot,
            knob,
        } if d == device
            && (slot as usize) < crate::state::FX_SLOTS
            && (knob as usize) < crate::state::FX_KNOBS =>
        {
            out.slots[slot as usize].knobs[knob as usize] = Some(value);
        }
        AutomationTarget::EffectSwitch {
            device: d,
            slot,
            which,
        } if d == device
            && (slot as usize) < crate::state::FX_SLOTS
            && (which as usize) < crate::state::FX_SWITCHES =>
        {
            out.slots[slot as usize].switches[which as usize] = Some(switch_value(value));
        }
        AutomationTarget::EffectOn { device: d, slot }
            if d == device && (slot as usize) < crate::state::FX_SLOTS =>
        {
            out.slots[slot as usize].on = Some(switch_value(value));
        }
        AutomationTarget::Knob { .. }
        | AutomationTarget::Swing { .. }
        | AutomationTarget::Volume { .. }
        | AutomationTarget::Pan { .. }
        | AutomationTarget::Mute { .. }
        | AutomationTarget::Send { .. }
        | AutomationTarget::GlobalSend { .. }
        | AutomationTarget::SendsPre { .. }
        | AutomationTarget::EqBand { .. }
        | AutomationTarget::EqOn { .. }
        | AutomationTarget::EffectKnob { .. }
        | AutomationTarget::EffectSwitch { .. }
        | AutomationTarget::EffectOn { .. }
        | AutomationTarget::Master
        | AutomationTarget::Tempo
        | AutomationTarget::RackEqBand { .. }
        | AutomationTarget::RackEqOn
        | AutomationTarget::RackEffectKnob { .. }
        | AutomationTarget::RackEffectSwitch { .. }
        | AutomationTarget::RackEffectOn { .. }
        | AutomationTarget::Unknown => {}
    }
}

fn apply_rack_routing(target: AutomationTarget, value: f32, out: &mut RackOverrides) {
    match target {
        AutomationTarget::Master => out.master = Some(value),
        AutomationTarget::Tempo => out.tempo = Some(value),
        AutomationTarget::RackEqBand { band } => out.eq[band.index()] = Some(value),
        AutomationTarget::RackEqOn => out.eq_on = Some(switch_value(value)),
        AutomationTarget::RackEffectKnob { slot, knob }
            if (slot as usize) < crate::state::FX_SLOTS
                && (knob as usize) < crate::state::FX_KNOBS =>
        {
            out.slots[slot as usize].knobs[knob as usize] = Some(value);
        }
        AutomationTarget::RackEffectSwitch { slot, which }
            if (slot as usize) < crate::state::FX_SLOTS
                && (which as usize) < crate::state::FX_SWITCHES =>
        {
            out.slots[slot as usize].switches[which as usize] = Some(switch_value(value));
        }
        AutomationTarget::RackEffectOn { slot } if (slot as usize) < crate::state::FX_SLOTS => {
            out.slots[slot as usize].on = Some(switch_value(value));
        }
        AutomationTarget::Knob { .. }
        | AutomationTarget::Volume { .. }
        | AutomationTarget::Pan { .. }
        | AutomationTarget::Swing { .. }
        | AutomationTarget::Mute { .. }
        | AutomationTarget::Send { .. }
        | AutomationTarget::GlobalSend { .. }
        | AutomationTarget::SendsPre { .. }
        | AutomationTarget::EqBand { .. }
        | AutomationTarget::EqOn { .. }
        | AutomationTarget::EffectKnob { .. }
        | AutomationTarget::EffectSwitch { .. }
        | AutomationTarget::EffectOn { .. }
        | AutomationTarget::RackEffectKnob { .. }
        | AutomationTarget::RackEffectSwitch { .. }
        | AutomationTarget::RackEffectOn { .. }
        | AutomationTarget::Unknown => {}
    }
}

fn envelope_value(envelope: &ClipEnvelope, bar_tick: u32) -> Option<f32> {
    if envelope.points.is_empty() {
        None
    } else {
        Some(evaluate(&envelope.points, bar_tick))
    }
}

fn song_has_target(
    song: &CompiledSong,
    device: usize,
    target: AutomationTarget,
    tick: u32,
) -> bool {
    song.tracks
        .iter()
        .filter(|track| track.device == device)
        .flat_map(|track| track.automation.iter())
        .any(|lane| lane.target == target && lane_value(lane, tick).is_some())
}

/// Song lanes win over clip envelopes; each falls back to `None` (the manual atomic).
pub fn device_overrides(
    song: Option<&CompiledSong>,
    clip: &ClipContext<'_>,
    device: usize,
    tick: u32,
) -> DeviceOverrides {
    let mut out = DeviceOverrides::default();
    if let Some(song) = song {
        for lane in song
            .tracks
            .iter()
            .filter(|track| track.device == device)
            .flat_map(|track| track.automation.iter())
        {
            if let Some(value) = lane_value(lane, tick) {
                apply_device_routing(lane.target, value, device, &mut out);
            }
        }
    }
    let bar_tick = clip.tick % TICKS_PER_BAR;
    for envelope in clip.envelopes {
        if let Some(song) = song
            && song_has_target(song, device, envelope.target, tick)
        {
            continue;
        }
        let Some(value) = envelope_value(envelope, bar_tick) else {
            continue;
        };
        apply_device_routing(envelope.target, value, device, &mut out);
    }
    out
}

/// Song lanes win over clip envelopes; each falls back to `None` (the manual atomic).
pub fn strip_overrides(
    song: Option<&CompiledSong>,
    clip: &ClipContext<'_>,
    device: usize,
    tick: u32,
) -> StripOverrides {
    let mut out = StripOverrides::default();
    if let Some(song) = song {
        for lane in song
            .tracks
            .iter()
            .filter(|track| track.device == device)
            .flat_map(|track| track.automation.iter())
        {
            if let Some(value) = lane_value(lane, tick) {
                apply_strip_routing(lane.target, value, device, &mut out);
            }
        }
    }
    let bar_tick = clip.tick % TICKS_PER_BAR;
    for envelope in clip.envelopes {
        if let Some(song) = song
            && song_has_target(song, device, envelope.target, tick)
        {
            continue;
        }
        let Some(value) = envelope_value(envelope, bar_tick) else {
            continue;
        };
        apply_strip_routing(envelope.target, value, device, &mut out);
    }
    out
}

pub fn rack_overrides(song: Option<&CompiledSong>, tick: u32) -> RackOverrides {
    let mut out = RackOverrides::default();
    let Some(song) = song else {
        return out;
    };
    for lane in &song.rack_automation {
        if let Some(value) = lane_value(lane, tick) {
            apply_rack_routing(lane.target, value, &mut out);
        }
    }
    out
}

/// What the song is driving right now, resolved the way the audio path resolves it.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ShownAutomation {
    pub device: DeviceOverrides,
    pub strip: StripOverrides,
    pub rack: RackOverrides,
}

impl ShownAutomation {
    /// The value the song is driving `target` to at this playhead, if any.
    pub fn value_for(&self, target: AutomationTarget) -> Option<f32> {
        match target {
            AutomationTarget::Knob { knob, .. } => self.device.knob(knob),
            AutomationTarget::Volume { .. } => self.strip.volume,
            AutomationTarget::Pan { .. } => self.strip.pan,
            AutomationTarget::Swing { .. } => self.device.swing,
            AutomationTarget::Mute { .. } => self.strip.mute,
            AutomationTarget::Send { slot, .. } => {
                self.strip.sends.get(slot as usize).copied().flatten()
            }
            AutomationTarget::GlobalSend { slot, .. } => self
                .strip
                .global_sends
                .get(slot as usize)
                .copied()
                .flatten(),
            AutomationTarget::SendsPre { .. } => self.strip.sends_pre,
            AutomationTarget::EqBand { band, .. } => {
                self.strip.eq.get(band.index()).copied().flatten()
            }
            AutomationTarget::EqOn { .. } => self.strip.eq_on,
            AutomationTarget::EffectKnob { slot, knob, .. } => self
                .strip
                .slots
                .get(slot as usize)
                .and_then(|slot| slot.knobs.get(knob as usize))
                .copied()
                .flatten(),
            AutomationTarget::EffectSwitch { slot, which, .. } => self
                .strip
                .slots
                .get(slot as usize)
                .and_then(|slot| slot.switches.get(which as usize))
                .copied()
                .flatten(),
            AutomationTarget::EffectOn { slot, .. } => {
                self.strip.slots.get(slot as usize).and_then(|slot| slot.on)
            }
            AutomationTarget::Master => self.rack.master,
            AutomationTarget::Tempo => self.rack.tempo,
            AutomationTarget::RackEqBand { band } => {
                self.rack.eq.get(band.index()).copied().flatten()
            }
            AutomationTarget::RackEqOn => self.rack.eq_on,
            AutomationTarget::RackEffectKnob { slot, knob } => self
                .rack
                .slots
                .get(slot as usize)
                .and_then(|slot| slot.knobs.get(knob as usize))
                .copied()
                .flatten(),
            AutomationTarget::RackEffectSwitch { slot, which } => self
                .rack
                .slots
                .get(slot as usize)
                .and_then(|slot| slot.switches.get(which as usize))
                .copied()
                .flatten(),
            AutomationTarget::RackEffectOn { slot } => {
                self.rack.slots.get(slot as usize).and_then(|slot| slot.on)
            }
            AutomationTarget::Unknown => None,
        }
    }
}

/// Whether a live recording pass captures `target`, so an automated control takes the hand.
pub fn can_take_over(controls: &record::Controls, target: AutomationTarget) -> bool {
    if controls.phase != record::Phase::Recording || !target.is_automatable() {
        return false;
    }
    match target {
        AutomationTarget::Knob { device, .. }
        | AutomationTarget::Volume { device }
        | AutomationTarget::Pan { device }
        | AutomationTarget::Swing { device }
        | AutomationTarget::Mute { device }
        | AutomationTarget::Send { device, .. }
        | AutomationTarget::GlobalSend { device, .. }
        | AutomationTarget::SendsPre { device }
        | AutomationTarget::EqBand { device, .. }
        | AutomationTarget::EqOn { device }
        | AutomationTarget::EffectKnob { device, .. }
        | AutomationTarget::EffectSwitch { device, .. }
        | AutomationTarget::EffectOn { device, .. } => {
            controls.arms_for(device).auto && (controls.targets.song || controls.targets.clip)
        }
        AutomationTarget::Master
        | AutomationTarget::Tempo
        | AutomationTarget::RackEqBand { .. }
        | AutomationTarget::RackEqOn
        | AutomationTarget::RackEffectKnob { .. }
        | AutomationTarget::RackEffectSwitch { .. }
        | AutomationTarget::RackEffectOn { .. } => controls.rack_auto && controls.targets.song,
        AutomationTarget::Unknown => false,
    }
}

/// The selected device's and the rack's overrides at the current playhead, empty while stopped.
/// The audio path's own resolution is the rule, so the face and the sound cannot disagree.
pub fn shown_automation(rack: &Rack) -> ShownAutomation {
    if !rack.transport().is_playing() {
        return ShownAutomation::default();
    }
    let runtime = rack.song_runtime();
    let device = rack.device();
    let number = device.number;
    match runtime.source() {
        PlaybackSource::Song => {
            let tick = runtime.playhead_tick().min(u64::from(u32::MAX)) as u32;
            let compiled = runtime.compiled_snapshot();
            let envelopes = compiled
                .placement_at(number, tick / TICKS_PER_BAR)
                .map(|placement| placement.envelopes.as_slice())
                .unwrap_or(&[]);
            let clip = ClipContext {
                envelopes,
                tick: tick % TICKS_PER_BAR,
            };
            ShownAutomation {
                device: device_overrides(Some(&compiled), &clip, number, tick),
                strip: strip_overrides(Some(&compiled), &clip, number, tick),
                rack: rack_overrides(Some(&compiled), tick),
            }
        }
        PlaybackSource::Pattern => {
            let state = &device.state;
            let clip_tick = crate::arrangement::tick_of_step(
                state.position.load(std::sync::atomic::Ordering::Relaxed),
                state.pattern().grid,
            );
            let envelopes = state.clip_envelopes();
            let clip = ClipContext {
                envelopes: &envelopes[..],
                tick: clip_tick,
            };
            ShownAutomation {
                device: device_overrides(None, &clip, number, clip_tick),
                strip: strip_overrides(None, &clip, number, clip_tick),
                rack: RackOverrides::default(),
            }
        }
    }
}

/// Reference song tick for mixer playback automation: `None` when stopped or in pattern source.
pub fn playback_tick(source: PlaybackSource, playing: bool, tick: u64) -> Option<u32> {
    match source {
        PlaybackSource::Song if playing => Some(tick.min(u64::from(u32::MAX)) as u32),
        PlaybackSource::Song | PlaybackSource::Pattern => None,
    }
}

#[derive(Copy, Clone, Debug)]
struct TouchState {
    start: u32,
    last_tick: u32,
    last_value: f32,
    release_value: f32,
}

/// Automation recorder for a live song pass. One instance lives inside `record::Controller`.
#[derive(Default)]
pub struct Recorder {
    last: BTreeMap<AutomationTarget, f32>,
    touch: BTreeMap<AutomationTarget, TouchState>,
    latch: BTreeMap<AutomationTarget, f32>,
    clip_last: BTreeMap<(usize, AutomationTarget), f32>,
    clip_touch: BTreeMap<(usize, AutomationTarget), TouchState>,
    clip_latch: BTreeMap<(usize, AutomationTarget), f32>,
    replaced_song: BTreeMap<AutomationTarget, ()>,
    replaced_clip: BTreeMap<(usize, AutomationTarget), ()>,
}

impl Recorder {
    pub fn begin(&mut self, rack: &Rack) {
        self.last.clear();
        self.touch.clear();
        self.latch.clear();
        self.clip_last.clear();
        self.clip_touch.clear();
        self.clip_latch.clear();
        self.replaced_song.clear();
        self.replaced_clip.clear();
        for device in rack.devices() {
            for target in AutomationTarget::catalogue(Some((device.number, device.kind()))) {
                if let Some(value) = read_base(target, rack) {
                    self.last.insert(target, value);
                    self.clip_last.insert((device.number, target), value);
                }
            }
        }
        for target in AutomationTarget::catalogue(None) {
            if let Some(value) = read_rack_base(target, rack) {
                self.last.insert(target, value);
            }
        }
    }

    /// Sample the manual controls and write automation points into `arrangement`. Returns true when
    /// any lane changed.
    pub fn sample(
        &mut self,
        rack: &Rack,
        arrangement: &mut Arrangement,
        controls: &record::Controls,
        tick: u32,
        device_numbers: &[usize],
    ) -> bool {
        if !controls.targets.song {
            return false;
        }
        let mut changed = false;
        let snap_tick = |tick: u32| {
            if controls.snap {
                tick - tick % SONG_SNAP_TICKS
            } else {
                tick
            }
        };
        let mut candidates: Vec<(Option<usize>, AutomationTarget)> = Vec::new();
        for number in device_numbers {
            if controls.arms_for(*number).auto
                && let Some(device) = rack.device_by_number(*number)
            {
                for target in AutomationTarget::catalogue(Some((*number, device.kind()))) {
                    candidates.push((Some(*number), target));
                }
            }
        }
        if controls.rack_auto {
            for target in AutomationTarget::catalogue(None) {
                candidates.push((None, target));
            }
        }
        for (device, target) in candidates {
            let Some(value) = (match device {
                Some(_) => read_base(target, rack),
                None => read_rack_base(target, rack),
            }) else {
                continue;
            };
            let value = value.clamp(0.0, 1.0);
            let previous = self.last.get(&target).copied().unwrap_or(value);
            if (value - previous).abs() <= 1e-5 {
                continue;
            }
            self.last.insert(target, value);
            let at = snap_tick(tick);
            let is_switch = matches!(target.value_kind(), ValueKind::Switch);
            let curve = if is_switch {
                Curve::Hold
            } else {
                Curve::Linear
            };
            let write_value = if is_switch {
                switch_value(value)
            } else {
                value
            };
            let lanes = match device {
                Some(number) => {
                    if !device_numbers.contains(&number) {
                        continue;
                    }
                    &mut arrangement.track_mut_or_insert(number).automation
                }
                None => &mut arrangement.rack_automation,
            };
            let lane = match lanes.iter_mut().find(|lane| lane.target == target) {
                Some(lane) => lane,
                None => {
                    lanes.push(AutomationLane::new(target));
                    lanes.last_mut().expect("just pushed")
                }
            };
            if matches!(controls.mode, crate::record::RecordMode::Replace)
                && !self.replaced_song.contains_key(&target)
            {
                lane.points.clear();
                self.replaced_song.insert(target, ());
            }
            if matches!(controls.auto_mode, AutoMode::Latch) {
                set_point(&mut lane.points, at, write_value, curve);
                self.latch.insert(target, write_value);
                changed = true;
            } else {
                let state = self.touch.get(&target).copied();
                if is_switch {
                    set_point(&mut lane.points, at, write_value, Curve::Hold);
                    self.touch.remove(&target);
                    changed = true;
                } else if let Some(mut touch) = state {
                    remove_points_between(&mut lane.points, touch.start, at);
                    set_point(&mut lane.points, at, write_value, Curve::Linear);
                    touch.last_tick = at;
                    touch.last_value = write_value;
                    self.touch.insert(target, touch);
                    changed = true;
                } else {
                    let release_value = lane
                        .points
                        .iter()
                        .rev()
                        .find(|p| p.tick < at)
                        .map(|p| p.value)
                        .unwrap_or(previous);
                    remove_points_between(&mut lane.points, at, at);
                    set_point(&mut lane.points, at, write_value, Curve::Linear);
                    self.touch.insert(
                        target,
                        TouchState {
                            start: at,
                            last_tick: at,
                            last_value: write_value,
                            release_value,
                        },
                    );
                    changed = true;
                }
            }
        }
        // Touch release after the hold window or at a bar boundary.
        let released: Vec<AutomationTarget> = self
            .touch
            .iter()
            .filter(|(_, touch)| tick.saturating_sub(touch.last_tick) >= TOUCH_HOLD_TICKS)
            .map(|(target, _)| *target)
            .collect();
        for target in released {
            let Some(touch) = self.touch.remove(&target) else {
                continue;
            };
            let device = target.device();
            let lanes = match device {
                Some(number) => &mut arrangement.track_mut_or_insert(number).automation,
                None => &mut arrangement.rack_automation,
            };
            if let Some(lane) = lanes.iter_mut().find(|lane| lane.target == target) {
                let release_tick = snap_tick(tick);
                set_point(
                    &mut lane.points,
                    release_tick,
                    touch.release_value,
                    Curve::Linear,
                );
                changed = true;
            }
        }
        changed
    }
}

impl Recorder {
    /// Sample clip-targeted automation into `(device, selected bank slot) -> envelopes`.
    /// `clock` is the playback tick in either source; each point is folded into `0..TICKS_PER_BAR`.
    pub fn sample_clip(
        &mut self,
        rack: &Rack,
        controls: &record::Controls,
        clock: Option<u32>,
        device_numbers: &[usize],
        clip_maps: &mut BTreeMap<(usize, usize), Vec<ClipEnvelope>>,
        changed_devices: &mut Vec<usize>,
    ) -> bool {
        if !controls.targets.clip {
            return false;
        }
        let mut changed = false;
        for number in device_numbers {
            if !controls.arms_for(*number).auto {
                continue;
            }
            let Some(device) = rack.device_by_number(*number) else {
                continue;
            };
            let slot = device.bank.current();
            let grid = device.state.pattern().grid;
            let cell_ticks = crate::arrangement::ticks_per_cell(grid);
            let snap_tick = |tick: u32| -> u32 {
                let bar_tick = tick % TICKS_PER_BAR;
                let snapped = if controls.snap && cell_ticks > 0 {
                    bar_tick - bar_tick % cell_ticks
                } else {
                    bar_tick
                };
                snapped % TICKS_PER_BAR
            };
            let device_clock = clock.unwrap_or_else(|| {
                crate::arrangement::tick_of_step(
                    device
                        .state
                        .position
                        .load(std::sync::atomic::Ordering::Relaxed),
                    grid,
                )
            });
            let mut any_device = false;
            for target in AutomationTarget::catalogue(Some((*number, device.kind()))) {
                let Some(value) = read_base(target, rack) else {
                    continue;
                };
                let value = value.clamp(0.0, 1.0);
                let key = (*number, target);
                let previous = self.clip_last.get(&key).copied().unwrap_or(value);
                if (value - previous).abs() <= 1e-5 {
                    continue;
                }
                self.clip_last.insert(key, value);
                let at = snap_tick(device_clock);
                let is_switch = matches!(target.value_kind(), ValueKind::Switch);
                let write_value = if is_switch {
                    switch_value(value)
                } else {
                    value
                };
                let envelopes = clip_maps.entry((*number, slot)).or_default();
                let envelope = match envelopes.iter_mut().find(|e| e.target == target) {
                    Some(envelope) => envelope,
                    None => {
                        envelopes.push(ClipEnvelope::new(target));
                        envelopes.last_mut().expect("just pushed")
                    }
                };
                if matches!(controls.mode, crate::record::RecordMode::Replace)
                    && !self.replaced_clip.contains_key(&key)
                {
                    envelope.points.clear();
                    self.replaced_clip.insert(key, ());
                }
                if matches!(controls.auto_mode, AutoMode::Latch) {
                    set_point(
                        &mut envelope.points,
                        at,
                        write_value,
                        if is_switch {
                            Curve::Hold
                        } else {
                            Curve::Linear
                        },
                    );
                    self.clip_latch.insert(key, write_value);
                    any_device = true;
                } else if is_switch {
                    set_point(&mut envelope.points, at, write_value, Curve::Hold);
                    self.clip_touch.remove(&key);
                    any_device = true;
                } else if let Some(mut touch) = self.clip_touch.get(&key).copied() {
                    remove_points_between(&mut envelope.points, touch.start, at);
                    set_point(&mut envelope.points, at, write_value, Curve::Linear);
                    touch.last_tick = device_clock;
                    touch.last_value = write_value;
                    self.clip_touch.insert(key, touch);
                    any_device = true;
                } else {
                    let release_value = envelope
                        .points
                        .iter()
                        .rev()
                        .find(|p| p.tick < at)
                        .map(|p| p.value)
                        .unwrap_or(previous);
                    remove_points_between(&mut envelope.points, at, at);
                    set_point(&mut envelope.points, at, write_value, Curve::Linear);
                    self.clip_touch.insert(
                        key,
                        TouchState {
                            start: at,
                            last_tick: device_clock,
                            last_value: write_value,
                            release_value,
                        },
                    );
                    any_device = true;
                }
            }
            // Touch release for this device's active clip touches.
            let released: Vec<(usize, AutomationTarget)> = self
                .clip_touch
                .iter()
                .filter(|((dev, _), touch)| {
                    *dev == *number
                        && device_clock.saturating_sub(touch.last_tick) >= TOUCH_HOLD_TICKS
                })
                .map(|(key, _)| *key)
                .collect();
            for key in released {
                let Some(touch) = self.clip_touch.remove(&key) else {
                    continue;
                };
                let envelopes = clip_maps.entry((*number, slot)).or_default();
                if let Some(envelope) = envelopes.iter_mut().find(|e| e.target == key.1) {
                    set_point(
                        &mut envelope.points,
                        snap_tick(device_clock),
                        touch.release_value,
                        Curve::Linear,
                    );
                    any_device = true;
                }
            }
            if any_device {
                changed = true;
                if !changed_devices.contains(number) {
                    changed_devices.push(*number);
                }
            }
        }
        changed
    }
}

/// Drop lanes on an arrangement that no longer match its devices (used by Replace resets).
pub fn sanitize_arrangement(arrangement: &mut Arrangement, live_numbers: &[usize]) {
    for track in &mut arrangement.tracks {
        let device = track.device;
        sanitize_lanes(&mut track.automation, Some(device), live_numbers);
    }
    sanitize_lanes(&mut arrangement.rack_automation, None, live_numbers);
}
