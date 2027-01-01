//! The song key catalogue: 24 Major/Minor keys, their save bytes and root-aware pitch sets.

use acid_app::song_key::{KeyMode, PitchSet, SongKey};
use acid_app::ui::scale::Scale;
use acid_core::pitch::Pitch;

const C_MAJ: SongKey = SongKey {
    root: Pitch::C,
    mode: KeyMode::Major,
};

const A_MIN: SongKey = SongKey {
    root: Pitch::A,
    mode: KeyMode::Minor,
};

#[test]
fn the_catalogue_has_twenty_four_keys_in_root_chromatic_order() {
    assert_eq!(SongKey::ALL.len(), 24);
    assert_eq!(
        KeyMode::ALL,
        [KeyMode::Major, KeyMode::Minor],
        "Major comes before Minor"
    );
    assert_eq!(KeyMode::Major.index(), 0);
    assert_eq!(KeyMode::Minor.index(), 1);
    assert_eq!(KeyMode::Major.label(), "MAJ");
    assert_eq!(KeyMode::Minor.label(), "MIN");
    assert_eq!(KeyMode::Major.scale(), Scale::Major);
    assert_eq!(KeyMode::Minor.scale(), Scale::Minor);
    let roots = [
        Pitch::C,
        Pitch::CSharp,
        Pitch::D,
        Pitch::DSharp,
        Pitch::E,
        Pitch::F,
        Pitch::FSharp,
        Pitch::G,
        Pitch::GSharp,
        Pitch::A,
        Pitch::ASharp,
        Pitch::B,
    ];
    for (root_index, root) in roots.iter().enumerate() {
        for (mode_index, mode) in KeyMode::ALL.iter().enumerate() {
            let index = root_index * 2 + mode_index;
            let key = SongKey::ALL[index];
            assert_eq!(key.root, *root, "index {index} root");
            assert_eq!(key.mode, *mode, "index {index} mode");
            assert_eq!(key.index(), index, "index() agrees with ALL");
            assert_eq!(SongKey::from_index(index), key);
        }
    }
    assert_eq!(SongKey::ALL[0], C_MAJ, "the catalogue opens on C Major");
    assert_eq!(
        SongKey::ALL[23],
        SongKey {
            root: Pitch::B,
            mode: KeyMode::Minor
        },
        "the catalogue ends on B Minor"
    );
}

#[test]
fn the_labels_and_root_names_are_ascii_and_distinct() {
    let mut names: Vec<&str> = Vec::new();
    for key in SongKey::ALL {
        let name = key.root_name();
        assert!(name.is_ascii() && !name.is_empty(), "{name:?}");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    assert_eq!(names.len(), 12, "twelve distinct root names");

    let mut labels: Vec<String> = SongKey::ALL.iter().map(|key| key.label()).collect();
    for label in &labels {
        assert!(label.is_ascii() && !label.is_empty(), "{label:?}");
    }
    assert_eq!(C_MAJ.label(), "C MAJ");
    assert_eq!(A_MIN.label(), "A MIN");
    assert_eq!(
        SongKey {
            root: Pitch::CSharp,
            mode: KeyMode::Minor
        }
        .label(),
        "C# MIN"
    );
    let count = labels.len();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), count, "two keys share a label");
}

/// The save-byte numbers are a format contract: `SavedState::song_key` stores them, and reordering `ALL` without a format
/// change must fail here rather than silently re-meaning every saved song.
#[test]
fn the_save_bytes_are_pinned() {
    assert_eq!(SongKey::to_byte(None), 0, "OFF is byte 0");
    assert_eq!(SongKey::from_byte(0), None, "byte 0 is OFF");
    assert_eq!(SongKey::from_picker_index(0), None, "picker 0 is OFF");

    let expected = [
        (C_MAJ, 1u8),
        (
            SongKey {
                root: Pitch::C,
                mode: KeyMode::Minor,
            },
            2,
        ),
        (
            SongKey {
                root: Pitch::CSharp,
                mode: KeyMode::Major,
            },
            3,
        ),
        (
            SongKey {
                root: Pitch::CSharp,
                mode: KeyMode::Minor,
            },
            4,
        ),
        (
            SongKey {
                root: Pitch::D,
                mode: KeyMode::Major,
            },
            5,
        ),
        (
            SongKey {
                root: Pitch::D,
                mode: KeyMode::Minor,
            },
            6,
        ),
        (
            SongKey {
                root: Pitch::DSharp,
                mode: KeyMode::Major,
            },
            7,
        ),
        (
            SongKey {
                root: Pitch::DSharp,
                mode: KeyMode::Minor,
            },
            8,
        ),
        (
            SongKey {
                root: Pitch::E,
                mode: KeyMode::Major,
            },
            9,
        ),
        (
            SongKey {
                root: Pitch::E,
                mode: KeyMode::Minor,
            },
            10,
        ),
        (
            SongKey {
                root: Pitch::F,
                mode: KeyMode::Major,
            },
            11,
        ),
        (
            SongKey {
                root: Pitch::F,
                mode: KeyMode::Minor,
            },
            12,
        ),
        (
            SongKey {
                root: Pitch::FSharp,
                mode: KeyMode::Major,
            },
            13,
        ),
        (
            SongKey {
                root: Pitch::FSharp,
                mode: KeyMode::Minor,
            },
            14,
        ),
        (
            SongKey {
                root: Pitch::G,
                mode: KeyMode::Major,
            },
            15,
        ),
        (
            SongKey {
                root: Pitch::G,
                mode: KeyMode::Minor,
            },
            16,
        ),
        (
            SongKey {
                root: Pitch::GSharp,
                mode: KeyMode::Major,
            },
            17,
        ),
        (
            SongKey {
                root: Pitch::GSharp,
                mode: KeyMode::Minor,
            },
            18,
        ),
        (
            SongKey {
                root: Pitch::A,
                mode: KeyMode::Major,
            },
            19,
        ),
        (A_MIN, 20),
        (
            SongKey {
                root: Pitch::ASharp,
                mode: KeyMode::Major,
            },
            21,
        ),
        (
            SongKey {
                root: Pitch::ASharp,
                mode: KeyMode::Minor,
            },
            22,
        ),
        (
            SongKey {
                root: Pitch::B,
                mode: KeyMode::Major,
            },
            23,
        ),
        (
            SongKey {
                root: Pitch::B,
                mode: KeyMode::Minor,
            },
            24,
        ),
    ];
    assert_eq!(expected.len(), SongKey::ALL.len());
    for (key, byte) in expected {
        assert_eq!(
            key.picker_index(),
            usize::from(byte),
            "{} moved",
            key.label()
        );
        assert_eq!(key.index(), usize::from(byte) - 1);
        assert_eq!(
            SongKey::to_byte(Some(key)),
            byte,
            "{} writes byte {byte}",
            key.label()
        );
        assert_eq!(SongKey::from_byte(byte), Some(key));
        assert_eq!(SongKey::from_picker_index(usize::from(byte)), Some(key));
    }
}

#[test]
fn a_byte_past_the_last_key_clamps_to_b_minor() {
    let last = SongKey::ALL[SongKey::ALL.len() - 1];
    for byte in 25u8..=255 {
        assert_eq!(SongKey::from_byte(byte), Some(last), "byte {byte} clamps");
    }
    for picker in 25usize..=300 {
        assert_eq!(
            SongKey::from_picker_index(picker),
            Some(last),
            "picker {picker} clamps"
        );
    }
    assert_eq!(SongKey::from_byte(24), Some(last));
    assert_eq!(SongKey::from_index(24), last, "from_index clamps too");
    assert_eq!(SongKey::from_index(usize::MAX), last);
}

#[test]
fn c_major_contains_its_scale_and_snaps_out_of_key_notes_down() {
    for midi in [60, 62, 64, 65, 67, 69, 71] {
        assert!(C_MAJ.contains(midi), "MIDI {midi} is in C Major");
        assert_eq!(C_MAJ.snap_midi(midi), midi, "an in-key note is unchanged");
    }
    for (midi, snapped) in [(61, 60), (63, 62), (66, 65), (68, 67), (70, 69)] {
        assert!(!C_MAJ.contains(midi), "MIDI {midi} is out of C Major");
        assert_eq!(C_MAJ.snap_midi(midi), snapped, "MIDI {midi} snaps");
    }
    // The octave boundary: B and C are both in the key, and C# above middle C snaps to C, never up to D.
    assert_eq!(C_MAJ.snap_midi(59), 59, "B3 is in key");
    assert_eq!(C_MAJ.snap_midi(60), 60, "C4 is in key");
    assert_eq!(C_MAJ.snap_midi(61), 60, "C#4 snaps to C4");
    assert_eq!(C_MAJ.snap_midi(72), 72, "C5 is in key");
    assert_eq!(C_MAJ.snap_midi(73), 72, "C#5 snaps to C5");
}

#[test]
fn a_minor_contains_the_natural_scale_and_snaps_out_of_key_notes_down() {
    for midi in [69, 71, 72, 74, 76, 77, 79] {
        assert!(A_MIN.contains(midi), "MIDI {midi} is in A Minor");
        assert_eq!(A_MIN.snap_midi(midi), midi);
    }
    for (midi, snapped) in [(70, 69), (73, 72), (75, 74), (78, 77), (80, 79)] {
        assert!(!A_MIN.contains(midi), "MIDI {midi} is out of A Minor");
        assert_eq!(A_MIN.snap_midi(midi), snapped, "MIDI {midi} snaps");
    }
    // The octave boundary: G#3 snaps to G3, and A3 stays A3.
    assert_eq!(A_MIN.snap_midi(68), 67);
    assert_eq!(A_MIN.snap_midi(69), 69);
}

#[test]
fn a_note_outside_the_midi_range_snaps_without_clamping_its_register() {
    assert_eq!(C_MAJ.snap_midi(-1), -1, "B-2 is in C Major");
    assert_eq!(C_MAJ.snap_midi(127), 127, "G9 is in C Major");
    assert_eq!(
        C_MAJ.snap_midi(-2),
        -3,
        "A#-2 snaps to A-2 below zero rather than being clamped"
    );
    assert_eq!(
        C_MAJ.snap_midi(133),
        132,
        "C#10 snaps to C10 above 127 rather than being clamped"
    );
}

#[test]
fn a_pitch_set_from_a_key_is_rooted_on_that_key() {
    let a_minor = PitchSet::of_key(A_MIN);
    assert_eq!(a_minor.root(), 9, "A is nine semitones above C");
    assert_eq!(a_minor.scale(), Scale::Minor);
    assert_eq!(a_minor.member_count(), 7);
    let members: Vec<u8> = (0..a_minor.member_count())
        .map(|index| a_minor.member(index))
        .collect();
    assert_eq!(
        members,
        vec![9, 11, 0, 2, 4, 5, 7],
        "A Minor's pitch classes are A, B, C, D, E, F, G"
    );
    assert!(a_minor.contains(69), "A4 is in A Minor");
    assert!(!a_minor.contains(70), "A#4 is not in A Minor");
    assert_eq!(a_minor.snap_midi(70), 69, "A#4 snaps down to A4");
}

#[test]
fn a_pitch_set_from_a_scale_stays_rooted_on_c() {
    let minor = PitchSet::of_scale(Scale::Minor);
    assert_eq!(minor.root(), 0);
    assert_eq!(minor.scale(), Scale::Minor);
    let members: Vec<u8> = (0..minor.member_count())
        .map(|index| minor.member(index))
        .collect();
    assert_eq!(members, vec![0, 2, 3, 5, 7, 8, 10]);
    assert_eq!(
        PitchSet::from(Scale::Minor),
        minor,
        "From<Scale> roots on C"
    );
    assert_eq!(
        PitchSet::of_scale(Scale::Chromatic).member_count(),
        12,
        "chromatic has all twelve pitch classes"
    );
}
