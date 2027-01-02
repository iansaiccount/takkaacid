//! The song timeline face: lanes of pattern clips over bars, a ruler with loop markers and the
//! playhead, and the source/loop controls on its header.

use std::sync::Arc;

use eframe::egui::{Align2, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::arrangement::{Arrangement, Placement, TICKS_PER_BAR, ticks_per_cell};
use crate::automation::AutomationTarget;
use crate::device::Rack;
use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::song::PlaybackSource;

use super::{PanelState, layout, text, theme, tips};

const HEADER_H: f32 = 46.0;
const RULER_H: f32 = 20.0;
const BAND_H: f32 = 32.0;
const RACK_H: f32 = 26.0;
const AUTO_PANEL_H: f32 = 88.0;
const PICKER_COLS: usize = 5;
const PICKER_HEADER_H: f32 = 26.0;
const PICKER_KEY_H: f32 = 18.0;
const PICKER_GAP: f32 = 4.0;
const PICKER_PAD: f32 = 6.0;
const AUTO_LIST_HEAD_H: f32 = 24.0;
const AUTO_ROW_STRIDE: f32 = 20.0;
const AUTO_PANEL_HEAD_H: f32 = 26.0;
const AUTO_KEY_H: f32 = 20.0;
const AUTO_CURVE_W: f32 = 56.0;
const AUTO_DELETE_POINT_W: f32 = 44.0;
const AUTO_MAX_W: f32 = 44.0;
const AUTO_TRACK_W: f32 = 52.0;
const SCROLLBAR_W: f32 = 3.0;
const SCROLLBAR_PAD: f32 = 1.0;
const SCROLLBAR_MIN_H: f32 = 8.0;
const PAD: f32 = 6.0;
const LABEL_W: f32 = 150.0;
const BAR_W: f32 = 56.0;
pub const LOOP_HANDLE_W: f32 = 10.0;
const KEY_GAP: f32 = 4.0;
const KEY_PAD: f32 = 3.0;
const SOURCE_W: f32 = 86.0;
const LOOP_W: f32 = 62.0;
const READOUT_W: f32 = 110.0;
const DELETE_W: f32 = 70.0;
const PLACE_W: f32 = 70.0;
const CAPTURE_W: f32 = 68.0;
const UNIQUE_W: f32 = 92.0;
const DUP_W: f32 = 50.0;
const SPLIT_W: f32 = 58.0;
const UNDO_EDIT_W: f32 = 52.0;
const EDIT_W: f32 = 48.0;
const FOLLOW_W: f32 = 64.0;
const BACK_W: f32 = 56.0;
const STRIP_H: f32 = 26.0;
const PLACE_OFFSET: f32 = DELETE_W + KEY_GAP;
const CAPTURE_OFFSET: f32 = PLACE_OFFSET + PLACE_W + KEY_GAP;
const UNIQUE_OFFSET: f32 = CAPTURE_OFFSET + CAPTURE_W + KEY_GAP;
const DUP_OFFSET: f32 = UNIQUE_OFFSET + UNIQUE_W + KEY_GAP;
const SPLIT_OFFSET: f32 = DUP_OFFSET + DUP_W + KEY_GAP;
const UNDO_EDIT_OFFSET: f32 = SPLIT_OFFSET + SPLIT_W + KEY_GAP;
const UNDO_REC_W: f32 = 78.0;
const MODE_W: f32 = 68.0;
const CLIP_W: f32 = 52.0;
const SONG_W: f32 = 52.0;
const SNAP_W: f32 = 52.0;
const TOUCH_W: f32 = 64.0;
const LANE_W: f32 = 50.0;
const ENV_W: f32 = 48.0;
const MODE_OFFSET: f32 = UNDO_REC_W + KEY_GAP;
const CLIP_OFFSET: f32 = MODE_OFFSET + MODE_W + KEY_GAP;
const SONG_OFFSET: f32 = CLIP_OFFSET + CLIP_W + KEY_GAP;
const SNAP_OFFSET: f32 = SONG_OFFSET + SONG_W + KEY_GAP;
const TOUCH_OFFSET: f32 = SNAP_OFFSET + SNAP_W + KEY_GAP;
const LANE_OFFSET: f32 = TOUCH_OFFSET + TOUCH_W + KEY_GAP;
const ENV_OFFSET: f32 = LANE_OFFSET + LANE_W + KEY_GAP;

/// One device row on the timeline face, filled by `main` from the rack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneMirror {
    pub device: usize,
    pub name: String,
    pub current: acid_core::pattern::PatternId,
    pub scheme: crate::device::Scheme,
    pub kind: crate::device::DeviceKind,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LoopEdge {
    Start,
    End,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ClipDrag {
    pub device: usize,
    pub index: usize,
    pub edge: bool,
    pub origin_x: f32,
    pub origin_bar: u32,
    pub origin_bars: u32,
}

/// The timeline face's view state: the top half is mirrored from `main`, the rest is the panel's
/// selection, scroll and in-flight drags.
#[derive(Clone)]
pub struct View {
    pub arrangement: Arc<Arrangement>,
    pub source: PlaybackSource,
    pub playing: bool,
    pub playhead_tick: u64,
    pub lanes: Vec<LaneMirror>,
    pub selected_device: Option<usize>,
    pub selected_bar: u32,
    pub scroll_bar: u32,
    pub scroll_accum: f32,
    pub lane_scroll: usize,
    pub lane_scroll_accum: f32,
    pub env_scroll: usize,
    pub env_scroll_accum: f32,
    pub auto_max: bool,
    lane_scroll_seen: usize,
    env_scroll_seen: usize,
    /// Refit the selected row into the window on the next draw: set when `MAX` changes the row count.
    refit_rows: bool,
    pub selected_placement: Option<(usize, usize)>,
    pub loop_drag: Option<LoopEdge>,
    pub clip_drag: Option<ClipDrag>,
    pub selected_rack: bool,
    pub selected_lane: usize,
    pub selected_point: Option<usize>,
    pub picker_open: bool,
    pub env_view: bool,
    pub env_lane: usize,
    pub env_point: Option<usize>,
    pub env_picker_open: bool,
    pub clip_envs: Vec<crate::automation::ClipEnvelope>,
    pub clip_grid: Option<acid_core::pattern::Grid>,
    pub follow: bool,
}

impl View {
    /// Change `MAX`, asking the next draw to refit the selected row for the new visible row count.
    pub fn set_auto_max(&mut self, max: bool) {
        if self.auto_max != max {
            self.auto_max = max;
            self.refit_rows = true;
        }
    }

    /// Follow a device selected outside the lane grid: clear RACK and reset the lane selection/scroll when the
    /// device changes, keeping the clip placement when the device is already the selected track.
    pub fn select_device(&mut self, number: usize) {
        let changed = self.selected_device != Some(number);
        self.selected_device = Some(number);
        self.selected_rack = false;
        if changed {
            self.selected_placement = None;
            self.selected_lane = 0;
            self.selected_point = None;
            self.lane_scroll = 0;
            self.lane_scroll_accum = 0.0;
            self.lane_scroll_seen = 0;
            self.env_lane = 0;
            self.env_point = None;
            self.env_scroll = 0;
            self.env_scroll_accum = 0.0;
            self.env_scroll_seen = 0;
        }
    }

    /// Make `owner` the automation editor's owner (`None` = RACK) with the shared lane/point/scroll reset.
    pub fn show_owner(&mut self, owner: Option<usize>) {
        match owner {
            Some(number) => {
                self.selected_device = Some(number);
                self.selected_rack = false;
            }
            None => self.selected_rack = true,
        }
        self.selected_placement = None;
        self.selected_point = None;
        self.selected_lane = 0;
        self.lane_scroll = 0;
        self.lane_scroll_accum = 0.0;
        self.lane_scroll_seen = 0;
    }
}

impl Default for View {
    fn default() -> Self {
        Self {
            arrangement: Arc::default(),
            source: PlaybackSource::default(),
            playing: false,
            playhead_tick: 0,
            lanes: Vec::new(),
            selected_device: None,
            selected_bar: 0,
            scroll_bar: 0,
            scroll_accum: 0.0,
            lane_scroll: 0,
            lane_scroll_accum: 0.0,
            env_scroll: 0,
            env_scroll_accum: 0.0,
            auto_max: false,
            lane_scroll_seen: 0,
            env_scroll_seen: 0,
            refit_rows: false,
            selected_placement: None,
            loop_drag: None,
            clip_drag: None,
            selected_rack: false,
            selected_lane: 0,
            selected_point: None,
            picker_open: false,
            env_view: false,
            env_lane: 0,
            env_point: None,
            env_picker_open: false,
            clip_envs: Vec::new(),
            clip_grid: None,
            follow: true,
        }
    }
}

/// The bar editor strip's small mirror for the face: which bar is open while the machine's
/// editor is in front.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct BarEditView {
    pub device: usize,
    pub bar: u32,
}

/// What the timeline face asks `main` to do.
#[derive(Clone, PartialEq, Debug)]
pub enum Request {
    Seek(u64),
    SetSource(PlaybackSource),
    ToggleLoop,
    SetLoop {
        start: u32,
        end: u32,
    },
    Place {
        device: usize,
        bar: u32,
    },
    Move {
        device: usize,
        index: usize,
        to_bar: u32,
    },
    Resize {
        device: usize,
        index: usize,
        bars: u32,
    },
    Delete {
        device: usize,
        index: usize,
    },
    /// Pop the last record pass (main owns the controller).
    UndoRecord,
    UndoEdit,
    OpenBar {
        device: usize,
        bar: u32,
    },
    CloseBar,
    NavigateBar(i8),
    Split {
        device: usize,
        bar: u32,
    },
    Duplicate {
        device: usize,
        index: usize,
    },
    MakeUnique {
        device: usize,
        bar: u32,
    },
    CapturePattern {
        device: usize,
        bar: u32,
    },
    AddLane {
        device: Option<usize>,
        target: crate::automation::AutomationTarget,
    },
    DeleteLane {
        device: Option<usize>,
        index: usize,
    },
    ToggleLane {
        device: Option<usize>,
        index: usize,
    },
    AddPoint {
        device: Option<usize>,
        lane: usize,
        tick: u32,
        value: f32,
    },
    MovePoint {
        device: Option<usize>,
        lane: usize,
        point: usize,
        tick: u32,
        value: f32,
    },
    DeletePoint {
        device: Option<usize>,
        lane: usize,
        point: usize,
    },
    CycleCurve {
        device: Option<usize>,
        lane: usize,
        point: usize,
    },
    SetAutoMode(crate::automation::AutoMode),
    SetSnap(bool),
    AddClipLane {
        device: usize,
        bar: u32,
        target: crate::automation::AutomationTarget,
    },
    DeleteClipLane {
        device: usize,
        bar: u32,
        index: usize,
    },
    ToggleClipLane {
        device: usize,
        bar: u32,
        index: usize,
    },
    AddClipPoint {
        device: usize,
        bar: u32,
        lane: usize,
        tick: u32,
        value: f32,
    },
    MoveClipPoint {
        device: usize,
        bar: u32,
        lane: usize,
        point: usize,
        tick: u32,
        value: f32,
    },
    DeleteClipPoint {
        device: usize,
        bar: u32,
        lane: usize,
        point: usize,
    },
    CycleClipCurve {
        device: usize,
        bar: u32,
        lane: usize,
        point: usize,
    },
    SetClipEnvView(bool),
}

/// Copy the rack's arrangement, source, playhead and lane list into the panel view without
/// clobbering the panel's selection, scroll or dragging state.
pub fn mirror(rack: &Rack, view: &mut View) {
    if view.arrangement.as_ref() != rack.arrangement() {
        view.arrangement = Arc::new(rack.arrangement().clone());
    }
    view.source = rack.song_runtime().source();
    view.playing = rack.transport().is_playing();
    view.playhead_tick = rack.song_runtime().playhead_tick();
    view.lanes = rack
        .devices()
        .iter()
        .map(|device| LaneMirror {
            device: device.number,
            name: device.name.clone(),
            current: acid_core::bank::PatternBank::id_of(device.bank.current()),
            scheme: device.scheme,
            kind: device.kind(),
        })
        .collect();
    if let Some(selected) = view.selected_device
        && !view.lanes.iter().any(|lane| lane.device == selected)
    {
        view.selected_device = view.lanes.first().map(|lane| lane.device);
        view.selected_placement = None;
    }
    if view.selected_device.is_none() {
        view.selected_device = view.lanes.first().map(|lane| lane.device);
    }
    view.clip_envs.clear();
    view.clip_grid = None;
    if let Some(device) = view.selected_device
        && let Some((_, placement)) = rack.arrangement().placement_at(device, view.selected_bar)
        && let Some(index) = rack.devices().iter().position(|d| d.number == device)
    {
        let dev = &rack.devices()[index];
        match placement.clip {
            crate::arrangement::ClipRef::Bank(id) => {
                let slot = acid_core::bank::PatternBank::index_of(id);
                view.clip_envs = dev.clip_envelopes(slot).to_vec();
                let pattern = if dev.bank.current() == slot {
                    *dev.state.pattern()
                } else {
                    *dev.bank.get(slot)
                };
                view.clip_grid = Some(pattern.grid);
            }
            crate::arrangement::ClipRef::Owned(id) => {
                if let Some(track) = rack.arrangement().track(device)
                    && let Some(clip) = track.clips.iter().find(|c| c.id == id)
                {
                    view.clip_envs = clip.envelopes.clone();
                    view.clip_grid = Some(clip.pattern.grid);
                }
            }
        }
    }
    // Scrolling is the player's view position, not a slave of the selected bar: leave `scroll_bar` alone here so a
    // wheel scroll survives the next frame's mirror refresh.
    if let Some((device, index)) = view.selected_placement
        && rack
            .arrangement()
            .track(device)
            .is_none_or(|track| index >= track.placements.len())
    {
        view.selected_placement = None;
    }
    let owner = if view.selected_rack {
        None
    } else {
        view.selected_device
    };
    let lanes = match owner {
        Some(device) => rack
            .arrangement()
            .track(device)
            .map(|track| track.automation.as_slice())
            .unwrap_or(&[]),
        None => rack.arrangement().rack_automation.as_slice(),
    };
    if lanes.is_empty() {
        view.selected_lane = 0;
        view.selected_point = None;
        view.lane_scroll = 0;
        view.lane_scroll_accum = 0.0;
    } else {
        view.selected_lane = view.selected_lane.min(lanes.len() - 1);
        view.lane_scroll = view.lane_scroll.min(lanes.len() - 1);
        if let Some(point) = view.selected_point
            && point >= lanes[view.selected_lane].points.len()
        {
            view.selected_point = None;
        }
    }
    if view.clip_envs.is_empty() {
        view.env_lane = 0;
        view.env_point = None;
        view.env_scroll = 0;
        view.env_scroll_accum = 0.0;
    } else {
        view.env_lane = view.env_lane.min(view.clip_envs.len() - 1);
        view.env_scroll = view.env_scroll.min(view.clip_envs.len() - 1);
        if let Some(point) = view.env_point
            && point >= view.clip_envs[view.env_lane].points.len()
        {
            view.env_point = None;
        }
    }
    if view.auto_max && !auto_editor_open(view, rack.arrangement()) {
        view.set_auto_max(false);
    }
}

fn publish(rack: &mut Rack, panel: &mut PanelState) {
    rack.publish_clip_envelopes();
    rack.compile_song();
    mirror(rack, &mut panel.timeline_view);
    panel.dirty = true;
}

/// Apply one timeline request. A refusal leaves state and history untouched.
pub fn apply(rack: &mut Rack, panel: &mut PanelState, request: Request) -> bool {
    match request {
        Request::Seek(tick) => {
            rack.song_runtime().request_seek(tick);
            rack.song_runtime().publish_playhead(tick);
            panel.timeline_view.playhead_tick = tick;
            panel.timeline_view.selected_bar = (tick / u64::from(TICKS_PER_BAR)) as u32;
            true
        }
        Request::SetSource(source) => {
            if rack.song_runtime().source() == source {
                return false;
            }
            rack.set_transport(crate::device::Transport::Stopped);
            rack.song_runtime().set_source(source);
            rack.song_runtime().set_finished(false);
            let tick = u64::from(rack.arrangement().loop_in) * u64::from(TICKS_PER_BAR);
            let tick = if rack.arrangement().loop_on { tick } else { 0 };
            rack.song_runtime().request_seek(tick);
            rack.song_runtime().publish_playhead(tick);
            panel.timeline_view.source = source;
            panel.timeline_view.playing = false;
            panel.timeline_view.playhead_tick = tick;
            true
        }
        Request::ToggleLoop => {
            rack.arrangement_mut().loop_on = !rack.arrangement().loop_on;
            rack.arrangement_mut().tidy();
            publish(rack, panel);
            true
        }
        Request::SetLoop { start, end } => {
            let arrangement = rack.arrangement_mut();
            arrangement.loop_in = start;
            arrangement.loop_out = end.max(start.saturating_add(1));
            arrangement.loop_on = true;
            arrangement.tidy();
            publish(rack, panel);
            true
        }
        // Clip operations live in `SongEdit::apply_clip`, which owns their undo snapshots. A
        // caller that bypasses `SongEdit` gets a refusal here rather than a second implementation.
        Request::Place { .. }
        | Request::Move { .. }
        | Request::Resize { .. }
        | Request::Delete { .. } => false,
        Request::UndoRecord => false,
        Request::UndoEdit
        | Request::OpenBar { .. }
        | Request::CloseBar
        | Request::NavigateBar(_)
        | Request::Split { .. }
        | Request::Duplicate { .. }
        | Request::MakeUnique { .. }
        | Request::CapturePattern { .. }
        | Request::AddLane { .. }
        | Request::DeleteLane { .. }
        | Request::ToggleLane { .. }
        | Request::AddPoint { .. }
        | Request::MovePoint { .. }
        | Request::DeletePoint { .. }
        | Request::CycleCurve { .. }
        | Request::SetAutoMode(_)
        | Request::SetSnap(_)
        | Request::AddClipLane { .. }
        | Request::DeleteClipLane { .. }
        | Request::ToggleClipLane { .. }
        | Request::AddClipPoint { .. }
        | Request::MoveClipPoint { .. }
        | Request::DeleteClipPoint { .. }
        | Request::CycleClipCurve { .. }
        | Request::SetClipEnvView(_) => false,
    }
}

/// The song face's area, delegated to the panel layout.
pub fn timeline_area(layout: &layout::PanelLayout) -> Rect {
    layout::timeline_area(layout)
}

fn inner(area: Rect, s: f32) -> Rect {
    let pad = (PAD * s)
        .min(area.width().min(area.height()) * 0.1)
        .max(0.0);
    area.shrink(pad)
}

pub fn header_rect(area: Rect, s: f32) -> Rect {
    let inner = inner(area, s);
    let height = (HEADER_H * s).min(inner.height() * 0.3).max(0.0);
    Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.top() + height))
}

pub fn ruler_rect(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    let inner = inner(area, s);
    let height = (RULER_H * s).min(inner.height() * 0.15).max(0.0);
    Rect::from_min_max(
        Pos2::new(inner.left(), header.bottom()),
        Pos2::new(inner.right(), header.bottom() + height),
    )
}

pub fn band_rect(area: Rect, s: f32) -> Rect {
    let inner = inner(area, s);
    let height = (BAND_H * s).min(inner.height() * 0.2).max(0.0);
    Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - height), inner.max)
}

pub fn lanes_rect(area: Rect, s: f32) -> Rect {
    let ruler = ruler_rect(area, s);
    let rack = rack_row_rect(area, s);
    let inner = inner(area, s);
    Rect::from_min_max(
        Pos2::new(inner.left(), ruler.bottom()),
        Pos2::new(inner.right(), rack.top().max(ruler.bottom())),
    )
}

fn key_height(header: Rect, s: f32) -> f32 {
    (header.height() - 2.0 * KEY_PAD * s).max(1.0)
}

fn key_rect(x: f32, header: Rect, s: f32, width: f32) -> Rect {
    let h = key_height(header, s);
    Rect::from_min_size(Pos2::new(x, header.top() + KEY_PAD * s), vec2(width * s, h))
}

pub fn source_cell(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    key_rect(header.left(), header, s, SOURCE_W)
}

pub fn loop_cell(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    let source = source_cell(area, s);
    key_rect(source.right() + KEY_GAP * s, header, s, LOOP_W)
}

pub fn bar_readout(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    let loop_rect = loop_cell(area, s);
    let left = loop_rect.right() + KEY_GAP * s;
    let right = (left + READOUT_W * s).min(header.right());
    Rect::from_min_max(
        Pos2::new(left, header.top() + KEY_PAD * s),
        Pos2::new(right, header.bottom() - KEY_PAD * s),
    )
}

fn band_key(area: Rect, s: f32, offset: f32, width: f32) -> Rect {
    let band = band_rect(area, s);
    let height = (band.height() - 2.0 * KEY_PAD * s).max(1.0);
    let right = band.right() - offset * s;
    Rect::from_min_size(
        Pos2::new(right - width * s, band.top() + KEY_PAD * s),
        vec2(width * s, height),
    )
}

pub fn delete_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, 0.0, DELETE_W)
}

pub fn place_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, PLACE_OFFSET, PLACE_W)
}

pub fn capture_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, CAPTURE_OFFSET, CAPTURE_W)
}

pub fn make_unique_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, UNIQUE_OFFSET, UNIQUE_W)
}

pub fn duplicate_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, DUP_OFFSET, DUP_W)
}

pub fn split_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, SPLIT_OFFSET, SPLIT_W)
}

pub fn undo_edit_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, UNDO_EDIT_OFFSET, UNDO_EDIT_W)
}

pub fn edit_cell(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    let readout = bar_readout(area, s);
    key_rect(readout.right() + KEY_GAP * s, header, s, EDIT_W)
}

pub fn follow_cell(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    key_rect(
        edit_cell(area, s).right() + KEY_GAP * s,
        header,
        s,
        FOLLOW_W,
    )
}

pub fn bar_strip_rect(area: Rect, s: f32) -> Rect {
    let inner = inner(area, s);
    let height = (STRIP_H * s).min(inner.height() * 0.2).max(0.0);
    Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.top() + height))
}

pub fn back_cell(area: Rect, s: f32) -> Rect {
    let strip = bar_strip_rect(area, s);
    let width = (BACK_W * s).min(strip.width());
    Rect::from_min_max(
        Pos2::new(strip.right() - width, strip.top() + KEY_PAD * s),
        Pos2::new(strip.right(), strip.bottom() - KEY_PAD * s),
    )
}

fn right_header_key(header: Rect, s: f32, offset: f32, width: f32) -> Rect {
    let right = header.right() - offset * s;
    key_rect(right - width * s, header, s, width)
}

pub fn undo_rec_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, 0.0, UNDO_REC_W)
}

pub fn mode_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, MODE_OFFSET, MODE_W)
}

pub fn clip_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, CLIP_OFFSET, CLIP_W)
}

pub fn song_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, SONG_OFFSET, SONG_W)
}

pub fn snap_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, SNAP_OFFSET, SNAP_W)
}

pub fn touch_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, TOUCH_OFFSET, TOUCH_W)
}

pub fn lane_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, LANE_OFFSET, LANE_W)
}

pub fn env_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, ENV_OFFSET, ENV_W)
}

pub fn rack_row_rect(area: Rect, s: f32) -> Rect {
    let band = band_rect(area, s);
    let inner = inner(area, s);
    let height = (RACK_H * s)
        .min((band.top() - inner.top()).max(0.0))
        .max(1.0);
    Rect::from_min_max(
        Pos2::new(inner.left(), band.top() - height),
        Pos2::new(inner.right(), band.top()),
    )
}

pub fn rack_auto_cell(area: Rect, s: f32) -> Rect {
    let row = rack_row_rect(area, s);
    let w = 36.0 * s;
    let h = (row.height() - 4.0 * s).max(1.0);
    let right = row.left() + label_width(s) - 2.0 * s;
    Rect::from_min_size(Pos2::new(right - w, row.center().y - h * 0.5), vec2(w, h))
}

pub fn tracks_rect(area: Rect, s: f32, auto_open: bool, max: bool) -> Rect {
    let lanes = lanes_rect(area, s);
    if !auto_open {
        return lanes;
    }
    if max {
        return Rect::from_min_max(lanes.min, Pos2::new(lanes.right(), lanes.top()));
    }
    let bottom = (lanes.bottom() - AUTO_PANEL_H * s).max(lanes.top());
    Rect::from_min_max(lanes.min, Pos2::new(lanes.right(), bottom))
}

pub fn auto_panel_rect(area: Rect, s: f32, max: bool) -> Rect {
    let lanes = lanes_rect(area, s);
    if max {
        return lanes;
    }
    let height = (AUTO_PANEL_H * s).min(lanes.height()).max(0.0);
    Rect::from_min_max(Pos2::new(lanes.left(), lanes.bottom() - height), lanes.max)
}

pub fn auto_list_rect(area: Rect, s: f32, max: bool) -> Rect {
    let panel = auto_panel_rect(area, s, max);
    let width = (220.0 * s).min(panel.width() * 0.4);
    Rect::from_min_max(panel.min, Pos2::new(panel.left() + width, panel.bottom()))
}

pub fn auto_lane_row_rect(area: Rect, s: f32, index: usize, max: bool) -> Rect {
    let list = auto_list_rect(area, s, max);
    let top = list.top() + (AUTO_LIST_HEAD_H + index as f32 * AUTO_ROW_STRIDE) * s;
    let height = (18.0 * s).min((list.bottom() - top).max(0.0));
    Rect::from_min_max(
        Pos2::new(list.left() + 4.0 * s, top),
        Pos2::new(list.right() - 4.0 * s, top + height),
    )
}

pub fn auto_lane_on_cell(area: Rect, s: f32, index: usize, max: bool) -> Rect {
    let row = auto_lane_row_rect(area, s, index, max);
    let w = 30.0 * s;
    Rect::from_min_size(
        row.min + vec2(2.0 * s, 2.0 * s),
        vec2(w, (row.height() - 4.0 * s).max(1.0)),
    )
}

pub fn auto_lane_delete_cell(area: Rect, s: f32, index: usize, max: bool) -> Rect {
    let row = auto_lane_row_rect(area, s, index, max);
    let w = 20.0 * s;
    Rect::from_min_size(
        Pos2::new(row.left() + 34.0 * s, row.top() + 2.0 * s),
        vec2(w, (row.height() - 4.0 * s).max(1.0)),
    )
}

pub fn auto_strip_rect(area: Rect, s: f32, max: bool) -> Rect {
    let panel = auto_panel_rect(area, s, max);
    let list = auto_list_rect(area, s, max);
    Rect::from_min_max(
        Pos2::new(list.right() + 4.0 * s, panel.top() + AUTO_PANEL_HEAD_H * s),
        Pos2::new(panel.right() - 4.0 * s, panel.bottom() - 4.0 * s),
    )
}

pub fn auto_curve_cell(area: Rect, s: f32, max: bool) -> Rect {
    let panel = auto_panel_rect(area, s, max);
    let w = AUTO_CURVE_W * s;
    let h = (AUTO_KEY_H * s).min(panel.height());
    Rect::from_min_size(
        Pos2::new(panel.right() - 4.0 * s - w, panel.top() + 3.0 * s),
        vec2(w, h),
    )
}

pub fn auto_delete_point_cell(area: Rect, s: f32, max: bool) -> Rect {
    let curve = auto_curve_cell(area, s, max);
    let w = AUTO_DELETE_POINT_W * s;
    Rect::from_min_size(
        Pos2::new(curve.left() - KEY_GAP * s - w, curve.top()),
        vec2(w, curve.height()),
    )
}

pub fn auto_max_cell(area: Rect, s: f32, max: bool) -> Rect {
    let delete = auto_delete_point_cell(area, s, max);
    let w = AUTO_MAX_W * s;
    Rect::from_min_size(
        Pos2::new(delete.left() - KEY_GAP * s - w, delete.top()),
        vec2(w, delete.height()),
    )
}

pub fn auto_track_cell(area: Rect, s: f32, max: bool) -> Rect {
    let max_rect = auto_max_cell(area, s, max);
    let w = AUTO_TRACK_W * s;
    Rect::from_min_size(
        Pos2::new(max_rect.left() - KEY_GAP * s - w, max_rect.top()),
        vec2(w, max_rect.height()),
    )
}

fn picker_card_rect(area: Rect, s: f32, total: usize) -> Rect {
    let lanes = lanes_rect(area, s);
    let rows = total.div_ceil(PICKER_COLS).max(1);
    let width = (lanes.width() - 2.0 * PICKER_PAD * s).max(1.0);
    let height = ((PICKER_HEADER_H
        + PICKER_PAD
        + rows as f32 * PICKER_KEY_H
        + (rows as f32 - 1.0) * PICKER_GAP
        + PICKER_PAD)
        * s)
        .min(lanes.height())
        .max(1.0);
    Rect::from_center_size(lanes.center(), vec2(width, height))
}

pub fn auto_picker_key(area: Rect, s: f32, index: usize, total: usize) -> Rect {
    let card = picker_card_rect(area, s, total);
    let gap = PICKER_GAP * s;
    let pad = PICKER_PAD * s;
    let width = ((card.width() - 2.0 * pad - gap * (PICKER_COLS as f32 - 1.0))
        / PICKER_COLS as f32)
        .max(0.0);
    let height = PICKER_KEY_H * s;
    let col = index % PICKER_COLS;
    let row = index / PICKER_COLS;
    Rect::from_min_size(
        Pos2::new(
            card.left() + pad + col as f32 * (width + gap),
            card.top()
                + (PICKER_HEADER_H + PICKER_PAD) * s
                + row as f32 * (PICKER_KEY_H + PICKER_GAP) * s,
        ),
        vec2(width, height),
    )
}

pub fn auto_visible_rows(area: Rect, s: f32, max: bool) -> usize {
    let panel = auto_panel_rect(area, s, max);
    (((panel.height() - AUTO_LIST_HEAD_H * s) / (AUTO_ROW_STRIDE * s)).floor() as usize).max(1)
}

pub fn auto_max_tick(
    arrangement: &Arrangement,
    points: &[crate::automation::AutomationPoint],
) -> u32 {
    let bars = arrangement.end_bar().max(1);
    let mut max = bars.saturating_mul(TICKS_PER_BAR);
    if let Some(last) = points.last() {
        let last_bar = last.tick / TICKS_PER_BAR + 1;
        max = max.max(last_bar.saturating_mul(TICKS_PER_BAR));
    }
    max.max(TICKS_PER_BAR)
}

pub fn auto_strip_pos(area: Rect, s: f32, tick: u32, max_tick: u32, value: f32, max: bool) -> Pos2 {
    let strip = auto_strip_rect(area, s, max);
    let tx = if max_tick == 0 {
        0.0
    } else {
        (tick as f32 / max_tick as f32).clamp(0.0, 1.0)
    };
    Pos2::new(
        strip.left() + tx * strip.width(),
        strip.bottom() - value.clamp(0.0, 1.0) * strip.height(),
    )
}

/// The x of `tick` on the shared automation/clip-envelope strip's `0..max_tick` axis.
pub fn auto_playhead_x(area: Rect, s: f32, tick: u32, max_tick: u32, max: bool) -> f32 {
    let strip = auto_strip_rect(area, s, max);
    let tx = if max_tick == 0 {
        0.0
    } else {
        (tick as f32 / max_tick as f32).clamp(0.0, 1.0)
    };
    strip.left() + tx * strip.width()
}

pub fn auto_tick_from_x(area: Rect, s: f32, x: f32, max_tick: u32, max: bool) -> u32 {
    let strip = auto_strip_rect(area, s, max);
    let t = ((x - strip.left()) / strip.width().max(1.0)).clamp(0.0, 1.0);
    (t * max_tick as f32).round() as u32
}

pub fn auto_value_from_y(area: Rect, s: f32, y: f32, max: bool) -> f32 {
    let strip = auto_strip_rect(area, s, max);
    ((strip.bottom() - y) / strip.height().max(1.0)).clamp(0.0, 1.0)
}

fn lane_arm_width() -> f32 {
    32.0
}

fn lane_arm_height(lane: Rect, s: f32) -> f32 {
    ((lane.height() - 6.0 * s).min(28.0 * s)).max(1.0)
}

pub fn lane_note_cell(lane: Rect, s: f32) -> Rect {
    let w = lane_arm_width() * s;
    let h = lane_arm_height(lane, s);
    let auto = lane_auto_cell(lane, s);
    let left = auto.left() - KEY_GAP * s - w;
    Rect::from_min_size(Pos2::new(left, lane.center().y - h * 0.5), vec2(w, h))
}

pub fn lane_auto_cell(lane: Rect, s: f32) -> Rect {
    let w = lane_arm_width() * s;
    let h = lane_arm_height(lane, s);
    let right = lane.left() + label_width(s) - 2.0 * s;
    Rect::from_min_size(Pos2::new(right - w, lane.center().y - h * 0.5), vec2(w, h))
}

pub fn label_width(s: f32) -> f32 {
    LABEL_W * s
}

pub fn bar_width(s: f32) -> f32 {
    BAR_W * s
}

pub fn run_left(area: Rect, s: f32) -> f32 {
    inner(area, s).left() + label_width(s)
}

pub fn bar_x(area: Rect, s: f32, bar: u32, scroll: u32) -> f32 {
    run_left(area, s) + (bar as f32 - scroll as f32) * bar_width(s)
}

pub fn bar_rect(area: Rect, s: f32, bar: u32, scroll: u32) -> Rect {
    let top = ruler_rect(area, s).top();
    let lanes = lanes_rect(area, s);
    let x = bar_x(area, s, bar, scroll);
    Rect::from_min_max(
        Pos2::new(x, top),
        Pos2::new(x + bar_width(s), lanes.bottom()),
    )
}

/// A loop marker's grab handle: `LOOP_HANDLE_W` design px wide, the full height of the ruler, centred on `bar`.
pub fn loop_handle_rect(area: Rect, s: f32, bar: u32, scroll: u32) -> Rect {
    let ruler = ruler_rect(area, s);
    Rect::from_center_size(
        Pos2::new(bar_x(area, s, bar, scroll), ruler.center().y),
        vec2(LOOP_HANDLE_W * s, ruler.height()),
    )
}

pub fn lane_rect(area: Rect, s: f32, index: usize, auto_open: bool) -> Rect {
    let tracks = tracks_rect(area, s, auto_open, false);
    let height = tracks.height() / crate::device::MAX_DEVICES as f32;
    let top = tracks.top() + index as f32 * height;
    Rect::from_min_max(
        Pos2::new(tracks.left(), top),
        Pos2::new(tracks.right(), (top + height).min(tracks.bottom())),
    )
}

pub fn clip_rect(area: Rect, s: f32, placement: &Placement, scroll: u32) -> Rect {
    let lanes = lanes_rect(area, s);
    let x = bar_x(area, s, placement.start_bar, scroll);
    let width = placement.bars as f32 * bar_width(s);
    Rect::from_min_max(
        Pos2::new(x, lanes.top()),
        Pos2::new(x + width, lanes.bottom()),
    )
}

fn visible_bars(area: Rect, s: f32) -> u32 {
    let width = (inner(area, s).right() - run_left(area, s)).max(0.0);
    (width / bar_width(s)).floor().max(1.0) as u32
}

fn bar_at(area: Rect, s: f32, x: f32, scroll: u32) -> u32 {
    let relative = ((x - run_left(area, s)) / bar_width(s)).floor() as i32;
    (scroll as i32 + relative).max(0) as u32
}

/// Whether the inline automation or clip-envelope strip is open for the current selection.
fn auto_editor_open(view: &View, arrangement: &Arrangement) -> bool {
    let device = view
        .selected_device
        .or_else(|| view.lanes.first().map(|lane| lane.device));
    if view.env_view {
        return !view.env_picker_open
            && device.is_some_and(|device| {
                arrangement.clip_ref_at(device, view.selected_bar).is_some()
            });
    }
    let owner = if view.selected_rack { None } else { device };
    let empty = match owner {
        Some(device) => arrangement
            .track(device)
            .is_none_or(|track| track.automation.is_empty()),
        None => arrangement.rack_automation.is_empty(),
    };
    !view.picker_open && !empty
}

/// The device whose automation lanes the strip is showing: `None` is the rack row.
fn auto_owner(view: &View) -> Option<usize> {
    if view.selected_rack {
        None
    } else {
        view.selected_device
            .or_else(|| view.lanes.first().map(|lane| lane.device))
    }
}

/// The automation editor's owner cycle: every lane device with at least one song automation lane, in rack order,
/// followed by `None` (RACK) when the rack automation has lanes.
pub fn automation_owners(lanes: &[LaneMirror], arrangement: &Arrangement) -> Vec<Option<usize>> {
    let mut owners: Vec<Option<usize>> = lanes
        .iter()
        .filter(|lane| {
            arrangement
                .track(lane.device)
                .is_some_and(|track| !track.automation.is_empty())
        })
        .map(|lane| Some(lane.device))
        .collect();
    if !arrangement.rack_automation.is_empty() {
        owners.push(None);
    }
    owners
}

/// Keep the selected row inside the window when the selection changes, without re-snapping a wheel-scrolled list.
fn keep_row_visible(
    selected: usize,
    scroll: &mut usize,
    seen: &mut usize,
    len: usize,
    rows: usize,
    refit: bool,
) {
    let rows = rows.max(1);
    let max_start = len.saturating_sub(rows);
    if refit || *seen != selected {
        *seen = selected;
        if selected < *scroll {
            *scroll = selected;
        } else if selected >= scroll.saturating_add(rows) {
            *scroll = (selected + 1).saturating_sub(rows);
        }
    }
    *scroll = (*scroll).min(max_start);
}

/// Wheel scrolling for one row list, accumulating pixel deltas into whole rows like the bar window.
fn scroll_rows(scroll: &mut usize, accum: &mut f32, max_start: usize, pixels: f32, step: f32) {
    *accum += pixels;
    let rows = (*accum / step.max(1.0)).round() as i32;
    if rows != 0 {
        let next = (*scroll as i32 - rows).clamp(0, max_start as i32) as usize;
        *scroll = next;
        *accum -= rows as f32 * step;
        if (next == 0 && rows > 0) || (next == max_start && rows < 0) {
            *accum = 0.0;
        }
    }
}

/// Paint the list's slim right-edge scrollbar thumb when its rows overflow the visible window.
fn paint_scrollbar(
    painter: &eframe::egui::Painter,
    list: Rect,
    rows: usize,
    scroll: usize,
    len: usize,
    s: f32,
    colour: eframe::egui::Color32,
) {
    if len <= rows {
        return;
    }
    let track_left = list.right() - (SCROLLBAR_W + SCROLLBAR_PAD) * s;
    let track = Rect::from_min_max(
        Pos2::new(track_left, list.top() + AUTO_LIST_HEAD_H * s),
        Pos2::new(list.right() - SCROLLBAR_PAD * s, list.bottom()),
    );
    if track.width() <= 0.0 || track.height() <= 0.0 {
        return;
    }
    let thumb_h =
        (track.height() * rows as f32 / len as f32).max((SCROLLBAR_MIN_H * s).min(track.height()));
    let max_start = len.saturating_sub(rows);
    let progress = if max_start == 0 {
        0.0
    } else {
        (scroll as f32 / max_start as f32).clamp(0.0, 1.0)
    };
    let y = track.top() + (track.height() - thumb_h) * progress;
    let thumb = Rect::from_min_size(Pos2::new(track.left(), y), vec2(track.width(), thumb_h));
    painter.rect_filled(thumb, SCROLLBAR_W * 0.5 * s, colour);
}

/// Paint the timeline face. A control that asks `main` for something stores it on
/// `PanelState::timeline_request`; the frame's click events are read here.
pub fn draw(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &crate::state::SharedState,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let view = panel_view(state).clone();
    let arrangement = Arc::clone(&view.arrangement);
    let auto_open = auto_editor_open(&view, &arrangement);
    if state.timeline_view.auto_max && !auto_open {
        panel_view_mut(state).set_auto_max(false);
    }
    let auto_max = state.timeline_view.auto_max;
    // A `MAX` toggle inside this frame takes effect next draw; the refit is consumed then, not against the old rows.
    let refit_rows = view.refit_rows;
    // The wheel over the active lane list scrolls only its rows; everywhere else on the timeline it pans
    // the bars, accumulating sub-step deltas so small steps are not rounded away.
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let pointer_over = pointer.is_some_and(|at| area.contains(at));
    let list_rect = auto_list_rect(area, s, auto_max);
    let over_list = pointer_over && auto_open && pointer.is_some_and(|at| list_rect.contains(at));
    let pixels = if pointer_over && !state.a_card_is_up() {
        ui.input(|input| input.smooth_scroll_delta.x + input.smooth_scroll_delta.y)
    } else {
        0.0
    };
    if pixels != 0.0 {
        let row_step = (AUTO_ROW_STRIDE * s).max(1.0);
        if over_list && view.env_view {
            let rows = auto_visible_rows(area, s, auto_max);
            let max_start = view.clip_envs.len().saturating_sub(rows);
            let view = panel_view_mut(state);
            scroll_rows(
                &mut view.env_scroll,
                &mut view.env_scroll_accum,
                max_start,
                pixels,
                row_step,
            );
        } else if over_list {
            let rows = auto_visible_rows(area, s, auto_max);
            let len = match auto_owner(&view) {
                Some(device) => arrangement
                    .track(device)
                    .map_or(0, |track| track.automation.len()),
                None => arrangement.rack_automation.len(),
            };
            let max_start = len.saturating_sub(rows);
            let view = panel_view_mut(state);
            scroll_rows(
                &mut view.lane_scroll,
                &mut view.lane_scroll_accum,
                max_start,
                pixels,
                row_step,
            );
        } else {
            let step = bar_width(s).max(1.0);
            let view = panel_view_mut(state);
            view.scroll_accum += pixels;
            let bars = (view.scroll_accum / step).round() as i32;
            if bars != 0 {
                let next = (view.scroll_bar as i32 - bars).max(0) as u32;
                view.scroll_bar = next;
                view.scroll_accum -= bars as f32 * step;
                if next == 0 && bars > 0 {
                    view.scroll_accum = 0.0;
                }
            }
        }
    }
    if state.timeline_view.follow
        && state.timeline_view.source == PlaybackSource::Song
        && state.timeline_view.playing
    {
        let visible = visible_bars(area, s);
        let play_bar = (state.timeline_view.playhead_tick / u64::from(TICKS_PER_BAR)) as u32;
        let view = panel_view_mut(state);
        if play_bar < view.scroll_bar || play_bar >= view.scroll_bar.saturating_add(visible) {
            view.scroll_bar = play_bar.saturating_sub(1);
            view.scroll_accum = 0.0;
        }
    }
    let source = view.source;
    let playhead_tick = view.playhead_tick;
    let scroll = view.scroll_bar;
    let visible = visible_bars(area, s);
    let ruler = ruler_rect(area, s);
    let lanes = lanes_rect(area, s);
    let band = band_rect(area, s);
    let tracks = tracks_rect(area, s, auto_open, auto_max);

    // Header: source key, loop key, bar readout.
    let source_rect = source_cell(area, s);
    let clicked_source = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-source",
            rect: source_rect,
            label: source.label(),
            lit: matches!(source, PlaybackSource::Song),
            control: tips::Control::TimelineSource,
            target: None,
        },
        p,
    );
    if clicked_source {
        press_source(state);
    }
    let loop_rect = loop_cell(area, s);
    let clicked_loop = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-loop",
            rect: loop_rect,
            label: "LOOP",
            lit: arrangement.loop_on,
            control: tips::Control::TimelineLoop,
            target: None,
        },
        p,
    );
    if clicked_loop {
        press_loop(state);
    }
    let clip_target_rect = clip_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-clip-target",
            rect: clip_target_rect,
            label: "CLIP",
            lit: state.record.targets.clip,
            control: tips::Control::RecordClip,
            target: None,
        },
        p,
    ) {
        press_clip_target(state);
    }
    let song_target_rect = song_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-song-target",
            rect: song_target_rect,
            label: "SONG",
            lit: state.record.targets.song,
            control: tips::Control::RecordSong,
            target: None,
        },
        p,
    ) {
        press_song_target(state);
    }
    let mode_rect = mode_cell(area, s);
    let mode_label = state.record.mode.label();
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-record-mode",
            rect: mode_rect,
            label: mode_label,
            lit: matches!(state.record.mode, crate::record::RecordMode::Replace),
            control: tips::Control::RecordMode,
            target: None,
        },
        p,
    ) {
        press_record_mode(state);
    }
    let undo_rect = undo_rec_cell(area, s);
    if super::controls::switch_key_enabled(
        ui,
        state,
        super::controls::Key {
            id: "timeline-undo-rec",
            rect: undo_rect,
            label: "UNDO REC",
            lit: false,
            control: tips::Control::UndoRecord,
            target: None,
        },
        p,
        state.record.undo_available,
    ) {
        press_undo_rec(state);
    }
    let edit_rect = edit_cell(area, s);
    let clicked_edit = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-edit",
            rect: edit_rect,
            label: "EDIT",
            lit: false,
            control: tips::Control::TimelineEdit,
            target: None,
        },
        p,
    );
    if clicked_edit {
        press_edit(state);
    }
    let follow_rect = follow_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-follow",
            rect: follow_rect,
            label: "FOLLOW",
            lit: state.timeline_view.follow,
            control: tips::Control::TimelineFollow,
            target: None,
        },
        p,
    ) {
        press_follow(state);
    }
    let snap_rect = snap_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-snap",
            rect: snap_rect,
            label: "SNAP",
            lit: state.record.snap,
            control: tips::Control::TimelineSnap,
            target: None,
        },
        p,
    ) {
        press_snap(state);
    }
    let touch_rect = touch_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-auto-mode",
            rect: touch_rect,
            label: state.record.auto_mode.label(),
            lit: matches!(state.record.auto_mode, crate::automation::AutoMode::Latch),
            control: tips::Control::TimelineAutoMode,
            target: None,
        },
        p,
    ) {
        press_auto_mode(state);
    }
    let lanes_btn = lane_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-lane-picker",
            rect: lanes_btn,
            label: "LANE",
            lit: state.timeline_view.picker_open,
            control: tips::Control::TimelineAutomation,
            target: None,
        },
        p,
    ) {
        press_lane_picker(state);
    }
    let env_rect = env_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-env-view",
            rect: env_rect,
            label: "ENV",
            lit: state.timeline_view.env_view,
            control: tips::Control::TimelineClipEnv,
            target: None,
        },
        p,
    ) {
        press_env_view(state);
    }
    let painter = ui.painter().with_clip_rect(area);
    let readout = bar_readout(area, s);
    painter.rect_filled(readout, 2.0 * s, p.well);
    painter.rect_stroke(
        readout,
        2.0 * s,
        Stroke::new(1.0 * s, p.silkscreen_dim),
        StrokeKind::Inside,
    );
    let play_bar = (playhead_tick / u64::from(TICKS_PER_BAR)) as u32;
    let total_bars = arrangement
        .end_bar()
        .max(if arrangement.loop_on {
            arrangement.loop_out
        } else {
            0
        })
        .max(1);
    let bpm = shared.tempo_bpm.get();
    let tempo_lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target == AutomationTarget::Tempo);
    let now = super::display::format_clock(crate::automation::seconds_at_tick(
        playhead_tick,
        tempo_lane,
        bpm,
    ));
    let total = super::display::format_clock(crate::automation::seconds_at_tick(
        u64::from(total_bars) * u64::from(TICKS_PER_BAR),
        tempo_lane,
        bpm,
    ));
    let top_line = format!("BAR {:02}/{total_bars}", play_bar + 1);
    let bottom_line = format!("{now} / {total}");
    let top_font = theme::legend(8.5 * s);
    let top_line = text::fit(
        &painter,
        &top_line,
        top_font.clone(),
        readout.width() - 4.0 * s,
    );
    painter.text(
        Pos2::new(readout.center().x, readout.center().y - 8.0 * s),
        Align2::CENTER_CENTER,
        top_line,
        top_font,
        p.silkscreen,
    );
    let bottom_font = theme::legend(8.0 * s);
    let bottom_line = text::fit(
        &painter,
        &bottom_line,
        bottom_font.clone(),
        readout.width() - 4.0 * s,
    );
    painter.text(
        Pos2::new(readout.center().x, readout.center().y + 8.0 * s),
        Align2::CENTER_CENTER,
        bottom_line,
        bottom_font,
        p.silkscreen,
    );

    // Ruler background, bars, loop shading and markers.
    painter.rect_filled(ruler, 2.0 * s, p.well);
    painter.rect_filled(lanes, 2.0 * s, p.panel);
    painter.rect_stroke(
        ruler,
        2.0 * s,
        Stroke::new(1.0 * s, p.silkscreen_dim),
        StrokeKind::Inside,
    );
    let divider_x = run_left(area, s);
    painter.line_segment(
        [
            Pos2::new(divider_x, ruler.bottom()),
            Pos2::new(divider_x, rack_row_rect(area, s).bottom()),
        ],
        Stroke::new(1.0 * s, p.silkscreen_dim.gamma_multiply(0.6)),
    );
    if arrangement.loop_out > arrangement.loop_in {
        let x0 = bar_x(area, s, arrangement.loop_in, scroll);
        let x1 = bar_x(area, s, arrangement.loop_out, scroll);
        let left = x0.max(ruler.left());
        let right = x1.min(ruler.right());
        if right > left {
            let tint = if arrangement.loop_on {
                p.led_accent.gamma_multiply(0.12)
            } else {
                p.silkscreen_dim.gamma_multiply(0.06)
            };
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(left, ruler.top()),
                    Pos2::new(right, lanes.bottom()),
                ),
                0.0,
                tint,
            );
        }
    }
    let font = theme::legend(8.0 * s);
    for bar in scroll..scroll.saturating_add(visible + 1) {
        let x = bar_x(area, s, bar, scroll);
        if x < run_left(area, s) - 1.0 || x > inner(area, s).right() {
            continue;
        }
        painter.line_segment(
            [Pos2::new(x, ruler.top()), Pos2::new(x, tracks.bottom())],
            Stroke::new(1.0 * s, p.silkscreen_dim.gamma_multiply(0.35)),
        );
        if x + 2.0 * s < ruler.right() {
            painter.text(
                Pos2::new(x + 4.0 * s, ruler.center().y),
                Align2::LEFT_CENTER,
                (bar + 1).to_string(),
                font.clone(),
                p.silkscreen,
            );
        }
    }
    for bar in [arrangement.loop_in, arrangement.loop_out] {
        let handle = loop_handle_rect(area, s, bar, scroll);
        if handle.center().x < ruler.left() - LOOP_HANDLE_W * s
            || handle.center().x > ruler.right() + LOOP_HANDLE_W * s
        {
            continue;
        }
        let left = handle.left().max(ruler.left());
        let right = handle.right().min(ruler.right());
        if right <= left {
            continue;
        }
        let clipped = Rect::from_min_max(
            Pos2::new(left, handle.top()),
            Pos2::new(right, handle.bottom()),
        );
        let colour = if arrangement.loop_on {
            p.led_accent
        } else {
            p.silkscreen
        };
        painter.rect_filled(clipped, 1.0 * s, colour);
        let cx = clipped.center().x;
        painter.line_segment(
            [
                Pos2::new(cx, clipped.top() + 2.0 * s),
                Pos2::new(cx, clipped.bottom() - 2.0 * s),
            ],
            Stroke::new(1.0 * s, p.well),
        );
    }

    // Ruler interaction: seek on click, drag the loop markers to set the loop.
    let ruler_resp = ui.interact(
        ruler,
        ui.scope_id().with("timeline-ruler"),
        Sense::click_and_drag(),
    );
    tips::hover(&ruler_resp, state.help(), tips::Control::TimelineSeek);
    let pointer = ruler_resp.interact_pointer_pos();
    if ruler_resp.drag_started() || ruler_resp.clicked() {
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        if let Some(pos) = origin {
            let near = |bar: u32| {
                let grab = 8.0 * s;
                (pos.x - bar_x(area, s, bar, scroll)).abs() <= grab
            };
            if ruler_resp.drag_started() {
                if near(arrangement.loop_in) {
                    panel_view_mut(state).loop_drag = Some(LoopEdge::Start);
                } else if near(arrangement.loop_out) {
                    panel_view_mut(state).loop_drag = Some(LoopEdge::End);
                }
            } else if ruler_resp.clicked() {
                let bar = bar_at(area, s, pos.x, scroll);
                panel_view_mut(state).selected_bar = bar;
                state.timeline_request =
                    Some(Request::Seek(u64::from(bar) * u64::from(TICKS_PER_BAR)));
            }
        }
    }
    if ruler_resp.dragged()
        && let Some(edge) = panel_view(state).loop_drag
        && let Some(pos) = pointer
    {
        let bar = bar_at(area, s, pos.x, scroll);
        let (start, end) = match edge {
            LoopEdge::Start => (
                bar.min(arrangement.loop_out.saturating_sub(1)),
                arrangement.loop_out.max(1),
            ),
            LoopEdge::End => (arrangement.loop_in, bar.max(arrangement.loop_in + 1)),
        };
        if start != arrangement.loop_in || end != arrangement.loop_out {
            state.timeline_request = Some(Request::SetLoop { start, end });
        }
    }
    if ruler_resp.drag_stopped() {
        panel_view_mut(state).loop_drag = None;
    }

    // Lanes and clip blocks. While maximised the strip covers them, so no lane or clip is painted or clickable.
    let mut block_texts: Vec<(Rect, String, bool, bool)> = Vec::new();
    if !auto_max {
        for (lane_index, lane) in view.lanes.iter().enumerate() {
            let rect = lane_rect(area, s, lane_index, auto_open);
            let selected = panel_view(state).selected_device == Some(lane.device);
            let lp = theme::palette(lane.scheme);
            let note_rect = lane_note_cell(rect, s);
            let auto_rect = lane_auto_cell(rect, s);
            painter.rect_filled(
                Rect::from_min_max(
                    rect.min,
                    Pos2::new(note_rect.left() - 2.0 * s, rect.bottom()),
                ),
                2.0 * s,
                lp.panel,
            );
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(
                    1.0 * s,
                    if selected {
                        p.led_accent.gamma_multiply(0.8)
                    } else {
                        p.silkscreen_dim.gamma_multiply(0.45)
                    },
                ),
                StrokeKind::Inside,
            );
            let lane_resp = ui.interact(
                rect,
                ui.scope_id().with(("timeline-lane", lane.device)),
                Sense::click(),
            );
            if lane_resp.clicked()
                && let Some(pos) = lane_resp.interact_pointer_pos()
                && !note_rect.contains(pos)
                && !auto_rect.contains(pos)
            {
                // The name chip selects the track without moving the bar; the bar area also sets the bar.
                let over_chip = pos.x < run_left(area, s);
                let view = panel_view_mut(state);
                view.select_device(lane.device);
                view.selected_placement = None;
                if !over_chip {
                    view.selected_bar = bar_at(area, s, pos.x, scroll);
                }
                state.strip.selected = lane_index;
                state.device_request = Some(crate::device::Request::Select(lane_index));
            }
            let label = format!("{} {}", lane.name, lane.current);
            let label_rect = Rect::from_min_max(
                rect.min,
                Pos2::new(note_rect.left() - 2.0 * s, rect.bottom()),
            );
            let line = text::fit(&painter, &label, theme::legend(8.5 * s), label_rect.width());
            painter.text(
                Pos2::new(label_rect.left() + 4.0 * s, rect.center().y),
                Align2::LEFT_CENTER,
                line,
                theme::legend(8.5 * s),
                if selected {
                    lp.silkscreen
                } else {
                    lp.silkscreen_dim
                },
            );
            let arms = state.record.arms_for(lane.device);
            let note_id = format!("timeline-note-{}", lane.device);
            let note_target = PerformanceTarget::ArmNote {
                device: DeviceScope::Device(lane.device),
            };
            if super::controls::icon_key(
                ui,
                state,
                super::controls::IconKey {
                    id: &note_id,
                    rect: note_rect,
                    icon: super::controls::IconGlyph::Note,
                    lit: arms.note,
                    control: tips::Control::RecordNoteArm,
                    target: note_target,
                },
                lp,
            ) {
                state.record.arms_mut(lane.device).note = !arms.note;
            }
            let auto_id = format!("timeline-auto-{}", lane.device);
            let auto_target = PerformanceTarget::ArmAuto {
                device: DeviceScope::Device(lane.device),
            };
            if super::controls::icon_key(
                ui,
                state,
                super::controls::IconKey {
                    id: &auto_id,
                    rect: auto_rect,
                    icon: super::controls::IconGlyph::Automation,
                    lit: arms.auto,
                    control: tips::Control::RecordAutoArm,
                    target: auto_target,
                },
                lp,
            ) {
                state.record.arms_mut(lane.device).auto = !arms.auto;
            }
            let Some(track) = arrangement.track(lane.device) else {
                continue;
            };
            for (index, placement) in track.placements.iter().enumerate() {
                let rect = clip_rect(area, s, placement, scroll);
                let lane_box = lane_rect(area, s, lane_index, auto_open);
                let full_rect = Rect::from_min_max(
                    Pos2::new(rect.left(), lane_box.top() + 3.0 * s),
                    Pos2::new(rect.right(), lane_box.bottom() - 3.0 * s),
                );
                let visible_rect = full_rect.intersect(tracks);
                if visible_rect.width() <= 0.5 || visible_rect.height() <= 0.5 {
                    continue;
                }
                let resp = ui.interact(
                    visible_rect,
                    ui.scope_id().with(("timeline-clip", lane.device, index)),
                    Sense::click_and_drag(),
                );
                tips::hover(&resp, state.help(), tips::Control::TimelineClip);
                let click_bar = resp
                    .interact_pointer_pos()
                    .map(|pos| bar_at(area, s, pos.x, scroll))
                    .unwrap_or(placement.start_bar);
                let click_bar =
                    click_bar.clamp(placement.start_bar, placement.end_bar().saturating_sub(1));
                if resp.clicked() || resp.drag_started() || resp.double_clicked() {
                    let view = panel_view_mut(state);
                    view.selected_rack = false;
                    view.selected_device = Some(lane.device);
                    view.selected_bar = click_bar;
                    view.selected_placement = Some((lane.device, index));
                    state.strip.selected = lane_index;
                    state.device_request = Some(crate::device::Request::Select(lane_index));
                }
                if resp.double_clicked() {
                    state.timeline_request = Some(Request::OpenBar {
                        device: lane.device,
                        bar: click_bar,
                    });
                }
                if resp.drag_started() {
                    let origin = ui
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| resp.interact_pointer_pos());
                    if let Some(pos) = origin {
                        let edge = pos.x >= full_rect.right() - 10.0 * s;
                        panel_view_mut(state).clip_drag = Some(ClipDrag {
                            device: lane.device,
                            index,
                            edge,
                            origin_x: pos.x,
                            origin_bar: placement.start_bar,
                            origin_bars: placement.bars,
                        });
                    }
                }
                if resp.drag_stopped()
                    && let Some(drag) = panel_view_mut(state).clip_drag.take()
                {
                    let end_x = resp
                        .interact_pointer_pos()
                        .map(|p| p.x)
                        .or_else(|| ui.input(|i| i.pointer.latest_pos()).map(|p| p.x))
                        .unwrap_or(drag.origin_x);
                    let delta = ((end_x - drag.origin_x) / bar_width(s)).round() as i32;
                    if delta != 0 {
                        if drag.edge {
                            let bars = (drag.origin_bars as i32 + delta).max(1) as u32;
                            state.timeline_request = Some(Request::Resize {
                                device: drag.device,
                                index: drag.index,
                                bars,
                            });
                        } else {
                            let to_bar = (drag.origin_bar as i32 + delta).max(0) as u32;
                            state.timeline_request = Some(Request::Move {
                                device: drag.device,
                                index: drag.index,
                                to_bar,
                            });
                        }
                    }
                }
                let selected_clip =
                    panel_view(state).selected_placement == Some((lane.device, index));
                let (label, owned) = match placement.clip {
                    crate::arrangement::ClipRef::Bank(id) => (id.to_string(), false),
                    crate::arrangement::ClipRef::Owned(_) => ("OWNED".to_string(), true),
                };
                let label = if placement.bars > 1 {
                    format!("{label} x{}", placement.bars)
                } else {
                    label
                };
                block_texts.push((full_rect, label, selected_clip, owned));
            }
        }
    }
    // Paint the blocks after the interactions so their labels sit above the lane rules.
    for (rect, label, selected, owned) in block_texts {
        let fill = if selected && panel_view(state).selected_placement.is_some() {
            p.key_face
        } else if owned {
            p.well
        } else {
            p.panel_raised
        };
        painter.rect_filled(rect, 2.0 * s, fill);
        painter.rect_stroke(
            rect,
            2.0 * s,
            Stroke::new(1.5 * s, if selected { p.led_accent } else { p.silkscreen }),
            StrokeKind::Inside,
        );
        let clip_rect_visible = rect.intersect(tracks);
        let line = text::fit(
            &painter,
            &label,
            theme::legend(8.0 * s),
            (clip_rect_visible.width() - 8.0 * s).max(1.0),
        );
        painter.text(
            Pos2::new(
                clip_rect_visible.left() + 4.0 * s,
                clip_rect_visible.center().y,
            ),
            Align2::LEFT_CENTER,
            line,
            theme::legend(8.0 * s),
            if selected { p.lit_ink } else { p.raised_ink },
        );
    }
    // Selected clip is painted above the loop shading; redraw the playhead last.
    let tick_in_bar = (playhead_tick % u64::from(TICKS_PER_BAR)) as f32;
    let play_x =
        bar_x(area, s, play_bar, scroll) + tick_in_bar / TICKS_PER_BAR as f32 * bar_width(s);
    if play_x >= run_left(area, s) && play_x <= inner(area, s).right() {
        painter.line_segment(
            [
                Pos2::new(play_x, ruler.top()),
                Pos2::new(play_x, lanes.bottom()),
            ],
            Stroke::new(2.0 * s, p.led_accent),
        );
    }

    // RACK automation row and the selected track/rack lane editor.
    let rack_row = rack_row_rect(area, s);
    painter.rect_filled(rack_row, 0.0, p.well);
    painter.line_segment(
        [
            Pos2::new(rack_row.left(), rack_row.top()),
            Pos2::new(rack_row.right(), rack_row.top()),
        ],
        Stroke::new(1.0 * s, p.silkscreen_dim.gamma_multiply(0.5)),
    );
    let rack_row_resp = ui.interact(
        rack_row,
        ui.scope_id().with("timeline-rack-row"),
        Sense::click(),
    );
    if rack_row_resp.clicked() {
        let v = panel_view_mut(state);
        v.selected_rack = true;
        v.selected_lane = 0;
        v.selected_point = None;
    }
    painter.text(
        Pos2::new(rack_row.left() + 6.0 * s, rack_row.center().y),
        Align2::LEFT_CENTER,
        "RACK",
        theme::legend(8.5 * s),
        p.silkscreen,
    );
    let rack_auto = rack_auto_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-rack-auto",
            rect: rack_auto,
            label: "AUTO",
            lit: state.record.rack_auto,
            control: tips::Control::TimelineRackAuto,
            target: None,
        },
        p,
    ) {
        state.record.rack_auto = !state.record.rack_auto;
        let v = panel_view_mut(state);
        v.selected_rack = true;
        v.selected_lane = 0;
        v.selected_point = None;
    }
    let owner = if panel_view(state).selected_rack {
        None
    } else {
        panel_view(state)
            .selected_device
            .or_else(|| view.lanes.first().map(|lane| lane.device))
    };
    let lanes_vec: Vec<crate::automation::AutomationLane> = match owner {
        Some(device) => arrangement
            .track(device)
            .map(|track| track.automation.clone())
            .unwrap_or_default(),
        None => arrangement.rack_automation.clone(),
    };
    if !panel_view(state).env_view && panel_view(state).picker_open {
        let all = match owner {
            Some(number) => match view.lanes.iter().find(|lane| lane.device == number) {
                Some(lane) => {
                    crate::automation::AutomationTarget::catalogue(Some((number, lane.kind)))
                }
                None => Vec::new(),
            },
            None => crate::automation::AutomationTarget::catalogue(None),
        };
        let targets: Vec<crate::automation::AutomationTarget> = all
            .into_iter()
            .filter(|target| !lanes_vec.iter().any(|lane| lane.target == *target))
            .collect();
        let card = picker_card_rect(area, s, targets.len());
        painter.rect_filled(card, 2.0 * s, p.panel);
        painter.rect_stroke(
            card,
            2.0 * s,
            Stroke::new(1.0 * s, p.led_accent),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(card.left() + 6.0 * s, card.top() + 12.0 * s),
            Align2::LEFT_CENTER,
            "ADD AUTOMATION LANE",
            theme::legend(8.5 * s),
            p.silkscreen,
        );
        let mut picked = None;
        for (index, target) in targets.iter().enumerate() {
            let rect = auto_picker_key(area, s, index, targets.len());
            let label = target.param_label();
            let id = format!("timeline-auto-pick-{}", index);
            if super::controls::switch_key(
                ui,
                state,
                super::controls::Key {
                    id: &id,
                    rect,
                    label: &label,
                    lit: false,
                    control: tips::Control::TimelineAutomation,
                    target: None,
                },
                p,
            ) {
                picked = Some(*target);
            }
        }
        if let Some(target) = picked {
            state.timeline_view.picker_open = false;
            state.timeline_request = Some(Request::AddLane {
                device: owner,
                target,
            });
        }
    } else if !panel_view(state).env_view && !lanes_vec.is_empty() {
        let panel = auto_panel_rect(area, s, auto_max);
        painter.rect_filled(panel, 2.0 * s, p.panel);
        painter.rect_stroke(
            panel,
            2.0 * s,
            Stroke::new(1.0 * s, p.silkscreen_dim),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(panel.left() + 6.0 * s, panel.top() + 12.0 * s),
            Align2::LEFT_CENTER,
            "AUTOMATION",
            theme::legend(8.5 * s),
            p.silkscreen,
        );
        let selected_lane_idx = panel_view(state)
            .selected_lane
            .min(lanes_vec.len().saturating_sub(1));
        let curve_rect = auto_curve_cell(area, s, auto_max);
        let del_point_rect = auto_delete_point_cell(area, s, auto_max);
        let max_rect = auto_max_cell(area, s, auto_max);
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: "timeline-auto-max",
                rect: max_rect,
                label: "MAX",
                lit: auto_max,
                control: tips::Control::TimelineAutoMax,
                target: None,
            },
            p,
        ) {
            let next = !panel_view(state).auto_max;
            panel_view_mut(state).set_auto_max(next);
        }
        let track_rect = auto_track_cell(area, s, auto_max);
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: "timeline-auto-track",
                rect: track_rect,
                label: "TRACK",
                lit: false,
                control: tips::Control::TimelineTrack,
                target: None,
            },
            p,
        ) {
            let owners = automation_owners(&view.lanes, &arrangement);
            if owners.len() >= 2 {
                let current = if panel_view(state).selected_rack {
                    None
                } else {
                    panel_view(state).selected_device
                };
                let next = match owners.iter().position(|owner| *owner == current) {
                    Some(index) => owners[(index + 1) % owners.len()],
                    None => owners[0],
                };
                panel_view_mut(state).show_owner(next);
                if let Some(number) = next
                    && let Some(lane_index) =
                        view.lanes.iter().position(|lane| lane.device == number)
                {
                    state.strip.selected = lane_index;
                    state.device_request = Some(crate::device::Request::Select(lane_index));
                }
            }
        }
        let curve_label = panel_view(state)
            .selected_point
            .and_then(|point| lanes_vec[selected_lane_idx].points.get(point))
            .map(|point| point.curve.label())
            .unwrap_or("CURVE");
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: "timeline-auto-curve",
                rect: curve_rect,
                label: curve_label,
                lit: false,
                control: tips::Control::TimelineCurve,
                target: None,
            },
            p,
        ) && let Some(point) = panel_view(state).selected_point
        {
            state.timeline_request = Some(Request::CycleCurve {
                device: owner,
                lane: selected_lane_idx,
                point,
            });
        }
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: "timeline-auto-delete-point",
                rect: del_point_rect,
                label: "DEL PT",
                lit: false,
                control: tips::Control::TimelineDeletePoint,
                target: None,
            },
            p,
        ) && let Some(point) = panel_view(state).selected_point
        {
            state.timeline_request = Some(Request::DeletePoint {
                device: owner,
                lane: selected_lane_idx,
                point,
            });
        }
        let mut action = None;
        let rows = auto_visible_rows(area, s, auto_max);
        let mut lane_scroll = panel_view(state).lane_scroll;
        let mut lane_seen = panel_view(state).lane_scroll_seen;
        keep_row_visible(
            selected_lane_idx,
            &mut lane_scroll,
            &mut lane_seen,
            lanes_vec.len(),
            rows,
            refit_rows,
        );
        {
            let view = panel_view_mut(state);
            view.lane_scroll = lane_scroll;
            view.lane_scroll_seen = lane_seen;
            if refit_rows {
                view.refit_rows = false;
            }
        }
        let lane_start = lane_scroll;
        for (slot, (index, lane)) in lanes_vec
            .iter()
            .enumerate()
            .skip(lane_start)
            .take(rows)
            .enumerate()
        {
            let row = auto_lane_row_rect(area, s, slot, auto_max);
            let selected = index == selected_lane_idx;
            painter.rect_filled(
                row,
                1.0 * s,
                if selected { p.key_face } else { p.panel_raised },
            );
            let row_resp = ui.interact(
                row,
                ui.scope_id().with(("timeline-auto-row", index)),
                Sense::click(),
            );
            if row_resp.clicked() {
                let v = panel_view_mut(state);
                v.selected_lane = index;
                v.selected_point = None;
            }
            let on_rect = auto_lane_on_cell(area, s, slot, auto_max);
            let on_id = format!("timeline-auto-on-{}", index);
            if super::controls::switch_key(
                ui,
                state,
                super::controls::Key {
                    id: &on_id,
                    rect: on_rect,
                    label: if lane.enabled { "ON" } else { "OFF" },
                    lit: lane.enabled,
                    control: tips::Control::TimelineAutomation,
                    target: None,
                },
                p,
            ) {
                action = Some(Request::ToggleLane {
                    device: owner,
                    index,
                });
            }
            let del_rect = auto_lane_delete_cell(area, s, slot, auto_max);
            let del_id = format!("timeline-auto-del-{}", index);
            if super::controls::switch_key(
                ui,
                state,
                super::controls::Key {
                    id: &del_id,
                    rect: del_rect,
                    label: "X",
                    lit: false,
                    control: tips::Control::TimelineAutomation,
                    target: None,
                },
                p,
            ) {
                action = Some(Request::DeleteLane {
                    device: owner,
                    index,
                });
            }
            let label_rect = Rect::from_min_max(
                Pos2::new(del_rect.right() + 4.0 * s, row.top()),
                Pos2::new(row.right() - 4.0 * s, row.bottom()),
            );
            let prefix = match owner {
                Some(number) => view
                    .lanes
                    .iter()
                    .find(|lane| lane.device == number)
                    .map(|lane| lane.name.as_str())
                    .unwrap_or("TRACK"),
                None => "RACK",
            };
            let label = format!("{} {}", prefix, lane.target.param_label());
            let line = text::fit(
                &painter,
                &label,
                theme::legend(8.0 * s),
                label_rect.width().max(1.0),
            );
            painter.text(
                Pos2::new(label_rect.left(), row.center().y),
                Align2::LEFT_CENTER,
                line,
                theme::legend(8.0 * s),
                if selected {
                    p.silkscreen
                } else {
                    p.silkscreen_dim
                },
            );
        }
        paint_scrollbar(
            &painter,
            auto_list_rect(area, s, auto_max),
            rows,
            lane_start,
            lanes_vec.len(),
            s,
            p.silkscreen_dim,
        );
        if let Some(request) = action {
            state.timeline_request = Some(request);
        }
        let lane = &lanes_vec[selected_lane_idx];
        let strip = auto_strip_rect(area, s, auto_max);
        painter.rect_filled(strip, 2.0 * s, p.well);
        painter.rect_stroke(
            strip,
            2.0 * s,
            Stroke::new(1.0 * s, p.silkscreen_dim),
            StrokeKind::Inside,
        );
        let max_tick = auto_max_tick(&arrangement, &lane.points);
        if !lane.points.is_empty() {
            let mut previous = auto_strip_pos(
                area,
                s,
                0,
                max_tick,
                crate::automation::evaluate(&lane.points, 0),
                auto_max,
            );
            for tick in (0..=max_tick).step_by(6) {
                let value = crate::automation::evaluate(&lane.points, tick);
                let p2 = auto_strip_pos(area, s, tick, max_tick, value, auto_max);
                painter.line_segment([previous, p2], Stroke::new(1.5 * s, p.led_accent));
                previous = p2;
            }
            if previous
                != auto_strip_pos(
                    area,
                    s,
                    max_tick,
                    max_tick,
                    crate::automation::evaluate(&lane.points, max_tick),
                    auto_max,
                )
            {
                let p2 = auto_strip_pos(
                    area,
                    s,
                    max_tick,
                    max_tick,
                    crate::automation::evaluate(&lane.points, max_tick),
                    auto_max,
                );
                painter.line_segment([previous, p2], Stroke::new(1.5 * s, p.led_accent));
            }
        }
        if view.source == PlaybackSource::Song {
            let x = auto_playhead_x(
                area,
                s,
                playhead_tick.min(u64::from(u32::MAX)) as u32,
                max_tick,
                auto_max,
            );
            painter.line_segment(
                [Pos2::new(x, strip.top()), Pos2::new(x, strip.bottom())],
                Stroke::new(1.5 * s, p.led_accent),
            );
        }
        let strip_resp = ui.interact(
            strip,
            ui.scope_id().with("timeline-auto-strip"),
            Sense::click_and_drag(),
        );
        let snap_on = state.record.snap;
        let snapped = |tick: u32| -> u32 {
            if snap_on {
                let step = crate::automation::SONG_SNAP_TICKS;
                (((tick + step / 2) / step) * step).min(max_tick)
            } else {
                tick.min(max_tick)
            }
        };
        let mut point_hit = false;
        let mut move_request = None;
        let mut select_point = None;
        for (index, point) in lane.points.iter().enumerate() {
            let centre = auto_strip_pos(area, s, point.tick, max_tick, point.value, auto_max);
            let rect = Rect::from_center_size(centre, vec2(9.0 * s, 9.0 * s));
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("timeline-auto-point", index)),
                Sense::click_and_drag(),
            );
            if resp.clicked() || resp.drag_started() {
                point_hit = true;
                select_point = Some(index);
            }
            if resp.drag_stopped()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                point_hit = true;
                let tick = snapped(auto_tick_from_x(area, s, pos.x, max_tick, auto_max));
                let value = auto_value_from_y(area, s, pos.y, auto_max);
                move_request = Some(Request::MovePoint {
                    device: owner,
                    lane: selected_lane_idx,
                    point: index,
                    tick,
                    value,
                });
            }
            let selected = panel_view(state).selected_point == Some(index);
            painter.rect_filled(
                rect,
                1.0 * s,
                if selected { p.lit_ink } else { p.led_accent },
            );
        }
        if let Some(point) = select_point {
            panel_view_mut(state).selected_point = Some(point);
        }
        if let Some(request) = move_request {
            state.timeline_request = Some(request);
        }
        if strip_resp.clicked()
            && !point_hit
            && let Some(pos) = strip_resp.interact_pointer_pos()
        {
            let tick = snapped(auto_tick_from_x(area, s, pos.x, max_tick, auto_max));
            let mut value = auto_value_from_y(area, s, pos.y, auto_max);
            if matches!(
                lane.target.value_kind(),
                crate::automation::ValueKind::Switch
            ) {
                value = if value >= 0.5 { 1.0 } else { 0.0 };
            }
            state.timeline_request = Some(Request::AddPoint {
                device: owner,
                lane: selected_lane_idx,
                tick,
                value,
            });
        }
    }
    if panel_view(state).env_view {
        let env_device = panel_view(state)
            .selected_device
            .or_else(|| view.lanes.first().map(|lane| lane.device));
        let env_bar = panel_view(state).selected_bar;
        if let Some(device) = env_device
            && arrangement.clip_ref_at(device, env_bar).is_some()
        {
            let envs = view.clip_envs.clone();
            let prefix = view
                .lanes
                .iter()
                .find(|lane| lane.device == device)
                .map(|lane| lane.name.as_str())
                .unwrap_or("TRACK");
            let title = format!("{} CLIP ENVELOPE", prefix);
            if panel_view(state).env_picker_open {
                let kind = view
                    .lanes
                    .iter()
                    .find(|lane| lane.device == device)
                    .map(|lane| lane.kind)
                    .unwrap_or(crate::device::DeviceKind::Acid);
                let all = crate::automation::AutomationTarget::catalogue(Some((device, kind)));
                let targets: Vec<crate::automation::AutomationTarget> = all
                    .into_iter()
                    .filter(|target| !envs.iter().any(|env| env.target == *target))
                    .collect();
                let card = picker_card_rect(area, s, targets.len());
                painter.rect_filled(card, 2.0 * s, p.panel);
                painter.rect_stroke(
                    card,
                    2.0 * s,
                    Stroke::new(1.0 * s, p.led_accent),
                    StrokeKind::Inside,
                );
                painter.text(
                    Pos2::new(card.left() + 6.0 * s, card.top() + 12.0 * s),
                    Align2::LEFT_CENTER,
                    title,
                    theme::legend(8.5 * s),
                    p.silkscreen,
                );
                let mut picked = None;
                for (index, target) in targets.iter().enumerate() {
                    let rect = auto_picker_key(area, s, index, targets.len());
                    let label = target.param_label();
                    let id = format!("timeline-env-pick-{}", index);
                    if super::controls::switch_key(
                        ui,
                        state,
                        super::controls::Key {
                            id: &id,
                            rect,
                            label: &label,
                            lit: false,
                            control: tips::Control::TimelineClipEnv,
                            target: None,
                        },
                        p,
                    ) {
                        picked = Some(*target);
                    }
                }
                if let Some(target) = picked {
                    state.timeline_view.env_picker_open = false;
                    state.timeline_request = Some(Request::AddClipLane {
                        device,
                        bar: env_bar,
                        target,
                    });
                }
            } else {
                let panel = auto_panel_rect(area, s, auto_max);
                painter.rect_filled(panel, 2.0 * s, p.panel);
                painter.rect_stroke(
                    panel,
                    2.0 * s,
                    Stroke::new(1.0 * s, p.led_accent),
                    StrokeKind::Inside,
                );
                painter.text(
                    Pos2::new(panel.left() + 6.0 * s, panel.top() + 12.0 * s),
                    Align2::LEFT_CENTER,
                    title,
                    theme::legend(8.5 * s),
                    p.silkscreen,
                );
                let max_rect = auto_max_cell(area, s, auto_max);
                if super::controls::switch_key(
                    ui,
                    state,
                    super::controls::Key {
                        id: "timeline-env-max",
                        rect: max_rect,
                        label: "MAX",
                        lit: auto_max,
                        control: tips::Control::TimelineAutoMax,
                        target: None,
                    },
                    p,
                ) {
                    let next = !panel_view(state).auto_max;
                    panel_view_mut(state).set_auto_max(next);
                }
                if !envs.is_empty() {
                    let selected_lane =
                        panel_view(state).env_lane.min(envs.len().saturating_sub(1));
                    let curve_rect = auto_curve_cell(area, s, auto_max);
                    let del_rect = auto_delete_point_cell(area, s, auto_max);
                    let curve_label = panel_view(state)
                        .env_point
                        .and_then(|point| envs[selected_lane].points.get(point))
                        .map(|point| point.curve.label())
                        .unwrap_or("CURVE");
                    if super::controls::switch_key(
                        ui,
                        state,
                        super::controls::Key {
                            id: "timeline-env-curve",
                            rect: curve_rect,
                            label: curve_label,
                            lit: false,
                            control: tips::Control::TimelineCurve,
                            target: None,
                        },
                        p,
                    ) && let Some(point) = panel_view(state).env_point
                    {
                        state.timeline_request = Some(Request::CycleClipCurve {
                            device,
                            bar: env_bar,
                            lane: selected_lane,
                            point,
                        });
                    }
                    if super::controls::switch_key(
                        ui,
                        state,
                        super::controls::Key {
                            id: "timeline-env-delete-point",
                            rect: del_rect,
                            label: "DEL PT",
                            lit: false,
                            control: tips::Control::TimelineDeletePoint,
                            target: None,
                        },
                        p,
                    ) && let Some(point) = panel_view(state).env_point
                    {
                        state.timeline_request = Some(Request::DeleteClipPoint {
                            device,
                            bar: env_bar,
                            lane: selected_lane,
                            point,
                        });
                    }
                    let mut action = None;
                    let rows = auto_visible_rows(area, s, auto_max);
                    let mut env_scroll = panel_view(state).env_scroll;
                    let mut env_seen = panel_view(state).env_scroll_seen;
                    keep_row_visible(
                        selected_lane,
                        &mut env_scroll,
                        &mut env_seen,
                        envs.len(),
                        rows,
                        refit_rows,
                    );
                    {
                        let view = panel_view_mut(state);
                        view.env_scroll = env_scroll;
                        view.env_scroll_seen = env_seen;
                        if refit_rows {
                            view.refit_rows = false;
                        }
                    }
                    let env_start = env_scroll;
                    for (slot, (index, envelope)) in envs
                        .iter()
                        .enumerate()
                        .skip(env_start)
                        .take(rows)
                        .enumerate()
                    {
                        let row = auto_lane_row_rect(area, s, slot, auto_max);
                        let selected = index == selected_lane;
                        painter.rect_filled(
                            row,
                            1.0 * s,
                            if selected { p.key_face } else { p.panel_raised },
                        );
                        let row_resp = ui.interact(
                            row,
                            ui.scope_id().with(("timeline-env-row", index)),
                            Sense::click(),
                        );
                        if row_resp.clicked() {
                            let v = panel_view_mut(state);
                            v.env_lane = index;
                            v.env_point = None;
                        }
                        let del_cell = auto_lane_delete_cell(area, s, slot, auto_max);
                        let del_id = format!("timeline-env-del-{}", index);
                        if super::controls::switch_key(
                            ui,
                            state,
                            super::controls::Key {
                                id: &del_id,
                                rect: del_cell,
                                label: "X",
                                lit: false,
                                control: tips::Control::TimelineClipEnv,
                                target: None,
                            },
                            p,
                        ) {
                            action = Some(Request::DeleteClipLane {
                                device,
                                bar: env_bar,
                                index,
                            });
                        }
                        let label_rect = Rect::from_min_max(
                            Pos2::new(del_cell.right() + 4.0 * s, row.top()),
                            Pos2::new(row.right() - 4.0 * s, row.bottom()),
                        );
                        let label = format!("{} {}", prefix, envelope.target.param_label());
                        let line = text::fit(
                            &painter,
                            &label,
                            theme::legend(8.0 * s),
                            label_rect.width().max(1.0),
                        );
                        painter.text(
                            Pos2::new(label_rect.left(), row.center().y),
                            Align2::LEFT_CENTER,
                            line,
                            theme::legend(8.0 * s),
                            if selected {
                                p.silkscreen
                            } else {
                                p.silkscreen_dim
                            },
                        );
                    }
                    paint_scrollbar(
                        &painter,
                        auto_list_rect(area, s, auto_max),
                        rows,
                        env_start,
                        envs.len(),
                        s,
                        p.silkscreen_dim,
                    );
                    if let Some(request) = action {
                        state.timeline_request = Some(request);
                    }
                    let lane = &envs[selected_lane];
                    let strip = auto_strip_rect(area, s, auto_max);
                    painter.rect_filled(strip, 2.0 * s, p.well);
                    painter.rect_stroke(
                        strip,
                        2.0 * s,
                        Stroke::new(1.0 * s, p.silkscreen_dim),
                        StrokeKind::Inside,
                    );
                    if !lane.points.is_empty() {
                        let mut previous = auto_strip_pos(
                            area,
                            s,
                            0,
                            TICKS_PER_BAR,
                            crate::automation::evaluate(&lane.points, 0),
                            auto_max,
                        );
                        for tick in (0..=TICKS_PER_BAR).step_by(3) {
                            let value = crate::automation::evaluate(&lane.points, tick);
                            let p2 = auto_strip_pos(area, s, tick, TICKS_PER_BAR, value, auto_max);
                            painter
                                .line_segment([previous, p2], Stroke::new(1.5 * s, p.led_accent));
                            previous = p2;
                        }
                    }
                    if view.source == PlaybackSource::Song
                        && env_bar == (playhead_tick / u64::from(TICKS_PER_BAR)) as u32
                    {
                        let x = auto_playhead_x(
                            area,
                            s,
                            (playhead_tick % u64::from(TICKS_PER_BAR)) as u32,
                            TICKS_PER_BAR,
                            auto_max,
                        );
                        painter.line_segment(
                            [Pos2::new(x, strip.top()), Pos2::new(x, strip.bottom())],
                            Stroke::new(1.5 * s, p.led_accent),
                        );
                    }
                    let strip_resp = ui.interact(
                        strip,
                        ui.scope_id().with("timeline-env-strip"),
                        Sense::click_and_drag(),
                    );
                    let grid = view
                        .clip_grid
                        .unwrap_or(acid_core::pattern::Grid::Sixteenth);
                    let cell_ticks = ticks_per_cell(grid);
                    let snap_on = state.record.snap;
                    let snapped = |tick: u32| -> u32 {
                        let tick = tick % TICKS_PER_BAR;
                        if snap_on && cell_ticks > 0 {
                            (tick - tick % cell_ticks) % TICKS_PER_BAR
                        } else {
                            tick
                        }
                    };
                    let mut point_hit = false;
                    let mut move_request = None;
                    let mut select_point = None;
                    for (index, point) in lane.points.iter().enumerate() {
                        let centre = auto_strip_pos(
                            area,
                            s,
                            point.tick,
                            TICKS_PER_BAR,
                            point.value,
                            auto_max,
                        );
                        let rect = Rect::from_center_size(centre, vec2(9.0 * s, 9.0 * s));
                        let resp = ui.interact(
                            rect,
                            ui.scope_id().with(("timeline-env-point", index)),
                            Sense::click_and_drag(),
                        );
                        if resp.clicked() || resp.drag_started() {
                            point_hit = true;
                            select_point = Some(index);
                        }
                        if resp.drag_stopped()
                            && let Some(pos) = resp.interact_pointer_pos()
                        {
                            point_hit = true;
                            let tick =
                                snapped(auto_tick_from_x(area, s, pos.x, TICKS_PER_BAR, auto_max));
                            let value = auto_value_from_y(area, s, pos.y, auto_max);
                            move_request = Some(Request::MoveClipPoint {
                                device,
                                bar: env_bar,
                                lane: selected_lane,
                                point: index,
                                tick,
                                value,
                            });
                        }
                        let selected = panel_view(state).env_point == Some(index);
                        painter.rect_filled(
                            rect,
                            1.0 * s,
                            if selected { p.lit_ink } else { p.led_accent },
                        );
                    }
                    if let Some(point) = select_point {
                        panel_view_mut(state).env_point = Some(point);
                    }
                    if let Some(request) = move_request {
                        state.timeline_request = Some(request);
                    }
                    if strip_resp.clicked()
                        && !point_hit
                        && let Some(pos) = strip_resp.interact_pointer_pos()
                    {
                        let tick =
                            snapped(auto_tick_from_x(area, s, pos.x, TICKS_PER_BAR, auto_max));
                        let mut value = auto_value_from_y(area, s, pos.y, auto_max);
                        if matches!(
                            lane.target.value_kind(),
                            crate::automation::ValueKind::Switch
                        ) {
                            value = if value >= 0.5 { 1.0 } else { 0.0 };
                        }
                        state.timeline_request = Some(Request::AddClipPoint {
                            device,
                            bar: env_bar,
                            lane: selected_lane,
                            tick,
                            value,
                        });
                    }
                }
            }
        }
    }

    // Selected-lane band and its DELETE key.
    painter.rect_filled(band, 2.0 * s, p.well);
    painter.rect_stroke(
        band,
        2.0 * s,
        Stroke::new(1.0 * s, p.silkscreen_dim),
        StrokeKind::Inside,
    );
    let selected_text = match panel_view(state).selected_placement {
        Some((device, index)) => arrangement
            .track(device)
            .and_then(|track| track.placements.get(index))
            .map(|placement| {
                let slot = match placement.clip {
                    crate::arrangement::ClipRef::Bank(id) => id.to_string(),
                    crate::arrangement::ClipRef::Owned(_) => "OWNED".to_string(),
                };
                format!(
                    "BAR {}  {}  {} BARS",
                    placement.start_bar + 1,
                    slot,
                    placement.bars
                )
            })
            .unwrap_or_else(|| "NO CLIP SELECTED".to_string()),
        None => "NO CLIP SELECTED".to_string(),
    };
    let keys_left = undo_edit_cell(area, s).left();
    let selected_line = text::fit(
        &painter,
        &selected_text,
        theme::legend(8.5 * s),
        (keys_left - band.left() - 12.0 * s).max(1.0),
    );
    painter.text(
        Pos2::new(band.left() + 6.0 * s, band.center().y),
        Align2::LEFT_CENTER,
        selected_line,
        theme::legend(8.5 * s),
        p.silkscreen,
    );
    let undo_edit_rect = undo_edit_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-undo-edit",
            rect: undo_edit_rect,
            label: "UNDO",
            lit: false,
            control: tips::Control::TimelineUndoEdit,
            target: None,
        },
        p,
    ) {
        press_undo_edit(state);
    }
    let split_rect = split_cell(area, s);
    let clicked_split = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-split",
            rect: split_rect,
            label: "SPLIT",
            lit: false,
            control: tips::Control::TimelineSplit,
            target: None,
        },
        p,
    );
    if clicked_split {
        press_split(state);
    }
    let dup_rect = duplicate_cell(area, s);
    let clicked_dup = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-duplicate",
            rect: dup_rect,
            label: "DUP",
            lit: false,
            control: tips::Control::TimelineDuplicate,
            target: None,
        },
        p,
    );
    if clicked_dup {
        press_duplicate(state);
    }
    let unique_rect = make_unique_cell(area, s);
    let clicked_unique = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-make-unique",
            rect: unique_rect,
            label: "MAKE UNIQUE",
            lit: false,
            control: tips::Control::TimelineMakeUnique,
            target: None,
        },
        p,
    );
    if clicked_unique {
        press_make_unique(state);
    }
    let capture_rect = capture_cell(area, s);
    let clicked_capture = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-capture",
            rect: capture_rect,
            label: "CAPTURE",
            lit: false,
            control: tips::Control::TimelineCapture,
            target: None,
        },
        p,
    );
    if clicked_capture {
        press_capture(state);
    }
    let place_rect = place_cell(area, s);
    let clicked_place = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-place",
            rect: place_rect,
            label: "PLACE",
            lit: false,
            control: tips::Control::TimelinePlace,
            target: None,
        },
        p,
    );
    if clicked_place {
        press_place(state);
    }
    let delete_rect = delete_cell(area, s);
    let clicked_delete = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-delete",
            rect: delete_rect,
            label: "DELETE",
            lit: false,
            control: tips::Control::TimelineDelete,
            target: None,
        },
        p,
    );
    if clicked_delete {
        press_delete(state);
    }
}

/// The device a clip-band action refers to: the selected lane, or the device owning the selected placement.
fn selected_device_or_placement(state: &PanelState) -> Option<usize> {
    panel_view(state).selected_device.or_else(|| {
        panel_view(state)
            .selected_placement
            .map(|(device, _)| device)
    })
}

/// The timeline face's buttons and their keyboard chords share these press helpers, so a shortcut and a click
/// can never disagree about what a control asks `main` or the record controller for.
pub(super) fn press_source(state: &mut PanelState) {
    let source = panel_view(state).source;
    state.timeline_request = Some(Request::SetSource(source.toggle()));
}

pub(super) fn press_loop(state: &mut PanelState) {
    state.timeline_request = Some(Request::ToggleLoop);
}

pub(super) fn press_clip_target(state: &mut PanelState) {
    state.record.targets.clip = !state.record.targets.clip;
}

pub(super) fn press_song_target(state: &mut PanelState) {
    state.record.targets.song = !state.record.targets.song;
}

pub(super) fn press_record_mode(state: &mut PanelState) {
    state.record.mode = state.record.mode.toggle();
}

pub(super) fn press_undo_rec(state: &mut PanelState) {
    if state.record.undo_available {
        state.timeline_request = Some(Request::UndoRecord);
    }
}

pub(super) fn press_follow(state: &mut PanelState) {
    state.timeline_view.follow = !state.timeline_view.follow;
}

pub(super) fn press_edit(state: &mut PanelState) {
    let Some(device) = selected_device_or_placement(state) else {
        return;
    };
    let bar = panel_view(state).selected_bar;
    if panel_view(state)
        .arrangement
        .placement_at(device, bar)
        .is_some()
    {
        state.timeline_request = Some(Request::OpenBar { device, bar });
    }
}

pub(super) fn press_snap(state: &mut PanelState) {
    state.record.snap = !state.record.snap;
    state.timeline_request = Some(Request::SetSnap(state.record.snap));
}

pub(super) fn press_auto_mode(state: &mut PanelState) {
    state.record.auto_mode = state.record.auto_mode.toggle();
    state.timeline_request = Some(Request::SetAutoMode(state.record.auto_mode));
}

pub(super) fn press_lane_picker(state: &mut PanelState) {
    if state.timeline_view.env_view {
        state.timeline_view.env_picker_open = !state.timeline_view.env_picker_open;
    } else {
        state.timeline_view.picker_open = !state.timeline_view.picker_open;
    }
}

pub(super) fn press_env_view(state: &mut PanelState) {
    state.timeline_view.env_view = !state.timeline_view.env_view;
    state.timeline_view.env_picker_open = false;
    state.timeline_request = Some(Request::SetClipEnvView(state.timeline_view.env_view));
}

pub(super) fn press_undo_edit(state: &mut PanelState) {
    state.timeline_request = Some(Request::UndoEdit);
}

pub(super) fn press_split(state: &mut PanelState) {
    if let Some(device) = selected_device_or_placement(state) {
        let bar = panel_view(state).selected_bar;
        state.timeline_request = Some(Request::Split { device, bar });
    }
}

pub(super) fn press_duplicate(state: &mut PanelState) {
    if let Some((device, index)) = panel_view(state).selected_placement {
        state.timeline_request = Some(Request::Duplicate { device, index });
    }
}

pub(super) fn press_make_unique(state: &mut PanelState) {
    if let Some(device) = selected_device_or_placement(state) {
        let bar = panel_view(state).selected_bar;
        state.timeline_request = Some(Request::MakeUnique { device, bar });
    }
}

pub(super) fn press_capture(state: &mut PanelState) {
    if let Some(device) = selected_device_or_placement(state) {
        let bar = panel_view(state).selected_bar;
        state.timeline_request = Some(Request::CapturePattern { device, bar });
    }
}

pub(super) fn press_place(state: &mut PanelState) {
    if let Some(device) = selected_device_or_placement(state) {
        let bar = panel_view(state).selected_bar;
        state.timeline_request = Some(Request::Place { device, bar });
    }
}

pub(super) fn press_delete(state: &mut PanelState) {
    if let Some((device, index)) = panel_view(state).selected_placement {
        state.timeline_request = Some(Request::Delete { device, index });
    }
}

fn panel_view(state: &PanelState) -> &View {
    &state.timeline_view
}

/// Paint the slim bar-editor strip over the machine editor: `BAR n` on the left and `BACK` on
/// the right. The machine's own editor still draws and handles edits underneath.
pub fn draw_bar_strip(ui: &mut Ui, state: &mut PanelState, area: Rect, s: f32, p: &theme::Palette) {
    let Some(bar) = state.bar_edit else {
        return;
    };
    let strip = bar_strip_rect(area, s);
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(strip, 2.0 * s, p.well);
    painter.rect_stroke(
        strip,
        2.0 * s,
        Stroke::new(1.0 * s, p.led_accent),
        StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(strip.left() + 6.0 * s, strip.center().y),
        Align2::LEFT_CENTER,
        format!("BAR {:02}", bar.bar + 1),
        theme::legend(9.0 * s),
        p.silkscreen,
    );
    let back = back_cell(area, s);
    if super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-back",
            rect: back,
            label: "BACK",
            lit: false,
            control: tips::Control::TimelineBack,
            target: None,
        },
        p,
    ) {
        state.timeline_request = Some(Request::CloseBar);
    }
}

fn panel_view_mut(state: &mut PanelState) -> &mut View {
    &mut state.timeline_view
}
