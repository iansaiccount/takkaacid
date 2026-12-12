//! The effects a slot can be.
//!
//! One list holds every kind and the words it puts on the face: its heading, its three knob captions, its two spare keys, where
//! a fresh slot starts, and the one sentence a tooltip adds under its section's. The band reads its captions from here, the
//! picker reads its rows from here, the save file writes the kind as [`EffectKind::index`], and a kind that is not in this list
//! cannot be picked, drawn, saved or loaded.
//!
//! **The order is a save-file fact.** A slot's kind is stored as its position in [`EffectKind::ALL`], so the first two are
//! `Reverb` and `Delay` forever: every song written before the picker opened on a room above an echo, and a new kind is
//! appended after them.

use acid_core::delay::{Division, position_of};

/// One switch under a column's heading: the word it shows lit, and the word it shows dark.
///
/// Two words rather than one and a `bool`, because the console already had a key whose caption changes with its state — the
/// delay's `FREE`/`SYNC` — and the face should not learn a second way to say the same thing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct KindSwitch {
    pub on: &'static str,
    pub off: &'static str,
}

/// What an effect slot can be.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Reverb,
    Delay,
    /// The four characters the picker was built for; `CHORUS` is the first of them.
    Chorus,
    Drive,
    Phaser,
    Crush,
    /// The console's level: a compressor with an optional key, so one track can duck another. Appended at 6.
    Compressor,
}

impl EffectKind {
    /// Every kind, in the order the picker offers them — which is also the order the file records.
    pub const ALL: [EffectKind; 7] = [
        EffectKind::Reverb,
        EffectKind::Delay,
        EffectKind::Chorus,
        EffectKind::Drive,
        EffectKind::Phaser,
        EffectKind::Crush,
        EffectKind::Compressor,
    ];

    /// What a fresh slot holds, by slot index: slot 1 a room, slot 2 an echo — the console every song was written on.
    ///
    /// The one place this fact is stated. `state`, `device` and `persist` all read it, and so does the repair a corrupt kind goes
    /// through, so a third slot or a changed default moves in one place rather than six that can drift apart.
    pub const DEFAULT_SLOTS: [EffectKind; 2] = [EffectKind::Reverb, EffectKind::Delay];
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

    /// The word in the column's heading, after `TRACK` or `GLOBAL`, and in the picker's rows.
    pub fn label(self) -> &'static str {
        match self {
            EffectKind::Reverb => "REVERB",
            EffectKind::Delay => "DELAY",
            EffectKind::Chorus => "CHORUS",
            EffectKind::Drive => "DRIVE",
            EffectKind::Phaser => "PHASER",
            EffectKind::Crush => "CRUSH",
            EffectKind::Compressor => "COMPRESSOR",
        }
    }

    /// The three knob captions, left to right. A slot has room for three, whatever its kind.
    pub fn knobs(self) -> [&'static str; 3] {
        match self {
            EffectKind::Reverb => ["SIZE", "DAMP", "PRE-DLY"],
            EffectKind::Delay => ["TIME", "FDBK", "TONE"],
            // `TONE` is the delay's word too, on purpose: it is the same one-pole in a different wet path, and a player who
            // has met it once should meet it again by the same name.
            EffectKind::Chorus => ["RATE", "DEPTH", "TONE"],
            EffectKind::Drive => ["DRIVE", "TONE", "BIAS"],
            EffectKind::Phaser => ["RATE", "DEPTH", "FDBK"],
            EffectKind::Crush => ["BITS", "RATE", "TONE"],
            EffectKind::Compressor => ["THRESH", "RATIO", "RELEASE"],
        }
    }

    /// The two spare keys under the heading, and the words each shows. `None` where the kind has no second key, so a column
    /// whose kind has none draws nothing there rather than a key that does nothing.
    pub fn switches(self) -> [Option<KindSwitch>; 2] {
        match self {
            EffectKind::Reverb => [None, None],
            EffectKind::Delay => [
                Some(KindSwitch {
                    on: "FREE",
                    off: "SYNC",
                }),
                Some(KindSwitch {
                    on: "PING",
                    off: "PING",
                }),
            ],
            // A chorus has no mode and no routing key: three knobs and an `ON` is the whole of it, so the two spare rects under
            // the heading are left unpainted and unhit-tested rather than given keys that do nothing.
            EffectKind::Chorus => [None, None],
            EffectKind::Drive => [None, None],
            EffectKind::Phaser => [None, None],
            EffectKind::Crush => [None, None],
            // The compressor's two spare rects: `FAST`/`SLOW` is a state, and the `SC` key is a door — its light is the slot's own
            // byte, so no `KindSwitch` describes it.
            EffectKind::Compressor => [
                Some(KindSwitch {
                    on: "FAST",
                    off: "SLOW",
                }),
                None,
            ],
        }
    }

    /// Where a fresh slot of this kind starts, as the three knob positions.
    ///
    /// These are the launch positions, so they are also the file's defaults: `the_files_defaults_are_the_launch_position` pins
    /// them together, and a fresh console sounds exactly as it did before there were slots.
    pub fn launch(self) -> [f32; 3] {
        match self {
            EffectKind::Reverb => [0.5, 0.5, 0.0],
            EffectKind::Delay => [position_of(Division::Quarter, &Division::ALL), 0.4, 0.6],
            // A slow drift at half depth, bright: a fresh pick is heard as movement and not as a wobble, which is the difference
            // between "something happened" and "something is wrong".
            EffectKind::Chorus => [0.35, 0.5, 0.7],
            // A third of the way into the clip with a little bias: dirt you can hear, not a wall, and the evens already there.
            EffectKind::Drive => [0.35, 0.7, 0.15],
            // A slow sweep at half depth with a little resonance: the swoosh is audible on the first pick, the whistle is the
            // player's to find.
            EffectKind::Phaser => [0.3, 0.5, 0.35],
            // Nine-ish bits and a ten-sample hold, tone fairly open: a fresh `CRUSH` has to be *unmistakably* a crusher. The first
            // choice — twelve bits and no hold — was so nearly transparent that a player at maximum send heard the dry and nothing
            // else, which reads as a broken effect rather than a subtle one.
            EffectKind::Crush => [0.45, 0.15, 0.75],
            // Threshold a little over half (about −26 dBFS), about 4.5:1, a medium release: the first pick compresses, and is heard to.
            EffectKind::Compressor => [0.55, 0.5, 0.45],
        }
    }

    /// One sentence for the tooltip's computed line: what this kind is, and what its three knobs do.
    pub fn says(self) -> &'static str {
        match self {
            EffectKind::Reverb => {
                "A room: SIZE for how long it rings, DAMP for how dark, PRE-DELAY to set the tail back from the note."
            }
            EffectKind::Delay => {
                "An echo: TIME for how far apart the repeats are, FDBK for how many, TONE for how dark each pass returns."
            }
            EffectKind::Chorus => {
                "A shimmer: RATE for how fast it drifts, DEPTH for how far, TONE to take the fizz off what comes back."
            }
            EffectKind::Drive => {
                "A wave-shaper: DRIVE for how hard it clips, TONE for how dark after the clip, BIAS to tip it and bring the even harmonics."
            }
            EffectKind::Phaser => {
                "A sweep: RATE for how fast the notches travel, DEPTH for how far, FDBK to sharpen them into a whistle."
            }
            EffectKind::Crush => {
                "A defect by design: BITS for how few levels a sample may land on, RATE for how long each is held, TONE for the hiss."
            }
            EffectKind::Compressor => {
                "A compressor: THRESH for where it starts, RATIO for how hard, RELEASE for how fast it lets go; SLOW/FAST is its attack and SC keys it to another track."
            }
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

    #[test]
    fn the_finished_catalogue_is_pinned_in_order() {
        // The kind is written to the file as its index, so this order is a contract with every song written from here: REVERB is
        // 0 and DELAY is 1, and every kind added after them is appended. This is the one place the whole order is stated, in
        // values rather than in a comment — a reorder is a save-file break, and a seventh kind has to edit this line.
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
            ]
        );
        assert_eq!(EffectKind::Reverb.knobs(), ["SIZE", "DAMP", "PRE-DLY"]);
        assert_eq!(EffectKind::Delay.knobs(), ["TIME", "FDBK", "TONE"]);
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
        // The compressor's own five controls: three knobs, and one switch — the sidechain's key is a door, not a state, because the
        // source lives in the slot's byte and a second flag would be a second answer.
        assert_eq!(EffectKind::Compressor.index(), 6);
        assert_eq!(
            EffectKind::Compressor.knobs(),
            ["THRESH", "RATIO", "RELEASE"]
        );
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
        // A hand-edited file may hold any byte: a kind past the end is the last kind, never a panic on the audio path.
        assert_eq!(
            EffectKind::from_index(200),
            *EffectKind::ALL.last().unwrap()
        );
    }

    #[test]
    fn every_kind_says_what_its_knobs_do_and_its_own_captions_are_distinct() {
        // **Captions are shared across kinds on purpose.** `TONE` is the delay's third knob and the chorus's, and the design's
        // table gives it to four of the six: it is the same one-pole in a different wet path, and a player who has met the word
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
            for label in kind.knobs() {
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
}
