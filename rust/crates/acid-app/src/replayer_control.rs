//! The RE-PLAYER's three performance controls: the `START` dial and the `REPITCH` and `RESTART` switches.

use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::ui::tips;

/// One performance control of the RE-PLAYER face, in the order the face draws them.
///
/// A catalogue, with its order derived and every `match` over it written out: a fourth control would fail to compile in
/// the places that decide what it is — whether it is a dial and what its help says.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum RePlayerControl {
    /// The start-offset dial, in seconds of the loaded sample.
    Start,
    /// The repitch switch: whether key pitch changes playback speed.
    Repitch,
    /// The restart switch: whether a new note returns to `START`.
    Restart,
}

impl RePlayerControl {
    /// Every control of the RE-PLAYER face, in the order the face draws them.
    pub const ALL: [RePlayerControl; 3] = [
        RePlayerControl::Start,
        RePlayerControl::Repitch,
        RePlayerControl::Restart,
    ];

    /// Where this control sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every control is in ALL")
    }

    /// The control at a saved index, clamped into the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The caption printed on the face: the dial's caption and the two switches' labels.
    pub fn label(self) -> &'static str {
        match self {
            RePlayerControl::Start => "START",
            RePlayerControl::Repitch => "REPITCH",
            RePlayerControl::Restart => "RESTART",
        }
    }

    /// Whether this control is a dial. Written out, so a control added here says what it is.
    pub fn is_dial(self) -> bool {
        match self {
            RePlayerControl::Start => true,
            RePlayerControl::Repitch | RePlayerControl::Restart => false,
        }
    }

    /// Its hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            RePlayerControl::Start => tips::Control::RePlayerStart,
            RePlayerControl::Repitch => tips::Control::RePlayerRepitch,
            RePlayerControl::Restart => tips::Control::RePlayerRestart,
        }
    }

    /// The performance target this control teaches on `device`.
    pub fn learn_target(self, device: DeviceScope) -> PerformanceTarget {
        PerformanceTarget::RePlayer {
            device,
            control: self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::performance::{DeviceScope, PerformanceTarget};

    #[test]
    fn every_control_is_in_all_once_and_its_index_is_derived() {
        assert_eq!(RePlayerControl::ALL.len(), 3);
        for (index, control) in RePlayerControl::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(RePlayerControl::from_index(index), control);
        }
        assert_eq!(
            RePlayerControl::from_index(usize::MAX),
            *RePlayerControl::ALL.last().expect("three controls")
        );
    }

    #[test]
    fn every_control_has_unique_ascii_labels_and_tips() {
        let labels: Vec<&str> = RePlayerControl::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["START", "REPITCH", "RESTART"]);
        let mut titles: Vec<&str> = Vec::new();
        for control in RePlayerControl::ALL {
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
        assert_eq!(titles.len(), RePlayerControl::ALL.len());
    }

    #[test]
    fn start_is_a_dial_and_the_switches_are_not() {
        assert!(RePlayerControl::Start.is_dial());
        assert!(!RePlayerControl::Repitch.is_dial());
        assert!(!RePlayerControl::Restart.is_dial());
    }

    #[test]
    fn learn_target_pairs_each_control_with_its_device() {
        let device = DeviceScope::Device(2);
        for control in RePlayerControl::ALL {
            assert_eq!(
                control.learn_target(device),
                PerformanceTarget::RePlayer { device, control }
            );
        }
        assert_eq!(
            RePlayerControl::Start.learn_target(DeviceScope::Focused),
            PerformanceTarget::RePlayer {
                device: DeviceScope::Focused,
                control: RePlayerControl::Start,
            }
        );
    }
}
