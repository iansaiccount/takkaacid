//! Live recording: the record controller, clip record into the selected bank pattern, and the
//! record-undo stack.

use std::collections::BTreeMap;

use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, Pattern, PatternId, Step};
use acid_core::pitch::Pitch;

use crate::arrangement::{Arrangement, TICKS_PER_BAR, cell_of_tick, ticks_per_cell};
use crate::device::{DeviceKind, Rack};
use crate::notes::RecordEvent;
use crate::ui::PanelState;

pub const RECORD_UNDO_LIMIT: usize = 32;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct RecordTargets {
    pub clip: bool,
    pub song: bool,
}

impl Default for RecordTargets {
    fn default() -> Self {
        Self {
            clip: false,
            song: true,
        }
    }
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
#[derive(Clone, Debug)]
pub struct Controls {
    pub targets: RecordTargets,
    pub mode: RecordMode,
    pub arms: BTreeMap<usize, TrackArms>,
    pub phase: Phase,
    pub undo_available: bool,
    pub auto_mode: crate::automation::AutoMode,
    pub rack_auto: bool,
    pub snap: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            targets: RecordTargets::default(),
            mode: RecordMode::default(),
            arms: BTreeMap::new(),
            phase: Phase::default(),
            undo_available: false,
            auto_mode: crate::automation::AutoMode::Touch,
            rack_auto: false,
            snap: true,
        }
    }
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
    pub clip_envelopes: Vec<crate::automation::ClipEnvelopeSnapshot>,
}

/// Pending held notes for one device, keyed by MIDI note.
#[derive(Default, Clone, Debug)]
pub struct PendingNotes {
    notes: BTreeMap<u8, PendingNote>,
}
impl PendingNotes {
    pub fn contains(&self, note: u8) -> bool {
        self.notes.contains_key(&note)
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingNote {
    cell: usize,
    start_tick: u32,
    slot: Option<usize>,
}

fn pitch_pair(note: u8) -> (Pitch, i8) {
    crate::ui::edit::from_midi_note(note)
}

fn held_cells(start_tick: u32, end_tick: u32, grid: Grid, start_cell: usize) -> usize {
    let cells = grid.steps_per_bar();
    let step_ticks = i64::from(ticks_per_cell(grid));
    let elapsed = i64::from(end_tick)
        .saturating_sub(i64::from(start_tick))
        .max(0);
    let length = ((elapsed + step_ticks / 2) / step_ticks).max(1) as usize;
    length.min(cells.saturating_sub(start_cell)).max(1)
}

fn poly_existing_slot(pattern: &Pattern, cell: usize, pitch: Pitch, octave: i8) -> Option<usize> {
    pattern.notes.iter().enumerate().find_map(|(slot, note)| {
        note.is_some_and(|note| {
            note.start as usize == cell && note.pitch == pitch && note.octave_offset == octave
        })
        .then_some(slot)
    })
}

/// Whether a poly note event has room in the table, either because it updates a matching slot or
/// because a free slot exists. Ignored for non-poly kinds and releases.
fn poly_note_fits(kind: DeviceKind, pattern: &Pattern, event: RecordEvent) -> bool {
    if !event.on
        || !matches!(
            kind,
            DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Juno
                | DeviceKind::Tx81z
                | DeviceKind::Chopper
        )
    {
        return true;
    }
    let cell = cell_of_tick(event.tick % TICKS_PER_BAR, pattern.grid);
    let (pitch, octave) = pitch_pair(event.note);
    poly_existing_slot(pattern, cell, pitch, octave).is_some()
        || pattern.notes.iter().any(Option::is_none)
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
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Juno
            | DeviceKind::Tx81z
            | DeviceKind::RePlayer => {
                let (pitch, octave) = pitch_pair(event.note);
                let slot = if let Some(slot) = poly_existing_slot(pattern, cell, pitch, octave) {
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
            // A CHOPPER note is a slice trigger (MIDI 36..36+n), not a played pitch: it is stored as the roll note its
            // MIDI number names, which is how the roll face and the slice machine read the same trigger.
            DeviceKind::Chopper => {
                let (pitch, octave) = pitch_pair(event.note);
                let slot = if let Some(slot) = poly_existing_slot(pattern, cell, pitch, octave) {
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
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Juno
            | DeviceKind::Tx81z
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => {
                if let Some(slot) = note.slot
                    && let Some(Some(mut live)) = pattern.notes.get(slot).copied()
                {
                    live.length = length as u16;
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
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Juno
            | DeviceKind::Tx81z
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => {
                if let Some(slot) = pending_note.slot
                    && let Some(Some(mut live)) = pattern.notes.get(slot).copied()
                {
                    live.length = length as u16;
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

#[derive(Clone, Copy, Debug)]
struct SongLaunch {
    id: PatternId,
    target_bar: u32,
    eager: bool,
}

/// The record controller `main` owns.
pub struct Controller {
    undo: Vec<RecordSnapshot>,
    session_base: Option<RecordSnapshot>,
    pass_snapshot: Option<RecordSnapshot>,
    pass_pushed: bool,
    wrote: bool,
    clip_wrote: bool,
    working: BTreeMap<usize, WorkingClip>,
    pending: BTreeMap<usize, PendingNotes>,
    was_playing: bool,
    last_position: usize,
    /// True while the controller itself is writing patterns, so main's manual-edit detector can ignore it.
    quiet: Option<std::time::Instant>,
    passes: u32,
    last_song_tick: u64,
    last_song_bar: u32,
    last_song_bank: BTreeMap<usize, usize>,
    last_song_muted: BTreeMap<usize, bool>,
    song_launch: BTreeMap<usize, SongLaunch>,
    song_pending: BTreeMap<usize, PendingNotes>,
    pending_song_bar: BTreeMap<(usize, u8), u32>,
    cleared_song_bars: BTreeMap<(usize, u32), ()>,
    recorder: crate::automation::Recorder,
    seen_patterns: BTreeMap<usize, std::sync::Arc<Pattern>>,
    published_patterns: BTreeMap<usize, std::sync::Arc<Pattern>>,
    full_notified: BTreeMap<usize, ()>,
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
            clip_wrote: false,
            working: BTreeMap::new(),
            pending: BTreeMap::new(),
            was_playing: false,
            last_position: 0,
            quiet: None,
            passes: 0,
            last_song_tick: 0,
            last_song_bar: 0,
            last_song_bank: BTreeMap::new(),
            last_song_muted: BTreeMap::new(),
            song_launch: BTreeMap::new(),
            song_pending: BTreeMap::new(),
            pending_song_bar: BTreeMap::new(),
            cleared_song_bars: BTreeMap::new(),
            recorder: crate::automation::Recorder::default(),
            seen_patterns: BTreeMap::new(),
            published_patterns: BTreeMap::new(),
            full_notified: BTreeMap::new(),
        }
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    fn notice(&self, panel: &mut PanelState, words: &str) {
        panel.notify(words);
    }

    fn full_note_notice(&mut self, panel: &mut PanelState, number: usize) {
        if !self.full_notified.contains_key(&number) {
            self.notice(panel, "NOTE TABLE FULL");
            self.full_notified.insert(number, ());
        }
    }

    fn armed_devices(&self, rack: &Rack, panel: &PanelState) -> Vec<usize> {
        let targets = panel.record.targets;
        if !targets.clip && !targets.song {
            return Vec::new();
        }
        rack.devices()
            .iter()
            .filter(|device| {
                let arms = panel.record.arms_for(device.number);
                arms.note || arms.auto
            })
            .map(|device| device.number)
            .collect()
    }

    /// Devices whose bank pattern this pass writes: CLIP target and NOTE arm only.
    fn clip_devices(&self, rack: &Rack, panel: &PanelState) -> Vec<usize> {
        if !panel.record.targets.clip {
            return Vec::new();
        }
        rack.devices()
            .iter()
            .filter(|device| panel.record.arms_for(device.number).note)
            .map(|device| device.number)
            .collect()
    }

    /// Clear the record-undo stack and abort any in-flight pass on a document load or device removal.
    pub fn reset(&mut self, panel: &mut PanelState) {
        self.undo.clear();
        self.session_base = None;
        self.pass_snapshot = None;
        self.pass_pushed = false;
        self.wrote = false;
        self.clip_wrote = false;
        self.working.clear();
        self.pending.clear();
        self.song_pending.clear();
        self.pending_song_bar.clear();
        self.song_launch.clear();
        self.cleared_song_bars.clear();
        self.last_song_bank.clear();
        self.last_song_muted.clear();
        self.passes = 0;
        self.seen_patterns.clear();
        self.published_patterns.clear();
        self.full_notified.clear();
        panel.record.phase = Phase::Idle;
        panel.record.undo_available = false;
    }

    /// Observe pattern changes made outside recording: a manual edit clears the record-undo stack;
    /// a pattern the controller itself published is adopted without clearing it.
    pub fn check_manual(&mut self, rack: &Rack, panel: &mut PanelState) {
        let mut manual = false;
        for device in rack.devices() {
            let current = device.state.pattern();
            match self.seen_patterns.get(&device.number) {
                Some(seen) if !std::sync::Arc::ptr_eq(seen, &current) => {
                    let published = self
                        .published_patterns
                        .get(&device.number)
                        .is_some_and(|pattern| std::sync::Arc::ptr_eq(pattern, &current));
                    if published {
                        self.published_patterns.remove(&device.number);
                    } else {
                        manual = true;
                    }
                }
                None => {
                    self.published_patterns.remove(&device.number);
                }
                _ => {}
            }
            self.seen_patterns.insert(device.number, current);
        }
        if manual {
            self.note_manual_edit(panel);
        }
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
            clip_envelopes: Vec::new(),
        }
    }

    fn snapshot_clip_envelopes(
        rack: &Rack,
        devices: &[usize],
        enabled: bool,
    ) -> Vec<crate::automation::ClipEnvelopeSnapshot> {
        if !enabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        for &number in devices {
            let Some(device) = rack.device_by_number(number) else {
                continue;
            };
            if device.clip_automation.is_empty() {
                out.push(crate::automation::ClipEnvelopeSnapshot {
                    device: number,
                    slot: device.bank.current() as u8,
                    envelopes: Vec::new(),
                });
            } else {
                for (slot, envelopes) in &device.clip_automation {
                    out.push(crate::automation::ClipEnvelopeSnapshot {
                        device: number,
                        slot: *slot as u8,
                        envelopes: envelopes.clone(),
                    });
                }
            }
        }
        out
    }

    fn restore_clip_snapshot(
        snapshot: &[crate::automation::ClipEnvelopeSnapshot],
        rack: &mut Rack,
    ) {
        let mut cleared: Vec<usize> = Vec::new();
        for entry in snapshot {
            if !cleared.contains(&entry.device) {
                cleared.push(entry.device);
            }
        }
        for number in cleared {
            if let Some(index) = rack.devices().iter().position(|d| d.number == number) {
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.clip_automation.clear();
            }
        }
        for entry in snapshot {
            if entry.envelopes.is_empty() {
                continue;
            }
            if let Some(index) = rack.devices().iter().position(|d| d.number == entry.device) {
                let dev = rack.device_mut_at(index).expect("index in range");
                dev.clip_automation
                    .insert(usize::from(entry.slot), entry.envelopes.clone());
            }
        }
    }

    fn publish_clip_envelopes(rack: &mut Rack, panel: &mut PanelState) {
        rack.publish_clip_envelopes();
        rack.compile_song();
        panel.dirty = true;
    }

    fn sample_clip_automation(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        clock: Option<u32>,
    ) -> bool {
        if !panel.record.targets.clip {
            return false;
        }
        let numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        let mut clip_maps = BTreeMap::new();
        if matches!(panel.record.mode, RecordMode::Replace)
            && self.passes > 0
            && !self.wrote
            && let Some(base) = self.session_base.as_ref()
        {
            for entry in &base.clip_envelopes {
                clip_maps.insert(
                    (entry.device, usize::from(entry.slot)),
                    entry.envelopes.clone(),
                );
            }
        } else {
            for device in rack.devices() {
                for (slot, envelopes) in &device.clip_automation {
                    clip_maps.insert((device.number, *slot), envelopes.clone());
                }
            }
        }
        let mut changed_devices = Vec::new();
        let changed = self.recorder.sample_clip(
            rack,
            &panel.record,
            clock,
            &numbers,
            &mut clip_maps,
            &mut changed_devices,
        );
        if !changed {
            return false;
        }
        if !self.wrote {
            self.begin_write(panel, rack);
            self.wrote = true;
        }
        for number in changed_devices {
            let Some(index) = rack.devices().iter().position(|d| d.number == number) else {
                continue;
            };
            let entries: Vec<(usize, Vec<crate::automation::ClipEnvelope>)> = clip_maps
                .iter()
                .filter(|((device, _), _)| *device == number)
                .map(|((_, slot), envelopes)| (*slot, envelopes.clone()))
                .collect();
            let dev = rack.device_mut_at(index).expect("index in range");
            dev.clip_automation.clear();
            for (slot, envelopes) in entries {
                if !envelopes.is_empty() {
                    dev.clip_automation.insert(slot, envelopes);
                }
            }
        }
        Self::publish_clip_envelopes(rack, panel);
        self.quiet = Some(std::time::Instant::now());
        true
    }

    /// Build and publish the compile-time fill for an armed or running song pass: every unmuted
    /// device's live pattern fills the timeline gaps from the current song bar to the compile
    /// horizon. Returns whether the fill changed (and the compiled song was republished).
    fn set_song_fill(rack: &mut Rack) -> bool {
        let start_bar = (rack.song_runtime().playhead_tick() / u64::from(TICKS_PER_BAR)) as u32;
        let patterns = rack
            .devices()
            .iter()
            .filter(|device| !device.state.is_muted())
            .map(|device| (device.number, device.state.pattern()))
            .collect();
        let fill = crate::arrangement::RecordFill {
            start_bar,
            patterns,
        };
        if rack.record_fill() == Some(&fill) {
            return false;
        }
        rack.set_record_fill(Some(fill));
        rack.compile_song();
        true
    }

    fn clear_song_fill(rack: &mut Rack) {
        if rack.record_fill().is_some() {
            rack.set_record_fill(None);
            rack.compile_song();
        }
    }

    pub fn request_record(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        match panel.record.phase {
            Phase::Idle => {
                if !panel.record.targets.any() {
                    panel.record.targets.song = true;
                }
                let targets = panel.record.targets;
                let armed = self.armed_devices(rack, panel);
                if armed.is_empty() && !targets.song {
                    self.notice(panel, "ARM A TRACK");
                    return;
                }
                panel.record.phase = Phase::Armed;
                self.was_playing = rack.transport().is_playing();
                if !rack.transport().is_playing() {
                    rack.set_transport(crate::device::Transport::Playing);
                    self.was_playing = false;
                }
                if targets.song {
                    Self::set_song_fill(rack);
                }
            }
            Phase::Armed => {
                panel.record.phase = Phase::Idle;
                Self::clear_song_fill(rack);
                self.notice(panel, "RECORD CANCELLED");
            }
            Phase::Recording => {
                self.end_pass(rack, panel, TICKS_PER_BAR);
                panel.record.phase = Phase::Idle;
            }
        }
    }

    /// Flip the playback source to Song at the pass-start bar and make the renderer pick the new
    /// source up at that exact tick: a same-transport flip alone leaves its song clock stale.
    fn take_over_to_song(rack: &Rack, song_bar: u32) {
        let tick = u64::from(song_bar) * u64::from(TICKS_PER_BAR);
        let runtime = rack.song_runtime();
        runtime.set_source(crate::song::PlaybackSource::Song);
        runtime.request_seek(tick);
        runtime.publish_playhead(tick);
    }

    fn start_pass(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        let devices = self.armed_devices(rack, panel);
        let song_performance = panel.record.targets.song
            && matches!(
                rack.song_runtime().source(),
                crate::song::PlaybackSource::Song
            );
        if devices.is_empty()
            && !song_performance
            && !(panel.record.targets.song && panel.record.rack_auto)
        {
            panel.record.phase = Phase::Idle;
            return;
        }
        let clip_devices = self.clip_devices(rack, panel);
        let all_numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        let mut base = self.snapshot_banks(rack, &clip_devices);
        if panel.record.targets.song {
            base.arrangement = Some(rack.arrangement().clone());
        }
        base.clip_envelopes =
            Self::snapshot_clip_envelopes(rack, &all_numbers, panel.record.targets.clip);
        if self.session_base.is_none() {
            self.session_base = Some(base.clone());
        }
        self.pass_snapshot = Some(base.clone());
        self.pass_pushed = false;
        self.wrote = false;
        self.clip_wrote = false;
        self.passes = 0;
        self.pending.clear();
        self.song_pending.clear();
        self.pending_song_bar.clear();
        self.last_song_bank.clear();
        self.last_song_muted.clear();
        self.song_launch.clear();
        self.cleared_song_bars.clear();
        self.full_notified.clear();
        self.last_song_tick = rack.song_runtime().playhead_tick();
        self.last_song_bar = (self.last_song_tick / u64::from(TICKS_PER_BAR)) as u32;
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
        self.recorder.begin(rack);
        panel.record.phase = Phase::Recording;
        self.was_playing = true;
        if panel.record.targets.song {
            let bar = self.last_song_bar;
            let mut wrote_any = false;
            for index in 0..rack.devices().len() {
                let number = rack.devices()[index].number;
                let current = rack.devices()[index].bank.current();
                let muted = rack.devices()[index].state.is_muted();
                self.last_song_bank.insert(number, current);
                self.last_song_muted.insert(number, muted);
                if muted {
                    continue;
                }
                if rack.arrangement().placement_at(number, bar).is_some() {
                    continue;
                }
                if !self.wrote {
                    self.begin_write(panel, rack);
                    self.wrote = true;
                }
                let id = acid_core::bank::PatternBank::id_of(current);
                rack.arrangement_mut().record_launch(number, bar, id);
                wrote_any = true;
            }
            if wrote_any {
                self.publish_song(rack, panel);
            }
        }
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
        let arrangement = if panel.record.targets.song {
            Some(rack.arrangement().clone())
        } else {
            None
        };
        let all_numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        let clip_envelopes =
            Self::snapshot_clip_envelopes(rack, &all_numbers, panel.record.targets.clip);
        self.pass_snapshot = Some(RecordSnapshot {
            banks,
            arrangement,
            clip_envelopes,
        });
        self.pass_pushed = false;
        self.wrote = false;
        self.clip_wrote = false;
        self.pending.clear();
        self.cleared_song_bars.clear();
        self.full_notified.clear();
    }

    fn begin_write(&mut self, panel: &PanelState, rack: &mut Rack) {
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
        if matches!(panel.record.mode, RecordMode::Replace) {
            if panel.record.targets.clip {
                for working in self.working.values_mut() {
                    working.pattern = Pattern::empty_in(working.pattern.grid);
                }
            }
            if panel.record.targets.clip
                && let Some(base) = self.session_base.as_ref()
            {
                Self::restore_clip_snapshot(&base.clip_envelopes, rack);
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
                panel.pattern = std::sync::Arc::clone(&arc);
            }
            self.published_patterns.insert(number, arc);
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
            if panel.record.targets.clip {
                for number in self.working.keys().copied().collect::<Vec<_>>() {
                    let Some(working) = self.working.get_mut(&number) else {
                        continue;
                    };
                    let Some(device) = rack.device_by_number(number) else {
                        continue;
                    };
                    let kind = device.kind();
                    if let Some(pending) = self.pending.get_mut(&number)
                        && close_pending(kind, &mut working.pattern, pending, end_tick)
                    {
                        self.wrote = true;
                        self.clip_wrote = true;
                    }
                }
                if self.clip_wrote {
                    self.publish_working(rack, panel);
                }
            }
            if panel.record.targets.song {
                self.song_close_pending(rack, panel, self.last_song_bar, end_tick);
            }
        }
        self.working.clear();
        self.pending.clear();
        self.song_pending.clear();
        self.pending_song_bar.clear();
        self.song_launch.clear();
        self.cleared_song_bars.clear();
        self.last_song_bank.clear();
        self.last_song_muted.clear();
        self.pass_snapshot = None;
        self.session_base = None;
        self.pass_pushed = false;
        self.wrote = false;
        self.clip_wrote = false;
        self.passes = 0;
        Self::clear_song_fill(rack);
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
                    self.begin_write(panel, rack);
                    self.wrote = true;
                }
                if !self.wrote && !will_write {
                    continue;
                }
                let mut folded = event;
                folded.tick %= TICKS_PER_BAR;
                let (changed_now, full) = if let Some(working) = self.working.get_mut(&number) {
                    if !poly_note_fits(kind, &working.pattern, folded) {
                        (false, true)
                    } else {
                        let pending = self.pending.entry(number).or_default();
                        (
                            apply_note_event(kind, &mut working.pattern, pending, folded),
                            false,
                        )
                    }
                } else {
                    (false, false)
                };
                if full {
                    self.full_note_notice(panel, number);
                }
                if changed_now {
                    changed = true;
                    self.clip_wrote = true;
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
        let song_tick = rack.song_runtime().playhead_tick();
        let song_bar = (song_tick / u64::from(TICKS_PER_BAR)) as u32;
        let paused_pass = panel.record.phase == Phase::Recording
            && rack.transport() == crate::device::Transport::Paused;

        if panel.record.targets.song
            && matches!(panel.record.phase, Phase::Armed | Phase::Recording)
        {
            Self::set_song_fill(rack);
        }

        match panel.record.phase {
            Phase::Idle => {
                Self::clear_song_fill(rack);
            }
            Phase::Armed => {
                for device in rack.devices() {
                    while device.state.record_events.pop().is_some() {}
                }
                if !playing {
                    if self.was_playing {
                        panel.record.phase = Phase::Idle;
                        Self::clear_song_fill(rack);
                    }
                } else {
                    match source {
                        crate::song::PlaybackSource::Pattern => {
                            let fresh_start = !self.was_playing && position == 0;
                            let bar_wrap =
                                self.was_playing && position == 0 && self.last_position > 0;
                            if fresh_start || bar_wrap {
                                if panel.record.targets.song {
                                    Self::take_over_to_song(rack, song_bar);
                                }
                                self.start_pass(rack, panel);
                            }
                        }
                        crate::song::PlaybackSource::Song => {
                            let fresh_start = !self.was_playing
                                && song_tick.is_multiple_of(u64::from(TICKS_PER_BAR));
                            let bar_wrap = self.was_playing
                                && (song_bar != self.last_song_bar
                                    || song_tick < self.last_song_tick);
                            if fresh_start || bar_wrap {
                                self.start_pass(rack, panel);
                            }
                        }
                    }
                }
            }
            Phase::Recording => {
                if !playing {
                    if rack.transport() == crate::device::Transport::Stopped {
                        self.end_pass(rack, panel, TICKS_PER_BAR);
                    }
                } else {
                    match source {
                        crate::song::PlaybackSource::Pattern => {
                            let bar_wrap =
                                self.was_playing && position == 0 && self.last_position > 0;
                            if bar_wrap {
                                for number in self.working.keys().copied().collect::<Vec<_>>() {
                                    if let Some(working) = self.working.get_mut(&number)
                                        && let Some(device) = rack.device_by_number(number)
                                        && let Some(pending) = self.pending.get_mut(&number)
                                        && close_pending(
                                            device.kind(),
                                            &mut working.pattern,
                                            pending,
                                            TICKS_PER_BAR,
                                        )
                                    {
                                        self.wrote = true;
                                        self.clip_wrote = true;
                                    }
                                }
                                if self.clip_wrote {
                                    self.publish_working(rack, panel);
                                }
                                self.begin_next_pass(rack, panel);
                            }
                            self.apply_events(rack, panel);
                            self.sample_clip_automation(rack, panel, None);
                        }
                        crate::song::PlaybackSource::Song => {
                            self.pump_song(rack, panel, song_tick, song_bar);
                        }
                    }
                }
            }
        }
        if !paused_pass {
            self.was_playing = playing;
        }
        self.last_position = position;
        if !paused_pass {
            self.last_song_tick = song_tick;
            self.last_song_bar = song_bar;
        }
        rack.song_runtime().set_record_extend(
            panel.record.targets.song
                && matches!(panel.record.phase, Phase::Armed | Phase::Recording),
        );
        panel.record.undo_available = !self.undo.is_empty();
        if self
            .quiet
            .is_some_and(|at| at.elapsed() > std::time::Duration::from_millis(100))
        {
            self.quiet = None;
        }
    }

    fn publish_song(&mut self, rack: &mut Rack, panel: &mut PanelState) {
        let compiled = crate::arrangement::compile(rack.arrangement(), rack);
        rack.song_runtime().publish_compiled(compiled);
        panel.dirty = true;
        self.quiet = Some(std::time::Instant::now());
    }

    fn write_song_pattern(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        device: usize,
        id: crate::arrangement::ClipId,
        pattern: Pattern,
    ) {
        if rack
            .arrangement_mut()
            .set_owned_pattern(device, id, pattern)
        {
            self.publish_song(rack, panel);
        }
    }

    fn song_ensure_bar(
        &mut self,
        rack: &mut Rack,
        device: usize,
        bar: u32,
        replace: bool,
    ) -> Option<(crate::arrangement::ClipId, Pattern)> {
        let (grid, existing, existing_envelopes) = {
            let dev = rack.device_by_number(device)?;
            let current = *dev.state.pattern();
            let grid = current.grid;
            let mut existing_envelopes = None;
            let existing = rack
                .arrangement()
                .placement_at(device, bar)
                .and_then(|(_, p)| match p.clip {
                    crate::arrangement::ClipRef::Bank(id) => {
                        let index = acid_core::bank::PatternBank::index_of(id);
                        existing_envelopes = Some(dev.clip_envelopes(index).to_vec());
                        if dev.bank.current() == index {
                            Some(current)
                        } else {
                            Some(*dev.bank.get(index))
                        }
                    }
                    crate::arrangement::ClipRef::Owned(id) => {
                        let clip = rack
                            .arrangement()
                            .track(device)
                            .and_then(|track| track.clips.iter().find(|c| c.id == id));
                        existing_envelopes = clip.map(|c| c.envelopes.clone());
                        clip.map(|c| c.pattern)
                    }
                });
            (grid, existing, existing_envelopes)
        };
        let first_replace = replace && !self.cleared_song_bars.contains_key(&(device, bar));
        let (id, pattern) = if first_replace {
            rack.arrangement_mut().clear_bar(device, bar);
            let seed = Pattern::empty_in(grid);
            let id = rack.arrangement_mut().owned_bar(device, bar, seed);
            self.cleared_song_bars.insert((device, bar), ());
            (id, seed)
        } else {
            let seed = existing.unwrap_or_else(|| Pattern::empty_in(grid));
            let id = rack.arrangement_mut().owned_bar_with_envelopes(
                device,
                bar,
                seed,
                existing_envelopes.unwrap_or_default(),
            );
            let pattern = rack
                .arrangement()
                .owned_pattern(device, id)
                .copied()
                .unwrap_or(seed);
            (id, pattern)
        };
        Some((id, pattern))
    }

    fn song_close_pending(
        &mut self,
        rack: &mut Rack,
        panel: &mut PanelState,
        bar: u32,
        end_tick: u32,
    ) {
        let numbers: Vec<usize> = self.song_pending.keys().copied().collect();
        for number in numbers {
            let Some(mut pending) = self.song_pending.remove(&number) else {
                continue;
            };
            if pending.notes.is_empty() {
                continue;
            }
            let Some(index) = rack.devices().iter().position(|d| d.number == number) else {
                continue;
            };
            let kind = rack.devices()[index].kind();
            let clip_id = rack
                .arrangement()
                .placement_at(number, bar)
                .and_then(|(_, p)| match p.clip {
                    crate::arrangement::ClipRef::Owned(id) => Some(id),
                    _ => None,
                });
            if let Some(id) = clip_id {
                let mut pattern = rack
                    .arrangement()
                    .owned_pattern(number, id)
                    .copied()
                    .unwrap_or_else(|| {
                        Pattern::empty_in(rack.devices()[index].state.pattern().grid)
                    });
                if close_pending(kind, &mut pattern, &mut pending, end_tick) {
                    self.write_song_pattern(rack, panel, number, id, pattern);
                }
            }
        }
        self.pending_song_bar.retain(|_, b| *b != bar);
    }

    fn pump_song(&mut self, rack: &mut Rack, panel: &mut PanelState, song_tick: u64, bar: u32) {
        let loop_on = rack.arrangement().loop_on;
        let wrapped = loop_on && self.was_playing && song_tick < self.last_song_tick;
        let bar_changed = self.was_playing && bar != self.last_song_bar;
        if wrapped || bar_changed {
            self.song_close_pending(rack, panel, self.last_song_bar, TICKS_PER_BAR);
            if panel.record.targets.clip {
                for number in self.working.keys().copied().collect::<Vec<_>>() {
                    if let Some(working) = self.working.get_mut(&number)
                        && let Some(device) = rack.device_by_number(number)
                        && let Some(pending) = self.pending.get_mut(&number)
                        && close_pending(
                            device.kind(),
                            &mut working.pattern,
                            pending,
                            TICKS_PER_BAR,
                        )
                    {
                        self.wrote = true;
                        self.clip_wrote = true;
                    }
                }
                if self.clip_wrote {
                    self.publish_working(rack, panel);
                }
            }
            self.pending.clear();
            self.song_pending.clear();
            self.pending_song_bar.clear();
            if wrapped {
                self.begin_next_pass(rack, panel);
                self.passes = self.passes.saturating_add(1);
                if matches!(panel.record.mode, RecordMode::Replace) {
                    self.song_launch.clear();
                }
            }
            if panel.record.targets.song {
                let active: Vec<(usize, PatternId)> = self
                    .song_launch
                    .iter()
                    .map(|(device, launch)| (*device, launch.id))
                    .collect();
                for (device, id) in active {
                    if rack
                        .device_by_number(device)
                        .is_some_and(|device| device.state.is_muted())
                    {
                        if let Some(launch) = self.song_launch.remove(&device)
                            && launch.eager
                            && launch.target_bar >= bar
                            && rack.arrangement_mut().clear_bar(device, launch.target_bar)
                        {
                            self.publish_song(rack, panel);
                        }
                        continue;
                    }
                    if !self.wrote {
                        self.begin_write(panel, rack);
                        self.wrote = true;
                    }
                    rack.arrangement_mut().record_launch(device, bar, id);
                    if let Some(launch) = self.song_launch.get_mut(&device) {
                        launch.target_bar = bar;
                        launch.eager = false;
                    }
                    self.publish_song(rack, panel);
                }
                for index in 0..rack.devices().len() {
                    let number = rack.devices()[index].number;
                    let current = rack.devices()[index].bank.current();
                    let muted = rack.devices()[index].state.is_muted();
                    if muted || self.song_launch.contains_key(&number) {
                        continue;
                    }
                    if rack.arrangement().placement_at(number, bar).is_some() {
                        continue;
                    }
                    if !self.wrote {
                        self.begin_write(panel, rack);
                        self.wrote = true;
                    }
                    let id = acid_core::bank::PatternBank::id_of(current);
                    rack.arrangement_mut().record_launch(number, bar, id);
                    self.publish_song(rack, panel);
                }
            }
        }
        // Pattern switches during song record become linked launches at the next bar.
        if panel.record.targets.song {
            let target_bar = if song_tick.is_multiple_of(u64::from(TICKS_PER_BAR)) {
                bar
            } else {
                bar + 1
            };
            for index in 0..rack.devices().len() {
                let number = rack.devices()[index].number;
                let current = rack.devices()[index].bank.current();
                let muted = rack.devices()[index].state.is_muted();
                let previous_bank = self.last_song_bank.insert(number, current);
                let previous_muted = self.last_song_muted.insert(number, muted);
                if muted {
                    if let Some(launch) = self.song_launch.remove(&number)
                        && launch.eager
                        && launch.target_bar > bar
                        && rack.arrangement_mut().clear_bar(number, launch.target_bar)
                    {
                        self.publish_song(rack, panel);
                    }
                    continue;
                }
                let bank_changed = previous_bank.is_none_or(|last| last != current);
                let became_audible = previous_muted.is_none_or(|was| was);
                if bank_changed || became_audible {
                    if !self.wrote {
                        self.begin_write(panel, rack);
                        self.wrote = true;
                    }
                    let id = acid_core::bank::PatternBank::id_of(current);
                    let end_bar = rack
                        .arrangement()
                        .end_bar()
                        .max(target_bar.saturating_add(1));
                    rack.arrangement_mut()
                        .clear_bars(number, target_bar, end_bar);
                    rack.arrangement_mut().record_launch(number, target_bar, id);
                    self.song_launch.insert(
                        number,
                        SongLaunch {
                            id,
                            target_bar,
                            eager: target_bar > bar,
                        },
                    );
                    self.publish_song(rack, panel);
                }
            }
        }
        let target_clip = panel.record.targets.clip;
        let target_song = panel.record.targets.song;
        for index in 0..rack.devices().len() {
            let number = rack.devices()[index].number;
            let kind = rack.devices()[index].kind();
            let mut events = Vec::new();
            while let Some(event) = rack.devices()[index].state.record_events.pop() {
                events.push(event);
            }
            if events.is_empty() || !panel.record.arms_for(number).note {
                continue;
            }
            for event in events {
                if target_clip && self.working.contains_key(&number) {
                    let will = event.on
                        || self
                            .pending
                            .get(&number)
                            .is_some_and(|p| p.contains(event.note));
                    if will && !self.wrote {
                        self.begin_write(panel, rack);
                        self.wrote = true;
                    }
                    if self.wrote || will {
                        let mut folded = event;
                        folded.tick %= TICKS_PER_BAR;
                        let (changed, full) = if let Some(working) = self.working.get_mut(&number) {
                            if !poly_note_fits(kind, &working.pattern, folded) {
                                (false, true)
                            } else {
                                let pending = self.pending.entry(number).or_default();
                                (
                                    apply_note_event(kind, &mut working.pattern, pending, folded),
                                    false,
                                )
                            }
                        } else {
                            (false, false)
                        };
                        if full {
                            self.full_note_notice(panel, number);
                        }
                        if changed {
                            self.clip_wrote = true;
                            self.publish_working(rack, panel);
                        }
                    }
                }
                if target_song {
                    let event_bar = event.tick / TICKS_PER_BAR;
                    if event.on {
                        if !self.wrote {
                            self.begin_write(panel, rack);
                            self.wrote = true;
                        }
                        let replace = matches!(panel.record.mode, RecordMode::Replace);
                        if let Some((id, mut pattern)) =
                            self.song_ensure_bar(rack, number, event_bar, replace)
                        {
                            let mut folded = event;
                            folded.tick %= TICKS_PER_BAR;
                            let changed = if !poly_note_fits(kind, &pattern, folded) {
                                self.full_note_notice(panel, number);
                                false
                            } else {
                                let pending = self.song_pending.entry(number).or_default();
                                apply_note_event(kind, &mut pattern, pending, folded)
                            };
                            if changed {
                                self.write_song_pattern(rack, panel, number, id, pattern);
                                self.pending_song_bar
                                    .insert((number, event.note), event_bar);
                            }
                        }
                    } else if self
                        .song_pending
                        .get(&number)
                        .is_some_and(|p| p.contains(event.note))
                    {
                        if !self.wrote {
                            self.begin_write(panel, rack);
                            self.wrote = true;
                        }
                        let pbar = self
                            .pending_song_bar
                            .get(&(number, event.note))
                            .copied()
                            .unwrap_or(event_bar);
                        let clip_id = rack.arrangement().placement_at(number, pbar).and_then(
                            |(_, p)| match p.clip {
                                crate::arrangement::ClipRef::Owned(id) => Some(id),
                                _ => None,
                            },
                        );
                        if let Some(id) = clip_id {
                            let mut pattern = rack
                                .arrangement()
                                .owned_pattern(number, id)
                                .copied()
                                .unwrap_or_else(|| {
                                    Pattern::empty_in(rack.devices()[index].state.pattern().grid)
                                });
                            let mut folded = event;
                            folded.tick %= TICKS_PER_BAR;
                            let changed = if !poly_note_fits(kind, &pattern, folded) {
                                self.full_note_notice(panel, number);
                                false
                            } else {
                                let pending = self.song_pending.entry(number).or_default();
                                apply_note_event(kind, &mut pattern, pending, folded)
                            };
                            if changed {
                                self.write_song_pattern(rack, panel, number, id, pattern);
                            }
                        }
                        self.pending_song_bar.remove(&(number, event.note));
                    }
                }
            }
        }
        let numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
        let mut arrangement = rack.arrangement().clone();
        let auto_changed = self.recorder.sample(
            rack,
            &mut arrangement,
            &panel.record,
            song_tick as u32,
            &numbers,
        );
        if auto_changed {
            if !self.wrote {
                self.begin_write(panel, rack);
                self.wrote = true;
            }
            *rack.arrangement_mut() = arrangement;
            rack.arrangement_mut().sanitize(&numbers);
            self.publish_song(rack, panel);
        }
        self.sample_clip_automation(rack, panel, Some(song_tick as u32));
    }

    fn restore(&mut self, snapshot: &RecordSnapshot, rack: &mut Rack, panel: &mut PanelState) {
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
                    panel.pattern = std::sync::Arc::clone(&arc);
                }
                self.published_patterns.insert(bank.device, arc);
            }
        }
        if let Some(arrangement) = &snapshot.arrangement {
            *rack.arrangement_mut() = arrangement.clone();
            let numbers: Vec<usize> = rack.devices().iter().map(|d| d.number).collect();
            rack.arrangement_mut().sanitize(&numbers);
        }
        Self::restore_clip_snapshot(&snapshot.clip_envelopes, rack);
        rack.compile_song();
        rack.publish_clip_envelopes();
        panel.dirty = true;
        self.quiet = Some(std::time::Instant::now());
    }

    /// Drop the last recorded pass (or cancel the one in flight). Answers whether anything was undone.
    pub fn undo_last_record(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool {
        if panel.record.phase == Phase::Recording {
            let snapshot = self
                .pass_snapshot
                .clone()
                .or_else(|| self.session_base.clone());
            self.working.clear();
            self.pending.clear();
            self.song_pending.clear();
            self.pending_song_bar.clear();
            self.song_launch.clear();
            self.cleared_song_bars.clear();
            self.pass_snapshot = None;
            if self.pass_pushed {
                self.undo.pop();
            }
            self.session_base = None;
            self.pass_pushed = false;
            self.wrote = false;
            Self::clear_song_fill(rack);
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
