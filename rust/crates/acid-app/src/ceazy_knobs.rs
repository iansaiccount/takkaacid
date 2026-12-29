//! The nine CEAZY dials and the four box keys, as one catalogue per kind of control.
//!
//! The CEAZY's phase-distortion voice is not the 303's tone stage, so none of its dials can borrow `crate::knobs::Knob`:
//! its dials drive the playing `CeazyPatch`, one field each. The patch's own `LineSelect`, `Modulation`, `VibratoWave`
//! and `Waveform` catalogues are the engine's and the SysEx's, reused here so there is never a second enum over one axis.
//! The `VIB WAVE`, `DCA KEY`, `DCW KEY` and `LINE` pickers live in `ui::ceazy_panel` over the same core catalogues.
//!
//! Every dial is read and published through one discrete field mapping: `position * max` rounds to the field's integer
//! value, so the face and the patch cannot drift apart by a fractional turn. `DCA KEY` and `DCW KEY` read and write the
//! active line — line 2 in [`LineSelect::Two`], line 1 in the paired modes — as the design's builder-check ruling says.

use acid_core::ceazy::{CeazyPatch, LineSelect, Modulation, Waveform};

use crate::state::SharedState;

/// The highest value of either key-follow picker (0..=9).
pub const KEY_FOLLOW_MAX: u8 = 9;

/// One CEAZY dial. Drawn in [`CeazyKnob::ALL`] order: the three tone dials, then `WAVE`'s three and `DETUNE`'s three.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum CeazyKnob {
    VibRate,
    VibDepth,
    VibDelay,
    Wave1,
    Wave2,
    Octave,
    DetuneOct,
    DetuneNote,
    DetuneFine,
}

/// Which part of the CEAZY face a dial or key belongs to: the tone row, the `WAVE` box or the `DETUNE` box.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Group {
    Tone,
    Wave,
    Detune,
}

impl CeazyKnob {
    /// Every CEAZY dial, in the order the face draws them.
    pub const ALL: [CeazyKnob; 9] = [
        CeazyKnob::VibRate,
        CeazyKnob::VibDepth,
        CeazyKnob::VibDelay,
        CeazyKnob::Wave1,
        CeazyKnob::Wave2,
        CeazyKnob::Octave,
        CeazyKnob::DetuneOct,
        CeazyKnob::DetuneNote,
        CeazyKnob::DetuneFine,
    ];

    /// Where this dial sits in [`Self::ALL`], and in `PanelState::ceazy_knobs` and the dial's egui id.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|knob| *knob == self)
            .expect("every CEAZY dial is in ALL")
    }

    /// The dial at `index`, clamped to the catalogue: a saved mapping from a newer build cannot name a dial this one
    /// lacks.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The part of the face this dial is drawn in.
    pub fn group(self) -> Group {
        match self {
            CeazyKnob::VibRate | CeazyKnob::VibDepth | CeazyKnob::VibDelay => Group::Tone,
            CeazyKnob::Wave1 | CeazyKnob::Wave2 | CeazyKnob::Octave => Group::Wave,
            CeazyKnob::DetuneOct | CeazyKnob::DetuneNote | CeazyKnob::DetuneFine => Group::Detune,
        }
    }

    /// The static silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            CeazyKnob::VibRate => "VIB RATE",
            CeazyKnob::VibDepth => "VIB DEPTH",
            CeazyKnob::VibDelay => "VIB DELAY",
            CeazyKnob::Wave1 => "WAVE 1",
            CeazyKnob::Wave2 => "WAVE 2",
            CeazyKnob::Octave => "OCTAVE",
            CeazyKnob::DetuneOct => "OCT",
            CeazyKnob::DetuneNote => "NOTE",
            CeazyKnob::DetuneFine => "FINE",
        }
    }

    /// The one mapping from a dial to its `CeazyPatch` field: `read`, `publish` and `value_text` all walk through it,
    /// so a permuted arm cannot make a knob read one field and write another. The value is the field's discrete integer
    /// value in `0..=max`.
    fn field(self) -> Field {
        match self {
            CeazyKnob::VibRate => Field {
                get: |patch| patch.vibrato_rate(),
                set: |patch, value| patch.set_vibrato_rate(value),
                max: 99,
            },
            CeazyKnob::VibDepth => Field {
                get: |patch| patch.vibrato_depth(),
                set: |patch, value| patch.set_vibrato_depth(value),
                max: 99,
            },
            CeazyKnob::VibDelay => Field {
                get: |patch| patch.vibrato_delay(),
                set: |patch, value| patch.set_vibrato_delay(value),
                max: 99,
            },
            CeazyKnob::Wave1 => Field {
                get: |patch| patch.line1_first_wave().index() as u8,
                set: |patch, value| {
                    patch.set_line1_first_wave(Waveform::from_index(usize::from(value)));
                },
                max: (Waveform::ALL.len() - 1) as u8,
            },
            CeazyKnob::Wave2 => Field {
                get: |patch| patch.line2_first_wave().index() as u8,
                set: |patch, value| {
                    patch.set_line2_first_wave(Waveform::from_index(usize::from(value)));
                },
                max: (Waveform::ALL.len() - 1) as u8,
            },
            CeazyKnob::Octave => Field {
                get: |patch| (patch.octave() + 1) as u8,
                set: |patch, value| {
                    patch.set_octave(match value {
                        0 => -1,
                        2 => 1,
                        _ => 0,
                    });
                },
                max: 2,
            },
            CeazyKnob::DetuneOct => Field {
                get: |patch| patch.detune_octave(),
                set: |patch, value| patch.set_detune_octave(value),
                max: 3,
            },
            CeazyKnob::DetuneNote => Field {
                get: |patch| patch.detune_note(),
                set: |patch, value| patch.set_detune_note(value),
                max: 11,
            },
            CeazyKnob::DetuneFine => Field {
                get: |patch| patch.detune_fine(),
                set: |patch, value| patch.set_detune_fine(value),
                max: 60,
            },
        }
    }

    /// The current value as a control position in `0.0..=1.0`.
    pub fn read(self, shared: &SharedState) -> f32 {
        let field = self.field();
        let value = match shared.ceazy_patch() {
            Some(patch) => (field.get)(&patch),
            None => (field.get)(&acid_core::ceazy::default_patch()),
        };
        f32::from(value.min(field.max)) / f32::from(field.max)
    }

    /// The current value as the dial's tooltip shows it.
    pub fn value_text(self, position: f32) -> String {
        let field = self.field();
        let value = quantise(position, field.max);
        match self {
            CeazyKnob::VibRate | CeazyKnob::VibDepth | CeazyKnob::VibDelay => format!("{value}"),
            CeazyKnob::Wave1 | CeazyKnob::Wave2 => {
                Waveform::from_index(usize::from(value)).name().to_string()
            }
            CeazyKnob::Octave => format!("{:+}", i16::from(value) - 1),
            CeazyKnob::DetuneOct => format!("{value} oct"),
            CeazyKnob::DetuneNote => format!("{value} st"),
            CeazyKnob::DetuneFine => format!("{value} ct"),
        }
    }

    /// Publish a position to this dial's patch field. A position that quantises to the value already there does nothing,
    /// so a face republishing every frame never re-seeds the engine. An untouched value outside the dial's display range
    /// (a real dump's detune octave above the manual's 3) compares as its clamped position, so it is rewritten only when
    /// the player actually turns the dial.
    pub fn publish(self, shared: &SharedState, position: f32) {
        let field = self.field();
        let target = quantise(position, field.max);
        let current = match shared.ceazy_patch() {
            Some(patch) => (field.get)(&patch),
            None => (field.get)(&acid_core::ceazy::default_patch()),
        };
        if current.min(field.max) == target {
            return;
        }
        shared.edit_ceazy(|patch| (field.set)(patch, target));
    }
}

/// Read the active line's `(DCA, DCW)` key follow: line 2 in [`LineSelect::Two`], line 1 in the paired modes. One
/// mapping for both key-follow pickers, so the active-line ruling lives in one place.
fn active_key_follow(patch: &CeazyPatch) -> (u8, u8) {
    match patch.line_select() {
        LineSelect::Two => (patch.line2_dca_key_follow(), patch.line2_dcw_key_follow()),
        LineSelect::One | LineSelect::OnePlusOne | LineSelect::OnePlusTwo => {
            (patch.line1_dca_key_follow(), patch.line1_dcw_key_follow())
        }
    }
}

/// Set one of the active line's key-follow fields, using [`active_key_follow`]'s same active-line rule.
fn set_active_key_follow(patch: &mut CeazyPatch, dca: Option<u8>, dcw: Option<u8>) {
    match patch.line_select() {
        LineSelect::Two => {
            if let Some(value) = dca {
                patch.set_line2_dca_key_follow(value);
            }
            if let Some(value) = dcw {
                patch.set_line2_dcw_key_follow(value);
            }
        }
        LineSelect::One | LineSelect::OnePlusOne | LineSelect::OnePlusTwo => {
            if let Some(value) = dca {
                patch.set_line1_dca_key_follow(value);
            }
            if let Some(value) = dcw {
                patch.set_line1_dcw_key_follow(value);
            }
        }
    }
}

/// The active line's `(DCA, DCW)` key follow from the playing patch, or the default patch while none is resolved.
fn current_key_follow(shared: &SharedState) -> (u8, u8) {
    match shared.ceazy_patch() {
        Some(patch) => active_key_follow(&patch),
        None => active_key_follow(&acid_core::ceazy::default_patch()),
    }
}

/// Read the active line's DCA key follow (`0..=9`), for the `DCA KEY` picker.
pub fn dca_key_follow(shared: &SharedState) -> u8 {
    current_key_follow(shared).0
}

/// Read the active line's DCW key follow (`0..=9`), for the `DCW KEY` picker.
pub fn dcw_key_follow(shared: &SharedState) -> u8 {
    current_key_follow(shared).1
}

/// Publish the active line's DCA key follow, clamped to `0..=9`. Returns whether the patch changed.
pub fn publish_dca_key_follow(shared: &SharedState, value: u8) -> bool {
    let value = value.min(KEY_FOLLOW_MAX);
    if dca_key_follow(shared) == value {
        return false;
    }
    shared.edit_ceazy(|patch| set_active_key_follow(patch, Some(value), None));
    true
}

/// Publish the active line's DCW key follow, clamped to `0..=9`. Returns whether the patch changed.
pub fn publish_dcw_key_follow(shared: &SharedState, value: u8) -> bool {
    let value = value.min(KEY_FOLLOW_MAX);
    if dcw_key_follow(shared) == value {
        return false;
    }
    shared.edit_ceazy(|patch| set_active_key_follow(patch, None, Some(value)));
    true
}

/// One `CeazyPatch` field's getter and setter pair and its top discrete value, returned by [`CeazyKnob::field`].
struct Field {
    get: fn(&CeazyPatch) -> u8,
    set: fn(&mut CeazyPatch, u8),
    max: u8,
}

/// The integer value a position quantises to on a field with range `0..=max`.
fn quantise(position: f32, max: u8) -> u8 {
    (position.clamp(0.0, 1.0) * f32::from(max)).round() as u8
}

/// One CEAZY box key: `RING`/`NOISE` in the `WAVE` box and `DOWN`/`UP` in the `DETUNE` box.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum CeazyKey {
    Ring,
    Noise,
    DetuneDown,
    DetuneUp,
}

impl CeazyKey {
    /// Every CEAZY key, in the order the face draws them.
    pub const ALL: [CeazyKey; 4] = [
        CeazyKey::Ring,
        CeazyKey::Noise,
        CeazyKey::DetuneDown,
        CeazyKey::DetuneUp,
    ];

    /// Where this key sits in [`Self::ALL`] and in its egui id.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every CEAZY key is in ALL")
    }

    /// The key at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The box this key is drawn in.
    pub fn group(self) -> Group {
        match self {
            CeazyKey::Ring | CeazyKey::Noise => Group::Wave,
            CeazyKey::DetuneDown | CeazyKey::DetuneUp => Group::Detune,
        }
    }

    /// The key's silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            CeazyKey::Ring => "RING",
            CeazyKey::Noise => "NOISE",
            CeazyKey::DetuneDown => "DOWN",
            CeazyKey::DetuneUp => "UP",
        }
    }

    /// Whether the key is lit for the playing patch.
    pub fn read(self, shared: &SharedState) -> bool {
        let patch = shared.ceazy_patch();
        let patch = patch.as_deref();
        let default = acid_core::ceazy::default_patch();
        let patch = patch.unwrap_or(&default);
        match self {
            CeazyKey::Ring => matches!(patch.line1_modulation(), Modulation::Ring),
            CeazyKey::Noise => matches!(patch.line1_modulation(), Modulation::Noise),
            CeazyKey::DetuneDown => patch.detune_down(),
            CeazyKey::DetuneUp => !patch.detune_down(),
        }
    }

    /// Apply a click to the playing patch, returning whether any byte changed.
    ///
    /// `RING` and `NOISE` toggle their modulation bit on and the other off, and never touch `LINE`: the bits stay stored
    /// in `1`/`2` modes and are heard only in the paired modes. `DOWN` and `UP` are one direction, so the key already
    /// lit is a no-op.
    pub fn publish(self, shared: &SharedState) -> bool {
        let patch = match shared.ceazy_patch() {
            Some(patch) => (*patch).clone(),
            None => acid_core::ceazy::default_patch(),
        };
        match self {
            CeazyKey::Ring => {
                let next = match patch.line1_modulation() {
                    Modulation::Ring => Modulation::Off,
                    Modulation::Off | Modulation::Noise => Modulation::Ring,
                };
                shared.edit_ceazy(|patch| patch.set_line1_modulation(next));
                true
            }
            CeazyKey::Noise => {
                let next = match patch.line1_modulation() {
                    Modulation::Noise => Modulation::Off,
                    Modulation::Off | Modulation::Ring => Modulation::Noise,
                };
                shared.edit_ceazy(|patch| patch.set_line1_modulation(next));
                true
            }
            CeazyKey::DetuneDown => {
                if patch.detune_down() {
                    false
                } else {
                    shared.edit_ceazy(|patch| patch.set_detune_down(true));
                    true
                }
            }
            CeazyKey::DetuneUp => {
                if patch.detune_down() {
                    shared.edit_ceazy(|patch| patch.set_detune_down(false));
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
    use crate::ui::tips;
    use std::sync::Arc;

    fn a_ceazy() -> Arc<SharedState> {
        SharedState::for_kind(DeviceKind::Ceazy)
    }

    #[test]
    fn every_ceazy_dial_is_in_all_once_in_face_order() {
        assert_eq!(CeazyKnob::ALL.len(), 9);
        for knob in CeazyKnob::ALL.iter() {
            assert_eq!(
                CeazyKnob::ALL.iter().filter(|other| *other == knob).count(),
                1,
                "{knob:?} is listed twice"
            );
        }
        let tone = CeazyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Tone))
            .count();
        let wave = CeazyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Wave))
            .count();
        let detune = CeazyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Detune))
            .count();
        assert_eq!((tone, wave, detune), (3, 3, 3));
    }

    #[test]
    fn each_ceazy_dial_is_named_by_its_own_caption_and_tip() {
        assert_eq!(
            CeazyKnob::ALL.map(CeazyKnob::caption),
            [
                "VIB RATE",
                "VIB DEPTH",
                "VIB DELAY",
                "WAVE 1",
                "WAVE 2",
                "OCTAVE",
                "OCT",
                "NOTE",
                "FINE",
            ]
        );
        for knob in CeazyKnob::ALL {
            assert!(knob.caption().is_ascii(), "{knob:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_ceazy_knob(knob)),
                format!("Ceazy{knob:?}"),
                "{knob:?} wears another control's tip"
            );
        }
    }

    #[test]
    fn each_ceazy_key_is_named_by_its_own_caption_and_tip() {
        assert_eq!(
            CeazyKey::ALL.map(CeazyKey::caption),
            ["RING", "NOISE", "DOWN", "UP"]
        );
        for key in CeazyKey::ALL {
            assert!(key.caption().is_ascii(), "{key:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_ceazy_key(key)),
                format!("Ceazy{key:?}"),
                "{key:?} wears another control's tip"
            );
            assert_eq!(CeazyKey::from_index(key.index()), key);
        }
    }

    #[test]
    fn publishing_a_ceazy_dial_moves_exactly_that_field_and_reading_it_returns_it() {
        for knob in CeazyKnob::ALL {
            let shared = a_ceazy();
            let before: Vec<f32> = CeazyKnob::ALL
                .iter()
                .map(|other| other.read(&shared))
                .collect();
            knob.publish(&shared, 0.75);
            let quantum = 1.0 / f32::from(knob.field().max);
            assert!(
                (knob.read(&shared) - 0.75).abs() <= quantum / 2.0 + 1e-6,
                "{knob:?} does not read back what it published: {}",
                knob.read(&shared)
            );
            for (index, other) in CeazyKnob::ALL.iter().enumerate() {
                if *other != knob {
                    assert!(
                        (other.read(&shared) - before[index]).abs() < 1e-6,
                        "{knob:?} moved {other:?} as well"
                    );
                }
            }
        }
    }

    #[test]
    fn the_key_follow_pickers_edit_the_active_line_only() {
        let shared = a_ceazy();
        shared.edit_ceazy(|patch| patch.set_line_select(LineSelect::Two));
        assert!(publish_dca_key_follow(&shared, 5));
        assert!(!publish_dca_key_follow(&shared, 5), "same value is a no-op");
        assert!(publish_dcw_key_follow(&shared, 9));
        assert_eq!(dca_key_follow(&shared), 5);
        assert_eq!(dcw_key_follow(&shared), 9);
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line2_dca_key_follow(), 5);
        assert_eq!(patch.line2_dcw_key_follow(), 9);
        assert_eq!(patch.line1_dca_key_follow(), 0);
        assert_eq!(patch.line1_dcw_key_follow(), 0);

        shared.edit_ceazy(|patch| patch.set_line_select(LineSelect::OnePlusTwo));
        assert!(publish_dca_key_follow(&shared, 9));
        assert!(publish_dcw_key_follow(&shared, 3));
        assert!(
            !publish_dca_key_follow(&shared, 42),
            "values clamp to 0..=9 before comparing"
        );
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_dca_key_follow(), 9);
        assert_eq!(patch.line1_dcw_key_follow(), 3);
        assert_eq!(patch.line2_dca_key_follow(), 5, "paired modes edit line 1");
        assert_eq!(patch.line2_dcw_key_follow(), 9);
    }

    #[test]
    fn the_wave_dials_quantise_over_the_eight_documented_waveforms() {
        for (knob, read) in [
            (
                CeazyKnob::Wave1,
                (|patch: &CeazyPatch| patch.line1_first_wave().index()) as fn(&CeazyPatch) -> usize,
            ),
            (
                CeazyKnob::Wave2,
                (|patch: &CeazyPatch| patch.line2_first_wave().index()) as fn(&CeazyPatch) -> usize,
            ),
        ] {
            let shared = a_ceazy();
            let max = Waveform::ALL.len() - 1;
            for (index, _wave) in Waveform::ALL.into_iter().enumerate() {
                let position = index as f32 / max as f32;
                knob.publish(&shared, position);
                let patch = shared.ceazy_patch().expect("patch");
                assert_eq!(read(&patch), index, "{knob:?} at {position}");
                assert!(
                    (knob.read(&shared) - position).abs() < 1e-6,
                    "{knob:?} reads back at the wrong position"
                );
            }
        }
    }

    #[test]
    fn the_octave_dial_steps_down_off_and_up() {
        let shared = a_ceazy();
        for (position, expected) in [(0.0, -1), (0.5, 0), (1.0, 1)] {
            CeazyKnob::Octave.publish(&shared, position);
            assert_eq!(
                shared.ceazy_patch().expect("patch").octave(),
                expected,
                "octave at {position}"
            );
        }
    }

    #[test]
    fn the_detune_dials_reach_their_fields() {
        let shared = a_ceazy();
        CeazyKnob::DetuneOct.publish(&shared, 1.0);
        CeazyKnob::DetuneNote.publish(&shared, 1.0);
        CeazyKnob::DetuneFine.publish(&shared, 1.0);
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.detune_octave(), 3);
        assert_eq!(patch.detune_note(), 11);
        assert_eq!(patch.detune_fine(), 60);
        CeazyKnob::DetuneOct.publish(&shared, 0.0);
        CeazyKnob::DetuneNote.publish(&shared, 0.0);
        CeazyKnob::DetuneFine.publish(&shared, 0.0);
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.detune_octave(), 0);
        assert_eq!(patch.detune_note(), 0);
        assert_eq!(patch.detune_fine(), 0);
    }

    #[test]
    fn ring_and_noise_toggle_their_bits_without_touching_line() {
        let shared = a_ceazy();
        assert!(!CeazyKey::Ring.read(&shared));
        assert!(!CeazyKey::Noise.read(&shared));
        assert_eq!(
            shared
                .ceazy_patch()
                .expect("patch")
                .line1_modulation()
                .index(),
            Modulation::Off.index()
        );

        assert!(CeazyKey::Ring.publish(&shared));
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_modulation().index(), Modulation::Ring.index());
        assert_eq!(patch.line_select().index(), LineSelect::One.index());
        assert!(CeazyKey::Ring.read(&shared));
        assert!(!CeazyKey::Noise.read(&shared));

        assert!(CeazyKey::Noise.publish(&shared));
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_modulation().index(), Modulation::Noise.index());
        assert_eq!(patch.line_select().index(), LineSelect::One.index());
        assert!(!CeazyKey::Ring.read(&shared));
        assert!(CeazyKey::Noise.read(&shared));

        assert!(CeazyKey::Noise.publish(&shared));
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_modulation().index(), Modulation::Off.index());

        assert!(CeazyKey::Ring.publish(&shared));
        assert!(CeazyKey::Ring.publish(&shared));
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_modulation().index(), Modulation::Off.index());

        // Stored in a single-line mode without switching LINE.
        shared.edit_ceazy(|patch| patch.set_line_select(LineSelect::Two));
        assert!(CeazyKey::Noise.publish(&shared));
        let patch = shared.ceazy_patch().expect("patch");
        assert_eq!(patch.line1_modulation().index(), Modulation::Noise.index());
        assert_eq!(patch.line_select().index(), LineSelect::Two.index());
    }

    #[test]
    fn down_and_up_set_one_detune_direction() {
        let shared = a_ceazy();
        assert!(CeazyKey::DetuneUp.read(&shared));
        assert!(!CeazyKey::DetuneDown.read(&shared));
        assert!(!CeazyKey::DetuneUp.publish(&shared), "already up");
        assert!(CeazyKey::DetuneDown.publish(&shared));
        assert!(shared.ceazy_patch().expect("patch").detune_down());
        assert!(CeazyKey::DetuneDown.read(&shared));
        assert!(!CeazyKey::DetuneUp.read(&shared));
        assert!(!CeazyKey::DetuneDown.publish(&shared), "already down");
        assert!(CeazyKey::DetuneUp.publish(&shared));
        assert!(!shared.ceazy_patch().expect("patch").detune_down());
    }

    #[test]
    fn the_value_text_names_the_quantised_field_value() {
        assert_eq!(CeazyKnob::VibRate.value_text(1.0), "99");
        assert_eq!(CeazyKnob::Wave1.value_text(0.0), "SAW");
        assert_eq!(CeazyKnob::Wave1.value_text(1.0), "RESONANCE 3");
        assert_eq!(CeazyKnob::Octave.value_text(0.0), "-1");
        assert_eq!(CeazyKnob::Octave.value_text(0.5), "+0");
        assert_eq!(CeazyKnob::Octave.value_text(1.0), "+1");
        assert_eq!(CeazyKnob::DetuneOct.value_text(1.0), "3 oct");
        assert_eq!(CeazyKnob::DetuneNote.value_text(1.0), "11 st");
        assert_eq!(CeazyKnob::DetuneFine.value_text(1.0), "60 ct");
    }
}
