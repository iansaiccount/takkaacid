//! Hover help: on by default, and the controls that are teachable say so when the pointer rests on them.
//!
//! The TIPS and AUTO keys used to live in the top strip and were clicked from here. Both are now switches in the settings
//! card, and `settings_live` clicks them there; what stays here is that the help is on to begin with and the readouts
//! still answer the pointer.

use std::sync::Arc;

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use eframe::egui::Context;

mod common;
use common::*;

#[test]
fn the_help_is_on_when_the_app_opens() {
    assert!(
        PanelState::default().tooltips,
        "a player should not have to find the switch to be told what things do"
    );
}

/// `body` is a phrase from the tip's *body*, not its title: the panel paints `TEMPO -` and `TEMPO +` on its transport
/// keys, so matching the title alone proves nothing about a tooltip.
#[test]
fn the_two_readouts_answer_the_pointer() {
    // A readout is a control here — both are teachable — so both explain themselves on hover. The pointer settles on the
    // first frame and then stays: egui waits for the hand to stop moving before it shows a tooltip, so a PointerMoved
    // every frame at one position keeps it away (this test used to pass on the panel's own `TEMPO -` caption).
    let l = acid_app::ui::layout::layout(screen());
    for (rect, body) in [
        (
            acid_app::ui::panel::tempo_display_rect(l.top),
            "How fast the sequencer runs",
        ),
        (
            acid_app::ui::panel::pattern_display_rect(l.top),
            "Which pattern is playing",
        ),
    ] {
        let ctx = Context::default();
        let shared = SharedState::new();
        let mut panel = PanelState::default();
        let at = rect.center();
        let seen = hover(&ctx, &mut panel, &shared, screen(), at);
        assert!(
            seen.iter().any(|text| text.contains(body)),
            "the {body:?} readout showed no help; painted: {seen:?}"
        );
    }
}

/// The switch that silences the help lives in the settings card now. What this pins is what the switch *does*: with it
/// off, the readouts stop answering the pointer — same pointer, same frames, no tip. Whether the flag reaches disk is
/// `persist`'s business (`SavedState::tooltips`), not the panel's; the test this replaces asserted only the two fields it
/// had just set itself, which is no test at all.
#[test]
fn the_help_switch_silences_the_hints() {
    let l = acid_app::ui::layout::layout(screen());
    let at = acid_app::ui::panel::tempo_display_rect(l.top).center();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        tooltips: false,
        ..PanelState::default()
    };

    // The same hover technique as the test above, so this proves the switch is what silences the tip rather than the
    // pointer never having settled.
    let seen = hover(&ctx, &mut panel, &shared, screen(), at);

    assert!(
        !seen
            .iter()
            .any(|text| text.contains("How fast the sequencer runs")),
        "help that is turned off must not talk: {seen:?}"
    );
}

/// The strip's cell does two jobs — a click shows that device, a drag moves it — so its help has to say both. Round 05 taught
/// the cell the drag and left the words describing only the click, and the catalogue test alone cannot catch that: what a player
/// reads is what the panel *paints*, which is the tooltip layer, not the table.
#[test]
fn the_strip_cell_says_it_drags_as_well_as_clicks() {
    let l = acid_app::ui::layout::layout(screen());
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    // The strip paints a cell per device and the layout cannot know the count, so the panel declares one: a first run's rack.
    panel.strip.cells = vec![acid_app::ui::strip::StripCell {
        name: "ACID 1".to_string(),
        kind: acid_app::device::DeviceKind::Acid,
        number: 1,
        scheme: acid_app::device::Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let Some(cell) = acid_app::ui::layout::strip_cells(l.strip).first().copied() else {
        panic!("the strip has a cell for one device");
    };
    let at = acid_app::ui::strip::name_rect(cell).center();

    let seen = hover(&ctx, &mut panel, &shared, screen(), at);

    let help = seen
        .iter()
        .find(|text| text.contains("Drag"))
        .unwrap_or_else(|| panic!("the strip cell showed no help; painted: {seen:?}"));
    assert!(help.contains("Click"), "the click is not named: {help:?}");
    assert!(help.contains("Drag"), "the drag is not named: {help:?}");
    assert!(
        help.contains("1..8"),
        "the strip cell names the eight-device shortcut: {help:?}"
    );
}

#[test]
fn the_midi_effect_row_answers_the_pointer() {
    let ctx = Context::default();
    let shared = SharedState::new();
    shared.slots[0].set_kind(acid_app::effects::EffectKind::MidiDelay);
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let band = acid_app::ui::mixer_panel::band_rects(
        acid_app::ui::layout::mixer_areas(acid_app::ui::layout::layout(design_screen()).knobs.area)
            .band,
    );
    let column = acid_app::ui::mixer_panel::Column::Slot(0).index();
    let at = band.columns[column][0].heading.center();
    let seen = hover(&ctx, &mut panel, &shared, design_screen(), at);
    assert!(
        seen.iter().any(|text| text.contains("EFFECT")),
        "the heading explains the picker door: {seen:?}"
    );
    assert!(
        seen.iter()
            .any(|text| text.contains(acid_app::effects::EffectKind::MidiDelay.says())),
        "and the kind's own sentence: {seen:?}"
    );
}

/// Every knob's tooltip carries its current value, and moving the control changes the line.
#[test]
fn knob_tooltips_show_their_current_value() {
    use acid_app::device::{DeviceKind, Scheme};
    use acid_app::knobs::Knob;
    use acid_app::ui::fm_panel;
    use acid_app::ui::layout::layout;
    use acid_app::ui::pattern_box;
    use acid_app::ui::sampler_panel;
    use acid_app::ui::strip::StripCell;

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let l = layout(screen());

    // VOLUME.
    let seen = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        acid_app::ui::panel::volume_knob_rect(l.top).center(),
    );
    assert!(
        seen.iter().any(|line| line.contains("VOLUME")),
        "VOLUME has help: {seen:?}"
    );
    assert!(
        seen.iter()
            .any(|line| line.contains("Value:") && line.contains('%')),
        "VOLUME shows its percentage: {seen:?}"
    );

    // A tone knob: CUT OFF in Hz, and the line moves with the value.
    let cutoff = l.knobs.cells[Knob::Cutoff.index()].center();
    let before = hover(&ctx, &mut panel, &shared, screen(), cutoff);
    assert!(
        before
            .iter()
            .any(|line| line.contains("Value:") && line.contains("Hz")),
        "CUT OFF shows its frequency: {before:?}"
    );
    shared.cutoff.set(0.9);
    let after = hover(&ctx, &mut panel, &shared, screen(), cutoff);
    assert_ne!(before, after, "moving CUT OFF changes its tooltip value");

    // SHUFFLE and DENSITY.
    let shuffle = pattern_box::layout(&l, DeviceKind::Acid).shuffle.center();
    shared.swing.set(0.5);
    let seen = hover(&ctx, &mut panel, &shared, screen(), shuffle);
    assert!(
        seen.iter().any(|line| line.contains("Value: 50%")),
        "SHUFFLE shows its percentage: {seen:?}"
    );
    shared.set_random_density(0.75);
    let density = acid_app::ui::layout::control_rect(
        acid_app::ui::random_box::layout(&l, DeviceKind::Acid).density,
    )
    .center();
    let seen = hover(&ctx, &mut panel, &shared, screen(), density);
    assert!(
        seen.iter().any(|line| line.contains("Value: 75%")),
        "DENSITY shows its percentage: {seen:?}"
    );

    // FM ALGO and the sampler ZONE need their own device on the panel.
    let fm_shared = SharedState::for_kind(DeviceKind::Fm);
    let mut fm_panel_state = PanelState {
        strip: Default::default(),
        ..PanelState::default()
    };
    fm_panel_state.strip.cells = vec![StripCell {
        name: "FM 1".into(),
        kind: DeviceKind::Fm,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    let seen = hover(
        &ctx,
        &mut fm_panel_state,
        &fm_shared,
        screen(),
        fm_panel::algo_cell(&l).center(),
    );
    assert!(
        seen.iter()
            .any(|line| line.contains("Value: Algorithm 1 of 32")),
        "ALGO shows its algorithm: {seen:?}"
    );
    fm_shared.set_fm_algo(7);
    let seen = hover(
        &ctx,
        &mut fm_panel_state,
        &fm_shared,
        screen(),
        fm_panel::algo_cell(&l).center(),
    );
    assert!(
        seen.iter()
            .any(|line| line.contains("Value: Algorithm 8 of 32")),
        "ALGO follows the dial: {seen:?}"
    );

    let sampler_shared = SharedState::for_kind(DeviceKind::Sampler);
    let zone = acid_core::sampler::Zone {
        sample: std::sync::Arc::from(Vec::new()),
        root_hz: 220.0,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        region: acid_core::sampler::Region::whole(0),
    };
    sampler_shared.set_patch(std::sync::Arc::new(acid_core::sampler::Patch {
        name: "TWO ZONES".into(),
        zones: vec![zone.clone(), zone],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    let mut sampler_state = PanelState::default();
    sampler_state.strip.cells = vec![StripCell {
        name: "SAMPLER 1".into(),
        kind: DeviceKind::Sampler,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: false,
        auto_locked: false,
    }];
    sampler_shared.set_zone(1);
    let seen = hover(
        &ctx,
        &mut sampler_state,
        &sampler_shared,
        screen(),
        sampler_panel::zone_cell(&l).center(),
    );
    assert!(
        seen.iter().any(|line| line.contains("Value: Zone 2 of 2")),
        "ZONE shows its zone: {seen:?}"
    );

    // Help off hides the whole tooltip, value line included.
    fm_panel_state.tooltips = false;
    let none = hover(
        &ctx,
        &mut fm_panel_state,
        &fm_shared,
        screen(),
        fm_panel::algo_cell(&l).center(),
    );
    assert!(
        !none.iter().any(|line| line.contains("Value:")),
        "tooltips off must hide values: {none:?}"
    );
}

#[test]
fn the_random_box_tooltips_follow_the_device_and_roll_mode() {
    use acid_app::device::DeviceKind;
    use acid_app::ui::layout::{control_rect, layout};
    use acid_app::ui::random_box;
    use acid_app::ui::randomise::RandomMode;

    let screen_rect = screen();
    let l = layout(screen_rect);
    let density_at = |b: random_box::RandomBoxLayout| control_rect(b.density).center();
    let tip_at = |panel: &mut PanelState, shared: &SharedState, at: eframe::egui::Pos2| {
        hover(&Context::default(), panel, shared, screen_rect, at).join("\n")
    };

    for kind in [
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
        DeviceKind::RePlayer,
    ] {
        let (mut panel, shared) = face(kind);
        let b = random_box::layout(&l, kind);
        let poly_now = tip_at(&mut panel, &shared, b.now.center());
        let poly_density = tip_at(&mut panel, &shared, density_at(b));
        let poly_repeat = tip_at(&mut panel, &shared, b.repeat_random.center());
        let poly_mode = tip_at(&mut panel, &shared, b.mode.center());
        assert!(
            poly_now.contains("chord progression"),
            "{kind:?}: POLY NOW tip: {poly_now:?}"
        );
        assert!(
            poly_density.contains("chord") && poly_density.contains("grid"),
            "{kind:?}: POLY DENSITY tip: {poly_density:?}"
        );
        assert!(
            !poly_density.contains("two, four or eight"),
            "{kind:?}: stale chord wording: {poly_density:?}"
        );
        assert!(
            poly_density.contains("Value:"),
            "{kind:?}: DENSITY tip keeps its value line: {poly_density:?}"
        );
        assert!(
            poly_repeat.contains("chord"),
            "{kind:?}: POLY REPEAT RANDOM tip: {poly_repeat:?}"
        );
        assert!(
            poly_mode.contains("POLY")
                && poly_mode.contains("MONO")
                && poly_mode.contains("Click to switch to MONO"),
            "{kind:?}: POLY mode tip: {poly_mode:?}"
        );
        for tip in [&poly_now, &poly_density, &poly_repeat, &poly_mode] {
            for line in tip.lines().filter(|line| !line.contains('\u{2026}')) {
                assert!(
                    line.is_ascii(),
                    "{kind:?}: non-ASCII painted line: {line:?}"
                );
            }
        }

        shared.set_random_mode(RandomMode::Mono);
        let mono_now = tip_at(&mut panel, &shared, b.now.center());
        let mono_density = tip_at(&mut panel, &shared, density_at(b));
        let mono_repeat = tip_at(&mut panel, &shared, b.repeat_random.center());
        let mono_mode = tip_at(&mut panel, &shared, b.mode.center());
        assert!(
            mono_now.contains("lead line"),
            "{kind:?}: MONO NOW tip: {mono_now:?}"
        );
        assert!(
            !mono_now.contains("chord progression"),
            "{kind:?}: MONO NOW tip still mentions chords: {mono_now:?}"
        );
        assert!(
            mono_density.contains("lead line"),
            "{kind:?}: MONO DENSITY tip: {mono_density:?}"
        );
        assert!(
            mono_repeat.contains("lead line"),
            "{kind:?}: MONO REPEAT RANDOM tip: {mono_repeat:?}"
        );
        assert!(
            mono_mode.contains("MONO")
                && mono_mode.contains("POLY")
                && mono_mode.contains("Click to switch to POLY"),
            "{kind:?}: MONO mode tip: {mono_mode:?}"
        );
        assert_ne!(poly_now, mono_now, "{kind:?}: NOW tip follows the mode");
        assert_ne!(
            poly_density, mono_density,
            "{kind:?}: DENSITY tip follows the mode"
        );
        assert_ne!(
            poly_repeat, mono_repeat,
            "{kind:?}: REPEAT RANDOM tip follows the mode"
        );
    }

    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let (mut panel, shared) = face(kind);
        let b = random_box::layout(&l, kind);
        let now = tip_at(&mut panel, &shared, b.now.center());
        let density = tip_at(&mut panel, &shared, density_at(b));
        let repeat = tip_at(&mut panel, &shared, b.repeat_random.center());
        assert!(
            now.contains("NOW") && now.contains("step"),
            "{kind:?}: step NOW tip: {now:?}"
        );
        assert!(
            density.contains("DENSITY") && density.contains("step"),
            "{kind:?}: step DENSITY tip: {density:?}"
        );
        assert!(
            repeat.contains("REPEAT RANDOM") && repeat.contains("step"),
            "{kind:?}: step REPEAT RANDOM tip: {repeat:?}"
        );
        assert!(
            !now.contains("chord progression")
                && !now.contains("lead line")
                && !now.contains("slice"),
            "{kind:?}: step NOW tip mentions another face: {now:?}"
        );
        for tip in [&now, &density, &repeat] {
            for line in tip.lines().filter(|line| !line.contains('\u{2026}')) {
                assert!(
                    line.is_ascii(),
                    "{kind:?}: non-ASCII painted line: {line:?}"
                );
            }
        }
    }

    let (mut panel, shared) = face(DeviceKind::Chopper);
    let b = random_box::layout(&l, DeviceKind::Chopper);
    let now = tip_at(&mut panel, &shared, b.now.center());
    let density = tip_at(&mut panel, &shared, density_at(b));
    let repeat = tip_at(&mut panel, &shared, b.repeat_random.center());
    let amount = tip_at(&mut panel, &shared, control_rect(b.scale).center());
    assert!(now.contains("slice"), "CHOPPER NOW tip: {now:?}");
    assert!(
        density.contains("slice"),
        "CHOPPER DENSITY tip: {density:?}"
    );
    assert!(
        repeat.contains("slice") && repeat.contains("AMOUNT"),
        "CHOPPER REPEAT RANDOM tip: {repeat:?}"
    );
    assert!(
        amount.contains("AMOUNT") && amount.contains("RANDOM box"),
        "CHOPPER AMOUNT tip is unchanged: {amount:?}"
    );
    assert!(
        !amount.contains("SCALE"),
        "CHOPPER's scale cell is AMOUNT, not SCALE: {amount:?}"
    );
}

#[test]
fn the_drum_random_box_tips_name_hits_swap_and_reset() {
    use acid_app::device::DeviceKind;
    use acid_app::midi::performance::{Binding, MidiInput, PerformanceMap};
    use acid_app::random_control::RandomBoxControl;
    use acid_app::ui::layout::layout;
    use acid_app::ui::learn::Step;
    use acid_app::ui::random_box;

    let screen_rect = design_screen();
    let l = layout(screen_rect);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    let b = random_box::layout(&l, DeviceKind::Drums);
    let tip_at = |panel: &mut PanelState, shared: &SharedState, at: eframe::egui::Pos2| {
        hover(&ctx, panel, shared, screen_rect, at).join("\n")
    };

    let now = tip_at(&mut panel, &shared, b.now.center());
    let density = tip_at(&mut panel, &shared, b.density.center());
    let repeat = tip_at(&mut panel, &shared, b.repeat_random.center());
    assert!(now.contains("drum hit") && now.contains("SWAP"), "{now:?}");
    assert!(
        density.contains("drum hit") && density.contains("SWAP"),
        "{density:?}"
    );
    assert!(
        repeat.contains("drum hit") && repeat.contains("SWAP"),
        "{repeat:?}"
    );
    for tip in [&now, &density, &repeat] {
        assert!(tip.is_ascii(), "non-ASCII drum tip: {tip:?}");
    }

    let target = RandomBoxControl::Swap.learn_target(panel.face_device());
    panel.performance.install(PerformanceMap {
        template: Some("X".to_string()),
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 60,
            },
            target,
            source: Some("X".to_string()),
        }],
    });
    panel.learn = Step::Choosing;
    let swap = tip_at(&mut panel, &shared, b.swap.center());
    assert!(
        swap.contains("SWAP") && swap.contains("reshuffle") && swap.contains("DENSITY"),
        "SWAP tip: {swap:?}"
    );
    assert!(
        swap.contains("Mapped: X (CC 60 ANY)"),
        "SWAP tip keeps the learn mapped detail: {swap:?}"
    );
    let reset = tip_at(&mut panel, &shared, b.swap_reset.center());
    assert!(
        reset.contains("SWAP RESET") && reset.contains("own voice"),
        "RESET tip: {reset:?}"
    );
    assert!(swap.is_ascii() && reset.is_ascii());
}
