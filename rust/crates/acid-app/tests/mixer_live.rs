//! The `MIX` face, driven through real egui frames: the key, the swap, and the one atomic the fader and the knob share.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::device::{DeviceKind, GlobalMix};
use acid_app::effects::{EffectKind, Routing};
use acid_app::midi::performance::{DeviceScope, EffectScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::{self, PanelState, bottom_row, dispatch, layout};
use common::{
    click, design_screen, hover, painted_circles, painted_rects, painted_strokes, painted_text,
    painted_text_rects, run_frame, screen,
};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

/// A press, three moved frames and a release — the harness has no drag of its own, and a relative drag needs the frames
/// between the two ends to accumulate.
///
/// **The screen is the caller's**, and it must be the size the rects were measured at: `screen` is 110 px shorter than the
/// design, so the face letterboxes to 0.836 and a fader's design-pixel centre lands off the panel entirely. Every caller here
/// measures at `design_screen`; the 0.65x test measures and drives at its own.
fn drag_knob(
    ctx: &Context,
    screen: eframe::egui::Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    dy: f32,
) {
    // The pointer has to be *over* the control before the button goes down: egui routes a press to whatever the last known
    // pointer position is over, and a press with the pointer still at the origin lands on nothing.
    common::run_in(ctx, screen, panel, shared, vec![Event::PointerMoved(at)]);
    common::run_in(
        ctx,
        screen,
        panel,
        shared,
        vec![common::press(at, Modifiers::NONE)],
    );
    for step in 1..=3 {
        let moved = Pos2::new(at.x, at.y + dy * step as f32 / 3.0);
        common::run_in(ctx, screen, panel, shared, vec![Event::PointerMoved(moved)]);
    }
    common::run_in(
        ctx,
        screen,
        panel,
        shared,
        vec![common::release(Pos2::new(at.x, at.y + dy))],
    );
}

/// The mixer's geometry at the design size.
fn strips_area() -> eframe::egui::Rect {
    layout::mixer_areas(&layout::layout(design_screen())).strips
}

/// The reverb band's geometry, likewise at the design size.
fn upper_band() -> eframe::egui::Rect {
    layout::mixer_areas(&layout::layout(design_screen())).band
}

/// The console's card anchor: the strips and band together, which the effect picker and sidechain card centre on.
fn card_panel() -> eframe::egui::Rect {
    layout::mixer_areas(&layout::layout(design_screen())).card_panel()
}

#[test]
fn the_switch_row_has_a_mix_key_and_it_toggles_the_face() {
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let shared = SharedState::new();
    let at = bottom_row::cell(layout::layout(screen()).actions, bottom_row::Action::Mix).center();
    click(&ctx, &mut panel, &shared, at);
    assert!(panel.mixer, "MIX opens the console");
    click(&ctx, &mut panel, &shared, at);
    assert!(!panel.mixer, "and MIX again puts it away");
}

#[test]
fn a_one_device_rack_keeps_its_strip_width_and_puts_the_master_at_the_wall() {
    let area = strips_area();
    let cells = layout::mixer_strip_cells(area, 1);
    assert_eq!(cells.len(), 1);
    assert!(
        (cells[0].width() - layout::mixer_column_width(area)).abs() < 0.5,
        "a lone strip is not stretched: {}",
        cells[0].width()
    );
    assert_eq!(layout::master_cell(area).right(), area.right());
}

/// The meter's segment fills this frame. Its well is the whole column and the segments sit inside it, so the segments are every
/// filled rect in the column except the column itself.
fn meter_segments(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    meter: eframe::egui::Rect,
) -> Vec<eframe::egui::Color32> {
    let output = run_frame(ctx, design_screen(), panel, shared, vec![]);
    common::painted_rects(&output)
        .into_iter()
        .filter(|(rect, _)| *rect != meter && meter.contains_rect(*rect))
        .map(|(_, fill)| fill)
        .collect()
}

#[test]
fn a_strips_meter_lights_the_segments_its_peak_reaches() {
    // The meter is the one control with nothing to write back: a strip's published peak is drawn as segments, and the panel's
    // own repaint is what makes them move. So the assertion is on the paint.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let meter = ui::mixer_panel::strip_rects(strips_area(), 1)[0].meter;
    let dark = meter_segments(&ctx, &mut panel, &shared, meter);
    assert_eq!(dark.len(), 16, "the column is sixteen segments");
    let unlit = dark[0];
    assert!(
        dark.iter().all(|fill| *fill == unlit),
        "with nothing sounding, every segment is dark"
    );
    shared.peak.set(0.9);
    let lit = meter_segments(&ctx, &mut panel, &shared, meter);
    let on = lit.iter().filter(|fill| **fill != unlit).count();
    assert_eq!(
        on, 15,
        "a peak of 0.9 reaches fifteen of the sixteen segments"
    );
}

#[test]
fn clicking_a_strip_selects_that_device() {
    // The strip band's own `Select` request: the lit cell above the face and the mixer cannot disagree about which device is
    // showing, because the click on a strip is the same request the strip band sends.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared), SharedState::new()],
        ..PanelState::default()
    };
    let at = ui::mixer_panel::strip_rects(strips_area(), 2)[1]
        .name
        .center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::Select(1)),
        "a click on the second strip selects the second device"
    );
}

#[test]
fn the_machines_are_gone_and_the_strips_are_there() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(
        !words.iter().any(|line| line == "CUT OFF"),
        "the knob row is gone with the machines"
    );
    assert!(
        !words.iter().any(|line| line == "CLEAR"),
        "the performance row is gone too"
    );
    assert!(
        words.iter().any(|line| line == "MIX"),
        "and the way back is on the switch row"
    );
    assert!(
        words.iter().any(|line| line == "PAN"),
        "a strip's controls are there instead"
    );
}

#[test]
fn the_top_bands_volume_knob_is_not_drawn_in_the_mixer() {
    // A click where the knob sits changes the volume on the machine face and does nothing in the mixer: the knob is not
    // painted there, so nothing is hit-tested — the fader is the one live view of this number.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let at = acid_app::ui::panel::volume_knob_rect(layout::layout(screen()).top).center();
    click(&ctx, &mut panel, &shared, at);
    let before = shared.volume.get();
    panel.mixer = true;
    panel.states = vec![Arc::clone(&shared)];
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        shared.volume.get(),
        before,
        "the mixer draws no second volume knob"
    );
}

#[test]
fn a_learn_cannot_pick_the_volume_knob_the_mixer_does_not_draw() {
    // A knob that is not painted cannot be picked: with the console up the level's one live control is the strip's fader, so a
    // click where the knob used to be must neither choose `VOLUME` for a learn nor draw its ring on bare face.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        learn: ui::learn::Step::Choosing,
        ..PanelState::default()
    };
    let at = acid_app::ui::panel::volume_knob_rect(layout::layout(screen()).top).center();
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(
        panel.learn,
        ui::learn::Step::Choosing,
        "the undrawn knob is not a learn target in the mixer"
    );
}

#[test]
fn a_fader_drag_writes_the_volume_the_knob_writes() {
    // The round's central claim, as a test: one atomic, two views.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let area = strips_area();
    let fader = ui::mixer_panel::strip_rects(area, 1)[0].fader.center();
    let before = shared.volume.get();
    // Up is louder, which is what a fader means: a 40 px pull up over a 156 px track is a quarter of the travel.
    drag_knob(&ctx, design_screen(), &mut panel, &shared, fader, -40.0);
    assert!(
        shared.volume.get() > before,
        "the fader moved the machine's own volume: {} was {before}",
        shared.volume.get()
    );
}

#[test]
fn escape_leaves_the_mixer_when_no_card_is_up() {
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        learn: ui::learn::Step::Choosing,
        ..PanelState::default()
    };
    // A learn in progress is still the thing Escape gives up first: the console is a face, and it is the last rung of the ladder
    // the design pinned (`01-the-track-mixer.md`, *The face* → Leaving), so one Escape ends the learn and the next gives the
    // console back.
    assert!(
        dispatch::escape(&mut panel, &shared),
        "Escape had something to give up"
    );
    assert_eq!(
        panel.learn,
        ui::learn::Step::Idle,
        "a learn in progress was in front of the console"
    );
    assert!(panel.mixer, "and the console is still up");
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(!panel.mixer, "then Escape gives the mixer up");
    assert!(
        !dispatch::escape(&mut panel, &shared),
        "with nothing left, Escape has nothing to do"
    );
}

#[test]
fn the_master_fader_drag_writes_the_global_master() {
    // Down, not up: the master opens at unity, so a pull towards the player is the only direction that can show the drag
    // arrived at all. An upward drag would pass on the launch value whether the fader worked or not.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::new(GlobalMix::default()),
        ..PanelState::default()
    };
    let global = Arc::clone(&panel.global);
    let strip_volume = shared.volume.get();
    assert_eq!(global.master.get(), 1.0, "the master opens at unity");
    let master = layout::master_cell(strips_area());
    let cap = ui::mixer_panel::master_fader_rect(master, 1.0).center();
    // 40 px over the fader's 156 px of travel is a quarter of the range.
    drag_knob(&ctx, design_screen(), &mut panel, &shared, cap, 40.0);
    assert!(
        global.master.get() < 0.9,
        "the master fader moved the global gain: {}",
        global.master.get()
    );
    assert_eq!(
        shared.volume.get(),
        strip_volume,
        "and not a strip's volume"
    );
}

#[test]
fn the_master_clip_lamp_holds_after_a_clip_and_clears() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(GlobalMix::default());
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let lamp = ui::mixer_panel::clip_lamp_rect(layout::master_cell(strips_area()), 1.0);
    assert!(
        layout::master_cell(strips_area()).contains_rect(lamp),
        "the lamp sits inside the master column"
    );
    global.clip.store(true, Ordering::Relaxed);
    drop(run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        Vec::new(),
    ));
    assert!(
        !global.clip.load(Ordering::Relaxed),
        "one frame consumes the clip flag"
    );
    assert!(panel.clip_lit(), "the lamp holds once a clip was seen");
    panel.clip_until = Some(std::time::Instant::now() - std::time::Duration::from_millis(1));
    assert!(!panel.clip_lit(), "the lamp clears after its hold");
    let tip = common::hover(&ctx, &mut panel, &shared, design_screen(), lamp.center());
    assert!(
        tip.iter().any(|line| line.contains("MIX CLIP")),
        "the clip lamp explains itself: {tip:?}"
    );
}

#[test]
fn the_solo_key_asks_to_toggle_that_strip_and_explains_itself() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strip = &ui::mixer_panel::strip_rects(strips_area(), 1)[0];
    assert!(
        strip.solo.right() <= strip.mute.left(),
        "SOLO and MUTE sit side by side"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.solo.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickSolo {
            index: 0,
            chain: false
        }),
        "SOLO asks the rack to toggle this strip"
    );
    panel.device_request = None;
    panel.solo = vec![panel.performance.focus_device()];
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        Vec::new(),
    ));
    assert!(
        words.iter().any(|line| line == "SOLO ON"),
        "the soloed strip's key reads SOLO ON: {words:?}"
    );

    // Two strips in one solo chain both read SOLO ON.
    let second = SharedState::new();
    let mut two = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared), Arc::clone(&second)],
        ..PanelState::default()
    };
    two.strip.cells = vec![
        ui::strip::StripCell {
            name: "ACID 1".to_string(),
            kind: DeviceKind::Acid,
            number: 1,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
        ui::strip::StripCell {
            name: "ACID 2".to_string(),
            kind: DeviceKind::Acid,
            number: 2,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
    ];
    two.solo = vec![1, 2];
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut two,
        &shared,
        Vec::new(),
    ));
    assert_eq!(
        words.iter().filter(|line| *line == "SOLO ON").count(),
        2,
        "both strips in the solo chain read SOLO ON: {words:?}"
    );
    assert!(
        !words.iter().any(|line| line == "SOLO OFF"),
        "no strip in the chain reads SOLO OFF: {words:?}"
    );
    panel.solo = Vec::new();
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        Vec::new(),
    ));
    assert!(
        words.iter().any(|line| line == "SOLO OFF"),
        "an unsoloed strip's key reads SOLO OFF: {words:?}"
    );
    panel.learn = ui::learn::Step::Choosing;
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, Vec::new());
    assert!(
        common::painted_strokes(&output)
            .iter()
            .any(|(rect, stroke)| {
                stroke.color == acid_app::ui::theme::BLACK.learn_target
                    && rect.contains(strip.solo.center())
            }),
        "SOLO wears the pick outline while LEARN is choosing"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.solo.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.device_request, None, "picking does not toggle SOLO");
    assert_eq!(
        panel.learn,
        ui::learn::Step::Listening(PerformanceTarget::Solo {
            device: DeviceScope::Device(panel.performance.focus_device()),
        })
    );
    panel.learn = ui::learn::Step::Idle;
    let tip = common::hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        strip.solo.center(),
    );
    assert!(
        tip.iter().any(|line| line.contains("MIX SOLO")),
        "SOLO explains itself: {tip:?}"
    );
}

#[test]
fn shift_click_on_the_mix_solo_or_mute_asks_for_the_chain() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strip = &ui::mixer_panel::strip_rects(strips_area(), 1)[0];

    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.solo.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickSolo {
            index: 0,
            chain: true
        }),
        "Shift-click on SOLO asks for the solo chain"
    );

    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.mute.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickMute {
            index: 0,
            chain: true
        }),
        "Shift-click on MUTE asks for the mute chain"
    );

    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.solo.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickSolo {
            index: 0,
            chain: false
        }),
        "a plain click on SOLO still asks for a normal click"
    );

    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.mute.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickMute {
            index: 0,
            chain: false
        }),
        "a plain click on MUTE still asks for a normal click"
    );
}

#[test]
fn the_lock_keys_send_a_normal_strip_click_and_a_shift_chain_click() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strip = &ui::mixer_panel::strip_rects(strips_area(), 1)[0];
    assert!(
        strip.solo.bottom() <= strip.key_lock.top(),
        "the lock row sits beneath SOLO and MUTE"
    );
    assert!(
        strip.key_lock.right() <= strip.auto_lock.left(),
        "the two lock keys sit side by side"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.key_lock.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickKeyboardLock {
            index: 0,
            chain: false
        }),
        "a normal KEY LOCK click asks to isolate this strip's device"
    );
    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.key_lock.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickKeyboardLock {
            index: 0,
            chain: true
        }),
        "a Shift-click on KEY LOCK asks to add or remove this strip's device in the chain"
    );
    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.auto_lock.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickAutomationLock {
            index: 0,
            chain: false
        }),
        "a normal AUTO LOCK click asks to isolate this strip's device"
    );
    panel.device_request = None;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.auto_lock.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(acid_app::device::Request::ClickAutomationLock {
            index: 0,
            chain: true
        }),
        "a Shift-click on AUTO LOCK asks to add or remove this strip's device in the chain"
    );
    panel.device_request = None;

    let device = panel.performance.focus_device();
    panel.performance.set_keyboard_locks(vec![device]);
    panel.performance.set_automation_locks(vec![device]);
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, Vec::new());
    let accent = ui::theme::BLACK.led_accent;
    let stroke_at = |target: Rect| {
        common::painted_strokes(&output)
            .into_iter()
            .find(|(rect, _)| {
                (rect.left() - target.left()).abs() < 1.0
                    && (rect.top() - target.top()).abs() < 1.0
                    && (rect.width() - target.width()).abs() < 1.0
                    && (rect.height() - target.height()).abs() < 1.0
            })
            .map(|(_, stroke)| stroke.color)
    };
    assert_eq!(stroke_at(strip.key_lock), Some(accent));
    assert_eq!(stroke_at(strip.auto_lock), Some(accent));

    panel.learn = ui::learn::Step::Choosing;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.key_lock.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request, None,
        "picking does not toggle the lock, even with Shift"
    );
    assert_eq!(
        panel.learn,
        ui::learn::Step::Listening(PerformanceTarget::KeyboardLock {
            device: DeviceScope::Device(device),
        })
    );
    panel.learn = ui::learn::Step::Choosing;
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.auto_lock.center(),
        Modifiers::SHIFT,
    );
    assert_eq!(panel.device_request, None);
    assert_eq!(
        panel.learn,
        ui::learn::Step::Listening(PerformanceTarget::AutomationLock {
            device: DeviceScope::Device(device),
        })
    );
}

#[test]
fn the_lock_keys_light_for_every_member_of_a_chain() {
    let ctx = Context::default();
    let states = vec![SharedState::new(), SharedState::new(), SharedState::new()];
    let mut panel = PanelState {
        mixer: true,
        states,
        ..PanelState::default()
    };
    panel.strip.cells = (1..=3)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            kind: DeviceKind::Acid,
            number,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    panel.performance.set_keyboard_locks(vec![2, 3]);
    panel.performance.set_automation_locks(vec![1, 3]);
    let shared = Arc::clone(&panel.states[0]);
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, Vec::new());
    let strips = ui::mixer_panel::strip_rects(strips_area(), 3);
    let accent = ui::theme::BLACK.led_accent;
    let stroke_at = |target: Rect| {
        common::painted_strokes(&output)
            .into_iter()
            .find(|(rect, _)| {
                (rect.left() - target.left()).abs() < 1.0
                    && (rect.top() - target.top()).abs() < 1.0
                    && (rect.width() - target.width()).abs() < 1.0
                    && (rect.height() - target.height()).abs() < 1.0
            })
            .map(|(_, stroke)| stroke.color)
    };
    for (index, strip) in strips.iter().enumerate() {
        let number = index + 1;
        assert_eq!(
            stroke_at(strip.key_lock) == Some(accent),
            matches!(number, 2 | 3),
            "device {number}'s keyboard lock key lights exactly when it is in the chain"
        );
        assert_eq!(
            stroke_at(strip.auto_lock) == Some(accent),
            matches!(number, 1 | 3),
            "device {number}'s automation lock key lights exactly when it is in the chain"
        );
    }
}

#[test]
fn the_send_knobs_write_their_atomics_and_pre_post_is_one_switch() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strips = ui::mixer_panel::strip_rects(strips_area(), 1);
    let strip = &strips[0];
    // The PRE / POST pair is one switch: clicking PRE sets `sends_pre`, clicking POST clears it.
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.pre.center(),
        Modifiers::NONE,
    );
    assert!(
        shared.sends_pre.load(Ordering::Relaxed),
        "PRE is the strip's pre-fader send"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.post.center(),
        Modifiers::NONE,
    );
    assert!(!shared.sends_pre.load(Ordering::Relaxed));
    // Each send is a drag on its own atomic: the strip has two places to go, and one knob cannot write the other's.
    let verb = shared.sends[0].get();
    let global = shared.global_sends[0].get();
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.verb.center(),
        -30.0,
    );
    assert!(
        shared.sends[0].get() > verb,
        "the VERB knob writes the track send"
    );
    assert_eq!(
        shared.global_sends[0].get(),
        global,
        "and not the global one"
    );
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.verb_global.center(),
        -30.0,
    );
    assert!(
        shared.global_sends[0].get() > global,
        "the GLB knob writes the global send"
    );
    // And the two delay sends are the other two places: four cells, four atomics, no two wired together.
    let own_delay = shared.sends[1].get();
    let rack_delay = shared.global_sends[1].get();
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.delay.center(),
        -30.0,
    );
    assert!(
        shared.sends[1].get() > own_delay,
        "the DLY knob writes the strip's delay send"
    );
    assert_eq!(
        shared.global_sends[1].get(),
        rack_delay,
        "and not the rack's"
    );
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        strip.delay_global.center(),
        -30.0,
    );
    assert!(
        shared.global_sends[1].get() > rack_delay,
        "the GDL knob writes the rack's delay send"
    );
    assert!(
        shared.sends[0].get() > verb && shared.global_sends[0].get() > global,
        "and the two reverb sends were not touched by the delay knobs"
    );
}

#[test]
fn the_reverb_band_names_the_selected_strip_and_its_keys_flip_their_atomics() {
    let ctx = Context::default();
    let global = Arc::new(GlobalMix::default());
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    panel.strip.cells = vec![ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 0,
        scheme: acid_app::device::Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(
        words.iter().any(|line| line == "TRACK REVERB"),
        "the band names its section"
    );
    assert!(words.iter().any(|line| line == "GLOBAL REVERB"));
    assert!(
        words.iter().any(|line| line == "ACID 1"),
        "and the strip the track reverb belongs to"
    );
    let band = ui::mixer_panel::band_rects(upper_band());
    // The two ON keys are different switches: the track's is this strip's, the global's is the rack's one mix.
    let track = shared.slots[0].is_on();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[ui::mixer_panel::Column::Slot(0).index()][0]
            .on
            .center(),
        Modifiers::NONE,
    );
    assert_ne!(
        shared.slots[0].is_on(),
        track,
        "the track key is this strip's"
    );
    let rack = global.slots[0].is_on();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[ui::mixer_panel::Column::Slot(0).index()][1]
            .on
            .center(),
        Modifiers::NONE,
    );
    assert_ne!(
        global.slots[0].is_on(),
        rack,
        "the global key is the rack's"
    );
    // And the two rows' knobs drive two different reverbs: a SIZE sweep on the track's leaves the global one alone.
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[ui::mixer_panel::Column::Slot(0).index()][0].knobs[0].center(),
        -30.0,
    );
    assert!(
        shared.slots[0].knob(0) > 0.5,
        "the track row's SIZE writes this strip's reverb: {}",
        shared.slots[0].knob(0)
    );
    assert_eq!(
        global.slots[0].knob(0),
        0.5,
        "and leaves the global reverb's own SIZE where it was"
    );
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[ui::mixer_panel::Column::Slot(0).index()][1].knobs[0].center(),
        -30.0,
    );
    assert!(
        global.slots[0].knob(0) > 0.5,
        "the global row's SIZE writes the shared reverb: {}",
        global.slots[0].knob(0)
    );
}

/// The tooltip a player sees after their hand crosses the strip's blank face and settles on `at`.
///
/// The crossing is the test. egui allows one tooltip per layer and only a widget that is a *descendant* of the one holding it
/// may take it over; the strip's own tip is opened while the pointer is anywhere on the strip, so a control that is only a
/// sibling of the strip's widget cannot take it. A test that hovered `at` from outside the strip would open the control's tip
/// first and pass on a face that tells the player nothing — which is what this one did before the crossing was added.
///
/// `Tip::text` is `title\nwhat`, so the assertion is on the first line: the title, which is what a player reads first.
fn tip_at(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) -> String {
    let strip = ui::mixer_panel::strip_rects(strips_area(), 1)[0].strip;
    let unit = strip.height() / layout::MIXER_STRIP_HEIGHT;
    // Between the meter and the PAN cell, below the name: empty face on every column width.
    let blank = Pos2::new(strip.left() + 45.0 * unit, strip.top() + 60.0 * unit);
    let _ = hover(ctx, panel, shared, design_screen(), blank);
    hover(ctx, panel, shared, design_screen(), at)
        .into_iter()
        .rfind(|text| text.contains('\n'))
        .unwrap_or_default()
}

#[test]
fn every_control_on_a_strip_explains_itself() {
    // The bug this test was written for: the strip registered one widget over its whole area and asked for the `DEVICE` tip
    // on it, and egui's one-tooltip-per-layer rule let that tip block every control drawn inside the strip. A player hovering
    // `PAN` was told what a device cell is, and could not find out what a pan does.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strips = ui::mixer_panel::strip_rects(strips_area(), 1);
    let strip = &strips[0];
    for (name, at, title) in [
        ("the fader", strip.fader.center(), "MIX FADER"),
        ("PAN", strip.pan.center(), "MIX PAN"),
        ("TRK1", strip.verb.center(), "TRK1 SEND"),
        ("GLB1", strip.verb_global.center(), "GLB1 SEND"),
        ("TRK2", strip.delay.center(), "TRK2 SEND"),
        ("GLB2", strip.delay_global.center(), "GLB2 SEND"),
        ("PRE", strip.pre.center(), "MIX PRE/POST"),
        ("POST", strip.post.center(), "MIX PRE/POST"),
        ("MUTE", strip.mute.center(), "MIX MUTE"),
        ("SOLO", strip.solo.center(), "MIX SOLO"),
        ("KEY LOCK", strip.key_lock.center(), "MIX KEY LOCK"),
        ("AUTO LOCK", strip.auto_lock.center(), "MIX AUTO LOCK"),
    ] {
        let tip = tip_at(&ctx, &mut panel, &shared, at);
        assert!(
            tip.starts_with(title),
            "{name} must explain itself, and says {tip:?}"
        );
    }
}

#[test]
fn a_strips_name_says_which_device_it_is() {
    // The affordance the whole-strip tip used to offer, on the one rect that does not contain another control.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let at = ui::mixer_panel::strip_rects(strips_area(), 1)[0]
        .name
        .center();
    let tip = tip_at(&ctx, &mut panel, &shared, at);
    assert!(
        tip.starts_with("DEVICE"),
        "the strip's name says which device the column is: {tip:?}"
    );
}

/// A drum strip's name carries the kit it plays; an acid strip's does not.
#[test]
fn a_drum_strips_name_shows_its_kit_and_an_acid_strips_does_not() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![SharedState::new(), SharedState::new()],
        ..PanelState::default()
    };
    panel.strip.cells = vec![
        ui::strip::StripCell {
            name: "DRUMS 1".to_string(),
            kind: DeviceKind::Drums,
            number: 1,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
        ui::strip::StripCell {
            name: "ACID 1".to_string(),
            kind: DeviceKind::Acid,
            number: 2,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
    ];
    panel.kit_names.insert(1, "808".to_string());
    panel.kit_names.insert(2, "808".to_string());
    let strips = ui::mixer_panel::strip_rects(strips_area(), 2);

    let drum_tip = tip_at(&ctx, &mut panel, &shared, strips[0].name.center());
    assert!(
        drum_tip.contains("Kit: 808"),
        "a drum strip's name tells the kit it plays: {drum_tip:?}"
    );
    let acid_tip = tip_at(&ctx, &mut panel, &shared, strips[1].name.center());
    assert!(
        acid_tip.starts_with("DEVICE") && !acid_tip.contains("Kit:"),
        "an acid strip has no kit line: {acid_tip:?}"
    );
}

#[test]
fn every_control_on_the_reverb_band_explains_itself() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    for (name, at, title) in [
        (
            "the track row's SIZE",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][0].knobs[0].center(),
            "TRACK EFFECTS",
        ),
        (
            "DAMP",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][0].knobs[1].center(),
            "TRACK EFFECTS",
        ),
        (
            "PRE-DELAY",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][0].knobs[2].center(),
            "TRACK EFFECTS",
        ),
        (
            "the track ON key",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][0]
                .on
                .center(),
            "TRACK EFFECTS",
        ),
        (
            "the global row's SIZE",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][1].knobs[0].center(),
            "GLOBAL EFFECTS",
        ),
        (
            "its DAMP",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][1].knobs[1].center(),
            "GLOBAL EFFECTS",
        ),
        (
            "its PRE-DELAY",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][1].knobs[2].center(),
            "GLOBAL EFFECTS",
        ),
        (
            "the global ON key",
            band.columns[ui::mixer_panel::Column::Slot(0).index()][1]
                .on
                .center(),
            "GLOBAL EFFECTS",
        ),
    ] {
        let tip = tip_at(&ctx, &mut panel, &shared, at);
        assert!(
            tip.starts_with(title),
            "{name} must explain itself, and says {tip:?}"
        );
    }
}

#[test]
fn the_master_columns_fader_explains_itself() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let master = layout::master_cell(strips_area());
    let cap = ui::mixer_panel::master_fader_rect(master, 1.0).center();
    let tip = tip_at(&ctx, &mut panel, &shared, cap);
    assert!(
        tip.starts_with("MIX MASTER"),
        "the master fader explains itself: {tip:?}"
    );
}

#[test]
fn the_band_has_three_columns_of_two_rows_each() {
    // Three columns — `REVERB` | `DELAY` | `EQ` — each with the selected track's row over the rack's. The catalogue is the
    // list; the geometry walks it, so a fourth effect would be a variant and a column rather than a new set of rects.
    let band = ui::mixer_panel::band_rects(upper_band());
    assert_eq!(ui::mixer_panel::Column::ALL.len(), 3);
    for (index, column) in band.columns.iter().enumerate() {
        for row in column {
            assert!(
                upper_band().contains_rect(row.on),
                "column {index} escapes the band"
            );
            assert!(
                row.knobs
                    .iter()
                    .all(|knob| upper_band().contains_rect(*knob)),
                "column {index}'s knobs escape the band"
            );
            assert!(
                row.heading.left() < row.knobs[0].left(),
                "column {index}: the heading names the column before its knobs"
            );
        }
    }
    // Left to right: REVERB, DELAY, EQ.
    assert!(band.columns[0][0].heading.left() < band.columns[1][0].heading.left());
    assert!(band.columns[1][0].heading.left() < band.columns[2][0].heading.left());
    // The two rows are stacked, the track's over the rack's.
    assert!(band.columns[0][0].heading.top() < band.columns[0][1].heading.top());
}

#[test]
fn a_strip_has_four_sends_in_two_rows() {
    let strips = ui::mixer_panel::strip_rects(strips_area(), 1);
    let strip = &strips[0];
    let sends = [
        strip.verb,
        strip.verb_global,
        strip.delay,
        strip.delay_global,
    ];
    assert!(
        sends.iter().all(|send| strip.strip.contains_rect(*send)),
        "every send sits inside its strip: {sends:?}"
    );
    assert!(
        (sends[0].height() - 39.0).abs() < 0.5,
        "each send cell is the 39 px row: {}",
        sends[0].height()
    );
    // Two rows of two: TRK1 beside GLB1, TRK2 beside GLB2 under them.
    let top = [strip.verb, strip.verb_global];
    let bottom = [strip.delay, strip.delay_global];
    for row in [top, bottom] {
        assert!(
            row[1].left() >= row[0].right() - 0.01,
            "a send row overlaps: {row:?}"
        );
        assert!(
            (row[0].top() - row[1].top()).abs() < 0.01,
            "a send row is level: {row:?}"
        );
    }
    assert!(
        top[0].top() < bottom[0].top(),
        "the track/global reverb row sits over the delay row"
    );
    assert!(top[0].left() < top[1].left());
    assert!(bottom[0].left() < bottom[1].left());
    assert!((top[0].left() - bottom[0].left()).abs() < 0.01);
    assert!((top[1].left() - bottom[1].left()).abs() < 0.01);
}

#[test]
fn the_delay_column_writes_its_atomics_and_time_steps_by_division() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(acid_app::device::GlobalMix::default());
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = &band.columns[ui::mixer_panel::Column::Slot(1).index()];

    // Each key flips its own atomic, and only its own: the column is the track's delay, the second row the rack's.
    assert!(!shared.slots[1].is_on());
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].on.center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[1].is_on(), "the track ON");
    assert!(!global.slots[1].is_on(), "and not the rack's");
    assert!(!shared.slots[1].switch(1));
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].extras[1].center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[1].switch(1), "PING");
    assert!(!shared.slots[1].switch(0));
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].extras[0].center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[1].switch(0), "FREE");

    // In `FREE`, `TIME` is a dial: a drag lands *between* divisions, and nothing snaps it onto one.
    // (The third key click above left `FREE` on, so this is the mode the knob is already in.)
    let catalogue = acid_core::delay::affordable(acid_app::audio::mixer::DELAY_SECONDS);
    assert_eq!(catalogue.len(), 7);
    // One known detent to start from: `0.5` is `1/8.`, the fourth of seven.
    shared.slots[1].set_knob(0, 0.5);

    // In `FREE`, `TIME` is a dial: the same drag lands *between* divisions and nothing snaps it onto one.
    let before = shared.slots[1].knob(0);
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].knobs[0].center(),
        -12.0,
    );
    let free = shared.slots[1].knob(0);
    assert_ne!(free, before, "a free TIME moves");
    assert!(
        catalogue.iter().all(|division| (free
            - acid_core::delay::position_of(*division, catalogue))
        .abs()
            > 1e-5),
        "a free TIME is not snapped to a division: {free}"
    );

    // While synced it is a switch: `-12 px` is 0.207 of the travel — between one detent and two — and the knob comes to rest
    // exactly one division up, where a dial would have stopped at 0.707.
    shared.slots[1].set_switch(0, false);
    shared.slots[1].set_knob(0, 0.5);
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].knobs[0].center(),
        -12.0,
    );
    let stepped = acid_core::delay::position_of(
        acid_core::delay::nearest(shared.slots[1].knob(0), catalogue),
        catalogue,
    );
    assert!(
        (shared.slots[1].knob(0) - stepped).abs() < 1e-5,
        "a synced TIME rests on a division: {} between detents",
        shared.slots[1].knob(0)
    );
    assert!(
        stepped > 0.5,
        "and the drag took it to the next one up: {stepped}"
    );
}

#[test]
fn the_eq_column_writes_its_atomics() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = &band.columns[ui::mixer_panel::Column::Eq.index()];

    assert!(!shared.eq_on.load(Ordering::Relaxed));
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        column[0].on.center(),
        Modifiers::NONE,
    );
    assert!(shared.eq_on.load(Ordering::Relaxed), "the track EQ's ON");

    // The three gains at the centre are flat; each knob moves its own band and leaves the others where they are.
    let flat = [
        shared.eq_low.get(),
        shared.eq_mid.get(),
        shared.eq_high.get(),
    ];
    assert_eq!(flat, [0.5, 0.5, 0.5], "a new strip's EQ is flat");
    for (index, atomics) in [
        (&shared.eq_low, &shared.eq_mid),
        (&shared.eq_mid, &shared.eq_high),
        (&shared.eq_high, &shared.eq_low),
    ]
    .into_iter()
    .enumerate()
    {
        let before = atomics.0.get();
        let other = atomics.1.get();
        drag_knob(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            column[0].knobs[index].center(),
            -20.0,
        );
        assert!(
            atomics.0.get() != before,
            "band {index} must move its own gain"
        );
        assert!(
            (atomics.1.get() - other).abs() < 1e-6,
            "and leave the others alone"
        );
    }
}

#[test]
fn every_control_on_the_delay_and_eq_columns_explains_itself() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    for (index, effect) in [
        (ui::mixer_panel::Column::Slot(1).index(), "TRACK EFFECTS"),
        (ui::mixer_panel::Column::Eq.index(), "TRACK EQ"),
    ] {
        let column = &band.columns[index][0];
        let mut ats = vec![("its ON key", column.on.center(), effect)];
        for (name, knob) in ["its first knob", "its second knob", "its third knob"]
            .into_iter()
            .zip(column.knobs)
        {
            ats.push((name, knob.center(), effect));
        }
        for (name, at, title) in ats {
            let tip = tip_at(&ctx, &mut panel, &shared, at);
            assert!(
                tip.starts_with(title),
                "{name} of {title} must explain itself, and says {tip:?}"
            );
        }
    }
    // `FREE` and `PING` have words of their own.
    let delay = &band.columns[ui::mixer_panel::Column::Slot(1).index()][0];
    for (at, title) in [
        (delay.extras[0].center(), "MIX DELAY TIME MODE"),
        (delay.extras[1].center(), "MIX DELAY PING"),
    ] {
        let tip = tip_at(&ctx, &mut panel, &shared, at);
        assert!(tip.starts_with(title), "expected {title}, got {tip:?}");
    }
}

#[test]
fn the_band_and_the_four_sends_still_work_at_the_smallest_window() {
    // The round's own anti-goal: "a face where a control cannot be reached or read at 0.65×". The band now carries three
    // columns and six rows where it carried one column and two, so the smallest window the panel draws is worth asking: the
    // panel is 637 × 436 there, and every rect the geometry publishes has to be inside its column and still hit-test.
    let window = eframe::egui::vec2(
        ui::theme::DESIGN_SIZE.x * 0.65,
        ui::theme::DESIGN_SIZE.y * 0.65,
    );
    let small = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, window);
    let areas = layout::mixer_areas(&layout::layout(small));

    let band = ui::mixer_panel::band_rects(areas.band);
    for (index, column) in band.columns.iter().enumerate() {
        for row in column {
            assert!(
                areas.band.contains_rect(row.heading),
                "column {index}'s heading escapes the band at 0.65×"
            );
            assert!(
                areas.band.contains_rect(row.on),
                "column {index}'s ON key escapes the band at 0.65×"
            );
            if let Some(routing) = row.routing {
                assert!(
                    areas.band.contains_rect(routing),
                    "column {index}'s routing toggle escapes the band at 0.65×"
                );
            }
            assert!(
                row.knobs.iter().all(|knob| areas.band.contains_rect(*knob)),
                "column {index}'s knobs escape the band at 0.65×"
            );
        }
    }

    let strips = ui::mixer_panel::strip_rects(areas.strips, 1);
    let strip = &strips[0];
    let sends = [
        strip.verb,
        strip.verb_global,
        strip.delay,
        strip.delay_global,
    ];
    assert!(
        sends.iter().all(|send| strip.strip.contains_rect(*send)),
        "the four sends escape the strip at 0.65×"
    );
    // And no two controls in a column overlap, which is what a hit-test failure looks like: at the design size the keys sit under
    // the heading and beside the knobs with a gap, and a narrower column must not close that gap. (The click path itself is driven
    // at the design size by the tests above: `drag_knob` runs its frames at the size its rects were measured at — T8f — so a
    // 0.65× drag would need a second harness, and the geometry is the claim this window adds.)
    for (index, column) in band.columns.iter().enumerate() {
        for row in column {
            let mut all: Vec<(&str, eframe::egui::Rect)> = vec![
                ("its ON key", row.on),
                ("its first knob", row.knobs[0]),
                ("its second knob", row.knobs[1]),
                ("its third knob", row.knobs[2]),
                ("its first spare key", row.extras[0]),
                ("its second spare key", row.extras[1]),
            ];
            if let Some(routing) = row.routing {
                all.push(("its routing toggle", routing));
            }
            for (a, first) in all.iter().enumerate() {
                for (_, second) in all.iter().enumerate().skip(a + 1) {
                    assert!(
                        !first.1.intersects(second.1),
                        "column {index}: {} overlaps {} at 0.65×",
                        first.0,
                        second.0
                    );
                }
            }
        }
    }
}

#[test]
fn the_rack_rows_of_the_delay_and_eq_columns_write_the_racks_atomics() {
    // The band draws six rows and the second of each pair is the *rack's*. The reverb's own test has always checked both rows;
    // the two new columns need the same, or passing the track where the rack belongs would not fail anything.
    let ctx = Context::default();
    let global = Arc::new(GlobalMix::default());
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());

    let delay = &band.columns[ui::mixer_panel::Column::Slot(1).index()][1];
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        delay.on.center(),
        Modifiers::NONE,
    );
    assert!(global.slots[1].is_on(), "the rack's delay ON");
    assert!(!shared.slots[1].is_on(), "and not the selected strip's");
    let was = global.slots[1].knob(1);
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        delay.knobs[1].center(),
        -20.0,
    );
    assert!(
        global.slots[1].knob(1) > was,
        "the rack's FDBK writes the rack's delay"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        delay.extras[1].center(),
        Modifiers::NONE,
    );
    assert!(global.slots[1].switch(1), "the rack's PING");

    let eq = &band.columns[ui::mixer_panel::Column::Eq.index()][1];
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.on.center(),
        Modifiers::NONE,
    );
    assert!(global.eq_on.load(Ordering::Relaxed), "the rack's EQ ON");
    assert!(!shared.eq_on.load(Ordering::Relaxed), "and not the strip's");
    let was = global.eq_low.get();
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.knobs[0].center(),
        -20.0,
    );
    assert!(
        global.eq_low.get() != was,
        "the rack's LOW writes the rack's EQ"
    );
    assert_eq!(
        shared.eq_low.get(),
        0.5,
        "and the selected strip's band is untouched"
    );
}

#[test]
fn a_send_knob_turns_at_the_smallest_window() {
    // The click path at 0.65x, not just the geometry: the panel is 637 x 436 there, each send cell is ~56 px wide, and a
    // drag has to reach one. The rect is measured at the small size and the frames are run at that same size — a rect measured at
    // one size and driven at another points at nothing, which is phase 10's T8f.
    let window = eframe::egui::Rect::from_min_size(
        Pos2::ZERO,
        eframe::egui::vec2(
            ui::theme::DESIGN_SIZE.x * 0.65,
            ui::theme::DESIGN_SIZE.y * 0.65,
        ),
    );
    let areas = layout::mixer_areas(&layout::layout(window));
    let strips = ui::mixer_panel::strip_rects(areas.strips, 1);
    let strip = &strips[0];

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let before = shared.global_sends[1].get();
    drag_knob(
        &ctx,
        window,
        &mut panel,
        &shared,
        strip.delay_global.center(),
        -20.0,
    );
    assert!(
        shared.global_sends[1].get() > before,
        "the GDL knob must turn at 0.65x: {} of {before}",
        shared.global_sends[1].get()
    );
}

#[test]
fn the_band_draws_each_slot_by_its_kind() {
    // Slot 0 is a reverb and slot 1 a delay at launch, so the band reads as it did — but the words come from the catalogue,
    // which is what makes a picker possible.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(words.iter().any(|line| line == "TRACK REVERB"));
    assert!(words.iter().any(|line| line == "TRACK DELAY"));
    assert!(
        words.iter().any(|line| line == "SIZE") && words.iter().any(|line| line == "PRE-DLY"),
        "the reverb's three captions"
    );
    // And the strip's four cells are named for their slots, not for a kind, so a picker change never renames a send.
    for caption in ["TRK1", "GLB1", "TRK2", "GLB2"] {
        assert!(words.iter().any(|line| line == caption), "{caption}");
    }
}

#[test]
fn the_heading_opens_the_picker_and_a_row_sets_that_rows_kind() {
    // The heading is the door, and the row it opens on is the row it belongs to. The **rack's** heading is the one that matters:
    // a picker that wrote the selected strip would pass on the track's row and be wrong on this one.
    let ctx = Context::default();
    let global = Arc::new(GlobalMix::default());
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());

    let heading = band.columns[ui::mixer_panel::Column::Slot(0).index()][1]
        .heading
        .center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        heading,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.effect_picker,
        Some(ui::SlotTarget {
            slot: 0,
            global: true
        })
    );

    // Rows are in catalogue order: DELAY is the second.
    // Rows are in catalogue order: DELAY is the second. The card is the one the panel says is open, so the layout the test
    // clicks is the layout the face drew — target and all.
    let target = panel.effect_picker.expect("the card is open");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.kinds[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        global.slots[0].kind(),
        EffectKind::Delay,
        "the rack's first slot is a delay now"
    );
    assert_eq!(
        shared.slots[0].kind(),
        EffectKind::Reverb,
        "and the strip's first slot is untouched"
    );
    assert!(panel.effect_picker.is_none(), "picking closes the card");
}

#[test]
fn a_kind_change_on_the_face_redraws_that_row_and_cuts_the_tail() {
    // The slot keeps its positions and the row takes the new kind's words: one decision, two consequences a player hears and
    // sees. The tail is the mixer's (`the engine that was there is dropped`), and the face must not keep a word from it.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[1].set_kind(EffectKind::Reverb); // slot 1 becomes a second reverb
    shared.slots[1].set_knob(0, 0.2); // and keeps a position from the delay, not the reverb's launch
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert_eq!(
        words.iter().filter(|line| *line == "TRACK REVERB").count(),
        2,
        "both columns are rooms now"
    );
    assert!(
        words.iter().any(|line| line == "SIZE"),
        "the reverb's captions, not the delay's"
    );
    assert_eq!(
        shared.slots[1].knob(0),
        0.2,
        "the knob stayed where the delay left it"
    );
    // One `PING` is left in the band, and it is the rack's delay under the track's new room: the row that changed dropped its
    // keys, the row that did not kept them.
    assert_eq!(
        words.iter().filter(|line| *line == "PING").count(),
        1,
        "only the row whose kind did not change keeps its spare keys"
    );
}

#[test]
fn the_effect_pickers_close_key_puts_it_away() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        effect_picker: Some(ui::SlotTarget {
            slot: 1,
            global: false,
        }),
        ..PanelState::default()
    };
    let target = panel.effect_picker.expect("the card is open");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.close.center(),
        Modifiers::NONE,
    );
    assert!(panel.effect_picker.is_none());
    assert_eq!(
        shared.slots[1].kind(),
        EffectKind::Delay,
        "and CLOSE changed no slot"
    );
}

#[test]
fn escape_gives_up_the_effect_picker_before_the_console() {
    // The card is painted last of all, so it is the first rung of Escape's ladder: one Escape for the card, the next for the
    // face it opened from. A rung below `mixer` would put the console away and leave the card over nothing.
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        effect_picker: Some(ui::SlotTarget {
            slot: 0,
            global: false,
        }),
        ..PanelState::default()
    };
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(panel.effect_picker.is_none(), "Escape closed the card");
    assert!(panel.mixer, "and left the console up");
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(!panel.mixer, "the second Escape put the console away");
}

#[test]
fn the_pickers_door_and_its_rows_are_tipped() {
    // The heading is the door, so it explains the door and says what is behind it — the kind this slot is now — rather than
    // repeating the section's explanation of the knobs beside it.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    let heading = band.columns[ui::mixer_panel::Column::Slot(0).index()][0]
        .heading
        .center();
    let tip = tip_at(&ctx, &mut panel, &shared, heading);
    assert!(
        tip.starts_with("EFFECT"),
        "the heading says what it opens: {tip:?}"
    );
    assert!(
        tip.contains(EffectKind::Reverb.label()),
        "and the kind this slot is: {tip:?}"
    );
    assert!(
        tip.contains(EffectKind::Reverb.says()),
        "with the catalogue's own sentence under it: {tip:?}"
    );
}

#[test]
fn the_four_send_cells_are_named_for_their_slots() {
    // The captions became `TRK1`/`GLB1`/`TRK2`/`GLB2` when a slot stopped being a kind, so a send never renames itself when the
    // picker changes what its slot holds. The tips carry the same names as the face.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strip = layout::mixer_areas(&layout::layout(design_screen())).strips;
    let rects = &ui::mixer_panel::strip_rects(strip, 1)[0];
    for (at, title) in [
        (rects.verb.center(), "TRK1"),
        (rects.verb_global.center(), "GLB1"),
        (rects.delay.center(), "TRK2"),
        (rects.delay_global.center(), "GLB2"),
    ] {
        let tip = tip_at(&ctx, &mut panel, &shared, at);
        assert!(tip.contains(title), "{title} must be in its tip: {tip:?}");
    }
}

#[test]
fn the_pre_and_post_keys_are_the_same_size() {
    // `PRE` and `POST` are one switch drawn twice, and a pair reads as a pair only if the two keys are the same size. The row gave
    // `PRE` one send cell and `POST` the whole rest of the strip, so the pair looked like a key and a bar.
    let strip = layout::mixer_areas(&layout::layout(design_screen())).strips;
    let strips = ui::mixer_panel::strip_rects(strip, 1);
    let rects = &strips[0];
    assert!(
        (rects.pre.width() - rects.post.width()).abs() < 0.01,
        "PRE and POST must be the same width: {} against {}",
        rects.pre.width(),
        rects.post.width()
    );
    assert_eq!(
        rects.pre.height(),
        rects.post.height(),
        "and the same height"
    );
    assert!(
        rects.pre.right() < rects.post.left(),
        "side by side rather than over each other: {:?} {:?}",
        rects.pre,
        rects.post
    );
    assert!(
        rects.strip.contains_rect(rects.pre) && rects.strip.contains_rect(rects.post),
        "and both inside the strip they belong to"
    );
}

#[test]
fn the_effect_pickers_rows_say_what_each_kind_is() {
    // Every pointer-landable control has words, and a row is not one sentence for six effects: the resolved line is the kind's.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        effect_picker: Some(ui::SlotTarget {
            slot: 0,
            global: false,
        }),
        ..PanelState::default()
    };
    let target = panel.effect_picker.expect("the card is open");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    let tip = tip_at(&ctx, &mut panel, &shared, rows.kinds[1].center());
    assert!(
        tip.starts_with("EFFECT KIND"),
        "a row is the picker's key: {tip:?}"
    );
    assert!(
        tip.contains(EffectKind::Delay.says()),
        "and it names the kind it sets: {tip:?}"
    );
}

#[test]
fn two_columns_of_one_kind_keep_their_own_controls() {
    // The picker makes two columns of one kind reachable, and an `egui::Id` is how egui routes a click and a drag: two columns
    // whose rows share their ids are one control drawn twice — the later column owns the pointer, and a drag on it writes *both*
    // slots. Before the picker the column determined the painter, so the ids were unique by construction.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[1].set_kind(EffectKind::Reverb); // both columns are rooms
    shared.slots[0].set_knob(0, 0.5);
    shared.slots[1].set_knob(0, 0.5);
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = |index: usize| ui::mixer_panel::Column::Slot(index).index();
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[column(1)][0].knobs[0].center(),
        -20.0,
    );
    assert!(
        shared.slots[1].knob(0) > 0.5,
        "the second column's knob must turn"
    );
    assert_eq!(
        shared.slots[0].knob(0),
        0.5,
        "and the first column's must not move with it"
    );

    // The same for a key: a click on the first column's `ON` must not also switch the second on.
    shared.slots[0].set_on(false);
    shared.slots[1].set_on(false);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        band.columns[column(0)][0].on.center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[0].is_on(), "the first column's ON");
    assert!(!shared.slots[1].is_on(), "and not the second's");
}

#[test]
fn every_channel_and_every_band_cell_wears_a_line() {
    // The strips are one well painted in one fill and the band's cells are the same colour: without a line the four channels read as one
    // field and the eight cells as three. Each block is stroked, the stroke is the face's own amber dimmed, and it is never thinner than
    // one device pixel — at 0.65x a design pixel is 0.65 of one, so the line would otherwise shimmer or vanish.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let areas = layout::mixer_areas(&layout::layout(design_screen()));
    let strokes = common::painted_strokes(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    // Half a pixel of tolerance: a window whose height is fractional (670 x 0.65 = 435.5) rounds the layout's rects, and a boundary is
    // the same boundary however the last bit of its edges fell.
    let near = |each: eframe::egui::Rect, rect: eframe::egui::Rect| {
        (each.left() - rect.left()).abs() < 0.5
            && (each.top() - rect.top()).abs() < 0.5
            && (each.right() - rect.right()).abs() < 0.5
            && (each.bottom() - rect.bottom()).abs() < 0.5
    };
    let on = |strokes: &[(eframe::egui::Rect, eframe::egui::Stroke)], rect: eframe::egui::Rect| {
        strokes
            .iter()
            .filter(|(each, _)| near(*each, rect))
            .map(|(_, stroke)| *stroke)
            .next_back()
    };

    let strip = ui::mixer_panel::strip_rects(areas.strips, 1)[0].strip;
    let line = on(&strokes, strip).expect("the channel has no line round it");
    assert!(line.width >= 1.0, "a hairline channel: {}", line.width);
    assert_eq!(
        line.color,
        ui::theme::BLACK.silkscreen.gamma_multiply(0.7),
        "the line is the face's own amber, dimmed"
    );
    assert!(
        on(&strokes, layout::master_cell(areas.strips)).is_some(),
        "the master has no line round it"
    );
    for column in ui::mixer_panel::band_rects(areas.band).columns {
        for row in column {
            assert!(
                on(&strokes, row.cell).is_some_and(|stroke| stroke.width >= 1.0),
                "a band cell has no line: {:?}",
                row.cell
            );
        }
    }

    // And at the smallest window the line is still a whole device pixel.
    let small = eframe::egui::Rect::from_min_size(
        Pos2::ZERO,
        eframe::egui::vec2(
            ui::theme::DESIGN_SIZE.x * 0.65,
            ui::theme::DESIGN_SIZE.y * 0.65,
        ),
    );
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let strokes = common::painted_strokes(&run_frame(&ctx, small, &mut panel, &shared, vec![]));
    let small_areas = layout::mixer_areas(&layout::layout(small));
    let strip = ui::mixer_panel::strip_rects(small_areas.strips, 1)[0].strip;
    let width = strokes
        .iter()
        .filter(|(each, _)| near(*each, strip))
        .map(|(_, stroke)| stroke.width)
        .fold(0.0f32, f32::max);
    assert!(width >= 1.0, "the line vanishes at 0.65x: {width}");
}

#[test]
fn the_spare_keys_share_one_row_below_the_heading_text() {
    // A delay's `SYNC` and `PING` used to be stacked under the heading, and the stack sat on the strip's name: the name is drawn
    // 22 design pixels into the heading cell, which is where the upper key began. They share one row at the foot now, under the
    // name, so nothing on the face covers the name of the strip the row belongs to. The row splits three ways so a kind needing
    // a page key beside two keys (the compressor's `FAST`, `SC` and `1/2`) fits on the same line.
    let band = ui::mixer_panel::band_rects(upper_band());
    let unit = upper_band().height() / layout::MIXER_BAND_HEIGHT;
    // The heading prints two lines, at 8 and 22 design pixels; the name is a 10 px legend centred on 22 and ends near
    // 28.4. The taller 18 px spares start 34 design px from the box top, which is 31 from the heading top, so a 30 px
    // name line still proves the key sits below the text.
    let name_line = 30.0 * unit;
    for column in 0..ui::mixer_panel::Column::ALL.len() - 1 {
        for row in 0..2 {
            let rects = &band.columns[column][row];
            let extras = rects.extras;
            for pair in extras.windows(2) {
                let (first, second) = (pair[0], pair[1]);
                assert!(
                    (first.top() - second.top()).abs() < 0.01,
                    "the spare keys must share one row: {first:?} {second:?}"
                );
                assert!(
                    first.right() < second.left(),
                    "and sit side by side: {first:?} {second:?}"
                );
            }
            let text_row = eframe::egui::Rect::from_min_max(
                rects.heading.min,
                Pos2::new(rects.heading.right(), rects.heading.top() + name_line),
            );
            assert!(
                extras.iter().all(|extra| !extra.intersects(text_row)),
                "a spare key covers the heading's name: {extras:?} in {text_row:?}"
            );
        }
    }
}

#[test]
fn the_effect_picker_lands_inside_the_smallest_window() {
    // The card is taller than the band it opens over, and at 0.65× the panel is 637 × 436. The help card has a test for this and
    // the picker did not: a modal whose rows fall outside the window is a card a player cannot answer.
    let scale = 0.65;
    let small = eframe::egui::Rect::from_min_size(
        Pos2::ZERO,
        eframe::egui::vec2(
            ui::theme::DESIGN_SIZE.x * scale,
            ui::theme::DESIGN_SIZE.y * scale,
        ),
    );
    let s = ui::layout::scale(small);
    let areas = layout::mixer_areas(&layout::layout(small));
    let target = ui::SlotTarget {
        slot: 0,
        global: false,
    };
    let card =
        ui::effect_picker::picker_rect(areas.card_panel(), s, target, DeviceKind::Acid, None);
    assert!(
        small.contains_rect(card),
        "the card must fit the window it draws in: {card:?} in {small:?}"
    );
    let rows = ui::effect_picker::picker_rows(card, s, target, DeviceKind::Acid, None);
    assert_eq!(rows.kinds.len(), EffectKind::ALL.len());
    for row in &rows.kinds {
        assert!(
            card.contains_rect(*row) && row.height() > 4.0,
            "every row must be inside the card and tall enough to hit: {row:?}"
        );
    }
    assert!(card.contains_rect(rows.close), "and so must CLOSE");

    // The rack's card offers the audio kinds only, so it is shorter and fits with room to spare.
    let rack = ui::SlotTarget {
        slot: 1,
        global: true,
    };
    let rack_card =
        ui::effect_picker::picker_rect(areas.card_panel(), s, rack, DeviceKind::Acid, None);
    assert!(small.contains_rect(rack_card), "{rack_card:?}");
    assert!(
        rack_card.height() < card.height(),
        "a card with fewer rows is shorter: {rack_card:?} against {card:?}"
    );
}

#[test]
fn the_band_routing_toggle_switches_send_and_insert_and_defaults_send() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(words.iter().any(|word| word == "SEND"), "{words:?}");
    assert!(
        !words.iter().any(|word| word == "INSERT"),
        "a fresh slot sends: {words:?}"
    );

    let band = ui::mixer_panel::band_rects(upper_band());
    let slot = ui::mixer_panel::Column::Slot(0).index();
    let track = &band.columns[slot][0];
    let global = &band.columns[slot][1];
    let routing = track.routing.expect("the track slot has a routing toggle");
    assert!(
        routing.top() > track.on.bottom(),
        "the toggle sits under the ON key: {routing:?} {:?}",
        track.on
    );
    assert!(
        track.on.height() < global.on.height(),
        "the track ON is smaller to make room: {} against {}",
        track.on.height(),
        global.on.height()
    );
    assert!(global.routing.is_none(), "the rack row only ever sends");
    let tip = tip_at(&ctx, &mut panel, &shared, routing.center());
    assert!(tip.starts_with("ROUTING"), "{tip:?}");

    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        routing.center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].routing(), Routing::Insert);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(words.iter().any(|word| word == "INSERT"), "{words:?}");
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        routing.center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].routing(), Routing::Send);
}

#[test]
fn the_global_band_rows_and_non_routable_kinds_have_no_routing_toggle() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Pump);
    shared.slots[1].set_kind(EffectKind::MidiDelay);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    for column in [
        ui::mixer_panel::Column::Slot(0).index(),
        ui::mixer_panel::Column::Slot(1).index(),
    ] {
        assert!(band.columns[column][1].routing.is_none());
        let track_routing = band.columns[column][0]
            .routing
            .expect("the geometry reserves the toggle row");
        common::click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            track_routing.center(),
            Modifiers::NONE,
        );
    }
    assert_eq!(shared.slots[0].routing(), Routing::Send);
    assert_eq!(shared.slots[1].routing(), Routing::Send);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(!words.iter().any(|word| word == "SEND"), "{words:?}");
    assert!(!words.iter().any(|word| word == "INSERT"), "{words:?}");
}

#[test]
fn the_picker_marks_an_inserted_effect_with_ins() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Chorus);
    shared.slots[0].set_routing(Routing::Insert);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        effect_picker: Some(ui::SlotTarget {
            slot: 0,
            global: false,
        }),
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(
        words.iter().any(|word| word == "CHORUS (INS)"),
        "the inserted effect's row says INS: {words:?}"
    );
    shared.slots[0].set_routing(Routing::Send);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(words.iter().any(|word| word == "CHORUS"), "{words:?}");
    assert!(!words.iter().any(|word| word == "CHORUS (INS)"));
}

#[test]
fn the_heading_says_when_a_slot_is_inserted() {
    // The mode is one click away in the card, so the heading prints it: `ACID 1 (INSERT)` on the inserted slot's column, and never
    // on the EQ's — that column is handed the same name and is not routed — and never on the rack's row.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.strip.cells = vec![ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 0,
        scheme: acid_app::device::Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let sent = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(
        sent.iter().any(|line| line == "ACID 1"),
        "the strip's own name: {sent:?}"
    );
    assert!(
        !sent.iter().any(|line| line.contains("INSERT")),
        "and no mode while the slot sends: {sent:?}"
    );

    shared.slots[0].set_routing(Routing::Insert);
    let inserted = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert_eq!(
        inserted
            .iter()
            .filter(|line| *line == "ACID 1 (INSERT)")
            .count(),
        1,
        "the inserted slot's column says so, and only it: {inserted:?}"
    );
    assert!(
        inserted.iter().any(|line| line == "ACID 1"),
        "the EQ's heading keeps the plain name: {inserted:?}"
    );
}

#[test]
fn the_send_knob_says_what_it_is_for_its_slot() {
    // The knob's meaning depends on its slot's routing, so its words have to say which reading is live. `GLB1` never does: the
    // rack's slots have no channel to be inserted into.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let rects = &ui::mixer_panel::strip_rects(strips_area(), 1)[0];
    let sent = tip_at(&ctx, &mut panel, &shared, rects.verb.center());
    assert!(sent.contains("TRK1"), "the send's own words: {sent:?}");
    assert!(
        !sent.contains("Inserted"),
        "and nothing about a mix while it sends: {sent:?}"
    );

    shared.slots[0].set_routing(Routing::Insert);
    let inserted = tip_at(&ctx, &mut panel, &shared, rects.verb.center());
    assert!(
        inserted.contains("Inserted"),
        "the knob is this slot's mix now: {inserted:?}"
    );
    assert!(
        inserted.contains("mix"),
        "and it says so in the player's word: {inserted:?}"
    );

    // A PUMP is a channel duck even when its stored routing byte says SEND.
    shared.slots[0].set_kind(EffectKind::Pump);
    shared.slots[0].set_routing(Routing::Send);
    let pumped = tip_at(&ctx, &mut panel, &shared, rects.verb.center());
    assert!(
        pumped.contains("Inserted"),
        "a pump slot is read as an insert: {pumped:?}"
    );

    // The rack's send reads the same whatever the rack's slot says, because the rack's slot cannot go anywhere.
    panel.global.slots[0].set_routing(Routing::Insert);
    let rack = tip_at(&ctx, &mut panel, &shared, rects.verb_global.center());
    assert!(rack.contains("GLB1"), "{rack:?}");
    assert!(
        !rack.contains("Inserted"),
        "the rack has no channel, so its send is only ever a send: {rack:?}"
    );
}

#[test]
fn the_compressor_row_draws_its_knobs_and_its_keys() {
    // The compressor is three knobs and two keys: the attack's mode and the sidechain's door, at the foot of the heading.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[0].set_kind(EffectKind::Compressor);
    panel.global.slots[0].set_kind(EffectKind::Compressor);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["THRESH", "RATIO", "RELEASE"] {
        assert_eq!(
            words.iter().filter(|line| *line == caption).count(),
            2,
            "{caption} on the track's row and the rack's"
        );
    }
    assert_eq!(
        words.iter().filter(|line| *line == "SLOW").count(),
        2,
        "the attack's dark word, on both rows"
    );
    assert_eq!(
        words.iter().filter(|line| *line == "SC").count(),
        2,
        "the sidechain's key, on both rows"
    );
    assert_eq!(
        words.iter().filter(|line| *line == "1/2").count(),
        2,
        "the second page's key, on both rows"
    );
}

#[test]
fn the_compressor_shows_makeup_on_page_2_and_writes_the_fourth_knob() {
    // The compressor is two pages: page 1 is THRESH/RATIO/RELEASE, page 2 the MAKEUP dial, and the `1/2` key sits in the
    // third spare rect beside FAST and SC. Page 1's cells write knobs 0–2, page 2's dial writes knob 3, and FAST/SC/ON
    // keep their rects and ids on both pages.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[0].set_kind(EffectKind::Compressor);
    shared.slots[0].set_on(true);
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = ui::mixer_panel::Column::Slot(0).index();
    let row = &band.columns[column][0];
    let row_captions = |output: &eframe::egui::FullOutput| -> Vec<String> {
        painted_text_rects(output)
            .into_iter()
            .filter(|(rect, _)| row.cell.contains(rect.center()))
            .map(|(_, text)| text)
            .collect()
    };

    let page_one = row_captions(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["THRESH", "RATIO", "RELEASE"] {
        assert!(
            page_one.iter().any(|line| line == caption),
            "page 1 shows {caption}: {page_one:?}"
        );
    }
    assert!(
        !page_one.iter().any(|line| line == "MAKEUP"),
        "page 1 hides MAKEUP: {page_one:?}"
    );
    assert!(
        page_one.iter().any(|line| line == "1/2"),
        "the page key is on the row: {page_one:?}"
    );

    // The `1/2` key is the third spare rect, right of FAST and SC.
    assert!(
        row.extras[1].right() < row.extras[2].left(),
        "the page key sits beside FAST and SC: {:?} {:?}",
        row.extras[1],
        row.extras[2]
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        row.extras[2].center(),
        Modifiers::NONE,
    );
    let page_two = row_captions(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(
        page_two.iter().any(|line| line == "MAKEUP"),
        "page 2 shows MAKEUP: {page_two:?}"
    );
    for ghost in ["THRESH", "RATIO", "RELEASE"] {
        assert!(
            !page_two.iter().any(|line| line == ghost),
            "page 2 hides {ghost}: {page_two:?}"
        );
    }
    for key in ["SLOW", "SC", "ON"] {
        assert!(
            page_two.iter().any(|line| line == key),
            "the {key} key stays on page 2: {page_two:?}"
        );
    }

    // Dragging the page-2 dial writes slot knob 3 and leaves the first three alone.
    let start = shared.slots[0].knob(3);
    let before = [
        shared.slots[0].knob(0),
        shared.slots[0].knob(1),
        shared.slots[0].knob(2),
    ];
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        row.knobs[0].center(),
        -30.0,
    );
    assert!(
        shared.slots[0].knob(3) > start,
        "the page 2 dial writes knob 3: {} against {start}",
        shared.slots[0].knob(3)
    );
    assert_eq!(
        [
            shared.slots[0].knob(0),
            shared.slots[0].knob(1),
            shared.slots[0].knob(2)
        ],
        before,
        "the page 2 dial leaves the page 1 knobs alone"
    );
}

#[test]
fn the_compressor_keys_write_their_own_slot() {
    // A click on the first column's attack key flips that slot's switch 0, and the neighbouring slot keeps its own.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[0].set_kind(EffectKind::Compressor);
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = ui::mixer_panel::Column::Slot(0).index();
    let fast = band.columns[column][0].extras[0].center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        fast,
        Modifiers::NONE,
    );
    assert!(shared.slots[0].switch(0), "the attack key is this slot's");
    assert!(
        !shared.slots[1].switch(0),
        "and not the second slot's, which is a delay"
    );
}

#[test]
fn the_pump_row_draws_its_knobs_and_writes_them() {
    // The pump is three knobs and an ON, with no spare keys: no attack mode and no sidechain card.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[0].set_kind(EffectKind::Pump);
    shared.slots[0].set_on(true);
    assert_eq!(
        [
            shared.slots[0].knob(0),
            shared.slots[0].knob(1),
            shared.slots[0].knob(2),
            shared.slots[0].knob(3),
            shared.slots[0].knob(4),
            shared.slots[0].knob(5),
            shared.slots[0].knob(6),
            shared.slots[0].knob(7),
            shared.slots[0].knob(8),
        ],
        EffectKind::Pump.launch(),
        "picking a pump starts on the downbeat at unity makeup"
    );
    panel.global.slots[0].set_kind(EffectKind::Pump);
    panel.global.slots[0].set_on(true);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["INTENSITY", "OFFSET", "MAKEUP"] {
        assert_eq!(
            words.iter().filter(|line| *line == caption).count(),
            2,
            "{caption} on the track's row and the rack's"
        );
    }
    assert_eq!(
        words.iter().filter(|line| *line == "ON").count(),
        2,
        "the ON key, on both rows"
    );
    for ghost in ["FAST", "SLOW", "SC"] {
        assert!(
            !words.iter().any(|line| line == ghost),
            "{ghost} is not part of the pump's row: {words:?}"
        );
    }
    assert!(
        words.iter().any(|line| line.contains("(INSERT)")),
        "a track pump always sits in the channel: {words:?}"
    );

    let band = ui::mixer_panel::band_rects(upper_band());
    let column = ui::mixer_panel::Column::Slot(0).index();
    let initial = [
        shared.slots[0].knob(0),
        shared.slots[0].knob(1),
        shared.slots[0].knob(2),
    ];
    for (index, &start) in initial.iter().enumerate() {
        drag_knob(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            band.columns[column][0].knobs[index].center(),
            -30.0,
        );
        assert!(
            shared.slots[0].knob(index) > start,
            "knob {index} writes its position: {} against {start}",
            shared.slots[0].knob(index)
        );
    }
}

#[test]
fn the_amp_row_shows_six_knobs_over_two_pages_and_routes_them() {
    // The amp is the first kind to fill all six knobs: page 1 is the drive and tone stack, page 2 the cab, and the `1/2` key
    // flips between them. Each page's three cells write the slot knobs the captions say they do — page 1 to 0–2, page 2 to 3–5.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    shared.slots[0].set_kind(EffectKind::Amp);
    shared.slots[0].set_on(true);
    assert_eq!(
        [
            shared.slots[0].knob(0),
            shared.slots[0].knob(1),
            shared.slots[0].knob(2),
            shared.slots[0].knob(3),
            shared.slots[0].knob(4),
            shared.slots[0].knob(5),
            shared.slots[0].knob(6),
            shared.slots[0].knob(7),
            shared.slots[0].knob(8),
        ],
        EffectKind::Amp.launch(),
        "picking an amp lands all six knobs on the launch positions, so MASTER is 0.7 and not silent"
    );

    let band = ui::mixer_panel::band_rects(upper_band());
    let column = ui::mixer_panel::Column::Slot(0).index();
    let row = &band.columns[column][0];
    // The captions are read off the slot's own row, not the whole band: `MID` is also the EQ column's and `MASTER` is also the
    // master fader's, so a whole-face word search would report a caption the amp's row did not draw.
    let row_captions = |output: &eframe::egui::FullOutput| -> Vec<String> {
        painted_text_rects(output)
            .into_iter()
            .filter(|(rect, _)| row.cell.contains(rect.center()))
            .map(|(_, text)| text)
            .collect()
    };

    // Page 1 shows the drive and tone captions, and hides the cab's.
    let page_one = row_captions(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["GAIN", "BASS", "MID"] {
        assert!(
            page_one.iter().any(|line| line == caption),
            "page 1 shows {caption}: {page_one:?}"
        );
    }
    for ghost in ["TREBLE", "PRESENCE", "MASTER"] {
        assert!(
            !page_one.iter().any(|line| line == ghost),
            "page 1 hides {ghost}: {page_one:?}"
        );
    }

    // Page 1's three cells write the first three slot knobs.
    let page_one_start = [
        shared.slots[0].knob(0),
        shared.slots[0].knob(1),
        shared.slots[0].knob(2),
    ];
    for (index, &start) in page_one_start.iter().enumerate() {
        drag_knob(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            row.knobs[index].center(),
            -30.0,
        );
        assert!(
            shared.slots[0].knob(index) > start,
            "page 1 knob {index} writes slot knob {index}"
        );
    }

    // The `1/2` key flips to page 2: the cab's captions, and the drive's gone.
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        row.extras[0].center(),
        Modifiers::NONE,
    );
    let page_two = row_captions(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["TREBLE", "PRESENCE", "MASTER"] {
        assert!(
            page_two.iter().any(|line| line == caption),
            "page 2 shows {caption}: {page_two:?}"
        );
    }
    for ghost in ["GAIN", "BASS", "MID"] {
        assert!(
            !page_two.iter().any(|line| line == ghost),
            "page 2 hides {ghost}: {page_two:?}"
        );
    }

    // Page 2's three cells write the second three slot knobs (3, 4, 5).
    let page_two_start = [
        shared.slots[0].knob(3),
        shared.slots[0].knob(4),
        shared.slots[0].knob(5),
    ];
    for (cell, &start) in page_two_start.iter().enumerate() {
        let index = 3 + cell;
        drag_knob(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            row.knobs[cell].center(),
            -30.0,
        );
        assert!(
            shared.slots[0].knob(index) > start,
            "page 2 knob {cell} writes slot knob {index}"
        );
    }
}

#[test]
fn a_pump_knob_is_learnable_from_the_face() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Pump);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.learn = ui::learn::Step::Choosing;
    let band = ui::mixer_panel::band_rects(upper_band());
    let at = band.columns[ui::mixer_panel::Column::Slot(0).index()][0].knobs[1].center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        at,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.learn,
        ui::learn::Step::Listening(PerformanceTarget::EffectKnob {
            scope: EffectScope::TrackFx {
                device: DeviceScope::Device(1),
                slot: 0,
            },
            index: 1,
        }),
        "picking a pump knob teaches the existing effect-knob target"
    );
}

#[test]
fn the_picker_offers_every_kind_on_a_pitched_track() {
    // The card's rows are the catalogue, so a new kind is a row without a second list to edit; and the order is the file's.
    let target = ui::SlotTarget {
        slot: 0,
        global: false,
    };
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    assert_eq!(rows.kinds.len(), EffectKind::ALL.len());
    assert_eq!(rows.kinds.len(), 15);
    assert_eq!(EffectKind::ALL[6], EffectKind::Compressor);
    assert_eq!(EffectKind::ALL[7], EffectKind::Pump);
    assert_eq!(EffectKind::ALL[8], EffectKind::MidiDelay);
    assert_eq!(EffectKind::ALL[9], EffectKind::Chord);
    assert_eq!(EffectKind::ALL[10], EffectKind::Arpeggiator);
    assert_eq!(EffectKind::ALL[11], EffectKind::Amp);
    assert_eq!(EffectKind::ALL[12], EffectKind::Vocoder);
    assert_eq!(EffectKind::ALL[13], EffectKind::Robot);
    assert_eq!(EffectKind::ALL[14], EffectKind::Mutator);
    assert_eq!(EffectKind::ALL.last(), Some(&EffectKind::Mutator));
}

/// A panel with the console up and three tracks on the strip — the shape the sidechain-card tests share.
fn three_track_panel(kind: EffectKind) -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    shared.slots[0].set_kind(kind);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.strip.cells = (1..=3)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            number,
            scheme: acid_app::device::Scheme::Black,
            muted: false,
            key_locked: false,
            auto_locked: false,
            kind: acid_app::device::DeviceKind::Acid,
        })
        .collect();
    (panel, shared)
}

#[test]
fn the_sc_key_opens_the_sidechain_card() {
    // The `SC` key on the compressor's row is the door: a click opens the list of tracks on that slot.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    let band = ui::mixer_panel::band_rects(upper_band());
    let sc = band.columns[ui::mixer_panel::Column::Slot(0).index()][0].extras[1].center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        sc,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sidechain_picker,
        Some(ui::SlotTarget {
            slot: 0,
            global: false
        })
    );
}

#[test]
fn the_sidechain_card_lists_self_and_the_other_tracks() {
    // The card paints `SELF` first, then every other track by name — never the slot's own, because `SELF` is that strip. A `GLOBAL` row's
    // card paints every track, because the rack has no track of its own to leave out. Read off the frame, not off the helper that feeds it.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: false,
    });
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    // The card is the tail of the frame — everything painted after its own title — so the assertions are about *its* rows and not about the
    // strip band, which prints the selected track's name too.
    let card: Vec<&String> = words
        .iter()
        .skip_while(|word| *word != "SIDECHAIN")
        .collect();
    assert!(card.iter().any(|word| **word == "TRACK EFFECT 1"));
    assert!(card.iter().any(|word| **word == "SELF"));
    assert!(card.iter().any(|word| **word == "ACID 2"));
    assert!(card.iter().any(|word| **word == "ACID 3"));
    assert!(card.iter().any(|word| **word == "CLOSE"));
    assert!(
        !card.iter().any(|word| **word == "ACID 1"),
        "the strip the band shows is `SELF`, so the card must not offer it: {card:?}"
    );
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 1,
        global: true,
    });
    let rack = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(rack.iter().any(|word| word == "GLOBAL EFFECT 2"));
    assert!(
        rack.iter().any(|word| word == "ACID 1"),
        "a `GLOBAL` row may be keyed by any track: {rack:?}"
    );
}

#[test]
fn picking_a_track_keys_the_compressor_and_lights_sc() {
    // A row is the answer: the source's number is written, the card closes, the session is dirty, and the key's tip names the track.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    let target = ui::SlotTarget {
        slot: 0,
        global: false,
    };
    panel.sidechain_picker = Some(target);
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, 3),
        1.0,
        3,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.sources[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].sidechain(), 2, "ACID 2 is the key");
    assert!(
        panel.sidechain_picker.is_none(),
        "and the card answers once"
    );
    assert!(panel.dirty);
    let band = ui::mixer_panel::band_rects(upper_band());
    let sc = band.columns[ui::mixer_panel::Column::Slot(0).index()][0].extras[1].center();
    let tip = tip_at(&ctx, &mut panel, &shared, sc);
    assert!(tip.contains("ACID 2"), "the key names its track: {tip:?}");
}

#[test]
fn picking_self_unkeys_it() {
    // `SELF` is the same state as the key being off, and `0` is how the file spells it.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    shared.slots[0].set_sidechain(3);
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: false,
    });
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, 3),
        1.0,
        3,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.sources[0].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].sidechain(), 0);
    assert!(panel.sidechain_picker.is_none());
}

#[test]
fn the_sidechain_card_closes_on_escape_first() {
    // It is painted over the band, so it is the first rung: one Escape gives it up and the console stays up.
    let shared = SharedState::new();
    let (mut panel, _) = three_track_panel(EffectKind::Compressor);
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: false,
    });
    assert!(ui::dispatch::escape(&mut panel, &shared));
    assert!(panel.sidechain_picker.is_none());
    assert!(panel.mixer, "and the console is still up");
}

#[test]
fn the_sidechain_card_fits_the_smallest_window() {
    // At 0.65× the panel is 637 × 436, and the card's height follows its rows: with four tracks every row must still be inside it.
    let scale = 0.65;
    let small = eframe::egui::Rect::from_min_size(
        Pos2::ZERO,
        eframe::egui::vec2(
            ui::theme::DESIGN_SIZE.x * scale,
            ui::theme::DESIGN_SIZE.y * scale,
        ),
    );
    let s = ui::layout::scale(small);
    let areas = layout::mixer_areas(&layout::layout(small));
    let card = ui::sidechain_card::picker_rect(areas.card_panel(), s, 4);
    assert!(
        small.contains_rect(card),
        "the card must fit the window: {card:?} in {small:?}"
    );
    let rows = ui::sidechain_card::picker_rows(card, s, 4);
    assert_eq!(rows.sources.len(), 4);
    for row in &rows.sources {
        assert!(
            card.contains_rect(*row) && row.height() > 4.0,
            "every row must be inside the card and tall enough to hit: {row:?}"
        );
    }
    // Two title lines — `SIDECHAIN` and the slot's name — stand above the first row, and at an 18 px title the subtitle's
    // descenders ran under it. The clearance is what a reader sees: a 13 pt line, a 10 pt line and the padding between them.
    let clearance = rows.sources[0].top() - card.top();
    assert!(
        clearance >= 36.0 * s,
        "the two title lines need room above the first row, not {clearance}"
    );
    // The tap's pair sits in the same row as CLOSE: both halves reachable at the smallest face, in their own cells, and never overlapping
    // each other or the key beside them.
    for (name, key) in [("PRE", rows.pre), ("POST", rows.post)] {
        assert!(
            card.contains_rect(key) && key.height() > 4.0,
            "{name} must be inside the card and tall enough to hit: {key:?}"
        );
    }
    assert!(
        !rows.pre.intersects(rows.post) && !rows.post.intersects(rows.close),
        "the three keys of the bottom row must not overlap: {:?} {:?} {:?}",
        rows.pre,
        rows.post,
        rows.close
    );
    assert!(card.contains_rect(rows.close), "and so must CLOSE");
}

#[test]
fn the_sc_light_goes_out_when_the_byte_does() {
    // The panel half of "a removal takes its key with it": `Rack::remove` repairs the byte (pinned in `tests/mixer.rs`), and the key's tip
    // is drawn from that byte — so once the byte is `0`, no track is named and the key is dark. `main` is what calls the removal, which is
    // why that half is a request in a panel test and a repair in the rack's own test.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    shared.slots[0].set_sidechain(2);
    let band = ui::mixer_panel::band_rects(upper_band());
    let sc = band.columns[ui::mixer_panel::Column::Slot(0).index()][0].extras[1].center();
    let keyed = tip_at(&ctx, &mut panel, &shared, sc);
    assert!(
        keyed.contains("ACID 2"),
        "the key names its track: {keyed:?}"
    );
    shared.slots[0].set_sidechain(0);
    let plain = tip_at(&ctx, &mut panel, &shared, sc);
    assert!(
        !plain.contains("ACID"),
        "a dark key names no track: {plain:?}"
    );
}

#[test]
fn the_card_writes_the_key_tap_and_stays_open() {
    // A tap is a mode, not an answer — the picker's `SEND`/`INSERT` precedent: the key writes the byte, the card stays up, and the light
    // behind it follows. `PRE` is the dark half, `POST` the lit one, exactly as the strip's own send pair is drawn.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: false,
    });
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, 3),
        1.0,
        3,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.pre.center(),
        Modifiers::NONE,
    );
    assert!(shared.slots[0].key_pre(), "`PRE` writes the byte");
    assert!(panel.sidechain_picker.is_some(), "and the card stays open");
    assert!(panel.dirty);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.post.center(),
        Modifiers::NONE,
    );
    assert!(!shared.slots[0].key_pre(), "`POST` writes it back");
    assert!(panel.sidechain_picker.is_some());
    // And the pair works on a `GLOBAL` row's card, which writes the **rack's** slot rather than the selected strip's: `SlotTarget::slot`
    // is the one mapping, and this is what proves the card uses it.
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: true,
    });
    // A `GLOBAL` row's list is every track, so its card is one row taller than a track's: the rect comes from the count the card itself
    // draws, the way `draw` asks `candidates` for it.
    let wide = ui::sidechain_card::candidates(
        &panel,
        ui::SlotTarget {
            slot: 0,
            global: true,
        },
    )
    .len();
    let global_rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, wide),
        1.0,
        wide,
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        global_rows.pre.center(),
        Modifiers::NONE,
    );
    assert!(
        panel.global.slots[0].key_pre(),
        "a `GLOBAL` row's card writes the rack's slot"
    );
    assert!(
        !shared.slots[0].key_pre(),
        "and leaves the strip's slot alone"
    );
}

#[test]
fn the_pre_key_is_lit_from_the_byte() {
    // The light is a reading of the byte, so the **fill** of each half has to follow it. Both captions are painted either way, so a text
    // assertion alone would pass with `lit` hard-wired to one answer — the lesson the tape deck's playhead test already records.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    shared.slots[0].set_sidechain(2);
    panel.sidechain_picker = Some(ui::SlotTarget {
        slot: 0,
        global: false,
    });
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, 3),
        1.0,
        3,
    );
    // Every fill painted inside a half, in paint order: a key is a face plus whatever it puts on top of it, so the whole set is what
    // "how this key looks" means. The claim is that a half's set **changes when the byte flips** and that the two halves differ in each
    // state — which a `lit` hard-wired to one answer cannot satisfy.
    let face = |panel: &mut PanelState| {
        let output = run_frame(&ctx, design_screen(), panel, &shared, vec![]);
        let painted = painted_rects(&output);
        let fills = |rect: eframe::egui::Rect| -> Vec<eframe::egui::Color32> {
            painted
                .iter()
                .filter(|(painted, _)| painted.contains(rect.center()))
                .map(|(_, colour)| *colour)
                .collect()
        };
        (fills(rows.pre), fills(rows.post))
    };
    shared.slots[0].set_key_pre(true);
    let (pre_with_pre_set, post_with_pre_set) = face(&mut panel);
    shared.slots[0].set_key_pre(false);
    let (pre_with_post_set, post_with_post_set) = face(&mut panel);
    assert!(
        !pre_with_pre_set.is_empty() && !post_with_post_set.is_empty(),
        "both halves must be painted: {pre_with_pre_set:?} {post_with_post_set:?}"
    );
    assert!(
        pre_with_pre_set != pre_with_post_set,
        "the `PRE` half changes when the byte flips: {pre_with_pre_set:?} against {pre_with_post_set:?}"
    );
    assert!(
        post_with_pre_set != post_with_post_set,
        "and so does `POST`: {post_with_pre_set:?} against {post_with_post_set:?}"
    );
    assert!(
        pre_with_pre_set != post_with_pre_set && pre_with_post_set != post_with_post_set,
        "in each state the two halves must look different from each other, or nothing is lit"
    );
    // The row's tip is read with the card put away: a card's shield is over the band, so nothing behind it is hovered — which is the
    // panel's own rule, not a gap in the test.
    shared.slots[0].set_key_pre(true);
    panel.sidechain_picker = None;
    let band = ui::mixer_panel::band_rects(upper_band());
    let sc = band.columns[ui::mixer_panel::Column::Slot(0).index()][0].extras[1].center();
    let tip = tip_at(&ctx, &mut panel, &shared, sc);
    assert!(
        tip.contains("pre-fader"),
        "the row's tip names the tap it listens at: {tip:?}"
    );
}

#[test]
fn the_picker_lists_midi_kinds_on_pitched_tracks_only() {
    use acid_app::ui::effect_picker::{offered, picker_rect, picker_rows};
    let band = card_panel();
    let track = ui::SlotTarget {
        slot: 0,
        global: false,
    };
    let global = ui::SlotTarget {
        slot: 0,
        global: true,
    };
    for device in [
        DeviceKind::Acid,
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
    ] {
        let kinds = offered(false, device);
        assert_eq!(kinds.len(), 15, "{device:?}");
        for midi in [
            EffectKind::MidiDelay,
            EffectKind::Chord,
            EffectKind::Arpeggiator,
        ] {
            assert!(
                kinds.iter().any(|kind| kind.index() == midi.index()),
                "{device:?} should offer {midi:?}"
            );
        }
        let current = Some(EffectKind::Reverb);
        let rows = picker_rows(
            picker_rect(band, 1.0, track, device, current),
            1.0,
            track,
            device,
            current,
        );
        assert_eq!(rows.kinds.len(), 15);
    }
    for (device, target) in [(DeviceKind::Drums, track), (DeviceKind::Acid, global)] {
        let kinds = offered(target.global, device);
        assert_eq!(kinds.len(), 12);
        assert!(kinds.iter().all(|kind| !kind.is_midi()));
        let current = Some(EffectKind::Reverb);
        let rows = picker_rows(
            picker_rect(band, 1.0, target, device, current),
            1.0,
            target,
            device,
            current,
        );
        assert_eq!(rows.kinds.len(), 12);
    }

    // And through the face: a DRUMS track's open picker paints no MIDI row.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        effect_picker: Some(track),
        ..PanelState::default()
    };
    panel.strip.cells = vec![ui::strip::StripCell {
        name: "DRUMS 1".to_string(),
        kind: DeviceKind::Drums,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    assert!(!words.iter().any(|word| word == "MIDI DELAY"));
    assert!(!words.iter().any(|word| word == "ARPEGGIATOR"));
}

#[test]
fn a_midi_row_draws_its_own_captions_switches_and_on() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Arpeggiator);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["RATE", "GATE", "OCTAVES", "UP", "HOLD"] {
        assert!(
            words.iter().any(|word| word == caption),
            "missing {caption}: {words:?}"
        );
    }
    let band = ui::mixer_panel::band_rects(upper_band());
    let column = ui::mixer_panel::Column::Slot(0).index();
    let on = band.columns[column][0].on.center();
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        on,
        Modifiers::NONE,
    );
    assert!(shared.slots[0].is_on(), "ON switches the slot on");
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        on,
        Modifiers::NONE,
    );
    assert!(!shared.slots[0].is_on(), "a second click bypasses it");

    shared.slots[0].set_kind(EffectKind::MidiDelay);
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    for caption in ["TIME", "FDBK", "GATE"] {
        assert!(
            words.iter().any(|word| word == caption),
            "missing MIDI DELAY caption {caption}: {words:?}"
        );
    }
}

#[test]
fn the_automated_master_fader_shows_and_refuses_outside_capture() {
    use acid_app::record::Phase;
    use acid_app::ui::theme;

    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(GlobalMix::default());
    global.master.set(0.4);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    panel.automation.rack.master = Some(0.8);
    let master = layout::master_cell(strips_area());
    let fader = ui::mixer_panel::master_fader_rect(master, 1.0);
    let accent = theme::palette(panel.scheme).led_accent;
    let out = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(
        painted_strokes(&out)
            .iter()
            .any(|(rect, stroke)| stroke.color == accent && rect.contains_rect(fader)),
        "the automated master fader wears a rectangular accent outline"
    );
    let words = hover(&ctx, &mut panel, &shared, design_screen(), fader.center()).join(" ");
    assert!(
        words.contains("80% (automated)"),
        "the master fader reads the driven value and marks it automated: {words}"
    );
    assert!(!panel.dirty);

    // Outside a capturing pass the hand is refused: no write, no dirty, no touch.
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        fader.center(),
        40.0,
    );
    assert_eq!(
        global.master.get(),
        0.4,
        "an automated master refuses the hand outside a capturing pass"
    );
    assert!(!panel.dirty);
    assert_eq!(panel.automation_touch, None);

    // During capture the drag starts from the driven value and writes the manual base.
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.rack_auto = true;
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        fader.center(),
        40.0,
    );
    let expected = 0.8 - 40.0 / fader.height();
    assert!(
        (global.master.get() - expected).abs() < 0.06,
        "the capture drag took over from the driven 0.8: {} (expected about {expected})",
        global.master.get()
    );
    assert!(panel.dirty, "the takeover dirtied the session");
}

#[test]
fn an_automated_global_effect_knob_and_key_obey_the_lane() {
    use acid_app::record::Phase;
    use acid_app::ui::boxed::dial_face;
    use acid_app::ui::theme;

    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(GlobalMix::default());
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    let reverb = &band.columns[ui::mixer_panel::Column::Slot(0).index()][1];
    let delay = &band.columns[ui::mixer_panel::Column::Slot(1).index()][1];
    panel.automation.rack.slots[0].knobs[0] = Some(0.9);
    panel.automation.rack.slots[0].on = Some(1.0);
    panel.automation.rack.slots[1].switches[0] = Some(1.0);
    let scale = layout::scale(design_screen());
    let accent = theme::palette(panel.scheme).led_accent;
    let out = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let face = dial_face(reverb.knobs[0], scale);
    assert!(
        painted_circles(&out)
            .iter()
            .any(|(centre, radius, stroke)| {
                (*centre - face.center()).length() < 0.5
                    && (*radius - (face.width() * 0.5 + 2.0 * scale)).abs() < 0.5
                    && stroke.color == accent
                    && stroke.width > 0.0
            }),
        "the automated reverb knob wears the circular accent ring"
    );
    let strokes = painted_strokes(&out);
    for (label, key) in [("reverb ON", reverb.on), ("delay FREE", delay.extras[0])] {
        assert!(
            strokes
                .iter()
                .any(|(rect, stroke)| stroke.color == accent && rect.contains_rect(key)),
            "the automated {label} key wears the rectangular accent outline"
        );
    }
    let captions = |output: &eframe::egui::FullOutput, cell: Rect| -> Vec<String> {
        painted_text_rects(output)
            .into_iter()
            .filter(|(rect, _)| cell.contains(rect.center()))
            .map(|(_, text)| text)
            .collect()
    };
    assert!(
        captions(&out, reverb.on).iter().any(|line| line == "ON"),
        "the driven ON key shows ON while the manual base is off"
    );
    assert!(
        captions(&out, delay.extras[0])
            .iter()
            .any(|line| line == "FREE"),
        "the driven delay switch shows FREE while the manual base is SYNC"
    );
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        reverb.knobs[0].center(),
    )
    .join(" ");
    assert!(
        words.contains("90% (automated)"),
        "the automated knob hover shows the driven value: {words}"
    );

    // Outside capture the hand is refused on the knob and the keys.
    let manual_knob = global.slots[0].knob(0);
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        reverb.knobs[0].center(),
        -20.0,
    );
    assert_eq!(global.slots[0].knob(0), manual_knob);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        reverb.on.center(),
        Modifiers::NONE,
    );
    assert!(!global.slots[0].is_on());
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        delay.extras[0].center(),
        Modifiers::NONE,
    );
    assert!(!global.slots[1].switch(0));
    assert!(!panel.dirty);
    assert_eq!(panel.automation_touch, None);

    // During capture the drag writes the manual base, and the keys toggle it.
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.rack_auto = true;
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        reverb.knobs[0].center(),
        -20.0,
    );
    assert!(
        global.slots[0].knob(0) > 0.9,
        "the capture drag took over from the driven 0.9: {}",
        global.slots[0].knob(0)
    );
    assert!(panel.dirty);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        reverb.on.center(),
        Modifiers::NONE,
    );
    assert!(
        global.slots[0].is_on(),
        "the capture click wrote the ON base"
    );
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        delay.extras[0].center(),
        Modifiers::NONE,
    );
    assert!(
        global.slots[1].switch(0),
        "the capture click wrote the FREE base"
    );
}

#[test]
fn an_automated_rack_eq_knob_and_on_key_obey_the_lane() {
    use acid_app::automation::EqBand;
    use acid_app::record::Phase;
    use acid_app::ui::boxed::dial_face;
    use acid_app::ui::theme;

    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(GlobalMix::default());
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());
    let eq = &band.columns[ui::mixer_panel::Column::Eq.index()][1];
    panel.automation.rack.eq[EqBand::Low.index()] = Some(0.9);
    panel.automation.rack.eq_on = Some(1.0);
    let scale = layout::scale(design_screen());
    let accent = theme::palette(panel.scheme).led_accent;
    let out = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let face = dial_face(eq.knobs[0], scale);
    assert!(
        painted_circles(&out)
            .iter()
            .any(|(centre, radius, stroke)| {
                (*centre - face.center()).length() < 0.5
                    && (*radius - (face.width() * 0.5 + 2.0 * scale)).abs() < 0.5
                    && stroke.color == accent
                    && stroke.width > 0.0
            }),
        "the automated rack EQ knob wears the circular accent ring"
    );
    assert!(
        painted_strokes(&out)
            .iter()
            .any(|(rect, stroke)| stroke.color == accent && rect.contains_rect(eq.on)),
        "the automated rack EQ ON key wears the rectangular accent outline"
    );
    let captions: Vec<String> = painted_text_rects(&out)
        .into_iter()
        .filter(|(rect, _)| eq.on.contains(rect.center()))
        .map(|(_, text)| text)
        .collect();
    assert!(
        captions.iter().any(|line| line == "ON"),
        "the driven rack EQ ON key shows ON while the manual base is off"
    );
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        eq.knobs[0].center(),
    )
    .join(" ");
    assert!(
        words.contains("(automated)"),
        "the automated rack EQ hover marks it automated: {words}"
    );

    // Outside capture the hand is refused on the knob and the ON key.
    let manual_knob = global.eq_low.get();
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.knobs[0].center(),
        -20.0,
    );
    assert_eq!(global.eq_low.get(), manual_knob);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.on.center(),
        Modifiers::NONE,
    );
    assert!(!global.eq_on.load(Ordering::Relaxed));
    assert!(!panel.dirty);

    // During capture the drag writes the manual base, and the ON key toggles it.
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.rack_auto = true;
    drag_knob(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.knobs[0].center(),
        -20.0,
    );
    assert!(
        global.eq_low.get() > 0.9,
        "the capture drag took over from the driven 0.9: {}",
        global.eq_low.get()
    );
    assert!(panel.dirty);
    common::click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        eq.on.center(),
        Modifiers::NONE,
    );
    assert!(
        global.eq_on.load(Ordering::Relaxed),
        "the capture click wrote the rack EQ ON base"
    );
}

#[test]
fn an_automated_synced_delay_time_snaps_on_release_during_capture() {
    use acid_app::record::Phase;

    // The same automated capture drag in FREE (no snap) gives the raw release position; in SYNC the knobs rest on the
    // nearest catalogue detent instead.
    let drag = |free: bool| -> f32 {
        let ctx = Context::default();
        let shared = SharedState::new();
        let global = Arc::new(GlobalMix::default());
        global.slots[1].set_kind(EffectKind::Delay);
        global.slots[1].set_switch(0, free);
        let mut panel = PanelState {
            mixer: true,
            states: vec![Arc::clone(&shared)],
            global: Arc::clone(&global),
            ..PanelState::default()
        };
        panel.record.phase = Phase::Recording;
        panel.record.targets.song = true;
        panel.record.rack_auto = true;
        panel.automation.rack.slots[1].knobs[0] = Some(0.2);
        let band = ui::mixer_panel::band_rects(upper_band());
        let rect = band.columns[ui::mixer_panel::Column::Slot(1).index()][1].knobs[0];
        drag_knob(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            rect.center(),
            -12.0,
        );
        assert!(panel.dirty, "the capture drag wrote the manual base");
        global.slots[1].knob(0)
    };
    let catalogue = acid_core::delay::affordable(acid_app::audio::mixer::DELAY_SECONDS);
    let raw = drag(true);
    assert!(
        catalogue.iter().all(|division| {
            (raw - acid_core::delay::position_of(*division, catalogue)).abs() > 1e-3
        }),
        "the FREE drag releases between detents: {raw}"
    );
    let snapped = drag(false);
    let detent =
        acid_core::delay::position_of(acid_core::delay::nearest(raw, catalogue), catalogue);
    assert!(
        (snapped - detent).abs() < 1e-5,
        "an automated synced TIME still snaps on release: {snapped} against {detent}"
    );
    assert!(
        (snapped - raw).abs() > 1e-3,
        "the synced knob did not rest on the raw FREE position: {snapped} against {raw}"
    );
}

#[test]
fn a_mix_frame_without_strips_paints_automated_rack_controls_without_panicking() {
    use acid_app::automation::EqBand;
    use acid_app::ui::theme;

    let ctx = Context::default();
    let shared = SharedState::new();
    let global = Arc::new(GlobalMix::default());
    let mut panel = PanelState {
        mixer: true,
        states: Vec::new(),
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    panel.strip.selected = 2;
    panel.automation.rack.master = Some(0.8);
    panel.automation.rack.slots[0].knobs[0] = Some(0.9);
    panel.automation.rack.slots[0].on = Some(1.0);
    panel.automation.rack.slots[1].switches[0] = Some(1.0);
    panel.automation.rack.eq[EqBand::Low.index()] = Some(0.9);
    panel.automation.rack.eq_on = Some(1.0);
    let out = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let fader = ui::mixer_panel::master_fader_rect(layout::master_cell(strips_area()), 1.0);
    let accent = theme::palette(panel.scheme).led_accent;
    assert!(
        painted_strokes(&out)
            .iter()
            .any(|(rect, stroke)| stroke.color == accent && rect.contains_rect(fader)),
        "the master fader still paints its automated outline with no strip mirror"
    );
}

#[test]
fn the_trk_send_tip_explains_a_midi_slot_has_no_audio_send() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::MidiDelay);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let rects = &ui::mixer_panel::strip_rects(strips_area(), 1)[0];
    let inert = tip_at(&ctx, &mut panel, &shared, rects.verb.center());
    assert!(inert.contains("TRK1"), "{inert:?}");
    assert!(
        inert.contains("no audio path"),
        "the inert send explains itself: {inert:?}"
    );
    let audio = tip_at(&ctx, &mut panel, &shared, rects.delay.center());
    assert!(audio.contains("TRK2"), "{audio:?}");
    assert!(
        !audio.contains("no audio path"),
        "the other slot's audio send still works: {audio:?}"
    );
}
