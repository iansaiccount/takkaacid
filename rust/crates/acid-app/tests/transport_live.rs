//! Transport: the audio thread publishes its step so the LEDs can chase it, and the panel's buttons write
//! the transport and tempo back.

use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{DeviceKind, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::theme;
use acid_app::ui::{
    PanelState, bottom_row, device_box, layout, pattern_box, transport, transport::nudge_tempo,
};
use acid_core::pattern::{Pattern, Step};
use acid_core::pitch::Pitch;

mod common;
use common::*;

/// One egui frame of the panel, so a test can read the shapes it painted.
fn frame(
    ctx: &egui::Context,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    run_frame(ctx, screen(), panel, shared, events)
}

/// The outline colours the frame painted on `rect`: a key's border and, when hovered, the ring inside it.
fn outlines(output: &egui::FullOutput, rect: egui::Rect) -> Vec<egui::Color32> {
    fn walk(shape: &egui::Shape, rect: egui::Rect, out: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(shape) => {
                let close = |a: f32, b: f32| (a - b).abs() < 1.0;
                if shape.stroke.width > 0.0
                    && close(shape.rect.left(), rect.left())
                    && close(shape.rect.top(), rect.top())
                    && close(shape.rect.width(), rect.width())
                    && close(shape.rect.height(), rect.height())
                {
                    out.push(shape.stroke.color);
                }
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, rect, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, rect, &mut out);
    }
    out
}

/// Click one point through three egui frames (warm-up, press, release).
fn click_at(shared: &SharedState, panel: &mut PanelState, pos: egui::Pos2) {
    let ctx = egui::Context::default();
    let button = |pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    for events in [
        vec![],
        vec![egui::Event::PointerMoved(pos), button(true)],
        vec![button(false)],
    ] {
        frame(&ctx, panel, shared, events);
    }
}

fn acid_pattern(l: &acid_app::ui::layout::PanelLayout) -> pattern_box::PatternBoxLayout {
    pattern_box::layout(l, DeviceKind::Acid)
}

fn acid_device(l: &acid_app::ui::layout::PanelLayout) -> device_box::DeviceBoxLayout {
    device_box::layout(l)
}

#[test]
fn every_face_paints_the_seven_bottom_actions_in_their_cells() {
    let l = layout::layout(screen());
    for kind in DeviceKind::ALL {
        let (mut panel, shared) = face(kind);
        let ctx = egui::Context::default();
        let output = frame(&ctx, &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        for action in bottom_row::ALL {
            let cell = bottom_row::cell(l.actions, action);
            let legend = bottom_row::label(action);
            assert!(
                placed
                    .iter()
                    .any(|(rect, text)| text == legend && cell.expand(1.0).contains_rect(*rect)),
                "{kind:?}: {legend} is not painted in its bottom-row cell {cell:?}"
            );
        }
    }
}

#[test]
fn the_roll_key_is_disabled_without_a_roll_face_and_has_no_click_or_learn_pick() {
    let l = layout::layout(screen());
    let roll_cell = bottom_row::cell(l.actions, bottom_row::Action::Roll);
    for kind in [DeviceKind::Acid, DeviceKind::Sampler, DeviceKind::Drums] {
        assert!(!bottom_row::enabled(bottom_row::Action::Roll, kind));
        let (mut panel, shared) = face(kind);
        click_at(&shared, &mut panel, roll_cell.center());
        assert!(!panel.roll, "{kind:?}: disabled ROLL opens nothing");
        let ctx = egui::Context::default();
        frame(&ctx, &mut panel, &shared, vec![]);
        let output = frame(
            &ctx,
            &mut panel,
            &shared,
            vec![egui::Event::PointerMoved(roll_cell.center())],
        );
        assert_ne!(
            output.platform_output.cursor_icon,
            egui::CursorIcon::PointingHand,
            "{kind:?}: a disabled key has no hover response"
        );

        // A learn session cannot pick the disabled ROLL.
        panel.learn = acid_app::ui::learn::Step::Choosing;
        click_at(&shared, &mut panel, roll_cell.center());
        assert_eq!(
            panel.learn,
            acid_app::ui::learn::Step::Choosing,
            "{kind:?}: disabled ROLL is not a learn pick"
        );
    }
    for kind in DeviceKind::ALL {
        if !kind.has_roll() {
            continue;
        }
        assert!(bottom_row::enabled(bottom_row::Action::Roll, kind));
        let (mut panel, shared) = face(kind);
        click_at(&shared, &mut panel, roll_cell.center());
        assert!(panel.roll, "{kind:?}: ROLL opens the roll face");
    }
}

#[test]
fn the_bottom_actions_dispatch_their_actions() {
    let l = layout::layout(screen());
    let at = |action| bottom_row::cell(l.actions, action).center();

    let shared = SharedState::new();
    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Save));
    assert!(panel.save_requested, "SAVE asks for a write");

    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Step));
    assert!(panel.step_mode, "STEP toggles step mode");

    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Mix));
    assert!(panel.mixer, "MIX opens the console");
    click_at(&shared, &mut panel, at(bottom_row::Action::Mix));
    assert!(!panel.mixer, "MIX closes it");

    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Song));
    assert!(panel.timeline, "SONG opens the timeline");
    click_at(&shared, &mut panel, at(bottom_row::Action::Song));
    assert!(!panel.timeline, "SONG closes it");

    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Learn));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Choosing);
    click_at(&shared, &mut panel, at(bottom_row::Action::Learn));
    assert_eq!(panel.learn, acid_app::ui::learn::Step::Idle);

    let mut panel = PanelState::default();
    click_at(&shared, &mut panel, at(bottom_row::Action::Banks));
    assert!(panel.songs.card.is_some(), "BANKS opens the card");
    // The card is modal over the face; a click outside its controls closes it.
    click_at(&shared, &mut panel, egui::Pos2::new(4.0, 4.0));
    assert!(panel.songs.card.is_none(), "the card closes");

    let mut panel = PanelState {
        strip: acid_app::ui::strip::Strip {
            cells: vec![acid_app::ui::strip::StripCell {
                name: "POLY 1".to_string(),
                kind: DeviceKind::PolySampler,
                number: 1,
                scheme: Scheme::Black,
                muted: false,
                key_locked: false,
                auto_locked: false,
            }],
            selected: 0,
        },
        ..PanelState::default()
    };
    click_at(&shared, &mut panel, at(bottom_row::Action::Roll));
    assert!(panel.roll, "ROLL opens on a machine that has one");
    click_at(&shared, &mut panel, at(bottom_row::Action::Roll));
    assert!(!panel.roll, "ROLL closes it");
}

#[test]
fn position_is_published_and_never_exceeds_fifteen() {
    let s = SharedState::new();
    s.set_transport(acid_app::device::Transport::Playing);
    s.tempo_bpm.set(300.0);
    s.set_pattern(std::sync::Arc::new(Pattern::from_steps(
        [Step::note(Pitch::A, -1); 16],
    )));
    let mut r = AudioRenderer::new(48_000.0, 2, s.clone(), 2_048);
    let mut out = vec![0.0f32; 4_096];
    for _ in 0..200 {
        r.render_into(&mut out);
        assert!(
            s.position.load(std::sync::atomic::Ordering::Relaxed) < 16,
            "the chase must stay inside the pattern"
        );
    }
    assert!(s.position.load(std::sync::atomic::Ordering::Relaxed) > 0);
}

#[test]
fn stopping_clears_the_chase() {
    let s = SharedState::new();
    s.set_transport(acid_app::device::Transport::Playing);
    s.set_pattern(std::sync::Arc::new(Pattern::from_steps(
        [Step::note(Pitch::A, -1); 16],
    )));
    let mut r = AudioRenderer::new(48_000.0, 2, s.clone(), 2_048);
    r.render_into(&mut vec![0.0f32; 4_096]);
    s.set_transport(acid_app::device::Transport::Stopped);
    r.render_into(&mut vec![0.0f32; 4_096]);
    let position = s.position.load(std::sync::atomic::Ordering::Relaxed);
    let playing = s.is_playing();
    let view = acid_app::ui::step_key::step_view(
        &Step::rest(),
        position,
        acid_core::pattern::Grid::Sixteenth,
        position,
        playing,
        false,
        false,
        true,
    );
    assert!(!view.current, "an LED must not stay lit after stop");
}

#[test]
fn tempo_nudges_land_on_whole_bpm_within_range() {
    assert_eq!(nudge_tempo(130.0, 1), 131.0);
    assert_eq!(nudge_tempo(300.0, 1), 300.0);
    assert_eq!(nudge_tempo(40.0, -1), 40.0);
}

#[test]
fn the_reverse_key_asks_for_a_direction() {
    // The row asks; the device's own engine takes the direction at the bar line. A row that wrote the atomic would be undone
    // by the next fan-out, which is the rule every key in this row follows.
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let at = acid_pattern(&layout::layout(screen())).reverse.center();
    click_at(&shared, &mut panel, at);
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(true)),
        "REVERSE off asks for the line to run backwards"
    );
    assert!(
        !shared.is_reversed(),
        "and must not write the device itself"
    );

    // Lit from the state the device is in, so a second press asks for the way back.
    shared.set_reversed(true);
    click_at(&shared, &mut panel, at);
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(false))
    );
}

#[test]
fn the_transpose_keys_ask_for_a_semitone_each_way() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let device = acid_device(&layout::layout(screen()));
    click_at(&shared, &mut panel, device.trans_up.center());
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Transpose(1))
    );
    click_at(&shared, &mut panel, device.trans_down.center());
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Transpose(-1))
    );
    // A performance control, like `REVERSE`: nothing a song holds, so nothing to save. A row that dirtied the session for it
    // would write a file for a press the save has no field for.
    assert!(
        !panel.dirty,
        "the transpose is not in the save file, so it must not mark the session unsaved"
    );
}

#[test]
fn the_grid_key_cycles_and_its_well_is_not_a_key() {
    // The grid is a pattern edit, not a transport request: the key writes the pattern at once and asks the rack for
    // nothing. The cell beside it is the value's well — the transpose readout's shape — so a click on it is a click on
    // the face, not a gesture.
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let pattern = acid_pattern(&layout::layout(screen()));
    click_at(&shared, &mut panel, pattern.grid_up.center());
    assert_eq!(
        panel.transport_request, None,
        "a grid press is not a transport request"
    );
    assert_eq!(panel.pattern.grid, acid_core::pattern::Grid::ThirtySecond);
    assert!(panel.dirty, "and it is a change to save");

    click_at(&shared, &mut panel, pattern.grid_display.center());
    assert_eq!(
        panel.pattern.grid,
        acid_core::pattern::Grid::ThirtySecond,
        "the well is read, not pressed"
    );
}

/// A hovered key's ring is ink on that key's own face: a lit key is a raised surface and takes `lit_ink`, an unlit one is a
/// well and keeps the accent. Written on the amber device, where the two are different colours — in black they are equal
/// by construction, so a black-scheme test could not tell the two halves apart.
#[test]
fn a_hovered_key_rings_itself_in_ink_that_reads_on_its_face() {
    // REVERSE unlit is the well key, REVERSE lit is the raised one: both halves in one frame.
    let shared = SharedState::new();
    let mut panel = PanelState {
        scheme: Scheme::AmbientMoss,
        ..PanelState::default()
    };
    let ctx = egui::Context::default();
    // Two frames: the first lays the key out, the second moves the pointer onto it and paints the ring.
    let rect = acid_pattern(&layout::layout(screen())).reverse;
    let ring = |panel: &mut PanelState| {
        let at = rect.center();
        frame(&ctx, panel, &shared, vec![egui::Event::PointerMoved(at)]);
        let output = frame(&ctx, panel, &shared, vec![egui::Event::PointerMoved(at)]);
        outlines(&output, rect)
    };

    shared.set_reversed(true);
    let stop = ring(&mut panel);
    assert!(
        stop.contains(&theme::palette(Scheme::AmbientMoss).lit_ink),
        "a lit key's ring must be ink for its raised face: {stop:?}"
    );
    assert!(
        !stop.contains(&theme::palette(Scheme::AmbientMoss).led_accent),
        "and not the accent, which is ink for the face and unreadable on a raised key: {stop:?}"
    );

    shared.set_reversed(false);
    let run = ring(&mut panel);
    assert!(
        run.contains(&theme::palette(Scheme::AmbientMoss).led_accent),
        "an unlit key's ring must be the accent on its well: {run:?}"
    );
}

/// The transpose's readout is a cell with nothing to click: the row answers at every cell but the readout's, which is what
/// makes it a display rather than a key that does nothing.
#[test]
fn the_transpose_readout_answers_nothing() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let at = acid_device(&layout::layout(screen()))
        .trans_display
        .center();
    let ctx = egui::Context::default();
    frame(&ctx, &mut panel, &shared, vec![]);
    frame(
        &ctx,
        &mut panel,
        &shared,
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ],
    );
    assert_eq!(
        panel.transport_request, None,
        "the readout is not a key: it asks the rack for nothing"
    );
    assert_eq!(
        panel.notice_now(std::time::Instant::now()),
        None,
        "and says nothing either, because it is not a key that has no answer"
    );
}

/// Each legend is painted inside the cell the catalogue names for it.
///
/// Every other test here finds its cell through the box or bottom-row layout, the same functions the drawing uses — so
/// binding a key's *cell* to the wrong name paints that key's word over its neighbour's rect and no click lands wrong.
/// This reads the painted text instead, which is the only thing on the face that knows which word belongs to which rect.
#[test]
fn each_legend_is_painted_in_the_cell_that_names_it() {
    use eframe::egui::Shape;

    fn walk(shape: &Shape, said: &mut Vec<(egui::Pos2, String)>) {
        match shape {
            Shape::Text(text) => said.push((text.pos, text.galley.text().to_string())),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, said)),
            _ => {}
        }
    }

    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = egui::Context::default();
    let output = frame(&ctx, &mut panel, &shared, vec![]);

    let mut said = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut said);
    }

    let l = layout::layout(screen());
    let pattern = acid_pattern(&l);
    let device = acid_device(&l);
    // The PATTERN box prints CLEAR, REVERSE, and the grid well's value and caption; the DEVICE box prints the transpose
    // well's value and caption; the bottom row prints its seven actions.
    for (legend, cell) in [
        ("CLEAR", pattern.clear),
        ("REVERSE", pattern.reverse),
        ("GRID", pattern.grid_display),
        ("1/16", pattern.grid_display),
        ("+0", device.trans_display),
        ("TR", device.trans_display),
    ] {
        assert!(
            said.iter()
                .any(|(pos, text)| text == legend && cell.contains(*pos)),
            "no {legend:?} painted inside its cell at {cell:?}"
        );
    }
    for action in bottom_row::ALL {
        let cell = bottom_row::cell(l.actions, action);
        let legend = bottom_row::label(action);
        assert!(
            said.iter()
                .any(|(pos, text)| text == legend && cell.contains(*pos)),
            "no {legend:?} painted inside its bottom-row cell at {cell:?}"
        );
    }
}

/// The readout is the displayed device's number, not the rack's: the row prints the value its two keys move.
///
/// The drawing takes `shared`, and `shared` is the device on the panel, so the same panel painted over two devices must print
/// two numbers. A row that read a rack-wide cell would print the same one twice.
#[test]
fn the_readout_shows_the_device_on_the_panel() {
    use eframe::egui::Shape;

    /// The text painted inside the readout's cell.
    fn readout(ctx: &egui::Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
        fn walk(shape: &Shape, rect: egui::Rect, said: &mut Vec<String>) {
            match shape {
                Shape::Text(text) if rect.contains(text.pos) => {
                    said.push(text.galley.text().to_string());
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, rect, said)),
                _ => {}
            }
        }

        let output = frame(ctx, panel, shared, vec![]);
        let rect = acid_device(&layout::layout(screen())).trans_display;
        let mut said = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, rect, &mut said);
        }
        said
    }

    let ctx = egui::Context::default();
    let mut panel = PanelState::default();
    let first = SharedState::new();
    first.set_transpose(3);
    assert!(
        readout(&ctx, &mut panel, &first)
            .iter()
            .any(|text| text == "+3"),
        "the row does not print the device's own transpose"
    );

    let second = SharedState::new();
    assert!(
        readout(&ctx, &mut panel, &second)
            .iter()
            .any(|text| text == "+0"),
        "a device with no transpose must print +0, not its neighbour's +3"
    );
}

/// A tempo a learned fader moves marks the session unsaved. The MIDI thread may not touch panel state, so it leaves a flag the
/// panel takes once a frame — without it, `AUTOSAVE` never wrote a fader-moved tempo and the name stayed plain silk over a file
/// that was out of date.
#[test]
fn a_tempo_a_controller_moves_marks_the_session_unsaved() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = egui::Context::default();
    assert!(!panel.dirty, "nothing has been touched");

    // The tempo fader picks up before it turns: a fader parked elsewhere is not an instruction to jump, so the controller has
    // to reach the knob's position before anything moves. Sweeping the whole span does that whatever the launch tempo is.
    let performance = std::sync::Arc::new(acid_app::midi::performance::PerformanceState::new());
    let bus = acid_app::device::BusState {
        slots: vec![std::sync::Arc::clone(&shared)],
        routes: vec![acid_app::midi::route::InputFilter::everything()],
        global: std::sync::Arc::new(acid_app::device::GlobalMix::default()),
        numbers: vec![1],
        performance: std::sync::Arc::clone(&performance),
        song: acid_app::song::SongRuntime::new(),
    };
    for value in [0u8, 127, 0, 127] {
        let _ = acid_app::midi::performance::apply(
            &performance,
            &bus,
            "test",
            acid_app::midi::message::MidiEvent::ControlChange {
                channel: 0,
                cc: 72,
                value,
            },
        );
    }
    let moved = shared.tempo_bpm.get();
    frame(&ctx, &mut panel, &shared, vec![]);
    assert!(panel.dirty, "the tempo is in the save file");

    // The flag is taken, not merely read: the next frame leaves the panel alone, so a save that clears `dirty` keeps it clear.
    panel.dirty = false;
    frame(&ctx, &mut panel, &shared, vec![]);
    assert!(!panel.dirty, "the flag was taken, not left set");
    assert!(moved > 0.0);
}

#[test]
fn stepping_a_bar_moves_the_song_playhead_and_the_timeline_view() {
    use acid_app::arrangement::TICKS_PER_BAR;
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    let mut rack = Rack::from_saved(&SavedState::default());
    let runtime = rack.song_runtime_arc();
    let mut panel = PanelState::default();
    runtime.publish_playhead(u64::from(TICKS_PER_BAR) * 2);

    let tick = transport::step_song_bar(&mut rack, &mut panel, 1);
    assert_eq!(tick, u64::from(TICKS_PER_BAR) * 3);
    assert_eq!(runtime.playhead_tick(), tick);
    assert_eq!(panel.timeline_view.playhead_tick, tick);
    assert_eq!(panel.timeline_view.selected_bar, 3);
    assert_eq!(runtime.take_seek(), Some(tick));

    let tick = transport::step_song_bar(&mut rack, &mut panel, -1);
    assert_eq!(tick, u64::from(TICKS_PER_BAR) * 2);
    assert_eq!(panel.timeline_view.playhead_tick, tick);
    assert_eq!(panel.timeline_view.selected_bar, 2);

    // Clamped at bar zero and reflected in the view.
    runtime.publish_playhead(u64::from(TICKS_PER_BAR) / 4);
    let tick = transport::step_song_bar(&mut rack, &mut panel, -1);
    assert_eq!(tick, 0);
    assert_eq!(panel.timeline_view.playhead_tick, 0);
    assert_eq!(panel.timeline_view.selected_bar, 0);
}

#[test]
fn stop_keeps_the_song_playhead_and_a_second_stop_rewinds_to_the_loop_start() {
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    let mut rack = Rack::from_saved(&SavedState::default());
    let arrangement = acid_app::arrangement::Arrangement {
        loop_in: 2,
        loop_out: 4,
        loop_on: true,
        ..Default::default()
    };
    *rack.arrangement_mut() = arrangement;
    let mut sync = acid_app::song::SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(acid_app::song::PlaybackSource::Song);
    let at_five = 5 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_five);
    rack.set_transport(acid_app::device::Transport::Playing);

    assert!(!transport::stop(&mut rack), "first stop is not a rewind");
    assert_eq!(rack.transport(), acid_app::device::Transport::Stopped);
    assert_eq!(
        runtime.playhead_tick(),
        at_five,
        "first stop keeps the playhead"
    );

    assert!(transport::stop(&mut rack), "second stop rewinds");
    assert_eq!(
        runtime.playhead_tick(),
        2 * u64::from(acid_app::arrangement::TICKS_PER_BAR),
        "second stop returns to loop_in when LOOP is on"
    );
    assert!(
        transport::stop(&mut rack),
        "third stop rewinds to the timeline start"
    );
    assert_eq!(
        runtime.playhead_tick(),
        0,
        "third stop returns to the start of the timeline"
    );
    assert!(
        !transport::stop(&mut rack),
        "further stops at the timeline start move nothing"
    );
    assert_eq!(runtime.playhead_tick(), 0);
}

#[test]
fn stop_rewinds_to_bar_zero_with_loop_off_and_clears_finished() {
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.arrangement_mut().loop_in = 2;
    rack.arrangement_mut().loop_out = 4;
    rack.arrangement_mut().loop_on = false;
    let mut sync = acid_app::song::SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(acid_app::song::PlaybackSource::Song);
    let at_three = 3 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_three);
    runtime.set_finished(true);
    rack.set_transport(acid_app::device::Transport::Playing);
    // One stop keeps the position, and a paused transport is stopped in place too.
    rack.set_transport(acid_app::device::Transport::Paused);
    assert!(!transport::stop(&mut rack));
    assert_eq!(runtime.playhead_tick(), at_three);
    assert!(transport::stop(&mut rack));
    assert_eq!(runtime.playhead_tick(), 0, "loop off rewinds to bar zero");
    assert!(!runtime.finished(), "the rewind clears the finished latch");
}

#[test]
fn stop_twice_in_pattern_source_never_seeks_the_song_playhead() {
    use acid_app::device::Rack;
    use acid_app::persist::SavedState;
    let mut rack = Rack::from_saved(&SavedState::default());
    let runtime = rack.song_runtime_arc();
    let at_four = 4 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_four);
    rack.set_transport(acid_app::device::Transport::Playing);
    assert!(!transport::stop(&mut rack));
    assert_eq!(rack.transport(), acid_app::device::Transport::Stopped);
    assert!(
        !transport::stop(&mut rack),
        "pattern source has no song rewind"
    );
    assert_eq!(runtime.playhead_tick(), at_four);
}

#[test]
fn tempo_nudge_editable_follows_the_tempo_lane_and_capture() {
    use acid_app::arrangement::Arrangement;
    use acid_app::automation::{AutomationLane, AutomationTarget, Curve, set_point, tempo_to_lane};
    use acid_app::device::{Rack, Transport};
    use acid_app::persist::SavedState;
    use acid_app::record::Phase;
    use acid_app::song::{PlaybackSource, SongSync};

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut panel = PanelState::default();
    assert!(
        transport::tempo_nudge_editable(&rack, &panel),
        "no lane and stopped keeps the manual tempo editable"
    );

    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    set_point(&mut lane.points, 0, tempo_to_lane(180.0), Curve::Hold);
    *rack.arrangement_mut() = Arrangement {
        rack_automation: vec![lane],
        ..Default::default()
    };
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    assert!(
        !transport::tempo_nudge_editable(&rack, &panel),
        "a playing Tempo lane refuses the nudge outside capture"
    );

    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.rack_auto = true;
    assert!(
        transport::tempo_nudge_editable(&rack, &panel),
        "a capturing pass with rack_auto and SONG may take over"
    );

    panel.record.rack_auto = false;
    assert!(
        !transport::tempo_nudge_editable(&rack, &panel),
        "SONG capture without the rack arm refuses"
    );
    panel.record.rack_auto = true;
    panel.record.phase = Phase::Armed;
    assert!(
        !transport::tempo_nudge_editable(&rack, &panel),
        "an armed pass is not capturing"
    );

    panel.record.phase = Phase::Recording;
    rack.set_transport(Transport::Stopped);
    assert!(
        transport::tempo_nudge_editable(&rack, &panel),
        "stopping keeps the manual tempo editable"
    );

    rack.set_transport(Transport::Playing);
    runtime.set_source(PlaybackSource::Pattern);
    assert!(
        transport::tempo_nudge_editable(&rack, &panel),
        "a Tempo lane is song-only, so Pattern playback keeps the manual tempo editable"
    );
}
