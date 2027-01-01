//! The bordered `RANDOM` section in the performance band.
//!
//! One LFO box wide and two LFO boxes tall, right-aligned in the performance band and flush with it:
//! `REPEAT RANDOM` and `BARS` across its top row on the same inset visual band as an LFO box's dials, and the
//! right-aligned bottom row holding `NOW` (under `REPEAT RANDOM`, the same height), `DENSITY` and the scale picker
//! (CHOPPER's `AMOUNT`). The box lives in [`layout::drum_boxes`] on every face; on `DRUMS` the bottom-right cell holds
//! `SWAP` with a `RESET` spare key in the heading column, and there is no scale picker or roll-mode key. The CHOPPER's
//! `RESET` lives in the `PATTERN` box.

use std::sync::Arc;

use eframe::egui::{self, Pos2, Rect, Ui, vec2};

use crate::chopper_control::ChopperControl;
use crate::device::DeviceKind;
use crate::random_control::RandomBoxControl;
use crate::repeat_random_control;
use crate::state::SharedState;

use super::controls;
use super::{
    PanelState, arrow_selector, boxed, knob, layout, learn, panel, scale, section_box, theme, tips,
    transport,
};

/// A single column-width boxed section's geometry, in window pixels.
///
/// `outer` is the bordered box; the rest are the key or cell rect each control is drawn in. `now` is the `NOW`
/// key rect — the same height as `repeat_random`, centred in the bottom row's first cell — while `density` and
/// `scale` are their cells. `scale_picker` is the 42-design-px-high arrow selector centred in the `scale` cell,
/// empty on the CHOPPER (whose `AMOUNT` dial fills the cell) and on `DRUMS`; while the song key is active it is
/// where the `FORCE NOW` key is drawn. `key` is the `KEY` toggle at heading spare index 0 on every scale-bearing
/// face, empty on `DRUMS` and `CHOPPER`; `mode` is the MONO/POLY key immediately right of `KEY` (heading spare
/// index 1) on the faces that roll chords, empty elsewhere. `swap` is the 42-design-px-high `SWAP` key in the
/// bottom-right cell on `DRUMS` (empty elsewhere) and `swap_reset` is that face's heading spare key at index 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RandomBoxLayout {
    pub outer: Rect,
    pub heading: Rect,
    pub repeat_random: Rect,
    pub bars: Rect,
    pub now: Rect,
    pub density: Rect,
    pub scale: Rect,
    pub scale_picker: Rect,
    pub key: Rect,
    pub mode: Rect,
    pub swap: Rect,
    pub swap_reset: Rect,
}

/// Lay the `RANDOM` section out for `kind`.
///
/// The box is the right-hand column of the three sections: width `boxed::column_width` and height two LFO boxes at the
/// design size (312 × 112 design px), laid out in [`layout::drum_boxes`] on every face.
pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> RandomBoxLayout {
    let band = layout::drum_boxes(l);
    let section = section_box::section_in(band, section_box::Column::Random);
    let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let repeat_width = layout::REPEAT_RANDOM_WIDTH * unit;
    let bars_width = layout::BARS_WIDTH * unit;
    let repeat_random = Rect::from_min_size(
        Pos2::new(section.main_top.left(), section.main_top.top()),
        vec2(repeat_width, section.main_top.height()),
    );
    let bars = Rect::from_min_size(
        Pos2::new(repeat_random.right() + gap, section.main_top.top()),
        vec2(bars_width, section.main_top.height()),
    );
    let bottom_cells = section_box::cells(section.main_bottom, 3);
    let scale_cell = bottom_cells[2];
    let scale_picker = match kind {
        DeviceKind::Drums | DeviceKind::Chopper => Rect::NOTHING,
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => {
            let height = (boxed::DIAL_BAND_HEIGHT * unit).min(scale_cell.height());
            Rect::from_min_size(
                Pos2::new(scale_cell.left(), scale_cell.center().y - height * 0.5),
                vec2(scale_cell.width(), height),
            )
        }
    };
    let now_cell = bottom_cells[0];
    let now_height = repeat_random.height();
    let now = Rect::from_min_size(
        Pos2::new(
            now_cell.left(),
            section.main_bottom.center().y - now_height * 0.5,
        ),
        vec2(now_cell.width(), now_height),
    );
    let swap = match kind {
        DeviceKind::Drums => Rect::from_min_size(
            Pos2::new(
                scale_cell.left(),
                section.main_bottom.center().y - now_height * 0.5,
            ),
            vec2(scale_cell.width(), now_height),
        ),
        DeviceKind::Acid
        | DeviceKind::Chopper
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => Rect::NOTHING,
    };
    let key = if kind.has_song_key() {
        let heading_width = boxed::heading_width(section.inner.width());
        boxed::spare_key_at(
            section.outer,
            section.heading.left(),
            heading_width,
            unit,
            0,
            section_box::SPARE_BOTTOM_INSET,
        )
    } else {
        Rect::NOTHING
    };
    let mode = if kind.random_chords() {
        // The mode key has the same size as an LFO box's wave-selector spare key: a spare key split from an LFO
        // heading column (the RANDOM box shares an LFO box's width), immediately right of `KEY` and bottoming on the
        // section's spare line so it aligns with the bottom row's `NOW`.
        let heading_width = boxed::heading_width(section.inner.width());
        boxed::spare_key_at(
            section.outer,
            section.heading.left(),
            heading_width,
            unit,
            1,
            section_box::SPARE_BOTTOM_INSET,
        )
    } else {
        Rect::NOTHING
    };
    let swap_reset = match kind {
        DeviceKind::Drums => {
            let heading_width = boxed::heading_width(section.inner.width());
            boxed::spare_key_at(
                section.outer,
                section.heading.left(),
                heading_width,
                unit,
                0,
                section_box::SPARE_BOTTOM_INSET,
            )
        }
        DeviceKind::Acid
        | DeviceKind::Chopper
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => Rect::NOTHING,
    };
    RandomBoxLayout {
        outer: section.outer,
        heading: section.heading,
        repeat_random,
        bars,
        now,
        density: bottom_cells[1],
        scale: scale_cell,
        scale_picker,
        key,
        mode,
        swap,
        swap_reset,
    }
}

/// Draw the `RANDOM` box for the face on the panel: border, title, both rows and their controls.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let b = layout(l, kind);
    let band_height = l.knobs.area.height();
    let learning = learn::active(state.learn);
    let face = state.face_device();

    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "RANDOM", "", s, p);
    if b.key != Rect::NOTHING {
        draw_force_key(state, shared, ui, b.key, s, p);
    }
    if b.mode != Rect::NOTHING {
        draw_roll_mode_key(state, shared, ui, b.mode, s, p);
    }
    if b.swap_reset != Rect::NOTHING {
        draw_swap_reset(state, shared, ui, b.swap_reset, s, p);
    }

    match kind {
        DeviceKind::Drums => {
            draw_generic_toggle(state, shared, ui, b.repeat_random, kind, s, p);
        }
        DeviceKind::Chopper => {
            draw_chopper_toggle(state, shared, ui, b.repeat_random, s, p);
        }
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => {
            draw_generic_toggle(state, shared, ui, b.repeat_random, kind, s, p);
        }
    }
    draw_bars(kind, state, shared, ui, b, s, p);

    // DENSITY is how much of the pattern a roll fills: 0 leaves the one guaranteed step, 1 fills every step. It lives
    // on the focused device's `SharedState`, so the dial reads and writes that device directly. On DRUMS with SWAP lit
    // the dial is greyed and face-inert: stored density is kept, and controllers and learns still write it.
    let swap_lit = match kind {
        DeviceKind::Drums => shared.drum_swap_mode(),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => false,
    };
    let density_target = RandomBoxControl::Density.learn_target(face);
    let before_density = shared.random_density();
    let mut density = before_density;
    let mut density_scratch = before_density;
    let density_value = if learning {
        &mut density_scratch
    } else {
        &mut density
    };
    let caption = format!("{:.0}%", density_value.clamp(0.0, 1.0) * 100.0);
    let response = perform_knob_enabled(
        ui,
        b.density,
        band_height,
        s,
        "density",
        &caption,
        density_value,
        p,
        !swap_lit,
    );
    learn::hover_tip_value(
        &response,
        state,
        tips::random_density_tip(kind, shared.random_mode()),
        density_target,
        || format!("{:.0}%", density_value.clamp(0.0, 1.0) * 100.0),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, density_target) {
        panel::learn_highlight(ui.painter(), b.density, s, p, outline);
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        controls::learn_pick(
            ui,
            state,
            &performance,
            "learn-random-density",
            b.density,
            density_target,
        );
    } else {
        let next = density_value.clamp(0.0, 1.0);
        if next != before_density {
            shared.set_random_density(next);
            state.dirty = true;
        }
    }

    // A chopper has no scale — its RANDOM rolls slice notes — so its scale cell is the AMOUNT dial instead, while its
    // RESET key lives in the PATTERN box. Drums have no scale: their scale cell holds SWAP.
    match kind {
        DeviceKind::Chopper => {
            draw_chopper_amount(state, shared, ui, b.scale, band_height, s, p);
        }
        DeviceKind::Drums => {
            draw_swap_key(state, shared, ui, b.swap, s, p);
        }
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer => {
            if shared.force_key_active() {
                draw_force_now_key(kind, state, shared, ui, b.scale_picker, s, p);
            } else {
                draw_scale_picker(kind, state, shared, ui, b, s, p);
            }
        }
    }

    let now_target = RandomBoxControl::Now.learn_target(face);
    if let Some(outline) = learn::outline(state.learn, &state.performance, now_target) {
        panel::learn_highlight(ui.painter(), b.now, s, p, outline);
    }
    if controls::switch_key_tip(
        ui,
        state,
        controls::Key {
            id: "randomise",
            rect: b.now,
            label: "NOW",
            lit: false,
            control: tips::Control::Randomise,
            target: Some(now_target),
        },
        tips::random_now_tip(kind, shared.random_mode()),
        p,
    ) {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, now_target);
        } else {
            super::actions::randomise(state, shared);
        }
    }
}

/// The `KEY` toggle at heading spare index 0 on every scale-bearing face: unavailable (painted dim and face-inert)
/// while the song key is `OFF`, lit while following, and learnable as `RandomBox { control: Key }` either way.
fn draw_force_key(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let target = RandomBoxControl::Key.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let key_available = shared.song_key().is_some();
    let active = shared.force_key();
    let response = ui.interact(
        rect,
        ui.scope_id().with("random-force-key"),
        egui::Sense::click(),
    );
    if key_available {
        boxed::paint_key(ui.painter(), rect, "KEY", active, s, p);
    } else {
        boxed::paint_key_disabled(ui.painter(), rect, "KEY", s, p);
    }
    if response.hovered() && (key_available || learning) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    learn::hover_tip(
        &response,
        state,
        tips::force_key_tip(active, key_available),
        target,
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if response.clicked() {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, target);
        } else if key_available {
            shared.set_force_key(!active);
            state.dirty = true;
        }
    }
}

/// The `FORCE NOW` key that stands in for the scale picker while `KEY` is active: snaps the pattern into the song
/// key at once. Learnable as `RandomBox { control: ForceNow }`.
fn draw_force_now_key(
    kind: DeviceKind,
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let target = RandomBoxControl::ForceNow.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if controls::switch_key_tip(
        ui,
        state,
        controls::Key {
            id: "force-now",
            rect,
            label: "FORCE NOW",
            lit: false,
            control: tips::Control::ForceNow,
            target: Some(target),
        },
        tips::force_now_tip(kind),
        p,
    ) {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, target);
        } else {
            super::actions::force_now(state, shared);
        }
    }
}

/// The `SWAP` mode key on `DRUMS`: lit while swap mode is on, and a click toggles the device's runtime mode without
/// dirtying the session. Learnable as `RandomBox { control: Swap }`.
fn draw_swap_key(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let lit = shared.drum_swap_mode();
    let target = RandomBoxControl::Swap.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let response = ui.interact(
        rect,
        ui.scope_id().with("random-swap"),
        egui::Sense::click(),
    );
    boxed::paint_key(ui.painter(), rect, "SWAP", lit, s, p);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    learn::hover_tip(&response, state, tips::drum_swap_tip(), target);
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if response.clicked() {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, target);
        } else {
            shared.set_drum_swap_mode(!lit);
        }
    }
}

/// The drum machine's `RESET` spare key: restores the identity voice mapping and leaves swap mode as set, without
/// dirtying the session. Learnable as `RandomBox { control: SwapReset }`.
fn draw_swap_reset(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let target = RandomBoxControl::SwapReset.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let response = ui.interact(
        rect,
        ui.scope_id().with("random-swap-reset"),
        egui::Sense::click(),
    );
    boxed::paint_key(ui.painter(), rect, "RESET", false, s, p);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    learn::hover_tip(&response, state, tips::drum_swap_reset_tip(), target);
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if response.clicked() {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, target);
        } else {
            shared.reset_drum_swap();
        }
    }
}

/// The `SCALE` picker: two stacked arrow keys stepping through `Scale::ALL` with wrapping ends and a value well
/// showing the scale's short name and the `SCALE` caption. Learnable as `RandomBox { control: Scale }`.
fn draw_scale_picker(
    kind: DeviceKind,
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    b: RandomBoxLayout,
    s: f32,
    p: &theme::Palette,
) {
    let current = shared.random_scale();
    let selector = arrow_selector::layout(b.scale_picker);
    let target = RandomBoxControl::Scale.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let tip = tips::random_scale_tip(kind, shared.random_mode());
    let mut delta = None;
    for (step, rect, up, key_id) in [
        (1i8, selector.up, true, "random-scale-up"),
        (-1i8, selector.down, false, "random-scale-down"),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(key_id), egui::Sense::CLICK);
        let scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        learn::hover_tip(&response, state, tip, target);
        if response.clicked() {
            if learning {
                learn::pick(state, &performance, target);
            } else {
                delta = Some(step);
            }
        }
    }
    let display_response = ui.interact(
        selector.display,
        ui.scope_id().with("random-scale-display"),
        egui::Sense::hover(),
    );
    learn::hover_tip(&display_response, state, tip, target);
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    arrow_selector::paint_well(
        ui.painter(),
        selector.display,
        current.name(),
        arrow_selector::value_ink(true, p),
        "SCALE",
        s,
        p,
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), b.scale_picker, s, p, outline);
    }
    let Some(delta) = delta else {
        return;
    };
    let len = scale::Scale::ALL.len() as isize;
    let next_index = (current.index() as isize + isize::from(delta)).rem_euclid(len) as usize;
    if next_index != current.index() {
        shared.set_random_scale(scale::Scale::ALL[next_index]);
        state.dirty = true;
    }
}

/// The MONO/POLY roll-mode key: heading spare index 1 on the seven chord-generating faces, immediately right of
/// `KEY`. `POLY` is the default and unlit; `MONO` is lit. Learnable as `RandomBox { control: Mode }`.
fn draw_roll_mode_key(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let mode = shared.random_mode();
    let target = RandomBoxControl::Mode.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let response = ui.interact(
        rect,
        ui.scope_id().with("random-mode"),
        egui::Sense::click(),
    );
    boxed::paint_key(ui.painter(), rect, mode.label(), mode.lit(), s, p);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    learn::hover_tip(&response, state, tips::roll_mode_tip(mode), target);
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if response.clicked() {
        if learning {
            let performance = Arc::clone(&state.performance);
            learn::pick(state, &performance, target);
        } else {
            shared.set_random_mode(mode.other());
            state.dirty = true;
        }
    }
}

/// The CHOPPER's `REPEAT RANDOM` key: teaches the shared RANDOM box target under the chopper's stable id.
fn draw_chopper_toggle(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::RepeatRandom;
    let lit = shared.repeat_random();
    let learning = learn::active(state.learn);
    let target = RandomBoxControl::RepeatRandom.learn_target(state.face_device());
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    let clicked = controls::switch_key_tip(
        ui,
        state,
        controls::Key {
            id: super::chopper_panel::control_id(control),
            rect,
            label: control.label(),
            lit,
            control: control.tip(),
            target: Some(target),
        },
        tips::repeat_random_tip(DeviceKind::Chopper, shared.random_mode()),
        p,
    );
    if !clicked {
        return;
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        learn::pick(state, &performance, target);
    } else {
        control.publish(shared, if lit { 0.0 } else { 1.0 });
        state.dirty = true;
    }
}

/// The generic `REPEAT RANDOM` key on every non-chopper face.
fn draw_generic_toggle(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    kind: DeviceKind,
    s: f32,
    p: &theme::Palette,
) {
    let lit = shared.repeat_random();
    let learning = learn::active(state.learn);
    let target = RandomBoxControl::RepeatRandom.learn_target(state.face_device());
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    let clicked = controls::switch_key_tip(
        ui,
        state,
        controls::Key {
            id: "repeat-random",
            rect,
            label: "REPEAT RANDOM",
            lit,
            control: tips::Control::RepeatRandom,
            target: Some(target),
        },
        tips::repeat_random_tip(kind, shared.random_mode()),
        p,
    );
    if !clicked {
        return;
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        learn::pick(state, &performance, target);
    } else {
        shared.set_repeat_random(!lit);
        state.dirty = true;
    }
}

/// The `BARS` picker: how many bars pass between `REPEAT RANDOM`'s rolls, 1 to 16, with its label inside the well.
fn draw_bars(
    kind: DeviceKind,
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    b: RandomBoxLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = match kind {
        DeviceKind::Drums
        | DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => b.bars,
    };
    let bars = shared.repeat_random_bars();
    let selector = arrow_selector::layout(cell);
    let target = RandomBoxControl::Bars.learn_target(state.face_device());
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let mut delta = None;
    for (which, rect, up) in [(1i8, selector.up, true), (-1i8, selector.down, false)] {
        let key_id = format!("repeat-random-bars-{}", if up { "up" } else { "down" });
        let response = ui.interact(rect, ui.scope_id().with(key_id), egui::Sense::CLICK);
        let scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        learn::hover(&response, state, tips::Control::RepeatRandomBars, target);
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, scale, p, outline);
        }
        if response.clicked() {
            if learning {
                learn::pick(state, &performance, target);
            } else {
                delta = Some(which);
            }
        }
    }
    let display_response = ui.interact(
        selector.display,
        ui.scope_id().with("repeat-random-bars-display"),
        egui::Sense::hover(),
    );
    learn::hover(
        &display_response,
        state,
        tips::Control::RepeatRandomBars,
        target,
    );
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    arrow_selector::paint_well(
        ui.painter(),
        selector.display,
        &bars.to_string(),
        arrow_selector::value_ink(true, p),
        "BARS",
        s,
        p,
    );
    let Some(delta) = delta else {
        return;
    };
    let next_bars = repeat_random_control::bars_next(bars, delta);
    if next_bars != bars {
        shared.set_repeat_random_bars(next_bars);
        state.dirty = true;
    }
}

/// The CHOPPER's `AMOUNT` dial in the RANDOM box's scale cell, where every other face keeps the scale.
fn draw_chopper_amount(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    cell: egui::Rect,
    band_height: f32,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::Amount;
    let before = control.read(shared);
    let learning = learn::active(state.learn);
    let target = control.learn_target(state.face_device());
    let mut value = before;
    let mut scratch = before;
    let value = if learning { &mut scratch } else { &mut value };
    let face = knob::small_face(cell, band_height, s);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(face.rect));
    cell_ui.set_clip_rect(cell);
    let response = knob::knob(
        &mut cell_ui,
        egui::Id::unique(super::chopper_panel::control_id(control)),
        control.label(),
        value,
        face.diameter,
        p,
    );
    learn::hover_value(&response, state, control.tip(), target, || {
        control.value_text(*value)
    });
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        controls::learn_pick(
            ui,
            state,
            &performance,
            "learn-chopper-amount",
            cell,
            target,
        );
    } else if *value != before {
        control.publish(shared, *value);
        state.dirty = true;
    }
}

/// A small knob in a performance-row cell: 42 px face and caption, centred in the full row-height cell.
#[allow(clippy::too_many_arguments)]
pub(super) fn perform_knob(
    ui: &mut egui::Ui,
    cell: egui::Rect,
    band_height: f32,
    s: f32,
    id: &str,
    label: &str,
    value: &mut f32,
    p: &theme::Palette,
) -> egui::Response {
    perform_knob_enabled(ui, cell, band_height, s, id, label, value, p, true)
}

/// The same dial, enabled or drawn dimmed and face-inert: the drum `DENSITY` dial while `SWAP` is lit is the disabled
/// form.
#[allow(clippy::too_many_arguments)]
fn perform_knob_enabled(
    ui: &mut egui::Ui,
    cell: egui::Rect,
    band_height: f32,
    s: f32,
    id: &str,
    label: &str,
    value: &mut f32,
    p: &theme::Palette,
    enabled: bool,
) -> egui::Response {
    let face = knob::small_face(cell, band_height, s);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(face.rect));
    cell_ui.set_clip_rect(cell);
    if enabled {
        knob::knob(
            &mut cell_ui,
            egui::Id::unique(id),
            label,
            value,
            face.diameter,
            p,
        )
    } else {
        knob::knob_disabled(
            &mut cell_ui,
            egui::Id::unique(id),
            label,
            *value,
            face.diameter,
            p,
        )
    }
}
