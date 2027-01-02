//! The harness every live test file drives the panel with: one window, one frame, one click.
//!
//! Round 02's review found the `BANKS` card's arithmetic written twice — eighteen helpers in `banks_live.rs`, thirteen in
//! `songs_live.rs`, and two `songs_top()`s that did not even mean the same thing — so the card's positions live here, as calls
//! into [`banks::Rects`] or into the panel's own layout. Nothing in this module computes a coordinate of the card.
//!
//! Phase 9's audit found the *frame* written twenty-one times: a `fn screen()` per file, a `run`/`run_on` per file, three
//! frames of pointer events per file, and the `Shape::Text` walker eight times. `screen()` was 980 × 560 in nine files and the
//! design size in eleven, by accident rather than by argument. So the window, the frame, the click and the walker are this
//! module's too, and a test file that needs a different window says which one it uses instead of writing another.
//!
//! `allow(dead_code)` because each test crate compiles its own copy of this module and uses the part it needs.

#![allow(dead_code)]

use std::sync::Arc;

use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{DeviceKind, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::banks::{self, Banks, Filter};
use acid_app::ui::bottom_row;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{PanelState, SongState, draw_panel};
use acid_core::adsr::AmpEnvSettings;
use acid_core::analysis::dominant_hz;
use acid_core::pitch::midi_to_hz;
use acid_core::sampler::{Patch, Region, Tone, Zone};
use eframe::egui::{
    Color32, Context, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect,
    vec2,
};

/// The window the panel is laid out in: the design's own width, a little shorter, so the card is drawn below the design size
/// and a row that only fits at the design size has to be found by the band, not by a taller window.
pub fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(980.0, 560.0))
}

/// The design's own window, 980 × 670 — the size a screenshot is taken at.
///
/// A test that drives the device card, the kit browser or the tape deck pads its frames at this size: those paint at the design
/// size, and `screen`'s shorter window letterboxes them. Which of the two a file uses is a decision on the page, not a
/// copy-pasted literal.
pub fn design_screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(980.0, 670.0))
}

/// A panel with one device of `kind` in the strip, selected, for the live tests that drive one face through `draw_panel`.
pub fn face(kind: DeviceKind) -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(kind);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: format!("{} 1", kind.name()),
        kind,
        number: 1,
        scheme: Scheme::Black,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.strip.selected = 0;
    panel.selected = 0;
    (panel, shared)
}

/// The panel the card is drawn over, as `layout` places it.
pub fn panel() -> Rect {
    layout(screen()).panel
}

pub fn scale_of() -> f32 {
    scale(screen())
}

/// The card's geometry with the song's strip: `ALL`, which is the chip the card opens on.
pub fn rects() -> banks::Rects {
    rects_for(Filter::All)
}

pub fn rects_for(filter: Filter) -> banks::Rects {
    banks::card_rects(panel(), scale_of(), filter)
}

/// One frame of the panel at `screen_rect`, answering everything egui painted this frame; `time` is egui's clock, or the frame's
/// own when the test has not moved it.
///
/// The `RawInput` is assembled here so no test file builds one: a frame is only as good as the window it is laid out in, and a
/// test that forgot `screen_rect` would lay the panel out in a zero-sized window and pass for the wrong reason. `hover` comes
/// through here too, with a clock of its own, so there is one place a frame is built.
pub fn run_frame_at(
    ctx: &Context,
    screen_rect: Rect,
    time: Option<f64>,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> eframe::egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(screen_rect),
        time,
        focused: true,
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| draw_panel(panel, shared, ui));
    output.textures_delta.clear();
    output
}

/// One frame at `screen_rect` on the frame's own clock.
pub fn run_frame(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> eframe::egui::FullOutput {
    run_frame_at(ctx, screen_rect, None, panel, shared, events)
}

/// One frame at `screen()`, its paint dropped: the frame most tests need.
pub fn run_on(ctx: &Context, panel: &mut PanelState, shared: &SharedState, events: Vec<Event>) {
    drop(run_frame(ctx, screen(), panel, shared, events));
}

/// One frame at `screen()` with the window unfocused, for the lost-focus paths.
pub fn run_unfocused(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) {
    let input = RawInput {
        screen_rect: Some(screen()),
        focused: false,
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| draw_panel(panel, shared, ui));
    output.textures_delta.clear();
}

/// One frame at `screen_rect`, its paint dropped: the shape a test uses when the window is its own variable rather than the
/// file's one — the letterbox band a click has to land outside, or a card driven at both sizes.
pub fn run_in(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) {
    drop(run_frame(ctx, screen_rect, panel, shared, events));
}

/// Press and release one key over two frames at `screen()`.
pub fn tap_key(ctx: &Context, panel: &mut PanelState, shared: &SharedState, key: Key) {
    run_on(
        ctx,
        panel,
        shared,
        vec![key_press(key, Modifiers::default())],
    );
    run_on(
        ctx,
        panel,
        shared,
        vec![key_release(key, Modifiers::default())],
    );
}

/// One key-down event, with the modifiers held at that moment.
pub fn key_press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// The matching key-up event.
pub fn key_release(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers,
    }
}

/// A press of the primary button at `at`, with `mods` held: the middle frame of a click.
pub fn press(at: Pos2, mods: Modifiers) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: mods,
    }
}

/// The release that ends a press. A release carries no modifiers: the panel reads them on the press that started the gesture.
pub fn release(at: Pos2) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::default(),
    }
}

/// Two quick clicks on one point: egui calls the pair a double-click.
pub fn double_click_at(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    mods: Modifiers,
) {
    run_on(ctx, panel, shared, vec![]);
    for _ in 0..2 {
        run_on(
            ctx,
            panel,
            shared,
            vec![Event::PointerMoved(at), press(at, mods)],
        );
        run_on(ctx, panel, shared, vec![release(at)]);
    }
}

/// A primary click at `at`, over three frames at `screen_rect`: the pointer settles there with `mods` held, presses, releases.
///
/// The first frame is not padding. egui only reports a click on a widget it had already seen hovered, which is how a control
/// that appears under a resting pointer cannot be clicked by accident.
pub fn click_in(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    mods: Modifiers,
) {
    let settled = vec![Event::PointerMoved(at), Event::ModifiersChanged(mods)];
    drop(run_frame(ctx, screen_rect, panel, shared, settled));
    drop(run_frame(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![press(at, mods)],
    ));
    drop(run_frame(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![release(at)],
    ));
}

/// The same click, at `screen()` and with no modifier held.
pub fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

/// The same click at `screen()`, with `mods` held — a ctrl-click, a shift-click, or a click that must prove a held modifier
/// changes nothing.
pub fn click_with(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    mods: Modifiers,
) {
    click_in(ctx, screen(), panel, shared, at, mods);
}

/// A wheel of `dy` pixels over the list: the pointer onto the band, then the wheel, in two frames. A hand turns a wheel over
/// what it is looking at, and the card reads it only there.
pub fn wheel(ctx: &Context, panel: &mut PanelState, shared: &SharedState, dy: f32) {
    wheel_at(ctx, panel, shared, rects().band.center(), dy);
}

/// The same wheel, over a place of the test's choosing — the strip, to prove a door does not move under it.
pub fn wheel_at(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    wheel_in(ctx, screen(), panel, shared, at, dy);
}

/// The same wheel in a caller-chosen window — the shape a test at another scale needs.
pub fn wheel_in(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    dy: f32,
) {
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, dy),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::default(),
        }],
    );
}

/// A wheel by a full delta vector over `at` in a caller-chosen window, then enough idle frames for egui's
/// smooth scroll to settle into whole rows.
pub fn wheel_delta_in(
    ctx: &Context,
    screen_rect: Rect,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
    delta: eframe::egui::Vec2,
) {
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    run_in(
        ctx,
        screen_rect,
        panel,
        shared,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta,
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::default(),
        }],
    );
    for _ in 0..30 {
        run_in(ctx, screen_rect, panel, shared, Vec::new());
    }
}

/// The centre of row `n` of the window: the row's name, which loads what its tag says.
pub fn row_centre(n: usize) -> Pos2 {
    rects().row(n).center()
}

/// The centre of the delete cross at row `n`'s right end.
pub fn cross_centre(n: usize) -> Pos2 {
    rects().cross(n).center()
}

/// The words a hover paints: the pointer moved onto `at` once and then left alone for a few frames, because egui waits for the
/// hand to settle before it shows a tooltip.
///
/// `screen` is the window the card is painted in, and it is a parameter because this module's cards paint at 980 × 560 while
/// the device card's and the kit browser's paint at the design size: the pointer and the layout have to be the same one, or
/// nothing is hovered. A tooltip is drawn into a floating layer, so its galley arrives in the same shape list as the panel's
/// own captions — which is what makes a hint assertable at all.
pub fn hover(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    screen: Rect,
    at: Pos2,
) -> Vec<String> {
    // The clock continues from wherever the test left it: egui refuses a frame whose time is behind the last one, and these
    // tests have already clicked, so the first hover frame cannot start at zero.
    let start = ctx.input(|input| input.time);
    let mut seen = Vec::new();
    // A frame with the pointer where it already is, then the move, then stillness: egui will not start a tooltip's delay on
    // the frame a click was released, and a test that clicks first would otherwise read the card's words but never its hint.
    for step in 0..6 {
        let events = match step {
            0 => Vec::new(),
            1 => vec![Event::PointerMoved(at)],
            _ => Vec::new(),
        };
        let output = run_frame_at(
            ctx,
            screen,
            Some(start + f64::from(step)),
            panel,
            shared,
            events,
        );
        let frame = painted_text(&output);
        seen.extend(frame);
    }
    seen
}

/// Every piece of text one frame painted **and where it landed**, tooltips included.
///
/// The rect is what a test about an empty band needs: `painted_text` can say which words were drawn, not whether any of them fell in a row
/// that must stay empty.
pub fn painted_text_rects(output: &eframe::egui::FullOutput) -> Vec<(eframe::egui::Rect, String)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(eframe::egui::Rect, String)>) {
        match shape {
            eframe::egui::Shape::Text(text) => {
                out.push((
                    text.galley.rect.translate(text.pos.to_vec2()),
                    text.galley.text().to_string(),
                ));
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every piece of text one frame painted, tooltips included.
pub fn painted_text(output: &eframe::egui::FullOutput) -> Vec<String> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<String>) {
        match shape {
            eframe::egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}
/// Every piece of text one frame painted with the position its anchor landed at, tooltips included.
pub fn painted_text_positions(output: &eframe::egui::FullOutput) -> Vec<(String, Pos2)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match shape {
            eframe::egui::Shape::Text(text) => out.push((text.galley.text().to_string(), text.pos)),
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every piece of text one frame painted, with the colour it was drawn in, tooltips included.
pub fn painted_text_colours(output: &eframe::egui::FullOutput) -> Vec<(String, Color32)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(String, Color32)>) {
        match shape {
            eframe::egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.fallback_color))
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}
/// Every piece of text one frame painted, with where it landed and the colour it was drawn in, tooltips included.
pub fn painted_text_inks(
    output: &eframe::egui::FullOutput,
) -> Vec<(eframe::egui::Rect, String, Color32)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(eframe::egui::Rect, String, Color32)>) {
        match shape {
            eframe::egui::Shape::Text(text) => out.push((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.text().to_string(),
                text.fallback_color,
            )),
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every filled rectangle one frame painted, with its colour and its rect: the walker for a control that hears nothing back,
/// like a meter, which is a picture of an atomic rather than a thing that answers a click.
pub fn painted_rects(
    output: &eframe::egui::FullOutput,
) -> Vec<(eframe::egui::Rect, eframe::egui::Color32)> {
    fn walk(
        shape: &eframe::egui::Shape,
        out: &mut Vec<(eframe::egui::Rect, eframe::egui::Color32)>,
    ) {
        match shape {
            eframe::egui::Shape::Rect(rect) => out.push((rect.rect, rect.fill)),
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The painted 3-px scrollbar thumbs on the right edge of `list` at `scale`.
pub fn scrollbar_thumbs(output: &eframe::egui::FullOutput, list: Rect, scale: f32) -> Vec<Rect> {
    painted_rects(output)
        .into_iter()
        .filter(|(rect, _)| {
            (rect.width() - 3.0 * scale).abs() < 0.05
                && rect.left() >= list.right() - 4.5 * scale
                && rect.right() <= list.right() + 0.01
                && rect.top() >= list.top()
                && rect.bottom() <= list.bottom() + 0.01
        })
        .map(|(rect, _)| rect)
        .collect()
}

/// Every path shape one frame painted, as its points: the walker for a shape-drawn marker that is neither a rect nor text.
pub fn painted_paths(output: &eframe::egui::FullOutput) -> Vec<Vec<Pos2>> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<Vec<Pos2>>) {
        match shape {
            eframe::egui::Shape::Path(path) => out.push(path.points.clone()),
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every circular stroke one frame painted, with its centre, radius and stroke: the walker for a ring marker.
pub fn painted_circles(
    output: &eframe::egui::FullOutput,
) -> Vec<(Pos2, f32, eframe::egui::Stroke)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(Pos2, f32, eframe::egui::Stroke)>) {
        match shape {
            eframe::egui::Shape::Circle(circle) if circle.stroke.width > 0.0 => {
                out.push((circle.center, circle.radius, circle.stroke));
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every rectangle one frame **stroked** rather than filled, with its stroke: the walker for a boundary that carries no fill, like
/// the line round a channel or a band cell.
pub fn painted_strokes(
    output: &eframe::egui::FullOutput,
) -> Vec<(eframe::egui::Rect, eframe::egui::Stroke)> {
    fn walk(
        shape: &eframe::egui::Shape,
        out: &mut Vec<(eframe::egui::Rect, eframe::egui::Stroke)>,
    ) {
        match shape {
            eframe::egui::Shape::Rect(rect) if rect.stroke.width > 0.0 => {
                out.push((rect.rect, rect.stroke));
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Where a chip is: the catalogue's order is the card's order, so this is a lookup rather than a second list.
pub fn chip_centre(filter: Filter) -> Pos2 {
    let index = Filter::ALL
        .iter()
        .position(|chip| *chip == filter)
        .expect("every chip is on the card");
    rects().chips[index].center()
}

pub fn search_centre() -> Pos2 {
    rects().search.center()
}

/// The `PREV` key on the card's pager row.
pub fn pager_prev_centre() -> Pos2 {
    rects().prev.center()
}

/// The `NEXT` key on the card's pager row.
pub fn pager_next_centre() -> Pos2 {
    rects().next.center()
}

/// The key beside the strip's field. The strip follows the chip, and the chip is the card's own state — so the card is asked
/// rather than handed a chip a test could name and the painter not have.
pub fn save_centre(panel: &PanelState) -> Pos2 {
    strip_rects(panel).strip_save.center()
}

pub fn copy_centre(panel: &PanelState) -> Pos2 {
    strip_rects(panel)
        .strip_copy
        .expect("only the song's strip has a copy key, and only a song chip is asked for one")
        .center()
}

/// The strip's name field, where a player types the document's name. The chip decides which field it is, as it decides the key.
pub fn strip_field_centre(panel: &PanelState) -> Pos2 {
    strip_rects(panel).strip_field.center()
}

/// The card's geometry for the chip it is on.
fn strip_rects(panel: &PanelState) -> banks::Rects {
    let card = panel.songs.card.as_ref().expect("the card is open");
    rects_for(card.filter)
}

pub fn footer_new_centre() -> Pos2 {
    rects().footer_new.center()
}

pub fn footer_import_centre() -> Pos2 {
    rects().footer_import.center()
}

pub fn footer_export_centre() -> Pos2 {
    rects().footer_export.center()
}

pub fn footer_close_centre() -> Pos2 {
    rects().footer_close.center()
}

/// The `BANKS` key on the panel, which opens the card.
pub fn banks_key() -> Pos2 {
    bottom_row::cell(layout(screen()).actions, bottom_row::Action::Banks).center()
}

/// The one way these tests build a panel: the library the card lists, and whether the session it is over is unsaved.
pub fn open_card(songs: Banks, dirty: bool) -> PanelState {
    PanelState {
        songs: SongState {
            card: Some(songs),
            ..SongState::default()
        },
        dirty,
        ..PanelState::default()
    }
}

// The live audio path: renderer blocks and the synthetic samples/measurements the sample-player tests share.

/// The sample rate the live audio-path tests render at.
pub const AUDIO_RATE: f32 = 48_000.0;

/// A half-amplitude sine at [`AUDIO_RATE`], ready to load as a sample or stretch through the renderer.
pub fn stretch_sample(hz: f32, seconds: f32) -> Arc<[f32]> {
    let len = (AUDIO_RATE * seconds) as usize;
    (0..len)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / AUDIO_RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into()
}

/// The index just past the last sample whose magnitude exceeds `threshold`.
pub fn last_audible(buf: &[f32], threshold: f32) -> usize {
    buf.iter()
        .rposition(|sample| sample.abs() > threshold)
        .map_or(0, |index| index + 1)
}

/// The dominant pitch around the onset of a rendered note.
pub fn pitch_of(buf: &[f32]) -> f32 {
    dominant_hz(&buf[4_000..10_000], AUDIO_RATE)
}

/// The amplitude of a tone at `hz` in `buf`, by direct projection.
pub fn amplitude_at(buf: &[f32], hz: f32) -> f32 {
    let mut re = 0.0f64;
    let mut im = 0.0f64;
    for (index, &sample) in buf.iter().enumerate() {
        let phase = std::f64::consts::TAU * f64::from(hz) * index as f64 / f64::from(AUDIO_RATE);
        re += f64::from(sample) * phase.cos();
        im += f64::from(sample) * phase.sin();
    }
    (2.0 * (re * re + im * im).sqrt() / buf.len() as f64) as f32
}

/// Last 10 ms block whose projection onto `hz` exceeds the threshold. Ten milliseconds is a whole
/// number of cycles at 300, 600 and 1200 Hz.
pub fn last_audible_at(samples: &[f32], hz: f32) -> usize {
    const BLOCK: usize = 480;
    let mut last = 0;
    for (index, block) in samples.as_chunks::<BLOCK>().0.iter().enumerate() {
        if amplitude_at(block, hz) > 0.02 {
            last = (index + 1) * BLOCK;
        }
    }
    last
}

/// Open the sampler's filter and hold a flat envelope so the voices are audible through the whole window.
pub fn open_sampler_window(state: &SharedState) {
    state.tuning.set(0.5);
    state.cutoff.set(1.0);
    state.resonance.set(0.0);
    state.env_mod.set(0.0);
    state.decay.set(1.0);
    state.accent.set(0.0);
    state.set_amp_env(AmpEnvSettings {
        attack: 0.0,
        decay: 1.0,
        sustain: 1.0,
        release: 0.0,
    });
}

/// Render `samples` samples through the live audio path into a fresh buffer.
pub fn render_audio(shared: &Arc<SharedState>, samples: usize) -> Vec<f32> {
    let mut renderer = AudioRenderer::new(AUDIO_RATE, 1, Arc::clone(shared), 1_024);
    let mut out = vec![0.0f32; samples];
    renderer.render_into(&mut out);
    out
}

/// A half-second 600 Hz file rooted at middle C over the whole keyboard, wide open and still.
pub fn stretch_sampler_shared(kind: DeviceKind, stretch: bool, bpm: f32) -> Arc<SharedState> {
    let shared = SharedState::for_kind(kind);
    open_sampler_window(&shared);
    shared.tempo_bpm.set(bpm);
    shared.set_stretch(stretch);
    let sample = stretch_sample(600.0, 0.5);
    let len = sample.len();
    shared.set_patch(Arc::new(Patch {
        name: "STRETCH".to_string(),
        zones: vec![Zone {
            sample,
            root_hz: midi_to_hz(60.0),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(len),
        }],
        launch: Tone {
            tuning: 0.5,
            cutoff: 1.0,
            resonance: 0.0,
            env_mod: 0.0,
            decay: 1.0,
            accent: 0.0,
        },
    }));
    shared
}
