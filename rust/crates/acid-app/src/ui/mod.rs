// The palette and layout constants are the panel's vocabulary: they are introduced here and consumed
// from Phase 06 onwards, so the dead-code lint is waived for the module rather than per constant.
pub mod actions;
pub mod arrow_selector;
pub mod banks;
pub mod boxed;
pub mod break_card;
pub mod break_picker;
pub mod ceazy_panel;
pub mod chopper_panel;
pub mod clear;
pub mod controls;
pub mod corgy_panel;
pub mod device_box;
pub mod device_card;
pub mod dispatch;
pub mod display;
pub mod drum_panel;
pub mod edit;
pub mod effect_picker;
pub mod face;
pub mod fm_panel;
pub mod help;
pub mod junior_panel;
pub mod keys;
pub mod kits;
pub mod knob;
pub mod layout;
pub mod learn;
pub mod locks;
pub mod mapping_card;
pub mod mixer_panel;
pub mod modal;
pub mod panel;
pub mod patch_card;
pub mod pattern_box;
pub mod pattern_swap;
pub mod performance;
pub mod random_box;
pub mod randomise;
pub mod replayer_panel;
pub mod roll;
pub mod row_env;
pub mod row_knobs;
pub mod row_lfo;
pub mod row_perform;
pub mod row_transport;
pub mod sample_browser;
pub mod sample_stretch;
pub mod sampler_panel;
pub mod scale;
pub mod section_box;
pub mod selection;
pub mod settings;
pub mod shortcuts;
pub mod sidechain_card;
pub mod step_key;
pub mod stepper;
pub mod strip;
pub mod switches;
pub mod tape;
pub mod text;
pub mod timeline;
pub mod tips;

pub mod texzy_panel;
pub mod theme;
pub mod transport;
pub mod wave_picture;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use acid_core::pattern::{Pattern, PatternId};
use acid_core::timing::DEFAULT_BPM;

use crate::knobs::Knob;
use crate::midi;
use crate::record;
use crate::state::SharedState;

use self::controls::{Key, learn_pick, switch_key};

use acid_core::pitch::Pitch;

/// Which effect slot a picker is open on: one of the selected strip's two, or one of the rack's.
///
/// A slot is a position on the face, not a kind: `slot` is the band column's half and `global` says which carrier owns the
/// atomics — the selected strip's [`crate::state::SharedState`] or the rack's [`crate::device::GlobalMix`]. The picker is told
/// this when a heading is clicked and writes the kind it was answered with, so the one place that maps a target to a slot is
/// [`SlotTarget::slot`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SlotTarget {
    /// `0` or `1`: which of the two slots the band's column draws.
    pub slot: usize,
    /// The rack's slot when true, the selected strip's when false.
    pub global: bool,
}

impl SlotTarget {
    /// The slot this target names, on whichever carrier owns it.
    ///
    /// `None` when a track target has no strip behind it — the frame after a removal, before `main` refills the mirror — and a
    /// card that names a slot nobody owns must write nothing rather than the wrong strip's.
    pub fn slot(self, panel: &PanelState) -> Option<&crate::state::EffectSlot> {
        match self.global {
            true => panel.global.slots.get(self.slot),
            false => panel
                .states
                .get(panel.strip.selected)
                .map(|strip| &strip.slots[self.slot]),
        }
    }
}

/// Which sample door opened the browser: the file `LOAD` hands back belongs to that door and no other.
///
/// One field rather than one per door, so a sampler browse cannot leave a stale vocoder target behind and a
/// cancelled browse cannot be answered by the other machine's handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SampleDoor {
    /// The vocoder's `MOD` door when `SOURCE` is `SAMPLE`, naming the slot the sample lands on.
    Vocoder(SlotTarget),
    /// The sampler's `NEW PATCH FROM A SAMPLE` door.
    SamplerImport,
    /// The edit card's `+ ADD A ZONE` door; the draft itself lives in `main`.
    DraftZone,
    /// The RE-PLAYER's sample card `LOAD` door, naming the stable device number it lands on.
    RePlayer(usize),
    /// The CHOPPER's break card `LOAD` door, naming the stable device number it lands on.
    Chopper(usize),
}

/// Route a click on a vocoder's `MOD` door to what the slot's `SOURCE` opens.
///
/// `SAMPLE` opens the sample browser on the vocoder's own store, remembering [`SlotTarget`] so the file `LOAD` hands
/// back lands on the slot the door names; `main` owns the decode and the store. `DEVICE` opens the compressor's own
/// sidechain card, so the vocoder's key and a compressor's key are the same `slot.sidechain()` byte and the same
/// `a_live_source` repair; its `SELF` row is the vocoder listening to its own sound.
pub fn open_vocoder_mod(
    state: &mut PanelState,
    target: SlotTarget,
    source: acid_core::vocoder::ModSource,
) {
    match source {
        acid_core::vocoder::ModSource::Sample => {
            state.put_cards_away();
            state.sample_door = Some(SampleDoor::Vocoder(target));
            state.open_sample_browser(vocoder_browser_dir());
        }
        acid_core::vocoder::ModSource::Device => {
            state.put_cards_away();
            state.sidechain_picker = Some(target);
        }
    }
}

/// The sampler's `NEW PATCH FROM A SAMPLE` door: open the sample browser on the player's patches folder, then the data
/// directory, then home — so the first browse opens somewhere that exists — naming the door so the file `LOAD` hands
/// back runs the patch import.
pub fn open_sampler_import(state: &mut PanelState) {
    state.put_cards_away();
    state.sample_door = Some(SampleDoor::SamplerImport);
    state.open_sample_browser(sampler_browser_dir());
}

/// The edit card's `+ ADD A ZONE` door: open the shared sample browser on the same start as the import door, keeping the
/// open draft alive (the card closes, but the draft belongs to `main` and is not cancelled).
pub fn open_sampler_draft_zone(state: &mut PanelState) {
    state.close_edit_card();
    state.sample_door = Some(SampleDoor::DraftZone);
    state.open_sample_browser(sampler_browser_dir());
}

/// The RE-PLAYER's sample card `LOAD` door: open the sample browser on the sounds store when it exists, else the data
/// directory, else home — naming the device so the file `LOAD` hands back lands on that machine.
pub fn open_replayer_sample(state: &mut PanelState, device: usize) {
    state.put_cards_away();
    state.sample_door = Some(SampleDoor::RePlayer(device));
    state.open_sample_browser(replayer_browser_dir());
}

/// The CHOPPER's break card `LOAD` door: open the sample browser on the breaks store when it exists, else the data
/// directory, else home — naming the device so the file `LOAD` hands back lands on that machine.
pub fn open_chopper_break(state: &mut PanelState, device: usize) {
    state.put_cards_away();
    state.sample_door = Some(SampleDoor::Chopper(device));
    state.open_sample_browser(chopper_browser_dir());
}

/// The CHOPPER's break card `BANKS` door: open the break-bank picker over the shared patch card, on the genre of the
/// loaded break when it is a factory one and on the first bank otherwise. `refresh` asks `main` to fill the bank list
/// with the player's stored breaks the frame it opens.
pub fn open_chopper_break_banks(state: &mut PanelState, shared: &SharedState) {
    state.put_cards_away();
    state.patch_card.open = true;
    state.patch_card.scroll = 0;
    state.patch_card.bank_open = false;
    state.patch_card.bank_scroll = 0;
    let current = shared.chopper_break();
    state.patch_card.bank = crate::break_banks::bank_of(&current.name)
        .unwrap_or_else(crate::break_banks::default_bank_key)
        .to_string();
    state.patch_card.refresh = true;
}

/// Where the CHOPPER's break door starts the browser: its own `<data>/breaks` store when there is one, else the data
/// directory, else the user's home — so the first browse opens somewhere that exists.
fn chopper_browser_dir() -> std::path::PathBuf {
    let data = crate::persist::data_dir();
    let store = crate::persist::breaks_dir(&data);
    if store.is_dir() {
        return store;
    }
    if data.is_dir() {
        return data;
    }
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or(data)
}

/// Where the RE-PLAYER's sample door starts the browser: its own `<data>/sounds` store when there is one, else the data
/// directory, else the user's home — so the first browse opens somewhere that exists.
fn replayer_browser_dir() -> std::path::PathBuf {
    let data = crate::persist::data_dir();
    let store = crate::persist::sounds_dir(&data);
    if store.is_dir() {
        return store;
    }
    if data.is_dir() {
        return data;
    }
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or(data)
}

/// Where the vocoder's `SAMPLE` door starts the browser: its own `<data>/vocoder` store when there is one, else the data
/// directory, else the user's home — so the first browse opens somewhere that exists.
fn vocoder_browser_dir() -> std::path::PathBuf {
    let data = crate::persist::data_dir();
    let store = crate::persist::vocoder_samples_dir(&data);
    if store.is_dir() {
        return store;
    }
    if data.is_dir() {
        return data;
    }
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or(data)
}

/// Where the sampler's import starts the browser: the player's patches folder when it exists, else the data directory,
/// else home.
fn sampler_browser_dir() -> std::path::PathBuf {
    let patches = crate::persist::patches_dir();
    if patches.is_dir() {
        return patches;
    }
    let data = crate::persist::data_dir();
    if data.is_dir() {
        return data;
    }
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or(data)
}

/// Which effect slot instance the mixer pages: the selected strip's slot, named by its **device number** so two machines'
/// slots cannot share a page, or the rack's slot.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectPageKey {
    Track { device: usize, slot: usize },
    Global { slot: usize },
}

/// One mixer effect row's page: which three of a six-knob kind's knobs are up. The remembered `kind` resets the page to 1
/// when the slot's kind changes, so a hand that left `AMP` on page 2 does not find a delay on a page it does not have.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EffectPage {
    pub kind: crate::effects::EffectKind,
    pub page: usize,
}

/// One computer-keyboard key the panel is holding down: every device its press was delivered to, each paired with the
/// MIDI note sounded there (`None` for a step or rest edit, which sounds nothing). The device and its note travel as one
/// fact, so a press cannot deliver to a device without also recording how to release it. Kept so a release, a
/// route/selection change or a lost focus lets go of every device that was actually pressed rather than whichever device
/// is the target now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldKey {
    pub key: egui::Key,
    /// `(stable device number, Some(MIDI note))` for every device an audition reached, in press order; a step or rest
    /// edit is the selected device alone with `None`.
    pub devices: Vec<(usize, Option<u8>)>,
}

impl HeldKey {
    /// The selected device a step/rest edit wrote to, or `None` for an audition key.
    fn edit_device(&self) -> Option<usize> {
        match self.devices.as_slice() {
            [(device, None)] => Some(*device),
            _ => None,
        }
    }
}

/// Everything the panel needs in order to draw itself.
///
/// Phase 07 replaces the interior with reads from `SharedState`; the fields and the `draw_panel` signature
/// are what the wiring depends on, so they are named now.
pub struct PanelState {
    /// The seven knob positions, left to right, in knob domain.
    pub knobs: [f32; Knob::ALL.len()],
    /// The twelve Junior dial positions, in `JuniorKnob::ALL` order, mirrored from the Junior patch.
    pub junior_knobs: [f32; crate::junior_knobs::JuniorKnob::ALL.len()],
    /// The eleven CEAZY dial positions, in `CeazyKnob::ALL` order, mirrored from the CEAZY patch.
    pub ceazy_knobs: [f32; crate::ceazy_knobs::CeazyKnob::ALL.len()],
    /// The seven CORGY dial positions, in `CorgyKnob::ALL` order, mirrored from the CORGY patch.
    pub corgy_knobs: [f32; crate::corgy_knobs::CorgyKnob::ALL.len()],
    /// The four amp-envelope positions, left to right, mirrored from the selected machine's state.
    pub amp_env: [f32; crate::amp_env::AmpEnvControl::ALL.len()],
    /// The pattern to draw in the step row.
    pub pattern: Arc<Pattern>,
    /// Which slot that pattern came from, shown in the pattern display.
    pub pattern_id: PatternId,
    /// Tempo in BPM, shown in the tempo display.
    pub tempo: f32,
    /// Transport state: drives the position LED.
    pub playing: bool,
    /// Step the transport is on, `0..pattern.len()`.
    pub position: usize,
    /// Pitch a step takes when a gesture turns a rest into a note.
    pub last_pitch: Pitch,
    /// Octave that goes with `last_pitch`.
    pub last_octave: i8,
    /// A step drag in progress: the step, the pitch/length it started on, and how far it has moved.
    pub drag: Option<edit::StepDrag>,
    /// True when something has changed since the last save.
    pub dirty: bool,
    /// True when the supervisor has given up, which is what makes the settings card show its RETRY row.
    pub midi_given_up: bool,
    /// Set by the settings card's RETRY row; the app clears it and probes again.
    pub reprobe_requested: bool,
    /// True while the help card is showing.
    pub help_visible: bool,
    /// The step the face edits — the 303's border, the drum grid's lit column; clamped into the pattern's bar, never saved.
    pub selected: usize,
    /// The drum face's editor: which voice its dials are on. Panel-wide, not per device — plan 01, task 4's ruling. Not
    /// saved: the kit it edits is in memory only this phase.
    pub drum: drum_panel::DrumView,
    /// The kit browser: the kits that ship and the player's own, and the list `main` reads for it. The list outlives the
    /// card, because the copy a first edit of a factory kit makes has to know which names are already taken.
    pub kits: kits::Kits,
    /// **Which** devices' kits have been edited since their folders were last written, by their stable number — the identity
    /// that does not move when a device before it is removed. A kit is two things on disk (a name in the save file, a folder
    /// of samples), and writing two megabytes of WAV on every save is not a save. A set because more than one drum machine
    /// can be edited by controllers before a save, and each owed folder has to be written.
    pub kit_dirty: BTreeSet<usize>,
    /// Every device's current kit name, keyed by stable device number. `main` fills this with the strip mirror so a first
    /// edit of a factory kit on one machine does not copy to the same name another machine in the rack already holds.
    pub kit_names: BTreeMap<usize, String>,
    /// What the kit browser asked for; consumed by `main`, which owns the kits on disk.
    pub kits_request: Option<kits::Request>,
    /// The port picker: what is on offer and what the player chose.
    pub picker: PickerState,
    /// The VOLUME knob, kept separate from the seven tone knobs.
    pub volume: f32,
    /// When CLEAR was first clicked: a second click inside the window empties the pattern on screen.
    pub clear_armed_at: Option<std::time::Instant>,
    /// The pattern text this panel last put on the clipboard, so the COPY key can read as pressed while the clipboard still
    /// holds the pattern on screen. `None` until something is copied — a paste from elsewhere is not this panel's copy.
    pub copied: Option<String>,
    /// The pattern on screen encoded as clipboard text, kept beside the `Arc` it was encoded from. The COPY key asks every
    /// frame whether the clipboard still holds what is on screen, and encoding it each time was a `String` per frame on the UI
    /// thread; this way the encoding happens when the pattern changes. Never saved: it caches what is already there.
    pub copy_text: Option<(Arc<Pattern>, PatternId, String)>,
    /// Whether the OS clipboard holds a pattern this build can paste. The PASTE key is lit and clickable only while
    /// true; otherwise it is greyed out and unclickable. `main` polls the clipboard and `dispatch::clipboard` updates it on
    /// copy/paste events; never saved.
    pub clipboard_has_pattern: bool,
    /// Set by the SAVE key; consumed by `main`, which writes the session and clears `dirty`.
    pub save_requested: bool,
    /// Set by the transport row; consumed by `main`, which owns the rack's transport. A request rather than a write: the
    /// rack fans a change out to every device, so writing the displayed device's own atomic would be undone by the next sync.
    pub transport_request: Option<transport::Request>,
    /// The songs card, what it asked for, and the song this session is working on.
    pub songs: SongState,
    /// Where the MIDI-learn flow is: idle, waiting for a knob, or waiting for a controller.
    pub learn: learn::Step,
    /// The mapping browser card: open state, scroll position, and its card-level listen and face-pick modes.
    pub mapping_card: mapping_card::Card,
    /// Step mode: a note typed on a keyboard writes the selected step and walks to the next one.
    pub step_mode: bool,
    /// Whether the PolySampler's `ROLL` face is up over the middle bands.
    pub roll: bool,
    /// The lowest visible pitch of the roll's 24-row window.
    pub roll_low: i32,
    /// The roll's selected note slot, or `None`. Validated against the live pattern every frame.
    pub roll_selected: Option<usize>,
    /// The roll header's highlighted-note `NOTE LEN` field text. Transient: restored from the selected note while the
    /// field is not being edited, and cleared when the roll closes.
    pub roll_len_text: String,
    /// Whether the `NOTE LEN` field has taken the keyboard for this edit.
    pub roll_len_editing: bool,
    /// The held roll step-entry chord waiting for its last release. Transient, never saved.
    pub roll_entry: Option<roll::StepEntry>,
    /// How many grid cells the next step-entered roll note lasts. An editing preference, never saved.
    pub roll_step_length: u8,
    /// The note drag in progress in the roll, if any.
    pub roll_drag: Option<roll::Drag>,
    /// The gutter pitch currently held for audition in the roll, if any.
    pub roll_preview: Option<u8>,
    /// Whole-pattern snapshots for the current roll session, oldest first (`Ctrl+Z`). Unbounded while the roll stays
    /// open; cleared when the roll closes or the pattern/device/song changes. Never saved.
    pub roll_undo: Vec<Pattern>,
    /// The pattern as it was before an in-progress roll drag, committed to `roll_undo` on release if the drag changed it.
    pub roll_drag_before: Option<Pattern>,
    /// Continuous positions of the two LFO retrigger detent dials while a drag is in flight. Not saved.
    pub lfo_retrig_knob: [f32; acid_core::sampler::LFOS],
    /// Which LFO's retrigger dial is being dragged, if any.
    pub lfo_retrig_dragging: Option<usize>,
    /// The keys that have written a step and not been released yet. A press for a key that is already here is a repeat
    /// however egui labelled it, so it writes nothing; the release is what walks the border on.
    pub placed: Vec<egui::Key>,
    /// The computer keyboard's keys currently down, each with the device it was played on. Transient and rack-wide, not
    /// part of a device's [`PanelEdit`]: a lock or selection change must still know which device to release.
    pub held_keys: Vec<HeldKey>,
    /// Whether hovering a knob or a button explains it. On unless the player turns it off with the TOOLTIPS switch in
    /// the settings card.
    pub tooltips: bool,
    /// Whether the session writes itself when it changes. Off unless the player turns it on with the AUTOSAVE switch:
    /// saving is manual, and the lamp plus the SAVE key are how a player knows where they stand.
    pub autosave: bool,
    /// Whether the console runs on eco's shorter delay lines — two seconds instead of three and a fifth. It is a choice
    /// about the *machine* and not about the mix, so it lives here beside `tooltips` and `autosave` and not in `Mix`, and it
    /// travels in the save file for the same reason: a session opened in eco never allocates the big lines at all.
    pub eco: bool,
    /// Something the panel wants to say — "saved as Acid 2", "could not import: …" — with the moment it was said. It
    /// outlives the card that asked for it, and it clears itself, so a message is never something to dismiss.
    pub notice: Option<(String, std::time::Instant)>,
    /// True while the settings card is showing.
    pub settings_open: bool,
    /// What that card shows: the two device lists (read on the rising edge of `settings_open`, because enumerating them
    /// costs a round trip each) and, copied every frame while the card is up, which devices are in use and what the two
    /// supervisors say. `main` fills it because it owns the ports and the streams.
    pub settings: settings::Settings,
    /// Set by the card, consumed by `main` on the next frame.
    pub settings_request: Option<settings::Request>,
    /// The SCALE knob's position while a drag is in flight, `0.0..=1.0`; `None` at rest, when the focused device's
    /// `SharedState` is the one truth for the scale and the knob sits on its detent. `draw_panel` clears it when the
    /// panel switches devices, because the position belongs to the device that was being turned; once the hand lets go,
    /// the position snaps to a detent, is written to `SharedState`, and the field rests again. Keeping it out of
    /// [`PanelEdit`] is what keeps it temporary instead of a second per-device copy of the scale.
    pub scale_knob: Option<f32>,
    /// The strip: one cell per device, and which of them is on the panel. `main` fills it from the rack every frame, the
    /// way `pattern` is filled from the device's state, because the panel paints and never owns the list.
    pub strip: strip::Strip,
    /// The drag on the strip while one is up: the machine it is carrying, by **number**, and the cell it is over. The strip
    /// writes and reads it; `main` never does, because the move itself arrives as a `Request` when the hand lets go, exactly as
    /// a cell click does.
    pub strip_drag: Option<strip::StripDrag>,
    /// The rack's states, one per device in rack order, filled by `main` once a frame — the mixer's strips and the strip band
    /// read the same list, so a strip the panel draws is a strip that exists.
    pub states: Vec<Arc<crate::state::SharedState>>,
    /// The rack's one mix — the master fader and meter, and the global reverb's controls. The same `Arc` the audio thread
    /// reads, so the panel's master fader and the mixer's master gain are one cell, not two opinions.
    pub global: Arc<crate::device::GlobalMix>,
    /// The rack-level performance map, focus and learn state, filled by `main` from the rack.
    pub performance: Arc<crate::midi::performance::PerformanceState>,
    /// Whether the `MIX` face is up. The knob, performance and step bands give way to the mixer while it is, and the switch row
    /// and the bands above and below stay where they are.
    pub mixer: bool,
    /// When the clip lamp stops holding after the last clip consumed from the master.
    pub clip_until: Option<std::time::Instant>,
    /// The device numbers the rack has soloed, in rack order; every soloed key reads it.
    pub solo: Vec<usize>,
    /// Whether the `SONG` timeline face is up. It takes over the same middle bands as MIX and ROLL.
    pub timeline: bool,
    /// The timeline face's view: mirrored arrangement/lanes/playhead plus the panel's selection and drags.
    pub timeline_view: timeline::View,
    /// The timeline face's request for `main`, consumed on the next frame.
    pub timeline_request: Option<timeline::Request>,
    /// Set while a timeline bar is open in the machine editor: the slim `BAR n` / `BACK` strip
    /// the face paints over the editor.
    pub bar_edit: Option<timeline::BarEditView>,
    /// The record controls the timeline face owns: targets, arms, mode and lamps.
    pub record: record::Controls,
    /// Which way round to paint the face: the selected device's scheme, filled by `main` every frame the way the strip is.
    /// The cards ignore it — they are furniture, and stay black whatever the face does. Every surface laid over the panel is a
    /// card and is furniture too.
    pub scheme: crate::device::Scheme,
    /// Set by the strip and by `Ctrl+1..8`, drained by `main` after the frame. The panel cannot reach the rack, so asking
    /// is the only way it can select a device, mute one or add one.
    pub device_request: Option<crate::device::Request>,
    /// The device card: which device it is about and what `main` last read into it. One card at a time with help, songs
    /// and settings — `open_device_card` is the only way in, so the rule cannot be forgotten at one of the three.
    pub device_card: device_card::Card,
    /// The picker: whether the card that offers the kinds of device is up. The strip's `+` asks for it and `main` opens it;
    /// it closes itself, because nothing on it is a reading of the machine.
    pub device_picker: device_card::Picker,
    /// The effect picker: which slot's card is up, if one is. The band's heading opens it, it writes the kind a row was clicked
    /// for, and it closes itself — nothing on it is a reading of the machine.
    pub effect_picker: Option<SlotTarget>,
    /// The sidechain card: which track a compressor's detector listens to. The row's `SC` key opens it, a row answers it and it closes
    /// itself — like the effect picker, nothing on it is a reading of the machine.
    pub sidechain_picker: Option<SlotTarget>,
    /// The door that opened the sample browser: which slot wants a file, or the sampler's import. Set beside
    /// [`PanelState::open_sample_browser`] by [`open_vocoder_mod`] and [`open_sampler_import`], and drained by `main`
    /// once the browser closes, so a cancelled browse leaves nothing behind and the two doors cannot cross-wire.
    pub sample_door: Option<SampleDoor>,
    /// The sample browser: the directory it lists, the entries `main` read there, the selected row, and the file `LOAD`
    /// handed back. The card paints; `sample_browser::service` is the disk half `main` calls each frame.
    pub sample_browser: sample_browser::Browser,
    /// The mixer effect rows' page, per slot instance: which three of a six-knob kind's two pages is up. Reset to page 1 when
    /// the slot's kind changes. Ephemeral view state — not saved, not learned, not a `KindSwitch`.
    pub effect_pages: BTreeMap<EffectPageKey, EffectPage>,
    /// The RE-PLAYER's sample card: whether the waveform, `START` field and keys are up. The face's sample heading opens
    /// it, and `CLOSE`, Escape or a click outside puts it away.
    pub replayer_card: bool,
    /// The sample card's `START` field while it is being typed into; `None` text is refreshed from the atomic every
    /// frame the field is not editing.
    pub replayer_start_text: String,
    /// Whether the card's `START` field has taken the keyboard for this edit.
    pub replayer_start_editing: bool,
    /// The CHOPPER's break card: whether the waveform, the two marker fields and the keys are up. The face's
    /// break heading opens it, and `CLOSE`, Escape or a click outside puts it away.
    pub chopper_card: bool,
    /// The break card's `START` field while it is being typed into; refreshed from the break every frame the field is
    /// not editing.
    pub chopper_start_text: String,
    /// The break card's `END` field while it is being typed into.
    pub chopper_end_text: String,
    /// Whether the break card's `START` field has taken the keyboard for this edit.
    pub chopper_start_editing: bool,
    /// Whether the break card's `END` field has taken the keyboard for this edit.
    pub chopper_end_editing: bool,
    /// The sampler's patch card: whether the list of patches is up. The face's heading opens it, a row asks the rack for that
    /// patch (`device::Request::SetPatch`) and it closes itself — like the effect picker, nothing on it is a reading of the
    /// machine, because which patch a sampler plays is a name the loader resolves and this card only offers the names.
    pub sampler_card: bool,
    /// The card's window: which row the visible part of the list starts at, and whether `DELETE` has been pressed once.
    /// Both are the card's own, and both reset when it closes.
    pub sampler_card_scroll: usize,
    /// The sampler patch card's audition toggle: while the card is up and this is on, the hovered patch's sample is
    /// published as the preview. Off by default and put back off when the card closes.
    pub sampler_preview: bool,
    /// The patch row the pointer is on in the open patch card; the audition follows it while the headphone button is
    /// on. `None` when the pointer is off every patch row.
    pub sampler_hover: Option<String>,
    /// The patch whose sample the audition published as the preview, so the same `Arc` is not republished every frame;
    /// `None` when the audition is silent.
    pub sampler_audition: Option<String>,
    /// The audition's decode cache: each patch's first sounding zone decoded once per name and engine rate, so sweeping
    /// the pointer across the list does not re-decode a patch's zones. Cleared when the card closes.
    pub sampler_audition_cache: BTreeMap<(String, u32), Arc<[f32]>>,
    /// The patch card: whether the voice list is up, its scroll window, selected bank, bank list and menu state.
    pub patch_card: patch_card::PatchCardState,
    /// The player's own patch names, as `main` last read them. The face never touches the disk: a card whose rows came
    /// from its own `read_dir` would be a second reader of one folder, free to disagree with the loader.
    pub sampler_patches: Vec<String>,
    /// Whether `main` should re-read them — set when the card opens, and again after an import or a delete.
    pub sampler_refresh: bool,
    /// The edit card: the patch it edits, its zone-list scroll, rename field, trim handle/preview and delete armings.
    pub sampler_edit: Option<sampler_panel::EditState>,
    /// The held preview note's pitch and the device number whose card started it.
    pub preview_note: Option<(u8, usize)>,
    /// A preview release aimed at a device no longer on the panel, waiting for `main` to apply on the rack.
    pub pending_preview_release: Option<(usize, u8)>,
    /// The device whose editor the flat fields currently hold, by its number — the identity that does not move when a
    /// device before it is removed. `None` until the first frame shows one.
    pub focused: Option<usize>,
    /// One editor per device, keyed by that device's number: written when a switch leaves a device, read when one
    /// arrives, so looking away and back keeps the step, the step mode and the randomise dials. Keyed by number rather
    /// than by position because the position is exactly what a removal moves: a survivor would otherwise inherit the
    /// removed device's editor. A device that is gone has its slot dropped on the next frame.
    pub edit_slots: BTreeMap<usize, PanelEdit>,
}

/// The songs card and everything it asked for.
///
/// One value because a request without a card, or a name for a song nobody opened, is not a state the panel can be in:
/// the card asks, `main` answers, and the answer is cleared with the card.
#[derive(Default)]
pub struct SongState {
    /// The card while it is open, `None` when it is closed.
    pub card: Option<banks::Banks>,
    /// What the card asked for; consumed by `main`, which owns the files.
    pub request: Option<banks::Request>,
    /// The song this session is working on, once it has a name.
    pub name: Option<String>,
    /// The song file this session is saved as, if it is one. A demo arrives with `None`: it is a new song under a name, and
    /// nothing of it is on disk until the player saves it.
    pub file: Option<String>,
    /// The bank file the **selected** device's bank came from, if it came from one. `SAVE BANK` compares against this the way
    /// `file` is compared against the song's name, so the two documents follow one rule. It is about one device's bank, so it
    /// cannot outlive that: `NEW`, a song load and a change of selection clear it.
    pub bank_file: Option<String>,
    /// The rack file the session's machines came from, if they came from one. `SAVE RACK` compares against this the way
    /// `file` is compared against the song's name, so the two documents follow one rule. Unlike `bank_file` it survives a
    /// change of selection — it is the whole rack's, not one machine's — and it lives for the session, because the save
    /// file records no such fact.
    pub rack_file: Option<String>,
}
/// What the player chose on the panel, consumed by `main` on the next frame. The output list lives in the settings card,
/// which asks for a choice the same way the old status-line picker did, so the stream handling is unchanged. The inputs
/// are not here: a port row is a switch, so opening one is a state `main` acts on, not a choice it waits for.
#[derive(Default)]
pub struct PickerState {
    /// The audio output the player chose.
    pub output_choice: Option<String>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            knobs: [0.5; Knob::ALL.len()],
            junior_knobs: [0.5; crate::junior_knobs::JuniorKnob::ALL.len()],
            ceazy_knobs: [0.5; crate::ceazy_knobs::CeazyKnob::ALL.len()],
            corgy_knobs: [0.5; crate::corgy_knobs::CorgyKnob::ALL.len()],
            amp_env: [0.0; crate::amp_env::AmpEnvControl::ALL.len()],
            pattern: Arc::new(Pattern::empty()),
            pattern_id: PatternId { bank: 0, number: 0 },
            tempo: DEFAULT_BPM,
            playing: false,
            position: 0,
            last_pitch: acid_core::pitch::Pitch::C,
            last_octave: 0,
            drag: None,
            dirty: false,
            volume: acid_core::engine::DEFAULT_VOLUME_KNOB,
            clip_until: None,
            solo: Vec::new(),
            midi_given_up: false,
            reprobe_requested: false,
            picker: PickerState::default(),
            help_visible: false,
            selected: 0,
            drum: drum_panel::DrumView::default(),
            kits: kits::Kits::default(),
            kit_dirty: BTreeSet::new(),
            kit_names: BTreeMap::new(),
            kits_request: None,
            clear_armed_at: None,
            copied: None,
            copy_text: None,
            clipboard_has_pattern: false,
            save_requested: false,
            transport_request: None,
            songs: SongState::default(),
            learn: learn::Step::Idle,
            mapping_card: mapping_card::Card::default(),
            step_mode: false,
            roll: false,
            roll_low: roll::DEFAULT_ROLL_LOW,
            roll_selected: None,
            roll_len_text: String::new(),
            roll_len_editing: false,
            roll_entry: None,
            roll_step_length: 1,
            roll_drag: None,
            roll_preview: None,
            roll_undo: Vec::new(),
            roll_drag_before: None,
            lfo_retrig_knob: [0.0; acid_core::sampler::LFOS],
            lfo_retrig_dragging: None,
            placed: Vec::new(),
            held_keys: Vec::new(),
            tooltips: true,
            autosave: false,
            eco: false,
            notice: None,
            settings_open: false,
            settings: settings::Settings::default(),
            settings_request: None,
            scale_knob: None,
            strip: strip::Strip::default(),
            strip_drag: None,
            // The rack's mirror: empty until `main` fills it, which is what a panel built by a test sees too. The global mix is
            // its own until then, so the master fader has cells to move rather than a panic to avoid.
            states: Vec::new(),
            global: Arc::new(crate::device::GlobalMix::default()),
            performance: Arc::new(crate::midi::performance::PerformanceState::new()),
            mixer: false,
            timeline: false,
            timeline_view: timeline::View::default(),
            timeline_request: None,
            bar_edit: None,
            record: record::Controls::default(),
            scheme: crate::device::Scheme::Black,
            device_request: None,
            device_card: device_card::Card::default(),
            device_picker: device_card::Picker::default(),
            effect_picker: None,
            sidechain_picker: None,
            sample_door: None,
            sample_browser: sample_browser::Browser::default(),
            effect_pages: BTreeMap::new(),
            replayer_card: false,
            replayer_start_text: String::new(),
            replayer_start_editing: false,
            chopper_card: false,
            chopper_start_text: String::new(),
            chopper_end_text: String::new(),
            chopper_start_editing: false,
            chopper_end_editing: false,
            sampler_card: false,
            sampler_card_scroll: 0,
            sampler_preview: false,
            sampler_hover: None,
            sampler_audition: None,
            sampler_audition_cache: BTreeMap::new(),
            patch_card: patch_card::PatchCardState {
                open: false,
                scroll: 0,
                bank_open: false,
                bank_scroll: 0,
                bank: crate::fm_banks::TAKKA_BANK.to_string(),
                banks: Vec::new(),
                refresh: false,
            },
            sampler_edit: None,
            preview_note: None,
            pending_preview_release: None,
            sampler_patches: Vec::new(),
            sampler_refresh: false,
            focused: None,
            edit_slots: BTreeMap::new(),
        }
    }
}

/// The selector ids a face owns for keyboard stepping, if it has any.
///
/// One answer for `main`'s key routing, so a new face cannot teach the binary a selector id the widget does not use.
/// A face may own more than one selector (the CEAZY has `VIB WAVE`, `DCA KEY`, `DCW KEY` and `LINE`).
pub fn selector_ids(kind: crate::device::DeviceKind) -> &'static [&'static str] {
    match kind {
        crate::device::DeviceKind::Fm => &[fm_panel::ALGO_SELECTOR_ID],
        crate::device::DeviceKind::Sampler | crate::device::DeviceKind::PolySampler => {
            &[sampler_panel::ZONE_SELECTOR_ID]
        }
        crate::device::DeviceKind::Junior => &[junior_panel::WAVE_SELECTOR_ID],
        crate::device::DeviceKind::Acid => &[row_knobs::WAVEFORM_SELECTOR_ID],
        crate::device::DeviceKind::Drums => &[],
        crate::device::DeviceKind::Texzy => &[texzy_panel::ALGO_SELECTOR_ID],
        crate::device::DeviceKind::RePlayer => &[],
        crate::device::DeviceKind::Chopper => &[chopper_panel::SPEED_SELECTOR_ID],
        crate::device::DeviceKind::Ceazy => &[
            ceazy_panel::VIB_WAVE_SELECTOR_ID,
            ceazy_panel::DCA_KEY_SELECTOR_ID,
            ceazy_panel::DCW_KEY_SELECTOR_ID,
            ceazy_panel::LINE_SELECTOR_ID,
        ],
        crate::device::DeviceKind::Corgy => &[corgy_panel::MODE_SELECTOR_ID],
    }
}

impl PanelState {
    /// How long a notice stays on the status line before the MIDI status comes back.
    pub const NOTICE_FOR: std::time::Duration = std::time::Duration::from_secs(4);

    /// Say something on the status line. It survives the card that asked for it, and it clears itself.
    pub fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), std::time::Instant::now()));
    }

    /// The page (1-based) a mixer effect row shows, reset to 1 when the slot's kind changed since the last frame. The
    /// remembered kind is stored back, so the next frame can tell a kind change from a hand moving the page.
    pub fn effect_page(&mut self, key: EffectPageKey, kind: crate::effects::EffectKind) -> usize {
        let pages = kind.pages().max(1);
        let page = match self.effect_pages.get(&key) {
            Some(saved) if saved.kind == kind => saved.page.clamp(1, pages),
            _ => 1,
        };
        self.effect_pages.insert(key, EffectPage { kind, page });
        page
    }

    /// Move a mixer effect row to `page`, clamped to the kind's page count.
    pub fn set_effect_page(
        &mut self,
        key: EffectPageKey,
        kind: crate::effects::EffectKind,
        page: usize,
    ) {
        self.effect_pages.insert(
            key,
            EffectPage {
                kind,
                page: page.clamp(1, kind.pages().max(1)),
            },
        );
    }

    /// What a write of the session meant for the panel: clean when the session file and the kit both wrote, still dirty
    /// when the kit did not (SAVE is still the player's to press), and — when the write itself failed — the reason on the
    /// status line, because a GUI player never sees the terminal.
    ///
    /// A failed write does not make a *saved* session dirty: the file on disk is still its own, so the name stays as it
    /// was — amber if the session was unsaved, plain silk if it already matched. `main` attaches the write's own words: the
    /// panel says them, `persist` owns them.
    pub fn write_finished(&mut self, written: Result<(), String>, kit_written: bool) {
        match written {
            Ok(()) if kit_written => self.dirty = false,
            Ok(()) => {}
            Err(why) => self.notify(format!("could not save: {why}")),
        }
    }

    /// Show the device card for `index`, and put every other card away: there is room for one, and this one is painted over
    /// the panel last.
    ///
    /// F3, the caret on the strip's selected cell and `main`'s `Request::Open` all arrive here, so the one-card rule cannot
    /// be remembered at two of the three and forgotten at the last.
    pub fn open_device_card(&mut self, index: usize) {
        self.put_cards_away();
        self.device_card.open = Some(index);
    }

    /// Whether the panel's own controls should explain themselves right now.
    ///
    /// `tooltips` is the player's switch; this is the same question asked of the *panel*, and a card standing over it changes the
    /// answer. A hint about a knob hidden under a card is the wrong hint, and egui paints one tooltip a frame — the first one
    /// asked for — so the panel would otherwise keep the card's own hints from ever being read. The cards ask `tooltips`, and "a
    /// card is up" is [`PanelState::a_card_is_up`] — the one answer to that question, already spoken for `dispatch`.
    pub fn help(&self) -> bool {
        self.tooltips && !self.a_card_is_up()
    }

    /// Whether the master clip lamp is still holding a clip.
    pub fn clip_lit(&self) -> bool {
        self.clip_until
            .is_some_and(|until| std::time::Instant::now() < until)
    }

    /// Put every card away: the one spelling of "one card at a time".
    ///
    /// Every path that *opens* a card calls this and then sets its own flag, so a card added later cannot be forgotten by
    /// four callers that each list the others by hand — which is what the kit browser was, and what made Escape give up a
    /// card nobody could see. Closing an open edit card here also asks `main` to cancel the draft it belonged to;
    /// [`PanelState::open_edit_card`] is the one opener that replaces it with a fresh draft instead.
    pub fn put_cards_away(&mut self) {
        if self.dismiss_cards() {
            self.device_request = Some(crate::device::Request::CancelPatch);
        }
    }

    /// Close every card, answering whether an open edit card was among them.
    fn dismiss_cards(&mut self) -> bool {
        self.device_card = device_card::Card::default();
        self.device_picker.open = false;
        self.effect_picker = None;
        self.sidechain_picker = None;
        self.settings_open = false;
        self.help_visible = false;
        self.songs.card = None;
        kits::close(self);
        self.close_replayer_card();
        self.close_chopper_card();
        self.close_sampler_card();
        self.patch_card.open = false;
        let had_edit_card = self.sampler_edit.is_some();
        self.close_edit_card();
        mapping_card::close(self);
        sample_browser::close(self);
        had_edit_card
    }

    /// Put the device card away, mirror and all: its name, its route and its arming are readings of one device, and none of
    /// them may be shown against the next one.
    ///
    /// F3, Escape, the card's CLOSE key and its shield all arrive here, and would otherwise be four places that have to
    /// remember to clear the same seven fields.
    pub fn close_device_card(&mut self) {
        self.device_card = device_card::Card::default();
        // The patch card's audition is a preview of the face the card covers; when the card goes, silence follows it.
        self.global.set_preview(None);
        self.sampler_preview = false;
        self.sampler_hover = None;
        self.sampler_audition = None;
        self.sampler_audition_cache.clear();
    }

    /// Close the RE-PLAYER's sample card and forget any half-typed start.
    pub fn close_replayer_card(&mut self) {
        self.replayer_card = false;
        self.replayer_start_editing = false;
        self.replayer_start_text.clear();
    }

    /// Close the CHOPPER's break card and forget any half-typed marker.
    pub fn close_chopper_card(&mut self) {
        self.chopper_card = false;
        self.chopper_start_editing = false;
        self.chopper_end_editing = false;
        self.chopper_start_text.clear();
        self.chopper_end_text.clear();
    }

    /// Close the sampler's patch library and silence any audition it was playing.
    pub fn close_sampler_card(&mut self) {
        self.sampler_card = false;
        self.sampler_preview = false;
        self.sampler_hover = None;
        self.sampler_audition = None;
        self.sampler_audition_cache.clear();
        self.global.set_preview(None);
    }
    /// Whether any card is open over the panel.
    ///
    /// The one spelling of "the face is covered", asked by everything that would otherwise change something a card hides: the
    /// step editor's arrows and `Enter`, the drum face's voice walk, step move and step writes, the computer keyboard's step
    /// writes, and a MIDI note waiting to be placed. A card is modal by design, so a writer that does not ask this is a write a
    /// player cannot see.
    pub fn a_card_is_up(&self) -> bool {
        self.help_visible
            || self.settings_open
            || self.kits.open
            || self.songs.card.is_some()
            || self.device_card.open.is_some()
            || self.device_picker.open
            || self.effect_picker.is_some()
            || self.sidechain_picker.is_some()
            || self.replayer_card
            || self.chopper_card
            || self.sampler_card
            || self.patch_card.open
            || self.sampler_edit.is_some()
            || self.mapping_card.open
            || self.sample_browser.open
    }

    /// Open the sample browser on `dir`, putting every other card away: there is room for one card, and the browser is
    /// the one a sample door opens.
    pub fn open_sample_browser(&mut self, dir: std::path::PathBuf) {
        sample_browser::open(self, dir);
    }

    /// Close the sample browser and silence its preview.
    pub fn close_sample_browser(&mut self) {
        sample_browser::close(self);
    }

    /// Show the picker, and put every other card away: there is room for one, and this is the one that adds a device.
    pub fn open_device_picker(&mut self) {
        self.put_cards_away();
        self.device_picker.open = true;
    }

    /// Open the edit card for `name`, putting every other card away and starting from a fresh edit state.
    pub fn open_edit_card(&mut self, name: &str) {
        self.dismiss_cards();
        let device = self
            .strip
            .cells
            .get(
                self.strip
                    .selected
                    .min(self.strip.cells.len().saturating_sub(1)),
            )
            .map_or(0, |cell| cell.number);
        self.sampler_edit = Some(sampler_panel::EditState::open(name, device));
    }

    /// Close the edit card and forget what it was showing.
    pub fn close_edit_card(&mut self) {
        self.sampler_edit = None;
    }

    /// Reopen the edit card on `name` after `main` has landed a draft edit (a new patch from a sample, or a zone staged
    /// through `+ ADD A ZONE`), mirroring the draft's dirty lamp.
    pub fn reopen_sampler_edit(&mut self, name: &str, dirty: bool) {
        self.open_edit_card(name);
        if let Some(card) = self.sampler_edit.as_mut() {
            card.dirty = dirty;
        }
    }

    /// End the current roll editing session: its undo history, any pending drag snapshot and any drag still under the
    /// pointer are spent. The roll face calls this when it closes, and a pattern, device or song change does too.
    pub fn end_roll_session(&mut self) {
        self.roll_undo.clear();
        self.roll_drag_before = None;
        self.roll_drag = None;
        self.roll_len_text.clear();
        self.roll_len_editing = false;
        roll::cancel_step_entry(self);
    }
    /// The stable number of the device currently on the panel, if the strip has been filled.
    fn selected_device_number(&self) -> Option<usize> {
        self.strip
            .cells
            .get(
                self.strip
                    .selected
                    .min(self.strip.cells.len().saturating_sub(1)),
            )
            .map(|cell| cell.number)
    }

    /// Play a typed note through the selected device's published patch while the preview is held. Invalid text is a
    /// notice and plays nothing.
    pub fn play_preview(&mut self, shared: &SharedState, text: &str) {
        let Some(midi) = crate::pitch::parse_note(text) else {
            self.notify("that is not a note name");
            return;
        };
        let device = self
            .sampler_edit
            .as_ref()
            .map(|edit| edit.device)
            .or_else(|| self.selected_device_number())
            .unwrap_or(0);
        self.roll_preview = None;
        if self.preview_note == Some((midi, device)) {
            return;
        }
        self.release_preview(shared);
        shared.notes.press(midi);
        self.preview_note = Some((midi, device));
    }

    /// Preview a MIDI note on the selected device while held (the roll's pitch labels).
    pub fn play_preview_midi(&mut self, shared: &SharedState, midi: u8) {
        let device = self.selected_device_number().unwrap_or(0);
        if self.preview_note == Some((midi, device)) {
            return;
        }
        self.release_preview(shared);
        shared.notes.press(midi);
        self.preview_note = Some((midi, device));
    }

    /// Release a held preview note on the device it started on; if another device is now on the panel, leave the
    /// release for `main`, which owns the rack and can reach the old device's note set.
    pub fn release_preview(&mut self, shared: &SharedState) {
        let Some((midi, device)) = self.preview_note.take() else {
            return;
        };
        if self.selected_device_number() == Some(device) {
            shared.notes.release(midi);
        } else {
            self.pending_preview_release = Some((device, midi));
        }
    }

    /// The release of a preview note whose device left the panel, for `main` to apply on the rack.
    pub fn take_preview_release(&mut self) -> Option<(usize, u8)> {
        self.pending_preview_release.take()
    }

    /// Release a held preview note when the edit card has closed.
    pub fn tick_preview(&mut self, shared: &SharedState) {
        if self.roll_preview.is_some() && !self.roll {
            self.roll_preview = None;
            self.release_preview(shared);
        }
        if self.sampler_edit.is_none() && self.roll_preview.is_none() {
            self.release_preview(shared);
        }
    }

    /// The notice still worth showing at `now`, if any.
    pub fn notice_now(&self, now: std::time::Instant) -> Option<&str> {
        self.notice
            .as_ref()
            .filter(|(_, at)| now.duration_since(*at) < Self::NOTICE_FOR)
            .map(|(text, _)| text.as_str())
    }

    /// What kind of machine the strip says is on the panel.
    ///
    /// `main` owns the rack and fills the strip each frame, so this is a reading of that mirror — the panel may be a frame
    /// behind a removal, which is why it is a `get` and why an empty rack answers the acid face. One method for the two
    /// places that ask: `draw_panel` decides which face to paint from it, and `dispatch` decides whether the keyboard's step
    /// editor belongs to this machine.
    pub fn showing_kind(&self) -> crate::device::DeviceKind {
        self.strip
            .cells
            .get(
                self.strip
                    .selected
                    .min(self.strip.cells.len().saturating_sub(1)),
            )
            .map_or(crate::device::DeviceKind::Acid, |cell| cell.kind)
    }

    /// The stable number of the machine the face is showing: the strip cell's number, or the performance focus as a
    /// fallback before the first mirror fill. Every face/mixer learn pick uses the explicit `Device(n)` scope this names,
    /// so clicking strip 2 teaches strip 2 rather than whichever machine happened to be selected.
    pub fn face_device_number(&self) -> usize {
        self.strip
            .cells
            .get(
                self.strip
                    .selected
                    .min(self.strip.cells.len().saturating_sub(1)),
            )
            .map_or_else(|| self.performance.focus_device(), |cell| cell.number)
    }

    /// The explicit device scope a face control learns on.
    pub fn face_device(&self) -> crate::midi::performance::DeviceScope {
        crate::midi::performance::DeviceScope::Device(self.face_device_number())
    }

    /// The kit line a device's hover tip shows: `Kit: <name>` for a device whose kind has a kit and whose kit name
    /// `main` has filled, and `None` for every other kind or a device not yet named.
    pub fn device_detail(&self, index: usize) -> Option<String> {
        let cell = self.strip.cells.get(index)?;
        if !cell.kind.has_kit() {
            return None;
        }
        self.kit_names
            .get(&cell.number)
            .map(|name| format!("Kit: {name}"))
    }
}

/// What the panel remembers about one device while another is displayed.
///
/// Exactly the fields that are *not* re-read from `SharedState` every frame: `knobs`, `volume`, `pattern`, `tempo`,
/// `playing` and `position` are mirrors and need no slot. A field added later that is neither a mirror nor here will reset
/// on every device switch, which is why every one of them lives here.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelEdit {
    pub pattern_id: PatternId,
    pub selected: usize,
    pub step_mode: bool,
    pub roll: bool,
    pub roll_low: i32,
    pub roll_selected: Option<usize>,
    pub roll_step_length: u8,
    pub placed: Vec<egui::Key>,
    pub last_pitch: Pitch,
    pub last_octave: i8,
}

impl PanelEdit {
    /// The editor a device the panel has never shown starts with: the panel's own defaults, taken from `PanelState::default`
    /// so the two cannot drift apart.
    pub fn of_defaults() -> Self {
        let mut fresh = PanelState::default();
        fresh.save_edit()
    }
}

impl PanelState {
    /// Take the flat editor fields into a slot — the outgoing half of a device switch.
    pub fn save_edit(&mut self) -> PanelEdit {
        PanelEdit {
            pattern_id: self.pattern_id,
            selected: self.selected,
            step_mode: self.step_mode,
            roll: self.roll,
            roll_low: self.roll_low,
            roll_selected: self.roll_selected,
            roll_step_length: self.roll_step_length,
            placed: self.placed.clone(),
            last_pitch: self.last_pitch,
            last_octave: self.last_octave,
        }
    }

    /// Put a slot back into the flat fields — the incoming half of a device switch.
    pub fn load_edit(&mut self, edit: PanelEdit) {
        self.pattern_id = edit.pattern_id;
        self.selected = edit.selected;
        self.step_mode = edit.step_mode;
        self.roll = edit.roll;
        self.roll_low = edit.roll_low;
        self.roll_selected = edit.roll_selected;
        self.roll_step_length = edit.roll_step_length;
        self.placed = edit.placed;
        self.last_pitch = edit.last_pitch;
        self.last_octave = edit.last_octave;
        self.end_roll_session();
        self.lfo_retrig_dragging = None;
    }
}
/// How long until the next frame: the mixer's meters want 16 ms, everything else 200 ms.
///
/// One function so the animation and the clock that paces it cannot disagree, and so the period is asserted by a test rather
/// than remembered by a reader.
pub fn repaint_after(mixer: bool) -> std::time::Duration {
    std::time::Duration::from_millis(if mixer { 16 } else { 200 })
}

/// Paint the whole panel into `ui`: face, displays, knobs, step keys, switches and transport legends.
///
/// Painting uses absolute rects from `layout`, so the panel lands in the same place whatever the Ui's own
/// cursor is doing. Returns nothing: Phase 07 wires the controls to the engine.
pub fn draw_panel(state: &mut PanelState, shared: &SharedState, ui: &mut egui::Ui) {
    // A clip the audio thread saw becomes a lamp held for a moment; reading clears the flag so the light is a pulse, not a latch.
    if state.global.take_clip() {
        state.clip_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1200));
    }
    // Read every frame, so a change made by a hand that is not the panel's — a learned tempo fader, writing from the MIDI
    // thread — marks the session unsaved the same way a key does. The tempo is in the save file, which is the whole rule.
    if shared.take_tempo_written() {
        state.dirty = true;
    }
    // `main` owns the rack and may have removed a device since it filled the mirror, so the count the strip draws is
    // derived here rather than trusted: the panel may be one frame behind, and it must not be one index out of bounds.
    state.strip.selected = state
        .strip
        .selected
        .min(state.strip.cells.len().saturating_sub(1));
    // What kind of machine is on the panel. The strip is the only place the panel can learn it.
    let kind = state.showing_kind();
    // The strip is a mirror, so the device under the editor can change between frames: save the outgoing device's editor and
    // load the incoming one's. Both are keyed by the device's *number*, because a removal moves every later device's
    // position and would otherwise hand the survivor the removed device's step, step mode and randomise dials. A device the
    // panel has never shown starts on its own first step with the panel's defaults — but keeps the pattern `main` has just
    // pointed the display at, because that is that device's bank, not a default.
    let showing = state
        .strip
        .cells
        .get(state.strip.selected)
        .map(|cell| cell.number);
    // A device that is gone keeps no editor: the map is bounded by the rack, and a number is never reused.
    let present: Vec<usize> = state.strip.cells.iter().map(|cell| cell.number).collect();
    state
        .edit_slots
        .retain(|number, _| present.contains(number));
    if let Some(showing) = showing
        && state.focused != Some(showing)
    {
        if let Some(leaving) = state.focused {
            let edited = state.save_edit();
            state.edit_slots.insert(leaving, edited);
        }
        state.focused = Some(showing);
        let arriving = match state.edit_slots.get(&showing) {
            Some(edit) => edit.clone(),
            None => PanelEdit {
                pattern_id: state.pattern_id,
                ..PanelEdit::of_defaults()
            },
        };
        state.load_edit(arriving);
        // The scale knob's transient drag position belongs to the device that was on the panel; the arriving device
        // starts at rest on its own `SharedState` scale.
        state.scale_knob = None;
    }
    let window = ui.max_rect();
    let roll_open = kind.has_roll() && state.roll && !state.mixer;
    // A roll chord waits for its last release. A structural exit — a card over the face, the roll closing, a device or
    // pattern change, or a lost window focus — drops it without writing a partial chord.
    if state.roll_entry.is_some() {
        let current = shared.pattern();
        let grid_only_change = !std::sync::Arc::ptr_eq(&state.pattern, &current)
            && current.grid != state.pattern.grid
            && current.steps == state.pattern.steps
            && current.notes == state.pattern.notes;
        let pattern_replaced =
            !std::sync::Arc::ptr_eq(&state.pattern, &current) && !grid_only_change;
        if pattern_replaced
            || !kind.has_roll()
            || !roll_open
            || state.a_card_is_up()
            || !ui.input(|input| input.focused)
        {
            roll::cancel_step_entry(state);
        }
    }
    // A focused text field owns the keyboard, and the panel's audition keys are not an exception: with the cursor in the
    // device card's name field, `A` and shift+`A` are a letter and a capital, not a note and a step. The device card is the
    // first field on the face that a player types a *name* into, which is what made this reachable.
    //
    // A drum device answers none of it — see `ui::face::computer_keys`, which is where that decision now lives.
    face::computer_keys(ui, state, shared, kind);

    // Every MIDI note still waiting while the panel is editing (step mode, or shift held) belongs to the selected
    // step. The queue is drained rather than peeked: the mono editors place each note as its own step at its own
    // velocity, while a roll face collects the frame's notes into the pending chord.
    // A card over the face is modal: a note that would land in a step nobody can see is drained and dropped, not placed.
    let editing =
        (state.step_mode || ui.input(|input| input.modifiers.shift)) && !state.a_card_is_up();
    let roll_editing = editing && roll_open && kind.has_roll();
    while let Some(waiting) = shared.waiting.pop() {
        // The queue is drained for every kind — a note that arrived while a drum device was on the panel must not be placed
        // later — but only the 303 and samplers write it into a step. A drum device's MIDI notes are a later round.
        match kind {
            crate::device::DeviceKind::PolySampler
            | crate::device::DeviceKind::Fm
            | crate::device::DeviceKind::Junior
            | crate::device::DeviceKind::Texzy
            | crate::device::DeviceKind::Ceazy
            | crate::device::DeviceKind::Corgy
            | crate::device::DeviceKind::RePlayer
            | crate::device::DeviceKind::Chopper => {
                if !roll_open || state.a_card_is_up() {
                    continue;
                }
                if waiting.on {
                    if roll_editing {
                        crate::trace::note("place midi", || {
                            format!(
                                "note {} velocity {} -> roll step {} (t={:.3})",
                                waiting.note,
                                waiting.velocity,
                                state.selected + 1,
                                0.0
                            )
                        });
                        roll::step_press(
                            state,
                            roll::StepSource::Midi(waiting.note),
                            waiting.note,
                            Some(waiting.velocity),
                        );
                    }
                } else {
                    roll::step_release(state, roll::StepSource::Midi(waiting.note));
                }
            }
            crate::device::DeviceKind::Acid | crate::device::DeviceKind::Sampler => {
                if !editing || !waiting.on {
                    continue;
                }
                let (pitch, octave) = edit::from_midi_note(waiting.note);
                crate::trace::note("place midi", || {
                    format!(
                        "note {} velocity {} -> {pitch:?} {octave} on step {}",
                        waiting.note,
                        waiting.velocity,
                        state.selected + 1
                    )
                });
                selection::place_note(state, shared, pitch, octave, Some(waiting.velocity));
                // The mono step editor keeps placing on note-on: one note, one walk.
                if state.step_mode {
                    let count = state.pattern.len();
                    selection::walk(state, count);
                }
            }
            crate::device::DeviceKind::Drums => {}
        }
    }
    if state.roll_entry.is_some()
        && (!kind.has_roll()
            || !roll_open
            || state.a_card_is_up()
            || !ui.input(|input| input.focused))
    {
        roll::cancel_step_entry(state);
    }
    if kind.has_roll() && roll_open && !state.a_card_is_up() && ui.input(|input| input.focused) {
        roll::commit_step_entry(state, shared);
    }
    let l = layout::layout(window);
    let s = layout::scale(window);
    // The face's palette, from the device on the panel. The cards stay `BLACK`: they are furniture laid over the face, not
    // part of it, and an amber card over an amber face would read as a second instrument.
    let p = theme::palette(state.scheme);
    // The pattern is whatever the UI thread last published — one refcount bump, no allocation.
    state.pattern = shared.pattern();
    state.playing = shared.is_playing();
    // Every dial follows its own atomic: the audio thread (or a learned controller) is the truth between frames, so the
    // face is read back from the catalogue rather than from a slot list. The WAVEFORM knob is the exception — a switch,
    // its position is worked out where the knob is drawn, because only there is it known whether the hand or a learned
    // controller owns it.
    // A drum face fills its seven slots from the selected voice's kit fields inside `drum_panel`, so this 303 read must not
    // run and overwrite them with the 303's atomics.
    face::read_knobs(state, shared, kind);
    match kind {
        crate::device::DeviceKind::Drums => state.drum.selected = shared.drum_voice(),
        crate::device::DeviceKind::Acid
        | crate::device::DeviceKind::Sampler
        | crate::device::DeviceKind::PolySampler
        | crate::device::DeviceKind::Fm
        | crate::device::DeviceKind::Junior
        | crate::device::DeviceKind::Texzy
        | crate::device::DeviceKind::Ceazy
        | crate::device::DeviceKind::Corgy
        | crate::device::DeviceKind::RePlayer
        | crate::device::DeviceKind::Chopper => {}
    }
    state.tempo = shared.tempo_bpm.get();
    state.position = shared.position.load(std::sync::atomic::Ordering::Relaxed);
    state.volume = shared.volume.get();
    panel::paint_panel(ui.painter(), &l, p);
    // The strip sits on the face and asks for what a click meant; `main` answers after the frame.
    strip::paint(ui, state, l.strip, s, p);

    display::paint_display(
        ui.painter(),
        panel::pattern_display_rect(l.top),
        &display::format_pattern(state.pattern_id),
        s,
        p,
    );
    display::paint_display(
        ui.painter(),
        panel::tempo_display_rect(l.top),
        &display::format_tempo(state.tempo),
        s,
        p,
    );
    // Both readouts answer the pointer, so a player who does not know what "A1" or "128" means can ask: a display is
    // still a control, and it is teachable besides.
    let performance = Arc::clone(&state.performance);
    let pattern_target = midi::performance::PerformanceTarget::Pattern {
        device: state.face_device(),
    };
    let tempo_target = midi::performance::PerformanceTarget::Tempo;
    for (name, rect, control, target) in [
        (
            "hover-pattern",
            panel::pattern_display_rect(l.top),
            tips::Control::Pattern,
            pattern_target,
        ),
        (
            "hover-tempo",
            panel::tempo_display_rect(l.top),
            tips::Control::Tempo,
            tempo_target,
        ),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(name), egui::Sense::hover());
        learn::hover(&response, state, control, target);
    }
    // Both readouts wear a learn outline: while choosing, they are the answer to "which one?"; while a learn is
    // listening for one of them, that one keeps its outline (pick or mapped) so the player can see what the controller
    // will bind.
    if let Some(outline) = learn::outline(
        state.learn,
        &state.performance,
        midi::performance::PerformanceTarget::Tempo,
    ) {
        panel::learn_highlight(
            ui.painter(),
            panel::tempo_display_rect(l.top),
            s,
            p,
            outline,
        );
    }
    if let Some(outline) = learn::outline(state.learn, &state.performance, pattern_target) {
        panel::learn_highlight(
            ui.painter(),
            panel::pattern_display_rect(l.top),
            s,
            p,
            outline,
        );
    }
    learn_pick(
        ui,
        state,
        &performance,
        "learn-tempo",
        panel::tempo_display_rect(l.top),
        midi::performance::PerformanceTarget::Tempo,
    );
    learn_pick(
        ui,
        state,
        &performance,
        "learn-pattern",
        panel::pattern_display_rect(l.top),
        pattern_target,
    );

    // The tape deck and the tempo stepper, between the session name and the pattern readout. Its presses are *requests* for
    // the same reason the switches' are: the rack owns the transport, and a key that wrote a device's atomic would be undone by
    // the next fan-out.
    if let Some(request) = tape::draw(ui, state, shared, l.top, s, p) {
        state.transport_request = Some(request);
        // `dirty` is not set here: the tempo's request is applied in `main` through `transport::apply_nudge`, so a nudge
        // from the arrow keys dirties the session the same way the stepper in this deck does.
    }

    // The middle of the strip says one thing at a time: the song the session is working on, or — for a few seconds — what
    // just happened. Notices used to share the line with a MIDI status readout; that readout now lives in the settings card,
    // so the line is the notice's or the song's, never a fight between them.
    let now = std::time::Instant::now();
    if state
        .notice
        .as_ref()
        .is_some_and(|(_, at)| now.duration_since(*at) >= PanelState::NOTICE_FOR)
    {
        state.notice = None;
    }
    let notice = state.notice_now(now);
    let label = panel::song_label_rect(l.top, s);
    // The name carries the save state now that the word is gone (round 3a): the accent while there are unsaved changes,
    // plain silk when the session is written, and `SONG` alone while it has never been named.
    let unsaved = state.dirty;
    let named = state.songs.name.is_some();
    let (line, colour) = match notice {
        Some(message) => (message.to_string(), p.led_accent),
        // `song_label` already carries the `SONG` prefix; a second one made the band read `SONG SONG New song`.
        None if named => (
            song_label(state.songs.name.as_deref()),
            if unsaved { p.led_accent } else { p.silkscreen },
        ),
        None => ("SONG".to_string(), p.silkscreen_dim),
    };
    // The name is drawn in `led_accent` while there are unsaved changes and in plain silk when there are none. The plate the
    // design first proposed was cut by the player, who read it as a stray rectangle under the name rather than as emphasis;
    // the state still reaches the pointer, because the tooltip ends `(unsaved)` or `(saved)`.
    if notice.is_none() {
        // The only dynamic tooltip on this face: it carries a name the player typed, so it cannot come from `ui::tips`.
        let full = song_label(state.songs.name.as_deref());
        let said = if named {
            // `full` already begins with `SONG`: prefixing it again is what made the hover read `SONG SONG New song`.
            format!("{full}\n({})", if unsaved { "unsaved" } else { "saved" })
        } else {
            "SONG\nThis session has no name yet".to_string()
        };
        // The name is a door as well as a label: the bank browser is how a session is loaded and saved, and the icons that
        // used to open it were cut in round 3a for room the deck needed. A label that answers a click is the cheapest way back in.
        let response = ui.interact(
            label,
            ui.scope_id().with("song-title"),
            egui::Sense::click(),
        );
        if response.hovered() {
            response
                .clone()
                .on_hover_text(format!("{said}\nClick for the banks"));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            open_banks(state);
        }
    }
    // Measured, not guessed: the label rect holds a song's name or a notice, and a notice can be longer than the rest
    // of the face. Cutting it with the clip rect alone lost both ends; this keeps the beginning and says it was cut.
    // One font for the measurement and the paint, or the fit would be honest only while two expressions stayed equal.
    let font = theme::legend(10.0 * s);
    let line = text::fit(ui.painter(), &line, font.clone(), label.width());
    // Left-aligned in the corridor: a name is read from its first letter, and a centred one jumps every time it is typed.
    ui.painter().with_clip_rect(label).text(
        egui::Pos2::new(label.left(), label.center().y),
        egui::Align2::LEFT_CENTER,
        line,
        font,
        colour,
    );
    // The mixer takes over the three bands the knob, performance and step rows share — 406 px from the top of the knob band —
    // and everything above and below it stays where it is. `kind` does not matter while it is up: the strips are the rack's,
    // not the selected device's, so a drum device and a 303 show the same console.
    let roll_open = kind.has_roll() && state.roll && !state.mixer && !state.timeline;
    if state.timeline {
        timeline::draw(ui, state, shared, layout::roll_area(&l), s, p);
    } else if state.mixer {
        let areas = layout::mixer_areas(l.knobs.area);
        mixer_panel::draw(ui, state, areas, s, *p);
    } else if roll_open {
        roll::draw(state, shared, ui, layout::roll_area(&l), s, p);
    } else {
        match kind {
            crate::device::DeviceKind::Acid => {
                row_knobs::draw(state, shared, ui, &l, s, p);
                row_perform::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Sampler | crate::device::DeviceKind::PolySampler => {
                // Its own face: the six tone dials and `ZONE` above, the patch heading and the two LFOs in the band the acid
                // spends on its pattern. The poly sampler shares the sampler's control face; the roll takes over the
                // middle bands in its own mode.
                sampler_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Drums => {
                // The dials, the filter key, SHUFFLE, HIT and the grid replace the knob, performance and step rows: on a drum
                // device the 303's rows are gone, not inert.
                drum_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Fm => {
                fm_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Junior => {
                junior_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Texzy => {
                texzy_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::RePlayer => {
                replayer_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Chopper => {
                chopper_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Ceazy => {
                ceazy_panel::draw(state, shared, ui, &l, s, p);
            }
            crate::device::DeviceKind::Corgy => {
                corgy_panel::draw(state, shared, ui, &l, s, p);
            }
        }
    }
    // VOLUME has its own corner of the top strip, before the wordmark, so the row below never needed a cell for it.
    let volume_rect = panel::volume_knob_rect(l.top);
    let mut volume_ui = ui.new_child(egui::UiBuilder::new().max_rect(volume_rect));
    volume_ui.set_clip_rect(volume_rect);
    let volume_before = state.volume;
    let volume_learn_target = midi::performance::PerformanceTarget::Volume {
        device: state.face_device(),
    };
    let learning = learn::active(state.learn);
    let choosing = learning;
    let mut volume_scratch = state.volume;
    let volume_target = if choosing {
        &mut volume_scratch
    } else {
        &mut state.volume
    };
    // The knob returns with the machine face: while the mixer is up the selected strip's fader *is* this level, and two live
    // views of one number on one screen is exactly the confusion this round exists to remove.
    if !state.mixer {
        let response = knob::knob(
            &mut volume_ui,
            // A name, not `Knob::ALL.len()`: an eighth tone knob would take slot 7 and collide with VOLUME's drag id, which
            // `AGENTS.md` counts as behaviour.
            egui::Id::unique(("knob", "volume")),
            "",
            volume_target,
            volume_rect.width(),
            p,
        );
        let shown = state.volume;
        learn::hover_value(
            &response,
            state,
            tips::Control::Volume,
            volume_learn_target,
            || format!("{:.0}%", shown.clamp(0.0, 1.0) * 100.0),
        );
    }
    // The knob's learn ring and its learn target go with the knob: a control the console does not draw cannot be picked, and a
    // highlight on a rect nothing is painted in is a ring around bare face.
    if !state.mixer
        && let Some(outline) = learn::outline(state.learn, &state.performance, volume_learn_target)
    {
        panel::learn_highlight(ui.painter(), volume_rect, s, p, outline);
    }
    if choosing && !state.mixer {
        if ui
            .interact(
                volume_rect,
                ui.scope_id().with("learn-volume"),
                egui::Sense::click(),
            )
            .clicked()
        {
            learn::pick(state, &performance, volume_learn_target);
        }
    } else if state.volume != volume_before {
        shared.volume.set(state.volume);
        state.dirty = true;
    }

    // A controller arrived while listening: bind it, applying the port-match ruling, stop MIDI capture until the
    // next pick, and return to Choosing so the sticky session stays active for another control.
    // A card-level re-learn listen stays on the mapping card; a face listen belongs to the sticky face session.
    if let Some(control) = state.mapping_card.listen
        && let Some(learned) = learn::heard_capture(&performance)
    {
        learn::bind_capture_on(
            &performance,
            state.mapping_card.listen_layer,
            control,
            learned,
        );
        learn::cancel(&performance);
        state.mapping_card.listen = None;
        state.mapping_card.listen_layer = None;
        state.dirty = true;
        state.notify(format!("learned {}", control.label().to_ascii_lowercase()));
    }
    if let learn::Step::Listening(control) = state.learn
        && let Some(learned) = learn::heard_capture(&performance)
    {
        learn::bind_capture(&performance, control, learned);
        learn::cancel(&performance);
        state.learn = learn::Step::Choosing;
        state.dirty = true;
        state.notify(format!("learned {}", control.label().to_ascii_lowercase()));
    }

    // The face's editor is the machine's: the 303 has a step row, a drum machine its grid. Which is which is `ui::face`'s to
    // decide, so this line asks for the row rather than choosing one.

    if !state.mixer && !roll_open && !state.timeline {
        face::step_row(ui, state, shared, &l, s, p, kind);
    }

    // BANK, PATTERN and MODE are engraving for now; CLEAR empties the pattern on screen (the one action here with no
    // undo, so it takes two clicks — see `ui::clear`), SAVE writes the session, and the rest are their own modules.
    // Every key comes from `ui::switches`, so adding one does not mean renumbering anything.
    for switch in switches::shown(kind).into_iter().filter(|s| !s.is_live()) {
        paint_switch(
            ui.painter(),
            switches::cell(kind, l.switches, switch),
            s,
            switch.label(),
            p,
        );
    }
    let learning = learn::active(state.learn);
    {
        // COPY writes the same text `Ctrl+C` writes — the gesture and the key are one format, and `main` puts it on the OS
        // clipboard from the same function — so the two cannot drift.
        let copy_cell = switches::cell(kind, l.switches, switches::Switch::Copy);
        let slot = display::format_pattern(state.pattern_id);
        // Encoded once per pattern rather than once per frame: the key only asks whether the clipboard still holds what is on
        // screen, and the encoding is a `String` of sixteen steps.
        if !state.copy_text.as_ref().is_some_and(|(pattern, id, _)| {
            Arc::ptr_eq(pattern, &state.pattern) && *id == state.pattern_id
        }) {
            state.copy_text = Some((
                Arc::clone(&state.pattern),
                state.pattern_id,
                pattern_text(shared, &slot),
            ));
        }
        let current = state.copy_text.as_ref().map(|(_, _, text)| text.as_str());
        let holding = current.is_some() && state.copied.as_deref() == current;
        let pressed = switch_key(
            ui,
            state,
            Key {
                id: "copy-pattern",
                rect: copy_cell,
                label: "COPY",
                lit: false,
                control: tips::Control::Copy,
                target: None,
            },
            p,
        );
        if holding {
            // Indented while the clipboard holds the pattern on screen: a second border inside the key, the way a pressed
            // collar sits inside a real switch. It is the only feedback that says "this is already copied".
            ui.painter().rect_stroke(
                copy_cell.shrink(2.0 * s),
                2.0 * s,
                p.silkscreen_stroke(1.0 * s),
                egui::StrokeKind::Inside,
            );
        }
        if pressed && !learning {
            // This frame's own encoding, so a copy costs no second `String` of the same sixteen steps. The cache is already
            // correct, so a press leaves it alone.
            let text = state
                .copy_text
                .as_ref()
                .map(|(_, _, text)| text.clone())
                .unwrap_or_else(|| pattern_text(shared, &slot));
            ui.ctx().copy_text(text.clone());
            state.copied = Some(text);
            state.clipboard_has_pattern = true;
            state.notify(format!("copied {slot}"));
        }
    }
    {
        // PASTE asks egui for a paste, so the event path that `Ctrl+V` uses does the work — including refusing when a text
        // field has focus. It only answers while the OS clipboard holds a pattern this build can paste: lit and clickable
        // when it does, greyed out and unclickable when it does not.
        let paste_cell = switches::cell(kind, l.switches, switches::Switch::Paste);
        if !state.clipboard_has_pattern {
            transport::transport_button_disabled(
                ui,
                paste_cell,
                switches::Switch::Paste.label(),
                p,
            );
        } else if switch_key(
            ui,
            state,
            Key {
                id: "paste-pattern",
                rect: paste_cell,
                label: switches::Switch::Paste.label(),
                lit: true,
                control: tips::Control::Paste,
                target: None,
            },
            p,
        ) && !learning
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        }
    }
    {
        // SAVE writes the session; whether it worked is `main`'s to know, so it asks and leaves `dirty` alone.
        let save_cell = switches::cell(kind, l.switches, switches::Switch::Save);
        if switch_key(
            ui,
            state,
            Key {
                id: "save",
                rect: save_cell,
                label: "SAVE",
                lit: false,
                control: tips::Control::Save,
                target: None,
            },
            p,
        ) && !learning
        {
            actions::save(state);
        }
    }
    {
        let songs_cell = switches::cell(kind, l.switches, switches::Switch::Banks);
        // The card lists what is on disk, so opening it reads the songs directory once — in `open_banks`, because the
        // session name is the second way in and the two must not drift.
        if switch_key(
            ui,
            state,
            Key {
                id: "songs",
                rect: songs_cell,
                label: "BANKS",
                lit: state.songs.card.is_some(),
                control: tips::Control::Banks,
                target: None,
            },
            p,
        ) && !learning
        {
            actions::banks(state);
        }
    }
    {
        let step_cell = switches::cell(kind, l.switches, switches::Switch::Step);
        // STEP mode: a note typed on a keyboard writes the selected step, then walks to the next one.
        if let Some(outline) = learn::outline(
            state.learn,
            &state.performance,
            midi::performance::PerformanceTarget::StepMode,
        ) {
            panel::learn_highlight(ui.painter(), step_cell, s, p, outline);
        }
        if switch_key(
            ui,
            state,
            Key {
                id: "step-mode",
                rect: step_cell,
                label: "STEP",
                lit: state.step_mode,
                control: tips::Control::Step,
                target: Some(midi::performance::PerformanceTarget::StepMode),
            },
            p,
        ) {
            if learning {
                learn::pick(
                    state,
                    &performance,
                    midi::performance::PerformanceTarget::StepMode,
                );
            } else {
                actions::step(state);
            }
        }
    }
    if kind.has_roll() {
        let roll_cell = switches::cell(kind, l.switches, switches::Switch::Roll);
        // ROLL is a face like MIX: it swaps the five middle bands for the roll, and the same key brings the control face back.
        if let Some(outline) = learn::outline(
            state.learn,
            &state.performance,
            midi::performance::PerformanceTarget::RollFace,
        ) {
            panel::learn_highlight(ui.painter(), roll_cell, s, p, outline);
        }
        if switch_key(
            ui,
            state,
            Key {
                id: "roll",
                rect: roll_cell,
                label: "ROLL",
                lit: state.roll,
                control: tips::Control::Roll,
                target: Some(midi::performance::PerformanceTarget::RollFace),
            },
            p,
        ) {
            if learning {
                learn::pick(
                    state,
                    &performance,
                    midi::performance::PerformanceTarget::RollFace,
                );
            } else {
                actions::roll(state);
            }
        }
    }
    {
        let song_cell = switches::cell(kind, l.switches, switches::Switch::Song);
        if switch_key(
            ui,
            state,
            Key {
                id: "song",
                rect: song_cell,
                label: "SONG",
                lit: state.timeline,
                control: tips::Control::Timeline,
                target: None,
            },
            p,
        ) {
            actions::timeline(state);
        }
    }
    {
        let mix_cell = switches::cell(kind, l.switches, switches::Switch::Mix);
        // The mixer is a face, not a card: MIX swaps the three middle bands for the console and leaves everything above and
        // below it where it is. Lit while it is up, so the way back is the key that opened it.
        if let Some(outline) = learn::outline(
            state.learn,
            &state.performance,
            midi::performance::PerformanceTarget::MixFace,
        ) {
            panel::learn_highlight(ui.painter(), mix_cell, s, p, outline);
        }
        // below it where it is. Lit while it is up, so the way back is the key that opened it.
        if switch_key(
            ui,
            state,
            Key {
                id: "mix",
                rect: mix_cell,
                label: "MIX",
                lit: state.mixer,
                control: tips::Control::Mix,
                target: Some(midi::performance::PerformanceTarget::MixFace),
            },
            p,
        ) {
            if learning {
                learn::pick(
                    state,
                    &performance,
                    midi::performance::PerformanceTarget::MixFace,
                );
            } else {
                actions::mix(state);
            }
        }
    }
    // The transport row: the seven keys under the switches, drawn after everything above them, so a later widget wins a
    // hit-test tie and the panel behaves in the order it always has.
    row_transport::draw(state, shared, ui, &l, s, p);

    // The help dot and the settings gear, side by side at the end of the wordmark: two round buttons that need no
    // explanation of their own. Neither is clipped: the top strip's clip belongs to the name and the notice, not to them.
    let help_dot = panel::help_rect(l.top, s);
    let gear_dot = panel::gear_rect(l.top, s);
    let help_response = ui.interact(
        help_dot,
        ui.scope_id().with("help-toggle"),
        egui::Sense::click(),
    );
    let gear_response = ui.interact(
        gear_dot,
        ui.scope_id().with("settings-toggle"),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    painter.circle_stroke(help_dot.center(), 8.0 * s, p.silkscreen_stroke(s));
    painter.text(
        help_dot.center(),
        egui::Align2::CENTER_CENTER,
        "?",
        theme::legend(11.0 * s),
        p.silkscreen,
    );
    paint_gear(painter, gear_dot.center(), s, p);
    // The card must not re-close on the click that opened it, so dismissal reads the frame-start value.
    let help_was_visible = state.help_visible;
    if gear_response.clicked() {
        // One card at a time: the gear asks for settings, and every other card goes — the kit browser included, or Escape
        // would give up a card nobody can see.
        state.put_cards_away();
        state.settings_open = true;
    }
    if help_response.clicked() && !help_was_visible {
        state.put_cards_away();
        state.help_visible = true;
    }
    if help_was_visible {
        // The card is modal while it is up: a click anywhere closes it, and the shield keeps that click from also
        // pressing whatever sits underneath.
        let shield = modal::shield(ui, window, "help-shield");
        help::paint_help_for(ui.painter(), l.panel, s, &state.performance);
        if shield.clicked() {
            state.help_visible = false;
        }
    }

    draw_settings(ui, state, &l, s, window);

    if state.mapping_card.open {
        let shield = modal::shield(ui, window, "mapping-card-shield");
        let action = mapping_card::paint(ui, state, l.panel, s);
        if shield.clicked() {
            mapping_card::close(state);
        } else if let Some(action) = action {
            mapping_card::apply(state, action);
        }
    }
    // The songs card sits over everything, so its shield is registered before the card's own controls: a click on
    // a row or the text field is theirs, a click anywhere else dismisses.
    if state.songs.card.is_some() {
        let shield = modal::shield(ui, window, "songs-shield");
        let mut request = None;
        // The card names the session by what the session is on, not by what the library file happens to be: a first run
        // and a demo have a name and no file, and the header must not call them untitled while the field says otherwise.
        let session = state.songs.name.clone();
        // Which machine the panel is showing, so the card's armed rows warn about the right thing: a 303's demo row replaces
        // the session, a drum machine's replaces that device's grid.
        let kind = state.showing_kind();
        // The bank the selected device's bank came from, copied out before the card borrows the same `SongState` mutably.
        let bank_file = state.songs.bank_file.clone();
        let rack_file = state.songs.rack_file.clone();
        if let Some(card) = state.songs.card.as_mut() {
            request = banks::paint(
                ui,
                l.panel,
                s,
                card,
                banks::Session {
                    name: session.as_deref(),
                    dirty: state.dirty,
                    bank_file: bank_file.as_deref(),
                    rack_file: rack_file.as_deref(),
                },
                // The hover help's flag, read from the panel's own field beside `dirty`: a card that writes nothing but a hint
                // needs the switch, and `banks::paint` is not given the whole panel.
                state.tooltips,
                kind,
            );
        }
        if shield.clicked() {
            request = Some(banks::Request::Close);
        }
        match request {
            Some(banks::Request::Close) => state.songs.card = None,
            Some(other) => state.songs.request = Some(other),
            None => {}
        }
    }
    // The kit browser is the device card's sibling — the card's `KIT` key opens it — and it is painted before the device
    // card because only one card is ever up, and the card is what opens over everything else.
    if state.kits.open {
        let shield = modal::shield(ui, window, "kits-shield");
        let request = kits::paint(ui, state, shared, l.panel, s);
        if shield.clicked() {
            kits::close(state);
        } else {
            match request {
                Some(kits::Request::Close) => kits::close(state),
                Some(other) => state.kits_request = Some(other),
                None => {}
            }
        }
    }
    // Both device cards are painted last, the picker over the device card, so nothing draws over either. They are here
    // rather than inside the settings card's `draw_settings` because neither is a fold of anything: the card is about one
    // device, and the picker is the way to make another.
    device_card::paint(ui, state, l.panel, s);
    // The picker is the last thing painted of all: it is the card that adds a device, so it is the one that opens over
    // everything else and the one Escape closes first.
    device_card::paint_picker(ui, state, l.panel, s);
    // The effect picker is painted after the console's cards: it opens from the band at the foot of the console, and it stands over the
    // band rather than the whole face, so the heading it was opened from is behind it. The sidechain card is painted after it and is the
    // first thing Escape gives up (`dispatch::escape`).
    let target = state.effect_picker;
    if let Some(kind) = effect_picker::draw(ui, state, layout::mixer_areas(l.knobs.area).band, s)
        && let Some(slot) = target.and_then(|target| target.slot(state))
    {
        // A pick is a change of character, not a reset: the knobs stay where they are, and the mixer cuts the outgoing effect's
        // tail on its next `reconcile`. Nothing is saved from here — the file's own fields are written by `main`.
        slot.set_kind(kind);
        state.dirty = true;
    }
    // The sampler's patch card, over the **panel** rather than the mixer's band: sixteen rows are taller than that band, and
    // a card whose last row is below the window is a patch nobody can pick. It opens from a machine's heading and answers
    // with a patch's name, which `main` resolves — a patch is code, and compiling it needs the sample rate this panel never
    // sees.
    if let Some(answer) = sampler_panel::patch_card(ui, state, shared, l.panel, s) {
        match answer {
            sampler_panel::CardAnswer::Play(name) => {
                state.device_request = Some(crate::device::Request::SetPatch(name));
            }
            sampler_panel::CardAnswer::NewFromWav => {
                open_sampler_import(state);
            }
            sampler_panel::CardAnswer::Edit(name) => {
                state.device_request = Some(crate::device::Request::EditPatch(name));
            }
        }
    }
    // The FM card is the FM machine's.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Fm)
        && let Some(answer) = fm_panel::patch_card(ui, state, shared, l.panel, s)
    {
        match answer {
            fm_panel::CardAnswer::Play(voice) => {
                state.device_request = Some(crate::device::Request::SetFmPatch(voice));
            }
            fm_panel::CardAnswer::ImportSysex => {
                state.device_request = Some(crate::device::Request::ImportFmSysex);
            }
        }
    }
    // The Junior card is the Junior machine's, over the same shared card state and geometry.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Junior)
        && let Some(answer) = junior_panel::patch_card(ui, state, shared, l.panel, s)
    {
        match answer {
            junior_panel::CardAnswer::Play(voice) => {
                state.device_request = Some(crate::device::Request::SetJuniorPatch(voice));
            }
            junior_panel::CardAnswer::ImportSysex => {
                state.device_request = Some(crate::device::Request::ImportJunoSysex);
            }
        }
    }
    // The TEXZY card is the TEXZY machine's, over the same shared card state and geometry.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Texzy)
        && let Some(answer) = texzy_panel::patch_card(ui, state, shared, l.panel, s)
    {
        match answer {
            texzy_panel::CardAnswer::Play(voice) => {
                state.device_request = Some(crate::device::Request::SetTexzyPatch(voice));
            }
            texzy_panel::CardAnswer::ImportSysex => {
                state.device_request = Some(crate::device::Request::ImportTx81zSysex);
            }
        }
    }
    // The CEAZY card is the CEAZY machine's, over the same shared card state and geometry.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Ceazy)
        && let Some(answer) = ceazy_panel::patch_card(ui, state, shared, l.panel, s)
    {
        match answer {
            ceazy_panel::CardAnswer::Play(voice) => {
                state.device_request = Some(crate::device::Request::SetCeazyPatch(voice));
            }
            ceazy_panel::CardAnswer::ImportSysex => {
                state.device_request = Some(crate::device::Request::ImportCeazySysex);
            }
        }
    }
    // The CORGY card is the CORGY machine's, over the same shared card state and geometry.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Corgy)
        && let Some(answer) = corgy_panel::patch_card(ui, state, shared, l.panel, s)
    {
        match answer {
            corgy_panel::CardAnswer::Play(voice) => {
                state.device_request = Some(crate::device::Request::SetCorgyPatch(voice));
            }
            corgy_panel::CardAnswer::ImportSysex => {
                state.device_request = Some(crate::device::Request::ImportCorgySysex);
            }
        }
    }
    // The RE-PLAYER's sample card sits over the panel like the sampler's cards: its answers are the LOAD door and the
    // two in-place normalise actions, routed to `main` for the device the card is about.
    if matches!(state.showing_kind(), crate::device::DeviceKind::RePlayer)
        && let Some(answer) = replayer_panel::sample_card(ui, state, shared, l.panel, s)
    {
        let device = state.face_device_number();
        match answer {
            replayer_panel::SampleCardAnswer::Load => {
                open_replayer_sample(state, device);
            }
            replayer_panel::SampleCardAnswer::Normalise(normalise) => {
                state.device_request =
                    Some(crate::device::Request::NormaliseRePlayerSample { device, normalise });
            }
        }
    }
    // The CHOPPER's break card sits over the panel the same way: its answers are the LOAD door and the BANKS key that
    // opens the break-bank picker.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Chopper)
        && let Some(answer) = break_card::card(ui, state, shared, l.panel, s)
    {
        let device = state.face_device_number();
        match answer {
            break_card::BreakCardAnswer::Load => open_chopper_break(state, device),
            break_card::BreakCardAnswer::Banks => open_chopper_break_banks(state, shared),
        }
    }
    // The CHOPPER's break-bank picker is the chopper machine's, over the same shared card state as the synth pickers.
    if matches!(state.showing_kind(), crate::device::DeviceKind::Chopper)
        && let Some(answer) = break_picker::patch_card(ui, state, shared, l.panel, s)
    {
        let device = state.face_device_number();
        match answer {
            break_picker::CardAnswer::Play { bank, name } => {
                state.device_request = Some(crate::device::Request::SetChopperBreak { bank, name });
            }
            break_picker::CardAnswer::Import => open_chopper_break(state, device),
        }
    }
    if let Some(answer) = sampler_panel::edit_card(ui, state, shared, l.panel, s) {
        match answer {
            sampler_panel::EditAnswer::RenamePatch { old, typed } => {
                state.device_request = Some(crate::device::Request::RenamePatch { old, typed });
            }
            sampler_panel::EditAnswer::AddZone => {
                open_sampler_draft_zone(state);
            }
            sampler_panel::EditAnswer::RemoveZone(zone) => {
                state.device_request = Some(crate::device::Request::RemoveZone { zone });
            }
            sampler_panel::EditAnswer::DeletePatch(name) => {
                state.device_request = Some(crate::device::Request::DeletePatch(name));
            }
            sampler_panel::EditAnswer::SetZoneRange { zone, edge, key } => {
                state.device_request =
                    Some(crate::device::Request::SetZoneRange { zone, edge, key });
            }
            sampler_panel::EditAnswer::SetZoneRoot { zone, root_hz } => {
                state.device_request = Some(crate::device::Request::SetZoneRoot { zone, root_hz });
            }
            sampler_panel::EditAnswer::SetZoneLevel { zone, level } => {
                state.device_request = Some(crate::device::Request::SetZoneLevel { zone, level });
            }
            sampler_panel::EditAnswer::Trim { zone, region } => {
                state.device_request = Some(crate::device::Request::TrimZone { zone, region });
            }
            sampler_panel::EditAnswer::Normalise { zone, normalise } => {
                state.device_request =
                    Some(crate::device::Request::NormaliseZone { zone, normalise });
            }
            sampler_panel::EditAnswer::SavePatch => {
                state.device_request = Some(crate::device::Request::SavePatch);
            }
            sampler_panel::EditAnswer::CancelPatch => {
                state.device_request = Some(crate::device::Request::CancelPatch);
            }
        }
    }
    // The sidechain card stands over the same band and answers a row: like the picker, it is painted after everything else, and it is
    // the card Escape gives up before the picker under it.
    let sidechain_target = state.sidechain_picker;
    if let Some(source) = sidechain_card::draw(ui, state, layout::mixer_areas(l.knobs.area).band, s)
        && let Some(slot) = sidechain_target.and_then(|target| target.slot(state))
    {
        // A row is the answer: the source's device number, or `0` for `SELF` — one byte, which is also the `SC` key's light.
        slot.set_sidechain(source);
        state.dirty = true;
    }
    if state.bar_edit.is_some() {
        timeline::draw_bar_strip(ui, state, layout::roll_area(&l), s, p);
    }
    // The sample browser is the topmost modal: a sample door opens it over whatever card was up, and it paints last so
    // nothing of the face or a card behind it takes a click meant for its rows.
    if state.sample_browser.open {
        sample_browser::draw(ui, state, l.panel, s);
    }
    state.tick_preview(shared);
    // A roll session lives only while the roll face shows: closing it, opening MIX or a face swap spends its history, so
    // reopening starts clean. Saving while the roll is open does not pass through here.
    let lfo_row_shown = kind.has_lfos() && !state.mixer && !(kind.has_roll() && state.roll);
    if !lfo_row_shown {
        state.lfo_retrig_dragging = None;
    }
    if !(kind.has_roll() && state.roll && !state.mixer) {
        state.end_roll_session();
    }
}

/// One device a keyboard-lock chain delivers the computer keyboard's keys to: its shared state, kind and stable number.
struct KeyboardTarget {
    shared: Arc<SharedState>,
    kind: crate::device::DeviceKind,
    number: usize,
}

/// Where the computer keyboard's keys go this frame: the selected face, or a keyboard-lock chain away from it.
enum KeyboardRoute {
    /// No lock, a chain of just the selected device, or a lock the strip mirror cannot resolve: today's selected face
    /// path, step and roll editing included.
    Selected,
    /// Any other chain: audition only, on every locked pitched device, writing nothing into a face.
    Chain(Vec<KeyboardTarget>),
}

/// Whether a device kind answers the panel's note keys. Written out, so a new machine says here whether the computer
/// keyboard plays it; the drum machine's keys belong to its grid and shortcuts.
fn kind_answers_keys(kind: crate::device::DeviceKind) -> bool {
    match kind {
        crate::device::DeviceKind::Acid
        | crate::device::DeviceKind::Sampler
        | crate::device::DeviceKind::PolySampler
        | crate::device::DeviceKind::Fm
        | crate::device::DeviceKind::Junior
        | crate::device::DeviceKind::Texzy
        | crate::device::DeviceKind::Ceazy
        | crate::device::DeviceKind::Corgy
        | crate::device::DeviceKind::RePlayer
        | crate::device::DeviceKind::Chopper => true,
        crate::device::DeviceKind::Drums => false,
    }
}

/// The computer keyboard's route from the keyboard-lock chain: the selected device when there is no chain, the chain is
/// just the selected device, or no locked cell/state resolves; otherwise every locked device the strip mirror holds, in
/// chain order. A drum target stays in the route so `face::computer_keys` can see it, and is skipped for keys.
fn keyboard_route(state: &PanelState) -> KeyboardRoute {
    let selected = state.face_device_number();
    let locks = state.performance.keyboard_locks();
    if locks.is_empty() || (locks.len() == 1 && locks[0] == selected) {
        return KeyboardRoute::Selected;
    }
    let mut targets = Vec::new();
    for number in locks.iter() {
        let Some(index) = state
            .strip
            .cells
            .iter()
            .position(|cell| cell.number == *number)
        else {
            continue;
        };
        let Some(shared) = state.states.get(index) else {
            continue;
        };
        let cell = &state.strip.cells[index];
        targets.push(KeyboardTarget {
            shared: Arc::clone(shared),
            kind: cell.kind,
            number: cell.number,
        });
    }
    if targets.is_empty() {
        return KeyboardRoute::Selected;
    }
    KeyboardRoute::Chain(targets)
}

/// The chain targets that answer the computer keyboard: every pitched machine, skipping the drums.
fn pitched_targets(targets: &[KeyboardTarget]) -> impl Iterator<Item = &KeyboardTarget> {
    targets
        .iter()
        .filter(|target| kind_answers_keys(target.kind))
}

/// The device numbers a press on the current route is delivered to, in chain order: the selected device alone on the
/// selected route, or every locked pitched device of a chain (drum targets ignore keys).
fn route_audience(route: &KeyboardRoute, selected: usize) -> Vec<usize> {
    match route {
        KeyboardRoute::Selected => vec![selected],
        KeyboardRoute::Chain(targets) => pitched_targets(targets)
            .map(|target| target.number)
            .collect(),
    }
}

/// The shared state of the device with stable number `number` in the rack mirror; the selected device falls back to the
/// `shared` the panel was handed, which is what a single-device panel carries.
fn shared_for_number<'a>(
    state: &'a PanelState,
    shared: &'a SharedState,
    number: usize,
) -> Option<&'a SharedState> {
    if number == state.face_device_number() {
        return Some(shared);
    }
    let index = state
        .strip
        .cells
        .iter()
        .position(|cell| cell.number == number)?;
    state.states.get(index).map(Arc::as_ref)
}

/// Close a held note on the state that owns it and record its release there.
fn release_held_note(shared: &SharedState, midi: u8) {
    shared.notes.release(midi);
    shared.record_events.push(crate::notes::RecordEvent {
        note: midi,
        velocity: 0,
        on: false,
        tick: shared.record_tick(),
    });
}

/// Drop a key from the `placed` list of every device it was pressed on, without walking any border. The selected
/// device's list is in `state.placed`; another device's lives in its `edit_slots` entry after a selection change.
fn forget_placed_key(state: &mut PanelState, held: &HeldKey) {
    let selected = state.face_device_number();
    for &(device, _) in &held.devices {
        if device == selected {
            keys::release(&mut state.placed, held.key);
        } else if let Some(slot) = state.edit_slots.get_mut(&device) {
            keys::release(&mut slot.placed, held.key);
        }
    }
}

/// Let go of a held key on every device it was pressed on, without walking a border: a route or selection change, a
/// lost focus or a release the window never sent.
fn let_go_held_key(state: &mut PanelState, shared: &SharedState, held: HeldKey) {
    for &(device, note) in &held.devices {
        if let Some(note) = note
            && let Some(state_of) = shared_for_number(state, shared, device)
        {
            release_held_note(state_of, note);
        }
    }
    forget_placed_key(state, &held);
}

/// The border walk a released edit key earns on the face it wrote to: the roll writes its chord on the last release,
/// the 303/sampler step mode walks one step.
fn walk_after_release(state: &mut PanelState, kind: crate::device::DeviceKind, key: egui::Key) {
    if !keys::release(&mut state.placed, key) {
        return;
    }
    match kind {
        crate::device::DeviceKind::PolySampler
        | crate::device::DeviceKind::Fm
        | crate::device::DeviceKind::Junior
        | crate::device::DeviceKind::Texzy
        | crate::device::DeviceKind::Ceazy
        | crate::device::DeviceKind::Corgy
        | crate::device::DeviceKind::RePlayer
        | crate::device::DeviceKind::Chopper => {
            if state.roll && !state.mixer && !state.a_card_is_up() {
                roll::step_release(state, roll::StepSource::Key(key));
            }
        }
        crate::device::DeviceKind::Acid | crate::device::DeviceKind::Sampler => {
            if state.step_mode && !state.a_card_is_up() {
                let count = state.pattern.len();
                selection::walk(state, count);
            }
        }
        crate::device::DeviceKind::Drums => {}
    }
}

/// Let go of every held key whose devices are no longer the current route's audience, before the keyboard's route
/// moves on.
fn settle_held_keys(state: &mut PanelState, shared: &SharedState, audience: &[usize]) {
    let mut index = 0;
    while index < state.held_keys.len() {
        if state.held_keys[index]
            .devices
            .iter()
            .map(|(device, _)| *device)
            .eq(audience.iter().copied())
        {
            index += 1;
            continue;
        }
        let held = state.held_keys.remove(index);
        let_go_held_key(state, shared, held);
    }
}

/// Let go of every key still held, for a face that answers none of the keys itself: a route onto a drum machine must
/// still release every device a key went to.
fn release_computer_keys(shared: &SharedState, state: &mut PanelState) {
    while let Some(held) = state.held_keys.pop() {
        let_go_held_key(state, shared, held);
    }
}

/// The computer keyboard writes the same note set a MIDI keyboard writes, so both play through one machine.
///
/// A keyboard-lock chain away from the selected device is an audition route: every locked pitched device hears the
/// letter keys, its own Z/X and its own record events, while the selected face is left untouched — no step write, roll
/// entry or rest edit. A chain of just the selected device keeps the selected face path. Keys currently down are
/// released on every device they were pressed on before the route or selection moves, so a change never wedges a note
/// or hands a held key to the wrong device.
///
/// A held key holds a note there, and the note set is the one truth about what is sounding. What this panel may release,
/// though, is only what it pressed: a controller's notes live in the same set and outlive a frame of the panel, which is what
/// makes a held chord possible at all. So a key with no release behind it is let go from [`PanelState::held_keys`] —
/// the keys this panel pressed, and each device they went to — and never by emptying the set.
///
/// With shift held, or in step mode, a key is an *edit*: the note goes into the selected step instead of the voice.
///
/// The mono 303/sampler editor writes on the key press and walks on its **release**. The roll collects a held chord in
/// `roll_entry`, releases its notes on key-up and writes the whole chord once after the last release, walking once.
fn play_computer_keys(shared: &SharedState, ui: &egui::Ui, state: &mut PanelState) {
    // A focused text field owns every key on the keyboard: `wants_keyboard_input` is egui's own answer to "is something
    // being typed into", and it is asked here rather than at the call site so a later keyboard reader cannot forget it.
    // Without it, typing a capital into the device card's name field wrote a step and marked the session unsaved.
    if ui.ctx().text_edit_focused() {
        return;
    }
    use std::sync::atomic::Ordering;
    let route = keyboard_route(state);
    let selected_number = state.face_device_number();
    let selected_kind = state.showing_kind();
    let audience = route_audience(&route, selected_number);
    let octave = shared.octave.load(Ordering::Relaxed);
    let learning = learn::active(state.learn);
    let step_editing = match selected_kind {
        crate::device::DeviceKind::PolySampler
        | crate::device::DeviceKind::Fm
        | crate::device::DeviceKind::Junior
        | crate::device::DeviceKind::Texzy
        | crate::device::DeviceKind::Ceazy
        | crate::device::DeviceKind::Corgy
        | crate::device::DeviceKind::RePlayer
        | crate::device::DeviceKind::Chopper => state.roll && !state.mixer,
        crate::device::DeviceKind::Acid | crate::device::DeviceKind::Sampler => true,
        crate::device::DeviceKind::Drums => false,
    };
    let on_panel = matches!(&route, KeyboardRoute::Selected);
    // Let go of anything held for a route that is no longer the keyboard's route before this frame reads a new press.
    settle_held_keys(state, shared, &audience);
    ui.input(|input| {
        // A window that lost the focus will never deliver the releases for what was held, so forget them rather than
        // leave a key wedged down forever, and drop any pending roll chord without writing it.
        if !input.focused {
            while let Some(held) = state.held_keys.pop() {
                let_go_held_key(state, shared, held);
            }
            state.placed.clear();
            roll::cancel_step_entry(state);
        }
        for action in keys::key_actions(&input.events) {
            match action {
                keys::KeyAction::Press { key, shift } => {
                    // A card over the face is modal, the same rule the step editor's arrows and `Enter` keep: behind a card a
                    // note key is an audition, not a step write. On a keyboard-lock chain the keys only audition, on
                    // every locked pitched device, and the selected face's step editor is not touched at all.
                    let editing = on_panel
                        && (state.step_mode || shift)
                        && !state.a_card_is_up()
                        && step_editing
                        && !learning;
                    if let Some(pitch) = keys::pitch_for(key)
                        && !learning
                    {
                        if editing {
                            // A key already down is a repeat, whatever egui calls it: it writes nothing and walks nothing.
                            if keys::first_press(&mut state.placed, key) {
                                state.held_keys.push(HeldKey {
                                    key,
                                    devices: vec![(selected_number, None)],
                                });
                                // The octave is the keyboard's, and `transpose` canonicalises it into the panel's
                                // range by moving whole octaves — the pitch class always survives, which is what a
                                // round trip through a MIDI number used to lose at the ends of the octave range.
                                let (step_pitch, step_octave) = edit::from_keyboard(pitch, octave);
                                crate::trace::note("place key", || {
                                    format!(
                                        "{key:?} at octave {octave} -> {step_pitch:?} {step_octave} on step {} (t={:.3})",
                                        state.selected + 1,
                                        input.time
                                    )
                                });
                                match selected_kind {
                                    crate::device::DeviceKind::PolySampler
                                    | crate::device::DeviceKind::Fm
                                    | crate::device::DeviceKind::Junior
                                    | crate::device::DeviceKind::Texzy
                                    | crate::device::DeviceKind::Ceazy
                                    | crate::device::DeviceKind::Corgy
                                    | crate::device::DeviceKind::RePlayer
                                    | crate::device::DeviceKind::Chopper => {
                                        roll::step_press(
                                            state,
                                            roll::StepSource::Key(key),
                                            keys::key_midi(pitch, octave),
                                            None,
                                        );
                                    }
                                    crate::device::DeviceKind::Acid
                                    | crate::device::DeviceKind::Sampler
                                    | crate::device::DeviceKind::Drums => {
                                        selection::place_note(
                                            state,
                                            shared,
                                            step_pitch,
                                            step_octave,
                                            None,
                                        );
                                    }
                                }
                            }
                        } else if let KeyboardRoute::Chain(targets) = &route {
                            // A locked chain leaves the selected face's `placed` list alone; the held-key list is its
                            // own key-repeat guard.
                            if !state.held_keys.iter().any(|held| held.key == key) {
                                let mut devices = Vec::new();
                                for target in pitched_targets(targets) {
                                    let target_octave = target.shared.octave.load(Ordering::Relaxed);
                                    let midi = keys::key_midi(pitch, target_octave);
                                    target.shared.notes.press(midi);
                                    target.shared.record_events.push(crate::notes::RecordEvent {
                                        note: midi,
                                        velocity: acid_core::pattern::DEFAULT_VELOCITY,
                                        on: true,
                                        tick: target.shared.record_tick(),
                                    });
                                    target.shared.midi_accent.store(false, Ordering::Relaxed);
                                    devices.push((target.number, Some(midi)));
                                }
                                if !devices.is_empty() {
                                    state.held_keys.push(HeldKey { key, devices });
                                }
                            }
                        } else {
                            // An audition on the selected face keeps its `placed` entry (that list is the key-repeat
                            // guard too).
                            if keys::first_press(&mut state.placed, key) {
                                let midi = keys::key_midi(pitch, octave);
                                state.held_keys.push(HeldKey {
                                    key,
                                    devices: vec![(selected_number, Some(midi))],
                                });
                                shared.notes.press(midi);
                                shared.record_events.push(crate::notes::RecordEvent {
                                    note: midi,
                                    velocity: acid_core::pattern::DEFAULT_VELOCITY,
                                    on: true,
                                    tick: shared.record_tick(),
                                });
                                shared.midi_accent.store(false, Ordering::Relaxed);
                            }
                        }
                    }
                    // Backspace empties the selected step to a rest while editing: the keyboard's counterpart to
                    // clicking a step with the modifier that clears it. Plain Backspace is not ours.
                    if editing
                        && !learning
                        && key == eframe::egui::Key::Backspace
                        && keys::first_press(&mut state.placed, key)
                    {
                        state.held_keys.push(HeldKey {
                            key,
                            devices: vec![(selected_number, None)],
                        });
                        match selected_kind {
                            crate::device::DeviceKind::PolySampler
                            | crate::device::DeviceKind::Fm
                            | crate::device::DeviceKind::Junior
                            | crate::device::DeviceKind::Texzy
                            | crate::device::DeviceKind::Ceazy
                            | crate::device::DeviceKind::Corgy
                            | crate::device::DeviceKind::RePlayer
                            | crate::device::DeviceKind::Chopper => {
                                roll::apply_key(roll::KeyAction::Delete, state, shared);
                            }
                            crate::device::DeviceKind::Acid
                            | crate::device::DeviceKind::Sampler
                            | crate::device::DeviceKind::Drums => {
                                selection::rest_step(state, shared);
                            }
                        }
                    }
                    if let Some(delta) = keys::octave_key(key) {
                        match &route {
                            KeyboardRoute::Selected => {
                                let next = (octave + i32::from(delta)).clamp(-2, 2);
                                shared.octave.store(next, Ordering::Relaxed);
                            }
                            KeyboardRoute::Chain(targets) => {
                                for target in pitched_targets(targets) {
                                    let current = target.shared.octave.load(Ordering::Relaxed);
                                    let next = (current + i32::from(delta)).clamp(-2, 2);
                                    target.shared.octave.store(next, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                }
                keys::KeyAction::Release { key } => {
                    // Only a key this panel is holding is ours: a release with no press behind it (a lost frame, a
                    // stuck key) moves nothing and touches no device.
                    let Some(index) = state.held_keys.iter().position(|held| held.key == key) else {
                        continue;
                    };
                    let held = state.held_keys.remove(index);
                    if let Some(edit_device) = held.edit_device() {
                        if on_panel && edit_device == selected_number {
                            walk_after_release(state, selected_kind, key);
                        } else {
                            forget_placed_key(state, &held);
                        }
                    } else {
                        let_go_held_key(state, shared, held);
                    }
                }
            }
        }
        if !keys::KEY_MAP.iter().any(|(key, _)| input.key_down(*key)) {
            // A release this frame never saw — a window that lost the focus, a key held across a mode change — still
            // has to let go, and only for the keys **this panel** pressed and the input no longer reports down. Two things
            // this must not do: empty the whole note set, which ended a MIDI controller's held chord on the frame after it
            // began, and forget a key that is still down, whose release event is what walks the border in step mode.
            let mut index = 0;
            while index < state.held_keys.len() {
                let key = state.held_keys[index].key;
                if input.key_down(key) {
                    index += 1;
                    continue;
                }
                let held = state.held_keys.remove(index);
                if let Some(edit_device) = held.edit_device() {
                    if on_panel
                        && edit_device == selected_number
                        && selected_kind.has_roll()
                        && state.roll
                        && !state.mixer
                        && !state.a_card_is_up()
                    {
                        forget_placed_key(state, &held);
                        roll::step_release(state, roll::StepSource::Key(key));
                    } else {
                        forget_placed_key(state, &held);
                    }
                } else {
                    let_go_held_key(state, shared, held);
                }
            }
        }
    });
}

/// A static button face: raised, engraved, with a silkscreen caption when `label` is not empty.
fn paint_switch(
    painter: &egui::Painter,
    rect: egui::Rect,
    scale: f32,
    label: &str,
    p: &theme::Palette,
) {
    theme::raised_face_in(painter, rect, theme::LIST_CORNER, scale, p);
    if !label.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::legend(12.0 * scale),
            p.raised_ink,
        );
    }
}

// The control position of a wave is the switch's business, so it lives with the catalogue; the panel keeps these names
// because a detent marker and a learned controller both speak in positions.
pub use crate::knobs::{waveform_from_position, waveform_position};

/// What the song label says: the name the session is on, or that it has none. How much of it fits is not decided here —
/// `text::fit` measures the line against the rect it is painted in, so there is one truncation rule rather than two.
fn song_label(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("SONG {name}"),
        None => "SONG untitled".to_string(),
    }
}

/// A gear, drawn rather than typed: a ring, eight teeth and a hub. The face may not use font glyphs, so the shape is the
/// icon — and at 18 px it still reads as a gear because the teeth are strokes, not pixels.
fn paint_gear(painter: &egui::Painter, centre: egui::Pos2, scale: f32, p: &theme::Palette) {
    let stroke = p.silkscreen_stroke(scale);
    painter.circle_stroke(centre, 7.0 * scale, stroke);
    for tooth in 0..8 {
        let angle = std::f32::consts::FRAC_PI_4 * tooth as f32;
        let (sin, cos) = angle.sin_cos();
        painter.line_segment(
            [
                centre + egui::vec2(cos, sin) * 7.0 * scale,
                centre + egui::vec2(cos, sin) * 10.0 * scale,
            ],
            stroke,
        );
    }
    painter.circle_filled(centre, 2.0 * scale, p.silkscreen_dim);
}

/// The settings card, drawn after everything else so it covers the panel like help and songs do. One card at a time: help
/// and the songs card take precedence, and this closes itself rather than fight them for the shield.
fn draw_settings(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    l: &layout::PanelLayout,
    s: f32,
    window: egui::Rect,
) {
    if !state.settings_open || state.help_visible || state.songs.card.is_some() {
        return;
    }
    // The shield dims the window, so it is registered before the card's own controls: a later widget wins a hit-test tie,
    // and a click on a fold header or a device row is the card's, not a dismissal. Only a click outside them closes.
    let shield = modal::shield(ui, window, "settings-shield");
    let focus_device = state
        .strip
        .cells
        .iter()
        .find(|cell| cell.number == state.performance.focus_device())
        .map(|cell| cell.name.clone())
        .unwrap_or_else(|| format!("#{} ?", state.performance.focus_device()));
    let focus_line = performance::focus_line(&focus_device, &state.performance);
    let performance_state = Arc::clone(&state.performance);
    let mut request = settings::paint(
        ui,
        l.panel,
        s,
        &state.settings,
        state.tooltips,
        state.autosave,
        state.eco,
        &performance_state,
        state.learn,
        &focus_line,
    );
    if shield.clicked() {
        request = Some(settings::Click::Own(settings::Own::Close));
    }
    match request {
        // The folds and CLOSE are the card's own state, so they are applied here rather than going through `main`.
        Some(settings::Click::Own(settings::Own::ToggleMidi)) => {
            state.settings.midi_open = !state.settings.midi_open;
        }
        Some(settings::Click::Own(settings::Own::ToggleSound)) => {
            state.settings.sound_open = !state.settings.sound_open;
        }
        Some(settings::Click::Own(settings::Own::TogglePerformance)) => {
            state.settings.performance_open = !state.settings.performance_open;
        }
        Some(settings::Click::Own(settings::Own::OpenMappings)) => {
            mapping_card::open(state);
        }
        Some(settings::Click::Own(settings::Own::Close)) => state.settings_open = false,
        Some(settings::Click::Ask(request)) => {
            if matches!(
                request,
                settings::Request::ApplyTemplate(_) | settings::Request::ClearPerformance
            ) {
                state.learn = learn::Step::Idle;
                learn::cancel(&performance_state);
            }
            state.settings_request = Some(request);
        }
        Some(settings::Click::Learn(target)) => {
            if state.learn == learn::Step::Listening(target) {
                state.learn = learn::Step::Choosing;
                learn::cancel(&performance_state);
            } else {
                learn::pick(state, &performance_state, target);
            }
        }
        Some(settings::Click::ToggleNoteFocus) => {
            state
                .performance
                .set_note_focus(!state.performance.note_focus());
            state.dirty = true;
        }
        None => {}
    }
}

/// Open the bank browser, or close it: the one rule for the card, whose two doors are the `BANKS` key and the session name.
///
/// Opening reads the songs directory, so it is not something to do twice a frame; nothing else remembers what is on disk.
fn open_banks(state: &mut PanelState) {
    if state.songs.card.is_some() {
        state.songs.card = None;
        return;
    }
    // One card at a time, in the one place that says so: the browser goes too, or Escape would give up a card nobody can see.
    state.put_cards_away();
    state.songs.card = Some(banks::Banks {
        names: crate::persist::list_songs(&crate::persist::data_dir()),
        // Both libraries, read the frame the card opens: a bank saved before this session started is a row without a refresh.
        bank_names: crate::persist::list_banks(&crate::persist::data_dir()),
        // The rack files, read with them: a rack saved before this session started is a row without a refresh.
        rack_names: crate::persist::list_racks(&crate::persist::data_dir()),
        // The demos are built into the binary, so the card only needs their names to list them.
        demos: crate::demo::songs()
            .iter()
            .map(|demo| demo.name.to_string())
            .collect(),
        name: state.songs.name.clone().unwrap_or_default(),
        // The bank field opens on the file the selected device's bank is in, so `SAVE BANK` writes in place without retyping.
        bank_name: state.songs.bank_file.clone().unwrap_or_default(),
        // And the rack's field opens on the rack the session is on, for the same reason.
        rack_name: state.songs.rack_file.clone().unwrap_or_default(),
        open: state.songs.file.clone(),
        ..banks::Banks::default()
    });
}

/// The pattern on the panel, as the clipboard's text — the same text, `from` included, that `Ctrl+C` writes. A copy that did
/// not name its slot pastes as "a pattern", which is the notice a build that could not say would give.
fn pattern_text(shared: &SharedState, slot: &str) -> String {
    crate::clipboard::encode(&crate::clipboard::Clip::Pattern {
        pattern: *shared.pattern(),
        from: Some(slot.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_selector_face_owns_its_ids() {
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Fm),
            &[fm_panel::ALGO_SELECTOR_ID]
        );
        for kind in [
            crate::device::DeviceKind::Sampler,
            crate::device::DeviceKind::PolySampler,
        ] {
            assert_eq!(selector_ids(kind), &[sampler_panel::ZONE_SELECTOR_ID]);
        }
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Junior),
            &[junior_panel::WAVE_SELECTOR_ID]
        );
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Acid),
            &[row_knobs::WAVEFORM_SELECTOR_ID]
        );
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Texzy),
            &[texzy_panel::ALGO_SELECTOR_ID]
        );
        assert!(selector_ids(crate::device::DeviceKind::Drums).is_empty());
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Ceazy),
            &[
                ceazy_panel::VIB_WAVE_SELECTOR_ID,
                ceazy_panel::DCA_KEY_SELECTOR_ID,
                ceazy_panel::DCW_KEY_SELECTOR_ID,
                ceazy_panel::LINE_SELECTOR_ID
            ]
        );
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Chopper),
            &[chopper_panel::SPEED_SELECTOR_ID],
            "the chopper face owns the SPEED selector's id"
        );
        assert!(selector_ids(crate::device::DeviceKind::RePlayer).is_empty());
        assert_eq!(
            selector_ids(crate::device::DeviceKind::Corgy),
            &[corgy_panel::MODE_SELECTOR_ID]
        );
    }
}
