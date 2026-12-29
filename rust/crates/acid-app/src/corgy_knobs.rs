//! The seven CORGY dials, six pickers and four box keys, as one catalogue per kind of control.
//!
//! The CORGY's AI-synthesis voice is not the 303's tone stage, so none of its dials can borrow
//! `crate::knobs::Knob`: its dials drive the playing `CorgyPatch`, one field each. The patch's own
//! `OscMode`, `Multisound` and `Octave` catalogues are the engine's and the SysEx's, reused here so
//! there is never a second enum over one axis. `CUTOFF`, `VDF EG`, `KEY TRACK`, `VEL SENS`,
//! `P MG INT` and `V MG INT` sit in the tone row beside `MODE`, the `OSC` box holds `OSC 1`,
//! `OSC 2`, `INTERVAL`, `MONO` and `HOLD`, and the `MOD` box holds `OCT 1`, `OCT 2`, `DETUNE`,
//! `P SYNC` and `V SYNC`.
//!
//! Every dial is read and published through one discrete field mapping: a position quantises to
//! the field's integer value in `min..=max`, so the face and the patch cannot drift apart by a
//! fractional turn. Signed fields show their sign in the tooltip; `DETUNE` carries `ct`.

use acid_core::corgy::{CorgyPatch, Multisound, Octave, OscMode, Oscillator};

use crate::state::SharedState;

/// One CORGY dial. Drawn in [`CorgyKnob::ALL`] order: the six tone dials, then `MOD`'s `DETUNE`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum CorgyKnob {
    Cutoff,
    VdfEg,
    KeyTrack,
    VelSens,
    PitchMg,
    VdfMg,
    Detune,
}

/// Which part of the CORGY face a dial, picker or key belongs to: the tone row, the `OSC` box or
/// the `MOD` box.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Group {
    Tone,
    Osc,
    Mod,
}

impl Group {
    /// Whether two face groups name the same box.
    pub fn same(self, other: Group) -> bool {
        match (self, other) {
            (Group::Tone, Group::Tone) | (Group::Osc, Group::Osc) | (Group::Mod, Group::Mod) => {
                true
            }
            (Group::Tone, Group::Osc | Group::Mod)
            | (Group::Osc, Group::Tone | Group::Mod)
            | (Group::Mod, Group::Tone | Group::Osc) => false,
        }
    }
}

impl CorgyKnob {
    /// Every CORGY dial, in the order the face draws them.
    pub const ALL: [CorgyKnob; 7] = [
        CorgyKnob::Cutoff,
        CorgyKnob::VdfEg,
        CorgyKnob::KeyTrack,
        CorgyKnob::VelSens,
        CorgyKnob::PitchMg,
        CorgyKnob::VdfMg,
        CorgyKnob::Detune,
    ];

    /// Where this dial sits in [`Self::ALL`], and in `PanelState::corgy_knobs` and the dial's egui id.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|knob| *knob == self)
            .expect("every CORGY dial is in ALL")
    }

    /// The dial at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The part of the face this dial is drawn in.
    pub fn group(self) -> Group {
        match self {
            CorgyKnob::Cutoff
            | CorgyKnob::VdfEg
            | CorgyKnob::KeyTrack
            | CorgyKnob::VelSens
            | CorgyKnob::PitchMg
            | CorgyKnob::VdfMg => Group::Tone,
            CorgyKnob::Detune => Group::Mod,
        }
    }

    /// The static silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            CorgyKnob::Cutoff => "CUTOFF",
            CorgyKnob::VdfEg => "VDF EG",
            CorgyKnob::KeyTrack => "KEY TRACK",
            CorgyKnob::VelSens => "VEL SENS",
            CorgyKnob::PitchMg => "P MG INT",
            CorgyKnob::VdfMg => "V MG INT",
            CorgyKnob::Detune => "DETUNE",
        }
    }

    /// The one mapping from a dial to its `CorgyPatch` field: `read`, `publish` and `value_text` all
    /// walk through it, so a permuted arm cannot make a knob read one field and write another.
    fn field(self) -> Field {
        match self {
            CorgyKnob::Cutoff => Field {
                get: |patch| i16::from(patch.vdf_cutoff(Oscillator::One)),
                set: |patch, value| {
                    patch.set_vdf_cutoff(Oscillator::One, value.clamp(0, 99) as u8);
                },
                min: 0,
                max: 99,
                unit: "",
            },
            CorgyKnob::VdfEg => Field {
                get: |patch| i16::from(patch.vdf_eg_intensity(Oscillator::One)),
                set: |patch, value| {
                    patch.set_vdf_eg_intensity(Oscillator::One, value.clamp(0, 99) as i8);
                },
                min: 0,
                max: 99,
                unit: "",
            },
            CorgyKnob::KeyTrack => Field {
                get: |patch| i16::from(patch.vdf_cutoff_kbd_track(Oscillator::One)),
                set: |patch, value| {
                    patch.set_vdf_cutoff_kbd_track(Oscillator::One, value.clamp(-99, 99) as i8);
                },
                min: -99,
                max: 99,
                unit: "",
            },
            CorgyKnob::VelSens => Field {
                get: |patch| i16::from(patch.vda_velocity_sens(Oscillator::One)),
                set: |patch, value| {
                    patch.set_vda_velocity_sens(Oscillator::One, value.clamp(-99, 99) as i8);
                },
                min: -99,
                max: 99,
                unit: "",
            },
            CorgyKnob::PitchMg => Field {
                get: |patch| i16::from(patch.pitch_mg_intensity()),
                set: |patch, value| patch.set_pitch_mg_intensity(value.clamp(0, 99) as u8),
                min: 0,
                max: 99,
                unit: "",
            },
            CorgyKnob::VdfMg => Field {
                get: |patch| i16::from(patch.vdf_mg_intensity()),
                set: |patch, value| patch.set_vdf_mg_intensity(value.clamp(0, 99) as u8),
                min: 0,
                max: 99,
                unit: "",
            },
            CorgyKnob::Detune => Field {
                get: |patch| i16::from(patch.osc2_detune()),
                set: |patch, value| patch.set_osc2_detune(value.clamp(-50, 50) as i8),
                min: -50,
                max: 50,
                unit: "ct",
            },
        }
    }

    /// The current value as a control position in `0.0..=1.0`.
    pub fn read(self, shared: &SharedState) -> f32 {
        let field = self.field();
        let value = with_corgy_patch(shared, field.get).clamp(field.min, field.max);
        f32::from(value - field.min) / f32::from(field.max - field.min)
    }

    /// The current value as the dial's tooltip shows it.
    pub fn value_text(self, position: f32) -> String {
        let field = self.field();
        let value = quantise(position, field.min, field.max);
        let signed = if field.min < 0 {
            format!("{value:+}")
        } else {
            value.to_string()
        };
        if field.unit.is_empty() {
            signed
        } else {
            format!("{signed} {}", field.unit)
        }
    }

    /// Publish a position to this dial's patch field. A position that quantises to the value already
    /// there does nothing, so a face republishing every frame never re-seeds the engine.
    pub fn publish(self, shared: &SharedState, position: f32) {
        let field = self.field();
        let target = quantise(position, field.min, field.max);
        let current = with_corgy_patch(shared, field.get).clamp(field.min, field.max);
        if current == target {
            return;
        }
        shared.edit_corgy(|patch| (field.set)(patch, target));
    }
}

/// One CORGY arrow picker: the tone-row `MODE`, the `OSC` box's three and the `MOD` box's two.
/// Every step wraps.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum CorgyPicker {
    Mode,
    Osc1,
    Osc2,
    Interval,
    Oct1,
    Oct2,
}

/// The smallest and largest oscillator interval the face wraps through.
const INTERVAL_MIN: i8 = -12;
/// The largest oscillator interval the face wraps through.
const INTERVAL_MAX: i8 = 12;

impl CorgyPicker {
    /// Every CORGY picker, in the order the face draws them: `MODE`, then the `OSC` box's three,
    /// then the `MOD` box's two.
    pub const ALL: [CorgyPicker; 6] = [
        CorgyPicker::Mode,
        CorgyPicker::Osc1,
        CorgyPicker::Osc2,
        CorgyPicker::Interval,
        CorgyPicker::Oct1,
        CorgyPicker::Oct2,
    ];

    /// Where this picker sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|picker| *picker == self)
            .expect("every CORGY picker is in ALL")
    }

    /// The picker at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The part of the face this picker is drawn in.
    pub fn group(self) -> Group {
        match self {
            CorgyPicker::Mode => Group::Tone,
            CorgyPicker::Osc1 | CorgyPicker::Osc2 | CorgyPicker::Interval => Group::Osc,
            CorgyPicker::Oct1 | CorgyPicker::Oct2 => Group::Mod,
        }
    }

    /// The static silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            CorgyPicker::Mode => "MODE",
            CorgyPicker::Osc1 => "OSC 1",
            CorgyPicker::Osc2 => "OSC 2",
            CorgyPicker::Interval => "INTERVAL",
            CorgyPicker::Oct1 => "OCT 1",
            CorgyPicker::Oct2 => "OCT 2",
        }
    }

    /// Where this picker sits among the pickers of its group, in face order.
    pub fn slot(self) -> usize {
        let group = self.group();
        Self::ALL
            .iter()
            .filter(|other| other.group().same(group))
            .position(|other| *other == self)
            .expect("every CORGY picker is in ALL")
    }

    /// How many stops this picker wraps through.
    pub fn count(self) -> usize {
        match self {
            CorgyPicker::Mode => OscMode::ALL.len(),
            CorgyPicker::Osc1 | CorgyPicker::Osc2 => Multisound::ALL.len(),
            CorgyPicker::Interval => (INTERVAL_MAX as isize - INTERVAL_MIN as isize + 1) as usize,
            CorgyPicker::Oct1 | CorgyPicker::Oct2 => Octave::ALL.len(),
        }
    }

    /// The picker's current stop in `0..count`.
    pub fn value_index(self, shared: &SharedState) -> usize {
        with_corgy_patch(shared, |patch| match self {
            CorgyPicker::Mode => patch.osc_mode().index(),
            CorgyPicker::Osc1 => Multisound::for_m1_slot(patch.osc1_multisound()).index(),
            CorgyPicker::Osc2 => Multisound::for_m1_slot(patch.osc2_multisound()).index(),
            CorgyPicker::Interval => {
                (patch.osc2_interval().clamp(INTERVAL_MIN, INTERVAL_MAX) as isize
                    - INTERVAL_MIN as isize) as usize
            }
            CorgyPicker::Oct1 => patch.osc1_octave().index(),
            CorgyPicker::Oct2 => patch.osc2_octave().index(),
        })
    }

    /// The short value shown inside a picker's well; tooltips carry the full wording.
    pub fn well_text(self, shared: &SharedState) -> String {
        with_corgy_patch(shared, |patch| match self {
            CorgyPicker::Mode => patch.osc_mode().name().to_string(),
            CorgyPicker::Osc1 => Multisound::for_m1_slot(patch.osc1_multisound())
                .name()
                .to_string(),
            CorgyPicker::Osc2 => Multisound::for_m1_slot(patch.osc2_multisound())
                .name()
                .to_string(),
            CorgyPicker::Interval => {
                format!(
                    "{:+}",
                    patch.osc2_interval().clamp(INTERVAL_MIN, INTERVAL_MAX)
                )
            }
            CorgyPicker::Oct1 => patch.osc1_octave().name().to_string(),
            CorgyPicker::Oct2 => patch.osc2_octave().name().to_string(),
        })
    }

    /// The current value as the picker's tooltip shows it.
    pub fn value_text(self, shared: &SharedState) -> String {
        with_corgy_patch(shared, |patch| match self {
            CorgyPicker::Mode => patch.osc_mode().name().to_string(),
            CorgyPicker::Osc1 => Multisound::for_m1_slot(patch.osc1_multisound())
                .name()
                .to_string(),
            CorgyPicker::Osc2 => Multisound::for_m1_slot(patch.osc2_multisound())
                .name()
                .to_string(),
            CorgyPicker::Interval => format!(
                "{:+} st",
                patch.osc2_interval().clamp(INTERVAL_MIN, INTERVAL_MAX)
            ),
            CorgyPicker::Oct1 => patch.osc1_octave().name().to_string(),
            CorgyPicker::Oct2 => patch.osc2_octave().name().to_string(),
        })
    }

    /// Step the picker by `delta` stops, wrapping at both ends, and publish the new stop. Returns
    /// whether the patch changed.
    pub fn step(self, shared: &SharedState, delta: i8) -> bool {
        let count = self.count() as i32;
        let current = self.value_index(shared);
        let next = (current as i32 + i32::from(delta)).rem_euclid(count) as usize;
        if next == current {
            return false;
        }
        self.set_index(shared, next)
    }

    fn set_index(self, shared: &SharedState, index: usize) -> bool {
        match self {
            CorgyPicker::Mode => {
                shared.edit_corgy(|patch| patch.set_osc_mode(OscMode::from_index(index)));
                true
            }
            CorgyPicker::Osc1 => {
                let slot = Multisound::from_index(index).m1_slot();
                shared.edit_corgy(|patch| patch.set_osc1_multisound(slot));
                true
            }
            CorgyPicker::Osc2 => {
                let slot = Multisound::from_index(index).m1_slot();
                shared.edit_corgy(|patch| patch.set_osc2_multisound(slot));
                true
            }
            CorgyPicker::Interval => {
                let value = INTERVAL_MIN + index as i8;
                shared.edit_corgy(|patch| patch.set_osc2_interval(value));
                true
            }
            CorgyPicker::Oct1 => {
                shared.edit_corgy(|patch| patch.set_osc1_octave(Octave::from_index(index)));
                true
            }
            CorgyPicker::Oct2 => {
                shared.edit_corgy(|patch| patch.set_osc2_octave(Octave::from_index(index)));
                true
            }
        }
    }
}

/// One CORGY box key: `MONO`/`HOLD` in the `OSC` box and `P SYNC`/`V SYNC` in the `MOD` box.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum CorgyKey {
    Mono,
    Hold,
    PitchSync,
    VdfSync,
}

impl CorgyKey {
    /// Every CORGY key, in the order the face draws them.
    pub const ALL: [CorgyKey; 4] = [
        CorgyKey::Mono,
        CorgyKey::Hold,
        CorgyKey::PitchSync,
        CorgyKey::VdfSync,
    ];

    /// Where this key sits in [`Self::ALL`] and in its egui id.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every CORGY key is in ALL")
    }

    /// The key at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The box this key is drawn in.
    pub fn group(self) -> Group {
        match self {
            CorgyKey::Mono | CorgyKey::Hold => Group::Osc,
            CorgyKey::PitchSync | CorgyKey::VdfSync => Group::Mod,
        }
    }

    /// The key's silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            CorgyKey::Mono => "MONO",
            CorgyKey::Hold => "HOLD",
            CorgyKey::PitchSync => "P SYNC",
            CorgyKey::VdfSync => "V SYNC",
        }
    }

    /// The one mapping from a key to its boolean patch field.
    fn field(self) -> KeyField {
        match self {
            CorgyKey::Mono => KeyField {
                get: |patch| patch.assign_mono(),
                set: |patch, value| patch.set_assign_mono(value),
            },
            CorgyKey::Hold => KeyField {
                get: |patch| patch.assign_hold(),
                set: |patch, value| patch.set_assign_hold(value),
            },
            CorgyKey::PitchSync => KeyField {
                get: |patch| patch.pitch_mg_key_sync(),
                set: |patch, value| patch.set_pitch_mg_key_sync(value),
            },
            CorgyKey::VdfSync => KeyField {
                get: |patch| patch.vdf_mg_key_sync(),
                set: |patch, value| patch.set_vdf_mg_key_sync(value),
            },
        }
    }

    /// Whether the key is lit for the playing patch.
    pub fn read(self, shared: &SharedState) -> bool {
        with_corgy_patch(shared, self.field().get)
    }

    /// Apply a click by flipping the key's bit. Returns whether the patch changed.
    pub fn publish(self, shared: &SharedState) -> bool {
        let field = self.field();
        let next = !with_corgy_patch(shared, field.get);
        shared.edit_corgy(|patch| (field.set)(patch, next));
        true
    }
}

fn with_corgy_patch<T>(shared: &SharedState, f: impl FnOnce(&CorgyPatch) -> T) -> T {
    match shared.corgy_patch() {
        Some(patch) => f(&patch),
        None => {
            let patch = acid_core::corgy::default_patch();
            f(&patch)
        }
    }
}

/// One `CorgyPatch` field's getter and setter pair, its inclusive range and its tooltip unit.
struct Field {
    get: fn(&CorgyPatch) -> i16,
    set: fn(&mut CorgyPatch, i16),
    min: i16,
    max: i16,
    unit: &'static str,
}

/// One `CorgyPatch` boolean field's getter and setter pair.
struct KeyField {
    get: fn(&CorgyPatch) -> bool,
    set: fn(&mut CorgyPatch, bool),
}

/// The integer value a position quantises to on a field with range `min..=max`.
fn quantise(position: f32, min: i16, max: i16) -> i16 {
    let span = f32::from(max - min);
    min + (position.clamp(0.0, 1.0) * span).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
    use crate::ui::tips;
    use std::sync::Arc;

    fn a_corgy() -> Arc<SharedState> {
        SharedState::for_kind(DeviceKind::Corgy)
    }

    #[test]
    fn every_corgy_dial_is_in_all_once_in_face_order() {
        assert_eq!(CorgyKnob::ALL.len(), 7);
        for knob in CorgyKnob::ALL.iter() {
            assert_eq!(
                CorgyKnob::ALL.iter().filter(|other| *other == knob).count(),
                1,
                "{knob:?} is listed twice"
            );
            assert_eq!(CorgyKnob::from_index(knob.index()), *knob);
        }
        let tone = CorgyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Tone))
            .count();
        let osc = CorgyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Osc))
            .count();
        let module = CorgyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Mod))
            .count();
        assert_eq!((tone, osc, module), (6, 0, 1));
    }

    #[test]
    fn each_corgy_dial_is_named_by_its_own_caption_and_tip() {
        assert_eq!(
            CorgyKnob::ALL.map(CorgyKnob::caption),
            [
                "CUTOFF",
                "VDF EG",
                "KEY TRACK",
                "VEL SENS",
                "P MG INT",
                "V MG INT",
                "DETUNE",
            ]
        );
        for knob in CorgyKnob::ALL {
            assert!(knob.caption().is_ascii(), "{knob:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_corgy_knob(knob)),
                format!("Corgy{knob:?}"),
                "{knob:?} wears another control's tip"
            );
        }
    }

    #[test]
    fn every_corgy_picker_is_in_all_once_in_face_order() {
        assert_eq!(CorgyPicker::ALL.len(), 6);
        for picker in CorgyPicker::ALL.iter() {
            assert_eq!(
                CorgyPicker::ALL
                    .iter()
                    .filter(|other| *other == picker)
                    .count(),
                1,
                "{picker:?} is listed twice"
            );
            assert_eq!(CorgyPicker::from_index(picker.index()), *picker);
        }
        let tone = CorgyPicker::ALL
            .iter()
            .filter(|picker| matches!(picker.group(), Group::Tone))
            .count();
        let osc = CorgyPicker::ALL
            .iter()
            .filter(|picker| matches!(picker.group(), Group::Osc))
            .count();
        let module = CorgyPicker::ALL
            .iter()
            .filter(|picker| matches!(picker.group(), Group::Mod))
            .count();
        assert_eq!((tone, osc, module), (1, 3, 2));
    }

    #[test]
    fn each_corgy_picker_is_named_by_its_own_caption_and_tip() {
        assert_eq!(
            CorgyPicker::ALL.map(CorgyPicker::caption),
            ["MODE", "OSC 1", "OSC 2", "INTERVAL", "OCT 1", "OCT 2"]
        );
        for picker in CorgyPicker::ALL {
            assert!(picker.caption().is_ascii(), "{picker:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_corgy_picker(picker)),
                format!("Corgy{picker:?}"),
                "{picker:?} wears another control's tip"
            );
        }
    }

    #[test]
    fn each_corgy_key_is_named_by_its_own_caption_and_tip() {
        assert_eq!(
            CorgyKey::ALL.map(CorgyKey::caption),
            ["MONO", "HOLD", "P SYNC", "V SYNC"]
        );
        for key in CorgyKey::ALL {
            assert!(key.caption().is_ascii(), "{key:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_corgy_key(key)),
                format!("Corgy{key:?}"),
                "{key:?} wears another control's tip"
            );
            assert_eq!(CorgyKey::from_index(key.index()), key);
        }
    }

    #[test]
    fn publishing_a_corgy_dial_moves_exactly_that_field_and_reading_it_returns_it() {
        for knob in CorgyKnob::ALL {
            let shared = a_corgy();
            let before: Vec<f32> = CorgyKnob::ALL
                .iter()
                .map(|other| other.read(&shared))
                .collect();
            knob.publish(&shared, 0.75);
            let span = f32::from(knob.field().max - knob.field().min);
            let quantum = 1.0 / span;
            assert!(
                (knob.read(&shared) - 0.75).abs() <= quantum / 2.0 + 1e-6,
                "{knob:?} does not read back what it published: {}",
                knob.read(&shared)
            );
            for (index, other) in CorgyKnob::ALL.iter().enumerate() {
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
    fn every_corgy_picker_steps_forward_and_back_and_wraps() {
        for picker in CorgyPicker::ALL {
            let shared = a_corgy();
            let count = picker.count();
            let start = picker.value_index(&shared);
            for step in 1..=count {
                assert!(picker.step(&shared, 1), "{picker:?} step {step}");
                assert_eq!(
                    picker.value_index(&shared),
                    (start + step) % count,
                    "{picker:?} step {step}"
                );
            }
            assert!(picker.step(&shared, -1), "{picker:?} backward");
            assert_eq!(
                picker.value_index(&shared),
                (start + count - 1) % count,
                "{picker:?} wraps backward"
            );
        }
    }

    #[test]
    fn the_oscillator_pickers_wrap_over_the_48_multisounds_and_write_their_slots() {
        for (picker, read) in [
            (
                CorgyPicker::Osc1,
                (|patch: &CorgyPatch| patch.osc1_multisound()) as fn(&CorgyPatch) -> u8,
            ),
            (
                CorgyPicker::Osc2,
                (|patch: &CorgyPatch| patch.osc2_multisound()) as fn(&CorgyPatch) -> u8,
            ),
        ] {
            let shared = a_corgy();
            for (index, sound) in Multisound::ALL.into_iter().enumerate() {
                assert_eq!(picker.value_index(&shared), index);
                assert_eq!(read(&shared.corgy_patch().expect("patch")), sound.m1_slot());
                assert_eq!(picker.value_text(&shared), sound.name());
                assert_eq!(picker.well_text(&shared), sound.name());
                assert!(picker.step(&shared, 1), "{picker:?} at {index}");
            }
            assert_eq!(picker.value_index(&shared), 0, "wrapped");
            assert_eq!(
                read(&shared.corgy_patch().expect("patch")),
                Multisound::APiano.m1_slot(),
                "wrapping returns to APIANO's slot"
            );
        }
    }

    #[test]
    fn the_mode_picker_steps_between_single_and_double() {
        let shared = a_corgy();
        assert_eq!(CorgyPicker::Mode.well_text(&shared), "SINGLE");
        assert_eq!(CorgyPicker::Mode.value_text(&shared), "SINGLE");
        assert!(CorgyPicker::Mode.step(&shared, 1));
        assert_eq!(CorgyPicker::Mode.well_text(&shared), "DOUBLE");
        assert_eq!(
            shared.corgy_patch().expect("patch").osc_mode(),
            OscMode::Double
        );
        assert!(CorgyPicker::Mode.step(&shared, 1));
        assert_eq!(CorgyPicker::Mode.well_text(&shared), "SINGLE");
    }

    #[test]
    fn the_interval_picker_wraps_minus_twelve_to_plus_twelve() {
        let shared = a_corgy();
        assert_eq!(CorgyPicker::Interval.well_text(&shared), "+0");
        assert_eq!(CorgyPicker::Interval.value_text(&shared), "+0 st");
        for step in 1..=12 {
            assert!(CorgyPicker::Interval.step(&shared, 1));
            assert_eq!(shared.corgy_patch().expect("patch").osc2_interval(), step);
        }
        assert_eq!(CorgyPicker::Interval.well_text(&shared), "+12");
        assert!(CorgyPicker::Interval.step(&shared, 1));
        assert_eq!(
            shared.corgy_patch().expect("patch").osc2_interval(),
            INTERVAL_MIN
        );
        assert_eq!(CorgyPicker::Interval.well_text(&shared), "-12");
        assert!(CorgyPicker::Interval.step(&shared, -1));
        assert_eq!(
            shared.corgy_patch().expect("patch").osc2_interval(),
            INTERVAL_MAX
        );
    }

    #[test]
    fn the_octave_pickers_step_16_8_and_4_foot() {
        for (picker, read) in [
            (
                CorgyPicker::Oct1,
                (|patch: &CorgyPatch| patch.osc1_octave()) as fn(&CorgyPatch) -> Octave,
            ),
            (
                CorgyPicker::Oct2,
                (|patch: &CorgyPatch| patch.osc2_octave()) as fn(&CorgyPatch) -> Octave,
            ),
        ] {
            let shared = a_corgy();
            assert_eq!(read(&shared.corgy_patch().expect("patch")), Octave::Normal8);
            assert_eq!(picker.well_text(&shared), "8'");
            assert!(picker.step(&shared, 1));
            assert_eq!(read(&shared.corgy_patch().expect("patch")), Octave::Up4);
            assert_eq!(picker.well_text(&shared), "4'");
            assert!(picker.step(&shared, 1));
            assert_eq!(read(&shared.corgy_patch().expect("patch")), Octave::Down16);
            assert_eq!(picker.well_text(&shared), "16'");
            assert!(picker.step(&shared, -1));
            assert_eq!(read(&shared.corgy_patch().expect("patch")), Octave::Up4);
        }
    }

    #[test]
    fn the_detune_dial_quantises_minus_50_to_plus_50_cents() {
        let shared = a_corgy();
        assert_eq!(CorgyKnob::Detune.value_text(0.0), "-50 ct");
        assert_eq!(CorgyKnob::Detune.value_text(0.5), "+0 ct");
        assert_eq!(CorgyKnob::Detune.value_text(1.0), "+50 ct");
        CorgyKnob::Detune.publish(&shared, 0.0);
        assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), -50);
        CorgyKnob::Detune.publish(&shared, 1.0);
        assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), 50);
        CorgyKnob::Detune.publish(&shared, 0.5);
        assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), 0);
    }

    #[test]
    fn the_signed_dials_show_a_sign_and_the_unsigned_ones_do_not() {
        assert_eq!(CorgyKnob::KeyTrack.value_text(0.0), "-99");
        assert_eq!(CorgyKnob::KeyTrack.value_text(1.0), "+99");
        assert_eq!(CorgyKnob::VelSens.value_text(0.5), "+0");
        assert_eq!(CorgyKnob::Cutoff.value_text(1.0), "99");
        assert_eq!(CorgyKnob::PitchMg.value_text(1.0), "99");
    }

    #[test]
    fn every_corgy_key_toggles_its_own_bit() {
        for key in CorgyKey::ALL {
            let shared = a_corgy();
            let before = CorgyKey::ALL.map(|other| other.read(&shared));
            assert!(key.publish(&shared));
            assert!(key.read(&shared), "{key:?} did not light");
            for (index, other) in CorgyKey::ALL.iter().enumerate() {
                if *other != key {
                    assert_eq!(
                        other.read(&shared),
                        before[index],
                        "{key:?} moved {other:?} as well"
                    );
                }
            }
            assert!(key.publish(&shared));
            assert!(!key.read(&shared), "{key:?} did not turn off");
        }
    }
}
