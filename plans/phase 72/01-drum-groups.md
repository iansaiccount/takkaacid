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
