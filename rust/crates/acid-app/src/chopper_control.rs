//! The CHOPPER's four own controls: `SPEED`, `REPEAT RANDOM`, `AMOUNT` and `STRETCH`.
//!
//! One catalogue for the controls that are the chopper's and not the 303's: the seventh tone cell's `SPEED` detent, the
//! `REPEAT RANDOM` and `STRETCH` keys and the `AMOUNT` dial in the performance band. The labels, the readouts, the help
//! and the state read/write live here, so the face and the performance map cannot disagree about which control is which.
//!
//! The catalogue order is the saved-target byte order, not the face order: `Stretch` is appended after `Amount` so the
//! saved bytes for `Speed`, `RepeatRandom` and `Amount` keep their meaning.
//!
//! `QUALITY` is a face-only two-state control beside `STRETCH`, not a `ChopperControl`: it has its own small catalogue
//! for its captions, state read/write and tips, and no learn target or saved-target byte.

use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::state::SharedState;
use crate::ui::tips;

/// The three captions the `SPEED` stepper shows, in detent order: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
pub const SPEED_CAPTIONS: [&str; 3] = ["HALF", "NORM", "DOUBLE"];

/// The `SPEED` detent nearest a control position.
pub fn speed_step(position: f32) -> usize {
    (position.clamp(0.0, 1.0) * 2.0).round() as usize
}

/// The position of a `SPEED` detent, `0..3`, in `0.0..=1.0`.
pub fn speed_position(step: usize) -> f32 {
    step.min(SPEED_CAPTIONS.len() - 1) as f32 / 2.0
}

/// The caption of the `SPEED` detent at `position`: `HALF`, `NORM` or `DOUBLE`.
pub fn speed_caption(position: f32) -> &'static str {
    SPEED_CAPTIONS[speed_step(position)]
}

/// The CHOPPER's stretch `QUALITY` key: `HI-Q` (prepared Signalsmith Stretch) or `LIVE` (per-voice WSOLA).
///
/// A face-only catalogue, not a `ChopperControl`: it has no learn target and no saved-target byte. The order is `HiQ`,
/// then `Live`, and every decision over it is written out with no wildcard arm.
#[derive(Copy, Clone, Debug)]
pub enum ChopperQuality {
    /// Prepared Signalsmith Stretch on the UI thread: the existing `STRETCH` sound and fallback.
    HiQ,
    /// Per-voice WSOLA in the audio callback: live tempo and controls on a sounding slice.
    Live,
}

impl ChopperQuality {
    /// Every quality, in face order: `HI-Q`, then `LIVE`.
    pub const ALL: [ChopperQuality; 2] = [ChopperQuality::HiQ, ChopperQuality::Live];

    /// Where this quality sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|quality| {
                matches!(
                    (quality, self),
                    (ChopperQuality::HiQ, ChopperQuality::HiQ)
                        | (ChopperQuality::Live, ChopperQuality::Live)
                )
            })
            .expect("every quality is in ALL")
    }

    /// The quality at a catalogue index, clamped into the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The caption printed on the key: `HI-Q` or `LIVE`.
    pub fn label(self) -> &'static str {
        match self {
            ChopperQuality::HiQ => "HI-Q",
            ChopperQuality::Live => "LIVE",
        }
    }

    /// Its hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            ChopperQuality::HiQ => tips::Control::ChopperQualityHiQ,
            ChopperQuality::Live => tips::Control::ChopperQualityLive,
        }
    }

    /// The quality the shared state currently holds: `HI-Q` unless `LIVE` is selected.
    pub fn read(shared: &SharedState) -> Self {
        if shared.chopper_live() {
            ChopperQuality::Live
        } else {
            ChopperQuality::HiQ
        }
    }

    /// Publish this quality to the atomic that owns it.
    pub fn publish(self, shared: &SharedState) {
        match self {
            ChopperQuality::HiQ => shared.set_chopper_live(false),
            ChopperQuality::Live => shared.set_chopper_live(true),
        }
    }

    /// The other quality: what a click switches to.
    pub fn other(self) -> Self {
        match self {
            ChopperQuality::HiQ => ChopperQuality::Live,
            ChopperQuality::Live => ChopperQuality::HiQ,
        }
    }
}

/// Whether a control position reads as `ON`: the midpoint of the travel is the switch's crossover.
fn on(position: f32) -> bool {
    position >= 0.5
}

/// One chopper control.
///
/// A catalogue, with its order derived and every `match` over it written out: a new control would fail to compile
/// where a decision is owed — what it is called, what its help says, and how it reads and writes the machine's state.
/// `ALL` is the saved-target order, not the face order; `Stretch` is appended so earlier bytes keep their meaning.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChopperControl {
    /// The three-detent `SPEED` stepper: the break plays at half, normal or double rate.
    Speed,
    /// The `REPEAT RANDOM` toggle key: re-rolls the slice triggers at each bar wrap.
    RepeatRandom,
    /// The `AMOUNT` dial: the per-step probability `REPEAT RANDOM` mutates a step.
    Amount,
    /// The `STRETCH` toggle key: pitch-preserving duration change instead of tape-style repitching.
    Stretch,
}

impl ChopperControl {
    /// Every chopper control, in saved-target order (`Stretch` appended after `Amount`).
    pub const ALL: [ChopperControl; 4] = [
        ChopperControl::Speed,
        ChopperControl::RepeatRandom,
        ChopperControl::Amount,
        ChopperControl::Stretch,
    ];

    /// Where this control sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every chopper control is in ALL")
    }

    /// The control at a catalogue index, clamped into the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The caption printed on the face: the stepper's, the key's or the dial's.
    pub fn label(self) -> &'static str {
        match self {
            ChopperControl::Speed => "SPEED",
            ChopperControl::RepeatRandom => "REPEAT RANDOM",
            ChopperControl::Amount => "AMOUNT",
            ChopperControl::Stretch => "STRETCH",
        }
    }

    /// Its hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            ChopperControl::Speed => tips::Control::ChopperSpeed,
            ChopperControl::RepeatRandom => tips::Control::RepeatRandom,
            ChopperControl::Amount => tips::Control::ChopperAmount,
            ChopperControl::Stretch => tips::Control::ChopperStretch,
        }
    }

    /// The performance target this control teaches on `device`.
    pub fn learn_target(self, device: DeviceScope) -> PerformanceTarget {
        PerformanceTarget::Chopper {
            device,
            control: self,
        }
    }

    /// The control's current position on the machine's shared state, in `0.0..=1.0`.
    pub fn read(self, shared: &SharedState) -> f32 {
        match self {
            ChopperControl::Speed => speed_position(usize::from(shared.chopper_speed())),
            ChopperControl::RepeatRandom => {
                if shared.repeat_random() {
                    1.0
                } else {
                    0.0
                }
            }
            ChopperControl::Amount => shared.chopper_amount(),
            ChopperControl::Stretch => {
                if shared.chopper_stretch() {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    /// Publish a control position to the atomic this control owns.
    pub fn publish(self, shared: &SharedState, position: f32) {
        match self {
            ChopperControl::Speed => shared.set_chopper_speed(speed_step(position) as u8),
            ChopperControl::RepeatRandom => shared.set_repeat_random(on(position)),
            ChopperControl::Amount => shared.set_chopper_amount(position),
            ChopperControl::Stretch => shared.set_chopper_stretch(on(position)),
        }
    }

    /// The tooltip's value text and, for `SPEED`, the caption its well shows, in the units a player reads.
    pub fn value_text(self, position: f32) -> String {
        let position = position.clamp(0.0, 1.0);
        match self {
            ChopperControl::Speed => speed_caption(position).to_string(),
            ChopperControl::RepeatRandom => {
                if on(position) {
                    "ON".to_string()
                } else {
                    "OFF".to_string()
                }
            }
            ChopperControl::Amount => format!("{:.0}%", position * 100.0),
            ChopperControl::Stretch => {
                if on(position) {
                    "ON".to_string()
                } else {
                    "OFF".to_string()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;

    #[test]
    fn every_control_is_in_all_once_and_its_index_is_derived() {
        assert_eq!(ChopperControl::ALL.len(), 4);
        for (index, control) in ChopperControl::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(ChopperControl::from_index(index), control);
        }
        assert_eq!(
            ChopperControl::from_index(usize::MAX),
            *ChopperControl::ALL.last().expect("four controls")
        );
    }

    #[test]
    fn every_control_has_unique_ascii_labels_and_tips() {
        let labels: Vec<&str> = ChopperControl::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["SPEED", "REPEAT RANDOM", "AMOUNT", "STRETCH"]);
        let mut titles: Vec<&str> = Vec::new();
        for control in ChopperControl::ALL {
            let label = control.label();
            assert!(label.is_ascii(), "{control:?} label is not ASCII");
            let tip = control.tip().tip();
            assert_eq!(
                tip.title, label,
                "{control:?} tip title is not its face label"
            );
            assert!(tip.title.is_ascii(), "{control:?} tip title is not ASCII");
            assert!(tip.what.is_ascii(), "{control:?} tip text is not ASCII");
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{control:?} says too little"
            );
            assert!(!titles.contains(&tip.title), "duplicate title {label:?}");
            titles.push(tip.title);
        }
        assert_eq!(titles.len(), ChopperControl::ALL.len());
    }

    #[test]
    fn speed_detents_map_between_positions_and_ascii_captions() {
        assert_eq!(SPEED_CAPTIONS, ["HALF", "NORM", "DOUBLE"]);
        for (step, caption) in SPEED_CAPTIONS.into_iter().enumerate() {
            let position = speed_position(step);
            assert_eq!(speed_step(position), step);
            assert_eq!(speed_caption(position), caption);
            assert_eq!(
                ChopperControl::Speed.value_text(position),
                caption,
                "the SPEED well reads {caption}"
            );
        }
        assert_eq!(speed_step(0.0), 0);
        assert_eq!(speed_step(0.5), 1, "NORM is the middle detent");
        assert_eq!(speed_step(1.0), 2);
        assert!(
            SPEED_CAPTIONS.iter().all(|caption| caption.is_ascii()),
            "the SPEED captions use no font glyph"
        );
    }

    #[test]
    fn each_control_reads_and_publishes_its_state() {
        let shared = SharedState::for_kind(DeviceKind::Chopper);

        assert_eq!(
            ChopperControl::Speed.read(&shared),
            speed_position(usize::from(crate::state::DEFAULT_CHOPPER_SPEED)),
            "SPEED launches at NORM"
        );
        ChopperControl::Speed.publish(&shared, speed_position(2));
        assert_eq!(shared.chopper_speed(), 2);

        assert_eq!(ChopperControl::RepeatRandom.read(&shared), 0.0);
        ChopperControl::RepeatRandom.publish(&shared, 1.0);
        assert!(shared.repeat_random());
        ChopperControl::RepeatRandom.publish(&shared, 0.0);
        assert!(!shared.repeat_random());

        assert_eq!(
            ChopperControl::Amount.read(&shared),
            crate::state::DEFAULT_CHOPPER_AMOUNT
        );
        ChopperControl::Amount.publish(&shared, 0.6);
        assert!((shared.chopper_amount() - 0.6).abs() < 1e-6);
        assert_eq!(ChopperControl::Amount.value_text(0.25), "25%");

        assert_eq!(ChopperControl::Stretch.read(&shared), 0.0);
        ChopperControl::Stretch.publish(&shared, 1.0);
        assert!(shared.chopper_stretch());
        ChopperControl::Stretch.publish(&shared, 0.0);
        assert!(!shared.chopper_stretch());
        assert_eq!(ChopperControl::Stretch.value_text(0.0), "OFF");
        assert_eq!(ChopperControl::Stretch.value_text(1.0), "ON");
    }

    #[test]
    fn learn_target_pairs_each_control_with_its_device() {
        let device = DeviceScope::Device(2);
        for control in ChopperControl::ALL {
            assert_eq!(
                control.learn_target(device),
                PerformanceTarget::Chopper { device, control }
            );
        }
        assert_eq!(
            ChopperControl::Speed.learn_target(DeviceScope::Focused),
            PerformanceTarget::Chopper {
                device: DeviceScope::Focused,
                control: ChopperControl::Speed,
            }
        );
    }

    #[test]
    fn quality_catalogue_has_two_ascii_captions() {
        let labels: Vec<&str> = ChopperQuality::ALL.iter().map(|q| q.label()).collect();
        assert_eq!(labels, ["HI-Q", "LIVE"]);
        for (index, quality) in ChopperQuality::ALL.into_iter().enumerate() {
            assert!(quality.label().is_ascii(), "{quality:?} label is not ASCII");
            assert_eq!(quality.index(), index);
            assert!(
                matches!(
                    (quality, ChopperQuality::from_index(index)),
                    (ChopperQuality::HiQ, ChopperQuality::HiQ)
                        | (ChopperQuality::Live, ChopperQuality::Live)
                ),
                "{quality:?} round-trips through its index"
            );
        }
        assert!(
            matches!(ChopperQuality::from_index(usize::MAX), ChopperQuality::Live),
            "a past-the-end index clamps to the last quality"
        );
    }

    #[test]
    fn quality_reads_and_publishes_the_state() {
        let shared = SharedState::for_kind(DeviceKind::Chopper);
        assert!(
            matches!(ChopperQuality::read(&shared), ChopperQuality::HiQ),
            "quality launches on HI-Q"
        );
        assert!(!shared.chopper_live());

        ChopperQuality::Live.publish(&shared);
        assert!(shared.chopper_live(), "publishing LIVE sets the flag");
        assert!(matches!(
            ChopperQuality::read(&shared),
            ChopperQuality::Live
        ));

        ChopperQuality::HiQ.publish(&shared);
        assert!(!shared.chopper_live(), "publishing HI-Q clears the flag");
        assert!(matches!(ChopperQuality::read(&shared), ChopperQuality::HiQ));

        assert!(
            matches!(ChopperQuality::HiQ.other(), ChopperQuality::Live),
            "HI-Q's other state is LIVE"
        );
        assert!(
            matches!(ChopperQuality::Live.other(), ChopperQuality::HiQ),
            "LIVE's other state is HI-Q"
        );
    }

    #[test]
    fn quality_is_not_a_learnable_chopper_control() {
        let labels: Vec<&str> = ChopperControl::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["SPEED", "REPEAT RANDOM", "AMOUNT", "STRETCH"]);
        for quality in ChopperQuality::ALL {
            assert!(
                !labels.contains(&quality.label()),
                "{quality:?} is not a learnable chopper control"
            );
        }
    }
}
