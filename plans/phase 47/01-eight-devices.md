# Round 1 — eight devices and the faces that hold them

The rack stops at four machines (`device::MAX_DEVICES = 4`). The strip is one row of cells 30 px high; the mixer lays out
four 183 px strips plus a 183 px master in 406 px of height; the performance band is two equal 62 px rows of which the upper
one is empty on every face except the drum grid; the drum face prints `KICK` and `KIT 808` over its dials. A saved file with
more than four devices is silently truncated to four by `persist::sanitize_devices`, and `Ctrl+1..4` is the only keyboard
device selection.

## Goals

- The rack accepts **eight devices** (`MAX_DEVICES = 8`); the ninth is refused by `Rack::add`/`duplicate` with the existing
  `AddError::AtCapacity` and the notice says eight. `Ctrl+1..8` selects cells 1..8.
- The top strip is **two always-visible rows of four cells**: eight slot positions, the filled ones first, the rest drawn as
  dimensioned `EMPTY SLOT` cells that open the add-device picker on click. Cell geometry is today's 223.5 × 30 design px
  (no font scale change, no extra name truncation); `+` stays at the right wall, full height (30 × 62).
- The vertical budget: strip band **30 → 62** (two 30 px rows, 2 px gap); performance band **130 → 98** (the shared row keeps
  its 62 px at the bottom, the empty upper row becomes 30 px with the 6 px gap); knob band stays 176 and the steps, switches
  and transport bands are unchanged. The three middle bands therefore shrink from 410 to **378 px** for the mixer and roll.
- The **drum face** loses the `KICK` voice title (top left) and the `KIT 808` caption (top right) from its dial band; the
  selected voice stays visible as the lit row in the grid, and the kit name moves to the device hover tip (and stays on the
  device card's `KIT` row). The dials keep their diameter; the grid keeps ~297 of its 313 px and stays above the 8 px
  cell floor at 0.65×.
- The **mixer** holds `MAX_DEVICES` strips plus a master in one row: **9 columns of 100 design px** at 8 devices, with the
  master pinned to the right wall at the same width. Strips are **234 px tall** (was 262): fader and meter share the
  26–102 rect, `PAN` sits beside the fader, the four sends are two rows of two (`TRK1`/`GLB1` over `TRK2`/`GLB2`), and
  `PRE`/`POST`, `SOLO`/`MUTE` and the two lock keys shrink to 14/14/12 px rows. The 136 px effects band is unchanged.
- The save file is protected: `SAVE_VERSION` bumps **44 → 45** so an older 4-device build refuses a file carrying devices
  5–8 instead of truncating them. A v44 document still opens in this build.
- The guide, help text, tooltips, pinned facts and pictures describe eight devices and the new faces.

## Non-goals

- **No shipped MIDI template change.** The templates stay mapped to the first four devices; the holes audit and template
  extension is the next phase (the player's ruling).
- **No audio-path feature work**: no buffer/latency setting, no release-mode headroom benchmark, no delay-pool trim.
  `Mixer::new` keeps its `4 * MAX_DEVICES + 2` preallocation; only its comment is brought up to date (34 lines, ~42 MB at
  3.2 s, ~26 MB in eco at eight devices).
- No change to strip cell controls or their order: caret, lamp, `KEY LOCK`, `AUTO LOCK`, `S`, `M`.
- No one-row-of-eight strip, no font scaling, no shortened device names.
- No new device kind, no more than eight devices, no change to device numbering or the name rule.
- No new guide page; existing pages are edited in place.

## Design

### Approaches and rulings from the conversation

| Question | What was chosen | Why / cost |
|---|---|---|
| 8 cells in one row vs two rows of four | **Two rows of four** | One row gives 108.8 px per cell; caret + lamp + both lock keys + S + M already take ~110 px, leaving 0 px for a name. Two rows keeps today's 223.5 px cells and all controls. |
| Where the extra 32 px comes from | **The unused upper performance row** (62 → 30) | Every face except Drums leaves `perform_top` empty; knob band stays 176 so sampler/FM/Juno/TX81Z are untouched. The drum grid pays by losing its caption row. |
| Drum caption | **Remove KICK / KIT 808; kit in the hover tip + card** | The grid's lit row already names the selected voice; the card already has a `KIT` row. Dials keep their size and the grid keeps ~297 px. |
| Mixer column width | **Derived: `(width − MAX_DEVICES gaps) / (MAX_DEVICES + 1)`** | 8 strips + master = 9 columns of 100 px at 8 devices; the console is always MAX_DEVICES channels wide whether filled or not (the existing rule for empty boxes). |
| Mixer strip height / layout | **234 px; PAN beside fader; sends 2 × 2; meter = fader rect** | The roll/mixer area loses the same 32 px; moving PAN beside the fader pays for the second send row so the fader keeps ~76 px of travel. The player asked for the meter to align with the fader. |
| Save compatibility | **`SAVE_VERSION` 44 → 45** | `sanitize_devices` truncates at `MAX_DEVICES`; without a bump an older build silently drops devices 5–8. A bump makes the older build refuse with its existing "newer build" path. |

### Capacity and the save contract

- `device::MAX_DEVICES: usize = 8`; `DeviceKind::enabled` already compares against it; the comments that say "four" in
  `device.rs`, `ui/layout.rs`, `ui/dispatch.rs`, `ui/mod.rs`, `ui/mixer_panel.rs`, `audio/mixer.rs` are brought in line.
- `persist::SAVE_VERSION = 45` with the same version-note pattern as 44; `sanitize_devices` keeps
  `truncate(MAX_DEVICES)` and its comment now says the ninth is the one that is dropped. `SavedState.devices` is already a
  `Vec`, so no field or order changes.
- `ui::dispatch::DEVICE_DIGITS: [Key; MAX_DEVICES] = [Num1..Num8]`; tests use `Key::Num9` for "not a device".
- `midi::performance`'s focus-target enumeration already loops `0..MAX_DEVICES`; it now produces `DEVICE 1..8` targets for
  learning/mapping. `persist`'s `FocusDevice` clamp uses `MAX_DEVICES - 1` already. No template file is edited.
- Wording to eight: `ui/tips.rs` (`DeviceCell` shortcut `ctrl + 1..8`, `DeviceAdd`/`PickerKind` "up to eight",
  `DeviceDuplicate` "Eight machines is the limit."), `ui/help.rs` (`Ctrl+1..8` and the strip line), `main.rs`'s two
  "four devices is the limit" notices, and the matching assertions in `tests/help_live.rs`, `tests/tips_live.rs`,
  `tests/rack.rs`.

### Vertical and horizontal geometry (`ui/layout.rs`)

Design pixels on the 980 × 670 panel:

| Band | Today | Phase 47 |
|---|---|---|
| strip (`STRIP_BAND`) | 16..46 (30) | **16..78 (62)** |
| top | 46..102 (56) | 78..134 (56) |
| knobs | 114..290 (176) | 146..322 (176) |
| performance | 302..432 (130, 62+6+62) | **334..432 (98, 30+6+62)** |
| steps | 444..524 (80) | 444..524 (80) |
| switches | 536..590 (54) | 536..590 (54) |
| transport | 600..644 (44) | 600..644 (44) |

- `perform_rows(area)` keeps the shared row at **62 design px** on the bottom (`PERFORM_ROW_HEIGHT: f32 = 62.0`,
  `PERFORM_BAND_HEIGHT: f32 = 98.0` = `BANDS_PX[2].1 - BANDS_PX[2].0`). **New vertical measurements are design pixels scaled
  by the band's own unit**, not raw window pixels: `unit = area.height() / PERFORM_BAND_HEIGHT`, `gap = theme::GAP * unit`,
  `shared_h = (PERFORM_ROW_HEIGHT * unit).min(area.height())`; `shared` is the bottom `shared_h` of the area and `top` is
  from `area.top()` to `shared.top() - gap`. At design size top = 30, shared = 62; at 0.65×/1.6× both scale with the panel
  and `perform_cells`'s `unit = area.height() / GROUP_HEIGHT` stays the panel scale. `perform_cells` is unchanged (it works
  on the shared row).
- `strip_cells(area: Rect) -> Vec<Rect>` replaces the count-taking single-row helper and always returns **eight slot
  rects**: `STRIP_ROWS = 2`, columns = `MAX_DEVICES.div_ceil(STRIP_ROWS)`, row-major (slots 0–3 top, 4–7 bottom). The unit
  is `area.height() / STRIP_BAND_HEIGHT` (`STRIP_BAND_HEIGHT: f32 = 62.0`, matching `STRIP_BAND`), so the row gap is
  `STRIP_ROW_GAP (2.0) * unit`, each row is `(area.height() - row_gap) / STRIP_ROWS`, and column gaps are
  `theme::GAP * unit`; `strip_add_rect`'s 30 px key is `STRIP_ADD_WIDTH * unit` wide and full height, so the key scales
  with the band. The room excludes the add key and one gap. `ui/strip.rs`'s key/lamp geometry stays relative to cell
  height, so 30 design px cells keep today's proportions at every scale.
- Mixer: `MIXER_STRIP_HEIGHT = 234.0`; `MIXER_BAND_HEIGHT = 136.0`; `MIXER_GAP = 8.0`; total 378 = `roll_area` height.
  `MIXER_STRIP_WIDTH` is replaced by a derived column width used by both `mixer_strip_cells(area, count)` and
  `master_cell(area)`: with `unit = area.height() / MIXER_STRIP_HEIGHT`,
  `design_width = area.width() / unit`, `column = (design_width − MAX_DEVICES × theme::GAP) / (MAX_DEVICES + 1)`. At 8
  devices that is 100 design px; gaps are `theme::GAP` between columns. A rack with fewer than 8 keeps the 8 column boxes
  (`draw` already outlines `MAX_DEVICES` channels) and the master at the right wall.

### Top strip

- `strip::paint` walks `layout::strip_cells(area)` (eight slots). For `index < state.strip.cells.len()` it draws and
  interacts exactly as today; for the remaining slots it paints **`EMPTY SLOT`** — face-coloured recessed cell, dim silk
  caption via `text::fit`, no keys/lamp/caret — and a click while not learning sets
  `state.device_request = Some(Request::OpenPicker)`. Empty slots hover-help with `tips::Control::DeviceAdd`.
- Drag start stays on a device cell only, `over` is looked up among the filled cells only, and the drop marker uses the
  filled slice so an empty slot is never a drop target (`Rack::move_device` already refuses `to >= len`).
- No change to `StripCell`, `Strip` or `main::fill_mirrors`; the mirror still lists the devices that exist.

### Mixer strip (`ui/mixer_panel.rs`)

Design rows inside the 234 px strip (all relative to the strip's own width; inset 4 px):

| Row | Design y | Horizontal |
|---|---|---|
| name | 4..20 | inset..width−inset |
| fader | 26..102 | inset..inset+20 (track centred) |
| meter | **26..102** | inset+22..inset+32 (same top/bottom as fader) |
| PAN | 24..84 | right 42 px of the strip (54..96 at 100 px) |
| TRK1 / GLB1 | 108..136 | two equal cells, 4 px gap |
| TRK2 / GLB2 | 136..164 | same two cells, second row |
| PRE / POST | 168..182 | two equal cells |
| SOLO / MUTE | 186..200 | two equal cells |
| KEY LOCK / AUTO LOCK | 204..216 | two equal cells |

`StripRects` keeps its field names (`verb` = TRK1, `verb_global` = GLB1, `delay` = TRK2, `delay_global` = GLB2); the knob
ids stay the same (`mix-verb`, `mix-global`, `mix-delay`, `mix-gdelay`), so a drag in progress survives the move. Keys paint
through `boxed::paint_key`/fitted font so `PRE`/`POST`/`SOLO`/`MUTE` captions fit the 44 px cells. The master column uses
the same column width and the **same fader/meter geometry as a channel strip**: `draw_master` takes the master's name in
4..20, the fader in `26..102, inset..inset+20`, the meter in `26..102, inset+22..inset+32` (both exposed as
`mixer_panel::master_fader_rect(master, scale)` / `master_meter_rect(master, scale)` so the live tests click the fader by
its own rect, not the column centre), and the clip lamp stays at the top right inside `clip_lamp_rect`. The master has no
pan, sends or keys, so the lower part of its column is empty face.
### Drum face and kit tooltip

- `ui/drum_panel.rs`: `DIAL_BAND` becomes `0.46` (dial row 80.96 design px, keeping the dial diameter at ~63 px) and
  `CAPTION` and both caption `painter.text` calls are deleted; `dial_cells` draws in the full `dial_area`. At design size
  `grid_area` runs from 226.96 to 524 (297 px), so the 16-row grid keeps its hit cells at 0.65×.
- `PanelState::device_detail(&self, index: usize) -> Option<String>` (in `ui/mod.rs`) returns `Some("Kit: <name>")` when
  the device at `index` is a kind with a kit and `kit_names` holds its number, and `None` otherwise. `strip.rs`'s cell-name
  hover and `mixer_panel::draw_strip`'s name hover both pass this detail to `tips::hover_with(..., Control::DeviceCell,
  detail)`. The device card's `KIT` row and kit browser are unchanged.

### Tests that make it safe

| Test | Pins |
|---|---|
| `tests/panel_layout.rs`: updated performance-band test + mixer column formula test | shared row 62 at the bottom, top row 30, mixer band bottom = steps bottom, columns fill the area with gaps |
| `ui/strip.rs` inline geometry + live `tests/devices_live.rs` | 8 slots in 2 rows inside the band at 0.65×/1.0×/1.6×, names positive, keys/locks clear, empty slot opens the picker and is not a drop target, drag across rows moves the device |
| `ui/mixer_panel.rs` inline geometry + `tests/mixer_live.rs` | every row inside 234 px, meter and fader share 26..102, PAN left ≥ meter right, send rows ordered, keys/knobs at 8 devices and 100 px width, all controls still write their atomics |
| `ui/drum_panel.rs` inline + `tests/drum_live.rs` | grid starts under the dials, grid cell > 8 px at 0.65×, dial diameter unchanged, `KIT` no longer painted on the face, kit line in the strip/mixer hover tip and card |
| `tests/rack.rs`, `tests/persist.rs`, `tests/performance.rs` | 8 devices fit, 9th refused; 8-device save round trip, v44 opens, v45 pin, FocusDevice 1..8 |
| `tests/help_live.rs`, `tests/tips_live.rs` | Ctrl+1..8 and eight-device wording |
| `./docs/guide/check.sh` | book pins and gone-guards agree with the new faces |

### Review focus

- The **mixer with 8 devices at 0.65× and 1.6×**: no strip or master escapes the panel, no control overlaps another,
  and every strip's atomics still move on click/drag.
- **Drag/reorder across the two strip rows**, and a drop on an `EMPTY SLOT` or outside the strip that must not move a
  device to an out-of-range index.
- **An older build opening a new file**: v45 with 8 devices is refused by a build pinned at 44; a v44 file still opens here.
- **A drum face at 0.65×** after the caption row goes: dials not clipped and every grid cell still > 8 px.
- **A drum device's tooltip** in both the strip and the mixer shows the kit name; an acid/sampler device's does not.

## Tasks

### Task 1 — The compact mixer strip and the derived nine-column console

**Files:**
- Modify: `rust/crates/acid-app/src/ui/layout.rs`
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Test: `rust/crates/acid-app/tests/panel_layout.rs`, `rust/crates/acid-app/tests/mixer_live.rs`, inline tests in
  `ui/layout.rs` and `ui/mixer_panel.rs`

**Interfaces:**
- `layout::MIXER_STRIP_HEIGHT: f32 = 234.0`; `layout::mixer_column_width(area: Rect) -> f32` (window px) computed from
  `MAX_DEVICES + 1` columns and `MAX_DEVICES` gaps; `mixer_strip_cells(area, count)` and `master_cell(area)` both use it;
  `MIXER_STRIP_WIDTH` removed.
- `mixer_panel::strip_rects` returns the rows in the Design table, derived from the strip's own width; `StripRects` field
  names unchanged.
- `mixer_panel::draw_strip` paints PAN in its side cell, fader and meter in their shared y-range, the four sends in two
  rows, and the compact key rows.
- `mixer_panel::{master_fader_rect, master_meter_rect}(master: Rect, scale: f32) -> Rect` share the strip's fader/meter
  rows and insets; `draw_master` uses them and the live tests click through them.

- [x] **Step 1:** Update the failing geometry tests first: `mixer_panel.rs`'s row table test with the 234 px rows, fader/meter
  equality, PAN beside the fader and two-row send order; `panel_layout.rs` adds the column-width formula check and keeps
  the mixer-band-below-strips check. Update `mixer_live.rs` assertions that assume one send row or a 262 px strip, and replace its `183 px` strip-width pin with `layout::mixer_column_width` so Task 2's eight-device width needs no test edit.
- [x] **Step 2:** Run `cargo test -p acid-app --test panel_layout --test mixer_live` and the inline `mixer_panel` tests;
  expect FAIL on the old geometry.
- [x] **Step 3:** Implement the layout column width and the new `strip_rects`/painting geometry; bring `mixer_live` assertions
  to the new rects.
- [x] **Step 4:** Run `cargo test -p acid-app --test panel_layout --test mixer_live` and the inline tests; expect PASS. Run
  the whole workspace gate before committing.
- [x] **Step 5:** Commit.

### Task 2 — The rack holds eight, the strip is two rows, and the bands reflow

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `persist.rs`, `ui/dispatch.rs`, `ui/layout.rs`, `ui/strip.rs`,
  `ui/help.rs`, `ui/tips.rs`, `ui/mod.rs`, `main.rs`, `audio/mixer.rs` (comments)
- Test: `rust/crates/acid-app/tests/rack.rs`, `tests/persist.rs`, `tests/help_live.rs`, `tests/tips_live.rs`,
  `tests/devices_live.rs`, `tests/device_card_live.rs`, `tests/performance_complete_live.rs`, `tests/learn_highlight_live.rs`,
  `tests/panel_layout.rs`, inline tests in `device.rs`, `persist.rs`, `ui/dispatch.rs`, `ui/layout.rs`, `ui/strip.rs`,
  `midi/performance.rs` / `tests/performance.rs`

**Interfaces:**
- `MAX_DEVICES = 8`; `SAVE_VERSION = 45`; `DEVICE_DIGITS` = `Num1..Num8`.
- `layout::STRIP_BAND` = 16..78; `BANDS_PX` per the table; `PERFORM_ROW_HEIGHT = 62.0`, `PERFORM_BAND_HEIGHT = 98.0`,
  `STRIP_ROWS = 2`, `STRIP_ROW_GAP = 2.0`, `STRIP_BAND_HEIGHT = 62.0`.
- `perform_rows(area)` and `strip_cells(area) -> Vec<Rect>` derive `unit` from their band's design height and scale
  gaps/heights by it (see Design); `strip_cells` returns `MAX_DEVICES` slot rects in `MAX_DEVICES / STRIP_ROWS` columns.
- `PanelState::strip.cells` keeps only real devices; empty slots are painted from the layout.
- `main`'s capacity notices read "eight devices is the limit"; `tips::Control::DeviceCell`'s shortcut reads
  `ctrl + 1..8`; `ui/help.rs` reads `Ctrl+1..8` and "eight devices, + adds one; every one is saved with the song".

- [x] **Step 1:** Add/update failing tests: `tests/rack.rs` (`MAX_DEVICES == 8`, add/duplicate to 8, ninth refused, message
  "eight machines is the limit"), `tests/persist.rs` (v45 pin, 8-device round trip, v44 opens, ninth dropped), `tests/help_live.rs`
  / `tests/tips_live.rs` wording, inline `dispatch.rs` Num5/Num9 device keys, `layout.rs` new band heights and strip grid,
  `ui/strip.rs` empty-slot click/drag tests, `devices_live.rs` empty slot opens the picker and a drag across rows reorders.
- [x] **Step 2:** Run the focused tests and confirm failure (old four-cell strip/bands, old version pin, old wording).
- [x] **Step 3:** Implement `MAX_DEVICES`/save bump/shortcuts/wording, the new bands and fixed-62 performance split, the
  two-row `strip_cells` grid, the empty-slot paint/click, the drag restriction, and update every `strip_cells` caller and
  the tests that pin four. Update the `Mixer::new` pool comment for 8 devices.
- [x] **Step 4:** Run `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`;
  expect PASS.
- [x] **Step 5:** Commit.

### Task 3 — Drum face without the caption and the kit-name hover line

**Files:**
- Modify: `rust/crates/acid-app/src/ui/drum_panel.rs`, `ui/mod.rs`, `ui/strip.rs`, `ui/mixer_panel.rs`
- Test: `rust/crates/acid-app/tests/drum_live.rs`, `tests/devices_live.rs`, `tests/mixer_live.rs`, inline tests in
  `ui/drum_panel.rs`

**Interfaces:**
- `drum_panel::DIAL_BAND = 0.46`; `CAPTION` removed; `dial_cells` uses the full `dial_area`; no caption painting in
  `draw_dials`.
- `PanelState::device_detail(&self, index: usize) -> Option<String>` returns `Some(format!("Kit: {name}"))` for a
  kit-bearing device with a known kit name, else `None`.
- Strip cell-name and mixer strip-name hovers call `tips::hover_with(..., Control::DeviceCell, detail)`.

- [x] **Step 1:** Update/ add failing tests: inline `drum_panel` grid/dial geometry; `drum_live.rs` replace the `KIT Init` /
  `KIT {name}` painted-text assertions with a grid-floor + dial-diameter check and a "no `KIT ` caption painted on the
  face" check; add strip/mixer hover tests that a drum device's tooltip contains `Kit: <name>` and an acid device's does
  not, and that the device card's `KIT` row still shows it.
- [x] **Step 2:** Run `cargo test -p acid-app --test drum_live --test devices_live --test mixer_live` and the inline
  `drum_panel` tests; expect FAIL on the old caption/grid geometry.
- [x] **Step 3:** Implement `DIAL_BAND`, remove the caption, add `device_detail` and the two `hover_with` calls; update
  the live helpers/expectations.
- [x] **Step 4:** Run `cargo test -p acid-app --test drum_live --test devices_live --test mixer_live` plus
  `cargo test -p acid-app --lib`; expect PASS, then the whole workspace gate.
- [x] **Step 5:** Commit.

### Task 4 — The book, its pins, and the pictures

**Files:**
- Modify: `docs/guide/src/04-the-face.md`, `05-the-three-cards.md`, `14-midi.md`, `15-keyboard.md`,
  `18-a-rack-of-devices.md`, `19-a-devices-card.md`, `20-reference.md`, `22-the-drum-machine.md`, `24-the-mixer.md`,
  `29-performance-templates.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/README.md` and retaken `docs/guide/src/img/*.png`

**Interfaces:**
- `./docs/guide/check.sh` exits 0 with new pins for `EMPTY SLOT`, eight devices, `Ctrl+1..8`, the two-row strip, the
  compact mixer (PAN beside fader / meter with fader), the kit name on hover, and gone-guards for the retired four-device
  and old mixer claims (including the old drum `KIT 808` caption claim).

- [x] **Step 1:** Edit the guide pages listed above for eight devices, the two-row strip, the new band heights, the drum
  face caption removal + kit tooltip, the compact mixer strip, and `DEVICE 1..8` (noting the shipped templates still map
  the first four devices); update `check.sh` pins and gone-guards.
- [x] **Step 2:** Run `./docs/guide/check.sh` from the repo root; expect `guide: ok` (fail until prose matches).
- [x] **Step 3:** Retake every picture whose strip, mixer or drum face changed, following the AGENTS screenshot recipe:
  fresh `Xvfb :NNN -screen 0 2000x1400x24` (check `getdisplaygeometry` 2000 1400 and window 1960x1340), fresh
  `TAKKA_ACID_DATA_DIR` per session, pointer parked away, `import -window` uncropped, and append each retake to its row
  in `docs/guide/src/img/README.md`. Kill only the Xvfb and app PIDs this session started; confirm `pgrep` is clear.
- [x] **Step 4:** Run `./docs/guide/check.sh`, then the whole gate (`cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`); expect PASS.
- [x] **Step 5:** Commit.

## Progress

- **Planning — done (2026-12-24).** Scope confirmed with the player through three browser mockups: Option A (two rows of
  four, always eight slots with `EMPTY SLOT`, full-height `+`), the drum face losing `KICK` / `KIT 808` (kit name in the
  hover tip and the card's `KIT` row), and the compact 100 px strip with the meter aligned to the fader (the player's
  requested change). Rulings: the extra 32 px comes from the empty upper performance row; the drum grid pays for its
  share via the removed caption; mixer columns derive from `MAX_DEVICES`; `SAVE_VERSION` 44 → 45 protects devices 5–8;
  an `EMPTY SLOT` click opens the picker; the shipped MIDI templates are unchanged this phase and a holes audit + template
  extension is the next phase; the latency/headroom question is a later round. Cost if the mixer column derivation is
  wrong: the 100 px target moves and only `mixer_column_width` changes. Cost of the save bump: a v44 build refuses v45
  files, the intended trade.
- **Task 1 — done (2026-12-24, commit `6dc4ddf`).** Compact mixer strip and derived nine-column console. `layout::MIXER_STRIP_HEIGHT = 234.0`,
  `MIXER_STRIP_WIDTH` removed and replaced by `mixer_column_width(area)` derived for `MAX_DEVICES + 1` columns and
  `MAX_DEVICES` gaps; `mixer_strip_cells` and `master_cell` share it. `strip_rects` uses the 234 px row table (name 4..20,
  fader and meter 26..102, PAN right 42 px on 24..84, sends 2 × 2 at 108..136 / 136..164, PRE/POST 168..182, SOLO/MUTE
  186..200, locks 204..216); `StripRects` field names and knob ids unchanged. Added `master_fader_rect`/`master_meter_rect`
  sharing the strip fader/meter rows and updated the master name/fader/meter drawing. Ruling followed: `MAX_DEVICES` stays 4
  here, so `mixer_column_width` yields 184.8 design px until Task 2; no band heights, strip rows, drum face or guides touched.
  Tests: updated `panel_layout.rs` column-width formula check, `mixer_panel.rs` row-table and master fader/meter tests,
  `mixer_live.rs` two-row send test and master-fader clicks via `master_fader_rect`, strip-width pin uses
  `mixer_column_width`. Focused tests (`cargo test -p acid-app --lib`, `--test panel_layout --test mixer_live`) PASS; gates
  `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check` PASS. No blockers.
- **Task 2 — done (2026-12-24, commit `f8f2141`).** `MAX_DEVICES = 8`, `SAVE_VERSION = 45`, `DEVICE_DIGITS = Num1..Num8`;
  strip band 16..78 (62 px), performance band 334..432 (98 px: 30 top + 6 gap + 62 shared), knobs 146..322, steps/switches/
  transport unchanged. `perform_rows` and `strip_cells(area) -> Vec<Rect>` derive their unit from the band's own design
  height (`PERFORM_ROW_HEIGHT = 62`, `PERFORM_BAND_HEIGHT = 98`, `STRIP_BAND_HEIGHT = 62`, `STRIP_ROWS = 2`,
  `STRIP_ROW_GAP = 2`); `strip_add_rect` scales its 30 px width by the band unit. `strip_cells` always returns 8 slots in
  2 rows of 4, row-major; `strip::paint` draws unfilled slots as recessed `EMPTY SLOT` cells that open the picker (unless
  learning) and wear `Control::DeviceAdd` help, while drag start, `over`, drop marker and release are looked up in the
  filled slice only so empty slots are never drop targets. Wording to eight in `help.rs`, `tips.rs` (including the `MIX`
  tip's "eight strips and a master" — recorded ruling: its old "four strips" became false when the console widened) and
  `main.rs`'s two notices; `Mixer::new`'s delay-pool comment now says 34 lines / ~42 MB (26 MB eco). All `strip_cells`
  callers updated (`device_card_live`, `devices_live`, `performance_complete_live`, `tips_live`, `learn_highlight_live`,
  inline `strip.rs`/`layout.rs`). Tests added/updated: `tests/rack.rs` (8-cap, ninth refused), `tests/persist.rs` (v45 pin,
  v44 opens its four devices, 8-device round trip, ninth dropped), `tests/help_live.rs` / `tests/tips_live.rs` /
  inline `tips.rs` wording, `ui/dispatch.rs` Num5→Some(4)/Num8→Some(7)/Num9→None, `layout.rs` band heights and 8-slot
  two-row grid at 0.65×/1.0×/1.6×, `strip.rs` slot/key geometry, `devices_live.rs` empty-slot paint/click/help,
  filled-only drag restriction and cross-row reorder, `panel_layout.rs` 62 px shared / 30 px top rows and mixer band ending
  at the steps. Focused tests and the full gates (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`) PASS. No drum-face caption, template, guide, docs or screenshot edits (Tasks 3–4 own
  those).
- **Task 3 — done (2026-12-24, commit `7c1f300`).** Drum face caption removed: `DIAL_BAND = 0.46`, `CAPTION` and both
  caption `painter.text` calls deleted, `dial_cells` draws in the full `dial_area` (design dial diameter ~63 px, grid
  ~297 px, grid cell > 8 px at 0.65×). Added `PanelState::device_detail(index) -> Option<String>` (`Kit: <name>` for a
  kit-bearing device with a `kit_names` entry, else `None`). Strip cell-name hover uses `learn::hover_with(..., DeviceCell,
  focus_target, detail)` (recorded ruling: this ends at `tips::hover_with` while preserving the learn-mapped detail that
  `learn::hover` already showed); mixer `draw_strip` name hover uses `tips::hover_with(..., DeviceCell, detail)`. Tests:
  inline `drum_panel` grid/dial geometry + full-band test; `drum_live` no `KIT ` caption on the face (fresh `Init` and a
  factory kit), grid-height/dial-floor check, selected voice labelled once on its row, and the card's `KIT` row still
  naming the kit; `devices_live` and `mixer_live` drum hover contains `Kit: 808` while an acid device adds no kit line
  (and a drum device with no kit-name entry adds no line). Focused tests (`drum_live`, `devices_live`, `mixer_live`,
  `--lib`) and full gates (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`) PASS. Guide, docs and screenshots untouched (Task 4 owns them).
- **Task 4 — done (2026-12-24, commit `ec36762`).** The book, its pins and its pictures describe eight devices, the two-row
  strip, the reflowed bands, the compact eight-channel console and the captionless drum face. Guide pages edited: `01`,
  `04`, `05`, `14`, `15`, `18`, `19`, `20`, `22`, `24`, `29` (plus the `README.md` summary) — `EMPTY SLOT` slots and the
  two-row strip, the 62/30/62 band heights, `Ctrl+1..8`, “Eight machines is the limit”, the 234 px strip with `PAN` beside
  the fader and the meter sharing its row, the four sends in two rows of two, nine 100 px columns in an eight-channel
  console, `DEVICE 1..8` for learn/custom maps while noting shipped templates still cover the first four, and the drum
  kit name moved to the strip/mixer hover (`Kit: <name>`) and card `KIT` row. `docs/guide/check.sh` gained phase-47 pins
  (eight machines, two rows of four, `EMPTY SLOT`, `Ctrl+1..8`, compact mixer facts, `DEVICE 1..8`, kit hover, no drum
  caption) and gone-guards for the retired four-device, four-wide mixer, 406 px, `Ctrl+1..4`, `KIT 808`/`KIT Init` and
  voice-name-above-dials claims. Retaken 33 screenshots on fresh `Xvfb :400` (2000x1400, window 1960x1340) with fresh
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-47-*` per session: all full-face pictures showing the strip or moved bands, the
  band crops (`strip`, `top-strip`, `knob-row`, `sampler-lfo`, `delay-column`), `drum-face` and `drum-playing`, the mixer
  console and variants, and `help-card`; full-panel cards that cover the face (`settings`, `performance`, `banks`, `mapping`,
  `kit-browser`, `sample-browser`) and the unchanged-band crops (`step-row`, `switches`, `transport`, `35-grid`) were left
  alone. `docs/guide/src/img/README.md` records the session, new crops/click coordinates and every retaken row. `./docs/guide/check.sh`
  says `guide: ok`; gates `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo fmt --check` PASS. `Xvfb :400` and the debug app were killed; `pgrep` confirmed no process remained. No code
  changes beyond the guide/book and `README.md` summary; no blockers.
- **Branch review — done (2026-12-24).** A fresh read-only reviewer on the strong tier read `00-phase-47.md`, `01-eight-devices.md`,
  the whole `ea3adff..HEAD` diff and `AGENTS.md`, and checked the changed seams in source. Verdict: **no issues found, merge
  OK** — branch does the plan task-for-task with no extra work beyond the documented README summary edit; catalogue and
  geometry conventions hold; audio path stays allocation/lock-free; save contract pinned; drag/drop empty-slot handling and
  the cross-row reorder are tested; no missing tests or deferred gaps. No fixes were needed. Final gates re-run by the
  supervisor before merge.
