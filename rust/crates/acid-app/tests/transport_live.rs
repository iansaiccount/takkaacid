//! Transport: the audio thread publishes its step so the LEDs can chase it, and the panel's buttons write
//! the transport and tempo back.

use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::Scheme;
use acid_app::state::SharedState;
use acid_app::ui::theme;
use acid_app::ui::{PanelState, layout, transport, transport::nudge_tempo};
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

/// Click one cell of the transport row through three egui frames (warm-up, press, release).
fn click_transport(shared: &SharedState, panel: &mut PanelState, which: transport::Cell) {
    let ctx = egui::Context::default();
    let pos = transport::cell(layout::layout(screen()).transport, which).center();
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
    click_transport(&shared, &mut panel, transport::Cell::Reverse);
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
    click_transport(&shared, &mut panel, transport::Cell::Reverse);
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(false))
    );
}

#[test]
fn the_transpose_keys_ask_for_a_semitone_each_way() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    click_transport(&shared, &mut panel, transport::Cell::TransposeUp);
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Transpose(1))
    );
    click_transport(&shared, &mut panel, transport::Cell::TransposeDown);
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
    click_transport(&shared, &mut panel, transport::Cell::Grid);
    assert_eq!(
        panel.transport_request, None,
        "a grid press is not a transport request"
    );
    assert_eq!(panel.pattern.grid, acid_core::pattern::Grid::ThirtySecond);
    assert!(panel.dirty, "and it is a change to save");

    click_transport(&shared, &mut panel, transport::Cell::GridWell);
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
    let ring = |panel: &mut PanelState, which: transport::Cell| {
        let rect = transport::cell(layout::layout(screen()).transport, which);
        let at = rect.center();
        frame(&ctx, panel, &shared, vec![egui::Event::PointerMoved(at)]);
        let output = frame(&ctx, panel, &shared, vec![egui::Event::PointerMoved(at)]);
        outlines(&output, rect)
    };

    shared.set_reversed(true);
    let stop = ring(&mut panel, transport::Cell::Reverse);
    assert!(
        stop.contains(&theme::palette(Scheme::AmbientMoss).lit_ink),
        "a lit key's ring must be ink for its raised face: {stop:?}"
    );
    assert!(
        !stop.contains(&theme::palette(Scheme::AmbientMoss).led_accent),
        "and not the accent, which is ink for the face and unreadable on a raised key: {stop:?}"
    );

    shared.set_reversed(false);
    let run = ring(&mut panel, transport::Cell::Reverse);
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
    let at = transport::cell(layout::layout(screen()).transport, transport::Cell::Readout).center();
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
/// Every other test here finds its cell through `transport::cell`, which is the same function the drawing uses — so binding
/// a key's *cell* to the wrong name paints that key's word over its neighbour's rect and no click lands wrong. This reads the
/// painted text instead, which is the only thing in the row that knows which word belongs to which rect.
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

    let rect = |which: transport::Cell| transport::cell(layout::layout(screen()).transport, which);
    // The readout prints the transpose as it stands, and this session has it at zero.
    for (legend, which) in [
        ("REVERSE", transport::Cell::Reverse),
        ("TRANS -", transport::Cell::TransposeDown),
        ("+0", transport::Cell::Readout),
        ("TRANS +", transport::Cell::TransposeUp),
        ("LEARN", transport::Cell::Learn),
    ] {
        assert!(
            said.iter()
                .any(|(pos, text)| text == legend && rect(which).contains(*pos)),
            "no {legend:?} painted inside {which:?} at {:?}",
            rect(which)
        );
    }

    // The `GRID` key prints its name, and its well prints the grid the pattern is on — `1/16` for a fresh session. Both
    // are painted inside their own cells, so the key and the value it is on cannot drift onto the face.
    for (legend, which) in [
        ("GRID", transport::Cell::Grid),
        ("1/16", transport::Cell::GridWell),
    ] {
        assert!(
            said.iter()
                .any(|(pos, text)| text == legend && rect(which).contains(*pos)),
            "no {legend:?} painted inside {which:?} at {:?}",
            rect(which)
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
        let rect = transport::cell(layout::layout(screen()).transport, transport::Cell::Readout);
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
