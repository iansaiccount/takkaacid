//! Live recording: the record controller, clip record into the selected bank pattern, and the
//! record-undo stack.

use std::collections::BTreeMap;

use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, Pattern, Step};
use acid_core::pitch::{Pitch, ROOT_MIDI};

use crate::arrangement::{Arrangement, TICKS_PER_BAR, cell_of_tick, ticks_per_cell};
use crate::device::{DeviceKind, Rack};
use crate::notes::RecordEvent;
use crate::state::SharedState;
use crate::ui::PanelState;

pub const RECORD_UNDO_LIMIT: usize = 32;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct RecordTargets {
    pub clip: bool,
    pub song: bool,
}

impl RecordTargets {
    pub fn any(self) -> bool {
        self.clip || self.song
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct TrackArms {
    pub note: bool,
    pub auto: bool,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum RecordMode {
    #[default]
    Overdub,
    Replace,
}

impl RecordMode {
    pub const ALL: [RecordMode; 2] = [RecordMode::Overdub, RecordMode::Replace];

    pub fn label(self) -> &'static str {
        match self {
            RecordMode::Overdub => "OVERDUB",
            RecordMode::Replace => "REPLACE",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            RecordMode::Overdub => RecordMode::Replace,
            RecordMode::Replace => RecordMode::Overdub,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    #[default]
    Idle,
    Armed,
    Recording,
}

/// The record controls the timeline face owns and `main` mirrors.
#[derive(Clone, Default, Debug)]
pub struct Controls {
    pub targets: RecordTargets,
    pub mode: RecordMode,
    pub arms: BTreeMap<usize, TrackArms>,
    pub phase: Phase,
    pub undo_available: bool,
}

impl Controls {
    pub fn arms_for(&self, device: usize) -> TrackArms {
        self.arms.get(&device).copied().unwrap_or_default()
    }

    pub fn arms_mut(&mut self, device: usize) -> &mut TrackArms {
        self.arms.entry(device).or_default()
    }
}

/// One bank slot's pre-edit pattern in a record snapshot.
#[derive(Clone, PartialEq, Debug)]
pub struct BankSnapshot {
    pub device: usize,
    pub slot: usize,
    pub pattern: Pattern,
}

/// Everything a record pass can restore.
#[derive(Clone, Default, Debug)]
pub struct RecordSnapshot {
    pub banks: Vec<BankSnapshot>,
    pub arrangement: Option<Arrangement>,
}

/// Pending held notes for one device, keyed by MIDI note.
#[derive(Default, Clone, Debug)]
pub struct PendingNotes {
    notes: BTreeMap<u8, PendingNote>,
}

#[derive(Clone, Copy, Debug)]
struct PendingNote {
    cell: usize,
    start_tick: u32,
    slot: Option<usize>,
}

fn pitch_pair(note: u8) -> (Pitch, i8) {
    let semis = i32::from(note) - i32::from(ROOT_MIDI);
    let octave = semis.div_euclid(12).clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8;
    let pitch = Pitch::ALL[(semis.rem_euclid(12)) as usize];
    (pitch, octave)
}

fn held_cells(start_tick: u32, end_tick: u32, grid: Grid, start_cell: usize) -> usize {
    let cells = grid.steps_per_bar();
    let step_ticks = i64::from(ticks_per_cell(grid));
    let elapsed = i64::from(end_tick).saturating_sub(i64::from(start_tick)).max(0);
    let length = ((elapsed + step_ticks / 2) / step_ticks).max(1) as usize;
    length.min(cells.saturating_sub(start_cell)).max(1)
}

/// Apply one recorded note event to a pattern for the machine's kind. Answers whether the pattern changed.
pub fn apply_note_event(
    kind: DeviceKind,
    pattern: &mut Pattern,
    pending: &mut PendingNotes,
    event: RecordEvent,
) -> bool {
    let grid = pattern.grid;
    let cells = pattern.len();
    if cells == 0 {
        return false;
    }
    let cell = cell_of_tick(event.tick % TICKS_PER_BAR, grid);
    let accent = crate::midi::message::is_accent(event.velocity);
    if event.on {
        match kind {
            DeviceKind::Acid | DeviceKind::Sampler => {
                let (pitch, octave) = pitch_pair(event.note);
                let mut step = Step::note(pitch, octave);
                step.velocity = event.velocity.min(127);
                step.accent = accent;
                step.slide = false;
                step.length = 1;
                pattern.steps[cell] = step;
                pending.notes.insert(
                    event.note,
                    PendingNote {
                        cell,
                        start_tick: event.tick % TICKS_PER_BAR,
                        slot: None,
                    },
                );
                true
            }
            DeviceKind::Drums => {
                let Some(drum) = Drum::from_midi_note(event.note) else {
                    return false;
                };
                pattern.steps[cell].hit(drum, accent);
                true
            }
            DeviceKind::PolySampler | DeviceKind::Fm => {
                let (pitch, octave) = pitch_pair(event.note);
                let existing = pattern.notes.iter().enumerate().find(|(_, slot)| {
                    slot.is_some_and(|note| {
                        note.start as usize == cell
                            && note.pitch == pitch
                            && note.octave_offset == octave
                    })
                });
                let slot = if let Some((slot, _)) = existing {
                    let mut note = pattern.notes[slot].expect("matched live note");
                    note.velocity = event.velocity.min(127);
                    note.accent = accent;
                    pattern.notes[slot] = Some(note);
                    slot
                } else {
                    match pattern.add_note(Note::new(
                        pitch,
                        octave,
                        event.velocity.min(127),
                        accent,
                        cell as u8,
                        1,
                    )) {
                        Some(slot) => slot,
                        None => return false,
                    }
                };
                pending.notes.insert(
                    event.note,
                    PendingNote {
                        cell,
                        start_tick: event.tick % TICKS_PER_BAR,
                        slot: Some(slot),
                    },
                );
                true
            }
        }
    } else {
        let Some(note) = pending.notes.remove(&event.note) else {
            return false;
        };
        if matches!(kind, DeviceKind::Drums) {
            return false;
        }
        let length = held_cells(note.start_tick, event.tick % TICKS_PER_BAR, grid, note.cell);
        match kind {
            DeviceKind::Acid | DeviceKind::Sampler => {
                pattern.steps[note.cell].length = length as u8;
                true
            }
            DeviceKind::PolySampler | DeviceKind::Fm => {
                if let Some(slot) = note.slot
                    && let Some(Some(mut live)) = pattern.notes.get(slot).copied()
                {
                    live.length = length as u8;
                    pattern.notes[slot] = Some(live);
                    true
                } else {
                    false
                }
            }
            DeviceKind::Drums => false,
        }
    }
}

/// Close every held note at the end of a pass/bar, clamping each to the bar's remaining cells.
pub fn close_pending(
    kind: DeviceKind,
    pattern: &mut Pattern,
    pending: &mut PendingNotes,
    end_tick: u32,
) -> bool {
    let mut changed = false;
    let notes = std::mem::take(&mut pending.notes);
    for (_, pending_note) in notes {
        if matches!(kind, DeviceKind::Drums) {
            continue;
        }
        let length = held_cells(
            pending_note.start_tick,
            end_tick,
            pattern.grid,
            pending_note.cell,
        );
        match kind {
            DeviceKind::Acid | DeviceKind::Sampler => {
                pattern.steps[pending_note.cell].length = length as u8;
                changed = true;
            }
            DeviceKind::PolySampler | DeviceKind::Fm => {
                if let Some(slot) = pending_note.slot
                    && let Some(Some(mut live)) = pattern.notes.get(slot).copied()
                {
                    live.length = length as u8;
                    pattern.notes[slot] = Some(live);
                    changed = true;
                }
            }
            DeviceKind::Drums => {}
        }
    }
    changed
}

#[derive(Clone, Debug)]
struct WorkingClip {
    slot: usize,
    pattern: Pattern,
}

/// The record controller `main` owns.
pub struct Controller {
    undo: Vec<RecordSnapshot>,
    session_base: Option<RecordSnapshot>,
    pass_snapshot: Option<RecordSnapshot>,
    pass_pushed: bool,
    wrote: bool,
    working: BTreeMap<usize, WorkingClip>,
    pending: BTreeMap<usize, PendingNotes>,
    was_playing: bool,
    last_position: usize,
    /// True while the controller itself is writing patterns, so main's manual-edit detector can ignore it.
    quiet: Option<std::time::Instant>,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

impl Controller {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            session_base: None,
            pass_snapshot: None,
            pass_pushed: false,
            wrote: false,
            working: BTreeMap::new(),
            pending: BTreeMap::new(),
            was_playing: false,
            last_position: 0,
            quiet: None,
        }
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// True just after a recording write, for a caller checking whether a pattern change was manual.
    pub fn wrote_recently(&self) -> bool {
        self.quiet
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(50))
    }

    fn notice(&self, panel: &mut PanelState, words: &str) {
        panel.notify(words);
    }

    fn armed_devices(&self, rack: &Rack, panel: &PanelState) -> Vec<usize> {
        let targets = panel.record.targets;
        if !targets.clip && !targets.song {
            return Vec::new();
        }
        rack.devices()
            .iter()
            .filter(|device| panel.record.arms_for(device.number).note)
            .map(|device| device.number)
            .collect()
    }

    fn snapshot_banks(&self, rack: &Rack, devices: &[usize]) -> RecordSnapshot {
        let mut banks = Vec::new();
        for &number in devices {
            if let Some(device) = rack.device_by_number(number) {
                banks.push(BankSnapshot {
                    device: number,
                    slot: device.bank.current(),
                    pattern: *device.state.pattern(),
                });
            }
        }
        RecordSnapshot {
            banks,
            arrangement: None,
        }
    }

    pub fn request_record(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        match panel.record.phase {
            Phase::Idle => {
                let targets = panel.record.targets;
                if !targets.any() {
                    self.notice(panel, "ARM CLIP OR SONG");
                    return;
                }
                let source = rack.song_runtime().source();
                if targets.song && source == crate::song::PlaybackSource::Pattern {
                    self.notice(panel, "SONG RECORD NEEDS SONG MODE");
                    return;
                }
                if targets.song {
                    self.notice(panel, "SONG RECORD NEEDS SONG MODE");
                    return;
                }
                let armed = self.armed_devices(rack, panel);
                if armed.is_empty() {
                    self.notice(panel, "ARM A TRACK");
                    return;
                }
                panel.record.phase = Phase::Armed;
                self.was_playing = rack.transport().is_playing();
                if !rack.transport().is_playing() {
                    rack.set_transport(crate::device::Transport::Playing);
                    self.was_playing = false;
                }
            }
            Phase::Armed => {
                panel.record.phase = Phase::Idle;
                self.notice(panel, "RECORD CANCELLED");
            }
            Phase::Recording => {
                self.end_pass(rack, panel, TICKS_PER_BAR);
                panel.record.phase = Phase::Idle;
            }
        }
    }

    fn start_pass(&mut self, rack: &Rack, panel: &mut PanelState) {
        let devices = self.armed_devices(rack, panel);
        if devices.is_empty() {
            panel.record.phase = Phase::Idle;
            return;
        }
        let base = self.snapshot_banks(rack, &devices);
        if self.session_base.is_none() {
            self.session_base = Some(base.clone());
        }
        self.pass_snapshot = Some(base.clone());
        self.pass_pushed = false;
        self.wrote = false;
        self.pending.clear();
        self.working.clear();
        for bank in base.banks {
            self.working.insert(
                bank.device,
                WorkingClip {
                    slot: bank.slot,
                    pattern: bank.pattern,
                },
            );
        }
        panel.record.phase = Phase::Recording;
        self.was_playing = true;
    }

    fn begin_next_pass(&mut self, rack: &Rack, panel: &mut PanelState) {
        let devices: Vec<usize> = self.working.keys().copied().collect();
        // The pre-pass snapshot of the next pass is the current state (the previous pass's result).
        let banks: Vec<BankSnapshot> = devices
            .iter()
            .filter_map(|number| {
                self.working.get(number).map(|working| BankSnapshot {
                    device: *number,
                    slot: working.slot,
                    pattern: working.pattern,
                })
            })
            .collect();
        let _ = rack;
        let _ = panel;
        self.pass_snapshot = Some(RecordSnapshot {
            banks,
            arrangement: None,
        });
        self.pass_pushed = false;
        self.wrote = false;
        self.pending.clear();
    }

    fn begin_write(&mut self, panel: &PanelState) {
        if self.pass_pushed {
            return;
        }
        if let Some(snapshot) = self.pass_snapshot.clone() {
            if self.undo.len() >= RECORD_UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.undo.push(snapshot);
        }
        self.pass_pushed = true;
        if panel.record.mode == RecordMode::Replace {
            for working in self.working.values_mut() {
                working.pattern = Pattern::empty_in(working.pattern.grid);
            }
        }
    }

    fn publish_working(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool {
        let mut any = false;
        let selected = rack.selected();
        for index in 0..rack.devices().len() {
            let number = rack.devices()[index].number;
            let Some(working) = self.working.get(&number) else {
                continue;
            };
            let arc = std::sync::Arc::new(working.pattern);
            let device = rack.device_mut_at(index).expect("index in range");
            device.state.set_pattern(std::sync::Arc::clone(&arc));
            if selected == index {
                panel.pattern = arc;
            }
            any = true;
        }
        if any {
            panel.dirty = true;
            self.quiet = Some(std::time::Instant::now());
        }
        any
    }

    fn end_pass(&mut self, rack: &mut Rack, panel: &mut PanelState, end_tick: u32) {
        if panel.record.phase == Phase::Recording {
            for number in self.working.keys().copied().collect::<Vec<_>>() {
                let Some(working) = self.working.get_mut(&number) else {
                    continue;
                };
                let Some(device) = rack.device_by_number(number) else {
                    continue;
                };
                let kind = device.kind();
                if let Some(pending) = self.pending.get_mut(&number) {
                    if close_pending(kind, &mut working.pattern, pending, end_tick) {
                        self.wrote = true;
                    }
                }
            }
            if self.wrote {
                self.publish_working(rack, panel);
            }
        }
        self.working.clear();
        self.pending.clear();
        self.pass_snapshot = None;
        self.session_base = None;
        self.pass_pushed = false;
        self.wrote = false;
        panel.record.phase = Phase::Idle;
        panel.record.undo_available = !self.undo.is_empty();
    }

    fn apply_events(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        let mut changed = false;
        let target_clip = panel.record.targets.clip;
        if !target_clip {
            for device in rack.devices() {
                while device.state.record_events.pop().is_some() {}
            }
            return;
        }
        for index in 0..rack.devices().len() {
            let number = rack.devices()[index].number;
            let kind = rack.devices()[index].kind();
            let mut events = Vec::new();
            while let Some(event) = rack.devices()[index].state.record_events.pop() {
                events.push(event);
            }
            if events.is_empty() {
                continue;
            }
            if !panel.record.arms_for(number).note || !self.working.contains_key(&number) {
                continue;
            }
            for event in events {
                let will_write = event.on
                    || self
                        .pending
                        .get(&number)
                        .is_some_and(|p| p.notes.contains_key(&event.note));
                if will_write && !self.wrote {
                    self.begin_write(panel);
                    self.wrote = true;
                }
                if !self.wrote && !will_write {
                    continue;
                }
                let mut folded = event;
                folded.tick %= TICKS_PER_BAR;
                let changed_now = if let Some(working) = self.working.get_mut(&number) {
                    let pending = self.pending.entry(number).or_default();
                    apply_note_event(kind, &mut working.pattern, pending, folded)
                } else {
                    false
                };
                if changed_now {
                    changed = true;
                }
            }
        }
        if changed {
            self.publish_working(rack, panel);
        }
    }

    /// Once a frame: advance the record state machine, drain events and write clips.
    pub fn pump(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        let playing = rack.transport().is_playing();
        let position = rack
            .devices()
            .first()
            .map(|device| {
                device
                    .state
                    .position
                    .load(std::sync::atomic::Ordering::Relaxed)
            })
            .unwrap_or(0);
        let source = rack.song_runtime().source();


        match panel.record.phase {
            Phase::Idle => {}
            Phase::Armed => {
                for device in rack.devices() {
                    while device.state.record_events.pop().is_some() {}
                }
                if !playing {
                    if self.was_playing {
                        panel.record.phase = Phase::Idle;
                    }
                } else {
                    let fresh_start = !self.was_playing && position == 0;
                    let bar_wrap =
                        self.was_playing && position == 0 && self.last_position > 0;
                    if (fresh_start || bar_wrap)
                        && source == crate::song::PlaybackSource::Pattern
                    {
                        self.start_pass(rack, panel);
                    }
                }
            }
            Phase::Recording => {
                if !playing {
                    self.end_pass(rack, panel, TICKS_PER_BAR);
                } else if source != crate::song::PlaybackSource::Pattern {
                    self.end_pass(rack, panel, TICKS_PER_BAR);
                } else {
                    let bar_wrap =
                        self.was_playing && position == 0 && self.last_position > 0;
                    if bar_wrap {
                        for number in self.working.keys().copied().collect::<Vec<_>>() {
                            if let Some(working) = self.working.get_mut(&number)
                                && let Some(device) = rack.device_by_number(number)
                                && let Some(pending) = self.pending.get_mut(&number)
                            {
                                if close_pending(
                                    device.kind(),
                                    &mut working.pattern,
                                    pending,
                                    TICKS_PER_BAR,
                                ) {
                                    self.wrote = true;
                                }
                            }
                        }
                        if self.wrote {
                            self.publish_working(rack, panel);
                        }
                        self.begin_next_pass(rack, panel);
                    }
                    self.apply_events(rack, panel);
                }
            }
        }
        self.was_playing = playing;
        self.last_position = position;
        panel.record.undo_available = !self.undo.is_empty();
        if self.quiet.is_some_and(|at| at.elapsed() > std::time::Duration::from_millis(100)) {
            self.quiet = None;
        }
    }

    fn restore(
        &mut self,
        snapshot: &RecordSnapshot,
        rack: &mut Rack,
        panel: &mut PanelState,
    ) {
        let selected = rack.selected();
        for bank in &snapshot.banks {
            let Some(index) = rack
                .devices()
                .iter()
                .position(|device| device.number == bank.device)
            else {
                continue;
            };
            let current = rack.devices()[index].bank.current();
            let device = rack.device_mut_at(index).expect("index in range");
            device.bank.replace(bank.slot, bank.pattern);
            if bank.slot == current || bank.slot == device.bank.current() {
                let arc = std::sync::Arc::new(bank.pattern);
                device.state.set_pattern(std::sync::Arc::clone(&arc));
                if selected == index {
                    panel.pattern = arc;
                }
            }
        }
        if let Some(arrangement) = &snapshot.arrangement {
            *rack.arrangement_mut() = arrangement.clone();
            let numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
            rack.arrangement_mut().sanitize(&numbers);
        }
        panel.dirty = true;
        self.quiet = Some(std::time::Instant::now());
    }

    /// Drop the last recorded pass (or cancel the one in flight). Answers whether anything was undone.
    pub fn undo_last_record(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool {
        if panel.record.phase == Phase::Recording {
            let snapshot = self.pass_snapshot.clone().or_else(|| self.session_base.clone());
            self.working.clear();
            self.pending.clear();
            self.pass_snapshot = None;
            if self.pass_pushed {
                self.undo.pop();
            }
            self.session_base = None;
            self.pass_pushed = false;
            self.wrote = false;
            panel.record.phase = Phase::Idle;
            if let Some(snapshot) = snapshot {
                self.restore(&snapshot, rack, panel);
                self.notice(panel, "LAST RECORD UNDONE");
                panel.record.undo_available = !self.undo.is_empty();
                return true;
            }
            panel.record.undo_available = !self.undo.is_empty();
            return false;
        }
        let Some(snapshot) = self.undo.pop() else {
            self.notice(panel, "NOTHING TO UNDO");
            panel.record.undo_available = false;
            return false;
        };
        self.restore(&snapshot, rack, panel);
        self.notice(panel, "LAST RECORD UNDONE");
        panel.record.undo_available = !self.undo.is_empty();
        true
    }

    /// A committed manual edit clears the record-undo stack so a later `UNDO REC` can never
    /// restore a snapshot over it.
    pub fn note_manual_edit(&mut self, panel: &mut PanelState) {
        self.undo.clear();
        panel.record.undo_available = false;
    }
}

// Keep the `SharedState` helper visible to callers that want to know the recording tick rule.
#[allow(dead_code)]
fn record_tick_for(state: &SharedState) -> u32 {
    state.record_tick()
}
