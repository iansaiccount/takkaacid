//! The sample browser modal, driven through real egui frames: the listing it draws, folder navigation, the preview it
//! publishes, and the two keys that leave it.

mod common;

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout;
use acid_app::ui::sample_browser;
use acid_app::wav;
use common::{click_in, design_screen, painted_text, run_frame};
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
    let rows = sample_browser::rows(l.panel, s, dir.path());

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
    let rows = sample_browser::rows(l.panel, s, dir.path());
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

    let rows = sample_browser::rows(l.panel, s, &sub);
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
    let rows = sample_browser::rows(l.panel, s, dir.path());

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
