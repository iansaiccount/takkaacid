//! The song timeline face: lanes of pattern clips over bars, a ruler with loop markers and the
//! playhead, and the source/loop controls on its header.

use std::sync::Arc;

use eframe::egui::{Align2, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::arrangement::{Arrangement, Placement, TICKS_PER_BAR, compile};
use crate::device::Rack;
use crate::song::PlaybackSource;

use super::{PanelState, layout, text, theme, tips, transport};

const HEADER_H: f32 = 46.0;
const RULER_H: f32 = 20.0;
const BAND_H: f32 = 26.0;
const PAD: f32 = 6.0;
const LABEL_W: f32 = 150.0;
const BAR_W: f32 = 56.0;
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
const BACK_W: f32 = 56.0;
const STRIP_H: f32 = 26.0;
const BAND_KEY_OFFSET: f32 = DELETE_W
    + KEY_GAP
    + PLACE_W
    + KEY_GAP
    + CAPTURE_W
    + KEY_GAP
    + UNIQUE_W
    + KEY_GAP
    + DUP_W
    + KEY_GAP
    + SPLIT_W
    + KEY_GAP
    + UNDO_EDIT_W;

/// One device row on the timeline face, filled by `main` from the rack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaneMirror {
    pub device: usize,
    pub name: String,
    pub current: acid_core::pattern::PatternId,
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
#[derive(Clone, Default)]
pub struct View {
    pub arrangement: Arc<Arrangement>,
    pub source: PlaybackSource,
    pub playing: bool,
    pub playhead_tick: u64,
    pub lanes: Vec<LaneMirror>,
    pub selected_device: Option<usize>,
    pub selected_bar: u32,
    pub scroll_bar: u32,
    pub selected_placement: Option<(usize, usize)>,
    pub loop_drag: Option<LoopEdge>,
    pub clip_drag: Option<ClipDrag>,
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
}

/// Copy the rack's arrangement, source, playhead and lane list into the panel view without
/// clobbering the panel's selection, scroll or dragging state.
pub fn mirror(rack: &Rack, view: &mut View) {
    view.arrangement = Arc::new(rack.arrangement().clone());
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
    let before = view.scroll_bar;
    if view.selected_bar < view.scroll_bar {
        view.scroll_bar = view.selected_bar;
    }
    let _ = before;
}

fn publish(rack: &mut Rack, panel: &mut PanelState) {
    let compiled = compile(rack.arrangement(), rack);
    rack.song_runtime().publish_compiled(compiled);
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
            let tick = u64::from(rack.arrangement().loop_in.max(0)) * u64::from(TICKS_PER_BAR);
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
        Request::Place { device, bar } => {
            let Some((number, id)) = rack.devices().iter().find(|d| d.number == device).map(|d| {
                (
                    d.number,
                    acid_core::bank::PatternBank::id_of(d.bank.current()),
                )
            }) else {
                return false;
            };
            if rack.arrangement_mut().place_bank(number, bar, id) {
                panel.timeline_view.selected_device = Some(number);
                panel.timeline_view.selected_bar = bar;
                publish(rack, panel);
                true
            } else {
                false
            }
        }
        Request::Move {
            device,
            index,
            to_bar,
        } => {
            if rack.arrangement_mut().move_placement(device, index, to_bar) {
                panel.timeline_view.selected_bar = to_bar;
                panel.timeline_view.selected_device = Some(device);
                panel.timeline_view.selected_placement = Some((device, index));
                publish(rack, panel);
                true
            } else {
                false
            }
        }
        Request::Resize {
            device,
            index,
            bars,
        } => {
            if rack.arrangement_mut().resize_placement(device, index, bars) {
                panel.timeline_view.selected_device = Some(device);
                panel.timeline_view.selected_placement = Some((device, index));
                publish(rack, panel);
                true
            } else {
                false
            }
        }
        Request::Delete { device, index } => {
            if rack.arrangement_mut().remove_placement(device, index) {
                panel.timeline_view.selected_placement = None;
                publish(rack, panel);
                true
            } else {
                false
            }
        }
        Request::UndoRecord => false,
        Request::UndoEdit
        | Request::OpenBar { .. }
        | Request::CloseBar
        | Request::NavigateBar(_)
        | Request::Split { .. }
        | Request::Duplicate { .. }
        | Request::MakeUnique { .. }
        | Request::CapturePattern { .. } => false,
    }
}

/// The five middle bands the timeline face takes over.
pub fn timeline_area(layout: &layout::PanelLayout) -> Rect {
    layout::roll_area(layout)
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
    let band = band_rect(area, s);
    let inner = inner(area, s);
    Rect::from_min_max(
        Pos2::new(inner.left(), ruler.bottom()),
        Pos2::new(inner.right(), band.top().max(ruler.bottom())),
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
    band_key(area, s, DELETE_W + KEY_GAP, PLACE_W)
}

pub fn capture_cell(area: Rect, s: f32) -> Rect {
    band_key(area, s, DELETE_W + KEY_GAP + PLACE_W + KEY_GAP, CAPTURE_W)
}

pub fn make_unique_cell(area: Rect, s: f32) -> Rect {
    band_key(
        area,
        s,
        DELETE_W + KEY_GAP + PLACE_W + KEY_GAP + CAPTURE_W + KEY_GAP,
        UNIQUE_W,
    )
}

pub fn duplicate_cell(area: Rect, s: f32) -> Rect {
    band_key(
        area,
        s,
        DELETE_W + KEY_GAP + PLACE_W + KEY_GAP + CAPTURE_W + KEY_GAP + UNIQUE_W + KEY_GAP,
        DUP_W,
    )
}

pub fn split_cell(area: Rect, s: f32) -> Rect {
    band_key(
        area,
        s,
        DELETE_W
            + KEY_GAP
            + PLACE_W
            + KEY_GAP
            + CAPTURE_W
            + KEY_GAP
            + UNIQUE_W
            + KEY_GAP
            + DUP_W
            + KEY_GAP,
        SPLIT_W,
    )
}

pub fn undo_edit_cell(area: Rect, s: f32) -> Rect {
    band_key(
        area,
        s,
        DELETE_W
            + KEY_GAP
            + PLACE_W
            + KEY_GAP
            + CAPTURE_W
            + KEY_GAP
            + UNIQUE_W
            + KEY_GAP
            + DUP_W
            + KEY_GAP
            + SPLIT_W
            + KEY_GAP,
        UNDO_EDIT_W,
    )
}

pub fn edit_cell(area: Rect, s: f32) -> Rect {
    let header = header_rect(area, s);
    let readout = bar_readout(area, s);
    key_rect(readout.right() + KEY_GAP * s, header, s, EDIT_W)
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
    right_header_key(header_rect(area, s), s, 0.0, 78.0)
}

pub fn mode_cell(area: Rect, s: f32) -> Rect {
    right_header_key(header_rect(area, s), s, 78.0 + KEY_GAP, 68.0)
}

pub fn clip_cell(area: Rect, s: f32) -> Rect {
    right_header_key(
        header_rect(area, s),
        s,
        78.0 + KEY_GAP + 68.0 + KEY_GAP,
        52.0,
    )
}

pub fn song_cell(area: Rect, s: f32) -> Rect {
    right_header_key(
        header_rect(area, s),
        s,
        78.0 + KEY_GAP + 68.0 + KEY_GAP + 52.0 + KEY_GAP,
        52.0,
    )
}

fn lane_arm_width() -> f32 {
    32.0
}

pub fn lane_note_cell(lane: Rect, s: f32) -> Rect {
    let w = lane_arm_width() * s;
    let h = (lane.height() - 4.0 * s).max(1.0);
    let auto = lane_auto_cell(lane, s);
    let left = auto.left() - KEY_GAP * s - w;
    Rect::from_min_size(Pos2::new(left, lane.center().y - h * 0.5), vec2(w, h))
}

pub fn lane_auto_cell(lane: Rect, s: f32) -> Rect {
    let w = lane_arm_width() * s;
    let h = (lane.height() - 4.0 * s).max(1.0);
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

pub fn lane_rect(area: Rect, s: f32, index: usize, count: usize) -> Rect {
    let lanes = lanes_rect(area, s);
    let count = count.max(1);
    let height = lanes.height() / count as f32;
    let top = lanes.top() + index as f32 * height;
    Rect::from_min_max(
        Pos2::new(lanes.left(), top),
        Pos2::new(lanes.right(), top + height),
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

/// Paint the timeline face. A control that asks `main` for something stores it on
/// `PanelState::timeline_request`; the frame's click events are read here.
pub fn draw(
    ui: &mut Ui,
    state: &mut PanelState,
    _shared: &crate::state::SharedState,
    area: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let view = panel_view(state).clone();
    let arrangement = Arc::clone(&view.arrangement);
    let source = view.source;
    let playing = view.playing;
    let playhead_tick = view.playhead_tick;
    let scroll = view.scroll_bar;
    let visible = visible_bars(area, s);
    let ruler = ruler_rect(area, s);
    let lanes = lanes_rect(area, s);
    let band = band_rect(area, s);

    // Scroll the visible bar window with the wheel over the timeline.
    let whole = area;
    let hover = ui.interact(
        whole,
        ui.scope_id().with("timeline-face-hover"),
        Sense::hover(),
    );
    if hover.hovered() {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let bars = (wheel / bar_width(s)).round() as i32;
            let next = (scroll as i32 - bars).max(0) as u32;
            if next != scroll {
                panel_view_mut(state).scroll_bar = next;
            }
        }
    }

    // Header: source key, loop key, bar readout.
    let source_rect = source_cell(area, s);
    let clicked_source = super::controls::switch_key(
        ui,
        state,
        super::controls::Key {
            id: "timeline-source",
            rect: source_rect,
            label: source.label(),
            lit: source == PlaybackSource::Song,
            control: tips::Control::TimelineSource,
            target: None,
        },
        p,
    );
    if clicked_source {
        state.timeline_request = Some(Request::SetSource(source.toggle()));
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
        state.timeline_request = Some(Request::ToggleLoop);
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
        state.record.targets.clip = !state.record.targets.clip;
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
        state.record.targets.song = !state.record.targets.song;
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
            lit: state.record.mode == crate::record::RecordMode::Replace,
            control: tips::Control::RecordMode,
            target: None,
        },
        p,
    ) {
        state.record.mode = state.record.mode.toggle();
    }
    let undo_rect = undo_rec_cell(area, s);
    if super::controls::switch_key(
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
    ) {
        state.timeline_request = Some(Request::UndoRecord);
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
        let selected = panel_view(state).selected_device.or_else(|| {
            panel_view(state)
                .selected_placement
                .map(|(device, _)| device)
        });
        if let Some(device) = selected {
            let bar = panel_view(state).selected_bar;
            if arrangement.placement_at(device, bar).is_some() {
                state.timeline_request = Some(Request::OpenBar { device, bar });
            }
        }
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
    painter.text(
        readout.center(),
        Align2::CENTER_CENTER,
        format!("BAR {:02}", play_bar + 1),
        theme::legend(9.0 * s),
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
    if arrangement.loop_on {
        let x0 = bar_x(area, s, arrangement.loop_in, scroll);
        let x1 = bar_x(area, s, arrangement.loop_out, scroll);
        let left = x0.max(ruler.left());
        let right = x1.min(ruler.right());
        if right > left {
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(left, ruler.top()),
                    Pos2::new(right, lanes.bottom()),
                ),
                0.0,
                p.led_accent.gamma_multiply(0.12),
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
            [Pos2::new(x, ruler.top()), Pos2::new(x, lanes.bottom())],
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
    for (edge, bar) in [
        (LoopEdge::Start, arrangement.loop_in),
        (LoopEdge::End, arrangement.loop_out),
    ] {
        let x = bar_x(area, s, bar, scroll);
        if x < ruler.left() - 6.0 * s || x > ruler.right() + 6.0 * s {
            continue;
        }
        let colour = if arrangement.loop_on {
            p.led_accent
        } else {
            p.silkscreen_dim
        };
        let marker = Rect::from_center_size(
            Pos2::new(x, ruler.center().y),
            vec2(5.0 * s, ruler.height() * 0.9),
        );
        painter.rect_filled(marker, 1.0 * s, colour);
        let _ = edge;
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
            let near = |bar: u32| (pos.x - bar_x(area, s, bar, scroll)).abs() <= 6.0 * s;
            if ruler_resp.drag_started() {
                if near(arrangement.loop_in) {
                    panel_view_mut(state).loop_drag = Some(LoopEdge::Start);
                } else if near(arrangement.loop_out) {
                    panel_view_mut(state).loop_drag = Some(LoopEdge::End);
                }
            } else if ruler_resp.clicked() {
                let bar = bar_at(area, s, pos.x, scroll);
                panel_view_mut(state).selected_bar = bar;
                panel_view_mut(state).selected_device =
                    arrangement.tracks.first().map(|t| t.device);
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

    // Lanes and clip blocks.
    let lane_count = view.lanes.len();
    let mut block_texts: Vec<(Rect, String, bool)> = Vec::new();
    for (lane_index, lane) in view.lanes.iter().enumerate() {
        let rect = lane_rect(area, s, lane_index, lane_count);
        let selected = panel_view(state).selected_device == Some(lane.device);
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
        let note_rect = lane_note_cell(rect, s);
        let auto_rect = lane_auto_cell(rect, s);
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
                p.silkscreen
            } else {
                p.silkscreen_dim
            },
        );
        let arms = state.record.arms_for(lane.device);
        let note_id = format!("timeline-note-{}", lane.device);
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: &note_id,
                rect: note_rect,
                label: "NOTE",
                lit: arms.note,
                control: tips::Control::RecordNoteArm,
                target: None,
            },
            p,
        ) {
            state.record.arms_mut(lane.device).note = !arms.note;
        }
        let auto_id = format!("timeline-auto-{}", lane.device);
        if super::controls::switch_key(
            ui,
            state,
            super::controls::Key {
                id: &auto_id,
                rect: auto_rect,
                label: "AUTO",
                lit: arms.auto,
                control: tips::Control::RecordAutoArm,
                target: None,
            },
            p,
        ) {
            state.record.arms_mut(lane.device).auto = !arms.auto;
        }
        let Some(track) = arrangement.track(lane.device) else {
            continue;
        };
        for (index, placement) in track.placements.iter().enumerate() {
            let rect = clip_rect(area, s, placement, scroll);
            let lane_box = lane_rect(area, s, lane_index, lane_count);
            let full_rect = Rect::from_min_max(
                Pos2::new(rect.left(), lane_box.top() + 3.0 * s),
                Pos2::new(rect.right(), lane_box.bottom() - 3.0 * s),
            );
            let visible_rect = full_rect.intersect(lanes);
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
                view.selected_device = Some(lane.device);
                view.selected_bar = click_bar;
                view.selected_placement = Some((lane.device, index));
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
            let selected_clip = panel_view(state).selected_placement == Some((lane.device, index));
            let label = match placement.clip {
                crate::arrangement::ClipRef::Bank(id) => id.to_string(),
                crate::arrangement::ClipRef::Owned(_) => "OWN".to_string(),
            };
            let label = if placement.bars > 1 {
                format!("{label} x{}", placement.bars)
            } else {
                label
            };
            block_texts.push((full_rect, label, selected_clip));
        }
    }
    // Paint the blocks after the interactions so their labels sit above the lane rules.
    for (rect, label, selected) in block_texts {
        let fill = match panel_view(state).selected_placement {
            Some(_) if selected => p.key_face,
            _ => p.panel_raised,
        };
        painter.rect_filled(rect, 2.0 * s, fill);
        painter.rect_stroke(
            rect,
            2.0 * s,
            Stroke::new(1.5 * s, if selected { p.led_accent } else { p.silkscreen }),
            StrokeKind::Inside,
        );
        let clip_rect_visible = rect.intersect(lanes);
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
    let selected_device = panel_view(state).selected_device.or_else(|| {
        panel_view(state)
            .selected_placement
            .map(|(device, _)| device)
    });
    let selected_bar = panel_view(state).selected_bar;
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
        state.timeline_request = Some(Request::UndoEdit);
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
    if clicked_split && let Some(device) = selected_device {
        state.timeline_request = Some(Request::Split {
            device,
            bar: selected_bar,
        });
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
    if clicked_dup && let Some((device, index)) = panel_view(state).selected_placement {
        state.timeline_request = Some(Request::Duplicate { device, index });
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
    if clicked_unique && let Some(device) = selected_device {
        state.timeline_request = Some(Request::MakeUnique {
            device,
            bar: selected_bar,
        });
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
    if clicked_capture && let Some(device) = selected_device {
        state.timeline_request = Some(Request::CapturePattern {
            device,
            bar: selected_bar,
        });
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
    if clicked_place && let Some(device) = selected_device {
        state.timeline_request = Some(Request::Place {
            device,
            bar: selected_bar,
        });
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
    if clicked_delete && let Some((device, index)) = panel_view(state).selected_placement {
        state.timeline_request = Some(Request::Delete { device, index });
    }
    let _ = (playing, visible, BAND_KEY_OFFSET);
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

// A transport request type alias keeps the unused import visible to docs while the face's keys are
// driven by `super::controls::switch_key`; the timeline's own transport requests go through
// `Request::SetSource` / `Request::Seek`.
#[allow(dead_code)]
fn _transport_request_type(_: transport::Request) {}
