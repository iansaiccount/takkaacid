//! The sample browser: a modal that lists one directory's audio files and folders, loops the selected file through the
//! output, and hands the chosen path back to the door that opened it.
//!
//! The card is a ledger in the repo's sense rather than a file dialog: `draw` paints and asks, and [`service`] is the
//! path-function half `main` runs once a frame — it reads the folder into the listing and decodes the selected file
//! through [`crate::decoder::decode_any_full`], publishing it as `GlobalMix`'s preview. Keeping the disk reads out of `draw`
//! is why a test can drive the modal through real egui frames and still exercise the real listing and decode.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Pos2, Rect, Ui};

use crate::normalise::Normalise;

use super::banks::{CARD_GAP, CARD_PADDING, CARD_ROW};
use super::{PanelState, SampleDoor, modal, text, theme, transport};

/// How tall the header is above the first row: the title line and the padding under it.
const HEADER: f32 = 20.0;
/// The footer keys' width, in design pixels.
const KEY_WIDTH: f32 = 80.0;
/// The normalise key's width, in design pixels.
const NORMALISE_WIDTH: f32 = 116.0;
/// The left sidebar's width, in design pixels.
const SIDEBAR_WIDTH: f32 = 150.0;
/// The gap between the sidebar and the file listing, in design pixels.
const COLUMN_GAP: f32 = 8.0;
/// The entry and sidebar names' font size at 1× scale: the card's readable text size, not the small scaled key legend.
pub const ENTRY_FONT_SIZE: f32 = 12.0;

/// Whether an entry is a folder to walk into or a file to audition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Folder,
    File,
}

/// One row of the listing: a folder or one of the decoder's audio files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The name alone, as the row prints it.
    pub name: String,
    /// The full path the row stands for.
    pub path: PathBuf,
    /// A folder navigates when chosen; a file previews.
    pub kind: EntryKind,
}

/// One quick-start point in the browser's left sidebar: a named folder a click navigates to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The sidebar key's caption.
    pub label: &'static str,
    /// The folder the key navigates to.
    pub path: PathBuf,
}

/// The browser's state, owned by the panel: where it is looking, what `main` read there, which row is selected, and the
/// file `LOAD` handed back.
///
/// `main` fills `entries` whenever `refresh` is set, so the card itself never touches the disk. `preview_request` is the
/// file whose decode and publish `main` owes the card; `loaded` is the door's answer, taken by the handler for whichever
/// door opened it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Browser {
    /// Whether the modal is showing.
    pub open: bool,
    /// The level the chosen file lands at: `STD` or `MAX`, kept for `main` after the browser closes.
    pub normalise: Normalise,
    /// The directory being listed.
    pub dir: PathBuf,
    /// The sidebar's quick-start points, read when the browser opens or refreshes.
    pub starts: Vec<Start>,
    /// The folder's rows: folders first, then the decoder's audio files, each sorted by name.
    pub entries: Vec<Entry>,
    /// Which entry of `entries` is selected, if one is.
    pub selected: Option<usize>,
    /// Set when `entries` must be re-read — opening and every navigation. `main` clears it after reading.
    pub refresh: bool,
    /// The file whose preview `main` should decode and publish, if any.
    pub preview_request: Option<PathBuf>,
    /// The file `LOAD` handed back to the door that opened the browser; `main` takes it.
    pub loaded: Option<PathBuf>,
    /// The first visible row of the scrolling entry window.
    pub scroll: usize,
}

/// One rect per drawn row, in painting order: the sidebar's start points, the parent row when there is one, the visible
/// entry slots, and the footer keys.
///
/// A test clicks the same place the card draws.
pub struct Rows {
    /// The sidebar's quick-start keys, one per [`Start`].
    pub sidebar: Vec<Rect>,
    /// The `..` row, when the directory is not the filesystem root.
    pub parent: Option<Rect>,
    /// The entry window: one slot per visible row, whatever the listing's length.
    pub entries: Vec<Rect>,
    pub load: Rect,
    /// The normalise key, drawn only for a door that offers it.
    pub normalise: Rect,
    pub cancel: Rect,
}

/// The card's rect inside `panel`: the whole panel less its margin, like the kit browser it is a sibling of.
pub fn card_rect(panel: Rect, s: f32) -> Rect {
    panel.shrink(theme::MARGIN * s)
}

/// Lay the card out for `dir` with `starts` in its sidebar. The parent row is reserved above the scrolling entry window
/// when the directory has a parent, so `..` stays at the top of the list and never scrolls away.
pub fn rows(panel: Rect, s: f32, dir: &Path, starts: &[Start]) -> Rows {
    let card = card_rect(panel, s);
    let left = card.left() + CARD_PADDING * s;
    let width = card.width() - CARD_PADDING * 2.0 * s;
    let top = card.top() + (CARD_PADDING + HEADER) * s;
    let foot = card.bottom() - CARD_PADDING * s - CARD_ROW * s;
    let step = (CARD_ROW + CARD_GAP) * s;
    let sidebar = (0..starts.len())
        .map(|slot| {
            Rect::from_min_size(
                Pos2::new(left, top + slot as f32 * step),
                egui::vec2(SIDEBAR_WIDTH * s, CARD_ROW * s),
            )
        })
        .collect();
    let list_left = left + (SIDEBAR_WIDTH + COLUMN_GAP) * s;
    let list_width = width - (SIDEBAR_WIDTH + COLUMN_GAP) * s;
    let parent = dir.parent().map(|_| {
        Rect::from_min_size(
            Pos2::new(list_left, top),
            egui::vec2(list_width, CARD_ROW * s),
        )
    });
    let entries_top = top + if parent.is_some() { step } else { 0.0 };
    let fits = ((foot - entries_top) / step).floor().max(1.0) as usize;
    let entries = (0..fits)
        .map(|slot| {
            Rect::from_min_size(
                Pos2::new(list_left, entries_top + slot as f32 * step),
                egui::vec2(list_width, CARD_ROW * s),
            )
        })
        .collect();
    let load = Rect::from_min_size(
        Pos2::new(list_left, foot),
        egui::vec2(KEY_WIDTH * s, CARD_ROW * s),
    );
    let normalise = Rect::from_min_size(
        Pos2::new(load.right() + CARD_PADDING * s, foot),
        egui::vec2(NORMALISE_WIDTH * s, CARD_ROW * s),
    );
    let cancel = Rect::from_min_size(
        Pos2::new(card.right() - CARD_PADDING * s - KEY_WIDTH * s, foot),
        egui::vec2(KEY_WIDTH * s, CARD_ROW * s),
    );
    Rows {
        sidebar,
        parent,
        entries,
        load,
        normalise,
        cancel,
    }
}

/// The font the browser's entry names and sidebar keys are drawn at: the card's readable size, not the small scaled key
/// legend a row of short transport captions gets.
pub fn entry_font(s: f32) -> egui::FontId {
    theme::legend(ENTRY_FONT_SIZE * s)
}

/// The sidebar's quick-start points from explicit roots: the home folder and the data directory always, plus the
/// vocoder and patches stores when they exist under `data`.
pub fn start_points(home: Option<&Path>, data: &Path) -> Vec<Start> {
    let mut points = Vec::new();
    if let Some(home) = home {
        points.push(Start {
            label: "HOME",
            path: home.to_path_buf(),
        });
    }
    points.push(Start {
        label: "DATA",
        path: data.to_path_buf(),
    });
    let vocoder = crate::persist::vocoder_samples_dir(data);
    if vocoder.is_dir() {
        points.push(Start {
            label: "VOCODER",
            path: vocoder,
        });
    }
    let patches = data.join(crate::persist::PATCHES_DIR);
    if patches.is_dir() {
        points.push(Start {
            label: "PATCHES",
            path: patches,
        });
    }
    points
}

/// The sidebar's quick-start points for this run, from the app's own home and data roots.
pub fn quick_starts() -> Vec<Start> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = crate::persist::data_dir();
    start_points(home.as_deref(), &data)
}

/// Open the browser on `dir`, putting every other card away and starting with silence and nothing selected.
pub fn open(state: &mut PanelState, dir: PathBuf) {
    state.put_cards_away();
    state.global.set_preview(None);
    state.sample_browser = Browser {
        open: true,
        dir,
        starts: quick_starts(),
        refresh: true,
        ..Browser::default()
    };
}

/// Close the browser and silence its preview. The `loaded` path `LOAD` put there is kept, because the door that opened
/// the browser reads it after the card has gone; `open` starts a fresh browser and forgets it.
pub fn close(state: &mut PanelState) {
    let was_open = state.sample_browser.open;
    let mut browser = std::mem::take(&mut state.sample_browser);
    browser.open = false;
    browser.dir.clear();
    browser.starts.clear();
    browser.entries.clear();
    browser.selected = None;
    browser.scroll = 0;
    browser.refresh = false;
    browser.preview_request = None;
    state.sample_browser = browser;
    if was_open {
        state.global.set_preview(None);
    }
}

/// The browser's path-function half, called from `main` once a frame: read `dir` into `entries` when `refresh` is set,
/// and decode and publish the selected file's preview at `rate`.
///
/// The decode is [`crate::decoder::decode_any_full`] — the uncapped door, so a long file can be auditioned past the
/// sampler's 21.8 s cap — and a file that will not decode is a notice and silence rather than a stale preview. `rate` is
/// `None` before an audio device is open; the listing is still read, but nothing can be decoded at an unknown rate.
pub fn service(state: &mut PanelState, rate: Option<f32>) {
    if !state.sample_browser.open {
        return;
    }
    if std::mem::take(&mut state.sample_browser.refresh) {
        state.sample_browser.starts = quick_starts();
        let dir = state.sample_browser.dir.clone();
        match list_entries(&dir) {
            Ok(entries) => state.sample_browser.entries = entries,
            Err(error) => {
                state.sample_browser.entries.clear();
                state.notify(format!("could not read {}: {error}", dir.display()));
            }
        }
        state.sample_browser.selected = None;
        state.sample_browser.scroll = 0;
    }
    let Some(path) = state.sample_browser.preview_request.take() else {
        return;
    };
    let Some(rate) = rate else {
        state.global.set_preview(None);
        state.notify("the stream is not open yet".to_string());
        return;
    };
    let decoded = std::fs::read(&path)
        .map_err(|_| crate::decoder::DecodeError::Unknown)
        .and_then(|bytes| crate::decoder::decode_any_full(&bytes, rate));
    match decoded {
        Ok(sample) => state.global.set_preview(Some(sample)),
        Err(error) => {
            state.global.set_preview(None);
            let file = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            state.notify(format!("could not preview {file}: {error}"));
        }
    }
}

/// Read one directory into rows: folders first, then the files whose extension is in the decoder's
/// [`Container::ALL`](crate::decoder::Container::ALL), each group sorted by name.
fn list_entries(dir: &Path) -> Result<Vec<Entry>, std::io::Error> {
    let items = std::fs::read_dir(dir)?;
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for item in items.filter_map(Result::ok) {
        let path = item.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let entry = Entry {
            name: name.to_string(),
            path,
            kind: EntryKind::File,
        };
        if entry.path.is_dir() {
            folders.push(Entry {
                kind: EntryKind::Folder,
                ..entry
            });
        } else if is_audio(&entry.path) {
            files.push(entry);
        }
    }
    folders.sort_by(|a, b| name_order(&a.name, &b.name));
    files.sort_by(|a, b| name_order(&a.name, &b.name));
    folders.extend(files);
    Ok(folders)
}

/// Folders and files sort by name, case-insensitively, with the original spelling breaking a tie so the order is total.
fn name_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

/// Whether `path` carries one of the decoder's container extensions, case-insensitively — the same sibling list the file
/// dialog's filter is built from, so the browser can never offer a format the decoder would not read.
fn is_audio(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|name| name.to_str()) else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();
    crate::decoder::Container::ALL
        .iter()
        .any(|container| container.extension() == extension)
}

/// Walk into `dir`: forget the old listing and selection, ask `main` to read the new folder, and silence the preview.
fn enter(state: &mut PanelState, dir: PathBuf) {
    state.global.set_preview(None);
    let browser = &mut state.sample_browser;
    browser.dir = dir;
    browser.entries.clear();
    browser.selected = None;
    browser.scroll = 0;
    browser.refresh = true;
    browser.preview_request = None;
}

/// Paint the modal and apply whatever the player clicked. The shield is registered before the card's controls so a row
/// or a key wins the hit-test and a click anywhere else dismisses.
pub fn draw(ui: &mut Ui, state: &mut PanelState, panel: Rect, s: f32) {
    if !state.sample_browser.open {
        return;
    }
    let dir = state.sample_browser.dir.clone();
    let starts = state.sample_browser.starts.clone();
    let area = card_rect(panel, s);
    let rows = rows(panel, s, &dir, &starts);
    let shield = modal::shield(ui, ui.max_rect(), "sample-browser-shield");
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            Pos2::new(
                area.left() + CARD_PADDING * s,
                area.top() + CARD_PADDING * s,
            ),
            Align2::LEFT_TOP,
            "CHOOSE A SAMPLE",
            theme::legend(13.0 * s),
            theme::BLACK.silkscreen,
        );
        let font = theme::legend(10.0 * s);
        let room = (area.width() - 2.0 * CARD_PADDING * s) * 0.6;
        let at = text::fit(painter, &dir.display().to_string(), font.clone(), room);
        painter.text(
            Pos2::new(
                area.right() - CARD_PADDING * s,
                area.top() + (CARD_PADDING + 2.0) * s,
            ),
            Align2::RIGHT_TOP,
            at,
            font,
            theme::BLACK.silkscreen_dim,
        );
    }

    let entries = state.sample_browser.entries.clone();
    let selected = state.sample_browser.selected;
    let fits = rows.entries.len();
    let last = entries.len().saturating_sub(fits);
    state.sample_browser.scroll = state.sample_browser.scroll.min(last);
    if ui.rect_contains_pointer(area) {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let step: isize = if wheel > 0.0 { -1 } else { 1 };
            state.sample_browser.scroll =
                (state.sample_browser.scroll as isize + step).clamp(0, last as isize) as usize;
        }
    }
    let first = state.sample_browser.scroll;

    let mut start_picked: Option<PathBuf> = None;
    for (slot, start) in starts.iter().enumerate() {
        let Some(rect) = rows.sidebar.get(slot).copied() else {
            break;
        };
        let font = entry_font(s);
        let label = text::fit(
            ui.painter(),
            start.label,
            font.clone(),
            rect.width() - 8.0 * s,
        );
        let key = transport::card_button_at_font(
            ui,
            &format!("sample-browser-start-{slot}"),
            rect,
            &label,
            font,
            start.path == dir,
        );
        if key.clicked() {
            start_picked = Some(start.path.clone());
        }
    }

    let parent_clicked = rows
        .parent
        .map(|rect| {
            let font = entry_font(s);
            transport::card_button_at_font(ui, "sample-browser-parent", rect, "..", font, false)
                .clicked()
        })
        .unwrap_or(false);

    let mut picked: Option<usize> = None;
    for (slot, rect) in rows.entries.iter().enumerate() {
        let Some(index) = first.checked_add(slot) else {
            break;
        };
        let Some(entry) = entries.get(index) else {
            break;
        };
        // A folder wears a trailing slash so a row says what a click will do before it is clicked; ASCII, and the one
        // mark the decoder's own extensions cannot put on a name.
        let label = match entry.kind {
            EntryKind::Folder => format!("{}/", entry.name),
            EntryKind::File => entry.name.clone(),
        };
        let font = entry_font(s);
        let label = text::fit(ui.painter(), &label, font.clone(), rect.width() - 8.0 * s);
        let key = transport::card_button_at_font(
            ui,
            &format!("sample-browser-entry-{index}"),
            *rect,
            &label,
            font,
            selected == Some(index),
        );
        if key.clicked() {
            picked = Some(index);
        }
    }

    let selected_entry = selected.and_then(|index| entries.get(index));
    let selected_file = selected_entry.filter(|entry| entry.kind == EntryKind::File);
    let load = transport::card_button(
        ui,
        "sample-browser-load",
        rows.load,
        "LOAD",
        selected_file.is_some(),
    );
    let offered = state
        .sample_door
        .as_ref()
        .is_some_and(SampleDoor::offers_normalise);
    if offered {
        let mode = state.sample_browser.normalise;
        let key = transport::card_button_at_font(
            ui,
            "sample-browser-normalise",
            rows.normalise,
            &format!("NORM: {}", mode.label()),
            entry_font(s),
            matches!(mode, Normalise::Max),
        );
        if key.clicked() {
            state.sample_browser.normalise = match mode {
                Normalise::Standard => Normalise::Max,
                Normalise::Max => Normalise::Standard,
            };
        }
    }
    let cancel = transport::card_button(ui, "sample-browser-cancel", rows.cancel, "CANCEL", false);
    {
        let painter = ui.painter();
        let font = theme::legend(10.0 * s);
        let label_left = if offered {
            rows.normalise.right()
        } else {
            rows.load.right()
        };
        let room = (rows.cancel.left() - label_left - 2.0 * CARD_PADDING * s).max(0.0);
        let label = match selected_file {
            Some(entry) => format!("SELECTED: {}", entry.name),
            None => "NO FILE SELECTED".to_string(),
        };
        let label = text::fit(painter, &label, font.clone(), room);
        painter.text(
            Pos2::new(label_left + CARD_PADDING * s, rows.load.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            theme::BLACK.silkscreen_dim,
        );
    }

    if cancel.clicked() || shield.clicked() {
        close(state);
        return;
    }
    if load.clicked()
        && let Some(entry) = selected_file
    {
        state.sample_browser.loaded = Some(entry.path.clone());
        close(state);
        return;
    }
    if let Some(path) = start_picked {
        enter(state, path);
        return;
    }
    if parent_clicked && let Some(parent) = dir.parent() {
        enter(state, parent.to_path_buf());
        return;
    }
    if let Some(index) = picked
        && let Some(entry) = entries.get(index)
    {
        match entry.kind {
            EntryKind::Folder => enter(state, entry.path.clone()),
            EntryKind::File => {
                state.sample_browser.selected = Some(index);
                state.sample_browser.preview_request = Some(entry.path.clone());
            }
        }
    }
}
