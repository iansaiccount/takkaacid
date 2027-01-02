use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use acid_app::audio::{self, Rig};
use acid_app::demo;
use acid_app::device;
use acid_app::midi;
use acid_app::normalise::Normalise;
use acid_app::persist;
use acid_app::rack_recall;
use acid_app::song_key::snap_pattern;
use acid_app::state::{self, AudioStatus};
use acid_app::ui as panel_ui;
use acid_core::bank::PatternBank;
use acid_core::pattern::Pattern;

use eframe::egui;

/// What a dirty session needs before quitting or before an action that replaces it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Settle {
    Nothing,
    Save,
    Ask,
}

fn settle_action(dirty: bool, autosave: bool) -> Settle {
    if !dirty {
        Settle::Nothing
    } else if autosave {
        Settle::Save
    } else {
        Settle::Ask
    }
}

/// What the debounce timer should write when its interval has elapsed.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum TimedAction {
    Nothing,
    Save,
    Recovery,
}

fn timed_action(dirty: bool, autosave: bool, refused: bool) -> TimedAction {
    if !dirty {
        TimedAction::Nothing
    } else if autosave && !refused {
        TimedAction::Save
    } else {
        TimedAction::Recovery
    }
}

/// Ask the player whether to save unsaved changes: `Some(true)` saves, `Some(false)` discards, `None` cancels.
fn prompt_save_changes(description: &str) -> Option<bool> {
    match rfd::MessageDialog::new()
        .set_title("Save changes?")
        .set_description(description)
        .set_buttons(rfd::MessageButtons::YesNoCancel)
        .show()
    {
        rfd::MessageDialogResult::Yes => Some(true),
        rfd::MessageDialogResult::No => Some(false),
        rfd::MessageDialogResult::Ok => Some(true),
        _ => None,
    }
}

/// What the quit prompt's answer does: Yes and No close, Cancel leaves the song open.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum CloseSettle {
    Close,
    Stay,
}

fn close_settle(response: Option<bool>) -> CloseSettle {
    if response.is_some() {
        CloseSettle::Close
    } else {
        CloseSettle::Stay
    }
}

fn main() -> eframe::Result {
    // `--midi-map` answers "is it my keyboard or the app?" without opening a window or an audio device: it prints what
    // the app makes of every note number, so a player can compare it with the note they pressed.
    if std::env::args().any(|argument| argument == "--midi-map") {
        print_midi_map();
        return Ok(());
    }
    // Restore the last session. A first run opens on the single-303 starter, under the name a new song starts with, and nothing about it
    // is on disk yet — so the first thing the player sees is a line that plays, and a lamp that says "keep me".
    let dir = persist::data_dir();
    let (opened, recovered) = match persist::load_recovery(&dir) {
        Some(Ok(state)) => {
            let recover = matches!(
                rfd::MessageDialog::new()
                    .set_title("Recover unsaved work?")
                    .set_description(
                        "takka-acid did not close cleanly. Recover the unsaved session?"
                    )
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show(),
                rfd::MessageDialogResult::Yes
            );
            if recover {
                (
                    persist::Opened {
                        state,
                        first_run: false,
                        refused: None,
                    },
                    true,
                )
            } else {
                if let Err(error) = persist::clear_recovery(&dir) {
                    eprintln!("takka-acid: could not clear recovery snapshot: {error}");
                }
                (persist::open(&dir), false)
            }
        }
        Some(Err(error)) => {
            eprintln!("takka-acid: ignoring unreadable recovery snapshot: {error}");
            if let Err(error) = persist::clear_recovery(&dir) {
                eprintln!("takka-acid: could not clear recovery snapshot: {error}");
            }
            (persist::open(&dir), false)
        }
        None => (persist::open(&dir), false),
    };
    let persist::Opened {
        state: saved,
        first_run,
        refused: refused_version,
    } = opened;
    let rack = device::Rack::from_saved(&saved);
    // The MIDI thread reads this to know which bank a pattern controller is pointing into.
    rack.state().set_pattern_index(rack.bank().current());
    // The MIDI inputs the last session had open, if any: a missing port is reported, never swapped for another. A session
    // that saved no name opens the first port the machine reports, filled in on the first probe.
    let midi_enabled: Vec<String> = saved.midi_input.clone().into_iter().collect();
    let song_name = saved.song.clone();
    // Copied out before the closure takes its other fields: a `bool` needs no ceremony to travel.
    let saved_tooltips = saved.tooltips;
    // Saving is manual unless the player turned autosave on, so the switch is carried like the rest.
    let saved_autosave = saved.autosave;
    // Eco sizes the console's delay lines, and they are laid out when the mixer is built — so this is read before the
    // stream opens, and a session opened in eco never allocates the bigger lines at all.
    let saved_eco = saved.eco;
    let eco = Arc::new(std::sync::atomic::AtomicBool::new(saved_eco));
    let eco_for_mixer = Arc::clone(&eco);
    // Every drum machine's kit, by device index: the name is not resolved to samples until there is a running device to say
    // what rate to decode at. *Which* machines want one is `persist`'s answer, because it is a property of the document.
    let saved_kits: Vec<(usize, String)> = persist::wanted_kits(&saved);

    // One mix bus per stream: rebuilt at the device's rate whenever the stream reopens. Every device's engine lives in it, so
    // the rack can add or remove one without the stream noticing.
    let bus = rack.bus();
    let rig = Rig::new(move |sample_rate| {
        // Read at every open, not captured: toggling eco reopens the stream, and the new lines are sized here.
        let eco = eco_for_mixer.load(std::sync::atomic::Ordering::Relaxed);
        let mut mixer =
            audio::mixer::Mixer::new(sample_rate, audio::MAX_BLOCK, Arc::clone(&bus), eco);
        // A stereo bus, written to whatever the device takes: `Opened::spawn` folds it down to one channel if it must.
        Box::new(move |left: &mut [f32], right: &mut [f32]| mixer.render(left, right))
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(panel_ui::theme::WINDOW_SIZE)
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "takka-acid",
        options,
        Box::new(move |_cc| {
            let mut panel = panel_ui::PanelState {
                pattern: rack.state().pattern(),
                // The saved session may have been left on another pattern, so the display starts from the bank.
                pattern_id: PatternBank::id_of(rack.bank().current()),
                // The song the last session was working on, if it had a name.
                songs: panel_ui::SongState {
                    name: song_name.clone(),
                    // The file it was saved as, so the first SAVE after a restart keeps it instead of writing `Name (2)`. Only
                    // when that file is still there: a demo's or a `NEW` song's name is not a file, and claiming one would have
                    // the next save write over a song the player had under that name.
                    file: persist::session_song_file(&dir, song_name.as_deref()),
                    ..panel_ui::SongState::default()
                },
                // A first run or a recovered crash has nothing on disk, so the lamp says "keep me" until the player does.
                dirty: first_run || recovered,
                // The hover-help switch the last session was left with.
                tooltips: saved_tooltips,
                autosave: saved_autosave,
                eco: saved_eco,
                performance: rack.performance_arc(),
                ..Default::default()
            };
            // A newer file was refused: say which version, on the status line, where a notice lives.
            if let Some(version) = refused_version {
                panel.notify(persist::refusal_notice(version));
            }
            if recovered {
                panel.notify("RECOVERED UNSAVED SESSION");
            }
            // The MIDI side takes the two cells it needs before the rack moves into the app: a router writes the tempo cell
            // and loads the published bus, and never sees the rack itself.
            let tempo_cell = rack.tempo_cell();
            let midi_bus = rack.bus();
            Ok(Box::new(TakkaApp {
                rig,
                eco,
                rack,
                panel,
                autosave: persist::Autosave::new(),
                refused_version,
                settings_was_open: false,
                card_filled: None,
                midi: Midi::new(midi_enabled, tempo_cell, midi_bus),
                pending_patterns: Default::default(),
                last_positions: Default::default(),
                kit_rate: None,
                kit_wanted: saved_kits,
                patches_migrated: false,
                patch_draft: None,
                clipboard: arboard::Clipboard::new().ok(),
                clipboard_checked: None,
                song_sync: acid_app::song::SongSync::new(),
                record: acid_app::record::Controller::new(),
                repeat_random: acid_app::repeat_random::Runner::new(),
                song_edit: acid_app::song_edit::SongEdit::new(),
                quit_settled: false,
            }))
        }),
    )
}

/// The device index a performance request scope names, resolved by its stable number. `Focused` uses the primary
/// automation device (the first automation lock, else the selected device), not an index, so a removed device cannot
/// shift the answer; fanned-out continuous and button mappings do not fan requests out.
fn request_device_index(
    rack: &device::Rack,
    scope: midi::performance::DeviceScope,
) -> Option<usize> {
    let number = match scope {
        midi::performance::DeviceScope::Focused => rack.performance().automation_device(),
        midi::performance::DeviceScope::Device(number) => number,
    };
    rack.devices()
        .iter()
        .position(|device| device.number == number)
}

/// Move the manual tempo for a nudge when the Tempo lane permits it, marking the session unsaved when it writes.
///
/// The deck's stepper, the keyboard shortcut and the performance keys all arrive here, so a refused nudge leaves the
/// manual BPM and `panel.dirty` untouched on every path.
fn apply_tempo_nudge(rack: &mut device::Rack, panel: &mut panel_ui::PanelState, direction: i8) {
    if panel_ui::transport::tempo_nudge_editable(rack, panel) {
        panel.dirty |= panel_ui::transport::apply_nudge(rack, direction);
    }
}

/// Apply the one-shot performance requests to the rack and panel. Answers whether the selected device changed, so the
/// caller can adopt that device's editor and pattern. Kept free so the request drain can be tested without an audio
/// device, a window or the MIDI roster.
fn apply_performance_requests(
    rack: &mut device::Rack,
    panel: &mut panel_ui::PanelState,
    requests: midi::performance::Requests,
) -> bool {
    let mut switched = false;
    if requests.play {
        rack.set_transport(acid_app::device::Transport::Playing);
    }
    if requests.pause && !panel_ui::transport::pause(rack) {
        panel.notify(panel_ui::transport::NOTHING_TO_PAUSE);
    }
    if requests.stop {
        panel_ui::transport::stop(rack);
    }
    if requests.panic {
        rack.panic();
        panel.preview_note = None;
        panel.pending_preview_release = None;
        panel.drum.clear_flash();
        panel.notify("PANIC: STOPPED");
    }
    if requests.tempo_down {
        apply_tempo_nudge(rack, panel, -1);
    }
    if requests.tempo_up {
        apply_tempo_nudge(rack, panel, 1);
    }
    if let Some(slot) = requests.device_slot
        && slot < rack.devices().len()
    {
        if rack.selected() != slot {
            rack.select(slot);
            switched = true;
        } else {
            // Focusing the device already on the panel still leaves RACK in an open timeline; there is no switch for
            // `switched_device` to announce, so the timeline follow happens here.
            sync_timeline_device(panel, rack.device().number);
        }
    }
    if requests.record {
        panel.transport_request = Some(panel_ui::transport::Request::Record);
    }
    if requests.bar_back {
        panel.transport_request = Some(panel_ui::transport::Request::StepBar(-1));
    }
    if requests.bar_forward {
        panel.transport_request = Some(panel_ui::transport::Request::StepBar(1));
    }
    let arm_number = |scope: midi::performance::DeviceScope| {
        let number = match scope {
            midi::performance::DeviceScope::Focused => rack.performance().automation_device(),
            midi::performance::DeviceScope::Device(number) => number,
        };
        rack.devices()
            .iter()
            .any(|device| device.number == number)
            .then_some(number)
    };
    if let Some(scope) = requests.arm_note
        && let Some(number) = arm_number(scope)
    {
        let arms = panel.record.arms_mut(number);
        arms.note = !arms.note;
    }
    if let Some(scope) = requests.arm_auto
        && let Some(number) = arm_number(scope)
    {
        let arms = panel.record.arms_mut(number);
        arms.auto = !arms.auto;
    }
    if let Some(scope) = requests.reverse
        && let Some(index) = request_device_index(rack, scope)
    {
        let state = &rack.devices()[index].state;
        state.set_reversed(!state.is_reversed());
    }
    if let Some(scope) = requests.transpose_up
        && let Some(index) = request_device_index(rack, scope)
    {
        let state = &rack.devices()[index].state;
        state.set_transpose((state.transpose() + 1).clamp(-12, 12));
    }
    if let Some(scope) = requests.transpose_down
        && let Some(index) = request_device_index(rack, scope)
    {
        let state = &rack.devices()[index].state;
        state.set_transpose((state.transpose() - 1).clamp(-12, 12));
    }
    if let Some(effect) = requests.effect {
        rack.performance().set_effect_focus(effect);
    }
    if requests.step_mode {
        panel.step_mode = !panel.step_mode;
    }
    if requests.roll_face {
        let opening = !panel.roll;
        panel.roll = opening;
        if opening {
            panel.mixer = false;
            panel.timeline = false;
        }
        panel.end_roll_session();
    }
    if requests.mix_face {
        let opening = !panel.mixer;
        panel.mixer = opening;
        if opening {
            panel.roll = false;
            panel.timeline = false;
            panel.end_roll_session();
        }
    }
    // Pattern actions resolve their own target device's bank and leave the request on that device, so an unselected
    // machine can switch at its own bar line independently of the panel's selected machine.
    let apply_pattern = |scope: midi::performance::DeviceScope, choice: PatternChoice| {
        let Some(index) = request_device_index(rack, scope) else {
            return;
        };
        let current = rack.devices()[index].bank.current();
        let bank_start =
            current / acid_core::bank::PATTERNS_PER_BANK * acid_core::bank::PATTERNS_PER_BANK;
        let slot = current % acid_core::bank::PATTERNS_PER_BANK;
        let absolute = match choice {
            PatternChoice::Slot(slot) => bank_start + slot % acid_core::bank::PATTERNS_PER_BANK,
            PatternChoice::Next => bank_start + (slot + 1) % acid_core::bank::PATTERNS_PER_BANK,
            PatternChoice::Prev => {
                let previous = if slot == 0 {
                    acid_core::bank::PATTERNS_PER_BANK - 1
                } else {
                    slot - 1
                };
                bank_start + previous
            }
        };
        rack.devices()[index]
            .state
            .pattern_request
            .store(absolute as i32, std::sync::atomic::Ordering::Relaxed);
    };
    if let Some((scope, slot)) = requests.pattern_slot {
        apply_pattern(scope, PatternChoice::Slot(slot));
    }
    if let Some(scope) = requests.pattern_next {
        apply_pattern(scope, PatternChoice::Next);
    }
    if let Some(scope) = requests.pattern_prev {
        apply_pattern(scope, PatternChoice::Prev);
    }
    if let Some(scope) = requests.randomise
        && let Some(index) = request_device_index(rack, scope)
    {
        apply_randomise(rack, panel, index, roll_seed());
    }
    if let Some(scope) = requests.force_now
        && let Some(index) = request_device_index(rack, scope)
    {
        apply_force_now(rack, panel, index);
    }
    switched
}

enum PatternChoice {
    Slot(usize),
    Next,
    Prev,
}

/// Mirror `pattern` onto the face when the changed device is `selected`, clamping the step border into the bar and
/// disarming CLEAR and any pending step entry. The one place those rules live, shared by every request drain that
/// replaces a device's pattern so they cannot drift.
fn mirror_pattern(panel: &mut panel_ui::PanelState, pattern: &Arc<Pattern>, selected: bool) {
    if !selected {
        return;
    }
    panel.pattern = Arc::clone(pattern);
    panel.selected = panel.selected.min(panel.pattern.len().saturating_sub(1));
    panel_ui::clear::disarm(panel);
    panel_ui::roll::cancel_step_entry(panel);
}

/// Roll a fresh pattern for the device at `index` with `seed`, mirroring and disarming the face when that device is the
/// selected one. Kept free so a test can drive the drain with a chosen seed and no audio device or window.
fn apply_randomise(
    rack: &mut device::Rack,
    panel: &mut panel_ui::PanelState,
    index: usize,
    seed: u64,
) {
    let selected = rack.selected() == index;
    let Some(rolled) = panel_ui::actions::randomise_shared(&rack.devices()[index].state, seed)
    else {
        // A drum machine in SWAP mode reshuffled its mapping: the pattern did not move, so nothing is mirrored or
        // dirtied and an armed CLEAR stays armed.
        return;
    };
    let rolled = Arc::new(rolled);
    rack.devices()[index].state.set_pattern(Arc::clone(&rolled));
    mirror_pattern(panel, &rolled, selected);
    panel.dirty = true;
}

/// Snap every pitch in the pattern of the device at `index` into the song key, mirroring and disarming the face when
/// that device is the selected one. A key `OFF`, a kind with no song key (DRUMS, CHOPPER) or an already in-key pattern
/// is a no-op. Kept free so a test can drive the drain without an audio device or a window.
fn apply_force_now(rack: &mut device::Rack, panel: &mut panel_ui::PanelState, index: usize) {
    if !rack.devices()[index].state.kind.has_song_key() {
        return;
    }
    let Some(key) = rack.song_key() else {
        return;
    };
    let selected = rack.selected() == index;
    let before = *rack.devices()[index].state.pattern();
    let snapped = snap_pattern(before, key);
    if snapped == before {
        return;
    }
    let snapped = Arc::new(snapped);
    rack.devices()[index]
        .state
        .set_pattern(Arc::clone(&snapped));
    mirror_pattern(panel, &snapped, selected);
    panel.dirty = true;
}

/// Transpose each device's pattern by its accumulated learned octave steps, mirroring and disarming the face when the
/// edited machine is the selected one. Kept free so a test can drive the drain without an audio device or a window.
fn apply_octave_deltas(rack: &mut device::Rack, panel: &mut panel_ui::PanelState) {
    let selected_number = rack.device().number;
    let count = rack.devices().len();
    let mut any = false;
    for index in 0..count {
        let Some(device) = rack.device_mut_at(index) else {
            continue;
        };
        let steps = device.state.take_octave_delta();
        if steps == 0 {
            continue;
        }
        let semitones = (steps * 12).clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8;
        let moved = Arc::new(device.state.pattern().transposed(semitones));
        device.state.set_pattern(Arc::clone(&moved));
        device.bank.replace(device.bank.current(), *moved);
        any = true;
        if device.number == selected_number {
            panel.pattern = Arc::clone(&moved);
            panel.selected = panel.selected.min(panel.pattern.len().saturating_sub(1));
            panel_ui::clear::disarm(panel);
        }
    }
    if any {
        panel.dirty = true;
    }
}

/// Apply the MIDI thread's drum dial/filter mailboxes to each device's kit on the UI thread, recording `kit_dirty` for
/// the device that was actually edited (which may not be the selected one).
fn apply_drum_edits(rack: &device::Rack, panel: &mut panel_ui::PanelState) {
    let mut edits = Vec::new();
    for device in rack.devices() {
        let mut dials = Vec::new();
        for dial in acid_app::knobs::Knob::ALL.map(acid_app::drum_dial::Dial::for_knob) {
            if let Some((voice, value)) = device.state.take_drum_dial(dial) {
                dials.push((dial, voice, value));
            }
        }
        let filter = device.state.take_drum_filter();
        if !dials.is_empty() || filter.is_some() {
            edits.push((device.number, Arc::clone(&device.state), dials, filter));
        }
    }
    for (number, state, dials, filter) in edits {
        panel_ui::kits::edit_device(panel, &state, number, |kit| {
            for (dial, voice, value) in dials {
                dial.write(&mut kit.voices[voice.index()], value);
            }
            if let Some((voice, kind)) = filter {
                kit.voices[voice.index()].filter = kind;
            }
        });
    }
}

/// The seed a frame's `REPEAT RANDOM` roll uses: the clock, so each bar's roll differs from the last. A randomiser that
/// repeats is a bug; the seed is a parameter of `repeat_random::Runner::pump` so a test can replay a roll.
fn roll_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(1)
}

/// Apply a change of the eco flag — the panel's own and the one the mixer factory reads — and say whether the stream has to be
/// rebuilt for it.
///
/// Free and pure apart from its two arguments, so a test can hold it: `TakkaApp` cannot be built without an audio device, which is
/// why this decision lived untested in the binary. The caller reopens the stream when this answers `true`, and only then — a song
/// load that carries the flag the session already had must not cost a moment of silence.
fn store_eco(panel: &mut panel_ui::PanelState, flag: &AtomicBool, on: bool) -> bool {
    if panel.eco == on {
        return false;
    }
    panel.eco = on;
    flag.store(on, Ordering::Relaxed);
    true
}

/// Apply a `Request::SetKind`: cancel any patch draft and flush/cancel the song-editing session while the old kind is
/// still on the rack, drop both undo histories, change the slot's kind in place, mark the session and song dirty, spend
/// the bank file, reset the panel's selected face when that device is on the panel, and notice the outcome.
///
/// Kept free so the request drain can be tested without an audio device or a window: `TakkaApp` cannot be built in a
/// test. The card shows the new kind on the next frame, from the rack's refreshed mirror.
#[allow(clippy::too_many_arguments)]
fn apply_set_kind(
    rack: &mut device::Rack,
    panel: &mut panel_ui::PanelState,
    song_edit: &mut acid_app::song_edit::SongEdit,
    record: &mut acid_app::record::Controller,
    song_sync: &mut acid_app::song::SongSync,
    patch_draft: &mut Option<DraftSlot>,
    pending_patterns: &mut std::collections::BTreeMap<usize, usize>,
    index: usize,
    kind: device::DeviceKind,
) {
    let Some(name) = rack.devices().get(index).map(|device| device.name.clone()) else {
        return;
    };
    if let Some(slot) = patch_draft.take()
        && cancel_draft_slot(rack, panel, slot)
    {
        panel.notify("discarded patch changes");
    }
    song_edit.cancel(rack, panel);
    record.reset(panel);
    song_edit.clear_history();
    match rack.change_kind(index, kind) {
        Ok(report) => {
            panel.dirty = true;
            song_sync.mark_dirty();
            panel.songs.bank_file = None;
            if rack.selected() == index {
                panel_ui::pattern_swap::switched(panel, rack.state(), rack.bank());
                rack.performance().set_focus_device(rack.device().number);
                pending_patterns.clear();
            }
            panel.notify(device::kind_change_notice(&name, kind, report));
        }
        Err(device::ChangeKindError::NoSuchDevice) => {}
    }
}

/// Apply a preview note's release on the device that started it, if the machine is still in the rack.
fn release_preview_on(rack: &device::Rack, number: usize, midi: u8) {
    if let Some(device) = rack.devices().iter().find(|device| device.number == number) {
        device.state.notes.release(midi);
    }
}

/// A session written while a patch draft is open must name the folder that exists on disk rather than a provisional
/// rename, so the file it writes is one the next launch can load.
fn name_saved_draft(saved: &mut persist::SavedState, number: usize, folder: &str) {
    for device in &mut saved.devices {
        if device.number == number {
            device.sampler.patch = Some(folder.to_string());
        }
    }
}

/// Keep the edit card's title and SAVE lamp tied to the draft itself: a provisional rename follows the draft's
/// `document.name`, and the lamp mirrors `draft.dirty` so a no-op cannot light SAVE with nothing to write.
fn mirror_draft_card(
    card: &mut Option<panel_ui::sampler_panel::EditState>,
    name: &str,
    draft_dirty: bool,
) {
    if let Some(card) = card.as_mut() {
        card.patch = name.to_string();
        card.dirty = draft_dirty;
    }
}

/// The selected device's patch kind and its folder under `<data>/patches`, when the selected device has patches.
fn selected_patch_folder(rack: &device::Rack) -> Option<(device::DeviceKind, std::path::PathBuf)> {
    let kind = rack.device().kind();
    let dir = acid_app::patch_library::kind_dir(&persist::patches_dir(), kind)?;
    Some((kind, dir))
}

/// Open a draft edit card on patch `name` in `dir` at `rate`: read and compile it, adopt its original on `state`, and
/// open the card clean. `main`'s `open_patch_draft` is the only caller and stores the returned draft slot; the helper is
/// free so the binary's landing path can be tested without an audio device.
fn open_draft_card(
    panel: &mut panel_ui::PanelState,
    state: &acid_app::state::SharedState,
    dir: &std::path::Path,
    name: &str,
    rate: f32,
) -> Result<
    (
        acid_app::patch_library::PatchDraft,
        Arc<acid_core::sampler::Patch>,
    ),
    acid_app::patch_library::ImportError,
> {
    match acid_app::patch_library::open_draft(dir, name, rate) {
        Ok((draft, original)) => {
            state.set_want_patch(Some(name.to_string()));
            state.adopt_patch(Arc::clone(&original));
            panel.reopen_sampler_edit(name, false);
            panel.dirty = true;
            Ok((draft, original))
        }
        Err(error) => Err(error),
    }
}

/// Export a factory patch into a pending copy and open its edit card with the rename field focused on the suggested
/// name. The device keeps wanting the factory patch (the copy is not banked yet) while playing the identical copy, and
/// the returned original is the factory patch CANCEL restores.
fn open_factory_draft_card(
    panel: &mut panel_ui::PanelState,
    state: &acid_app::state::SharedState,
    dir: &std::path::Path,
    factory: &str,
    rate: f32,
) -> Result<
    (
        acid_app::patch_library::PatchDraft,
        Arc<acid_core::sampler::Patch>,
    ),
    acid_app::patch_library::ImportError,
> {
    let draft = acid_app::patch_library::open_factory_draft(dir, factory, rate)?;
    let original = acid_app::sampler_patches::named(factory, rate)
        .ok_or(acid_app::patch_library::ImportError::Missing)?;
    let copy = acid_app::patch_library::draft_patch(&draft, rate);
    state.set_want_patch(Some(factory.to_string()));
    state.adopt_patch(Arc::clone(&copy));
    panel.open_factory_copy_card(&draft.document.name);
    panel.dirty = true;
    Ok((draft, original))
}

/// Discard a draft slot: remove its staged files or pending folder, restore the compiled original and its wanted name
/// on the device when that machine is still in the rack, refresh the bank when a pending copy was discarded, and close
/// the edit card. Answers whether the draft was dirty.
fn cancel_draft_slot(
    rack: &device::Rack,
    panel: &mut panel_ui::PanelState,
    slot: DraftSlot,
) -> bool {
    let was_pending = slot.draft.pending;
    acid_app::patch_library::draft_discard(&slot.draft);
    let dirty = slot.draft.dirty;
    if let Some(device) = rack
        .devices()
        .iter()
        .find(|device| device.number == slot.device)
    {
        device.state.set_want_patch(Some(slot.restore_name.clone()));
        device.state.set_patch(slot.original);
    }
    if let Some(card) = panel.sampler_edit.as_mut() {
        card.preview = None;
    }
    panel.close_edit_card();
    if was_pending {
        panel.sampler_refresh = true;
        panel.patch_card.refresh = true;
    }
    dirty
}

/// Save a draft slot: write the document (and land a renamed or pending folder), refresh the bank and fan a saved
/// copy's name out to the device. A pending copy skips `land_rename` because it had no banked name to rename; after
/// its first save, later renames take the normal path.
fn save_draft_slot(
    rack: &device::Rack,
    panel: &mut panel_ui::PanelState,
    slot: &mut DraftSlot,
    kind: device::DeviceKind,
    dir: &std::path::Path,
    rate: f32,
) -> Result<acid_app::patch_library::SavedDraft, acid_app::patch_library::ImportError> {
    let was_pending = slot.draft.pending;
    let saved = acid_app::patch_library::save_draft(&mut slot.draft, dir, rate)?;
    let renamed = saved.old != saved.name;
    if was_pending {
        panel.sampler_refresh = true;
        panel.patch_card.refresh = true;
        panel.dirty = true;
    } else if renamed {
        let renamed_patch = acid_app::patch_library::RenamedPatch {
            name: saved.name.clone(),
            patch: Arc::clone(&saved.patch),
        };
        let touched =
            acid_app::sampler_patches::land_rename(rack, kind, &saved.old, &renamed_patch);
        panel.sampler_refresh = true;
        if touched > 0 {
            panel.dirty = true;
        }
    }
    if let Some(device) = rack
        .devices()
        .iter()
        .find(|device| device.number == slot.device)
    {
        device.state.set_patch(Arc::clone(&saved.patch));
        device.state.set_want_patch(Some(saved.name.clone()));
    }
    mirror_draft_card(&mut panel.sampler_edit, &saved.name, slot.draft.dirty);
    slot.original = Arc::clone(&saved.patch);
    slot.restore_name = saved.name.clone();
    Ok(saved)
}

/// Whether a `DELETE PATCH` for `name` names the open pending factory copy rather than a banked folder.
fn deletes_pending_copy(slot: Option<&DraftSlot>, name: &str) -> bool {
    slot.is_some_and(|slot| {
        slot.draft.pending && (slot.draft.name == name || slot.draft.document.name == name)
    })
}

/// Normalise one zone of an open draft in place, refresh the baseline CANCEL restores from the rewritten WAV, mirror
/// the card and mark the panel unsaved. The caller publishes the returned patch on the draft's device.
fn normalise_draft_zone(
    panel: &mut panel_ui::PanelState,
    slot: &mut DraftSlot,
    rate: f32,
    zone: u8,
    normalise: Normalise,
) -> Result<Arc<acid_core::sampler::Patch>, acid_app::patch_library::ImportError> {
    let patch = acid_app::patch_library::draft_normalise_zone(
        &mut slot.draft,
        usize::from(zone),
        rate,
        normalise,
    )?;
    slot.original = acid_app::patch_library::draft_original(&slot.draft, rate);
    panel.dirty = true;
    let name = slot.draft.document.name.clone();
    mirror_draft_card(&mut panel.sampler_edit, &name, slot.draft.dirty);
    Ok(patch)
}

/// One open patch draft in `main`: the draft itself, the compiled patch the card opened on so CANCEL can restore it,
/// and the stable number of the device its edit card belongs to.
struct DraftSlot {
    draft: acid_app::patch_library::PatchDraft,
    original: Arc<acid_core::sampler::Patch>,
    device: usize,
    /// The patch name CANCEL restores and the device keeps wanting: the factory name for a pending copy, the saved
    /// copy's name after its first SAVE.
    restore_name: String,
}

/// Reset the session to the single-303 starter a first run opens on, named `New song` and unsaved: one device with the
/// starter line and no timeline. Used by `NEW`, whose request replaces the whole rack from any face.
fn reset_to_new_song(
    rack: &mut device::Rack,
    panel: &mut panel_ui::PanelState,
) -> persist::SavedState {
    let saved = demo::seed();
    rack.replace_from_saved(&saved);
    acid_app::song::clear_song_data(rack);
    panel.close_device_card();
    panel_ui::pattern_swap::adopt(panel, rack.state(), rack.bank());
    panel.songs.name = Some(demo::NEW_SONG.to_string());
    panel.songs.file = None;
    panel.songs.bank_file = None;
    panel.songs.rack_file = None;
    saved
}

struct TakkaApp {
    rig: Rig,
    /// The eco switch as the mixer factory sees it: set here, read at every stream open, so the lines are never resized on
    /// the audio path.
    eco: Arc<std::sync::atomic::AtomicBool>,
    /// The devices, the selection and the transport. Only the selected device's pattern lives in its own `state`.
    rack: device::Rack,
    panel: panel_ui::PanelState,
    autosave: persist::Autosave,
    /// A newer session file this launch refused, if any: the session must never autosave over it.
    refused_version: Option<u32>,
    /// Whether the settings card was open last frame, so its device lists are filled on the rising edge and not per frame.
    settings_was_open: bool,
    /// Which device the card was filled for, or `None` while it is closed. The name and the port list are the round trip —
    /// typing into the name must not be interrupted by a re-read, and `list_ports()` costs a system call — so they are read
    /// the frame the card opens, whichever of the caret and F3 opened it. The *route* is not: `logic` re-reads it every
    /// frame from the rack, because a tick or a channel is the store's answer and must follow a click immediately.
    card_filled: Option<usize>,
    midi: Midi,
    /// Patterns learned controllers asked for, waiting for each device's own bar line, by stable device number.
    pending_patterns: std::collections::BTreeMap<usize, usize>,
    /// Each device's transport step seen last frame, by stable device number, so a bar crossing is noticed per machine.
    last_positions: std::collections::BTreeMap<usize, usize>,
    /// The rate the kit was decoded at, or `None` before there was a running device to ask. A kit's samples are
    /// resampled to this rate when the kit loads, so it is also the answer to "has the rate changed since the last load?".
    kit_rate: Option<f32>,
    /// The kits the session names, by device index, waiting for a rate to decode them at. A kit is a folder of WAVs and the
    /// rate is only known once the stream is open, so a load records what each machine wants and the first frame that knows
    /// the rate decodes it; the browser sets one device's entry when the player picks a kit.
    kit_wanted: Vec<(usize, String)>,
    /// Whether legacy flat `<data>/patches/<PATCH>/` folders were migrated into the kind folders this run.
    patches_migrated: bool,
    /// The open patch draft tied to its device, if the edit card is editing one.
    patch_draft: Option<DraftSlot>,
    /// The OS clipboard reader that keeps `PanelState::clipboard_has_pattern` in step while the clipboard changes outside
    /// this app. `None` if the platform clipboard could not be opened; copy/paste events still update the panel.
    clipboard: Option<arboard::Clipboard>,
    /// When the OS clipboard was last polled, so reading it stays off every 60 fps mixer frame.
    clipboard_checked: Option<std::time::Instant>,
    /// Keeps the compiled song snapshot in step with the rack and the live patterns.
    song_sync: acid_app::song::SongSync,
    /// The live record controller: arms, passes, clip writes and the record-undo stack.
    record: acid_app::record::Controller,
    /// The CHOPPER's live `REPEAT RANDOM`: re-rolls a live pattern at each bar wrap, keeping the bank untouched.
    repeat_random: acid_app::repeat_random::Runner,
    /// Timeline clip edit history and the open bar-editor session.
    song_edit: acid_app::song_edit::SongEdit,
    /// Whether a window close already ran the quit settlement, so `on_exit` does not repeat it.
    quit_settled: bool,
}

/// How often the OS clipboard is polled for the PASTE key's enabled state while other windows own it.
const CLIPBOARD_POLL: std::time::Duration = std::time::Duration::from_millis(250);

/// Write every kit folder whose device is owed a write, clearing each number once its folder lands. A device removed or a
/// reserved factory kit has no folder to write and is cleared; a failed write stays owed and stops the loop.
fn write_owed_kits(
    rack: &device::Rack,
    panel: &mut panel_ui::PanelState,
    rate: f32,
    dir: &std::path::Path,
) -> Result<(), persist::KitError> {
    let mut wrote = Vec::new();
    let mut failure = None;
    for number in panel.kit_dirty.iter().copied().collect::<Vec<_>>() {
        let Some(device) = rack.devices().iter().find(|device| device.number == number) else {
            // The device that was edited has been removed since; the kit went with it, and a number is never reused.
            wrote.push(number);
            continue;
        };
        let kit = device.state.kit();
        if acid_app::kits::is_reserved(&kit.name) {
            // A factory kit has no folder to write: an edit copies it before it lands. Reaching this is a copy that did
            // not happen, and writing into a folder named after a kit that ships is the one thing this must never do.
            wrote.push(number);
            continue;
        }
        match persist::save_kit(&kit, dir, rate) {
            Ok(_) => wrote.push(number),
            Err(error) => {
                failure = Some(error);
                break;
            }
        }
    }
    for number in wrote {
        panel.kit_dirty.remove(&number);
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

impl eframe::App for TakkaApp {
    /// One frame of the session: the drains below, in the order the frame depends on, and nothing else.
    ///
    /// The order is load-bearing and is now readable in one screen: the transport before the keys that can ask it for something,
    /// the keys before the pattern they can move, the pattern before the card that can replace it, the cards before the kits they
    /// name, and the mirrors last, so what the panel draws is what the rack holds once every drain has run. Each method is one
    /// question the frame asks, and no block moved across a boundary: this is the same frame, written as an outline.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_rig();
        self.drain_transport();
        self.drain_song();
        self.drain_performance();
        self.drain_drum_edits();
        self.drain_octaves();
        self.drain_keys(ctx);
        self.poll_clipboard();
        self.drain_clipboard(ctx);
        self.drain_pattern();
        // The re-roll publishes the live pattern before the record controller reads it, so a song pass captures the
        // evolution on the same frame the bar wrapped and the publish is not mistaken for a manual edit.
        let pump = self.repeat_random.pump(&self.rack, roll_seed());
        for (number, pattern) in pump.published {
            self.record.note_published_live(number, pattern);
        }
        for number in pump.commits {
            if acid_app::repeat_random::commit(&mut self.rack, number) {
                self.panel.dirty = true;
            }
        }
        if self.song_edit.sync(&mut self.rack, &mut self.panel) {
            self.record.note_manual_edit(&mut self.panel);
            self.song_sync.mark_dirty();
        }
        self.drain_timeline();
        self.record.pump(&mut self.rack, &mut self.panel);
        self.record.check_manual(&self.rack, &mut self.panel);
        self.drain_save();
        self.drain_songs_card();
        self.drain_settings();
        self.service_kits();
        self.service_sample_browser();
        self.service_sampler_preview();
        self.poll_midi(ctx);
        // Drain the trigger-row hits on every tick, not only the frames that paint the grid: a logic-only tick while the
        // grid is hidden discards the burst, and a visible grid flashes here so the next paint shows the row.
        let visible = {
            let selected = self.rack.device();
            panel_ui::drum_grid_visible(selected.kind(), self.panel.mixer, self.panel.timeline)
                && self.panel.focused == Some(selected.number)
        };
        self.panel
            .drain_drum_hits(self.rack.state(), visible, std::time::Instant::now());
        self.keep_the_session(ctx);
        self.fill_mirrors();
        self.handle_close_request(ctx);
    }

    /// Closing the window is settled on the close-request frame in `handle_close_request`, where Cancel can
    /// veto the close; this is the fallback for an exit that never delivered one.
    fn on_exit(&mut self) {
        if !self.quit_settled {
            self.settle_for_close();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The panel is the whole surface. Device names used to be written at the bottom of the window and doubled as the
        // output picker; both live in the settings card now, so nothing is painted outside the panel.
        panel_ui::draw_panel(&mut self.panel, self.rack.state(), ui);
        while let Some((number, midi)) = self.panel.take_preview_release() {
            release_preview_on(&self.rack, number, midi);
        }
        self.apply_device_request();
        self.apply_kits_request();
        self.apply_sample_door();
        if let Some(name) = self.panel.picker.output_choice.take() {
            self.rig.request_device(Some(name));
        }
    }
}

/// The frame's drains, one method per question: `logic` is the order they run in, and these are the answers.
impl TakkaApp {
    /// Settle unsaved changes for a window close; false means the player chose Cancel and stays in the song.
    fn settle_for_close(&mut self) -> bool {
        if self.refused_version.is_some() {
            self.cancel_patch_draft();
            if self.panel.dirty {
                self.write_recovery();
            }
            return true;
        }
        let dir = persist::data_dir();
        match settle_action(self.panel.dirty, self.panel.autosave) {
            Settle::Nothing => {
                self.cancel_patch_draft();
                if let Err(error) = persist::clear_recovery(&dir) {
                    eprintln!("takka-acid: could not clear recovery snapshot: {error}");
                }
                true
            }
            Settle::Save => {
                self.cancel_patch_draft();
                self.save();
                true
            }
            Settle::Ask => {
                let response = prompt_save_changes("Save changes before closing?");
                if close_settle(response) == CloseSettle::Stay {
                    return false;
                }
                self.cancel_patch_draft();
                if response == Some(true) {
                    self.save();
                } else if let Err(error) = persist::clear_recovery(&dir) {
                    eprintln!("takka-acid: could not clear recovery snapshot: {error}");
                }
                true
            }
        }
    }

    /// Run the quit settle on the frame the window asks to close, so Cancel can veto the close.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.quit_settled || !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        if self.settle_for_close() {
            self.quit_settled = true;
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }
    /// Ask the audio rig what it has to say, before anything reads it: the status fan-out below is the rig's answer, not the state's.
    /// Common reset after replacing the session's devices from a document or demo: stop the
    /// transport, clear record undo/pass state, settle the song runtime on the new arrangement and
    /// start its playhead at the arranged start bar.
    fn after_document_load(&mut self) {
        acid_app::song::reset_after_document_load(
            &mut self.rack,
            &mut self.panel,
            &mut self.record,
            &mut self.song_sync,
        );
    }

    /// Bring the compiled song snapshot up to date and handle the end of an unlooped song.
    fn drain_song(&mut self) {
        let runtime = self.rack.song_runtime_arc();
        if runtime.finished() && self.rack.transport().is_playing() {
            self.rack
                .set_transport(acid_app::device::Transport::Stopped);
            let tick = u64::from(runtime.compiled_snapshot().start_bar())
                * u64::from(acid_app::arrangement::TICKS_PER_BAR);
            runtime.request_seek(tick);
            runtime.publish_playhead(tick);
            runtime.set_finished(false);
        }
        self.song_sync.sync(&self.rack);
    }

    fn poll_rig(&mut self) {
        self.rig.poll();
    }

    /// The transport's requests, the tempo a learned fader moved, and the rate the rig is running at.
    fn drain_transport(&mut self) {
        // The transport belongs to the rack: the panel asks for a change rather than writing one device's atomic, which the
        // fan-out would immediately undo.
        if let Some(request) = self.panel.transport_request.take() {
            match request {
                panel_ui::transport::Request::Play => {
                    self.rack
                        .set_transport(acid_app::device::Transport::Playing);
                    self.rack.song_runtime().set_finished(false);
                }
                panel_ui::transport::Request::Pause => {
                    // A pause with nothing to pause says so: the rack refuses it (the engine keeps its step through a stop),
                    // and a key that refuses in silence reads as broken.
                    if !panel_ui::transport::pause(&mut self.rack) {
                        self.panel.notify(panel_ui::transport::NOTHING_TO_PAUSE);
                    }
                }
                panel_ui::transport::Request::Record => {
                    self.record.request_record(&mut self.rack, &mut self.panel);
                }
                panel_ui::transport::Request::StepBar(direction) => {
                    panel_ui::transport::step_song_bar(&mut self.rack, &mut self.panel, direction);
                }
                panel_ui::transport::Request::Stop => {
                    panel_ui::transport::stop(&mut self.rack);
                }
                panel_ui::transport::Request::Panic => {
                    self.rack.panic();
                    self.panel.preview_note = None;
                    self.panel.pending_preview_release = None;
                    self.panel.drum.clear_flash();
                    self.panel.notify("PANIC: STOPPED");
                }
                // The two performers: a direction this device's line runs in, and a semitone on this device. Both are
                // performance, neither is saved, and the engine takes the direction at the bar line.
                panel_ui::transport::Request::Reverse(reversed) => {
                    if let Some(device) = self.rack.devices().get(self.panel.strip.selected) {
                        device.state.set_reversed(reversed);
                    }
                }
                panel_ui::transport::Request::Transpose(semitones) => {
                    // The transpose is the device on the panel's: the row's readout, the engine and this write are one cell.
                    panel_ui::transport::apply_transpose(&self.rack, semitones);
                }
                panel_ui::transport::Request::NudgeTempo(direction) => {
                    // The tempo is in the save file, so a nudge changes the document; the gate refuses it while a
                    // Tempo lane drives outside a capturing pass.
                    apply_tempo_nudge(&mut self.rack, &mut self.panel, direction);
                }
            }
        }
        // The tempo is one cell for the whole rack, so a learned fader that moved it may have written its flag on a device
        // the panel is not showing. `draw_panel` drains the drawn device; this drains the rest, so no fader-moved tempo is left
        // unsaved because it was heard by a device off screen.
        self.panel.dirty |= panel_ui::transport::take_tempo_moved(&self.rack);
        // The rig owns the stream, so it owns the status: every device's state is told what it says, from the typed answer the
        // rig builds (the stream's own device name and rate, never the display line). This used to read the *state's* status and
        // write the same value back, which is why `main::sample_rate` answered `None` for ever and no kit ever loaded.
        let status = self.rig.audio_status();
        for device in self.rack.devices() {
            if device.state.status() != status {
                device.state.set_status(status.clone());
            }
        }
    }

    /// Apply the one-shot requests the MIDI thread left on the performance state: transport, focus, pattern, transpose and
    /// the panel mode toggles.
    fn drain_performance(&mut self) {
        let requests = self.rack.performance().take_requests();
        let switched = apply_performance_requests(&mut self.rack, &mut self.panel, requests);
        if switched {
            self.switched_device();
        }
    }

    /// The keyboard: Escape first, then the face's presses, which are *taken* out of the frame so a logic-only tick cannot replay them.
    fn drain_keys(&mut self, ctx: &egui::Context) {
        // Escape gives up on one thing at a time; the order lives in `ui::dispatch` so it can be tested. It is *taken* out of
        // the frame for the same reason the presses are: `key_pressed` counts presses over the event buffer, and a logic-only
        // tick is handed the last pass's buffer again, so a read would close one card per 200 ms.
        let typing = ctx.text_edit_focused();
        let escape =
            ctx.input_mut(|input| panel_ui::dispatch::take_escape(&mut input.events, typing));
        if escape {
            panel_ui::dispatch::escape(&mut self.panel, self.rack.state());
        }
        // One press, one action: the step editor first, then the transport and pattern shortcuts (see
        // `ui::dispatch`). A held arrow repeats — plain ones move the face's selection, `shift`ed ones nudge the tempo.
        //
        // The presses are *taken* out of the frame, not read: a logic-only tick (a minimised window) is handed the last
        // pass's events again, and the panel repaints every 200 ms, so a reader would replay the same Space or arrow until
        // the window came back. Nothing is taken while a text field has the keyboard — the field's letters are letters, and
        // its space bar is a space rather than the transport. `ui::mod`'s audition keys ask the same question, and both must,
        // or a name typed into a card plays notes and stops the transport.
        // The face is part of the question: `h` is a note on the 303 and `HIT` on a drum machine, so what the panel takes
        // from the frame depends on which face is showing.
        let kind = self.panel.showing_kind();
        let roll = self.panel.roll && kind.has_roll();
        let selector_focused = panel_ui::selector_ids(kind)
            .iter()
            .any(|id| ctx.memory(|memory| memory.has_focus(panel_ui::stepper::focus_id(id))))
            && !self.panel.a_card_is_up();
        let timeline = self.panel.timeline;
        let presses = ctx.input_mut(|input| {
            panel_ui::dispatch::take_presses_at(
                &mut input.events,
                kind,
                roll,
                timeline,
                typing,
                selector_focused,
            )
        });
        let pattern_before = self.rack.bank().current();
        for press in presses {
            let device = self.rack.device_mut();
            panel_ui::dispatch::handle(press, &mut self.panel, &device.state, &mut device.bank);
        }
        // The keyboard is deliberate and immediate: a move it made wins over a swap that was waiting for the bar.
        if self.rack.bank().current() != pattern_before {
            let number = self.rack.device().number;
            self.pending_patterns.remove(&number);
        }
    }

    /// The clipboard, which egui delivers as Copy/Paste events rather than key presses. Also taken, for the same reason.
    fn drain_clipboard(&mut self, ctx: &egui::Context) {
        let typing = ctx.text_edit_focused();
        // The clipboard, which is not a key: egui-winit turns Ctrl+C/Ctrl+V into Copy/Paste events and never delivers the
        // press, so both gestures are answered here. The rule about a focused text field is the one the keys use — the
        // card's name field is a field, and its clipboard is its own — and `dispatch::clipboard` is where the behaviour
        // lives, because `main` is a binary no test can call.
        //
        // The events are *taken*, not read: a logic-only tick (a minimised window) is handed the last pass's events again,
        // and the panel repaints every 200 ms, so a reader would re-dispatch the same paste until the window came back.
        let clip_events =
            ctx.input_mut(|input| panel_ui::dispatch::take_clipboard(&mut input.events, typing));
        let copying = {
            let device = self.rack.device_mut();
            panel_ui::dispatch::clipboard(
                &clip_events,
                typing,
                &mut self.panel,
                &device.state,
                &mut device.bank,
            )
        };
        if !clip_events.is_empty() {
            self.clipboard_checked = Some(std::time::Instant::now());
        }
        if let Some(text) = copying {
            ctx.copy_text(text);
        }
    }

    /// Keep the panel's PASTE availability in step with the OS clipboard: a pattern copied in another window lights the
    /// key, and anything else greys it out. Polled at a low rate; copy and paste events update it immediately.
    fn poll_clipboard(&mut self) {
        let now = std::time::Instant::now();
        if self
            .clipboard_checked
            .is_some_and(|checked| now.duration_since(checked) < CLIPBOARD_POLL)
        {
            return;
        }
        self.clipboard_checked = Some(now);
        let Some(clipboard) = self.clipboard.as_mut() else {
            return;
        };
        let available = clipboard
            .get_text()
            .ok()
            .is_some_and(|text| acid_app::clipboard::is_pastable(&text));
        self.panel.clipboard_has_pattern = available;
    }

    /// Pattern requests from learned controllers, per device: the held selection, then a swap that waits for that
    /// machine's own bar line. A pattern is a bar long, so cycling with the knob rides the groove instead of restarting
    /// it, and an unselected machine switches independently of the panel's selected machine.
    /// The timeline face's one request: apply it to the rack and keep the compiled song in step.
    fn drain_timeline(&mut self) {
        let Some(request) = self.panel.timeline_request.take() else {
            return;
        };
        match request.clone() {
            panel_ui::timeline::Request::UndoRecord => {
                self.record
                    .undo_last_record(&mut self.rack, &mut self.panel);
            }
            panel_ui::timeline::Request::UndoEdit => {
                if self.song_edit.undo(&mut self.rack, &mut self.panel) {
                    self.record.note_manual_edit(&mut self.panel);
                    self.song_sync.mark_dirty();
                }
            }
            panel_ui::timeline::Request::OpenBar { device, bar } => {
                let current = self
                    .panel
                    .bar_edit
                    .map(|edit| edit.device)
                    .unwrap_or_else(|| self.rack.device().number);
                if current != device {
                    self.song_edit.cancel(&mut self.rack, &mut self.panel);
                    self.cancel_patch_draft();
                    self.pending_patterns.clear();
                    panel_ui::pattern_swap::switched(
                        &mut self.panel,
                        self.rack.state(),
                        self.rack.bank(),
                    );
                    self.panel.songs.bank_file = None;
                }
                let _ = self
                    .song_edit
                    .open_bar(&mut self.rack, &mut self.panel, device, bar);
            }
            panel_ui::timeline::Request::CloseBar => {
                let bar_device = self.panel.bar_edit.map(|edit| edit.device);
                let before = self.rack.device().number;
                self.song_edit.close(&mut self.rack, &mut self.panel);
                if bar_device.is_some_and(|device| device != self.rack.device().number)
                    || before != self.rack.device().number
                {
                    self.cancel_patch_draft();
                    self.pending_patterns.clear();
                    self.panel.songs.bank_file = None;
                }
            }
            panel_ui::timeline::Request::NavigateBar(delta) => {
                let _ = self
                    .song_edit
                    .navigate(&mut self.rack, &mut self.panel, delta);
            }
            panel_ui::timeline::Request::Place { .. }
            | panel_ui::timeline::Request::Move { .. }
            | panel_ui::timeline::Request::Resize { .. }
            | panel_ui::timeline::Request::Delete { .. }
            | panel_ui::timeline::Request::Split { .. }
            | panel_ui::timeline::Request::Duplicate { .. }
            | panel_ui::timeline::Request::MakeUnique { .. }
            | panel_ui::timeline::Request::CapturePattern { .. } => {
                if self
                    .song_edit
                    .apply_clip(&mut self.rack, &mut self.panel, &request)
                {
                    self.record.note_manual_edit(&mut self.panel);
                    self.song_sync.mark_dirty();
                }
            }
            panel_ui::timeline::Request::AddLane { .. }
            | panel_ui::timeline::Request::DeleteLane { .. }
            | panel_ui::timeline::Request::ToggleLane { .. }
            | panel_ui::timeline::Request::AddPoint { .. }
            | panel_ui::timeline::Request::MovePoint { .. }
            | panel_ui::timeline::Request::DeletePoint { .. }
            | panel_ui::timeline::Request::CycleCurve { .. } => {
                if self
                    .song_edit
                    .apply_automation(&mut self.rack, &mut self.panel, &request)
                {
                    self.record.note_manual_edit(&mut self.panel);
                    self.song_sync.mark_dirty();
                }
            }
            panel_ui::timeline::Request::AddClipLane { .. }
            | panel_ui::timeline::Request::DeleteClipLane { .. }
            | panel_ui::timeline::Request::ToggleClipLane { .. }
            | panel_ui::timeline::Request::AddClipPoint { .. }
            | panel_ui::timeline::Request::MoveClipPoint { .. }
            | panel_ui::timeline::Request::DeleteClipPoint { .. }
            | panel_ui::timeline::Request::CycleClipCurve { .. } => {
                if self
                    .song_edit
                    .apply_clip_envelope(&mut self.rack, &mut self.panel, &request)
                {
                    self.record.note_manual_edit(&mut self.panel);
                    self.song_sync.mark_dirty();
                }
            }
            panel_ui::timeline::Request::SetClipEnvView(_) => {}
            panel_ui::timeline::Request::SetAutoMode(mode) => {
                self.panel.record.auto_mode = mode;
            }
            panel_ui::timeline::Request::SetSnap(snap) => {
                self.panel.record.snap = snap;
            }
            panel_ui::timeline::Request::Seek(_)
            | panel_ui::timeline::Request::SetSource(_)
            | panel_ui::timeline::Request::ToggleLoop
            | panel_ui::timeline::Request::SetLoop { .. } => {
                let remember = matches!(
                    request,
                    panel_ui::timeline::Request::ToggleLoop
                        | panel_ui::timeline::Request::SetLoop { .. }
                );
                if remember {
                    self.song_edit.remember(&self.rack);
                }
                if panel_ui::timeline::apply(&mut self.rack, &mut self.panel, request) {
                    if remember {
                        self.record.note_manual_edit(&mut self.panel);
                    }
                    self.song_sync.mark_dirty();
                }
            }
        }
    }

    fn drain_pattern(&mut self) {
        let selected_number = self.rack.device().number;
        let count = self.rack.devices().len();
        for index in 0..count {
            let number = self.rack.devices()[index].number;
            let Some(requested) = self.rack.devices()[index].state.take_pattern_request() else {
                continue;
            };
            let current = self.rack.devices()[index].bank.current();
            if requested == current {
                // A fader resting inside the zone it is already on asks for nothing; treating it as a swap would
                // re-publish the pattern and mark the session unsaved every bar.
                self.pending_patterns.remove(&number);
                self.rack.devices()[index].state.clear_pattern_selected();
            } else {
                // The selection is what the controller is holding from now on, even though the sound is still the old
                // pattern: the pickup measures against this, or the next message would look like a hand on the knob.
                self.rack.devices()[index]
                    .state
                    .set_pattern_selected(requested);
                self.pending_patterns.insert(number, requested);
                if number == selected_number {
                    self.panel.pattern_id = PatternBank::id_of(requested);
                }
            }
        }
        for index in 0..count {
            let number = self.rack.devices()[index].number;
            let position = self.rack.devices()[index]
                .state
                .position
                .load(std::sync::atomic::Ordering::Relaxed);
            let last = *self.last_positions.get(&number).unwrap_or(&0);
            if let Some(&pending) = self.pending_patterns.get(&number) {
                let device = self.rack.device_mut_at(index).expect("index in range");
                if panel_ui::pattern_swap::swap_now(
                    device.state.is_playing(),
                    position,
                    last,
                    // The **playing** bar's count: `position` is that bar's published step, and a request held through
                    // a thirty-two-step bar must not be released on its sixteenth.
                    device.state.pattern().len(),
                ) {
                    panel_ui::shortcuts::select_pattern(&device.state, &mut device.bank, pending);
                    if number == selected_number {
                        panel_ui::pattern_swap::adopt(&mut self.panel, &device.state, &device.bank);
                    }
                    self.panel.dirty = true;
                    self.pending_patterns.remove(&number);
                }
            }
            self.last_positions.insert(number, position);
        }
    }

    /// Drain the octave-step accumulators a learned controller wrote into each device.
    fn drain_octaves(&mut self) {
        apply_octave_deltas(&mut self.rack, &mut self.panel);
    }

    /// Drain the drum dial and filter mailboxes the MIDI thread wrote through the device-specific kit edit seam.
    fn drain_drum_edits(&mut self) {
        apply_drum_edits(&self.rack, &mut self.panel);
    }

    /// A SAVE asked for by the panel: `save` clears `dirty` when it works and says so when it does not.
    fn drain_save(&mut self) {
        // SAVE asks for a write; `save` says what its outcome meant for `dirty`, and says so on the status line when the
        // write failed — a player watching the panel never sees the terminal the error used to go to.
        if self.panel.save_requested {
            self.panel.save_requested = false;
            self.save();
        }
    }

    /// The songs card's one request: the song's own doors, and the bank's and the rack's beside them.
    fn drain_songs_card(&mut self) {
        // The songs card: keep the session under a name, or load one. Loading saves what is on screen first, so a
        // load never throws away work that only lived in memory.
        if let Some(request) = self.panel.songs.request.take() {
            let dir = persist::data_dir();
            match request {
                panel_ui::banks::Request::Close => {}
                // The bank document's three doors. Saving and loading are the card's requests answered by the two methods
                // below; deleting is only the file, and the session's memory of it must go with it.
                panel_ui::banks::Request::SaveBank(typed) => self.save_bank_now(&dir, &typed),
                panel_ui::banks::Request::LoadBank(name) => self.load_bank_now(&dir, &name),
                panel_ui::banks::Request::DeleteBank(name) => {
                    match persist::delete_bank(&dir, &name) {
                        Ok(()) => {
                            // The next SAVE BANK must not write the deleted file back in place, so the session forgets the
                            // name as the file goes.
                            if self.panel.songs.bank_file.as_deref() == Some(name.as_str()) {
                                self.panel.songs.bank_file = None;
                            }
                            if let Some(card) = self.panel.songs.card.as_mut() {
                                card.bank_names = persist::list_banks(&dir);
                                card.delete_armed = None;
                                card.load_armed = None;
                                if card.bank_name == name {
                                    card.bank_name.clear();
                                }
                            }
                            self.notice(format!("deleted bank {name}"));
                        }
                        Err(error) => self.notice(format!("could not delete the bank: {error}")),
                    }
                }
                // The rack document's three doors, on the bank's rule: saving and loading are the two methods below, and
                // deleting is the file plus the session's memory of it.
                panel_ui::banks::Request::SaveRack(typed) => self.save_rack_now(&dir, &typed),
                panel_ui::banks::Request::LoadRack(name) => self.load_rack_now(&dir, &name),
                panel_ui::banks::Request::DeleteRack(name) => {
                    match persist::delete_rack(&dir, &name) {
                        Ok(()) => {
                            // A rack file that is gone must not be written back in place by the next SAVE RACK.
                            if self.panel.songs.rack_file.as_deref() == Some(name.as_str()) {
                                self.panel.songs.rack_file = None;
                            }
                            if let Some(card) = self.panel.songs.card.as_mut() {
                                card.rack_names = persist::list_racks(&dir);
                                card.delete_armed = None;
                                card.load_armed = None;
                                if card.rack_name == name {
                                    card.rack_name.clear();
                                }
                            }
                            self.notice(format!("deleted rack {name}"));
                        }
                        Err(error) => self.notice(format!("could not delete the rack: {error}")),
                    }
                }
                panel_ui::banks::Request::Save(typed) => {
                    // One button: an unchanged name keeps the song, a new name writes a new file and leaves the old one
                    // where it is, so a save can never move a song out from under its own name.
                    if let Some(name) = self.save_name(
                        &dir,
                        persist::Library::SONGS,
                        self.panel.songs.file.as_deref(),
                        &typed,
                    ) {
                        // "keeps it current" is exactly "the name that landed is the file the session is on": a free name is
                        // never a name already taken, so a new name that needed making free lands as a copy.
                        let as_copy = self.panel.songs.file.as_deref() != Some(name.as_str());
                        self.write_song(&dir, &name, as_copy);
                    }
                }
                panel_ui::banks::Request::New => {
                    if !self.confirm_replace("starting a new song") {
                        return;
                    }
                    self.song_edit.cancel(&mut self.rack, &mut self.panel);
                    self.cancel_patch_draft();
                    let saved = reset_to_new_song(&mut self.rack, &mut self.panel);
                    // A held swap belongs to the song that was playing, not to this one.
                    self.pending_patterns.clear();
                    self.after_document_load();
                    self.panel.dirty = true;
                    self.kit_wanted = persist::wanted_kits(&saved);
                    if let Some(rate) = self.kit_rate {
                        self.load_wanted_kits(rate);
                    }
                    if let Some(card) = self.panel.songs.card.as_mut() {
                        card.name = demo::NEW_SONG.to_string();
                        card.bank_name.clear();
                        card.rack_name.clear();
                        card.open = None;
                        card.names = persist::list_songs(&dir);
                        card.bank_names = persist::list_banks(&dir);
                        card.delete_armed = None;
                        card.load_armed = None;
                    }
                    self.panel.notify("new song");
                }
                panel_ui::banks::Request::SaveCopy(typed) => {
                    let name = persist::free_song_name(&dir, &typed);
                    self.write_song(&dir, &name, true);
                }
                panel_ui::banks::Request::Import => {
                    let picked = rfd::FileDialog::new()
                        .add_filter("takka-acid song", &["json"])
                        .set_title("Import a song")
                        .pick_file();
                    if let Some(path) = picked {
                        match persist::import_song(&path, &dir) {
                            Ok(name) => {
                                // An import is a load with a copy step in front of it, so it lands the same way a click on
                                // the row would: the library is refreshed and the song becomes the session's own.
                                self.load_song_now(&dir, &name);
                            }
                            Err(error) => self.notice(format!("could not import: {error}")),
                        }
                    }
                }
                panel_ui::banks::Request::Export => {
                    let suggested = self
                        .panel
                        .songs
                        .name
                        .clone()
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| "takka-acid song".to_string());
                    let picked = rfd::FileDialog::new()
                        .add_filter("takka-acid song", &["json"])
                        .set_title("Export the session")
                        .set_file_name(format!("{suggested}.json"))
                        .save_file();
                    if let Some(path) = picked {
                        // The export carries the name it was suggested under, so the file opens as the song it was.
                        let mut saved = self.session_for_disk();
                        saved.song = Some(suggested.clone());
                        match persist::export_song(&path, &saved) {
                            Ok(()) => self.notice(format!("exported to {}", path.display())),
                            Err(error) => self.notice(format!("could not export: {error}")),
                        }
                    }
                }
                panel_ui::banks::Request::Delete(name) => {
                    match persist::delete_song(&dir, &name) {
                        Ok(()) => {
                            // The song is gone; the session is not, but it is no longer that song.
                            let was_open = self.panel.songs.file.as_deref() == Some(name.as_str());
                            if self.panel.songs.name.as_deref() == Some(name.as_str()) {
                                self.panel.songs.name = None;
                            }
                            if let Some(card) = self.panel.songs.card.as_mut() {
                                card.names = persist::list_songs(&dir);
                                card.delete_armed = None;
                                if card.open.as_deref() == Some(name.as_str()) {
                                    card.open = None;
                                }
                                if self.panel.songs.file.as_deref() == Some(name.as_str()) {
                                    self.panel.songs.file = None;
                                }
                            }
                            if was_open {
                                // The session outlives its file, but nothing of it is on disk now.
                                self.panel.dirty = true;
                            }
                            self.panel.notify(format!("deleted {name}"));
                        }
                        Err(error) => {
                            self.notice(format!("could not delete: {error}"));
                        }
                    }
                }
                panel_ui::banks::Request::Load(name) => self.load_song_now(&dir, &name),
                panel_ui::banks::Request::LoadDemo(index) => {
                    let Some(demo) = demo::songs().into_iter().nth(index) else {
                        return;
                    };
                    if !self.confirm_replace("loading a demo") {
                        return;
                    }
                    self.song_edit.cancel(&mut self.rack, &mut self.panel);
                    self.cancel_patch_draft();
                    // A full song is the whole rack and its timeline: the document replaces the machines, the rack
                    // mix, the performance map and the arrangement in one load, from any face.
                    demo.load_into(&mut self.rack);
                    // The panel pointed into a rack that is gone: close the card and take slot 0.
                    self.panel.close_device_card();
                    panel_ui::pattern_swap::adopt(
                        &mut self.panel,
                        self.rack.state(),
                        self.rack.bank(),
                    );
                    self.pending_patterns.clear();
                    self.after_document_load();
                    // Resolve the kits the document names once there is a rate to decode them at, the same split a
                    // song load makes.
                    self.kit_wanted = persist::wanted_kits(&demo.state);
                    if let Some(rate) = self.kit_rate {
                        self.load_wanted_kits(rate);
                    }
                    // A demo is not a file: it arrives as a new song under a name, and nothing of it is on disk until
                    // the player renames and saves it.
                    self.panel.songs.name = Some(demo::NEW_SONG.to_string());
                    self.panel.songs.file = None;
                    self.panel.songs.bank_file = None;
                    self.panel.songs.rack_file = None;
                    self.panel.songs.card = None;
                    self.panel.dirty = true;
                    self.panel.tooltips = demo.state.tooltips;
                    self.panel.autosave = demo.state.autosave;
                    self.set_eco(demo.state.eco);
                }
            }
        }
    }

    /// The settings card's two lists, the device card's rows and route, and the settings request itself.
    fn drain_settings(&mut self) {
        // A port the card turned on or off has already been opened or closed: `apply_settings_request` does it, because a
        // row is a switch and not a choice waiting for the next frame.

        // The card's two lists come from the machine, so they are read the frame it opens rather than every frame:
        // enumerating ports and outputs costs a round trip each, and a hot-plugged device shows on the next opening.
        if self.panel.settings_open && !self.settings_was_open {
            self.panel.settings.offer(
                midi::ports::list_ports().unwrap_or_default(),
                audio::list_output_devices(),
            );
        }
        self.settings_was_open = self.panel.settings_open;
        // The device card is filled the frame it opens, and not per frame: the machine's port list is a round trip, and the
        // name is being typed into. Whichever of the caret and F3 opened it, this is the one place that reads — the open flag
        // is compared, not the click that set it, so no blank card is ever painted.
        if self.panel.device_card.open != self.card_filled {
            if let Some(index) = self.panel.device_card.open
                && let Some(device) = self.rack.devices().get(index)
            {
                self.panel.device_card.offer(
                    &device.name,
                    device.kind(),
                    &device.inputs,
                    midi::ports::list_ports().unwrap_or_default(),
                );
            }
            self.card_filled = self.panel.device_card.open;
        }
        // Its route is a mirror, though, and read every frame while the card is up: a tick, a channel or a role is the
        // rack's answer, so the card shows what the store holds from the frame after the click that changed it. The name is
        // the one field that is not a mirror, because it is the one field a hand is typing into.
        if let Some(index) = self.panel.device_card.open
            && let Some(device) = self.rack.devices().get(index)
        {
            self.panel.device_card.route_from(&device.inputs);
            // The scheme and the kit are readings of the same device, refreshed the same way: a key on the card shows what the
            // rack holds, so a click on it — or an edit on the panel that copies a factory kit — moves the card on the next
            // frame and not before.
            self.panel.device_card.scheme_from(device.scheme);
            self.panel.device_card.kit_from(&device.state.kit().name);
            self.panel.device_card.kind_from(device.kind());
        }
        if let Some(index) = self.panel.device_card.open {
            let count = self.rack.pattern_content_count(index);
            self.panel.device_card.patterns_from(count);
        }
        if let Some(request) = self.panel.settings_request.take() {
            self.apply_settings_request(request);
        }
    }

    /// The kits: decoded at the rate the device plays, re-decoded when that rate changes, and filled for a machine that has none.
    /// Remove one of the player's patches, and take it off any device that was playing it.
    ///
    /// A device left holding the name would keep the sound until its next pick while its document named a folder that is
    /// gone — so the name is cleared, and `fill_if_silent` lands it on the first patch the way a fresh device arrives.
    /// Delete `name` from `dir` and clear only devices of `kind` that want it, so the other kind's copy and devices are
    /// untouched. Free so a test can hold the rule without building an app.
    fn delete_patch_for_kind(
        rack: &device::Rack,
        dir: &std::path::Path,
        kind: device::DeviceKind,
        name: &str,
    ) -> Result<(), acid_app::patch_library::ImportError> {
        acid_app::patch_library::delete_patch(dir, name)?;
        for device in rack.devices() {
            if device.state.kind.patch_folder() == kind.patch_folder()
                && device.state.want_patch().as_deref() == Some(name)
            {
                device.state.set_want_patch(None);
            }
        }
        Ok(())
    }

    fn delete_a_patch(&mut self, name: &str) {
        let kind = self.rack.device().kind();
        let Some(dir) = acid_app::patch_library::kind_dir(&persist::patches_dir(), kind) else {
            self.notice(format!(
                "could not delete {name}: the selected device has no patch folder"
            ));
            return;
        };
        match Self::delete_patch_for_kind(&self.rack, &dir, kind, name) {
            Ok(()) => {
                self.panel.dirty = true;
                self.panel.sampler_refresh = true;
                self.notice(format!("deleted {name}"));
            }
            Err(error) => self.notice(format!("could not delete {name}: {error}")),
        }
    }

    /// The sample browser's disk half: read the folder it is showing and decode the selected file's preview at the
    /// engine's rate. The card paints; the listing and the decode are path functions, so they run here where the rate is
    /// known and a test can call the same `sample_browser::service` without a display.
    fn service_sample_browser(&mut self) {
        let rate = self.sample_rate();
        panel_ui::sample_browser::service(&mut self.panel, rate);
    }

    /// The sampler patch library's audition: while the card is up and its headphone button is on, resolve the selected
    /// patch through the one lookup playback uses and publish its sample as the preview. The card paints and holds the
    /// toggle; the lookup and the publish are `sampler_panel::service_preview`'s path function.
    fn service_sampler_preview(&mut self) {
        let rate = self.sample_rate();
        panel_ui::sampler_panel::service_preview(
            &mut self.panel,
            self.rack.state(),
            rate,
            &persist::patches_dir(),
        );
    }

    fn service_kits(&mut self) {
        // The kit's samples are resampled to the rate the running device plays at, and never to a default: a kit decoded at
        // the wrong rate plays every voice at the wrong pitch, and nothing in the face would say why. So the kit loads the
        // frame the device says what rate it runs at — and again if that rate ever changes. The renderer follows the state's
        // kit once a block, so a reload reaches the sound without the audio thread decoding anything.
        if let Some(rate) = self.sample_rate() {
            let mut said: Option<String> = None;
            let patch_dir = acid_app::persist::patches_dir();
            if !self.patches_migrated {
                self.patches_migrated = true;
                if let Err(error) = acid_app::patch_library::migrate_legacy_patches(&patch_dir) {
                    said = Some(format!("could not migrate patches: {error}"));
                }
            }
            match self.kit_rate {
                None => {
                    self.kit_rate = Some(rate);
                    // The first frame that knows the rate decodes every kit the session asked for, one per drum machine.
                    self.load_wanted_kits(rate);
                }
                Some(loaded) if loaded != rate => {
                    // A rate change re-decodes every drum device's kit: a voice decoded at the old rate plays at the wrong
                    // pitch. An edit that has not been written is written **first, at the old rate** — the one its samples are
                    // at — because `save_kit` stamps that rate into every WAV it writes; adopting the new rate first would
                    // label old samples with a new rate and the reload would then play them sharp for ever. That is why the write
                    // comes before the new rate is adopted: the order is the fix, not a tidy-up's choice.
                    self.write_kit();
                    self.kit_rate = Some(rate);
                    let live: Vec<(usize, String)> = self
                        .rack
                        .devices()
                        .iter()
                        .enumerate()
                        .filter(|(_, device)| device.kind().has_kit())
                        .map(|(index, device)| (index, device.state.kit().name.clone()))
                        .collect();
                    for (index, name) in live {
                        self.load_kit_now(index, &name, rate);
                    }
                    // And a rate change re-decodes every sampler's patch for the same reason, through the one lookup so
                    // a player's folder is re-read too: a sample at the old rate plays at the wrong pitch. The **reload**
                    // seam, not the load one: the six tone knobs are the player's, and a device change must not move them.
                    acid_app::sampler_patches::republish_samplers(&self.rack, rate, &patch_dir);
                    // And every RE-PLAYER's stored sound: the same reason, decoded from `<data>/sounds` at the new rate.
                    let said_replayer = acid_app::persist::republish_replayer_samples(
                        &self.rack,
                        rate,
                        &acid_app::persist::data_dir(),
                    );
                    if let Some(words) = said_replayer.into_iter().next() {
                        said = Some(words);
                    }
                    // And every CHOPPER's stored break: decoded whole from `<data>/breaks` at the new rate, markers kept
                    // in seconds and re-clamped.
                    let said_chopper = acid_app::persist::republish_chopper_breaks(
                        &self.rack,
                        rate,
                        &acid_app::persist::data_dir(),
                    );
                    if let Some(words) = said_chopper.into_iter().next() {
                        said = Some(words);
                    }
                }
                Some(_) => {}
            }
            // A drum machine is built on the `Init` kit — sixteen voices and no samples — because a state cannot decode a WAV;
            // the rate is only known here. So every drum device that has never had a kit is given the default factory kit the
            // frame this runs: a device the player has just added is device 2 or later, and nothing else ever loads its kit.
            // A sampler is the same shape with a patch in place of a kit: it opens on silence because a state cannot decode
            // one either, and this is the half that makes it audible.
            let data_dir = acid_app::persist::data_dir();
            let fm_banks_needed = self.panel.patch_card.refresh
                || self.rack.devices().iter().any(|device| {
                    matches!(device.kind(), device::DeviceKind::Fm)
                        && device
                            .state
                            .want_fm_patch()
                            .is_some_and(|want| device.state.fm_voice().as_ref() != Some(&want))
                });
            let fm_banks = if fm_banks_needed {
                acid_app::persist::list_fm_banks(&acid_app::persist::data_dir())
            } else {
                Vec::new()
            };
            let junior_banks_needed = self.panel.patch_card.refresh
                || self.rack.devices().iter().any(|device| {
                    matches!(device.kind(), device::DeviceKind::Junior)
                        && device
                            .state
                            .want_junior_patch()
                            .is_some_and(|want| device.state.junior_voice().as_ref() != Some(&want))
                });
            let junior_banks = if junior_banks_needed {
                acid_app::persist::list_junior_banks(&acid_app::persist::data_dir())
            } else {
                Vec::new()
            };
            let texzy_banks_needed = self.panel.patch_card.refresh
                || self.rack.devices().iter().any(|device| {
                    matches!(device.kind(), device::DeviceKind::Texzy)
                        && device
                            .state
                            .want_texzy_patch()
                            .is_some_and(|want| device.state.texzy_voice().as_ref() != Some(&want))
                });
            let texzy_banks = if texzy_banks_needed {
                acid_app::persist::list_texzy_banks(&acid_app::persist::data_dir())
            } else {
                Vec::new()
            };
            let ceazy_banks_needed = self.panel.patch_card.refresh
                || self.rack.devices().iter().any(|device| {
                    matches!(device.kind(), device::DeviceKind::Ceazy)
                        && device
                            .state
                            .want_ceazy_patch()
                            .is_some_and(|want| device.state.ceazy_voice().as_ref() != Some(&want))
                });
            let ceazy_banks = if ceazy_banks_needed {
                acid_app::persist::list_ceazy_banks(&acid_app::persist::data_dir())
            } else {
                Vec::new()
            };
            let corgy_banks_needed = self.panel.patch_card.refresh
                || self.rack.devices().iter().any(|device| {
                    matches!(device.kind(), device::DeviceKind::Corgy)
                        && device
                            .state
                            .want_corgy_patch()
                            .is_some_and(|want| device.state.corgy_voice().as_ref() != Some(&want))
                });
            let corgy_banks = if corgy_banks_needed {
                acid_app::persist::list_corgy_banks(&acid_app::persist::data_dir())
            } else {
                Vec::new()
            };
            // A vocoder's modulator is a name in the file and a WAV in the store: the frame that knows the rate is the one
            // that can decode it. A missing sample is a notice and a silent modulator, never a failed load.
            for slot in &self.rack.global_arc().slots {
                if let Some(words) =
                    acid_app::persist::restore_vocoder_sample(slot, &data_dir, rate)
                {
                    said = Some(words);
                }
            }
            for device in self.rack.devices() {
                for slot in &device.state.slots {
                    if let Some(words) =
                        acid_app::persist::restore_vocoder_sample(slot, &data_dir, rate)
                    {
                        said = Some(words);
                    }
                }
                acid_app::kits::fill_if_silent(&device.state, rate);
                acid_app::corgy_samples::fill_bank(&device.state, rate);
                acid_app::fm_banks::fill_if_silent_with(&device.state, &fm_banks);
                acid_app::junior_banks::fill_if_silent_with(&device.state, &junior_banks);
                acid_app::texzy_banks::fill_if_silent_with(&device.state, &texzy_banks);
                acid_app::ceazy_banks::fill_if_silent_with(&device.state, &ceazy_banks);
                acid_app::corgy_banks::fill_if_silent_with(&device.state, &corgy_banks);
                if let Some(voice) = device.state.want_fm_patch()
                    && device.state.fm_voice().as_ref() != Some(&voice)
                    && let Some(words) = acid_app::fm_banks::missing_notice_with(&voice, &fm_banks)
                {
                    said = Some(words);
                    device.state.set_want_fm_patch(None);
                }
                if let Some(voice) = device.state.want_junior_patch()
                    && device.state.junior_voice().as_ref() != Some(&voice)
                    && let Some(words) =
                        acid_app::junior_banks::missing_notice_with(&voice, &junior_banks)
                {
                    said = Some(words);
                    device.state.set_want_junior_patch(None);
                }
                if let Some(voice) = device.state.want_texzy_patch()
                    && device.state.texzy_voice().as_ref() != Some(&voice)
                    && let Some(words) =
                        acid_app::texzy_banks::missing_notice_with(&voice, &texzy_banks)
                {
                    said = Some(words);
                    device.state.set_want_texzy_patch(None);
                }
                if let Some(voice) = device.state.want_ceazy_patch()
                    && device.state.ceazy_voice().as_ref() != Some(&voice)
                    && let Some(words) =
                        acid_app::ceazy_banks::missing_notice_with(&voice, &ceazy_banks)
                {
                    said = Some(words);
                    device.state.set_want_ceazy_patch(None);
                }
                if let Some(voice) = device.state.want_corgy_patch()
                    && device.state.corgy_voice().as_ref() != Some(&voice)
                    && let Some(words) =
                        acid_app::corgy_banks::missing_notice_with(&voice, &corgy_banks)
                {
                    said = Some(words);
                    device.state.set_want_corgy_patch(None);
                }
                // The open draft is what this machine plays: `fill_if_silent` would resolve the saved name and
                // overwrite the draft's published preview, especially after a provisional rename.
                if self
                    .patch_draft
                    .as_ref()
                    .is_some_and(|slot| slot.device == device.number)
                {
                    continue;
                }
                let kind_dir = acid_app::patch_library::kind_dir(&patch_dir, device.kind());
                let mut copied = true;
                if let Some(dir) = &kind_dir
                    && let Some(wanted) = device.state.want_patch()
                    && !acid_app::sampler_patches::ships(&wanted)
                    && let Err(error) =
                        acid_app::patch_library::ensure_patch(&patch_dir, dir, &wanted)
                {
                    said = Some(format!("could not copy {wanted}: {error}"));
                    copied = false;
                }
                if copied {
                    let mut problems = Vec::new();
                    acid_app::sampler_patches::fill_if_silent(
                        &device.state,
                        rate,
                        kind_dir.as_deref().unwrap_or(patch_dir.as_path()),
                        &mut problems,
                    );
                    if let Some((source, error)) = problems.first() {
                        said = Some(format!("{source} {error}"));
                    }
                }
            }
            if let Some(words) =
                acid_app::persist::fill_replayer_samples(&self.rack, rate, &data_dir)
                    .into_iter()
                    .next()
            {
                said = Some(words);
            }
            if let Some(words) = acid_app::persist::fill_chopper_breaks(&self.rack, rate, &data_dir)
                .into_iter()
                .next()
            {
                said = Some(words);
            }
            // The CHOPPER's pitch-preserving rendition is computed here, on the UI thread, the frame the rate is known
            // and whenever `STRETCH` is on and the tempo, `SPEED`, tuning or transpose changed; the audio callback only
            // reads the published `Arc`. After the fills and the rate republishes above, so a new break or rate is
            // prepared the same frame.
            acid_app::chopper_stretch::pump(&self.rack, rate);
            if let Some(words) = said {
                self.panel.notice = Some((words, std::time::Instant::now()));
            }
        }
        // The kits on offer, read when they are needed: on the first frame — the copy a factory edit makes has to know which
        // names are taken, and that is not a moment the card is open for — when the card opens, and after a copy is named.
        if self.panel.kits.refresh {
            self.panel.kits.refresh = false;
            self.panel.kits.names = persist::kit_names(&persist::kits_dir());
        }
        // The patch card's own names, read for the same reason and at the same moments: when the card opens, and after
        // anything that changes the folder.
        if self.panel.sampler_refresh {
            self.panel.sampler_refresh = false;
            self.panel.sampler_patches =
                acid_app::patch_library::list_all_patches(&persist::patches_dir());
            self.panel.patch_card.refresh = true;
        }
        if self.panel.patch_card.refresh {
            self.panel.patch_card.refresh = false;
            let banks = match self.panel.showing_kind() {
                device::DeviceKind::Junior => {
                    let banks =
                        acid_app::persist::list_junior_banks(&acid_app::persist::data_dir());
                    acid_app::junior_banks::banks(&banks)
                }
                device::DeviceKind::Chopper => {
                    let breaks = acid_app::persist::list_breaks(&acid_app::persist::data_dir());
                    acid_app::break_banks::banks(&breaks)
                }
                device::DeviceKind::Sampler | device::DeviceKind::PolySampler => {
                    let user = acid_app::patch_library::list_all_patches(&persist::patches_dir());
                    self.panel.sampler_patches = user.clone();
                    acid_app::sampler_banks::banks(&user)
                }
                device::DeviceKind::Acid
                | device::DeviceKind::Drums
                | device::DeviceKind::Fm
                | device::DeviceKind::RePlayer => {
                    let banks = acid_app::persist::list_fm_banks(&acid_app::persist::data_dir());
                    acid_app::fm_banks::banks(&banks)
                }
                device::DeviceKind::Texzy => {
                    let banks = acid_app::persist::list_texzy_banks(&acid_app::persist::data_dir());
                    acid_app::texzy_banks::banks(&banks)
                }
                device::DeviceKind::Ceazy => {
                    let banks = acid_app::persist::list_ceazy_banks(&acid_app::persist::data_dir());
                    acid_app::ceazy_banks::banks(&banks)
                }
                device::DeviceKind::Corgy => {
                    let banks = acid_app::persist::list_corgy_banks(&acid_app::persist::data_dir());
                    acid_app::corgy_banks::banks(&banks)
                }
            };
            self.panel.patch_card.banks = banks;
        }
    }

    /// The input: a finished probe, the next one, the supervisor's words, and the settings card that shows them.
    fn poll_midi(&mut self, ctx: &egui::Context) {
        // MIDI: collect a finished probe, then start another one if one is due. Probing never blocks this
        // thread — it runs on a spawned thread and reports through a channel.
        self.midi.poll();
        if self.panel.reprobe_requested {
            self.panel.reprobe_requested = false;
            self.midi.reprobe();
        }
        self.midi.probe_if_due(ctx);
        // The supervisor's own words, and whether it has given up: the settings card shows both, and nowhere else does.
        let connected = self.midi.connected();
        let midi_status = midi::supervisor::status_line(
            self.midi.enabled().len(),
            &connected,
            self.midi.supervisor.retries(),
        );
        // Given up means nothing answered and nothing is being tried: a player who turned every port off is not stuck.
        // Given up means a port was wanted, nothing answered, and nothing is being tried any more. A player who turned
        // every port off is not stuck, so RETRY has nothing to offer them.
        let wanted = !self.midi.enabled().is_empty();
        self.panel.midi_given_up = wanted
            && connected.is_empty()
            && self.midi.supervisor.retries() >= midi::supervisor::MIDI_MAX_RETRIES;
        // Everything else on the settings card is a mirror of the machine, so it is copied while the card is up rather
        // than when it opened: an output the player just chose, a device unplugged, a stream that failed or a supervisor
        // that gives up 30 s later must all show on the card that is already standing. The port named is the connection,
        // not the set held: a controller with its cable out keeps its row, and the line above the list names what answers.
        if self.panel.settings_open {
            let enabled: Vec<&str> = self.midi.enabled().iter().map(String::as_str).collect();
            let status = self.rack.state().status();
            let live = panel_ui::settings::Live {
                midi_current: &connected,
                midi_enabled: &enabled,
                output_current: match &status {
                    AudioStatus::Running { device, .. } => Some(device.as_str()),
                    _ => None,
                },
                midi_status: &midi_status,
                midi_given_up: self.panel.midi_given_up,
                audio_status: self.rig.status(),
            };
            self.panel.settings.follow(live);
        }
    }

    /// The frame clock and the autosave: the panel repaints itself every 200 ms, and a session that autosaves writes itself here.
    fn keep_the_session(&mut self, ctx: &egui::Context) {
        // An animated face wants a faster clock than the session's: the mixer's meters or a flashing/playing drum grid take
        // 16 ms frames, everything else 200 ms. A 60 fps idle app is not the price of motion, and these are the faces where
        // motion is the point.
        ctx.request_repaint_after(panel_ui::repaint_after(self.panel.mixer));
        // Autosave on writes the session in place; off (or a refused newer file) keeps the unsaved session in the
        // crash snapshot instead.
        if self
            .autosave
            .should_save(self.panel.dirty, std::time::Instant::now())
        {
            match timed_action(
                self.panel.dirty,
                self.panel.autosave,
                self.refused_version.is_some(),
            ) {
                TimedAction::Nothing => {}
                TimedAction::Save => {
                    self.save();
                }
                TimedAction::Recovery => self.write_recovery(),
            }
        }
    }

    /// The strip and the face, filled last so the list the panel draws is the list a click is answered against.
    fn fill_mirrors(&mut self) {
        // The strip is a mirror like `pattern` is: what the rack holds, copied for the painter. Filled last, after every
        // drain in this frame that could change the rack, so the list the panel draws and the list a click is answered
        // against are the same list.
        self.panel.kit_names = self
            .rack
            .devices()
            .iter()
            .map(|device| (device.number, device.state.kit().name.clone()))
            .collect();
        let cells: Vec<panel_ui::strip::StripCell> = self
            .rack
            .devices()
            .iter()
            .map(|device| strip_cell(device, self.rack.performance()))
            .collect();
        self.panel.strip.cells = cells;
        self.panel.strip.selected = self.rack.selected();
        self.panel.solo = self.rack.soloed();
        // And the face is the selected device's: the panel paints one machine at a time, in that machine's colours.
        self.panel.scheme = self.rack.device().scheme;
        // The mixer's strips: one state per device in rack order, and the rack's one mix. The same `Arc`s the audio thread
        // reads, so a fader and the gain it drives are one cell.
        self.panel.states = self
            .rack
            .devices()
            .iter()
            .map(|device| Arc::clone(&device.state))
            .collect();
        self.panel.global = self.rack.global_arc();
        self.panel.performance = self.rack.performance_arc();
        self.panel.automation = acid_app::automation::shown_automation(&self.rack);
        mirror_timeline_face(&self.rack, &mut self.panel);
        self.panel.performance.publish_note_focus();
        self.rack
            .performance()
            .set_focus_device(self.rack.device().number);
    }
}

/// Mirror the timeline face while it is up; closing it clears `MAX` so reopening starts unmaximised.
fn mirror_timeline_face(rack: &device::Rack, panel: &mut panel_ui::PanelState) {
    if panel.timeline || panel.bar_edit.is_some() {
        panel_ui::timeline::mirror(rack, &mut panel.timeline_view);
    } else {
        panel.timeline_view.set_auto_max(false);
    }
}

/// Keep the timeline face's selected device in step with a device selected outside the lane grid.
fn sync_timeline_device(panel: &mut panel_ui::PanelState, number: usize) {
    if panel.timeline {
        panel.timeline_view.select_device(number);
    }
}

/// The strip cell mirror for one rack device: what the strip paints from the rack, lock membership included.
fn strip_cell(
    device: &device::Device,
    performance: &midi::performance::PerformanceState,
) -> panel_ui::strip::StripCell {
    panel_ui::strip::StripCell {
        name: device.name.clone(),
        // The face the panel draws is the kind's: a drum device gets the grid, an acid device the step row.
        kind: device.kind(),
        // The panel's per-device editor slots are keyed by this, so a removal cannot hand one device's step,
        // step mode and randomise dials to its neighbour.
        number: device.number,
        // Each cell wears its own device's colours: the strip is the legend of the rack.
        scheme: device.scheme,
        muted: device.state.is_muted(),
        key_locked: performance.keyboard_locked(device.number),
        auto_locked: performance.automation_locked(device.number),
    }
}

impl TakkaApp {
    /// The rate the running audio device plays at, if there is one.
    ///
    /// A kit is decoded at this rate and never at a default: a voice decoded at the wrong rate plays at the wrong pitch, and
    /// nothing in the face would say why. While the device is still starting nothing is decoded, and a drum device is silent
    /// until its kit arrives — which is exactly what a device with no samples sounds like.
    ///
    /// The rig answers, not a device's state: the state mirrors the stream and can lag it, and this used to read that mirror —
    /// which nothing ever wrote, so the rate was `None` for ever and no kit was ever loaded. See the status block in `logic`.
    fn sample_rate(&self) -> Option<f32> {
        self.rig.sample_rate()
    }

    /// Publish the kit `name` into device `index`, decoding it at `rate`.
    ///
    /// A factory name comes out of the binary; anything else is a folder in the library. A kit that will not load is a
    /// notice and nothing more: the device keeps the kit it has, so a broken folder does not silence the machine.
    fn load_kit_now(&mut self, index: usize, name: &str, rate: f32) -> bool {
        let mut problems = Vec::new();
        let kit = if acid_app::kits::is_factory(name) {
            acid_app::kits::factory_kit(name, rate)
        } else if name == acid_core::drums::DEFAULT_KIT_NAME {
            // The default kit is not a folder and never was: a drum machine that has not picked one holds `Init`, and a
            // reload loop asking the library for it would report a kit that does not exist. Silence is the honest answer.
            Some(acid_core::drums::default_kit())
        } else {
            match persist::load_kit(&persist::kits_dir(), name, rate) {
                Ok(loaded) => {
                    problems = loaded.problems;
                    Some(loaded.kit)
                }
                Err(error) => {
                    self.kit_notice(format!("could not load the kit {name}: {error}"));
                    None
                }
            }
        };
        // One notice for the whole kit: `PanelState::notice` is one line, so a `notice` per voice would say only the last.
        // The voices are still named, in the decoder's own words, because a player holding a kit wants to know *which* file.
        if !problems.is_empty() {
            let named: Vec<String> = problems.iter().map(|problem| problem.to_string()).collect();
            self.kit_notice(format!("kit {name}: {}", named.join("; ")));
        }
        let Some(kit) = kit else {
            return false;
        };
        let Some(device) = self.rack.devices().get(index) else {
            return false;
        };
        // A load, not an edit: the kit's own mutes become the device's starting mask, so a kit that ships with its cowbell
        // off arrives with the cowbell off (`adopt_kit`, beside `set_kit`, says why they are two methods).
        device.state.adopt_kit(kit);
        true
    }

    /// Write the kit that was edited into the library, and only that one — the device the write is owed comes from the panel,
    /// by number.
    ///
    /// A kit is two things on disk — a name in the save file and a folder of samples — so a save writes the folder only when
    /// the kit changed. Rewriting the kit's WAVs on every autosave tick is not a save, it is a disk burner; the name is
    /// written every time, because it is part of the document.
    ///
    /// The **edited** device is not always the selected one: a player can turn a dial on the second drum machine, click back to
    /// the bass, and save. So the panel records *which* device is owed the write (`PanelState::kit_dirty`), and this reads that
    /// number. A kit edited on a second drum machine is that machine's own: `saved_device_from` writes every machine's kit
    /// into the document, so the folder this writes is named by the same save that names the machine playing it.
    fn write_kit(&mut self) -> bool {
        if self.panel.kit_dirty.is_empty() {
            return true;
        }
        let Some(rate) = self.kit_rate else {
            // No rate means no kit was ever decoded, so nothing was edited either.
            return true;
        };
        match write_owed_kits(&self.rack, &mut self.panel, rate, &persist::kits_dir()) {
            Ok(()) => true,
            Err(error) => {
                // The failed device keeps its flag, so the next save tries again — and the caller must not report the
                // session saved, or a full disk would cost the player their kit with the status line saying everything
                // was kept.
                self.kit_notice(format!("could not save the kit: {error}"));
                false
            }
        }
    }

    /// A load onto the selected device cancels the write *that device* was owed, and leaves every other device's alone: the
    /// edit a second drum machine is owed is not the selected device's to forgive.
    fn forgive_kit_write(&mut self) {
        self.panel.kit_dirty.remove(&self.rack.device().number);
    }

    /// Do what the kit browser asked for. It is the card's sibling, so its own list is refreshed after anything moves it.
    fn apply_kits_request(&mut self) {
        let Some(request) = self.panel.kits_request.take() else {
            return;
        };
        match request {
            panel_ui::kits::Request::Close => panel_ui::kits::close(&mut self.panel),
            panel_ui::kits::Request::Load(name) => {
                let Some(rate) = self.kit_rate else {
                    self.kit_notice(
                        "the audio device is not running yet, so no kit can be loaded".to_string(),
                    );
                    return;
                };
                // The kit lands on the device whose card opened the browser, which is the selected one. A load is not an
                // edit, so the write this device was owed is cancelled — another device's is not. The confirmation waits for
                // the load: a "could not load" notice must not be overwritten by a `kit: X` that never happened.
                let loaded = self.load_kit_now(self.rack.selected(), &name, rate);
                // Only a load that happened forgives the write: a kit that did not load leaves the device playing the edited
                // kit, so the folder is still owed it.
                if loaded {
                    self.forgive_kit_write();
                }
                self.want_kit(self.rack.selected(), name.clone());
                self.panel.kits.names = persist::kit_names(&persist::kits_dir());
                if loaded {
                    self.kit_notice(format!("kit: {name}"));
                }
            }
            panel_ui::kits::Request::Import => {
                let Some(rate) = self.kit_rate else {
                    self.kit_notice(
                        "the audio device is not running yet, so no kit can be imported"
                            .to_string(),
                    );
                    return;
                };
                let picked = rfd::FileDialog::new()
                    .set_title("Import a kit folder")
                    .pick_folder();
                let Some(from) = picked else {
                    return;
                };
                // A kit's folder is its name, so that is the name asked for; a taken one lands beside it.
                let wanted = from
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let library = persist::kits_dir();
                match persist::import_kit(&from, &wanted, &library, rate) {
                    Ok(imported) => {
                        let name = imported.name.clone();
                        self.panel.kits.names = persist::kit_names(&library);
                        let loaded = self.load_kit_now(self.rack.selected(), &name, rate);
                        if loaded {
                            self.forgive_kit_write();
                        }
                        self.want_kit(self.rack.selected(), name.clone());
                        // One notice, and it is the *last* one this frame, so it can say what to do: a voice that did not come
                        // with the folder is silent in the copy, and the file the document now names is the repair.
                        if imported.problems.is_empty() && loaded {
                            self.kit_notice(format!("imported the kit {name}"));
                        } else if !imported.problems.is_empty() {
                            let named: Vec<String> = imported
                                .problems
                                .iter()
                                .map(|problem| problem.to_string())
                                .collect();
                            self.kit_notice(format!(
                                "imported {name}, but {} - put that file in its folder and load it again",
                                named.join("; ")
                            ));
                        }
                    }
                    Err(error) => self.kit_notice(format!("could not import the kit: {error}")),
                }
            }
        }
    }

    /// Do what the settings card asked for. The folds and CLOSE never arrive here — they are the card's own state — and
    /// every case below is reachable, because `Request` only names the work `main` can do.
    /// Put the console on eco's shorter delay lines, or back on the full ones — the switch, a song load and a demo load all
    /// come through here.
    ///
    /// The lines are cut to length when the mixer is built and never resized inside the callback, so a change is a **new
    /// stream**: a moment of silence, once, when the player asks for it. And the panel's flag is what the `TIME` knob reads its
    /// detents from, so the two must move together — a panel showing eco's five divisions over a full-length line would offer a
    /// division the machine is not playing, which is the one thing a detent may not do.
    fn set_eco(&mut self, on: bool) {
        if store_eco(&mut self.panel, &self.eco, on) {
            self.rig.reopen();
        }
    }

    fn apply_settings_request(&mut self, request: panel_ui::settings::Request) {
        use panel_ui::settings::Request;
        match request {
            Request::Tooltips => {
                self.panel.tooltips = !self.panel.tooltips;
                self.panel.dirty = true;
            }
            Request::Autosave => {
                self.panel.autosave = !self.panel.autosave;
                self.panel.dirty = true;
            }
            Request::Eco => self.set_eco(!self.panel.eco),
            Request::Retry => self.panel.reprobe_requested = true,
            // A port row opens or closes one input. `enable` probes at once, because the player asked for it.
            Request::MidiPort(name, on) => {
                if on {
                    self.midi.enable(name);
                } else {
                    self.midi.disable(&name);
                }
            }
            Request::SoundOut(name) => self.panel.picker.output_choice = Some(name),
            Request::ApplyTemplate(name) => match midi::templates::by_name(&name) {
                Some(template) => {
                    let active = self.rack.performance().template_active(template.name);
                    self.rack.toggle_template(template);
                    self.panel.performance = self.rack.performance_arc();
                    self.panel.dirty = true;
                    if active {
                        self.notice(format!("removed the {} template", template.name));
                    } else {
                        self.notice(format!("loaded the {} template", template.name));
                    }
                }
                None => self.notice(format!("no template named {name}")),
            },
            Request::ClearPerformance => {
                self.rack.clear_performance_map();
                self.panel.performance = self.rack.performance_arc();
                self.panel.dirty = true;
                self.notice("cleared the performance map".to_string());
            }
        }
    }

    /// Answer a device request: select, mute, add, rename, route or remove one. The four arms that wait for the device
    /// card are marked and do nothing yet.
    ///
    /// The match is written out in full because `Request` is a catalogue — a new request must fail to compile here — and
    /// because `Rack::add`'s refusal has to be said somewhere: the panel cannot see the rack, so `main` is the only place
    /// that can tell the player the rack is full.
    /// The panel now shows a different machine than it did: adopt that device's pattern, spend the bank file, and drop a held
    /// controller swap.
    ///
    /// One function because four arms arrive this way — a cell click, a new device, a duplicate, and the machine a drag moved —
    /// and each has to do all of it or none: `bank_file` is about one device's bank and cannot outlive the device it named, and
    /// a pattern request belongs to the device it was asked of, not to the one now on screen. The display follows the arriving
    /// device's own bank but not its pattern's first step: the step the hand was on comes back from the panel's edit slots in
    /// `draw_panel` on the next frame, so resetting it here would save the *leaving* device at step 1.
    fn switched_device(&mut self) {
        self.song_edit.cancel(&mut self.rack, &mut self.panel);
        self.cancel_patch_draft();
        panel_ui::pattern_swap::switched(&mut self.panel, self.rack.state(), self.rack.bank());
        self.rack
            .performance()
            .set_focus_device(self.rack.device().number);
        self.pending_patterns.clear();
        let number = self.rack.device().number;
        sync_timeline_device(&mut self.panel, number);
    }

    /// Throw away the open patch draft: remove its staged WAVs or pending folder, restore the compiled original and its
    /// wanted name on its device when that machine is still in the rack, and close the edit card. Answers whether a
    /// draft was open.
    fn cancel_patch_draft(&mut self) -> bool {
        let Some(slot) = self.patch_draft.take() else {
            return false;
        };
        let dirty = cancel_draft_slot(&self.rack, &mut self.panel, slot);
        if dirty {
            self.notice("discarded patch changes".to_string());
        }
        true
    }

    /// Open a draft edit card on the selected device's patch `name`: read and compile it, adopt the original, store the
    /// draft tied to the selected device's stable number, and open the card clean. A factory name exports a pending
    /// copy first, with its rename field focused. Any previous draft is cancelled.
    fn open_patch_draft(&mut self, name: &str) -> bool {
        self.cancel_patch_draft();
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return false;
        };
        let Some((_, dir)) = selected_patch_folder(&self.rack) else {
            self.notice("the selected device has no patch folder".to_string());
            return false;
        };
        let state = self.rack.device().state.clone();
        let device = self.rack.device().number;
        if acid_app::sampler_patches::ships(name) {
            return match open_factory_draft_card(&mut self.panel, &state, &dir, name, rate) {
                Ok((draft, original)) => {
                    self.patch_draft = Some(DraftSlot {
                        draft,
                        original,
                        device,
                        restore_name: name.to_string(),
                    });
                    true
                }
                Err(error) => {
                    self.notice(format!("{name} {error}"));
                    false
                }
            };
        }
        let root = acid_app::persist::patches_dir();
        if let Err(error) = acid_app::patch_library::ensure_patch(&root, &dir, name) {
            self.notice(format!("could not copy {name}: {error}"));
            return false;
        }
        match open_draft_card(&mut self.panel, &state, &dir, name, rate) {
            Ok((draft, original)) => {
                self.patch_draft = Some(DraftSlot {
                    draft,
                    original,
                    device,
                    restore_name: name.to_string(),
                });
                true
            }
            Err(error) => {
                self.notice(format!("{name} {error}"));
                false
            }
        }
    }

    /// Normalise one zone of the open draft in place, publish the recompiled patch on the draft's device, refresh the
    /// baseline CANCEL restores from the rewritten WAV, and notice which zone and mode. No document is written.
    fn normalise_patch_zone(&mut self, zone: u8, normalise: Normalise) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let Some(mut slot) = self.patch_draft.take() else {
            self.notice("no patch draft is open".to_string());
            return;
        };
        if slot.device != selected {
            self.patch_draft = Some(slot);
            self.notice("no patch draft is open".to_string());
            return;
        }
        match normalise_draft_zone(&mut self.panel, &mut slot, rate, zone, normalise) {
            Ok(patch) => {
                if let Some(device) = self
                    .rack
                    .devices()
                    .iter()
                    .find(|device| device.number == slot.device)
                {
                    device.state.set_patch(patch);
                }
                self.notice(format!(
                    "normalised ZONE {} ({})",
                    usize::from(zone) + 1,
                    normalise.label()
                ));
            }
            Err(error) => {
                if let Some(card) = self.panel.sampler_edit.as_mut() {
                    card.preview = None;
                }
                let name = slot.draft.document.name.clone();
                self.notice(format!("{name} {error}"));
            }
        }
        self.patch_draft = Some(slot);
    }

    /// Re-measure one zone's root from the open draft's current playback region. On a hit the recompiled patch is published
    /// with `set_patch` and the card mirrors the draft's dirty flag; no document is written.
    fn detect_patch_root(&mut self, zone: u8) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let Some(mut slot) = self.patch_draft.take() else {
            self.notice("no patch draft is open".to_string());
            return;
        };
        if slot.device != selected {
            self.patch_draft = Some(slot);
            self.notice("no patch draft is open".to_string());
            return;
        }
        match acid_app::patch_library::draft_detect_zone_root(
            &mut slot.draft,
            usize::from(zone),
            rate,
        ) {
            Ok(detected) => {
                let root_hz = detected.root_hz;
                let mut words = acid_app::patch_library::detect_notice(usize::from(zone), root_hz);
                if root_hz.is_some() {
                    if let Some(warning) =
                        acid_app::patch_library::root_warning_notice(&detected.patch)
                    {
                        words.push_str("; ");
                        words.push_str(&warning);
                    }
                    if let Some(device) = self
                        .rack
                        .devices()
                        .iter()
                        .find(|device| device.number == slot.device)
                    {
                        device.state.set_patch(detected.patch);
                    }
                    let name = slot.draft.document.name.clone();
                    mirror_draft_card(&mut self.panel.sampler_edit, &name, slot.draft.dirty);
                }
                self.notice(words);
            }
            Err(error) => {
                if let Some(card) = self.panel.sampler_edit.as_mut() {
                    card.preview = None;
                }
                let name = slot.draft.document.name.clone();
                self.notice(format!("{name} {error}"));
            }
        }
        self.patch_draft = Some(slot);
    }

    /// Run one draft edit on the selected device's open draft: mutate the draft, publish the answered compiled patch
    /// with `set_patch` (never `adopt_patch`), mark the card dirty, and notice the verb. No document is written.
    fn draft_edit(
        &mut self,
        zone: u8,
        verb: &str,
        edit: impl FnOnce(
            &mut acid_app::patch_library::PatchDraft,
            f32,
        ) -> Result<
            Arc<acid_core::sampler::Patch>,
            acid_app::patch_library::ImportError,
        >,
    ) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let Some(mut slot) = self.patch_draft.take() else {
            self.notice("no patch draft is open".to_string());
            return;
        };
        if slot.device != selected {
            self.patch_draft = Some(slot);
            self.notice("no patch draft is open".to_string());
            return;
        }
        match edit(&mut slot.draft, rate) {
            Ok(patch) => {
                let warning = acid_app::patch_library::root_warning_notice(&patch);
                if let Some(device) = self
                    .rack
                    .devices()
                    .iter()
                    .find(|device| device.number == slot.device)
                {
                    device.state.set_patch(patch);
                }
                let name = slot.draft.document.name.clone();
                mirror_draft_card(&mut self.panel.sampler_edit, &name, slot.draft.dirty);
                let mut words = format!("{verb} ZONE {}", usize::from(zone) + 1);
                if let Some(warning) = warning {
                    words.push_str("; ");
                    words.push_str(&warning);
                }
                self.notice(words);
            }
            Err(error) => {
                if let Some(card) = self.panel.sampler_edit.as_mut() {
                    card.preview = None;
                }
                let name = slot.draft.document.name.clone();
                self.notice(format!("{name} {error}"));
            }
        }
        self.patch_draft = Some(slot);
    }

    /// Rename the open draft provisionally: publish the compiled draft and follow the title, writing no folder.
    fn draft_rename_patch(&mut self, old: &str, typed: &str) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let Some((_, dir)) = selected_patch_folder(&self.rack) else {
            self.notice("the selected device has no patch folder".to_string());
            return;
        };
        let Some(mut slot) = self.patch_draft.take() else {
            self.notice("no patch draft is open".to_string());
            return;
        };
        if slot.device != selected {
            self.patch_draft = Some(slot);
            self.notice("no patch draft is open".to_string());
            return;
        }
        match acid_app::patch_library::draft_rename(&mut slot.draft, &dir, typed) {
            Ok(name) => {
                let patch = acid_app::patch_library::draft_patch(&slot.draft, rate);
                if let Some(device) = self
                    .rack
                    .devices()
                    .iter()
                    .find(|device| device.number == slot.device)
                {
                    device.state.set_patch(patch);
                }
                mirror_draft_card(&mut self.panel.sampler_edit, &name, slot.draft.dirty);
            }
            Err(error) => {
                if let Some(card) = self.panel.sampler_edit.as_mut() {
                    card.preview = None;
                }
                self.notice(format!("{old} {error}"));
            }
        }
        self.patch_draft = Some(slot);
    }

    /// Stage a file into the open draft's folder: the card's `ADD A ZONE` under the draft model, using the path the
    /// sample browser's `LOAD` handed back. No document is written; the compiled draft is published and the card marked
    /// dirty.
    fn stage_draft_zone_from(&mut self, path: std::path::PathBuf) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let matching = self
            .patch_draft
            .as_ref()
            .is_some_and(|slot| slot.device == selected);
        if !matching {
            self.notice("no patch draft is open".to_string());
            return;
        }
        let Some(mut slot) = self.patch_draft.take() else {
            return;
        };
        match acid_app::patch_library::draft_stage_zone(&mut slot.draft, &path, rate) {
            Ok(done) => {
                let words = acid_app::patch_library::import_notice(&done, true);
                let name = done.name.clone();
                if let Some(device) = self
                    .rack
                    .devices()
                    .iter()
                    .find(|device| device.number == slot.device)
                {
                    device.state.set_patch(Arc::new(done.patch));
                }
                self.panel.reopen_sampler_edit(&name, slot.draft.dirty);
                self.notice(words);
            }
            Err(error) => {
                if let Some(card) = self.panel.sampler_edit.as_mut() {
                    card.preview = None;
                }
                let file = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.notice(format!("could not import {file}: {error}"));
            }
        }
        self.patch_draft = Some(slot);
    }

    /// Save the open draft: one write of the document (and folder move when renamed), fan the new name out to every
    /// device that named the old patch, publish the saved patch, and leave the card open clean.
    fn save_patch_draft(&mut self) {
        let Some(rate) = self.kit_rate else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let selected = self.rack.device().number;
        let Some((kind, dir)) = selected_patch_folder(&self.rack) else {
            self.notice("the selected device has no patch folder".to_string());
            return;
        };
        let Some(mut slot) = self.patch_draft.take() else {
            self.notice("no patch draft is open".to_string());
            return;
        };
        if slot.device != selected {
            self.patch_draft = Some(slot);
            self.notice("no patch draft is open".to_string());
            return;
        }
        if !slot.draft.dirty {
            self.patch_draft = Some(slot);
            return;
        }
        match save_draft_slot(&self.rack, &mut self.panel, &mut slot, kind, &dir, rate) {
            Ok(saved) => {
                if saved.old != saved.name {
                    self.notice(format!("renamed {} to {}", saved.old, saved.name));
                } else {
                    self.notice(format!("saved {}", saved.name));
                }
                self.patch_draft = Some(slot);
            }
            Err(error) => {
                let name = slot.draft.document.name.clone();
                self.notice(format!("could not save {name}: {error}"));
                self.patch_draft = Some(slot);
            }
        }
    }

    /// Answer whichever sample door opened the browser: once the browser has closed take the file `LOAD` handed back
    /// (none when the player cancelled) and run that door's body on it. A cancelled or dismissed browser writes nothing,
    /// and taking the door with the path means one door can never answer for the other.
    fn apply_sample_door(&mut self) {
        if self.panel.sample_browser.open {
            return;
        }
        let Some(door) = self.panel.sample_door.take() else {
            return;
        };
        let Some(path) = self.panel.sample_browser.loaded.take() else {
            return;
        };
        match door {
            panel_ui::SampleDoor::Vocoder(target) => self.land_vocoder_sample(target, path),
            panel_ui::SampleDoor::SamplerImport => self.import_sample_from(path),
            panel_ui::SampleDoor::DraftZone => self.stage_draft_zone_from(path),
            panel_ui::SampleDoor::RePlayer(number) => self.land_replayer_sample(number, path),
            panel_ui::SampleDoor::Chopper(number) => self.land_chopper_break(number, path),
        }
    }

    /// The vocoder's `MOD` door when `SOURCE` is `SAMPLE`: decode the file `LOAD` handed back through
    /// `persist::load_vocoder_sample` at the engine's rate, store it in the vocoder sample store and publish the looped
    /// modulator, with its stored name, on the slot the door names.
    ///
    /// The decode and the store are `persist`'s plain path functions. A file that will not decode is a `notice` — the
    /// slot keeps the sample it had.
    fn land_vocoder_sample(&mut self, target: panel_ui::SlotTarget, path: std::path::PathBuf) {
        let Some(rate) = self.sample_rate() else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let sample = match persist::load_vocoder_sample(&path, rate) {
            Ok(sample) => sample,
            Err(error) => {
                self.notice(format!("could not load {file}: {error}"));
                return;
            }
        };
        // The stored name is what the save writes, not the player's own path: the file is copied into the vocoder sample
        // store first, beside a taken name, so the document's reference cannot point outside the data directory.
        let wanted = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let stored = match persist::store_vocoder_sample(&path, &wanted, &persist::data_dir()) {
            Ok(stored) => stored,
            Err(error) => {
                self.notice(format!("could not store {file}: {error}"));
                return;
            }
        };
        let Some(slot) = target.slot(&self.panel) else {
            return;
        };
        slot.set_sample(Some(sample));
        slot.set_sample_name(Some(std::sync::Arc::from(stored.as_str())));
        self.panel.dirty = true;
        self.notice(format!("vocoder sample: {stored}"));
    }

    /// The RE-PLAYER's sample card `LOAD` door: import the chosen file into the sounds store, publish it on the device
    /// the door named, keep `START` when it still fits or clamp it to the new duration, and mark the session unsaved.
    ///
    /// The import, decode and store are `persist::import_sound` (raw); the state and panel landing is
    /// [`panel_ui::replayer_panel::land_replayer_sample`], the same function the live test calls. A file that will not
    /// decode is a `notice` and leaves the machine's old sample intact.
    fn land_replayer_sample(&mut self, number: usize, path: std::path::PathBuf) {
        let Some(rate) = self.sample_rate() else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let Some(shared) = self
            .rack
            .devices()
            .iter()
            .find(|device| device.number == number)
            .map(|device| std::sync::Arc::clone(&device.state))
        else {
            self.notice("no device there".to_string());
            return;
        };
        let data = persist::data_dir();
        match panel_ui::replayer_panel::land_replayer_sample(
            &mut self.panel,
            &shared,
            &path,
            rate,
            &data,
        ) {
            Ok(name) => {
                self.panel.dirty = true;
                self.notice(format!("replayer sample: {name}"));
            }
            Err(error) => {
                let file = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.notice(format!("could not import {file}: {error}"));
            }
        }
    }

    /// The CHOPPER's break card `LOAD` door: decode the chosen file whole to mono at the engine rate, normalise it to
    /// `CEILING`, store the WAV under `<data>/breaks/`, publish it and its bar markers on the device the door named, and
    /// mark the session unsaved.
    ///
    /// The import is `persist::import_break`; the state and panel landing is [`panel_ui::break_card::land_break`], the
    /// same function the live test calls. A file that will not decode is a `notice` and leaves the machine's old break
    /// intact.
    fn land_chopper_break(&mut self, number: usize, path: std::path::PathBuf) {
        let Some(rate) = self.sample_rate() else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let Some(shared) = self
            .rack
            .devices()
            .iter()
            .find(|device| device.number == number)
            .map(|device| std::sync::Arc::clone(&device.state))
        else {
            self.notice("no device there".to_string());
            return;
        };
        let data = persist::data_dir();
        match panel_ui::break_card::land_break(&mut self.panel, &shared, &path, rate, &data) {
            Ok(name) => {
                self.panel.dirty = true;
                self.notice(format!("chopper break: {name}"));
            }
            Err(error) => {
                let file = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.notice(format!("could not import {file}: {error}"));
            }
        }
    }

    /// Normalise a RE-PLAYER's stored sound in place through `replayer_panel::normalise_replayer_sample`, republish it
    /// under the same name on the named device and notice the mode. An error leaves the old sound and notices it.
    fn normalise_replayer_sample(&mut self, number: usize, normalise: Normalise) {
        let Some(rate) = self.sample_rate() else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let Some(shared) = self
            .rack
            .devices()
            .iter()
            .find(|device| device.number == number)
            .map(|device| std::sync::Arc::clone(&device.state))
        else {
            self.notice("no device there".to_string());
            return;
        };
        let data = persist::data_dir();
        match panel_ui::replayer_panel::normalise_replayer_sample(
            &mut self.panel,
            &shared,
            rate,
            normalise,
            &data,
        ) {
            Ok(name) => {
                self.panel.dirty = true;
                self.notice(format!("normalised {name} ({})", normalise.label()));
            }
            Err(error) => {
                let name = shared
                    .replayer_sound()
                    .map(|sound| sound.name.clone())
                    .unwrap_or_else(|| "sample".to_string());
                self.notice(format!("could not normalise {name}: {error}"));
            }
        }
    }

    /// The sampler's import: bring the chosen file in raw as a new patch and make the patch the machine plays from this
    /// frame.
    ///
    /// `patch_library` owns the work, a plain path function a test can call without a display. A file lands **and becomes
    /// what the machine plays** — the name goes into `want_patch`, which `fill_if_silent` resolves on the next frame
    /// that knows the rate.
    fn import_sample_from(&mut self, path: std::path::PathBuf) {
        let Some(rate) = self.sample_rate() else {
            self.notice("the stream is not open yet".to_string());
            return;
        };
        let Some((_, dir)) = selected_patch_folder(&self.rack) else {
            self.notice("the selected device has no patch folder".to_string());
            return;
        };
        let done = acid_app::patch_library::import_sample(
            &path,
            &dir,
            rate,
            acid_core::sampler::Tone::LAUNCH,
        );
        match done {
            Ok(done) => {
                let words = acid_app::patch_library::import_notice(&done, false);
                // The patch the import hands back is the one to play, from this frame.
                acid_app::sampler_patches::land_import(&self.rack.device().state, &done);
                self.panel.dirty = true;
                self.panel.sampler_refresh = true;
                self.notice(words);
                self.open_patch_draft(&done.name);
            }
            // The file's own name, in the kit browser's voice: the reason alone ("is not a WAV, MP3, FLAC, OGG or M4A file this build
            // sentence with no subject, and a player who dropped two files needs to know which one was refused.
            Err(error) => {
                let file = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.notice(format!("could not import {file}: {error}"))
            }
        }
    }

    fn apply_device_request(&mut self) {
        let Some(request) = self.panel.device_request.take() else {
            return;
        };
        match request {
            device::Request::Select(index) => {
                if self.rack.select(index) {
                    self.switched_device();
                } else {
                    // Only the keyboard can name a device the rack does not hold: `Ctrl+3` on a two-device rack. A cell
                    // click cannot, because the cell was drawn for a device that was there. Saying so beats a dead key.
                    self.notice("no device there".to_string());
                }
            }
            // The index the key was drawn for, not the one on the panel: each click carries its own.
            device::Request::ClickSolo { index, chain } => self.rack.click_solo(index, chain),
            device::Request::ClickKeyboardLock { index, chain } => {
                self.rack.click_keyboard_lock(index, chain)
            }
            device::Request::ClickAutomationLock { index, chain } => {
                self.rack.click_automation_lock(index, chain)
            }
            device::Request::ClickMute { index, chain } => self.rack.click_mute(index, chain),
            device::Request::Add(kind) => match self.rack.add(kind) {
                Ok(index) => {
                    self.rack.select(index);
                    self.switched_device();
                    let name = self.rack.device().name.clone();
                    // The rack is what a save writes, so a device added here is a change to the document: the next save
                    // carries it, and the lamp says one is due.
                    self.panel.dirty = true;
                    self.notice(format!("added {name}"));
                }
                // `add` never looks a device up, so this cannot arrive from here; the arm is what says the refusals are one
                // catalogue, and that a third would have to be answered here too.
                Err(device::AddError::NoSuchDevice) => {}
                Err(device::AddError::AtCapacity) => {
                    self.notice("eight devices is the limit".to_string())
                }
            },
            // The name is the rack's to decide: it trims, falls back to `ACID <number>`, and suffixes a collision. The
            // panel shows the answer, never the typed string, so a `BASS` typed twice reads `BASS (2)` on the card.
            device::Request::Rename(index, typed) => {
                let landed = self.rack.rename(index, &typed);
                // The card shows what the store answered, never what was typed: `BASS` typed twice lands as `BASS (2)`, and
                // a field that kept saying `BASS` would look like a rename that did nothing.
                if self.panel.device_card.open == Some(index) {
                    self.panel.device_card.name = landed;
                }
            }
            // A routing edit replaces one field of the device's filter and keeps the other two: the filter is the only
            // scope a message is filtered by, so nothing else may be rewritten on the way.
            device::Request::SetRole(index, role) => {
                if let Some(mut inputs) = self.rack.inputs(index).cloned() {
                    inputs.role = role;
                    self.rack.set_inputs(index, inputs);
                }
            }
            device::Request::SetPorts(index, ports) => {
                if let Some(mut inputs) = self.rack.inputs(index).cloned() {
                    inputs.ports = ports;
                    self.rack.set_inputs(index, inputs);
                }
            }
            device::Request::SetChannel(index, channel) => {
                if let Some(mut inputs) = self.rack.inputs(index).cloned() {
                    inputs.channel = channel;
                    self.rack.set_inputs(index, inputs);
                }
            }

            // A colour is the panel's business alone: nothing on the bus carries it, so nothing is published.
            device::Request::SetScheme(index, scheme) => self.rack.set_scheme(index, scheme),
            // Change the machine's **kind** in place. The old kind's undo cannot survive the language change, so the
            // song-edit session flushes while the old kind is still on the rack (its live pattern lands in the old
            // bank, which `change_kind` then converts or clears), then both undo histories are dropped, and only then
            // does the rack rebuild the slot. A refusal leaves everything as it was.
            device::Request::SetKind(index, kind) => apply_set_kind(
                &mut self.rack,
                &mut self.panel,
                &mut self.song_edit,
                &mut self.record,
                &mut self.song_sync,
                &mut self.patch_draft,
                &mut self.pending_patterns,
                index,
                kind,
            ),
            // A pick is a sound: its six launch positions land now, and its samples land with them when the rate is known.
            // A **user** patch's positions live in its document, so the one lookup answers a factory name and a folder alike
            // — and `adopt_patch` seeds the tone *and* publishes, which leaves the frame after it nothing to resolve.
            // An import is a file operation and the delete is a folder: both are `main`'s, because the patch folder
            // belongs to `persist`.
            device::Request::EditPatch(name) => {
                self.open_patch_draft(&name);
            }
            device::Request::DeletePatch(name) => {
                if deletes_pending_copy(self.patch_draft.as_ref(), &name) {
                    let slot = self
                        .patch_draft
                        .take()
                        .expect("checked by deletes_pending_copy");
                    cancel_draft_slot(&self.rack, &mut self.panel, slot);
                    self.notice(format!("discarded copy {name}"));
                } else {
                    let draft_folder = self.patch_draft.as_ref().and_then(|slot| {
                        (slot.draft.name == name || slot.draft.document.name == name)
                            .then(|| slot.draft.name.clone())
                    });
                    if let Some(folder) = draft_folder {
                        self.cancel_patch_draft();
                        self.delete_a_patch(&folder);
                    } else {
                        self.delete_a_patch(&name);
                    }
                }
            }
            device::Request::TrimZone { zone, region } => {
                self.draft_edit(zone, "trimmed", |draft, rate| {
                    acid_app::patch_library::draft_set_region(
                        draft,
                        usize::from(zone),
                        region,
                        rate,
                    )
                });
            }
            device::Request::RenamePatch { old, typed } => {
                self.draft_rename_patch(&old, &typed);
            }
            device::Request::SetZoneRange { zone, edge, key } => {
                self.draft_edit(zone, "edited", |draft, rate| {
                    acid_app::patch_library::draft_set_zone_range(
                        draft,
                        usize::from(zone),
                        edge,
                        key,
                        rate,
                    )
                });
            }
            device::Request::SetZoneRoot { zone, root_hz } => {
                self.draft_edit(zone, "edited", |draft, rate| {
                    acid_app::patch_library::draft_set_zone_root(
                        draft,
                        usize::from(zone),
                        root_hz,
                        rate,
                    )
                });
            }
            device::Request::DetectZoneRoot { zone } => {
                self.detect_patch_root(zone);
            }
            device::Request::SetZoneLevel { zone, level } => {
                self.draft_edit(zone, "edited", |draft, rate| {
                    acid_app::patch_library::draft_set_zone_level(
                        draft,
                        usize::from(zone),
                        level,
                        rate,
                    )
                });
            }
            device::Request::RemoveZone { zone } => {
                self.draft_edit(zone, "removed", |draft, rate| {
                    acid_app::patch_library::draft_remove_zone(draft, usize::from(zone), rate)
                });
            }
            device::Request::NormaliseZone { zone, normalise } => {
                self.normalise_patch_zone(zone, normalise);
            }
            device::Request::NormaliseRePlayerSample { device, normalise } => {
                self.normalise_replayer_sample(device, normalise);
            }
            device::Request::SavePatch => self.save_patch_draft(),
            device::Request::CancelPatch => {
                self.cancel_patch_draft();
            }
            device::Request::SetFmPatch(voice) => {
                let dir = acid_app::persist::data_dir();
                let banks = acid_app::persist::list_fm_banks(&dir);
                let (identity, patch) = acid_app::fm_banks::resolve(Some(&voice), &banks);
                let algo = patch.algorithm;
                let device = self.rack.device();
                if matches!(device.kind(), device::DeviceKind::Fm) {
                    // Keep the requested identity pending: if its bank vanished after the card was built, the next fill
                    // sees the mismatch against the published voice, falls back to FM INIT and raises the notice.
                    device.state.set_want_fm_patch(Some(voice));
                    device.state.set_fm_patch(patch, identity);
                    device.state.set_fm_algo(algo);
                    self.panel.dirty = true;
                }
            }
            device::Request::ImportFmSysex => {
                let picked = rfd::FileDialog::new()
                    .add_filter("DX7 SysEx", &["syx"])
                    .pick_file();
                if let Some(path) = picked {
                    let dir = acid_app::persist::data_dir();
                    match acid_app::persist::import_fm_sysex(&dir, &path) {
                        Ok(bank) => {
                            self.panel.patch_card.refresh = true;
                            self.notice(format!(
                                "imported {} FM voices from {}",
                                bank.voices.len(),
                                bank.name
                            ));
                        }
                        Err(error) => self.notice(format!("could not import SysEx: {error}")),
                    }
                }
            }
            device::Request::SetJuniorPatch(voice) => {
                let dir = acid_app::persist::data_dir();
                let banks = acid_app::persist::list_junior_banks(&dir);
                let (identity, patch) = acid_app::junior_banks::resolve(Some(&voice), &banks);
                let device = self.rack.device();
                if matches!(device.kind(), device::DeviceKind::Junior) {
                    // Keep the requested identity pending: if its bank vanished after the card was built, the next fill
                    // sees the mismatch against the published voice, falls back to JUNIOR INIT and raises the notice.
                    device.state.set_want_junior_patch(Some(voice));
                    device.state.set_junior_patch(patch, identity);
                    self.panel.dirty = true;
                }
            }
            device::Request::ImportJunoSysex => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Juno-106 SysEx", &["syx"])
                    .pick_file();
                if let Some(path) = picked {
                    let dir = acid_app::persist::data_dir();
                    match acid_app::persist::import_juno_sysex(&dir, &path) {
                        Ok(bank) => {
                            self.panel.patch_card.refresh = true;
                            self.notice(format!(
                                "imported {} JUNIOR voices from {}",
                                bank.voices.len(),
                                bank.name
                            ));
                        }
                        Err(error) => self.notice(format!("could not import SysEx: {error}")),
                    }
                }
            }
            device::Request::SetTexzyPatch(voice) => {
                let dir = acid_app::persist::data_dir();
                let banks = acid_app::persist::list_texzy_banks(&dir);
                let (identity, patch) = acid_app::texzy_banks::resolve(Some(&voice), &banks);
                let algo = patch.algorithm;
                if let Some(words) = acid_app::texzy_banks::missing_notice_with(&voice, &banks) {
                    self.notice(words);
                }
                let device = self.rack.device();
                if matches!(device.kind(), device::DeviceKind::Texzy) {
                    // Keep the requested identity pending: if its bank vanished after the card was built, the next fill
                    // sees the mismatch against the published voice, falls back to TEXZY INIT and raises the notice.
                    device.state.set_want_texzy_patch(Some(voice));
                    device.state.set_texzy_patch(patch, identity);
                    device.state.set_texzy_algo(algo);
                    self.panel.dirty = true;
                }
            }
            device::Request::SetCeazyPatch(voice) => {
                let dir = acid_app::persist::data_dir();
                let imported = acid_app::persist::list_ceazy_banks(&dir);
                let (identity, patch) = acid_app::ceazy_banks::resolve(Some(&voice), &imported);
                if let Some(words) = acid_app::ceazy_banks::missing_notice_with(&voice, &imported) {
                    self.notice(words);
                }
                let device = self.rack.device();
                if matches!(device.kind(), device::DeviceKind::Ceazy) {
                    // Keep the requested identity pending: if its bank vanished after the card was built, the next fill
                    // sees the mismatch against the published voice, falls back to CEAZY INIT and raises the notice.
                    device.state.set_want_ceazy_patch(Some(voice));
                    device.state.set_ceazy_patch(patch, identity);
                    self.panel.dirty = true;
                }
            }
            device::Request::ImportTx81zSysex => {
                let picked = rfd::FileDialog::new()
                    .add_filter("TX81Z SysEx", &["syx"])
                    .pick_file();
                if let Some(path) = picked {
                    let dir = acid_app::persist::data_dir();
                    match acid_app::persist::import_tx81z_sysex(&dir, &path) {
                        Ok(bank) => {
                            self.panel.patch_card.refresh = true;
                            self.notice(format!(
                                "imported {} TEXZY voices from {}",
                                bank.voices.len(),
                                bank.name
                            ));
                        }
                        Err(error) => self.notice(format!("could not import SysEx: {error}")),
                    }
                }
            }
            device::Request::ImportCeazySysex => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Casio CZ SysEx", &["syx"])
                    .pick_file();
                if let Some(path) = picked {
                    let dir = acid_app::persist::data_dir();
                    match acid_app::persist::import_ceazy_sysex(&dir, &path) {
                        Ok(bank) => {
                            self.panel.patch_card.refresh = true;
                            self.notice(format!(
                                "imported {} CEAZY voices from {}",
                                bank.voices.len(),
                                bank.name
                            ));
                        }
                        Err(error) => self.notice(format!("could not import SysEx: {error}")),
                    }
                }
            }
            device::Request::SetCorgyPatch(voice) => {
                let dir = acid_app::persist::data_dir();
                let imported = acid_app::persist::list_corgy_banks(&dir);
                let (identity, patch) = acid_app::corgy_banks::resolve(Some(&voice), &imported);
                if let Some(words) = acid_app::corgy_banks::missing_notice_with(&voice, &imported) {
                    self.notice(words);
                }
                let device = self.rack.device();
                if matches!(device.kind(), device::DeviceKind::Corgy) {
                    // Keep the requested identity pending: if its bank vanished after the card was built, the next fill
                    // sees the mismatch against the published voice, falls back to CORGY INIT and raises the notice.
                    device.state.set_want_corgy_patch(Some(voice));
                    device.state.set_corgy_patch(patch, identity);
                    self.panel.dirty = true;
                }
            }
            device::Request::ImportCorgySysex => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Korg M1 SysEx", &["syx"])
                    .pick_file();
                if let Some(path) = picked {
                    let dir = acid_app::persist::data_dir();
                    match acid_app::persist::import_corgy_sysex(&dir, &path) {
                        Ok(bank) => {
                            self.panel.patch_card.refresh = true;
                            self.notice(format!(
                                "imported {} CORGY voices from {}",
                                bank.voices.len(),
                                bank.name
                            ));
                        }
                        Err(error) => self.notice(format!("could not import SysEx: {error}")),
                    }
                }
            }
            device::Request::SetChopperBreak { bank, name } => {
                let Some(rate) = self.sample_rate() else {
                    self.notice("the stream is not open yet".to_string());
                    return;
                };
                if !matches!(self.rack.device().kind(), device::DeviceKind::Chopper) {
                    return;
                }
                let shared = std::sync::Arc::clone(&self.rack.device().state);
                let data = acid_app::persist::data_dir();
                match panel_ui::break_picker::land_break(
                    &mut self.panel,
                    &shared,
                    &bank,
                    &name,
                    rate,
                    &data,
                ) {
                    Ok(name) => self.notice(format!("chopper break: {name}")),
                    Err(error) => self.notice(format!("could not load break {name}: {error}")),
                }
            }
            device::Request::SetPatch(name) => {
                self.cancel_patch_draft();
                let state = self.rack.device().state.clone();
                match self.kit_rate {
                    Some(rate) => {
                        let kind = state.kind;
                        let root = acid_app::persist::patches_dir();
                        if !acid_app::sampler_patches::ships(&name)
                            && let Some(dir) = acid_app::patch_library::kind_dir(&root, kind)
                            && let Err(error) =
                                acid_app::patch_library::ensure_patch(&root, &dir, &name)
                        {
                            self.notice(format!("could not copy {name}: {error}"));
                            return;
                        }
                        state.set_want_patch(Some(name.clone()));
                        let mut problems = Vec::new();
                        if let Some(patch) = acid_app::patch_library::resolve_for_kind(
                            &root,
                            kind,
                            &name,
                            rate,
                            &mut problems,
                        ) {
                            state.adopt_patch(patch);
                        }
                        if let Some((source, error)) = problems.first() {
                            self.notice(format!("{source} {error}"));
                        }
                    }
                    // A factory launch needs no rate, so a pick made before the stream opens still moves the knobs; its
                    // samples follow through `fill_if_silent`, which is where a name no rate has reached lands.
                    None => {
                        state.set_want_patch(Some(name.clone()));
                        if let Some(launch) = acid_app::sampler_patches::launch(&name) {
                            state.seed_tone(launch);
                        }
                    }
                }
                self.panel.dirty = true;
            }
            // The last device cannot go, and the panel cannot see the rack, so the refusal is said here.
            device::Request::ConfirmRemove(index) => {
                let removed_info = self.rack.devices().get(index).map(|device| {
                    (
                        device.name.clone(),
                        self.rack.arrangement().track(device.number).is_some(),
                    )
                });
                self.song_edit.cancel(&mut self.rack, &mut self.panel);
                self.cancel_patch_draft();
                match self.rack.remove(index) {
                    Ok(()) => {
                        // The session file holds every device, so losing any of them changes what a save would write: the
                        // survivors keep their numbers and their names, and the one that went is the whole difference.
                        self.panel.dirty = true;
                        self.song_sync.mark_dirty();
                        self.record.reset(&mut self.panel);
                        if let Some((name, had_lane)) = removed_info
                            && had_lane
                        {
                            self.notice(format!("removed {name} and its song lane"));
                        }
                        // The card was about a device that is gone — and so is its mirror, which has to go with it or the next
                        // frame paints a name, a route and a removal for an index that is not there.
                        self.panel.close_device_card();
                        // Removing a device at or before the selection silently puts another machine on the panel, and that is a
                        // change of selection that never goes through `Request::Select` — so `bank_file`, which is about one
                        // device's bank, is cleared here too, and the timeline follows the new selection.
                        self.panel.songs.bank_file = None;
                        let number = self.rack.device().number;
                        sync_timeline_device(&mut self.panel, number);
                    }
                    Err(device::RemoveError::LastDevice) => {
                        self.notice("the last device cannot go".to_string())
                    }
                    Err(device::RemoveError::OutOfRange) => {}
                }
            }

            // A copy of the machine the card is about. The rack places it last under a distinct name; `main` does the one
            // thing a rack cannot — reads which kit the source names before the copy exists, and decodes it on the copy,
            // because a kit is a folder of WAVs and the sample rate is the audio device's.
            device::Request::Duplicate(index) => {
                match self.rack.duplicate(index) {
                    Ok(copy) => {
                        self.rack.select(copy);
                        self.switched_device();
                        let name = self.rack.device().name.clone();
                        // The card opens on the copy, so the name the rack landed on is the one the player sees.
                        self.panel.open_device_card(copy);
                        self.panel.dirty = true;
                        self.notice(format!("duplicated {name}"));
                    }
                    // The picker's own sentence: the same refusal `+` gives at eight machines.
                    Err(device::AddError::AtCapacity) => {
                        self.notice("eight devices is the limit".to_string())
                    }
                    // The card was a frame behind a removal: nothing to copy, and nothing worth saying.
                    Err(device::AddError::NoSuchDevice) => {}
                }
            }

            // A drag on the strip, released. The panel carries the machine's **number** because the cell it started on may name
            // a slot that has moved by the time the hand lets go; a number the rack no longer holds moves nothing at all.
            device::Request::MoveDevice { number, to } => {
                if let Some(from) = self
                    .rack
                    .devices()
                    .iter()
                    .position(|one| one.number == number)
                {
                    // The panel follows the machine that moved, which is the whole point of dragging it. When it was already
                    // the one showing, nothing about the panel changed and nothing in it is spent: dragging the cell you are
                    // on is not a device switch.
                    let was_on_the_panel = self.rack.selected() == from;
                    if from != to {
                        self.cancel_patch_draft();
                    }
                    if from != to && self.rack.move_device(from, to) {
                        self.rack.select(to);
                        if !was_on_the_panel {
                            self.switched_device();
                        }
                        // Strip order is what a save writes, so a reorder is a change to the document.
                        self.panel.dirty = true;
                    }
                }
            }
            // The question is the card's own state — `armed_remove` is the two-click switch CLEAR uses — so there is nothing
            // for the rack to do with the first click. The request is still sent, so the queue names everything the card can
            // say and `main`'s drain stays the whole catalogue of it.
            device::Request::AskRemove(_) => {}
            // The caret on the selected cell asks for this. The fill — the device's name, its route and the machine's
            // ports — happens below, on the frame the card opens, whichever of the two opened it.
            device::Request::Open(index) => {
                if index < self.rack.devices().len() {
                    self.panel.open_device_card(index);
                }
            }
            // The card's CLOSE key and its shield call this. `open` is a flag the card could clear itself, but the mirror it
            // is about is `main`'s reading of a device, so closing drops both in the one place that filled them.
            device::Request::Close => self.panel.close_device_card(),
            // The `+` asked for the picker: it is the card that offers the kinds there are, and it closes itself once a row
            // has answered.
            device::Request::OpenPicker => self.panel.open_device_picker(),
        }
    }

    /// Write the unsaved session to the separate recovery snapshot; no state or song file is touched.
    fn write_recovery(&mut self) {
        let dir = persist::data_dir();
        let saved = self.session_for_disk();
        if let Err(error) = persist::save_recovery(&dir, &saved) {
            self.notice(format!("could not write recovery snapshot: {error}"));
        }
    }

    /// Drop unsaved changes on purpose: the lamp clears and the crash snapshot goes.
    fn discard_unsaved(&mut self) {
        self.panel.dirty = false;
        if let Err(error) = persist::clear_recovery(&persist::data_dir()) {
            self.notice(format!(
                "discarded changes, but could not clear the recovery snapshot: {error}"
            ));
        }
    }

    /// Settle unsaved changes before an action that replaces the session; false means the player cancelled.
    fn confirm_replace(&mut self, action: &str) -> bool {
        if self.refused_version.is_some() {
            return true;
        }
        match settle_action(self.panel.dirty, self.panel.autosave) {
            Settle::Nothing => true,
            Settle::Save => self.save(),
            Settle::Ask => match prompt_save_changes(&format!("Save changes before {action}?")) {
                Some(true) => self.save(),
                Some(false) => {
                    self.discard_unsaved();
                    true
                }
                None => false,
            },
        }
    }

    /// Write the session, keeping the other 63 patterns from the bank as loaded. Returns whether every file the
    /// session names was written cleanly.
    fn save(&mut self) -> bool {
        let saved = self.session_for_disk();
        let dir = persist::data_dir();
        // The kit's folder, when it was edited: the name is in the document above, the samples are their own files. A folder
        // that would not write leaves the session unsaved, so SAVE is still the player's to press again.
        let kit_written = self.write_kit();
        let written = persist::save(&dir, &saved);
        let mut ok = written.is_ok() && kit_written;
        let written = written.map_err(|error| error.to_string());
        self.panel.write_finished(written, kit_written);
        // A session that came from a song keeps that file current: SAVE means "keep this", not "keep half of it".
        if let Some(name) = self.panel.songs.file.clone()
            && let Err(error) = persist::save_song(&dir, &name, &saved)
        {
            ok = false;
            self.panel.dirty = true;
            self.notice(format!("could not save the song {name}: {error}"));
        }
        if ok && let Err(error) = persist::clear_recovery(&dir) {
            self.notice(format!(
                "saved, but could not clear the recovery snapshot: {error}"
            ));
        }
        // A successful save is the player having chosen to overwrite: the refusal no longer holds the session out of
        // the autosave path, because the file it refused is now this session's own.
        if ok && self.refused_version.is_some() {
            self.refused_version = None;
        }
        ok && !self.panel.dirty
    }

    /// Load a song from the library and make it the session's own: the panel's switches are a song's settings, so they
    /// come back with it. Anything unsaved is written first, so a load never throws work away.
    fn load_song_now(&mut self, dir: &std::path::Path, name: &str) {
        let saved = match persist::load_song(dir, name) {
            Ok(saved) => saved,
            Err(error) => {
                self.notice(format!("could not load: {error}"));
                return;
            }
        };
        if !self.confirm_replace("loading another song") {
            return;
        }
        self.cancel_patch_draft();
        self.song_edit.cancel(&mut self.rack, &mut self.panel);
        self.rack.replace_from_saved(&saved);
        // The panel pointed into a rack that is gone: an open device card, a held swap and the selection itself all reset
        // against slot 0, which is the one machine the file puts first.
        self.panel.close_device_card();
        panel_ui::pattern_swap::adopt(&mut self.panel, self.rack.state(), self.rack.bank());
        self.pending_patterns.clear();
        self.after_document_load();
        self.panel.dirty = false;
        if let Err(error) = persist::clear_recovery(dir) {
            self.notice(format!(
                "loaded the song, but could not clear the recovery snapshot: {error}"
            ));
        }
        self.panel.songs.name = Some(name.to_string());
        self.panel.songs.file = Some(name.to_string());
        // A song's load replaces the rack, so the selected device's bank is the file's, not any bank file the session had.
        self.panel.songs.bank_file = None;
        // A song brings its own rack, so the rack file the session was on is not this one's.
        self.panel.songs.rack_file = None;
        // Every drum machine's kit is a folder of WAVs, decoded at the rate the running device plays at. Which machines want
        // one, and which kit, is `persist`'s to say: it is a property of the document, not of the load.
        self.kit_wanted = persist::wanted_kits(&saved);
        if let Some(rate) = self.kit_rate {
            self.load_wanted_kits(rate);
        }
        // A song from another machine names ports this one has not got. The devices keep the routing the file gave them — it
        // is worth keeping for the day the port comes back — and one line says which ports are missing.
        let missing = persist::unopened_ports(&saved, self.midi.enabled());
        if !missing.is_empty() {
            self.notice(format!(
                "ports this song names are not open: {}",
                missing.join(", ")
            ));
        }
        self.panel.tooltips = saved.tooltips;
        self.panel.autosave = saved.autosave;
        self.set_eco(saved.eco);
        if let Some(port) = saved.midi_input.clone() {
            // Added to the set rather than replacing it: the file names one port, and dropping the player's other
            // controllers because a song remembered one of them would be a surprise.
            self.midi.enable(port);
        }
        if let Some(card) = self.panel.songs.card.as_mut() {
            card.names = persist::list_songs(dir);
            card.name = name.to_string();
            card.open = Some(name.to_string());
        }
        self.panel.notify(format!("loaded {name}"));
    }

    /// Where a document save lands: the file the session is already on when the field was left blank, or the typed name made
    /// free so a new save never destroys a document by being given its name. `None` when there is nothing to name.
    ///
    /// One question, asked here: a song, a bank and a rack all land by the same rule — `save_target`, then a free name — and the
    /// three copies of these four lines were the same answer written three times. Which library it is comes from the catalogue
    /// ([`persist::Library`]), so the folder, the words in the errors and the free-name search cannot drift apart per family.
    fn save_name(
        &self,
        dir: &std::path::Path,
        library: persist::Library,
        current: Option<&str>,
        typed: &str,
    ) -> Option<String> {
        match persist::save_target(current, typed) {
            Some(persist::SaveTarget::InPlace(name)) => Some(name),
            Some(persist::SaveTarget::NewFile(name)) => Some(library.free_name(dir, &name)),
            None => None,
        }
    }
    /// Save the session's whole rack as a document under `typed`, or over the rack file it came from when the field was
    /// left blank.
    ///
    /// Where the file lands is `save_target`'s question — the same one a song and a bank ask — and a new name that is taken
    /// lands beside its namesake, so one rack can never destroy another by being given its name.
    fn save_rack_now(&mut self, dir: &std::path::Path, typed: &str) {
        let Some(name) = self.save_name(
            dir,
            persist::Library::RACKS,
            self.panel.songs.rack_file.as_deref(),
            typed,
        ) else {
            return;
        };
        // A rack file holds no panel state, but an edited kit's folder belongs to the machine that plays it, so it travels
        // with the machines exactly as a song's does.
        self.write_kit();
        let document = persist::RackDocument::of(&self.rack);
        match persist::save_rack(dir, &name, &document) {
            Ok(()) => {
                self.panel.songs.rack_file = Some(name.clone());
                if let Some(card) = self.panel.songs.card.as_mut() {
                    card.rack_names = persist::list_racks(dir);
                    card.rack_name = name.clone();
                    card.load_armed = None;
                }
                self.notice(format!("saved rack {name}"));
            }
            Err(error) => self.notice(format!("could not save the rack: {error}")),
        }
    }

    /// Load a rack document and make its machines the session's own: the rack replaces the rack, and nothing about the song
    /// — its name, its tempo — changes. Unsaved work is written first, as a song load does, so a click never throws away a
    /// session that only lived in memory.
    fn load_rack_now(&mut self, dir: &std::path::Path, name: &str) {
        let document = match persist::load_rack(dir, name) {
            Ok(document) => document,
            Err(error) => {
                self.notice(format!("could not load the rack: {error}"));
                return;
            }
        };
        if !self.confirm_replace("loading a rack") {
            return;
        }
        self.song_edit.cancel(&mut self.rack, &mut self.panel);
        self.cancel_patch_draft();
        let open_ports = self.midi.enabled();
        let recalled = rack_recall::recall(&mut self.rack, &mut self.panel, &document, open_ports);
        // A held controller request belongs to the machines that were playing, and they are gone.
        self.pending_patterns.clear();
        self.after_document_load();
        self.panel.songs.rack_file = Some(name.to_string());
        // Every drum machine's kit is a folder of WAVs, decoded at the rate the running device plays at; which machines want
        // one is `rack_recall`'s answer, and the decoding is this side's because it needs the device.
        self.kit_wanted = recalled.kits;
        if let Some(rate) = self.kit_rate {
            self.load_wanted_kits(rate);
        }
        if let Some(card) = self.panel.songs.card.as_mut() {
            card.rack_names = persist::list_racks(dir);
            card.rack_name = name.to_string();
            card.load_armed = None;
        }
        self.notice(format!("loaded rack {name}"));
        // Said after the load's own line, because a machine that cannot hear anything is the fact the player needs on the
        // status line, and the line holds one sentence at a time.
        if !recalled.unopened_ports.is_empty() {
            self.notice(format!(
                "ports this rack names are not open: {}",
                recalled.unopened_ports.join(", ")
            ));
        }
    }

    /// Save the selected device's bank under `typed`, or over the file it came from when the field was left blank.
    ///
    /// Where the file lands is `save_target`'s question — the same one the song's SAVE asks — and a new name that is taken lands
    /// beside its namesake, so one bank can never destroy another by being given its name.
    fn save_bank_now(&mut self, dir: &std::path::Path, typed: &str) {
        let Some(name) = self.save_name(
            dir,
            persist::Library::BANKS,
            self.panel.songs.bank_file.as_deref(),
            typed,
        ) else {
            return;
        };
        let envelope_entries = self
            .rack
            .device()
            .clip_automation
            .iter()
            .map(|(slot, envelopes)| persist::SavedClipEnvelopes {
                slot: *slot as u8,
                envelopes: envelopes.clone(),
            })
            .collect();
        let document = persist::BankDocument::of(
            self.rack.bank(),
            self.rack.device().kind(),
            envelope_entries,
        );
        match persist::save_bank(dir, &name, &document) {
            Ok(()) => {
                self.panel.songs.bank_file = Some(name.clone());
                if let Some(card) = self.panel.songs.card.as_mut() {
                    card.bank_names = persist::list_banks(dir);
                    card.bank_name = name.clone();
                    card.load_armed = None;
                }
                self.notice(format!("saved bank {name}"));
            }
            Err(error) => self.notice(format!("could not save the bank: {error}")),
        }
    }

    /// Load a bank file over the selected device's whole bank — all sixty-four patterns, opening on the first — and say so once
    /// if it was written on another machine. Unsaved work is written first, as a song load does, so a click never throws away a
    /// session that only lived in memory.
    fn load_bank_now(&mut self, dir: &std::path::Path, name: &str) {
        let document = match persist::load_bank(dir, name) {
            Ok(document) => document,
            Err(error) => {
                self.notice(format!("could not load the bank: {error}"));
                return;
            }
        };
        if !self.confirm_replace("loading a bank") {
            return;
        }
        self.song_edit.cancel(&mut self.rack, &mut self.panel);
        let destination_number = self.rack.device().number;
        let remapped = persist::clip_envelopes_for_device(
            &document.clip_automation,
            destination_number,
            &[destination_number],
        );
        self.rack
            .device_mut()
            .load_bank_with_envelopes(document.bank, remapped);
        // The panel was pointing into the bank that has just been replaced, so it re-reads the device's: a held swap belongs to
        // the patterns that are gone.
        panel_ui::pattern_swap::adopt(&mut self.panel, self.rack.state(), self.rack.bank());
        self.pending_patterns.clear();
        self.after_document_load();
        self.panel.dirty = true;
        self.panel.songs.bank_file = Some(name.to_string());
        if let Some(card) = self.panel.songs.card.as_mut() {
            card.bank_names = persist::list_banks(dir);
            card.load_armed = None;
            card.bank_name = name.to_string();
        }
        match persist::bank_kind_notice(&document.kind, self.rack.device().kind()) {
            Some(said) => self.notice(said),
            None => self.notice(format!("loaded bank {name}")),
        }
    }

    /// Record that `index` wants `name` once the rate is known, replacing whatever it wanted before: one entry per machine, so
    /// a second kit picked on the same device does not leave the first one queued behind it.
    fn want_kit(&mut self, index: usize, name: String) {
        self.kit_wanted.retain(|(wanted, _)| *wanted != index);
        self.kit_wanted.push((index, name));
    }

    /// Decode every kit the session has asked for, at `rate`. The list is taken before the loads: a load publishes a kit and
    /// may leave a notice, and neither may run while the list is borrowed.
    fn load_wanted_kits(&mut self, rate: f32) {
        for (index, name) in std::mem::take(&mut self.kit_wanted) {
            self.load_kit_now(index, &name, rate);
        }
    }

    /// Write the session into the library under `name`, and make that song the session's own. `as_copy` only changes the
    /// words: a copy lands under a name that is free, so saving one never overwrites the song it came from.
    fn write_song(&mut self, dir: &std::path::Path, name: &str, as_copy: bool) {
        // The kit's folder travels with the song's name for it, so a song that names an edited kit brings its samples too. A
        // folder that would not write leaves the session unsaved, so SAVE is still the player's to press again.
        self.write_kit();
        let saved = self.session_for_disk();
        match persist::save_song(dir, name, &saved) {
            Ok(()) => {
                self.panel.songs.name = Some(name.to_string());
                self.panel.songs.file = Some(name.to_string());
                if self.panel.kit_dirty.is_empty() {
                    self.panel.dirty = false;
                }
                let clear_failed = if !self.panel.dirty {
                    persist::clear_recovery(dir).err()
                } else {
                    None
                };
                // The session file remembers which song is open, or the next restart would open nothing. A failure here
                // does not lose the song, but it does lose the next launch's idea of which one is open, and the card would
                // then disagree with the disk — so the words below say it happened rather than the `let _ =` swallowing it.
                let remembered = persist::save(dir, &self.session_for_disk());
                if let Some(card) = self.panel.songs.card.as_mut() {
                    card.names = persist::list_songs(dir);
                    card.name = name.to_string();
                    card.open = Some(name.to_string());
                }
                self.notice(match (remembered, clear_failed) {
                    (Err(error), _) => {
                        format!("saved {name}, but the session file did not: {error}")
                    }
                    (Ok(()), Some(error)) => {
                        format!("saved {name}, but could not clear the recovery snapshot: {error}")
                    }
                    (Ok(()), None) if as_copy => format!("saved a copy as {name}"),
                    (Ok(()), None) => format!("saved {name}"),
                });
            }
            Err(error) => self.notice(format!("could not save: {error}")),
        }
    }

    /// The session as it should be written to disk: every machine, and the panel state that travels with the file.
    fn session_for_disk(&self) -> persist::SavedState {
        // One builder for the rack's bytes: every machine and the rack's own mix.
        let mut saved = persist::rack_to_saved(&self.rack);
        saved.arrangement = self.rack.arrangement().clone();
        if let Some(slot) = self.patch_draft.as_ref() {
            name_saved_draft(&mut saved, slot.device, &slot.draft.name);
        }
        // One name is all the save file holds: the first port the player turned on.
        saved.midi_input = self.midi.enabled().first().cloned();
        saved.song = self.panel.songs.name.clone();
        // The hover-help switch is panel state, so it is carried here rather than in `rack_to_saved`.
        saved.tooltips = self.panel.tooltips;
        saved.autosave = self.panel.autosave;
        saved.eco = self.panel.eco;
        saved
    }

    /// Say something on the status line. It survives the card that asked for it, and it clears itself.
    fn notice(&mut self, message: String) {
        self.panel.notify(message);
    }

    /// Say something about a kit: on the status line, and — while the browser is up — on the browser's own line, because the
    /// browser is the whole panel and a notice painted under a card is a notice nobody reads. One seam for every kit message:
    /// the load's failure, its per-voice problems, a copy's name, an import's hole, and the two "not running yet" refusals.
    fn kit_notice(&mut self, message: String) {
        if self.panel.kits.open {
            self.panel.kits.message = Some(message.clone());
        }
        self.notice(message);
    }
}

/// What one port's probe found: the name and the connection it opened, or the name and why it did not open.
type ProbeResult = Result<(String, midi::ports::MidiIn), (String, String)>;

/// Whether a probe result should be installed. A port turned off while the probe was in flight must not come back on its
/// own: the liveness check only drops ports the machine stopped reporting, so nothing would ever turn it off again.
fn still_wanted(enabled: &[String], name: &str) -> bool {
    enabled.iter().any(|wanted| wanted == name)
}

/// Owns the MIDI connections and the probe machinery.
///
/// A probe runs on its own thread and reports through a channel, so a missing or unplugged interface can never block a
/// frame. Each connection's handler runs on midir's thread and only writes atomics.
struct Midi {
    /// The ports to open, by name. A name whose port has gone away stays here, in the order the player turned them on: the
    /// device it feeds stays silent until that is decided, rather than quietly listening to whatever is left.
    enabled: Vec<String>,
    /// The live connections, one per enabled port that answered.
    inputs: Vec<(String, midi::ports::MidiIn)>,
    /// One for the app, not one per port: it answers "is there a MIDI input at all", and that question did not change.
    supervisor: midi::supervisor::MidiSupervisor,
    /// The probe in flight, if any: one result per port it tried, and the channel closes when the thread is done.
    pending: Option<std::sync::mpsc::Receiver<ProbeResult>>,
    /// Whether `enabled` has ever been filled from the machine. A session with no saved port opens the first the machine
    /// reports, which is the one the app opened on its own before it could hold more than one; a player who then turns
    /// every port off gets silence for the rest of the session, because the fill happens once.
    filled: bool,
    /// The rack's tempo cell: the same atomic every device's `SharedState` holds, shared with every router this app opens,
    /// so one clock — or one fader — is every engine's tempo at its next block.
    tempo: Arc<state::AtomicF32>,
    /// The published rack, for each router to load once per message: a clone of the swap, never a copy of its contents.
    bus: Arc<arc_swap::ArcSwap<device::BusState>>,
}

impl Midi {
    fn new(
        enabled: Vec<String>,
        tempo: Arc<state::AtomicF32>,
        bus: Arc<arc_swap::ArcSwap<device::BusState>>,
    ) -> Self {
        let mut enabled = enabled;
        if midi::ports::only_virtual_through(&enabled) {
            // An old session auto-opened ALSA's virtual loopback. Forget it so the first probe picks a real port.
            enabled.clear();
        }
        Self {
            filled: !enabled.is_empty(),
            enabled,
            inputs: Vec::new(),
            supervisor: midi::supervisor::MidiSupervisor::new(),
            pending: None,
            tempo,
            bus,
        }
    }

    /// The ports the app is holding open, by name: what the card ticks, and what the session remembers.
    fn enabled(&self) -> &[String] {
        &self.enabled
    }

    /// The ports that answered. Not the same list as `enabled`: an unplugged port is still held.
    fn connected(&self) -> Vec<&str> {
        self.inputs.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// Open a port, and probe straight away: the player asked for this one.
    fn enable(&mut self, port: String) {
        if self.enabled.iter().any(|name| name == &port) {
            return;
        }
        self.enabled.push(port);
        self.supervisor.probe_now();
    }

    /// Close a port and forget it. Dropping the connection here is what stops it delivering, at once.
    fn disable(&mut self, port: &str) {
        self.enabled.retain(|name| name != port);
        self.inputs.retain(|(name, _)| name != port);
    }

    /// Start a probe unless one is already running or the supervisor is waiting.
    fn probe_if_due(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        if self.pending.is_some() || !self.supervisor.should_probe(now) {
            return;
        }
        // A session with no saved port opens the first the machine reports. Once: a player who turns every port off gets
        // silence for the rest of the session, which is what the card's unticked rows say.
        if !self.filled {
            match midi::ports::list_ports() {
                Ok(names) => {
                    self.enabled = midi::ports::opened_by_default(&names);
                    self.filled = true;
                }
                // Nothing to enumerate yet: count it like any other failed probe and try again in a moment.
                Err(_) => {
                    self.supervisor.on_error(now);
                    return;
                }
            }
        }
        // Ask the port list, once, whether the connections are still there. Opening a second connection to find out would
        // make every note arrive twice, which is exactly the "one press writes two steps" report. An enumeration that
        // fails counts as "still there": dropping a working connection over a transient error is the worse mistake.
        if let Ok(listed) = midi::ports::list_ports() {
            self.inputs
                .retain(|(name, _)| listed.iter().any(|listed| listed == name));
        }
        let missing: Vec<String> = self
            .enabled
            .iter()
            .filter(|name| !self.inputs.iter().any(|(open, _)| open == *name))
            .cloned()
            .collect();
        if missing.is_empty() {
            // Everything it wants is open — or it wants nothing, which is a settled state and not a retry.
            self.supervisor.on_success(now);
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        // The two cells the MIDI thread needs, cloned once per probe round: the router never sees the rack.
        let tempo = Arc::clone(&self.tempo);
        let bus = Arc::clone(&self.bus);
        // A live pad or a mapped controller must wake an idle frame, or its row cannot flash until the pointer moves: notes
        // and controllers repaint, while clock and transport bytes stay quiet.
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            for name in missing {
                // One router per connection, because a note gate and a clock follower belong to a port: two ports sharing
                // an "already down" set would swallow a press on the second keyboard.
                let bus = Arc::clone(&bus);
                let repaint = repaint.clone();
                let mut router = midi::route::Router::new(name.as_str(), Arc::clone(&tempo));
                let result = midi::ports::MidiIn::open_named(&name, move |_, bytes| {
                    router.on_message(&bus.load(), bytes);
                    if midi::message::parse(bytes).is_some_and(|event| event.wakes_panel()) {
                        repaint.request_repaint();
                    }
                })
                .map(|input| (name.clone(), input))
                .map_err(|error| (name, error.to_string()));
                // A receiver that has gone away means the app is closing: drop the connection and stop opening more.
                if tx.send(result).is_err() {
                    return;
                }
            }
        });
    }

    /// Collect what the probe found, if anything, and update the supervisor.
    fn poll(&mut self) {
        // Taken out so the drain below can push into `inputs`; put back if the thread is still opening ports, because a
        // result sent after the channel was dropped would close the connection it carries.
        let Some(rx) = self.pending.take() else {
            return;
        };
        let mut opened = 0;
        let mut failed = 0;
        let mut first_error: Option<String> = None;
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(Ok((name, input))) => {
                    // A port the player turned off while the probe was in flight must not come back on its own: nothing
                    // else would take it away again, so the result is dropped here and the connection with it.
                    if !still_wanted(&self.enabled, &name) {
                        continue;
                    }
                    self.inputs.push((name, input));
                    opened += 1;
                }
                Ok(Err((name, message))) => {
                    failed += 1;
                    if first_error.is_none() {
                        first_error = Some(format!("{name}: {message}"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        if !done {
            self.pending = Some(rx);
        }
        let now = std::time::Instant::now();
        if opened > 0 {
            self.supervisor.on_success(now);
        } else if failed > 0
            && matches!(
                self.supervisor.on_error(now),
                midi::supervisor::MidiAction::GiveUp
            )
        {
            // Said once, when the retries run out, instead of once per probe round. The name stays held regardless: a
            // controller that comes back is opened again, and one that does not is the player's to turn off.
            let reason = first_error.unwrap_or_else(|| "no MIDI input answered".to_string());
            eprintln!("takka-acid: {reason} — giving up on the MIDI input (RETRY in settings, F2)");
        }
    }

    /// Try again now, whatever the supervisor thinks.
    fn reprobe(&mut self) {
        self.supervisor.probe_now();
    }
}

/// Print what the app makes of each MIDI note, so a player can compare it with the note they pressed.
///
/// Two names appear per line on purpose. `keyboard` is what the note is called on a keyboard (MIDI 60 is C4); `app` is
/// what the panel stores and shows, which comes from the instrument's own register — its C sits at MIDI 33, nine
/// semitones below a keyboard's, so the app's name runs three semitones sharp of the keyboard's. Seeing both is the only
/// way to tell a transposed keyboard from a mismatched register.
fn print_midi_map() {
    println!("note  keyboard  app writes  app shows  sounds");
    for note in 21..=108u8 {
        let (pitch, octave) = acid_app::ui::edit::from_midi_note(note);
        let label = acid_app::ui::edit::pitch_name(pitch, octave);
        let hz = acid_core::pitch::step_hz(pitch, octave);
        let solid = if note % 12 == 0 { " <-- a C key" } else { "" };
        println!(
            "{note:>4}  {:>8}  {pitch:>9?} {octave:>2}  {label:>9}  {hz:>7.1} Hz{solid}",
            midi::message::concert_name(note)
        );
    }
}

#[cfg(test)]
mod tests {
    use acid_core::engine::Engine;
    use acid_core::factory::launcher;
    use std::sync::Arc;

    use super::{
        Midi, apply_performance_requests, apply_set_kind, mirror_timeline_face, still_wanted,
    };

    /// The request drain is the seam between the MIDI thread and `main`: a Play request starts the rack,
    /// a device focus selects that slot and reports the switch, and a pattern request lands on the bar queue.
    #[test]
    fn the_performance_request_drain_applies_transport_focus_and_pattern() {
        let mut rack =
            acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(acid_app::device::DeviceKind::Acid).unwrap();
        let mut panel = acid_app::ui::PanelState::default();
        let requests = acid_app::midi::performance::Requests {
            play: true,
            ..Default::default()
        };
        assert!(!apply_performance_requests(&mut rack, &mut panel, requests));
        assert!(rack.is_playing(), "Play starts transport through the drain");

        let focused = acid_app::midi::performance::Requests {
            device_slot: Some(1),
            ..Default::default()
        };
        assert!(apply_performance_requests(&mut rack, &mut panel, focused));
        assert_eq!(rack.selected(), 1);
        assert_eq!(rack.performance().focus_device(), rack.device().number);

        let pattern = acid_app::midi::performance::Requests {
            pattern_slot: Some((acid_app::midi::performance::DeviceScope::Focused, 3)),
            ..Default::default()
        };
        let _ = apply_performance_requests(&mut rack, &mut panel, pattern);
        assert_eq!(rack.state().take_pattern_request(), Some(3));
    }
    /// A MIDI focus on the device already on the panel does not report a switch, but it still clears `RACK` in an open
    /// timeline face; an invalid slot leaves the face alone.
    #[test]
    fn midi_focus_on_the_current_device_clears_rack_without_reporting_a_switch() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::Requests;
        use acid_app::persist::SavedState;
        use acid_app::ui::PanelState;

        let mut rack = Rack::from_saved(&SavedState::default());
        rack.add(DeviceKind::Acid).expect("room for two devices");
        let number = rack.device().number;
        let mut panel = PanelState {
            timeline: true,
            ..PanelState::default()
        };
        panel.timeline_view.selected_device = Some(number);
        panel.timeline_view.selected_rack = true;
        panel.timeline_view.selected_placement = Some((number, 0));
        panel.timeline_view.selected_lane = 1;
        panel.timeline_view.selected_point = Some(0);
        panel.timeline_view.lane_scroll = 1;

        let focused = Requests {
            device_slot: Some(rack.selected()),
            ..Default::default()
        };
        assert!(!apply_performance_requests(&mut rack, &mut panel, focused));
        assert!(!panel.timeline_view.selected_rack, "focus clears RACK");
        assert_eq!(panel.timeline_view.selected_device, Some(number));
        assert_eq!(
            panel.timeline_view.selected_placement,
            Some((number, 0)),
            "the same device keeps its clip placement"
        );
        assert_eq!(panel.timeline_view.selected_lane, 1);
        assert_eq!(panel.timeline_view.selected_point, Some(0));
        assert_eq!(panel.timeline_view.lane_scroll, 1);

        panel.timeline_view.selected_rack = true;
        let invalid = Requests {
            device_slot: Some(99),
            ..Default::default()
        };
        assert!(!apply_performance_requests(&mut rack, &mut panel, invalid));
        assert!(
            panel.timeline_view.selected_rack,
            "an out-of-range slot does nothing"
        );
    }

    /// `sync_timeline_device` follows the selected device into an open timeline face, clearing RACK and the clip
    /// placement only when the device changes, and leaves a closed face untouched.
    #[test]
    fn sync_timeline_device_follows_the_open_face_and_leaves_it_alone_when_closed() {
        use acid_app::ui::PanelState;

        let mut panel = PanelState {
            timeline: true,
            ..PanelState::default()
        };
        panel.timeline_view.selected_device = Some(1);
        panel.timeline_view.selected_rack = true;
        panel.timeline_view.selected_placement = Some((1, 0));
        panel.timeline_view.selected_lane = 2;
        panel.timeline_view.selected_point = Some(4);
        panel.timeline_view.lane_scroll = 2;
        panel.timeline_view.lane_scroll_accum = 7.0;
        panel.timeline_view.env_lane = 1;
        panel.timeline_view.env_point = Some(3);
        panel.timeline_view.env_scroll = 1;
        panel.timeline_view.env_scroll_accum = 5.0;

        // Same device: RACK clears, the clip placement and lane selection survive.
        super::sync_timeline_device(&mut panel, 1);
        assert_eq!(panel.timeline_view.selected_device, Some(1));
        assert!(!panel.timeline_view.selected_rack, "sync clears RACK");
        assert_eq!(panel.timeline_view.selected_placement, Some((1, 0)));
        assert_eq!(panel.timeline_view.selected_lane, 2);
        assert_eq!(panel.timeline_view.lane_scroll, 2);

        // Different device: RACK clears along with placement and the lane/clip-envelope selection and scroll.
        super::sync_timeline_device(&mut panel, 2);
        assert_eq!(panel.timeline_view.selected_device, Some(2));
        assert!(!panel.timeline_view.selected_rack);
        assert_eq!(panel.timeline_view.selected_placement, None);
        assert_eq!(panel.timeline_view.selected_lane, 0);
        assert_eq!(panel.timeline_view.selected_point, None);
        assert_eq!(panel.timeline_view.lane_scroll, 0);
        assert_eq!(panel.timeline_view.lane_scroll_accum, 0.0);
        assert_eq!(panel.timeline_view.env_lane, 0);
        assert_eq!(panel.timeline_view.env_point, None);
        assert_eq!(panel.timeline_view.env_scroll, 0);
        assert_eq!(panel.timeline_view.env_scroll_accum, 0.0);

        // Closed: the face is not touched at all.
        panel.timeline = false;
        panel.timeline_view.selected_device = Some(2);
        panel.timeline_view.selected_rack = true;
        panel.timeline_view.selected_placement = Some((2, 0));
        super::sync_timeline_device(&mut panel, 3);
        assert_eq!(panel.timeline_view.selected_device, Some(2));
        assert!(panel.timeline_view.selected_rack);
        assert_eq!(panel.timeline_view.selected_placement, Some((2, 0)));
    }

    /// Closing the timeline face clears `MAX`, so reopening it starts unmaximised while the editor is open.
    #[test]
    fn closing_the_timeline_face_clears_max_so_reopening_starts_unmaximised() {
        use acid_app::arrangement::Arrangement;
        use acid_app::automation::{AutomationLane, AutomationTarget};
        use acid_app::device::Rack;
        use acid_app::persist::SavedState;
        use acid_app::ui::PanelState;

        let mut rack = Rack::from_saved(&SavedState::default());
        let mut arrangement = Arrangement::default();
        arrangement
            .track_mut_or_insert(1)
            .automation
            .push(AutomationLane::new(AutomationTarget::Volume { device: 1 }));
        *rack.arrangement_mut() = arrangement;
        let mut panel = PanelState {
            timeline: true,
            ..PanelState::default()
        };
        panel.timeline_view.selected_device = Some(1);
        panel.timeline_view.auto_max = true;
        mirror_timeline_face(&rack, &mut panel);
        assert!(
            panel.timeline_view.auto_max,
            "the open timeline face keeps MAX"
        );

        panel.timeline = false;
        mirror_timeline_face(&rack, &mut panel);
        assert!(!panel.timeline_view.auto_max, "closing the face clears MAX");

        panel.timeline = true;
        mirror_timeline_face(&rack, &mut panel);
        assert!(
            !panel.timeline_view.auto_max,
            "reopening the timeline face starts unmaximised"
        );
    }
    /// `NEW` replaces the whole session with the single-303 starter a first run opens on, named `New song` and unsaved,
    /// from any face — not just the selected device.
    #[test]
    fn starting_a_new_song_resets_the_rack_to_the_single_303_starter_named_new_song() {
        let demo = acid_app::demo::songs().remove(0);
        let mut rack = acid_app::device::Rack::from_saved(&demo.state);
        assert!(
            rack.devices().len() > 1,
            "the fixture starts as a full rack"
        );
        let mut panel = acid_app::ui::PanelState::default();
        panel.songs.name = Some("Old song".to_string());
        panel.songs.file = Some("Old song".to_string());
        panel.songs.bank_file = Some("Old bank".to_string());
        panel.songs.rack_file = Some("Old rack".to_string());

        let saved = super::reset_to_new_song(&mut rack, &mut panel);

        assert_eq!(saved, acid_app::demo::seed());
        assert_eq!(rack.devices().len(), 1, "one machine remains");
        assert_eq!(
            rack.device().kind(),
            acid_app::device::DeviceKind::Acid,
            "the starter is a single 303"
        );
        assert_eq!(
            *rack.device().bank.get(0),
            *acid_app::persist::new_song().devices[0].bank.get(0),
            "the starter phrase is the new pattern"
        );
        assert_eq!(rack.tempo_bpm(), saved.bpm);
        assert_eq!(
            rack.song_runtime().source(),
            acid_app::song::PlaybackSource::Pattern,
            "the timeline source returns to the selected pattern"
        );
        assert_eq!(
            panel.songs.name.as_deref(),
            Some(acid_app::demo::NEW_SONG),
            "the session is named as a new song"
        );
        assert!(panel.songs.file.is_none());
        assert!(panel.songs.bank_file.is_none());
        assert!(panel.songs.rack_file.is_none());
    }
    /// The eco switch's decision, held by itself: the flag the panel draws and the flag the mixer factory reads move together,
    /// and only a real change asks for the stream to be rebuilt.
    #[test]
    fn only_a_real_change_of_the_eco_flag_reopens_the_stream() {
        let mut panel = acid_app::ui::PanelState::default();
        let flag = std::sync::atomic::AtomicBool::new(false);
        assert!(
            !super::store_eco(&mut panel, &flag, false),
            "a load that carries the flag the session already had costs no silence"
        );
        assert!(!flag.load(std::sync::atomic::Ordering::Relaxed));

        assert!(
            super::store_eco(&mut panel, &flag, true),
            "the switch asks for a reopen"
        );
        assert!(panel.eco, "the panel draws eco on");
        assert!(
            flag.load(std::sync::atomic::Ordering::Relaxed),
            "and the mixer factory will size eco's lines at its next open"
        );

        assert!(
            !super::store_eco(&mut panel, &flag, true),
            "asking for what is already set changes nothing"
        );
        assert!(super::store_eco(&mut panel, &flag, false), "and back again");
        assert!(!panel.eco && !flag.load(std::sync::atomic::Ordering::Relaxed));
    }

    /// A rack whose first device holds one single-step pattern in a clean bank, named so the notice cannot mirror the old
    /// kind's caption.
    fn acid_with_one_step() -> acid_app::device::Rack {
        let mut rack =
            acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.rename(0, "BASS");
        let mut bank = acid_core::bank::PatternBank::new_empty();
        let mut pattern =
            acid_core::pattern::Pattern::empty_in(acid_core::pattern::Grid::Sixteenth);
        pattern.steps[0] = acid_core::pattern::Step::note(acid_core::pitch::Pitch::C, 0);
        bank.replace(0, pattern);
        let device = rack
            .device_mut_at(0)
            .expect("the default rack has one device");
        device.bank = bank;
        device.state.set_pattern(std::sync::Arc::new(pattern));
        rack
    }

    /// The `Request::SetKind` drain clears both undo histories before changing the slot, converts the bank through the
    /// pattern-language rule, marks the session and song sync dirty, and notices the exact change without naming the old
    /// kind. A same-kind request still marks the song sync dirty, which this pins because a republish alone would already
    /// make `sync` report a change.
    #[test]
    fn set_kind_clears_undo_converts_patterns_marks_dirty_and_notices() {
        use acid_app::device::{DeviceKind, KindChange, kind_change_notice};

        let mut rack = acid_with_one_step();
        let mut panel = acid_app::ui::PanelState::default();
        let mut song_edit = acid_app::song_edit::SongEdit::new();
        let mut record = acid_app::record::Controller::new();
        let mut song_sync = acid_app::song::SongSync::new();
        let mut draft = None;
        let mut pending = std::collections::BTreeMap::new();

        song_edit.remember(&rack);
        assert_eq!(song_edit.undo_depth(), 1);
        panel.record.undo_available = true;
        panel.dirty = false;
        panel.songs.bank_file = Some("OLD".to_string());
        assert!(song_sync.sync(&rack), "the fresh song sync has work to do");
        assert!(!song_sync.sync(&rack), "and is clean before the change");

        apply_set_kind(
            &mut rack,
            &mut panel,
            &mut song_edit,
            &mut record,
            &mut song_sync,
            &mut draft,
            &mut pending,
            0,
            DeviceKind::Fm,
        );

        assert_eq!(rack.devices()[0].kind(), DeviceKind::Fm);
        let converted = rack.devices()[0].bank.get(0);
        assert_eq!(converted.note_count(), 1, "the step pattern became a note");
        assert!(converted.steps[0].on, "the step half stays with it");
        assert_eq!(song_edit.undo_depth(), 0, "song-edit undo is dropped");
        assert!(!panel.record.undo_available, "record undo is dropped");
        assert!(panel.dirty, "the session is marked dirty");
        assert!(panel.songs.bank_file.is_none(), "the bank file is spent");
        let expected = kind_change_notice(
            "BASS",
            DeviceKind::Fm,
            KindChange {
                lost: 0,
                converted: 1,
            },
        );
        assert_eq!(
            panel.notice.as_ref().map(|(text, _)| text.as_str()),
            Some(expected.as_str())
        );
        assert!(
            !panel.notice.as_ref().unwrap().0.contains("ACID"),
            "the notice names the new kind, never the old one"
        );
        assert!(song_sync.sync(&rack), "the change dirtied the song sync");
        assert!(!song_sync.sync(&rack));

        // Same kind is a no-op on the rack, so only `mark_dirty` can make `sync` publish.
        apply_set_kind(
            &mut rack,
            &mut panel,
            &mut song_edit,
            &mut record,
            &mut song_sync,
            &mut draft,
            &mut pending,
            0,
            DeviceKind::Fm,
        );
        assert!(
            song_sync.sync(&rack),
            "a same-kind SetKind still marks the song sync dirty"
        );
    }

    /// A `SetKind` for a device that is not on the panel changes its slot without moving the selection, the editor's
    /// step, the panel's pattern, or the focused device.
    #[test]
    fn set_kind_on_an_unselected_device_leaves_selection_and_face_alone() {
        use acid_app::device::{DeviceKind, Rack};

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.rename(0, "FIRST");
        let second = rack.add(DeviceKind::Acid).expect("room for a second");
        rack.rename(second, "SECOND");
        let empty = acid_core::pattern::Pattern::empty_in(acid_core::pattern::Grid::Sixteenth);
        let device = rack.device_mut_at(second).expect("the added device");
        device.bank = acid_core::bank::PatternBank::new_empty();
        device.state.set_pattern(std::sync::Arc::new(empty));
        rack.select(0);
        let first_pattern = rack.devices()[0].state.pattern();
        let first_number = rack.devices()[0].number;
        rack.performance().set_focus_device(first_number);

        let pattern_id = acid_core::bank::PatternBank::id_of(rack.devices()[0].bank.current());
        let mut panel = acid_app::ui::PanelState {
            selected: 9,
            pattern: first_pattern.clone(),
            pattern_id,
            device_card: acid_app::ui::device_card::Card {
                open: Some(0),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut song_edit = acid_app::song_edit::SongEdit::new();
        let mut record = acid_app::record::Controller::new();
        let mut song_sync = acid_app::song::SongSync::new();
        let mut draft = None;
        let mut pending = std::collections::BTreeMap::new();

        apply_set_kind(
            &mut rack,
            &mut panel,
            &mut song_edit,
            &mut record,
            &mut song_sync,
            &mut draft,
            &mut pending,
            second,
            DeviceKind::Fm,
        );

        assert_eq!(rack.devices()[second].kind(), DeviceKind::Fm);
        assert_eq!(rack.selected(), 0, "the selection stays where it was");
        assert_eq!(rack.devices()[0].kind(), DeviceKind::Acid);
        assert_eq!(panel.selected, 9, "the editor's step is untouched");
        assert_eq!(panel.pattern_id, pattern_id, "the pattern id stays");
        assert!(
            std::sync::Arc::ptr_eq(&panel.pattern, &first_pattern),
            "the panel's pattern stays on the selected device"
        );
        assert_eq!(
            rack.performance().focus_device(),
            first_number,
            "the focused device stays"
        );
        assert_eq!(panel.device_card.open, Some(0), "the card stays put");
        assert_eq!(
            panel.notice.as_ref().map(|(text, _)| text.as_str()),
            Some("changed SECOND to FM")
        );
    }

    /// A `Midi` with no rack behind it: the roster is all these tests touch, and a real `MidiIn` would need a device.
    fn midi_for_test(enabled: Vec<String>) -> Midi {
        Midi::new(
            enabled,
            Arc::new(acid_app::state::AtomicF32::new(130.0)),
            Arc::new(arc_swap::ArcSwap::from_pointee(
                acid_app::device::BusState {
                    slots: Vec::new(),
                    routes: Vec::new(),
                    global: Arc::new(acid_app::device::GlobalMix::default()),
                    numbers: Vec::new(),
                    performance: Arc::new(acid_app::midi::performance::PerformanceState::new()),
                    song: acid_app::song::SongRuntime::new(),
                },
            )),
        )
    }
    #[test]
    fn a_saved_virtual_through_port_is_forgotten_at_startup() {
        let midi = midi_for_test(vec!["Midi Through:Midi Through Port-0 14:0".to_string()]);
        assert!(
            midi.enabled().is_empty(),
            "the first probe will choose a real port instead of Midi Through"
        );
        assert!(
            !midi.filled,
            "the first probe must still run instead of treating the empty list as settled"
        );
    }

    /// Each port is one entry in a set, and turning one off cannot disturb another. No device is needed: the roster is
    /// bookkeeping, and the connections it drops are only ever the ones it was handed.
    #[test]
    fn ports_are_a_set_and_turning_one_off_leaves_the_rest() {
        let mut midi = midi_for_test(Vec::new());
        midi.enable("KeyStep".to_string());
        midi.enable("nanoKONTROL".to_string());
        midi.enable("KeyStep".to_string());
        assert_eq!(midi.enabled(), ["KeyStep", "nanoKONTROL"], "once, in order");

        midi.disable("KeyStep");
        assert_eq!(midi.enabled(), ["nanoKONTROL"]);
        assert!(midi.connected().is_empty(), "nothing has been opened");
    }

    /// The window this closes: a probe round computes what to open, the player unticks one of those ports while the thread
    /// is still opening them, and its success lands afterwards. Installing it would play a port the card shows as off, and
    /// nothing would ever take it away again — the liveness check only drops ports the machine stopped reporting.
    #[test]
    fn a_probe_result_is_kept_only_while_its_port_is_still_wanted() {
        let wanted = ["KeyStep".to_string()];
        assert!(still_wanted(&wanted, "KeyStep"));
        assert!(!still_wanted(&wanted, "nanoKONTROL"));
        assert!(!still_wanted(&[], "KeyStep"), "everything off means off");
    }

    /// Offline stand-in for the plan's "listen to the loop" step: nothing in the render may jump hard
    /// Offline stand-in for the plan's "listen to the loop" step: the wrap from step 15 back to step 0 must not jump.
    ///
    /// The measurement is taken *at the wrap*, not over the whole buffer: an accent's filter kick is a deliberately
    /// steep, bright attack, and a global maximum would report that as a click. A discontinuity at the wrap would show up
    /// as a step between adjacent samples no other part of the phrase produces.
    #[test]
    fn the_demo_pattern_loops_without_a_click_at_the_wrap() {
        let sr = 48_000.0;
        let mut e = Engine::new(sr);
        e.set_pattern(Arc::new(launcher()));
        e.set_bpm(130.0);
        e.start();
        // 16 steps at 130 bpm.
        let loop_len = (sr * 60.0 / (130.0 * 4.0) * 16.0).round() as usize;
        let mut buf = vec![0.0; loop_len * 2];
        e.render(&mut buf);

        // The steepest step anywhere in the phrase, and the steepest one right at the wrap.
        let steepest = |slice: &[f32]| {
            slice
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0f32, f32::max)
        };
        let anywhere = steepest(&buf);
        let at_wrap = steepest(&buf[loop_len - 64..=loop_len + 64]);
        let elsewhere = steepest(&buf[..loop_len - 64]);

        assert!(
            anywhere < 0.6,
            "the phrase should not clip or tear: {anywhere}"
        );
        assert!(
            at_wrap <= elsewhere * 1.1,
            "the wrap is a discontinuity the phrase never makes elsewhere: {at_wrap} vs {elsewhere}"
        );
        assert!(
            buf[loop_len - 1_000..loop_len + 1_000]
                .iter()
                .any(|s| s.abs() > 0.01),
            "the loop wrap should be in the middle of a phrase, not in silence"
        );
    }
    /// The preview note belongs to the device whose card started it; switching devices must not leave the old machine
    /// holding it for ever.
    #[test]
    fn a_preview_release_lands_on_the_device_it_started_on() {
        let mut rack =
            acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
        let second = rack
            .add(acid_app::device::DeviceKind::Sampler)
            .expect("a second machine fits");
        let first_number = rack.devices()[0].number;
        let other_number = rack.devices()[second].number;
        let (first, other) = (
            Arc::clone(&rack.devices()[0].state),
            Arc::clone(&rack.devices()[second].state),
        );
        first.notes.press(48);
        other.notes.press(60);
        super::release_preview_on(&rack, first_number, 48);
        assert_eq!(
            first.notes.last(),
            None,
            "the preview device lets the note go"
        );
        assert_eq!(
            other.notes.last(),
            Some(60),
            "the other machine is untouched"
        );
        assert_ne!(first_number, other_number);
    }

    /// A session written while a draft is open must name the folder that exists on disk, not a provisional rename.
    #[test]
    fn a_session_written_while_a_draft_is_renamed_names_the_folder_on_disk() {
        let rack = acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
        let number = rack.devices()[0].number;
        let mut saved = acid_app::persist::rack_to_saved(&rack);
        saved.devices[0].sampler.patch = Some("NEW NAME".to_string());
        super::name_saved_draft(&mut saved, number, "MY PIANO");
        assert_eq!(
            saved.devices[0].sampler.patch.as_deref(),
            Some("MY PIANO"),
            "the folder on disk is the one the session names"
        );
    }

    /// The edit card mirrors the draft's own dirty flag: a no-op rename cannot light SAVE with nothing to write.
    #[test]
    fn a_no_op_rename_does_not_light_the_save_lamp() {
        let mut card = Some(acid_app::ui::sampler_panel::EditState::open("MY PIANO", 1));
        super::mirror_draft_card(&mut card, "MY PIANO", false);
        assert!(
            !card.as_ref().expect("open").dirty,
            "a no-op rename leaves SAVE dark"
        );
        super::mirror_draft_card(&mut card, "ELECTRIC PIANO", true);
        assert_eq!(card.as_ref().expect("open").patch, "ELECTRIC PIANO");
        assert!(
            card.as_ref().expect("open").dirty,
            "a real draft edit lights SAVE"
        );
    }

    #[test]
    fn performance_request_scopes_resolve_unselected_devices() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let second = rack.devices()[1].number;
        let mut panel = acid_app::ui::PanelState::default();
        let requests = Requests {
            reverse: Some(DeviceScope::Device(second)),
            transpose_up: Some(DeviceScope::Device(second)),
            transpose_down: Some(DeviceScope::Device(second)),
            pattern_slot: Some((DeviceScope::Device(second), 3)),
            tempo_up: true,
            ..Default::default()
        };
        let before_tempo = rack.tempo_bpm();
        let _ = super::apply_performance_requests(&mut rack, &mut panel, requests);
        assert!(!rack.devices()[0].state.is_reversed());
        assert!(rack.devices()[1].state.is_reversed());
        assert_eq!(rack.devices()[0].state.transpose(), 0);
        assert_eq!(
            rack.devices()[1].state.transpose(),
            0,
            "+1 and -1 cancel on the target"
        );
        assert_eq!(
            rack.devices()[1].state.take_pattern_request(),
            Some(3),
            "the unselected machine gets its own pattern request"
        );
        assert_eq!(rack.state().take_pattern_request(), None);
        assert_eq!(rack.tempo_bpm(), before_tempo + 1.0);

        // Focused resolves the live focus device number, not the selected strip index.
        rack.performance().set_focus_device(second);
        let focused = Requests {
            pattern_next: Some(DeviceScope::Focused),
            reverse: Some(DeviceScope::Focused),
            ..Default::default()
        };
        let _ = super::apply_performance_requests(&mut rack, &mut panel, focused);
        assert_eq!(rack.devices()[1].state.take_pattern_request(), Some(1));
        assert!(!rack.devices()[1].state.is_reversed(), "toggled back");
        assert!(!rack.devices()[0].state.is_reversed());
    }

    #[test]
    fn a_refused_performance_tempo_nudge_leaves_tempo_and_dirty_alone() {
        use acid_app::arrangement::Arrangement;
        use acid_app::automation::{
            AutomationLane, AutomationTarget, Curve, set_point, tempo_to_lane,
        };
        use acid_app::device::{Rack, Transport};
        use acid_app::midi::performance::Requests;
        use acid_app::persist::SavedState;
        use acid_app::record::Phase;
        use acid_app::song::{PlaybackSource, SongSync};

        let mut rack = Rack::from_saved(&SavedState::default());
        rack.set_tempo_bpm(120.0);
        let mut lane = AutomationLane::new(AutomationTarget::Tempo);
        set_point(&mut lane.points, 0, tempo_to_lane(180.0), Curve::Hold);
        *rack.arrangement_mut() = Arrangement {
            rack_automation: vec![lane],
            ..Default::default()
        };
        let mut sync = SongSync::new();
        sync.mark_dirty();
        sync.sync(&rack);
        let runtime = rack.song_runtime_arc();
        runtime.set_source(PlaybackSource::Song);
        runtime.publish_playhead(0);
        rack.set_transport(Transport::Playing);
        let mut panel = acid_app::ui::PanelState::default();

        // A driven Tempo lane refuses the performance nudge: manual BPM and `dirty` are untouched.
        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                tempo_up: true,
                tempo_down: true,
                ..Default::default()
            },
        );
        assert_eq!(rack.tempo_bpm(), 120.0);
        assert!(!panel.dirty);

        // During capture the same path writes the manual base and marks the session unsaved.
        panel.record.phase = Phase::Recording;
        panel.record.targets.song = true;
        panel.record.rack_auto = true;
        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                tempo_up: true,
                ..Default::default()
            },
        );
        assert_eq!(rack.tempo_bpm(), 121.0);
        assert!(panel.dirty);
        assert_eq!(panel.automation_touch, None);
    }

    #[test]
    fn the_strip_mirror_lights_every_member_of_a_lock_chain() {
        use super::strip_cell;
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::ui::strip::StripCell;
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        rack.add(DeviceKind::Acid).unwrap();
        let numbers: Vec<usize> = rack.devices().iter().map(|device| device.number).collect();
        rack.performance()
            .set_keyboard_locks(vec![numbers[1], numbers[2]]);
        rack.performance()
            .set_automation_locks(vec![numbers[0], numbers[2]]);

        let cells: Vec<StripCell> = rack
            .devices()
            .iter()
            .map(|device| strip_cell(device, rack.performance()))
            .collect();
        for (index, cell) in cells.iter().enumerate() {
            assert_eq!(
                cell.key_locked,
                matches!(index, 1 | 2),
                "device {}'s strip cell mirrors keyboard chain membership",
                cell.number
            );
            assert_eq!(
                cell.auto_locked,
                matches!(index, 0 | 2),
                "device {}'s strip cell mirrors automation chain membership",
                cell.number
            );
        }
    }

    #[test]
    fn automation_lock_redirects_focused_requests_to_the_locked_device() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        rack.add(DeviceKind::Acid).unwrap();
        let first = rack.devices()[0].number;
        let second = rack.devices()[1].number;
        let third = rack.devices()[2].number;
        let mut panel = acid_app::ui::PanelState::default();
        rack.performance().set_focus_device(first);
        rack.performance().set_automation_locks(vec![second, third]);

        let requests = Requests {
            reverse: Some(DeviceScope::Focused),
            arm_note: Some(DeviceScope::Focused),
            ..Default::default()
        };
        let _ = super::apply_performance_requests(&mut rack, &mut panel, requests);
        assert!(
            rack.devices()[1].state.is_reversed(),
            "a focused request lands on the first locked device"
        );
        assert!(!rack.devices()[0].state.is_reversed());
        assert!(!rack.devices()[2].state.is_reversed());
        assert!(
            panel.record.arms_for(second).note,
            "a focused arm request follows the automation lock"
        );
        assert!(!panel.record.arms_for(first).note);
        assert!(!panel.record.arms_for(third).note);
    }

    #[test]
    fn record_bar_and_arm_requests_reach_the_panel_and_the_selected_device() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        use acid_app::ui::transport;
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let first = rack.devices()[0].number;
        let second = rack.devices()[1].number;
        let mut panel = acid_app::ui::PanelState::default();

        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                record: true,
                ..Default::default()
            },
        );
        assert_eq!(
            panel.transport_request.take(),
            Some(transport::Request::Record)
        );
        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                bar_back: true,
                bar_forward: true,
                ..Default::default()
            },
        );
        assert_eq!(
            panel.transport_request.take(),
            Some(transport::Request::StepBar(1)),
            "forward is the last bar request the frame drained"
        );

        let arms = Requests {
            device_slot: Some(1),
            arm_note: Some(DeviceScope::Focused),
            arm_auto: Some(DeviceScope::Device(first)),
            ..Default::default()
        };
        let _ = super::apply_performance_requests(&mut rack, &mut panel, arms.clone());
        assert!(
            panel.record.arms_for(second).note,
            "Focused resolves the selected rack device after the device_slot switch"
        );
        assert!(!panel.record.arms_for(first).note);
        assert!(
            panel.record.arms_for(first).auto,
            "an explicit arm scope toggles that device"
        );
        assert!(!panel.record.arms_for(second).auto);
        let _ = super::apply_performance_requests(&mut rack, &mut panel, arms);
        assert!(
            !panel.record.arms_for(second).note,
            "a second press disarms"
        );
        assert!(!panel.record.arms_for(first).auto);

        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                arm_note: Some(DeviceScope::Device(999)),
                arm_auto: Some(DeviceScope::Device(999)),
                ..Default::default()
            },
        );
        assert!(!panel.record.arms_for(first).note);
        assert!(!panel.record.arms_for(second).note);
        assert!(!panel.record.arms_for(first).auto);
        assert!(!panel.record.arms_for(second).auto);
    }

    #[test]
    fn settle_action_only_saves_silently_when_autosave_is_on_and_asks_when_off() {
        use super::{Settle, settle_action};
        assert_eq!(settle_action(false, false), Settle::Nothing);
        assert_eq!(settle_action(false, true), Settle::Nothing);
        assert_eq!(settle_action(true, true), Settle::Save);
        assert_eq!(settle_action(true, false), Settle::Ask);
    }

    #[test]
    fn close_settle_keeps_the_song_open_on_cancel_and_closes_on_yes_or_no() {
        use super::{CloseSettle, close_settle};
        assert_eq!(close_settle(Some(true)), CloseSettle::Close);
        assert_eq!(close_settle(Some(false)), CloseSettle::Close);
        assert_eq!(close_settle(None), CloseSettle::Stay);
    }

    #[test]
    fn timer_writes_recovery_when_autosave_is_off_or_the_state_file_is_refused() {
        use super::{TimedAction, timed_action};
        assert_eq!(timed_action(false, false, false), TimedAction::Nothing);
        assert_eq!(timed_action(false, true, false), TimedAction::Nothing);
        assert_eq!(timed_action(true, true, false), TimedAction::Save);
        assert_eq!(timed_action(true, false, false), TimedAction::Recovery);
        assert_eq!(timed_action(true, true, true), TimedAction::Recovery);
        assert_eq!(timed_action(true, false, true), TimedAction::Recovery);
    }

    #[test]
    fn randomise_requests_roll_the_bound_device_and_mirror_only_the_selected_face() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        use acid_core::pattern::Grid;

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let second = rack.devices()[1].number;
        let empty = Arc::new(acid_core::pattern::Pattern::empty_in(Grid::Sixteenth));
        for device in rack.devices() {
            device.state.set_pattern(Arc::clone(&empty));
        }
        let mut panel = acid_app::ui::PanelState {
            pattern: Arc::clone(&empty),
            selected: 99,
            clear_armed_at: Some(std::time::Instant::now()),
            roll_entry: Some(acid_app::ui::roll::StepEntry {
                at: 0,
                notes: Vec::new(),
            }),
            ..Default::default()
        };
        panel.dirty = false;

        // A focused request rolls the selected device and mirrors it onto the face.
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                randomise: Some(DeviceScope::Focused),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert_ne!(
            *rack.devices()[0].state.pattern(),
            *empty,
            "the selected device received a fresh roll"
        );
        assert_eq!(
            *rack.devices()[1].state.pattern(),
            *empty,
            "the other device was not rolled"
        );
        assert_eq!(
            *panel.pattern,
            *rack.devices()[0].state.pattern(),
            "the face shows the rolled pattern"
        );
        assert!(
            panel.selected < panel.pattern.len(),
            "the step border is clamped into the rolled pattern"
        );
        assert!(
            panel.clear_armed_at.is_none(),
            "a focused roll disarms a pending CLEAR"
        );
        assert!(
            panel.roll_entry.is_none(),
            "a focused roll cancels a pending step-entry chord"
        );
        assert!(panel.dirty, "a focused roll marks the session unsaved");

        // An explicit unselected device rolls on its own without moving the panel or focus.
        let first_before = *rack.devices()[0].state.pattern();
        let second_before = *rack.devices()[1].state.pattern();
        panel.dirty = false;
        panel.clear_armed_at = Some(std::time::Instant::now());
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                randomise: Some(DeviceScope::Device(second)),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert_eq!(
            *rack.devices()[0].state.pattern(),
            first_before,
            "the selected device stays put"
        );
        assert_ne!(
            *rack.devices()[1].state.pattern(),
            second_before,
            "the named device rolled"
        );
        assert_eq!(
            *panel.pattern, first_before,
            "the face keeps showing the selected device's pattern"
        );
        assert_eq!(rack.selected(), 0, "focus does not switch");
        assert!(
            panel.clear_armed_at.is_some(),
            "an unselected roll does not disarm the face's CLEAR"
        );
        assert!(
            panel.dirty,
            "an unselected roll still marks the session unsaved"
        );

        // A request for a device that is gone changes nothing.
        panel.dirty = false;
        let _ = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                randomise: Some(DeviceScope::Device(999)),
                ..Default::default()
            },
        );
        assert!(!panel.dirty);
    }

    #[test]
    fn force_now_requests_snap_the_bound_device_and_mirror_only_the_selected_face() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        use acid_app::song_key::{SongKey, snap_pattern};
        use acid_core::pattern::{Pattern, Step};
        use acid_core::pitch::Pitch;

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let second = rack.devices()[1].number;
        let c_major = SongKey::ALL[0];
        assert_eq!(c_major.label(), "C MAJ");
        let mut steps = [Step::rest(); 16];
        steps[0] = Step::note(Pitch::CSharp, 3);
        let out_of_key = Arc::new(Pattern::from_steps(steps));
        let snapped_expected = Arc::new(snap_pattern(*out_of_key, c_major));
        assert_ne!(*snapped_expected, *out_of_key, "C# is out of C MAJ");
        for device in rack.devices() {
            device.state.set_pattern(Arc::clone(&out_of_key));
        }
        let mut panel = acid_app::ui::PanelState {
            pattern: Arc::clone(&out_of_key),
            selected: 99,
            clear_armed_at: Some(std::time::Instant::now()),
            roll_entry: Some(acid_app::ui::roll::StepEntry {
                at: 0,
                notes: Vec::new(),
            }),
            ..Default::default()
        };
        panel.dirty = false;

        // Key OFF: the request is a no-op, leaving patterns, face and dirty bit alone.
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                force_now: Some(DeviceScope::Focused),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert_eq!(
            *rack.devices()[0].state.pattern(),
            *out_of_key,
            "with no song key the selected pattern is unchanged"
        );
        assert_eq!(*panel.pattern, *out_of_key);
        assert!(!panel.dirty, "a key-OFF FORCE NOW dirties nothing");
        assert!(panel.clear_armed_at.is_some());
        assert!(panel.roll_entry.is_some());

        // A focused request snaps the selected device and mirrors it onto the face.
        rack.set_song_key(Some(c_major));
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                force_now: Some(DeviceScope::Focused),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert_eq!(*rack.devices()[0].state.pattern(), *snapped_expected);
        assert_eq!(
            *rack.devices()[1].state.pattern(),
            *out_of_key,
            "the other device was not snapped"
        );
        assert_eq!(*panel.pattern, *snapped_expected);
        assert!(
            panel.selected < panel.pattern.len(),
            "the step border is clamped into the snapped pattern"
        );
        assert!(
            panel.clear_armed_at.is_none(),
            "a focused FORCE NOW disarms a pending CLEAR"
        );
        assert!(
            panel.roll_entry.is_none(),
            "a focused FORCE NOW cancels a pending step-entry chord"
        );
        assert!(panel.dirty, "a focused FORCE NOW marks the session unsaved");

        // An explicit unselected device snaps on its own without moving the face or focus.
        panel.dirty = false;
        panel.clear_armed_at = Some(std::time::Instant::now());
        let first_before = *rack.devices()[0].state.pattern();
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                force_now: Some(DeviceScope::Device(second)),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert_eq!(
            *rack.devices()[0].state.pattern(),
            first_before,
            "the selected device stays put"
        );
        assert_eq!(*rack.devices()[1].state.pattern(), *snapped_expected);
        assert_eq!(
            *panel.pattern, first_before,
            "the face keeps showing the selected device's pattern"
        );
        assert_eq!(rack.selected(), 0, "focus does not switch");
        assert!(
            panel.clear_armed_at.is_some(),
            "an unselected FORCE NOW does not disarm the face's CLEAR"
        );
        assert!(
            panel.dirty,
            "an unselected FORCE NOW still marks the session unsaved"
        );

        // Already in key: the pattern does not change, so nothing is dirtied or disarmed.
        panel.dirty = false;
        panel.clear_armed_at = Some(std::time::Instant::now());
        let switched = super::apply_performance_requests(
            &mut rack,
            &mut panel,
            Requests {
                force_now: Some(DeviceScope::Focused),
                ..Default::default()
            },
        );
        assert!(!switched);
        assert!(
            !panel.dirty,
            "snapping an already in-key pattern dirties nothing"
        );
        assert!(panel.clear_armed_at.is_some());
    }

    /// In D major even an all-rest bar moves, because each in-bar rest's stored C pitch snaps to B and marks the session
    /// unsaved; the slots above the bar stay canonical so a silent pattern still serialises without `held`.
    #[test]
    fn force_now_in_d_major_snaps_rest_pitches_and_dirties_from_the_drain() {
        use acid_app::device::Rack;
        use acid_app::song_key::{KeyMode, SongKey};
        use acid_core::pattern::{Grid, Pattern, Step};
        use acid_core::pitch::Pitch;

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        let d_major = SongKey {
            root: Pitch::D,
            mode: KeyMode::Major,
        };
        rack.set_song_key(Some(d_major));
        let empty = Pattern::empty_in(Grid::Sixteenth);
        rack.devices()[0].state.set_pattern(Arc::new(empty));
        let mut panel = acid_app::ui::PanelState {
            pattern: rack.devices()[0].state.pattern(),
            ..Default::default()
        };
        panel.dirty = false;

        super::apply_force_now(&mut rack, &mut panel, 0);

        let snapped = rack.devices()[0].state.pattern();
        assert_eq!(
            snapped.steps[0].pitch,
            Pitch::B,
            "the in-bar rest's stored C snaps to B"
        );
        assert!(!snapped.steps[0].on, "the rest is still silent");
        assert!(
            snapped.steps[16..].iter().all(|step| *step == Step::rest()),
            "the slots above the bar stay canonical rests"
        );
        assert_eq!(*panel.pattern, *snapped, "the face mirror follows");
        assert!(
            panel.dirty,
            "a moved pitch marks the session unsaved from the learned trigger too"
        );
    }

    #[test]
    fn mirror_pattern_touches_the_face_only_when_the_device_is_selected() {
        use acid_app::ui::PanelState;
        use acid_core::pattern::Pattern;

        let old = Arc::new(Pattern::empty());
        let mut steps = [acid_core::pattern::Step::rest(); 16];
        steps[0] = acid_core::pattern::Step::note(acid_core::pitch::Pitch::C, 3);
        let fresh = Arc::new(Pattern::from_steps(steps));
        assert_ne!(*old, *fresh, "the two patterns must differ");
        let mut panel = PanelState {
            pattern: Arc::clone(&old),
            selected: 99,
            clear_armed_at: Some(std::time::Instant::now()),
            roll_entry: Some(acid_app::ui::roll::StepEntry {
                at: 0,
                notes: Vec::new(),
            }),
            ..Default::default()
        };

        // Unselected: the face keeps its pattern, border, armed CLEAR and pending step entry.
        super::mirror_pattern(&mut panel, &fresh, false);
        assert_eq!(*panel.pattern, *old);
        assert_eq!(panel.selected, 99);
        assert!(panel.clear_armed_at.is_some());
        assert!(panel.roll_entry.is_some());

        // Selected: the face mirrors the new pattern and clears the stale state.
        super::mirror_pattern(&mut panel, &fresh, true);
        assert_eq!(*panel.pattern, *fresh);
        assert_eq!(panel.selected, fresh.len() - 1);
        assert!(panel.clear_armed_at.is_none());
        assert!(panel.roll_entry.is_none());
    }

    #[test]
    fn force_now_requests_leave_drums_and_chopper_patterns_alone() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::midi::performance::{DeviceScope, Requests};
        use acid_app::song_key::{SongKey, snap_pattern};
        use acid_core::pattern::{Pattern, Step};
        use acid_core::pitch::Pitch;

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Drums).unwrap();
        rack.add(DeviceKind::Chopper).unwrap();
        let mut steps = [Step::rest(); 16];
        steps[0] = Step::note(Pitch::CSharp, 3);
        let out_of_key = Arc::new(Pattern::from_steps(steps));
        let key = SongKey::ALL[0];
        let snapped = Arc::new(snap_pattern(*out_of_key, key));
        assert_ne!(*snapped, *out_of_key, "C# is out of C MAJ");
        for device in rack.devices() {
            device.state.set_pattern(Arc::clone(&out_of_key));
        }
        rack.set_song_key(Some(key));
        let mut panel = acid_app::ui::PanelState {
            pattern: Arc::clone(&out_of_key),
            ..Default::default()
        };
        panel.dirty = false;

        for index in 0..rack.devices().len() {
            assert!(rack.select(index));
            let kind = rack.devices()[index].state.kind;
            let expected = if kind.has_song_key() {
                Arc::clone(&snapped)
            } else {
                Arc::clone(&out_of_key)
            };
            panel.pattern = Arc::clone(&out_of_key);
            panel.dirty = false;
            let switched = super::apply_performance_requests(
                &mut rack,
                &mut panel,
                Requests {
                    force_now: Some(DeviceScope::Focused),
                    ..Default::default()
                },
            );
            assert!(!switched);
            assert_eq!(
                *rack.devices()[index].state.pattern(),
                *expected,
                "{kind:?}: a focused FORCE NOW snaps only a scale-bearing kind"
            );
            assert_eq!(
                *panel.pattern, *expected,
                "{kind:?}: the face mirrors the device's pattern"
            );
            assert_eq!(
                panel.dirty,
                kind.has_song_key(),
                "{kind:?}: only a changed pattern dirties the session"
            );

            panel.dirty = false;
            let number = rack.devices()[index].number;
            let switched = super::apply_performance_requests(
                &mut rack,
                &mut panel,
                Requests {
                    force_now: Some(DeviceScope::Device(number)),
                    ..Default::default()
                },
            );
            assert!(!switched);
            assert_eq!(
                *rack.devices()[index].state.pattern(),
                *expected,
                "{kind:?}: an explicit-scope FORCE NOW leaves the pattern alone"
            );
            assert!(!panel.dirty, "{kind:?}: nothing changed, nothing dirtied");
        }
    }

    #[test]
    fn a_seeded_roll_is_deterministic_and_a_different_seed_rolls_fresh() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_core::pattern::{Grid, Pattern};

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let mut panel = acid_app::ui::PanelState::default();
        let empty = Pattern::empty_in(Grid::Sixteenth);

        rack.devices()[0].state.set_pattern(Arc::new(empty));
        super::apply_randomise(&mut rack, &mut panel, 0, 7);
        let first = *rack.devices()[0].state.pattern();
        assert_ne!(first, empty);

        rack.devices()[0].state.set_pattern(Arc::new(empty));
        super::apply_randomise(&mut rack, &mut panel, 0, 7);
        assert_eq!(
            *rack.devices()[0].state.pattern(),
            first,
            "the same seed reproduces the roll"
        );

        rack.devices()[0].state.set_pattern(Arc::new(empty));
        super::apply_randomise(&mut rack, &mut panel, 0, 8);
        assert_ne!(
            *rack.devices()[0].state.pattern(),
            first,
            "a fresh seed rolls a different pattern"
        );
    }

    #[test]
    fn a_learned_drum_now_rolls_hits_or_reshuffles_swap_without_dirtying() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_core::drums::Drum;
        use acid_core::pattern::{Grid, Pattern};

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        let index = rack.add(DeviceKind::Drums).unwrap();
        let shared = Arc::clone(&rack.devices()[index].state);
        let empty = Arc::new(Pattern::empty_in(Grid::Sixteenth));
        shared.set_pattern(Arc::clone(&empty));
        let bank_before = *rack.devices()[index].bank.current_pattern();
        let mut panel = acid_app::ui::PanelState {
            pattern: Arc::clone(&empty),
            selected: 0,
            ..Default::default()
        };
        panel.dirty = false;

        // SWAP off: the learned NOW rolls hit masks at density 0 and marks the session dirty.
        shared.set_random_density(0.0);
        super::apply_randomise(&mut rack, &mut panel, index, 7);
        assert_ne!(*shared.pattern(), *empty, "the drum hit roll landed");
        assert_eq!(
            shared.pattern().steps[0].hits,
            Drum::Kick.bit(),
            "density 0 leaves the guaranteed KICK"
        );
        assert!(panel.dirty, "a hit roll marks the session unsaved");
        assert_eq!(shared.drum_mapping(), Drum::ALL);

        // SWAP on: the learned NOW reshuffles the mapping, leaves the pattern and dirty bit alone.
        shared.set_drum_swap_mode(true);
        let before = *shared.pattern();
        panel.dirty = false;
        panel.clear_armed_at = Some(std::time::Instant::now());
        super::apply_randomise(&mut rack, &mut panel, index, 7);
        assert_eq!(*shared.pattern(), before, "SWAP NOW left the pattern alone");
        assert_eq!(
            shared.drum_mapping(),
            acid_app::ui::randomise::shuffled_mapping(7),
            "SWAP NOW reshuffled the mapping from the seed"
        );
        assert!(!panel.dirty, "SWAP NOW is not a saved edit");
        assert!(
            panel.clear_armed_at.is_some(),
            "SWAP NOW leaves an armed CLEAR alone"
        );
        assert_eq!(
            *rack.devices()[index].bank.current_pattern(),
            bank_before,
            "SWAP NOW never touches the bank"
        );
    }

    #[test]
    fn octave_deltas_transpose_the_target_and_mirror_disarm_the_selected_face() {
        use acid_app::device::{DeviceKind, Rack};
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Acid).unwrap();
        let mut panel = acid_app::ui::PanelState {
            clear_armed_at: Some(std::time::Instant::now()),
            ..Default::default()
        };
        let selected_before = *rack.devices()[0].state.pattern();
        let other_before = *rack.devices()[1].state.pattern();
        rack.devices()[0].state.add_octave_delta(1);
        rack.devices()[1].state.add_octave_delta(-1);
        super::apply_octave_deltas(&mut rack, &mut panel);
        assert_eq!(
            *rack.devices()[0].state.pattern(),
            selected_before.transposed(12)
        );
        assert_eq!(
            *rack.devices()[1].state.pattern(),
            other_before.transposed(-12)
        );
        assert_eq!(*panel.pattern, *rack.devices()[0].state.pattern());
        assert!(
            panel.clear_armed_at.is_none(),
            "an octave move disarms CLEAR"
        );
        assert!(panel.dirty);
        assert_eq!(
            *rack.devices()[1].bank.current_pattern(),
            *rack.devices()[1].state.pattern()
        );
    }

    #[test]
    fn two_drum_devices_edited_before_a_save_get_distinct_kits_and_both_folders() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::drum_dial::Dial;
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Drums).unwrap();
        rack.add(DeviceKind::Drums).unwrap();
        let first = rack.devices()[1].number;
        let second = rack.devices()[2].number;
        assert!(acid_app::kits::fill_if_silent(
            &rack.devices()[1].state,
            44_100.0
        ));
        assert!(acid_app::kits::fill_if_silent(
            &rack.devices()[2].state,
            44_100.0
        ));
        assert_eq!(rack.devices()[1].state.kit().name, "808");
        assert_eq!(rack.devices()[2].state.kit().name, "808");
        let mut panel = acid_app::ui::PanelState {
            kit_names: rack
                .devices()
                .iter()
                .map(|device| (device.number, device.state.kit().name.clone()))
                .collect(),
            ..Default::default()
        };
        let voice = acid_core::drums::Drum::ALL[0];
        rack.devices()[1]
            .state
            .request_drum_dial(voice, Dial::Cutoff, 0.25);
        rack.devices()[2]
            .state
            .request_drum_dial(voice, Dial::Cutoff, 0.5);
        super::apply_drum_edits(&rack, &mut panel);
        assert!(panel.kit_dirty.contains(&first) && panel.kit_dirty.contains(&second));
        assert_ne!(
            rack.devices()[1].state.kit().name,
            rack.devices()[2].state.kit().name,
            "two factory edits in one frame must not copy under the same name"
        );
        let dir = tempfile::tempdir().unwrap();
        super::write_owed_kits(&rack, &mut panel, 44_100.0, dir.path()).unwrap();
        assert!(panel.kit_dirty.is_empty(), "both writes are settled");
        let names = acid_app::persist::kit_names(dir.path());
        let written: Vec<&String> = names
            .iter()
            .filter(|name| !acid_app::kits::is_reserved(name))
            .collect();
        assert_eq!(written.len(), 2, "both kit folders were written: {names:?}");
        let first_name = rack.devices()[1].state.kit().name.clone();
        let second_name = rack.devices()[2].state.kit().name.clone();
        assert!(written.iter().any(|name| **name == first_name));
        assert!(written.iter().any(|name| **name == second_name));
        assert!(
            acid_app::persist::load_kit(dir.path(), &first_name, 44_100.0).is_ok(),
            "the first machine's folder decodes"
        );
        assert!(
            acid_app::persist::load_kit(dir.path(), &second_name, 44_100.0).is_ok(),
            "the second machine's folder decodes"
        );
    }

    #[test]
    fn duplicating_an_edited_drum_keeps_two_distinct_kit_folders() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::drum_dial::Dial;
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Drums).unwrap();
        let first = rack.devices()[1].number;
        assert!(acid_app::kits::fill_if_silent(
            &rack.devices()[1].state,
            44_100.0
        ));
        let mut panel = acid_app::ui::PanelState {
            kit_names: rack
                .devices()
                .iter()
                .map(|device| (device.number, device.state.kit().name.clone()))
                .collect(),
            ..Default::default()
        };
        // First edit copies the factory 808 to a non-reserved name ("808 (2)").
        acid_app::ui::kits::edit_device(&mut panel, &rack.devices()[1].state, first, |kit| {
            kit.voices[0].cutoff = 0.25;
        });
        let copied = rack.devices()[1].state.kit().name.clone();
        assert!(!acid_app::kits::is_reserved(&copied));
        let duplicate_index = rack.duplicate(1).unwrap();
        assert_eq!(
            rack.devices()[duplicate_index].state.kit().name,
            copied,
            "duplicate starts on the same kit name"
        );
        panel.kit_names = rack
            .devices()
            .iter()
            .map(|device| (device.number, device.state.kit().name.clone()))
            .collect();
        // Edit both machines in one drain: each must claim its own free kit name and folder.
        let voice = acid_core::drums::Drum::ALL[0];
        rack.devices()[1]
            .state
            .request_drum_dial(voice, Dial::Cutoff, 0.4);
        rack.devices()[duplicate_index]
            .state
            .request_drum_dial(voice, Dial::Cutoff, 0.6);
        super::apply_drum_edits(&rack, &mut panel);
        let first_name = rack.devices()[1].state.kit().name.clone();
        let second_name = rack.devices()[duplicate_index].state.kit().name.clone();
        assert_ne!(
            first_name, second_name,
            "two machines sharing a player kit name cannot keep writing one folder"
        );
        assert!(!acid_app::kits::is_reserved(&first_name));
        assert!(!acid_app::kits::is_reserved(&second_name));
        let dir = tempfile::tempdir().unwrap();
        super::write_owed_kits(&rack, &mut panel, 44_100.0, dir.path()).unwrap();
        assert!(panel.kit_dirty.is_empty());
        let names = acid_app::persist::kit_names(dir.path());
        let written: Vec<&String> = names
            .iter()
            .filter(|name| !acid_app::kits::is_reserved(name))
            .collect();
        assert_eq!(
            written.len(),
            2,
            "two distinct player kits on disk: {names:?}"
        );
        assert!(written.iter().any(|name| **name == first_name));
        assert!(written.iter().any(|name| **name == second_name));
        assert!(acid_app::persist::load_kit(dir.path(), &first_name, 44_100.0).is_ok());
        assert!(acid_app::persist::load_kit(dir.path(), &second_name, 44_100.0).is_ok());
    }

    #[test]
    fn drum_mailboxes_edit_the_unselected_machine_through_the_kit_seam() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_app::drum_dial::Dial;
        use acid_core::drums::{Drum, FilterKind};
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        rack.add(DeviceKind::Drums).unwrap();
        let drum_number = rack.devices()[1].number;
        let mut panel = acid_app::ui::PanelState {
            strip: acid_app::ui::strip::Strip {
                cells: vec![
                    acid_app::ui::strip::StripCell {
                        name: "ACID 1".into(),
                        kind: DeviceKind::Acid,
                        number: rack.devices()[0].number,
                        scheme: acid_app::device::Scheme::Black,
                        muted: false,
                        key_locked: false,
                        auto_locked: false,
                    },
                    acid_app::ui::strip::StripCell {
                        name: "DRUMS 2".into(),
                        kind: DeviceKind::Drums,
                        number: drum_number,
                        scheme: acid_app::device::Scheme::Black,
                        muted: false,
                        key_locked: false,
                        auto_locked: false,
                    },
                ],
                selected: 0,
            },
            ..Default::default()
        };
        let voice = Drum::ALL[2];
        let state = rack.devices()[1].state.clone();
        state.request_drum_dial(voice, Dial::Cutoff, 0.25);
        state.request_drum_filter(voice, FilterKind::High);
        super::apply_drum_edits(&rack, &mut panel);
        assert!((state.kit().voices[voice.index()].cutoff - 0.25).abs() < 1e-6);
        assert_eq!(state.kit().voices[voice.index()].filter, FilterKind::High);
        assert!(panel.kit_dirty.contains(&drum_number));
        assert_eq!(panel.kit_dirty.len(), 1);
        assert!(panel.dirty);
        // The MIDI-thread side never cloned or published a kit: the request mailbox was the only write.
        assert!(state.take_drum_dial(Dial::Cutoff).is_none());
    }
    /// The sampler's new-patch import lands on a draft edit card: the helper main calls after `land_import` reads the
    /// patch back off disk, adopts its original and opens the card on it.
    #[test]
    fn a_sampler_new_patch_import_opens_the_edit_card() {
        use acid_core::sampler::Tone;
        const RATE: f32 = 48_000.0;
        let root = tempfile::tempdir().unwrap();
        let patches = root.path().join("patches");
        let source = root.path().join("tone.wav");
        let samples: Vec<f32> = (0..(RATE * 0.4) as usize)
            .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
            .collect();
        std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).unwrap();
        let imported =
            acid_app::patch_library::import_sample(&source, &patches, RATE, Tone::LAUNCH)
                .expect("the file imports as a patch");
        let state = Arc::new(acid_app::state::SharedState::for_kind(
            acid_app::device::DeviceKind::Sampler,
        ));
        let mut panel = acid_app::ui::PanelState::default();
        let (draft, original) =
            super::open_draft_card(&mut panel, &state, &patches, &imported.name, RATE)
                .expect("the imported patch opens a draft card");
        assert_eq!(
            draft.document.name, imported.name,
            "the draft names the new patch"
        );
        assert_eq!(original.name, imported.name);
        let card = panel.sampler_edit.as_ref().expect("the edit card opens");
        assert_eq!(
            card.patch, imported.name,
            "the edit card names the new patch"
        );
        assert!(!card.dirty, "a fresh draft card is clean");
        assert_eq!(
            state.patch().expect("the imported patch is adopted").name,
            imported.name
        );
        assert!(panel.dirty, "landing the import marks the session unsaved");
    }

    /// Normalising a draft zone rewrites the WAV in place and refreshes the baseline CANCEL restores, so a cancel
    /// keeps the normalised audio rather than resurrecting the raw sample.
    #[test]
    fn normalising_a_draft_zone_refreshes_the_cancel_baseline() {
        use acid_app::normalise::{CEILING, Normalise};
        use acid_core::sampler::Tone;
        const RATE: f32 = 48_000.0;
        let root = tempfile::tempdir().unwrap();
        let patches = root.path().join("patches");
        let source = root.path().join("quiet.wav");
        let samples: Vec<f32> = (0..(RATE * 0.4) as usize)
            .map(|i| 0.15 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
            .collect();
        std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).unwrap();
        let imported =
            acid_app::patch_library::import_sample(&source, &patches, RATE, Tone::LAUNCH)
                .expect("the quiet file imports raw");
        let state = Arc::new(acid_app::state::SharedState::for_kind(
            acid_app::device::DeviceKind::Sampler,
        ));
        let mut panel = acid_app::ui::PanelState::default();
        let (draft, original) =
            super::open_draft_card(&mut panel, &state, &patches, &imported.name, RATE)
                .expect("a draft opens");
        let mut slot = super::DraftSlot {
            draft,
            original,
            device: 1,
            restore_name: imported.name.clone(),
        };
        let peak = |patch: &acid_core::sampler::Patch| {
            patch.zones[0]
                .sample
                .iter()
                .fold(0.0_f32, |loud, value| loud.max(value.abs()))
        };
        let before = peak(&slot.original);
        assert!(
            before < 0.3,
            "the original is the raw quiet sample: {before}"
        );
        panel.dirty = false;
        let normalised =
            super::normalise_draft_zone(&mut panel, &mut slot, RATE, 0, Normalise::Standard)
                .expect("Standard normalises the zone");
        assert!(
            (peak(&normalised) - CEILING).abs() < 0.002,
            "the compiled draft peaks at the ceiling: {}",
            peak(&normalised)
        );
        assert!(
            (peak(&slot.original) - CEILING).abs() < 0.002,
            "the CANCEL baseline compiles the normalised WAV: {}",
            peak(&slot.original)
        );
        assert!(
            panel.dirty,
            "an explicit normalise marks the session unsaved"
        );
    }

    /// Deleting a patch on one kind removes only that kind's folder and leaves the other kind's copy and device alone.
    #[test]
    fn deleting_a_sampler_patch_leaves_a_polysampler_copy_untouched() {
        use acid_app::device::{DeviceKind, Rack};
        use acid_core::sampler::Tone;
        const RATE: f32 = 48_000.0;
        let root = tempfile::tempdir().unwrap();
        let patches = root.path().join("patches");
        let source = root.path().join("piano.wav");
        let samples: Vec<f32> = (0..(RATE * 0.4) as usize)
            .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
            .collect();
        std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).unwrap();
        let sampler = acid_app::patch_library::kind_dir(&patches, DeviceKind::Sampler).unwrap();
        let poly = acid_app::patch_library::kind_dir(&patches, DeviceKind::PolySampler).unwrap();
        let imported =
            acid_app::patch_library::import_sample(&source, &sampler, RATE, Tone::LAUNCH)
                .expect("the patch imports");
        acid_app::patch_library::ensure_patch(&patches, &poly, &imported.name)
            .expect("the other kind copy lands");

        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        let sampler_index = rack.add(DeviceKind::Sampler).unwrap();
        let poly_index = rack.add(DeviceKind::PolySampler).unwrap();
        let sampler_state = rack.devices()[sampler_index].state.clone();
        let poly_state = rack.devices()[poly_index].state.clone();
        sampler_state.set_want_patch(Some(imported.name.clone()));
        poly_state.set_want_patch(Some(imported.name.clone()));

        super::TakkaApp::delete_patch_for_kind(
            &rack,
            &sampler,
            DeviceKind::Sampler,
            &imported.name,
        )
        .expect("the sampler copy deletes");
        assert!(!sampler.join(&imported.name).exists());
        assert!(poly.join(&imported.name).join("patch.json").is_file());
        assert_eq!(sampler_state.want_patch(), None);
        assert_eq!(poly_state.want_patch(), Some(imported.name));
    }

    /// A factory patch open: one sampler in a rack, the factory patch playing, and the pending copy opened through
    /// `open_factory_draft_card`.
    fn a_factory_slot(
        root: &std::path::Path,
        factory: &str,
    ) -> (
        acid_app::device::Rack,
        acid_app::ui::PanelState,
        super::DraftSlot,
        std::path::PathBuf,
        Arc<acid_app::state::SharedState>,
    ) {
        use acid_app::device::{DeviceKind, Rack};
        const RATE: f32 = 48_000.0;
        let dir = acid_app::patch_library::kind_dir(root, DeviceKind::Sampler).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let mut rack = Rack::from_saved(&acid_app::persist::SavedState::default());
        let index = rack.add(DeviceKind::Sampler).unwrap();
        let device = rack.devices()[index].number;
        let state = rack.devices()[index].state.clone();
        state.set_want_patch(Some(factory.to_string()));
        state
            .adopt_patch(acid_app::sampler_patches::named(factory, RATE).expect("a factory patch"));
        let mut panel = acid_app::ui::PanelState::default();
        let (draft, original) =
            super::open_factory_draft_card(&mut panel, &state, &dir, factory, RATE)
                .expect("a factory copy opens");
        let slot = super::DraftSlot {
            draft,
            original,
            device,
            restore_name: factory.to_string(),
        };
        (rack, panel, slot, dir, state)
    }

    #[test]
    fn opening_a_factory_draft_opens_a_pending_copy_with_rename_focused() {
        let root = tempfile::tempdir().unwrap();
        let (_rack, panel, slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        assert!(slot.draft.pending, "the copy is pending");
        assert_eq!(slot.draft.document.name, "GRAND PIANO (2)");
        assert!(slot.draft.folder.starts_with(dir.join(".drafts")));
        assert_eq!(state.want_patch().as_deref(), Some("GRAND PIANO"));
        assert_eq!(
            state.patch().expect("the copy is adopted").name,
            "GRAND PIANO (2)"
        );
        let card = panel.sampler_edit.as_ref().expect("the edit card opens");
        assert_eq!(card.patch, "GRAND PIANO (2)");
        assert_eq!(card.renaming.as_deref(), Some("GRAND PIANO (2)"));
        assert!(card.rename_focus, "the rename field starts focused");
        assert!(card.dirty, "the pending copy lights SAVE");
        assert!(panel.dirty);
    }

    #[test]
    fn cancelling_a_pending_copy_restores_the_factory_patch_and_wanted_name() {
        let root = tempfile::tempdir().unwrap();
        let (rack, mut panel, slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        let folder = slot.draft.folder.clone();
        panel.sampler_refresh = false;
        panel.patch_card.refresh = false;
        let dirty = super::cancel_draft_slot(&rack, &mut panel, slot);
        assert!(dirty);
        assert!(!folder.exists(), "the staged folder is removed");
        assert!(
            acid_app::patch_library::list_patches(&dir).is_empty(),
            "the copy never reaches the bank"
        );
        assert_eq!(state.patch().expect("a patch").name, "GRAND PIANO");
        assert_eq!(state.want_patch().as_deref(), Some("GRAND PIANO"));
        assert!(panel.sampler_edit.is_none());
        assert!(panel.sampler_refresh);
        assert!(panel.patch_card.refresh);
    }

    #[test]
    fn saving_a_renamed_pending_copy_sets_the_wanted_patch_and_banks_it() {
        let root = tempfile::tempdir().unwrap();
        let (rack, mut panel, mut slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        acid_app::patch_library::draft_rename(&mut slot.draft, &dir, "my stage piano")
            .expect("the copy renames");
        let saved = super::save_draft_slot(
            &rack,
            &mut panel,
            &mut slot,
            acid_app::device::DeviceKind::Sampler,
            &dir,
            48_000.0,
        )
        .expect("the copy saves");
        assert_eq!(saved.name, "MY STAGE PIANO");
        assert!(!slot.draft.pending, "the copy is banked now");
        assert_eq!(slot.restore_name, "MY STAGE PIANO");
        assert_eq!(state.patch().expect("a patch").name, "MY STAGE PIANO");
        assert_eq!(state.want_patch().as_deref(), Some("MY STAGE PIANO"));
        assert!(dir.join("MY STAGE PIANO/patch.json").is_file());
        assert!(!slot.draft.folder.starts_with(dir.join(".drafts")));
        assert!(panel.sampler_refresh);
        assert_eq!(
            acid_app::patch_library::list_patches(&dir),
            vec!["MY STAGE PIANO".to_string()]
        );
        assert_eq!(
            panel.sampler_edit.as_ref().expect("open").patch,
            "MY STAGE PIANO"
        );

        // A second rename of the banked copy takes the normal `land_rename` path.
        acid_app::patch_library::draft_rename(&mut slot.draft, &dir, "my other piano")
            .expect("the saved copy renames");
        let saved = super::save_draft_slot(
            &rack,
            &mut panel,
            &mut slot,
            acid_app::device::DeviceKind::Sampler,
            &dir,
            48_000.0,
        )
        .expect("the renamed copy saves");
        assert_eq!(saved.name, "MY OTHER PIANO");
        assert_eq!(state.patch().expect("a patch").name, "MY OTHER PIANO");
        assert_eq!(state.want_patch().as_deref(), Some("MY OTHER PIANO"));
        assert!(!dir.join("MY STAGE PIANO").exists());
        assert!(dir.join("MY OTHER PIANO/patch.json").is_file());
    }

    #[test]
    fn confirming_the_prefilled_rename_before_save_keeps_the_suggested_copy_name() {
        let root = tempfile::tempdir().unwrap();
        let (rack, mut panel, mut slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        let suggested = slot.draft.document.name.clone();
        assert_eq!(suggested, "GRAND PIANO (2)");
        // The edit card's focused rename field commits exactly the suggested name on Enter.
        acid_app::patch_library::draft_rename(&mut slot.draft, &dir, &suggested)
            .expect("the prefilled name commits");
        assert_eq!(
            slot.draft.document.name, "GRAND PIANO (2)",
            "confirming the suggestion does not fold it to GRAND PIANO 2"
        );
        let saved = super::save_draft_slot(
            &rack,
            &mut panel,
            &mut slot,
            acid_app::device::DeviceKind::Sampler,
            &dir,
            48_000.0,
        )
        .expect("the copy saves");
        assert_eq!(saved.name, "GRAND PIANO (2)");
        assert_eq!(state.want_patch().as_deref(), Some("GRAND PIANO (2)"));
        assert!(dir.join("GRAND PIANO (2)/patch.json").is_file());
        assert_eq!(
            acid_app::patch_library::list_patches(&dir),
            vec!["GRAND PIANO (2)".to_string()]
        );
    }

    #[test]
    fn cancelling_after_the_first_save_restores_the_saved_copy_and_its_name() {
        let root = tempfile::tempdir().unwrap();
        let (rack, mut panel, mut slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        acid_app::patch_library::draft_rename(&mut slot.draft, &dir, "my stage piano")
            .expect("the copy renames");
        super::save_draft_slot(
            &rack,
            &mut panel,
            &mut slot,
            acid_app::device::DeviceKind::Sampler,
            &dir,
            48_000.0,
        )
        .expect("the copy SAVEs");
        assert_eq!(state.patch().expect("a patch").name, "MY STAGE PIANO");
        assert_eq!(state.want_patch().as_deref(), Some("MY STAGE PIANO"));

        // A later unsaved edit is discarded by CANCEL, which must restore the saved copy, not the factory original.
        acid_app::patch_library::draft_rename(&mut slot.draft, &dir, "my other piano")
            .expect("the banked copy renames in the draft");
        super::cancel_draft_slot(&rack, &mut panel, slot);
        assert_eq!(
            state.patch().expect("a patch").name,
            "MY STAGE PIANO",
            "CANCEL restores the saved copy rather than the factory patch"
        );
        assert_eq!(state.want_patch().as_deref(), Some("MY STAGE PIANO"));
        assert!(dir.join("MY STAGE PIANO/patch.json").is_file());
        assert!(!dir.join("MY OTHER PIANO").exists());
        assert_eq!(
            acid_app::patch_library::list_patches(&dir),
            vec!["MY STAGE PIANO".to_string()]
        );
        assert!(panel.sampler_edit.is_none());
    }

    #[test]
    fn deleting_a_pending_copy_discards_only_the_draft() {
        let root = tempfile::tempdir().unwrap();
        let (rack, mut panel, slot, dir, state) = a_factory_slot(root.path(), "GRAND PIANO");
        let name = slot.draft.document.name.clone();
        assert!(super::deletes_pending_copy(Some(&slot), &name));
        assert!(
            !super::deletes_pending_copy(Some(&slot), "GRAND PIANO"),
            "the factory patch is not the pending copy"
        );
        let folder = slot.draft.folder.clone();
        super::cancel_draft_slot(&rack, &mut panel, slot);
        assert!(!folder.exists());
        assert!(!dir.join(&name).exists(), "no banked folder was touched");
        assert!(acid_app::patch_library::list_patches(&dir).is_empty());
        assert_eq!(state.patch().expect("a patch").name, "GRAND PIANO");
        assert_eq!(state.want_patch().as_deref(), Some("GRAND PIANO"));
    }
}
