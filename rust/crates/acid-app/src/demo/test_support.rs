//! Shared helpers for the demo song tests.

use super::Demo;
use crate::device::DeviceKind;
use acid_core::drums::Drum;
use acid_core::pattern::{Note, Pattern, Step};

/// Every demo's sixteen patterns on its first machine, by slot.
pub(super) fn bank(demo: &Demo) -> Vec<Pattern> {
    (0..16)
        .map(|slot| *demo.state.devices[0].bank.get(slot))
        .collect()
}

/// How many drum voices `step` strikes.
pub(super) fn struck(step: &Step) -> usize {
    Drum::ALL.iter().filter(|drum| step.is_hit(**drum)).count()
}

/// Whether a bank pattern has at least one sound the machine of `kind` can play.
pub(super) fn pattern_audible(kind: DeviceKind, pattern: &Pattern) -> bool {
    match kind {
        DeviceKind::Acid | DeviceKind::Sampler => {
            pattern.iter().any(|step| step.on && step.audible())
        }
        DeviceKind::Drums => pattern.iter().any(|step| struck(step) > 0),
        DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper
        | DeviceKind::Ceazy
        | DeviceKind::Corgy => pattern.notes().any(Note::audible),
    }
}
