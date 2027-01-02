//! Transport requests and the panel's rectangular keys: the painted key every button on the face uses, and the one place
//! a transport request is turned into a rack write.
//!
//! The key is drawn rather than styled from a stock widget because the panel has no stock widgets: a lit
//! key's legend is ink for its raised face, a dark one is engraving on black.

use egui::{Rect, Response};

use super::theme;

/// What a transport key asked the player for.
///
/// A request rather than a write: the rack owns the transport, and it fans a change out to every device. A row that wrote
/// the displayed device's own atomic instead would be undone by the next `sync_transport`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Request {
    Play,
    /// Stop the clock and keep the step. Play resumes from it.
    Pause,
    /// Run this device's line the other way. The engine takes it at the bar line, so a mid-bar press waits.
    Reverse(bool),
    /// Move this device a semitone, as a performance control.
    Transpose(i32),
    /// Stop the clock in place; a second press while already stopped rewinds SONG to the loop start when LOOP is on, else bar zero.
    Stop,
    /// Stop everything immediately and silence all sound, including effect tails.
    Panic,
    /// One BPM, in the direction of the key.
    NudgeTempo(i8),
    /// Start, cancel or end a recording pass (the deck's RECORD key).
    Record,
    /// Step the song playhead one bar back or forward.
    StepBar(i8),
}

/// One BPM up or down, clamped to the panel's tempo range.
pub fn nudge_tempo(bpm: f32, direction: i8) -> f32 {
    acid_core::timing::clamp_bpm(bpm + f32::from(direction))
}

/// What a `GRID` press says on the status line: the bar's length before and after, and — only when the shorter bar drops
/// sound — how many steps that had it.
///
/// `held` counts steps **that sounded**, not slots that stopped being drawn: the row already shows the new length the
/// moment it changes shape, so a count of bare slots would say nothing the face is not saying.
pub fn grid_notice(before: usize, after: usize, held: usize) -> String {
    if held == 0 {
        format!("{before} TO {after} STEPS")
    } else {
        format!("{before} TO {after} STEPS, {held} HELD")
    }
}

/// Move the rack's tempo one BPM in `direction`, and answer whether the session is now unsaved (it is: the tempo is in the
/// save file).
///
/// **The one place a `Request` moves the tempo.** The deck's stepper and the arrow keys both arrive here, so neither can
/// answer "is this a change worth writing" differently from the other. A learned fader reaches the same answer by a different
/// road: it writes the cell from the MIDI thread, which cannot touch panel state, and leaves `SharedState::tempo_written` for
/// the panel to take — `draw_panel` for the device on screen, `take_tempo_moved` for the rest of the rack.
pub fn apply_nudge(rack: &mut crate::device::Rack, direction: i8) -> bool {
    let next = nudge_tempo(rack.tempo_bpm(), direction);
    rack.set_tempo_bpm(next);
    // True even when the number did not move because it was already at the end of its range: the question this answers is
    // which control wrote, not whether the value differs — a file written for a clamped nudge is the smaller wrong.
    true
}

/// Whether a tempo nudge may write the manual BPM: true when no Tempo lane drives the playing Song, or a live
/// recording pass captures it.
///
/// The deck's arrows, the keyboard shortcut and the performance keys all ask this one question; a driven lane refuses
/// the write outside capture so the manual base and the session's dirty flag stay untouched.
pub fn tempo_nudge_editable(rack: &crate::device::Rack, panel: &super::PanelState) -> bool {
    let target = crate::automation::AutomationTarget::Tempo;
    crate::automation::shown_automation(rack)
        .value_for(target)
        .is_none()
        || crate::automation::can_take_over(&panel.record, target)
}

/// What a `PAUSE` says when there is nothing to pause. A key that refuses in silence reads as broken.
pub const NOTHING_TO_PAUSE: &str = "NOTHING TO PAUSE";

/// Pause the rack, or answer `false` because there is nothing to pause.
///
/// The rule is the rack's (`Rack::set_transport` refuses a pause from `Stopped`, because the engine keeps its step through a
/// stop and a pause taken there would resume mid-bar); this asks it rather than keeping a second copy of it, and the words
/// stay here, beside the `Request` they answer. In the library rather than in `main` so the answer has a test.
pub fn pause(rack: &mut crate::device::Rack) -> bool {
    rack.set_transport(crate::device::Transport::Paused)
}

/// Stop the clock in place; a second press while already stopped rewinds SONG to the loop start when LOOP is on (else bar
/// zero), and a third press once at the loop start returns to the timeline start. Answers whether the playhead moved.
///
/// **The one place a `STOP` writes.** The deck key, the row's STOP key and MIDI `STOP` all arrive here, so the panel and a
/// learned pad cannot disagree about what one press means. Pattern source has no song playhead to rewind, so a second
/// press there is a no-op.
pub fn stop(rack: &mut crate::device::Rack) -> bool {
    if rack.transport() != crate::device::Transport::Stopped {
        rack.set_transport(crate::device::Transport::Stopped);
        return false;
    }
    let runtime = rack.song_runtime_arc();
    if runtime.source() == crate::song::PlaybackSource::Song {
        let compiled = runtime.compiled_snapshot();
        let bar = runtime.playhead_tick() / u64::from(crate::arrangement::TICKS_PER_BAR);
        let target_bar = if compiled.loop_on && compiled.loop_in > 0 {
            if bar == u64::from(compiled.loop_in) || bar == 0 {
                0
            } else {
                compiled.loop_in
            }
        } else {
            0
        };
        let tick = u64::from(target_bar) * u64::from(crate::arrangement::TICKS_PER_BAR);
        let moved = runtime.playhead_tick() != tick;
        runtime.request_seek(tick);
        runtime.publish_playhead(tick);
        runtime.set_finished(false);
        return moved;
    }
    false
}

/// Move the device on the panel by `semitones`, clamped to an octave.
///
/// **The one place a `Request::Transpose` writes.** It is the machine in front of you's own performance control: the cell is
/// the one its engine reads and the one the row's readout prints, so the two keys cannot move a device the row is not showing,
/// and a second device keeps whatever transpose it has. Nothing is saved — like `REVERSE`, it belongs to a set, not to a song —
/// so this answers nothing about the session being dirty.
pub fn apply_transpose(rack: &crate::device::Rack, semitones: i32) {
    let state = rack.state();
    state.set_transpose((state.transpose() + semitones).clamp(-12, 12));
}

/// Move the song playhead one bar and keep the timeline view's playhead and selected bar in step.
pub fn step_song_bar(
    rack: &mut crate::device::Rack,
    panel: &mut super::PanelState,
    direction: i8,
) -> u64 {
    let tick = crate::song::step_playhead(rack, direction);
    panel.timeline_view.playhead_tick = tick;
    panel.timeline_view.selected_bar = (tick / u64::from(crate::arrangement::TICKS_PER_BAR)) as u32;
    tick
}

/// Take the "a controller moved the tempo" flag from **every** device, and answer whether any of them had one.
///
/// The tempo is one cell for the whole rack, so the fader that moved it may have written its flag on a device the panel is not
/// showing — a second device hearing its own channel is enough. `draw_panel` drains the drawn device, which is the common
/// path; `main` calls this so the rest cannot leave a fader-moved tempo unsaved.
pub fn take_tempo_moved(rack: &crate::device::Rack) -> bool {
    let mut any = false;
    for device in rack.devices() {
        // `|=` and not `||`: both sides must run, or a later device's flag would stay set for another frame.
        any |= device.state.take_tempo_written();
    }
    any
}

/// A key on one of the cards. Every card is painted in the black scheme whatever the face behind it does, so this is the one
/// place that says so — a card that took the face's palette would go amber over an amber device.
pub fn card_button(ui: &mut egui::Ui, id: &str, rect: Rect, label: &str, lit: bool) -> Response {
    transport_button(ui, id, rect, label, lit, &theme::BLACK, None)
}

/// A card key whose caption is drawn at a caller-chosen font instead of the row's scaled [`key_font`]: the sample
/// browser's rows carry file names, which are the card's content rather than a small key legend, so they ask for a
/// readable size.
pub fn card_button_at_font(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    font: egui::FontId,
    lit: bool,
) -> Response {
    transport_button_at_font(
        ui,
        id,
        rect,
        KeyCaption { label, font },
        lit,
        &theme::BLACK,
        None,
        None,
    )
}

/// A rectangular transport key. `lit` paints the legend in the palette's `lit_ink`, the way RUN glows while playing.
///
/// `mnemonic` is the letter that presses this key from the keyboard: it is underlined on the key, so a face says its own keys.
pub fn transport_button(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    lit: bool,
    p: &theme::Palette,
    mnemonic: Option<char>,
) -> Response {
    transport_button_at_font(
        ui,
        id,
        rect,
        KeyCaption {
            label,
            font: key_font(rect),
        },
        lit,
        p,
        mnemonic,
        None,
    )
}

/// A transport key whose caption is shrunk just enough to fit its width when [`key_font`] would overflow.
///
/// The sampler's LFO keys carry whole-word captions such as `ENV MOD` in a narrow cell of the eleven-cell row; a shrunk
/// word still says what the key is, where an ellipsis would not and an overflow would leave the cell.
pub fn transport_button_fitted(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    lit: bool,
    p: &theme::Palette,
    mnemonic: Option<char>,
) -> Response {
    let font = key_caption_font(ui.painter(), rect, label, key_font(rect));
    transport_button_at_font(
        ui,
        id,
        rect,
        KeyCaption { label, font },
        lit,
        p,
        mnemonic,
        None,
    )
}

/// A transport key whose caption carries a held-modifier mnemonic underline instead of a permanent key mark.
///
/// The canvas is the same as [`transport_button`]; the underline uses the face's accent (or the lit legend's ink where an
/// accent would not read) so holding Shift or Ctrl reveals each letter shortcut on its own button.
pub fn transport_button_revealed(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    lit: bool,
    p: &theme::Palette,
    revealed_mnemonic: Option<char>,
) -> Response {
    let font = key_caption_font(ui.painter(), rect, label, key_font(rect));
    transport_button_at_font(
        ui,
        id,
        rect,
        KeyCaption { label, font },
        lit,
        p,
        None,
        revealed_mnemonic,
    )
}
/// A key that cannot be pressed: the unlit face with its caption visibly greyed out, and no pointer response.
pub fn transport_button_disabled(ui: &mut egui::Ui, rect: Rect, label: &str, p: &theme::Palette) {
    let painter = ui.painter();
    let font = key_caption_font(painter, rect, label, key_font(rect));
    theme::key_face(painter, rect, key_scale(rect), false, p);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        p.silkscreen_dim,
    );
}
/// A key's caption and the font it is drawn at, paired so the draw helper takes one argument rather than two.
struct KeyCaption<'a> {
    label: &'a str,
    font: egui::FontId,
}

#[allow(clippy::too_many_arguments)]
fn transport_button_at_font(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    caption: KeyCaption<'_>,
    lit: bool,
    p: &theme::Palette,
    mnemonic: Option<char>,
    revealed_mnemonic: Option<char>,
) -> Response {
    let KeyCaption { label, font } = caption;
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    let scale = key_scale(rect);
    // A lit key is a raised face and a legend on it, so its legend is `lit_ink`: `led_accent` is ink for the *face*, and in
    // the amber scheme a colour dark enough to read on amber is too dark to read on a near-black key.
    let legend = if lit { p.lit_ink } else { p.silkscreen };

    let painter = ui.painter();
    theme::key_face(painter, rect, scale, lit, p);
    // The letter that presses the key is underlined on it; a key with no key has only its caption.
    let mark = match revealed_mnemonic {
        Some(letter) => Some((letter, if lit { legend } else { p.led_accent })),
        None => mnemonic.map(|letter| (letter, legend)),
    };
    match mark {
        Some((letter, ink)) => {
            super::text::with_mnemonic(painter, rect, label, font, legend, letter, ink);
        }
        None => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                font,
                legend,
            );
        }
    }
    if response.hovered() {
        // The ring follows the legend's rule, because it is drawn on the same face: a lit key's is `lit_ink`, where
        // the face's accent is unreadable in the amber scheme, and an unlit key's well takes the accent.
        theme::key_ring(painter, rect, scale, lit, p);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// A key's own scale, from its height: the corner radius, the stroke and the legend all follow it.
///
/// Public because the transpose's well sits in the same row and scales off its own rect too — a second spelling of this
/// arithmetic would let the well and the keys beside it drift apart at a small window.
pub fn key_scale(rect: Rect) -> f32 {
    (rect.height() / 44.0).clamp(0.65, 1.6)
}

/// The font a key's caption is drawn at. Public because a card that fits a label into a key — a port's name belongs to the
/// machine and can be as long as it likes — has to measure with the font that will draw it, and a second spelling of this
/// arithmetic would drift from this one.
pub fn key_font(rect: Rect) -> egui::FontId {
    theme::legend(13.0 * key_scale(rect))
}

/// A key's caption font, shrunk just enough to fit the key's width when the base `key_font` would overflow.
///
/// The caption is not cut with an ellipsis: a key's legend is a whole word (`ENV MOD`), and a shrunk word still says what
/// the key is. Shared with `boxed::key_caption_font`, so a boxed spare key and a transport key fit their captions by the
/// same measure.
pub(super) fn key_caption_font(
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    base: egui::FontId,
) -> egui::FontId {
    let available = rect.width() - 2.0 * key_scale(rect);
    if available <= 0.0 {
        return base;
    }
    let width = painter
        .layout_no_wrap(label.to_string(), base.clone(), egui::Color32::PLACEHOLDER)
        .rect
        .width();
    if width <= available || width <= 0.0 {
        return base;
    }
    egui::FontId::new((base.size * available / width).max(1.0), base.family)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pause_with_nothing_to_pause_answers_so() {
        let mut rack = crate::device::Rack::from_saved(&crate::persist::SavedState::default());
        // A stopped rack: the engine keeps its step through a stop, so a pause taken here would resume mid-bar. It is refused,
        // and that refusal is what `main` turns into a notice — a key that refuses in silence reads as broken.
        assert!(!pause(&mut rack), "there is nothing to pause");
        assert_eq!(rack.transport(), crate::device::Transport::Stopped);

        rack.set_transport(crate::device::Transport::Playing);
        assert!(pause(&mut rack), "a playing rack pauses");
        assert_eq!(rack.transport(), crate::device::Transport::Paused);
        // A pause of a pause is a pause: there is still something there to pause.
        assert!(pause(&mut rack));
        assert_eq!(rack.transport(), crate::device::Transport::Paused);
        assert!(
            NOTHING_TO_PAUSE.is_ascii(),
            "the face may not print a glyph"
        );
    }

    #[test]
    fn the_transpose_moves_the_device_on_the_panel_and_no_other() {
        // The transpose is a performance control and it belongs to the machine in front of you: the row prints that device's
        // cell, so the write lands on that cell and nowhere else.
        let mut rack = crate::device::Rack::from_saved(&crate::persist::SavedState::default());
        rack.add(crate::device::DeviceKind::Acid)
            .expect("room for a second");
        rack.select(1);
        apply_transpose(&rack, 3);
        assert_eq!(rack.devices()[1].state.transpose(), 3);
        assert_eq!(
            rack.devices()[0].state.transpose(),
            0,
            "the other device is untouched"
        );

        rack.select(0);
        apply_transpose(&rack, -20);
        assert_eq!(
            rack.devices()[0].state.transpose(),
            -12,
            "an octave down is the floor"
        );
        assert_eq!(
            rack.devices()[1].state.transpose(),
            3,
            "and the second keeps its own"
        );
    }

    #[test]
    fn a_tempo_nudge_moves_the_rack_and_marks_the_session_unsaved() {
        let mut rack = crate::device::Rack::from_saved(&crate::persist::SavedState::default());
        let before = rack.tempo_bpm();
        assert!(
            apply_nudge(&mut rack, 1),
            "a nudge changes the tempo, and the tempo is in the save file"
        );
        assert_eq!(rack.tempo_bpm(), nudge_tempo(before, 1));
        assert!(
            apply_nudge(&mut rack, -1),
            "and so does the other direction"
        );
        assert_eq!(rack.tempo_bpm(), before);

        // At the end of the range the number cannot move; the answer is about which control wrote, not whether it moved, so
        // a file written for a clamped nudge is the smaller wrong.
        rack.set_tempo_bpm(300.0);
        assert!(apply_nudge(&mut rack, 1), "a nudge at the top still wrote");
        assert_eq!(rack.tempo_bpm(), 300.0);
    }
    /// What a `GRID` press says: the bar before and after, and — only when the shorter bar drops sound — how many steps
    /// that had it. A press that costs nothing says nothing about clearing, and a press that costs sound always says so.
    #[test]
    fn the_notice_reads_as_a_bar_before_and_after() {
        assert_eq!(grid_notice(16, 32, 0), "16 TO 32 STEPS");
        assert_eq!(grid_notice(32, 12, 3), "32 TO 12 STEPS, 3 HELD");
        assert_eq!(grid_notice(16, 12, 0), "16 TO 12 STEPS");
    }
}
