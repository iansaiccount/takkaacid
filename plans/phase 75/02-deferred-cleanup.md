# Phase 75 deferred-items cleanup

> Follow-up to [`01-song-key-and-force-key.md`](01-song-key-and-force-key.md) on PR #124. Fixes the
> non-blocking deferred items recorded in the PR. No new user-facing behaviour beyond the existing
> Song key / FORCE KEY feature.

## Global constraints

- Existing Phase 75 constraints still bind: no `_` arm or `==` on catalogue enums, ASCII face text,
  no audio-path allocation/lock, save contract unchanged, guide and pictures travel with code.
- Gates after every task: `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`;
  `./docs/guide/check.sh` when docs move. Kill any app/Xvfb started; `pgrep -x takka-acid` empty.
- Branch `phase-75-song-key`, PR #124; commits push to the same PR.

## Task 1: Rust deferred cleanup

**Files:** `rust/crates/acid-app/src/notes.rs`, `src/midi/message.rs`, `src/ui/mod.rs`,
`src/state.rs`, `src/song_key.rs`, `src/ui/panel.rs`, `src/ui/roll.rs`,
`src/ui/random_box.rs`, `src/ui/randomise.rs`, `rust/crates/acid-core/src/pattern.rs`,
`rust/crates/acid-app/tests/song_key_live.rs`, `tests/random_box_live.rs`, `tests/force_key_live.rs`,
`tests/repeat_random_live.rs` (only tests directly touched).

- [x] **WaitingNote carries the played note.** Add `played: u8` to `WaitingNote`; pack it in the
  spare bits of the `NoteQueue` word; keep `push(note, velocity)` setting `played = note`; add
  `NoteQueue::push_mapped(note, played, velocity)`; `push_release` sets `played = note`.
  `midi::message::handle` note-on calls `push_mapped(note, played, velocity)`. Panel drain in
  `ui/mod.rs` uses `waiting.played` for the roll step press and Acid/Sampler `from_midi_note`
  instead of re-snapping at drain time. Update `NoteQueue`/`WaitingNote` tests and add a MIDI
  test proving a key change between queue push and panel drain still places the played pitch.
- [x] **State accessor cohesion.** `SharedState::random_pitch_set` uses `force_key_active()` and
  loads the key once; `snap_note` loads the key once. `SongKey.root` doc says C..B (not `CHigh`).
  Derive the root catalogue without coupling to `CHigh` being last (e.g. root count from
  `CHigh.semitones()` and a const helper selecting `Pitch::ALL` entries with `semitones() < 12`),
  keeping `SongKey::ALL` order/byte tests pinned.
- [x] **Pattern helper cleanup.** Hoist the shared canonicalisation closure in
  `Pattern::mapped_pitches` so `map_step`/`map_note` do not duplicate it; keep trailing canonical
  rest behaviour and regression tests unchanged. Hoist the sorted A-minor triad table above the
  loops in `randomise.rs`'s chord test.
- [x] **Top-band geometry cleanup.** Make `KEY_WELL` private and extract one shared helper for the
  stacked-arrow + well band cells used by `tempo_stepper_cells` and `key_stepper_cells` (no
  second restatement of half-band geometry). Keep existing layout tests green.
- [x] **Roll test cleanup.** Use `roll::is_black_key` (make it public with doc) instead of the
  test's hand-kept closure; make marker detection require the rect to be inside the gutter
  (`rect.max.x <= r.gutter.right()` etc.); add a G MAJ case proving an in-key black key (F#) gets
  accent ink + marker while out-of-key black keys stay dim; update the `song_key_live.rs` module
  doc to mention the appended roll tests.
- [x] **RANDOM box test cleanup.** In `random_box_live.rs`, make the
  `with_key_off_or_song_key_off_the_scale_picker_and_random_behaviour_are_unchanged` test either
  rename to name `NOW` or add the `REPEAT RANDOM` click assertion it promises; add KEY to the
  mapped-detail tooltip target list if that list exists for RandomBox controls. Verify disabled
  KEY pointer cursor stays gated on `key_available || learning`.
- [x] **Tests/gates/commit.** Covering tests above plus full gates; commit.

## Task 2: Deferred docs and plan bookkeeping

**Files:** `docs/guide/src/26-the-sampler.md`, `docs/guide/src/10-performance-row.md`,
`docs/guide/check.sh` (only if pins need it), `plans/phase 75/01-song-key-and-force-key.md`.

- [x] Update `26-the-sampler.md` FORCE NOW row and `10-performance-row.md` harmonic walkthrough to
  mention preserved velocities and that a rest's stored pitch snaps too / dirtying follows any
  pitch change (match `20-reference` wording). Keep `./docs/guide/check.sh` green and update pins
  only where wording changes pinned facts.
- [x] Remove stale `Control::RandomKey` references from the historical Task 6 body of
  `plans/phase 75/01-song-key-and-force-key.md` (the variant was removed in the final fix wave);
  keep progress history intact.
- [x] Run `./docs/guide/check.sh` and cargo gates; commit.

## Progress

- [x] Task 1 — complete (commit 8679a44f; gates green: nextest, clippy, fmt; plan Progress recorded by Task 2)
- [x] Task 2 — complete (guide FORCE NOW wording in 26-the-sampler and 10-performance-row, stale `Control::RandomKey` references removed from the historical plan; guide check and cargo gates green; commit "clean up deferred phase 75 docs and plan bookkeeping")
