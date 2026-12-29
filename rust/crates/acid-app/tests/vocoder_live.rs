//! The vocoder's face, driven through real egui frames: its `SOURCE` key, its two pages of dials, its `MOD` door and the
//! sample browser that door opens.
//!
//! Everything is measured at the design size, where the mixer's band rows are their design pixels, and every position comes
//! from `ui::mixer_panel::band_rects` — the same geometry the face paints with.

mod common;

use std::sync::Arc;

use acid_app::audio::MAX_BLOCK;
use acid_app::audio::mixer::Mixer;
use acid_app::device::{DeviceKind, Rack, Transport};
use acid_app::effects::{EffectKind, Routing};
use acid_app::persist;
use acid_app::state::SharedState;
use acid_app::ui::layout;
use acid_app::ui::mixer_panel::{self, Column};
use acid_app::ui::sample_browser;
use acid_app::ui::{self, PanelState, SampleDoor, SlotTarget};
use acid_core::pattern::{Pattern, Step};
use acid_core::pitch::Pitch;
use acid_core::vocoder::ModSource;
use common::{
    click_in, design_screen, hover, painted_rects, painted_text, painted_text_rects, run_frame,
};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

/// The carrier's fundamental (`Pitch::A` one octave above its 55 Hz home): the partial the spectral checks count from.
const CARRIER_HZ: f32 = 110.0;

/// The mixer band's geometry at the design size, where 56 px is 56 px.
fn upper_band() -> Rect {
    layout::mixer_areas(&layout::layout(design_screen())).band
}

/// The console's card anchor: the strips and band together, which the picker and sidechain card centre on.
fn card_panel() -> Rect {
    layout::mixer_areas(&layout::layout(design_screen())).card_panel()
}

/// The three knob cells and the two spare keys of the first slot's track row.
fn vocoder_cells() -> mixer_panel::ColumnRects {
    let band = mixer_panel::band_rects(upper_band());
    let column = Column::Slot(0).index();
    mixer_panel::ColumnRects {
        cell: band.columns[column][0].cell,
        heading: band.columns[column][0].heading,
        knobs: band.columns[column][0].knobs,
        on: band.columns[column][0].on,
        routing: band.columns[column][0].routing,
        extras: band.columns[column][0].extras,
    }
}

/// A panel with the console up and the first slot a vocoder, on both rows.
fn vocoder_panel() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::new();
    shared.slots[0].set_kind(EffectKind::Vocoder);
    let panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    panel.global.slots[0].set_kind(EffectKind::Vocoder);
    // `set_kind` keeps the outgoing kind's knob positions, so state what a fresh vocoder launches on.
    for slot in [&shared.slots[0], &panel.global.slots[0]] {
        for (index, value) in EffectKind::Vocoder.launch().into_iter().enumerate() {
            slot.set_knob(index, value);
        }
    }
    (panel, shared)
}

/// The vocoder panel with ACID 1..=3 on the strip — the shape the sidechain card lists.
fn three_track_vocoder_panel() -> (PanelState, Arc<SharedState>) {
    let (mut panel, shared) = vocoder_panel();
    panel.strip.cells = (1..=3)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            number,
            kind: DeviceKind::Acid,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    (panel, shared)
}

/// A press, three moved frames and a release: the harness has no drag of its own, and a relative drag needs the frames
/// between the two ends to accumulate. `dy` is positive downward, as the pointer moves.
fn drag_knob(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![Event::PointerMoved(at)],
    );
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![common::press(at, Modifiers::NONE)],
    );
    for step in 1..=3 {
        let moved = Pos2::new(at.x, at.y + dy * step as f32 / 3.0);
        common::run_in(
            ctx,
            design_screen(),
            panel,
            shared,
            vec![Event::PointerMoved(moved)],
        );
    }
    common::run_in(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![common::release(Pos2::new(at.x, at.y + dy))],
    );
}

/// The knob position one catalogue entry rests at.
fn source_position(source: ModSource) -> f32 {
    source.index() as f32 / (ModSource::ALL.len() - 1) as f32
}

#[test]
fn the_vocoder_is_picked_from_the_effect_picker() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        ..PanelState::default()
    };
    let heading = vocoder_cells().heading.center();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        heading,
        Modifiers::NONE,
    );
    assert_eq!(
        panel.effect_picker,
        Some(SlotTarget {
            slot: 0,
            global: false
        })
    );
    let target = panel.effect_picker.expect("the heading opened the picker");
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(card_panel(), 1.0, target, DeviceKind::Acid, None),
        1.0,
        target,
        DeviceKind::Acid,
        None,
    );
    let row = ui::effect_picker::offered(false, DeviceKind::Acid)
        .iter()
        .position(|kind| *kind == EffectKind::Vocoder)
        .expect("the picker offers the vocoder");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        rows.kinds[row].center(),
        Modifiers::NONE,
    );
    assert_eq!(shared.slots[0].kind(), EffectKind::Vocoder);
    assert!(panel.effect_picker.is_none(), "picking closes the card");
}

#[test]
fn the_vocoder_row_draws_its_captions_and_writes_its_slot_knobs() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let band = upper_band();
    let words: Vec<String> = painted_text_rects(&output)
        .into_iter()
        .filter(|(rect, _)| band.intersects(*rect))
        .map(|(_, text)| text)
        .collect();
    for caption in ["MIX", "SHIFT", "RELEASE"] {
        assert_eq!(
            words.iter().filter(|line| *line == caption).count(),
            2,
            "{caption} on the track's row and the rack's"
        );
    }
    assert_eq!(
        words.iter().filter(|line| *line == "DEVICE").count(),
        2,
        "the SOURCE key shows the current source on both rows"
    );
    assert_eq!(
        words.iter().filter(|line| *line == "MOD").count(),
        2,
        "the door on both rows"
    );

    let cells = vocoder_cells();
    let height = cells.knobs[0].height();
    let mix_before = shared.slots[0].knob(1);
    let rack_mix_before = panel.global.slots[0].knob(1);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[0].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(1) > mix_before,
        "MIX writes the slot's second knob: {} -> {}",
        mix_before,
        shared.slots[0].knob(1)
    );
    assert_eq!(
        panel.global.slots[0].knob(1),
        rack_mix_before,
        "and the rack's row keeps its own"
    );

    let shift_before = shared.slots[0].knob(2);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[1].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(2) > shift_before,
        "SHIFT writes the slot's third knob: {} -> {}",
        shift_before,
        shared.slots[0].knob(2)
    );
}

#[test]
fn the_release_knob_writes_the_fourth_slot_knob() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let band = upper_band();
    let words: Vec<String> = painted_text_rects(&output)
        .into_iter()
        .filter(|(rect, _)| band.intersects(*rect))
        .map(|(_, text)| text)
        .collect();
    assert_eq!(
        words.iter().filter(|line| *line == "RELEASE").count(),
        2,
        "RELEASE on the track's row and the rack's"
    );

    let cells = vocoder_cells();
    let release_before = shared.slots[0].knob(3);
    let rack_release_before = panel.global.slots[0].knob(3);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        cells.knobs[2].center(),
        -cells.knobs[2].height() * 0.2,
    );
    assert!(
        shared.slots[0].knob(3) > release_before,
        "RELEASE writes the slot's fourth knob: {} -> {}",
        release_before,
        shared.slots[0].knob(3)
    );
    assert_eq!(
        panel.global.slots[0].knob(3),
        rack_release_before,
        "and the rack's row keeps its own"
    );
}

#[test]
fn the_source_key_cycles_through_its_sources_and_wraps() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let key = vocoder_cells().extras[0].center();
    let source = |shared: &SharedState| ModSource::from_position(shared.slots[0].knob(0));
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    assert_eq!(
        source(&shared),
        ModSource::Device,
        "a fresh vocoder listens to its key (SELF until one is picked)"
    );

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::NONE,
    );
    assert_eq!(source(&shared), ModSource::Sample);
    assert!(
        (shared.slots[0].knob(0) - source_position(ModSource::Sample)).abs() < 1e-4,
        "SOURCE rests on the SAMPLE detent"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        key,
        Modifiers::NONE,
    );
    assert_eq!(source(&shared), ModSource::Device);
    assert!(
        shared.slots[0].knob(0).abs() < 1e-4,
        "SOURCE wraps back to the DEVICE detent"
    );
}

#[test]
fn the_mod_door_opens_the_sample_browser_for_sample() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let door = vocoder_cells().extras[1].center();

    // SAMPLE opens the sample browser on this slot, naming it so `LOAD` lands there.
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        door,
        Modifiers::NONE,
    );
    assert!(
        panel.sample_browser.open,
        "the MOD door opens the sample browser"
    );
    assert!(
        panel.sample_browser.dir.is_dir(),
        "the browser starts on an existing folder: {:?}",
        panel.sample_browser.dir
    );
    assert_eq!(
        panel.sample_door,
        Some(SampleDoor::Vocoder(SlotTarget {
            slot: 0,
            global: false
        }))
    );
}

#[test]
fn the_mod_door_tip_names_what_it_opens_and_what_is_loaded() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let door = vocoder_cells().extras[1].center();

    // SAMPLE with no file loaded says so.
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("no sample")),
        "the dark sample door says there is no sample: {words:?}"
    );

    // Once a sample is loaded the same door says it is loaded.
    shared.slots[0].set_sample(Some(vec![0.1; 16].into()));
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("Sample loaded")),
        "the lit sample door says a sample is loaded: {words:?}"
    );

    // An unkeyed DEVICE is SELF: the door's detail says the vocoder listens to its own sound.
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(0);
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("SELF"))
            && words.iter().any(|line| line.contains("its own sound")),
        "the unkeyed DEVICE door says SELF and its own sound: {words:?}"
    );

    // A keyed DEVICE door names the track it is keyed from.
    panel.strip.cells = (1..=2)
        .map(|number| ui::strip::StripCell {
            name: format!("ACID {number}"),
            number,
            kind: DeviceKind::Acid,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(2);
    let words = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        words.iter().any(|line| line.contains("ACID 2")),
        "the keyed door names its source track: {words:?}"
    );
}

#[test]
fn a_loaded_sample_lands_on_the_slot_the_door_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vowel.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&path, acid_app::wav::encode(&tone, 22_050.0)).unwrap();

    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vocoder_cells().extras[1].center(),
        Modifiers::NONE,
    );
    assert!(panel.sample_browser.open, "the MOD door opens the browser");
    // Point the browser the door opened at the fixture folder, then pick and LOAD the file the way a player would.
    panel.sample_browser.dir = dir.path().to_path_buf();
    panel.sample_browser.refresh = true;
    sample_browser::service(&mut panel, Some(48_000.0));
    let screen = design_screen();
    let l = layout::layout(screen);
    let rows = sample_browser::rows(
        l.panel,
        layout::scale(screen),
        dir.path(),
        &panel.sample_browser.starts,
    );
    let index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "vowel.wav")
        .expect("the fixture is listed");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(48_000.0));
    assert!(
        panel.global.preview().is_some(),
        "selecting the file previews it"
    );
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.load.center(),
        Modifiers::NONE,
    );
    let path = panel
        .sample_browser
        .loaded
        .take()
        .expect("LOAD hands the chosen path back");
    assert_eq!(path, dir.path().join("vowel.wav"));
    assert!(panel.global.preview().is_none(), "LOAD clears the preview");
    let target = match panel.sample_door.take() {
        Some(SampleDoor::Vocoder(target)) => target,
        other => panic!("the door remembers the slot it named, got {other:?}"),
    };
    // The body `main` runs on that path: decode at the engine rate, store it beside the document, name and set the slot.
    let sample = acid_app::persist::load_vocoder_sample(&path, 48_000.0)
        .expect("the WAV decodes at the engine rate");
    let stored = acid_app::persist::store_vocoder_sample(&path, "vowel", dir.path())
        .expect("the file stores in the vocoder store");
    let slot = target
        .slot(&panel)
        .expect("the slot the door was clicked on is still there");
    slot.set_sample(Some(sample.clone()));
    slot.set_sample_name(Some(std::sync::Arc::from(stored.as_str())));

    let loaded = shared.slots[0]
        .sample()
        .expect("the slot holds the looped modulator");
    assert_eq!(loaded, sample);
    assert!(!loaded.is_empty(), "the decoded sample has frames");
    assert_eq!(shared.slots[0].sample_name().as_deref(), Some("vowel"));
}

#[test]
fn the_mod_door_opens_the_sidechain_card_for_device() {
    let ctx = Context::default();
    let (mut panel, shared) = three_track_vocoder_panel();
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(0);
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        vocoder_cells().extras[1].center(),
    );
    assert!(
        words.iter().any(|line| line.contains("SELF")),
        "an unkeyed DEVICE door names SELF before the card opens: {words:?}"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vocoder_cells().extras[1].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sidechain_picker,
        Some(SlotTarget {
            slot: 0,
            global: false
        }),
        "DEVICE opens the compressor's own sidechain card"
    );
    // The card painted over the band is the existing one: `SELF` then the other tracks, never the slot's own strip.
    let words = painted_text(&run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![],
    ));
    let card: Vec<&String> = words
        .iter()
        .skip_while(|word| *word != "SIDECHAIN")
        .collect();
    assert!(card.iter().any(|word| **word == "TRACK EFFECT 1"));
    assert!(card.iter().any(|word| **word == "SELF"));
    assert!(card.iter().any(|word| **word == "ACID 2"));
    assert!(card.iter().any(|word| **word == "ACID 3"));
    assert!(
        !card.iter().any(|word| **word == "ACID 1"),
        "the strip the band shows is `SELF`, so the card must not offer it: {card:?}"
    );
}

#[test]
fn picking_a_track_keys_the_vocoder_through_the_shared_sidechain_byte() {
    let ctx = Context::default();
    let (mut panel, shared) = three_track_vocoder_panel();
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    panel.sidechain_picker = Some(SlotTarget {
        slot: 0,
        global: false,
    });
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(card_panel(), 1.0, 3),
        1.0,
        3,
    );
    click_in(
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
    let words = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        vocoder_cells().extras[1].center(),
    );
    assert!(
        words.iter().any(|line| line.contains("ACID 2")),
        "the keyed MOD door names its track: {words:?}"
    );
}

/// One vocoder keyed to a track's sidechain, with the carrier always playing: the peak the carrier's strip meter
/// reaches over sixteen blocks once the key tap and the vocoder have settled.
fn keyed_vocoder_peak(key: usize, key_plays: bool) -> f32 {
    const RATE: f32 = 48_000.0;
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.add(DeviceKind::Acid).expect("a second track");
    rack.add(DeviceKind::Acid).expect("a third track");
    rack.publish();
    rack.set_transport(Transport::Playing);
    let carrier = Arc::clone(&rack.devices()[0].state);
    carrier.volume.set(0.25);
    carrier.tempo_bpm.set(120.0);
    carrier.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
    let source = Arc::clone(&rack.devices()[1].state);
    source.tempo_bpm.set(120.0);
    source.set_pattern(Arc::new(Pattern::from_steps(if key_plays {
        [Step::note(Pitch::A, 1); 16]
    } else {
        [Step::rest(); 16]
    })));
    // The third track is silent whatever it is asked to play, so keying to it proves the byte names the track.
    let other = Arc::clone(&rack.devices()[2].state);
    other.set_pattern(Arc::new(Pattern::from_steps([Step::rest(); 16])));
    let slot = &carrier.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, source_position(ModSource::Device));
    slot.set_knob(1, 1.0); // fully wet: the strip's meter is the vocoder's own output
    slot.set_knob(2, 0.5);
    slot.set_sidechain(key);
    carrier.sends[0].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    // The key taps start silent and are one block old, so the first blocks are the key charging and the envelope following.
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
    }
    let mut peak = 0.0f32;
    for _ in 0..16 {
        mixer.render(&mut left, &mut right);
        peak = peak.max(carrier.peak.get());
    }
    peak
}

#[test]
fn a_device_keyed_vocoder_follows_the_keyed_track_and_not_the_carrier() {
    let keyed = keyed_vocoder_peak(2, true);
    assert!(
        keyed > 0.002,
        "the keyed track must articulate the carrier: {keyed}"
    );
    let silent_key = keyed_vocoder_peak(2, false);
    assert!(
        silent_key < 1e-6,
        "a silent key is a silent modulator, even with the carrier playing: {silent_key}"
    );
    let other_track = keyed_vocoder_peak(3, true);
    assert!(
        other_track < 1e-6,
        "the byte names the track: ACID 3 is silent while ACID 2 plays: {other_track}"
    );
}

/// Every fill painted inside the `MOD` door this frame, in paint order: a key is a face plus whatever it paints on top,
/// so the whole stack at the door is what "lit" looks like.
fn mod_door_fills(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
) -> Vec<eframe::egui::Color32> {
    let door = vocoder_cells().extras[1];
    let output = run_frame(ctx, design_screen(), panel, shared, vec![]);
    painted_rects(&output)
        .into_iter()
        .filter(|(rect, _)| rect.contains(door.center()))
        .map(|(_, colour)| colour)
        .collect()
}

#[test]
fn the_self_modulator_door_is_dark_and_listens_to_its_own_sound() {
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let door = vocoder_cells().extras[1].center();

    // SELF is `DEVICE` with no key, so the door is dark: its fill is the key face, not the lit LED.
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(0);
    let dark = mod_door_fills(&ctx, &mut panel, &shared);
    assert!(!dark.is_empty(), "the door is painted");

    // The same door lights once SAMPLE holds a file and once DEVICE is keyed: the SELF state is its dark face.
    shared.slots[0].set_knob(0, source_position(ModSource::Sample));
    shared.slots[0].set_sample(Some(vec![0.1; 16].into()));
    let sample_lit = mod_door_fills(&ctx, &mut panel, &shared);
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(2);
    let device_lit = mod_door_fills(&ctx, &mut panel, &shared);
    assert_ne!(dark, sample_lit, "a loaded SAMPLE lights the door");
    assert_ne!(dark, device_lit, "a keyed DEVICE lights the door");

    // Both tips say what SELF does: the SOURCE key names the modulator, and the door opens the sidechain card whose `SELF`
    // row is the vocoder listening to its own sound.
    shared.slots[0].set_knob(0, source_position(ModSource::Device));
    shared.slots[0].set_sidechain(0);
    let source_tip = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        vocoder_cells().extras[0].center(),
    );
    assert!(
        source_tip.iter().any(|line| line.contains("own sound")),
        "the SOURCE tip says the vocoder listens to its own sound: {source_tip:?}"
    );
    let mod_tip = hover(&ctx, &mut panel, &shared, design_screen(), door);
    assert!(
        mod_tip.iter().any(|line| line.contains("sidechain")),
        "the unkeyed DEVICE door's tip opens the sidechain card where SELF is picked: {mod_tip:?}"
    );
}

/// One render of a vocoder on a playing carrier whose `SOURCE=DEVICE` has no key (self-modulation, the old `SELF`): the
/// mixer's left output after the envelope followers settle, at `mix`. The two renders a test compares differ only in `MIX`.
fn self_modulated_render(mix: f32) -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let rack = Rack::from_saved(&persist::SavedState::default());
    rack.publish();
    rack.set_transport(Transport::Playing);
    let carrier = Arc::clone(&rack.devices()[0].state);
    carrier.volume.set(0.25);
    carrier.tempo_bpm.set(120.0);
    carrier.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 2); 16])));
    let slot = &carrier.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, source_position(ModSource::Device));
    slot.set_knob(1, mix);
    slot.set_knob(2, 0.5);
    slot.set_sidechain(0);
    carrier.sends[0].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
    }
    let mut out = Vec::new();
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
        out.extend_from_slice(&left);
    }
    out
}

/// The magnitude of one partial at `hz`, Hann-windowed so a window whose length is not a whole number of cycles reads
/// the tone rather than the cut.
fn partial(block: &[f32], hz: f32) -> f32 {
    const RATE: f32 = 48_000.0;
    let n = block.len() as f64;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, &s) in block.iter().enumerate() {
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (n - 1.0)).cos();
        let phase = std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(RATE);
        re += f64::from(s) * window * phase.cos();
        im += f64::from(s) * window * phase.sin();
    }
    ((re * re + im * im).sqrt() / n) as f32
}

#[test]
fn a_self_source_vocoder_renders_and_shapes_its_carrier() {
    let dry = self_modulated_render(0.0);
    let wet = self_modulated_render(1.0);
    let peak = |block: &[f32]| block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak(&dry) > 0.005,
        "the bypassed carrier must play: {}",
        peak(&dry)
    );
    assert!(
        peak(&wet) > 0.005,
        "self-modulation (DEVICE with no key) is a modulator, not a silent arm: {}",
        peak(&wet)
    );

    // `DEVICE` with no key analyses the carrier's own sound, so the bank's bands are weighted by the carrier's own
    // spectrum: the fundamental survives while the upper harmonics drop relative to it. A silent arm at `MIX=1` would
    // render exact zero instead, and a plain gain would leave the tilt alone.
    let fundamental = partial(&wet, CARRIER_HZ);
    let dry_fundamental = partial(&dry, CARRIER_HZ);
    assert!(
        fundamental > 0.5 * dry_fundamental,
        "the fundamental survives self-modulation: wet {fundamental} dry {dry_fundamental}"
    );
    let tilt = |block: &[f32]| partial(block, 4.0 * CARRIER_HZ) / partial(block, CARRIER_HZ);
    assert!(
        tilt(&wet) < 0.5 * tilt(&dry),
        "the vocoded spectrum is shaped, not just scaled: wet tilt {} dry tilt {}",
        tilt(&wet),
        tilt(&dry)
    );
}

/// A modulator with energy across the spectrum, including the carrier's `CARRIER_HZ`, so a single-note carrier still lights
/// a band: eight harmonics of the carrier's own fundamental, summed.
fn broadband_sample() -> Arc<[f32]> {
    const RATE: f32 = 48_000.0;
    Arc::from(
        (0..RATE as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                let mut v = 0.0;
                for h in 1..=8 {
                    v += (std::f32::consts::TAU * CARRIER_HZ * h as f32 * t).sin();
                }
                v * (0.15 / 8.0)
            })
            .collect::<Vec<_>>(),
    )
}

/// A rack-slot vocoder fed by a strip's global send, `SOURCE=SAMPLE` with a loaded modulator, rendered at full `MIX`: the
/// mixer's left output after the envelopes settle.
fn rack_sample_render(mix: f32, pre: bool, volume: f32) -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let rack = Rack::from_saved(&persist::SavedState::default());
    rack.publish();
    rack.set_transport(Transport::Playing);
    let carrier = Arc::clone(&rack.devices()[0].state);
    carrier.volume.set(volume);
    carrier.tempo_bpm.set(120.0);
    carrier
        .sends_pre
        .store(pre, std::sync::atomic::Ordering::Relaxed);
    carrier.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 2); 16])));
    carrier.global_sends[0].set(1.0);
    let global = rack.global_arc();
    global.slots[0].set_kind(EffectKind::Vocoder);
    global.slots[0].set_on(true);
    global.slots[0].set_knob(0, source_position(ModSource::Sample));
    global.slots[0].set_knob(1, mix);
    global.slots[0].set_knob(2, 0.5);
    global.slots[0].set_sample(Some(broadband_sample()));
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
    }
    let mut out = Vec::new();
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
        out.extend_from_slice(&left);
    }
    out
}

#[test]
fn a_rack_sample_vocoder_renders_non_silent() {
    let peak = |block: &[f32]| block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let dry = rack_sample_render(0.0, false, 0.25);
    let wet = rack_sample_render(1.0, false, 0.25);
    assert!(
        peak(&dry) > 0.005,
        "the strip's dry must play: {}",
        peak(&dry)
    );
    assert!(
        peak(&wet) > 0.005,
        "a rack vocoder with a sample must render sound, not silence: {}",
        peak(&wet)
    );
    // The player's exact case: the carrier's fader is down, the send is PRE, and MIX is full — the vocoded return must
    // still sound, because the PRE send carries the carrier before its fader.
    let pre = rack_sample_render(1.0, true, 0.0);
    assert!(
        peak(&pre) > 0.005,
        "a PRE send must feed the vocoder its carrier even with the fader down: {}",
        peak(&pre)
    );
}

/// An inserted (track-slot) vocoder, `SOURCE=SAMPLE` with a loaded modulator, `sends[0]` at full — the player's exact case
/// — rendered at `mix`.
fn insert_sample_render(mix: f32) -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let rack = Rack::from_saved(&persist::SavedState::default());
    rack.publish();
    rack.set_transport(Transport::Playing);
    let carrier = Arc::clone(&rack.devices()[0].state);
    carrier.volume.set(0.25);
    carrier.tempo_bpm.set(120.0);
    carrier.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 2); 16])));
    let slot = &carrier.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, source_position(ModSource::Sample));
    slot.set_knob(1, mix);
    slot.set_knob(2, 0.5);
    slot.set_sample(Some(broadband_sample()));
    carrier.sends[0].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
    }
    let mut out = Vec::new();
    for _ in 0..4 {
        mixer.render(&mut left, &mut right);
        out.extend_from_slice(&left);
    }
    out
}

#[test]
fn an_inserted_sample_vocoder_renders_non_silent() {
    let peak = |block: &[f32]| block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let dry = insert_sample_render(0.0);
    let wet = insert_sample_render(1.0);
    assert!(
        peak(&dry) > 0.005,
        "the carrier's dry must play: {}",
        peak(&dry)
    );
    assert!(
        peak(&wet) > 0.005,
        "an inserted vocoder with a sample must render sound, not silence: {}",
        peak(&wet)
    );
}

/// A modulator with energy only at and above the carrier's *second* harmonic (no fundamental): like a vocal, whose formants
/// live well above a bass note, it has almost nothing at the carrier's own frequency.
fn high_only_sample() -> Arc<[f32]> {
    const RATE: f32 = 48_000.0;
    Arc::from(
        (0..RATE as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                let mut v = 0.0;
                for h in 2..=8 {
                    v += (std::f32::consts::TAU * CARRIER_HZ * h as f32 * t).sin();
                }
                v * (0.15 / 7.0)
            })
            .collect::<Vec<_>>(),
    )
}

#[test]
fn a_single_note_passes_through_a_mismatched_modulator() {
    // The bank's Q=4 bands have wide skirts, so a lone note leaks into every band and the vocoded sum passes it through
    // near the dry level even when the modulator has nothing at the note's own frequency. This is why a *single* note is
    // barely shaped — the vocoder's voice is chords, where each note lights a different band.
    const RATE: f32 = 48_000.0;
    let rack = Rack::from_saved(&persist::SavedState::default());
    rack.publish();
    rack.set_transport(Transport::Playing);
    let carrier = Arc::clone(&rack.devices()[0].state);
    carrier.volume.set(0.25);
    carrier.tempo_bpm.set(120.0);
    carrier.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 2); 16])));
    let slot = &carrier.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, source_position(ModSource::Sample));
    slot.set_knob(1, 1.0);
    slot.set_knob(2, 0.5);
    slot.set_sample(Some(high_only_sample()));
    carrier.sends[0].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut left, &mut right);
    }
    let mut peak = 0.0f32;
    for _ in 0..8 {
        mixer.render(&mut left, &mut right);
        peak = peak.max(left.iter().fold(0.0f32, |m, s| m.max(s.abs())));
    }
    let dry = insert_sample_render(0.0);
    let dry_peak = dry.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak > dry_peak * 0.5,
        "a lone note passes through the bank's skirts rather than being suppressed: wet {peak} vs dry {dry_peak}"
    );
}

#[test]
fn the_page_key_flips_to_res_and_attack_and_they_write_the_last_two_knobs() {
    // The vocoder is two pages: page 1 is MIX/SHIFT/RELEASE, page 2 RES/ATTACK with one blank cell, and the `1/2` key sits in
    // the third spare rect beside SOURCE and MOD. Page 1's cells write knobs 1–3, page 2's dials write knobs 4 and 5, and
    // SOURCE/MOD/ON keep their rects and ids on both pages.
    let ctx = Context::default();
    let (mut panel, shared) = vocoder_panel();
    let row = vocoder_cells();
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
    for caption in ["MIX", "SHIFT", "RELEASE"] {
        assert!(
            page_one.iter().any(|line| line == caption),
            "page 1 shows {caption}: {page_one:?}"
        );
    }
    for ghost in ["RES", "ATTACK"] {
        assert!(
            !page_one.iter().any(|line| line == ghost),
            "page 1 hides {ghost}: {page_one:?}"
        );
    }
    assert!(
        page_one.iter().any(|line| line == "1/2"),
        "the page key is on the row: {page_one:?}"
    );

    // The `1/2` key is the third spare rect, right of SOURCE and MOD.
    assert!(
        row.extras[1].right() < row.extras[2].left(),
        "the page key sits beside SOURCE and MOD: {:?} {:?}",
        row.extras[1],
        row.extras[2]
    );
    click_in(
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
    for caption in ["RES", "ATTACK"] {
        assert!(
            page_two.iter().any(|line| line == caption),
            "page 2 shows {caption}: {page_two:?}"
        );
    }
    for ghost in ["MIX", "SHIFT", "RELEASE"] {
        assert!(
            !page_two.iter().any(|line| line == ghost),
            "page 2 hides {ghost}: {page_two:?}"
        );
    }
    for key in ["DEVICE", "MOD", "OFF"] {
        assert!(
            page_two.iter().any(|line| line == key),
            "the {key} key stays on page 2: {page_two:?}"
        );
    }

    // Dragging the page-2 dials writes knobs 4 and 5 and leaves the first four alone.
    let height = row.knobs[0].height();
    let before = [
        shared.slots[0].knob(0),
        shared.slots[0].knob(1),
        shared.slots[0].knob(2),
        shared.slots[0].knob(3),
    ];
    let res_before = shared.slots[0].knob(4);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        row.knobs[0].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(4) > res_before,
        "RES writes the slot's fifth knob: {res_before} -> {}",
        shared.slots[0].knob(4)
    );
    let attack_before = shared.slots[0].knob(5);
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        row.knobs[1].center(),
        -height * 0.2,
    );
    assert!(
        shared.slots[0].knob(5) > attack_before,
        "ATTACK writes the slot's sixth knob: {attack_before} -> {}",
        shared.slots[0].knob(5)
    );
    for (index, value) in before.into_iter().enumerate() {
        assert_eq!(
            shared.slots[0].knob(index),
            value,
            "page 2 leaves knob {index} alone"
        );
    }
    // The rack's row keeps its own page-2 knobs: the drag above only touched the track's.
    assert_eq!(
        panel.global.slots[0].knob(4),
        EffectKind::Vocoder.launch()[4]
    );
    assert_eq!(
        panel.global.slots[0].knob(5),
        EffectKind::Vocoder.launch()[5]
    );

    // The blank third cell on page 2 is not a control: a drag there moves neither page-2 knob.
    let untouched = [shared.slots[0].knob(4), shared.slots[0].knob(5)];
    drag_knob(
        &ctx,
        &mut panel,
        &shared,
        row.knobs[2].center(),
        -height * 0.2,
    );
    assert_eq!(
        [shared.slots[0].knob(4), shared.slots[0].knob(5)],
        untouched,
        "the blank page-2 cell writes nothing"
    );
}
