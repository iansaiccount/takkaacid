//! The pitched sample players' shared `STRETCH` key: `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`.
//!
//! One control concept for all three faces: the mode key caption (`TAPE` while off, `STRETCH` while on), its hover help,
//! the one shared state flag it reads and publishes, the one device-scoped learn target it teaches, and a stable face id
//! per kind. The faces and the performance map therefore cannot disagree about which control is which. The sibling
//! `QUALITY` key's tips and face ids live here too, though its captions and state live in the shared `StretchQuality`
//! catalogue.

use crate::device::DeviceKind;
use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::state::SharedState;
use crate::stretch_quality::StretchQuality;
use crate::ui::tips;

/// The caption printed on the face while the key is off (tape-style playback).
pub const LABEL_TAPE: &str = "TAPE";

/// The caption printed on the face while the key is on (pitch-preserving stretch).
pub const LABEL_STRETCH: &str = "STRETCH";

/// The caption printed on the face for the shared mode key: `TAPE` while off, `STRETCH` while lit.
///
/// The mapping and learn browser uses [`target_label`] (`STRETCH MODE`) instead, so it does not collide with
/// `CHOPPER`'s `STRETCH` key.
pub fn label(on: bool) -> &'static str {
    if on { LABEL_STRETCH } else { LABEL_TAPE }
}

/// The mapping and learn browser's label for the shared `STRETCH` target, distinct from `CHOPPER`'s `STRETCH`.
///
/// An independent caption rather than the tip's title: renaming the hover help must not silently rename the mapping.
pub fn target_label() -> &'static str {
    "STRETCH MODE"
}

/// The hover help for the pitched sample players' `STRETCH` key.
pub fn tip() -> tips::Control {
    tips::Control::SampleStretch
}

/// The hover help for the pitched sample players' `QUALITY` key: the sample players' own titles, distinct from the
/// CHOPPER's quality tips.
pub fn quality_tip(quality: StretchQuality) -> tips::Control {
    match quality {
        StretchQuality::HiQ => tips::Control::SampleQualityHiQ,
        StretchQuality::Live => tips::Control::SampleQualityLive,
    }
}

/// Whether the device's shared `STRETCH` flag is on.
pub fn read(shared: &SharedState) -> bool {
    shared.stretch()
}

/// Turn the device's shared `STRETCH` flag on or off.
pub fn publish(shared: &SharedState, on: bool) {
    shared.set_stretch(on);
}

/// The one shared performance target this key teaches on `device`.
pub fn learn_target(device: DeviceScope) -> PerformanceTarget {
    PerformanceTarget::Stretch { device }
}

/// The stable egui id for the key on `kind`'s face, or `None` for a kind that never draws this key.
///
/// The three sample-player faces each have their own id so a drag or click is routed by the face it started on; the
/// other kinds have no id because they cannot draw the key.
pub fn control_id(kind: DeviceKind) -> Option<&'static str> {
    match kind {
        DeviceKind::Sampler => Some("sampler-stretch"),
        DeviceKind::PolySampler => Some("poly-sampler-stretch"),
        DeviceKind::RePlayer => Some("replayer-stretch"),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::Chopper => None,
    }
}

/// The stable egui id for the `QUALITY` key on `kind`'s face, or `None` for a kind that never draws this key.
///
/// The three sample-player faces each have their own id so a drag or click is routed by the face it started on; the
/// other kinds have no id because they cannot draw the key.
pub fn quality_control_id(kind: DeviceKind) -> Option<&'static str> {
    match kind {
        DeviceKind::Sampler => Some("sampler-quality"),
        DeviceKind::PolySampler => Some("poly-sampler-quality"),
        DeviceKind::RePlayer => Some("replayer-quality"),
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::Chopper => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
    use crate::midi::performance::{DeviceScope, PerformanceTarget};
    use crate::state::SharedState;

    #[test]
    fn label_and_tip_title_are_stretch_and_ascii() {
        assert_eq!(LABEL_TAPE, "TAPE");
        assert_eq!(LABEL_STRETCH, "STRETCH");
        assert_eq!(label(false), "TAPE", "off reads TAPE");
        assert_eq!(label(true), "STRETCH", "on reads STRETCH");
        assert!(label(false).is_ascii());
        assert!(label(true).is_ascii());
        assert_eq!(target_label(), "STRETCH MODE");
        let tip = tip().tip();
        assert_eq!(
            tip.title,
            target_label(),
            "the tip and the mapping label are the same caption"
        );
        assert!(tip.title.is_ascii(), "title is ASCII");
        assert!(tip.what.is_ascii(), "tip text is ASCII");
        for other in tips::Control::ALL {
            if !matches!(other, tips::Control::SampleStretch) {
                assert_ne!(
                    tip.title,
                    other.tip().title,
                    "STRETCH MODE is distinct from {other:?}"
                );
            }
        }
    }

    #[test]
    fn read_and_publish_the_shared_stretch_state() {
        let shared = SharedState::for_kind(DeviceKind::Sampler);
        assert!(!read(&shared), "STRETCH launches off");
        publish(&shared, true);
        assert!(read(&shared));
        assert!(shared.stretch());
        publish(&shared, false);
        assert!(!read(&shared));
        assert!(!shared.stretch());
    }

    #[test]
    fn learn_target_is_one_shared_device_scoped_stretch_target() {
        for device in [DeviceScope::Focused, DeviceScope::Device(2)] {
            assert_eq!(learn_target(device), PerformanceTarget::Stretch { device });
        }
    }

    #[test]
    fn face_control_ids_are_stable_and_ascii() {
        let mut three = Vec::new();
        for kind in DeviceKind::ALL {
            let expected = match kind {
                DeviceKind::Sampler => Some("sampler-stretch"),
                DeviceKind::PolySampler => Some("poly-sampler-stretch"),
                DeviceKind::RePlayer => Some("replayer-stretch"),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::Chopper => None,
            };
            assert_eq!(control_id(kind), expected, "{kind:?} face id");
            if let Some(id) = control_id(kind) {
                assert!(!id.is_empty(), "{kind:?} has a face id");
                assert!(id.is_ascii(), "{kind:?} face id is ASCII");
                three.push(id);
            }
        }
        three.sort_unstable();
        three.dedup();
        assert_eq!(three.len(), 3, "each face has its own id");
    }
    #[test]
    fn quality_tips_map_to_the_two_sample_quality_controls() {
        use crate::stretch_quality::StretchQuality;
        let hi_q = quality_tip(StretchQuality::HiQ);
        let live = quality_tip(StretchQuality::Live);
        assert_eq!(hi_q, tips::Control::SampleQualityHiQ);
        assert_eq!(live, tips::Control::SampleQualityLive);
        for (quality, control) in [(StretchQuality::HiQ, hi_q), (StretchQuality::Live, live)] {
            let tip = control.tip();
            assert!(
                tip.title.is_ascii(),
                "{quality:?} title is ASCII: {}",
                tip.title
            );
            assert!(tip.what.is_ascii(), "{quality:?} text is ASCII");
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{quality:?} says too little"
            );
        }
        assert_ne!(
            hi_q.tip().title,
            live.tip().title,
            "the two sample quality controls have distinct titles"
        );
        // Distinct from the CHOPPER's quality titles too.
        for control in [
            crate::chopper_control::quality_tip(StretchQuality::HiQ),
            crate::chopper_control::quality_tip(StretchQuality::Live),
        ] {
            assert_ne!(hi_q.tip().title, control.tip().title);
            assert_ne!(live.tip().title, control.tip().title);
        }
    }

    #[test]
    fn quality_control_ids_are_stable_ascii_and_per_kind() {
        let mut three = Vec::new();
        for kind in DeviceKind::ALL {
            let expected = match kind {
                DeviceKind::Sampler => Some("sampler-quality"),
                DeviceKind::PolySampler => Some("poly-sampler-quality"),
                DeviceKind::RePlayer => Some("replayer-quality"),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::Chopper => None,
            };
            assert_eq!(quality_control_id(kind), expected, "{kind:?} face id");
            if let Some(id) = quality_control_id(kind) {
                assert!(!id.is_empty(), "{kind:?} has a face id");
                assert!(id.is_ascii(), "{kind:?} face id is ASCII");
                three.push(id);
            }
        }
        three.sort_unstable();
        three.dedup();
        assert_eq!(three.len(), 3, "each face has its own quality id");
    }
}
