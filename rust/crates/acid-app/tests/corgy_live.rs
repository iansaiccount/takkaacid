//! The CORGY face, driven through `draw_panel`: the seven dials, six pickers, four box keys, the shared `ADSR` box,
//! the `OSC` and `MOD` boxes, the patch heading and shared card, and the picker's eleventh kind.

use acid_app::amp_env::AmpEnvControl;
use acid_app::corgy_banks::{self, CorgyVoice};
use acid_app::corgy_knobs::{CorgyKey, CorgyKnob, CorgyPicker, Group};
use acid_app::corgy_patches;
use acid_app::device::{DeviceKind, Request};
use acid_app::state::SharedState;
use acid_app::ui::device_box;
use acid_app::ui::device_card;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::patch_card::{bank_rect, import_rect};
use acid_app::ui::sampler_panel::{card_rect, card_rows};
use acid_app::ui::{PanelState, corgy_panel, knob, stepper};
use acid_core::adsr::AmpEnvSettings;
use acid_core::corgy::{Multisound, Octave, OscMode, Oscillator};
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
    device_box::layout(&layout(design_screen()), DeviceKind::Corgy)
        .patch
        .center()
}

fn card_area() -> (Rect, f32) {
    let s = scale(design_screen());
    (card_rect(layout(design_screen()).panel, s), s)
}

/// Drag a dial from where it currently sits to `target` (a 0..=1 position), in the knob's own travel pixels.
fn set_dial(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    knob_of: CorgyKnob,
    target: f32,
) {
    let l = layout(design_screen());
    let at = corgy_panel::dial_cell(&l, knob_of).center();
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
fn the_picker_offers_eleven_kinds_including_corgy() {
    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(DeviceKind::ALL.last(), Some(&DeviceKind::Corgy));
    let (mut panel, shared) = face(DeviceKind::Acid);
    panel.device_picker.open = true;
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    assert!(
        texts.iter().any(|text| text == "CORGY"),
        "the picker paints the CORGY row: {texts:?}"
    );
    let s = scale(design_screen());
    let area = device_card::picker_rect(layout(design_screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    let index = DeviceKind::ALL
        .iter()
        .position(|kind| *kind == DeviceKind::Corgy)
        .expect("CORGY is in DeviceKind::ALL");
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.kinds[index].center());
    assert_eq!(panel.device_request, Some(Request::Add(DeviceKind::Corgy)));
}

#[test]
fn the_corgy_face_paints_its_captions_and_patch_heading() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&output);
    for caption in [
        "CUTOFF",
        "VDF EG",
        "KEY TRACK",
        "VEL SENS",
        "P MG INT",
        "V MG INT",
        "MODE",
        "ADSR",
        "OSC",
        "MOD",
        "OSC 1",
        "OSC 2",
        "INTERVAL",
        "MONO",
        "HOLD",
        "OCT 1",
        "OCT 2",
        "DETUNE",
        "P SYNC",
        "V SYNC",
    ] {
        assert!(
            texts.iter().any(|text| text == caption),
            "missing caption {caption}: {texts:?}"
        );
    }
    assert!(texts.iter().any(|text| text == "CORGY INIT"));
    for absent in ["CUT OFF", "RESONANCE", "ALGO", "LFO1", "LFO2"] {
        assert!(
            !texts.iter().any(|text| text == absent),
            "the CORGY face must not wear {absent}: {texts:?}"
        );
    }
    let l = layout(design_screen());
    let patch = device_box::layout(&l, DeviceKind::Corgy).patch;
    assert!(
        painted_text_rects(&output)
            .iter()
            .any(|(rect, text)| text == "CORGY INIT" && patch.contains_rect(*rect)),
        "the patch heading paints CORGY INIT inside the patch cell"
    );
    assert!(texts.iter().all(|text| text.is_ascii()), "face is ASCII");
}

#[test]
fn the_seven_dials_write_their_fields_and_read_back() {
    for knob_of in CorgyKnob::ALL {
        let (mut panel, shared) = face(DeviceKind::Corgy);
        let ctx = Context::default();
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let before: Vec<f32> = CorgyKnob::ALL
            .iter()
            .map(|other| other.read(&shared))
            .collect();
        let target = if before[knob_of.index()] < 0.5 {
            1.0
        } else {
            0.0
        };
        set_dial(&ctx, &mut panel, &shared, knob_of, target);
        assert!(
            (knob_of.read(&shared) - before[knob_of.index()]).abs() > 1e-4,
            "{knob_of:?} stuck at {}",
            before[knob_of.index()]
        );
        let field = |patch: &acid_core::corgy::CorgyPatch| match knob_of {
            CorgyKnob::Cutoff => i16::from(patch.vdf_cutoff(Oscillator::One)),
            CorgyKnob::VdfEg => i16::from(patch.vdf_eg_intensity(Oscillator::One)),
            CorgyKnob::KeyTrack => i16::from(patch.vdf_cutoff_kbd_track(Oscillator::One)),
            CorgyKnob::VelSens => i16::from(patch.vda_velocity_sens(Oscillator::One)),
            CorgyKnob::PitchMg => i16::from(patch.pitch_mg_intensity()),
            CorgyKnob::VdfMg => i16::from(patch.vdf_mg_intensity()),
            CorgyKnob::Detune => i16::from(patch.osc2_detune()),
        };
        let read_field = |shared: &SharedState| field(&shared.corgy_patch().expect("patch"));
        let expected_range = match knob_of {
            CorgyKnob::KeyTrack | CorgyKnob::VelSens => (-99i16, 99i16),
            CorgyKnob::Detune => (-50, 50),
            CorgyKnob::Cutoff | CorgyKnob::VdfEg | CorgyKnob::PitchMg | CorgyKnob::VdfMg => (0, 99),
        };
        let expected = if target == 1.0 {
            expected_range.1
        } else {
            expected_range.0
        };
        assert_eq!(
            read_field(&shared),
            expected,
            "{knob_of:?} drag writes its own field"
        );
        for (index, other) in CorgyKnob::ALL.iter().enumerate() {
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
fn the_mode_selector_steps_between_single_and_double() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let keys = stepper::layout_in(
        corgy_panel::mode_cell(&l),
        l.knobs.area.height(),
        scale(design_screen()),
    );
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Single.index()
    );
    click_design(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Double.index()
    );
    click_design(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Single.index()
    );
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Double.index()
    );
    click_design(&ctx, &mut panel, &shared, keys.display.center());
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Single.index(),
        "the focused MODE well takes the up arrow"
    );
    tap_key_design(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(
        shared.corgy_patch().expect("patch").osc_mode().index(),
        OscMode::Double.index(),
        "the focused MODE well takes the down arrow"
    );
    assert_eq!(
        acid_app::ui::selector_ids(DeviceKind::Corgy),
        &[corgy_panel::MODE_SELECTOR_ID]
    );
}

#[test]
fn the_osc1_and_osc2_pickers_step_and_wrap_the_multisounds() {
    for (picker, getter) in [
        (
            CorgyPicker::Osc1,
            (|patch: &acid_core::corgy::CorgyPatch| patch.osc1_multisound())
                as fn(&acid_core::corgy::CorgyPatch) -> u8,
        ),
        (
            CorgyPicker::Osc2,
            (|patch: &acid_core::corgy::CorgyPatch| patch.osc2_multisound())
                as fn(&acid_core::corgy::CorgyPatch) -> u8,
        ),
    ] {
        let (mut panel, shared) = face(DeviceKind::Corgy);
        let ctx = Context::default();
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let l = layout(design_screen());
        let keys = corgy_panel::box_picker_layout(&l, picker, scale(design_screen()));
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")),
            Multisound::APiano.m1_slot()
        );
        click_design(&ctx, &mut panel, &shared, keys.down.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")),
            Multisound::ALL[Multisound::ALL.len() - 1].m1_slot(),
            "{picker:?} down wraps from APIANO to SHAKER"
        );
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")),
            Multisound::APiano.m1_slot()
        );
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")),
            Multisound::EPiano1.m1_slot(),
            "{picker:?} up steps to E PIANO 1's M1 slot"
        );
        assert!(panel.dirty);
    }
}

#[test]
fn the_interval_picker_steps_minus_twelve_to_plus_twelve_and_wraps() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let keys = corgy_panel::box_picker_layout(&l, CorgyPicker::Interval, scale(design_screen()));
    let interval = |shared: &SharedState| shared.corgy_patch().expect("patch").osc2_interval();
    assert_eq!(interval(&shared), 0);
    click_design(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(interval(&shared), 1);
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(interval(&shared), 0);
    for _ in 0..12 {
        click_design(&ctx, &mut panel, &shared, keys.down.center());
    }
    assert_eq!(interval(&shared), -12);
    click_design(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(interval(&shared), 12, "INTERVAL down wraps at -12");
    click_design(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(interval(&shared), -12, "INTERVAL up wraps at +12");
}

#[test]
fn the_octave_pickers_step_16_8_and_4_foot() {
    for (picker, getter) in [
        (
            CorgyPicker::Oct1,
            (|patch: &acid_core::corgy::CorgyPatch| patch.osc1_octave())
                as fn(&acid_core::corgy::CorgyPatch) -> Octave,
        ),
        (
            CorgyPicker::Oct2,
            (|patch: &acid_core::corgy::CorgyPatch| patch.osc2_octave())
                as fn(&acid_core::corgy::CorgyPatch) -> Octave,
        ),
    ] {
        let (mut panel, shared) = face(DeviceKind::Corgy);
        let ctx = Context::default();
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let l = layout(design_screen());
        let keys = corgy_panel::box_picker_layout(&l, picker, scale(design_screen()));
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")).index(),
            Octave::Normal8.index()
        );
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")).index(),
            Octave::Up4.index()
        );
        click_design(&ctx, &mut panel, &shared, keys.up.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")).index(),
            Octave::Down16.index()
        );
        click_design(&ctx, &mut panel, &shared, keys.down.center());
        assert_eq!(
            getter(&shared.corgy_patch().expect("patch")).index(),
            Octave::Up4.index()
        );
    }
}

#[test]
fn the_detune_dial_quantises_minus_50_to_plus_50_cents() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    set_dial(&ctx, &mut panel, &shared, CorgyKnob::Detune, 0.0);
    assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), -50);
    set_dial(&ctx, &mut panel, &shared, CorgyKnob::Detune, 1.0);
    assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), 50);
    set_dial(&ctx, &mut panel, &shared, CorgyKnob::Detune, 0.5);
    assert_eq!(shared.corgy_patch().expect("patch").osc2_detune(), 0);
    assert_eq!(CorgyKnob::Detune.value_text(1.0), "+50 ct");
}

#[test]
fn the_key_row_toggles_mono_hold_and_both_mg_key_syncs() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let read = |shared: &SharedState| {
        let patch = shared.corgy_patch().expect("patch");
        [
            patch.assign_mono(),
            patch.assign_hold(),
            patch.pitch_mg_key_sync(),
            patch.vdf_mg_key_sync(),
        ]
    };
    let flag = |key: CorgyKey| match key {
        CorgyKey::Mono => 0,
        CorgyKey::Hold => 1,
        CorgyKey::PitchSync => 2,
        CorgyKey::VdfSync => 3,
    };
    for key_of in CorgyKey::ALL {
        let before = read(&shared);
        click_design(
            &ctx,
            &mut panel,
            &shared,
            corgy_panel::key_cell(&l, key_of).center(),
        );
        let after = read(&shared);
        let index = flag(key_of);
        assert_ne!(after[index], before[index], "{key_of:?} did not toggle");
        for (slot, value) in after.iter().enumerate() {
            if slot != index {
                assert_eq!(*value, before[slot], "{key_of:?} moved another key's bit");
            }
        }
        assert!(CorgyKey::read(key_of, &shared));
    }
}

#[test]
fn the_shared_adsr_box_seeds_from_a_loaded_voice_and_a_reload_restores_the_seed() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    assert_eq!(
        shared.amp_env(),
        corgy_patches::takka_first().amp_env(),
        "a fresh CORGY box equals CORGY INIT's seed"
    );
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_box_shows(&panel, corgy_patches::takka_first().amp_env());

    let voice = CorgyVoice::takka("HOUSE ORG");
    let (identity, patch) = corgy_banks::resolve(Some(&voice), &[]);
    let seed = patch.amp_env();
    let loaded_packed = patch.to_packed();
    shared.set_corgy_patch(patch, identity);
    assert_eq!(shared.amp_env(), seed, "picking a voice seeds the box");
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
        shared.corgy_patch().expect("patch").to_packed(),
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

    let next = CorgyVoice::takka("PIANO STAB");
    let (identity, patch) = corgy_banks::resolve(Some(&next), &[]);
    let next_seed = patch.amp_env();
    shared.set_corgy_patch(patch, identity);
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
fn the_corgy_heading_opens_the_card_with_takka_corgy_and_answers_play() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, heading_centre());
    assert!(
        panel.patch_card.open,
        "the heading opens the CORGY patch card"
    );
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rendered = painted_text(&output);
    assert!(rendered.iter().any(|text| text == "CORGY PATCH"));
    assert!(rendered.iter().any(|text| text == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|text| text == "CORGY INIT"));
    assert!(
        rendered
            .iter()
            .any(|text| text.contains("BANK: TakkaCorgy")),
        "the card names the starter bank: {rendered:?}"
    );
    assert_eq!(panel.patch_card.banks, corgy_banks::banks(&[]));

    let (area, s) = card_area();
    click_design(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(
        panel.patch_card.bank_open,
        "the bank selector opens the TakkaCorgy menu"
    );
    panel.patch_card.bank_open = false;
    panel.patch_card.bank = corgy_banks::CORGY_BANK.to_string();
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rows = card_rows(area, s);
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.patch_card.open);
    let voice = match panel.device_request.clone() {
        Some(Request::SetCorgyPatch(voice)) => voice,
        other => panic!("a card row asks to play its voice: {other:?}"),
    };
    assert_eq!(voice.bank, corgy_banks::CORGY_BANK);
    assert_eq!(voice.name, corgy_patches::takka_names()[1]);

    // `main`'s half of the answer: resolve the voice and publish its patch.
    let (identity, patch) = corgy_banks::resolve(Some(&voice), &[]);
    shared.set_corgy_patch(patch, identity);
    assert_eq!(
        shared.corgy_patch().expect("patch").name,
        corgy_patches::takka_names()[1]
    );

    // IMPORT SYSEX asks main for the import seam.
    panel.device_request = None;
    panel.patch_card.open = true;
    panel.patch_card.bank = corgy_banks::CORGY_BANK.to_string();
    panel.patch_card.bank_open = false;
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, import_rect(area, s).center());
    assert_eq!(panel.device_request, Some(Request::ImportCorgySysex));
}

#[test]
fn no_learn_target_label_or_template_row_mentions_corgy_controls() {
    use acid_app::midi::templates::{TemplateTarget, templates};

    for template in templates() {
        for binding in template.bindings {
            assert!(
                !binding.control.to_ascii_uppercase().contains("CORGY"),
                "{} binds a CORGY control: {}",
                template.name,
                binding.control
            );
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            let label = target.label();
            assert!(
                !label.to_ascii_uppercase().contains("CORGY"),
                "{} binds a CORGY target label: {label}",
                template.name
            );
        }
    }
}

#[test]
fn the_corgy_face_controls_are_inert_while_learning() {
    use acid_app::ui::learn::Step;

    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    panel.learn = Step::Choosing;
    panel.dirty = false;
    let l = layout(design_screen());
    let before = shared.corgy_patch().expect("patch").to_packed();

    for knob_of in CorgyKnob::ALL {
        let target = if knob_of.read(&shared) < 0.5 {
            1.0
        } else {
            0.0
        };
        set_dial(&ctx, &mut panel, &shared, knob_of, target);
    }
    for picker in CorgyPicker::ALL {
        match picker.group() {
            Group::Tone => {
                let layout = stepper::layout_in(
                    corgy_panel::mode_cell(&l),
                    l.knobs.area.height(),
                    scale(design_screen()),
                );
                click_design(&ctx, &mut panel, &shared, layout.up.center());
                click_design(&ctx, &mut panel, &shared, layout.down.center());
                click_design(&ctx, &mut panel, &shared, layout.display.center());
            }
            Group::Osc | Group::Mod => {
                let layout = corgy_panel::box_picker_layout(&l, picker, scale(design_screen()));
                click_design(&ctx, &mut panel, &shared, layout.up.center());
                click_design(&ctx, &mut panel, &shared, layout.down.center());
                click_design(&ctx, &mut panel, &shared, layout.display.center());
            }
        }
    }
    for key_of in CorgyKey::ALL {
        click_design(
            &ctx,
            &mut panel,
            &shared,
            corgy_panel::key_cell(&l, key_of).center(),
        );
    }

    assert_eq!(
        panel.learn,
        Step::Choosing,
        "a CORGY click picks no learn target"
    );
    assert_eq!(
        shared.corgy_patch().expect("patch").to_packed(),
        before,
        "no CORGY control changes the patch during LEARN"
    );
    assert!(
        !panel.dirty,
        "CORGY controls do not mark the session dirty during LEARN"
    );
}

#[test]
fn the_corgy_dials_hover_with_their_own_titles_and_values() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    for (knob_of, title) in [
        (CorgyKnob::Cutoff, "CORGY CUTOFF"),
        (CorgyKnob::VdfEg, "CORGY VDF EG"),
        (CorgyKnob::KeyTrack, "CORGY KEY TRACK"),
        (CorgyKnob::VelSens, "CORGY VEL SENS"),
        (CorgyKnob::PitchMg, "CORGY P MG INT"),
        (CorgyKnob::VdfMg, "CORGY V MG INT"),
        (CorgyKnob::Detune, "CORGY DETUNE"),
    ] {
        let at = corgy_panel::dial_cell(&l, knob_of).center();
        let words = hover(&ctx, &mut panel, &shared, design_screen(), at).join("\n");
        assert!(
            words.contains(title),
            "{knob_of:?} hover missing {title}: {words}"
        );
        assert!(
            words.contains("Value:"),
            "{knob_of:?} hover missing value: {words}"
        );
        assert!(words.is_ascii(), "{knob_of:?} hover is not ASCII: {words}");
    }
}

#[test]
fn the_card_falls_back_to_takka_corgy_when_another_synths_banks_are_left_behind() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    panel.patch_card.open = true;
    panel.patch_card.banks = acid_app::ceazy_banks::banks(&[]);
    let ctx = Context::default();
    let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.patch_card.banks, corgy_banks::banks(&[]));
    assert_eq!(panel.patch_card.bank, corgy_banks::CORGY_BANK);
}

#[test]
fn an_imported_corgy_bank_appears_in_the_card_and_plays_its_voice() {
    let (mut panel, shared) = face(DeviceKind::Corgy);
    let packed = corgy_patches::takka_voice("HOUSE ORG").unwrap().to_packed();
    let imported = acid_app::persist::SavedCorgyBank {
        name: "MY M1".to_string(),
        voices: vec![packed],
    };
    panel.patch_card.banks = corgy_banks::banks(std::slice::from_ref(&imported));
    let ctx = Context::default();
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    click_design(&ctx, &mut panel, &shared, heading_centre());
    assert!(panel.patch_card.open);

    panel.patch_card.bank = "user:MY M1".to_string();
    panel.patch_card.bank_open = false;
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let rendered = painted_text(&output);
    assert!(
        rendered.iter().any(|text| text.contains("BANK: MY M1")),
        "the card shows the imported bank: {rendered:?}"
    );
    assert!(
        rendered.iter().any(|text| text == "HOUSE ORG"),
        "the imported bank lists its program-named voice: {rendered:?}"
    );

    let (area, s) = card_area();
    let rows = card_rows(area, s);
    panel.device_request = None;
    click_design(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(!panel.patch_card.open);
    let voice = match panel.device_request.clone() {
        Some(Request::SetCorgyPatch(voice)) => voice,
        other => panic!("an imported row asks to play its voice: {other:?}"),
    };
    assert_eq!(voice.bank, "user:MY M1");
    assert_eq!(voice.name, "HOUSE ORG");

    let (identity, patch) = corgy_banks::resolve(Some(&voice), std::slice::from_ref(&imported));
    assert_eq!(identity, voice);
    assert_eq!(patch.name, "HOUSE ORG");
    assert_eq!(patch.to_packed(), packed);
    shared.set_corgy_patch(patch, identity);
    assert_eq!(shared.corgy_patch().expect("patch").name, "HOUSE ORG");
}
