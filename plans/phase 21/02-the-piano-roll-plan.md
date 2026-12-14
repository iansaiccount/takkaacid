# The Piano Roll and the PolySampler — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** add a `POLYSAMPLER` device kind with a piano roll and whole-cell note lengths, keep the monophonic `SAMPLER`,
and split the sampler engine into one shared sound/patch/LFO base with separate mono and poly pattern playback layers.

**Architecture:** `acid-core::pattern` gains a fixed `Note` table, `Step.length` and note helpers/serde on the shared
`Pattern`; `Sequencer`'s `Performer` receives the sounding step index and pattern; `SamplerMachine` becomes the shared
voice/patch/LFO/tone base with keyboard-vs-sequence token ownership, `MonoPlayer` and `PolyPlayer` are the separate
playback layers for `Sampler` and `PolySampler`. `acid-app` adds the fourth `DeviceKind`, codec/version bumps, a
`Machine::PolySampler` renderer path, and a `ui/roll.rs` piano roll in a `ROLL` face mode; the mono sampler's step row
gets a sideways-drag length.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (`eframe`/`egui` 0.37, `cpal`, `midir`, `serde`, `rfd`),
`cargo test`/`clippy`/`fmt`, mdBook.

**Spec:** `plans/phase 21/01-the-piano-roll.md`. Read it first; its builder-check settlements are part of the spec.

**Base:** `main` at `6bac5ba`; work on branch `phase-21-the-piano-roll` (design commits `0558d74` + `c88742f`).

## Global Constraints

- **No allocation or lock on the audio path.** `Pattern` stays `Copy` with `[Option<Note>; MAX_NOTES]`; `MonoPlayer`,
  `PolyPlayer` and the base use fixed arrays and tokens; `tests/no_alloc.rs` gains a PolySampler window and stays green.
- **Save-file contract.** `SAVE_VERSION` 23 → 24; `Step.length` defaults to 1 and is omitted when 1; `Pattern.notes` is
  omitted when empty; old v23 documents open with no notes and length 1; pinned bytes/fixtures regenerate deliberately;
  `clipboard::VERSION` 2 → 3 and a v2 clipboard is refused.
- **Whole grid cells only.** No fractional/sub-step lengths, no poly `slide`, no velocity drag editor (velocity comes
  from MIDI/step entry, default 127; accent is Shift+click).
- **One catalogue per control, no `_` arms.** `DeviceKind` gains `PolySampler` with `ALL` in picker order and
  `has_kit`/`has_patch`/`has_roll` written out; `Switch::Roll` is shown only where `has_roll()` is true; every match over
  a catalogue enum is exhaustive; no `==` on a catalogue enum; no hand-kept positional list.
- **One mapping per question.** Note conversion lives in `Pattern::notes_from_steps`; note geometry/hit testing in
  `ui/roll.rs`; velocity conversion in `velocity_to_gain`; note-duration countdown in each player once; the shared
  sampler sound/patch/LFO/tone/keys code exists once in `SamplerMachine`.
- **The face never reads disk**; the patch card, edit card and draft/preview flow use `has_patch` for both sampler kinds.
- **No font glyphs; ASCII only**; note names come from `edit::pitch_name`'s fixed table; every new pointer control has a
  `tips::Control`.
- **Tests through the panel**: roll/face behaviour is tested through `draw_panel` in `tests/*_live.rs`; pure geometry
  and rules are tested beside their modules; no private helper is the only proof of a gesture.
- **AGENTS traps:** believe `cargo check -p acid-app --all-targets` over a stale language-server finding; re-read anchors
  after any formatter/rewrite. Finish with one writer (no parallel cargo in this workspace).
- **Gates, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **A length-1 slide or a length-1 note changing today's sampler.** Tasks 1 and 3 — a length-1 slide still glides and
   takes the slide step's length; length 1 without slide releases at the next boundary; existing sampler/acid/drum tests
   stay green and a pre-24 mono pattern serialises byte-identically.
2. **A transposed-out-of-range note lost on save/reload or made audible.** Tasks 1 and 5 — an out-of-range note stays
   stored and silent, transposes back audible, round-trips through serde, and the roll does not draw it in range.
3. **Keyboard keys and sequence notes cutting each other, or stealing losing a token.** Tasks 3 and 4 — `held()`/
   `is_held()` are keyboard-only; a sequence release cannot cut a held key; same-pitch poly notes get separate voices;
   a full pool may steal any voice but a token releases only its own.
4. **Grid narrowing, pattern swap mid-bar, or `REVERSE` cutting/hiding held notes.** Tasks 1, 4 and 9 — notes starting
   outside a narrower grid are held and skipped, restored on widening; bar clipping ends a note at the bar; reverse
   starts notes in reverse order and plays lengths forward; a mid-bar pattern swap keeps an active note's countdown.
5. **A roll gesture clamped wrongly, writing to the wrong note, or losing a drag on ids.** Tasks 6 and 7 — click adds
   at the clicked row/column; move clamps start/length/pitch inside the bar/range; right edge resizes 1..=cells left;
   double-click deletes; wheel clamps; selection cannot survive a removed note; note ids are stable.
6. **Step entry writing invisible notes or Shift+click conflict.** Task 7 — a PolySampler writes steps only while
   `ROLL` is open; outside the roll the queue is drained silently; Shift+click toggles accent in the roll; `STEP` walks
   the selected column.
7. **Sideways step drag stealing pitch or changing Acid.** Task 8 — axis lock; vertical drag still pitches; Shift+drag
   remains fine pitch; Acid's step row ignores sideways length; a rest cannot gain a length; length clamps to the bar.
8. **A PolySampler missing a patch or a patch/rate reload, or `no_alloc` regressing.** Task 5 — `has_patch` covers
   `Sampler | PolySampler`; `fill_if_silent`, rate republish, edit card guard and demo conversion work; `Machine::
   PolySampler` uses `SamplerSurface`; `no_alloc` window passes.
9. **Old saves/banks/clipboard breaking, or a PolySampler losing its notes on a document round trip.** Task 5 —
   v23 JSON opens empty/length 1; a v24 song/rack/bank round-trips kind, notes, lengths and `SavedSampler`; v2 clipboard
   is refused; pinned fixtures move deliberately.
10. **The roll or the `ROLL` key breaking the 0.65× layout or shifting shared switches on other faces.** Task 6 —
    `roll_area` fills the five middle bands; 24 rows are >10 px at 0.65×; `ROLL` exists only on a PolySampler; other
    faces' eight switches keep their rects; `MIX`/`ROLL` alternate.

## File Structure

- **Core pattern/clock:** `rust/crates/acid-core/src/pattern.rs` (Note table, Step.length, helpers, serde);
  `rust/crates/acid-core/src/sequencer.rs` (`Performer::step` signature); `rust/crates/acid-core/src/voice.rs` and
  `drums.rs` (signature only).
- **Core sampler:** `rust/crates/acid-core/src/sampler.rs` (`SamplerMachine` base, `MonoPlayer`, `PolyPlayer`,
  `Sampler`, `PolySampler`); new `rust/crates/acid-core/tests/poly_sampler.rs`.
- **App wiring:** `rust/crates/acid-app/src/device.rs` (fourth kind, starter); `state.rs` (note mutators);
  `persist.rs` (version 24 + fixtures); `clipboard.rs` (version 3); `audio/renderer.rs` (`Machine::PolySampler`,
  `SamplerSurface`); `main.rs` and `demo_render.rs` (demo/rate/patch paths); `sampler_patches.rs` if needed.
- **App face:** new `rust/crates/acid-app/src/ui/roll.rs` (geometry/hit/draw/preview/gestures); `ui/layout.rs`
  (`roll_area`); `ui/switches.rs` (`Switch::Roll`, shown/cell per kind); `ui/tips.rs` (`Roll`); `ui/mod.rs`
  (face swap, per-device roll state, waiting-note entry); `ui/face.rs` (preview, mono step-length gesture);
  `ui/edit.rs` (step drag axis/length helpers); `ui/dispatch.rs` (roll keys, paste conversion);
  `ui/randomise.rs` (`randomised_notes`); `ui/row_perform.rs`, `ui/row_transport.rs`, `ui/clear.rs`,
  `ui/sampler_panel.rs`, `ui/banks.rs`, `ui/device_card.rs`.
- **Tests:** `acid-core/tests/{pattern,sequencer,sampler,poly_sampler}.rs`; `acid-app/tests/{poly_sampler_live,
  sampler_live,persist,clipboard,renderer,mixer,no_alloc,devices_live,device_card_live,grid_live,panel_layout}.rs`
  plus updated switch/face call sites; unit tests in `ui/roll.rs`, `main.rs`, `state.rs`, `clipboard.rs`.
- **Book:** new `docs/guide/src/27-the-poly-sampler.md`; `SUMMARY.md`, pages `08`, `10`, `12`, `19`, `20`, `21`, `23`,
  `26`, `check.sh`, `EAR_TESTING.md`, `img/README.md`, `img/picker.png`, `img/poly-face.png`, `img/poly-roll.png`.

---

### Task 1: The pattern's note table and step lengths

**Files:**
- Modify: `rust/crates/acid-core/src/pattern.rs`
- Test: `rust/crates/acid-core/tests/pattern.rs`

**Interfaces:**
- `pub const MAX_NOTES: usize = 128;` and `pub const DEFAULT_STEP_LENGTH: u8 = 1;` exported from `acid_core::pattern`.
- `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub struct Note { pub start: u8, pub length: u8, pub pitch: Pitch,
  pub octave_offset: i8, pub velocity: u8, pub accent: bool }` with methods `new(pitch, octave_offset, velocity,
  accent, start, length)`, `midi(self) -> i32`, `audible(self) -> bool`, `end(self) -> u8`, `transposed(self, i8) -> Note`.
- `Step` gains `pub length: u8`, default `DEFAULT_STEP_LENGTH`; serde skips it when 1 and defaults a missing field to 1;
  `Step::note`/`Step::rest` use 1; `Step::transposed` and flag toggles preserve it.
- `Pattern` gains `pub notes: [Option<Note>; MAX_NOTES]`; methods `notes(&self) -> impl Iterator<Item = &Note>`,
  `note_count`, `add_note(&mut self, Note) -> Option<usize>`, `set_note(&mut self, usize, Option<Note>)`,
  `remove_note(&mut self, usize)`, `held_notes_beyond(&self, Grid) -> usize`,
  `notes_from_steps(self) -> Pattern`.
- Note normaliser: live slot requires `start < PATTERN_SLOTS`, `1 <= length <= PATTERN_SLOTS - start`, `velocity <= 127`,
  canonical `(Pitch, octave_offset)`; pitch is **not** required to be audible; invalid slots dropped, > `MAX_NOTES`
  truncated. `PatternFile` writes `notes: Vec<Note>` skipped when empty and reads a missing field as empty.
- `Pattern::with_grid` keeps notes; `Pattern::transposed` transposes notes with `Note::transposed`; `notes()` yields
  live notes regardless of current grid (playback filters `start >= len()`).

**Steps:**
- [x] **Step 1: Write the failing tests** in `tests/pattern.rs`:
```rust
#[test]
fn a_step_length_round_trips_and_defaults_to_one() {
    // length 2 serialises "length":2; a JSON step without length reads 1; a length-1 step omits the field.
}
#[test]
fn a_pre_24_pattern_reads_without_notes_or_length() {
    // JSON {grid, steps:[…]} → Pattern with no notes and every step length 1; reserialising is byte-identical.
}
#[test]
fn a_note_table_round_trips_and_skips_when_empty() {
    // a pattern with two notes serialises a notes list and loads equal; an empty note table writes no notes key.
}
#[test]
fn malformed_notes_are_normalised_to_the_bar() {
    // start 40/length 1 dropped; length 0 dropped; start 30/length 8 clamps to length 2; velocity 200 → 127;
    // CHigh folds to C next octave; 129 input notes truncate to MAX_NOTES.
}
#[test]
fn notes_are_held_by_a_narrower_grid_and_return_when_widened() {
    // a note at start 20 in a 1/32 bar survives with_grid(1/16) in `notes`, held_notes_beyond(1/16) == 1;
    // widening to 1/32 reports 0 held.
}
#[test]
fn transposing_a_pattern_moves_its_notes() {
    // transposed(1) moves pitch C2 → C#2 and preserves start, length, velocity and accent.
}
#[test]
fn an_out_of_range_note_is_kept_silent_and_transposes_back() {
    // a B5 note transposed +1 is stored, audible() == false, playback filter skips it; transposed(-1) is audible again.
}
#[test]
fn notes_from_steps_keeps_pitch_velocity_accent_and_length() {
    // sounding audible steps of the current bar become notes with start = step index, length from Step.length clipped
    // to the bar, pitch/octave/velocity/accent preserved, slide dropped; rests and steps past len() are not converted.
}
```
Update full `Step { … }` literals the compiler reports (add `length: DEFAULT_STEP_LENGTH`); existing mono/303/drum
pattern tests stay green.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test pattern`.
  Expected: missing types/fields and assertion failures.
- [x] **Step 3: Implement** `Note`, `MAX_NOTES`, `DEFAULT_STEP_LENGTH`, `Step.length`, `Pattern.notes`, the helpers,
  the normaliser and the serde `PatternFile` extension. Keep `Pattern` `Copy` (use `[None; MAX_NOTES]`/`from_fn` for the
  default if needed). `Step::transposed`/toggle edits use `..self`; `Step::rest()`/Clear resets length to 1.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-core --test pattern && cargo test -p acid-core`
  then workspace gates.
- [x] **Step 5: Commit** — `feat(pattern): a note table and step lengths on the shared pattern`.

---

### Task 2: `Performer` is handed the step position and the pattern

**Files:**
- Modify: `rust/crates/acid-core/src/sequencer.rs`, `rust/crates/acid-core/src/voice.rs`,
  `rust/crates/acid-core/src/drums.rs`, `rust/crates/acid-core/src/sampler.rs` (temporary adapter for the old machine)
- Test: `rust/crates/acid-core/tests/sequencer.rs`

**Interfaces:**
- `pub trait Performer: Sized { fn step(&mut self, at: usize, pattern: &Pattern); fn release(&mut self);
  fn render(&mut self, out: &mut [f32]); fn arm(&mut self); }`
- `Sequencer::deliver` calls `performer.step(sounding_step(position, self.reverse, self.pattern.len()), &self.pattern)`;
  clock, swing, bar line, start/pause/stop/resume unchanged.
- Existing `Voice`, `DrumMachine` and (for this task) `SamplerMachine` impls read `pattern.steps[at]`.

**Steps:**
- [x] **Step 1: Write the failing test** in `tests/sequencer.rs`:
```rust
#[test]
fn a_performer_is_told_the_sounding_step_and_pattern() {
    // TestPerformer records (at, pattern.grid) on step(); run a 16-step bar forwards and reversed;
    // positions are 0..16 forwards and 15..=0 reversed, and the pattern's grid is the bar's.
}
```
- [x] **Step 2: Run and watch it fail** — `cd rust && cargo test -p acid-core --test sequencer`.
  Expected: compile failure on the `Performer` method signature.
- [x] **Step 3: Change** the trait and `deliver`; update `Voice`, `DrumMachine` and the temporary `SamplerMachine`
  implementation to read `pattern.steps[at]`; no behaviour change.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-core` (303, drum, sampler, sequencer tests green).
- [x] **Step 5: Commit** — `refactor(sequencer): hand a performer the step position and the bar`.

---

### Task 3: `SamplerMachine` base, `MonoPlayer` and step lengths

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`

**Interfaces:**
- `pub type NoteId = u64;`
- `SamplerMachine` becomes the base (no `Performer` impl, no sequence state) with:
  `new(sample_rate, Arc<Patch>)`, `set_patch`, `set_params(tone, lfos, zone)`, `note_on(midi, velocity)`,
  `note_off(midi)`, `note_off_all()`, `strike(midi, velocity, accent) -> Option<NoteId>`,
  `release_note(id)`, `glide_note(id, midi)`, `sounding`, `is_held(midi)`, `held()`, `pan()`,
  `set_transpose(i32)`, `render(&mut [f32])`.
- Voice ownership: `Key` or `Seq(NoteId)`. `held()`/`is_held()` are keyboard-only; `note_off(midi)` releases the newest
  `Key` voice; keyboard taking is free → newest `Key` same pitch → quietest → oldest; sequence `strike` is
  free → quietest → oldest (never reuses a sounding same-pitch voice); any strike may steal a quietest/oldest voice
  including a held key, and a stolen token is retired.
- `MonoPlayer` (private) keeps `machine: SamplerMachine`, `note: Option<NoteId>`, `midi: Option<u8>`,
  `prev_slide: bool`, `remaining: u8`; `Sampler { sequencer: Sequencer, player: MonoPlayer }` keeps today's public API
  and behaviour for length 1.
- `MonoPlayer::step(at, pattern)`: slide-first ordering — if the step sounds and `prev_slide` and the previous note is
  held, glide and replace `remaining` with this step's length; else decrement `remaining` and release at 0; else off/
  inaudible clears `prev_slide` and returns (a held note continues through the rest); else release any held note, strike
  with `velocity_to_gain(step.velocity)` and `step.accent`, set `remaining` to the step's length clipped to the bar
  (`1..=pattern.len() - at`), and set `prev_slide = step.slide`.
- `Sampler::stop`/`pause` still call `note_off_all()` then stop/pause the clock; `Performer::release` releases only the
  sequence token; `arm` clears `prev_slide`/stale token.

**Steps:**
- [x] **Step 1: Write/rewrite the failing tests** in `tests/sampler.rs`:
  - Rewrite `a_slide_step_glides_the_ratio` and `a_slide_survives_the_settings_being_re_stated_every_block` to drive a
    two-step pattern through `Sampler` at 150 BPM (4800-sample steps at `SR = 48_000`); keep the same ascending-window
    and 880 Hz arrival assertions.
  - Add:
```rust
#[test] fn length_one_is_exactly_todays_note() { /* one-step pattern: each step sounds, next step releases */ }
#[test] fn a_longer_note_holds_through_rests_and_ends_at_its_length() {
    // step 0 length 3 + steps 1–2 rests: rms is still sounding in steps 1–2 and the note releases at step 3.
}
#[test] fn a_new_note_still_cuts_the_held_one() { /* step 0 length 3, step 1 on: new pitch/frequency at step 1 */ }
#[test] fn a_length_one_slide_still_glides_and_takes_the_slide_steps_length() {
    // step 0 length 1 slide, step 1 length 2: glides rather than retriggers, and holds through step 2.
}
#[test] fn a_rest_clears_slide_even_when_the_note_holds() {
    // slide on step 0 length 3, rest on step 1, note on step 3: no glide into step 3.
}
#[test] fn length_clips_at_the_bar_end() { /* step 15 length 8 in a 16-step bar releases at the wrap */ }
#[test] fn a_keyboard_note_and_a_sequence_note_of_the_same_pitch_do_not_release_each_other() {
    // hold C3 from the keyboard while the pattern plays C3; releasing the key leaves the sequence voice, and stop/
    // sequence release leaves the held key (until stop()).
}
#[test] fn held_and_is_held_report_keyboard_notes_only() { /* sequence note is not in held()/is_held() */ }
```
Use a `render_blocks`/step-block helper (4800 samples) and the existing `rms`/`dominant_hz` assertions.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test sampler`.
  Expected: missing `MonoPlayer`/`strike`/`NoteId` API, old `SamplerMachine::step` call sites failing to compile.
- [x] **Step 3: Implement** the base split, token ownership and `MonoPlayer`; keep `SamplerMachine::new`,
  `note_on`/`note_off`/`render`/etc. tests working through `Sampler`; update imports/exports.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-core --test sampler && cargo test -p acid-core`
  then workspace gates.
- [x] **Step 5: Commit** — `refactor(sampler): one sound base, a mono player, and step lengths`.

---

### Task 4: `PolyPlayer` and `PolySampler` in acid-core

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Create: `rust/crates/acid-core/tests/poly_sampler.rs`

**Interfaces:**
- `pub struct PolySampler { sequencer: Sequencer, player: PolyPlayer }` with the same public API as `Sampler`
  (`new`, `set_patch`, `set_params`, `note_on`, `note_off`, `note_off_all`, `sounding`, `is_held`, `held`, `pan`,
  `render`, `set_pattern`, `set_bpm`, `set_swing`, `position`, `start`, `start_at`, `start_later`, `stop`, `pause`,
  `resume`, `set_reverse`, `is_reverse`, `bar_line`, `set_transpose`).
- `PolyPlayer` (private) keeps a fixed active table of `(NoteId, remaining: u8)` of length `VOICES`; on each `step(at,
  pattern)`: decrement/release/prune expired or retired tokens, then strike every live `pattern.notes()` with
  `start == at` and `audible()`, recording `length` clipped to cells left in the bar; prune after each strike. `release()`
  releases all active tokens; `arm()` releases leftovers and clears the table. `reverse` uses the delivered sounding
  `at` and counts length forward in clock steps.

**Steps:**
- [x] **Step 1: Write the failing tests** in `tests/poly_sampler.rs` (local `SR=48_000`, two-zone patch, sine/open tone
  helpers like `tests/sampler.rs`; 4800-sample steps at 150 BPM):
```rust
#[test] fn a_chord_sounds_all_its_notes() { /* three notes at step 0: sounding()==3 and output energy */ }
#[test] fn notes_release_at_their_own_lengths() { /* length 1 + length 3 at step 0: short is gone, long remains */ }
#[test] fn overlapping_notes_keep_their_own_voices() { /* starts 0/1, different lengths: each ends on time */ }
#[test] fn same_pitch_overlap_retriggers_a_second_voice_and_releases_the_right_one() {
    // same pitch, starts 0 and 1, lengths 4 and 1: both active during overlap; releasing the short one leaves the long.
}
#[test] fn more_notes_than_voices_steal_by_the_existing_rule() { /* 12 notes: sounding() <= VOICES */ }
#[test] fn a_note_outside_the_bar_is_held_not_played() { /* start 20 in a 16-step grid sounds nothing; 1/32 plays it */ }
#[test] fn reverse_starts_notes_in_reverse_and_plays_their_length_forward() {
    // notes on steps 0/2 with distinct pitches: reversed, step 2's pitch sounds first and holds forward its length.
}
#[test] fn stop_and_pause_release_all_voices_as_the_sampler_does() { /* key + sequence: stop/pause release both */ }
#[test] fn arm_clears_a_started_bar() { /* a new start does not inherit leftover touched notes */ }
#[test] fn bar_clipping_keeps_a_note_inside_the_bar() { /* note start 15 length 4 ends at the wrap */ }
#[test] fn a_pattern_swap_mid_bar_keeps_active_note_lengths() {
    // swap to another pattern mid-bar: a note already sounding keeps its remaining countdown and new notes follow the
    // new pattern from the current step.
}
#[test] fn velocity_and_accent_reach_the_voice_as_on_a_step() { /* high velocity rms > low; accent brighter */ }
```
Also add a unit test in `sampler.rs` that `PolyPlayer::release` releases only sequence tokens while a held keyboard
note survives (and `note_off_all` releases both).
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test poly_sampler`.
  Expected: missing `PolySampler`/`PolyPlayer`.
- [x] **Step 3: Implement** `PolyPlayer` and `PolySampler` (the active table, countdown, bar clip, prune-after-strike,
  and the same forwarding methods as `Sampler`).
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-core` then workspace gates.
- [x] **Step 5: Commit** — `feat(sampler): a polyphonic pattern player and PolySampler`.

---

### Task 5: The fourth device kind, the save/clipboard versions and the renderer path

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `state.rs`, `persist.rs`, `clipboard.rs`, `audio/renderer.rs`,
  `main.rs`, `demo_render.rs`, `sampler_patches.rs` (only if a kind check compiles differently)
- Modify (interim face matching until Tasks 6–7): `ui/mod.rs`, `ui/face.rs`, `ui/dispatch.rs`, `ui/sampler_panel.rs`,
  `ui/banks.rs`, `ui/device_card.rs` (tests)
- Test: `rust/crates/acid-app/tests/persist.rs`, `renderer.rs`, `mixer.rs`, `no_alloc.rs`,
  `devices_live.rs`, `device_card_live.rs`; unit tests in `rust/crates/acid-app/src/{main,state,clipboard}.rs`
- Regenerate: `rust/crates/acid-app/tests/fixtures/console_default.bin` for version 24

**Interfaces:**
- `DeviceKind::PolySampler`; `ALL: [DeviceKind; 4] = [Acid, Drums, Sampler, PolySampler]`; `name() = "POLYSAMPLER"`;
  `has_kit() = false`, `has_patch() = true`, `has_roll() = true` (new method, written out); `enabled` for all four;
  `Device::on` converts the starter pattern with `notes_from_steps` when `kind.has_roll()`.
- `SharedState::{add_note(&self, Note) -> Option<usize>, set_note(&self, usize, Option<Note>),
  remove_note(&self, usize)}` clone-on-write through `ArcSwap<Pattern>` like `set_step`.
- `persist::SAVE_VERSION = 24` with version note; `SavedDevice`/`SavedSampler` shape unchanged; `clipboard::VERSION = 3`.
- `audio::renderer`: `Machine::PolySampler { sampler: Box<PolySampler>, patch: Option<Arc<Patch>> }`; private
  `trait SamplerSurface { fn set_patch(&mut self, Arc<Patch>); fn set_params(&mut self, Tone, [Setting; 2], u8);
  fn note_on(&mut self, u8, f32); fn note_off(&mut self, u8); fn is_held(&self, u8) -> bool;
  fn held_into(&self, out: &mut [u8]) -> usize; fn sounding(&self) -> usize; fn pan(&self) -> f32; }` implemented for
  `Sampler` and `PolySampler`; free `service_sampler`/`follow_keys` generic over it; `is_quiet`/`pan`/delegating arms
  include both.
- `main.rs` demo arm includes `PolySampler` and converts the loaded bank with `notes_from_steps` (and republishes the
  current pattern); a helper `convert_demo_bank(bank: &mut PatternBank, kind: DeviceKind)` unit-tested.
  `demo_render` Poly arm sets the line's notes (`line.notes_from_steps()`).
- Interim face: `PolySampler` draws `sampler_panel::draw` with no step-band editor and no panel keys/step writes until
  Task 6/7; `edit_card`/patch card guard on `has_patch`; `banks` hints for Poly match Sampler.

**Steps:**
- [x] **Step 1: Write the failing tests:**
  - `tests/persist.rs`: update the version pin to 24; `a_v23_document_opens_with_no_notes_and_length_one` (hand-written
    v23 JSON without notes/length); `a_poly_sampler_song_rack_and_bank_round_trip` (kind string, bank notes/lengths,
    `SavedSampler` half; both sampler kinds in one rack; `BankDocument::of` names `POLYSAMPLER`); regenerate the pinned
    bytes deliberately and assert the diff is version/field changes only.
  - `src/clipboard.rs` unit tests: update `VERSION == 3`; a pattern with notes/lengths round-trips; a v2 clipboard is refused.
  - `tests/renderer.rs`/`mixer.rs`/`no_alloc.rs`: a PolySampler gets its patch on fill/rate change, plays notes through
    `follow_keys`, renders through `Machine::PolySampler`, reports `is_quiet`/`pan`, and the no-alloc window holds with
    a chord playing and a patch swap.
  - `tests/devices_live.rs`/`device_card_live.rs`: four picker rows, `POLYSAMPLER` row adds a device (starter has
    notes), default name `POLYSAMPLER N`, duplicate/rename/remove/colour/MIDI, picker fits at 0.65×.
  - `src/state.rs` unit tests: `add_note`/`set_note`/`remove_note` publish a new `Arc` and ignore bad slots.
  - `main.rs` unit test: `a_demo_on_a_poly_sampler_converts_its_bank_to_notes`.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test persist --test clipboard --test
  renderer --test devices_live`.
  Expected: missing variant/methods/version failures.
- [x] **Step 3: Implement** the kind, `has_roll`, starter conversion, state mutators, `SAVE_VERSION` 24 + fixture
  regeneration, clipboard version 3, `SamplerSurface` + `Machine::PolySampler`, demo/patch/rate paths, and the
  exhaustive match arms in the app/UI (interim Poly face as above). Update test call sites and `device_card` tests.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app` then workspace gates.
- [x] **Step 5: Commit** — `feat: PolySampler kind, version 24 save and clipboard 3`.

---

### Task 6: The `ROLL` face mode, roll drawing and the mini preview

**Files:**
- Create: `rust/crates/acid-app/src/ui/roll.rs`
- Modify: `rust/crates/acid-app/src/ui/layout.rs`, `switches.rs`, `tips.rs`, `mod.rs`, `face.rs`
- Test: `rust/crates/acid-app/tests/poly_sampler_live.rs` (new), `panel_layout.rs`; update `switches::cell` call sites
  in `tests/common/mod.rs`, `save_live.rs`, `learn_live.rs`, `mixer_live.rs`, `step_mode_live.rs`

**Interfaces:**
- `layout::roll_area(l: &PanelLayout) -> Rect` — from `l.knobs.area.min` to `(l.knobs.area.right(), l.steps.bottom())`.
- `switches`: `Switch::Roll` in `ALL` (label `"ROLL"`, live); `impl Switch { pub fn applies_to(self, kind: DeviceKind)
  -> bool }` (full match; Roll only when `kind.has_roll()`); `pub fn shown(kind: DeviceKind) -> Vec<Switch>`;
  `pub fn cell(kind: DeviceKind, area: Rect, switch: Switch) -> Rect` (derived from `shown(kind)`). Other faces keep
  their eight cells/rects.
- `tips::Control::Roll` (title `ROLL`, ASCII).
- `roll` module:
```rust
pub const VISIBLE_ROWS: usize = 24;
pub const DEFAULT_ROLL_LOW: i32 = 24;
pub struct RollLayout { pub area: Rect, pub gutter: Rect, pub grid: Rect, pub row_height: f32 }
pub fn layout(area: Rect, columns: usize, s: f32) -> RollLayout;
pub fn clamp_low(low: i32) -> i32;                    // 0..=NOTE_HIGH + 1 - VISIBLE_ROWS
pub fn midi_of_row(low: i32, row: usize) -> i32;      // row 0 is the bottom = low; higher rows higher midi
pub fn row_of_midi(low: i32, midi: i32) -> Option<usize>;
pub fn cell_rect(r: &RollLayout, at: usize, columns: usize, row: usize) -> Rect;
pub fn note_rect(r: &RollLayout, note: &Note, columns: usize, low: i32) -> Option<Rect>;
pub enum Hit { Empty { at: usize, midi: i32 }, Note { slot: usize, edge: bool } }
pub fn hit(r: &RollLayout, pattern: &Pattern, low: i32, pos: Pos2) -> Option<Hit>;
pub fn draw(state: &mut PanelState, shared: &SharedState, ui: &mut Ui, area: Rect, s: f32, p: &Palette);
pub fn preview(state: &mut PanelState, shared: &SharedState, ui: &mut Ui, area: Rect, s: f32, p: &Palette);
```
- `PanelState` flat editor fields: `roll: bool`, `roll_low: i32` (default `DEFAULT_ROLL_LOW`), `roll_selected:
  Option<usize>`; `PanelEdit` stores `roll`, `roll_low`, `roll_selected` (save/load + the field-list test updated).
- `ui/mod.rs`: on a `PolySampler` with `state.roll && !state.mixer`: skip `sampler_panel::draw`/step band and draw
  `roll::draw` into `roll_area`; otherwise draw the sampler face. `ROLL` switch is drawn only via `switches::shown(kind)`;
  clicking `ROLL` sets `state.roll = true` and `state.mixer = false`; clicking `MIX` sets `state.mixer = true` and
  `state.roll = false`. On the PolySampler control face, `face::step_row` draws `roll::preview` in `l.steps`; other
  kinds keep their step row/drum grid.
- `roll::draw` paints gutter labels (`edit::pitch_name` for each visible row), black/white row shading, beat columns
  (`Grid::is_beat`), bar outline, note blocks (normal/accent fills from the palette, selected outline, right-edge handle
  cue), playhead wash at `sounding_step(position, shared.is_reverse_active(), len)` when playing, and handles wheel
  scrolling over the grid (changes `state.roll_low` clamped). `roll::preview` paints the bar columns and live notes
  compressed into the band (min 2 px blocks), beat framing and playhead wash; a click toggles `state.roll = true` and
  opens the roll; hover shows `Control::Roll`.
- Hex ids are behaviour: grid interact id `("roll-grid",)`; note interactions `("roll-note", slot)` (editing gestures in
  Task 7).

**Steps:**
- [x] **Step 1: Write the failing tests:**
  - `roll.rs` unit tests: `roll_layout_fills_the_area_at_one_and_sixty_five_percent` (rows 24, row_height > 10 screen px
    at 0.65×, gutter/grid inside area), `cells_and_notes_sit_inside_the_grid_without_overlap`, `higher_midi_is_higher_on_screen`,
    `a_note_outside_the_visible_window_has_no_rect`, `hit_finds_a_note_and_its_right_edge_before_an_empty_cell`,
    `clamp_low_keeps_a_24_row_window_inside_the_playable_range`.
  - `switches.rs` unit tests: `roll_is_shown_only_on_a_poly_sampler`, `the_other_eight_switches_keep_their_order`, and
    update existing switch tests for `cell(kind, …)`.
  - `panel_layout.rs`: `roll_area_is_the_five_middle_bands` (at 1× and 0.65×).
  - `tests/poly_sampler_live.rs`: `roll_switch_appears_only_on_a_poly_sampler`,
    `roll_mode_swaps_the_middle_bands_and_alternates_with_mix`, `the_face_without_roll_draws_the_preview_and_no_step_keys`,
    `clicking_the_preview_opens_the_roll`, `the_roll_playhead_follows_position_and_reverse`,
    `the_wheel_scrolls_the_pitch_window_and_clamps`.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test poly_sampler_live --test
  panel_layout; cargo test -p acid-app --lib ui::switches`.
  Expected: missing `Roll`, `roll` module and layout helpers.
- [x] **Step 3: Implement** `Switch::Roll`/`shown`/`cell(kind, …)`, `tips::Control::Roll`, `layout::roll_area`,
  `ui/roll.rs` geometry/hit/draw/preview/scroll, `PanelState`/`PanelEdit` roll fields, and the face/mode dispatch in
  `ui/mod.rs` and `ui/face.rs`. Update all `switches::cell` call sites to pass the panel's kind.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app --test poly_sampler_live --test panel_layout`
  then workspace gates.
- [x] **Step 5: Commit** — `feat(ui): the ROLL face mode and the piano roll`.

---

### Task 7: Roll gestures, keyboard editing and step entry

**Files:**
- Modify: `rust/crates/acid-app/src/ui/roll.rs`, `ui/mod.rs`, `ui/dispatch.rs`
- Test: `rust/crates/acid-app/tests/poly_sampler_live.rs`

**Interfaces:**
- `roll::DragMode { Move, Resize }`, `pub struct Drag { pub slot: usize, pub mode: DragMode, pub orig: Note, pub from: Pos2 }`;
  `PanelState.roll_drag: Option<roll::Drag>`.
- Pure helpers:
  `pub fn settled_move(orig: Note, dx_cells: i32, dy_semitones: i32, columns: usize) -> Note` (start clamped so the
  note stays in the bar, length clamped to the bar, pitch canonical and clamped to `NOTE_LOW..=NOTE_HIGH`),
  `pub fn settled_resize(orig: Note, dx_cells: i32, columns: usize) -> Note` (length `1..=columns - start`),
  `pub fn add_note(pattern: &mut Pattern, at: usize, midi: i32) -> Option<usize>` (first free slot; note length 1,
  velocity `DEFAULT_VELOCITY`, accent false), and `pub fn place_step_note(panel: &mut PanelState, shared: &SharedState,
  pitch: Pitch, octave: i8, velocity: Option<u8>) -> Option<usize>` (at `panel.selected`, replaces a note at the same
  column and pitch with the played pitch/velocity/accent, otherwise adds; keeps other notes in the column).
- `roll::edit_key(key: Key, shift: bool) -> Option<KeyAction>` / `roll::apply_key(action, panel, shared)` with
  `KeyAction { SelectPrev, SelectNext, NoteUp, NoteDown, Toggle, Delete }`: left/right walk `state.selected` clamped;
  up/down transpose the selected note (or `last_pitch` when none selected); Enter toggles a length-1 note at the selected
  column and `last_pitch/last_octave`; Delete/Backspace removes the selected note.
- Pointer gestures in `roll::draw`: click empty cell adds and selects, sets `state.selected` and
  `last_pitch/last_octave`; click note selects; drag body starts `Drag { Move }` and publishes
  `settled_move` live from the press position; drag within the last ~6 design px of a note starts `Resize` and publishes
  `settled_resize` live; double-click removes and clears the selection; Shift+click toggles accent. Every edit uses
  `SharedState::{add_note,set_note,remove_note}`, sets `state.dirty = true`, disarms `CLEAR`, and validates
  `roll_selected` against the live pattern each frame.
- `ui/mod.rs` waiting-note drain: `writes_a_step` for `PolySampler` is `editing && state.roll` (step mode or Shift
  held, no card); when true call `roll::place_step_note(..., Some(velocity))` and walk `state.selected` right when
  `step_mode`; outside `ROLL` the queue is drained with no write. `dispatch::is_panel_key`/`handle` claim
  `roll::edit_key` only on a `PolySampler` with `state.roll`; other faces keep their keys.

**Steps:**
- [x] **Step 1: Write the failing tests:**
  - `roll.rs` unit tests: `settled_move_clamps_start_length_and_pitch`,
    `settled_resize_clamps_length_to_the_cells_left`, `add_note_uses_the_first_free_slot_and_refuses_at_the_cap`.
  - `tests/poly_sampler_live.rs`: `clicking_an_empty_cell_adds_a_length_one_note_at_that_row_and_column`,
    `dragging_a_note_moves_it_in_cells_and_semitones_and_clamps`,
    `dragging_the_right_edge_resizes_and_clamps_to_the_bar`, `double_click_deletes_and_clears_selection`,
    `shift_clicking_a_note_toggles_accent`,
    `arrow_keys_walk_the_column_nudge_and_toggle_or_delete_the_selected_note`,
    `step_entry_writes_a_note_only_while_the_roll_is_open_and_walks`,
    `a_selection_cannot_survive_a_removed_note`, and `roll_edits_disarm_clear_and_dirty_the_session`.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test poly_sampler_live`.
  Expected: missing gesture/key/edit APIs and no note changes from clicks.
- [x] **Step 3: Implement** the gesture state machine in `roll::draw`, the pure helpers, roll key dispatch, and the
  `waiting`-queue step entry gate in `ui/mod.rs`/`dispatch.rs`. Publish every live edit as a new `Arc<Pattern>`.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app --test poly_sampler_live` then workspace gates.
- [x] **Step 5: Commit** — `feat(ui): edit notes in the roll and step-enter them`.

---

### Task 8: The mono sampler's step-length gesture

**Files:**
- Modify: `rust/crates/acid-app/src/ui/edit.rs`, `ui/face.rs`, `ui/mod.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`

**Interfaces:**
- `edit::StepDragAxis { Pitch, Length }`; `pub struct StepDrag { pub index: usize, pub pitch: Pitch, pub octave: i8,
  pub start_length: u8, pub moved: f32, pub axis: Option<StepDragAxis> }`; `PanelState.drag: Option<edit::StepDrag>`.
- Pure helpers: `pub fn drag_axis(dx: f32, dy: f32, length_allowed: bool, threshold: f32) -> Option<StepDragAxis>` and
  `pub fn step_length_from_drag(start: u8, dx: f32, key_width: f32, max_length: usize) -> u8`
  (round and clamp `1..=max_length`).
- In `face::step_row`, for `DeviceKind::Sampler` on a lit step a drag past the threshold locks to the dominant axis:
  `Length` updates `Step.length` (clamped to cells left in the bar) and publishes live via `set_step`; `Pitch` keeps
  today's vertical pitch drag (Shift still fine, unchanged). Acid always uses Pitch; a rest always uses Pitch. Click
  gestures are unchanged (plain select, Ctrl toggle, Shift accent, Alt slide, double-click clear). Draw a tail strip
  across `[index, index + length)` (clamped to the bar) for every lit step with `length > 1`, visually distinct from
  the slide strip.

**Steps:**
- [x] **Step 1: Write the failing tests** in `tests/sampler_live.rs`:
  `dragging_a_lit_sampler_step_sideways_sets_its_length_and_clamps_at_the_bar`,
  `a_sideways_drag_does_not_repitch_and_a_vertical_drag_does`,
  `shift_drag_is_still_fine_pitch_on_a_sampler`,
  `an_acid_step_row_does_not_change_length_sideways`,
  `a_rested_step_is_not_lengthened_by_a_sideways_drag`,
  `the_step_length_tail_paints_across_the_keys_it_covers` (paint a step length 3 and assert a rect spans the three
  key rects inside the step band).
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test sampler_live`.
  Expected: horizontal drag still pitches / length stays 1 / tail missing.
- [x] **Step 3: Implement** the `StepDrag` state, axis lock, length drag, tail strip and the Acid/rest gates.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app --test sampler_live` then workspace gates
  (existing acid/sampler live step tests stay green).
- [x] **Step 5: Commit** — `feat(ui): drag a sampler step's length sideways`.

---

### Task 9: Shared controls and conversions on a PolySampler

**Files:**
- Modify: `rust/crates/acid-app/src/ui/randomise.rs`, `ui/row_perform.rs`, `ui/row_transport.rs`, `ui/dispatch.rs`,
  `ui/clear.rs` (only if clear needs a notes assertion), `ui/sampler_panel.rs`/`ui/device_card.rs`/`ui/banks.rs` if any
  guard remains
- Test: `rust/crates/acid-app/src/ui/randomise.rs` unit tests; `rust/crates/acid-app/tests/poly_sampler_live.rs`,
  `grid_live.rs`, `clipboard.rs`, `devices_live.rs`, `sampler_live.rs` (edit/patch card if needed)

**Interfaces:**
- `pub fn randomised_notes(pattern: Pattern, seed: u64, density: f32, scale: Scale) -> Pattern`: clears live notes,
  rolls one length-1 note per cell at probability `density` (at least one note guaranteed), pitches from the scale and
  nearest in-range octave, velocity `DEFAULT_VELOCITY`, accent false; leaves `steps` untouched; deterministic from
  `(seed, density, scale)`.
- `row_perform::draw`'s `RANDOM` chooses `randomised_notes` when `state.showing_kind().has_roll()`, else `randomised`.
- `row_transport::draw`'s `GRID` uses `held_notes_beyond(next)` when `has_roll()`, else `held_steps_beyond(next)`.
- `dispatch::clipboard`'s `Event::Paste` converts a pasted pattern with no notes through `notes_from_steps` when the
  selected device `has_roll()`; mono devices keep the pasted pattern verbatim.
- `CLEAR` empties notes too (`Pattern::empty_in`); `OCT -/+` transposes notes through `Pattern::transposed`; patch
  card/edit card use `has_patch`; PolySampler gets its patch/rate reload and mixer strip behaviour.

**Steps:**
- [x] **Step 1: Write the failing tests:**
  - `randomise.rs` unit tests: `randomised_notes_is_deterministic_and_honours_density_and_scale`,
    `randomised_notes_always_has_at_least_one_length_one_note_and_touches_no_steps`.
  - `tests/poly_sampler_live.rs`: `random_on_a_poly_sampler_rolls_notes_not_steps`,
    `oct_transposes_the_roll_notes`, `clear_empties_poly_notes_on_the_second_click`,
    `grid_narrowing_holds_poly_notes_and_reports_the_note_count`, `widening_brings_held_poly_notes_back`,
    `pasting_a_mono_pattern_onto_a_poly_sampler_yields_notes`,
    `copying_and_pasting_a_poly_pattern_round_trips_notes_and_lengths`,
    `the_patch_card_and_edit_card_open_on_a_poly_sampler`, `a_poly_sampler_mutes_and_pans_in_the_mixer`.
  - `tests/grid_live.rs`/`tests/clipboard.rs`: step-device behaviour unchanged; v2 clipboard refused (already Task 5)
    and paste conversion covered.
- [x] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test poly_sampler_live --test grid_live
  --test clipboard`.
  Expected: RANDOM rolls steps / notes empty / held count wrong / pasted mono pattern has no notes.
- [x] **Step 3: Implement** `randomised_notes`, the kind-aware RANDOM/GRID choices, paste conversion, and fix any
  `has_patch`/`has_roll` guard left in the face/cards.
- [x] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app --test poly_sampler_live --test grid_live
  --test clipboard` then workspace gates.
- [x] **Step 5: Commit** — `feat: shared controls and conversions for the PolySampler`.

---

### Task 10: The book, ear testing and the pictures

**Files:**
- Create: `docs/guide/src/27-the-poly-sampler.md`
- Modify: `docs/guide/src/SUMMARY.md`, `docs/guide/src/08-writing-steps.md`, `10-performance-row.md`,
  `12-songs-and-demos.md` (only if a sentence is now wrong), `19-a-devices-card.md`, `20-reference.md`,
  `21-copy-and-paste.md`, `23-pattern-grids.md`, `26-the-sampler.md`, `docs/guide/check.sh`, `EAR_TESTING.md`,
  `docs/guide/src/img/README.md`
- Create/retake: `docs/guide/src/img/picker.png` (retake), `poly-face.png`, `poly-roll.png`

**Interfaces / facts to pin in `check.sh`:**
- `POLYSAMPLER` is a kind with the sampler's controls and the `ROLL` key; the roll's gestures and whole-cell lengths;
  the sideways-drag note length on the sampler; notes held past a narrower grid; the negative guard that the sampler's
  pattern is not described as monophonic.

**Steps:**
- [x] **Step 1: Add the book's pins and write/update the pages.** First add the positive/negative pins to
  `docs/guide/check.sh` and run `./docs/guide/check.sh` to see them fail against the old book; then write
  `27-the-poly-sampler.md`, add it to `SUMMARY.md` under Part II after the sampler, cross-link from page 26 and page 19,
  and edit the changed pages (page 8's sideways step length + roll step entry; page 10's PolySampler/RANDOM notes;
  page 20 reference for `POLYSAMPLER`, `ROLL`, roll gestures, note length rule; page 21 clipboard notes + paste
  conversion; page 23 held notes; page 26 note length + link to 27).
- [x] **Step 2: Take the pictures** — build `cargo build -p acid-app --bin takka-acid`; pick a display whose
  `xdotool getdisplaygeometry` is `2000 1400`, verify `xdotool getwindowgeometry` is `1960x1340`, use a fresh
  `TAKKA_ACID_DATA_DIR`; drive clicks from `device_card::picker_rows`, `switches::cell`/`roll` layout rects (doubled
  for 2×), park the pointer, `import -window` uncropped; add the PolySampler with `ROLL` open on a chord/overlapping
  note pattern for `poly-roll.png` and the control face with its mini preview + `ROLL` key for `poly-face.png`; retake
  `picker.png` with the fourth row; update `docs/guide/src/img/README.md` rows with state and commands.
- [x] **Step 3: Ear testing** — add the PolySampler section to `EAR_TESTING.md` (chord, long note over rests, short
  note cut by the next, same-pitch overlap, mono length holding through a rest).
- [x] **Step 4: Run the guide check and gates** — `./docs/guide/check.sh`, then `cd rust && cargo test --workspace &&
  cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
- [x] **Step 5: Commit** — `docs: the PolySampler, the piano roll and the ear checks`.

---

### Task 11: The review

**Files:**
- Read-only reviewer over the whole branch diff vs `main` (no edits by the reviewer); executor applies findings.
- Record findings/rulings in this plan's `## Progress`.

**Steps:**
- [x] **Step 1:** Run all gates once with one writer:
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`;
  and `./docs/guide/check.sh`.
- [x] **Step 2:** Dispatch a fresh subagent that did not write the code with the plan's Files and Interfaces blocks, the
  approved design (`plans/phase 21/01-the-piano-roll.md`) and the branch diff against `main`; ask it to report what
  differs from the plans, convention violations (second lists, `_` arms, `==` on catalogues, font glyphs, audio-path
  alloc/lock, save-file changes, renamed ids), and untested claims.
- [x] **Step 3:** Apply the findings yourself, add/adjust tests for each, record each finding and ruling (including any
  declined with reason) in `## Progress`; re-run all gates; commit.
- [x] **Step 4:** Confirm the plan's `## Progress` is current and the branch is ready for PR.

---

## Non-goals

- No fractional/sub-step note lengths, micro-timing, velocity editor drag, per-note automation or polyphonic slide.
- No second clock or second pattern bank/save format; no notes-to-steps conversion on paste or flattening a chord on a
  mono machine.
- No change to 303 or drum-machine sound/pattern bytes; no `ROLL` on Acid/Drums/Sampler; no patch/zone/trim/import
  changes; no wishlist features (solo, clip light, makeup gain, OGG/M4A, etc.).

## Progress

- **Design approved** 2026-12-14: `plans/phase 21/01-the-piano-roll.md` (commits `0558d74`, `c88742f` on
  `phase-21-the-piano-roll`). Builder-check raised five engineering questions, all settled in the design:
  slide-before-expiry in `MonoPlayer` (a length-1 slide glides and takes the slide step's length); `stop`/`pause` still
  release all voices like the sampler while `Performer::release` closes only sequence tokens; out-of-range notes stay
  stored and silent and transpose back; `held()`/`is_held()` are keyboard-only and a sequence strike never reuses a
  sounding same-pitch voice, while a full pool may still steal any voice; step entry on a PolySampler requires `ROLL`
  open.
- **Plan written**; no task started yet. Update this ledger after each task with the task, the tests/mutation check
  that proves it, any review finding/ruling, and keep it current for the next session.
- **Task 1 complete** — `Note`/`MAX_NOTES`/`DEFAULT_STEP_LENGTH`, `Step.length`, `Pattern.notes` + note helpers, serde and
  normaliser; `cargo test -p acid-core --test pattern` 24 passed, full workspace test/clippy/fmt green. Ruling: canonical
  `(Pitch, i8)` spelling centralised in `canonical_pair`/`transposed_pair` shared by `Step` and `Note` — one mapping, cost if
  wrong is a pitch spelling on a note that round-trips through transpose.
- **Task 2 complete** — `Performer::step(at, &Pattern)`; `deliver` passes `sounding_step` and the bar; Voice/DrumMachine read
  `pattern.steps[at]`; temporary `SamplerMachine` adapter plus direct-step test helper; `sequencer` 7 tests (forward/reverse
  positions) pass, workspace gates green. Ruling: existing sampler direct-step tests adapt via a local `deliver` helper until
  Task 3 replaces the machine with `MonoPlayer` — cost if wrong: a test helper that Task 3 removes.
- **Task 3 complete** — `SamplerMachine` base with `NoteId`/Key-vs-Seq token ownership, `MonoPlayer` (slide-before-expiry,
  countdown, bar clipping), `Sampler { sequencer, player }`; two slide tests rewritten through the clock, 8 new mono tests;
  `cargo test -p acid-core --test sampler` 35 passed, workspace gates green. Ruling: `glide_note` returns bool so the player
  knows whether the token still holds the previous note — cost if wrong: a slide into a stolen voice is a retrigger instead
  of a glide.
- **Task 4 complete** — `PolyPlayer` with fixed `[(NoteId, u8); VOICES]` countdown table, prune-after-strike, release/arm; new
  `PolySampler` same public API; `tests/poly_sampler.rs` 12 tests + sampler unit test `poly_player_release_closes_only_sequence_tokens`;
  workspace test/clippy/fmt green. Ruling: countdown/release decrements before matching `start == at` in `PolyPlayer::step`, same
  whole-cell semantics as `MonoPlayer` — cost if wrong: a note one step shorter/longer at its end.
- **Task 5 complete** — `DeviceKind::PolySampler` (ALL 4, `POLYSAMPLER`, `has_patch`/`has_roll`, starter converted), `SharedState`
  note mutators, `SAVE_VERSION` 24, `clipboard::VERSION` 3, `Machine::PolySampler` + `SamplerSurface`/`follow_keys`,
  `convert_demo_bank` + demo arm, interim Poly face; tests added in persist/clipboard/state/main/renderer/no_alloc/devices/device_card.
  Ruling: `console_default.bin` carries raw mixer samples, not a `SavedState`, so it is unchanged and `the_console_still_writes_these_bytes`
  passed untouched — cost if wrong: none, the fixture has no version field. Ruling: interim PolySampler step-row/panel keys are
  no-ops until Tasks 6–7 — cost if wrong: a temporary missing editor, replaced in the next two tasks.
- **Task 6 complete** — `layout::roll_area`, `Switch::Roll` (`applies_to`/`shown`/`cell(kind, …)`) with ROLL between STEP and MIX,
  `tips::Control::Roll`, `ui/roll.rs` layout/clamp/rows/note_rect/hit/draw/preview/scroll, `PanelState`/`PanelEdit` roll fields,
  ROLL/MIX face swap and preview; unit tests in roll.rs/switches.rs + `roll_area_is_the_five_middle_bands` + 6 `poly_sampler_live`
  tests; all switch cell call sites updated; workspace test/clippy/fmt green. Ruling: playhead wash reuses
  `drum_panel::playhead_fill` — one colour definition, cost if wrong: roll playhead matches the drum face's wash; Ruling: resize
  edge is 6/17 of a row height (6 design px on a 17 px row) since `RollLayout` has only the four interface fields — cost if wrong:
  handle width tracks any non-standard area height. Ruling: preview compresses audible in-bar notes only — cost if wrong: an
  out-of-range held note is not drawn in the mini preview.
  Ruling: clicking `ROLL` toggles the roll (opening from closed and bringing the control face back from open) while the
  interface shorthand says sets true — the design's "same key brings the control face back" is binding; cost if wrong:
  `ROLL` cannot close itself.
- **Task 7 complete** — `roll::{DragMode, Drag, KeyAction, settled_move, settled_resize, add_note, place_step_note, edit_key, apply_key}`,
  pointer gestures in `roll::draw` (click add, select, drag move/resize with press-origin id routing, double-click delete,
  Shift+click accent), `PanelState.roll_drag`, roll key claim in `dispatch` (gated by roll open), waiting-queue and computer-key
  step entry gated on `ROLL`; 3 roll unit tests + 9 `poly_sampler_live` tests; workspace test/clippy/fmt green. Ruling:
  `place_step_note` keeps an existing same-column/same-pitch note's length while updating velocity/accent — cost if wrong: a
  step-entered duplicate keeps a longer length instead of resetting to one cell. Ruling: `is_panel_key`/`presses`/`take_presses`
  gained a `roll` flag so roll keys are claimed only while the roll is open — cost if wrong: all call sites must pass it.
- **Task 8 complete** — `edit::{StepDragAxis, StepDrag, drag_axis, step_length_from_drag}`, `PanelState.drag: Option<edit::StepDrag>`,
  axis-locked pitch/length drag on lit sampler steps (Acid and rests always pitch), top-of-row tail strip across covered keys;
  6 new `sampler_live` tests; workspace test/clippy/fmt green. Ruling: drag clearing is gated on the dragged key's own index so
  another key's idle response cannot reset the drag mid-gesture — cost if wrong: a drag could reset its start pitch/length.
  Ruling: a horizontal drag on a rest uses the Pitch axis with zero vertical travel, preserving the existing "dragging a rest
  brings it in" behaviour at its stored pitch — cost if wrong: sideways drag on a rest can enable a note.
- **Task 9 complete** — `randomise::randomised_notes` (clears live notes, keeps held notes, deterministic, scale/in-range,
  default velocity, no accent, at least one note, steps untouched); `RANDOM` chooses it on `has_roll()`, `GRID` counts
  `held_notes_beyond`, and paste converts a zero-note pattern through `notes_from_steps` on a note face; `CLEAR`/`OCT` already
  handled notes through `empty_in`/`transposed`, and the patch/edit cards and mixer strips work on PolySampler through the
  shared `has_patch` and kind-aware paths. Tests: 2 `randomise` unit + 9 `poly_sampler_live`; `grid_live`/`clipboard` green;
  workspace test/clippy/fmt green. Ruling: when the 128-slot table is full of held notes, the guaranteed note replaces the last
  held slot — cost if wrong: a held note is displaced in that saturated edge. Ruling: paste converts only a pattern with zero
  notes, so an existing poly pattern is pasted verbatim — cost if wrong: a hand-edited mixed pattern keeps its step half as is.
- **Task 10 complete** — `docs/guide/src/27-the-poly-sampler.md` added under Part II and linked from pages 1, 8, 10, 12, 18, 19,
  20, 21, 23 and 26; `check.sh` now pins `POLYSAMPLER`, `ROLL`, all roll gestures, whole grid cells, held notes and the sampler's
  sideways length drag, with a negative guard against calling the pattern monophonic; `EAR_TESTING.md` gained the PolySampler and
  note-length ear checks; `picker.png` retaken with the fourth row and `poly-face.png`/`poly-roll.png` taken on `Xvfb :97` at
  `2000 1400`, window `1960x1340`, fresh `/tmp/takka-guide-21` with the roll open on a chord and an overlapping long note, and
  recorded in `img/README.md`. `./docs/guide/check.sh` and workspace test/clippy/fmt green. Extra book corrections beyond the
  listed pages: page 1 no longer claims there is no piano roll, and pages 5/18/20 picker lists name all four kinds — cost if
  wrong: none, the old sentences contradicted the fourth kind.
- **Task 11 complete (branch review)** — all gates re-run green before and after the review: `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`. The first reviewer
  had no shell and reviewed files rather than the diff; re-dispatched a fresh read-only reviewer against the full 9,390-line
  `git diff main...HEAD` written to `/tmp/phase21-review.diff`, the plan's Files/Interfaces blocks and the approved design.
  **No blockers.** Findings applied on the branch, each with a test where testable:
  1. `roll::place_step_note` flattened velocity/accent on computer-key entry when `velocity` was `None`; it now keeps the
     replaced note's velocity, accent and length (MIDI velocity still overrides both) — `typing_the_same_pitch_keeps_the_notes_velocity_accent_and_length`.
  2. page 8 said a sideways drag on a rest "stays a rest"; corrected to "never gains a length" and the rest-drag test now
     pins `on`, pitch and octave, matching the Task 8 ruling.
  3. pages 8/27 said `STEP` or `shift` walks the column; only `STEP` walks and `shift` leaves the selection, corrected in both.
  4. Dead `Switch::index` removed; `!= Switch::Roll` in switch tests and `Grid == Grid::Sixteenth` in `row_transport`
     replaced with written-out `match`es; `Switch::Cell`'s `position(|key| *key == switch)` left as the existing positional
     lookup idiom.
  5. `roll::add_note` now has a production caller (the roll empty-cell click); `Note::end` is used by `note_rect` and
     `preview`; `Hit::Note` kept as the tested pure contract with a doc note (ruling: `draw` routes note interactions by
     per-note id, so the edge answer is pure-contract only — cost if wrong: one duplicate pure hit path to keep in step).
  6. Resize-handle width unified in `resize_edge` for hit-test, drag start and paint.
  7. Tests added for both retired-token cases (`a_retired_key_token_cannot_cut_the_sequence_note_that_stole_it`,
     `a_retired_sequence_token_cannot_cut_the_note_that_stole_its_voice`) and the `no_alloc` PolySampler window now includes
     a keyboard note and a same-pitch overlap.
  8. `devices_live` now pins the `PanelEdit` roll fields (`roll`, `roll_low`, `roll_selected`) across a device switch.
  9. Added `an_out_of_range_note_round_trips_through_json` in `acid-core/tests/pattern.rs`.
  10. Out-of-range arrow-key transpose fixed to use `Note::transposed` (no panel clamp snapping it back) with a live test.
  11. Rest-drag ruling pinned in the test (see 2).
  12. `Pattern::PartialEq` now compares live notes in table order so a removed slot does not make a pattern unequal to its
     own serialised form; test `a_removed_slot_does_not_change_the_saved_or_compared_pattern`.
  13. Duplicated/stale doc comments cleaned in `audio/renderer.rs` and `ui/device_card.rs`.
  **Rulings / declined:** Reverse bar clipping — the planned `Performer::step(at, &Pattern)` carries no direction, so clip
  length is computed in pattern order (`len - at`): a reversed note starting near the end can be capped early and one at a
  low start can hold across the bar line. Left the interface as designed and page 27 now says the length clips to cells left
  from the start column and plays forward in playback steps; cost if wrong: reversed notes at the edge of a bar are shorter or
  longer than forward playback would cut them. `Escape` does not close `ROLL` (not required by the design; the `ROLL` key
  closes it; cost if wrong: one extra keypress). Negative guard narrowed after review: it now guards against calling the
  sampler's step-row pattern polyphonic or the roll monophonic, instead of forbidding the true statement that a sampler's
  step-row line is monophonic — cost if wrong: a future true sentence naming the sampler's step-row pattern monophonic is
  allowed.
