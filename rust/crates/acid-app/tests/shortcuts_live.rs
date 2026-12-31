//! The face's Shift and Ctrl shortcuts, the Ctrl+S save chord, their modality guards, and the held-modifier mnemonic reveal.

mod common;
use common::*;

use std::sync::Arc;
use std::time::Instant;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::midi::performance::PerformanceTarget;
use acid_app::state::SharedState;
use acid_app::ui::dispatch::{self, Handled};
use acid_app::ui::learn::Step;
use acid_app::ui::shortcuts::{self, Shortcut};
use acid_app::ui::strip::StripCell;
use acid_app::ui::{
    PanelState, bottom_row, boxed, layout, pattern_box, random_box, theme, transport,
};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, Step as PatternStep};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Event, FullOutput, Key, Modifiers, Pos2, Rect, Shape, Stroke};

fn one_note_shared() -> Arc<SharedState> {
    let shared = SharedState::new();
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    pattern.steps[0] = PatternStep::note(Pitch::C, 0);
    shared.set_pattern(Arc::new(pattern));
    shared
}

fn press(
    panel: &mut PanelState,
    shared: &SharedState,
    bank: &mut PatternBank,
    key: Key,
    shift: bool,
    ctrl: bool,
) -> Handled {
    let events = vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ctrl,
            ..Modifiers::default()
        },
    }];
    let kind = panel.showing_kind();
    let roll = panel.roll && kind.has_roll();
    let pressed = dispatch::presses(&events, kind, roll);
    assert_eq!(pressed.len(), 1, "{key:?} should be claimed by the panel");
    dispatch::handle(pressed[0], panel, shared, bank)
}

#[test]
fn shift_c_still_arms_and_clears_and_shares_the_buttons_path() {
    let ctx = Context::default();
    let shared = one_note_shared();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState {
        pattern: shared.pattern(),
        ..PanelState::default()
    };
    let l = layout::layout(design_screen());
    let clear_centre = pattern_box::layout(&l, DeviceKind::Acid).clear.center();

    // The button arms, and the shortcut clears the same pending CLEAR.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        clear_centre,
        Modifiers::default(),
    );
    assert!(panel.clear_armed_at.is_some(), "the first click arms");
    assert!(shared.pattern().steps[0].on);
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::C, true, false),
        Handled::Shortcut(Shortcut::Clear)
    );
    assert!(!shared.pattern().steps[0].on, "the second press clears");
    assert_eq!(panel.clear_armed_at, None);
    assert!(panel.dirty);

    // Two shortcuts, with no button in between, take the same path: arm, then clear.
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    pattern.steps[0] = PatternStep::note(Pitch::E, 0);
    shared.set_pattern(Arc::new(pattern));
    panel.pattern = shared.pattern();
    panel.clear_armed_at = None;
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::C, true, false),
        Handled::Shortcut(Shortcut::Clear)
    );
    assert!(panel.clear_armed_at.is_some());
    assert!(shared.pattern().steps[0].on);
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::C, true, false),
        Handled::Shortcut(Shortcut::Clear)
    );
    assert!(!shared.pattern().steps[0].on);
}

#[test]
fn shift_r_rolls_a_new_pattern_and_disarms_clear() {
    let shared = one_note_shared();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState {
        pattern: shared.pattern(),
        clear_armed_at: Some(Instant::now()),
        ..PanelState::default()
    };
    let before = *shared.pattern();
    let handled = press(&mut panel, &shared, &mut bank, Key::R, true, false);
    assert_eq!(handled, Handled::Shortcut(Shortcut::Randomise));
    assert_ne!(*shared.pattern(), before, "RANDOM rolls a fresh pattern");
    assert_eq!(*panel.pattern, *shared.pattern());
    assert!(panel.dirty);
    assert!(panel.clear_armed_at.is_none(), "a roll disarms CLEAR");
}

#[test]
fn shift_n_toggles_repeat_random_on_the_focused_device() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    assert!(!shared.repeat_random(), "REPEAT RANDOM starts off");
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::N, true, false),
        Handled::Shortcut(Shortcut::RepeatRandom)
    );
    assert!(shared.repeat_random(), "shift+N turns REPEAT RANDOM on");
    assert!(
        panel.dirty,
        "toggling REPEAT RANDOM marks the session unsaved"
    );
    panel.dirty = false;
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::N, true, false),
        Handled::Shortcut(Shortcut::RepeatRandom)
    );
    assert!(!shared.repeat_random(), "shift+N turns it off again");
    assert!(panel.dirty);

    // The drum machine's RANDOM box has REPEAT RANDOM too, so the chord toggles it as on every other face.
    panel.dirty = false;
    panel.strip.cells = vec![StripCell {
        name: "DRUMS 1".to_string(),
        kind: DeviceKind::Drums,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::N, true, false),
        Handled::Shortcut(Shortcut::RepeatRandom)
    );
    assert!(
        shared.repeat_random(),
        "shift+N turns DRUMS REPEAT RANDOM on"
    );
    assert!(panel.dirty);
}

#[test]
fn shift_i_changes_the_grid_disarms_clear_and_refreshes_the_mirror() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState {
        pattern: shared.pattern(),
        clear_armed_at: Some(Instant::now()),
        ..PanelState::default()
    };
    let before = shared.pattern().grid;
    let handled = press(&mut panel, &shared, &mut bank, Key::I, true, false);
    assert_eq!(handled, Handled::Shortcut(Shortcut::Grid));
    assert_eq!(shared.pattern().grid, before.next());
    assert_eq!(panel.pattern.grid, before.next());
    assert!(panel.clear_armed_at.is_none());
    assert!(panel.dirty);
    assert!(panel.notice_now(Instant::now()).is_some());
}

#[test]
fn shift_v_asks_for_reverse_on_the_displayed_device() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::V, true, false),
        Handled::Shortcut(Shortcut::Reverse)
    );
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(true))
    );
    shared.set_reversed(true);
    panel.transport_request = None;
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::V, true, false),
        Handled::Shortcut(Shortcut::Reverse)
    );
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(false))
    );
}

#[test]
fn shift_p_toggles_step_mode_and_mix_and_roll_close_each_other() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::P, true, false),
        Handled::Shortcut(Shortcut::Step)
    );
    assert!(panel.step_mode);
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::P, true, false),
        Handled::Shortcut(Shortcut::Step)
    );
    assert!(!panel.step_mode);

    // MIX opens the console and closes ROLL, ending its undo session.
    panel.roll = true;
    panel.roll_undo = vec![*shared.pattern()];
    panel.roll_drag_before = Some(*shared.pattern());
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::M, true, false),
        Handled::Shortcut(Shortcut::Mix)
    );
    assert!(panel.mixer);
    assert!(!panel.roll);
    assert!(panel.roll_undo.is_empty());
    assert!(panel.roll_drag_before.is_none());
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::M, true, false),
        Handled::Shortcut(Shortcut::Mix)
    );
    assert!(!panel.mixer);
}

#[test]
fn shift_o_is_roll_only_and_opening_roll_closes_mix() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::O, true, false),
        Handled::Nothing,
        "the acid face has no roll"
    );
    assert!(!panel.roll);

    panel.strip.cells = vec![StripCell {
        name: "POLY 1".to_string(),
        kind: DeviceKind::PolySampler,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    panel.mixer = true;
    panel.roll_undo = vec![*shared.pattern()];
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::O, true, false),
        Handled::Shortcut(Shortcut::Roll)
    );
    assert!(panel.roll);
    assert!(!panel.mixer);
    assert!(panel.roll_undo.is_empty());
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::O, true, false),
        Handled::Shortcut(Shortcut::Roll)
    );
    assert!(!panel.roll);
}

#[test]
fn shift_l_toggles_the_sticky_session_and_remains_available_behind_a_card() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState {
        help_visible: true,
        learn: Step::Choosing,
        ..PanelState::default()
    };
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::L, true, false),
        Handled::Shortcut(Shortcut::Learn)
    );
    assert_eq!(panel.learn, Step::Idle);
    assert!(panel.help_visible, "LEARN does not close the card");

    // Listening is turned off with capture stopped too.
    panel.learn = Step::Listening(PerformanceTarget::Tempo);
    panel.performance.learn_start(PerformanceTarget::Tempo);
    assert!(panel.performance.learning());
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::L, true, false),
        Handled::Shortcut(Shortcut::Learn)
    );
    assert_eq!(panel.learn, Step::Idle);
    assert!(!panel.performance.learning());
}

#[test]
fn shift_b_toggles_the_banks_card_and_ctrl_s_requests_a_save() {
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::B, true, false),
        Handled::Shortcut(Shortcut::Banks)
    );
    assert!(panel.songs.card.is_some());
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::B, true, false),
        Handled::Refused,
        "a second Shift+B is refused while the card is up"
    );
    assert!(panel.songs.card.is_some());
    assert!(dispatch::escape(&mut panel, &shared));
    assert!(panel.songs.card.is_none());

    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::S, false, true),
        Handled::Shortcut(Shortcut::Save)
    );
    assert!(panel.save_requested);
}

#[test]
fn face_navigation_shortcuts_are_refused_behind_a_card_or_during_learn() {
    let face_keys = [
        (Key::C, Shortcut::Clear),
        (Key::R, Shortcut::Randomise),
        (Key::I, Shortcut::Grid),
        (Key::V, Shortcut::Reverse),
        (Key::P, Shortcut::Step),
        (Key::O, Shortcut::Roll),
        (Key::M, Shortcut::Mix),
        (Key::B, Shortcut::Banks),
        (Key::N, Shortcut::RepeatRandom),
    ];
    for (key, shortcut) in face_keys {
        let shared = one_note_shared();
        let mut bank = PatternBank::factory();
        let mut panel = PanelState {
            help_visible: true,
            ..PanelState::default()
        };
        panel.pattern = shared.pattern();
        let before = *shared.pattern();
        assert_eq!(
            press(&mut panel, &shared, &mut bank, key, true, false),
            Handled::Refused,
            "{shortcut:?} must be refused with a card up"
        );
        assert_eq!(*shared.pattern(), before);
        assert!(panel.clear_armed_at.is_none());
        assert!(!panel.step_mode && !panel.mixer && !panel.roll);
        assert!(panel.songs.card.is_none());
        assert!(panel.transport_request.is_none());
        assert!(panel.notice.is_none());

        let mut panel = PanelState {
            learn: Step::Choosing,
            ..PanelState::default()
        };
        panel.pattern = shared.pattern();
        assert_eq!(
            press(&mut panel, &shared, &mut bank, key, true, false),
            Handled::Refused,
            "{shortcut:?} must be refused during a learn"
        );
        assert_eq!(
            panel.learn,
            Step::Choosing,
            "the refused key kept the session"
        );
        assert_eq!(*shared.pattern(), before);
        assert!(panel.clear_armed_at.is_none());
        assert!(!panel.step_mode && !panel.mixer && !panel.roll);
        assert!(panel.songs.card.is_none());
        assert!(panel.transport_request.is_none());
    }

    // A mapping card is a card too.
    let shared = SharedState::new();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    panel.mapping_card.open = true;
    assert_eq!(
        press(&mut panel, &shared, &mut bank, Key::C, true, false),
        Handled::Refused
    );
    assert!(panel.clear_armed_at.is_none());
}

fn lines(output: &FullOutput) -> Vec<(Pos2, Pos2, Stroke)> {
    fn walk(shape: &Shape, out: &mut Vec<(Pos2, Pos2, Stroke)>) {
        match shape {
            Shape::LineSegment { points, stroke } => out.push((points[0], points[1], *stroke)),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The fitted legend font a boxed spare key draws its caption at, measured through the same helper the painter uses.
fn boxed_legend_font(ctx: &Context, rect: Rect, label: &str, s: f32) -> eframe::egui::FontId {
    let painter = eframe::egui::Painter::new(
        ctx.clone(),
        eframe::egui::LayerId::background(),
        design_screen(),
    );
    boxed::key_caption_font(&painter, rect, label, s)
}

fn has_underline(
    ctx: &Context,
    painted: &[(Pos2, Pos2, Stroke)],
    rect: Rect,
    label: &str,
    letter: char,
    font: &eframe::egui::FontId,
    ink: eframe::egui::Color32,
) -> bool {
    let size = ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                label.to_string(),
                font.clone(),
                eframe::egui::Color32::PLACEHOLDER,
            )
            .rect
            .size()
    });
    let text = Rect::from_center_size(rect.center(), size);
    let (from, to) = ctx.fonts_mut(|fonts| {
        let mut width = |text: &str| {
            fonts
                .layout_no_wrap(
                    text.to_string(),
                    font.clone(),
                    eframe::egui::Color32::PLACEHOLDER,
                )
                .rect
                .width()
        };
        let start = label
            .find(letter)
            .expect("the label prints the letter it is pressed by");
        let end = start + letter.len_utf8();
        (
            width(&label[..start]),
            width(&label[..start]) + width(&label[start..end]),
        )
    });
    painted.iter().any(|(start, end, stroke)| {
        stroke.color == ink
            && (start.y - end.y).abs() < 0.01
            && text.y_range().contains(start.y)
            && (start.x.min(end.x) - (text.left() + from)).abs() < 1.0
            && (start.x.max(end.x) - (text.left() + to)).abs() < 1.0
    })
}

#[test]
fn holding_shift_reveals_each_shortcuts_letter_and_release_returns_the_legend() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "POLY 1".to_string(),
        kind: DeviceKind::PolySampler,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let palette = theme::palette(Scheme::Black);
    let b = random_box::layout(&l, DeviceKind::PolySampler);
    let cases = [
        (
            pattern_box::layout(&l, DeviceKind::PolySampler).clear,
            "CLEAR",
            'C',
        ),
        (b.now, "NOW R", 'R'),
        (b.repeat_random, "REPEAT RANDOM", 'N'),
        (
            pattern_box::layout(&l, DeviceKind::PolySampler).reverse,
            "REVERSE",
            'V',
        ),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Learn),
            "LEARN",
            'L',
        ),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Banks),
            "BANKS",
            'B',
        ),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Step),
            "STEP",
            'P',
        ),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Roll),
            "ROLL",
            'O',
        ),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Mix),
            "MIX",
            'M',
        ),
    ];

    // No underline while Shift is up.
    let normal = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&normal);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label} should not wear its shortcut letter without Shift"
        );
    }

    // Holding Shift reveals each letter in the accent ink.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Modifiers::default()
        })],
    );
    let shifted = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&shifted);
    for (rect, label, letter) in cases {
        assert!(
            has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label}'s {letter} is not highlighted while Shift is held"
        );
    }

    // Releasing Shift returns the ordinary legend.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers::default())],
    );
    let after = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&after);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label} kept its underline after Shift was released"
        );
    }

    // CLEAR? still contains its C and underlines it while armed and Shift-held.
    panel.clear_armed_at = Some(Instant::now());
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Modifiers::default()
        })],
    );
    let armed = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&armed);
    let clear = pattern_box::layout(&l, DeviceKind::PolySampler).clear;
    assert!(
        has_underline(
            &ctx,
            &painted,
            clear,
            "CLEAR?",
            'C',
            &transport::key_font(clear),
            palette.led_accent,
        ),
        "CLEAR? still prints and underlines C"
    );
    let _ = s;
    let _ = shortcuts::LETTER_SHORTCUTS;
}

#[test]
fn holding_ctrl_reveals_ctrl_shortcut_letters_and_release_returns_the_legend() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "POLY 1".to_string(),
        kind: DeviceKind::PolySampler,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let palette = theme::palette(Scheme::Black);
    let copy = pattern_box::layout(&l, DeviceKind::PolySampler).copy;
    let cases = [
        (copy, "COPY", 'C'),
        (
            bottom_row::cell(l.actions, bottom_row::Action::Save),
            "SAVE",
            'S',
        ),
    ];
    let legend_font = |rect: Rect, label: &str| {
        if rect == copy {
            boxed_legend_font(&ctx, rect, label, s)
        } else {
            transport::key_font(rect)
        }
    };

    // No underline while Ctrl is up.
    let normal = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&normal);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &legend_font(rect, label),
                palette.led_accent,
            ),
            "{label} should not wear its Ctrl shortcut letter without Ctrl"
        );
    }

    // Holding Ctrl reveals COPY's C and SAVE's S in the accent ink.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers {
            ctrl: true,
            ..Modifiers::default()
        })],
    );
    let ctrled = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&ctrled);
    for (rect, label, letter) in cases {
        assert!(
            has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &legend_font(rect, label),
                palette.led_accent,
            ),
            "{label}'s {letter} is not highlighted while Ctrl is held"
        );
    }
    // A Shift chord's letter is not lit by Ctrl.
    let clear = pattern_box::layout(&l, DeviceKind::PolySampler).clear;
    assert!(
        !has_underline(
            &ctx,
            &painted,
            clear,
            "CLEAR",
            'C',
            &transport::key_font(clear),
            palette.led_accent,
        ),
        "CLEAR's Shift letter must not light while Ctrl is held"
    );

    // Releasing Ctrl returns the ordinary legend.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers::default())],
    );
    let after = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&after);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &legend_font(rect, label),
                palette.led_accent,
            ),
            "{label} kept its underline after Ctrl was released"
        );
    }
}

#[test]
fn paste_is_greyed_out_until_a_pattern_is_available_and_ctrl_reveals_its_v() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let mut bank = PatternBank::factory();
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let palette = theme::palette(Scheme::Black);
    let paste = pattern_box::layout(&l, DeviceKind::Acid).paste;

    // Empty clipboard with Ctrl held: disabled, greyed out, and no shortcut letter revealed.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers {
            ctrl: true,
            ..Modifiers::default()
        })],
    );
    let off = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&off);
    assert!(
        texts.iter().any(|line| line == "PASTE"),
        "disabled PASTE still prints its label"
    );
    assert!(
        !texts.iter().any(|line| line == "PASTE V"),
        "disabled PASTE must not reveal its shortcut while Ctrl is held"
    );
    let colours = painted_text_colours(&off);
    let (_, colour) = colours
        .iter()
        .find(|(line, _)| line == "PASTE")
        .expect("PASTE label");
    assert_eq!(
        *colour, palette.silkscreen_dim,
        "disabled PASTE is visibly greyed out like the transpose readout"
    );
    let face = painted_rects(&off)
        .into_iter()
        .rev()
        .find(|(rect, fill)| {
            *fill != eframe::egui::Color32::TRANSPARENT
                && rect.contains(paste.center())
                && (rect.width() - paste.width()).abs() < 0.01
                && (rect.height() - paste.height()).abs() < 0.01
        })
        .expect("PASTE face");
    assert_eq!(face.1, palette.key_face, "disabled PASTE is unlit");

    // A copied pattern lights PASTE and shows the underlined V while Ctrl is held.
    dispatch::clipboard(&[Event::Copy], false, &mut panel, &shared, &mut bank);
    let ready = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&ready);
    assert!(
        texts.iter().any(|line| line == "PASTE V"),
        "enabled PASTE reveals V while Ctrl is held: {texts:?}"
    );
    let colours = painted_text_colours(&ready);
    let (_, colour) = colours
        .iter()
        .find(|(line, _)| line == "PASTE V")
        .expect("PASTE V label");
    assert_eq!(*colour, palette.lit_ink, "available PASTE is highlighted");
    let face = painted_rects(&ready)
        .into_iter()
        .rev()
        .find(|(rect, fill)| {
            *fill != eframe::egui::Color32::TRANSPARENT
                && rect.contains(paste.center())
                && (rect.width() - paste.width()).abs() < 0.01
                && (rect.height() - paste.height()).abs() < 0.01
        })
        .expect("PASTE face");
    assert_eq!(face.1, palette.panel_raised, "available PASTE is lit");
    let painted = lines(&ready);
    assert!(
        has_underline(
            &ctx,
            &painted,
            paste,
            "PASTE V",
            'V',
            &boxed_legend_font(&ctx, paste, "PASTE V", s),
            palette.lit_ink,
        ),
        "PASTE underlines V while Ctrl is held and the clipboard has a pattern"
    );

    // Foreign text disables it again; Ctrl reveals nothing.
    dispatch::clipboard(
        &[Event::Paste("hello".to_string())],
        false,
        &mut panel,
        &shared,
        &mut bank,
    );
    let gone = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&gone);
    assert!(
        !texts.iter().any(|line| line == "PASTE V"),
        "disabled PASTE must not reveal its shortcut"
    );
    assert!(texts.iter().any(|line| line == "PASTE"));
    let colours = painted_text_colours(&gone);
    let (_, colour) = colours
        .iter()
        .find(|(line, _)| line == "PASTE")
        .expect("PASTE label");
    assert_eq!(*colour, palette.silkscreen_dim);

    // Releasing Ctrl after a fresh copy returns the ordinary caption with no V.
    dispatch::clipboard(&[Event::Copy], false, &mut panel, &shared, &mut bank);
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers::default())],
    );
    let normal = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&normal);
    assert!(texts.iter().any(|line| line == "PASTE"));
    assert!(!texts.iter().any(|line| line == "PASTE V"));
}

#[test]
fn holding_ctrl_reveals_each_timeline_views_shortcut_letter() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        timeline: true,
        record: acid_app::record::Controls {
            undo_available: true,
            ..Default::default()
        },
        ..PanelState::default()
    };
    let l = layout::layout(design_screen());
    let s = layout::scale(design_screen());
    let palette = theme::palette(Scheme::Black);
    let a = layout::timeline_area(&l);
    let cases = [
        (acid_app::ui::timeline::source_cell(a, s), "PATTERN", 'P'),
        (acid_app::ui::timeline::loop_cell(a, s), "LOOP", 'L'),
        (acid_app::ui::timeline::clip_cell(a, s), "CLIP", 'I'),
        (acid_app::ui::timeline::song_cell(a, s), "SONG", 'O'),
        (acid_app::ui::timeline::mode_cell(a, s), "OVERDUB", 'R'),
        (acid_app::ui::timeline::undo_rec_cell(a, s), "UNDO REC", 'U'),
        (acid_app::ui::timeline::edit_cell(a, s), "EDIT", 'E'),
        (acid_app::ui::timeline::follow_cell(a, s), "FOLLOW", 'F'),
        (acid_app::ui::timeline::snap_cell(a, s), "SNAP", 'N'),
        (acid_app::ui::timeline::touch_cell(a, s), "TOUCH", 'H'),
        (acid_app::ui::timeline::lane_cell(a, s), "LANE", 'A'),
        (acid_app::ui::timeline::env_cell(a, s), "ENV J", 'J'),
        (acid_app::ui::timeline::undo_edit_cell(a, s), "UNDO Z", 'Z'),
        (acid_app::ui::timeline::split_cell(a, s), "SPLIT", 'T'),
        (acid_app::ui::timeline::duplicate_cell(a, s), "DUP", 'D'),
        (
            acid_app::ui::timeline::make_unique_cell(a, s),
            "MAKE UNIQUE",
            'M',
        ),
        (acid_app::ui::timeline::capture_cell(a, s), "CAPTURE K", 'K'),
        (acid_app::ui::timeline::place_cell(a, s), "PLACE G", 'G'),
        (acid_app::ui::timeline::delete_cell(a, s), "DELETE B", 'B'),
    ];

    let normal = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&normal);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label} should not wear its Ctrl shortcut letter without Ctrl"
        );
    }

    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers {
            ctrl: true,
            ..Modifiers::default()
        })],
    );
    let ctrled = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&ctrled);
    for (rect, label, letter) in cases {
        assert!(
            has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label}'s {letter} is not highlighted while Ctrl is held in the timeline view"
        );
    }

    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::ModifiersChanged(Modifiers::default())],
    );
    let after = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let painted = lines(&after);
    for (rect, label, letter) in cases {
        assert!(
            !has_underline(
                &ctx,
                &painted,
                rect,
                label,
                letter,
                &transport::key_font(rect),
                palette.led_accent,
            ),
            "{label} kept its underline after Ctrl was released"
        );
    }
}
