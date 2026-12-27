//! The pitched sample players' shared `STRETCH` key: `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`.
//!
//! One control concept for all three faces: the caption `STRETCH`, its hover help, the one shared state flag it reads and
//! publishes, the one device-scoped learn target it teaches, and a stable face id per kind. The faces and the performance
//! map therefore cannot disagree about which control is which.

use crate::device::DeviceKind;
use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::state::SharedState;
use crate::ui::tips;

/// The caption printed on the face.
///
/// The mapping and learn browser uses [`target_label`] (`STRETCH MODE`) instead, so it does not collide with
/// `CHOPPER`'s `STRETCH` key.
pub const LABEL: &str = "STRETCH";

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
        | DeviceKind::Juno
        | DeviceKind::Tx81z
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
        assert_eq!(LABEL, "STRETCH");
        assert!(LABEL.is_ascii());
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
                | DeviceKind::Juno
                | DeviceKind::Tx81z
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
}
