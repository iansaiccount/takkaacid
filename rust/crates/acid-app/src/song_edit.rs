//! Timeline clip editing history and bar-editor sessions.

use std::sync::Arc;

use acid_core::bank::PatternBank;
use acid_core::pattern::Pattern;

use crate::arrangement::{Arrangement, ClipId, ClipRef};
use crate::device::Rack;
use crate::record::BankSnapshot;
use crate::ui::{PanelEdit, PanelState, shortcuts, timeline};

const LIMIT: usize = 32;

/// Everything a timeline edit can restore: the whole arrangement and each device's current
/// bank slot pattern.
#[derive(Clone, Debug)]
pub struct EditSnapshot {
    pub arrangement: Arrangement,
    pub banks: Vec<BankSnapshot>,
    pub clip_envelopes: Vec<crate::automation::ClipEnvelopeSnapshot>,
}

/// Which pattern source a bar editor is editing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EditSource {
    Bank(acid_core::pattern::PatternId),
    Owned(ClipId),
}

/// An open bar in the machine's existing editor.
pub struct BarEdit {
    pub device: usize,
    pub bar: u32,
    pub source: EditSource,
    previous_device: usize,
    previous_bank_slot: usize,
    last_pattern: Arc<Pattern>,
}

/// Timeline editing history plus the optional bar-edit session.
pub struct SongEdit {
    undo: Vec<EditSnapshot>,
    session: Option<BarEdit>,
}

impl Default for SongEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl SongEdit {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            session: None,
        }
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Drop the undo history, so no snapshot can restore state from before a change that invalidated it (a kind change
    /// turns patterns into another language; restoring one would put them back in the old kind's shape).
    pub fn clear_history(&mut self) {
        self.undo.clear();
    }

    pub fn active(&self) -> Option<&BarEdit> {
        self.session.as_ref()
    }

    pub fn bar(&self) -> Option<(usize, u32)> {
        self.session.as_ref().map(|s| (s.device, s.bar))
    }

    fn device_index(rack: &Rack, number: usize) -> Option<usize> {
        rack.devices().iter().position(|d| d.number == number)
    }

    fn snapshot(&self, rack: &Rack) -> EditSnapshot {
        let active = self.session.as_ref();
        let banks = rack
            .devices()
            .iter()
            .map(|dev| {
                let (slot, pattern) = match active {
                    Some(s) if s.device == dev.number => match s.source {
                        EditSource::Bank(id) => (PatternBank::index_of(id), *s.last_pattern),
                        EditSource::Owned(_) => (dev.bank.current(), *dev.bank.current_pattern()),
                    },
                    _ => (dev.bank.current(), *dev.state.pattern()),
                };
                BankSnapshot {
                    device: dev.number,
                    slot,
                    pattern,
                }
            })
            .collect();
        let mut clip_envelopes = Vec::new();
        for dev in rack.devices() {
            if dev.clip_automation.is_empty() {
                clip_envelopes.push(crate::automation::ClipEnvelopeSnapshot {
                    device: dev.number,
                    slot: dev.bank.current() as u8,
                    envelopes: Vec::new(),
                });
            } else {
                for (slot, envelopes) in &dev.clip_automation {
                    clip_envelopes.push(crate::automation::ClipEnvelopeSnapshot {
                        device: dev.number,
                        slot: *slot as u8,
                        envelopes: envelopes.clone(),
                    });
                }
            }
        }
        EditSnapshot {
            arrangement: rack.arrangement().clone(),
            banks,
            clip_envelopes,
        }
    }

    fn restore_clip_envelopes(
        snapshot: &[crate::automation::ClipEnvelopeSnapshot],
        rack: &mut Rack,
    ) {
        for index in 0..rack.devices().len() {
            let dev = rack.device_mut_at(index).expect("index in range");
            dev.clip_automation.clear();
        }
        for entry in snapshot {
            if entry.envelopes.is_empty() {
                continue;
            }
            if let Some(index) = Self::device_index(rack, entry.device) {
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.clip_automation
                    .insert(usize::from(entry.slot), entry.envelopes.clone());
            }
        }
    }

    fn push(&mut self, snapshot: EditSnapshot) {
        if self.undo.len() >= LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
    }

    pub fn remember(&mut self, rack: &Rack) {
        let snapshot = self.snapshot(rack);
        self.push(snapshot);
    }

    fn publish(rack: &mut Rack, panel: &mut PanelState) {
        rack.publish_clip_envelopes();
        rack.compile_song();
        timeline::mirror(rack, &mut panel.timeline_view);
        panel.dirty = true;
    }

    fn resolve_envelopes(
        rack: &Rack,
        device: usize,
        bar: u32,
    ) -> Option<Vec<crate::automation::ClipEnvelope>> {
        let clip = rack.arrangement().clip_ref_at(device, bar)?;
        Some(match clip {
            ClipRef::Bank(id) => {
                let index = Self::device_index(rack, device)?;
                let slot = PatternBank::index_of(id);
                rack.devices()[index].clip_envelopes(slot).to_vec()
            }
            ClipRef::Owned(id) => rack
                .arrangement()
                .track(device)?
                .clips
                .iter()
                .find(|c| c.id == id)?
                .envelopes
                .clone(),
        })
    }

    fn resolve_pattern(rack: &Rack, device: usize, bar: u32) -> Option<Pattern> {
        let clip = rack.arrangement().clip_ref_at(device, bar)?;
        match clip {
            ClipRef::Bank(id) => {
                let index = Self::device_index(rack, device)?;
                let dev = &rack.devices()[index];
                let slot = PatternBank::index_of(id);
                if dev.bank.current() == slot {
                    Some(*dev.state.pattern())
                } else {
                    Some(*dev.bank.get(slot))
                }
            }
            ClipRef::Owned(id) => rack.arrangement().owned_pattern(device, id).copied(),
        }
    }

    /// Apply one clip/arrangement edit request with an undo snapshot. A refusal leaves history and
    /// state unchanged.
    pub fn apply_clip(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        request: &timeline::Request,
    ) -> bool {
        let snapshot = self.snapshot(rack);
        let mut okay = false;
        match *request {
            timeline::Request::Place { device, bar } => {
                let Some(index) = Self::device_index(rack, device) else {
                    return false;
                };
                let id = PatternBank::id_of(rack.devices()[index].bank.current());
                if rack.arrangement_mut().place_bank(device, bar, id) {
                    panel.timeline_view.selected_device = Some(device);
                    panel.timeline_view.selected_bar = bar;
                    panel.timeline_view.selected_placement = rack
                        .arrangement()
                        .placement_at(device, bar)
                        .map(|(i, _)| (device, i));
                    okay = true;
                }
            }
            timeline::Request::Move {
                device,
                index,
                to_bar,
            } => {
                if rack.arrangement_mut().move_placement(device, index, to_bar) {
                    panel.timeline_view.selected_device = Some(device);
                    panel.timeline_view.selected_bar = to_bar;
                    panel.timeline_view.selected_placement = rack
                        .arrangement()
                        .placement_at(device, to_bar)
                        .map(|(i, _)| (device, i));
                    okay = true;
                }
            }
            timeline::Request::Resize {
                device,
                index,
                bars,
            } => {
                if rack.arrangement_mut().resize_placement(device, index, bars) {
                    panel.timeline_view.selected_device = Some(device);
                    panel.timeline_view.selected_placement = Some((device, index));
                    okay = true;
                }
            }
            timeline::Request::Delete { device, index } => {
                if rack.arrangement_mut().remove_placement(device, index) {
                    panel.timeline_view.selected_placement = None;
                    okay = true;
                }
            }
            timeline::Request::Split { device, bar } => {
                if rack.arrangement_mut().split_placement(device, bar) {
                    panel.timeline_view.selected_device = Some(device);
                    panel.timeline_view.selected_bar = bar;
                    panel.timeline_view.selected_placement = rack
                        .arrangement()
                        .placement_at(device, bar)
                        .map(|(i, _)| (device, i));
                    okay = true;
                }
            }
            timeline::Request::Duplicate { device, index } => {
                if let Some(new_bar) = rack.arrangement_mut().duplicate_placement(device, index) {
                    panel.timeline_view.selected_device = Some(device);
                    panel.timeline_view.selected_bar = new_bar;
                    panel.timeline_view.selected_placement = rack
                        .arrangement()
                        .placement_at(device, new_bar)
                        .map(|(i, _)| (device, i));
                    okay = true;
                }
            }
            timeline::Request::MakeUnique { device, bar } => {
                let Some(clip) = rack.arrangement().clip_ref_at(device, bar) else {
                    return false;
                };
                if let ClipRef::Owned(id) = clip
                    && let Some((_, placement)) = rack.arrangement().placement_at(device, bar)
                    && placement.bars == 1
                {
                    let uses = rack
                        .arrangement()
                        .track(device)
                        .map(|track| {
                            track
                                .placements
                                .iter()
                                .filter(|p| p.clip == ClipRef::Owned(id))
                                .count()
                        })
                        .unwrap_or(0);
                    if uses == 1 {
                        return false;
                    }
                }
                let Some(seed) = Self::resolve_pattern(rack, device, bar) else {
                    return false;
                };
                let envelopes = Self::resolve_envelopes(rack, device, bar).unwrap_or_default();
                rack.arrangement_mut()
                    .owned_bar_with_envelopes(device, bar, seed, envelopes);
                panel.timeline_view.selected_device = Some(device);
                panel.timeline_view.selected_bar = bar;
                panel.timeline_view.selected_placement = rack
                    .arrangement()
                    .placement_at(device, bar)
                    .map(|(i, _)| (device, i));
                okay = true;
            }
            timeline::Request::CapturePattern { device, bar } => {
                let Some(pattern) = Self::resolve_pattern(rack, device, bar) else {
                    return false;
                };
                let Some(envelopes) = Self::resolve_envelopes(rack, device, bar) else {
                    return false;
                };
                let Some(index) = Self::device_index(rack, device) else {
                    return false;
                };
                let slot = rack.devices()[index].bank.current();
                let arc = Arc::new(pattern);
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.bank.replace(slot, pattern);
                dev.set_clip_envelopes(slot, envelopes);
                dev.state.set_pattern(Arc::clone(&arc));
                dev.state.set_pattern_index(slot);
                if rack.selected() == index {
                    panel.pattern = Arc::clone(&arc);
                    panel.pattern_id = PatternBank::id_of(slot);
                }
                panel.notify(format!(
                    "captured bar {} into {}",
                    bar + 1,
                    PatternBank::id_of(slot)
                ));
                panel.timeline_view.selected_device = Some(device);
                panel.timeline_view.selected_bar = bar;
                okay = true;
            }
            timeline::Request::Seek(_)
            | timeline::Request::SetSource(_)
            | timeline::Request::ToggleLoop
            | timeline::Request::SetLoop { .. }
            | timeline::Request::UndoRecord
            | timeline::Request::UndoEdit
            | timeline::Request::OpenBar { .. }
            | timeline::Request::CloseBar
            | timeline::Request::NavigateBar(_)
            | timeline::Request::AddLane { .. }
            | timeline::Request::DeleteLane { .. }
            | timeline::Request::ToggleLane { .. }
            | timeline::Request::AddPoint { .. }
            | timeline::Request::MovePoint { .. }
            | timeline::Request::DeletePoint { .. }
            | timeline::Request::CycleCurve { .. }
            | timeline::Request::SetAutoMode(_)
            | timeline::Request::SetSnap(_)
            | timeline::Request::AddClipLane { .. }
            | timeline::Request::DeleteClipLane { .. }
            | timeline::Request::ToggleClipLane { .. }
            | timeline::Request::AddClipPoint { .. }
            | timeline::Request::MoveClipPoint { .. }
            | timeline::Request::DeleteClipPoint { .. }
            | timeline::Request::CycleClipCurve { .. }
            | timeline::Request::SetClipEnvView(_) => return false,
        }
        if !okay {
            return false;
        }
        self.push(snapshot);
        Self::publish(rack, panel);
        true
    }

    fn restore(&mut self, snapshot: EditSnapshot, rack: &mut Rack, panel: &mut PanelState) {
        *rack.arrangement_mut() = snapshot.arrangement;
        Self::restore_clip_envelopes(&snapshot.clip_envelopes, rack);
        let numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        rack.arrangement_mut().sanitize(&numbers);
        let selected_index = rack.selected();
        for bank in snapshot.banks {
            let Some(index) = Self::device_index(rack, bank.device) else {
                continue;
            };
            let dev = rack.device_mut_at(index).expect("index in range");
            dev.bank.replace(bank.slot, bank.pattern);
            if dev.bank.current() == bank.slot {
                dev.state.set_pattern(Arc::new(bank.pattern));
                dev.state.set_pattern_index(bank.slot);
                if index == selected_index {
                    panel.pattern = Arc::new(bank.pattern);
                    panel.pattern_id = PatternBank::id_of(bank.slot);
                }
            }
        }
        if let Some(session) = self.session.as_ref() {
            let device = session.device;
            let source = session.source;
            if let Some(index) = Self::device_index(rack, device) {
                let live = match source {
                    EditSource::Bank(id) => {
                        let slot = PatternBank::index_of(id);
                        let dev = rack.device_mut_at(index).expect("index in range");
                        if dev.bank.current() != slot {
                            shortcuts::select_pattern(&dev.state, &mut dev.bank, slot);
                        } else {
                            let pattern = *dev.bank.current_pattern();
                            dev.state.set_pattern(Arc::new(pattern));
                            dev.state.set_pattern_index(slot);
                        }
                        rack.devices()[index].state.pattern()
                    }
                    EditSource::Owned(id) => {
                        if let Some(pattern) = rack.arrangement().owned_pattern(device, id).copied()
                        {
                            let arc = Arc::new(pattern);
                            let dev = rack.device_mut_at(index).expect("index in range");
                            dev.state.set_pattern(Arc::clone(&arc));
                            arc
                        } else {
                            rack.devices()[index].state.pattern()
                        }
                    }
                };
                if let Some(session) = self.session.as_mut() {
                    session.last_pattern = Arc::clone(&live);
                }
                if index == rack.selected() {
                    panel.pattern = live;
                    panel.pattern_id = PatternBank::id_of(rack.devices()[index].bank.current());
                }
            }
        } else {
            let index = rack.selected();
            if index < rack.devices().len() {
                panel.pattern = rack.devices()[index].state.pattern();
                panel.pattern_id = PatternBank::id_of(rack.devices()[index].bank.current());
            }
        }
        Self::publish(rack, panel);
    }

    pub fn undo(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            panel.notify("NOTHING TO UNDO");
            return false;
        };
        self.restore(snapshot, rack, panel);
        true
    }

    fn edit_clip_envelopes(
        rack: &mut Rack,
        device: usize,
        bar: u32,
        change: impl FnOnce(&mut Vec<crate::automation::ClipEnvelope>) -> bool,
    ) -> bool {
        let Some(clip) = rack.arrangement().clip_ref_at(device, bar) else {
            return false;
        };
        let live: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        match clip {
            ClipRef::Bank(id) => {
                let Some(index) = Self::device_index(rack, device) else {
                    return false;
                };
                let slot = PatternBank::index_of(id);
                let dev = rack.device_mut_at(index).expect("index in range");
                let envelopes = dev.clip_envelopes_mut(slot);
                let changed = change(envelopes);
                crate::automation::sanitize_envelopes(envelopes, device, &live);
                changed
            }
            ClipRef::Owned(id) => {
                let Some(track) = rack.arrangement_mut().track_mut(device) else {
                    return false;
                };
                let Some(owned) = track.clips.iter_mut().find(|clip| clip.id == id) else {
                    return false;
                };
                let changed = change(&mut owned.envelopes);
                crate::automation::sanitize_envelopes(&mut owned.envelopes, device, &live);
                changed
            }
        }
    }

    /// Apply one clip-envelope request with history.
    pub fn apply_clip_envelope(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        request: &timeline::Request,
    ) -> bool {
        let snapshot = self.snapshot(rack);
        let okay;
        match *request {
            timeline::Request::AddClipLane {
                device,
                bar,
                target,
            } => {
                if target.device() != Some(device) || !target.is_automatable() {
                    return false;
                }
                let present = rack
                    .arrangement()
                    .clip_ref_at(device, bar)
                    .is_some_and(|clip| match clip {
                        ClipRef::Bank(id) => {
                            Self::device_index(rack, device).is_some_and(|index| {
                                let slot = PatternBank::index_of(id);
                                rack.devices()[index]
                                    .clip_envelopes(slot)
                                    .iter()
                                    .any(|envelope| envelope.target == target)
                            })
                        }
                        ClipRef::Owned(id) => rack
                            .arrangement()
                            .track(device)
                            .and_then(|track| track.clips.iter().find(|c| c.id == id))
                            .is_some_and(|clip| {
                                clip.envelopes
                                    .iter()
                                    .any(|envelope| envelope.target == target)
                            }),
                    });
                if present {
                    return false;
                }
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    envelopes.push(crate::automation::ClipEnvelope::new(target));
                    true
                });
                panel.timeline_view.env_point = None;
            }
            timeline::Request::DeleteClipLane { device, bar, index } => {
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    if index < envelopes.len() {
                        envelopes.remove(index);
                        true
                    } else {
                        false
                    }
                });
                if okay {
                    if index < panel.timeline_view.env_lane {
                        panel.timeline_view.env_lane -= 1;
                    }
                    panel.timeline_view.env_point = None;
                }
            }
            timeline::Request::ToggleClipLane { .. } => {
                // Clip envelopes have no enabled flag: an empty envelope is the off state.
                return false;
            }
            timeline::Request::AddClipPoint {
                device,
                bar,
                lane,
                tick,
                value,
            } => {
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    let Some(envelope) = envelopes.get_mut(lane) else {
                        return false;
                    };
                    let is_switch = matches!(
                        envelope.target.value_kind(),
                        crate::automation::ValueKind::Switch
                    );
                    let v = if is_switch {
                        if value >= 0.5 { 1.0 } else { 0.0 }
                    } else {
                        value.clamp(0.0, 1.0)
                    };
                    crate::automation::set_point(
                        &mut envelope.points,
                        tick % crate::arrangement::TICKS_PER_BAR,
                        v,
                        if is_switch {
                            crate::automation::Curve::Hold
                        } else {
                            crate::automation::Curve::Linear
                        },
                    );
                    true
                });
                if okay {
                    panel.timeline_view.env_lane = lane;
                    let tick = tick % crate::arrangement::TICKS_PER_BAR;
                    panel.timeline_view.env_point = rack
                        .arrangement()
                        .clip_ref_at(device, bar)
                        .and_then(|clip| match clip {
                            ClipRef::Bank(id) => {
                                Self::device_index(rack, device).and_then(|index| {
                                    let slot = PatternBank::index_of(id);
                                    rack.devices()[index]
                                        .clip_envelopes(slot)
                                        .get(lane)
                                        .and_then(|e| e.points.iter().position(|p| p.tick == tick))
                                })
                            }
                            ClipRef::Owned(id) => rack
                                .arrangement()
                                .track(device)
                                .and_then(|track| track.clips.iter().find(|c| c.id == id))
                                .and_then(|clip| clip.envelopes.get(lane))
                                .and_then(|e| e.points.iter().position(|p| p.tick == tick)),
                        });
                }
            }
            timeline::Request::MoveClipPoint {
                device,
                bar,
                lane,
                point,
                tick,
                value,
            } => {
                let tick = tick % crate::arrangement::TICKS_PER_BAR;
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    let Some(envelope) = envelopes.get_mut(lane) else {
                        return false;
                    };
                    if point >= envelope.points.len() {
                        return false;
                    }
                    let is_switch = matches!(
                        envelope.target.value_kind(),
                        crate::automation::ValueKind::Switch
                    );
                    let v = if is_switch {
                        if value >= 0.5 { 1.0 } else { 0.0 }
                    } else {
                        value.clamp(0.0, 1.0)
                    };
                    crate::automation::move_point(&mut envelope.points, point, tick, v);
                    true
                });
                if okay {
                    panel.timeline_view.env_point = rack
                        .arrangement()
                        .clip_ref_at(device, bar)
                        .and_then(|clip| match clip {
                            ClipRef::Bank(id) => {
                                Self::device_index(rack, device).and_then(|index| {
                                    let slot = PatternBank::index_of(id);
                                    rack.devices()[index]
                                        .clip_envelopes(slot)
                                        .get(lane)
                                        .and_then(|e| e.points.iter().position(|p| p.tick == tick))
                                })
                            }
                            ClipRef::Owned(id) => rack
                                .arrangement()
                                .track(device)
                                .and_then(|track| track.clips.iter().find(|c| c.id == id))
                                .and_then(|clip| clip.envelopes.get(lane))
                                .and_then(|e| e.points.iter().position(|p| p.tick == tick)),
                        });
                }
            }
            timeline::Request::DeleteClipPoint {
                device,
                bar,
                lane,
                point,
            } => {
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    let Some(envelope) = envelopes.get_mut(lane) else {
                        return false;
                    };
                    if point >= envelope.points.len() {
                        return false;
                    }
                    crate::automation::remove_point(&mut envelope.points, point);
                    true
                });
                if okay {
                    panel.timeline_view.env_point = None;
                }
            }
            timeline::Request::CycleClipCurve {
                device,
                bar,
                lane,
                point,
            } => {
                okay = Self::edit_clip_envelopes(rack, device, bar, |envelopes| {
                    let Some(envelope) = envelopes.get_mut(lane) else {
                        return false;
                    };
                    let Some(point_ref) = envelope.points.get_mut(point) else {
                        return false;
                    };
                    point_ref.curve = point_ref.curve.next();
                    true
                });
            }
            timeline::Request::Seek(_)
            | timeline::Request::SetSource(_)
            | timeline::Request::ToggleLoop
            | timeline::Request::SetLoop { .. }
            | timeline::Request::Place { .. }
            | timeline::Request::Move { .. }
            | timeline::Request::Resize { .. }
            | timeline::Request::Delete { .. }
            | timeline::Request::UndoRecord
            | timeline::Request::UndoEdit
            | timeline::Request::OpenBar { .. }
            | timeline::Request::CloseBar
            | timeline::Request::NavigateBar(_)
            | timeline::Request::Split { .. }
            | timeline::Request::Duplicate { .. }
            | timeline::Request::MakeUnique { .. }
            | timeline::Request::CapturePattern { .. }
            | timeline::Request::AddLane { .. }
            | timeline::Request::DeleteLane { .. }
            | timeline::Request::ToggleLane { .. }
            | timeline::Request::AddPoint { .. }
            | timeline::Request::MovePoint { .. }
            | timeline::Request::DeletePoint { .. }
            | timeline::Request::CycleCurve { .. }
            | timeline::Request::SetAutoMode(_)
            | timeline::Request::SetSnap(_)
            | timeline::Request::SetClipEnvView(_) => return false,
        }
        if !okay {
            return false;
        }
        self.push(snapshot);
        Self::publish(rack, panel);
        true
    }

    /// Apply one automation lane/point request with history. Transient SetAutoMode/SetSnap are
    /// handled by main directly and return false here.
    pub fn apply_automation(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        request: &timeline::Request,
    ) -> bool {
        let snapshot = self.snapshot(rack);
        let live: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        let arrangement = rack.arrangement_mut();
        let mut okay = false;
        match *request {
            timeline::Request::AddLane { device, target } => {
                let lanes = match device {
                    Some(number) => &mut arrangement.track_mut_or_insert(number).automation,
                    None => &mut arrangement.rack_automation,
                };
                lanes.push(crate::automation::AutomationLane::new(target));
                panel.timeline_view.selected_lane = lanes.len().saturating_sub(1);
                panel.timeline_view.selected_point = None;
                okay = true;
            }
            timeline::Request::DeleteLane { device, index } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if index < lanes.len() {
                    lanes.remove(index);
                    if index < panel.timeline_view.selected_lane {
                        panel.timeline_view.selected_lane -= 1;
                    }
                    panel.timeline_view.selected_point = None;
                    okay = true;
                }
            }
            timeline::Request::ToggleLane { device, index } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if let Some(lane) = lanes.get_mut(index) {
                    lane.enabled = !lane.enabled;
                    okay = true;
                }
            }
            timeline::Request::AddPoint {
                device,
                lane,
                tick,
                value,
            } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if let Some(lane_ref) = lanes.get_mut(lane) {
                    let is_switch = matches!(
                        lane_ref.target.value_kind(),
                        crate::automation::ValueKind::Switch
                    );
                    let v = if is_switch {
                        if value >= 0.5 { 1.0 } else { 0.0 }
                    } else {
                        value.clamp(0.0, 1.0)
                    };
                    crate::automation::set_point(
                        &mut lane_ref.points,
                        tick,
                        v,
                        if is_switch {
                            crate::automation::Curve::Hold
                        } else {
                            crate::automation::Curve::Linear
                        },
                    );
                    panel.timeline_view.selected_lane = lane;
                    panel.timeline_view.selected_point =
                        lane_ref.points.iter().position(|p| p.tick == tick);
                    okay = true;
                }
            }
            timeline::Request::MovePoint {
                device,
                lane,
                point,
                tick,
                value,
            } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if let Some(lane_ref) = lanes.get_mut(lane) {
                    let is_switch = matches!(
                        lane_ref.target.value_kind(),
                        crate::automation::ValueKind::Switch
                    );
                    let v = if is_switch {
                        if value >= 0.5 { 1.0 } else { 0.0 }
                    } else {
                        value.clamp(0.0, 1.0)
                    };
                    if point < lane_ref.points.len() {
                        crate::automation::move_point(&mut lane_ref.points, point, tick, v);
                        if let Some(moved) = lane_ref.points.iter_mut().find(|p| p.tick == tick)
                            && is_switch
                        {
                            moved.curve = crate::automation::Curve::Hold;
                        }
                        panel.timeline_view.selected_point =
                            lane_ref.points.iter().position(|p| p.tick == tick);
                        okay = true;
                    }
                }
            }
            timeline::Request::DeletePoint {
                device,
                lane,
                point,
            } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if let Some(lane_ref) = lanes.get_mut(lane)
                    && point < lane_ref.points.len()
                {
                    crate::automation::remove_point(&mut lane_ref.points, point);
                    panel.timeline_view.selected_point = None;
                    okay = true;
                }
            }
            timeline::Request::CycleCurve {
                device,
                lane,
                point,
            } => {
                let lanes = match device {
                    Some(number) => match arrangement.track_mut(number) {
                        Some(track) => &mut track.automation,
                        None => return false,
                    },
                    None => &mut arrangement.rack_automation,
                };
                if let Some(lane_ref) = lanes.get_mut(lane)
                    && let Some(p) = lane_ref.points.get_mut(point)
                {
                    p.curve = p.curve.next();
                    okay = true;
                }
            }
            timeline::Request::Seek(_)
            | timeline::Request::SetSource(_)
            | timeline::Request::ToggleLoop
            | timeline::Request::SetLoop { .. }
            | timeline::Request::Place { .. }
            | timeline::Request::Move { .. }
            | timeline::Request::Resize { .. }
            | timeline::Request::Delete { .. }
            | timeline::Request::UndoRecord
            | timeline::Request::UndoEdit
            | timeline::Request::OpenBar { .. }
            | timeline::Request::CloseBar
            | timeline::Request::NavigateBar(_)
            | timeline::Request::Split { .. }
            | timeline::Request::Duplicate { .. }
            | timeline::Request::MakeUnique { .. }
            | timeline::Request::CapturePattern { .. }
            | timeline::Request::SetAutoMode(_)
            | timeline::Request::SetSnap(_)
            | timeline::Request::AddClipLane { .. }
            | timeline::Request::DeleteClipLane { .. }
            | timeline::Request::ToggleClipLane { .. }
            | timeline::Request::AddClipPoint { .. }
            | timeline::Request::MoveClipPoint { .. }
            | timeline::Request::DeleteClipPoint { .. }
            | timeline::Request::CycleClipCurve { .. }
            | timeline::Request::SetClipEnvView(_) => return false,
        }
        if !okay {
            return false;
        }
        crate::automation::sanitize_arrangement(arrangement, &live);
        self.push(snapshot);
        Self::publish(rack, panel);
        true
    }

    /// Open `bar` on `device` in the machine's own editor.
    pub fn open_bar(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        device: usize,
        bar: u32,
    ) -> bool {
        if let Some(session) = &self.session
            && session.device == device
            && session.bar == bar
        {
            return true;
        }
        if self.session.is_some() {
            self.close(rack, panel);
        }
        let Some(clip) = rack.arrangement().clip_ref_at(device, bar) else {
            return false;
        };
        let Some(index) = Self::device_index(rack, device) else {
            return false;
        };
        let kind = rack.devices()[index].kind();
        let previous_device = rack.devices()[rack.selected()].number;
        let previous_bank_slot = rack.devices()[rack.selected()].bank.current();

        if let Some(focused) = panel.focused {
            let edit = panel.save_edit();
            panel.edit_slots.insert(focused, edit);
        }
        if rack.selected() != index {
            rack.select(index);
        }
        let (source, last_pattern, bank_slot) = match clip {
            ClipRef::Bank(id) => {
                let slot = PatternBank::index_of(id);
                let live = {
                    let dev = rack.device_mut_at(index).expect("index in range");
                    shortcuts::select_pattern(&dev.state, &mut dev.bank, slot);
                    dev.state.pattern()
                };
                (EditSource::Bank(id), live, slot)
            }
            ClipRef::Owned(id) => {
                let Some(pattern) = rack.arrangement().owned_pattern(device, id).copied() else {
                    return false;
                };
                let arc = Arc::new(pattern);
                let current = {
                    let dev = rack.device_mut_at(index).expect("index in range");
                    let current = dev.bank.current();
                    let stashed = *dev.state.pattern();
                    dev.bank.replace(current, stashed);
                    dev.state.set_pattern(Arc::clone(&arc));
                    dev.state.set_pattern_index(current);
                    current
                };
                (EditSource::Owned(id), arc, current)
            }
        };
        let cells = last_pattern.len().max(1);
        panel.selected = panel.selected.min(cells.saturating_sub(1));
        let mut edit = panel
            .edit_slots
            .get(&device)
            .cloned()
            .unwrap_or_else(PanelEdit::of_defaults);
        edit.pattern_id = PatternBank::id_of(bank_slot);
        edit.roll = kind.has_roll();
        edit.selected = panel.selected;
        if kind.has_roll() {
            edit.roll_selected = None;
        }
        panel.edit_slots.insert(device, edit.clone());
        panel.load_edit(edit);
        panel.focused = Some(device);
        panel.pattern = Arc::clone(&last_pattern);
        panel.timeline = false;
        panel.mixer = false;
        panel.end_roll_session();
        panel.roll = kind.has_roll();
        panel.selected = panel.selected.min(cells.saturating_sub(1));
        panel.bar_edit = Some(timeline::BarEditView { device, bar });
        self.session = Some(BarEdit {
            device,
            bar,
            source,
            previous_device,
            previous_bank_slot,
            last_pattern,
        });
        true
    }

    /// Compare the shared pattern against the open bar's last seen pattern; an editor edit becomes
    /// an undo entry and, for an owned clip, is written back into the arrangement.
    pub fn sync(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let device = session.device;
        let source = session.source;
        let Some(index) = Self::device_index(rack, device) else {
            return false;
        };
        let live = rack.devices()[index].state.pattern();
        if Arc::ptr_eq(&live, &session.last_pattern) {
            return false;
        }
        let snapshot = self.snapshot(rack);
        self.push(snapshot);
        if let EditSource::Owned(id) = source {
            rack.arrangement_mut().set_owned_pattern(device, id, *live);
        }
        if let Some(session) = self.session.as_mut() {
            session.last_pattern = Arc::clone(&live);
        }
        if rack.selected() == index {
            panel.pattern = Arc::clone(&live);
        }
        Self::publish(rack, panel);
        true
    }

    /// Close the open bar, saving a linked edit into its bank slot and restoring the previous
    /// device, bank slot and face.
    pub fn close(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        self.sync(rack, panel);
        let Some(session) = self.session.take() else {
            return;
        };
        let device = session.device;
        let Some(index) = Self::device_index(rack, device) else {
            panel.bar_edit = None;
            panel.timeline = true;
            return;
        };
        match session.source {
            EditSource::Bank(id) => {
                let live = *rack.devices()[index].state.pattern();
                let slot = PatternBank::index_of(id);
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.bank.replace(slot, live);
            }
            EditSource::Owned(_) => {
                let slot = rack.devices()[index].bank.current();
                let bank_pattern = *rack.devices()[index].bank.current_pattern();
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.state.set_pattern(Arc::new(bank_pattern));
                dev.state.set_pattern_index(slot);
            }
        }
        let previous_index = Self::device_index(rack, session.previous_device);
        if let Some(prev_index) = previous_index {
            if rack.selected() != prev_index {
                rack.select(prev_index);
            }
            if session.previous_device == device {
                match session.source {
                    EditSource::Bank(_) => {
                        let dev = rack.device_mut_at(prev_index).expect("index in range");
                        shortcuts::select_pattern(
                            &dev.state,
                            &mut dev.bank,
                            session.previous_bank_slot,
                        );
                    }
                    EditSource::Owned(_) => {
                        let slot = rack.devices()[prev_index].bank.current();
                        let dev = rack.device_mut_at(prev_index).expect("index in range");
                        if slot != session.previous_bank_slot {
                            shortcuts::select_pattern(
                                &dev.state,
                                &mut dev.bank,
                                session.previous_bank_slot,
                            );
                        } else {
                            let pattern = *dev.bank.current_pattern();
                            dev.state.set_pattern(Arc::new(pattern));
                        }
                    }
                }
            } else if rack.devices()[prev_index].bank.current() != session.previous_bank_slot {
                let dev = rack.device_mut_at(prev_index).expect("index in range");
                shortcuts::select_pattern(&dev.state, &mut dev.bank, session.previous_bank_slot);
            }
        }
        let current_edit = panel.save_edit();
        panel.edit_slots.insert(device, current_edit);
        if let Some(prev_index) = previous_index {
            let prev_number = rack.devices()[prev_index].number;
            let mut edit = panel
                .edit_slots
                .get(&prev_number)
                .cloned()
                .unwrap_or_else(PanelEdit::of_defaults);
            edit.pattern_id = PatternBank::id_of(rack.devices()[prev_index].bank.current());
            edit.roll = false;
            panel.load_edit(edit);
            panel.focused = Some(prev_number);
        }
        panel.timeline = true;
        panel.mixer = false;
        panel.roll = false;
        panel.bar_edit = None;
        let selected = rack.selected();
        if selected < rack.devices().len() {
            panel.pattern = rack.devices()[selected].state.pattern();
            panel.pattern_id = PatternBank::id_of(rack.devices()[selected].bank.current());
        }
    }

    /// Move to the neighbouring bar on the same device when that bar is covered by a placement.
    pub fn navigate(&mut self, rack: &mut Rack, panel: &mut PanelState, delta: i8) -> bool {
        let Some((device, bar)) = self.bar() else {
            return false;
        };
        let target = i64::from(bar) + i64::from(delta);
        if target < 0 {
            return false;
        }
        let target = target as u32;
        if rack.arrangement().placement_at(device, target).is_none() {
            return false;
        }
        self.close(rack, panel);
        self.open_bar(rack, panel, device, target)
    }

    /// Discard an open bar edit on a device switch or song/rack load without changing which device
    /// the rack shows: sync and flush the edited bar, then clear the session and return the face to
    /// the timeline.
    pub fn cancel(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        if self.session.is_none() {
            return;
        }
        self.sync(rack, panel);
        let Some(session) = self.session.take() else {
            return;
        };
        if let Some(index) = Self::device_index(rack, session.device) {
            match session.source {
                EditSource::Bank(id) => {
                    let live = *rack.devices()[index].state.pattern();
                    let slot = PatternBank::index_of(id);
                    let dev = rack.device_mut_at(index).expect("index in range");
                    dev.bank.replace(slot, live);
                }
                EditSource::Owned(_) => {
                    let slot = rack.devices()[index].bank.current();
                    let bank_pattern = *rack.devices()[index].bank.current_pattern();
                    let dev = rack.device_mut_at(index).expect("index in range");
                    dev.state.set_pattern(Arc::new(bank_pattern));
                    dev.state.set_pattern_index(slot);
                }
            }
            if rack.selected() == index {
                panel.pattern = rack.devices()[index].state.pattern();
                panel.pattern_id = PatternBank::id_of(rack.devices()[index].bank.current());
            }
        }
        panel.bar_edit = None;
        panel.timeline = true;
        panel.mixer = false;
        panel.roll = false;
    }
}
