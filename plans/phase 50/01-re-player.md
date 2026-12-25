# The RE-PLAYER and Roll Notes Past the Bar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at
> the end of every task.

**Goal:** Add a monophonic single-sample `RE-PLAYER` device that plays long files whole with `START`, `REPITCH` and
`RESTART` controls, and let piano-roll notes run past the bar with a `NOTE LEN` editor and held-note self-suppression.

**Architecture:** `acid-core` gains a one-voice sample machine and a mono roll performer over the existing `Voice`,
tone stage, LFOs, `PolySurface`/MIDI-effect seam and `Sequencer`. The app adds the eighth `DeviceKind`, its state,
save half, renderer machine, sample store/import door and face; the roll's `Note.length` widens to `u16` and its
playback rule changes for every roll face. Existing `SAMPLER`/`POLYSAMPLER` stay untouched except for the shared
`Pattern.notes` length rule.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide, the existing
sample browser and WAV decoder.

**Spec:** `docs/superpowers/specs/2026-12-25-re-player-design.md`

## Global Constraints

- Device caption **`RE-PLAYER`**; `DeviceKind::RePlayer`; `ALL` has eight kinds in picker order, `RePlayer` last;
  default device name `RE-PLAYER n`. Capabilities: `has_kit=false`, `has_patch=false`, `has_roll=true`, `has_lfos=true`,
  `accepts_midi_fx=true`, and a new `has_sample=true` (true only for `RePlayer`) for sample reload. No factory sample:
  a new device is silent and the face reads `NO SAMPLE`.
- Pitch: no measured root. Home note is MIDI 48 (`C3`). Semitones relative to native speed =
  `tone_tuning_semitones + device_transpose + (repitch ? midi - 48 : 0)`. `REPITCH` and `RESTART` both default **true**.
- `START` is stored in **seconds**, clamped `0..=sample duration`; it sets the read offset for the next note and does
  not move a sounding voice. The played region is `start..sample.len()`, no loop.
- `RESTART` on: every new note starts at `START` and restarts the amp/filter envelopes. `RESTART` off: while the voice
  is held (gate open) and the sample is still advancing, a new note keeps its read position, retunes when `REPITCH` is
  on, and restarts the envelopes; if idle, already released (a release tail does not count), or the sample has ended,
  it starts at `START`.
- `Note.length` is `u16` cells, `1..=65535`; it may exceed the bar. `Step.length` stays `u8` and bar-bounded. On every
  roll face (PolySampler, FM, Juno, TX81Z, RE-PLAYER) and both direct and MIDI-effect paths: countdowns cross loop
  boundaries without clipping; decrement/release happens before triggers; an active note records its `Pattern.notes`
  table-slot index; a new start whose slot matches a still-held active note is skipped; a countdown reaching zero at the
  step releases and does not suppress. Different notes at the same column still start.
- `NOTE LEN` is a numeric field in the roll header shown only with a highlighted note; it accepts decimal cells
  `1..=65535`, commits on Enter or focus loss, rejects invalid text/zero with the notice
  `"that is not a note length in cells"`, and is one undo step. Right-edge drag still clamps inside the bar. A note
  passing the bar gets an egui-shape continuation marker at the bar edge (no font glyph).
- The sample path has no length cap for `RE-PLAYER`: decode whole WAV/compressed files (mono at engine rate), peak-
  normalise to `0.89`, encode mono i16 WAV under `<data>/sounds/<name>.wav` with `-2`, `-3` on takeover, and never
  store a path. Saved name is re-decoded on song load and rate change; missing file leaves a silent voice and shows
  `MISSING` plus one notice. Existing drum `MAX_SAMPLES` refusal and sampler ten-second shaping/thresholds do not move.
- `SAVE_VERSION` becomes **46**. `SavedDevice` appends `#[serde(default)] pub replayer: SavedRePlayer` after `tx81z`
  with fields `sample: Option<String>`, `start: f32` default `0`, `repitch: bool` default `true`,
  `restart: bool` default `true`, `lfos: [SavedLfo; LFOS]` default flat. A v45 file opens with those defaults.
- MIDI learnability (player ruling): `START`, `REPITCH` and `RESTART` are device-scoped `PerformanceTarget`s like the
  sampler's `ZONE`/`LFO` controls; shipped controller templates are **not** extended. Sample heading/card are not
  learnable.
- Audio path: no locks and no allocations in a block; a sample is swapped as one `Arc<[f32]>` via `ArcSwap`. No `_`
  arms or `==` on catalogue enums; no font glyphs; existing `egui::Id`s that route drags stay unchanged; update any
  guide claim made false.
- Gates at the end of every Rust task: `cd rust && cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide moves. Kill any `takka-acid`/`Xvfb` you launch:
  `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true` (must print nothing).

## Review Focus

- **Long-file boundaries:** an empty sample, a start at or past the end, a missing/undecodable file, a file whose
  header claims huge data, and a rate change must leave a silent finite voice (no panic/NaN/clipped garbage) and a
  face/notice that names the actual state (`NO SAMPLE` vs `MISSING`). Memory grows with the decoded file only.
- **`RESTART` off transition edges:** a new note while held and advancing vs. after note-off/sequence-length release
  vs. after the sample's natural end vs. after the sample was swapped; `REPITCH` on/off and live transpose; envelope
  restarts; keyboard and sequence ownership never release another owner's note.
- **Long-note suppression across loops:** decrement/release before trigger; one-bar-length notes still start every
  bar; a >bar note holds and suppresses its own next start; a different note at the same column still starts; the
  same rule holds on the MIDI-FX path and on every roll face; pattern edits live do not desynchronise table slots.
- **Save compatibility and sample-name safety:** v45 opens with defaults, v46 round-trips a >255-cell note and the
  replayer half, a hand-edited sample name cannot escape `<data>/sounds/`, a missing sample keeps its name and shows
  `MISSING`, and older builds refuse a v46 file through the version check.
- **Audio-path and face contract:** sample swaps do not allocate per block or stale the renderer; stop/pause/panic
  clean up the one voice; `START` dial, sample-card field and learned CC agree; `RESTART`/`REPITCH` keys default lit;
  `NOTE LEN` field and continuation marker follow the roll's undo and selection rules.

---

## Files and Interfaces

- Create `rust/crates/acid-core/src/replayer.rs` — `RePlayerMachine` and `RePlayer` (one voice, roll runner, effects).
- Modify `rust/crates/acid-core/src/lib.rs` — export `pub mod replayer`.
- Modify `rust/crates/acid-core/src/pattern.rs` — `Note.length: u16`, `Note::new`, `Note::end`, normalization.
- Modify `rust/crates/acid-core/src/sampler.rs` — `PatternNoteFx`/`PolyPatternFx`/`PolyPlayer` long-note countdowns
  and source-slot suppression; shared modulation helper for `RePlayer` (no duplicate `Dest` match).
- Modify `rust/crates/acid-core/src/voice.rs` — `note_continue` (envelopes gate without source retrigger) and
  `sample_finished`.
- Create `rust/crates/acid-app/src/replayer_control.rs` — `RePlayerControl` catalogue (`Start`, `Repitch`, `Restart`).
- Create `rust/crates/acid-app/src/ui/replayer_panel.rs` — `RE-PLAYER` face and sample card.
- Modify `rust/crates/acid-app/src/device.rs`, `state.rs`, `persist.rs`, `audio/renderer.rs`, `main.rs`,
  `ui/mod.rs`, `ui/face.rs`, `ui/roll.rs`, `ui/tips.rs`, `ui/help.rs`, `ui/mapping_card.rs`, `midi/performance.rs`,
  `ui/sample_browser.rs` (preview decode) and any other exhaustive `DeviceKind` match the compiler reports.
- Modify `rust/crates/acid-app/src/decoder.rs`, `wav.rs`, `persist.rs` — uncapped full decode and sounds store.
- Modify guide: `docs/guide/src/35-the-re-player.md` (new), `SUMMARY.md`, `18-a-rack-of-devices.md`,
  `27-the-poly-sampler.md`, `20-reference.md`, `img/README.md`, `check.sh`; new face screenshot.

Interfaces later tasks rely on:

```rust
// acid-core/src/pattern.rs
pub struct Note { pub start: u8, pub length: u16, /* pitch, octave_offset, velocity, accent */ }
impl Note {
    pub fn new(pitch: Pitch, octave_offset: i8, velocity: u8, accent: bool, start: u8, length: u16) -> Self;
    pub fn end(&self) -> u16;
}

// acid-core/src/voice.rs
impl Voice {
    pub fn note_continue(&mut self, hz: f32, accent: bool, velocity: u8);
    pub fn sample_finished(&self) -> bool;
}

// acid-core/src/replayer.rs
pub struct RePlayerMachine { /* one Voice, settings, sample, controls */ }
impl RePlayerMachine {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set_sample(&mut self, sample: Arc<[f32]>);
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], start_seconds: f32, repitch: bool, restart: bool);
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings);
    pub fn set_transpose(&mut self, semitones: i32);
    pub fn note_on(&mut self, midi: u8, velocity: f32);
    pub fn note_off(&mut self, midi: u8);
    pub fn note_off_all(&mut self);
    pub fn panic(&mut self);
    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId>;
    pub fn release_note(&mut self, id: NoteId);
    pub fn token_active(&self, id: NoteId) -> bool;
    pub fn render(&mut self, out: &mut [f32]);
    pub fn sounding(&self) -> usize;
    pub fn held(&self) -> impl Iterator<Item = u8> + '_;
    pub fn is_held(&self, midi: u8) -> bool;
}
impl PolySurface for RePlayerMachine { /* all methods */ }

pub struct RePlayer { /* Sequencer + MonoRollPlayer + FxBridge + PolyPatternFx */ }
impl RePlayer {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set_sample(&mut self, sample: Arc<[f32]>);
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], start_seconds: f32, repitch: bool, restart: bool);
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings);
    pub fn set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2]);
    pub fn note_on(&mut self, midi: u8, velocity: f32);
    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, accent: bool);
    pub fn note_off(&mut self, midi: u8);
    pub fn midi_note_off(&mut self, midi: u8);
    pub fn note_off_all(&mut self);
    pub fn sounding(&self) -> usize;
    pub fn held(&self) -> impl Iterator<Item = u8> + '_;
    pub fn is_held(&self, midi: u8) -> bool;
    pub fn render(&mut self, out: &mut [f32]);
    pub fn set_pattern(&mut self, pattern: Arc<Pattern>);
    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>);
    pub fn set_bpm(&mut self, bpm: f32);
    pub fn set_swing(&mut self, swing: f32);
    pub fn position(&self) -> usize;
    pub fn start(&mut self);
    pub fn start_at(&mut self, step: usize);
    pub fn start_later(&mut self, step: usize, silence: usize);
    pub fn stop(&mut self);
    pub fn panic(&mut self);
    pub fn pause(&mut self);
    pub fn resume(&mut self);
    pub fn set_reverse(&mut self, on: bool);
    pub fn is_reverse(&self) -> bool;
    pub fn bar_line(&self) -> Option<usize>;
    pub fn set_transpose(&mut self, semitones: i32);
}

// acid-app/src/decoder.rs / wav.rs / persist.rs
pub fn wav::decode_full(bytes: &[u8], target_rate: f32) -> Result<Arc<[f32]>, WavError>;
pub fn decoder::decode_any_full(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError>;
pub const persist::SOUNDS_DIR: &str = "sounds";
pub const persist::SOUND_PEAK: f32 = 0.89;
pub enum persist::SoundError { Read(std::io::Error), Decode(decoder::DecodeError), Name, Empty, Write(std::io::Error) }
pub fn persist::sounds_dir(data_dir: &Path) -> PathBuf;
pub fn persist::sound_path(data_dir: &Path, name: &str) -> Option<PathBuf>;
pub fn persist::import_sound(source: &Path, wanted: &str, rate: f32, data_dir: &Path) -> Result<(String, Arc<[f32]>), SoundError>;
pub fn persist::load_sound(name: &str, rate: f32, data_dir: &Path) -> Result<Arc<[f32]>, SoundError>;

// acid-app/src/state.rs
pub struct RePlayerSound { pub name: String, pub sample: Arc<[f32]>, pub duration_seconds: f32 }
impl SharedState {
    pub fn replayer_sound(&self) -> Option<Arc<RePlayerSound>>;
    pub fn set_replayer_sound(&self, name: String, sample: Arc<[f32]>, duration_seconds: f32);
    pub fn want_replayer_sound(&self) -> Option<String>;
    pub fn set_want_replayer_sound(&self, name: Option<String>);
    pub fn replayer_start(&self) -> f32;
    pub fn set_replayer_start(&self, seconds: f32);
    pub fn replayer_repitch(&self) -> bool;
    pub fn set_replayer_repitch(&self, on: bool);
    pub fn replayer_restart(&self) -> bool;
    pub fn set_replayer_restart(&self, on: bool);
}

// acid-app/src/persist.rs
pub struct SavedRePlayer { pub sample: Option<String>, pub start: f32, pub repitch: bool, pub restart: bool, pub lfos: [SavedLfo; LFOS] }
// SavedDevice gains `#[serde(default)] pub replayer: SavedRePlayer` after tx81z; SAVE_VERSION = 46.

// acid-app/src/replayer_control.rs
pub enum RePlayerControl { Start, Repitch, Restart }
impl RePlayerControl {
    pub const ALL: [RePlayerControl; 3];
    pub fn index(self) -> usize;
    pub fn from_index(index: usize) -> Self;
    pub fn label(self) -> &'static str; // "START", "REPITCH", "RESTART"
    pub fn is_dial(self) -> bool;       // Start only
    pub fn tip(self) -> tips::Control;
    pub fn learn_target(self, device: DeviceScope) -> PerformanceTarget;
}
```

---

### Task 1: Long roll notes and self-suppression in `acid-core`

**Files:**
- Modify: `rust/crates/acid-core/src/pattern.rs`
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/tests/pattern.rs`, `tests/poly_sampler.rs`, `tests/fm_machine.rs`,
  `src/juno/machine.rs`, `src/tx81z/machine.rs`

**Interfaces:**
- Consumes: existing `Pattern`, `Pattern.notes`, `PolyPlayer`, `PolyPatternFx`, `PolySurface`.
- Produces: `Note.length: u16`, `Note::new(..., length: u16)`, `Note::end() -> u16`; the shared long-note playback rule.

- [x] **Step 1: Write failing tests for `u16` note lengths and the suppression rule.**

  In `tests/pattern.rs`:
  - `a_note_length_beyond_the_bar_survives_serde_and_normalisation`: build a sixteenth pattern with
    `Note::new(Pitch::C, 3, 127, false, 2, 40)`; save/deserialize round trip and assert `length == 40`, `end() == 42`;
    also deserialize a JSON note with `"length": 300` and assert it keeps 300 (old 8-bit clamp is gone), while a note
    with `length: 0` or `start: 32` is still dropped.
  - `notes_from_steps_still_clip_a_step_length_to_the_bar`: a step at 14 of length 4 still becomes a 2-cell note
    (the step path is unchanged).

  In `tests/poly_sampler.rs`, using `at_150()`/`render_step` helpers:
  - `a_note_longer_than_the_bar_holds_across_the_loop_and_suppresses_its_own_restart`: sixteenth bar, one C3 note at
    cell 0 with `length = 32`, render two bars (32 steps) and count attacks/onsets; assert the note is sustained over
    bar 2 (no second attack at step 16), then render a third bar from step 0 and assert its start column retriggers
    after the 32-cell countdown ends.
  - `a_note_one_bar_long_starts_on_every_bar`: `length = 16` at cell 0; assert a new onset at step 0 and step 16.
  - `a_different_note_at_the_same_column_still_starts`: long C3 at slot 0 and a G3 at slot 1 at the same start cell;
    assert both starts fire on the first bar and on the next loop the still-held C3 does not suppress G3.
  - `the_midi_fx_path_holds_long_notes_and_suppresses_their_own_restart`: enable a MIDI effect slot on the sampler
    (use an existing pass-through/arp setup from the file or a simple effect that forwards notes), repeat the long-note
    test through `sampler.render` and assert the same attack counts.

  In `tests/fm_machine.rs`, and inline `#[cfg(test)]` in `src/juno/machine.rs` and `src/tx81z/machine.rs`, add one test
  each (`fm_holds_a_long_note_across_the_loop`, `juno_holds_a_long_note_across_the_loop`,
  `tx81z_holds_a_long_note_across_the_loop`) that sets a 32-cell note on a sixteenth bar and asserts no retrigger
  before the second bar completes.

- [x] **Step 2: Run the new tests and confirm they fail/do not compile.**

  `cd rust && cargo test -p acid-core --test pattern --test poly_sampler --test fm_machine` — expected FAIL
  (`length` is `u8`, tests assert long lengths/onset counts).

- [x] **Step 3: Widen `Note.length` and fix normalization.**

  In `pattern.rs`:
  - `pub length: u16`; `Note::new` takes `length: u16` and stores `length.max(1)`; `Note::end` returns
    `u16::from(self.start).saturating_add(self.length)`.
  - `normalised_note`: keep `start < PATTERN_SLOTS` and `length > 0`; drop the `min((PATTERN_SLOTS - start) as u8)`
    clamp; keep pitch canonical/velocity clamp.
  - `notes_from_steps`: step length remains the `u8` bar-clipped expression, converted with `u16::from`.
  - Update `Default`, tests/helpers that assume `u8`; use `u16` literals/inference at call sites.

- [x] **Step 4: Implement long-note countdowns and source-slot suppression in `sampler.rs`.**

  - `PatternNoteFx { token, remaining: u16, source: usize }`; `EMPTY_PATTERN_NOTE_FX` sets `source: 0`; step-based
    `MonoPatternFx` sets `source: 0`.
  - `PolyPatternFx::step`: remove the `cells_left` clip for roll notes (`length = note.length.max(1)` as `u16`), and
    enumerate `pattern.notes` slots (`(slot, note)` over `Pattern.notes`) so each start knows its table-slot identity.
    Decrement/release active notes first. Before starting a note, skip it if an active entry has the same `source`
    and is still in the active table. Add a `#[cfg(test)]` leaf/source check only if needed; keep `MAX_HELD_NOTES`
    behavior identical for different notes.
  - `PolyPlayer`: widen active entries' remaining to `u16` and carry `source: usize`. In `step`, count down/release
    first (same order as today), skip a note whose `source` matches an active entry whose token is still active
    (`machine.token_active(id)`), and otherwise trigger it; keep `prune` behavior. Remove the `cells_left` clip.
  - `MonoPatternFx` keeps step lengths clipped to the bar (converted to `u16`).
  - Keep `MAX_NOTES`/`MAX_HELD_NOTES` and `Pattern` copy semantics unchanged.

- [x] **Step 5: Update existing tests for the widened type and run the gates.**

  Fix any compile errors from `Note.length` being `u16` (roll tests, app call sites that pass it to `u8` helpers will
  be fixed in Task 2; if an app crate test fails to compile because it expects `u8`, update only the type/cast, not
  the behaviour). Run
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  Commit: `git add rust/crates/acid-core && git commit -m "core: long roll notes hold across the bar"`

---

### Task 2: Roll `NOTE LEN` field, continuation marker and undo

**Files:**
- Modify: `rust/crates/acid-app/src/ui/roll.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (panel state for the field's text/focus if needed)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (new `RollNoteLength` tip if the field has hover help)
- Test: `rust/crates/acid-app/src/ui/roll.rs` unit tests, `tests/poly_sampler_live.rs`, `tests/bar_edit_live.rs`

**Interfaces:**
- Consumes: Task 1's `Note.length: u16` and roll's existing `roll_selected`, `roll_undo`, `publish` helpers.
- Produces: `pub fn parse_note_length(text: &str) -> Option<u16>`,
  `pub fn note_continues_past_bar(note: &Note, columns: usize) -> bool`,
  `pub struct NoteLenRects { pub caption: Rect, pub field: Rect }`,
  `pub fn note_len_rects(area: Rect, s: f32) -> NoteLenRects`, and the live note-length edit path.

- [ ] **Step 1: Write failing tests for parsing, marker geometry and live editing.**

  In `roll.rs` unit tests:
  - `parse_note_length` accepts `"1"`, `"40"`, `"65535"`, trims whitespace; rejects `"0"`, `"-1"`, `"abc"`,
    `"65536"`, empty (returns `None`).
  - `note_continues_past_bar`: `start 14, length 2, columns 16` false; `start 14, length 4, columns 16` true;
    `start 8, length 8` false; `start 0, length 32` true.
  - `note_len_field_is_placed_in_the_header`: `note_len_rects(area, s)` lies inside `header_rect(area, s)`, does not
    overlap `length_rects(area, s)` at 0.65×, 1.0× and 1.6×.
  - `settled_resize_still_clamps_inside_the_bar`: existing test remains and a selected note's length can only be made
    long through `set_note_length`.

  In `tests/poly_sampler_live.rs` (use the green `PolySampler` face and common harness):
  - `note_len_field_edits_the_highlighted_notes_length_past_the_bar`: open the roll, add/select a note at cell 2,
    focus the `NOTE LEN` field, type `"40"`, press Enter; assert `pattern.notes().next().length == 40`, session dirty,
    and the field is absent when no note is selected.
  - `note_len_field_rejects_bad_text_with_a_notice`: type `"0"` and `"wat"`, commit each; assert the note's length is
    unchanged and `panel.notice` says `"that is not a note length in cells"`.
  - `note_len_edit_is_one_undo_step`: after the edit, `Ctrl+Z` restores the original length and selection.
  - `a_note_past_the_bar_gets_a_continuation_marker`: with a note length 40 in a sixteenth bar, the painted shapes
    include a marker at the bar's right edge on the note's pitch row and the note block ends at the bar edge.
  - Repeat one selected-note `NOTE LEN` edit on an `FM` or `Juno` face in `tests/fm_live.rs` or
    `tests/bar_edit_live.rs` to prove the shared roll works on another note face.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test poly_sampler_live --lib ui::roll` — expected FAIL (no `NOTE LEN` field,
  parse/helper missing, `u8` mismatch).

- [ ] **Step 3: Implement the header field, parser, commit path and marker.**

  - Add `parse_note_length(text: &str) -> Option<u16>` (trim, parse `u16`, reject 0) and exported
    `note_continues_past_bar(note, columns)` (compare `usize::from(note.start) + usize::from(note.length) > columns`).
  - Add `NoteLenRects`/`note_len_rects` in the roll header's left space, clear of the existing right-side `LEN`
    selector at every scale. Draw `NOTE LEN` caption + editable numeric field only when `state.roll_selected` names a
    live note; use the existing text-edit pattern (text restored from the note when selection changes and not focused;
    commit on Enter or `lost_focus`; invalid/zero sets `state.notice = Some("that is not a note length in cells")` and
    leaves the pattern unchanged). Store transient text/editing state on `PanelState` if the existing field pattern
    needs it, and clear it when the roll closes or selection changes.
  - Add `pub fn set_note_length(panel: &mut PanelState, shared: &SharedState, slot: usize, length: u16) -> bool`:
    read current pattern, if note exists and length differs, snapshot to `roll_undo` (via the existing drag/undo path
    so Ctrl+Z treats it as one step), set the note's length, publish `Arc<Pattern>` once, set `panel.dirty` and
    disarm clear. Use the same publish path as `settled_resize`.
  - Paint the note block clipped to the bar and draw a small egui shape continuation marker (e.g. a filled triangle
    or bar cap) at the bar's right edge on that note's pitch row when `note_continues_past_bar` is true; no font glyph.
  - Update `settled_resize`/`settled_move` types for `u16` note length while keeping the bar clamp (`1..=columns-start`
    for drag, start/length stay inside bar for move).

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "roll: set a note's length past the bar"`

---

### Task 3: Uncapped full decode and the sounds store

**Files:**
- Modify: `rust/crates/acid-app/src/wav.rs`
- Modify: `rust/crates/acid-app/src/decoder.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Modify: `rust/crates/acid-app/src/ui/sample_browser.rs` (preview uses full decode)
- Test: `rust/crates/acid-app/tests/decoder.rs`, `tests/persist.rs`, `tests/sample_browser_live.rs`

**Interfaces:**
- Consumes: existing `wav::encode`, `wav::decode_upto`, `decoder::decode_any`, `persist::{data_dir,document_name,free_name,write_atomic}`.
- Produces: the `decode_full` / `decode_any_full` / `SoundError` / `import_sound` / `load_sound` interfaces above.

- [ ] **Step 1: Write failing tests.**

  In `tests/decoder.rs`:
  - `full_decode_keeps_a_wav_past_the_old_cap`: build a 30 s 48 kHz mono WAV (existing helper around the current
    long-file test) and assert `decoder::decode_any_full(&bytes, RATE)` returns `30 * 48_000` samples while
    `decoder::decode_any` still cuts at `wav::MAX_SAMPLES`.
  - `full_decode_agrees_with_decode_any_below_the_cap`: a short WAV through both entries is bit-identical.

  In `tests/persist.rs`:
  - `import_sound_decodes_normalises_and_stores_the_whole_file`: write a temporary 12 s sine WAV (longer than the
    10 s sampler cap) in a temp source dir, call `persist::import_sound(&source, "long-sine", 48_000.0, &data)`;
    assert the returned name is `"long-sine"`, the sample length is 12 s, the peak is within 1e-3 of `SOUND_PEAK`,
    `<data>/sounds/long-sine.wav` exists and the stored WAV decodes to the same length/sample; a second import of the
    same stem returns `"long-sine-2"` and leaves the first file intact.
  - `load_sound_reads_the_store_and_refuses_bad_names`: loads the stored name at 48 kHz; `load_sound` of `"../x"` or
    `"missing"` is a `SoundError`; `sound_path` returns `None` for path-like names.
  - `import_sound_rejects_empty_or_undecodable_audio`: empty WAV data or garbage bytes gives `SoundError::Empty` /
    `SoundError::Decode` and writes no file.

  In `tests/sample_browser_live.rs`: extend/add a test that previewing a stored/selected long WAV publishes more than
  `wav::MAX_SAMPLES` samples (or assert `sample_browser::service` uses the full decoder via a long file fixture).

- [ ] **Step 2: Run the tests to confirm failure.**

  `cd rust && cargo test -p acid-app --test decoder --test persist --test sample_browser_live` — expected FAIL
  (`decode_any_full`/`import_sound` missing).

- [ ] **Step 3: Add the uncapped decode arms.**

  - `wav.rs`: factor `decode_with`'s limit into an internal enum (`RefusePastMax`, `Cut(usize)`, `Unlimited`), keeping
    `decode` and `decode_upto` exact existing results. Add
    `pub fn decode_full(bytes: &[u8], target_rate: f32) -> Result<Arc<[f32]>, WavError>` using `Unlimited` (still
    checks format/rate and bounds by actual `data.len()` frames).
  - `decoder.rs`: parameterize `symphonia_any` with a `budget: Option<usize>`; add
    `pub fn decode_any_full(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError>` where the WAV arm calls
    `wav::decode_full` and the compressed arm uses no budget (decodes to end). `decode_any` is unchanged.
  - `sample_browser::service` preview decode uses `decoder::decode_any_full` so a long file can be auditioned past
    the old cap.

- [ ] **Step 4: Add the sounds store in `persist.rs`.**

  Mirror the vocoder store's shape: `SOUNDS_DIR`, `SOUND_PEAK = 0.89`, `sounds_dir(data_dir)`,
  `sound_path(data_dir, name)` using `document_name(name)` and `<name>.wav`; `SoundError` with `Display`/`Error`;
  `import_sound` reads the source, calls `decoder::decode_any_full`, rejects empty, computes peak and scales to
  `SOUND_PEAK` (rejecting a zero/NaN peak as `Empty`), `wav::encode` at `rate`, `create_dir_all`, picks a free name
  with `free_name` (`-2` suffix convention), `write_atomic`s it, and returns `(name, Arc<[f32]>)` of the normalised
  samples. `load_sound` reads `sound_path` and decodes with `decoder::decode_any_full` at `rate`, mapping errors to
  `SoundError`. No path is stored; sample names are file stems validated by `document_name`.

- [ ] **Step 5: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "sample: uncapped import and the sounds store"`

---

### Task 4: `RePlayerMachine` — one voice, pitch, start, restart and envelopes

**Files:**
- Create: `rust/crates/acid-core/src/replayer.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`
- Modify: `rust/crates/acid-core/src/voice.rs`
- Modify: `rust/crates/acid-core/src/sampler.rs` (share the LFO modulation helper, no second `Dest` match)
- Test: `rust/crates/acid-core/tests/replayer.rs` (new)

**Interfaces:**
- Consumes: `Voice::{sample,set_sample,note_at,note_off,panic,is_active,set_tuning_semitones,set_cutoff_knob,set_resonance_knob,set_env_mod_knob,set_filter_decay_knob,set_amp_env,set_accent_knob,set_pitch_mod,set_cutoff_mod_octaves,set_resonance_mod,set_env_mod_mod,set_decay_mod,tick}`, `Tone`, `AmpEnvSettings`, `lfo::{Lfo,Setting,LFOS,Dest}`, `midi_to_hz`.
- Produces: `Voice::note_continue`, `Voice::sample_finished`, `RePlayerMachine` and its `PolySurface` impl above;
  `pub(crate) fn modulation(...)` shared from `sampler.rs` (or equivalent helper used by both).

- [ ] **Step 1: Add failing unit/integration tests in `tests/replayer.rs`.**

  Use a 48 kHz helper building a sine `Arc<[f32]>` (e.g. 440 Hz for 2 s) and an open, still `Tone` (cutoff max,
  resonance/env_mod 0, decay max, accent 0, tuning 0.5) + flat LFOs + `AmpEnvSettings::sampler_launch()`:
  - `a_sample_plays_through_one_voice_and_start_offsets_it`: render a note with `start_seconds = 0.0` and with
    `start_seconds = 0.5`; assert the 0.5 s start produces the same waveform as the original after 0.5 s (or measure
    the first non-zero phase/offset difference), `sounding() <= 1`, and a second `note_on` never exceeds 1 voice.
  - `repitch_on_maps_middle_c_native_and_octaves_above_native`: with `repitch=true` and a 440 Hz sample, a C3 (MIDI 48)
    note renders `dominant_hz ≈ 440 Hz`, C4 (60) ≈ 880 Hz, C2 (36) ≈ 220 Hz; `transpose = +12` doubles in both modes.
  - `repitch_off_plays_every_key_at_native_speed`: with `repitch=false`, C2/C3/C4 all render `dominant_hz ≈ 440 Hz`;
    `set_transpose(12)` makes them ≈ 880 Hz; `TUNING` shifts through the tone stage.
  - `start_clamps_and_past_end_plays_nothing`: start past `sample.len()` (or no sample) renders silence/finite zeros;
    start change while a note sounds does not move its read position; the next note starts at the new offset.
  - `restart_on_restarts_at_start_on_every_new_note`: play note, advance, send a new note; assert the rendered
    waveform matches a fresh start at `START` (not the continuation).
  - `restart_off_continues_a_held_advancing_sample_and_restarts_the_envelope`: play C3, advance, send C4 while held;
    assert the read position continues (no jump to `START`), pitch becomes C4's when `repitch` is on, and the amp
    envelope restarts (level rises again from the pre-attack value).
  - `restart_off_starts_at_start_after_release_or_sample_end`: note_off and let the release decay, then note_on while
    the release tail is still active; assert it starts at `START` (same waveform as a fresh start). Also let the
    sample reach its end and trigger again; assert fresh start.
  - `mono_newest_note_wins_and_release_only_closes_its_owner`: key note_on/off vs `strike`/`release_note` tokens;
    releasing an old key after a sequence note took the voice does not release the sequence note; `panic()` silences
    and `note_off_all()` releases.
  - `lfo_and_amp_envelope_reuse_the_sampler_routes`: route LFO 1 to `Amp`/`Pitch`, assert it modulates the output; set
    an amp envelope with a long attack and assert the attack rises rather than starting at full.

- [ ] **Step 2: Run the new tests to confirm failure.**

  `cd rust && cargo test -p acid-core --test replayer` — expected FAIL (module/types absent).

- [ ] **Step 3: Add the two `Voice` seams.**

  In `voice.rs`:
  - `pub fn note_continue(&mut self, hz: f32, accent: bool, velocity: u8)`: same as `note_at` except it does **not**
    call `self.source.retrigger()`; it sets velocity/base/accent, applies pitch, and calls
    `amp_env.gate_on()`/`filter_env.gate_on()`. Keep `note_at` behaviour unchanged.
  - `pub fn sample_finished(&self) -> bool`: for `Source::Sample { position, region, .. }`, `*position >= region.end`;
    for `Source::Oscillator`, `false`.
  - Add unit tests for both (note_continue preserves position while gates reopen; sample_finished true at/past end).

- [ ] **Step 4: Implement `replayer.rs` and export it.**

  Add `pub mod replayer;` in `lib.rs`. Implement `RePlayerMachine`:
  - Fields: `sample: Arc<[f32]>`, `sample_rate`, `voice: Voice`, `playing_sample: Arc<[f32]>` (the Arc the sounding
    voice started with), `root_hz: f32` (native home = `midi_to_hz(48.0)`), `playing_midi`/`owner`/age token, `gate_open`,
    `start_seconds`, `repitch`, `restart`, `tone`, `transpose: i32`, `lfos: [Lfo; LFOS]`, `amp_env`, `amp_env_explicit`,
    LFO/render state as needed. Use one `Owner` key/sequence token model like `SamplerMachine` (can reuse `Owner`/`NoteId`
    definitions from `sampler.rs` or make them `pub(crate)`). `new(sample_rate)` starts with an empty sample.
  - `set_sample` swaps the stored Arc (a sounding voice keeps its own Arc); new notes use the new one. Clamp
    `start_seconds` internally to `0..=sample len/rate`; if the sample Arc changed since the sounding note began,
    treat a new note as a fresh start rather than continuing the old file.
  - `set_params(tone, lfos, start_seconds, repitch, restart)`: clamp/normalize lfos/ranges; re-state tone settings on the
    voice (tuning = `param::tuning_semitones(tone.tuning) + transpose`; cutoff/reso/env_mod/decay/accent/amp_env), LFO
    settings (`Setting::apply_to` or equivalent), and controls; never retrigger the voice. Changing `REPITCH`/`START`
    applies from the next note; standard per-device `transpose` keeps live sounding retune behaviour via `set_transpose`.
  - `set_amp_env`: clamp and apply to voice; record explicit as sampler does. `set_transpose`: clamp `-12..=12`, update
    voice tuning via tone + transpose.
  - Note start `start_note(midi, velocity, accent, owner)`: get sample; if empty or start >= sample len, do nothing
    (still record owner? no voice; sequence `strike` returns `None`). Determine `hz`: `midi_to_hz(f32::from(midi))` when
    repitch else `midi_to_hz(48.0)`. Compute region `Region { start: start_samples, end: sample.len() as f32, sustain: None }.clamped(sample.len())`.
    If `restart == false` and `gate_open` and voice active and `!voice.sample_finished()` and
    `Arc::ptr_eq(&playing_sample, &sample)`: call `voice.note_continue(hz, accent, velocity)` (keeps read position,
    retunes, gates envelopes). Otherwise call `voice.set_sample(Arc::clone(&sample), root_hz, region)` then
    `voice.note_at(hz, accent, velocity)`. Set `playing_sample`, `gate_open=true`, owner/note/age.
  - `note_off(midi)`/`release_note(id)`: only release the voice if the matched owner still holds it; call
    `voice.note_off()`, `gate_open=false`, clear owner/note. `note_off_all`/`panic` clear ownership and call voice
    methods. Track one `NoteId` sequence counter for `strike`/token APIs.
  - `step_lfos`/`arm_lfos`: same countdown scheduling as `SamplerMachine` (same `RETRIGGER_OFF`/`COUNTDOWN_ARMED`
    semantics); `render` ticks LFOs and calls the shared modulation helper from `sampler.rs`, sets the five voice
    modulation fields and pitch mod, sums only the one active voice, multiplies by `1.0 + modulation.amp` (same as
    sampler), allocating nothing.
  - Implement `PolySurface for RePlayerMachine` delegating to the methods above (`strike` maps to
    `start_note(... Owner::Seq(id))`, `token_active`, etc.). Factor the `Dest` match once in `sampler.rs`/lfo module so
    both machines use the same `modulation` helper (no `_` arms).

- [ ] **Step 5: Run the task tests and core gates, then commit.**

  `cd rust && cargo test -p acid-core --test replayer && cargo test --workspace` plus clippy/fmt as the gate
  (app call sites unaffected yet).
  `git add rust/crates/acid-core && git commit -m "core: the one-voice re-player machine"`

---

### Task 5: `RePlayer` clock, roll performer, MIDI effects and transport

**Files:**
- Modify: `rust/crates/acid-core/src/replayer.rs`
- Test: `rust/crates/acid-core/tests/replayer.rs`

**Interfaces:**
- Consumes: Task 4 `RePlayerMachine`/`PolySurface`; existing `Sequencer`, `FxBridge`, `PolyPatternFx`,
  `PolyFxPerformer`, `take_pattern_token`, `PATTERN_TOKEN_BASE`.
- Produces: the public `RePlayer` wrapper API above.

- [ ] **Step 1: Write failing tests for the clocked wrapper and both paths.**

  In `tests/replayer.rs`:
  - `a_roll_note_longer_than_the_bar_holds_and_suppresses_its_own_next_start`: build a sixteenth pattern with a
    32-cell note at cell 0; drive `RePlayer` at 150 BPM via `set_pattern`/`start()`/`render` blocks for three bars;
    assert the sample is not retriggered at bar 2 and retriggers after the 32-cell countdown; a 16-cell note restarts
    every bar; a different note at the same column still starts.
  - `a_second_note_takes_the_single_voice_and_uses_restart`: with `RESTART` on and off, strike two notes in sequence
    through the roll; assert one voice, restart-vs-continue behavior and the last note winning at a shared column.
  - `the_midi_fx_path_runs_the_roll_through_the_effect_slots`: set a non-None `midi_fx::Setting` (use an existing
    pass-through/arp setup), render the pattern, assert notes reach the machine and long-note suppression still holds.
  - `transport_controls_match_the_sampler_wrapper`: `start_at`, `start_later`, `pause`/`resume`, `stop`/`panic`,
    `set_reverse`/`is_reverse`, `bar_line`, `set_bpm`/`set_swing`, `position`; a stopped/paused wrapper leaves no
    hanging voice; `set_pattern_at_bar` swaps at the bar line (use existing sampler tests' expectations).
  - `no_allocation_in_render`: use the existing no-alloc pattern/assertions style (e.g. a counting allocator in a
    small test if available in acid-core tests) or verify a `render` call with a preallocated buffer is bit-stable and
    does not grow; keep this test lightweight.

- [ ] **Step 2: Run the new tests to confirm failure.**

  `cd rust && cargo test -p acid-core --test replayer` — expected FAIL (`RePlayer` wrapper absent).

- [ ] **Step 3: Implement `MonoRollPlayer` and `RePlayer`.**

  - `MonoRollPlayer<M: PolySurface = RePlayerMachine>` with `machine`, `active: Option<ActiveNote>` where
    `ActiveNote { id: NoteId, remaining: u16, source: usize }`. In `Performer::step`: call `machine.step_lfos()`;
    decrement/release active first (`remaining == 0` or `!machine.token_active(id)` -> `release_note`, clear); then walk
    `Pattern.notes` table slots at `note.start == at` and audible; skip if `active.source == slot` (only while still
    active); for each remaining note compute `length = note.length.max(1) as u16` (no bar clip), call
    `machine.strike(midi, velocity, accent)`; if `Some(id)`, overwrite the active entry (mono: newest wins; the
    machine's own `start_note` handles release/continue); if `None` leave active as is. Implement `release`, `render`,
    `arm` (`release_active`, `machine.arm_lfos()`), and `step_lfos` scheduling exactly like `PolyPlayer`.
  - `RePlayer` wrapper mirrors `PolySampler`'s structure: `sample_rate`, `sequencer`, `player: MonoRollPlayer`,
    `bridge: FxBridge`, `pattern: PolyPatternFx`, `next_pattern_token: Token`, `paused: bool`. Methods delegate to
    `player.machine`/`sequencer`/`bridge`; `set_midi_fx` uses `FxBridge::set_midi_fx` and on transition flush/release
    like `PolySampler::set_midi_fx`; `render` uses `PolyFxPerformer` when bridge active else sequencer render with
    `player`; `note_on`/`midi_note_on` route through `bridge.source_on` when active, else machine methods; `note_off`,
    `midi_note_off`, `note_off_all` route likewise; `start/start_at/start_later` clear `paused`; `stop`/`pause`/`panic`
    match sampler semantics (flush pattern, release/panic machine, sequencer stop/settle); `set_bpm` updates bridge
    tempo; `set_reverse/is_reverse/bar_line/position` delegate; `set_transpose` delegates to machine.

- [ ] **Step 4: Run core tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green (app still unchanged unless `Note.length` casts from Task 1 need adjustments).
  `git add rust/crates/acid-core && git commit -m "core: the re-player clock and effect path"`

---

### Task 6: App kind, state, save v46, renderer and sample loading

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs` — `DeviceKind::RePlayer`, `ALL`, `name`, capabilities incl. `has_sample`.
- Modify: `rust/crates/acid-app/src/state.rs` — `RePlayerSound`, replayer atomics/ArcSwap/methods, amp-env default.
- Modify: `rust/crates/acid-app/src/persist.rs` — `SavedRePlayer`, `SavedDevice.replayer`, `SAVE_VERSION = 46`,
  apply/save, sample load helpers.
- Modify: `rust/crates/acid-app/src/audio/renderer.rs` — `Machine::RePlayer`, sync params/sample, all machine arms.
- Modify: `rust/crates/acid-app/src/main.rs` — load wanted/resampled RePlayer samples on first frame/rate change.
- Create minimal `rust/crates/acid-app/src/ui/replayer_panel.rs` — face shell (six tone dials, `ADSR`/LFO boxes; full
  controls come in Task 8).
- Modify: `rust/crates/acid-app/src/ui/mod.rs`, `ui/face.rs`, `main.rs` and every exhaustive `DeviceKind` match
  (`midi/performance.rs`, `ui/*`, `persist.rs`, `tests/*` compile updates).
- Test: `rust/crates/acid-app/tests/persist.rs`, `tests/renderer.rs`, `tests/devices_live.rs`, `tests/mixer.rs`
  (additions), `tests/rack.rs` (as needed).

**Interfaces:**
- Consumes: Tasks 3–5's `persist::{sounds_dir,sound_path,load_sound}`, `RePlayer` wrapper, `decode_any_full`.
- Produces: `DeviceKind::RePlayer`, `has_sample`, all `SharedState` replayer methods and `SavedRePlayer` above;
  `pub fn persist::fill_replayer_samples(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String>` and
  `pub fn persist::republish_replayer_samples(rack: &Rack, rate: f32, data_dir: &Path) -> Vec<String>`;
  a working `Machine::RePlayer` render path and minimal RePlayer face.

- [ ] **Step 1: Write failing tests for the kind, state, save and renderer path.**

  In `tests/persist.rs`:
  - `a_version_45_document_opens_with_the_default_replayer_half`: load an existing v45 fixture (or a saved v45 doc
    with version forced to 45); assert `saved.replayer == SavedRePlayer::default()`, `sample: None`, `start: 0`,
    `repitch: true`, `restart: true`, flat LFOs.
  - `a_version_46_round_trip_keeps_the_replayer_half_and_long_notes`: build a `RE-PLAYER` device with a saved sample
    name, start 1.25, repitch false, restart false, non-flat LFOs, and a pattern note length 300; save and reload via
    `saved_device_from`/`saved_device_to_shared`; assert every field and the note length survive and the version is
    `SAVE_VERSION` (46). Add `saved_device` literals in existing tests with the new default field as required.
  - `load_sound_round_trips_a_saved_replayer_name`: using `persist::import_sound` temp data dir, set a device's saved
    sample name, call the fill helper at 48 kHz and assert `replayer_sound()` is present with the decoded sample and
    `duration_seconds`; a missing name produces `Some` with an empty sample and a notice string, not a panic.
  - `republish_replayer_samples_reloads_at_a_new_rate`: publish a sample with duration, call republish at 96 kHz and
    assert the new sound Arc has double the sample length/rescaled duration and `start` stays in seconds; a missing
    file keeps the saved name and empty sample.

  In `tests/renderer.rs` (use existing machine/test helpers):
  - `a_replayer_machine_renders_a_loaded_sample_and_follows_controls`: build a `RePlayer` state with a sample
    published, render blocks through the audio renderer and assert a non-silent finite signal, one voice maximum, and
    that changing `start`/`repitch`/`restart`/transpose from `SharedState` affects subsequent notes.
  - `a_replayer_state_defaults_silent`: no sample → finite zeros, `sounding() == 0`.

  In `tests/devices_live.rs` / `tests/rack.rs`:
  - `the_eighth_device_kind_is_the_re_player`: `DeviceKind::ALL.len() == 8`, `ALL[7] == RePlayer`,
    `RePlayer.name() == "RE-PLAYER"`, `has_roll/has_lfos/accepts_midi_fx/has_sample` true, `has_kit/has_patch` false;
    adding it to a rack succeeds and its strip/default name is `RE-PLAYER n`.
  - Update picker/add-device counts (8 kinds, `MAX_DEVICES` unchanged) in whichever live/rack tests currently
    enumerate the 7 kinds; keep the compiler-guided list complete.

- [ ] **Step 2: Run the new tests to confirm failure.**

  `cd rust && cargo test -p acid-app --test persist --test renderer --test devices_live` — expected FAIL/compile
  errors (`DeviceKind::RePlayer`/`SavedRePlayer` absent).

- [ ] **Step 3: Add the kind, state and persistence.**

  - `device.rs`: add variant and `ALL` entry (8), `name() -> "RE-PLAYER"`, `has_kit=false`, `has_patch=false`,
    `has_roll=true`, `has_lfos=true`, `accepts_midi_fx=true`, `has_sample=true` for RePlayer (false for all others),
    `enabled` includes it. Update every reader of `has_patch`/`has_sample`/`DeviceKind` compile matches (compiler-guided);
    never add a `_` arm.
  - `state.rs`: add private `replayer: ArcSwapOption<RePlayerSound>`, `want_replayer_sound: Mutex<Option<String>>`,
    `pub replayer_start: AtomicF32`, `replayer_repitch: AtomicBool`, `replayer_restart: AtomicBool`. Initialize start 0,
    repitch true, restart true. Add the `SharedState` methods in the Interfaces block; `set_replayer_sound` computes/accepts
    `duration_seconds`; `replayer_start`/set clamp finite nonnegative; add RePlayer to amp-env launch match
    (`sampler_launch()`) and existing `SavedAmpEnv` decision match.
  - `persist.rs`: define `SavedRePlayer` with defaults (`#[serde(default = "default_true")]` helper or equivalent) and
    append it to `SavedDevice` after `tx81z`; add `apply_replayer` in `apply_device` (sets start/repitch/restart/LFOs and
    `set_want_replayer_sound(saved.sample.clone())`), add `saved_replayer(shared)` in `saved_device_from` (reads
    `replayer_sound().name` or `want_replayer_sound`, clamped start, booleans, `shared.lfo(i).into()` for both LFOs).
    Bump `SAVE_VERSION` to 46 and add the version note. Add `fill_replayer_samples`/`republish_replayer_samples`:
    enumerate `Rack` devices of kind RePlayer; load wanted names or re-decode names from `sound_path` via `load_sound`
    at `rate` and publish with `duration = sample.len() as f32 / rate`; on missing/undecodable, publish the name with an
    empty sample and return a notice string (do not clear the saved name); clear `want_replayer_sound` after a load
    attempt. `apply_device` must not call sample decode (rate unknown).
  - Update all `SavedDevice` literal constructions in tests with `replayer: SavedRePlayer::default()` or values.

- [ ] **Step 4: Wire the renderer and main sample lifecycle.**

  - `audio/renderer.rs`: add `Machine::RePlayer { replayer: Box<acid_core::replayer::RePlayer>, sound: Option<Arc<RePlayerSound>> }`
    (or store cached Arc/name to avoid reloading each block). In construction create `RePlayer::new(sample_rate)`; in
    the per-block sync, load `shared.replayer_sound()` from its `ArcSwap`, call `set_sample` only when the `Arc`/name
    changed (use pointer equality on the sound Arc or sample Arc), and call `set_params(tone, lfos, start, repitch,
    restart)`, `set_amp_env`, `set_transpose`, pattern/transport/MIDI FX sync exactly as sampler/poly sampler do. Add
    RePlayer arms to every `Machine` method (`set_pattern`, `set_pattern_at_bar`, `set_reverse`, `set_transpose`,
    `start/start_later/pause/resume/stop`, `position`, `render`, `note_on/off`, `midi_note_on/off`, `panic`, etc.).
  - `main.rs`: call `persist::fill_replayer_samples(&self.rack, rate, &data_dir)` in `service_kits`'s frame block when
    rate is known (like sampler `fill_if_silent`) and `persist::republish_replayer_samples` inside the rate-change
    branch; place returned notices on the panel (`self.notice(...)` or the `said` mechanism); on song load the saved
    name goes to `want_replayer_sound` and resolves on the first rate-known frame. Keep audio thread free of decode.
  - Add the minimal `ui/replayer_panel.rs`: `draw` draws the six `Knob::ALL` dials using `sampler_panel::dials()` and
    `tone_cells` (or shared helpers), `row_env::draw`, `row_lfo::draw`, and the shared performance row (`row_perform::draw`);
    no `ZONE`/patch controls. Route `ui/mod.rs` face draw to it for `DeviceKind::RePlayer`; update `ui/face.rs`'s
    `computer_keys` (pitched), `read_knobs` (tone dials + amp env), `step_row` (roll mini preview via `roll::preview`),
    and any `selector_id`/matching arms. `has_roll` gives `ROLL` and roll editing; check `ui/mod.rs`/`ui/face.rs`/
    `ui/whatever` compiler-reported matches and make the minimal correct choice. Do not create new ids that collide.

- [ ] **Step 5: Run tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app && git commit -m "app: the re-player kind, state, save and render machine"`

---

### Task 7: MIDI learn targets for `START`, `REPITCH` and `RESTART`

**Files:**
- Create: `rust/crates/acid-app/src/replayer_control.rs`
- Modify: `rust/crates/acid-app/src/lib.rs` (export module)
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (new tip entries)
- Modify: `rust/crates/acid-app/src/ui/mapping_card.rs` if target labels/sections require it (compiler-guided)
- Test: `rust/crates/acid-app/tests/performance.rs`, `tests/mapping_card_live.rs`, `tests/learn_live.rs`,
  inline `midi/performance.rs` unit tests

**Interfaces:**
- Consumes: `SharedState` replayer getters/setters and `RePlayerSound.duration_seconds` from Task 6.
- Produces: `RePlayerControl` catalogue; `PerformanceTarget::RePlayer { device: DeviceScope, control: RePlayerControl }`;
  `RePlayerControl::learn_target(device)`; started TargetKind `Dial` for Start and `Toggle` for Repitch/Restart;
  section `Device`; labels `"START"`, `"REPITCH"`, `"RESTART"` (scoped by device where other device targets are).

- [ ] **Step 1: Write failing tests for the catalogue and target behaviour.**

  In `replayer_control.rs` `#[cfg(test)]`:
  - `every_control_has_unique_ascii_labels_and_tips`: `ALL.len() == 3`, labels exactly `START`, `REPITCH`, `RESTART`,
    `index`/`from_index` round trip, `Start.is_dial()`, toggles not dials, `learn_target(Device(2))` returns
    `PerformanceTarget::RePlayer { device: Device(2), control }` for each.

  In `tests/performance.rs`:
  - `a_replayer_control_learns_from_a_cc`: state with RePlayer sound of duration 4.0 s; `RePlayer` target
    `Start` current position is 0 with start 0, apply `Value(0.25)` -> `replayer_start() == 1.0`, apply `1.0` -> 4.0;
    `Repitch`/`Restart` apply toggle values to false/true and current reflects the atomic; a stale device resolves to
    `None` (same convention as other device targets).
  - `replayer_targets_are_in_the_device_section`: `section() == MappingSection::Device`, `kind()` Start Dial, toggles
    Toggle, `takes_pickup()` Start true and toggles false.

  In `tests/mapping_card_live.rs` / `tests/learn_live.rs` (whichever already drives target lists/learn):
  - `the_mapping_card_lists_the_replayer_controls`: the targets list includes all three with their labels, ASCII, no
    duplicate label.
  - `learn_picks_a_replayer_control_from_the_face`: once Task 8's face exists? Keep the target-level test here and put
    the face learn click in `replayer_live.rs` in Task 8.

- [ ] **Step 2: Run tests to confirm failure.**

  `cd rust && cargo test -p acid-app --test performance --lib replayer_control` — expected FAIL (module/target absent).

- [ ] **Step 3: Implement the catalogue and PerformanceTarget handling.**

  - `replayer_control.rs` mirrors `lfo_control.rs`: `RePlayerControl { Start, Repitch, Restart }` with `ALL`, `index`
    derived from `ALL`, `from_index` clamped, `label`, `is_dial`, `tip` mapping to three new `tips::Control` entries
    (`RePlayerStart`, `RePlayerRepitch`, `RePlayerRestart`; ASCII titles/content; key labels/descriptions matching
    the face), and `learn_target(self, device: DeviceScope) -> PerformanceTarget`. Export from `lib.rs`.
  - `midi/performance.rs`: add `PerformanceTarget::RePlayer { device: DeviceScope, control: RePlayerControl }`; update
    every exhaustive match the compiler points at: `section` -> `Device`; `kind` -> Dial for Start, Toggle for
    Repitch/Restart; `takes_pickup` -> Start true, toggles false; `label` -> scoped label using `control.label()`;
    target resolution/current/apply: Start current = `start / duration` (0 without sound/duration), apply knob `clamp
    0..=1 * duration` via `set_replayer_start`; Repitch/Restart current = bool as 1/0, apply toggle via
    `set_replayer_repitch`/`set_replayer_restart` using the existing toggle threshold convention; add to the
    `all_targets`/mapping enumeration with `DeviceScope::Focused` for all three; add any required scope/learn resolution
    arms (compiler-guided; no `_` arms on catalogues).
  - Add tip entries in `tips.rs` and update `tests/tips_live.rs`/`help_live.rs` expectations as needed; ensure
    `docs/guide/check.sh` pins are added in Task 9, not here.
  - Update `tests/templates.rs` only if a template test asserts a total target count/list; do not add template rows.

- [ ] **Step 4: Run tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "midi: learn targets for the re-player controls"`

---

### Task 8: The `RE-PLAYER` face, sample card and import door

**Files:**
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs` (complete the face)
- Create/modify: `rust/crates/acid-app/src/ui/sample_card` logic inside `replayer_panel.rs` (or a sibling module)
- Modify: `rust/crates/acid-app/src/ui/mod.rs` — `SampleDoor::RePlayer(usize)`, `open_replayer_sample`, panel state.
- Modify: `rust/crates/acid-app/src/main.rs` — answer the RePlayer sample door via `persist::import_sound`.
- Modify: `rust/crates/acid-app/src/ui/face.rs`, `ui/mod.rs` face draw/route/learn integration, `ui/tips.rs`,
  `ui/help.rs` as needed.
- Test: `rust/crates/acid-app/tests/replayer_live.rs` (new), `tests/sample_browser_live.rs`, `tests/learn_live.rs`,
  `tests/tips_live.rs`, `tests/help_live.rs`.

**Interfaces:**
- Consumes: Task 6 `SharedState` replayer state, Task 7 `RePlayerControl::learn_target`, Task 3 `persist::import_sound`.
- Produces: `pub(super) fn draw(state, shared, ui, l, s, p)` in `ui/replayer_panel.rs`; sample card layout helpers
  `pub fn sample_card_rect(panel: Rect, s: f32) -> Rect`, `pub struct SampleCardLayout { pub area: Rect, pub wave: Rect,
  pub start_field: Rect, pub load: Rect, pub close: Rect }`, `pub fn sample_card_layout(panel: Rect, s: f32) -> SampleCardLayout`;
  stable ids `replayer-start`, `replayer-repitch`, `replayer-restart`, `replayer-sample`, `replayer-start-field`,
  `replayer-load`, `replayer-close`; `SampleDoor::RePlayer(usize)`.

- [ ] **Step 1: Write failing live panel tests.**

  In `tests/replayer_live.rs` (use `tests/common/mod.rs`: `screen`, `click`, `run_on`, `painted_text`, card helpers):
  - `the_replayer_face_draws_its_dials_adsr_lfos_and_controls`: create `(panel, shared)` for `DeviceKind::RePlayer`;
    drive frames and assert painted text includes the six dial captions (`TUNING`...`ACCENT`), `START`, `ADSR`,
    `LFO1`, `LFO2`, `NO SAMPLE`, `REPITCH`, `RESTART`; assert both `REPITCH`/`RESTART` keys are lit by default
    (`shared.replayer_repitch()`, `replayer_restart()` true).
  - `clicking_repitch_and_restart_toggles_their_atomics_and_dirty`: click each rect; assert state flips, second click
    flips back, `panel.dirty` becomes true; ids stay stable (use `ui::replayer_panel` rects exposed for tests).
  - `the_start_dial_and_sample_card_write_the_same_start_value`: with a sample published at 4.0 s, click/drag the
    `START` dial to its midpoint -> `replayer_start() ≈ 2.0`; open the sample card by clicking the sample heading, type
    `"1.5"` into `START` field and commit -> `replayer_start() == 1.5`; invalid text/negative/out-of-range is clamped
    or refused per existing `TIME` field convention with a notice; `CLOSE` dismisses the card, `Escape`/outside click
    likewise.
  - `the_sample_card_has_a_waveform_and_start_handle`: with a sample published, open the card; assert layout rects lie
    inside the card and the wave handle maps x positions to seconds; dragging the handle changes `replayer_start()`;
    `LOAD` requests/opens the sample browser with `SampleDoor::RePlayer(device_number)`; without a sample the card still
    opens and `LOAD` works while the start field is disabled/zero.
  - `a_missing_sample_shows_missing_and_a_notice`: publish `RePlayerSound { name: "gone.wav", sample: Arc::from([]),
    duration_seconds: 0.0 }`; assert painted text contains `MISSING`; a real sample name shows the name; no sample
    shows `NO SAMPLE`.
  - `a_replayer_control_can_be_learned_from_the_face`: enter learn mode, click `START`, `REPITCH`, `RESTART` cells in
    turn; assert each picks `PerformanceTarget::RePlayer { device: face device, control }` (and hovering highlights
    the target outline); shared `LEARN`/mapping card target test from Task 7 stays green.
  - `the_sample_door_lands_a_replayer_sample`: exercise the door's path helper (`persist::import_sound`) and publish
    into a RePlayer state via the same function main uses, asserting name/start/duration/dirty; in `main`, wire the door so
    `apply_sample_door` decodes at the known rate, calls `persist::import_sound`, sets sound with duration and clamps
    start (keep current start if still in range, else clamp), sets `panel.dirty`, and puts failures on `notice`. Add a
    test for `SampleDoor::RePlayer` open/list behavior in `sample_browser_live.rs` if the browser door is reachable
    without a display.

  In `tests/tips_live.rs`/`help_live.rs`: cover the new tooltip titles/help lines if those tests assert all controls
  have tips; update expected counts/lists.

- [ ] **Step 2: Run the new tests to confirm failure.**

  `cd rust && cargo test -p acid-app --test replayer_live --test sample_browser_live --test learn_live` — expected FAIL
  (face controls/card/door absent).

- [ ] **Step 3: Complete the face in `ui/replayer_panel.rs` and wire the door.**

  - Reuse `sampler_panel::{dials,tone_cells,heading_cell}`/`row_env`/`row_lfo`/`row_perform` geometry as appropriate.
    Draw the six tone dials in cells 0..5 exactly as sampler does (same `knob::knob` ids/read/publish, tips, learn
    targets via `Knob::learn_target`); cell 6 is `START` using the `RePlayerControl::Start` catalogue/learn target, a
    dial over `0..sample duration` showing seconds in its hover/value text, disabled/dim at 0 when no sample (still
    renders its caption), writing `shared.set_replayer_start(fraction * duration)` only when a sample exists; no
    retrigger. `row_env`/`row_lfo` boxes use the sampler's shared drawing with unique id prefixes (`replayer-amp-knob`,
    `replayer-lfo`) and LFO learn targets; keep LFO `RETRIG` caption.
  - Sample heading in `heading_cell(l.perform.area)` (mode of text fit, key face): text is `sample.name` when a sound
    exists with non-empty sample, `MISSING` when sound exists with empty sample, `NO SAMPLE` when none; click toggles
    `state.replayer_card` (new `PanelState` bool) and opens the sample card. Tooltip says it opens the sample card; not
    learnable. `draw_card` is called from `draw` after the performance row (like sampler's card hook) and returns an
    answer enum (`Load`, etc.) handled in `ui/mod.rs`/`main`.
  - `REPITCH` and `RESTART` keys: two `transport::card_button`-style toggle keys in `layout::perform_rows(l.perform.area).top`
    with stable ids `replayer-repitch`/`replayer-restart`, labels `REPITCH`/`RESTART`, lit from state atomics; clicks
    toggle `shared.set_replayer_repitch`/`set_replayer_restart` and set `panel.dirty`; hover tips; learn outline/pick
    using `RePlayerControl::Repitch/Restart::learn_target(device)` and shared `Learn` state; rects exposed as
    `pub fn repitch_rect(l: &PanelLayout, s: f32) -> Rect` / `restart_rect` in `replayer_panel.rs` for live tests.
  - Sample card: `sample_card_rect`/layout with waveform (reuse sampler waveform drawing helpers or draw rectified
    samples from `shared.replayer_sound().sample`), one start handle with drag mapping x to seconds and clamping
    0..duration; `START` numeric text field (seconds, accept finite >=0 <=duration; commit Enter/lost focus; invalid ->
    notice; existing editable-field conventions); `LOAD` key calls `open_replayer_sample(state, state.face_device_number())`
    (close card, set `state.sample_door = Some(SampleDoor::RePlayer(number))`, open sample browser on `persist::sounds_dir`
    if exists else data dir else home); `CLOSE` closes; `Escape`/outside click handled by existing modal conventions.
    No draft/save; edits apply live and mark dirty. Wheel/scroll if waveform long not needed in first pass; draw
    decimated wave shape to keep frame cost bounded (bucket min/max).
  - `ui/mod.rs`: add `SampleDoor::RePlayer(usize)`, `pub fn open_replayer_sample(state: &mut PanelState, device: usize)`
    (closes cards, sets door, opens browser via a `replayer_browser_dir` helper); add `PanelState` fields for card open
    and start-field text/editing; route `RePlayer` face draw and card handling in `draw_panel`/cards section; add
    `RePlayer` arms to any selection/switch/id matches.
  - `main.rs`: in `apply_sample_door`, add `SampleDoor::RePlayer(number) => self.land_replayer_sample(number, path)`;
    implement `land_replayer_sample` using `self.sample_rate()` (if unknown notice like existing doors),
    `persist::import_sound(&path, wanted_stem, rate, &data_dir)`, find the device by number in the rack, publish
    `set_replayer_sound(name, sample, sample.len() as f32 / rate)`, clamp `start` to `0..=duration` via
    `set_replayer_start`, `set_want_replayer_sound(None)`, set `panel.dirty = true`, and put success/failure on notice
    (`notice(format!("replayer sample: {name}"))` or existing style). Missing/bad file leaves the old sample intact.
  - `ui/tips.rs`/`ui/help.rs`: add tooltips for `START`, `REPITCH`, `RESTART`, sample heading/card (`LOAD`/`CLOSE`/
    `START`), and update help lines for the new device; keep ASCII/no font glyphs; update `tests/tips_live.rs` /
    `tests/help_live.rs`.

- [ ] **Step 4: Run tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app && git commit -m "re-player: the face, sample card and import door"`

---

### Task 9: Guide pages, pins and the RE-PLAYER screenshot

**Files:**
- Create: `docs/guide/src/35-the-re-player.md`
- Modify: `docs/guide/src/SUMMARY.md`
- Modify: `docs/guide/src/18-a-rack-of-devices.md`
- Modify: `docs/guide/src/27-the-poly-sampler.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/img/README.md`
- Modify: `docs/guide/check.sh`
- Create: `docs/guide/src/img/re-player-face.png`
- Possibly retake `docs/guide/src/img/poly-roll.png` if its documented state shows a selected note without the new
  `NOTE LEN` field (update the README row only if retaken).

**Interfaces:**
- Consumes: the final behaviour from Tasks 1–8.
- Produces: guide prose, pins and screenshot that match the panel.

- [x] **Step 1: Write the new page and link it in.**

  Create `35-the-re-player.md` under Part II after the robot voice or after the sampler/synth pages as `SUMMARY.md`
  orders instruments; cover:
  - `RE-PLAYER` adds from `+` under that caption; monophonic, one sample, no zones/patches, silent `NO SAMPLE` until
    you load a file with the sample card's `LOAD`; long files import whole; sample saved under `<data>/sounds/` and
    does not need the original file after import.
  - Tone row: six dials plus `START`; `ADSR`, both LFO boxes (`RETRIG` dial), shared row/roll, effects/mixer.
  - `REPITCH` (default on): C3 native speed, semitones up/down change speed; off = every key native speed; `TRANS -/+`
    and `TUNING` still shift pitch.
  - `RESTART` (default on): new note starts at `START`; off = while held and still playing keeps position, retunes
    when `REPITCH` on, restarts envelope; after release/end/idle starts at `START`; one voice; newest note wins.
  - `START`: seconds offset, face dial and sample-card field/waveform handle; applies to next note; no loop.
  - Sample card: waveform, handle, `START` field, `LOAD`, `CLOSE`; missing file shows `MISSING` and a notice.
  - Rolling notes past the bar: `NOTE LEN` field when highlighted, values in cells, continuation marker, held-note
    suppression rule (including one-bar notes starting every bar, different notes still starting, release tail
    doesn't suppress).
  - Mention `RE-PLAYER` is `RE-PLAYER n` default name and no factory samples.

  Update `SUMMARY.md` Part II instrument list with `- [The re-player](35-the-re-player.md)` in the order matching
  `DeviceKind::ALL`/existing instrument pages; add a cross-reference sentence in `18-a-rack-of-devices.md`'s device
  list naming `RE-PLAYER` and linking `35-the-re-player.md`.

- [x] **Step 2: Update the roll and reference pages.**

  - `27-the-poly-sampler.md`: remove/replace claims that a note's length is clipped to the cells left in the bar; add
    the `NOTE LEN` header field for a highlighted note, continuation marker, long-note playback/suppression rule on
    all roll faces (PolySampler, FM, Juno, TX81Z, RE-PLAYER) and that right-edge drag still stays inside the bar.
    Check `28-the-fm-machine.md`, `31-the-juno-106.md`, `32-the-tx81z.md` for any bar-bounded note claim and update if
    present.
  - `20-reference.md`: add `RE-PLAYER` to the device/reference summary, its `START`/`REPITCH`/`RESTART`/`NO SAMPLE`/
    `MISSING`/sample card controls, `NOTE LEN`, and `START`/`REPITCH`/`RESTART` learn targets; keep existing wording
    pinned by check.sh unless intentionally updated.

- [x] **Step 3: Update `docs/guide/check.sh` pins and gone-guards.**

  Add positive pins for: `RE-PLAYER` device presence; `NO SAMPLE`/`MISSING`; `RESTART` default on and carry-on when
  off; `REPITCH` behavior; `START` seconds; `NOTE LEN` field and held-note suppression/long note explanation; long
  files import whole (no ten-second cut on RE-PLAYER). Add `gone` checks for removed roll claims such as "a note lasts
  the cells left in the bar" / any old wording that says every note is clipped to the bar; do not remove pins that
  remain true. Run `./docs/guide/check.sh`.

- [x] **Step 4: Take the face screenshot and update `img/README.md`.**

  Follow `docs/guide/src/img/README.md` and AGENTS.md screenshot recipe exactly:
  - Build `cd rust && cargo build -p acid-app --bin takka-acid`.
  - Start your own `Xvfb` on a free display (check `DISPLAY=:N xdotool getdisplaygeometry` says at least `2000 1400`;
    do not kill pre-existing servers); start the app with a fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide` and
    `WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY=`; verify `xdotool search --name takka` window is
    `1960x1340`.
  - Add a `RE-PLAYER` device, select it, load a sample if the face should show one? The page's face picture should show
    the default first-run `NO SAMPLE` state with the keys and `START` visible (no sample needed, so no sample files
    leak into the guide); park pointer away from panel; `import -window <id> docs/guide/src/img/re-player-face.png`.
    Record the state and command in `img/README.md`'s table with date and Xvfb note like the other rows.
  - If `poly-roll.png`'s documented state includes a selected note and thus now shows `NOTE LEN`, retake it with the
    same recipe and update its row; if no selected note, leave it and say why in the Progress line.
  - Kill the exact app and `Xvfb` PIDs (`pkill -x takka-acid`; `pgrep -x takka-acid` empty; kill only your Xvfb).

- [x] **Step 5: Run guide check and all gates, then commit.**

  `./docs/guide/check.sh` — green.
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — green.
  `git add docs/guide && git commit -m "guide: the re-player and long roll notes"`

---

## Progress

- [x] Task 1 — done (commit `2f56ec2`). `Note.length` is `u16` cells, `Note::new(..., length: u16)`, `Note::end() -> u16`;
  `normalised_note` keeps a note's length past the bar and still drops `length == 0` or `start >= PATTERN_SLOTS`;
  `notes_from_steps` still clips a step's `u8` length to the bar. `PatternNoteFx`/`PolyPatternFx`/`PolyPlayer` carry a
  `u16` countdown and a `NoteSource` (`slot`, `start`, `midi`) so a held note suppresses only its own restart, a
  different note at the same column still starts, and a live pattern edit reusing the slot is not suppressed. Ruling:
  the plan's bare `source: usize` (table slot alone) contradicted the existing
  `a_pattern_swap_mid_bar_keeps_active_note_lengths` test and the Review Focus's "pattern edits live do not
  desynchronise table slots", so the source is the slot plus the note's start cell and canonical MIDI pitch (cost:
  editing a held note's pitch at its own start column makes it start again, which is the intended "new note" reading).
  `MonoPatternFx` keeps its bar-clipped step length. Tests added: `a_note_length_beyond_the_bar_survives_serde_and_normalisation`,
  `notes_from_steps_still_clip_a_step_length_to_the_bar` (`tests/pattern.rs`);
  `a_note_longer_than_the_bar_holds_across_the_loop_and_suppresses_its_own_restart`,
  `a_note_one_bar_long_starts_on_every_bar`, `a_different_note_at_the_same_column_still_starts`,
  `the_midi_fx_path_holds_long_notes_and_suppresses_their_own_restart` (`tests/poly_sampler.rs`);
  `fm_holds_a_long_note_across_the_loop` (`tests/fm_machine.rs`); `juno_holds_a_long_note_across_the_loop`
  (`src/juno/machine.rs`); `tx81z_holds_a_long_note_across_the_loop` (`src/tx81z/machine.rs`). The long-note tests use
  120 BPM (a sixteenth is exactly 6 000 samples, so one buffer is one step) and a decaying VCA envelope measured as
  the step's first-10 ms / last-10 ms peak ratio, so a retrigger is visible as an attack. Existing tests updated:
  `malformed_notes_are_normalised_to_the_bar` renamed `..._to_the_table` (the `(30, 8)` length is no longer clamped);
  `bar_clipping_keeps_a_note_inside_the_bar` renamed `a_note_started_at_the_bar_edge_holds_across_the_wrap` (long note
  holds over the wrap). Type/cast-only acid-app compile fixes (no behaviour change, per ruling): `record.rs`
  (`live.length = length as u16`), `ui/randomise.rs` (`length as u16`), `ui/roll.rs` (`settled_move`/`settled_resize`/
  `place_step_chord` u16 lengths), `tests/poly_sampler_live.rs` (`(columns - 2) as u16`, `1u16` expected lengths).
  Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all
  PASS. No blockers.
- [x] Task 2 — done (commit `9ae6728`). `parse_note_length` (trimmed ASCII digits only, `1..=65535`), `note_continues_past_bar`, `NoteLenRects`/`note_len_rects` in the header's left space clear of `LEN` at 0.65x/1.0x/1.6x, and `set_note_length` (one `Arc<Pattern>` publish, one `roll_undo` entry, dirty, `CLEAR` disarmed, no-op on missing slot/same length). The roll header draws `NOTE LEN` caption + `TextEdit` (id `roll-note-len`) only for a highlighted live note; transient text/editing lives on `PanelState` (`roll_len_text`, `roll_len_editing`), restored from the note while unfocused, committed on Enter or lost focus, rejected with the exact notice `"that is not a note length in cells"`, and cleared in `PanelState::end_roll_session` (roll close / device switch / pattern change). A note past the bar gets an egui `Shape::convex_polygon` triangle marker at the bar's right edge on its pitch row (no font glyph); the block still ends at the bar edge and `settled_resize` clamps `1..=columns-start`. Added `tips::Control::RollNoteLength`. Tests: `parse_note_length_accepts_decimal_cells_and_rejects_bad_text`, `note_continues_past_bar_checks_end_against_the_columns`, `note_len_field_is_placed_in_the_header`, `settled_resize_still_clamps_inside_the_bar_and_set_note_length_reaches_past_it` (`ui/roll.rs`); `note_len_field_edits_the_highlighted_notes_length_past_the_bar`, `note_len_field_commits_on_lost_focus_and_restores_for_a_new_selection`, `note_len_field_rejects_bad_text_with_a_notice`, `note_len_edit_is_one_undo_step`, `a_note_past_the_bar_gets_a_continuation_marker` (`tests/poly_sampler_live.rs`); `fm_roll_note_len_field_edits_a_selected_note` (`tests/fm_live.rs`); `painted_paths` added to `tests/common/mod.rs`. Gates: `cargo test --workspace` (156 result lines, all ok), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. Ruling: parse rejects leading `+` as non-decimal text; the marker uses `p.white_key` triangle so it reads on both schemes and is shape-assertable. No blockers.
- [x] Task 3 — done (commit `62edb08`). `wav::decode_with` now takes an internal `Limit` (`RefusePastMax`, `Cut(usize)`, `Unlimited`); `wav::decode`/`decode_upto` keep their exact results and `wav::decode_full` adds the uncapped arm, still checking format/rate and bounding by the real `data` bytes. `decoder::symphonia_any` takes `limit: Option<usize>`; `decoder::decode_any_full` uses `decode_full` for WAV and no budget (decode to end) for compressed arms, while `decode_any` is unchanged. `sample_browser::service` preview now uses `decode_any_full`. `persist` gains `SOUNDS_DIR`, `SOUND_PEAK = 0.89`, `sounds_dir`, `sound_path` (via `document_name`), `SoundError` with `Display`/`Error`, `import_sound` (whole-file decode, rejects empty/zero/NaN peak as `Empty`, scales finite peak to 0.89, encodes mono i16 WAV, `create_dir_all`, free name with `-2`/`-3`, `write_atomic`, never stores a path) and `load_sound` (bad name -> `Name`, missing -> `Read`, undecodable -> `Decode`). Ruling: step 4 said "picks a free name with `free_name` (`-2` suffix convention)" but `free_name`/`distinct_name` emit `" (2)"` and the test/spec require `"long-sine-2"`; I factored the numbering loop into a private `numbered_name(wanted, suffix, fallback, taken)` with `distinct_name`'s existing `" (2)"`/`" (copy)"` unchanged and the sounds store using `"-{copy}"`/`"-copy"`, so no duplicate naming loop and no existing free-name result moves. Tests added: `full_decode_keeps_a_wav_past_the_old_cap`, `full_decode_agrees_with_decode_any_below_the_cap` (`tests/decoder.rs`); `import_sound_decodes_normalises_and_stores_the_whole_file`, `load_sound_reads_the_store_and_refuses_bad_names`, `import_sound_rejects_empty_or_undecodable_audio` (`tests/persist.rs`, including zero-peak silence -> `Empty` and path-like wanted name -> `Name`); `previewing_a_long_wav_publishes_more_than_the_old_cap` (`tests/sample_browser_live.rs`, 30 s WAV). Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 4 — done (commit `5b6be43`). `Voice::note_continue` reuses `note_at`'s pitch/velocity/accent application (`apply_note`) and reopens both gates without calling `source.retrigger`; `Voice::sample_finished` is true at/past a sample region's end and false for the oscillator. `sampler.rs` now exports the shared `Modulation` struct, `modulation(&[Lfo; LFOS], [f32; LFOS])` helper (the one exhaustively written `Dest` match) and `lfo2_rate_offset`, and `SamplerMachine::render`/`modulation` delegate to them so the sampler's behaviour is unchanged (the old private `modulation` method and inline `Dest` match in `render` are gone). New `replayer.rs` exports `RePlayerMachine` and its `PolySurface` impl with the exact public signatures from the Interfaces block: one `Voice::sample`; `hz = midi_to_hz(midi)` when `repitch` else `midi_to_hz(48)`; `start_seconds` clamped into `0..=sample.len()/rate`; start at/past end (or no sample) starts no voice and `strike` returns `None`; region `start..len` one-shot with no sustain loop; `RESTART` off continues only when the gate is open, the voice is active, `!sample_finished()` and the sample `Arc` is the one the voice began with (`note_continue` keeps read position, retunes, gates envelopes), otherwise `set_sample` + `note_at` starts fresh at `START`; a sample swap therefore forces a fresh start; mono owner rules (`Owner::Key`/`Owner::Seq(NoteId)`) let `note_off`/`release_note` close only the voice their own key/token holds, newest note wins, `note_off_all` releases and `panic` cuts; LFO retrigger countdowns/arming match `SamplerMachine`; `render` ticks both LFOs through the shared helper, sets the five voice modulation fields and pitch mod, ticks the one voice and applies `1.0 + modulation.amp` with no allocation or lock. `set_params` clamps retrigger counts and `start_seconds`, stores `repitch`/`restart` for the next note, and restates tuning (`param::tuning_semitones(tone.tuning) + transpose`), cutoff/resonance/env_mod/decay/accent/amp env/LFO settings without retriggering; `set_transpose` clamps `-12..=12` and restates tuning; `set_amp_env` mirrors the sampler's explicit flag. Tests added: `tests/replayer.rs` (9 tests, one per Step 1 bullet) — `a_sample_plays_through_one_voice_and_start_offsets_it`, `repitch_on_maps_middle_c_native_and_octaves_above_native`, `repitch_off_plays_every_key_at_native_speed`, `start_clamps_and_past_end_plays_nothing`, `restart_on_restarts_at_start_on_every_new_note`, `restart_off_continues_a_held_advancing_sample_and_restarts_the_envelope`, `restart_off_starts_at_start_after_release_or_sample_end`, `mono_newest_note_wins_and_release_only_closes_its_owner`, `lfo_and_amp_envelope_reuse_the_sampler_routes`; unit tests `note_continue_keeps_the_sample_position_and_reopens_both_gates` and `sample_finished_is_true_at_or_past_the_region_end_and_false_for_an_oscillator` in `voice.rs`; inline `retrigger_counts_are_per_lfo_and_changing_one_resets_only_its_own` in `replayer.rs`. The offset test uses a two-half marker sample (220 Hz then 880 Hz) so the start offset is measured as pitch rather than relying on a 440 Hz sine whose 0.5 s point is an integer cycle count. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 5 — done (commit `core: the re-player clock and effect path`). `MonoRollPlayer<M: PolySurface = RePlayerMachine>` runs the roll on the one-voice machine: `active: Option<ActiveNote>` carries `id`, `u16 remaining` and `NoteSource { slot, start, midi }` (Task 1's suppression identity, ruling 2, not bare slot alone), countdown/release happens before triggers, a roll note's `u16` length is not bar-clipped, a still-held source suppresses only its own restart, and `strike` returning `None` leaves the active note alone. `RePlayer` mirrors `PolySampler` exactly: `Sequencer`, `MonoRollPlayer`, `FxBridge`, `PolyPatternFx`, `next_pattern_token: Token` (from `PATTERN_TOKEN_BASE`/`take_pattern_token`, ruling 1), `paused`; `set_midi_fx` flushes/releases on transition; live `note_on`/`midi_note_on`/`note_off`/`midi_note_off` route through `bridge.source_on`/`source_off` when active; `render` uses `PolyFxPerformer` when the bridge is active else the sequencer over the roll runner; `start`/`start_at`/`start_later` clear `paused`; `stop`/`panic`/`pause`/`resume`, `set_bpm`/`set_swing`, `position`, `set_reverse`/`is_reverse`, `bar_line`, `set_transpose`, `set_sample`/`set_params`/`set_amp_env` all delegate with the sampler wrapper's semantics. `sampler.rs` only widened `NoteSource` and `NoteSource::of` to `pub(crate)` so both roll runners share the one source identity (no behaviour change). Tests added: `a_roll_note_longer_than_the_bar_holds_and_suppresses_its_own_next_start`, `a_one_bar_note_restarts_on_every_bar_through_the_replayer`, `a_different_note_at_the_same_column_still_starts`, `a_second_note_takes_the_single_voice_and_uses_restart` (RESTART on rewinds to 220 Hz, off continues at 880 Hz in the marker sample), `the_last_note_at_a_shared_column_wins_the_one_voice`, `the_midi_fx_path_runs_the_roll_through_the_effect_slots` (chord fifth, 32-cell hold, bar-3 retrigger and different note at the same column), `transport_controls_match_the_sampler_wrapper` (swing step lengths, `start_at`, `start_later`, `bar_line`, `set_pattern_at_bar`, reverse, stop/pause/resume/panic, `set_transpose`), `no_allocation_in_render` (bit-identical re-render) in `tests/replayer.rs`; `tests/replayer_no_alloc.rs` mirrors `fm_no_alloc.rs`/`juno_no_alloc.rs` with a counting allocator and proves the direct and MIDI-effect render/event paths allocate nothing (ruling 3). Gates: `cargo test --workspace` (158 result lines, all ok), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 6 — done (commit `app: the re-player kind, state, save and render machine`). `DeviceKind::RePlayer` is in
  `ALL` last (8 kinds), named `RE-PLAYER`, with `has_kit=false`, `has_patch=false`, `has_roll=true`, `has_lfos=true`,
  `accepts_midi_fx=true`, new `has_sample=true` only for it, and `enabled` sharing the rack cap. `SharedState` gains
  `RePlayerSound { name, sample: Arc<[f32]>, duration_seconds }` behind an `ArcSwapOption`, a `want_replayer_sound`
  mutex, `AtomicF32` `replayer_start` (clamped finite/non-negative) and `AtomicBool` `replayer_repitch`/`replayer_restart`
  (both default true); `set_replayer_sound` clamps `START` to the new duration; amp-env launch comes from
  `sampler_launch()` on RePlayer. `SavedRePlayer` (defaults `sample: None`, `start: 0`, `repitch: true`, `restart: true`,
  flat `lfos`) is appended after `tx81z`, `SAVE_VERSION = 46` with its note, `apply_replayer`/`saved_replayer` are wired,
  and `fill_replayer_samples`/`republish_replayer_samples` (exact Interfaces signatures) load `<data>/sounds` names via
  `load_sound` at the known rate, publish `duration = len / rate`, clamp `START`, publish missing/undecodable as the name
  with an empty sample plus one notice (keeping the saved name), and clear `want_replayer_sound` after every attempt;
  `apply_device` never decodes. `Machine::RePlayer` caches the `RePlayerSound` Arc, calls `set_sample` only on an Arc
  pointer change, pushes `set_params`/`set_amp_env`/`set_transpose`, shares the pattern/transport/MIDI-FX/key wiring, and
  allocates and locks nothing per block; `main` calls `fill_replayer_samples` in the rate-known block and
  `republish_replayer_samples` in the rate-change branch, with notices on the panel. Added the minimal
  `ui/replayer_panel.rs` shell (six tone dials via `sampler_panel::{dials,tone_cells}`, `row_env`, `row_lfo`, shared
  `row_perform`; no `ZONE`/patch controls, no `START`/`REPITCH`/`RESTART`/sample card yet); `ui/mod.rs` and `ui/face.rs`
  route the face, pitched keys, knob/ADSR reads, roll preview and all exhaustive kind matches (no `_` arms; no new `==`).
  Ruling: `apply_replayer` is guarded by `shared.kind.has_sample()` so a non-RePlayer device's LFOs are not overwritten by
  the duplicate `replayer.lfos` field (found by the existing `a_saved_second_lfo_on_lfo_two_falls_back_to_pitch`).
  Ruling: a rate change re-derives `duration_seconds` as `len / rate`, so at 96 kHz the sample count doubles while the
  recording's true length in seconds stays the same, and `START` stays in seconds (clamped to the duration). Tests added:
  `a_version_45_document_opens_with_the_default_replayer_half`,
  `a_version_46_round_trip_keeps_the_replayer_half_and_long_notes`,
  `load_sound_round_trips_a_saved_replayer_name`, `republish_replayer_samples_reloads_at_a_new_rate` (`tests/persist.rs`);
  `a_replayer_machine_renders_a_loaded_sample_and_follows_controls`, `a_replayer_state_defaults_silent`
  (`tests/renderer.rs`); `the_eighth_device_kind_is_the_re_player` and the picker count to eight (`tests/devices_live.rs`).
  Existing test updates: save-version pins 45 -> 46, non-default `replayer` in `a_saved_device`, `replayer: default` in
  every `SavedDevice` literal, RePlayer arms/samples in renderer temperature/swing/delay/amp-env loops, and exhaustive
  `DeviceKind` test matches (`amp_env_live`, `face_groups_live`, `device_card_live`, `song_edit`). Gates:
  `cargo test --workspace` (158 result lines, all ok), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all PASS. No blockers.
- [x] Task 7 — done (commit `midi: learn targets for the re-player controls`). `RePlayerControl { Start, Repitch, Restart }`
  is a catalogue in `src/replayer_control.rs` mirroring `LfoControl`: `ALL` (3), `index` derived by position,
  `from_index` clamped, labels `START`/`REPITCH`/`RESTART`, `is_dial` true for Start only, `tip()` mapping to
  `tips::Control::RePlayerStart`/`RePlayerRepitch`/`RePlayerRestart` (ASCII, titles equal the face labels), and
  `learn_target(device)`. Exported from `lib.rs`. `PerformanceTarget::RePlayer { device, control }` is in
  `MappingSection::Device`; `kind` is `Dial` for Start and `Toggle` for Repitch/Restart; `takes_pickup` is true for
  Start and false for the switches; `label` is `scoped(control.label(), device)`; `device_scope` carries the device;
  `concrete_target` resolves it for matching. `target_current` reads Start as `start / duration` (0 without a sound or
  a zero duration) and the switches as 1/0; `apply_dial` writes Start as `clamp(knob, 0..=1) * duration` through
  `set_replayer_start`; `apply_button` toggles Repitch/Restart through `set_replayer_repitch`/`set_replayer_restart` on
  the press edge (the existing `Toggle` convention). All three enter the catalogue-label test with
  `DeviceScope::Focused`; no shipped template rows were added (player ruling). Ruling: persisting a learned replayer
  binding required `SavedTarget::RePlayer { device, control }` and its `saved_target`/`live_target`/
  `saved_target_from_value` arms in `persist.rs`, plus the compiler-required exhaustive `place_on_device` (`device.rs`)
  arm; these were not in the task's Files list but are the same compiler-guided completion Task 6 used, and
  `SAVE_VERSION` stays 46 because Task 6 already bumped it for the re-player. Tests added:
  `replayer_control::tests::{every_control_is_in_all_once_and_its_index_is_derived,
  every_control_has_unique_ascii_labels_and_tips, start_is_a_dial_and_the_switches_are_not,
  learn_target_pairs_each_control_with_its_device}`; `a_replayer_control_learns_from_a_cc`,
  `replayer_targets_are_in_the_device_section`, `saved_replayer_control_bytes_are_pinned`, and the three RePlayer
  targets in `v29_maps_migrate_and_a_v30_map_round_trips_every_target` (`tests/performance.rs`);
  `the_mapping_card_lists_the_replayer_controls` (`tests/mapping_card_live.rs`); `a_replayer_control_can_be_learned`
  (`tests/learn_live.rs`). Existing `tips` catalogue tests cover the three new tips; no `tips_live`/`help_live` change
  was needed. Gates: `cargo test --workspace` (158 result lines, all ok), `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 8 — done (commit `re-player: the face, sample card and import door`). `ui/replayer_panel.rs` now draws the
  six tone dials in cells 0..5 and `START` in cell 6 (`RePlayerControl::Start`, over `0..sample duration` in seconds, dim
  and write-free when there is no sample, no retrigger), shared `row_env` (`replayer-amp-knob`) and `row_lfo`
  (`replayer-lfo`, `RETRIG` kept), the sample heading in `heading_cell(l.perform.area)` (`NO SAMPLE` / `MISSING` /
  sample name, tooltip, opens/toggles the card, not learnable), and the `REPITCH`/`RESTART` keys with stable ids
  `replayer-repitch`/`replayer-restart` in `PanelLayout::perform_top`, lit from the atomics (both default true), toggling
  state + `panel.dirty`, with learn outlines/picks via `RePlayerControl`. Exposed `repitch_rect`/`restart_rect`,
  `sample_card_rect`, `SampleCardLayout` (`area`, `wave`, `start_field`, `load`, `close`, `x_of`/`seconds_at`) and
  `sample_card_layout`. The sample card draws a bucket min/max waveform, one start handle dragging x to clamped seconds
  (marks dirty), the `START` seconds field (`replayer-start-field`, commit Enter/lost focus, finite `0..=duration`,
  invalid/out-of-range refuses with `that is not a time in seconds`; static `0.000` and unfocusable without a sample),
  `LOAD` (`replayer-load` -> `open_replayer_sample(state, device)`) and `CLOSE` (`replayer-close`), with shield, Escape,
  and `put_cards_away`/`a_card_is_up` integration. `ui/mod.rs` adds `SampleDoor::RePlayer(usize)`, `open_replayer_sample`,
  and the transient `replayer_card`/`replayer_start_text`/`replayer_start_editing` fields; `dispatch::escape` closes the
  card after the sampler cards. `main::land_replayer_sample` finds the device by number and calls
  `replayer_panel::land_replayer_sample`, which uses `persist::import_sound`, publishes name/sample/duration, preserves
  `START` when in range else clamps, clears `want_replayer_sound`, marks dirty and returns the stored name (failures leave
  the old sample and dirty flag alone); `main` puts success/failure on `notice`. Tips gained `RePlayerSample`,
  `RePlayerLoad`, `RePlayerStartField`, `RePlayerWave`; help lines were folded into the existing 42-line budget
  (`RE-PLAYER: LOAD its sample card; REPITCH, RESTART, START`, `CLOSE` reuses `CardClose`). Rulings: (1) Task 8's text
  said `layout::perform_rows(l.perform.area).top`; `PanelLayout::perform_top` is already the real upper row of the band,
  so the keys use it rather than splitting the shared row; (2) the card's `START` field refuses a finite value past the
  duration with the existing time-field notice rather than clamping, matching Step 3's "accept finite >=0 <=duration";
  (3) the landing helper lives in `ui::replayer_panel` so the live test exercises the same dirty-setting path `main`
  uses without adding to `persist.rs`. Tests added: `tests/replayer_live.rs` (7 tests: face text + defaults, key
  toggles/geometry, START dial + card field/notice/CLOSE/outside/Escape, waveform layout + handle drag/clamping + LOAD
  with and without a sample, NO SAMPLE/MISSING/name heading, face learn pick + outline for all three controls, sample
  landing name/start/duration/dirty/preserve/clamp/failure); `the_replayer_sample_door_opens_the_browser_with_its_device_number`
  (`tests/sample_browser_live.rs`); `help_live` wanted list includes `RE-PLAYER`; `help.rs` unit needle includes
  `RE-PLAYER`. Gates: `cargo test --workspace` (159 result lines, all ok), `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 9 — done (commit `guide: the re-player and long roll notes`). New `docs/guide/src/35-the-re-player.md`
  (linked from `SUMMARY.md` Part II after the robot voice and cross-referenced from `18-a-rack-of-devices.md`'s picker
  list, which now names all eight kinds): `RE-PLAYER` / `RE-PLAYER n`, one monophonic voice over one sample, no
  zones/patches/factory samples, `NO SAMPLE`/`MISSING`, six tone dials plus `START` in seconds, `ADSR`/`LFO1`/`LFO2`
  with `RETRIG`, `REPITCH` (default on, C3 = MIDI 48 native, every key native when off, `TRANS -/+` and `TUNING`
  still shift), `RESTART` (default on; off carries a held advancing voice on, restarts at `START` after release/end/
  idle, release tail does not count), the live sample card (waveform/handle, `START` seconds field, `LOAD`, `CLOSE`,
  missing-file notice), whole-file import stored under `<data>/sounds/<name>.wav` with no ten-second cut on this
  path, `NOTE LEN` field plus continuation marker and the held-note self-suppression rule, and learnability of
  `START`/`REPITCH`/`RESTART` with shipped templates unchanged. `27-the-poly-sampler.md` now describes `NOTE LEN`
  (1..65535 cells, past the bar), the continuation marker, the shared long-note suppression rule on all five roll
  faces and both playback paths, and keeps right-edge drag inside the bar; the false bar-clipped-length claims are
  gone. `28`, `31` and `32` were checked and hold no bar-bounded note claim (28's `LEN` mention is still true).
  `20-reference.md` gained the RE-PLAYER gesture table, face/state paragraph, `NOTE LEN` row, refresh of the roll-face
  and picker lists, `START`/`REPITCH`/`RESTART` learn targets and the `sounds/<name>.wav` file row. `check.sh` adds a
  page-35 fact loop, flattened book pins for the long-note facts and gone-guards for `the bar's end is the longest` and
  `clipped to the cells left from its start column`; still-true bar-bounded pins (step entry `LEN`, sampler step drag,
  paste clipping) stay. Ruling: gone guards name only the two false claims because Step.length, step entry's `LEN` and
  step-to-note paste really are still clipped to the bar. Screenshot: fresh `Xvfb :600` (`getdisplaygeometry`
  `2000 1400`, window `1960x1340`), fresh empty `/tmp/takka-guide-50-replayer`; `+` at 1898,94, `RE-PLAYER` picker row
  at 980,834 (the eight-kind picker re-centres, so the row moved up from the seven-kind 808), nine seconds, pointer
  parked at 1990,1390, `import -window` uncropped — `img/re-player-face.png` shows `RE-PLAYER 2` selected,
  `NO SAMPLE`, `START`, lit `REPITCH`/`RESTART`, `ADSR`/LFO boxes and `ROLL`, and was read back. `poly-roll.png` was
  retaken (same fresh recipe, `/tmp/takka-guide-50-poly`, `POLYSAMPLER` row at 980,642, the same chord clicks and
  four-cell drag) because its documented state includes the selected `C2` note and so now shows the `NOTE LEN` field
  reading `4`; its README row and the new phase-50 session note record the states and commands. `picker.png` was not
  retaken (not named in Task 9's screenshot list); its seven-row image now predates the eighth kind. Debug app PID
  killed by exact PID, `Xvfb :600` killed, `pgrep` shows only the pre-existing release instance. `./docs/guide/check.sh`
  green; `cargo test --workspace` (all ok), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt
  --check` green. No blockers.

- [x] Branch review — done (commit `review: refresh picker screenshot and save note`). The read-only branch review
  against the plan's Files/Interfaces found two items, both applied:
  (1) [major] `docs/guide/src/img/picker.png` still showed the seven-kind picker while `DeviceKind::ALL` has eight
  (RE-PLAYER last). Retaken through the README recipe on fresh `Xvfb :610 -screen 0 2000x1400x24` (`getdisplaygeometry`
  `2000 1400` before launch, window `1960x1340`), fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-50-picker`, `+`
  at 1898,94, pointer parked at 1990,1390, `import -window` uncropped; read back to confirm `ACID` `DRUMS` `SAMPLER`
  `POLYSAMPLER` `FM` `JUNO` `TX81Z` `RE-PLAYER` and `CLOSE` at 1960x1340. `img/README.md`'s `picker.png` row and the
  phase-50 session note record the retake, and `05-the-three-cards.md`'s picker sentence now names all eight kinds
  instead of five (it contradicted the image). `./docs/guide/check.sh` green. The debug app and `Xvfb :610` were killed
  by exact PID and `pgrep` confirmed only the pre-existing release instance (PID 2349649) remained.
  (2) [nit] The `SAVE_VERSION` 46 note in `rust/crates/acid-app/src/persist.rs` omitted the Task 7 `SavedTarget::RePlayer`
  variant; the note now names the `START`/`REPITCH`/`RESTART` learnable targets and says a v45 document opens with no
  re-player bindings. `SAVE_VERSION` and the save format unchanged. Gates: `cargo test --workspace` (all ok),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.

Record for each task: commit, tests/mutations run, review findings/rulings, and blockers.
