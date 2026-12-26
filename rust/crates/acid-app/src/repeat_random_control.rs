//! The `BARS` cadence catalogue for `REPEAT RANDOM`.
//!
//! One list of cadences, in the order the stepper moves through them, shared by the face, the state and the save
//! sanitiser so a hand-edited value snaps to the same answer everywhere.

/// The `BARS` cadences, ascending: how many bar wraps between whole-pattern regenerations.
pub const BARS_STEPS: [usize; 5] = [1, 2, 4, 8, 16];

/// The cadence a fresh device and a pre-v48 document start on.
pub const DEFAULT_BARS: usize = 1;

/// The index in [`BARS_STEPS`] nearest `bars`. A value between two cadences lands on the earlier one.
pub fn bars_index(bars: usize) -> usize {
    BARS_STEPS
        .iter()
        .enumerate()
        .min_by_key(|(_, step)| step.abs_diff(bars))
        .map(|(index, _)| index)
        .expect("BARS_STEPS is never empty")
}

/// The cadence at `index`, clamped to the catalogue.
pub fn bars_from_index(index: usize) -> usize {
    BARS_STEPS[index.min(BARS_STEPS.len() - 1)]
}

/// `bars` snapped to the nearest cadence, for a hand-edited save field.
pub fn bars_nearest(bars: u8) -> u8 {
    bars_from_index(bars_index(usize::from(bars))) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_is_the_five_cadences_and_starts_at_one() {
        assert_eq!(BARS_STEPS, [1, 2, 4, 8, 16]);
        assert_eq!(DEFAULT_BARS, 1);
        assert!(BARS_STEPS.contains(&DEFAULT_BARS));
        assert!(BARS_STEPS.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(BARS_STEPS.iter().all(|step| step.is_power_of_two()));
    }

    #[test]
    fn every_step_round_trips_through_its_index() {
        for (index, step) in BARS_STEPS.into_iter().enumerate() {
            assert_eq!(bars_index(step), index, "{step} sits at index {index}");
            assert_eq!(bars_from_index(index), step);
            assert_eq!(bars_nearest(step as u8), step as u8);
        }
        assert_eq!(
            bars_from_index(usize::MAX),
            *BARS_STEPS.last().expect("five cadences"),
            "an index past the catalogue clamps to the last"
        );
    }

    #[test]
    fn a_hand_edited_value_snaps_to_the_nearest_cadence() {
        for (bars, expected) in [
            (0u8, 1u8),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 4),
            (8, 8),
            (12, 8),
            (16, 16),
            (99, 16),
        ] {
            assert_eq!(bars_nearest(bars), expected, "{bars} snaps to {expected}");
        }
    }
}
