# Root key in zone Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Guarantee that each zone's key range contains the nearest MIDI key to its root, clamping auto boundaries and
range overrides to keep it, and persistently flag the zones whose root key cannot play them (shared duplicate roots or
a root outside the keyboard) in the sampler edit card, with a status notice when the mapping is created or edited.

**Architecture:** `acid-core::sampler` owns the mapping rule: `root_key`, a root-key-bounded `lay_out_with_overrides`,
and `Patch::root_key_warnings()` returning `ZoneRootWarning { zone, warning: RootKeyWarning }` with `Shared`,
`NotInRange` and `OutsideKeyboard` variants. `patch_library` formats the warning text/notice and appends it to import
and draft edit notices. The sampler edit card prefixes warned zone rows with `! ` and paints the selected zone's warning
(or the warning count) in the `ZONES` caption. Guide pages 26 and 20 document the invariant and the persistent warning.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide, Xvfb/xdotool/
ImageMagick for the approved `sampler-edit.png` retake.

**Spec:** [`docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md`](../../docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md)
(phase 76; this follow-up extends its root-editing map behaviour).

## Global Constraints

- **Root key:** the nearest MIDI key to `root_hz` is `hz_to_midi(root_hz).round()`, clamped to `0..=127` for mapping.
  A raw rounded note outside `0..=127` is `OutsideKeyboard`.
- **Mapping rule:** every distinct-root pitch slot's key range must contain its own `root_key`. Auto boundaries and
  `key_high` overrides are clamped to `[root_key(slot), root_key(next slot) - 1]` so the map stays a gapless partition
  and each distinct-root zone keeps at least its root key. The lowest slot starts at 0 and the highest ends at 127.
- **Impossible cases warn, never silently mis-map:** duplicate roots (two zones whose roots round to the same note)
  share one slot/range; `Patch::zone_for` gives the key to the first in document order, so later duplicates warn
  `Shared { key, first_zone }`. A hand-built zone that does not cover its root key warns `NotInRange { key }`. A root
  outside the keyboard warns `OutsideKeyboard { note }`.
- **Warning wording (exact, uppercase card text):**
  - `root_warning_text(zone, warning)` returns `ZONE <n> ROOT <note> SHARED WITH ZONE <m>`,
    `ZONE <n> ROOT <note> OUTSIDE ITS RANGE`, or `ZONE <n> ROOT OUTSIDE KEYBOARD` (1-based zones, note name from
    `pitch::note_name(midi_to_hz(key))`).
  - `root_warning_notice(patch)` returns `None` or `Some("warning: <texts joined by \"; \">")`.
  - Import/add notices append `"; " + root_warning_notice` when present; draft mapping-edit notices append it too.
- **Persistent warning in the edit card:** for every zone with a warning, its zone row label begins `! `; the `ZONES`
  caption's right side shows `! <selected zone's warning text>` when the selected zone is warned, otherwise
  `! <count> ROOT WARNING` / `! <count> ROOT WARNINGS` when any zone is warned, otherwise nothing. The text is fitted
  inside `zone_caption` and painted without overlapping the left `ZONES` label; card geometry does not change.
- **No save-format or audio-path change:** no `SAVE_VERSION` bump, no new `persist` fields, no allocation/lock on the
  audio path. Document `key_high` overrides stay stored as requested; the layout clamps them on read.
- **Catalogues/ASCII:** no new control catalogue entry needed; all text ASCII except the existing `…` from `text::fit`.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; never kill the pre-existing release `takka-acid`.
- **Screenshots:** the player approved taking the screenshots; retake `img/sampler-edit.png` (the phase 76 `DETECT`
  key made it stale) and update its `img/README.md` row.
- **Branch:** `phase-76-sampler-root-detect`. Every task commits on the branch.

## Review Focus

- **Root key guaranteed in its zone:** for any distinct roots, `lay_out` and `lay_out_with_overrides` (including extreme
  overrides) place every zone's `root_key` inside its own key range; a G2-rooted zone includes key 43 (G2), so
  `Patch::zone_for(43)` returns that zone. Existing override-clamp tests are updated deliberately to the root-key
  bounds. (Task 1 acid-core tests.)
- **Impossible cases warn:** duplicate roots yield warnings for every zone after the first in the slot, naming the
  first zone; an out-of-keyboard root yields `OutsideKeyboard`; a hand-built zone not covering its root key yields
  `NotInRange`; distinct roots yield no warnings. (Task 1 tests.)
- **Notices:** import/add notice includes `; warning: ...` when the mapping produces warnings and is unchanged when it
  does not; draft range/root/detect edits append the warning notice; `root_warning_text` wording matches the card and
  guide exactly. (Task 2 tests.)
- **Persistent card warning:** duplicate/out-of-range zones show `! ` in their zone row at every scale and the card
  shows the selected zone's warning detail, or the count when another zone is selected; warning text fits inside
  `zone_caption` at 0.65x/1x/1.6x; no warnings paint no `!` marker or caption warning. (Task 3 live tests.)
- **Guide and picture:** pages 26 and 20 describe the root-key guarantee, override clamp, and persistent warning with
  exact wording; `check.sh` pins the new facts; `sampler-edit.png` is retaken with `DETECT` visible and its README row
  updated; `./docs/guide/check.sh` green. (Task 4.)

---

## Files and Interfaces

- Modify `rust/crates/acid-core/src/sampler.rs` — `root_key`, root-key-bounded `lay_out_with_overrides`,
  `RootKeyWarning`, `ZoneRootWarning`, `Patch::root_key_warnings`.
- Modify `rust/crates/acid-core/tests/sampler.rs` — updated override/duplicate expectations and new root-key/warning
  tests.
- Modify `rust/crates/acid-app/src/patch_library.rs` — `root_warning_text`, `root_warning_notice`; append warning notice
  in `import_notice`; use `Patch::root_key_warnings` where needed.
- Modify `rust/crates/acid-app/tests/patch_library.rs` — updated clamped-range expectations; warning text/notice and
  import/draft notice tests.
- Modify `rust/crates/acid-app/src/main.rs` — append `root_warning_notice` to `draft_edit` and detect-hit notices.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` — warned zone row `! ` prefix and `ZONES` caption warning text.
- Modify `rust/crates/acid-app/tests/sampler_live.rs` — persistent warning visibility, selection detail/count, fit.
- Modify `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/sampler-edit.png`, `docs/guide/src/img/README.md`.

Interfaces later tasks rely on:

```rust
// acid-core/src/sampler.rs
pub fn root_key(hz: f32) -> u8;
pub enum RootKeyWarning {
    OutsideKeyboard { note: i32 },
    NotInRange { key: u8 },
    Shared { key: u8, first_zone: usize },
}
pub struct ZoneRootWarning {
    pub zone: usize,
    pub warning: RootKeyWarning,
}
impl Patch {
    pub fn root_key_warnings(&self) -> Vec<ZoneRootWarning>;
}

// acid-app/src/patch_library.rs
pub fn root_warning_text(zone: usize, warning: &acid_core::sampler::RootKeyWarning) -> String;
pub fn root_warning_notice(patch: &acid_core::sampler::Patch) -> Option<String>;
```

## What is wrong today

Import auto-maps roots with `lay_out`, which already lands each distinct root's note inside its range, and factory
patches pin that invariant. But range overrides are clamped only to leave every slot one key, so a player can drag a
zone's edge past its root note and leave the recorded-speed key playing a neighbour. Duplicate roots share a slot and
range, and `Patch::zone_for` gives the key to the first zone, so later duplicates can never play at their own root key.
Neither case is flagged on the face or in a notice.

## The design

- `acid_core::sampler` owns the rule in one place: `root_key` is the nearest key; `lay_out_with_overrides` clamps each
  boundary between `root_key(slot)` and `root_key(next_slot) - 1`; `Patch::root_key_warnings()` reports zones whose
  root key is outside the keyboard, outside their own range, or shared with an earlier zone.
- `patch_library` owns the words: `root_warning_text` for one warning and `root_warning_notice` for a patch; import and
  draft edit notices append it. The edit card reads `root_key_warnings()` from the compiled patch it already draws.
- The edit card marks warned zone rows with a leading `! ` and uses the existing `ZONES` caption's right side for the
  selected warning detail or warning count, fitted to the caption; no new row, key or card height is added.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `lay_out` / `lay_out_with_overrides` root-key property over many roots + extreme overrides | Every zone range contains `root_key`; map is gapless; clamps respect `[root_key(slot), root_key(next)-1]` |
| `lay_out` duplicate-root / `root_key_warnings` tests | Shared warning on later duplicate naming first zone; OutsideKeyboard and NotInRange cases; no warnings for distinct roots |
| `patch_library` warning text/notice tests | Exact `ZONE n ROOT ...` wording; import notice appends `; warning: ...` only when warned; draft edit / detect notices append |
| `sampler_live` persistent warning tests | `! ` on warned zone row at every scale; selected detail vs count; selected non-warning zone still shows count; caption text fits; no warning output when clean |
| Guide `check.sh` and screenshot row | Pins new invariant/warning wording; `sampler-edit.png` retaken with `DETECT`, README updated |

## Task list

1. **Mapping invariant and warning model in `acid-core`.** Add `root_key`, clamp `lay_out_with_overrides` to keep each
   slot's root key, add `RootKeyWarning`/`ZoneRootWarning`/`Patch::root_key_warnings`. Update existing override/duplicate
   expectations in `tests/sampler.rs` to the new deliberate bounds and add property/warning tests. Run cargo gates and
   commit. **Green commit.**
2. **Warning words, notices and patch-library expectations.** Add `root_warning_text`/`root_warning_notice`; append
   warnings in `import_notice`, `main::draft_edit` and the detect-hit notice; update `tests/patch_library.rs` where
   overrides now clamp to root keys and add wording/notice tests. Run cargo gates and commit. **Green commit.**
3. **Persistent warning on the edit card.** Prefix warned zone row labels with `! ` and paint selected detail/count in
   the `ZONES` caption right side, fitted; add live tests for duplicate/outside-keyboard warnings, selection and fit at
   0.65x/1x/1.6x. Run cargo gates and commit. **Green commit.**
4. **Guide, check pins and approved screenshot.** Document the root-key guarantee, override clamp and persistent
   warning in `26-the-sampler.md` and `20-reference.md`; pin facts in `check.sh`; retake `img/sampler-edit.png` with
   `DETECT` visible via the documented Xvfb recipe (fresh data dir with `GUIDE PAD`, verify display/window geometry, park
   pointer, kill exact debug app/Xvfb PIDs, never the pre-existing release app), update its `img/README.md` row and run
   `./docs/guide/check.sh`. Commit. **Green commit.**
5. **Final gates, branch review and PR.** Run full cargo gates and `./docs/guide/check.sh`; dispatch a fresh read-only
   reviewer subagent with this plan's Files/Interfaces/Global Constraints/Review Focus and the whole branch diff against
   `main`; act on findings, re-run gates, record everything in `## Progress` including the PR link, push the branch and
   open the PR against `main` (do not merge). Commit. **Green commit.**

## Non-goals

- No change to the import pitch estimator, root detection, or DETECT measurement window.
- No change to the save-file format, factory patch data, audio path, or MIDI learn targets/templates.
- No new card row, control or screenshot beyond the approved `sampler-edit.png` retake.
- No attempt to give two zones with the same root note two different root keys; they share the slot and warn.

## Progress

- [x] Task 1 — root-key mapping invariant and warning model in `acid-core`. (`root_key`, root-key-bounded `lay_out_with_overrides`, `RootKeyWarning`/`ZoneRootWarning`/`Patch::root_key_warnings`; updated acid-core override/duplicate expectations and added property/warning tests; also updated the four existing `acid-app/tests/patch_library.rs` expectations that assert old override clamp results, per supervisor ruling, with no app production change. Gates green: nextest 3476 passed, 1 skipped; clippy; fmt. Commit 08a3fb7f.)
- [x] Task 2 — warning words, notices and patch-library expectations. (`root_warning_text`/`root_warning_notice` in `patch_library.rs`; `import_notice` appends `; warning: ...`; `main.rs` appends the warning notice to `draft_edit` and detect-hit notices only; added warning-wording, unique/duplicate import-notice and root-edit create/clear warning tests in `tests/patch_library.rs`, keeping Task 1's four updated range expectations. Gates green: nextest 3479 passed, 1 skipped; clippy; fmt. Commit 8a9baee8.)
- [x] Task 3 — persistent root-key warning on the sampler edit card. (`sampler_panel.rs` reads `patch.root_key_warnings()` from the compiled card patch, prefixes warned zone row labels with `! `, and paints the selected warning detail or `! <count> ROOT WARNING(S)` right-aligned and fitted in `zone_caption` in `p.silkscreen`, clear of the left `ZONES` label; added live tests for shared-root row/count/detail/selection round trip, plural count, outside-keyboard detail, clean no-marker case and row/caption fit at 0.65x/1x/1.6x. Updated the existing `the_zone_list_scrolls_with_the_wheel` assertion to match a zone row's double-space format because its synthetic fixture now legitimately shows a caption warning containing `ZONE 1`. Gates green: nextest 3484 passed, 1 skipped; clippy; fmt. Commit dc2f211c.)
- [x] Task 4 — guide, check pins and approved screenshot. (`docs/guide/src/26-the-sampler.md` and `docs/guide/src/20-reference.md` document the root-key guarantee, range/auto clamp, duplicate/out-of-keyboard/out-of-range warnings, persistent `! ` row marker, `ZONES` caption selected-warning/count text and `warning: ...` notices; `docs/guide/check.sh` pins the new facts with positive pins only; `docs/guide/src/img/sampler-edit.png` retaken 2027-01-01 on fresh `Xvfb :76` (`2000 1400`, window `1960x1340`) from fresh `/tmp/takka-guide-76-edit` holding `patches/SAMPLER/GUIDE PAD` and verified at `1960x1340` with the `DETECT` key visible; `docs/guide/src/img/README.md` row updated with the phase 76 retake recipe; debug app and `Xvfb :76` killed by exact PID, no session process left, pre-existing release untouched. `./docs/guide/check.sh` green. Plan 01's screenshot-pending note updated to record approval and completion.)
- [x] Task 5 — final gates green (`cargo nextest run --workspace` 3485 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` ok). Fresh read-only reviewer subagent (strong tier) reviewed the whole branch diff against `main`: no P0/P1 findings; P2 findings all addressed in `62456fae`: (1) removed the player-facing `OUTSIDE ITS RANGE` warning claim from `26-the-sampler.md`, `20-reference.md` and `check.sh` pins because `NotInRange` is a defensive guard unreachable from compiled documents/root edits (kept in the enum and unit-tested; no live card test, deliberately); (2) clarified `Patch::root_key_warnings`/`RootKeyWarning::Shared` doc comments that `Shared` names the first covering zone for duplicate roots and hand-built overlapping maps alike; (3) added `draft_root_edits_and_detections_report_root_warnings` covering `draft_set_zone_root` and `draft_detect_zone_root` returns, and recorded that `main::draft_edit`/`main::detect_patch_root` append lines are not directly unit-tested, consistent with the existing draft-handler deferral in plan 01; (4) restored an independent MIDI formula in `every_root_falls_inside_its_own_zone`. No open findings remain. PR open against `main`: https://github.com/iansaiccount/takkaacid/pull/125 (no merge). After the player noted main had moved with phase 75, rebased onto `main` (`8558429b`): conflicts in `docs/guide/check.sh` (kept phase 75 pins and appended phase 76 pins) and `docs/guide/src/img/README.md` (kept main's phase 75 rows/note and applied the phase 76 `sampler-edit.png` row), no conflicts elsewhere. Post-rebase gates green: nextest 3554 passed, 1 skipped; clippy; fmt; `./docs/guide/check.sh` ok. Force-pushed to update PR #125.
