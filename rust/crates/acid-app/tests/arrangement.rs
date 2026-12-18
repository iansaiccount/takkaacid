use acid_app::arrangement::{
    Arrangement, ClipId, ClipRef, OwnedClip, Placement, TICKS_PER_BAR, TrackArrangement,
    cell_of_tick, tick_of_step, ticks_per_cell,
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
                automation: Vec::new(),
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
                        envelopes: Vec::new(),
                        pattern: Pattern::empty_in(Grid::Sixteenth),
                    },
                    OwnedClip {
                        id: ClipId(3),
                        envelopes: Vec::new(),
                        pattern: Pattern::empty_in(Grid::ThirtySecond),
                    },
                    OwnedClip {
                        id: ClipId(4),
                        envelopes: Vec::new(),
                        pattern: Pattern::empty_in(Grid::Sixteenth),
                    },
                ],
                automation: Vec::new(),
            },
            TrackArrangement {
                device: 2,
                placements: Vec::new(),
                clips: Vec::new(),
                automation: Vec::new(),
            },
        ],
        loop_in: 4,
        loop_out: 2,
        loop_on: true,
        rack_automation: Vec::new(),
    };
    a.sanitize(&[1, 2]);
    let once = a.clone();
    a.sanitize(&[1, 2]);
    assert_eq!(a, once, "sanitise must be idempotent");

    assert_eq!(
        a.tracks.len(),
        1,
        "missing and duplicate tracks are dropped"
    );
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
            envelopes: Vec::new(),
            pattern: Pattern::empty_in(Grid::ThirtySecond),
        }],
        automation: Vec::new(),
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

#[test]
fn compile_resolves_linked_owned_and_the_live_current_pattern() {
    use acid_app::arrangement::compile;
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    use std::sync::Arc;

    let mut rack = Rack::from_saved(&SavedState::default());
    let live = Pattern::empty_in(Grid::Sixteenth);
    let other = Pattern::empty_in(Grid::ThirtySecond);
    let owned = Pattern::empty_in(Grid::EighthTriplet);
    {
        let d = rack.device_mut();
        d.bank.replace(2, other);
        d.bank.select(0);
        d.state.set_pattern(Arc::new(live));
    }
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    a.track_mut_or_insert(1).placements.push(Placement {
        start_bar: 2,
        bars: 1,
        clip: ClipRef::Bank(id(0, 2)),
    });
    a.track_mut_or_insert(1).clips.push(OwnedClip {
        id: ClipId(5),
        envelopes: Vec::new(),
        pattern: owned,
    });
    a.track_mut_or_insert(1).placements.push(Placement {
        start_bar: 3,
        bars: 1,
        clip: ClipRef::Owned(ClipId(5)),
    });
    a.tidy();
    assert_eq!(a.end_bar(), 4);

    let compiled = compile(&a, &rack);
    let track = compiled.track(1).expect("track");
    assert_eq!(track.placements.len(), 3);
    assert_eq!(
        *track.placements[0].pattern, live,
        "the bank's current slot follows the live edited pattern"
    );
    assert_eq!(
        *track.placements[1].pattern, other,
        "other slots read the bank"
    );
    assert_eq!(
        *track.placements[2].pattern, owned,
        "owned clips read the pool"
    );
    assert_eq!(compiled.end_bar, 4);
    assert_eq!(
        compiled.placement_at(1, 3).unwrap().pattern.as_ref(),
        &owned
    );
    assert!(compiled.placement_at(1, 4).is_none());

    let edited = Pattern::empty_in(Grid::EighthTriplet);
    rack.device_mut().state.set_pattern(Arc::new(edited));
    let compiled = compile(&a, &rack);
    assert_eq!(
        *compiled.track(1).unwrap().placements[0].pattern,
        edited,
        "a live pattern edit is what the current slot compiles"
    );
}

#[test]
fn sync_republishes_on_arrangement_bank_and_live_pattern_changes() {
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    use acid_app::song::SongSync;
    use std::sync::Arc;

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut sync = SongSync::new();
    assert!(sync.sync(&rack), "first sync publishes");
    assert!(!sync.sync(&rack), "nothing moved");

    assert!(rack.arrangement_mut().place_bank(1, 0, id(0, 0)));
    sync.mark_dirty();
    assert!(sync.sync(&rack));
    assert!(!sync.sync(&rack));
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .track(1)
            .unwrap()
            .placements
            .iter()
            .any(|p| p.start_bar == 0)
    );

    let edited = Pattern::empty_in(Grid::ThirtySecond);
    rack.device_mut().state.set_pattern(Arc::new(edited));
    assert!(sync.sync(&rack), "a live pattern edit republishes");
    assert_eq!(
        *rack
            .song_runtime()
            .compiled_snapshot()
            .track(1)
            .unwrap()
            .placements[0]
            .pattern,
        edited
    );

    rack.bank_mut()
        .replace(0, Pattern::empty_in(Grid::EighthTriplet));
    sync.mark_dirty();
    assert!(sync.sync(&rack));
}

#[test]
fn arrangement_lives_on_the_rack_and_prunes_with_devices() {
    use acid_app::device::{DeviceKind, Rack};
    use acid_app::persist::SavedState;

    let mut rack = Rack::from_saved(&SavedState::default());
    assert!(rack.arrangement_mut().place_bank(1, 0, id(0, 0)));
    let added = rack.add(DeviceKind::Drums).expect("second device");
    let second = rack.devices()[added].number;
    assert!(rack.arrangement_mut().place_bank(second, 0, id(0, 0)));
    rack.remove(0).expect("remove first device");
    assert!(
        rack.arrangement().track(1).is_none(),
        "lane leaves with its device"
    );
    assert!(rack.arrangement().track(second).is_some());

    rack.replace_devices_from(&SavedState::default());
    assert!(
        rack.arrangement().track(second).is_none(),
        "a rack load prunes lanes for missing devices"
    );
}

#[test]
fn isolate_bar_splits_a_long_placement_and_is_idempotent() {
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    assert!(a.resize_placement(1, 0, 4));
    assert!(a.isolate_bar(1, 2));
    let placements = &a.track(1).unwrap().placements;
    let ranges: Vec<(u32, u32)> = placements.iter().map(|p| (p.start_bar, p.bars)).collect();
    assert_eq!(ranges, vec![(0, 2), (2, 1), (3, 1)]);
    assert!(placements.iter().all(|p| p.clip == ClipRef::Bank(id(0, 0))));
    let before = a.clone();
    assert!(a.isolate_bar(1, 2));
    assert_eq!(a, before, "isolating an already one-bar bar is a no-op");
    assert!(!a.isolate_bar(1, 9), "no covering placement");
}

#[test]
fn clear_bars_trims_placements_and_sanitize_drops_unreferenced_owned_clips() {
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    assert!(a.resize_placement(1, 0, 4));
    assert!(a.clear_bar(1, 2));
    let ranges: Vec<(u32, u32)> = a
        .track(1)
        .unwrap()
        .placements
        .iter()
        .map(|p| (p.start_bar, p.bars))
        .collect();
    assert_eq!(ranges, vec![(0, 2), (3, 1)]);
    assert!(a.clear_bar(1, 3));
    assert!(a.clear_bars(1, 0, 2));
    assert!(a.track(1).is_none(), "clearing all bars tidies the lane");

    let mut b = Arrangement::default();
    let clip = b.owned_bar(1, 1, Pattern::empty_in(Grid::Sixteenth));
    assert!(!b.track(1).unwrap().clips.is_empty());
    b.clear_bar(1, 1);
    b.sanitize(&[1]);
    assert!(
        b.track(1).is_none(),
        "cleared owned bar leaves no referenced clip"
    );
    assert!(b.owned_pattern(1, clip).is_none());
}

#[test]
fn owned_bar_reuses_a_unique_bar_and_copies_shared_or_linked_bars() {
    let seed = Pattern::empty_in(Grid::Sixteenth);
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    assert!(a.resize_placement(1, 0, 2));
    let first = a.owned_bar(1, 0, seed);
    assert_eq!(
        a.placement_at(1, 0).unwrap().1.clip,
        ClipRef::Owned(first),
        "linked bar becomes owned"
    );
    assert_eq!(
        a.placement_at(1, 1).unwrap().1.clip,
        ClipRef::Bank(id(0, 0)),
        "the untouched bar stays linked"
    );
    assert_eq!(
        a.owned_bar(1, 0, seed),
        first,
        "unique owned bar reuses its id"
    );

    // A repeated owned clip copies the edited bar uniquely.
    let mut b = Arrangement::default();
    let shared = b.owned_bar(1, 0, seed);
    assert!(b.resize_placement(1, 0, 3));
    let unique = b.owned_bar(1, 2, seed);
    assert_ne!(unique, shared);
    assert_eq!(b.placement_at(1, 0).unwrap().1.clip, ClipRef::Owned(shared));
    assert_eq!(b.placement_at(1, 2).unwrap().1.clip, ClipRef::Owned(unique));
}

#[test]
fn record_launch_replaces_only_its_bar_and_extends_contiguous_same_id() {
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    assert!(a.resize_placement(1, 0, 4));
    // A different switch at bar 1 replaces only bar 1.
    assert!(a.record_launch(1, 1, id(0, 1)));
    assert_eq!(
        a.placement_at(1, 0).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    assert_eq!(
        a.placement_at(1, 1).unwrap().1.clip,
        ClipRef::Bank(id(0, 1))
    );
    assert_eq!(
        a.placement_at(1, 2).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    assert_eq!(
        a.placement_at(1, 3).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    // Extending the same launch into the next bar takes that bar without touching bar 0.
    assert!(a.record_launch(1, 2, id(0, 1)));
    assert_eq!(a.placement_at(1, 1).unwrap().1.bars, 2);
    assert_eq!(
        a.placement_at(1, 2).unwrap().1.clip,
        ClipRef::Bank(id(0, 1))
    );
    assert_eq!(
        a.placement_at(1, 3).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    // And into an initially empty succession.
    let mut b = Arrangement::default();
    assert!(b.record_launch(1, 0, id(0, 0)));
    assert!(b.record_launch(1, 1, id(0, 0)));
    assert_eq!(b.placement_at(1, 0).unwrap().1.bars, 2);
}

#[test]
fn split_duplicate_and_make_unique_follow_their_bar_rules() {
    let seed = Pattern::empty_in(Grid::Sixteenth);
    let mut a = Arrangement::default();
    assert!(a.place_bank(1, 0, id(0, 0)));
    assert!(a.resize_placement(1, 0, 4));
    assert!(a.split_placement(1, 2));
    let ranges: Vec<(u32, u32)> = a
        .track(1)
        .unwrap()
        .placements
        .iter()
        .map(|p| (p.start_bar, p.bars))
        .collect();
    assert_eq!(ranges, vec![(0, 2), (2, 2)]);
    assert!(
        a.track(1)
            .unwrap()
            .placements
            .iter()
            .all(|p| p.clip == ClipRef::Bank(id(0, 0)))
    );
    assert!(!a.split_placement(1, 2), "a boundary bar cannot split");
    assert_eq!(a.clip_ref_at(1, 3), Some(ClipRef::Bank(id(0, 0))));
    assert_eq!(a.clip_ref_at(1, 9), None);

    // Duplicate lands after the placement and refuses an occupied slot.
    let mut b = Arrangement::default();
    assert!(b.place_bank(1, 0, id(0, 0)));
    assert_eq!(b.duplicate_placement(1, 0), Some(1));
    assert_eq!(
        b.placement_at(1, 1).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    assert_eq!(b.duplicate_placement(1, 1), Some(2));
    assert_eq!(
        b.duplicate_placement(1, 1),
        None,
        "the next slot is occupied"
    );
    assert_eq!(b.duplicate_placement(1, 9), None);
    // Make-unique isolates only the selected bar and copies shared owned repeats.
    let mut c = Arrangement::default();
    assert!(c.place_bank(1, 0, id(0, 0)));
    assert!(c.resize_placement(1, 0, 3));
    let unique = c.owned_bar(1, 1, seed);
    assert_eq!(
        c.placement_at(1, 0).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    assert_eq!(c.placement_at(1, 1).unwrap().1.clip, ClipRef::Owned(unique));
    assert_eq!(
        c.placement_at(1, 2).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    assert_eq!(c.owned_bar(1, 1, seed), unique, "already unique is a no-op");
    let _ = seed;
    assert!(!b.split_placement(1, 0), "missing lane refuses");
}

#[test]
fn pattern_at_reads_owned_and_bank_slots() {
    let seed = Pattern::empty_in(Grid::Sixteenth);
    let mut a = Arrangement::default();
    let clip = a.owned_bar(1, 2, seed);
    assert_eq!(a.clip_ref_at(1, 2), Some(ClipRef::Owned(clip)));
    assert_eq!(a.owned_pattern(1, clip), Some(&seed));
    assert_eq!(a.owned_pattern(1, ClipId(99)), None);
    assert!(a.place_bank(1, 4, id(0, 3)));
    assert_eq!(a.clip_ref_at(1, 4), Some(ClipRef::Bank(id(0, 3))));
    assert_eq!(a.owned_pattern(1, clip), Some(&seed));
}
