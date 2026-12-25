//! The sample browser modal, driven through real egui frames: the listing it draws, folder navigation, the preview it
//! publishes, and the two keys that leave it.

mod common;

use acid_app::normalise::Normalise;
use acid_app::persist;
use acid_app::state::SharedState;
use acid_app::ui::layout;
use acid_app::ui::sample_browser;
use acid_app::ui::theme;
use acid_app::ui::{self, PanelState, SampleDoor, SlotTarget};
use acid_app::wav;
use acid_core::vocoder::ModSource;
use common::{
    click_in, design_screen, painted_text, painted_text_colours, painted_text_positions, run_frame,
};
use eframe::egui::{Context, Modifiers};

const RATE: f32 = 44_100.0;

/// A short mono tone for a WAV fixture, at the browser's engine rate.
fn tone() -> Vec<f32> {
    (0..(RATE as usize / 10))
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect()
}

/// A directory with one folder, two audio files in different containers (one upper-case extension) and a file the
/// decoder does not read.
fn library() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("tone.wav"), wav::encode(&tone(), RATE)).unwrap();
    std::fs::write(dir.path().join("Loop.MP3"), b"not decoded until selected").unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"not audio").unwrap();
    dir
}

/// Open the browser on `dir` and let `main`'s half read the folder.
fn open(panel: &mut PanelState, dir: &std::path::Path) {
    panel.open_sample_browser(dir.to_path_buf());
    sample_browser::service(panel, Some(RATE));
}

/// The card's words in painting order: everything after its own title.
fn card_words(words: &[String]) -> Vec<&String> {
    words
        .iter()
        .skip_while(|word| *word != "CHOOSE A SAMPLE")
        .collect()
}

#[test]
fn the_browser_lists_folders_and_audio_files_previews_a_file_and_cancel_clears_it() {
    let dir = library();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());

    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);

    let output = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let words = painted_text(&output);
    let card = card_words(&words);
    assert!(
        card.iter().any(|word| *word == ".."),
        "the parent row is at the top: {card:?}"
    );
    assert!(
        card.iter().any(|word| *word == "sub/"),
        "the folder is listed: {card:?}"
    );
    assert!(
        card.iter().any(|word| *word == "Loop.MP3"),
        "an upper-case extension is a container: {card:?}"
    );
    assert!(
        card.iter().any(|word| *word == "tone.wav"),
        "the WAV is listed: {card:?}"
    );
    assert!(
        !card.iter().any(|word| *word == "notes.txt"),
        "a non-audio file is not offered: {card:?}"
    );
    let at = |needle: &str| card.iter().position(|word| *word == needle);
    assert!(
        at("..") < at("sub/") && at("sub/") < at("Loop.MP3") && at("Loop.MP3") < at("tone.wav"),
        "the parent row first, then folders, then files sorted: {card:?}"
    );

    let tone_index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "tone.wav")
        .expect("tone.wav is in the listing");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[tone_index].center(),
        Modifiers::NONE,
    );
    assert_eq!(panel.sample_browser.selected, Some(tone_index));
    assert!(
        panel.global.preview().is_none(),
        "the file is selected before the decode runs"
    );
    sample_browser::service(&mut panel, Some(RATE));
    let preview = panel
        .global
        .preview()
        .expect("selecting a file publishes a preview");
    assert!(!preview.is_empty(), "the preview is the decoded tone");

    let output = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let words = painted_text(&output);
    assert!(
        words.iter().any(|word| word == "SELECTED: tone.wav"),
        "the card names the selected file: {words:?}"
    );

    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.cancel.center(),
        Modifiers::NONE,
    );
    assert!(!panel.sample_browser.open, "CANCEL closes the modal");
    assert!(
        panel.global.preview().is_none(),
        "and the preview stops with it"
    );
}

#[test]
fn a_missing_directory_notifies_and_shows_no_rows() {
    let root = tempfile::tempdir().unwrap();
    let gone = root.path().join("gone");
    let mut panel = PanelState::default();
    panel.open_sample_browser(gone.clone());
    sample_browser::service(&mut panel, Some(RATE));
    assert!(
        panel.sample_browser.entries.is_empty(),
        "a failed read leaves no rows"
    );
    let notice = panel
        .notice_now(std::time::Instant::now())
        .unwrap_or_default();
    assert!(
        notice.contains("could not read"),
        "the failed read is a notice: {notice:?}"
    );
    assert!(
        notice.contains(&gone.display().to_string()),
        "the notice names the directory: {notice:?}"
    );
    assert!(
        panel.sample_browser.open,
        "the browser stays open on the empty listing"
    );
}

#[test]
fn a_folder_row_walks_in_and_the_parent_row_walks_back_out() {
    let dir = library();
    let sub = dir.path().join("sub");
    std::fs::write(sub.join("inside.wav"), wav::encode(&tone(), RATE)).unwrap();

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);

    // Select a file so the preview is sounding before the folder click silences it.
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);
    let tone_index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "tone.wav")
        .unwrap();
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[tone_index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    assert!(panel.global.preview().is_some());

    let sub_index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "sub")
        .unwrap();
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[sub_index].center(),
        Modifiers::NONE,
    );
    assert_eq!(panel.sample_browser.dir, sub);
    assert!(
        panel.global.preview().is_none(),
        "walking into a folder clears the preview"
    );
    sample_browser::service(&mut panel, Some(RATE));
    let names: Vec<&str> = panel
        .sample_browser
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, vec!["inside.wav"]);

    let rows = sample_browser::rows(l.panel, s, &sub, &panel.sample_browser.starts);
    let parent = rows.parent.expect("a subfolder has a parent row");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        parent.center(),
        Modifiers::NONE,
    );
    assert_eq!(panel.sample_browser.dir, dir.path());
    sample_browser::service(&mut panel, Some(RATE));
    assert!(
        panel
            .sample_browser
            .entries
            .iter()
            .any(|entry| entry.name == "tone.wav")
    );
}

#[test]
fn load_hands_back_the_selected_file_and_clears_the_preview() {
    let dir = library();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);

    let tone_index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "tone.wav")
        .unwrap();
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[tone_index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    assert!(panel.global.preview().is_some());

    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.load.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sample_browser.loaded,
        Some(dir.path().join("tone.wav"))
    );
    assert!(!panel.sample_browser.open, "LOAD closes the modal");
    assert!(
        panel.global.preview().is_none(),
        "and the preview stops with it"
    );
}

#[test]
fn the_sidebar_lists_the_home_and_data_start_points() {
    let dir = library();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    let screen = design_screen();
    let output = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let words = painted_text(&output);
    let card = card_words(&words);
    for label in ["HOME", "DATA"] {
        assert!(
            card.iter().any(|word| *word == label),
            "the sidebar lists the {label} start point: {card:?}"
        );
    }
    let data = persist::data_dir();
    let starts = &panel.sample_browser.starts;
    assert!(
        starts
            .iter()
            .any(|start| start.label == "DATA" && start.path == data),
        "DATA points at the data directory: {starts:?}"
    );
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        assert!(
            starts
                .iter()
                .any(|start| start.label == "HOME" && start.path == home),
            "HOME points at the home folder: {starts:?}"
        );
    }
    if persist::vocoder_samples_dir(&data).is_dir() {
        assert!(
            card.iter().any(|word| *word == "VOCODER"),
            "an existing vocoder store is a start point: {card:?}"
        );
    }
    if persist::patches_dir().is_dir() {
        assert!(
            card.iter().any(|word| *word == "PATCHES"),
            "an existing patches store is a start point: {card:?}"
        );
    }
}

#[test]
fn the_sidebar_adds_the_vocoder_and_patches_stores_only_when_they_exist() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    std::fs::create_dir(&data).unwrap();

    let labels = |starts: &[sample_browser::Start]| -> Vec<&'static str> {
        starts.iter().map(|start| start.label).collect()
    };
    let before = sample_browser::start_points(Some(root.path()), &data);
    assert_eq!(labels(&before), vec!["HOME", "DATA"]);
    assert_eq!(before[0].path, root.path());
    assert_eq!(before[1].path, data);

    std::fs::create_dir_all(persist::vocoder_samples_dir(&data)).unwrap();
    std::fs::create_dir_all(data.join(persist::PATCHES_DIR)).unwrap();
    let after = sample_browser::start_points(Some(root.path()), &data);
    assert_eq!(labels(&after), vec!["HOME", "DATA", "VOCODER", "PATCHES"]);
    assert_eq!(after[2].path, persist::vocoder_samples_dir(&data));
    assert_eq!(after[3].path, data.join(persist::PATCHES_DIR));
}

#[test]
fn clicking_a_sidebar_point_navigates_the_listing_there() {
    let dir = library();
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("away.wav"), wav::encode(&tone(), RATE)).unwrap();

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    // A deterministic sidebar: HOME points at the other folder, DATA at the listing's own folder.
    panel.sample_browser.starts = sample_browser::start_points(Some(other.path()), dir.path());
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);

    // The current directory's key is lit; the other start point is unlit.
    let output = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let colours = painted_text_colours(&output);
    let ink = |label: &str| {
        colours
            .iter()
            .find(|(word, _)| word == label)
            .map(|(_, colour)| *colour)
            .unwrap_or_else(|| panic!("the sidebar paints {label}: {colours:?}"))
    };
    assert_eq!(
        ink("DATA"),
        theme::BLACK.lit_ink,
        "the key for the current directory is lit"
    );
    assert_eq!(
        ink("HOME"),
        theme::BLACK.silkscreen,
        "a start point elsewhere is unlit"
    );

    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.sidebar[0].center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sample_browser.dir,
        other.path(),
        "clicking HOME navigates the listing to the home folder"
    );
    sample_browser::service(&mut panel, Some(RATE));
    let names: Vec<&str> = panel
        .sample_browser
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, vec!["away.wav"]);
}

#[test]
fn the_entry_font_is_the_readable_card_size() {
    let s = layout::scale(design_screen());
    let font = sample_browser::entry_font(s);
    assert!(
        font.size >= 11.0 * s,
        "the entry names are drawn at a readable card size, not the old cramped key legend: {}",
        font.size
    );
}

/// Selecting a file publishes its preview, and the sampler's audition service — which runs after the browser's in the
/// frame's logic — leaves that preview alone; selecting a different file replaces it with the new file's decode.
#[test]
fn selecting_a_file_previews_it_and_the_sampler_audition_leaves_it_alone() {
    let dir = library();
    let other_tone: Vec<f32> = tone().iter().map(|sample| sample * 0.25).collect();
    std::fs::write(dir.path().join("other.wav"), wav::encode(&other_tone, RATE)).unwrap();

    let ctx = Context::default();
    let shared = SharedState::for_kind(acid_app::device::DeviceKind::Sampler);
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);
    let index_of = |panel: &PanelState, name: &str| {
        panel
            .sample_browser
            .entries
            .iter()
            .position(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("{name} is listed"))
    };

    let tone_index = index_of(&panel, "tone.wav");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[tone_index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    let first = panel
        .global
        .preview()
        .expect("the selected file publishes a preview");
    assert!(!first.is_empty(), "the preview is the decoded file");

    // The sampler's audition service runs right after the browser's each frame; with the card down it must not clear
    // the browser's preview.
    acid_app::ui::sampler_panel::service_preview(&mut panel, &shared, Some(RATE), dir.path());
    let after_frame = panel
        .global
        .preview()
        .expect("the sampler audition service leaves the browser preview alone");
    assert!(
        std::sync::Arc::ptr_eq(&first, &after_frame),
        "and does not republish or clear it"
    );

    let other_index = index_of(&panel, "other.wav");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[other_index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    let second = panel
        .global
        .preview()
        .expect("selecting another file previews that file");
    assert!(!second.is_empty(), "the second preview is non-empty");
    assert!(
        !std::sync::Arc::ptr_eq(&first, &second),
        "the new selection replaced the preview"
    );
    assert!(
        second != first,
        "and the two files decode to different samples"
    );
}

#[test]
fn previewing_a_long_wav_publishes_more_than_the_old_cap() {
    let dir = tempfile::tempdir().unwrap();
    // 30 s at the browser's rate is 1 323 000 samples, past `wav::MAX_SAMPLES` (1 048 576).
    let long: Vec<f32> = (0..(30 * RATE as usize))
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    std::fs::write(dir.path().join("long.wav"), wav::encode(&long, RATE)).unwrap();

    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    open(&mut panel, dir.path());
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);
    let index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "long.wav")
        .expect("long.wav is listed");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[index].center(),
        Modifiers::NONE,
    );
    sample_browser::service(&mut panel, Some(RATE));
    let preview = panel
        .global
        .preview()
        .expect("the long file publishes a preview");
    assert_eq!(preview.len(), 30 * RATE as usize);
    assert!(
        preview.len() > wav::MAX_SAMPLES,
        "the preview is the whole file, not the capped 21.8 s"
    );
}

#[test]
fn the_normalise_key_shows_and_toggles_for_sample_doors() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let doors: [fn(&mut PanelState); 2] = [ui::open_sampler_import, |panel| {
        ui::open_replayer_sample(panel, 1)
    }];
    for open in doors {
        let mut panel = PanelState::default();
        open(&mut panel);
        assert!(
            panel
                .sample_door
                .as_ref()
                .is_some_and(SampleDoor::offers_normalise),
            "a sample door offers the normalise key"
        );
        assert_eq!(panel.sample_browser.normalise, Normalise::Standard);
        let rows = sample_browser::rows(
            l.panel,
            s,
            &panel.sample_browser.dir,
            &panel.sample_browser.starts,
        );

        let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
        let words = painted_text(&frame);
        assert!(
            words.iter().any(|word| word == "NORM: STD"),
            "the key reads NORM: STD at open: {words:?}"
        );

        click_in(
            &ctx,
            screen,
            &mut panel,
            &shared,
            rows.normalise.center(),
            Modifiers::NONE,
        );
        assert_eq!(
            panel.sample_browser.normalise,
            Normalise::Max,
            "one click advances STD to MAX"
        );
        let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
        let words = painted_text(&frame);
        assert!(
            words.iter().any(|word| word == "NORM: MAX"),
            "the key reads NORM: MAX after one click: {words:?}"
        );
        assert!(
            !words.iter().any(|word| word == "NORM: STD"),
            "the old caption is gone: {words:?}"
        );

        click_in(
            &ctx,
            screen,
            &mut panel,
            &shared,
            rows.normalise.center(),
            Modifiers::NONE,
        );
        assert_eq!(
            panel.sample_browser.normalise,
            Normalise::Standard,
            "a second click returns to STD"
        );
        let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
        assert!(
            painted_text(&frame).iter().any(|word| word == "NORM: STD"),
            "the caption returns to NORM: STD"
        );
    }
}

#[test]
fn the_vocoder_door_has_no_normalise_key_and_keeps_its_footer() {
    let dir = library();
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let target = SlotTarget {
        slot: 0,
        global: false,
    };
    ui::open_vocoder_mod(&mut panel, target, ModSource::Sample);
    assert_eq!(panel.sample_door, Some(SampleDoor::Vocoder(target)));
    assert!(
        !panel
            .sample_door
            .as_ref()
            .is_some_and(SampleDoor::offers_normalise),
        "the vocoder door does not offer the normalise key"
    );

    // Point the browser at the fixture folder so a file can be selected and the footer label reads its name.
    panel.sample_browser.dir = dir.path().to_path_buf();
    panel.sample_browser.refresh = true;
    sample_browser::service(&mut panel, Some(RATE));
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let rows = sample_browser::rows(l.panel, s, dir.path(), &panel.sample_browser.starts);
    let tone_index = panel
        .sample_browser
        .entries
        .iter()
        .position(|entry| entry.name == "tone.wav")
        .expect("tone.wav is listed");
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.entries[tone_index].center(),
        Modifiers::NONE,
    );

    let frame = run_frame(&ctx, screen, &mut panel, &shared, vec![]);
    let words = painted_text(&frame);
    assert!(
        !words.iter().any(|word| word.contains("NORM")),
        "the vocoder door never paints the normalise key: {words:?}"
    );
    let positions = painted_text_positions(&frame);
    let (_, label_at) = positions
        .iter()
        .find(|(word, _)| word == "SELECTED: tone.wav")
        .unwrap_or_else(|| panic!("the footer names the selected file: {words:?}"));
    let label_x = label_at.x;
    assert!(
        (label_x - rows.normalise.left()).abs() < 1.0,
        "the SELECTED label still starts beside LOAD, not past a normalise key: {label_x:?} against load {}, normalise {}",
        rows.load.right(),
        rows.normalise.left()
    );

    // The rect the key would occupy holds no key: a click there cannot change the normalise mode.
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.normalise.center(),
        Modifiers::NONE,
    );
    assert_eq!(
        panel.sample_browser.normalise,
        Normalise::Standard,
        "clicking where the key would be changes nothing"
    );
}

#[test]
fn the_normalise_choice_resets_when_the_browser_opens() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let screen = design_screen();
    let l = layout::layout(screen);
    let s = layout::scale(screen);
    let mut panel = PanelState::default();
    ui::open_sampler_import(&mut panel);
    let rows = sample_browser::rows(
        l.panel,
        s,
        &panel.sample_browser.dir,
        &panel.sample_browser.starts,
    );
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.normalise.center(),
        Modifiers::NONE,
    );
    assert_eq!(panel.sample_browser.normalise, Normalise::Max);
    click_in(
        &ctx,
        screen,
        &mut panel,
        &shared,
        rows.cancel.center(),
        Modifiers::NONE,
    );
    assert!(!panel.sample_browser.open, "CANCEL closes the browser");
    assert_eq!(
        panel.sample_browser.normalise,
        Normalise::Max,
        "close keeps the choice for main to read"
    );

    ui::open_replayer_sample(&mut panel, 1);
    assert!(panel.sample_browser.open, "the next door opens the browser");
    assert_eq!(
        panel.sample_browser.normalise,
        Normalise::Standard,
        "a fresh open starts at STD"
    );
}

#[test]
fn the_replayer_sample_door_opens_the_browser_with_its_device_number() {
    let mut panel = PanelState::default();
    acid_app::ui::open_replayer_sample(&mut panel, 3);
    assert!(panel.sample_browser.open, "the door opens the browser");
    assert_eq!(
        panel.sample_door,
        Some(acid_app::ui::SampleDoor::RePlayer(3)),
        "the door remembers the device it was opened for"
    );
    assert!(
        panel.sample_browser.dir.is_dir(),
        "the browser starts on an existing folder: {:?}",
        panel.sample_browser.dir
    );
}
