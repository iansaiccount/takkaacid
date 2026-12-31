# Drum Groups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make drum-machine choke groups a per-kit voice setting (`Off`, `1..=4`) with a small cycling
button on the left of every grid row, and ship the factory kits' hats grouped.

**Architecture:** `KitVoice` gains `group: u8` (`0` = Off, `1..=MAX_GROUP`); `DrumMachine::hit` reads the
group from the current `Kit` instead of the removed `Drum::choke_group()`. `kit.json` stores the group
with a legacy default for older documents. The drum face draws a group button in the left of each row's
label gutter and cycles the mapped voice's group through `kits::edit`.

**Tech Stack:** Rust workspace (`acid-core` + `acid-app`), egui/eframe panel, serde JSON kit documents.

**Spec:** `docs/superpowers/specs/2026-12-31-drum-groups-design.md`

## Global Constraints

- No locks, allocations, or new atomics on the audio path; the audio thread reads the current `Kit` from
  the existing `ArcSwap`.
- No new font glyphs: labels are ASCII `OFF`, `1`, `2`, `3`, `4`.
- No `_` arm on any catalogue enum (`Drum`, `Control`, etc.); matches over `Drum` are written out in full.
- The new group button is **not learnable**: no `PerformanceTarget`, no template entry, and clicks are
  ignored while `LEARN` is choosing.
- Every new control explains itself on hover; add one `tips::Control` entry.
- Kit edits go through `kits::edit`, so a factory kit copies itself under a free name on the first edit.
- Gates after each task: `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- Guide edits also run `./docs/guide/check.sh` from the repo root.

## Review Focus

- **Same group chokes, different/Off does not:** a long voice in group `g` must be cut by a later hit in
  group `g`; a hit in group `h != g` or group `0` must leave it ringing, and an ungrouped voice must never
  choke anything.
- **All four groups exist:** groups `1..=4` each choke within themselves, and the cycle from `4` returns to
  `OFF` (no fifth group, no panic on out-of-range stored values).
- **Legacy kit documents:** `kit.json` without a `group` field loads with `CHH`/`OHH` in group 1 and all
  other voices Off; out-of-range values clamp to 4.
- **Learn mode safety:** clicking the group button while `LEARN` is choosing changes no group and does not
  copy a factory kit; the button is not picked as a learn target.
- **Factory-kit edit rule:** the first group-button click on a factory/Init kit copies the kit under a free
  name exactly like a dial move, and the next clicks edit that copy.

---

### Task 1: Core drum-group catalogue, engine choke from the kit, factory kit groups

**Files:**
- Modify: `rust/crates/acid-core/src/drums.rs`
- Modify: `rust/crates/acid-app/src/kits.rs`
- Test: `rust/crates/acid-core/src/drums.rs` (unit module), `rust/crates/acid-core/tests/drums.rs`,
  `rust/crates/acid-app/tests/kits.rs`

**Interfaces:**
- Produces:
  - `acid_core::drums::GROUP_LABELS: [&str; 5] = ["OFF", "1", "2", "3", "4"]`
  - `acid_core::drums::MAX_GROUP: u8 = GROUP_LABELS.len() as u8 - 1` (equals `4`)
  - `acid_core::drums::group_label(group: u8) -> &'static str` (clamps to `MAX_GROUP` before indexing)
  - `acid_core::drums::next_group(group: u8) -> u8` (`OFF -> 1 -> 2 -> 3 -> 4 -> OFF`; clamps input first)
  - `KitVoice.group: u8`, default `0`, placed after `mute` in the struct and in `KitVoice::default()`
  - `Drum::choke_group()` is removed.
  - `kits::FactoryVoice` gains a private `group: u8` and a private `const fn grouped(voice: FactoryVoice,
    group: u8) -> FactoryVoice`.
- Consumes: existing `Kit`, `KitVoice`, `DrumMachine::hit`.

- [x] **Step 1: Add failing core tests**

In `rust/crates/acid-core/tests/drums.rs` (using existing helpers `kit_with`, `playing`, `pattern_of`,
`noise`, `rms`, `SR`, `STEP`), update the existing tests that relied on the hardcoded hat group and add:

```rust
#[test]
fn a_voice_in_a_group_chokes_only_another_in_the_same_group() {
    // Long sustained sample on OpenHat in group 2; a silent ClosedHat in group 1 hitting later must leave it
    // ringing, while a sudden voice in group 2 must cut it. (Set `group: 1` on the existing hat tests too.)
}

#[test]
fn all_four_groups_choke_and_are_independent() {
    // For group in 1..=4: long voice in OpenHat with group, silent strike in ClosedHat with the same group,
    // pattern OpenHat at step 0 and ClosedHat at step 1; assert the later RMS < before * 0.05.
    // Then cross-group: OpenHat group 4, ClosedHat group 1, assert later RMS > before * 0.3 (not choked).
}

#[test]
fn an_ungrouped_voice_never_chokes_or_is_choked() {
    // Long OpenHat with group 0, later silent ClosedHat with group 0 (and separately with group 1):
    // the open tail keeps ringing (later RMS > before * 0.3).
}
```

Update the existing tests `an_open_hat_is_choked_by_a_closed_one`, `a_muted_hat_still_chokes_an_open_one`
and `a_mapping_plays_the_targets_choke_group` to give their `OpenHat`/`ClosedHat` `KitVoice` literals
`group: 1` (the mapping test's Kick stays `..KitVoice::default()` = 0).

In `rust/crates/acid-core/src/drums.rs` tests, replace the hardcoded `choke_group` assertions in
`the_sixteen_voices_are_labelled_and_chase_in_one_group` with assertions that:
- `GROUP_LABELS == ["OFF", "1", "2", "3", "4"]` and `MAX_GROUP == 4`;
- `group_label(0) == "OFF"`, `group_label(2) == "2"`, `group_label(9) == "4"`;
- `next_group(0) == 1`, `next_group(3) == 4`, `next_group(4) == 0`;
- `KitVoice::default().group == 0`.

In `rust/crates/acid-app/tests/kits.rs`, add:

```rust
#[test]
fn factory_kits_ship_the_hats_in_group_one() {
    for kit in factory_kits(48_000.0) {
        for drum in Drum::ALL {
            let expected = match drum {
                Drum::ClosedHat | Drum::OpenHat => 1,
                Drum::Kick | Drum::Snare | Drum::Rim | Drum::Clap | Drum::LowTom
                | Drum::MidTom | Drum::HighTom | Drum::Crash | Drum::Ride | Drum::Cowbell
                | Drum::LowConga | Drum::HighConga | Drum::Clave | Drum::Shaker => 0,
            };
            assert_eq!(kit.voices[drum.index()].group, expected, "{}: {drum:?}", kit.name);
        }
    }
}
```

- [x] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-core --test drums` (expect compile failure: no `group` field,
`Drum::choke_group` still present).
Run: `cd rust && cargo nextest run -p acid-app --test kits factory_kits_ship_the_hats_in_group_one`
(expect compile failure: no `group` field).

- [x] **Step 3: Implement the core catalogue and kit-driven choke**

In `rust/crates/acid-core/src/drums.rs`:
- Add `GROUP_LABELS`, `MAX_GROUP`, `group_label`, `next_group` near the top (after imports / before
  `Drum`), with doc comments:
  - `MAX_GROUP` derived from `GROUP_LABELS.len()`, no second literal;
  - `group_label` and `next_group` clamp `group` to `MAX_GROUP` before using it.
- On `Drum`: remove `choke_group(self) -> u8` entirely; update the `ClosedHat`/`OpenHat` and `Drum` doc
  comments that mention `Drum::choke_group` to say a kit may group any voice and the hats ship grouped.
- On `KitVoice`: add `pub group: u8` after `pub mute: bool`, documented as `0` = Off, `1..=MAX_GROUP` =
  chokes the other voices in the same group on a hit; set `group: 0` in `Default`.
- In `DrumMachine::hit`: replace the hardcoded group lookup with the kit's:
  ```rust
  let drum = self.mapping[trigger.index()];
  let group = self.kit.voices[drum.index()].group;
  if group != 0 {
      for other in Drum::ALL {
          if other != drum && self.kit.voices[other.index()].group == group {
              self.voices[other.index()].release();
          }
      }
  }
  ```
  Keep the existing comments about fading through release and muted voices still choking.

In `rust/crates/acid-app/src/kits.rs`:
- Add `group: u8` to `FactoryVoice`; `const fn shaped(...)` sets `group: 0`.
- Add `const fn grouped(voice: FactoryVoice, group: u8) -> FactoryVoice` setting `group`.
- In `FACTORY`, wrap the `808`, `909` and `Acoustic` `CHH.wav` and `OHH.wav` rows in `grouped(..., 1)`;
  leave every other voice as plain `shaped(...)`.
- In `decode`, set `group: voice.group` on the constructed `KitVoice`.

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-core` and
`cd rust && cargo nextest run -p acid-app --test kits`. All pass.

- [x] **Step 5: Run gates and commit**

Run: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Commit the task changes (including the plan Progress update from the child).

---

### Task 2: Persist the group in `kit.json` with legacy and clamp rules

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/kits.rs`

**Interfaces:**
- Consumes: `acid_core::drums::{MAX_GROUP, Drum, ...}`, `KitVoice.group`.
- Produces: `KitVoiceDoc.group: Option<u8>` with `#[serde(default)]`, serialized as an integer (via
  `Some(...)`) directly after `mute` and before `file`; legacy `None` resolves in `read_kit`.

- [x] **Step 1: Write the failing persistence tests**

In `rust/crates/acid-app/tests/kits.rs`:
- In `test_kit()`: set `kick.group = 3;` and `kit.voices[Drum::Snare.index()].group = 2;`.
- In `a_kit_round_trips_through_its_folder()`: assert `kick.group == 3` and
  `loaded.kit.voices[Drum::Snare.index()].group == 2`.
- In `a_kit_is_a_document_and_one_file_per_sampled_voice()`: add `"\"group\""` to the ordered field list
  between `"\"mute\""` and `"\"file\""`.
- In `a_kit_written_by_hand_loads_its_own_wav()`: keep its JSON without a `"group"` key; after loading
  assert `kick.group == 0`, `loaded.kit.voices[Drum::ClosedHat.index()].group == 1` and
  `loaded.kit.voices[Drum::OpenHat.index()].group == 1`. Update the test comment: `group` is the one
  optional field (older documents predate it and keep the hat choke); every other field is still
  required.
- Add:

```rust
#[test]
fn a_kit_group_above_four_clamps_and_a_stored_group_round_trips() {
    // Save `test_kit()` (Kick 3, Snare 2), rewrite kit.json so Kick's "group" is 9 and Snare's is 2,
    // load; assert Kick 4, Snare 2.
}
```

- [x] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test kits`. Expected: compile failure for `group`
field/test or the missing document field.

- [x] **Step 3: Implement the document field**

In `rust/crates/acid-app/src/persist.rs`:
- Import `MAX_GROUP` beside `Drum`/`FilterKind` in the `acid_core::drums` use line.
- In `KitVoiceDoc`, add `#[serde(default)] pub group: Option<u8>,` after `pub mute: bool,` and before
  `pub file: String,`; update the struct doc comment to say `group` is `None` only when an older document
  omitted it, and that the writer always writes `Some(...)`.
- In `write_folder`, set `group: Some(kit.voices[slot].group)` in the `KitVoiceDoc` initializer.
- In `read_kit`, resolve:
  ```rust
  voice.group = entry
      .group
      .map(|group| group.min(MAX_GROUP))
      .unwrap_or_else(|| legacy_group(drum));
  ```
  Add a private `fn legacy_group(drum: Drum) -> u8` with a full `match` over every `Drum` variant (no
  `_` arm): `Drum::ClosedHat | Drum::OpenHat => 1`, every other variant `=> 0`; document it as the
  pre-groups kit's fixed hat choke.

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-app --test kits`. All pass.

- [x] **Step 5: Run gates and commit**

Run: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Commit with the Progress update.

---

### Task 3: Group button on the drum grid, hover tip, and live tests

**Files:**
- Modify: `rust/crates/acid-app/src/ui/drum_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/src/ui/drum_panel.rs`, `rust/crates/acid-app/src/ui/tips.rs`,
  `rust/crates/acid-app/tests/drum_live.rs`

**Interfaces:**
- Produces:
  - `drum_panel::group_rect(l: &layout::PanelLayout, drum: Drum) -> Rect`
  - `tips::Control::DrumGroup`
- Consumes: `acid_core::drums::{group_label, next_group}`, `edit_voice`, `kits::edit`.

- [x] **Step 1: Write failing geometry and live tests**

In `rust/crates/acid-app/src/ui/drum_panel.rs` tests, add:

```rust
#[test]
fn the_group_button_sits_left_of_every_label_inside_its_row() {
    let l = l();
    for drum in Drum::ALL {
        let row = row_band(&l, drum);
        let group = group_rect(&l, drum);
        let label = label_rect(&l, drum);
        assert!(row.contains_rect(group), "{drum:?}'s group button escapes its row");
        assert!(row.contains_rect(label), "{drum:?}'s label escapes its row");
        assert!(group.right() < label.left(), "{drum:?}: group button overlaps the label");
        assert!(
            label.right()
                <= cell_rect(&l, drum, 0, Grid::Sixteenth.steps_per_bar()).left() + 0.01,
            "{drum:?}'s label overlaps the first cell"
        );
    }
}
```

In `rust/crates/acid-app/tests/drum_live.rs`, add tests:
- `the_group_button_cycles_off_1_2_3_4_and_copies_a_factory_kit`:
  - `SharedState::new()`, `drum_panel_state()`, `l = layout(screen())`.
  - Before clicking, paint and assert the text in `drum_panel::group_rect(&l, Drum::Kick)` is `"OFF"`.
  - Click `group_rect(&l, Drum::Kick).center()` once: assert `shared.kit().voices[Drum::Kick.index()].group == 1`, the kit name is no longer the factory/Init name, `panel.kit_dirty.contains(&1)`, `panel.dirty`, `panel.drum.selected == Drum::Kick` (a group click does not select another voice), and `shared.take_audition() == None` (not a sound). Painter shows `"1"` on that button.
  - Click three more times: group becomes 2, then 3, then 4 (kit name unchanged after the first copy).
  - Click a fifth time: group returns to 0 and the button prints `"OFF"`.
- `the_group_button_edits_the_mapped_voice_of_its_row`:
  - Set `shared.set_drum_mapping(swapped_mapping(Drum::Kick, Drum::OpenHat))` (helper already in
    `drum_live.rs`); click the group button on the `Kick` row; assert
    `shared.kit().voices[Drum::OpenHat.index()].group == 1` and
    `shared.kit().voices[Drum::Kick.index()].group == 0`.
- `a_learn_in_progress_does_not_turn_the_group_button`:
  - Warm up one frame with the pointer over `group_rect(&l, Drum::Kick).center()`; set
    `panel.learn = LearnStep::Choosing`; click the group button; assert the Kick group and kit name are
    unchanged and `panel.learn` is still `LearnStep::Choosing`.

In `rust/crates/acid-app/tests/drum_live.rs` existing geometry tests
`the_grid_has_sixteen_labelled_rows_and_sixteen_cells` and `the_grid_stays_hittable_at_both_scale_extremes`,
add assertions that `group_rect` is inside the row and to the left of `label_rect` (and positive size).

In `rust/crates/acid-app/src/ui/tips.rs` tests, update
`the_drum_face_has_its_own_help_for_every_control` to assert
`Control::DrumGroup.tip().title == "GROUP"` (and update its "nine controls" comment/list note to mention
the grid's group button is not a dial-row key and not learnable).

- [x] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test drum_live` and
`cd rust && cargo test -p acid-app --lib drum_panel` (or nextest for lib tests). Expect compile failure:
no `group_rect`, no `Control::DrumGroup`.

- [x] **Step 3: Implement the button and tip**

In `rust/crates/acid-app/src/ui/drum_panel.rs`:
- Add `const GROUP_SHARE: f32 = 0.32;` beside `LABEL` with a comment that it splits the label gutter
  into the group button (left) and voice label (right).
- Add `pub fn group_rect(l: &layout::PanelLayout, drum: Drum) -> Rect`: the left
  `grid_area(l).width() * LABEL * GROUP_SHARE` of the row band, full row height.
- Change `label_rect` to start at `group_rect(l, drum).right() + theme::GAP` and end at the old gutter
  right (`row.left() + grid_area(l).width() * LABEL`); keep it inside `row_band`.
- In `draw_grid`:
  - Load `let kit = shared.kit();` once per frame (or once per row if borrowing is simpler).
  - For each row, compute `let group = kit.voices[drum.index()].group;`.
  - Paint the group button at `group_rect(l, trigger)` (geometry is by trigger row, like `label_rect`):
    `ui.painter().rect_filled(rect, 1.5 * s, p.well)` and centered `acid_core::drums::group_label(group)`
    in `label_font(row)`, ink `p.led_accent` when `group != 0`, else `p.silkscreen_dim`.
  - Interact with Id `ui.scope_id().with(("drum-group", trigger.index()))`, `Sense::click()`;
    `tips::hover(&response, state.help(), tips::Control::DrumGroup);`.
  - If clicked and `!learning`: `edit_voice(state, shared, drum, |voice| voice.group =
    acid_core::drums::next_group(voice.group));` (mapped voice, same as mute/dials; no select, no
    audition, no learn pick).
- Keep `DrumKey::ALL` at two entries (the group button is not in the dial row).

In `rust/crates/acid-app/src/ui/tips.rs`:
- Add near `DrumHit`:
  `DrumGroup => Tip { title: "GROUP", what: "Which drum group this voice chokes with: OFF leaves it alone, and a hit in a group fades the other voices in the same group. Click to cycle OFF, 1, 2, 3 and 4.", shortcut: None },`

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-app --test drum_live` and the library tests
(`cargo nextest run -p acid-app --lib`). All pass.

- [x] **Step 5: Run gates and commit**

Run: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Commit with the Progress update.

---

### Task 4: Guide, pinned facts, and screenshots

**Files:**
- Modify: `docs/guide/src/22-the-drum-machine.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/10-performance-row.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/README.md`
- Regenerate: `docs/guide/src/img/drum-face.png`, `docs/guide/src/img/drum-playing.png`

**Interfaces:** none (documentation and pictures only).

- [x] **Step 1: Update the guide pages**

- In `22-the-drum-machine.md`, in **The grid** section after the label/mute paragraph, add a paragraph
  explaining: each row has a small **group button** on the left of its label showing `OFF`, `1`, `2`,
  `3` or `4`; a click cycles `OFF -> 1 -> 2 -> 3 -> 4 -> OFF`; a hit in a group fades every other voice
  in the same group through its release, so the last hit is the one heard (the closed hat cuts the open
  hat when both are in group 1); voices not in a group (`OFF`) are unaffected; a click does not select
  or sound the voice, and the button is not learnable. Mention the factory kits ship `CHH` and `OHH` in
  group 1.
- In `22-the-drum-machine.md`, **`SWAP` and `RESET`** section: add that each row's group button resolves
  and edits the mapped voice like the label's mute and the dials.
- In `22-the-drum-machine.md`, **Learning a drum control** section: say the grid's group button is not
  learnable and a click on it while `LEARN` is choosing changes nothing.
- In `22-the-drum-machine.md`, **What is not here** "No layering" bullet: remove the old claim that a
  hat's choke group — the closed hat cuts the open one — is the only layering; rephrase the bullet to say
  a second strike on the same voice retriggers rather than stacking, and grouping voices with the group
  button (above) is how a pair such as hats sounds like one.
- In `22-the-drum-machine.md`, **The kits** section: mention `kit.json` records each voice's group.
- In `20-reference.md` "The drum machine's face" paragraph: add the group button (`OFF`, `1`..`4`, click
  cycles, not learnable), and update the "each of those nine controls explains itself on hover" wording
  to include the group button on hover (ten controls in the face's help, while only the nine teachable
  ones are learn targets). Keep the teachable list as it is (no group target).
- In `10-performance-row.md`, the `SWAP` paragraph: add the row's group button to the controls that
  resolve the mapped voice.

- [x] **Step 2: Pin the guide facts**

In `docs/guide/check.sh`, add a Phase 72 block near the other phase blocks:
- positive pins for:
  - a `group button` on the grid row with the choices `OFF`, `1`, `2`, `3`, `4` and the cycle;
  - that a hit in a group fades/chokes the other voices in the same group, and an ungrouped voice is
    unaffected;
  - that the button is not learnable;
  - that the factory kits ship `CHH` and `OHH` in group 1;
- a gone guard for the retired sentence `a hat's choke group` (the old hardcoded-hat claim).

Run `./docs/guide/check.sh` from the repo root until it passes.

- [x] **Step 3: Retake the two drum pictures**

Follow `docs/guide/src/img/README.md`'s recipe and the `AGENTS.md` screenshot rules. Use a fresh `Xvfb`
display and confirm `DISPLAY=:N xdotool getdisplaygeometry` says `2000 1400` before launching, and
`getwindowgeometry` says `1960x1340`. Kill the exact `Xvfb` PID and the `takka-acid` process at the end
and confirm `pgrep` prints nothing for both.

- `drum-face.png`: fresh `TAKKA_ACID_DATA_DIR`, launch, `+` then `DRUMS`, wait for notices to clear,
  park the pointer away, grab the window uncropped. The new left-hand group buttons (`OFF` on every row)
  must be visible.
- `drum-playing.png`: fresh `TAKKA_ACID_DATA_DIR`, `+` then `DRUMS`, write a hand-made pattern that shows
  a strike inside the lit column (`enter` on `KICK`, `shift+enter` for the accent, clicks on the `CHH`
  cells for a hat on every step — groups are not required to show the playhead, so the same recipe works),
  start the line with `space` (sent to the window), park the pointer, grab the grid band with the same
  `-crop 1896x574+32+466` crop (`grid_area` at 2×). The new group buttons must be visible in the crop.
  *(Superseded — the Task 4 Progress ruling records the actual crop `1896x525+32+453`.)*

- [x] **Step 4: Record the pictures and run the guide check**

Update the rows in `docs/guide/src/img/README.md` for `drum-face.png` and `drum-playing.png` with the
new date/state/command and add a short session note (fresh display, fresh data dir, crop command, kill
confirmation). Run `./docs/guide/check.sh` and confirm all checks pass. Confirm no `takka-acid` or
`Xvfb` process started by this task remains (`pgrep -x takka-acid`, `pgrep -a Xvfb`).

- [x] **Step 5: Run gates and commit**

Run from the repo root: `./docs/guide/check.sh`, and
`cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Commit with the Progress update.

---

### Task 5: Split the JUNIOR factory bank into instrument-type sections

**Files:**
- Modify: `rust/crates/acid-app/src/junior_banks.rs`
- Modify: `docs/guide/src/31-the-junior.md`
- Modify: `docs/guide/check.sh`
- Test: `rust/crates/acid-app/src/junior_banks.rs` (unit tests),
  `rust/crates/acid-app/tests/junior_banks.rs`, `rust/crates/acid-app/tests/junior_live.rs`

**Interfaces:**
- Produces: `FactorySection { key, title, voices }` catalogue in `junior_banks.rs`; section keys
  `factory:bass`, `factory:brass`, `factory:keys`, `factory:plucked`, `factory:organ`, `factory:strings`,
  `factory:winds`, `factory:percussion`, `factory:synth`, `factory:effects`; titles `Factory Bass`,
  `Factory Brass`, `Factory Keys`, `Factory Plucked`, `Factory Organ`, `Factory Strings`,
  `Factory Winds`, `Factory Percussion`, `Factory Synth & Pads`, `Factory Effects`.
- Keeps `FACTORY_BANK = "factory"` as the legacy key accepted for old saved sessions (removed
  `FACTORY_TITLE` if unused; update its test references).
- `banks(imported)` returns `TakkaJunior`, the ten factory section banks in the order above, then
  imported banks. `resolve` normalizes a legacy `factory` voice to its section key; wrong-section
  identities do not resolve.

- [x] **Step 1: Add failing bank tests**

In `rust/crates/acid-app/tests/junior_banks.rs`, update
`the_starter_bank_is_first_and_the_factory_bank_follows` and add
`the_factory_bank_is_split_into_instrument_sections_covering_all_128_presets`:

- `banks(&[])` has 1 starter + 10 factory sections; first is `TakkaJunior` with key `junior`; the next
  ten keys and titles are exactly the list above, in that order.
- The ten sections together hold 128 distinct names, no duplicates (`HashSet`/sort+dedup length 128),
  every section is non-empty, and every section has at most 24 voices (two pages of the 12-row card).
- `Factory Bass` contains `"OW Bass"`, `Factory Brass` contains `"Trumpet"`, `Factory Winds` contains
  `"Accordion"`, `Factory Percussion` contains `"Xylophone"`.
- Legacy `JuniorVoice { bank: "factory", name: "Trumpet" }` `has_voice` is true; `resolve` returns
  identity `{ bank: "factory:brass", name: "Trumpet" }` and patch named `"Trumpet"`.
- `JuniorVoice { bank: "factory:brass", name: "Trumpet" }` resolves; the wrong-section identity
  `{ bank: "factory:bass", name: "Trumpet" }` has `has_voice == false`.
- Existing `the_starter_bank_is_first...` assertions for `voices[0] == "Accordion"` / `[127] ==
  "Xylophone"` move to this coverage test (the flat factory list is gone).

In `rust/crates/acid-app/src/junior_banks.rs` unit tests, update
`the_banks_list_the_starter_then_the_bundled_factory_bank` and
`the_factory_bank_resolves_to_a_named_patch` to the section list and to the normalized identity
(`factory:brass` for `"Trumpet"`), while still asserting legacy `factory` resolves.

In `rust/crates/acid-app/tests/junior_live.rs`:
- Update `an_imported_junior_bank_plays_its_voice` to find the imported bank's menu slot from
  `panel.patch_card.banks` instead of assuming index 2 (it is now after the ten factory sections).
- Add `the_junior_factory_sections_fit_the_bank_menu_and_page_at_most_twice`:
  - open the JUNIOR patch card through the heading (`run_on` warm-up, `click` heading);
  - click the bank selector and paint; assert the painted text includes each of the ten section titles
    (e.g. `Factory Bass`, `Factory Brass`, ... `Factory Effects`), and the bank menu has room for the
    starter + ten sections;
  - using `patch_card_rows(card_rect(common::panel(), scale_of()), scale_of()).visible()`, assert every
    factory section needs `page_count(voices.len(), visible) <= 2` pages.

- [x] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test junior_banks` and
`cd rust && cargo nextest run -p acid-app --test junior_live`. Expected: FAIL because banks still have
one `Factory` bank, and `Factory Bass`/section titles are missing.

- [x] **Step 3: Implement the factory sections**

In `rust/crates/acid-app/src/junior_banks.rs`:
- Replace the single `BuiltInJuniorBank`/`ParsedJuniorBank` list with the parsed 128-voice factory data
  (`FACTORY_SYX`/`FACTORY_NAMES` or one `ParsedFactory` cached in `OnceLock`) and a
  `FactorySection` catalogue (`key`, `title`, `voices: &'static [&'static str]`) with the ten sections
  and exact members:
  - **Factory Bass** (`factory:bass`): Bass Pluck; OW Bass; Synth Bass I (unison); Synth Bass II.
  - **Factory Brass** (`factory:brass`): Brass; Brass & Strings; Brass Ensemble (A); Brass Ensemble (B);
    Brass III; Brass Set 1; Brass Swell; Fanfare; Meow Brass; Piccolo Trumpet; Trumpet.
  - **Factory Keys** (`factory:keys`): Chorus Funk; Clav (A); Clav (B); Dark Synth Piano;
    E. Piano with Tremolo; Elect. Piano I; Elect. Piano II; Funky I; Funky II; Funky III; Harpsichord 1;
    Harpsichord 2; Piano I; Piano II; Resonance Funk; Toy Rhodes.
  - **Factory Plucked** (`factory:plucked`): Bright Pluck; Dark Pluck; Donald Pluck; Guitar; Koto; Lute;
    Nylon Guitar; Pizzicato; Pluck Sweep; Surf's Up.
  - **Factory Organ** (`factory:organ`): Brassy Organ; Calliope; Combo Organ; Frontier Organ; Organ 1;
    Organ 2; Organ Bell; Organ I; Organ II; Owgan; Reedy Organ.
  - **Factory Strings** (`factory:strings`): Cello; High Strings (A); High Strings (B); Low Dark Strings;
    Moving Strings; String III; Strings; Violin; Violin (high).
  - **Factory Winds** (`factory:winds`): Accordion; Bass clarinet; Bassoon; Clarinet; English Horn;
    Flute / Horn; Flutes; Piccolo; Recorder; Sharp Reed.
  - **Factory Percussion** (`factory:percussion`): Celeste* (1 oct.up); Chorus Bell 2; Chorus Vibes;
    Chorused Bell; Clock Chimes* (1 oct. up); Drum Booms* (1 oct. down); Gong (play low chords);
    Hand Claps; High Bells; Melodic Taps; Perc. Pluck; Ping Bell; Pluck Bell; Shaker;
    Snare Drum (unison); Space Chimes; Steel Drums; Timpani (unison); Tom Toms (unison); Xylophone.
  - **Factory Synth & Pads** (`factory:synth`): Caverns; Choir; Dark Ensemble; Ethereal; Forbidden Planet;
    Lead I; Lead II; Lead III; Orchestral Pad; Phase Ensemble; Repeater; Rocket Men (A); Rocket Men (B);
    Sustainer; Synth Pad; Tomita.
  - **Factory Effects** (`factory:effects`): Auto Release Noise Sweep; Blizzard; Contact Wah; Dust Storm;
    FX Rise 1; FX Rise 2; FX Sweep; FX Sweep 1; Froggy; Glassy Wah; Going Up; Helicopter; Noise Sweep;
    Noise Sweep 2; Resonant Rise; Rolling Wah; Sweep I; Sweep II; Thud Wah; Thunder; Wah Release.
- On parse, assert the section catalogue covers every parsed factory name exactly once (128 unique
  names across the sections) and keep the existing provenance comments (`original data authored for
  takka-acid`, Roland Juno-106 factory preset bank, `junior_banks/CREDITS.md`, `not CC0`).
- `banks(imported)`: push `TakkaJunior`, then one `PatchBank` per section in order, then imported
  banks. Remove `FACTORY_TITLE` if nothing uses it (update tests). Keep
  `pub const FACTORY_BANK: &str = "factory"` documented as the legacy key.
- Identity/patch:
  - `find_identity`: for `want.bank == FACTORY_BANK`, accept any name in the section catalogue and
    return the normalized `JuniorVoice { bank: section.key, name }`; for a section key, accept only
    names belonging to that section; imported user banks unchanged.
  - `patch_for`: accept legacy `FACTORY_BANK` or any section key, find the name's index in the parsed
    128 factory voices, build the patch and set `patch.name`; imported unchanged.

In `docs/guide/src/31-the-junior.md`: explain the factory bank is split into ten `Factory ...`
instrument sections (list the section names), each one or two pages, with all 128 presets still there
(`Accordion` in `Factory Winds`, `Xylophone` in `Factory Percussion`); imported banks follow the
sections. Update `docs/guide/check.sh` JUNIOR pins to keep existing facts and add the section facts
(ten sections / one-or-two pages / section titles). Do not touch the JUNIOR face or screenshots.

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-app --test junior_banks`,
`cd rust && cargo nextest run -p acid-app --test junior_live`, and
`cd rust && cargo nextest run -p acid-app --lib junior_banks`. All pass. Run
`./docs/guide/check.sh` and confirm `guide: ok`.

- [x] **Step 5: Run gates and commit**

Run from the repo root: `./docs/guide/check.sh`, and
`cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Update the `## Progress` section with the Task 5 line and check off Task 5's checkboxes. Commit all
Task 5 changes on the branch. Stop after Task 5.

---

### Task 6: Drum trigger hit mask from the engine to SharedState

**Files:**
- Modify: `rust/crates/acid-core/src/drums.rs`
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`
- Test: `rust/crates/acid-core/tests/drums.rs`, `rust/crates/acid-app/src/state.rs` (unit tests),
  `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- `DrumMachine` gains a private `hit_mask: u16`; `DrumMachine::hit(trigger, accented)` ORs
  `trigger.bit()` before resolving the SWAP mapping (the bit is the **trigger row**, the grid row that
  fired). `Drums::take_hit_mask(&mut self) -> u16` returns and clears the mask; `Drums::panic` clears it.
- `SharedState` gains `drum_hits: AtomicU32` (initialized 0), plus
  `pub fn note_drum_hits(&self, rows: u16)` (OR into the word) and `pub fn take_drum_hits(&self) -> u16`
  (swap to 0 and return the low 16 bits). Clear it in `SharedState::panic`.
- `AudioRenderer::render_mono`, after rendering a `Machine::Drums` block, drains
  `drums.take_hit_mask()` and calls `state.note_drum_hits(hits)` when non-zero.

- [x] **Step 1: Add failing tests**

In `rust/crates/acid-core/tests/drums.rs` add
`every_strike_reports_its_trigger_row_until_taken`: pattern step 0 hits Kick and Snare, render a block,
assert `take_hit_mask()` has both bits and a second take is `0`; then `audition(Drum::ClosedHat)` and
render, assert only the ClosedHat bit; then `midi_note_on(Drum::OpenHat.midi_note(), false)` and assert
the OpenHat bit; then set the SWAP mapping Kick -> Snare, call `midi_note_on(Kick.midi_note(), false)`,
and assert the mask carries the **Kick trigger row** bit (not Snare's).

In `rust/crates/acid-app/src/state.rs` unit tests add a small test that `note_drum_hits(0b101)` then
`note_drum_hits(0b10)` drains `0b111` and then `0`; and `panic()` clears a pending hit mask.

In `rust/crates/acid-app/tests/mixer.rs`, extend `a_hit_is_heard_with_the_transport_stopped` to assert
no hit mask before the audition, then after the post-`request_audition` block that
`state.take_drum_hits() & Drum::Kick.bit() != 0` and the next take is 0. Add
`a_pattern_hit_and_a_midi_note_publish_their_trigger_rows`: a playing drum rack with `kick_bar()` on step
0 publishes the Kick bit after a render; after draining, pressing Snare's GM note (`state.notes.press`)
and rendering publishes the Snare bit.

- [x] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-core --test drums` and
`cd rust && cargo nextest run -p acid-app --test mixer`. Expected: compile failure for `take_hit_mask`,
`note_drum_hits`/`take_drum_hits`.

- [x] **Step 3: Implement the hit mask path**

In `rust/crates/acid-core/src/drums.rs`:
- Add `hit_mask: u16` to `DrumMachine`, initialize `0` in `DrumMachine::new`.
- In `DrumMachine::hit`, set `self.hit_mask |= trigger.bit();` (using the `trigger` parameter, not the
  mapped `drum`).
- Add `pub fn take_hit_mask(&mut self) -> u16` on `Drums` returning `std::mem::take(&mut
  self.machine.hit_mask)`, documented as trigger rows hit since last taken. Clear `hit_mask` in
  `Drums::panic`.

In `rust/crates/acid-app/src/state.rs`:
- Add `pub drum_hits: AtomicU32` beside `drum_mute`/`audition`, initialized `AtomicU32::new(0)`, with a
  doc comment that it is the trigger-row hit bits from the audio thread, drained by the panel.
- Add the two methods `note_drum_hits` and `take_drum_hits` near `request_audition`/`take_audition`,
  using `Ordering::Relaxed` like the surrounding code; `take_drum_hits` masks to `u16`.
- In `panic`, store 0 in `drum_hits`.

In `rust/crates/acid-app/src/audio/renderer.rs`:
- After the chunk render loop in `render_mono` (before or beside the position publish), if
  `&mut self.machine` is `Machine::Drums { drums, .. }`, take the hit mask and call
  `self.state.note_drum_hits(hits)` when `hits != 0`. Keep the render path allocation-free and exhaustive
  in the project's style.

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-core --test drums`,
`cd rust && cargo nextest run -p acid-app --test mixer`, and `cargo nextest run -p acid-app --lib state`.
All pass.

- [x] **Step 5: Run gates and commit**

Run: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Update the `## Progress` section with the Task 6 line and check off task 6 boxes. Commit on the branch.

---

### Task 7: Drum grid row flash, immediate triggers, MIDI wake, live tests and guide

**Files:**
- Modify: `rust/crates/acid-app/src/ui/drum_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs`
- Modify: `rust/crates/acid-app/src/main.rs` (MIDI repaint wake)
- Modify: `docs/guide/src/22-the-drum-machine.md`
- Modify: `docs/guide/check.sh`
- Test: `rust/crates/acid-app/tests/drum_live.rs`

**Interfaces:**
- Consumes: `SharedState::take_drum_hits() -> u16`, `Drum::bit()`.
- Produces:
  - `DrumView` gains `pub flash_until: [Option<std::time::Instant>; Drum::ALL.len()]`, a 140 ms pulse
    constant (`TRIGGER_FLASH`), and methods `flash(&mut self, drum: Drum, now: Instant)`,
    `flashing(&self, drum: Drum, now: Instant) -> bool`, `any_flashing(&self, now: Instant) -> bool`,
    `clear_flash(&mut self)`.
  - `PanelState.drum` stays the `DrumView`; the flash is panel view state, never saved/learnable.
- `ui::mod`'s Drums waiting-note arm flashes the recognized GM drum row on note-on (whether or not `STEP`
  is editing).
- `dispatch.rs`'s `FaceKey::Hit` and `drum_panel`'s `HIT` click flash the selected trigger row
  immediately as well as requesting the audition.
- `main.rs` `Midi::probe_if_due` receives `&egui::Context` and its connection closure calls
  `repaint.request_repaint()` when `MidiEvent::wakes_panel()` says the message should wake the panel —
  note messages and controller messages, while clock and transport stay silent (so a live pad or mapped
  controller wakes an idle frame).

- [x] **Step 1: Add failing live tests**

In `rust/crates/acid-app/tests/drum_live.rs` add:
- `a_drained_hit_lights_the_triggered_row_and_expires`: `shared.note_drum_hits(Drum::Clap.bit());`
  paint; assert Clap's label rect fill is `theme::palette(Scheme::Black).led_accent`, a stroked rect
  matching `row_band(&l, Drum::Clap)` exists in that accent, and `panel.drum.flashing(Drum::Clap,
  Instant::now())`; then set `panel.drum.flash_until[Drum::Clap.index()] = None` (or past) and paint;
  assert the label fill is no longer the accent and the accent row stroke is gone. Also assert a
  non-triggered row (Snare) keeps its normal face.
- `hitting_or_pressing_h_flashes_the_selected_row`: select Kick, click `key_cell(&l, DrumKey::Hit)` (or
  press `h` via `voice_press`/dispatch), assert `panel.drum.flashing(Drum::Kick, Instant::now())`; paint
  and assert an accent row stroke on Kick's `row_band`; also assert `shared.take_audition()` was
  requested (existing audition contract stays).
- `a_midi_note_flashes_its_drum_row`: push a GM Snare note into `shared.waiting.push(Drum::Snare.midi_note(),
  100)` (or `midi::message::handle`) and run a frame; assert `panel.drum.flashing(Drum::Snare, Instant::now())`
  and Snare's label is the accent plate in the painted output; a note outside the GM table flashes no
  row.

- [x] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test drum_live`. Expected: compile failure for missing
`flash_until`/`flashing`, no row accent.

- [x] **Step 3: Implement the row flash and wake**

In `rust/crates/acid-app/src/ui/drum_panel.rs`:
- Add `pub const TRIGGER_FLASH: std::time::Duration = std::time::Duration::from_millis(140);` and
  `fn trigger_band(p: &theme::Palette) -> egui::Color32 { faint(p.led_accent, 64) }` (private or pub as
  tests need only palette ink).
- Extend `DrumView` with `pub flash_until: [Option<Instant>; Drum::ALL.len()]`; default all `None`.
  Implement the four methods above using `now < until`, `flash` setting `now + TRIGGER_FLASH`, and clear.
- In `draw_grid`, capture `let now = std::time::Instant::now();`, drain
  `let hits = shared.take_drum_hits();` and for each trigger whose bit is set call
  `state.drum.flash(trigger, now)`. *(Superseded by the Trigger review in `## Progress`: the drain moved
  to `PanelState::drain_drum_hits`, called by `draw_panel` and `main::logic`; `draw_grid` only reads the
  flash state.)*
- In the row loop compute `let flashing = state.drum.flashing(trigger, now);` and:
  - when `is_selected || flashing`, paint the row band with `if flashing { trigger_band(p) } else { band }`
    (selected non-flashing keeps the current faint band) and paint the label rect with `p.led_accent`;
  - label text ink is `p.panel` when `is_selected || flashing`, else the existing muted/silk logic.
- After the playhead wash and before the step selection border, for each trigger that is flashing paint
  `ui.painter().rect_stroke(row_band(l, trigger), 2.0 * s, egui::Stroke::new(1.5 * s, p.led_accent),
  egui::StrokeKind::Inside)`.
- At the end of `draw_grid` (or draw), if `state.drum.any_flashing(now) || state.playing`, call
  `ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));` so the pulse/playhead animate.
- In `draw_dials`'s `HIT` click arm, before `shared.request_audition(selected_row)`, call
  `state.drum.flash(selected_row, std::time::Instant::now())` and `ui.ctx().request_repaint_after(16ms)`.

In `rust/crates/acid-app/src/ui/dispatch.rs` (`FaceKey::Hit`): flash `shared.drum_voice()` in `panel.drum`
with `Instant::now()` before `request_audition`.

In `rust/crates/acid-app/src/ui/mod.rs`:
- In the device-switch block (when `state.focused` changes), drain the new device's stale hit bits with
  `shared.take_drum_hits();` and call `state.drum.clear_flash();` so switching machines does not flash
  old hits.
- In the `Drums` arm of the waiting-note drain, resolve `let drum = Drum::from_midi_note(waiting.note);`
  once; when `waiting.on` and it is `Some(drum)`, call
  `state.drum.flash(drum, std::time::Instant::now())` before the editing/continue logic (so live notes
  flash with `STEP` off too). Keep the existing step-entry write/walk behavior unchanged.

In `rust/crates/acid-app/src/main.rs`:
- Thread `&egui::Context` from `logic` → `poll_midi(ctx)` → `Midi::probe_if_due(ctx)`.
- In `probe_if_due`, clone the context for the spawned probe thread and per connection; in the
  `MidiIn::open_named` closure, after `router.on_message`, if `midi::message::parse(bytes)` is a message
  that wakes the panel (`MidiEvent::wakes_panel`: note messages and controller messages), call
  `repaint.request_repaint()`. Clock and transport bytes stay silent and do not wake idle frames.

In `docs/guide/src/22-the-drum-machine.md`, in the grid section (or right after the playhead paragraph)
describe that a triggered row flashes: when the pattern, `HIT`/`h` or a MIDI pad fires a voice, that
row's label lights in the accent, the row band brightens and is outlined for a moment, so the row that
sounded is visible. In `docs/guide/check.sh`, add Phase 72 pins for that trigger flash wording (and keep
existing pins/gone guards intact). No screenshot retake is required: the static face and grid geometry
do not change.

- [x] **Step 4: Run tests to verify they pass**

Run: `cd rust && cargo nextest run -p acid-app --test drum_live`, the library tests
(`cargo nextest run -p acid-app --lib`), and `./docs/guide/check.sh`. All pass.

- [x] **Step 5: Run gates and commit**

Run: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Update `## Progress` with Task 7 and check off task 7 boxes. Commit on the branch.

---

## Progress

- Task 1 — done. `acid_core::drums` gained `GROUP_LABELS`/`MAX_GROUP`/`group_label`/`next_group`
  (both clamp out-of-range input to `MAX_GROUP`), `KitVoice.group` (default `0`), and `Drum::choke_group` was
  removed; `DrumMachine::hit` reads the group from the current kit and still fades through release, muted
  voices included. `kits::FactoryVoice` gained `group` and `grouped(...)`, with the `808`/`909`/`Acoustic`
  `CHH.wav`/`OHH.wav` rows in group 1. Tests: core unit module asserts the labels, clamping and cycle;
  `tests/drums.rs` has `a_voice_in_a_group_chokes_only_another_in_the_same_group`,
  `all_four_groups_choke_and_are_independent` and `an_ungrouped_voice_never_chokes_or_is_choked`, and the three
  existing hat/mapping tests now set `group: 1`; `tests/kits.rs` has
  `factory_kits_ship_the_hats_in_group_one`. Gates: nextest 3404 passed / 1 skipped, clippy clean, fmt clean.
  Rulings: the choke mechanism is unchanged (fade through release, muted voices still choke); `next_group` and
  `group_label` clamp; `legacy_group` is Task 2's.
- Task 2 — done. `persist::KitVoiceDoc` gained `#[serde(default)] pub group: Option<u8>` after `mute` and
  before `file`; `write_folder` always writes `Some(kit.voices[slot].group)`, and `read_kit` clamps a stored
  group to `MAX_GROUP` and resolves `None` through a full-match `legacy_group(drum)` (hats `1`, the other
  fourteen variants `0`, no `_` arm). `tests/kits.rs`: `test_kit()` carries Kick 3 and Snare 2, the round trip
  and document-order tests cover the field, `a_kit_written_by_hand_loads_its_own_wav` asserts the legacy hat
  default with no `"group"` key and its comment now names `group` as the one optional field, and
  `a_kit_group_above_four_clamps_and_a_stored_group_round_trips` clamps 9 to 4. Gates: nextest 3405 passed /
  1 skipped, clippy clean, fmt clean. Ruling: `KitVoiceDoc.group` is `Option<u8>` so a missing key (legacy)
  is distinguishable from an explicit `0` (Off); the JSON still carries a plain integer.
- Task 3 — done. `ui::drum_panel` gained `GROUP_SHARE` (0.32), `group_rect` (the left `LABEL * GROUP_SHARE` of the grid
  width, the row's full height) and a `label_rect` that starts at `group_rect(...).right() + theme::GAP` and ends at the old
  gutter right, clamped inside the row. `draw_grid` loads the kit once per frame and paints a `p.well` button per row with
  `group_label(group)` in `label_font(row)`, `p.led_accent` when grouped and `p.silkscreen_dim` for `OFF`; its Id is
  `("drum-group", trigger.index())`; a click while `!learning` cycles the row's mapped voice through `edit_voice` and
  `next_group`, selecting nothing and sounding nothing. `tips::Control::DrumGroup` (`GROUP`) is hover-only: no
  `PerformanceTarget`, no template entry, `DrumKey::ALL` stays 2. Tests: `drum_panel` unit test
  `the_group_button_sits_left_of_every_label_inside_its_row`; `tests/drum_live.rs` gained
  `the_group_button_cycles_off_1_2_3_4_and_copies_a_factory_kit`, `the_group_button_edits_the_mapped_voice_of_its_row`,
  `a_learn_in_progress_does_not_turn_the_group_button`, the `group_rect` assertions in
  `the_grid_has_sixteen_labelled_rows_and_sixteen_cells` and `the_grid_stays_hittable_at_both_scale_extremes`, and a
  `DrumGroup` case in `every_drum_control_explains_itself`; `tips` test asserts `DrumGroup.tip().title == "GROUP"` and that
  neither face mapping reaches it. Gates: nextest 3409 passed / 1 skipped, clippy clean, fmt clean. Rulings: the cycle test
  selects Snare before clicking row Kick's button, so "does not select" is a real assertion rather than the row's own voice
  already being selected; `every_drum_control_explains_itself` gained the group button so the hover is proved live too.
- Task 4 — done. Guide prose updated: `22-the-drum-machine.md` (the group button, the `OFF`/`1`..`4` cycle, the
  choke rule and factory hats in group 1, mapped-voice resolution under `SWAP`, the non-learnable rule in the grid
  and learning sections, `kit.json` recording the group, and the rephrased "No layering" bullet without the retired
  hardcoded-hat claim), `20-reference.md` (the group button plus ten face-help controls while only the nine
  teachable ones are learn targets) and `10-performance-row.md` (the row's group button resolves the mapped voice).
  `docs/guide/check.sh` gained a Phase 72 pin block (group button, choices and cycle, same-group fade, ungrouped
  unaffected, not learnable, factory hats grouped, `kit.json` group, mapped-voice resolution, ten-help/nine-teachable
  wording, no-layering phrase) and a `gone_re` guard for `a hat's choke group`. Screenshots retaken on a fresh
  `Xvfb :872` with fresh data dirs: `drum-face.png` (1960 × 1340 uncropped) and `drum-playing.png` (grid crop
  `1896x525+32+453 +repage` — the current `grid_area` at 2×, not the plan's stale `1896x574+32+466`, which would
  have cut `KICK`'s group button; both show the new `OFF`/`1` buttons). `img/README.md` rows and session note updated.
  Gates: `./docs/guide/check.sh` ok, nextest 3409 passed / 1 skipped, clippy clean, fmt clean; the throwaway
  `print_rects` example was deleted, the app and Xvfb were killed by exact PID, and `pgrep` showed no process of this
  task (only the pre-existing release instance). Ruling: crop `1896x525+32+453` follows the current grid geometry
  rather than the plan's stale `574/466`, whose top edge sits inside row 0 and would clip the group button.
- Task 5 — done. `junior_banks.rs` replaced the flat `Factory` bank with a `FACTORY_SECTIONS` catalogue of ten
  `FactorySection { key, title, voices }` sections (`factory:bass` … `factory:effects`, titles `Factory Bass` …
  `Factory Effects`), validated at parse time to cover every parsed factory name exactly once (128 unique). `banks()`
  emits `TakkaJunior`, the ten sections in catalogue order, then imported banks. `find_identity` accepts the legacy
  `FACTORY_BANK = "factory"` and normalizes it to the voice's section key, accepts a section key only for its own member
  names, and refuses a wrong-section identity; `patch_for` accepts legacy or section keys and builds from the parsed 128
  voices. `FACTORY_TITLE` was removed because the flat bank no longer exists. Tests: unit tests updated to the section
  list and the normalized `factory:brass` identity while still asserting legacy `factory` resolves; `tests/junior_banks.rs`
  pins the ten keys/titles, 128 unique names across non-empty sections of at most 24 voices, the four named section
  members, legacy normalization and section/wrong-section resolution; `tests/junior_live.rs` finds the imported bank's
  menu slot from `patch_card.banks` and adds `the_junior_factory_sections_fit_the_bank_menu_and_page_at_most_twice`.
  Guide: `31-the-junior.md` describes the ten `Factory ...` sections (one or two pages, `Accordion` in `Factory Winds`,
  `Xylophone` in `Factory Percussion`) and imports after the sections; `docs/guide/check.sh` keeps the existing JUNIOR
  pins and adds the section facts plus a gone guard for `Two built-in banks ship`. Gates: `./docs/guide/check.sh` ok,
  nextest 3411 passed / 1 skipped, clippy clean, fmt clean.
- Task 6 — done. `DrumMachine` gained a private `hit_mask: u16` set in `hit` from `trigger.bit()` before the SWAP
  mapping resolves the played voice, so the bit names the grid row that fired regardless of mapping; `Drums::take_hit_mask`
  returns and clears it and `Drums::panic` clears it (while `stop` leaves it, per the ruling). `SharedState` gained
  `drum_hits: AtomicU32`, `note_drum_hits` (one relaxed `fetch_or` per striking block, called by the renderer) and
  `take_drum_hits` (one relaxed swap, narrowed with `as u16`), cleared on `panic`; `AudioRenderer::render_mono` drains the
  mask after the chunk render loop through an exhaustive `Machine::take_drum_hits` helper (0 for every non-drum kind) and
  calls `note_drum_hits` only when non-zero, so the publish stays allocation-free and lock-free. Tests:
  `acid-core/tests/drums.rs` `every_strike_reports_its_trigger_row_until_taken` (pattern Kick+Snare, one take then 0,
  audition ClosedHat, GM OpenHat, and a Kick->Snare SWAP mapping still reports the Kick trigger row); `state.rs`
  `the_drum_hit_mask_accumulates_and_panic_clears_it`; `mixer.rs` extends `a_hit_is_heard_with_the_transport_stopped`
  (no mask before, Kick bit after the audition, second take 0) and adds
  `a_pattern_hit_and_a_midi_note_publish_their_trigger_rows` (sequenced Kick then GM Snare note). Gates: nextest 3415
  passed / 1 skipped, clippy clean, fmt clean. Rulings applied: the bit is the trigger row, not the mapped voice; the
  renderer publish is one relaxed call per non-zero block; `SharedState` stays in acid-app; `panic` clears the mask,
  `stop` does not.
- Task 7 — done. `drum_panel::DrumView` gained `flash_until: [Option<Instant>; Drum::ALL.len()]` with `TRIGGER_FLASH` (140 ms), `flash`, `flashing`, `any_flashing` and `clear_flash`; the flash is panel view state and is never saved or learnable. The panel drains the hit mask once a frame through `PanelState::drain_drum_hits` and lights each hit row: its label becomes an accent plate (even when unselected), its band brightens to `faint(led_accent, 64)`, and after the playhead wash a `1.5 * s` accent rect stroke frames the row before the step selection border; while any row flashes or the line runs, a 16 ms repaint is requested (the drain was first written in `draw_grid`, then moved to `draw_panel`/`main::logic` by the Trigger review below, so `draw_grid` now only reads `state.drum.flashing`). Direct triggers flash immediately too: `HIT` in `draw_dials` (plus the 16 ms repaint), `FaceKey::Hit` in `dispatch.rs`, and recognized GM drum note-ons in `ui::mod`'s Drums waiting-note arm (both step entry and live, before the `editing` guard). The device-switch block drains stale hit bits and clears flashes, so a machine switch cannot show the outgoing machine's hits. MIDI wake: `logic` threads `&egui::Context` through `poll_midi(ctx)` to `Midi::probe_if_due(ctx)`, whose spawned connection closure calls `repaint.request_repaint()` when `midi::message::parse(bytes)` is a message that wakes the panel (`MidiEvent::wakes_panel`: note messages and controller messages), so clock and transport bytes stay silent and do not wake idle frames. Tests (`tests/drum_live.rs`): `a_drained_hit_lights_the_triggered_row_and_expires` (drained Clap hit lights label/band/stroke, an untriggered Snare keeps its face, expiry clears both), `hitting_or_pressing_h_flashes_the_selected_row` (HIT click and `h` key both flash while still requesting the audition), and `a_midi_note_flashes_its_drum_row` (GM Snare lights its row, note 60 flashes nothing). Guide: `22-the-drum-machine.md` gained **The triggered row flashes.** in the grid section (pattern, `HIT`/`h` or a MIDI pad lights the label as an accent plate, brightens and outlines the band, follows the trigger row under `SWAP`, returns to rest after about 140 ms, and a live MIDI pad wakes an idle panel), with matching Phase 72 pins in `docs/guide/check.sh`. Rulings: no screenshot retake — the flash is transient and the static face and grid geometry are unchanged, so `drum-face.png` and `drum-playing.png` remain accurate; the new live tests warm up one frame first because the first frame showing a device is the device-switch block that drains stale hits. Gates: `./docs/guide/check.sh` ok, nextest 3418 passed / 1 skipped, clippy clean, fmt clean.
- Review — findings applied in one follow-up commit. 1) `SavedJunior.bank`'s doc comment in `persist.rs`
  was stale (it named only `junior`/`user:<name>`); now names `junior`, `factory:<slug>` (the ten factory
  sections), the legacy `factory` key, and `user:<name>` (no behavior change). 2) `README.md`'s JUNIOR
  paragraph claimed "Two banks ship"; now says `TakkaJunior` is self-authored and the 128-voice Juno-106
  factory data ships as ten `Factory ...` sections by instrument type, keeping the SysEx sentence and the
  guide pins intact. 3) `junior_banks::FactorySection` and `FACTORY_SECTIONS` made module-private (no
  external caller, AGENTS rule 9) and the redundant positional assertions on `listed[1]`/`listed[10]`
  replaced with first/last checks beside the `FACTORY_SECTIONS` zip. 4) `drums.rs`'s stale unit test name
  `the_sixteen_voices_are_labelled_and_chase_in_one_group` renamed to
  `the_sixteen_voices_are_labelled_and_the_group_catalogue_cycles`. 5) `img/README.md`'s `drum-playing.png`
  row now names `-crop 1896x525+32+453 +repage` as the current recipe and marks the old `1896x626+32+422`
  crop as superseded history (the `drum-face.png` row unchanged). 6) Coverage gaps filled: `tests/kits.rs`
  asserts an explicit `"group": 0` on `CHH` overrides the legacy hat default and loads as Off; the
  `drums.rs` unit test asserts `next_group(9) == 0`; `tests/persist.rs` adds
  `a_junior_factory_section_voice_round_trips_and_a_legacy_factory_bank_normalizes` (`factory:brass` /
  `Trumpet` round-trips; legacy `factory` / `Accordion` normalizes to `factory:winds` after fill); and
  `tests/junior_live.rs` extends `the_junior_factory_sections_fit_the_bank_menu_and_page_at_most_twice`
  to choose the `Factory Brass` menu row (slot 2) and click the `Trumpet` row (index 10), asserting the
  `Request::SetJuniorPatch` for `{ bank: "factory:brass", name: "Trumpet" }`. Look question left as
  approved: the `OFF` group button ink on the BLACK scheme stays `p.silkscreen_dim` per the spec; the
  reviewer flagged it as a look preference only, not a defect, so the drawing stood.
- Trigger review — findings applied in one follow-up commit. P1: stale hit-mask accumulation while the grid was
  hidden is fixed by `PanelState::drain_drum_hits(shared, visible, now)`, called once per frame from `draw_panel`
  after the device-switch block with `visible = kind == Drums && !timeline && !mixer`, which flashes each set bit
  when the grid is drawn and otherwise discards the burst and clears the flash; `drum_panel::draw_grid` no longer
  drains (it only reads `state.drum.flashing`), and `main.rs`'s `logic` calls the helper after `poll_midi` and
  before `keep_the_session` with visibility derived from the rack's selected device kind/number, the panel's
  `focused` match, and `!mixer && !timeline`, so a logic-only tick consumes/ages hits; `SharedState::drum_hits`'s
  doc comment now says the panel drains it while the grid is drawn and discards it when hidden. New live test
  `hits_while_mixer_or_timeline_hides_the_grid_do_not_flash_on_return` (Clap under the mixer, Cowbell under the
  timeline: no flash, accent plate or accent stroke on return). P2: `SharedState::request_audition` now also ORs
  `drum.bit()` into `drum_hits` so a mapped trigger/audition lights the row on the next frame, with unit test
  `an_audition_request_notes_its_trigger_row`; `MidiEvent::wakes_panel` (notes + `ControlChange`, clock/transport
  silent) replaces the closure's `carries_notes` test and is unit-tested by
  `notes_and_controllers_wake_the_panel_while_clock_and_transport_do_not` (the `probe_if_due` closure wiring itself
  still has no direct test — recorded deferred, the predicate is covered); `drum_panel` unit test
  `a_trigger_flash_lasts_the_pulse_and_then_expires` pins the 140 ms expiry; live test
  `switching_drum_devices_clears_the_outgoing_flash` covers the device-switch drain/clear with two Drum cells; core
  test `panic_clears_the_hit_mask_and_stop_leaves_it` pins the Task 6 ruling; `main.rs` clears `panel.drum.clear_flash()`
  in both panic paths (`apply_performance_requests` and the transport `Request::Panic` arm). Nits resolved: the two
  16 ms flash repaint literals now use `ui::repaint_after(true)` (doc names the drum flash as an animated face), and
  `TRIGGER_FLASH` is module-private (no external caller).
- Final review — findings applied in one follow-up commit. P1: added `DeviceKind::has_drum_grid` (full match, no `_`
  arm, documented as a different question from `has_kit`) and used it through the free helper `ui::drum_grid_visible`
  (plus the panel `focused` check in `main::logic`) in place of both `== DeviceKind::Drums` comparisons. P2:
  waiting-note flash in `draw_panel`'s Drums arm is now gated on `grid_visible`, so a MIDI note landing behind the
  mixer or timeline does not flash a row nobody can see; the device-switch block also clears the arriving device's
  queued notes (`shared.waiting.clear()`) beside the stale hit drain and flash clear, and the full suite stayed green
  (no intended behaviour broke). `AudioRenderer::panic` also stores `0` in `state.drum_hits` (relaxed). Tests: `ui/mod.rs`
  gained `the_drum_hit_drain_lights_only_when_the_grid_is_visible` (visible flashes the queued row and drains the mask;
  hidden discards a burst and clears a running flash) and `the_drum_grid_is_visible_only_on_the_drum_face_with_no_cover`
  (mixer, timeline and another face hide it); `tests/drum_live.rs` live hidden-grid tests remain green;
  `tests/junior_live.rs` replaces the positional `brass_slot == 2` assertion with a key-derived slot plus title and
  order checks. Plan/spec: Task 7 Interfaces, Step 3 and Progress now describe `MidiEvent::wakes_panel` (note and
  controller messages wake the panel; clock and transport do not), Task 7 Progress names `PanelState::drain_drum_hits`
  as the drain (not `draw_grid`) and notes the Trigger review supersedes the original bullet, and Task 4's stale crop
  is marked superseded by the Progress ruling. Guide: `22-the-drum-machine.md` says the row returns to rest after about
  140 ms (matching `docs/guide/check.sh`), and `img/README.md`'s `drum-playing.png` description/session note now says
  the accent selection border is step 0 while the playhead wash is on the second column (step index 1) and mentions
  the `KICK` row's flash outline; the image was not retaken. Doc/comment nits: `state.rs` `drum_hits`/`note_drum_hits`
  docs name `PanelState::drain_drum_hits` in both `main::logic` and `draw_panel` and say hidden bursts are discarded;
  `tests/mixer.rs`'s audition comment notes `request_audition` queues the row bit and the renderer republishes it
  (renderer publish isolated by `a_pattern_hit_and_a_midi_note_publish_their_trigger_rows`); `junior_banks.rs` module
  doc uses plain `FACTORY_SECTIONS`; `ui::repaint_after`'s parameter is `fast: bool` with `main.rs`'s comment naming
  the mixer's meters or a flashing/playing drum grid. Gates: `./docs/guide/check.sh` ok, nextest 3426 passed / 1 skipped,
  clippy clean, fmt clean.
