//! The top band's `KEY` picker: the song key its arrows set, the well it shows, and its place among the band's controls.
//!
//! The picker lives in the top band, is drawn by `tape::draw`, and is deliberately not a learn target: a learn session
//! ignores it so a click meant to teach a controller cannot change the song's key. The piano-roll in-key highlight tests
//! are appended at the end of this file.

use acid_app::device::DeviceKind;
use acid_app::song_key::SongKey;
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, roll_area, scale};
use acid_app::ui::{PanelState, learn, panel, roll, theme};
use eframe::egui::{Color32, Context, Event, FullOutput, Modifiers, Pos2, Rect};

mod common;
use common::*;
// The top band's own window: the deck and the picker are drawn at the design size.
use common::design_screen as screen;

/// One frame at this file's window.
fn run(ctx: &Context, panel: &mut PanelState, shared: &SharedState, events: Vec<Event>) {
    run_in(ctx, screen(), panel, shared, events);
}

/// A primary click at `at`, over three frames at this file's window.
fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

/// The picker's three cells: the down arrow, the well and the up arrow.
fn key_cells() -> [Rect; panel::KEY_STEPPER_CELLS] {
    panel::key_stepper_cells(layout(screen()).top)
}

/// The text a frame paints inside the key well, so a stray `OFF` elsewhere on the face cannot stand in for the well.
fn painted_in_well(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
    let well = panel::key_display_rect(layout(screen()).top);
    let out = run_frame(ctx, screen(), panel, shared, vec![]);
    painted_text_rects(&out)
        .into_iter()
        .filter(|(rect, _)| well.intersects(*rect))
        .map(|(_, text)| text)
        .collect()
}

/// The up arrow walks OFF, then the twenty-four keys in `SongKey::ALL` order; the down arrow walks back, and neither end
/// wraps.
#[test]
fn the_key_picker_steps_through_the_song_keys() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let [down, _well, up] = key_cells();

    run(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.song_key(), None, "a fresh song is key OFF");
    assert!(!panel.dirty);

    click(&ctx, &mut panel, &shared, up.center());
    assert_eq!(
        shared.song_key(),
        Some(SongKey::ALL[0]),
        "one press of up leaves OFF for C MAJ"
    );
    assert!(panel.dirty, "choosing a key is an unsaved edit");
    assert_eq!(
        panel.transport_request, None,
        "the key picker is not a transport key"
    );

    for (index, expected) in SongKey::ALL.iter().enumerate().skip(1) {
        click(&ctx, &mut panel, &shared, up.center());
        assert_eq!(
            shared.song_key(),
            Some(*expected),
            "up step {} lands on {}",
            index + 1,
            expected.label()
        );
    }
    // B MIN is the last key: one more press must not leave it.
    click(&ctx, &mut panel, &shared, up.center());
    assert_eq!(
        shared.song_key(),
        Some(SongKey::ALL[SongKey::ALL.len() - 1]),
        "up from B MIN stays B MIN"
    );

    // And back down: B MIN down to B MAJ, on down to C MAJ, then one more step to OFF, then down from OFF stays OFF.
    for expected in SongKey::ALL[..SongKey::ALL.len() - 1].iter().rev() {
        click(&ctx, &mut panel, &shared, down.center());
        assert_eq!(
            shared.song_key(),
            Some(*expected),
            "down lands on {}",
            expected.label()
        );
    }
    click(&ctx, &mut panel, &shared, down.center());
    assert_eq!(shared.song_key(), None, "down from C MAJ is OFF");
    click(&ctx, &mut panel, &shared, down.center());
    assert_eq!(shared.song_key(), None, "down from OFF stays OFF");
}

/// The well shows `OFF` until a key is chosen and then the key's `ROOT MODE` label, with the `KEY` caption beside it.
#[test]
fn the_key_well_paints_the_off_value_then_the_chosen_key() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let [_down, _well, up] = key_cells();

    let off = painted_in_well(&ctx, &mut panel, &shared);
    assert!(
        off.iter().any(|text| text == "OFF"),
        "the well shows OFF while no key is chosen: {off:?}"
    );
    assert!(
        off.iter().any(|text| text == "KEY"),
        "the well carries the KEY caption: {off:?}"
    );

    click(&ctx, &mut panel, &shared, up.center());
    let chosen = painted_in_well(&ctx, &mut panel, &shared);
    assert!(
        chosen.iter().any(|text| text == "C MAJ"),
        "the well shows the chosen key as ROOT MODE: {chosen:?}"
    );
    assert!(
        !chosen.iter().any(|text| text == "OFF"),
        "OFF is gone once a key is chosen: {chosen:?}"
    );
    assert!(
        chosen.iter().any(|text| text == "KEY"),
        "the KEY caption stays: {chosen:?}"
    );
}

/// The well and both arrows carry the same hover tip, the catalogue's `SONG KEY` words, on the real frame.
#[test]
fn the_key_picker_shows_the_song_key_tip_on_hover() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let [down, well, up] = key_cells();

    for at in [well.center(), up.center(), down.center()] {
        let mut panel = PanelState::default();
        let said = hover(&ctx, &mut panel, &shared, screen(), at);
        assert!(
            said.iter().any(|line| line.contains("SONG KEY")),
            "the picker at {at:?} shows its tip: {said:?}"
        );
    }
}

/// The picker is a hover tip and a click, never a learn target: a learn in its choosing step ignores the click, picking
/// nothing and leaving the key where it was.
#[test]
fn the_key_picker_is_not_a_learn_target() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        learn: learn::Step::Choosing,
        ..PanelState::default()
    };
    let bindings_before = panel.performance.layers().binding_count();
    let [down, well, up] = key_cells();

    for at in [up.center(), down.center(), well.center()] {
        click(&ctx, &mut panel, &shared, at);
        assert_eq!(
            shared.song_key(),
            None,
            "a learn session must not change the song key at {at:?}"
        );
        assert_eq!(
            panel.learn,
            learn::Step::Choosing,
            "nothing on the picker is picked at {at:?}"
        );
    }
    assert_eq!(
        panel.performance.layers().binding_count(),
        bindings_before,
        "a learn session adds no binding from the picker"
    );
    assert_eq!(panel.transport_request, None);
}

/// The colour of each roll row's gutter label, keyed by the row's MIDI note, and the rows that painted a key marker.
fn roll_gutter(
    frame: &FullOutput,
    r: &roll::RollLayout,
    low: i32,
    columns: usize,
) -> (Vec<(i32, Color32)>, Vec<usize>) {
    let mut inks: Vec<Option<(i32, Color32)>> = vec![None; r.rows];
    for (rect, _text, ink) in painted_text_inks(frame) {
        let at = rect.center();
        if at.x < r.gutter.left() || at.x > r.gutter.right() {
            continue;
        }
        if at.y < r.gutter.top() || at.y > r.gutter.bottom() {
            continue;
        }
        let row = (0..r.rows).find(|row| {
            roll::cell_rect(r, 0, columns, *row)
                .y_range()
                .contains(at.y)
        });
        if let Some(row) = row {
            inks[row] = Some((low + row as i32, ink));
        }
    }
    let labels = inks
        .into_iter()
        .map(|ink| ink.expect("every visible roll row paints a gutter label"))
        .collect();
    let accent = theme::BLACK.led_accent;
    let markers: Vec<usize> = painted_rects(frame)
        .into_iter()
        .filter(|(rect, fill)| {
            *fill == accent
                && rect.min.x >= r.gutter.left()
                && rect.max.x <= r.gutter.right()
                && rect.min.y >= r.gutter.top()
                && rect.max.y <= r.gutter.bottom()
        })
        .filter_map(|(rect, _)| {
            (0..r.rows).find(|row| {
                roll::cell_rect(r, 0, columns, *row)
                    .y_range()
                    .contains(rect.center().y)
            })
        })
        .collect();
    (labels, markers)
}

/// A full-keyboard roll opened on the polysampler at the design size, as framed for its rows.
fn open_poly_roll(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
) -> (roll::RollLayout, usize) {
    let _ = run_frame(ctx, screen(), panel, shared, vec![]);
    panel.roll = true;
    let _ = run_frame(ctx, screen(), panel, shared, vec![]);
    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len().max(1);
    (roll::layout(roll_area(&l), columns, s), columns)
}

/// The in-key rows of a `ROOT MODE` key light their gutter label and carry a marker; out-of-key rows keep the plain
/// ink. With the key `OFF`, nothing is marked.
#[test]
fn the_roll_marks_in_key_rows_only_when_a_song_key_is_set() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let (r, columns) = open_poly_roll(&ctx, &mut panel, &shared);
    let accent = theme::BLACK.led_accent;
    let dim = theme::BLACK.silkscreen_dim;
    let is_black = roll::is_black_key;

    // KEY OFF: every label keeps its plain ink and no marker is painted.
    let off = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let (labels, markers) = roll_gutter(&off, &r, panel.roll_low, columns);
    assert_eq!(labels.len(), roll::VISIBLE_ROWS, "all 24 rows have a label");
    assert!(
        labels.iter().all(|(_, colour)| *colour != accent),
        "no row is highlighted with the key OFF: {labels:?}"
    );
    assert!(
        markers.is_empty(),
        "no key marker is painted with the key OFF"
    );

    // C MAJ: C D E F G A B light; C# D# F# G# A# keep the black-key dim ink.
    shared.set_song_key(Some(SongKey::ALL[0]));
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let (labels, markers) = roll_gutter(&frame, &r, panel.roll_low, columns);
    let c_major = [0, 2, 4, 5, 7, 9, 11];
    for (midi, colour) in &labels {
        let expected = if c_major.contains(&midi.rem_euclid(12)) {
            accent
        } else {
            assert!(is_black(*midi), "out-of-key C MAJ notes are the black keys");
            dim
        };
        assert_eq!(
            *colour,
            expected,
            "row MIDI {midi} has the C MAJ colour (black={})",
            is_black(*midi)
        );
    }
    let expected_marked: Vec<usize> = (0..r.rows)
        .filter(|row| c_major.contains(&(panel.roll_low + *row as i32).rem_euclid(12)))
        .collect();
    assert_eq!(
        markers, expected_marked,
        "C MAJ paints a marker on each in-key row and no other"
    );
    // A MIN: A B C D E F G light; the five sharps keep the dim ink.
    let a_min = SongKey::ALL
        .iter()
        .copied()
        .find(|key| key.label() == "A MIN")
        .expect("A MIN is in the key catalogue");
    shared.set_song_key(Some(a_min));
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let (labels, markers) = roll_gutter(&frame, &r, panel.roll_low, columns);
    let a_minor = [9, 11, 0, 2, 4, 5, 7];
    for (midi, colour) in &labels {
        let expected = if a_minor.contains(&midi.rem_euclid(12)) {
            accent
        } else {
            assert!(is_black(*midi), "out-of-key A MIN notes are the black keys");
            dim
        };
        assert_eq!(*colour, expected, "row MIDI {midi} has the A MIN colour");
    }
    let expected_marked: Vec<usize> = (0..r.rows)
        .filter(|row| a_minor.contains(&(panel.roll_low + *row as i32).rem_euclid(12)))
        .collect();
    assert_eq!(
        markers, expected_marked,
        "A MIN paints a marker on each in-key row and no other"
    );

    // Turning the key OFF returns the frame to unmarked.
    shared.set_song_key(None);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let (labels, markers) = roll_gutter(&frame, &r, panel.roll_low, columns);
    assert!(
        labels.iter().all(|(_, colour)| *colour != accent),
        "no row stays highlighted after the key returns to OFF: {labels:?}"
    );
    assert!(markers.is_empty(), "the key markers are gone after OFF");
}

/// G MAJ has one black key in it — F# — and it lights like any in-key row; the other four black keys stay dim.
#[test]
fn the_roll_marks_an_in_key_black_key_and_keeps_out_of_key_black_keys_dim() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    let (r, columns) = open_poly_roll(&ctx, &mut panel, &shared);
    let accent = theme::BLACK.led_accent;
    let dim = theme::BLACK.silkscreen_dim;
    let plain = theme::BLACK.silkscreen;
    let g_maj = SongKey::ALL
        .iter()
        .copied()
        .find(|key| key.label() == "G MAJ")
        .expect("G MAJ is in the key catalogue");

    shared.set_song_key(Some(g_maj));
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let (labels, markers) = roll_gutter(&frame, &r, panel.roll_low, columns);
    let g_major = [7, 9, 11, 0, 2, 4, 6];
    let mut saw_in_key_black = false;
    let mut saw_out_of_key_white = false;
    for (midi, colour) in &labels {
        let pitch_class = midi.rem_euclid(12);
        let expected = if g_major.contains(&pitch_class) {
            accent
        } else if roll::is_black_key(*midi) {
            dim
        } else {
            // G MAJ's out-of-key white key is F natural: it keeps the plain ink, not the black-key dim ink.
            plain
        };
        assert_eq!(*colour, expected, "row MIDI {midi} has the G MAJ colour");
        if pitch_class == 6 {
            saw_in_key_black = true;
            assert_eq!(
                *colour, accent,
                "F# is in G MAJ and lights with the accent ink"
            );
        }
        if pitch_class == 5 {
            saw_out_of_key_white = true;
            assert_eq!(
                *colour, plain,
                "F natural is out of G MAJ but stays a plain white key"
            );
        }
    }
    assert!(saw_in_key_black, "the visible rows include F#");
    assert!(saw_out_of_key_white, "the visible rows include F");
    let expected_marked: Vec<usize> = (0..r.rows)
        .filter(|row| g_major.contains(&(panel.roll_low + *row as i32).rem_euclid(12)))
        .collect();
    assert_eq!(
        markers, expected_marked,
        "G MAJ paints a marker on each in-key row, including the black key F#"
    );
}

/// A CHOPPER's roll shows slice rows, not piano keys, so a song key leaves every slice row unmarked.
#[test]
fn the_chopper_roll_marks_no_slice_rows_under_a_song_key() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Chopper);
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    shared.set_song_key(Some(SongKey::ALL[0]));
    panel.roll = true;
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);

    let l = layout(screen());
    let s = scale(screen());
    let columns = panel.pattern.len().max(1);
    let range = roll::range(DeviceKind::Chopper, panel.pattern.grid, panel.roll_low);
    let r = roll::layout_rows(roll_area(&l), columns, range.rows, s);
    let (labels, markers) = roll_gutter(&frame, &r, range.low, columns);
    let accent = theme::BLACK.led_accent;
    assert_eq!(labels.len(), r.rows, "every slice row has a label");
    assert!(
        labels.iter().all(|(_, colour)| *colour != accent),
        "no slice row is highlighted: {labels:?}"
    );
    assert!(markers.is_empty(), "no slice row carries a key marker");
}
