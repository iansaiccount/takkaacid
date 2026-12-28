//! The CHOPPER's break banks, driven through `draw_panel` and the break store: the nine genre banks of eight
//! breaks, the synth-bank-style picker on the break card's `BANKS` key, a selection loading its sample and markers,
//! the factory banks staying read-only, and a user break landing beside a taken name.

use std::sync::Arc;

use acid_app::break_banks::{self, BreakMeta, FACTORY_BANKS, factory_break_bytes};
use acid_app::device::{DeviceKind, Request};
use acid_app::normalise::CEILING;
use acid_app::persist;
use acid_app::state::{AudioStatus, SharedState};
use acid_app::ui::PanelState;
use acid_app::ui::break_card;
use acid_app::ui::break_picker;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::patch_card::{bank_menu_rect, bank_option_rect, bank_rect};
use acid_app::ui::sampler_panel::{card_rect, card_rows};
use acid_app::wav;
use acid_core::pattern::Grid;
use eframe::egui::Context;

mod common;
use common::*;

const RATE: f32 = 48_000.0;

/// A CHOPPER face with the audio stream's rate published, so the picker and the load path decode at the engine rate.
fn a_chopper() -> (PanelState, Arc<SharedState>) {
    let (panel, shared) = face(DeviceKind::Chopper);
    shared.set_status(AudioStatus::Running {
        device: "test".to_string(),
        sample_rate: RATE as u32,
    });
    (panel, shared)
}

/// A WAV of `seconds` seconds of a quiet sine at `hz`, written where `import_break` can read it.
fn a_wav(path: &std::path::Path, hz: f32, seconds: f32) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let len = (seconds * RATE) as usize;
    let samples: Vec<f32> = (0..len)
        .map(|i| 0.3 * (std::f32::consts::TAU * hz * i as f32 / RATE).sin())
        .collect();
    std::fs::write(path, wav::encode(&samples, RATE)).unwrap();
}

/// The first factory break whose WAV is bundled in the binary: the seed pair Task 8 ships to prove the pipeline.
fn a_seed_break() -> (&'static str, &'static BreakMeta) {
    FACTORY_BANKS
        .iter()
        .find_map(|bank| {
            bank.breaks
                .iter()
                .find(|brk| factory_break_bytes(bank.name, brk.name).is_some())
                .map(|brk| (bank.name, brk))
        })
        .expect("a bundled seed break exists")
}

/// A WAV's `fmt ` chunk as `(channels, sample rate, bits per sample)`, walking the chunks so an odd block before `data`
/// cannot mislead the read.
fn wav_format(bytes: &[u8]) -> (u16, u32, u16) {
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    assert_eq!(&bytes[0..4], b"RIFF", "the bundled break is a RIFF file");
    assert_eq!(&bytes[8..12], b"WAVE", "the bundled break is a WAVE file");
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32_at(at + 4) as usize;
        if id == b"fmt " {
            assert_eq!(u16_at(at + 8), 1, "the bundled break is PCM");
            return (u16_at(at + 10), u32_at(at + 12), u16_at(at + 22));
        }
        at += 8 + size + (size & 1);
    }
    panic!("the bundled break has a fmt chunk");
}

#[test]
fn every_factory_break_is_present_and_normalised() {
    for bank in FACTORY_BANKS {
        for brk in bank.breaks {
            let bytes = factory_break_bytes(bank.name, brk.name)
                .unwrap_or_else(|| panic!("{} / {} ships a bundled WAV", bank.name, brk.name));
            let (channels, rate, bits) = wav_format(bytes);
            assert_eq!(
                (channels, rate, bits),
                (1, 48_000, 16),
                "{} is mono 48 kHz i16",
                brk.name
            );
            let sample = wav::decode(bytes, RATE)
                .unwrap_or_else(|err| panic!("{} decodes: {err}", brk.name));
            assert!(!sample.is_empty(), "{} carries audio", brk.name);
            let peak = sample
                .iter()
                .fold(0.0_f32, |worst, value| worst.max(value.abs()));
            assert!(
                (peak - CEILING).abs() < 1e-3,
                "{} peaks at CEILING: {peak}",
                brk.name
            );
        }
    }
}

#[test]
fn every_break_has_markers_and_a_grid() {
    for bank in FACTORY_BANKS {
        for brk in bank.breaks {
            assert!(
                brk.bar_start >= 0.0,
                "{} starts at or after zero: {}",
                brk.name,
                brk.bar_start
            );
            assert!(
                brk.bar_end > brk.bar_start,
                "{} spans a bar: {}..{}",
                brk.name,
                brk.bar_start,
                brk.bar_end
            );
            assert!(
                Grid::ALL.contains(&brk.default_grid),
                "{} slices on one of the three grids",
                brk.name
            );
        }
    }
}

/// Open the break card from the face heading, then the break-bank picker from the card's `BANKS` key.
fn open_picker(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
    let l = layout(screen());
    let s = scale(screen());
    click(
        ctx,
        panel,
        shared,
        break_card::heading_cell(&l, DeviceKind::Chopper).center(),
    );
    assert!(panel.chopper_card, "the heading opens the break card");
    run_on(ctx, panel, shared, vec![]);
    let card = break_card::break_card_layout(l.panel, s);
    click(ctx, panel, shared, card.banks.center());
    assert!(panel.patch_card.open, "BANKS opens the break-bank picker");
    assert!(
        !panel.chopper_card,
        "the break card gives way to the picker"
    );
}

#[test]
fn the_picker_lists_nine_factory_banks_and_their_eight_breaks() {
    // The table: nine genre banks, eight breaks each, every name plain and unique.
    assert_eq!(FACTORY_BANKS.len(), 9);
    let genres: Vec<&str> = FACTORY_BANKS.iter().map(|bank| bank.name).collect();
    assert_eq!(
        genres,
        [
            "Funk",
            "Hip-Hop",
            "Jungle/DnB",
            "Breakbeat",
            "House",
            "Techno",
            "Dub",
            "IDM",
            "Rock"
        ]
    );
    let mut names = Vec::new();
    for bank in FACTORY_BANKS {
        assert_eq!(bank.breaks.len(), 8, "{} has eight breaks", bank.name);
        for brk in bank.breaks {
            assert!(
                persist::document_name(brk.name).is_some(),
                "{:?} is a plain break name",
                brk.name
            );
            assert!(
                !names.contains(&brk.name),
                "{} is listed twice across the banks",
                brk.name
            );
            names.push(brk.name);
        }
    }
    assert_eq!(names.len(), 72);

    // The picker's bank list: the nine genres in table order, each with its eight break names.
    let listed = break_banks::banks(&[]);
    assert_eq!(listed.len(), 9);
    for (bank, patch_bank) in FACTORY_BANKS.iter().zip(&listed) {
        assert_eq!(patch_bank.key, bank.name);
        assert_eq!(patch_bank.title, bank.name);
        let expected: Vec<&str> = bank.breaks.iter().map(|brk| brk.name).collect();
        let got: Vec<&str> = patch_bank.voices.iter().map(String::as_str).collect();
        assert_eq!(got, expected);
    }

    // The live picker card: the break card's BANKS key opens it on the first genre and lists its eight breaks.
    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let s = scale(screen());
    open_picker(&ctx, &mut panel, &shared);
    assert_eq!(panel.patch_card.bank, "Funk");
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter().any(|line| line == "BREAK BANKS"),
        "the picker names itself: {text:?}"
    );
    assert!(
        text.iter().any(|line| line == "IMPORT BREAK"),
        "the picker carries the import door: {text:?}"
    );
    assert!(
        text.iter().any(|line| line.contains("BANK: Funk")),
        "the default genre is the first factory bank: {text:?}"
    );
    for brk in FACTORY_BANKS[0].breaks {
        assert!(
            text.iter().any(|line| line == brk.name),
            "the picker lists {}: {text:?}",
            brk.name
        );
    }

    // The genre dropdown lists all nine banks, and choosing one shows that bank's eight breaks.
    let area = card_rect(common::panel(), s);
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(
        panel.patch_card.bank_open,
        "the bank key opens the genre menu"
    );
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    for bank in FACTORY_BANKS {
        assert!(
            text.iter().any(|line| line == bank.name),
            "the dropdown lists {}: {text:?}",
            bank.name
        );
    }
    let menu = bank_menu_rect(area, s);
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, 1).center(),
    );
    assert_eq!(panel.patch_card.bank, "Hip-Hop");
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    for brk in FACTORY_BANKS[1].breaks {
        assert!(
            text.iter().any(|line| line == brk.name),
            "the second bank lists {}: {text:?}",
            brk.name
        );
    }
    for brk in FACTORY_BANKS[0].breaks {
        assert!(
            !text.iter().any(|line| line == brk.name),
            "the first bank's {} is gone after the genre change: {text:?}",
            brk.name
        );
    }
}

#[test]
fn selecting_a_break_loads_it_and_marks_dirty() {
    let data = tempfile::tempdir().unwrap();
    let (seed_bank, seed) = a_seed_break();
    let seed_index = FACTORY_BANKS
        .iter()
        .find(|bank| bank.name == seed_bank)
        .and_then(|bank| bank.breaks.iter().position(|brk| brk.name == seed.name))
        .expect("the seed break is in its bank");

    let (mut panel, shared) = a_chopper();
    let ctx = Context::default();
    let s = scale(screen());
    open_picker(&ctx, &mut panel, &shared);
    panel.patch_card.bank = seed_bank.to_string();
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    let area = card_rect(common::panel(), s);
    let rows = card_rows(area, s);
    click(&ctx, &mut panel, &shared, rows.rows[seed_index].center());
    assert!(!panel.patch_card.open, "picking a break closes the picker");
    let (bank, name) = match panel.device_request.clone() {
        Some(Request::SetChopperBreak { bank, name }) => (bank, name),
        other => panic!("a picked break asks for SetChopperBreak, got {other:?}"),
    };
    assert_eq!(bank, seed_bank);
    assert_eq!(name, seed.name);

    // Main answers the request with the shared load path: the same function the live test calls.
    panel.dirty = false;
    let loaded = break_picker::land_break(&mut panel, &shared, &bank, &name, RATE, data.path())
        .expect("the seed break loads");
    assert_eq!(loaded, name);
    let brk = shared.chopper_break();
    assert_eq!(brk.name, name);
    assert!(!brk.sample.is_empty(), "the break decoded");
    let loudest = brk
        .sample
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    assert!(
        (loudest - CEILING).abs() < 1e-3,
        "the factory break is normalised to CEILING: peak {loudest}"
    );
    let duration = brk.sample.len() as f32 / RATE;
    let (start, end) = persist::resolve_chopper_markers(seed.bar_start, seed.bar_end, duration);
    assert!(
        (brk.bar_start - start).abs() < 1e-4 && (brk.bar_end - end).abs() < 1e-4,
        "the break's markers come from the table: {}..{}",
        brk.bar_start,
        brk.bar_end
    );
    assert_eq!(
        shared.pattern().grid,
        seed.default_grid,
        "the break's default grid is applied"
    );
    assert!(panel.dirty, "selecting a break marks the session unsaved");

    // The factory break is read-only: nothing was written into the player's breaks store.
    assert!(
        persist::list_breaks(data.path()).is_empty(),
        "selecting a factory break writes no user break"
    );
    // The saved name reloads without a user copy: it resolves back to the bundled bytes.
    let reloaded = persist::load_break(&name, RATE, data.path())
        .expect("the saved name reloads from the bundle");
    assert_eq!(
        reloaded.len(),
        brk.sample.len(),
        "the saved name decodes to the bundled break again"
    );

    // A factory break asked for under the wrong bank is refused without touching the loaded break.
    let other_bank = FACTORY_BANKS
        .iter()
        .map(|bank| bank.name)
        .find(|bank| *bank != seed_bank && *bank != break_banks::USER_BANK_KEY)
        .expect("a second factory bank exists");
    panel.dirty = false;
    assert!(
        break_picker::land_break(&mut panel, &shared, other_bank, &name, RATE, data.path())
            .is_err(),
        "a factory break under the wrong bank is refused"
    );
    assert_eq!(shared.chopper_break().name, name, "the old break stands");
    assert!(!panel.dirty, "a refused pick writes nothing");
}

#[test]
fn factory_banks_are_read_only() {
    let data = tempfile::tempdir().unwrap();
    let source_dir = tempfile::tempdir().unwrap();
    let (seed_bank, seed) = a_seed_break();
    let seed_name = seed.name;

    // Only the pairs the table names resolve, and an unknown genre or break answers none.
    assert!(factory_break_bytes("Funk", "not-a-break").is_none());
    assert!(factory_break_bytes("NotAGenre", seed_name).is_none());
    let before = factory_break_bytes(seed_bank, seed_name).expect("the seed WAV is bundled");
    assert!(before.starts_with(b"RIFF"), "the bundled break is a WAV");

    // Selecting a factory break writes nothing into the store and leaves the bundled bytes alone.
    let (mut panel, shared) = a_chopper();
    break_picker::land_break(&mut panel, &shared, seed_bank, seed_name, RATE, data.path())
        .expect("the seed break loads");
    assert!(persist::list_breaks(data.path()).is_empty());
    let factory_len = shared.chopper_break().sample.len();
    assert_eq!(
        factory_break_bytes(seed_bank, seed_name).map(<[u8]>::len),
        Some(before.len()),
        "the bundled WAV is the same bytes after a selection"
    );

    // A user's WAV named after a factory break lands beside it, never on top of it.
    let source = source_dir.path().join(format!("{seed_name}.wav"));
    a_wav(&source, 330.0, 0.25);
    let (landed, _) = persist::import_break(&source, seed_name, RATE, data.path())
        .expect("a user break with a factory name imports");
    assert_eq!(
        landed,
        format!("{seed_name}-2"),
        "a user break lands beside the factory name"
    );
    let user_len = persist::load_break(&landed, RATE, data.path())
        .expect("the user copy loads")
        .len();
    let factory_now =
        persist::load_break(seed_name, RATE, data.path()).expect("the factory break still loads");
    assert_eq!(
        factory_now.len(),
        factory_len,
        "the factory name still plays the bundled break, not the user's file"
    );
    assert_ne!(
        user_len,
        factory_now.len(),
        "the user's break has its own audio"
    );

    // A file dropped straight into the store under a factory name cannot shadow the bundled break either.
    let planted = persist::break_path(data.path(), seed_name).expect("a factory name has a path");
    std::fs::write(&planted, wav::encode(&vec![0.1f32; 4_800], RATE)).unwrap();
    let still_factory = persist::load_break(seed_name, RATE, data.path())
        .expect("the factory name resolves past the planted file");
    assert_eq!(
        still_factory.len(),
        factory_len,
        "a factory name is reserved: it resolves to the bundle"
    );
    assert_eq!(
        persist::list_breaks(data.path()),
        vec![landed.clone()],
        "the user bank lists the user's break, never a factory name"
    );

    // The factory table itself is untouched, and the picker lists the user break after the nine genre banks.
    assert_eq!(FACTORY_BANKS.len(), 9);
    for bank in FACTORY_BANKS {
        assert_eq!(bank.breaks.len(), 8);
    }
    let listed = break_banks::banks(std::slice::from_ref(&landed));
    assert_eq!(listed.len(), 10);
    assert_eq!(listed[9].key, break_banks::USER_BANK_KEY);
    assert_eq!(listed[9].title, break_banks::USER_BANK_TITLE);
    assert_eq!(listed[9].voices, vec![landed]);
}

#[test]
fn a_user_break_lands_beside_a_taken_name() {
    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let first = source_dir.path().join("my-break.wav");
    a_wav(&first, 220.0, 0.5);
    let (name, _) =
        persist::import_break(&first, "my-break", RATE, data.path()).expect("a user break imports");
    assert_eq!(name, "my-break");

    // The same audio again reuses the stored copy; different audio under the same stem lands beside it.
    let (same, _) = persist::import_break(&first, "my-break", RATE, data.path())
        .expect("the same file imports again");
    assert_eq!(same, "my-break");
    let other = source_dir.path().join("other").join("my-break.wav");
    a_wav(&other, 330.0, 0.25);
    let (second, _) = persist::import_break(&other, "my-break", RATE, data.path())
        .expect("different audio under a taken name imports");
    assert_eq!(second, "my-break-2");
    assert_eq!(
        persist::list_breaks(data.path()),
        vec!["my-break".to_string(), "my-break-2".to_string()]
    );

    // The picker lists the factory banks first, then the player's breaks as the last bank.
    let user = persist::list_breaks(data.path());
    let listed = break_banks::banks(&user);
    assert_eq!(listed.len(), 10);
    for (bank, patch_bank) in FACTORY_BANKS.iter().zip(&listed[..9]) {
        assert_eq!(patch_bank.key, bank.name);
    }
    assert_eq!(listed[9].key, break_banks::USER_BANK_KEY);
    assert_eq!(listed[9].title, break_banks::USER_BANK_TITLE);
    assert_eq!(listed[9].voices, vec!["my-break", "my-break-2"]);

    // The live picker on the user bank: its rows are the player's breaks, and a pick answers a request.
    let (mut panel, shared) = a_chopper();
    panel.patch_card.banks = listed;
    panel.patch_card.bank = break_banks::USER_BANK_KEY.to_string();
    panel.patch_card.open = true;
    let ctx = Context::default();
    let s = scale(screen());
    let area = card_rect(common::panel(), s);
    let rows = card_rows(area, s);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let frame = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&frame);
    assert!(
        text.iter()
            .any(|line| line.contains(break_banks::USER_BANK_TITLE)),
        "the user bank is named on the card: {text:?}"
    );
    assert!(text.iter().any(|line| line == "my-break"));
    assert!(text.iter().any(|line| line == "my-break-2"));
    panel.device_request = None;
    panel.dirty = false;
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    let (bank, picked) = match panel.device_request.clone() {
        Some(Request::SetChopperBreak { bank, name }) => (bank, name),
        other => panic!("a picked user break asks for SetChopperBreak, got {other:?}"),
    };
    assert_eq!(bank, break_banks::USER_BANK_KEY);
    assert_eq!(picked, "my-break-2");

    // The load path publishes the stored break and marks the session unsaved.
    let loaded = break_picker::land_break(&mut panel, &shared, &bank, &picked, RATE, data.path())
        .expect("the user break loads");
    assert_eq!(loaded, "my-break-2");
    let brk = shared.chopper_break();
    assert_eq!(brk.name, "my-break-2");
    assert_eq!(brk.sample.len(), (0.25 * RATE) as usize);
    let loudest = brk
        .sample
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    assert!(
        (loudest - CEILING).abs() < 1e-3,
        "the stored user break is normalised: peak {loudest}"
    );
    let duration = brk.sample.len() as f32 / RATE;
    assert!(
        brk.bar_start.abs() < 1e-4 && (brk.bar_end - duration).abs() < 1e-3,
        "a user break spans the whole sample: {}..{}",
        brk.bar_start,
        brk.bar_end
    );
    assert!(
        panel.dirty,
        "selecting a user break marks the session unsaved"
    );
    assert_eq!(
        persist::list_breaks(data.path()),
        vec!["my-break".to_string(), "my-break-2".to_string()],
        "loading a user break does not duplicate it in the store"
    );
}
