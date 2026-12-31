# Browser paging and patch-card filter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `PREV`/`NEXT` paging with a `PAGE n / m` readout and wheel/reset behaviour to the `BANKS` card, and add a case-insensitive text filter to the shared synth/break patch card that narrows the selected bank's voices and the bank-menu titles, resets paging on change and shows `NOTHING MATCHES` when empty; the SAMPLER/PolySampler `PATCH` card keeps its own layout and row count.

**Architecture:** Both cards reuse the existing shared paging arithmetic in `ui::sampler_panel` (`page_count`, `page_of`, `page_start`, `turn_page`, `page_readout`) and the shared `card_button`/`TextEdit` idiom. `BANKS` gains a pager row in `Rects`; the shared patch card gains a filter row via a filter-aware `card_rows_with_filter` layout helper and two pure list-filter helpers, with the break picker inheriting it through `PatchCardState`.

**Tech Stack:** Rust, egui/eframe panel (`acid-app` UI), live egui tests through `draw_panel`, cargo nextest/clippy/fmt, mdBook guide check.

**Spec:** `docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md` (`## Browser changes`, `## Resolved builder-check questions` items 2, 3, 5). `AGENTS.md` UI rules: no font glyphs, preserve `egui::Id`s, one test harness (`tests/common/mod.rs`), catalogue enums exhaustive.

## Global Constraints

- No UI redesign beyond the explicit pager and filter rows; no new dialog, no save format change, no audio path change, no font glyphs.
- Preserve every existing `egui::Id` (`banks-search`, `banks-filter-*`, row ids, save strip ids, `patch-*` ids/row voice ids/bank ids); add `banks-prev`, `banks-next`, and `patch-filter` (scope-derived via `ui.scope_id().with("patch-filter")`).
- Filter scope is the selected bank's voice list plus bank-menu titles (not cross-bank voice search); bank selector still shows the current bank.
- `BANKS` pager: page window is the band's visible row count; `PREV`/`NEXT` move by a page clamped to list; wheel still moves `top`; thumb reflects visible window; `top` resets on search/chip change and re-clamps on delete; one page still shows `PAGE 1 / 1` and pager keys are inert.
- Patch filter row sits between the title/bank row and the voice rows and above the bank menu (menu geometry starts below it); the filter field stays usable while the bank menu is open; when filter changes reset voice `scroll` and `bank_scroll` to 0; clearing restores full lists; no matches draws `NOTHING MATCHES` in the voice area and in the bank menu; bank menu keeps its existing `PREV`/`NEXT` and readout on the filtered bank list.
- The SAMPLER/PolySampler `PATCH` card keeps its own layout and row count (no filter row; `sampler_panel::card_rows` unchanged).
- Every change ends with all gates green: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, then `./docs/guide/check.sh`. After `cargo fmt`, re-read changed regions before further anchored edits.
- Commit only the task's files, update `## Progress`, and never push to `main`.

## Review Focus

- **Pager geometry/readout off by one or overlapping the strip:** `PREV`/`NEXT`/readout must sit in their own row between the band and strip, never overlap rows/strip/footer; tests click via `Rects` and check painted `PAGE n / m`.
- **Pager breaks wheel/search/delete semantics:** wheel after paging must still scroll and clamp; search/chip change resets to page 1; delete re-clamps without jumping to 0; one-page list keys are inert and readout `PAGE 1 / 1`.
- **Filter row swallows keys or is blocked by the open bank menu:** typing in the patch filter must not trigger panel shortcuts; clicking/typing in the filter while the bank menu is open must keep working and not close/steal the menu.
- **Filter applies to the wrong scope or does not reset:** filtering must narrow only the selected bank's voices and the bank-menu titles, reset both scroll positions on change, keep the current bank selected even if its title is filtered out, and show `NOTHING MATCHES` in both empty states.
- **Sampler card row count shrinks:** only the shared `patch_card` reserves the filter row; `sampler_panel::patch_card` must still use `card_rows` and the same visible row count (and no filter field) as before.

## Task 1: `BANKS` card paging

**Files:**
- Modify: `rust/crates/acid-app/src/ui/banks.rs`
- Modify: `rust/crates/acid-app/tests/common/mod.rs` (add pager helpers only if tests need them; reuse `Rects`)
- Modify: `rust/crates/acid-app/tests/banks_live.rs`
- Modify: `plans/phase 69/12-browser-paging-and-filter.md` (`## Progress`)
- Test: `ui/banks.rs` unit tests and `tests/banks_live.rs` through `draw_panel`

**Interfaces:**
- Consumes: `sampler_panel::{page_count, page_of, page_start, turn_page, page_readout}`, `transport::card_button`, existing `banks::{rows, window, thumb, Rects, card_rects}`.
- Produces: `Rects` gains `pub prev: Rect`, `pub next: Rect`, `pub page_label: Rect` (pager row between band and strip); `banks::paint` draws `PREV`/`NEXT` with ids `banks-prev`/`banks-next` and `PAGE n / m` via `page_readout`.

- [ ] **Step 1: Add the pager row.** In `banks.rs`, update `Rects` and `card_rects`: reserve a pager row (`CARD_ROW * scale` high) directly above the strip row with padding above/below, shrinking `band`'s bottom to the pager top minus padding; lay out `prev` (e.g. 56 design px wide at band left), `next` beside it with `CARD_GAP`, and `page_label` from `next.right()+4*scale` to `band.right()`. Keep strip, footer, search, chips, title geometry unchanged; ids unchanged.
  In `paint`, after computing `list`/`window`/`visible`/`top`, compute `pages = page_count(list.len(), visible)`; draw `page_readout(ui, rects.page_label, page_of(top, visible), pages, scale)`; draw `transport::card_button(ui, "banks-prev", rects.prev, "PREV", false)` and `"banks-next"`/`NEXT`; on prev/next clicked set `songs.top = turn_page(top, visible, pages, false/true)` (so `pages <= 1` or `visible == 0` is inert); preserve existing wheel handling and reset/re-clamp logic. Update `card_rects` doc comment vertical budget.

- [ ] **Step 2: Add live/unit tests.** In `tests/banks_live.rs` add tests using `rects().prev`/`rects().next`/`rects().page_label` and painted text:
  - crowded 30-song list: pager shows `PAGE 1 / N`; clicking `NEXT` moves `top` by `visible` and readout to `PAGE 2 / N`; clicking `PREV` returns to 0; at last page clamping holds; wheel still scrolls; one-page list shows `PAGE 1 / 1` and clicking either key leaves `top == 0`.
  - search/chip change from page 2 resets `top` to 0 and readout to `PAGE 1 / ...`; delete on last page re-clamps without resetting.
  - a long list still leaves footer/strip keys clickable and rows only inside `band`; update any existing geometry assertions if the band height changed.
  Add a unit test in `banks.rs` if needed for `card_rects` non-overlap of band/pager/strip/footer at scales 0.65/1.0/1.6.

- [ ] **Step 3: Run gates, record Progress, commit.** All cargo gates + `./docs/guide/check.sh`, record in Progress, commit.

## Task 2: Shared patch/bank card filter, break picker and sampler layout guard

**Files:**
- Modify: `rust/crates/acid-app/src/ui/patch_card.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/break_picker.rs` (only comments/adaptation if needed; shared filter comes from `patch_card`)
- Modify: `rust/crates/acid-app/src/ui/fm_panel.rs`, `junior_panel.rs`, `texzy_panel.rs`, `ceazy_panel.rs`, `corgy_panel.rs` (call `PatchCardState::open_on` at their open sites)
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (`PatchCardState` initializer and `open_chopper_break_banks`)
- Modify: `rust/crates/acid-app/tests/fm_live.rs`, `junior_live.rs`, `texzy_live.rs`, `ceazy_live.rs`, `corgy_live.rs`, `break_banks_live.rs`, `patch_paging_live.rs` (shared-card geometry uses `patch_card_rows`; sampler card keeps `card_rows`)
- Create: `rust/crates/acid-app/tests/patch_filter_live.rs`
- Modify: `plans/phase 69/12-browser-paging-and-filter.md` (`## Progress`)
- Test: `patch_card.rs` unit tests, new `tests/patch_filter_live.rs`, updated live tests

**Interfaces:**
- Consumes: `sampler_panel::{card_rect, card_rows, page_count, page_of, page_readout, page_start, turn_page}`; `transport::card_button`; `tests/common` harness.
- Produces:
  - `PatchCardState` gains `pub filter: String` and `pub fn open_on(&mut self, bank: String)` (sets `open=true`, `bank=bank`, `scroll=0`, `bank_open=false`, `bank_scroll=0`, `filter.clear()`).
  - `patch_card.rs` pure helpers: `pub fn matches_text(text: &str, filter: &str) -> bool`, `pub fn filtered_voices<'a>(voices: &'a [String], filter: &str) -> Vec<&'a str>`, `pub fn filtered_banks<'a>(banks: &'a [PatchBank], filter: &str) -> Vec<&'a PatchBank>`, and `pub fn patch_card_rows(area: Rect, s: f32) -> CardRows`.
  - `sampler_panel.rs`: `CardRows` gains `pub filter: Option<Rect>` (included in `all()`); `pub fn card_rows_with_filter(area: Rect, s: f32, filter: bool) -> CardRows`; `card_rows(area, s)` calls it with `false` and keeps exact existing geometry/row count; `patch_card.rs` uses `card_rows_with_filter(area, s, true)` and `bank_menu_rect` starts below the reserved filter row.

- [ ] **Step 1: Layout and pure helpers.** In `sampler_panel.rs` implement `card_rows_with_filter`: when `filter` is true, reserve a `ROW*s` filter rect between the title and the voice rows (with `GAP*s` spacing) and compute `rows`/`fits` from the lower top; `filter = Some(rect)`. When false, keep the exact current `card_rows` result (`filter: None`, same rows/fits/foot keys). Update `CardRows::all()` to include `filter` when present.
  In `patch_card.rs` add `filter: String` to `PatchCardState`, add `open_on`, add `patch_card_rows` wrapper, add the three pure helpers (case-insensitive substring; empty filter matches everything). Update `bank_menu_rect` to start below the filter row so the menu never overlaps the field. Add unit tests for helpers (voice/bank filtering, case-insensitivity, clearing, no matches, page counts) and layout (filter row inside card, above rows and menu, no overlap; shared-card rows fewer/one lower than sampler `card_rows` at design size; sampler `card_rows(...).filter.is_none()`).
  Replace the five panels' `patch_card.open=true; scroll=0; bank_open=false; bank_scroll=0; bank=...` open blocks and `ui::open_chopper_break_banks` with `patch_card.open_on(...)`; initialize `filter: String::new()` in `ui/mod.rs`'s `PatchCardState` default.

- [ ] **Step 2: Paint the filter and filter both lists.** In `patch_card::patch_card`:
  - Draw the filter `TextEdit::singleline` in the filter rect (`id = ui.scope_id().with("patch-filter")`, hint `"search"`, full width); compare to previous `state.filter`, and on change set `state.scroll = 0` and `state.bank_scroll = 0`.
  - Use `filtered_voices(&selected.voices, &state.filter)` for the voice list, pages, clamping, wheel, row drawing, `PREV`/`NEXT` and `page_readout`; keep the current bank visible even if its title does not match; draw `NOTHING MATCHES` centered in the voice area when the filtered list is empty.
  - In the bank menu use `filtered_banks(&state.banks, &state.filter)` for rows, `bank_scroll` clamping, wheel, pages, menu `PREV`/`NEXT` and `page_readout`; when no bank title matches draw `NOTHING MATCHES` in the menu area; choosing a bank still sets `state.bank`, resets `scroll`/`bank_scroll`, closes the menu and leaves the filter text as typed.
  - Keep the bank menu below the filter row and make the menu shield exclude the filter row (e.g. two shield rects above and below the filter rect with their own ids, either click closes the menu) so the field can be focused/typed while the menu is open.
  - Preserve all existing ids and `PatchAnswer` behaviour; closing resets `open/bank_open/bank_scroll` as before.

- [ ] **Step 3: Update existing shared-card geometry tests.** Replace `card_rows` with `patch_card_rows` in the shared patch-card tests (`fm_live.rs`, `junior_live.rs`, `texzy_live.rs`, `ceazy_live.rs`, `corgy_live.rs`, `break_banks_live.rs`, and the FM case in `patch_paging_live.rs`); keep `card_rows` for the sampler/PolySampler card. Adjust expected visible row counts/paging page counts to derive from `patch_card_rows`, not hardcoded numbers.

- [ ] **Step 4: Run gates, record Progress, commit.** All cargo gates + `./docs/guide/check.sh`, record in Progress, commit. Do NOT start Task 3's new `tests/patch_filter_live.rs` in this task.

## Task 3: Shared patch/bank card filter live tests, break picker and sampler guard

**Files:**
- Create: `rust/crates/acid-app/tests/patch_filter_live.rs`
- Modify: `rust/crates/acid-app/tests/break_banks_live.rs` (break-picker filter coverage if it fits naturally there; otherwise all in the new file)
- Modify: `plans/phase 69/12-browser-paging-and-filter.md` (`## Progress`)
- Test: new `tests/patch_filter_live.rs` and existing sampler paging test

**Interfaces:**
- Consumes: `patch_card::{patch_card_rows, patch_card::PatchCardState, bank_menu_rect}`, `sampler_panel::{card_rect, card_rows, card_rows_with_filter}`, the new `PatchCardState::open_on`/`filter`/helpers from Task 2, `tests/common` harness, `break_picker` setup from `break_banks_live.rs`.

- [ ] **Step 1: Add live filter tests.** Create `tests/patch_filter_live.rs` using the `common` harness:
  - open the FM patch card, focus the filter field via `patch_card_rows(...).filter`, type `"init"` with `Event::Text`, assert only matching voice(s) painted and `PAGE 1 / 1`; type `"zzz"` and assert `NOTHING MATCHES` in the voice area; clear the field through the focused TextEdit (select-all/backspace or repeated backspace events) and assert the full voice list/page count is restored.
  - page to page 2, type a filter that fits one page, assert `scroll == 0` and `PAGE 1 / ...` (page reset on filter change).
  - open the bank menu, filter a bank title (e.g. `"guitar"` matches `Guitars & Basses`), assert the menu lists the matching bank and its paging/readout uses the filtered list, choose it and assert the bank changed; filter a title matching no bank and assert `NOTHING MATCHES` in the menu; click/type in the filter while the menu is open and assert `bank_open` stays true and the field updates.
  - switch to the break picker on a CHOPPER (`break_picker`/`break_banks_live` setup), verify its shared filter narrows the selected genre's break names and the genre titles in the bank menu, empty states show `NOTHING MATCHES`, and the `BREAK BANKS` title/`IMPORT BREAK` remain.
  - assert typing in the filter does not trigger panel shortcuts (e.g. space/letter does not toggle transport while focused) by sending `Event::Text`/key events and checking transport unchanged.
  - sampler card regression: `card_rows(area,s).filter.is_none()`, its visible row count equals `card_rows_with_filter(area,s,true).visible() + 1` at design size, and the existing sampler paging test still passes with `card_rows`.

- [ ] **Step 2: Run gates, record Progress, commit.** All cargo gates + `./docs/guide/check.sh`, record in Progress, commit.

## Non-goals

- No cross-bank voice search, no ranking/fuzzy matching, no drag-scrollable thumb, no new dialog or glyph.
- No change to the SAMPLER/PolySampler `PATCH` card layout or row count.
- No guide/screenshot updates here (plan 13).

## Progress

- [x] Task 1 — `BANKS` pager — commit `62f71f5` (Phase 69.12 Task 1: add BANKS card pager row).
  - `banks.rs`: `Rects` gained `prev`/`next`/`page_label` in a pager row directly above the strip, shrinking `band`'s bottom by the row plus padding; `paint` draws `PREV`/`NEXT` (`banks-prev`/`banks-next`, with `CardPrev`/`CardNext` hover help) and `PAGE n / m` via shared `page_readout`; turn uses `turn_page`; wheel, search/chip reset, delete re-clamp and all existing ids/geometry preserved. Added `shown_page` so a window clamped to `count - visible` reads as the last page when the last page is partial (direct `page_of(top, visible)` undercounts by one there, and `PREV` from the clamped end turns from that page rather than skipping one).
  - Tests: `ui/banks.rs` layout non-overlap at scales 0.65/1.0/1.6, `shown_page` partial-page cases, updated `all_rects`/vertical-order assertions; `tests/banks_live.rs` pager next/prev/readout/clamping on the 30-song library, multi-page stepping + wheel, search/chip reset to page 1, delete re-clamp on the last page, one-page `PAGE 1 / 1` inert keys; `common/mod.rs` added `pager_prev_centre`/`pager_next_centre`.
  - Gates: `cargo nextest run --workspace` (3318 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green.
  - Decision: readout maps the window-clamped `top` to its page via `shown_page` (bounded by `page_count`/`page_of` and clamped to last page) because the plan's literal `page_of(top, visible)` contradicts the same plan's `PAGE 2 / N` and last-page expectations when the last page is partial; turn keys start from that shown page. No guide/screenshot changes (plan 13).
- [x] Task 2 — shared patch/bank filter implementation + existing geometry tests — commit `9c3221e` (Phase 69.12 Task 2: shared patch/bank card filter and layout).
  - `sampler_panel.rs`: `CardRows` gained `filter: Option<Rect>` (included in `all()`); `card_rows_with_filter(area, s, filter)` reserves a `ROW`-high filter row between the title and voice rows with `GAP` spacing and computes rows from the lower top; `card_rows(area, s)` calls it with `false` and keeps exact sampler geometry/row count (`filter: None`).
  - `patch_card.rs`: `PatchCardState` gained `filter: String` and `open_on(bank)` (sets open/bank, clears scrolls/bank_open/filter); added pure helpers `matches_text`, `filtered_voices`, `filtered_banks`, `patch_card_rows`; `bank_menu_rect` now starts below the filter row. `patch_card` paints the scope-id `patch-filter` `TextEdit` (hint `search`), resets `scroll`/`bank_scroll` on change, filters the selected bank's voices (pages/clamping/wheel/rows/readout/`NOTHING MATCHES` empty) and the bank menu titles (rows/clamping/wheel/pages/readout/`NOTHING MATCHES` empty; current bank stays selected; choosing a bank unchanged and leaves filter text). Bank-menu shields are split above/below the filter rect (`patch-bank-shield` + `patch-bank-shield-below`), both close the menu, and the filter row stays uncovered so the field works while the menu is open. All existing ids/answers preserved.
  - Five synth panels and `ui::open_chopper_break_banks` now call `PatchCardState::open_on`; `ui/mod.rs` initialises `filter: String::new()`.
  - Tests: `patch_card.rs` unit tests for case-insensitive matching, voice/bank filtering/clearing/no-matches/page counts, `open_on` reset, filter-row placement/menu-below-filter/no-overlap at 0.65/1.0/1.6, sampler `filter.is_none()`, and shared card one row fewer at design size; shared-card geometry tests updated from `card_rows` to `patch_card_rows` in `fm_live`, `junior_live`, `texzy_live`, `ceazy_live`, `corgy_live`, `break_banks_live`, and the FM case of `patch_paging_live` (sampler card kept `card_rows`). FM `the_bank_menu_pages_when_imported_banks_overflow_the_menu` now derives page count/scroll targets from `bank_menu_rows`/`page_count`/`page_start` instead of assuming two pages, because the menu starting below the filter row costs one menu row at the test scale (3 pages for 31 banks instead of 2).
  - Gates: `cargo nextest run --workspace` (3323 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green. No `tests/patch_filter_live.rs` created (Task 3).
- [x] Task 3 — patch/filter live tests, break picker and sampler guard — commit `ce5da63` (Phase 69.12 Task 3: shared patch/bank card filter live tests).
  - Created `rust/crates/acid-app/tests/patch_filter_live.rs` (7 live tests through `draw_panel` using `tests/common`): FM filter typing `"init"` narrows the voice area to `FM INIT` with `PAGE 1 / 1`; clearing through the focused field restores the full list/page count; `"zzz"` paints `NOTHING MATCHES` and leaves only the face heading's `FM INIT`; paging to page 2 then typing `"init"` resets `scroll == 0` and `PAGE 1 / 1`; bank menu filtered by `"guitar"` lists `Guitars & Basses`, keeps `bank_open` while the field is clicked/typed, chooses that bank, keeps the filter text, and a `"zzz"` title filter paints `NOTHING MATCHES` at the menu centre alongside the voice-area empty state; a multi-page title filter (`"s"`) drives the menu's `PAGE 1 / N`/`PAGE 2 / N` readout and `NEXT` turning from the filtered list; CHOPPER break picker shares the filter for break names (`"hammerhead"` → `hammerhead-fd` only) and genre titles (`"Jungle"` → `Jungle/DnB` in the menu), with both empty states at `NOTHING MATCHES` and `BREAK BANKS`/`IMPORT BREAK` preserved; typing in the focused filter leaves `ctx.text_edit_focused()` true, `dispatch::take_presses_at(..., typing=true)` takes nothing (the unguarded Space would be taken), and transport request/state, pattern and held keys stay unchanged; sampler guard asserts `card_rows(...).filter.is_none()`, sampler visible rows = `card_rows_with_filter(..., true).visible() + 1` at design size, `patch_card_rows` matches the filtered layout, and the live sampler card paints no `search` field hint.
  - No source changes were needed: all Task 2 filter/break/sampler behaviour passed as implemented. `tests/break_banks_live.rs` was left untouched (break-picker filter coverage lives in the new file) and `tests/patch_paging_live.rs` already keeps `card_rows` for the sampler card.
  - Gates: `cargo nextest run --workspace` (3330 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green. No guide/screenshot changes (plan 13).
- [x] Follow-up on PR #118 — `BANKS` `PREV`/`NEXT` are now drawn with `transport_button_disabled` (dimmed `silkscreen_dim`, no hover help, no cursor hand) and inert wherever there is no page in their direction (`page > 0` / `page + 1 < pages`), while still owning their rect so a click on a dim key cannot fall through to the card's dismiss shield. Added `tests/banks_live.rs` `the_pager_keys_are_enabled_only_where_a_page_exists` (dim/enabled colours at first, middle and last pages, inert clicks keep the card open and page unchanged, dim key does not show a pointing cursor). Updated `05-the-three-cards.md`/`12-songs-and-demos.md` wording and `check.sh` pin for the dimmed ends; retook `banks-card.png` on fresh `Xvfb :699` (dimmed `PREV`/`NEXT` on `PAGE 1 / 1`) and recorded the session in `img/README.md`. Gates: `cargo nextest run --workspace` 3332 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` `guide: ok`.
