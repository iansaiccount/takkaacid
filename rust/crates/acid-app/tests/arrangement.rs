use acid_app::arrangement::{
    cell_of_tick, tick_of_step, ticks_per_cell, Arrangement, ClipId, ClipRef, OwnedClip, Placement,
    TrackArrangement, TICKS_PER_BAR,
};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, PatternId};

fn id(bank: u8, number: u8) -> PatternId {
    PatternId { bank, number }
}


#[test]
fn ticks_divide_every_grid_exactly() {
    assert_eq!(TICKS_PER_BAR, 96);
    assert_eq!(ticks_per_cell(Grid::Sixteenth), 6);
    assert_eq!(ticks_per_cell(Grid::ThirtySecond), 3);
    assert_eq!(ticks_per_cell(Grid::EighthTriplet), 8);
    for grid in Grid::ALL {
        for step in 0..grid.steps_per_bar() {
            let tick = tick_of_step(step, grid);
            assert_eq!(cell_of_tick(tick, grid), step, "{grid:?} step {step}");
        }
    }
    assert_eq!(cell_of_tick(0, Grid::Sixteenth), 0);
    assert_eq!(cell_of_tick(95, Grid::Sixteenth), 0, "wraps at the bar end");
    assert_eq!(cell_of_tick(3, Grid::Sixteenth), 1, "nearest cell");
    assert_eq!(cell_of_tick(TICKS_PER_BAR + 12, Grid::Sixteenth), 2);
}

#[test]
fn sanitize_is_idempotent_and_repairs_a_hand_edited_document() {
    let mut a = Arrangement {
        tracks: vec![
            TrackArrangement {
                device: 9,
                placements: vec![Placement {
                    start_bar: 0,
                    bars: 1,
                    clip: ClipRef::Bank(id(0, 1)),
                }],
                clips: Vec::new(),
            },
            TrackArrangement {
                device: 2,
                placements: vec![
                    Placement {
                        start_bar: 0,
                        bars: 4,
                        clip: ClipRef::Bank(id(0, 0)),
                    },
                    Placement {
                        start_bar: 2,
                        bars: 2,
                        clip: ClipRef::Bank(id(0, 1)),
                    },
                    Placement {
                        start_bar: 5,
                        bars: 1,
                        clip: ClipRef::Owned(ClipId(3)),
                    },
                    Placement {
                        start_bar: 6,
                        bars: 0,
                        clip: ClipRef::Bank(id(0, 2)),
                    },
                ],
                clips: vec![
                    OwnedClip {
                        id: ClipId(3),
                        pattern: Pattern::empty_in(Grid::Sixteenth),
                    },
                    OwnedClip {
                        id: ClipId(3),
                        pattern: Pattern::empty_in(Grid::ThirtySecond),
                    },
                    OwnedClip {
                        id: ClipId(4),
                        pattern: Pattern::empty_in(Grid::Sixteenth),
                    },
                ],
            },
            TrackArrangement {
                device: 2,
                placements: Vec::new(),
                clips: Vec::new(),
            },
        ],
        loop_in: 4,
        loop_out: 2,
        loop_on: true,
    };
    a.sanitize(&[1, 2]);
    let once = a.clone();
    a.sanitize(&[1, 2]);
    assert_eq!(a, once, "sanitise must be idempotent");

    assert_eq!(a.tracks.len(), 1, "missing and duplicate tracks are dropped");
    assert_eq!(a.tracks[0].device, 2);
    let placements = &a.tracks[0].placements;
    assert_eq!(placements.len(), 3);
    assert_eq!(
        (placements[0].start_bar, placements[0].bars),
        (0, 4),
        "the earlier placement keeps its range"
    );
    assert_eq!(
        (placements[1].start_bar, placements[1].bars),
        (5, 1),
        "bar 5 owned clip survives"
    );
    assert_eq!(
        (placements[2].start_bar, placements[2].bars),
        (6, 1),
        "zero bars clamp to one"
    );
    assert_eq!(
        a.tracks[0].clips.len(),
        1,
        "unreferenced and duplicate clips drop"
    );
    assert_eq!(a.tracks[0].clips[0].id, ClipId(3));
    assert_eq!(a.tracks[0].clips[0].pattern.grid, Grid::Sixteenth);
    assert!(a.loop_out > a.loop_in, "loop range repaired");
    assert_eq!(a.end_bar(), 7);
}

#[test]
fn arrangement_json_round_trips_and_clipref_wire_shape_is_pinned() {
    let mut a = Arrangement::default();
    a.tracks.push(TrackArrangement {
        device: 3,
        placements: vec![
            Placement {
                start_bar: 0,
                bars: 2,
                clip: ClipRef::Bank(id(1, 2)),
            },
            Placement {
                start_bar: 2,
                bars: 1,
                clip: ClipRef::Owned(ClipId(7)),
            },
        ],
        clips: vec![OwnedClip {
            id: ClipId(7),
            pattern: Pattern::empty_in(Grid::ThirtySecond),
        }],
    });
    a.loop_in = 1;
    a.loop_out = 3;
    a.loop_on = true;
    let json = serde_json::to_value(&a).unwrap();
    assert_eq!(
        json["tracks"][0]["placements"][0]["clip"],
        serde_json::json!({"kind":"bank","bank":1,"number":2})
    );
    assert_eq!(
        json["tracks"][0]["placements"][1]["clip"],
        serde_json::json!({"kind":"owned","id":7})
    );
    let back: Arrangement = serde_json::from_value(json).unwrap();
    assert_eq!(back, a);
    let empty: Arrangement = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Arrangement::default());
    assert_eq!(
        serde_json::to_string(&ClipId(0)).unwrap(),
        "0",
        "ClipId is transparent"
    );
}

#[test]
fn basic_clip_ops_refuse_overlap_and_trim_at_neighbours() {
    let mut a = Arrangement::default();
    assert!(a.place_bank(2, 0, id(0, 1)));
    assert!(!a.place_bank(2, 0, id(0, 2)), "occupied bar is refused");
    assert_eq!(a.end_bar(), 1);

    // A second placement at bar 3, then a move onto it is refused.
    assert!(a.place_bank(2, 3, id(0, 2)));
    let track = |a: &Arrangement| a.track(2).unwrap().placements.clone();
    assert_eq!(track(&a).len(), 2);
    assert!(!a.move_placement(2, 0, 3), "move onto occupied bar refused");
    assert!(a.move_placement(2, 0, 1));
    assert_eq!(track(&a)[0].start_bar, 1);

    // Resize clamps at the next placement (bar 3) and bars never fall below one.
    let index = a
        .placement_at(2, 1)
        .map(|(i, _)| i)
        .expect("placement at bar 1");
    assert!(a.resize_placement(2, index, 10));
    let p = &a.track(2).unwrap().placements[0];
    assert_eq!((p.start_bar, p.bars), (1, 2), "clamped to bar 3");
    assert!(a.resize_placement(2, index, 0));
    assert_eq!(a.track(2).unwrap().placements[0].bars, 1);
    assert!(a.remove_placement(2, index));
    assert_eq!(a.track(2).unwrap().placements.len(), 1);
    assert_eq!(a.track(2).unwrap().placements[0].start_bar, 3);
    assert!(!a.remove_placement(2, 9));
    assert!(a.take_device(2));
    assert!(a.track(2).is_none(), "empty lane is tidied away");
    assert!(!a.take_device(2));
}

#[test]
fn default_arrangement_is_empty_and_unlooped() {
    let a = Arrangement::default();
    assert!(a.tracks.is_empty());
    assert_eq!(a.end_bar(), 0);
    assert_eq!((a.loop_in, a.loop_out, a.loop_on), (0, 1, false));
    assert!(a.placement_at(1, 0).is_none());
    let _ = PatternBank::new_empty();
}
