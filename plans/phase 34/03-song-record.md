# 34.03 — Song record

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "Recording: targets, arming and passes", "The timeline face and note editing").

## What is wrong today

- 34.02 records only into the selected bank pattern (`CLIP`). There is no `SONG` target, no arrangement
  writes from live events, no pattern-switch capture and no simultaneous clip+song take.
- `Arrangement` has only the basic placement ops (`place_bank`, `move`, `resize`, `remove`); it cannot
  split/isolate a bar, clone a linked/repeated bar into an owned clip, clear bars or record a linked
  pattern launch.
- Record passes end only by transport transition; a looping song needs per-loop pass boundaries and
  take history in `UNDO REC`.

## Design

### Arrangement record helpers — `src/arrangement.rs`

Pure ops, each sanitising and unit-tested (all preserve existing placements outside the bar unless
stated; allocated owned ids are `max existing ClipId + 1`):

- `pub fn isolate_bar(&mut self, device: usize, bar: u32) -> bool` — ensures the placement covering `bar`
  is a 1-bar placement at `start_bar == bar`: a longer/repeated placement is split into before/after
  pieces sharing its `ClipRef`; other placements are untouched. Returns false when no placement covers
  the bar.
- `pub fn clear_bar(&mut self, device: usize, bar: u32) -> bool` — removes/trims the placement covering
  `bar` so the bar is empty; owned clips left unreferenced are dropped by `sanitize`.
- `pub fn clear_bars(&mut self, device: usize, start: u32, end: u32) -> bool` — clears a bar range.
- `pub fn owned_bar(&mut self, device: usize, bar: u32, seed: Pattern) -> ClipId` — after isolating:
  if the bar's placement is already an owned 1-bar placement referenced only by that placement, return
  its id; otherwise allocate a new `OwnedClip { id, pattern: seed }` and point the bar's 1-bar placement
  at `ClipRef::Owned(id)` (a linked placement is replaced; a repeated owned placement gets a unique
  copy so the other bars keep theirs). Returns the id of the bar's owned clip.
- `pub fn record_launch(&mut self, device: usize, bar: u32, id: PatternId) -> bool` — the bar is a
  linked placement of `id`: if a linked placement of the same id ends exactly at `bar` (contiguous, on
  that device), extend its `bars` by 1; otherwise isolate/clear the bar and insert a 1-bar
  `Placement { start_bar: bar, bars: 1, clip: ClipRef::Bank(id) }`. Bars after `bar` are untouched.
- `pub fn restore_arrangement_bar(&mut self, device: usize, bar: u32, source: &Arrangement)` — copy the
  bar's placement/clip state from `source` for Replace pass resets (used for loop passes; the controller
  handles non-loop per-bar clearing).

### Song record in `record::Controller` — `src/record.rs`

- `SONG` target enabled in `request_record`: if source is `Pattern` and `targets.song` is on → notice
  `SONG RECORD NEEDS SONG MODE` (even when `clip` is also armed; nothing starts). If source is `Song`
  and `targets.song` is on, passes record arrangement; when both targets are on one pass writes both
  (clip folded one-bar, song bar-aware) with **one** snapshot and one undo entry.
- **Snapshot**: for a song-target pass `RecordSnapshot.arrangement = Some(rack.arrangement().clone())`
  in addition to the armed tracks' selected bank patterns when `clip` is armed. `session_base` captures
  the same at the beginning of a recording session (all armed targets). `RecordSnapshot`'s `banks`
  holds only clip-armed tracks; restore order: arrangement first, then banks, then publish every
  restored current pattern and mark `SongSync` dirty.
- **Per-event timing** (song source, absolute ticks):
  - `bar = event.tick / TICKS_PER_BAR`, `bar_tick = event.tick % TICKS_PER_BAR`.
  - A note-on in bar `B` on a device with its `NOTE` arm on: ensure the bar's target pattern exists:
    - Overdub: if `B` has a placement, `arrangement.isolate_bar(device, B)` then seed from the bar's
      existing clip pattern (linked bank slot content resolved from the live `state.pattern()` if the
      slot is current, else `bank.get`, or the owned clip's pattern); if `B` is empty, seed
      `Pattern::empty_in(selected bank pattern's grid)`; call `owned_bar(device, B, seed)`. Add/merge the
      note with the same `apply_note_event` rules as 34.02, using cell
      `arrangement::cell_of_tick(bar_tick, seed.grid)`. Only bars receiving a note-on get an owned clip.
    - Replace: on the first write in bar `B` of the pass, `arrangement.clear_bar(device, B)` and create
      an empty owned clip with the selected bank pattern's grid (`owned_bar(device, B, Pattern::empty_in(grid))`),
      then write. Bars with no event are untouched.
  - Note length for the song target is clamped to the **end of the starting bar** (`cells - start_cell`);
    a note-off arriving in a later bar closes the pending note at the bar end and never creates or
    extends a clip in the next bar. `close_pending` at pass end likewise clamps to the starting bar.
  - **Pattern-switch capture**: while a song-target pass records, each frame compare each device's
    `bank.current()` against the value last observed (`last_bank[device]`, seeded at pass start). On a
    change, compute the target bar: the next bar line if the playhead is mid-bar, or the current bar if
    the playhead tick is exactly on its bar line; call `arrangement.record_launch(device, target_bar, PatternId::of(current))`
    immediately (so `SongSync`/the renderer plays it at that bar), record `launch_bar[device] = target_bar`,
    and mark the pass as having written. At each later bar line `B` of the pass while that launch is
    active, call `record_launch(device, B, id)` so the linked placement extends through the recorded
    bars. A pattern switch with `SONG` target off does nothing to the arrangement.
  - **Replace vs Overdub region rule for looping passes**: when `loop_on` and the song source loops, a
    loop traversal is one pass. In `Replace`, the pass's first write restores the loop bar range
    `[loop_in, loop_out)` from `session_base`'s arrangement (and resets clip-armed tracks' selected
    patterns from `session_base`'s banks) before applying the write; the pre-pass snapshot pushed for
    undo is the current state at that moment (the previous pass's result), so `UNDO REC` walks pass by
    pass back to pre-loop. In `Overdub`, no reset: each pass merges into the previous and pushes its
    pre-pass snapshot at its first write. A zero-event pass changes nothing and pushes nothing.
- **Song pass boundaries** in `pump` (extends 34.02):
  - `Loop` wrap (`loop_on` and playhead bar wraps from `loop_out - 1` back to `loop_in`, or tick jumps
    backward) ends the pass and immediately starts the next at `loop_in` with the same armed set,
    `session_base` and `mode`.
  - Non-loop recording runs until transport stops/pauses/source switches/seek; stop/pause/source ends
    the pass (commit if wrote), seek ends the pass (keeps it) and does not keep recording.
  - Source switch while `Armed` or `Recording` cancels/ends via the same transition rule as 34.02.
  - Pattern launches at the pass's bar line require no `NOTE` arm: any device in the rack while a
    song-target pass is recording captures its switch (design: pattern switches while `SONG` record is
    armed and playing); `NOTE` arm gates notes only.
- **Both armed**: in Song source with `CLIP` and `SONG` targeted, each event writes the clip target
  (cycle from 34.02, folded `event.tick % TICKS_PER_BAR`) and the song target (above), and pattern
  switches only affect the arrangement; one shared `RecordSnapshot` (`banks` + `arrangement`) is
  pushed at the pass's first write; lazy Replace resets both clip patterns and arrangement region from
  `session_base`; `UNDO REC` restores both.

### Face and wiring

- `ui/timeline.rs` header gains the `SONG` record-target key beside `CLIP`, lit when
  `panel.record.targets.song`; both can be lit. When `SONG` target is armed but the source is `PATTERN`
  the key's lit state stays armed and pressing `RECORD` prints the notice above. `CLIP`/`SONG` tips
  updated. No new shortcuts beyond existing `RECORD`/`UNDO REC`.
- `main` passes the controller and rack through; `SongSync` marks dirty after arrangement writes; record
  writes set the controller's internal "recording write" flag so they are not treated as manual edits
  for undo clearing. Main's `note_manual_edit` calls remain for real manual edits and loads; the
  controller's `pump` refreshes `timeline_view.arrangement` when it wrote (main mirrors after pump).

## Files and interfaces

- Modify `rust/crates/acid-app/src/arrangement.rs` (isolate/clear/owned/record_launch/restore helpers
  + tests).
- Modify `rust/crates/acid-app/src/record.rs` (`Controller` song-target passes, loop passes, pattern
  switch observation, snapshots/arrangement restore, both-armed rules, notices).
- Modify `rust/crates/acid-app/src/ui/timeline.rs` (`SONG` target key), `src/main.rs` (mirror refresh
  after record pump, `SongSync` dirty), `src/ui/tips.rs` (target tips).
- Tests: extend `tests/record.rs` with song-target cases (new `tests/song_record.rs` is fine if clearer),
  extend `tests/record_live.rs` for the `SONG` key, `tests/arrangement.rs` for new ops, and add a
  playback test that a recorded launch is audible at its bar via `tests/song_playback.rs` helpers.
- Guide page 30 song-record section, `15-keyboard.md`, `20-reference.md`, `check.sh` pins/screenshots.

## Tests

- `arrangement.rs` unit tests:
  - `isolate_bar_splits_before_and_after`: a 4-bar linked placement isolated at bar 2 becomes bars
    1..2, 2..3, 3..5 sharing `Bank(id)`; isolating a 1-bar bar is a no-op; no covering bar returns false.
  - `clear_bar_and_clear_bars_trim_neighbours`: clearing a bar in the middle trims/splits placements and
    drops unreferenced owned clips after sanitise.
  - `owned_bar_clones_linked_and_repeated_clips_but_reuses_an_existing_unique_bar`: linked bar becomes a
    new owned clip with the seed; a 4-bar owned repeat isolated at one bar gets a new id; calling again
    on that bar reuses its id; other bars keep the old clip.
  - `record_launch_extends_contiguous_linked_bars_and_replaces_only_that_bar`: a switch at bar 3 after
    linked bars 1..3 of the same id extends to 4; a different id replaces/is isolated at bar 3; bars
    after stay untouched.
  - `restore_arrangement_bar_copies_only_that_bar`.
- `tests/record.rs` / `tests/song_record.rs` (Rack + PanelState + Controller with `PlaybackSource::Song`
  and manual `publish_playhead`/transport):
  - `song_record_writes_each_recorded_bar_to_an_owned_clip`: start at bar 0 with note-ons in bars 0 and
    1 (different notes); arrangement gets owned 1-bar placements for both bars; linked bank clip is
    split/isolated and untouched outside recorded bars; notes land on nearest cells with lengths
    clamped to the bar.
  - `song_record_over_a_linked_clip_makes_that_bar_unique`: overdub into bar 2 of a linked 4-bar repeat
    → bar 2 becomes owned seeded with the linked pattern's content plus the new note; bars 1,3,4 remain
    linked and unchanged; bank pattern unchanged.
  - `replace_clears_a_bar_lazily_and_leaves_bars_without_events_alone`: Replace pass on bars 0..4 with
    notes only in bars 0 and 2 leaves bar 1 and bar 3 placements untouched; zero-event pass changes
    nothing, adds no undo.
  - `a_note_held_across_a_bar_line_truncates_at_its_starting_bar`: note-on bar 0 cell 12, note-off bar 1
    cell 4 → bar 0 owned clip with length clamped to bar end; bar 1 has no clip from that note.
  - `pattern_switches_during_song_record_become_linked_placements_at_the_next_bar`: while recording in
    song source, change device bank selection mid-bar → arrangement gets linked `Bank(id)` placement at
    next bar, extends through following recorded bars, is audible from that bar; switch before record or
    with song target off writes nothing.
  - `both_targets_armed_write_clip_and_song_in_one_pass_with_one_undo`: one pass records notes to the
    selected bank pattern folded per bar and to owned arrangement clips; undo once restores both
    patterns and arrangement exactly; Replace resets both from session_base lazily; zero-event pass
    changes neither.
  - `loop_record_keeps_a_pass_per_loop_traversal_and_undo_walks_back_takes`: looping `[0,2)`, Replace:
    pass 1 writes notes A, pass 2 writes B; arrangement plays pass 2 at loop end; `UNDO REC` restores
    pass 1, second undo restores pre-loop content; Overdub accumulates passes and undo steps back
    accumulation. Playhead tick wrap driven manually in the test.
  - `song_only_in_pattern_source_is_refused_and_song_source_pattern_switch_does_not_disturb_playback`
    (refusal notice; switch with target off leaves arrangement and compiled song unchanged).
  - `manual_edit_clears_undo_and_song_record_writes_do_not` (record, then timeline manual request →
    record undo cleared; while recording, record's own arrangement writes do not clear).
- Playback integration: recorded launch placement compiled via `SongSync` makes the renderer switch to
  the launched bank pattern at that bar (reuse 34.01's audio harness).
- `tests/record_live.rs`: `SONG` target cell drawn beside `CLIP`, click toggles
  `panel.record.targets.song` while keeping `clip`; both can be lit; tips include both; `CLIP`/`SONG`
  labels ASCII and inside header geometry.
- Guide/docs as above.

## Tasks

1. **Arrangement record helpers.** Add isolate/clear/owned/record_launch/restore ops and unit tests.
   Commit.
2. **Song target recording.** Extend `Controller` snapshot/restore with arrangement, per-bar owned
   writes, length clamping, lazy Replace/Overdub and both-armed single snapshot/undo; add integration
   tests. Commit.
3. **Pattern launches and loop passes.** Add bank-selection observation, next-bar launch writes and
   per-bar extension, loop-wrap pass boundaries/takes with `session_base` resets; add tests. Commit.
4. **Face target and wiring.** Add the `SONG` record key, tips, mirror refresh after pump and
   arrangement dirty/sync; add live tests and the playback integration test. Commit.
5. **Guide and gates.** Update guide page 30 song recording, keyboard/reference, check.sh and
   screenshot; run gates and record Progress. Commit.

## Non-goals

- No timeline note editor (opening/editing an owned clip with the machine editor) until 34.04; recorded
  content is edited through the existing face only for the current bank pattern.
- No automation recording (`AUTO` arm) until 34.05; no clip envelopes until 34.06.
- No take-lane UI/comping; takes are reachable through `UNDO REC` only.
- No punch markers, count-in click, quantise-off or notes spanning a bar line.
- No new save fields (arrangement v34 already carries placements/owned clips).

## Progress

- [x] Task 1: arrangement record helpers — added `isolate_bar`, `clear_bar`, `clear_bars`, `owned_bar`,
  `record_launch` in `src/arrangement.rs`; 4 unit tests in `tests/arrangement.rs` (isolate split/idempotent,
  clear/sanitise drop, owned reuse/copy, launch replace/extend). Ruling: no separate
  `restore_arrangement_bar`; loop Replace restores the whole pre-loop arrangement snapshot from
  `session_base` on the first write of a returning pass, which covers the loop range. `record_launch`
  clears the target bar before extending a contiguous same-id launch so it can never overlap a
  different clip (found by the new test).
- [x] Task 2: song target recording — `Controller` snapshots arrangement, writes per-bar owned clips
  with length clamped to the starting bar, Overdub seeds existing linked/owned bars and Replace clears a
  bar lazily, both targets share one snapshot/undo; `tests/song_record.rs` covers owned bars, linked
  isolation, lazy Replace, held-note truncation, both-armed undo.
- [x] Task 3: pattern launches and loop passes — `pump_song` observes each device's selected bank,
  writes linked launches at the next bar (current bar on a bar line), extends launches on later bar
  lines; loop wrap starts a new pass, Replace restores `session_base` arrangement on the returning pass,
  Overdub merges; `tests/song_record.rs` covers launches and loop takes/undo walking back to pre-loop.
- [x] Task 4: face target and wiring — `ui/timeline.rs` has the `SONG` header target key and
  `RecordSong` tip; `tests/record_live.rs` checks geometry, click toggle, paint text and tips;
  `tests/song_playback.rs::a_recorded_linked_launch_is_audible_from_its_bar` proves a recorded
  `record_launch` is audible from its bar. No mirror refresh code was needed beyond main's existing
  post-pump mirror; arrangement writes call `compile` + `publish_compiled` directly and mark dirty.
- [x] Task 5: guide and gates — guide page 30 gained "Recording into the song", keyboard page 15
  explains `R`/`UNDO REC`, reference page 20's stale "drawn, not wired yet" `R` row is fixed, and
  `docs/guide/check.sh` pins `owned clip`, `linked launch`, `loop traversal`, `pre-loop state`.
  Targeted tests green: `song_record` 8, `record` 14, `record_live` 6, `timeline_live` 10,
  `song_playback` 9, `arrangement` 12, `persist` 129, `tape_live` 3, guide check ok. Screenshot
  deferred to the phase docs pass (page 30 has no image reference). Full workspace gates at phase end.

- Branch review (fresh subagent): fixed three song-record blockers and added regression tests in
  `tests/song_record.rs`: Replace now clears a bar only on its first event in a pass (two notes in one
  bar both survive, via `cleared_song_bars`); pattern-switch capture is gated on `targets.song`; and
  an AUTO-only / RACK-AUTO-only arm can now start a pass (`armed_devices` includes auto arms).
  Ruling recorded: the plan's "reset to `session_base`" sentence for Replace is satisfied by restoring
  `session_base` on loop-returning passes while non-loop Replace clears each touched bar/session at
  first write, matching the approved spec.

- Final review mop-up (blockers): clip recording is gated on `targets.clip` (`clip_devices`,
  snapshot/reset/publish) and a separate `clip_wrote` flag prevents song-only, auto-only and
  pattern-switch-only Replace passes from publishing empty clip patterns and wiping the bank; song
  pattern switches, loop Replace launch clearing, song-target replacement first-touch and
  `owned_bar_with_envelopes` preservation are covered by new tests in `tests/song_record.rs`
  (20 tests). `reset_after_document_load` (stop transport, record.reset, sync, clear finished, seek
  start bar) and `clear_song_data` (clear envelopes + arrangement) are lib helpers used by every
  New/demo/song/rack load and covered by tests. `tests/song_record.rs` now also proves a song-only
  Replace, auto-only Replace, both-armed pattern-switch Replace, loop launch clearing, linked clip
  envelope copy and load reset; `tests/song_playback.rs::owned_clips...` now uses an audible live
  pattern so an empty bar's silence is actually proven.
