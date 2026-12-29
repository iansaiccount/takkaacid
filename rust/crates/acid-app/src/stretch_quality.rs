//! The shared `HI-Q`/`LIVE` stretch quality catalogue for the CHOPPER and the three pitched sample players.
//!
//! One two-state axis owns the captions, the toggle and the reading/writing of [`SharedState::stretch_live`]; the
//! family-specific hover help stays in `ui::tips::Control`, where `chopper_control::quality_tip` and
//! `sample_stretch_control::quality_tip` map a quality to the words of its own face. Every decision over the enum is
//! written out, with no wildcard arm, and nothing compares two qualities with `==`.

use crate::state::SharedState;

/// The stretch quality of a device: the spectral or prepared `HI-Q` engine, or the live `LIVE` WSOLA engine.
///
/// The order is `HiQ`, then `Live`, matching the face's reading order; `ALL` is the catalogue and no control stores its
/// position.
#[derive(Copy, Clone, Debug)]
pub enum StretchQuality {
    /// `HI-Q`: the spectral engine on a sample player, or the prepared Signalsmith rendition on the CHOPPER.
    HiQ,
    /// `LIVE`: per-voice WSOLA in the audio callback, which follows live tempo and controls on a sounding note.
    Live,
}

impl StretchQuality {
    /// Every quality, in face order: `HI-Q`, then `LIVE`.
    pub const ALL: [StretchQuality; 2] = [StretchQuality::HiQ, StretchQuality::Live];

    /// The caption printed on the key: `HI-Q` or `LIVE`.
    pub fn label(self) -> &'static str {
        match self {
            StretchQuality::HiQ => "HI-Q",
            StretchQuality::Live => "LIVE",
        }
    }

    /// The other quality: what a click switches to.
    pub fn other(self) -> Self {
        match self {
            StretchQuality::HiQ => StretchQuality::Live,
            StretchQuality::Live => StretchQuality::HiQ,
        }
    }

    /// The quality the shared state currently holds: `HI-Q` unless `LIVE` is selected.
    pub fn read(shared: &SharedState) -> Self {
        if shared.stretch_live() {
            StretchQuality::Live
        } else {
            StretchQuality::HiQ
        }
    }

    /// Publish this quality to the one atomic that owns it.
    pub fn publish(self, shared: &SharedState) {
        match self {
            StretchQuality::HiQ => shared.set_stretch_live(false),
            StretchQuality::Live => shared.set_stretch_live(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;

    #[test]
    fn all_has_two_ascii_labels() {
        let labels: Vec<&str> = StretchQuality::ALL
            .iter()
            .map(|quality| quality.label())
            .collect();
        assert_eq!(labels, ["HI-Q", "LIVE"]);
        for quality in StretchQuality::ALL {
            assert!(quality.label().is_ascii(), "{quality:?} label is not ASCII");
        }
    }

    #[test]
    fn launch_quality_is_hi_q_for_chopper_and_live_for_sample_players() {
        for kind in DeviceKind::ALL {
            let shared = SharedState::for_kind(kind);
            let live = match kind {
                DeviceKind::Sampler | DeviceKind::PolySampler | DeviceKind::RePlayer => true,
                DeviceKind::Chopper
                | DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy => false,
                DeviceKind::Corgy => false,
            };
            assert_eq!(shared.stretch_live(), live, "{kind:?} launch quality");
            match StretchQuality::read(&shared) {
                StretchQuality::Live => assert!(live, "{kind:?} launches LIVE"),
                StretchQuality::HiQ => assert!(!live, "{kind:?} launches HI-Q"),
            }
        }
    }

    #[test]
    fn read_publish_and_other_use_the_shared_flag() {
        let shared = SharedState::for_kind(DeviceKind::Sampler);
        assert!(matches!(
            StretchQuality::read(&shared),
            StretchQuality::Live
        ));

        StretchQuality::HiQ.publish(&shared);
        assert!(!shared.stretch_live(), "publishing HI-Q clears the flag");
        assert!(matches!(StretchQuality::read(&shared), StretchQuality::HiQ));

        StretchQuality::Live.publish(&shared);
        assert!(shared.stretch_live(), "publishing LIVE sets the flag");
        assert!(matches!(
            StretchQuality::read(&shared),
            StretchQuality::Live
        ));

        assert!(
            matches!(StretchQuality::HiQ.other(), StretchQuality::Live),
            "HI-Q's other state is LIVE"
        );
        assert!(
            matches!(StretchQuality::Live.other(), StretchQuality::HiQ),
            "LIVE's other state is HI-Q"
        );
    }

    #[test]
    fn chopper_wrappers_read_and_write_the_shared_field() {
        let shared = SharedState::for_kind(DeviceKind::Chopper);
        assert!(!shared.stretch_live(), "the CHOPPER launches HI-Q");
        assert!(!shared.chopper_live());

        StretchQuality::Live.publish(&shared);
        assert!(shared.stretch_live());
        assert!(shared.chopper_live(), "chopper_live reads the shared field");

        shared.set_chopper_live(false);
        assert!(!shared.stretch_live());
        shared.set_stretch_live(true);
        assert!(
            shared.chopper_live(),
            "set_chopper_live writes the shared field"
        );
    }
}
