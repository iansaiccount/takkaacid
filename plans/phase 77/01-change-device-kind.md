# Change a device's kind Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Add a `TYPE` row to the device card that changes a rack slot's device kind in place, preserving identity and
all compatible patterns (converting step patterns to notes for roll synths), warning before incompatible patterns are
cleared, and remove the card's mute key while moving `REMOVE` beside `DUPLICATE`.

**Architecture:** `DeviceKind` gains one pattern-language mapping (`PatternLanguage`, folded from the existing
`RollFace`) and a per-pattern transfer rule; `Pattern::notes_from_steps` converts steps to notes. `Rack::change_kind`
rebuilds the slot through `SavedDevice` with a `persist` helper that carries only sound state both kinds use and resets
the old kind's halves, then publishes a fresh `SharedState` so the mixer rebuilds its machine. The device card mirrors
name/route/scheme/kind/pattern count, paints a `TYPE` row and kind list with a warning confirmation, and `main` drains
`Request::SetKind` and owns the notice, dirty flags and undo clearing.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide, Xvfb/xdotool/
ImageMagick for any approved screenshot retake.

**Spec:** [`docs/superpowers/specs/2027-01-01-change-device-kind-design.md`](../../docs/superpowers/specs/2027-01-01-change-device-kind-design.md)

## Global Constraints

- **Pattern languages:** one enum `PatternLanguage::{Steps, Notes, Slices, Hits}` (renamed from `RollFace`, `Chords`
  becomes `Notes`; keep `PerformanceTarget::RollFace` untouched). Mapping is one full `match` on `DeviceKind`:
  `Acid | Sampler => Steps`; `PolySampler | Fm | Junior | Texzy | RePlayer | Ceazy | Corgy => Notes`;
  `Chopper => Slices`; `Drums => Hits`. No `_` arm on a catalogue enum.
- **Per-pattern transfer:** `PatternTransfer::{Keep, FromSteps, Clear}`: equal languages → `Keep`; `Steps` → `Notes` →
  `FromSteps`; everything else → `Clear`. Non-empty for the source language means any `on` step anywhere in the steps
  table including held steps (`Steps`), a live note (`Notes`/`Slices`), or any hit bit (`Hits`). Empty transfers as
  `Pattern::empty_in(grid)`; `Clear` turns non-empty into `Pattern::empty_in(grid)` and marks it lost. `FromSteps` runs
  `Pattern::notes_from_steps()` and keeps the steps half verbatim; conversion never warns.
- **Warning wording:** `kind_change_warning(target, lost)` returns
  `CHANGING TO <KIND> CLEARS N PATTERNS` (singular `PATTERN` when N is 1). Confirmation keys are exactly `CANCEL` and
  `CHANGE`. The warning count covers non-empty bank slots **and** that device's owned song clips, matching the
  `Rack::change_kind` report.
- **Notice wording:** `kind_change_notice(name, to, change)` returns `changed <name> to <KIND>`, then `; N pattern(s)
  cleared` when `lost > 0` and `; N pattern(s) converted` when `converted > 0`, singular for one.
- **Sound state across a change:** always carry identity (number, name, scheme, inputs), mix, muted, shuffle, random
  settings and bank current selection; carry the seven tone dials only when both kinds have a tone stage; both LFOs only
  when both kinds have LFOs; amp envelope only when both kinds have one; sampler half's patch/zone/stretch/quality only
  when both kinds have patches; reset `kit`, FM/Junior/Texzy/Ceazy/Corgy/RePlayer/Chopper halves, and `repeat_random`
  when either kind is `Chopper`, to defaults. Preserve solo membership across the fresh state.
- **Card text and keys:** no `MUTE OFF` or `MUTE ON` on the device card; `TYPE` row caption and key shows the current kind
  name; bottom key row is `DUPLICATE`, then `REMOVE` immediately beside it, with `CLOSE` at the card's right end. Card
  rows stay inside the card with no overlap and captions fit at 0.65x, 1x and 1.6x. Keep `Request::ClickMute` and
  `tips::Control::DeviceMute` for the strip/mixer.
- **No save-format or audio-path change:** no `SAVE_VERSION` bump; the change reaches the audio thread only through
  `Rack::publish`'s `ArcSwap`; no allocation or lock on the audio path; `TYPE` is not a MIDI-learn target or template
  binding.
- **Undo safety:** the `SetKind` drain cancels song edit/record pass and clears both song-edit undo history and the
  record undo controller, so no snapshot restores old-language patterns.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete.
- **Screenshots:** do not retake any guide picture without the player's approval; record the answer in `## Progress`.
- **Branch:** `phase-77-change-device-kind` from `main` (design doc already committed at `64bb20cf`). Every task commits
  on the branch.

## Review Focus

- **Changing an unselected card or a non-selected device:** the request carries the card's index; only the selected
  device's face resets, and the card stays open on that device with its new kind mirrored; the other devices are
  untouched.
- **The audio thread hears the new machine:** after `change_kind` the bus holds a new `SharedState` Arc with the new
  `kind`, and a running mixer rebuilds that slot rather than rendering the old engine.
- **No hidden data or undo resurrection:** source-language-empty patterns clear to `empty_in(grid)` dropping stale
  other-half data; held steps count as content; changing away and back never resurrects an old kind's patch/kit; a
  song-edit or record undo cannot restore old-language patterns after a kind change.
- **Warnings cover every loss:** non-empty bank patterns, owned song clips, kept/cleared clip envelopes and linked bank
  clips all follow the same language rule, and an incompatible target warns with the exact total before applying.
- **Card geometry and copy at small scale:** the TYPE row and single key row fit inside the card at 0.65x/1x/1.6x with
  `REMOVE` beside `DUPLICATE` and no overlap, no card mute text appears, and the kind list/confirmation panel, labels
  and warning sentence fit at every scale.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/device.rs` — rename `RollFace` → `PatternLanguage` (`Chords` → `Notes`), rename
  `DeviceKind::roll_face` → `pattern_language`, update `random_chords`; add `has_amp_env`, `pattern_transfer`,
  `pattern_has_content`, `transfer_pattern`, `nonempty_patterns`, `PatternTransfer`, `TransferredPattern`, `KindChange`,
  `ChangeKindError`, `kind_change_notice`, `Rack::change_kind` (and in Task 2 `Request::SetKind(usize, DeviceKind)`).
- Modify `rust/crates/acid-app/src/ui/actions.rs`, `rust/crates/acid-app/src/ui/tips.rs`,
  `rust/crates/acid-app/src/repeat_random.rs` — update `RollFace`/`roll_face`/`Chords` uses to the renamed
  `PatternLanguage`/`pattern_language`/`Notes` (do not touch `PerformanceTarget::RollFace`).
- Modify `rust/crates/acid-app/src/persist.rs` — add `pub fn change_saved_kind(saved: SavedDevice, from: DeviceKind,
  to: DeviceKind) -> SavedDevice` implementing the sound-state carry/reset rules; update `saved_amp_env` to use
  `DeviceKind::has_amp_env`.
- Modify `rust/crates/acid-app/src/song_edit.rs` — add `pub fn clear_history(&mut self)` clearing the undo stack.
- Add `rust/crates/acid-app/tests/kind_change.rs` — rack/persist-focused tests for language transfer, identity, sound
  carry/reset, patterns, clip envelopes, owned/linked song clips, solo, bus publish and round-trip residue.
- Modify `rust/crates/acid-app/src/ui/device_card.rs` — `Card` gains `nonempty_patterns`, `kinds: KindList`,
  `kind_from`, `patterns_from`, `offer` resets kind-list state; `Rows` drops `mute`, gains `kind`; move `remove` to
  bottom row beside `duplicate`; paint `TYPE` key/list/confirmation; remove card mute key and helpers; add public
  `KindRows`, `kind_rows`, `KindConfirmRows`, `kind_confirm_rows`, `kind_change_warning`. Add
  `Request::SetKind(usize, DeviceKind)` in `device.rs` in this task together with its `main` arm.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — add `Control::DeviceKind` (`TYPE`) through the `catalogue!` list.
- Modify `rust/crates/acid-app/src/ui/dispatch.rs` — Escape clears pending kind warning, then closes kind list, then
  theme list, then card.
- Modify `rust/crates/acid-app/src/main.rs` — refresh card `kind_from`/`patterns_from` while open; handle
  `Request::SetKind(index, kind)` (cancel song edit/draft/record, clear song-edit and record undo, change kind, dirty
  session/song sync, notice, reset selected face if needed, keep card on same device/index).
- Modify `rust/crates/acid-app/tests/device_card_live.rs` — remove card mute tests, update hover/layout click tests,
  add TYPE list, conversion/no-warning, incompatible warning confirm/cancel/change, empty bank, Escape order, tooltip,
  list/confirmation fit at scales.
- Modify `rust/crates/acid-app/tests/duplicate_live.rs` — update geometry test for one key row (`DUPLICATE`, `REMOVE`,
  `CLOSE`) with no `mute` row and caption fit.
- Modify `rust/crates/acid-app/tests/mixer.rs` — add kind-change rebuild/render coverage if practical using the public
  `Rack`/`Mixer` harness.
- Modify `docs/guide/src/19-a-devices-card.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/24-the-mixer.md`,
  `docs/guide/check.sh`, and picture rows in `docs/guide/src/img/README.md` only if a picture is retaken with approval.

Interfaces later tasks rely on:

```rust
// acid-app/src/device.rs
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PatternLanguage { Steps, Notes, Slices, Hits }

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PatternTransfer { Keep, FromSteps, Clear }

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct TransferredPattern { pub pattern: Pattern, pub converted: bool, pub lost: bool }

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct KindChange { pub lost: usize, pub converted: usize }

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChangeKindError { NoSuchDevice }

impl DeviceKind {
    pub fn pattern_language(self) -> PatternLanguage;
    pub fn random_chords(self) -> bool;
    pub fn has_amp_env(self) -> bool;
    pub fn pattern_transfer(self, to: DeviceKind) -> PatternTransfer;
    pub fn pattern_has_content(self, pattern: &Pattern) -> bool;
}
pub fn transfer_pattern(pattern: Pattern, from: DeviceKind, to: DeviceKind) -> TransferredPattern;
pub fn nonempty_patterns(bank: &PatternBank, kind: DeviceKind) -> usize;
pub fn kind_change_notice(name: &str, kind: DeviceKind, change: KindChange) -> String;
impl Rack {
    pub fn change_kind(&mut self, index: usize, to: DeviceKind) -> Result<KindChange, ChangeKindError>;
    /// Non-empty bank patterns plus owned song clips for this device, in its own language.
    pub fn pattern_content_count(&self, index: usize) -> usize;
}
pub enum Request { /* existing ... added in Task 2 */ SetKind(usize, DeviceKind) }

// acid-app/src/persist.rs
pub fn change_saved_kind(saved: SavedDevice, from: DeviceKind, to: DeviceKind) -> SavedDevice;

// acid-app/src/song_edit.rs
impl SongEdit { pub fn clear_history(&mut self); }

// acid-app/src/ui/device_card.rs
#[derive(Clone, Debug, Default)]
pub struct KindList { pub open: bool, pub top: usize, pub pending: Option<DeviceKind> }
impl Card {
    pub fn kind_from(&mut self, kind: DeviceKind);
    pub fn patterns_from(&mut self, nonempty: usize);
}
pub struct Rows { /* existing minus mute */ pub kind: Rect }
pub struct KindRows { pub list: Rect, pub rows: Vec<Rect>, pub top: usize }
pub fn kind_rows(rows: &Rows, panel: Rect, s: f32, top: usize) -> KindRows;
pub struct KindConfirmRows { pub panel: Rect, pub cancel: Rect, pub change: Rect }
pub fn kind_confirm_rows(rows: &Rows, panel: Rect, s: f32) -> KindConfirmRows;
pub fn kind_change_warning(target: DeviceKind, lost: usize) -> String;

// acid-app/src/ui/tips.rs
pub enum Control { /* existing ... */ DeviceKind }
```

## What is wrong today

A device's card can rename it, route it, recolour it, duplicate or remove it, and mute it — but it cannot change which
machine the slot is. `SharedState::kind` is fixed at construction and the mixer builds a slot's machine from it, so
changing kind requires a fresh state and publish; today the only path is add a new device, copy patterns by hand and
remove the old one, losing the slot identity and leaving old patterns behind if the words differ. The card also still
shows `MUTE OFF` / `MUTE ON` although mute is on the strip cell and mixer strip.

## The design

- **Language/conversion core:** rename the existing `RollFace` partition to `PatternLanguage` (`Steps, Notes, Slices,
  Hits`); `DeviceKind::pattern_language` is the single mapping. `transfer_pattern` keeps same-language patterns, converts
  `Steps` → `Notes` with `notes_from_steps` (retaining the step half), clears incompatible non-empty patterns to
  `empty_in(grid)`, and turns source-language-empty patterns into `empty_in(grid)` (so stale other-half data cannot
  surface). `pattern_has_content` checks all stored steps/notes/hits according to the source language.
- **Rack change:** `Rack::change_kind` captures the device through `saved_device_from` (live pattern merged into current
  slot), transfers the bank and the device's owned song clips, drops clip/owned-clip envelopes for cleared slots, runs
  `persist::change_saved_kind` to carry only shared sound state and reset old kind halves, builds the new device through
  `device_from_saved`, restores solo membership, and calls `sync_transport`/`sync_solo`/`publish`. Returns
  `KindChange { lost, converted }` counting bank patterns plus owned song clips.
- **Card:** `Card` mirrors kind and non-empty pattern count (bank + owned song clips via
  `Rack::pattern_content_count`); `Rows` adds a `TYPE` row below `NAME`, drops `mute`, and puts `remove` beside
  `duplicate` on the single bottom key row. `TYPE` opens a kind list over the card. Choosing a same-language or
  convertible kind, or any kind with zero non-empty patterns, sends `Request::SetKind(index, kind)` and closes.
  Choosing a kind that `Clear`s a non-empty bank opens a confirmation panel with the exact warning sentence and
  `CANCEL`/`CHANGE`; only `CHANGE` sends the request. Escape order: pending warning → kind list → theme list → card;
  any other card key clears the pending warning without sending.
- **Main/tips:** drain `Request::SetKind`, cancel/open-bar/record/undo state, change the rack slot, mark dirty/song sync,
  notice the outcome, refresh the card mirror, and keep the card open on the same device. `TYPE` carries
  `tips::Control::DeviceKind`; `MUTE OFF`/`MUTE ON` disappears only from the card.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `device::tests::the_pattern_languages_cover_every_kind_pair` | Full 11×11 transfer matrix: Keep same language, FromSteps Steps→Notes, Clear all other differing pairs |
| `device::tests::transferring_a_pattern_keeps_or_converts_or_clears_it` | Keep verbatim; `notes_from_steps` notes/steps/grid; Clear non-empty→empty_in(grid); stale hidden half dropped; held steps count non-empty; empty all languages |
| `persist` kind-carry tests | Tone/LFO/amp-env/patch family carry rules, old halves reset, round-trip does not resurrect; volume/mix/name/scheme/inputs stay |
| `kind_change.rs` rack tests | Selected/unselected index, name/number/scheme/inputs/mix/mute/solo preserved; new `SharedState` Arc/kind published; all patterns converted/cleared; live current-slot pattern kept; clip envelopes; owned/linked song clips; `KindChange` counts equal `pattern_content_count` for Clear targets (bank + owned clips); same-kind no-op; missing index error; notice wording singular/plural |
| `mixer.rs` kind-change test | A running mixer renders the new kind's machine after `Rack::change_kind` (or bus new Arc/kind if rendering harness is impractical, recorded) |
| `device_card_live` TYPE/warning tests | TYPE opens list, compatible/convertible/empty bank sends `SetKind` with no warning; incompatible shows exact warning/count, first row click sends nothing, `CANCEL` clears with no request, `CHANGE` sends one request; `kind_change_warning` singular/plural; Escape order; type tooltip; cards no `MUTE OFF`/`MUTE ON` |
| `device_card_live` + `duplicate_live` geometry | TYPE row, `DUPLICATE`/`REMOVE`/`CLOSE` single row inside card at 0.65x/1x/1.6x, no overlap, `REMOVE` immediately right of `DUPLICATE`; kind list and confirm panel/keys/labels/warning fit |
| Guide `./docs/guide/check.sh` | Page 19/20/24 describe TYPE, conversion/warning, card without mute and moved REMOVE; pinned facts pass; photo row updated only with approval |

## Task list

1. **Pattern language, saved-kind carry and rack change.** Rename `RollFace`/`roll_face`/`Chords` to
   `PatternLanguage`/`pattern_language`/`Notes` across its users (keeping `PerformanceTarget::RollFace`); add
   `has_amp_env`, `PatternTransfer`, `TransferredPattern`, `transfer_pattern`, `pattern_has_content`,
   `nonempty_patterns`, `KindChange`, `ChangeKindError`, `kind_change_notice`, `Rack::change_kind` and
   `Rack::pattern_content_count` in `device.rs`; add `persist::change_saved_kind` and use `has_amp_env`; add
   `SongEdit::clear_history`; add unit/persist/rack/mixer tests in the owning files and `tests/kind_change.rs`. Run
   the three cargo gates and commit. **Green commit.**
2. **Device card TYPE row, warning confirmation and bottom key row.** Add `Request::SetKind(usize, DeviceKind)` in
   `device.rs` with its `main` arm; add `KindList`, `nonempty_patterns`,
   `kind_from`, `patterns_from`; add `kind` rect in `Rows`, remove `mute`, move `remove` beside `duplicate`; paint TYPE
   key and kind list/confirmation with public geometry/warning helpers; remove card mute key and helpers; add
   `tips::Control::DeviceKind`; update `dispatch::escape`; refresh card mirrors (using `Rack::pattern_content_count`)
   and drain `Request::SetKind` in `main` with undo clearing/notice. Update existing
   `device_card_live`/`duplicate_live` tests and add new live tests for list/warning/conversion/empty/escape/tooltip/
   fit. Run the three cargo gates and commit. **Green commit.**
3. **Guide wording, pinned facts and pictures.** Update `docs/guide/src/19-a-devices-card.md`,
   `docs/guide/src/20-reference.md`, `docs/guide/src/24-the-mixer.md`; pin TYPE/warning/card mute/REMOVE facts in
   `docs/guide/check.sh`; ask the player before retaking `img/device-card.png` / `img/theme-list.png` (and any other
   affected picture) and update `img/README.md` only if approved. Run `./docs/guide/check.sh`. Commit. **Green
   commit.**
4. **Final gates, branch review and PR.** Run full cargo gates and `./docs/guide/check.sh`; dispatch a fresh read-only
   reviewer subagent on the strong tier with this plan's Files/Interfaces/Global Constraints/Review Focus and the
   branch diff against `main`; apply findings, re-run gates, record results in `## Progress`, push the branch and open
   the PR against `main` (do not merge). Commit. **Green commit.**

## Non-goals

- No inverse notes → steps conversion; no conversion between drums/chopper and other languages.
- No save-format, patch/kit document, or audio-path change; no new MIDI-learn target or template binding.
- No undo stack for kind change and no automatic device renaming.
- No preservation of old kind-specific patch/kit/sample halves into unrelated kinds.
- No screenshot retake without the player's approval.

## Progress

- [x] Design approved and committed at `64bb20cf` (sound-state carry rules, PatternLanguage fold, steps→notes conversion,
  undo clearing, warning/confirmation copy).
- [x] Task 1 — `RollFace`/`roll_face`/`Chords` renamed to `PatternLanguage`/`pattern_language`/`Notes` across
  `ui/actions.rs`, `ui/tips.rs`, `repeat_random.rs` and `tests/devices_live.rs` (keeping `PerformanceTarget::RollFace`);
  `device.rs` gains `has_amp_env`, `pattern_transfer`, `pattern_has_content`, `transfer_pattern`, `nonempty_patterns`,
  `PatternTransfer`, `TransferredPattern`, `KindChange`, `ChangeKindError`, `kind_change_notice`,
  `Rack::change_kind` and `Rack::pattern_content_count`; `persist.rs` gains `change_saved_kind` and uses `has_amp_env`;
  `SongEdit::clear_history` added. Tests: `device::tests::{the_pattern_languages_cover_every_kind_pair,
  transferring_a_pattern_keeps_or_converts_or_clears_it, kind_change_notice_wordings_are_exact}`;
  `tests/kind_change.rs` (8 tests: identity/mix/mute/selection, unselected/missing/same-kind, bank keep/convert/clear
  and count match, live current-slot merge, bank + owned clip envelopes, owned/linked song clips, solo, sound carry and
  no-resurrection); `tests/persist.rs` (3 `change_saved_kind_*` tests, the owning persist test file — `persist.rs` has
  no inline test module); `tests/song_edit.rs::clear_history_drops_every_undo_snapshot_and_leaves_the_arrangement_alone`;
  `tests/mixer.rs::changing_a_devices_kind_rebuilds_its_machine_for_the_new_kind` (practical through the public
  `Mixer`, not deferred). Clip/owned-clip envelopes drop on cleared (`lost`) patterns and carry on kept/converted ones.
  Gates: `cargo nextest run --workspace` 3570 passed/1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. Commit `b78ff6e2`.
- [x] Task 2 — device card `TYPE` row, kind list, warning confirmation and single bottom key row. `device.rs` gains
  `Request::SetKind(usize, DeviceKind)` with its exhaustive `main` arm; `main` refreshes `Card::kind_from` and
  `Card::patterns_from(rack.pattern_content_count(index))` every frame while the card is open, and the `SetKind` drain
  cancels the draft, flushes/cancels song edit on the old kind, resets record undo, clears song-edit history, calls
  `Rack::change_kind`, marks session/song dirty, clears `bank_file`, resets the selected face through `switched_device`
  and notices via `kind_change_notice`, leaving the card open on the same index. `device_card.rs` adds `KindList`,
  `KindRows`/`kind_rows`, `KindConfirmRows`/`kind_confirm_rows`, `kind_change_warning`, `Card::kind_from`,
  `Card::patterns_from`, `Rows::kind`, removes `Rows::mute` and card mute helpers, and paints the `TYPE` key/list
  (current kind dotted, theme-list styling, capped/scroll window) plus `CANCEL`/`CHANGE` warning confirmation;
  compatible/same-language/convertible/empty-bank picks send directly, incompatible non-empty picks warn with the exact
  sentence, `CANCEL` returns to the list, Escape order is pending → kind list → theme list → card, opening one list
  closes the other and clears pending, and any other card key/shield click clears pending without sending. Bottom key
  row is `DUPLICATE`, `REMOVE` beside it, `CLOSE` right-aligned; the painted face height is unchanged while
  `card_rect`'s room is one row taller, so the card's centre anchor sits 12*s higher (matching the approved
  screenshots). `tips.rs` adds `Control::DeviceKind` (`TYPE`); `dispatch::escape` order updated. Tests: updated
  `tests/device_card_live.rs` (mute tests removed, TYPE/list/current/convertible/empty/warning-confirm-cancel-change/
  warning wording/escape/outside-click/pending-cleared/tooltip/no-MUTE-text/fit at 0.65x–1.6x) and
  `tests/duplicate_live.rs` (one key row, no mute, caption fit, TYPE caption fit); updated `device_card` unit tests.
  Gates: `cargo nextest run --workspace` 3580 passed/1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. Commit `999783b7`.
- [x] Task 3 — guide wording, pinned facts and approval-gated pictures. The player explicitly approved retaking
  `docs/guide/src/img/device-card.png` and `docs/guide/src/img/theme-list.png` (recorded here); no other guide picture
  showed the old card, so none other was retaken. Updated `docs/guide/src/19-a-devices-card.md` (`TYPE` row and kind
  list, pattern-language carry/convert/clear including `notes_from_steps`, warning `CHANGING TO <KIND> CLEARS N PATTERNS`
  with `CANCEL`/`CHANGE`, notice/rename/no-undo wording, no card mute key with mute left on the strip cell and mixer
  strip, `REMOVE` beside `DUPLICATE`), `docs/guide/src/20-reference.md` (device-card summary, `TYPE`, warning row, no
  card `MUTE OFF`/`MUTE ON`, mixer strip mute row kept), `docs/guide/src/24-the-mixer.md` (strip mute no longer tied to
  the card), and `docs/guide/src/05-the-three-cards.md` (card summary lists kind and duplication, not mute).
  `docs/guide/check.sh` pins the phase-77 facts and guards the old card mute row, old page-24 sentence and old page-05
  phrase; the old card-mute chain pin now pins the strip-cell/mixer-strip wording. Retook both approved pictures on
  fresh `Xvfb :907` (`getdisplaygeometry` `2000 1400`, window `1960x1340`) with fresh empty
  `/tmp/takka-guide-77-card`, click geometry from a throwaway `examples/print_rects.rs` (`COLOUR` at 866,744 on the
  two-port card), pointer parked at 1990,1390, uncropped `import -window`; updated the `docs/guide/src/img/README.md`
  session note and both image rows. The debug app and `Xvfb :907` were killed by exact PID; `pgrep -x takka-acid` and
  `pgrep -a Xvfb` printed nothing. Gates: `./docs/guide/check.sh` passed (`guide: ok`); `cargo nextest run --workspace`
  3580 passed/1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
  Commit `900ee6d0`.
- [x] Task 4 — branch review findings on tip `f0016d3f`, all applied in `88165bde`:
  - Finding 1 (Important, SetKind drain untested): extracted the `Request::SetKind` arm's body into free
    `apply_set_kind` in `main.rs` (same free-helper pattern as `apply_performance_requests`/`store_eco`), taking `&mut
    Rack`, `&mut PanelState`, `&mut SongEdit`, `&mut record::Controller`, `&mut SongSync`, the patch draft and
    pending-pattern map, index and kind; it still cancels any patch draft, flushes/cancels song edit, resets record
    undo, clears song-edit history, changes kind, marks session/song dirty, spends the bank file, resets the selected
    face and notices the change. Added `main.rs` tests: `set_kind_clears_undo_converts_patterns_marks_dirty_and_notices`
    (undo depth 0, record undo unavailable, step pattern converted to one note retaining steps, panel dirty, bank file
    spent, exact `kind_change_notice` text not naming old kind, song sync dirty even on a same-kind no-op so a
    republish cannot hide a dropped `mark_dirty`) and
    `set_kind_on_an_unselected_device_leaves_selection_and_face_alone` (selection, editor step, pattern id/Arc, focus
    device and open card untouched).
  - Finding 2 (Important, duplicate amp-envelope list): `persist.rs::sanitize_devices` now asks `DeviceKind::has_amp_env`
    instead of its own kind match.
  - Finding 3 (Minor, tests): added live tests `a_kind_pick_carries_the_cards_index_not_the_strips_selection` (card
    on device 1 while strip selects 0 emits `Request::SetKind(1, Sampler)`) and
    `opening_the_colour_list_clears_the_kind_list_and_its_pending_warning`. Ruling/note: an open kind list's shield
    absorbs the first COLOUR click (closing the list and pending), so the test pins that two-click flow and also pins
    the COLOUR click handler clearing a pending warning when it opens the theme list directly; no card UX changed.
  - Finding 4 (Minor, card_rect wording): corrected the `card_rect` comment, spec and Task 2 text to say the painted face
    height is unchanged while `card_rect`'s room is one row taller (anchor 12*s higher); no formula change and no
    screenshot retake.
  - Finding 5 (Minor, duplicate guide guard): removed the duplicate
    `gone 'and the same one the device card shows'` from `docs/guide/check.sh`.
  - Finding 6 (Minor, per-frame clone): `Rack::pattern_content_count` now reads `device.state.pattern()` for the
    current bank slot and `device.bank.get(slot)` for the rest instead of cloning the whole bank.
  Gates: `cargo nextest run --workspace` 3584 passed/1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. Commit `88165bde`.
- [x] Task 4 — final verification after the review fixes (tip `90031803`): `cargo nextest run --workspace` 3584 passed/1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` `guide: ok`; `pgrep -x takka-acid` and `pgrep -a Xvfb` printed nothing. Strong-tier read-only reviewer found no Critical issues; the two Important findings (untested `SetKind` drain wiring, duplicate amp-envelope mapping) and four Minor findings were all applied in `88165bde` and recorded above. PR open against `main`: https://github.com/iansaiccount/takkaacid/pull/126 (no merge).
