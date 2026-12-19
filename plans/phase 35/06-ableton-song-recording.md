# Ableton-style song recording — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make recording to the timeline work like Ableton: patterns keep playing while you record, the timeline takes over seamlessly, and only manual changes overwrite what is already recorded.

**Architecture:** The renderer already plays whatever the compiled song contains (`AudioRenderer::song_pattern_for`: placement or silence). While a record pass is armed or running, `arrangement::compile` fills every gap bar with the device's live pattern, so the audio thread needs no change and the takeover is seamless. The recorder writes the real linked clips at each bar line; a pass leaves existing placements untouched except where the player switched pattern, played notes, or moved automation.

**Tech Stack:** Rust; `acid-app` (record controller, arrangement compiler, egui timeline face), `acid-core` patterns; no new dependencies.

**Spec:** [`docs/superpowers/specs/2026-12-18-ableton-song-recording-design.md`](../../docs/superpowers/specs/2026-12-18-ableton-song-recording-design.md)

## Global Constraints

- `SAVE_VERSION` stays 36; no new persisted fields; the fill is compile-time only and never saved.
- No change to the audio rendering path (no new per-block branches, no allocations); `tests/no_alloc.rs` and sample-identical playback tests stay green untouched.
- `CLIP` recording semantics, note/automation arms, mute (device-global), and learn targets stay as they are.
- No `_` arm on catalogue enums; notices go through `PanelState::notice`; panels tested through `draw_panel`/common helpers.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`. Kill any app/Xvfb started for screenshots.

## Review Focus

The five inputs most likely to bite a person, in order, with the test that pins each (added in the owning task):

1. **A pattern switch in the last moment of a bar** — the next bar must sound the new pattern and the written clip must be the new pattern. Task 3: `a_switch_just_before_the_bar_line_sounds_and_writes_the_new_pattern`.
2. **Recording past the end of an unlooped song** — the fill must cover beyond `end_bar` while `record_extend` rolls, or the dry bar returns. Task 2: `the_filled_compile_covers_gap_bars_past_the_song_end_while_armed`.
3. **Punch-in at a `BAR`-chosen bar from `PATTERN` source** — the pass starts at that bar, earlier material is untouched, and the sound never stops. Task 2: `song_record_starts_a_takeover_pass_from_pattern_source_at_the_chosen_bar`.
4. **A muted device over gaps** — no fill entry, nothing written, silence; unmute resumes filling. Task 1: `a_muted_device_gets_no_fill_placements`; Task 3: `muted_gaps_stay_empty_until_the_device_is_unmuted`.
5. **A pause mid-pass** — the take survives, and resuming does not double-write the bar line. Task 4: `a_pause_holds_the_pass_and_resuming_continues_the_same_take`.

---

## What is wrong today

`SONG`-target recording refuses in `PATTERN` source (`SET SOURCE SONG`), the pass-start capture overwrites whatever was at the start bar, bar-line extension clears bars the player never touched, and the next bar's clip is published on a UI frame after the bar line, so the speaker runs dry for a bar while the pass keeps writing. The spec's "Intent and why" has the full account.

## Design

The spec is the design. The plan adds the precise mechanics:

- **Fill.** `arrangement::RecordFill { start_bar: u32, patterns: BTreeMap<usize, Arc<Pattern>> }` on the `Rack` (UI-thread only; `set_record_fill`/`record_fill`). `compile` fills gap runs in `[start_bar, horizon)` per rack device — including devices with no arrangement track — one `CompiledPlacement` per contiguous gap run: pattern = the fill's `Arc`, clip = `ClipRef::Bank(PatternBank::id_of(device.bank.current()))`, envelopes = the device's current slot's clip envelopes. Horizon = `loop_out` when looping, else `max(end_bar, start_bar + 8)`. Muted devices get no entry and no fill.
- **Arming / takeover.** `RECORD` with neither target lit defaults to song capture (lights `SONG`). In `PATTERN` source the pass does not refuse: arming publishes the filled compile, and at the pattern's next bar wrap (existing `position == 0` detection) the controller flips `set_source(Song)`, `request_seek(playhead_bar * TICKS_PER_BAR)`, `publish_playhead`, then `start_pass`. In `SONG` source arming is as today. Cancel and `end_pass` clear the fill.
- **The pass.** Per bar line, per unmuted device: if the bank changed since the last bar, write `record_launch(device, bar, current_id)` (overwrites — the manual change); else if no placement covers `bar`, write it (gap fill); else leave the placement untouched. Muted devices write nothing and drop their eager launches. The pass-start capture writes only into gaps. Notes/automation write as today.
- **Ending.** `RECORD`/`STOP` end the pass, transport keeps playing. A pause holds the pass. `UNDO REC` drops the real writes via the pass snapshot. REPLACE no longer resets the arrangement (per-traversal or at pass start); it keeps its per-bar note semantics.

## Files and interfaces

- Modify: `rust/crates/acid-app/src/arrangement.rs` (RecordFill + compile fill), `rust/crates/acid-app/src/device.rs` (Rack field/accessors), `rust/crates/acid-app/src/record.rs` (request_record, pump, pump_song, start_pass, begin_write, end_pass, Controls default), `rust/crates/acid-app/src/ui/timeline.rs` + `src/ui/tips.rs` (face/tips wording), `docs/guide/src/30-song-and-timeline.md`, `docs/guide/check.sh`, `plans/phase 35/00-phase-35.md`.
- Test: `rust/crates/acid-app/tests/song_record.rs`, `rust/crates/acid-app/tests/record.rs` (rewrite notice assertions), `rust/crates/acid-app/tests/timeline_live.rs` (SONG default), unit tests in `arrangement.rs`.

---

### Task 1: The fill in the compiler

**Files:**
- Modify: `rust/crates/acid-app/src/arrangement.rs`, `rust/crates/acid-app/src/device.rs`
- Test: unit tests at the bottom of `rust/crates/acid-app/src/arrangement.rs` (`mod tests`)

**Interfaces:**
- Consumes: `compile(arrangement, rack)`, `CompiledPlacement`, `ClipRef::Bank`, `PatternBank::id_of`, `device.clip_envelopes(slot)`, `Arrangement::loop_in/loop_out/loop_on/end_bar`, `Rack::devices()`.
- Produces:
  - `pub struct RecordFill { pub start_bar: u32, pub patterns: std::collections::BTreeMap<usize, std::sync::Arc<acid_core::pattern::Pattern>> }` (device number → live pattern; absent = no fill).
  - `Rack::record_fill(&self) -> Option<&arrangement::RecordFill>` and `Rack::set_record_fill(&mut self, Option<arrangement::RecordFill>)` — plain field on `Rack`, never saved, never read off the UI thread.
  - `compile` fills gap runs in `[fill.start_bar, horizon)`; horizon = `arrangement.loop_out` when `loop_on`, else `arrangement.end_bar().max(fill.start_bar + 8)`.

- [ ] **Step 1: Write the failing tests** in `arrangement.rs::mod tests`, using `Rack::from_saved(&SavedState::default())` and a hand-built `Arrangement`:
  - `the_fill_covers_gap_bars_and_leaves_existing_placements_alone`: arrangement with a placement on bars 0..2 for device 1; `set_record_fill(start_bar=0, patterns={1: Arc<Pattern>})`; `compile` → `placement_at(1, 0)` is the real clip, bars 2..10 are one filled placement with the fill's pattern and `ClipRef::Bank(current id)`, `end_bar` unchanged.
  - `a_device_without_a_track_gets_a_filled_track_while_the_fill_is_set`: rack device 2 absent from `arrangement.tracks`; compile → `track(2)` exists, all bars in the horizon covered.
  - `a_muted_device_gets_no_fill_placements`: fill map without device 1 → no track 1 placements beyond the real ones.
  - `the_fill_horizon_is_the_loop_region_when_looping`: `loop_on`, `loop_in=2`, `loop_out=4` → bars 4+ have no fill.
  - `clearing_the_fill_restores_the_unfilled_compile`: `set_record_fill(None)` → gap bars are absent again.
- [ ] **Step 2: Run and verify they fail** — `cargo test -p acid-app --lib` (fill assertions on `CompiledSong` missing placements).
- [ ] **Step 3: Implement `RecordFill`, the Rack field/accessors, and the compile fill.** Walk each rack device's real placements; for each uncovered bar run in the horizon push one `CompiledPlacement { start_bar, end_bar, pattern: fill Arc clone, clip: ClipRef::Bank(id_of(current)), envelopes: Arc::new(device.clip_envelopes(current).to_vec()) }`; keep `placements.sort_by_key` and `tidy` invariants (no overlap — fills only land where nothing exists).
- [ ] **Step 4: Run and verify they pass** — same command; then `cargo test -p acid-app --test no_alloc`.
- [ ] **Step 5: Commit** — `git add rust/crates/acid-app/src/arrangement.rs rust/crates/acid-app/src/device.rs && git commit -m "phase-35: fill timeline gaps in the compiler during a record pass"`.

### Task 2: One-button arming and the Pattern-source takeover

**Files:**
- Modify: `rust/crates/acid-app/src/record.rs`
- Test: `rust/crates/acid-app/tests/song_record.rs`, `rust/crates/acid-app/tests/record.rs`

**Interfaces:**
- Consumes: Task 1's `Rack::set_record_fill`, `SongRuntime::{set_source, request_seek, publish_playhead}`, `Rack::compile_song`, `device.state.position`, `device.state.pattern()`, `device.state.is_muted()`.
- Produces:
  - `RecordTargets::default()` → `RecordTargets { clip: false, song: true }` (in `Controls::default`, record.rs).
  - `Controller::set_song_fill(&mut self, rack: &mut Rack, panel: &PanelState) -> bool` — build `RecordFill { start_bar: current song bar, patterns: unmuted devices' `state.pattern()` clones }`, `set_record_fill` only when the map changed, `rack.compile_song()` when it did; returns whether it changed.
  - `request_record` no longer notices `ARM CLIP OR SONG` or `SET SOURCE SONG`: neither target lit → `targets.song = true`; `ARM A TRACK` still refuses clip-only with no arms.
  - `pump` `Phase::Armed`, source `Pattern`, on the `position == 0` wrap: `set_source(Song)`, `request_seek(song_bar * 96)`, `publish_playhead(song_bar * 96)`, then `start_pass`. `Phase::Armed → Idle` (cancel) and `end_pass` clear the fill (`set_record_fill(None)` + `compile_song`).

- [ ] **Step 1: Write the failing tests** in `song_record.rs`:
  - `song_record_starts_a_takeover_pass_from_pattern_source_at_the_chosen_bar`: `rack()` (source defaults `Pattern`), `ui::transport::step_song_bar(&mut rack, &mut panel, 1)` three times (playhead at bar 3); `controller.request_record(&mut rack, &mut panel)` — no notice, phase `Armed`; then store `rack.devices()[0].state.position = 5` and `pump` once (so `last_position` is nonzero), store `position = 0` and `pump` again (the wrap); assert `source == Song`, `playhead_tick == 3 * 96`, phase `Recording`, bars 3.. have linked clips of the current pattern, bars 0..2 untouched.
  - `record_defaults_to_song_capture_when_no_target_is_lit`: `panel.record.targets = RecordTargets::default()` with both off; `request_record` arms with `targets.song == true` and no `ARM CLIP OR SONG` notice.
  - `the_filled_compile_covers_gap_bars_past_the_song_end_while_armed`: arrange one real bar at bar 0; arm in song source with the playhead at bar 0; assert `rack.song_runtime().compiled_snapshot().placement_at(1, 5)` is `Some` while armed and `None` after `end_pass`.
  - `a_song_sync_republish_keeps_the_fill`: while armed, swap the live pattern (`device.state.set_pattern(new Arc)`) and `SongSync::sync(&rack)`; the fresh compiled snapshot still fills bar 5.
  - In `record.rs`: rewrite `no_targets_armed_notices_arm_clip_or_song` (≈line 412) to the defaulting behaviour; delete the `SET SOURCE SONG` assertion (≈line 427) in favour of the takeover test above.
- [ ] **Step 2: Run and verify they fail** — `cargo test -p acid-app --test song_record --test record`.
- [ ] **Step 3: Implement** the default, `set_song_fill`, the request_record gates, and the Armed-wrap flip+seek. Call `set_song_fill` at arming (when `targets.song`), at the start of every `pump` while `Armed`/`Recording`, and clear it in the cancel branch and `end_pass`. Verify `SongRuntime::record_extend` is still set while `Armed`/`Recording` (the existing pump does this; the takeover must not skip it).
- [ ] **Step 4: Run and verify they pass** — `cargo test -p acid-app --test song_record --test record`; existing `song_record` tests that assert the old pass-start capture may now fail and are adjusted in Task 3, so run the full file and record any Task 3 fallout.
- [ ] **Step 5: Commit** — `git add rust/crates/acid-app/src/record.rs rust/crates/acid-app/tests/song_record.rs rust/crates/acid-app/tests/record.rs && git commit -m "phase-35: one-button record and the pattern-source takeover"`.

### Task 3: Gap-filling writes; existing material untouched

**Files:**
- Modify: `rust/crates/acid-app/src/record.rs`
- Test: `rust/crates/acid-app/tests/song_record.rs`

**Interfaces:**
- Consumes: `record_launch`, `Arrangement::placement_at(device, bar)`, `last_song_bank`, `last_song_muted`, `song_launch` (eager-launch cancelation stays).
- Produces: `start_pass`'s initial capture writes a device only when `placement_at(number, bar).is_none()`; `pump_song`'s bar-line rule becomes: per unmuted device at `bar`, `bank_changed` → `record_launch(number, bar, current)` (overwrites; manual change), else `placement_at(number, bar).is_none()` → `record_launch(number, bar, current)` (gap fill), else leave it. Muted devices: drop eager launch, write nothing.

- [ ] **Step 1: Write the failing tests**:
  - `a_pass_over_existing_clips_leaves_untouched_bars_bit_for_bit`: pre-place linked bars 0..3 (`place_bank`); run a pass from bar 0 with no switches; after `end_pass`, bars 0..3 keep their original `ClipRef`s, bars 4.. are linked clips of the current pattern.
  - `a_switch_over_an_existing_clip_overwrites_only_from_the_next_bar_line`: pre-place bars 0..5; switch bank mid-bar-2; bar 3 has the new id, bars 0..2 keep the old, bar 4+ extends the new.
  - `a_switch_just_before_the_bar_line_sounds_and_writes_the_new_pattern`: switch at tick 94 of bar 2; bar 3's written clip and the compiled snapshot at bar 3 are the new pattern (Review Focus 1).
  - `muted_gaps_stay_empty_until_the_device_is_unmuted`: mute at pass start; bar 1..3 stay empty and unfilled; unmute mid-bar-3 → bar 4 has the pattern.
  - Update `muted_track_is_skipped_at_pass_start_and_written_when_unmuted` and `song_performance_capture_extends_switches_and_honours_mute` only where the new gap rule changes their expectations (they record into an empty arrangement, so most assertions stand).
- [ ] **Step 2: Run and verify they fail** — `cargo test -p acid-app --test song_record`.
- [ ] **Step 3: Implement** the two rule changes (`start_pass` condition, `pump_song` bar-line rule). Keep the eager-launch mute cancelation from `muting_cancels_an_eager_switch_launch…` intact.
- [ ] **Step 4: Run and verify they pass** — `cargo test -p acid-app --test song_record`.
- [ ] **Step 5: Commit** — `git add rust/crates/acid-app/src/record.rs rust/crates/acid-app/tests/song_record.rs && git commit -m "phase-35: record only changes over existing timeline material"`.

### Task 4: Pause holds the pass; REPLACE resets removed

**Files:**
- Modify: `rust/crates/acid-app/src/record.rs`
- Test: `rust/crates/acid-app/tests/song_record.rs`

**Interfaces:**
- Consumes: `pump`'s `Phase::Recording` branch, `begin_write`, `session_base`.
- Produces: `Phase::Recording` + `!playing` ends the pass only when the transport is `Stopped` (a `Paused` transport keeps the phase and state; the next bar line after resume continues the same take). `begin_write`'s `Replace` arrangement-reset block (`self.passes > 0` → `*rack.arrangement_mut() = base`) is deleted; the clip-target and clip-envelope resets stay.

- [ ] **Step 1: Write the failing tests**:
  - `a_pause_holds_the_pass_and_resuming_continues_the_same_take`: start a pass, write bar 0; `rack.set_transport(Paused)` + `pump` → phase still `Recording`; `set_transport(Playing)` + `pump` across the next bar line → bar 1 written; `end_pass`; `UNDO REC` drops both bars as one take (Review Focus 5).
  - `replace_keeps_earlier_pass_bars_on_a_loop_traversal`: loop 0..4, pass 1 writes gap bars; let it wrap into pass 2 under `Replace`; bars from pass 1 survive.
- [ ] **Step 2: Run and verify they fail** — `cargo test -p acid-app --test song_record`.
- [ ] **Step 3: Implement** the two changes; verify the pause change against `pump`'s `was_playing`/`last_song_tick` bookkeeping so a resume does not re-trigger a bar write for the bar the pass paused in.
- [ ] **Step 4: Run and verify they pass** — `cargo test -p acid-app --test song_record --test record`.
- [ ] **Step 5: Commit** — `git add rust/crates/acid-app/src/record.rs rust/crates/acid-app/tests/song_record.rs && git commit -m "phase-35: pause holds a take; replace stops resetting the arrangement"`.

### Task 5: Face, guide, and gates

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs` (SONG key lamp defaults), `rust/crates/acid-app/src/ui/tips.rs` (`RecordSong` tip: "Arms recording onto the arrangement timeline" → "RECORD captures the arrangement timeline; the pattern plays wherever the timeline is empty"), `docs/guide/src/30-song-and-timeline.md` (recording sections: takeover, gap filling, only-changes-overwrite, one-button RECORD, pause holds a take, REPLACE note semantics), `docs/guide/check.sh`, `plans/phase 35/00-phase-35.md` (add 06 entry).
- Test: `rust/crates/acid-app/tests/timeline_live.rs` (`the_song_target_defaults_lit_and_recording_needs_no_target_arming`).

**Interfaces:**
- Consumes: Task 2's `Controls` default. No new API.

- [ ] **Step 1: Write the failing live test**: a fresh `PanelState` → `panel.record.targets.song` is true, `clip` false; the SONG key paints lit; clicking SONG off and on still toggles; pressing `RECORD` (deck cell via common `click`) with SONG off and CLIP off re-lights SONG and arms (assert `panel.record.phase == Armed` and `targets.song` true after the frame).
- [ ] **Step 2: Run and verify it fails** — `cargo test -p acid-app --test timeline_live`.
- [ ] **Step 3: Implement** the tip wording; the timeline key needs no code change if Task 2's default drives the lamp (`lit: state.record.targets.song` already). Rewrite guide page 30's `## Recording into the song` and `## Playing the song` sentences that name the old gates (`SONG recording requires SONG playback source`, pre-loop REPLACE reset); update `check.sh`: replace the `'pre-loop state'` pin with the new wording, guard `SONG recording requires SONG playback source`, and pin `'takes over'` + `'only what you change'` + `'fills the gaps'` (exact phrases as written on the page). Grep every remaining `SET SOURCE SONG`/`ARM CLIP OR SONG` mention in tests and the guide and remove.
- [ ] **Step 4: Run and verify they pass** — `cargo test -p acid-app --test timeline_live`, then the full gates from the repo root: `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check && cd .. && ./docs/guide/check.sh`.
- [ ] **Step 5: Screenshot check.** Run the guide screenshot recipe (fresh `TAKKA_ACID_DATA_DIR`, verified 2000×1400 display) and look at the timeline face: if the `SONG` lamp's new default state changes the picture, retake `timeline.png` and update its `img/README.md` row; kill the app and Xvfb afterwards.
- [ ] **Step 6: Commit** — `git add rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/tests/timeline_live.rs docs/guide/src/30-song-and-timeline.md docs/guide/check.sh "plans/phase 35/00-phase-35.md" && git commit -m "phase-35: one-button face, guide and gates for Ableton-style recording"`.

## Non-goals

- No session-view launch grid, per-pattern mute, or scenes; no `CLIP` recording change; no automation model change; no save-format change; no renderer change. REPLACE's whole-lane automation and clip-target resets are retained as documented rough edges.

## Progress

- [x] Task 1: the fill in the compiler — done. `RecordFill` + `Rack::record_fill`/`set_record_fill` + `compile` gap fill (unit tests in `arrangement.rs::tests`); full gates green. Ruling: horizon = `loop_out` when looping, else `max(end_bar, start_bar).saturating_add(8)`, because the test's bars 2..10 for end_bar=2/start=0 and the spec's "end_bar plus a few bars' margin" both say +8 past the later of the two (the formula text's `start_bar+8` gave 8).
- [x] Task 2: one-button arming and the Pattern-source takeover — done. `RecordTargets` defaults `{clip:false, song:true}`; neither target lit sets `song=true`; `ARM CLIP OR SONG`/`SET SOURCE SONG` gone; `set_song_fill` called at arming and every Armed/Recording pump; Armed Pattern bar wrap flips source, seeks and publishes playhead before `start_pass` (only when `targets.song`; clip-only Pattern recording keeps Pattern source); fill cleared on cancel/end/pump-stop/idle. New song_record tests + rewritten record.rs refusal test; record_live's SONG-click test adjusted for the lit default. Ruling: `armed_acid`/clip-only tests set explicit `{clip:true, song:false}` because SONG now defaults lit. Ruling: `record_defaults_to_song_capture_when_no_target_is_lit` sets both targets off explicitly (the plan's "with both off" conflicts with `RecordTargets::default()` being `song:true`).
- [x] Task 3: gap-filling writes; existing material untouched — done. `start_pass` writes only into uncovered bars and no longer creates a launch entry; `pump_song` keeps switch launch entries overwriting onward and gap-fills uncovered bars of unmuted devices only (muted skip). Tests: `a_pass_over_existing_clips_leaves_untouched_bars_bit_for_bit`, `a_switch_over_an_existing_clip_overwrites_only_from_the_next_bar_line`, `a_switch_just_before_the_bar_line_sounds_and_writes_the_new_pattern`, `muted_gaps_stay_empty_until_the_device_is_unmuted`; Ruling: bank_changed at a bar line is carried by the existing eager-switch block (`target_bar` = bar or bar+1) plus the persistent launch entry, not by a second comparison in the bar-line loop (a duplicate comparison would overwrite the bar the switch was made in when tests jump straight to that bar). Ruling: the last-moment switch test passed before the change because the eager switch already publishes bar+1; it stays as the Review Focus 1 regression pin. Reproduce tests changed only by the gap rule; existing mute/switch tests stayed green untouched.
- [x] Task 4: pause holds the pass; REPLACE resets removed — done. `pump` ends a Recording pass only when transport is `Stopped`; `Paused` keeps `Recording` and preserves `was_playing` so the next bar line after resume continues the same take without rewriting the paused bar. `begin_write`'s Replace arrangement reset is deleted; clip-target and clip-envelope resets stay. Tests: `a_pause_holds_the_pass_and_resuming_continues_the_same_take`, `replace_keeps_earlier_pass_bars_on_a_loop_traversal`.
- [x] Task 5: face, guide, and gates — done. `RecordSong` tip rewritten; guide page 30's `## Recording into the song` rewritten (takeover, gap filling, only-changes-overwrite, one-button RECORD, pause holds a take, REPLACE note semantics); `check.sh` pins `takes over`/`only what you change`/`fills the gaps` and guards the removed `SONG recording requires SONG playback source` / `pre-loop state` claims; phase 00 state updated; new live test `timeline_live::the_song_target_defaults_lit_and_recording_needs_no_target_arming` (fresh SONG lit, lamp colour lit/unlit, click toggles, deck RECORD with both off re-lights SONG and arms). Ruling: `timeline.rs` needed no code change — Task 2's default already drives `lit: state.record.targets.song`; screenshot check: no `timeline.png` exists in `docs/guide/src/img` or any page, so there was no picture to retake and no `img/README.md` row to update; full gates green.
- Review (fresh subagent on the branch diff vs main): 3 Important findings, all fixed RED→GREEN. (1) REPLACE loop traversal with an auto arm still reset the arrangement to `session_base` in `pump_song`'s automation sampling — now samples `rack.arrangement().clone()`; test `replace_keeps_earlier_pass_bars_on_a_loop_traversal_with_automation`. (2) A switch over an existing multi-bar clip left following bars old in the compiled snapshot until a bar line late — the switch/become-audible trigger now clears existing placements from `target_bar` onward before `record_launch`; `a_switch_over_an_existing_clip_overwrites_only_from_the_next_bar_line` asserts the compiled next-bar pattern is new. (3) A pause after the playhead crossed a bar line dropped that bar's write — paused frames no longer advance `last_song_tick`/`last_song_bar`; test `a_pause_across_a_bar_line_writes_that_bar_on_resume`. Also fixed: `undo_last_record` clears the fill before restore (`undo_during_a_pass_drops_the_fill_from_the_compiled_snapshot`), the guide's `STOP` sentence, and the stale `RecordMode` tip; added `cancel_and_stop_while_armed_clear_the_fill` and `clip_only_pass_from_pattern_source_keeps_pattern_source`. Deferred minors: reset-after-load/device-removal rely on the next Idle pump to clear the fill; `RecordFill` equality omits current slot/envelopes (SongSync/publish rescues); no mixer-block dry-bar test or real-mute unit for `RecordFill` (covered indirectly by `muted_gaps_stay_empty_until_the_device_is_unmuted`). Full gates green after fixes: `cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`.
- Full-branch review (fresh subagent, 32-file diff): Important fixed — `clear_song_fill` no longer flips `panel.dirty` (tearing down a compile-time preview is not a document edit), and `reset_after_document_load` clears `Rack::record_fill` before compiling; test `arming_cancelling_and_resetting_do_not_dirty_the_session`. `set_song_fill`/`clear_song_fill` dropped the dead `_panel` parameter (`set_song_fill` is now a private associated fn). Deferred minors unchanged: reset/device-removal fill teardown is now explicit on document load but device removal still relies on the Idle pump; `RecordFill` equality omits slot/envelopes; no mixer-block dry-bar test or real-mute unit. Full gates green after fixes.
