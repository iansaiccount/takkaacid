//! The CEAZY face, driven through `draw_panel`: the four dials, the nine pickers, the `WAVE` and `DETUNE` boxes, the
//! shared `ADSR` box, the patch heading and shared card, and the picker's tenth kind.

use acid_app::amp_env::AmpEnvControl;
use acid_app::ceazy_banks::{self, CeazyVoice};
use acid_app::ceazy_knobs::{CeazyKey, CeazyKnob, CeazyPicker, Group};
use acid_app::ceazy_patches;
use acid_app::device::{DeviceKind, Request};
use acid_app::persist::SavedCeazyBank;
use acid_app::state::SharedState;
use acid_app::ui::device_box;
use acid_app::ui::device_card;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::patch_card::{bank_rect, import_rect};
use acid_app::ui::sampler_panel::{card_rect, card_rows};
use acid_app::ui::{PanelState, boxed, ceazy_panel, knob, stepper};
use acid_core::adsr::AmpEnvSettings;
use acid_core::ceazy::{LineSelect, Modulation, VibratoWave, Waveform};
use eframe::egui::{Context, Event, Key, Modifiers, Pos2, Rect, vec2};

mod common;
use common::*;

fn click_design(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(
        ctx,
        design_screen(),
        panel,
        shared,
        at,
        Modifiers::default(),
    );
}

fn wheel_design(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    wheel_in(ctx, design_screen(), panel, shared, at, dy);
}

fn tap_key_design(ctx: &Context, panel: &mut PanelState, shared: &SharedState, key: Key) {
    run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![key_press(key, Modifiers::default())],
    );
    run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![key_release(key, Modifiers::default())],
    );
}

fn heading_centre() -> Pos2 {
    device_box::layout(&layout(design_screen()), DeviceKind::Ceazy)
        .patch
        .center()
}

fn card_area() -> (Rect, f32) {
    let s = scale(design_screen());
    (card_rect(layout(design_screen()).panel, s), s)
}

fn dial_cell(l: &acid_app::ui::layout::PanelLayout, knob_of: CeazyKnob) -> Rect {
    let rows = knob_rows(l.knobs.area);
    let group = knob_of.group();
    let slot = match group {
        Group::Tone => CeazyKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Tone))
            .position(|knob| *knob == knob_of)
            .expect("every tone dial is in its group"),
        Group::Wave => unreachable!("no CEAZY dial is in the WAVE box"),
        Group::Detune => {
            let pickers = CeazyPicker::ALL
                .iter()
                .filter(|picker| matches!(picker.group(), Group::Detune))
                .count();
            let dials = CeazyKnob::ALL
                .iter()
                .filter(|knob| matches!(knob.group(), Group::Detune))
                .position(|knob| *knob == knob_of)
                .expect("every detune dial is in its group");
            pickers + dials
        }
    };
    match group {
        Group::Tone => rows.tone.cells[slot],
        Group::Wave => unreachable!("no CEAZY dial is in the WAVE box"),
        Group::Detune => boxed::rects(rows.lfo[1].area).knobs[slot],
    }
}

fn picker_cell(l: &acid_app::ui::layout::PanelLayout, picker: CeazyPicker) -> Rect {
    let rows = knob_rows(l.knobs.area);
    match picker.group() {
        Group::Tone => {
            let dials = CeazyKnob::ALL
                .iter()
                .filter(|knob| matches!(knob.group(), Group::Tone))
                .count();
            rows.tone.cells[dials + picker.slot()]
        }
        Group::Wave => boxed::rects(rows.lfo[0].area).knobs[picker.slot()],
        Group::Detune => boxed::rects(rows.lfo[1].area).knobs[picker.slot()],
    }
}

fn key_cell(l: &acid_app::ui::layout::PanelLayout, key_of: CeazyKey) -> Rect {
    let rows = knob_rows(l.knobs.area);
    let group = key_of.group();
    let slot = CeazyKey::ALL
        .iter()
        .filter(|key| key.group() == group)
        .position(|key| *key == key_of)
        .expect("every key is in its group");
    let rects = match group {
        Group::Wave => boxed::rects(rows.lfo[0].area),
        Group::Detune => boxed::rects(rows.lfo[1].area),
        Group::Tone => unreachable!("no CEAZY key is in the tone row"),
    };
    rects.keys[slot]
}

/// Drag a dial from where it currently sits to `target` (a 0..=1 position), in the knob's own travel pixels.
fn set_dial(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    knob_of: CeazyKnob,
    target: f32,
) {
    let l = layout(design_screen());
    let at = dial_cell(&l, knob_of).center();
    let start = knob_of.read(shared);
    let dy = (start - target) * knob::knob_travel_pixels();
    let end = at + vec2(0.0, dy);
    run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![press(at, Modifiers::default())],
    );
    run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![Event::PointerMoved(end)],
    );
    run_in(ctx, design_screen(), panel, shared, vec![release(end)]);
}

fn env_field(settings: AmpEnvSettings, control: AmpEnvControl) -> f32 {
    match control {
        AmpEnvControl::Attack => settings.attack,
        AmpEnvControl::Decay => settings.decay,
        AmpEnvControl::Sustain => settings.sustain,
        AmpEnvControl::Release => settings.release,
    }
}

fn assert_box_shows(panel: &PanelState, settings: AmpEnvSettings) {
    for control in AmpEnvControl::ALL {
        let shown = panel.amp_env[control.index()];
        let expected = env_field(settings, control);
        assert!(
            (shown - expected).abs() < 1e-5,
            "{control:?} shows {shown}, patch seeds {expected}"
        );
    }
}

#[test]
fn the_picker_offers_eleven_kinds_including_ceazy_and_corgy() {
    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(DeviceKind::ALL.last(), Some(&DeviceKind::Corgy));
    let (mut panel, shared) = face(DeviceKind::Acid);
    panel.device_picker.open = true;
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    assert!(
        texts.iter().any(|text| text == "CEAZY"),
        "the picker paints the CEAZY row: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "CORGY"),
        "the picker paints the CORGY row: {texts:?}"
    );
    let s = scale(design_screen());
    let area = device_card::picker_rect(layout(design_screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    let index = DeviceKind::ALL
        .iter()
        .position(|kind| *kind == DeviceKind::Ceazy)
        .expect("CEAZY is in DeviceKind::ALL");
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.kinds[index].center());
    assert_eq!(panel.device_request, Some(Request::Add(DeviceKind::Ceazy)));
}

#[test]
fn the_ceazy_face_paints_its_captions_and_patch_heading() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    for caption in [
        "VIB RATE",
        "VIB DEPTH",
        "VIB DELAY",
        "VIB WAVE",
        "DCA KEY",
        "DCW KEY",
        "LINE",
        "ADSR",
        "WAVE",
        "WAVE 1",
        "WAVE 2",
        "OCTAVE",
        "RING",
        "NOISE",
        "DETUNE",
        "OCT",
        "NOTE",
        "FINE",
        "DOWN",
        "UP",
    ] {
        assert!(
            texts.iter().any(|text| text == caption),
            "missing caption {caption}: {texts:?}"
        );
    }
    assert!(texts.iter().any(|text| text == "CEAZY INIT"));
    for absent in ["CUT OFF", "RESONANCE", "ALGO", "LFO1", "LFO2"] {
        assert!(
            !texts.iter().any(|text| text == absent),
            "the CEAZY face must not wear {absent}: {texts:?}"
        );
    }
    let l = layout(design_screen());
    let patch = device_box::layout(&l, DeviceKind::Ceazy).patch;
    assert!(
        painted_text_rects(&output)
            .iter()
            .any(|(rect, text)| text == "CEAZY INIT" && patch.contains_rect(*rect)),
        "the patch heading paints CEAZY INIT inside the patch cell"
    );
}

#[test]
fn the_four_dials_write_their_fields_and_read_back() {
    for knob_of in CeazyKnob::ALL {
        let (mut panel, shared) = face(DeviceKind::Ceazy);
        let ctx = Context::default();
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let before: Vec<f32> = CeazyKnob::ALL
            .iter()
            .map(|other| other.read(&shared))
            .collect();
        let l = layout(design_screen());
        wheel_design(
            &ctx,
            &mut panel,
            &shared,
            dial_cell(&l, knob_of).center(),
            500.0,
        );
        assert!(
            (knob_of.read(&shared) - before[knob_of.index()]).abs() > 1e-4,
            "{knob_of:?} stuck at {}",
            before[knob_of.index()]
        );
        for (index, other) in CeazyKnob::ALL.iter().enumerate() {
            if *other != knob_of {
                assert!(
                    (other.read(&shared) - before[index]).abs() < 1e-6,
                    "{knob_of:?} moved {other:?} as well"
                );
            }
        }
        assert!(panel.dirty, "{knob_of:?} marks the session dirty");
    }
}

#[test]
fn the_key_follow_pickers_edit_line_two_in_mode_two_and_line_one_in_paired_modes() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    shared.edit_ceazy(|patch| patch.set_line_select(LineSelect::Two));
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let dca = stepper::layout_in(
        ceazy_panel::dca_key_cell(&l),
        l.knobs.area.height(),
        scale(design_screen()),
    );
    let dcw = stepper::layout_in(
        ceazy_panel::dcw_key_cell(&l),
        l.knobs.area.height(),
        scale(design_screen()),
    );
    click_design(&ctx, &mut panel, &shared, dca.up.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").line2_dca_key_follow(),
        1
    );
    assert_eq!(
        shared.ceazy_patch().expect("patch").line1_dca_key_follow(),
        0
    );
    click_design(&ctx, &mut panel, &shared, dca.down.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").line2_dca_key_follow(),
        0
    );
    click_design(&ctx, &mut panel, &shared, dca.down.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").line2_dca_key_follow(),
        9,
        "DCA KEY down at 0 wraps to 9"
    );
    click_design(&ctx, &mut panel, &shared, dcw.up.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").line2_dcw_key_follow(),
        1
    );
    assert_eq!(
        shared.ceazy_patch().expect("patch").line1_dcw_key_follow(),
        0
    );
    assert_eq!(
        shared.ceazy_patch().expect("patch").line_select().index(),
        LineSelect::Two.index()
    );

    // Paired modes edit line 1 and leave line 2's key follow alone.
    shared.edit_ceazy(|patch| {
        patch.set_line_select(LineSelect::OnePlusTwo);
        patch.set_line1_dca_key_follow(0);
        patch.set_line1_dcw_key_follow(0);
        patch.set_line2_dca_key_follow(4);
        patch.set_line2_dcw_key_follow(5);
    });
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, dca.up.center());
    click_design(&ctx, &mut panel, &shared, dcw.up.center());
    click_design(&ctx, &mut panel, &shared, dcw.display.center());
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowUp);
    let patch = shared.ceazy_patch().expect("patch");
    assert_eq!(patch.line1_dca_key_follow(), 1);
    assert_eq!(patch.line1_dcw_key_follow(), 2);
    assert_eq!(patch.line2_dca_key_follow(), 4);
    assert_eq!(patch.line2_dcw_key_follow(), 5);
    assert_eq!(patch.line_select().index(), LineSelect::OnePlusTwo.index());
}

#[test]
fn the_line_selector_steps_and_wraps_through_the_four_modes() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let cell = ceazy_panel::line_cell(&l);
    let keys = stepper::layout_in(cell, l.knobs.area.height(), scale(design_screen()));
    assert_eq!(
        shared.ceazy_patch().expect("patch").line_select().index(),
        LineSelect::One.index()
    );
    for next in [
        LineSelect::Two,
        LineSelect::OnePlusOne,
        LineSelect::OnePlusTwo,
        LineSelect::One,
    ] {
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            shared.ceazy_patch().expect("patch").line_select().index(),
            next.index(),
            "LINE up steps to {}",
            next.name()
        );
    }
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").line_select().index(),
        LineSelect::OnePlusTwo.index(),
        "LINE down wraps back to 1+2'"
    );
    // The selector takes the arrow keys once its well is selected.
    click_design(&ctx, &mut panel, &shared, keys.display.center());
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.ceazy_patch().expect("patch").line_select().index(),
        LineSelect::One.index(),
        "up at 1+2' wraps to 1"
    );
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.ceazy_patch().expect("patch").line_select().index(),
        LineSelect::OnePlusTwo.index(),
        "down at 1 wraps to 1+2'"
    );
    assert_eq!(
        acid_app::ui::selector_ids(DeviceKind::Ceazy),
        &[
            ceazy_panel::VIB_WAVE_SELECTOR_ID,
            ceazy_panel::DCA_KEY_SELECTOR_ID,
            ceazy_panel::DCW_KEY_SELECTOR_ID,
            ceazy_panel::LINE_SELECTOR_ID
        ]
    );
}

#[test]
fn the_vibrato_wave_selector_steps_and_wraps_through_the_four_shapes() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let cell = ceazy_panel::vib_wave_cell(&l);
    let keys = stepper::layout_in(cell, l.knobs.area.height(), scale(design_screen()));
    assert_eq!(
        shared.ceazy_patch().expect("patch").vibrato_wave().index(),
        VibratoWave::Triangle.index()
    );
    for next in [
        VibratoWave::SawUp,
        VibratoWave::SawDown,
        VibratoWave::Square,
        VibratoWave::Triangle,
    ] {
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            shared.ceazy_patch().expect("patch").vibrato_wave().index(),
            next.index(),
            "VIB WAVE up steps to {}",
            next.name()
        );
    }
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").vibrato_wave().index(),
        VibratoWave::Square.index(),
        "VIB WAVE down wraps back to SQUARE"
    );
    // The selector takes the arrow keys once its well is selected.
    click_design(&ctx, &mut panel, &shared, keys.display.center());
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.ceazy_patch().expect("patch").vibrato_wave().index(),
        VibratoWave::Triangle.index(),
        "up at SQUARE wraps to TRIANGLE"
    );
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.ceazy_patch().expect("patch").vibrato_wave().index(),
        VibratoWave::Square.index(),
        "down at TRIANGLE wraps to SQUARE"
    );
}

#[test]
fn the_ring_and_noise_keys_store_modulation_without_switching_line() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let ring = key_cell(&l, CeazyKey::Ring).center();
    let noise = key_cell(&l, CeazyKey::Noise).center();
    let modulation = |shared: &SharedState| {
        shared
            .ceazy_patch()
            .expect("patch")
            .line1_modulation()
            .index()
    };
    let line = |shared: &SharedState| shared.ceazy_patch().expect("patch").line_select().index();

    click_design(&ctx, &mut panel, &shared, ring);
    assert_eq!(modulation(&shared), Modulation::Ring.index());
    assert_eq!(line(&shared), LineSelect::One.index());
    click_design(&ctx, &mut panel, &shared, noise);
    assert_eq!(modulation(&shared), Modulation::Noise.index());
    assert_eq!(line(&shared), LineSelect::One.index());
    click_design(&ctx, &mut panel, &shared, noise);
    assert_eq!(modulation(&shared), Modulation::Off.index());
    click_design(&ctx, &mut panel, &shared, ring);
    click_design(&ctx, &mut panel, &shared, ring);
    assert_eq!(modulation(&shared), Modulation::Off.index());

    // Stored in a single-line mode without switching LINE.
    shared.edit_ceazy(|patch| patch.set_line_select(LineSelect::Two));
    click_design(&ctx, &mut panel, &shared, noise);
    assert_eq!(modulation(&shared), Modulation::Noise.index());
    assert_eq!(line(&shared), LineSelect::Two.index());
    assert!(CeazyKey::Noise.read(&shared));
    assert!(!CeazyKey::Ring.read(&shared));
}

#[test]
fn the_down_and_up_keys_set_one_detune_direction() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let down = key_cell(&l, CeazyKey::DetuneDown).center();
    let up = key_cell(&l, CeazyKey::DetuneUp).center();
    assert!(CeazyKey::DetuneUp.read(&shared));
    assert!(!CeazyKey::DetuneDown.read(&shared));

    click_design(&ctx, &mut panel, &shared, down);
    assert!(shared.ceazy_patch().expect("patch").detune_down());
    assert!(CeazyKey::DetuneDown.read(&shared));
    assert!(!CeazyKey::DetuneUp.read(&shared));

    click_design(&ctx, &mut panel, &shared, up);
    assert!(!shared.ceazy_patch().expect("patch").detune_down());
    assert!(CeazyKey::DetuneUp.read(&shared));
    assert!(!CeazyKey::DetuneDown.read(&shared));
}

#[test]
fn the_wave_pickers_cycle_through_the_eight_waveforms_and_wrap() {
    for picker in [CeazyPicker::Wave1, CeazyPicker::Wave2] {
        let (mut panel, shared) = face(DeviceKind::Ceazy);
        let ctx = Context::default();
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let l = layout(design_screen());
        let keys = ceazy_panel::box_picker_layout(&l, picker, scale(design_screen()));
        let wave_of = |shared: &SharedState| -> Waveform {
            let patch = shared.ceazy_patch().expect("patch");
            match picker {
                CeazyPicker::Wave1 => patch.line1_first_wave(),
                CeazyPicker::Wave2 => patch.line2_first_wave(),
                CeazyPicker::VibWave
                | CeazyPicker::DcaKey
                | CeazyPicker::DcwKey
                | CeazyPicker::Line
                | CeazyPicker::Octave
                | CeazyPicker::DetuneOct
                | CeazyPicker::DetuneNote => unreachable!("not a box wave picker"),
            }
        };
        let start = Waveform::ALL
            .iter()
            .position(|wave| *wave == wave_of(&shared))
            .expect("current waveform is in ALL");
        for step in 1..=Waveform::ALL.len() {
            click_design(&ctx, &mut panel, &shared, keys.up.center());
            let expected = Waveform::ALL[(start + step) % Waveform::ALL.len()];
            assert_eq!(wave_of(&shared), expected, "{picker:?} up step {step}");
        }
        click_design(&ctx, &mut panel, &shared, keys.down.center());
        let wrapped = Waveform::ALL[(start + Waveform::ALL.len() - 1) % Waveform::ALL.len()];
        assert_eq!(wave_of(&shared), wrapped, "{picker:?} down wraps");
        assert!(
            panel.dirty,
            "{picker:?} marks the session dirty when it steps"
        );
    }
}

#[test]
fn the_octave_picker_steps_down_off_and_up() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let keys = ceazy_panel::box_picker_layout(&l, CeazyPicker::Octave, scale(design_screen()));
    let mut seen = vec![shared.ceazy_patch().expect("patch").octave()];
    for _ in 0..3 {
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        let octave = shared.ceazy_patch().expect("patch").octave();
        seen.push(octave);
    }
    assert!(
        seen.contains(&-1) && seen.contains(&0) && seen.contains(&1),
        "OCTAVE cycles through -1, 0 and +1: {seen:?}"
    );
    let before = *seen.last().expect("last octave");
    click_design(&ctx, &mut panel, &shared, keys.up.center());
    let expected_up = if before == 1 { -1 } else { before + 1 };
    assert_eq!(
        shared.ceazy_patch().expect("patch").octave(),
        expected_up,
        "OCTAVE up wraps from +1 to -1"
    );
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.ceazy_patch().expect("patch").octave(),
        before,
        "OCTAVE down steps back"
    );
}

#[test]
fn the_detune_oct_note_pickers_and_fine_dial_set_their_fields() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let oct = ceazy_panel::box_picker_layout(&l, CeazyPicker::DetuneOct, scale(design_screen()));
    let note = ceazy_panel::box_picker_layout(&l, CeazyPicker::DetuneNote, scale(design_screen()));
    for _ in 0..3 {
        click_design(&ctx, &mut panel, &shared, oct.up.center());
    }
    for _ in 0..11 {
        click_design(&ctx, &mut panel, &shared, note.up.center());
    }
    set_dial(&ctx, &mut panel, &shared, CeazyKnob::DetuneFine, 1.0);
    let patch = shared.ceazy_patch().expect("patch");
    assert_eq!(patch.detune_octave(), 3);
    assert_eq!(patch.detune_note(), 11);
    assert_eq!(patch.detune_fine(), 60);
    click_design(&ctx, &mut panel, &shared, oct.up.center());
    click_design(&ctx, &mut panel, &shared, note.up.center());
    set_dial(&ctx, &mut panel, &shared, CeazyKnob::DetuneFine, 0.0);
    let patch = shared.ceazy_patch().expect("patch");
    assert_eq!(patch.detune_octave(), 0, "OCT wraps");
    assert_eq!(patch.detune_note(), 0, "NOTE wraps");
    assert_eq!(patch.detune_fine(), 0);
}

#[test]
fn the_shared_adsr_box_seeds_from_a_loaded_voice_and_a_reload_restores_the_seed() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    assert_eq!(
        shared.amp_env(),
        ceazy_patches::takka_first().amp_env(),
        "a fresh CEAZY box equals CEAZY INIT's seed"
    );
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_box_shows(&panel, ceazy_patches::takka_first().amp_env());

    let voice = CeazyVoice::takka("RAVE ORGAN");
    let (identity, patch) = ceazy_banks::resolve(Some(&voice), &[]);
    let seed = patch.amp_env();
    let loaded_packed = patch.to_packed();
    shared.set_ceazy_patch(patch, identity);
    assert_eq!(shared.amp_env(), seed);
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_box_shows(&panel, seed);

    let l = layout(design_screen());
    let attack = knob_rows(l.knobs.area).env.cells[AmpEnvControl::Attack.index()];
    let before = shared.amp_env();
    let dy = if before.attack > 0.5 { -100.0 } else { 100.0 };
    wheel_design(&ctx, &mut panel, &shared, attack.center(), dy);
    let moved = shared.amp_env();
    assert!(
        (moved.attack - before.attack).abs() > 0.02,
        "the shared ADSR box moves the amp-envelope atomic"
    );
    assert_ne!(moved, seed, "moving the box leaves the voice's seed");
    assert_eq!(
        shared.ceazy_patch().expect("patch").to_packed(),
        loaded_packed,
        "moving the ADSR box is a live macro, not a rewrite of the voice's bytes"
    );
    // Park the pointer away from the dials before reloading so no hovered wheel can touch the new seed.
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![Event::PointerMoved(Pos2::new(5.0, 5.0))],
    );

    let next = CeazyVoice::takka("SUB BASS");
    let (identity, patch) = ceazy_banks::resolve(Some(&next), &[]);
    let next_seed = patch.amp_env();
    shared.set_ceazy_patch(patch, identity);
    assert_eq!(
        shared.amp_env(),
        next_seed,
        "loading another voice restores its seed"
    );
    assert_ne!(next_seed, moved);
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_box_shows(&panel, next_seed);
}

#[test]
fn the_ceazy_heading_opens_the_card_with_eleven_banks_and_answers_play() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, heading_centre());
    assert!(
        panel.patch_card.open,
        "the heading opens the CEAZY patch card"
    );
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rendered = painted_text(&output);
    assert!(rendered.iter().any(|text| text == "CEAZY PATCH"));
    assert!(rendered.iter().any(|text| text == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|text| text == "CEAZY INIT"));
    assert!(
        rendered
            .iter()
            .any(|text| text.contains("BANK: TakkaCeazy")),
        "the card names the starter bank: {rendered:?}"
    );
    assert_eq!(
        panel.patch_card.banks.len(),
        11,
        "one starter and ten bundled banks"
    );
    assert_eq!(panel.patch_card.banks, ceazy_banks::banks(&[]));

    let (area, s) = card_area();
    click_design(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(
        panel.patch_card.bank_open,
        "the bank selector opens the eleven-bank menu"
    );
    panel.patch_card.bank_open = false;
    panel.patch_card.bank = ceazy_banks::CEAZY_BANK.to_string();
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rows = card_rows(area, s);
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.patch_card.open);
    let voice = match panel.device_request.clone() {
        Some(Request::SetCeazyPatch(voice)) => voice,
        other => panic!("a card row asks to play its voice: {other:?}"),
    };
    assert_eq!(voice.bank, ceazy_banks::CEAZY_BANK);
    assert_eq!(voice.name, ceazy_patches::takka_names()[1]);

    // `main`'s half of the answer: resolve the voice and publish its patch.
    let (identity, patch) = ceazy_banks::resolve(Some(&voice), &[]);
    shared.set_ceazy_patch(patch, identity);
    assert_eq!(
        shared.ceazy_patch().expect("patch").name,
        ceazy_patches::takka_names()[1]
    );

    // IMPORT SYSEX opens the CEAZY `.syx` file dialog through main's request seam.
    panel.device_request = None;
    panel.patch_card.open = true;
    panel.patch_card.bank = ceazy_banks::CEAZY_BANK.to_string();
    panel.patch_card.bank_open = false;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, import_rect(area, s).center());
    assert_eq!(panel.device_request, Some(Request::ImportCeazySysex));
}

#[test]
fn an_imported_ceazy_bank_appears_in_the_card_and_plays_its_voice() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let packed = ceazy_patches::takka_voice("RAVE ORGAN")
        .unwrap()
        .to_packed();
    let imported = SavedCeazyBank {
        name: "MY CZ".to_string(),
        voices: vec![packed],
    };
    panel.patch_card.banks = ceazy_banks::banks(std::slice::from_ref(&imported));
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, heading_centre());
    assert!(panel.patch_card.open);

    panel.patch_card.bank = "user:MY CZ".to_string();
    panel.patch_card.bank_open = false;
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rendered = painted_text(&output);
    assert!(
        rendered.iter().any(|text| text.contains("BANK: MY CZ")),
        "the card shows the imported bank: {rendered:?}"
    );
    assert!(
        rendered.iter().any(|text| text == "VOICE 01"),
        "the imported bank lists its position-named voice: {rendered:?}"
    );

    let (area, s) = card_area();
    let rows = card_rows(area, s);
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(!panel.patch_card.open);
    let voice = match panel.device_request.clone() {
        Some(Request::SetCeazyPatch(voice)) => voice,
        other => panic!("an imported row asks to play its voice: {other:?}"),
    };
    assert_eq!(voice.bank, "user:MY CZ");
    assert_eq!(voice.name, "VOICE 01");

    // `main`'s half: resolve the imported voice from the user bank and publish it.
    let (identity, patch) = ceazy_banks::resolve(Some(&voice), std::slice::from_ref(&imported));
    assert_eq!(identity, voice);
    assert_eq!(patch.name, "VOICE 01");
    assert_eq!(patch.to_packed(), packed);
    shared.set_ceazy_patch(patch, identity);
    assert_eq!(shared.ceazy_patch().expect("patch").name, "VOICE 01");
}

#[test]
fn no_learn_target_label_or_template_row_mentions_ceazy_controls() {
    use acid_app::midi::templates::{TemplateTarget, templates};

    for template in templates() {
        for binding in template.bindings {
            assert!(
                !binding.control.to_ascii_uppercase().contains("CEAZY"),
                "{} binds a CEAZY control: {}",
                template.name,
                binding.control
            );
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            let label = target.label();
            assert!(
                !label.to_ascii_uppercase().contains("CEAZY"),
                "{} binds a CEAZY target label: {label}",
                template.name
            );
        }
    }
}

#[test]
fn an_out_of_range_detune_octave_survives_a_face_frame_until_the_picker_steps() {
    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    let voice = CeazyVoice::takka("CEAZY INIT");
    let (identity, patch) = ceazy_banks::resolve(Some(&voice), &[]);
    let mut patch = (*patch).clone();
    // Real SynthLib dumps carry detune octaves above the manual's 3.
    patch.set_detune_octave(7);
    let packed = patch.to_packed();
    shared.set_ceazy_patch(std::sync::Arc::new(patch), identity);
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(
        shared.ceazy_patch().expect("patch").to_packed(),
        packed,
        "an untouched face frame never rewrites an out-of-range detune octave"
    );
    let l = layout(design_screen());
    let oct = ceazy_panel::box_picker_layout(&l, CeazyPicker::DetuneOct, scale(design_screen()));
    click_design(&ctx, &mut panel, &shared, oct.up.center());
    assert_eq!(shared.ceazy_patch().expect("patch").detune_octave(), 0);
}

#[test]
fn the_ceazy_face_controls_are_inert_while_learning() {
    use acid_app::ui::learn::Step;

    let (mut panel, shared) = face(DeviceKind::Ceazy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    panel.learn = Step::Choosing;
    panel.dirty = false;
    let l = layout(design_screen());
    let before = shared.ceazy_patch().expect("patch").to_packed();

    for knob_of in CeazyKnob::ALL {
        let target = if knob_of.read(&shared) < 0.5 {
            1.0
        } else {
            0.0
        };
        set_dial(&ctx, &mut panel, &shared, knob_of, target);
    }
    for picker in CeazyPicker::ALL {
        match picker.group() {
            Group::Tone => {
                let layout = stepper::layout_in(
                    picker_cell(&l, picker),
                    l.knobs.area.height(),
                    scale(design_screen()),
                );
                click_design(&ctx, &mut panel, &shared, layout.up.center());
                click_design(&ctx, &mut panel, &shared, layout.down.center());
                click_design(&ctx, &mut panel, &shared, layout.display.center());
            }
            Group::Wave | Group::Detune => {
                let layout = ceazy_panel::box_picker_layout(&l, picker, scale(design_screen()));
                click_design(&ctx, &mut panel, &shared, layout.up.center());
                click_design(&ctx, &mut panel, &shared, layout.down.center());
                click_design(&ctx, &mut panel, &shared, layout.display.center());
            }
        }
    }
    for key_of in CeazyKey::ALL {
        click_design(&ctx, &mut panel, &shared, key_cell(&l, key_of).center());
    }

    assert_eq!(
        panel.learn,
        Step::Choosing,
        "a CEAZY click picks no learn target"
    );
    assert_eq!(
        shared.ceazy_patch().expect("patch").to_packed(),
        before,
        "no CEAZY control changes the patch during LEARN"
    );
    assert!(
        !panel.dirty,
        "CEAZY controls do not mark the session dirty during LEARN"
    );
}
