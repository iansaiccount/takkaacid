//! The effects a slot can be.
//!
//! One list holds every kind and the words it puts on the face: its heading, its three knob captions, its two spare keys, where
//! a fresh slot starts, and the one sentence a tooltip adds under its section's. The band reads its captions from here, the
//! picker reads its rows from here, the save file writes the kind as [`EffectKind::index`], and a kind that is not in this list
//! cannot be picked, drawn, saved or loaded.
//!
//! **The order is a save-file fact.** A slot's kind is stored as its position in [`EffectKind::ALL`], so the first two are
//! `Reverb` and `Delay` forever: every song written before the picker opened on a room above an echo. Inserting a kind before
//! the end renumbers what follows and needs a `SAVE_VERSION` migration, as `Pump` at 7 did for the MIDI kinds.

use acid_core::delay::{Division, nearest, position_of};
use acid_core::effect::MAX_KNOBS;
use acid_core::midi_fx::{self, ChordSpread, ChordType};
use acid_core::mutator::Waveform;
use acid_core::vocoder::ModSource;

use crate::device::DeviceKind;
use crate::state::EffectSlot;

/// The catalogue entry a detent knob position selects, rounded like a division knob.
fn detent_index(position: f32, count: usize) -> usize {
    let last = count.saturating_sub(1).max(1);
    (position.clamp(0.0, 1.0) * last as f32).round() as usize
}

/// The knob position a catalogue entry rests at.
fn detent_position(index: usize, count: usize) -> f32 {
    let last = count.saturating_sub(1).max(1);
    index.min(last) as f32 / last as f32
}

/// One switch under a column's heading: the word it shows lit, and the word it shows dark.
///
/// Two words rather than one and a `bool`, because the console already had a key whose caption changes with its state — the
/// delay's `FREE`/`SYNC` — and the face should not learn a second way to say the same thing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct KindSwitch {
    pub on: &'static str,
    pub off: &'static str,
}

/// One list holds every kind and the words it puts on the face.
///
/// The enum, `ALL`, and the eight declarative accessors — `label`, `knobs`, `switches`, `launch`, `says`, `is_midi`,
/// `resets_knobs` and `routable` — are generated from the entries below, so a kind cannot exist in one and be missing from
/// another, which is what nine hand-kept lists for eleven kinds used to mean. Add a kind by adding an entry.
///
/// The order of `ALL` is the order of the entries below and nothing else, and that order is a save-file fact: `index` is the
/// stored number, so a reorder quietly re-means every saved song's slots. `index`/`from_index` stay derived from `ALL`, and a
/// `match` over the enum elsewhere is written out in full, so a new entry fails to compile where a decision is owed.
macro_rules! catalogue {
    ($(
        $(#[$meta:meta])*
        $variant:ident => {
            label: $label:expr,
            knobs: $knobs:expr,
            switches: $switches:expr,
            launch: $launch:expr,
            says: $says:expr,
            is_midi: $is_midi:expr,
            resets_knobs: $resets_knobs:expr,
            routable: $routable:expr,
        },
    )*) => {
        /// What an effect slot can be.
        #[derive(Copy, Clone, Debug, PartialEq, Eq)]
        pub enum EffectKind {
            $($(#[$meta])* $variant,)*
        }

        impl EffectKind {
            /// Every kind, in the order the picker offers them — which is also the order the file records.
            // The `15` is the number of entries below: the compiler rejects a table whose length disagrees, so a
            // new kind is one entry plus this one number, and a reorder is what the pin test below rejects.
            pub const ALL: [EffectKind; 15] = [$(EffectKind::$variant),*];

            /// The word in the column's heading, after `TRACK` or `GLOBAL`, and in the picker's rows.
            pub fn label(self) -> &'static str {
                match self {
                    $(EffectKind::$variant => $label,)*
                }
            }

            /// The nine knob captions, left to right: a three-knob kind's three captions and then six empty strings,
            /// because a slot always offers nine positions; a two-page kind (the amp) fills the first six and a
            /// three-page kind (the mutator) fills all nine. [`Self::knob_count`] is how many of the nine are real.
            pub fn knobs(self) -> [&'static str; MAX_KNOBS] {
                match self {
                    $(EffectKind::$variant => $knobs,)*
                }
            }

            /// The two spare keys under the heading, and the words each shows. `None` where the kind has no second key, so a
            /// column whose kind has none draws nothing there rather than a key that does nothing.
            pub fn switches(self) -> [Option<KindSwitch>; 2] {
                match self {
                    $(EffectKind::$variant => $switches,)*
                }
            }

            /// Where a fresh slot of this kind starts, as the nine knob positions.
            ///
            /// These are the launch positions, so they are also the file's defaults: `the_files_defaults_are_the_launch_position`
            /// pins them together, and a fresh console sounds exactly as it did before there were slots. The positions a kind
            /// does not use are `0.0` — inert positions a wider effect reads instead.
            pub fn launch(self) -> [f32; MAX_KNOBS] {
                match self {
                    $(EffectKind::$variant => $launch,)*
                }
            }

            /// One sentence for the tooltip's computed line: what this kind is, and what its three knobs do.
            pub fn says(self) -> &'static str {
                match self {
                    $(EffectKind::$variant => $says,)*
                }
            }

            /// Whether this kind is a MIDI effect that runs before the voices.
            pub fn is_midi(self) -> bool {
                match self {
                    $(EffectKind::$variant => $is_midi,)*
                }
            }

            /// Whether picking this kind into a slot resets its nine positions to [`Self::launch`]. `PUMP`, `AMP`, `ROBOT` and
            /// `MUTATOR` do: their defaults are their whole sound, and inheriting another kind's positions would leave one off the
            /// beat, another silent, or the robot without its launch tuning.
            pub fn resets_knobs(self) -> bool {
                match self {
                    $(EffectKind::$variant => $resets_knobs,)*
                }
            }

            /// Whether a track slot of this kind can choose `SEND` or `INSERT`. Audio effects do; `PUMP`, `VOCODER` and `ROBOT`
            /// are always inserted, and a MIDI effect has no audio path at all.
            pub fn routable(self) -> bool {
                match self {
                    $(EffectKind::$variant => $routable,)*
                }
            }
        }
    };
}

catalogue! {
    Reverb => {
        label: "REVERB",
        knobs: ["SIZE", "DAMP", "PRE-DLY", "", "", "", "", "", ""],
        switches: [None, None],
        launch: [0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A room: SIZE for how long it rings, DAMP for how dark, PRE-DELAY to set the tail back from the note.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    Delay => {
        label: "DELAY",
        knobs: ["TIME", "FDBK", "TONE", "", "", "", "", "", ""],
        switches: [
            Some(KindSwitch {
                on: "FREE",
                off: "SYNC",
            }),
            Some(KindSwitch {
                on: "PING",
                off: "PING",
            }),
        ],
        launch: [
            position_of(Division::Quarter, &Division::ALL),
            0.4,
            0.6,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        says: "An echo: TIME for how far apart the repeats are, FDBK for how many, TONE for how dark each pass returns.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    /// The four characters the picker was built for; `CHORUS` is the first of them.
    Chorus => {
        // `TONE` is the delay's word too, on purpose: it is the same one-pole in a different wet path, and a player who
        // has met it once should meet it again by the same name.
        label: "CHORUS",
        knobs: ["RATE", "DEPTH", "TONE", "", "", "", "", "", ""],
        // A chorus has no mode and no routing key: three knobs and an `ON` is the whole of it, so the two spare rects under
        // the heading are left unpainted and unhit-tested rather than given keys that do nothing.
        switches: [None, None],
        // A slow drift at half depth, bright: a fresh pick is heard as movement and not as a wobble, which is the difference
        // between "something happened" and "something is wrong".
        launch: [0.35, 0.5, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A shimmer: RATE for how fast it drifts, DEPTH for how far, TONE to take the fizz off what comes back.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    Drive => {
        label: "SHAPER",
        knobs: ["DRIVE", "TONE", "BIAS", "", "", "", "", "", ""],
        switches: [None, None],
        // A third of the way into the clip with a little bias: dirt you can hear, not a wall, and the evens already there.
        launch: [0.35, 0.7, 0.15, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A wave-shaper: DRIVE for how hard it clips, TONE for how dark after the clip, BIAS to tip it and bring the even harmonics.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    Phaser => {
        label: "PHASER",
        knobs: ["RATE", "DEPTH", "FDBK", "", "", "", "", "", ""],
        switches: [None, None],
        // A slow sweep at half depth with a little resonance: the swoosh is audible on the first pick, the whistle is the
        // player's to find.
        launch: [0.3, 0.5, 0.35, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A sweep: RATE for how fast the notches travel, DEPTH for how far, FDBK to sharpen them into a whistle.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    Crush => {
        label: "CRUSH",
        knobs: ["BITS", "RATE", "TONE", "", "", "", "", "", ""],
        switches: [None, None],
        // Nine-ish bits and a ten-sample hold, tone fairly open: a fresh `CRUSH` has to be *unmistakably* a crusher. The first
        // choice — twelve bits and no hold — was so nearly transparent that a player at maximum send heard the dry and nothing
        // else, which reads as a broken effect rather than a subtle one.
        launch: [0.45, 0.15, 0.75, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A defect by design: BITS for how few levels a sample may land on, RATE for how long each is held, TONE for the hiss.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    /// The console's level: a compressor with an optional key, so one track can duck another. Appended at 6.
    Compressor => {
        label: "COMPRESSOR",
        // Three knobs on page 1 and `MAKEUP` alone on page 2; the four captions derive `knob_count() == 4` and `pages() == 2`.
        knobs: ["THRESH", "RATIO", "RELEASE", "MAKEUP", "", "", "", "", ""],
        // The compressor's two spare rects: `FAST`/`SLOW` is a state, and the `SC` key is a door — its light is the slot's own
        // byte, so no `KindSwitch` describes it.
        switches: [
            Some(KindSwitch {
                on: "FAST",
                off: "SLOW",
            }),
            None,
        ],
        // Threshold a little over half (about −26 dBFS), about 4.5:1, a medium release and unity makeup: the first pick
        // compresses, and is heard to.
        launch: [0.55, 0.5, 0.45, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A compressor: THRESH for where it starts, RATIO for how hard, RELEASE for how fast it lets go, MAKEUP for the level back up on page 2; SLOW/FAST is its attack and SC keys it to another track.",
        is_midi: false,
        resets_knobs: false,
        routable: true,
    },
    /// A beat-synced pump after the compressor, with a virtual metronome kick inside. Inserted at 7; the MIDI kinds moved after
    /// it in `SAVE_VERSION` 38.
    Pump => {
        label: "PUMP",
        knobs: ["INTENSITY", "OFFSET", "MAKEUP", "", "", "", "", "", ""],
        // The pump has no spare keys: the beat is the rack's, and there is no sidechain card to open.
        switches: [None, None],
        // A strong pump on the downbeat at unity makeup: a fresh pick is the classic house duck at once.
        launch: [0.65, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        says: "A beat-synced pump: INTENSITY for how deep it ducks, OFFSET for where in the beat the duck lands, MAKEUP for the level back up.",
        is_midi: false,
        resets_knobs: true,
        routable: false,
    },
    /// A tempo-synced note delay: dry note plus fixed-gate echoes. Appended at 8.
    MidiDelay => {
        label: "MIDI DELAY",
        knobs: ["TIME", "FDBK", "GATE", "", "", "", "", "", ""],
        switches: [None, None],
        launch: [
            position_of(Division::Eighth, &Division::ALL),
            0.5,
            0.5,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        says: "A MIDI echo: TIME for the gap between repeats, FDBK for how many, GATE for how long each repeat holds; it delays notes before the voices.",
        is_midi: true,
        resets_knobs: false,
        routable: false,
    },
    /// A chord generator: one note becomes the chord shape. Appended at 9.
    Chord => {
        label: "CHORD",
        knobs: ["TYPE", "SPREAD", "STRUM", "", "", "", "", "", ""],
        switches: [
            Some(KindSwitch {
                on: "DOWN",
                off: "UP",
            }),
            None,
        ],
        launch: [
            detent_position(ChordType::Major.index(), ChordType::ALL.len()),
            detent_position(ChordSpread::Close.index(), ChordSpread::ALL.len()),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        says: "A chord from one note: TYPE picks the shape, SPREAD opens it out, STRUM rolls the notes up or down the chord.",
        is_midi: true,
        resets_knobs: false,
        routable: false,
    },
    /// An arpeggiator: held notes become a repeating sequence. Appended at 10.
    Arpeggiator => {
        label: "ARPEGGIATOR",
        knobs: ["RATE", "GATE", "OCTAVES", "", "", "", "", "", ""],
        switches: [
            Some(KindSwitch {
                on: "DOWN",
                off: "UP",
            }),
            Some(KindSwitch {
                on: "HOLD",
                off: "HOLD",
            }),
        ],
        launch: [
            position_of(Division::Sixteenth, &Division::ALL),
            0.5,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        says: "An arpeggiator: RATE for the gap between ticks, GATE for note length, OCTAVES for range; DOWN reverses the order and HOLD latches the notes.",
        is_midi: true,
        resets_knobs: false,
        routable: false,
    },
    /// A guitar amp: the first composite effect, `drive → tone → cab`. Appended at 11.
    Amp => {
        label: "AMP",
        knobs: [
            "GAIN", "BASS", "MID", "TREBLE", "PRESENCE", "MASTER", "", "", ""
        ],
        switches: [None, None],
        // A fresh pick sounds like an amp, never silent: a little drive, the tone stack at noon, the presence halfway and the
        // master at 0.7. `MASTER` is the sixth knob, so a two-page kind cannot inherit a three-knob kind's positions — picking
        // `AMP` brings all six live knobs to launch.
        launch: [0.35, 0.5, 0.5, 0.5, 0.5, 0.7, 0.0, 0.0, 0.0],
        says: "A guitar amp: GAIN into the drive, BASS/MID/TREBLE the tone, PRESENCE the speaker's top, MASTER the output level.",
        is_midi: false,
        resets_knobs: true,
        routable: true,
    },
    /// A 16-band vocoder: a carrier shaped by another track's key (`DEVICE`, with `SELF` from its device list) or a
    /// looped sample (`SAMPLE`). Appended at 12; always inserted, because a vocoded signal is the carrier and not a copy
    /// beside it.
    Vocoder => {
        label: "VOCODER",
        knobs: [
            "SOURCE", "MIX", "SHIFT", "RELEASE", "RES", "ATTACK", "", "", ""
        ],
        // The `MOD` door is a door, not a state — like the compressor's `SC` key, its light is the slot's own state and no
        // `KindSwitch` describes it.
        switches: [None, None],
        // `SOURCE` at DEVICE (with no key, so it listens to its own sound — the old SELF launch), `MIX` three-quarters wet,
        // `SHIFT` at no shift, `RELEASE` at about 22 ms, `RES` at the default Q 4 and `ATTACK` at about 22 ms: a fresh
        // vocoder talks without a sample loaded and tracks its own sound tightly enough to articulate.
        launch: [
            ModSource::Device.index() as f32 / (ModSource::ALL.len() - 1) as f32,
            0.75,
            0.5,
            0.4,
            0.4,
            0.4,
            0.0,
            0.0,
            0.0,
        ],
        says: "A vocoder: the SOURCE key cycles the modulator between DEVICE (pick SELF or another track from the device list) and SAMPLE, MIX blends the dry carrier back in, SHIFT moves the analysis bands up or down, RELEASE smooths the envelope follower, RES sharpens the band-pass, and ATTACK sets how fast the follower rises.",
        is_midi: false,
        resets_knobs: false,
        routable: false,
    },
    /// A simplified 1970s robot voice: the 16-band vocoder with its tuning fixed, so its defaults are the whole sound.
    /// Appended at 13; insert-only like `PUMP` and `VOCODER`.
    Robot => {
        label: "ROBOT",
        knobs: ["SOURCE", "MIX", "SHIFT", "", "", "", "", "", ""],
        // The `MOD` door is a door, not a state — like the compressor's `SC` key and the vocoder's `MOD`, its light is the
        // slot's own state and no `KindSwitch` describes it.
        switches: [None, None],
        // `SOURCE` at DEVICE (with no key, so it listens to its own sound — the `SELF` fallback), `MIX` 90% wet and `SHIFT`
        // centred: the fixed robot tuning supplies the rest, and a held chord is audible at once.
        launch: [
            ModSource::Device.index() as f32 / (ModSource::ALL.len() - 1) as f32,
            0.9,
            0.5,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        says: "A simplified vocoder tuned for a 70s robot voice: SOURCE picks DEVICE or SAMPLE, MIX blends the dry carrier, SHIFT moves the formants; best is SAMPLE with a dry spoken phrase or DEVICE keyed to a voice-like track while you hold a chord.",
        is_midi: false,
        resets_knobs: true,
        routable: false,
    },
    /// A stereo dual resonant low-pass filter with an envelope follower, a 4-waveform LFO and a VCA. Appended at 14;
    /// wet-only, so it can sit beside the channel or in it.
    Mutator => {
        label: "MUTATOR",
        knobs: [
            "CUTOFF",
            "RESO",
            "ENV SWP",
            "SENS",
            "ATTACK",
            "RELEASE",
            "RATE",
            "LFO DEP",
            "WAVE",
        ],
        // `ENV`/`GATE` is the follower mode; the destination key in the second spare rect is its own cycle key, so no
        // `KindSwitch` describes its three states.
        switches: [
            Some(KindSwitch {
                on: "GATE",
                off: "ENV",
            }),
            None,
        ],
        // A gentle sweep at launch: the cutoff near the middle, some resonance, a positive envelope sweep and a light
        // LFO so a fresh pick is audible as a moving filter rather than a closed one.
        launch: [0.45, 0.35, 0.65, 0.5, 0.15, 0.15, 0.4, 0.25, 0.0],
        says: "A stereo filter with an envelope follower and LFO: CUTOFF for the base frequency, RESO for sharpness, ENV SWP to sweep the cutoff with the level, SENS for the follower sensitivity, ATTACK and RELEASE for its shape, RATE for the LFO speed, LFO DEP for its depth and WAVE for its shape; ENV/GATE follows the level or gates, and the second key sends the LFO to VCF, BOTH or VCA.",
        is_midi: false,
        resets_knobs: true,
        routable: true,
    },
}

impl EffectKind {
    /// What a fresh slot holds, by slot index: slot 1 a room, slot 2 an echo — the console every song was written on.
    ///
    /// The one place this fact is stated. `state`, `device` and `persist` all read it, and so does the repair a corrupt kind goes
    /// through, so a third slot or a changed default moves in one place rather than six that can drift apart.
    pub const DEFAULT_SLOTS: [EffectKind; 2] = [EffectKind::Reverb, EffectKind::Delay];

    /// How many of the slot's nine knobs this kind actually uses: its non-empty captions. The rest are inert positions a
    /// kind does not have, kept at their launch value (`0.0`).
    pub fn knob_count(self) -> usize {
        self.knobs()
            .iter()
            .filter(|caption| !caption.is_empty())
            .count()
    }

    /// How many three-knob pages this kind's knobs fill: one for a three-knob kind, two for a six-knob one, three for a
    /// nine-knob one.
    pub fn pages(self) -> usize {
        self.knob_count().div_ceil(3)
    }

    /// Where this kind sits in [`Self::ALL`], which is what the file stores.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .expect("every kind is in ALL")
    }

    /// The kind at a stored position. A file is not trusted: a position past the end is the last kind rather than a panic on
    /// the audio thread, and `sanitize_effects` writes it back as the kind it loaded as.
    pub fn from_index(index: u8) -> EffectKind {
        Self::ALL[usize::from(index).min(Self::ALL.len() - 1)]
    }

    /// Whether a slot with this kind is offered on `global` or on a track of `kind`.
    pub fn offered_for(self, global: bool, kind: DeviceKind) -> bool {
        if self.is_midi() {
            !global && kind.accepts_midi_fx()
        } else {
            true
        }
    }

    /// The MIDI-effect setting this slot holds, or `None` when it is an audio kind or switched off.
    pub fn midi_setting(self, slot: &EffectSlot) -> Option<midi_fx::Setting> {
        if !slot.is_on() {
            return None;
        }
        match self {
            EffectKind::Reverb
            | EffectKind::Delay
            | EffectKind::Chorus
            | EffectKind::Drive
            | EffectKind::Phaser
            | EffectKind::Crush
            | EffectKind::Compressor
            | EffectKind::Pump
            | EffectKind::Amp
            | EffectKind::Vocoder
            | EffectKind::Robot
            | EffectKind::Mutator => None,
            EffectKind::MidiDelay => Some(midi_fx::Setting::midi_delay(
                nearest(slot.knob(0), &Division::ALL),
                slot.knob(1),
                slot.knob(2),
            )),
            EffectKind::Chord => Some(midi_fx::Setting::chord(
                ChordType::from_index(detent_index(slot.knob(0), ChordType::ALL.len())),
                ChordSpread::from_index(detent_index(slot.knob(1), ChordSpread::ALL.len())),
                slot.knob(2) * 100.0,
                slot.switch(0),
            )),
            EffectKind::Arpeggiator => Some(midi_fx::Setting::arpeggiator(
                nearest(slot.knob(0), &Division::ALL),
                slot.knob(1),
                1 + detent_index(slot.knob(2), 4) as u8,
                slot.switch(0),
                slot.switch(1),
            )),
        }
    }

    /// Where a detent knob comes to rest for this kind; continuous knobs return `value`.
    pub fn snap_knob(self, index: usize, value: f32) -> f32 {
        match self {
            EffectKind::Reverb
            | EffectKind::Delay
            | EffectKind::Chorus
            | EffectKind::Drive
            | EffectKind::Phaser
            | EffectKind::Crush
            | EffectKind::Compressor
            | EffectKind::Pump
            | EffectKind::Amp
            | EffectKind::Vocoder
            | EffectKind::Robot => value,
            EffectKind::Mutator => match index {
                8 => Waveform::from_position(value).position(),
                _ => value,
            },
            EffectKind::MidiDelay => match index {
                0 => position_of(nearest(value, &Division::ALL), &Division::ALL),
                1 | 2 => value,
                _ => value,
            },
            EffectKind::Chord => match index {
                0 => detent_position(
                    detent_index(value, ChordType::ALL.len()),
                    ChordType::ALL.len(),
                ),
                1 => detent_position(
                    detent_index(value, ChordSpread::ALL.len()),
                    ChordSpread::ALL.len(),
                ),
                2 => value,
                _ => value,
            },
            EffectKind::Arpeggiator => match index {
                0 => position_of(nearest(value, &Division::ALL), &Division::ALL),
                1 => value,
                2 => detent_position(detent_index(value, 4), 4),
                _ => value,
            },
        }
    }
}

/// Where a slot sits: beside the channel, or in it.
///
/// [`EffectKind`]'s second catalogue, and deliberately the same shape — `ALL`, `index`, `from_index`, `label` — because the file
/// stores a routing as its position exactly as it stores a kind, the card offers the two in this order, and a routing added later
/// would be appended here rather than written into a second list somewhere else.
///
/// **The order is a save-file fact, and the first entry is the default.** `Send` is index 0 because a version-17 document has no
/// routing field at all, so the file's `#[serde(default)]` zero has to mean the console every song was written on; `Insert` is
/// appended after it. The rack's two slots are never `Insert` — they are fed by every strip's global send and have no channel —
/// and `persist::sanitize` repairs a file that says otherwise.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Routing {
    /// Beside the channel: the strip's send knob feeds a 100 %-wet engine whose return is summed at the master. What every slot
    /// was before this existed, and what the rack's two always are.
    Send,
    /// In the channel, after the strip's EQ and before its mute, with the strip's send knob read as the wet/dry mix.
    Insert,
}

impl Routing {
    /// Every routing, in the order the card offers them — which is also the order the file records.
    pub const ALL: [Routing; 2] = [Routing::Send, Routing::Insert];

    /// Where this routing sits in [`Self::ALL`], which is what the file stores. Found rather than written down: a second
    /// positional list is the bug this repo has paid for twice.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|routing| *routing == self)
            .expect("every routing is in ALL")
    }

    /// The routing at a stored position. A file is not trusted, and unlike a kind a position past the end is **`Send`**, not the
    /// last variant: a byte this build never wrote must leave the slot beside the channel rather than put an effect into a channel
    /// nobody asked for. `persist::sanitize_slot` writes the repair back, so the document and the sound cannot disagree.
    pub fn from_index(index: u8) -> Routing {
        Self::ALL
            .get(usize::from(index))
            .copied()
            .unwrap_or(Routing::Send)
    }

    /// The word on the card's key and on the row's heading.
    pub fn label(self) -> &'static str {
        match self {
            Routing::Send => "SEND",
            Routing::Insert => "INSERT",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::delay::Division;
    use acid_core::midi_fx::{self, ChordSpread, ChordType};

    use crate::device::DeviceKind;
    use crate::state::EffectSlot;

    #[test]
    fn the_finished_catalogue_is_pinned_in_order() {
        // The kind is written to the file as its index, so this order is a contract with every song written from here: REVERB is
        // 0 and DELAY is 1, and every kind added after them is appended. This is the one place the whole order is stated, in
        // values rather than in a comment — a reorder is a save-file break, and a new kind has to edit this line.
        assert_eq!(EffectKind::ALL.len(), 15);
        assert_eq!(
            EffectKind::ALL,
            [
                EffectKind::Reverb,
                EffectKind::Delay,
                EffectKind::Chorus,
                EffectKind::Drive,
                EffectKind::Phaser,
                EffectKind::Crush,
                EffectKind::Compressor,
                EffectKind::Pump,
                EffectKind::MidiDelay,
                EffectKind::Chord,
                EffectKind::Arpeggiator,
                EffectKind::Amp,
                EffectKind::Vocoder,
                EffectKind::Robot,
                EffectKind::Mutator,
            ]
        );
        assert_eq!(
            EffectKind::Reverb.knobs(),
            ["SIZE", "DAMP", "PRE-DLY", "", "", "", "", "", ""]
        );
        assert_eq!(
            EffectKind::Delay.knobs(),
            ["TIME", "FDBK", "TONE", "", "", "", "", "", ""]
        );
        assert_eq!(EffectKind::Reverb.switches(), [None, None]);
        assert_eq!(
            EffectKind::Delay.switches(),
            [
                Some(KindSwitch {
                    on: "FREE",
                    off: "SYNC"
                }),
                Some(KindSwitch {
                    on: "PING",
                    off: "PING"
                })
            ]
        );
        assert_eq!(EffectKind::Drive.label(), "SHAPER");
        assert_eq!(
            EffectKind::Drive.knobs(),
            ["DRIVE", "TONE", "BIAS", "", "", "", "", "", ""]
        );
        // The compressor's own controls: four knobs over two pages, and one switch — the sidechain's key is a door, not a state,
        // because the source lives in the slot's byte and a second flag would be a second answer.
        assert_eq!(EffectKind::Compressor.index(), 6);
        assert_eq!(
            EffectKind::Compressor.knobs(),
            ["THRESH", "RATIO", "RELEASE", "MAKEUP", "", "", "", "", ""]
        );
        assert_eq!(EffectKind::Compressor.knob_count(), 4);
        assert_eq!(EffectKind::Compressor.pages(), 2);
        assert_eq!(
            EffectKind::Compressor.launch(),
            [0.55, 0.5, 0.45, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert!(EffectKind::Compressor.says().contains("MAKEUP"));
        assert_eq!(
            EffectKind::Compressor.switches(),
            [
                Some(KindSwitch {
                    on: "FAST",
                    off: "SLOW"
                }),
                None
            ]
        );
        // The pump sits after the compressor at index 7, with the MIDI kinds moved to 8, 9 and 10 by `SAVE_VERSION` 38.
        assert_eq!(EffectKind::Pump.index(), 7);
        assert_eq!(EffectKind::Pump.label(), "PUMP");
        assert_eq!(
            EffectKind::Pump.knobs(),
            ["INTENSITY", "OFFSET", "MAKEUP", "", "", "", "", "", ""]
        );
        assert_eq!(EffectKind::Pump.switches(), [None, None]);
        assert_eq!(
            EffectKind::Pump.launch(),
            [0.65, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(EffectKind::Pump.knob_count(), 3);
        assert_eq!(EffectKind::Pump.pages(), 1);
        assert!(!EffectKind::Pump.is_midi());
        assert!(EffectKind::Pump.resets_knobs());
        assert!(!EffectKind::Reverb.resets_knobs());
        assert!(EffectKind::Chorus.routable());
        assert!(!EffectKind::Pump.routable());
        assert!(!EffectKind::MidiDelay.routable());
        assert!(EffectKind::Pump.offered_for(true, DeviceKind::Drums));
        assert!(EffectKind::Pump.offered_for(false, DeviceKind::Drums));
        // MIDI effects appended after the eight audio kinds: indices 8, 9 and 10 stay a save-file contract too.
        assert_eq!(EffectKind::MidiDelay.index(), 8);
        assert_eq!(EffectKind::Chord.index(), 9);
        assert_eq!(EffectKind::Arpeggiator.index(), 10);
        assert_eq!(EffectKind::MidiDelay.label(), "MIDI DELAY");
        assert_eq!(EffectKind::Chord.label(), "CHORD");
        assert_eq!(EffectKind::Arpeggiator.label(), "ARPEGGIATOR");
        assert_eq!(
            EffectKind::MidiDelay.knobs(),
            ["TIME", "FDBK", "GATE", "", "", "", "", "", ""]
        );
        assert_eq!(
            EffectKind::Chord.knobs(),
            ["TYPE", "SPREAD", "STRUM", "", "", "", "", "", ""]
        );
        assert_eq!(
            EffectKind::Arpeggiator.knobs(),
            ["RATE", "GATE", "OCTAVES", "", "", "", "", "", ""]
        );
        assert_eq!(EffectKind::MidiDelay.switches(), [None, None]);
        assert_eq!(
            EffectKind::Chord.switches(),
            [
                Some(KindSwitch {
                    on: "DOWN",
                    off: "UP"
                }),
                None
            ]
        );
        assert_eq!(
            EffectKind::Arpeggiator.switches(),
            [
                Some(KindSwitch {
                    on: "DOWN",
                    off: "UP"
                }),
                Some(KindSwitch {
                    on: "HOLD",
                    off: "HOLD"
                })
            ]
        );
        assert_eq!(
            EffectKind::MidiDelay.launch(),
            [
                position_of(Division::Eighth, &Division::ALL),
                0.5,
                0.5,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0
            ]
        );
        assert_eq!(
            EffectKind::Chord.launch(),
            [
                ChordType::Major.index() as f32 / (ChordType::ALL.len() - 1) as f32,
                ChordSpread::Close.index() as f32 / (ChordSpread::ALL.len() - 1) as f32,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0
            ]
        );
        assert_eq!(
            EffectKind::Arpeggiator.launch(),
            [
                position_of(Division::Sixteenth, &Division::ALL),
                0.5,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0
            ]
        );
        assert!(EffectKind::MidiDelay.is_midi());
        assert!(EffectKind::Chord.is_midi());
        assert!(EffectKind::Arpeggiator.is_midi());
        assert!(!EffectKind::Reverb.is_midi());
        assert!(!EffectKind::Compressor.is_midi());
        // The amp is the first composite kind and the first to fill all six knobs over two pages: appended last at index 11, so no
        // earlier kind's stored number moves.
        assert_eq!(EffectKind::Amp.index(), 11);
        assert_eq!(EffectKind::Amp.label(), "AMP");
        assert_eq!(
            EffectKind::Amp.knobs(),
            [
                "GAIN", "BASS", "MID", "TREBLE", "PRESENCE", "MASTER", "", "", ""
            ]
        );
        assert_eq!(EffectKind::Amp.switches(), [None, None]);
        assert_eq!(
            EffectKind::Amp.launch(),
            [0.35, 0.5, 0.5, 0.5, 0.5, 0.7, 0.0, 0.0, 0.0]
        );
        assert_eq!(EffectKind::Amp.knob_count(), 6);
        assert_eq!(EffectKind::Amp.pages(), 2);
        assert!(!EffectKind::Amp.is_midi());
        assert!(EffectKind::Amp.resets_knobs());
        assert!(EffectKind::Amp.routable());
        for caption in ["GAIN", "BASS", "MID", "TREBLE", "PRESENCE", "MASTER"] {
            assert!(
                EffectKind::Amp.says().contains(caption),
                "{} should name {} in its sentence",
                EffectKind::Amp.label(),
                caption
            );
        }
        // The vocoder is appended at index 12: a 16-band insert whose MOD door is a door, not a switch, and whose fresh
        // slot launches on DEVICE with no key (self-modulation) with MIX three-quarters wet, SHIFT centred and RELEASE near
        // 22 ms so it is audible before any sample is loaded. The SOURCE key still writes `knobs[0]`, so it remains the first
        // caption.
        assert_eq!(EffectKind::Vocoder.index(), 12);
        assert_eq!(EffectKind::Vocoder.label(), "VOCODER");
        assert_eq!(
            EffectKind::Vocoder.knobs(),
            [
                "SOURCE", "MIX", "SHIFT", "RELEASE", "RES", "ATTACK", "", "", ""
            ]
        );
        assert_eq!(EffectKind::Vocoder.switches(), [None, None]);
        assert_eq!(
            EffectKind::Vocoder.launch(),
            [0.0, 0.75, 0.5, 0.4, 0.4, 0.4, 0.0, 0.0, 0.0]
        );
        assert_eq!(EffectKind::Vocoder.knob_count(), 6);
        assert_eq!(
            EffectKind::Vocoder.pages(),
            2,
            "six captions derive two pages; the vocoder draws its own row and its own `1/2` page key"
        );
        for caption in ["RES", "ATTACK"] {
            assert!(
                EffectKind::Vocoder.says().contains(caption),
                "{} should name {} in its sentence",
                EffectKind::Vocoder.label(),
                caption
            );
        }
        assert!(!EffectKind::Vocoder.is_midi());
        assert!(!EffectKind::Vocoder.resets_knobs());
        assert!(!EffectKind::Vocoder.routable());
        assert_eq!(
            ModSource::from_position(EffectKind::Vocoder.launch()[0]),
            ModSource::Device,
            "a fresh vocoder listens to its key, which is SELF until one is picked"
        );
        // The robot is appended at index 13: the simplified vocoder, with a three-knob face and fixed tuning, insert-only
        // and resetting its six positions to its own launch on pick. Its SOURCE key still writes `knobs[0]`, at DEVICE.
        assert_eq!(EffectKind::Robot.index(), 13);
        assert_eq!(EffectKind::Robot.label(), "ROBOT");
        assert_eq!(
            EffectKind::Robot.knobs(),
            ["SOURCE", "MIX", "SHIFT", "", "", "", "", "", ""]
        );
        assert_eq!(EffectKind::Robot.switches(), [None, None]);
        assert_eq!(
            EffectKind::Robot.launch(),
            [0.0, 0.9, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(EffectKind::Robot.knob_count(), 3);
        assert_eq!(EffectKind::Robot.pages(), 1);
        assert!(!EffectKind::Robot.is_midi());
        assert!(EffectKind::Robot.resets_knobs());
        assert!(!EffectKind::Robot.routable());
        assert_eq!(
            ModSource::from_position(EffectKind::Robot.launch()[0]),
            ModSource::Device,
            "a fresh robot launches on DEVICE, which is SELF until a key is picked"
        );
        assert_eq!(EffectKind::ALL.last(), Some(&EffectKind::Mutator));
        assert_eq!(
            EffectKind::from_index(200),
            *EffectKind::ALL.last().unwrap()
        );
    }

    #[test]
    fn the_mutator_entry_pins_its_nine_controls_and_keys() {
        assert_eq!(EffectKind::Mutator.index(), 14);
        assert_eq!(EffectKind::Mutator.label(), "MUTATOR");
        assert_eq!(
            EffectKind::Mutator.knobs(),
            [
                "CUTOFF", "RESO", "ENV SWP", "SENS", "ATTACK", "RELEASE", "RATE", "LFO DEP", "WAVE"
            ]
        );
        assert_eq!(
            EffectKind::Mutator.switches(),
            [
                Some(KindSwitch {
                    on: "GATE",
                    off: "ENV"
                }),
                None
            ]
        );
        assert_eq!(
            EffectKind::Mutator.launch(),
            [0.45, 0.35, 0.65, 0.5, 0.15, 0.15, 0.4, 0.25, 0.0]
        );
        assert_eq!(EffectKind::Mutator.knob_count(), 9);
        assert_eq!(EffectKind::Mutator.pages(), 3);
        assert!(!EffectKind::Mutator.is_midi());
        assert!(EffectKind::Mutator.resets_knobs());
        assert!(EffectKind::Mutator.routable());
        let slot = EffectSlot::new(EffectKind::Mutator);
        slot.set_on(true);
        assert_eq!(EffectKind::Mutator.midi_setting(&slot), None);
        for caption in [
            "CUTOFF", "RESO", "ENV SWP", "SENS", "ATTACK", "RELEASE", "RATE", "LFO DEP", "WAVE",
            "ENV", "GATE", "VCF", "BOTH", "VCA",
        ] {
            assert!(
                EffectKind::Mutator.says().contains(caption),
                "MUTATOR should name {caption} in its sentence"
            );
        }
    }

    #[test]
    fn mutator_snaps_only_the_wave_knob_to_its_four_detents() {
        for (position, expected) in [(0.0, 0.0), (0.3, 1.0 / 3.0), (0.8, 2.0 / 3.0), (1.0, 1.0)] {
            assert!(
                (EffectKind::Mutator.snap_knob(8, position) - expected).abs() < 1e-6,
                "position {position} should snap to {expected}"
            );
        }
        for index in 0..8 {
            assert_eq!(EffectKind::Mutator.snap_knob(index, 0.37), 0.37);
        }
    }

    #[test]
    fn every_kind_says_what_its_knobs_do_and_its_own_captions_are_distinct() {
        // **Captions are shared across kinds on purpose.** `TONE` is the delay's third knob and the chorus's, and the design's
        // table gives it to several kinds: it is the same one-pole in a different wet path, and a player who has met the word
        // once should meet it again by the same name. So the rule is within a kind — one row cannot put two `TONE`s in front of
        // a player — and every caption is a word, not a glyph.
        for kind in EffectKind::ALL {
            assert_eq!(
                EffectKind::from_index(kind.index() as u8),
                kind,
                "index and ALL must agree"
            );
            assert!(
                kind.says().len() > 20 && kind.says().is_ascii(),
                "{} needs a sentence",
                kind.label()
            );
            assert!(kind.label().is_ascii() && !kind.label().is_empty());
            let launch = kind.launch();
            assert!(
                launch.iter().all(|position| (0.0..=1.0).contains(position)),
                "{} launches outside the knob range",
                kind.label()
            );
            let mut seen: Vec<&'static str> = Vec::new();
            for label in kind.knobs().into_iter().take(kind.knob_count()) {
                assert!(!label.is_empty() && label.is_ascii());
                assert!(!seen.contains(&label), "{label} appears twice on one kind");
                seen.push(label);
            }
            for switch in kind.switches().into_iter().flatten() {
                assert!(switch.on.is_ascii() && switch.off.is_ascii());
            }
        }
    }

    #[test]
    fn the_routing_catalogue_is_two_and_never_panics_on_a_byte() {
        assert_eq!(Routing::ALL, [Routing::Send, Routing::Insert]);
        assert_eq!(Routing::Send.label(), "SEND");
        assert_eq!(Routing::Insert.label(), "INSERT");
        for routing in Routing::ALL {
            assert_eq!(Routing::from_index(routing.index() as u8), routing);
        }
        // Unlike the kind, a byte past the end is **the default**, not the last variant: a routing this build never wrote must put
        // the slot back beside the channel, where a song it does not understand is still safe. A 200 that became `INSERT` would
        // silently put an effect in a channel a hand-edit never asked for.
        assert_eq!(Routing::from_index(200), Routing::Send);
        // `Send` is index 0 because the file's `#[serde(default)]` is 0: a version-17 document has no routing field, and 0 has to be
        // the default the console has always had. Pinned in values, like the kind order is.
        assert_eq!(Routing::Send.index(), 0);
    }

    #[test]
    fn effect_kinds_map_to_midi_settings() {
        let delay = EffectSlot::new(EffectKind::MidiDelay);
        delay.set_on(true);
        assert_eq!(
            EffectKind::MidiDelay.midi_setting(&delay),
            Some(midi_fx::Setting::midi_delay(Division::Eighth, 0.5, 0.5))
        );
        delay.set_knob(0, 0.0);
        delay.set_knob(1, 0.75);
        delay.set_knob(2, 0.25);
        assert_eq!(
            EffectKind::MidiDelay.midi_setting(&delay),
            Some(midi_fx::Setting::midi_delay(
                Division::Sixteenth,
                0.75,
                0.25
            ))
        );
        delay.set_on(false);
        assert_eq!(
            EffectKind::MidiDelay.midi_setting(&delay),
            None,
            "an off slot is bypassed"
        );

        let chord = EffectSlot::new(EffectKind::Chord);
        chord.set_on(true);
        assert_eq!(
            EffectKind::Chord.midi_setting(&chord),
            Some(midi_fx::Setting::chord(
                ChordType::Major,
                ChordSpread::Close,
                0.0,
                false
            ))
        );
        chord.set_knob(0, 0.4);
        chord.set_knob(1, 1.0);
        chord.set_knob(2, 0.5);
        chord.set_switch(0, true);
        assert_eq!(
            EffectKind::Chord.midi_setting(&chord),
            Some(midi_fx::Setting::chord(
                ChordType::Minor,
                ChordSpread::Wide,
                50.0,
                true
            ))
        );

        let arp = EffectSlot::new(EffectKind::Arpeggiator);
        arp.set_on(true);
        assert_eq!(
            EffectKind::Arpeggiator.midi_setting(&arp),
            Some(midi_fx::Setting::arpeggiator(
                Division::Sixteenth,
                0.5,
                1,
                false,
                false
            ))
        );
        arp.set_knob(0, 1.0);
        arp.set_knob(1, 0.25);
        arp.set_knob(2, 1.0);
        arp.set_switch(0, true);
        arp.set_switch(1, true);
        assert_eq!(
            EffectKind::Arpeggiator.midi_setting(&arp),
            Some(midi_fx::Setting::arpeggiator(
                Division::Half,
                0.25,
                4,
                true,
                true
            ))
        );

        let reverb = EffectSlot::new(EffectKind::Reverb);
        reverb.set_on(true);
        assert_eq!(
            EffectKind::Reverb.midi_setting(&reverb),
            None,
            "audio kinds never enter the note path"
        );
    }

    #[test]
    fn midi_kinds_are_offered_on_pitched_tracks_only() {
        assert!(DeviceKind::Acid.accepts_midi_fx());
        assert!(DeviceKind::Sampler.accepts_midi_fx());
        assert!(DeviceKind::PolySampler.accepts_midi_fx());
        assert!(!DeviceKind::Drums.accepts_midi_fx());
        for kind in [
            EffectKind::MidiDelay,
            EffectKind::Chord,
            EffectKind::Arpeggiator,
        ] {
            assert!(kind.offered_for(false, DeviceKind::Acid), "{kind:?}");
            assert!(kind.offered_for(false, DeviceKind::Sampler), "{kind:?}");
            assert!(kind.offered_for(false, DeviceKind::PolySampler), "{kind:?}");
            assert!(!kind.offered_for(false, DeviceKind::Drums), "{kind:?}");
            assert!(!kind.offered_for(true, DeviceKind::Acid), "{kind:?}");
        }
        for kind in [
            EffectKind::Reverb,
            EffectKind::Delay,
            EffectKind::Chorus,
            EffectKind::Drive,
            EffectKind::Phaser,
            EffectKind::Crush,
            EffectKind::Compressor,
            EffectKind::Pump,
            EffectKind::Vocoder,
            EffectKind::Robot,
            EffectKind::Mutator,
        ] {
            for device in DeviceKind::ALL {
                assert!(kind.offered_for(false, device), "{kind:?} {device:?}");
                assert!(kind.offered_for(true, device), "{kind:?} {device:?}");
            }
        }
    }
    #[test]
    fn the_saved_effect_numbers_do_not_move() {
        use super::EffectKind as K;
        let expect = [
            (K::Reverb, 0usize),
            (K::Delay, 1),
            (K::Chorus, 2),
            (K::Drive, 3),
            (K::Phaser, 4),
            (K::Crush, 5),
            (K::Compressor, 6),
            (K::Pump, 7),
            (K::MidiDelay, 8),
            (K::Chord, 9),
            (K::Arpeggiator, 10),
            (K::Amp, 11),
            (K::Vocoder, 12),
            (K::Robot, 13),
            (K::Mutator, 14),
        ];
        for (kind, n) in expect {
            assert_eq!(kind.index(), n, "{kind:?} is saved as {n}");
        }
    }
}
