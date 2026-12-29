//! The eight controls of the `RANDOM` box: `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE`, the `POLY`/`MONO`
//! roll-mode key, and the drum machine's `SWAP` and `RESET` keys.
//!
//! One catalogue for the targets the performance map learns and the save file stores. The order is the saved-target
//! byte order; every `match` over the enum is written out in full, so a ninth control fails to compile where a
//! decision is owed. CHOPPER's `AMOUNT` is not here: it is its own `ChopperControl::Amount` target.

use crate::midi::performance::{DeviceScope, PerformanceTarget};

/// One learnable control in the `RANDOM` box.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum RandomBoxControl {
    /// The `REPEAT RANDOM` toggle key shared by every non-drum face (including CHOPPER's face).
    RepeatRandom,
    /// The `BARS` cadence selector: how many bars pass between `REPEAT RANDOM`'s rolls.
    Bars,
    /// The `NOW` trigger key: roll a fresh pattern at once.
    Now,
    /// The `DENSITY` dial: how full a roll is.
    Density,
    /// The `SCALE` dial on the non-chopper faces: which notes a roll may use.
    Scale,
    /// The `POLY`/`MONO` roll-mode key on the seven chord-generating faces.
    Mode,
    /// The drum machine's `SWAP` key: lit reshuffles the voice mapping on `NOW`/`REPEAT RANDOM` and greys `DENSITY`.
    Swap,
    /// The drum machine's `RESET` spare key: restores the identity mapping and leaves `SWAP` as set.
    SwapReset,
}

impl RandomBoxControl {
    /// Every control, in saved-target byte order.
    pub const ALL: [RandomBoxControl; 8] = [
        RandomBoxControl::RepeatRandom,
        RandomBoxControl::Bars,
        RandomBoxControl::Now,
        RandomBoxControl::Density,
        RandomBoxControl::Scale,
        RandomBoxControl::Mode,
        RandomBoxControl::Swap,
        RandomBoxControl::SwapReset,
    ];

    /// Where this control sits in [`Self::ALL`], the byte the save file stores.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every random-box control is in ALL")
    }

    /// The control at a saved index, clamped into the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The caption the performance card and the mapping browser use; distinct across every target in the map.
    pub fn label(self) -> &'static str {
        match self {
            RandomBoxControl::RepeatRandom => "REPEAT RANDOM",
            RandomBoxControl::Bars => "BARS",
            RandomBoxControl::Now => "NOW",
            RandomBoxControl::Density => "DENSITY",
            RandomBoxControl::Scale => "SCALE",
            RandomBoxControl::Mode => "ROLL MODE",
            RandomBoxControl::Swap => "SWAP",
            RandomBoxControl::SwapReset => "SWAP RESET",
        }
    }

    /// The performance target this control teaches on `device`.
    pub fn learn_target(self, device: DeviceScope) -> PerformanceTarget {
        PerformanceTarget::RandomBox {
            device,
            control: self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_is_in_all_once_and_its_index_is_derived() {
        assert_eq!(RandomBoxControl::ALL.len(), 8);
        for (index, control) in RandomBoxControl::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(RandomBoxControl::from_index(index), control);
        }
        assert_eq!(
            RandomBoxControl::from_index(usize::MAX),
            RandomBoxControl::SwapReset
        );
        for (control, index) in [
            (RandomBoxControl::RepeatRandom, 0usize),
            (RandomBoxControl::Bars, 1),
            (RandomBoxControl::Now, 2),
            (RandomBoxControl::Density, 3),
            (RandomBoxControl::Scale, 4),
            (RandomBoxControl::Mode, 5),
            (RandomBoxControl::Swap, 6),
            (RandomBoxControl::SwapReset, 7),
        ] {
            assert_eq!(control.index(), index, "{control:?} keeps its saved byte");
        }
    }

    #[test]
    fn labels_are_unique_ascii_and_read_as_the_face_spells_them() {
        let labels: Vec<&str> = RandomBoxControl::ALL
            .iter()
            .map(|control| control.label())
            .collect();
        assert_eq!(
            labels,
            [
                "REPEAT RANDOM",
                "BARS",
                "NOW",
                "DENSITY",
                "SCALE",
                "ROLL MODE",
                "SWAP",
                "SWAP RESET"
            ]
        );
        for label in labels {
            assert!(label.is_ascii());
        }
    }

    #[test]
    fn learn_target_pairs_each_control_with_its_device() {
        let device = DeviceScope::Device(2);
        for control in RandomBoxControl::ALL {
            assert_eq!(
                control.learn_target(device),
                PerformanceTarget::RandomBox { device, control }
            );
        }
    }
}
