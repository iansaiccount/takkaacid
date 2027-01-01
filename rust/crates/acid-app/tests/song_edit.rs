#![allow(clippy::field_reassign_with_default)]
//! Timeline clip edit history and bar-editor sessions.

use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipRef, Placement};
use acid_app::device::{DeviceKind, Rack};
use acid_app::persist::SavedState;
use acid_app::song::SongSync;
use acid_app::song_edit::{EditSource, SongEdit};
use acid_app::ui::PanelState;
use acid_app::ui::timeline;
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, Pattern, PatternId, Step};
use acid_core::pitch::Pitch;

fn id(bank: u8, number: u8) -> PatternId {
    PatternId { bank, number }
}

fn rack() -> Rack {
    Rack::from_saved(&SavedState::default())
}

fn with_note(step: usize, pitch: Pitch) -> Pattern {
    let mut p = Pattern::empty_in(Grid::Sixteenth);
    p.steps[step] = Step::note(pitch, 0);
    p
}

fn place(rack: &mut Rack, device: usize, bar: u32, clip: ClipRef) {
    rack.arrangement_mut()
        .track_mut_or_insert(device)
        .placements
        .push(Placement {
            start_bar: bar,
            bars: 1,
            clip,
        });
    rack.arrangement_mut().tidy();
}

#[test]
fn clip_ops_push_undo_and_undo_restores_exactly() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();

    // Place
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Place { device: 1, bar: 0 }
    ));
    assert_eq!(edit.undo_depth(), 1);
    assert!(rack.arrangement().placement_at(1, 0).is_some());
    assert!(edit.undo(&mut rack, &mut panel));
    assert!(rack.arrangement().track(1).is_none());

    // Resize + Move
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, id(0, 0));
    *rack.arrangement_mut() = arrangement;
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Resize {
            device: 1,
            index: 0,
            bars: 3
        }
    ));
    assert_eq!(rack.arrangement().placement_at(1, 0).unwrap().1.bars, 3);
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Move {
            device: 1,
            index: 0,
            to_bar: 4
        }
    ));
    assert!(rack.arrangement().placement_at(1, 4).is_some());
    assert!(edit.undo(&mut rack, &mut panel));
    assert!(rack.arrangement().placement_at(1, 0).is_some(), "undo move");
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.arrangement().placement_at(1, 0).unwrap().1.bars, 1);

    // Split + Duplicate + Delete + MakeUnique + Capture
    let mut arrangement = Arrangement::default();
    arrangement.owned_bar(1, 0, with_note(1, Pitch::C));
    arrangement.resize_placement(1, 0, 4);
    *rack.arrangement_mut() = arrangement;
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Split { device: 1, bar: 2 }
    ));
    assert!(rack.arrangement().placement_at(1, 0).is_some());
    assert!(rack.arrangement().placement_at(1, 2).is_some());
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Duplicate {
            device: 1,
            index: 1
        }
    ));
    assert!(rack.arrangement().placement_at(1, 4).is_some());
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Delete {
            device: 1,
            index: 0
        }
    ));
    assert!(rack.arrangement().placement_at(1, 0).is_none());
    // Make unique on a linked bar.
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, id(0, 0));
    arrangement.resize_placement(1, 0, 2);
    *rack.arrangement_mut() = arrangement;
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::MakeUnique { device: 1, bar: 0 }
    ));
    assert!(matches!(
        rack.arrangement().placement_at(1, 0).unwrap().1.clip,
        ClipRef::Owned(_)
    ));
    assert_eq!(
        rack.arrangement().placement_at(1, 1).unwrap().1.clip,
        ClipRef::Bank(id(0, 0))
    );
    // Already unique is refused and pushes nothing.
    let before = edit.undo_depth();
    assert!(!edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::MakeUnique { device: 1, bar: 0 }
    ));
    assert_eq!(edit.undo_depth(), before);

    // Refusal pushes nothing.
    let before = edit.undo_depth();
    assert!(!edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Delete {
            device: 1,
            index: 99
        }
    ));
    assert_eq!(edit.undo_depth(), before);

    // Undo walks back all the way and then says NOTHING TO UNDO.
    while edit.undo_depth() > 0 {
        assert!(edit.undo(&mut rack, &mut panel));
    }
    assert!(!edit.undo(&mut rack, &mut panel));
    assert_eq!(
        panel.notice.as_ref().map(|n| n.0.as_str()),
        Some("NOTHING TO UNDO")
    );

    // Limit drops the oldest.
    for _ in 0..40 {
        edit.remember(&rack);
    }
    assert_eq!(edit.undo_depth(), 32);
}

#[test]
fn capture_writes_the_selected_slot_and_updates_the_live_pattern() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    // Slot 0 selected with A; slot 1 holds B; arrangement bar 0 links slot 1 and bar 1 links slot 0.
    let a = with_note(0, Pitch::C);
    let b = with_note(3, Pitch::G);
    rack.device_mut().bank.select(0);
    rack.device_mut().bank.replace(0, a);
    rack.device_mut().bank.replace(1, b);
    rack.device_mut().state.set_pattern(Arc::new(a));
    place(&mut rack, 1, 0, ClipRef::Bank(id(0, 1)));
    place(&mut rack, 1, 1, ClipRef::Bank(id(0, 0)));
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::CapturePattern { device: 1, bar: 0 }
    ));
    assert_eq!(*rack.bank().get(0), b, "captured into the selected slot");
    assert_eq!(
        *rack.state().pattern(),
        b,
        "live pattern follows the selected slot"
    );
    assert!(Arc::ptr_eq(&panel.pattern, &rack.state().pattern()));
    assert!(panel.dirty);
    assert_eq!(
        panel.notice.as_ref().map(|n| n.0.as_str()),
        Some("captured bar 1 into A1")
    );
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let compiled = rack.song_runtime().compiled_snapshot();
    assert_eq!(
        *compiled.track(1).unwrap().placements[1].pattern,
        b,
        "a linked placement of the selected slot now plays the captured pattern"
    );
    // Undo restores the selected slot and live pattern.
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(*rack.bank().get(0), a);
    assert_eq!(*rack.state().pattern(), a);
}

#[test]
fn open_bar_on_owned_clip_edits_only_that_clip_and_closing_restores_the_bank() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    panel.timeline = true;
    let mut edit = SongEdit::new();
    let bank_pattern = with_note(0, Pitch::C);
    let owned_seed = with_note(2, Pitch::D);
    rack.device_mut().bank.select(0);
    rack.device_mut().bank.replace(0, bank_pattern);
    rack.device_mut().state.set_pattern(Arc::new(bank_pattern));
    let clip = rack.arrangement_mut().owned_bar(1, 0, owned_seed);
    place(&mut rack, 1, 1, ClipRef::Bank(id(0, 0)));

    assert!(edit.open_bar(&mut rack, &mut panel, 1, 0));
    assert!(matches!(
        edit.active().unwrap().source,
        EditSource::Owned(id) if id == clip
    ));
    assert_eq!(edit.bar(), Some((1, 0)));
    assert!(!panel.timeline);
    assert!(!panel.roll);
    assert_eq!(panel.bar_edit.map(|b| (b.device, b.bar)), Some((1, 0)));
    assert_eq!(*rack.state().pattern(), owned_seed);
    assert_eq!(
        *rack.bank().get(0),
        bank_pattern,
        "bank stashed before owned edit"
    );

    let edited = with_note(5, Pitch::A);
    rack.state().set_pattern(Arc::new(edited));
    assert!(edit.sync(&mut rack, &mut panel));
    assert_eq!(
        rack.arrangement().owned_pattern(1, clip),
        Some(&edited),
        "sync writes the owned clip"
    );
    assert_eq!(
        *rack.bank().get(0),
        bank_pattern,
        "bank untouched while editing owned"
    );
    assert_eq!(
        rack.arrangement().placement_at(1, 1).unwrap().1.clip,
        ClipRef::Bank(id(0, 0)),
        "other bars untouched"
    );
    assert!(panel.dirty);

    edit.close(&mut rack, &mut panel);
    assert!(edit.active().is_none());
    assert!(panel.timeline);
    assert!(panel.bar_edit.is_none());
    assert_eq!(
        *rack.state().pattern(),
        bank_pattern,
        "shared pattern returns to bank"
    );
    assert_eq!(*rack.bank().get(0), bank_pattern);
    // Undo restores the owned pattern.
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.arrangement().owned_pattern(1, clip), Some(&owned_seed));
}

#[test]
fn open_bar_on_linked_clip_edits_the_bank_slot_and_all_linked_bars_follow() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    panel.timeline = true;
    let mut edit = SongEdit::new();
    let p0 = with_note(0, Pitch::C);
    let p1 = with_note(2, Pitch::E);
    rack.device_mut().bank.select(0);
    rack.device_mut().bank.replace(0, p0);
    rack.device_mut().bank.replace(1, p1);
    rack.device_mut().state.set_pattern(Arc::new(p0));
    place(&mut rack, 1, 0, ClipRef::Bank(id(0, 1)));
    place(&mut rack, 1, 1, ClipRef::Bank(id(0, 1)));

    assert!(edit.open_bar(&mut rack, &mut panel, 1, 0));
    assert!(matches!(
        edit.active().unwrap().source,
        EditSource::Bank(bank_id) if bank_id == id(0, 1)
    ));
    assert_eq!(rack.bank().current(), 1, "linked slot selected");
    assert_eq!(*rack.state().pattern(), p1);

    let edited = with_note(4, Pitch::B);
    rack.state().set_pattern(Arc::new(edited));
    assert!(edit.sync(&mut rack, &mut panel));
    assert_eq!(*rack.state().pattern(), edited);

    // Undo while the bar is open restores the shared pre-edit pattern.
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(*rack.state().pattern(), p1);
    assert!(edit.active().is_some());

    // Re-apply an edit and close: the linked slot is stashed and the previous slot returns.
    rack.state().set_pattern(Arc::new(edited));
    assert!(edit.sync(&mut rack, &mut panel));
    edit.close(&mut rack, &mut panel);
    assert_eq!(rack.bank().current(), 0, "previous slot restored");
    assert_eq!(*rack.bank().get(1), edited);
    assert_eq!(*rack.state().pattern(), p0);
    assert!(panel.timeline);
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    for bar in [0, 1] {
        let snapshot = rack.song_runtime().compiled_snapshot();
        let placement = snapshot
            .track(1)
            .unwrap()
            .placements
            .iter()
            .find(|p| p.start_bar == bar)
            .unwrap();
        assert_eq!(*placement.pattern, edited, "bar {bar} follows the edit");
    }
}

#[test]
fn navigate_walks_bars_inside_a_placement_and_stops_at_gaps() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    panel.timeline = true;
    let mut edit = SongEdit::new();
    let seed = with_note(0, Pitch::C);
    let clip = rack.arrangement_mut().owned_bar(1, 0, seed);
    assert!(rack.arrangement_mut().resize_placement(1, 0, 3));
    assert!(edit.open_bar(&mut rack, &mut panel, 1, 0));
    let edited = with_note(2, Pitch::D);
    rack.state().set_pattern(Arc::new(edited));
    assert!(edit.sync(&mut rack, &mut panel));
    assert_eq!(edit.undo_depth(), 1);
    assert!(edit.navigate(&mut rack, &mut panel, 1));
    assert_eq!(edit.bar(), Some((1, 1)));
    assert!(edit.navigate(&mut rack, &mut panel, 1));
    assert_eq!(edit.bar(), Some((1, 2)));
    assert!(
        !edit.navigate(&mut rack, &mut panel, 1),
        "gap after the placement"
    );
    assert_eq!(edit.undo_depth(), 1, "undo stack survives navigation");
    assert!(edit.navigate(&mut rack, &mut panel, -1));
    assert_eq!(edit.bar(), Some((1, 1)));
    // Undo while open restores bar 0's edit through the shared owned clip.
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.arrangement().owned_pattern(1, clip), Some(&seed));
}

#[test]
fn bar_edit_works_for_every_device_kind() {
    for kind in DeviceKind::ALL {
        let mut rack = rack();
        let index = if kind == DeviceKind::Acid {
            0
        } else {
            rack.add(kind).expect("add device")
        };
        rack.select(index);
        let number = rack.devices()[index].number;
        let mut panel = PanelState::default();
        panel.timeline = true;
        let mut edit = SongEdit::new();
        let seed = Pattern::empty_in(Grid::Sixteenth);
        rack.arrangement_mut().owned_bar(number, 0, seed);
        assert!(edit.open_bar(&mut rack, &mut panel, number, 0), "{kind:?}");
        assert_eq!(panel.roll, kind.has_roll(), "{kind:?} roll face");
        let edited = match kind {
            DeviceKind::Acid | DeviceKind::Sampler => with_note(1, Pitch::E),
            DeviceKind::Drums => {
                let mut p = Pattern::empty_in(Grid::Sixteenth);
                p.steps[1].hit(Drum::Kick, false);
                p
            }
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => {
                let mut p = Pattern::empty_in(Grid::Sixteenth);
                p.add_note(Note::new(Pitch::C, 0, 100, false, 2, 1));
                p
            }
        };
        rack.devices()[index].state.set_pattern(Arc::new(edited));
        assert!(edit.sync(&mut rack, &mut panel), "{kind:?} sync");
        let clip = rack.arrangement().clip_ref_at(number, 0).unwrap();
        let ClipRef::Owned(clip) = clip else {
            panic!("expected owned clip");
        };
        assert_eq!(
            rack.arrangement().owned_pattern(number, clip),
            Some(&edited),
            "{kind:?} edited pattern stored"
        );
        edit.close(&mut rack, &mut panel);
        assert!(edit.undo(&mut rack, &mut panel), "{kind:?} undo");
        assert_eq!(
            rack.arrangement().owned_pattern(number, clip),
            Some(&seed),
            "{kind:?} undo restores seed"
        );
    }
}

#[test]
fn remember_and_loop_flags_are_left_alone_by_clip_ops() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    rack.arrangement_mut().loop_in = 1;
    rack.arrangement_mut().loop_out = 3;
    rack.arrangement_mut().loop_on = true;
    edit.remember(&rack);
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Place { device: 1, bar: 0 }
    ));
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(rack.arrangement().loop_in, 1);
    assert_eq!(rack.arrangement().loop_out, 3);
    assert!(rack.arrangement().loop_on);
}

#[test]
fn switch_lanes_add_and_move_points_with_hold_curve() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    assert!(edit.apply_automation(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::AddLane {
            device: Some(1),
            target: acid_app::automation::AutomationTarget::Mute { device: 1 },
        }
    ));
    assert!(edit.apply_automation(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::AddPoint {
            device: Some(1),
            lane: 0,
            tick: 12,
            value: 0.4,
        }
    ));
    let lane = &rack.arrangement().track(1).unwrap().automation[0];
    assert_eq!(lane.points[0].value, 0.0);
    assert_eq!(lane.points[0].curve, acid_app::automation::Curve::Hold);
    assert!(edit.apply_automation(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::MovePoint {
            device: Some(1),
            lane: 0,
            point: 0,
            tick: 24,
            value: 0.7,
        }
    ));
    let lane = &rack.arrangement().track(1).unwrap().automation[0];
    assert_eq!(lane.points[0].tick, 24);
    assert_eq!(lane.points[0].value, 1.0);
    assert_eq!(lane.points[0].curve, acid_app::automation::Curve::Hold);
}

#[test]
fn deleting_a_lane_keeps_the_selection_in_range_after_undo() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    for target in [
        acid_app::automation::AutomationTarget::Volume { device: 1 },
        acid_app::automation::AutomationTarget::Pan { device: 1 },
    ] {
        assert!(edit.apply_automation(
            &mut rack,
            &mut panel,
            &acid_app::ui::timeline::Request::AddLane {
                device: Some(1),
                target,
            }
        ));
    }
    panel.timeline_view.selected_lane = 1;
    assert!(edit.apply_automation(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::DeleteLane {
            device: Some(1),
            index: 0,
        }
    ));
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert!(edit.undo(&mut rack, &mut panel));
    assert_eq!(panel.timeline_view.selected_lane, 0);
    assert!(
        panel.timeline_view.selected_lane < rack.arrangement().track(1).unwrap().automation.len()
    );
}

#[test]
fn clear_history_drops_every_undo_snapshot_and_leaves_the_arrangement_alone() {
    let mut rack = rack();
    let mut panel = PanelState::default();
    let mut edit = SongEdit::new();
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Place { device: 1, bar: 0 }
    ));
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &timeline::Request::Place { device: 1, bar: 1 }
    ));
    assert_eq!(edit.undo_depth(), 2);

    edit.clear_history();
    assert_eq!(edit.undo_depth(), 0);
    assert!(
        !edit.undo(&mut rack, &mut panel),
        "no snapshot survives to restore old patterns"
    );
    assert!(
        rack.arrangement().placement_at(1, 0).is_some(),
        "clearing history is not an undo"
    );
    assert!(rack.arrangement().placement_at(1, 1).is_some());
}
