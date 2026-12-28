//! The `BARS` range for `REPEAT RANDOM`.
//!
//! One range shared by the face, the state and the save sanitiser, so a player's step, a hand-edited file and a fresh
//! device all agree on what a cadence can be: any whole number of bars from one to sixteen.

/// The shortest cadence: one bar.
pub const MIN_BARS: usize = 1;
/// The longest cadence: sixteen bars.
pub const MAX_BARS: usize = 16;
/// How many cadence positions `BARS` has: one through sixteen.
pub const BARS_COUNT: usize = MAX_BARS - MIN_BARS + 1;
/// The cadence a fresh device and a pre-v48 document start on.
pub const DEFAULT_BARS: usize = MIN_BARS;

/// Clamp `bars` into the `1..=16` range.
pub fn bars_clamped(bars: usize) -> usize {
    bars.clamp(MIN_BARS, MAX_BARS)
}

/// The cadence one step from `bars`, wrapping at both ends of `1..=16`.
pub fn bars_next(bars: usize, delta: i8) -> usize {
    let span = BARS_COUNT as i64;
    let offset = (bars_clamped(bars) - MIN_BARS) as i64;
    (MIN_BARS as i64 + (offset + i64::from(delta)).rem_euclid(span)) as usize
}

/// Clamp a saved `bars` byte into `1..=16`.
pub fn bars_saved(bars: u8) -> u8 {
    bars_clamped(usize::from(bars)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_is_every_whole_number_from_one_to_sixteen() {
        assert_eq!(MIN_BARS, 1);
        assert_eq!(MAX_BARS, 16);
        assert_eq!(DEFAULT_BARS, 1);
        for bars in 0..=20 {
            let expected = bars.clamp(1, 16);
            assert_eq!(bars_clamped(bars), expected, "{bars} clamps to {expected}");
        }
    }

    #[test]
    fn stepping_moves_one_bar_and_wraps_at_both_ends() {
        assert_eq!(bars_next(1, 1), 2);
        assert_eq!(bars_next(4, 1), 5);
        assert_eq!(bars_next(15, 1), 16);
        assert_eq!(bars_next(16, 1), 1, "up wraps from 16 to 1");
        assert_eq!(bars_next(1, -1), 16, "down wraps from 1 to 16");
        assert_eq!(bars_next(4, -1), 3);
        assert_eq!(bars_next(16, -1), 15);
        assert_eq!(bars_next(99, -1), 15, "an out-of-range value steps from 16");
        assert_eq!(bars_next(0, 1), 2, "an out-of-range value steps from 1");
    }

    #[test]
    fn a_saved_value_clamps_instead_of_snapping_to_powers_of_two() {
        for (saved, expected) in [
            (0u8, 1u8),
            (1, 1),
            (3, 3),
            (7, 7),
            (12, 12),
            (16, 16),
            (99, 16),
        ] {
            assert_eq!(bars_saved(saved), expected, "{saved} clamps to {expected}");
        }
        for bars in 1..=16u8 {
            assert_eq!(bars_saved(bars), bars);
        }
    }
}
