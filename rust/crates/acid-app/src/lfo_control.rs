//! The five controls of one LFO, shared by the sampler and FM faces, their tips and the performance map.

use acid_core::lfo::Dest;

use crate::ui::tips;

/// One control of one LFO, in the order the row draws them.
///
/// A catalogue, with its order derived and every `match` over it written out: a sixth control would fail to compile in the two
/// places that decide what it is — whether it is a dial and what its help says. Each variant's discriminant is its stable
/// egui id suffix, kept from the row's first order so moving cells does not rename a drag's id; `ALL` is the visual order.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LfoControl {
    /// The shape key: a click cycles `lfo::Shape::ALL`.
    Shape = 2,
    /// The destination key: a click takes `Dest::next_on`, skipping what this LFO cannot choose.
    Dest = 0,
    /// The rate dial, the `RATE` knob position.
    Rate = 1,
    /// The depth dial, the `DEPTH` knob position.
    Depth = 3,
    /// The retrigger detent dial: `OFF` or `1..=RETRIGGER_MAX` clock steps.
    Retrig = 4,
}

impl LfoControl {
    /// Every control of one LFO, in the order the row draws them.
    pub const ALL: [LfoControl; 5] = [
        LfoControl::Shape,
        LfoControl::Dest,
        LfoControl::Rate,
        LfoControl::Depth,
        LfoControl::Retrig,
    ];

    /// Where this control sits inside an LFO's five cells.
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

    /// The caption printed under the cell: the row's five words, the same for both LFOs.
    pub fn label(self) -> &'static str {
        match self {
            LfoControl::Shape => "SHAPE",
            LfoControl::Dest => "DEST",
            LfoControl::Rate => "RATE",
            LfoControl::Depth => "DEPTH",
            LfoControl::Retrig => "RETRIG",
        }
    }

    /// Whether this control is a dial. Written out, so a control added here says what it is.
    pub fn is_dial(self) -> bool {
        match self {
            LfoControl::Dest | LfoControl::Shape => false,
            LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => true,
        }
    }

    /// Its hover help.
    pub fn tip(self) -> tips::Control {
        match self {
            LfoControl::Shape => tips::Control::SamplerLfoShape,
            LfoControl::Dest => tips::Control::SamplerLfoDest,
            LfoControl::Rate => tips::Control::SamplerLfoRate,
            LfoControl::Depth => tips::Control::SamplerLfoDepth,
            LfoControl::Retrig => tips::Control::SamplerLfoRetrig,
        }
    }
}

/// The destination at `position` within the destinations allowed on `lfo` (`0` for LFO 1, `1` for LFO 2), clamped.
pub fn dest_at_on(lfo: usize, position: usize) -> Dest {
    let mut allowed = 0usize;
    let mut last = Dest::Pitch;
    for dest in Dest::ALL {
        if dest.allowed_on(lfo) {
            if allowed == position {
                return dest;
            }
            allowed += 1;
            last = dest;
        }
    }
    last
}

/// How many destinations the LFO at `lfo` may choose.
pub fn dest_count_on(lfo: usize) -> usize {
    let mut count = 0usize;
    for dest in Dest::ALL {
        if dest.allowed_on(lfo) {
            count += 1;
        }
    }
    count
}

/// The allowed-list position of `dest` on `lfo`, or `0` when it is not allowed.
pub fn dest_position_on(lfo: usize, dest: Dest) -> usize {
    let mut position = 0usize;
    let mut found = None;
    for candidate in Dest::ALL {
        if candidate.allowed_on(lfo) {
            if candidate == dest {
                found = Some(position);
            }
            position += 1;
        }
    }
    found.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_is_in_all_once_and_its_index_is_derived() {
        for (index, control) in LfoControl::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(LfoControl::from_index(index), control);
        }
    }

    #[test]
    fn lfo_destinations_are_the_allowed_list_on_each_lfo() {
        assert_eq!(dest_count_on(0), Dest::ALL.len());
        assert_eq!(dest_count_on(1), Dest::ALL.len() - 1);
        for lfo in 0..2 {
            for position in 0..dest_count_on(lfo) {
                let dest = dest_at_on(lfo, position);
                assert!(dest.allowed_on(lfo));
                assert_eq!(dest_position_on(lfo, dest), position);
            }
        }
        assert_eq!(dest_at_on(0, usize::MAX), Dest::Lfo2Rate);
        assert_eq!(dest_at_on(1, usize::MAX), Dest::Decay);
    }
}
