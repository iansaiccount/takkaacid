//! The four amp-envelope controls, as one catalogue.
//!
//! These are the sampler, poly-sampler and FM row under the tone row; acid and drums never draw them. The catalogue owns
//! the caption, physical value text, the state read/publish and the tooltip, so the face, the performance map and the
//! guide cannot disagree about which control is which.

use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::state::SharedState;
use crate::ui::tips;

/// One amp-envelope control, in face order.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum AmpEnvControl {
    Attack,
    Decay,
    Sustain,
    Release,
}

impl AmpEnvControl {
    /// Every amp-envelope control, in the order the face draws them.
    pub const ALL: [AmpEnvControl; 4] = [
        AmpEnvControl::Attack,
        AmpEnvControl::Decay,
        AmpEnvControl::Sustain,
        AmpEnvControl::Release,
    ];

    /// Where this control sits in [`Self::ALL`], and in `PanelState::amp_env`.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every amp-envelope control is in ALL")
    }

    /// The short silkscreen caption.
    pub fn caption(self) -> &'static str {
        match self {
            AmpEnvControl::Attack => "ATTACK",
            AmpEnvControl::Decay => "DECAY",
            AmpEnvControl::Sustain => "SUSTAIN",
            AmpEnvControl::Release => "RELEASE",
        }
    }

    /// The control's hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            AmpEnvControl::Attack => tips::Control::AmpAttack,
            AmpEnvControl::Decay => tips::Control::AmpDecay,
            AmpEnvControl::Sustain => tips::Control::AmpSustain,
            AmpEnvControl::Release => tips::Control::AmpRelease,
        }
    }

    /// The tooltip's value text, in the units a player reads.
    pub fn value_text(self, position: f32) -> String {
        let position = position.clamp(0.0, 1.0);
        match self {
            AmpEnvControl::Attack | AmpEnvControl::Release => {
                ms_text(acid_core::param::amp_env_ms(position))
            }
            AmpEnvControl::Decay => {
                format!("{:.2} s", acid_core::param::decay_seconds(position))
            }
            AmpEnvControl::Sustain => format!("{:.0}%", position * 100.0),
        }
    }

    /// The current position on the machine's shared state.
    pub fn read(self, shared: &SharedState) -> f32 {
        shared.amp_env_control(self)
    }

    /// Publish a position to the atomic this control owns.
    pub fn publish(self, shared: &SharedState, position: f32) {
        shared.set_amp_env_control(self, position);
    }

    /// The control at a catalogue index, clamped to the last entry.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The explicit device target this control teaches.
    pub const fn learn_target(self, device: DeviceScope) -> PerformanceTarget {
        PerformanceTarget::AmpEnv {
            device,
            control: self,
        }
    }
}

fn ms_text(ms: f32) -> String {
    if ms >= 1000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else if ms >= 10.0 {
        format!("{:.0} ms", ms)
    } else {
        format!("{:.1} ms", ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_lists_every_control_once_in_face_order() {
        assert_eq!(
            AmpEnvControl::ALL.map(AmpEnvControl::caption),
            ["ATTACK", "DECAY", "SUSTAIN", "RELEASE"]
        );
        for (index, control) in AmpEnvControl::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), index);
            assert!(control.caption().is_ascii());
        }
    }

    #[test]
    fn the_value_text_shows_the_time_and_percent_units() {
        assert_eq!(AmpEnvControl::Attack.value_text(0.0), "0.0 ms");
        assert_eq!(AmpEnvControl::Release.value_text(1.0), "2.00 s");
        assert_eq!(
            AmpEnvControl::Decay.value_text(0.0),
            format!("{:.2} s", acid_core::param::decay_seconds(0.0))
        );
        assert_eq!(AmpEnvControl::Sustain.value_text(0.35), "35%");
        assert_eq!(
            AmpEnvControl::Decay
                .value_text(acid_core::adsr::AmpEnvSettings::sampler_launch().decay),
            "0.13 s"
        );
    }

    #[test]
    fn each_control_has_its_own_distinct_tooltip_title() {
        let mut titles: Vec<&str> = AmpEnvControl::ALL
            .into_iter()
            .map(|control| control.tip().tip().title)
            .collect();
        titles.sort_unstable();
        let count = titles.len();
        titles.dedup();
        assert_eq!(titles.len(), count, "two amp controls share a title");
        for control in AmpEnvControl::ALL {
            let tip = control.tip().tip();
            assert!(tip.title.is_ascii());
            assert!(tip.what.is_ascii());
        }
    }
}
