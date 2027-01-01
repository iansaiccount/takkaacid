# Song Key and FORCE KEY Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Add a song-wide 24-key Major/Minor picker left of the BPM and a per-device `RANDOM` box `KEY` toggle that
makes random generation and played notes follow the song key, replaces the scale picker with `FORCE NOW`, and highlights
in-key piano-roll rows.

**Architecture:** `acid-app/src/song_key.rs` owns the 25-stop key catalogue (`OFF` + 24 keys) and root-aware
`PitchSet` note snapping. `SongRuntime` carries the song key atomic shared by the rack, MIDI thread and panel;
`SharedState` carries the per-device `force_key` flag and exposes `snap_note` / `random_pitch_set`. Randomisers take a
`PitchSet`; `Notes` gains an origin table so mapped live notes release by their raw key; the RANDOM box and top band
draw the new controls; `SavedState.song_key` and `SavedRandom.force_key` persist under `SAVE_VERSION` 60.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide, Xvfb/xdotool/
ImageMagick for pictures.

**Spec:** [`docs/superpowers/specs/2027-01-01-song-key-and-force-key-design.md`](../../docs/superpowers/specs/2027-01-01-song-key-and-force-key-design.md)

## Global Constraints

- **Key catalogue order:** `SongKey::ALL` is 24 keys in root-chromatic order, Major then Minor per root:
  `C MAJ` (index 0, save byte 1), `C MIN` (1, byte 2), `C# MAJ` (2, byte 3), `C# MIN` (3, byte 4), …, `B MAJ`
  (22, byte 23), `B MIN` (23, byte 24). Picker/save byte `0` is `OFF`. Pin the byte numbers in tests.
- **Labels ASCII:** picker well shows `OFF` or `ROOT MODE` (`C MAJ`, `C# MIN`, …), caption `KEY`. RANDOM keys are
  `KEY` and `FORCE NOW`.
- **Control catalogue:** `RandomBoxControl::Key` is appended at index 8 and `RandomBoxControl::ForceNow` at index 9
  after `SwapReset`; no existing index moves. No shipped template edits. No `_` arm or `==` on a catalogue enum.
- **Scale-bearing faces only:** `KEY` and `FORCE NOW` exist on ACID, SAMPLER, POLYSAMPLER, FM, JUNIOR, TEXZY, CEAZY,
  CORGY and RE-PLAYER. DRUMS keeps `SWAP RESET` at heading spare index 0; CHOPPER has no `KEY`.
- **Mode key move:** on chord faces `POLY`/`MONO` moves from heading spare index 0 to index 1, immediately right of
  `KEY`; it stays on the same bottom line.
- **Save contract:** `SAVE_VERSION = 60`; `SavedState.song_key: u8` appended at the end with default 0; clamp to
  `0..=24`. `SavedRandom.force_key: bool` appended after `mono`, default false. Version-59 documents load with key
  `OFF` and force off.
- **No behaviour change with KEY off / key OFF:** random patterns use the device scale, played notes are unsnapped,
  scale picker stays; roll highlighting follows the song key regardless of `KEY` (`KEY` off leaves the sound unchanged,
  and key `OFF` leaves the roll unmarked), drums/chopper unaffected.
- **Audio path:** no allocation or lock on the audio path; `Notes` remains lock-free atomics; no new audio work.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; docs/picture task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete.
- **Branch:** `phase-75-song-key` from `main`. Every task commits on the branch.

## Review Focus

- **Root-aware snap is exact and deterministic:** for C Major, out-of-key C#, D#, F#, G#, A# snap to C, D, F, G, A
  (ties pick lower); for A Minor, A#, C#, D#, F#, G# snap to A, C, D, F, G; in-key notes stay unchanged; notes
  outside MIDI range snap without clamping away their register. (`song_key` unit tests, Task 1.)
- **Key changes while a note is held do not strand it:** press mapped C#->C under C Major, change the song key or turn
  KEY off while held, then send the raw C# note-off — the played note is released and the device goes silent.
  (Task 3 Notes/MIDI tests.)
- **KEY toggle does not snap merely by turning on:** toggling KEY on leaves the current pattern alone until FORCE NOW
  is clicked; FORCE NOW preserves timing, lengths, accents, slides, velocities and rests. (Task 2/6 tests.)
- **Song key persistence travels through all load paths:** save/load session, song load, rack recall leaves key alone,
  version-59 file opens Off/force false, version-60 round-trips a non-C key and force flag. (Task 1 tests.)
- **Top band and RANDOM box geometry at small/design/large:** deck → KEY picker → tempo → pattern order with no
  overlap, deck keys still readable, KEY button before mode and no overlap at 0.65×/1×/1.6×; old mode-key position
  tests updated deliberately. (Task 4/6 layout tests.)
- **Learnability works but stays out of templates:** `KEY` toggles and `FORCE NOW` triggers through CC/NOTE learn,
  resolve values and requests, and no template binds either; KEY picker is not learnable. (Task 5 tests.)

---

## Files and Interfaces

- Create `rust/crates/acid-app/src/song_key.rs` — `KeyMode`, `SongKey`, `PitchSet`, `snap_pattern`.
- Modify `rust/crates/acid-app/src/lib.rs` — `pub mod song_key;`.
- Modify `rust/crates/acid-app/src/song.rs` — `SongRuntime::song_key()/set_song_key()`, key atomic.
- Modify `rust/crates/acid-app/src/state.rs` — `SharedState::force_key` atomic and accessors, `song_key()`,
  `set_song_key()`, `force_key()`, `set_force_key()`, `force_key_active()`, `snap_note()`, `random_pitch_set()`;
  `Notes` origin table and mapped press/release.
- Modify `rust/crates/acid-app/src/device.rs` — `Rack::song_key()/set_song_key()`, load paths.
- Modify `rust/crates/acid-app/src/persist.rs` — `SavedState.song_key`, `SavedRandom.force_key`, `SAVE_VERSION = 60`,
  save/apply/sanitize plumbing.
- Modify `rust/crates/acid-core/src/pattern.rs` — `Pattern::mapped_pitches`.
- Modify `rust/crates/acid-app/src/ui/randomise.rs` — randomisers accept `impl Into<PitchSet>` and apply root/mode.
- Modify `rust/crates/acid-app/src/ui/actions.rs` — `roll_for`/`randomise_shared` use `random_pitch_set`; `force_now`.
- Modify `rust/crates/acid-app/src/repeat_random.rs` — `regenerate` uses `random_pitch_set`.
- Modify `rust/crates/acid-app/src/midi/message.rs` — mapped live/record note handling, origin release.
- Modify `rust/crates/acid-app/src/ui/mod.rs` — waiting-note and computer-keyboard mapping, preview mapping,
  matched release records.
- Modify `rust/crates/acid-app/src/ui/panel.rs` — `KEY_STEPPER_CELLS`, `KEY_WELL`, `key_stepper_cells`,
  `key_display_rect`, `tape_cells` right bound.
- Modify `rust/crates/acid-app/src/ui/tape.rs` — draw KEY picker, click writes song key, hover tip.
- Modify `rust/crates/acid-app/src/random_control.rs` — `RandomBoxControl::Key`, `ForceNow`, ALL length 10.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — target matches for Key/ForceNow, resolver/apply/toggle,
  `force_now_request`, `Requests.force_now`.
- Modify `rust/crates/acid-app/src/main.rs` — drain `force_now` request, `apply_force_now`.
- Modify `rust/crates/acid-app/src/ui/random_box.rs` — `key` rect, mode index 1, KEY toggle, FORCE NOW replacement.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — `Control::SongKey`, `RandomKey`, `ForceNow`; dynamic tips.
- Modify `rust/crates/acid-app/src/ui/roll.rs` — in-key gutter highlight.
- Tests: `rust/crates/acid-app/tests/song_key.rs` (new), `tests/song_key_live.rs` (new),
  `tests/force_key_live.rs` (new), plus existing `tests/persist.rs`, `tests/performance.rs`,
  `tests/random_box_live.rs`, `tests/repeat_random_live.rs`, `tests/tape_live.rs`, `tests/notice_live.rs`,
  `tests/keys_live.rs` where affected.
- Guide: modify `docs/guide/src/04-the-face.md`, `10-performance-row.md`, `20-reference.md`,
  `29-performance-templates.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`, `36-the-chopper.md`,
  `37-the-ceazy.md`, `38-the-corgy.md` (and any other page whose text names SCALE/RANDOM/roll), `check.sh`,
  `src/img/README.md`, and retake/add pictures whose faces changed.

Interfaces later tasks rely on:

```rust
// acid-app/src/song_key.rs
pub enum KeyMode { Major, Minor }
impl KeyMode {
    pub const ALL: [KeyMode; 2];
    pub fn index(self) -> usize;
    pub fn from_index(index: usize) -> KeyMode;
    pub fn label(self) -> &'static str; // "MAJ" | "MIN"
    pub fn scale(self) -> crate::ui::scale::Scale; // Major | Minor
}

pub struct SongKey { pub root: acid_core::pitch::Pitch, pub mode: KeyMode }
impl SongKey {
    /// C MAJ, C MIN, C# MAJ, ..., B MIN — 24 entries.
    pub const ALL: [SongKey; 24];
    pub fn index(self) -> usize;
    pub fn from_index(index: usize) -> SongKey;
    pub fn root_name(self) -> &'static str;
    pub fn label(self) -> String; // e.g. "C MAJ"
    pub fn picker_index(self) -> usize; // 1..=24
    pub fn from_picker_index(index: usize) -> Option<SongKey>; // 0 => None, >24 clamps
    pub fn from_byte(byte: u8) -> Option<SongKey>; // 0 => None, >24 clamps to last
    pub fn to_byte(key: Option<SongKey>) -> u8;
    pub fn contains(self, midi: i32) -> bool;
    pub fn snap_midi(self, midi: i32) -> i32;
}

pub struct PitchSet { /* root: u8, scale: Scale */ }
impl PitchSet {
    pub fn of_scale(scale: Scale) -> Self;
    pub fn of_key(key: SongKey) -> Self;
    pub fn root(self) -> u8;
    pub fn scale(self) -> Scale;
    pub fn member_count(self) -> usize;
    pub fn member(self, index: usize) -> u8; // pitch class 0..=11
    pub fn contains(self, midi: i32) -> bool;
    pub fn snap_midi(self, midi: i32) -> i32;
}
impl From<Scale> for PitchSet { fn from(scale: Scale) -> Self { Self::of_scale(scale) } }

pub fn snap_pattern(pattern: acid_core::pattern::Pattern, key: SongKey) -> acid_core::pattern::Pattern;

// acid-app/src/song.rs
impl SongRuntime {
    pub fn song_key(&self) -> Option<SongKey>;
    pub fn set_song_key(&self, key: Option<SongKey>);
}

// acid-app/src/device.rs
impl Rack {
    pub fn song_key(&self) -> Option<SongKey>;
    pub fn set_song_key(&self, key: Option<SongKey>);
}

// acid-app/src/state.rs
impl SharedState {
    pub fn song_key(&self) -> Option<SongKey>;
    pub fn set_song_key(&self, key: Option<SongKey>);
    pub fn force_key(&self) -> bool;
    pub fn set_force_key(&self, on: bool);
    pub fn force_key_active(&self) -> bool; // force_key && song_key().is_some()
    pub fn snap_note(&self, midi: u8) -> u8;
    pub fn random_pitch_set(&self) -> PitchSet;
}
impl Notes {
    pub fn press_mapped(&self, origin: u8, played: u8);
    pub fn press_with_velocity_mapped(&self, origin: u8, played: u8, velocity: u8);
    pub fn release_origin(&self, origin: u8) -> Option<u8>;
    pub fn played_for_origin(&self, origin: u8) -> Option<u8>;
}

// acid-app/src/ui/actions.rs
pub fn force_now(state: &mut PanelState, shared: &SharedState) -> bool;

// acid-app/src/ui/panel.rs
pub const KEY_STEPPER_CELLS: usize = 3;
pub fn key_stepper_cells(top: Rect) -> [Rect; KEY_STEPPER_CELLS]; // [down, well, up]
pub fn key_display_rect(top: Rect) -> Rect;
```

---

### Task 1: Song key catalogue, runtime state and save format

**Files:**
- Create: `rust/crates/acid-app/src/song_key.rs`, `rust/crates/acid-app/tests/song_key.rs`
- Modify: `rust/crates/acid-app/src/lib.rs`, `src/song.rs`, `src/device.rs`, `src/state.rs`, `src/persist.rs`
- Modify: `rust/crates/acid-app/tests/persist.rs` (version pin, SavedRandom literals, new migration test)

**Interfaces:**
- Produces all `song_key.rs` catalogue/state types and functions above except `snap_pattern` (Task 2 adds it);
  `SongRuntime::song_key/set_song_key`; `Rack::song_key/set_song_key`;
  `SharedState::force_key` atomic and accessors, `song_key/set_song_key/force_key_active/snap_note/random_pitch_set`;
  `SavedState.song_key`, `SavedRandom.force_key`; `SAVE_VERSION = 60`.
- Consumes: existing `Scale`, `Pitch`, `SongRuntime` and `SharedState` constructors.

- [ ] **Step 1: Write the failing catalogue/state/save tests.**
  - In `tests/song_key.rs`: assert `SongKey::ALL.len() == 24`; labels/root names ASCII and distinct; exact save-byte map
    (`OFF`=0, C MAJ=1, C MIN=2, C# MAJ=3, …, B MIN=24); `from_byte` clamps >24 to B MIN and maps 0 to `None`;
    `contains`/`snap_midi` for C Major (C, D, E, F, G, A, B in; C#->C, D#->D, F#->F, G#->G, A#->A; B#/C octave
    rollover correct) and A Minor (A..G natural; A#->A, C#->C, D#->D, F#->F, G#->G); out-of-range `-1`/`127` snap
    without clamping the register; `PitchSet::of_key(A Minor)` members are A,B,C,D,E,F,G pitch classes and
    `of_scale(Scale::Minor)` stays rooted on C.
  - In `src/state.rs` tests: `SharedState::new()` has song key `None`, `force_key()` false, `snap_note(61)==61`,
    `random_pitch_set() == PitchSet::of_scale(Scale::Chromatic)`; set song key C MAJ and `force_key(true)`:
    `snap_note(61)==60`, `snap_note(66)==65`, `random_pitch_set().root()==0` and scale Major; with force off
    `snap_note(61)==61`; a second standalone state is independent; `force_key_active()` false when key cleared while
    stored force remains true.
  - In `src/song.rs` tests: `SongRuntime::new().song_key()==None`; `set_song_key(Some(SongKey::ALL[7]))` reads back
    from a cloned Arc; `set_song_key(None)` clears.
  - In `tests/persist.rs`: update the pinned `SAVE_VERSION` test to 60 and assert `"version": 60`; add
    `a_version_59_document_loads_with_key_off_and_force_off` (serialize default, set version 59, remove `song_key` and
    `devices[0].random.force_key`, write/load, assert `song_key == 0`, `force_key == false`, version stamped 60); add
    `song_key_and_force_key_round_trip` (set `SavedState.song_key = 7`, `devices[0].random.force_key = true`, save and
    load, assert both; `Rack::from_saved` has `rack.song_key()==Some(SongKey::from_byte(7).unwrap())` and the device
    state reads force true); add `RackDocument` recall leaves the existing rack key untouched; add sanitize clamps
    `song_key = 255` to 24. Update every `SavedRandom { … }` literal in the test file with `force_key: false` or the
    intended value.
  - In `src/persist.rs` unit tests if any, update `SavedRandom::default()` expectations: `force_key == false`.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-app --test song_key --test persist song_key` — expect missing module/fields/version.

- [ ] **Step 3: Implement the key catalogue and shared state.**
  - Create `song_key.rs` with `KeyMode`, `SongKey`, `PitchSet`, `From<Scale>`, and unit tests covering order, labels,
    save bytes, snap tie/lower and root-aware `contains`; add `pub mod song_key;` to `lib.rs`. Make `SongKey::label`
    allocate `format!("{} {}", self.root_name(), self.mode.label())` (UI-thread use only).
  - `PitchSet::snap_midi`: compute current pitch class `midi.rem_euclid(12)`; if contained return `midi`; else search
    signed distance `-6..=6` in order preferring negative (lower) on equal distance, return `midi + delta` for the
    first delta whose pitch class is in members. `contains` tests pitch class membership.
  - `SongRuntime`: add `song_key: AtomicU8` initial 0; methods store `SongKey::to_byte`/read `SongKey::from_byte`.
  - `SharedState`: add `force_key: AtomicBool` initial false; methods; `snap_note` uses `force_key_active` +
    `song_key` and clamps to `0..=127`; `random_pitch_set` uses key when active else `PitchSet::of_scale(random_scale)`.
  - `Rack`: delegate `song_key`/`set_song_key` to `self.song_runtime`; set key in `Rack::from_saved` and
    `replace_from_saved`, leave it alone in `replace_devices_from`.

- [ ] **Step 4: Persist and repair the new fields.**
  - `SavedState`: append `#[serde(default)] pub song_key: u8` after `arrangement`; `Default` 0; `SAVE_VERSION = 60`
    with doc note; `sanitize` clamps `state.song_key = state.song_key.min(24)`.
  - `SavedRandom`: append `#[serde(default)] pub force_key: bool` after `mono`, default false; `saved_random` writes
    `shared.force_key()`, `apply_random` sets it; `sanitize_random` leaves bool alone.
  - `shared_to_saved` writes `SongKey::to_byte(shared.song_key())`; `rack_to_saved` writes
    `SongKey::to_byte(rack.song_key())`; `apply_saved` sets `shared.set_song_key(SongKey::from_byte(state.song_key))`.

- [ ] **Step 5: Run tests and gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Fix any `SavedRandom` literal the compiler flags.

- [ ] **Step 6: Commit.**
  `git add … && git commit -m "add song key catalogue and persistence"`

---

### Task 2: Root-aware randomisation and `FORCE NOW` pattern snap

**Files:**
- Modify: `rust/crates/acid-core/src/pattern.rs`, `rust/crates/acid-app/src/song_key.rs`,
  `src/ui/randomise.rs`, `src/ui/actions.rs`, `src/repeat_random.rs`
- Test: `rust/crates/acid-core/src/pattern.rs` tests, `src/ui/randomise.rs` tests,
  `tests/repeat_random_live.rs`, `tests/random_box_live.rs` where signatures/expectations are affected

**Interfaces:**
- Consumes: `PitchSet`, `SongKey`, `snap_pattern` from Task 1; `SharedState::random_pitch_set`, `song_key`,
  `force_key_active`.
- Produces: `Pattern::mapped_pitches(self, map: impl Fn(i32) -> i32) -> Self`;
  `randomise::{randomised, randomised_mono, randomised_chords}(..., set: impl Into<PitchSet>) -> Pattern`;
  `actions::force_now(state, shared) -> bool`; `song_key::snap_pattern` implemented.

- [ ] **Step 1: Write the failing tests.**
  - In `acid-core/src/pattern.rs` unit tests: a pattern with two steps (one in-range C3, one out-of-range high note) and
    two notes; `mapped_pitches(|midi| midi + 1)` shifts every step and note by one semitone, preserves `grid`, `on`,
    rests, accent/slide/velocity/length/start, and canonicalises `CHigh` to `C` in the next octave; identity map equals
    the original pattern.
  - In `randomise.rs` unit tests: for 24 seeds, `randomised(empty, seed, 1.0, PitchSet::of_key(key))` uses only pitch
    classes in that key for C Major, F# Minor and A Minor; `randomised_mono` in A Minor lands in 36..=59 and all note
    pitch classes in A Minor; `randomised_chords` in A Minor uses triads of A natural minor (root A, C, E etc. in
    range); `randomised(empty, 42, 0.75, Scale::Minor)` remains byte-identical to the pre-change result for the same
    seed (pin the expected pattern or a hash/note list before editing).
  - In `song_key.rs` unit tests: `snap_pattern` on a step pattern with an off rest and on notes snaps on notes and
    rest pitch consistently while preserving accent/slide/velocity/on/length; on a roll note pattern preserves
    start/length/velocity/accent and snaps every note (including held beyond bar); with C Major, C#/F#/A# map to
    C/F/A.
  - In `tests/repeat_random_live.rs`: a device with song key D Major and `force_key(true)` regenerating at a bar wrap
    uses D major pitch classes and ignores its stored scale; same device with force off uses the stored scale as before.
  - In `tests/random_box_live.rs` or actions tests: `actions::force_now` on a live step pattern with C Major changes
    C#/F#/A# and sets `state.dirty`, mirrors `state.pattern`, disarms CLEAR/cancels roll entry; calling again on the
    already-in-key pattern returns false and does not dirty; with song key Off returns false and leaves pattern alone.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-core pattern::tests && cargo test -p acid-app randomise::tests` — expect missing
  `mapped_pitches`/`PitchSet` signature/`force_now`.

- [ ] **Step 3: Implement pattern mapping and root-aware randomisers.**
  - `pattern.rs`: `mapped_pitches` maps every `Step` and every `Note`: `let mapped = map(step.midi()); let (pitch,
    octave_offset) = canonical_pair(mapped - i32::from(crate::pitch::ROOT_MIDI));` keeping all other fields.
  - `song_key.rs`: `snap_pattern(pattern, key) = pattern.mapped_pitches(|midi| key.snap_midi(midi))`.
  - `randomise.rs`: change `randomised`, `randomised_mono`, `randomised_chords` param to
    `scale: impl Into<PitchSet>` and `let set = scale.into();`. Use `set.member_count()/set.member(i)` for pitch
    classes in `randomised` and `randomised_mono`; in `randomised_chords` use `let harmony = set.scale()
    .harmony_members(); let base = 36 + i32::from(set.root());` and keep the existing triad/voicing/inversion search.
    Update doc comments to say `PitchSet` root; existing callers passing `Scale` compile through `From<Scale>`.
  - `actions.rs`: `roll_for` takes `PitchSet`; `randomise_shared` passes `shared.random_pitch_set()`; `force_now`
    calls `snap_pattern`, returns false when key off/unchanged; on change publishes via `shared.set_pattern`, mirrors
    `state.pattern`, clamps `selected`, disarms clear, cancels step entry, sets dirty true.
  - `repeat_random.rs`: `regenerate` passes `state.random_pitch_set()` to `randomised`, `randomised_chords`,
    `randomised_mono`.

- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.

- [ ] **Step 5: Commit.**
  `git add … && git commit -m "make randomisation root-aware and add force now"`

---

### Task 3: Snapped played notes and origin release

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`, `src/midi/message.rs`, `src/ui/mod.rs`
- Create: `rust/crates/acid-app/tests/force_key_live.rs`
- Test: `src/state.rs` Notes tests, `src/midi/message.rs` tests

**Interfaces:**
- Consumes: `SharedState::snap_note`, `force_key_active`, `song_key`, `Notes` origin table.
- Produces: `Notes::press_mapped`, `press_with_velocity_mapped`, `release_origin`, `played_for_origin`;
  mapped live notes/records/waiting edits/preview; raw origin retained in `HeldKey` and step/roll release sources.

- [ ] **Step 1: Write the failing tests.**
  - `state.rs` Notes tests: `press_mapped(61, 60)` then `release(61)` clears the held note and `iter()` is empty;
    `played_for_origin(61)==Some(60)`; `last()`/`iter()` report the played note 60 while held; `release(60)` does not
    release an origin 61 slot; duplicate played press is ignored, release_all clears origins.
  - `midi/message.rs` tests: with `state` sharing a song key C Major and `force_key(true)`, `handle(NoteOn{note:61,
    vel:100})` holds played note 60 (velocity/accent preserved) and pushes record event note 60; `handle(NoteOff{note:
    61})` releases it even if the song key is changed to D Major or `set_force_key(false)` between on and off, and
    records the played note 60; with force off, note 61 stays 61.
  - `tests/force_key_live.rs`:
    * computer keyboard audition with C Major + KEY on: press `W` (C#) plays the C note (assert via `shared.notes`
      and/or audio note set), release `W` releases it; switch `force_key(false)` and `W` plays C#.
    * mono step entry (Acid/Sampler): press `W` in STEP mode writes C (not C#); roll step entry on a roll face with KEY
      on writes the snapped note and releasing the raw key still commits the chord; MIDI waiting note 61 drained by
      `draw_panel` writes snapped C.
    * changing song key or toggling KEY off while a mapped key/note is held releases cleanly on release.
    * drums GM note step and CHOPPER slice step/roll are not snapped.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-app --test force_key_live` — expect missing `press_mapped`/snapping.

- [ ] **Step 3: Implement `Notes` origins and MIDI mapping.**
  - `state.rs`: add `origins: [AtomicU8; NOTE_SLOTS]` init `NO_NOTE`; `press_packed(origin, played, packed)` stores
    both and duplicate-checks played; add mapped press methods and release_origin/played_for_origin; `release` clears
    by origin; `release_all` clears origins; `iter/last/velocity/accent/slot_of` continue to use played note.
  - `midi/message.rs::handle`: note-on computes `played = state.snap_note(note)`, `press_with_velocity_mapped(note,
    played, velocity)`, pushes waiting raw `note` and record event `played`; note-off reads `played =
    state.notes.played_for_origin(note).unwrap_or_else(|| state.snap_note(note))`, calls `notes.release(note)`,
    pushes waiting release raw `note`, record event `played`.

- [ ] **Step 4: Map panel input paths.**
  - `ui/mod.rs` waiting-note drain: roll faces call `roll::step_press(..., Midi(waiting.note),
    shared.snap_note(waiting.note), Some(waiting.velocity))`; Acid/Sampler use `edit::from_midi_note(shared
    .snap_note(waiting.note))` before `selection::place_note`; Drums unchanged.
  - `play_computer_keys`: editing mono path computes `raw = keys::key_midi(pitch, octave)`, `mapped =
    shared.snap_note(raw)`, then `edit::from_midi_note(mapped)` for `place_note`; roll editing passes `mapped` to
    `roll::step_press` with `StepSource::Key(key)`; chain/selected auditions call `press_mapped(raw, mapped)` and
    store `raw` in `HeldKey`; record events use mapped note; `release_held_note` reads committed played note via
    `played_for_origin(raw)` before `notes.release(raw)` and records that played note.
  - `play_preview`/`play_preview_midi`: `let played = shared.snap_note(midi); shared.notes.press_mapped(midi,
    played);` keeping raw `midi` in `preview_note` so release works.

- [ ] **Step 5: Run tests and gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.

- [ ] **Step 6: Commit.**
  `git add … && git commit -m "snap played notes to the song key"`

---

### Task 4: Top-band KEY picker

**Files:**
- Modify: `rust/crates/acid-app/src/ui/panel.rs`, `src/ui/tape.rs`, `src/ui/tips.rs`
- Create: `rust/crates/acid-app/tests/song_key_live.rs`
- Modify: `rust/crates/acid-app/tests/notice_live.rs` (corridor exclusion list includes key display)

**Interfaces:**
- Consumes: `SongKey` catalogue, `SharedState::song_key/set_song_key`, `arrow_selector::paint_arrow/paint_well`.
- Produces: `panel::{KEY_STEPPER_CELLS, key_stepper_cells, key_display_rect}`; `KEY_WELL = 0.10`; `tips::Control::SongKey`
  (title `SONG KEY`, not learnable); key picker arrows/well drawn by `tape::draw`; `tape_cells` right bound uses
  `key_stepper_cells(top)[0].left() - theme::GAP * 2.0`.

- [ ] **Step 1: Write failing layout and picker tests.**
  - In `panel.rs` tests: extend `the_tape_and_its_neighbours_share_the_top_strip_in_order` (or a new test) to assert
    for 500×340, design, 1600×1040: `name.right() <= tape[0].left()`, `tape[last].right() <= key[0].left()`,
    `key[2].right() <= stepper[0].left()`, `stepper[2].right() <= pattern.left()`, all key cells contained in top and
    non-overlapping; `key_stepper_cells(top) == [down, key_display_rect(top), up]`; key well has positive width; design
    deck keys still `> top.height()*0.36` and gap <= 10.
  - In `tips.rs` test: `Control::SongKey.tip().title == "SONG KEY"`, text ASCII, mentions `OFF` and 24 / Major/Minor.
  - In `tests/song_key_live.rs`: fresh panel/shared; click key picker up arrow (`key_stepper_cells(top)[2].center()`)
    moves `shared.song_key()` from `None` to `Some(SongKey::ALL[0])` (C MAJ), `panel.dirty == true`; repeated up steps
    through order; down from OFF stays OFF; up from B MIN stays B MIN; painted frame contains `"OFF"`, `"KEY"` caption
    and then `"C MAJ"`; clicking does not produce a transport request; key picker is not a learn target (LEARN choosing
    click does not pick anything and does not change key).
  - Update `notice_live.rs` tests that loop over top-band rects to include `panel::key_stepper_cells(l.top)` pieces /
    `key_display_rect`.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-app --test song_key_live` and `cargo test -p acid-app ui::panel::tests` — expect
  missing functions/order assertions.

- [ ] **Step 3: Implement top-band geometry and drawing.**
  - `panel.rs`: add constants/functions as in Interfaces; compute key stepper right of? — specifically to the left of
    tempo: `right = tempo_stepper_cells(top)[0].left() - theme::GAP`, `well` right-aligned there with width
    `top.width() * KEY_WELL`, arrows `half = (top.height()*0.5).max(1.0)` stacked left of the well with `theme::GAP`;
    make `tape_cells` right use `key_stepper_cells(top)[0].left() - theme::GAP * 2.0`.
  - `tips.rs`: add `SongKey => Tip { title: "SONG KEY", what: "The song's key: OFF, or one of 24 Major/Minor keys rooted on C through B. A set key highlights its notes in the piano roll and is available to the RANDOM box's KEY toggle.", shortcut: None }`.
  - `tape.rs::draw`: after the tempo stepper loop, draw key picker:
    * interact with ids `tape-key-down`, `tape-key-up`, paint arrows with `arrow_selector::paint_arrow`;
      hover `tips::hover(&response, state.help(), tips::Control::SongKey)`.
    * On click compute current picker index (`current.map(SongKey::picker_index).unwrap_or(0)`), apply ±1 clamped
      `0..=24`, `shared.set_song_key(SongKey::from_picker_index(next))`, `state.dirty = true`.
    * Interact display with id `tape-key-display`, hover tip, paint `arrow_selector::paint_well(painter, well,
      &value, arrow_selector::value_ink(current.is_some(), p), "KEY", scale, p)` where value is `OFF` or
      `key.label()`.
    * No learn outline/pick; returns no `transport::Request`.

- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo test -p acid-app --test song_key_live --test notice_live --test tape_live` then full nextest,
  clippy, fmt.

- [ ] **Step 5: Commit.**
  `git add … && git commit -m "add top-band song key picker"`

---

### Task 5: Learnable RANDOM `KEY` and `FORCE NOW` targets

**Files:**
- Modify: `rust/crates/acid-app/src/random_control.rs`, `src/midi/performance.rs`, `src/main.rs`
- Test: `rust/crates/acid-app/tests/performance.rs`, `src/midi/performance.rs` tests, `src/main.rs` tests

**Interfaces:**
- Produces: `RandomBoxControl::Key` (index 8, label `KEY`, Toggle, takes_pickup false) and
  `RandomBoxControl::ForceNow` (index 9, label `FORCE NOW`, Trigger, takes_pickup false); `Requests.force_now:
  Option<DeviceScope>`; `PerformanceState::force_now_request`; `main::apply_force_now(rack, panel, index)`.
- Consumes: `SharedState::force_key/force_key_active/set_force_key/song_key`, `snap_pattern`.

- [ ] **Step 1: Write failing performance/request tests.**
  - `random_control.rs` tests: `ALL.len() == 10`; existing indices 0..=7 unchanged; `Key == 8`, `ForceNow == 9`;
    labels unique and `["KEY", "FORCE NOW"]` included; `from_index(usize::MAX) == ForceNow`.
  - `tests/performance.rs`: extend the RandomBox target table assertions with `(Key, Toggle, false, "KEY")` and
    `(ForceNow, Trigger, false, "FORCE NOW")`; all labels distinct; section Pattern; device scope. Extend
    `random_box_targets_learn_from_cc_and_note_and_drive_their_device`: set song key C MAJ on the rack/shared; map CC
    to `Key`, first press toggles `force_key` on (with key set), second off; with song key cleared a further press
    leaves `force_key` unchanged; note press triggers toggles on press only. Map `ForceNow`, press requests
    `take_requests().force_now == Some(DeviceScope::Device(number))`, release does not; second press requests again.
    `no_shipped_template_binds_a_random_box_control` stays green.
  - `main.rs` tests (near `randomise_requests_roll_the_bound_device...`): `apply_force_now` on an unselected second
    device with key C MAJ snaps its live pattern, leaves panel pattern mirror alone, does not dirty unless requested?
    (dirty true); selected device mirrors and cancels roll entry; key OFF leaves pattern unchanged.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-app --test performance random_box` — expect new variants missing.

- [ ] **Step 3: Add catalogue variants and update every exhaustive match.**
  - `random_control.rs`: append variants and ALL entries; update doc comment "ten controls"; labels; tests.
  - `midi/performance.rs`: add `force_now: Option<DeviceScope>` to `Requests`, `force_now_request: AtomicUsize` to
    `PerformanceState` initialised `REQ_NONE`, swap/drain it. Update every `RandomBoxControl` match:
    * `selector_len`: Key/ForceNow => 1.
    * `kind`: Key => Toggle; ForceNow => Trigger.
    * `takes_pickup`: both false.
    * `flat_value`/`resolve_value`: Key => `shared.force_key_active()` as 0/1; ForceNow => None.
    * `apply_value`: no-op for both.
    * `selector_zone`/`selector_len`/`apply_selector_index`: no-op for both.
    * `apply_button`: `Key` does nothing when `shared.song_key().is_none()`; when a song key is set, toggles
      `shared.set_force_key(!shared.force_key())`; `ForceNow` calls
      `PerformanceState::request_scope(&state.force_now_request, device)`.
    * update all other written-out matches (value/kind/pickup/device scope, labels etc.) the compiler lists.
  - `main.rs`: in `drain_requests` handle `requests.force_now` with `request_device_index` + `apply_force_now`;
    implement `apply_force_now` mirroring `apply_randomise` but using `rack.song_key()` + `snap_pattern` and early
    return when key Off or pattern unchanged.

- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo test -p acid-app --test performance random_box` then full nextest/clippy/fmt.

- [ ] **Step 5: Commit.**
  `git add … && git commit -m "add learnable KEY and FORCE NOW targets"`

---

### Task 6: RANDOM box `KEY` toggle and `FORCE NOW` key

**Files:**
- Modify: `rust/crates/acid-app/src/ui/random_box.rs`, `src/ui/tips.rs`
- Modify: `rust/crates/acid-app/tests/random_box_live.rs` (layout/mode position + new KEY/FORCE NOW tests)
- Test: `rust/crates/acid-app/tests/perform_live.rs` / `tests/performance.rs` if learn-target UI checks need updating

**Interfaces:**
- Consumes: `RandomBoxControl::{Key, ForceNow}` targets (Task 5), `actions::force_now` (Task 2), `SharedState`
  accessors (Task 1), `tips::Control::{RandomKey, ForceNow}`.
- Produces: `RandomBoxLayout.key: Rect` (heading spare index 0 on scale-bearing faces); `mode` at index 1 on chord
  faces; drawn `KEY` toggle and `FORCE NOW` key in `scale_picker` rect when active; dynamic
  `tips::force_key_tip(active, key_available)` and `tips::force_now_tip(kind)`; updated random tips mention KEY.

- [ ] **Step 1: Write failing layout/face/learn tests.**
  - `random_box_live.rs` layout test: for scale-bearing kinds `b.key` is heading spare index 0, same size as LFO
    spare, inside heading/outer, bottom-aligned with NOW; `mode` (when present) is spare index 1 immediately right of
    `b.key` (`mode.left == key.right + gap`, non-overlapping); DRUMS `b.key == NOTHING` and `swap_reset` stays index 0;
    CHOPPER `b.key == NOTHING`.
  - Live face tests in `random_box_live.rs` (fresh Acid/Polysampler/PolySampler):
    * with song key `None`, `KEY` is painted disabled/dim and a click leaves `shared.force_key()==false` and panel
      clean; hover tip mentions choosing KEY; in LEARN choosing clicking it still picks `RandomBoxControl::Key`.
    * set song key C MAJ; click `b.key` center: `force_key == true`, `panel.dirty == true`, frame paints `"FORCE NOW"`
      and does not paint the current scale name, clicking `b.scale_picker.center()` then snaps current pattern into C
      major (e.g. set a pattern with C# and assert C) and cancels/clears stale state; `FORCE NOW` is learnable as
      `RandomBoxControl::ForceNow` while LEARN choosing.
    * click `b.key` again: `force_key == false`, scale picker returns, scale still has its stored value and steps it
      once; frame paints scale name again.
    * key cleared while `force_key` stored true: `force_key_active` false, scale picker returns and works, `KEY`
      painted unlit/disabled; setting key again restores FORCE NOW without another click.
    * KEY toggle does not snap existing pattern on click; only FORCE NOW does.
    * With key `None` or `force_key=false`, `NOW`/`REPEAT RANDOM` behaviour and painted scale unchanged.
  - If `perform_live.rs` asserts `RANDOM` learn targets or highlights and layout rects, update expected lists to
    include `RandomBoxControl::Key`/`ForceNow` and the new `b.key`/shifted `b.mode`.

- [ ] **Step 2: Run failing tests.**
  `cd rust && cargo test -p acid-app --test random_box_live` — expect missing field/targets/controls.

- [ ] **Step 3: Implement layout and drawing.**
  - `random_box.rs` `RandomBoxLayout`: add `pub key: Rect`; compute `scale_bearing = match kind { Drums |
    Chopper => false, all others => true }`; `key = scale_bearing ? spare index 0 : NOTHING`; `mode` uses spare index
    1 when `random_chords()`; `swap_reset` stays spare index 0 on Drums. Update doc comment.
  - Draw helpers:
    * `draw_force_key(state, shared, ui, b.key, s, p)`: target = `RandomBoxControl::Key.learn_target(device)`;
      interact id `"random-force-key"`; if `shared.song_key().is_none()` paint `boxed::paint_key_disabled(... "KEY")`
      and tooltip not key-available; otherwise paint `boxed::paint_key(... "KEY", shared.force_key(), ...)`; use
      dynamic tooltip; handle learn outline/pick; on click if learning pick, else if the song key is available toggle
      `shared.set_force_key(!shared.force_key())` and `state.dirty=true`.
    * In scale cell branch: if `shared.force_key_active()` call `draw_force_now_key(state, shared, ui, b.scale_picker,
      s, p)` else `draw_scale_picker(...)`. `draw_force_now_key` uses `controls::switch_key_tip` with id
      `"force-now"`, label `"FORCE NOW"`, lit false, `tips::Control::ForceNow`, target
      `RandomBoxControl::ForceNow.learn_target(device)`, tip `tips::force_now_tip(kind)`; on click learning pick,
      else `actions::force_now(state, shared)`.
  - `tips.rs`: add `Control::RandomKey` (title `KEY`, what describes when available and that it replaces SCALE with
    FORCE NOW), `Control::ForceNow` (title `FORCE NOW`); add dynamic `force_key_tip(active: bool, key_available: bool)`
    and `force_now_tip(kind: DeviceKind)`; update `random_now_tip`/`repeat_random_tip` wording to allow "SCALE (or
    the song KEY while KEY is on)" while keeping existing test substrings (`SCALE`, `step`, `chord`, etc.). Add test
    for tips ASCII/titles.

- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo test -p acid-app --test random_box_live --test repeat_random_live --test perform_live` then full
  nextest/clippy/fmt.

- [ ] **Step 5: Commit.**
  `git add … && git commit -m "add KEY toggle and FORCE NOW to the RANDOM box"`

---

### Task 7: Piano-roll in-key highlight

**Files:**
- Modify: `rust/crates/acid-app/src/ui/roll.rs`
- Test: `rust/crates/acid-app/tests/song_key_live.rs` (append roll highlight tests) or roll unit tests

**Interfaces:**
- Consumes: `SharedState::song_key`, `SongKey::contains`.
- Produces: in-key row marker + gutter label accent in full-keyboard roll; no change for key OFF or CHOPPER slices.

- [ ] **Step 1: Write failing highlight tests.**
  - In `tests/song_key_live.rs` (Polysampler face with roll open): paint frame with song key `None`; find gutter label
    text shapes for the 24 visible rows and assert no label uses palette `led_accent` and no key marker rect is painted
    in the gutter. Set song key C MAJ and paint: rows C, D, E, F, G, A, B use `led_accent` gutter labels / marker rects;
    out-of-key rows (C#, D#, F#, G#, A#) keep `silkscreen`/`silkscreen_dim`; set key A MIN: A/B/C/D/E/F/G are marked and
    sharps are not. Turn song key OFF: frame returns to unmarked. With CHOPPER roll open and key set, slice rows are not
    marked.

- [ ] **Step 2: Run failing test.**
  `cd rust && cargo test -p acid-app --test song_key_live roll` — expect unmarked rows.

- [ ] **Step 3: Implement highlight.**
  In `roll::draw` row loop, read `let song_key = shared.song_key();` before the loop; compute `let in_key =
  range.limits.is_none() && song_key.is_some_and(|key| key.contains(midi));`; label colour `if in_key { p.led_accent }
  else if black { p.silkscreen_dim } else { p.silkscreen }`; when in_key draw a narrow `p.led_accent` marker rect inside
  the left edge of `gutter_row` (e.g. 2*s wide, 1*s vertical inset). Do not change grid row shading.

- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.

- [ ] **Step 5: Commit.**
  `git add … && git commit -m "highlight in-key piano roll rows"`

---

### Task 8: Guide and pictures

**Files:**
- Modify: `docs/guide/src/04-the-face.md`, `10-performance-row.md`, `20-reference.md`,
  `29-performance-templates.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`, `36-the-chopper.md`,
  `37-the-ceazy.md`, `38-the-corgy.md` and any other page that describes top-band/BPM/RANDOM `SCALE`/roll
  highlighting
- Modify: `docs/guide/check.sh`, `docs/guide/src/img/README.md`
- Add/retake: pictures whose visible face changed (at least `top-strip.png`, `first-sound.png`, one face showing
  `KEY`/`FORCE NOW` and the roll in-key highlight, plus every face screenshot whose top strip or RANDOM box would
  contradict the book; if a picture is not retaken, record why it is still truthful in `img/README.md`)

**Interfaces:**
- Consumes all code tasks; no code changes expected except any guide-linked fact test updates.

- [ ] **Step 1: Update the prose.**
  - `04-the-face.md`: document top-band order `DATA -> deck -> KEY -> BPM -> pattern`, KEY picker `OFF` + 24
    Major/Minor keys, `KEY` bottom-left in RANDOM before `POLY`/`MONO`, `FORCE NOW` replacing `SCALE` while KEY on,
    scale replacement/greyed state, KEY disabled when song key OFF.
  - `10-performance-row.md`: document `KEY` toggle and `FORCE NOW`, scale replacement, key-driven RANDOM and played
    notes; mode key moved one spare right; drums/chopper unaffected.
  - `29-performance-templates.md`: add `KEY` toggle and `FORCE NOW` trigger learnable device-scoped RANDOM targets,
    no template additions; state key picker itself is face-only.
  - Page-by-page: update sampler/poly/ceazy/corgy/chopper/RANDOM/roll descriptions and `20-reference.md` control
    tables where SCALE/RANDOM/top-band/roll are listed; ensure CHOPPER and DRUMS pages say there is no KEY there.
  - **Non-musician harmonic workflow:** `10-performance-row.md` carries a prominent, plain-language section
    "Harmonic tracks without music theory" (cross-referenced from `04-the-face.md`) walking through: choose a `KEY`
    (C Major = bright, A Minor = dark) left of BPM; turn `KEY` on in RANDOM; press `POLY` `NOW` or `REPEAT RANDOM`
    to generate in-key chord progressions/notes; use `FORCE NOW` to snap an existing pattern; see in-key notes
    highlighted in the roll; turn `KEY` off to return to the scale picker. State that drums/CHOPPER are unaffected.
    Add pinned facts for this section to `check.sh`.
  - Add pinned facts to `check.sh` (e.g. top band KEY picker, 24 Major/Minor keys, FORCE NOW replacement, roll
    highlight, KEY before POLY/MONO) and remove any pinned fact the new face contradicts.

- [ ] **Step 2: Take pictures.**
  - Follow `docs/guide/src/img/README.md` and AGENTS screenshot recipe exactly: fresh `Xvfb` display, verify
    `xdotool getdisplaygeometry` >= 2000 1400 and window 1960x1340, fresh `TAKKA_ACID_DATA_DIR`, park pointer, kill
    exact PIDs. Use layout rects for click coordinates, not guesses. Capture: top strip with KEY picker (e.g. retake
    `top-strip.png`), a face with a song key set and `KEY` on showing `FORCE NOW` (new `song-key.png` or retaken face),
    roll with in-key highlighting (new/retaken), and retake any other full-face screenshots whose top strip/RANDOM box
    changed. Update `img/README.md` rows with state and exact command sequence.

- [ ] **Step 3: Run guide check and gates.**
  `./docs/guide/check.sh` from repo root; `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Check `pgrep -x takka-acid` prints
  nothing and no Xvfb started by the task remains.

- [ ] **Step 4: Commit.**
  `git add … && git commit -m "document song key and FORCE KEY"`

---

### Task 9: Final gates and branch review

**Files:** no planned files; fix findings from review on this branch.

**Interfaces:** consumes all tasks; produces merge-ready branch.

- [ ] **Step 1: Run full gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`; `pgrep -x takka-acid` empty. Record exact command results in
  `## Progress`.

- [ ] **Step 2: Dispatch a fresh-context read-only reviewer subagent.**
  Give it the branch diff against `main`, the design doc and this plan's Files/Interfaces/Global Constraints/Review
  Focus; it reads only and reports findings (does not edit). It checks scope, project conventions (no `_` arms, no
  stale duplicated mappings, no glyphs, no audio-path allocation/lock, save contract, learnability/templates), and
  untested gaps.

- [ ] **Step 3: Act on findings.**
  Fix actionable findings yourself, re-run gates, record what was found and done in `## Progress`; stop only for a
  decision only the player can make. Commit findings fixes.

- [ ] **Step 4: Update `## Progress` and commit.**
  Write final progress summary (tasks, commits, gate results, review verdict) and commit it on the branch. Do not push
  or open a PR until the player asks / branch review is complete per AGENTS.

---

## Progress

- [x] Task 1 — complete (commits 269f1d77..a5967797, review clean; minor notes recorded)
- [x] Task 2 — complete (commits 7d7ce288..e9642c32, review clean; minor notes recorded)
- [x] Task 3 — complete (commits e9642c32..90cabab6, review clean; minor notes recorded)
- [x] Task 4 — complete (commits 09cd8704..5039f7f3, review clean; minor notes recorded)
- [x] Task 5 — complete (commits fe159931..f1ef3585, review clean after fix round 1; minor notes recorded)
- [x] Task 6 — complete (commit 1c21dfc7, gates green; RANDOM box KEY/FORCE NOW layout, drawing, dynamic tips and live tests; learn_highlight_live outline count updated for KEY)
- [x] Task 7 — complete (commits 7ad0921a..fbf62fc9, review clean; minor notes recorded)
- [x] Task 8 — complete (commits 9c17802e..fdc06414, review clean after fix round 1; minor notes recorded)
- [ ] Task 9 — final fix wave applied: Important 1 (`Pattern::mapped_pitches` leaves canonical trailing rests above `len()`) and Minors 1-7 (FORCE NOW doc wording + D-major dirty tests, `snap_note` edge snap, `Control` tips consolidated, locked-chain mapped press/release live test, img README picture drive, disabled KEY cursor, unified `force_now_tip`, plan constraint wording); gates green (`nextest` 3528 passed/1 skipped, `clippy` clean, `fmt` clean, `docs/guide/check.sh` ok); awaiting scoped re-review
