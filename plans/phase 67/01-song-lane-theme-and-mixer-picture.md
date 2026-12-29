# Song lane device theme and mixer picture rule Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In SONG mode each lane's left-hand device name chip wears that device's own theme (panel fill, silkscreen name, accent on selection), matching its cell in the top device selector; `AGENTS.md` records the mixer screenshot population rule and `mixer.png` is retaken with at least six devices and a few themes.

**Architecture:** `timeline::LaneMirror` carries the device's `Scheme` from the rack mirror; `timeline::draw` paints the lane label chip from `theme::palette(lane.scheme)` instead of the panel's palette. No new controls, schemes, glyphs, save/MIDI/audio/arrangement changes. Task 2 is documentation and a fresh screenshot only.

**Tech Stack:** Rust, egui/eframe (`acid-app`), cargo nextest, mdBook guide, Xvfb/xdotool/ImageMagick.

## Global Constraints

- Panel stays **980 × 670 design px**; all geometry scales with the band/area unit at 0.65×, 1.0×, 1.6×.
- No change to the save file / `SAVE_VERSION`, MIDI mappings, learn targets, arrangement model, undo stacks or audio path.
- No new controls, no new fonts/glyphs (existing ASCII text and shapes only).
- No `_` arm on catalogue enums; no new `pub fn` without a caller (tests count); one catalogue per control.
- Keep `roll_area`, `draw_bar_strip`, the Song geometry from phase 66 and all other faces unchanged.
- Gates after Task 1: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh` from the root.
- Task 2 runs `./docs/guide/check.sh` and the cargo gates; screenshots use the exact recipe in `AGENTS.md` (fresh `TAKKA_ACID_DATA_DIR`, display checked `2000 1400`, window `1960x1340`, pointer parked at `1990,1390`, `import -window` uncropped, app and Xvfb killed and `pgrep` clean).

## Review Focus

- **Two devices with different schemes** — each lane name chip uses its own device's `panel` fill and `silkscreen` / `silkscreen_dim` ink; selecting one lane switches that lane's name to its own `silkscreen` and does not repaint other lanes.
- **No regression to other faces** — only `timeline.rs` lane labels change; the strip cell and device card remain the authority for theme colours.
- **Mixer picture populations** — `mixer.png` shows at least six different device kinds and at least three distinct theme colours across the rack/top strip, is uncropped 1960 × 1340, and its `img/README.md` row records the state and command.
- **The rule is in `AGENTS.md`** — under Documentation's screenshot guidance, requiring at least six devices and a few themes for mixer-screen pictures; no other section replaced.

---

### Task 1: Lane name chips wear each device's own theme

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Modify: `docs/guide/check.sh`

**Interfaces:**
- Consumes: `theme::palette(scheme)`, `crate::device::Scheme`, existing `timeline::LaneMirror` and `timeline::mirror`.
- Produces:
  - `timeline::LaneMirror` gains `pub scheme: crate::device::Scheme`; `timeline::mirror` fills it from `device.scheme`.
  - In `timeline::draw`, per lane `let lp = theme::palette(lane.scheme);`; the label chip is `Rect::from_min_max(rect.min, Pos2::new(note_rect.left() - 2.0 * s, rect.bottom()))`, filled with `lp.panel` (rounded `2.0 * s`) before the lane stroke; its name is painted with `lp.silkscreen` when selected else `lp.silkscreen_dim`, same label text and alignment as before.
- [x] **Step 1: Write the failing test**

In `tests/timeline_live.rs` add:

```rust
#[test]
fn lane_names_wear_their_own_device_theme() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid).expect("room for a second device");
    rack.set_scheme(1, acid_app::device::Scheme::FestivalCitrus);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let a = area();
    let scale = s();
    let second_lane = timeline::lane_rect(a, scale, 1, false);
    let second_inks = painted_text_inks(&out);
    let (_, _, second_ink) = second_inks
        .iter()
        .find(|(rect, text, _)| text.starts_with("ACID 2") && second_lane.contains_rect(*rect))
        .expect("ACID 2 lane name painted");
    assert_eq!(
        *second_ink,
        acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).silkscreen_dim
    );
    let chip = Rect::from_min_max(
        second_lane.min,
        Pos2::new(
            timeline::lane_note_cell(second_lane, scale).left() - 2.0 * scale,
            second_lane.bottom(),
        ),
    );
    assert!(
        painted_rects(&out).iter().any(|(rect, fill)| {
            rect.contains(chip.center())
                && *fill == acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).panel
        }),
        "lane 2 name chip does not wear its device's panel colour"
    );

    panel.timeline_view.selected_device = Some(2);
    timeline::mirror(&rack, &mut panel.timeline_view);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let (_, _, selected_ink) = painted_text_inks(&out)
        .into_iter()
        .find(|(rect, text, _)| text.starts_with("ACID 2") && second_lane.contains_rect(*rect))
        .expect("selected ACID 2 lane name painted");
    assert_eq!(
        selected_ink,
        acid_app::ui::theme::palette(acid_app::device::Scheme::FestivalCitrus).silkscreen
    );
}
```

Adjust imports if needed (`painted_rects`, `painted_text_inks`, `theme`). If the mirrored selection reset needs re-opening, follow the existing test style.

- [x] **Step 2: Run the failing test**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live lane_names_wear_their_own_device_theme`
Expected: FAIL — `LaneMirror` has no `scheme` and the lane name is painted in the panel's palette.

- [x] **Step 3: Implement the mirror and lane chip colours**

In `timeline.rs`:
- Add `pub scheme: crate::device::Scheme` to `LaneMirror` and fill `scheme: device.scheme` in `timeline::mirror`.
- In `draw`, compute `let lp = theme::palette(lane.scheme);` for each lane. Compute `note_rect`/`auto_rect`, paint the label chip fill `lp.panel` at `Rect::from_min_max(rect.min, Pos2::new(note_rect.left() - 2.0 * s, rect.bottom()))` rounded `2.0 * s` before the lane rect stroke, and use `lp.silkscreen` / `lp.silkscreen_dim` as the label text colour. Keep the label text, rect and `text::fit` unchanged. Keep the lane border logic as it is.

- [x] **Step 4: Update the guide and pin**

In `docs/guide/src/30-song-and-timeline.md` add a sentence in the opening face description: each lane's left-hand device name wears that device's own theme colour, matching its cell in the top strip. Add `"device's own theme colour"` to the Song fact list in `docs/guide/check.sh` without removing any existing pin.

- [x] **Step 5: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live`
Expected: PASS.
Then run `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh` from the repo root. All green.

- [x] **Step 6: Update Progress and commit**

Add a Task 1 entry to `## Progress` with evidence, then:

```bash
git add rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/tests/timeline_live.rs docs/guide/src/30-song-and-timeline.md docs/guide/check.sh "plans/phase 67/01-song-lane-theme-and-mixer-picture.md"
git commit -m "feat(ui): paint song lane names in their own device theme"
```

---

### Task 2: Mixer screenshot rule in AGENTS.md and a six-device themed mixer.png

**Files:**
- Modify: `AGENTS.md`
- Modify: `docs/guide/src/img/mixer.png`
- Modify: `docs/guide/src/img/README.md`

**Interfaces:**
- Consumes: the screenshot recipe in `AGENTS.md` (Xvfb, `WINIT_X11_SCALE_FACTOR=2`, fresh `TAKKA_ACID_DATA_DIR`, `xdotool`, `import`).
- Produces: the mixer-picture population rule in `AGENTS.md`; a retaken `img/mixer.png`; updated `img/README.md` row and session note.

- [x] **Step 1: Add the rule to AGENTS.md**

Under `## Documentation` → `Taking screenshots`, before `**Check the display before you trust a grab.**`, add a short rule: when a screenshot is of the mixer screen (`mixer.png` or any picture showing the mixer strips), populate the rack with **at least six different devices** and a **few different themes** before the grab; a first-run single-device console does not show the strips or theme colours. Keep the wording consistent with the rest of `AGENTS.md`.

- [x] **Step 2: Retake `mixer.png` with six devices and several themes**

Follow the screenshot recipe in `AGENTS.md` exactly:
- Build `cargo build -p acid-app --bin takka-acid`; choose a free Xvfb display, start `Xvfb :N -screen 0 2000x1400x24`, verify `DISPLAY=:N xdotool getdisplaygeometry` says `2000 1400` before launching the app.
- Fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-67-mixer`, launch with `WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY=`.
- Add five more devices so the rack has six different kinds (e.g. ACID 1, DRUMS 2, SAMPLER 3, POLYSAMPLER 4, FM 5, JUNIOR 6) through `+` and the device picker.
- Give the devices several different themes using the device card's `COLOUR` picker (select a device cell, open its card via the selected cell's caret, pick a theme row; close/repeat). At least three distinct themes must be visible across the rack and top strip; make the selected device's theme one of them so the mixer face itself is themed.
- Open `MIX` from the bottom action row; drive it with rects computed from the current layout (`layout::layout(980 × 670)`, `strip_add_rect`, `bottom_row::cell`, `device_card::{card_rect, rows, theme_rows, picker_rect, picker_rows}`, `device_card` caret / strip cell rects) via a throwaway `examples/print_rects.rs` deleted afterwards, or the existing documented coordinates where they still hold. Do not guess coordinates from a grab.
- Park the pointer at `1990,1390`, wait for any notice to clear, verify `xdotool getwindowgeometry` says `1960x1340`, grab `import -window <id> docs/guide/src/img/mixer.png` uncropped.
- Kill the app and Xvfb by exact PID; `pgrep -x takka-acid` and `pgrep -a Xvfb` must show nothing started by the session.

- [x] **Step 3: Update `docs/guide/src/img/README.md`**

Update the `img/mixer.png` row: retake date (2026-12-29 or current date), the described state (six devices with their kinds/names, the themes, four empty channels to the right of the six? mention the actual six filled strips and remaining empty boxes, `MASTER` at the right wall, the effects band and `MIX` lit), and the exact command/drive (fresh directory, clicks, display/window geometry, pointer park). Add/update a matching session note if that is the file's pattern. Keep every existing row.

- [x] **Step 4: Run the guide check and gates**

Run from the repo root: `./docs/guide/check.sh` — must print `guide: ok`.
Run from `rust`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` — all green.

- [x] **Step 5: Update Progress and commit**

Add a Task 2 entry to `## Progress` with evidence (picture population, geometry check, guide check), then:

```bash
git add AGENTS.md docs/guide/src/img/mixer.png docs/guide/src/img/README.md "plans/phase 67/01-song-lane-theme-and-mixer-picture.md"
git commit -m "docs: record the mixer picture population rule and retake mixer.png"
```

---

### Task 3: Song-face picture with six themed devices

**Files:**
- Modify: `AGENTS.md`
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Create: `docs/guide/src/img/song.png`
- Modify: `docs/guide/src/img/README.md`

**Interfaces:**
- Consumes: Task 1's lane name themes and Task 2's screenshot recipe.
- Produces: the population rule in `AGENTS.md` covering Song-face pictures; `img/song.png` (1960x1340) showing six devices with multiple themes in Song mode; an image reference in `30-song-and-timeline.md`; an `img/README.md` row and session note.

- [x] **Step 1: Extend the AGENTS.md rule to Song mode**

Update the paragraph added in Task 2 so it reads that a picture of the mixer screen (`mixer.png` or any picture showing the mixer strips) **or of the Song face** (`song.png` or any picture showing the song timeline) is taken with the rack populated: at least six different devices and a few different themes, so the strips/lanes and their theme colours are in the grab. Keep it in the same location and style.

- [x] **Step 2: Take `song.png` with six themed devices in Song mode**

Follow the screenshot recipe and Task 2's six-device/six-theme setup (ACID 1 Festival Citrus, DRUMS 2 Synth Neon, SAMPLER 3 Jazz Lounge, POLYSAMPLER 4 Lo Fi Rain, FM 5 Vinyl Noir, JUNIOR 6 Choir Pastel). Open Song mode from the bottom action row's `SONG` key, selecting ACID 1 so the face's own palette is its theme; verify all six lane name chips are painted in their own device themes matching the top strip, with the `RACK` lane and clip band visible, no notice or tooltip, pointer parked at `1990,1390`, window `1960x1340`, and grab `import -window` uncropped to `docs/guide/src/img/song.png`. Compute click coordinates from the current layout via a throwaway `examples/print_rects.rs` (deleted afterwards). Kill the app and Xvfb by exact PID and confirm `pgrep` shows nothing started by the session.

- [x] **Step 3: Add the picture to the guide and README**

In `docs/guide/src/30-song-and-timeline.md`, add `![The song timeline: six devices in their own themes](img/song.png)` beneath the opening paragraph. In `docs/guide/src/img/README.md`, add a row for `img/song.png` with the state and command, and update the phase-67 session note. Keep every existing row and note.

- [x] **Step 4: Run the guide check and gates**

Run from the repo root: `./docs/guide/check.sh` — must print `guide: ok`.
Run from `rust`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` — all green.

- [x] **Step 5: Update Progress and commit**

Add a Task 3 entry to `## Progress` with evidence (picture population, geometry check, guide check), then:

```bash
git add AGENTS.md docs/guide/src/30-song-and-timeline.md docs/guide/src/img/song.png docs/guide/src/img/README.md "plans/phase 67/01-song-lane-theme-and-mixer-picture.md"
git commit -m "docs: retake the song face with six themed devices"
```

---

## Non-goals

- No arrangement model, clip data, undo, save-format, `SAVE_VERSION`, MIDI template, learn-target or audio-path change.
- No new controls, themes, fonts/glyphs, or lane geometry changes.
- No screenshots other than the `mixer.png` and `song.png` pictures named in Tasks 2-3.
- No change to the strip cells, device card, mixer strips or any other face's palette logic.

## Progress

- [x] Task 1 — lane name chips wear each device's own theme.
  - `LaneMirror` carries `scheme` from `device.scheme`; `timeline::draw` fills each lane's
    label chip with `theme::palette(lane.scheme).panel` before the lane stroke and paints the
    name in that palette's `silkscreen` / `silkscreen_dim`.
  - Test `timeline_live::lane_names_wear_their_own_device_theme`: failed before the fix
    (`#7A_5C_00_FF` vs Festival Citrus `#7A_74_24_FF`), passes after; checks unselected ink,
    chip fill and selected ink for a second device in `FestivalCitrus`.
  - Guide: `30-song-and-timeline.md` states each lane's name wears its own device theme;
    pin `"device's own theme colour"` added to `check.sh`. `./docs/guide/check.sh` → `guide: ok`.
  - Gates: `cargo nextest run --workspace` (3163 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, all green.
- [x] Task 2 — AGENTS.md mixer screenshot rule and six-device themed `mixer.png`.
  - `AGENTS.md` adds the mixer-screenshot population rule under `## Documentation` → Taking screenshots, before
    `**Check the display before you trust a grab.**`: a mixer-screen picture (or any picture showing the mixer strips)
    needs at least six different devices and a few different themes populated before the grab.
  - `docs/guide/src/img/mixer.png` retaken 2026-12-30 on fresh `Xvfb :670` (`getdisplaygeometry` `2000 1400`,
    `getwindowgeometry` `1960x1340`) with fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-67-mixer`:
    `+` → `DRUMS 2`, `SAMPLER 3`, `POLYSAMPLER 4`, `FM 5`, `JUNIOR 6`; themes set via each device card's `COLOUR`
    row to `FESTIVAL CITRUS` (ACID 1), `SYNTH NEON` (DRUMS 2), `JAZZ LOUNGE` (SAMPLER 3), `LO FI RAIN`
    (POLYSAMPLER 4), `VINYL NOIR` (FM 5) and `CHOIR PASTEL` (JUNIOR 6); `ACID 1` selected, `MIX` at 707,1266,
    pointer parked at 1990,1390, `import -window` uncropped. Picture shows six filled strips and two dark empty
    boxes, `MASTER` pinned right, the effects band naming `ACID 1`, `MIX` lit, and six distinct top-strip cell
    colours. Rect coordinates came from a throwaway `examples/print_rects.rs`, deleted afterwards.
  - `docs/guide/src/img/README.md`: `img/mixer.png` row state and drive updated and the phase-67 session note added.
  - Guide check: `./docs/guide/check.sh` → `guide: ok`. Gates: `cargo nextest run --workspace` (3163 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, all green. Pre-existing release
    `takka-acid` instance (PID 28055) left untouched; only the debug app and `Xvfb :670` started by the session
    were killed by exact PID. No Rust source files changed.
- [x] Task 3 — Song-face picture with six themed devices and AGENTS.md coverage.
  - `AGENTS.md` population rule now covers both the mixer screen (`mixer.png` / any picture showing the mixer strips) and
    the Song face (`song.png` / any picture showing the song timeline): at least six different devices and a few different
    themes, so the strips/lanes and their theme colours are in the grab.
  - `docs/guide/src/img/song.png` added 2026-12-30 on fresh `Xvfb :671` (`getdisplaygeometry` `2000 1400`,
    `getwindowgeometry` `1960x1340`) with fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-67-song`: same six devices and six
    themes as Task 2 (`ACID 1` Festival Citrus, `DRUMS 2` Synth Neon, `SAMPLER 3` Jazz Lounge, `POLYSAMPLER 4` Lo Fi Rain,
    `FM 5` Vinyl Noir, `JUNIOR 6` Choir Pastel), `ACID 1` selected at 131,72 so the face palette is Festival Citrus, the
    bottom action row's `SONG` at 1798,1266 opened the timeline, pointer parked at 1990,1390, `import -window` uncropped.
    Picture shows the six lane name chips in their own themes matching the six top-strip cells, the `RACK` lane with `AUTO`
    and the clip band (`NO CLIP SELECTED` with `UNDO`/`SPLIT`/`DUP`/`MAKE UNIQUE`/`CAPTURE`/`PLACE`/`DELETE`), no notice or
    tooltip. Rect coordinates came from a throwaway `examples/print_rects.rs` over `layout::layout(980 × 670)`,
    `layout::strip_cells`, `layout::strip_add_rect`, `strip::{name_rect, caret_rect}`, `bottom_row::{cell, label}` and
    `device_card::{card_rect, rows, theme_rows, picker_rect, picker_rows}`, deleted afterwards.
  - `docs/guide/src/30-song-and-timeline.md`: added `![The song timeline: six devices in their own themes](img/song.png)`
    beneath the opening paragraph. `docs/guide/src/img/README.md`: added the `img/song.png` row and extended the phase-67
    session note to cover both sessions.
  - Guide check: `./docs/guide/check.sh` → `guide: ok`. Gates: `cargo nextest run --workspace` (3163 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, all green. Pre-existing release
    `takka-acid` instance left untouched; only the debug app and `Xvfb :671` started by the session were killed by exact
    PID. No Rust source files changed.
- Branch review (fresh strong-tier reviewer): OK with notes — 0 Critical, 0 Important, 2 Minor. Fixed on the branch:
  the `img/mixer.png` row header date is now 2026-12-30 (matching the retake and the session note), and
  `lane_names_wear_their_own_device_theme` now also asserts lane 1's `Black` ink and chip fill stay unchanged when lane 2 is
  selected. Note left as-is per Task 1 Interfaces: the selected-lane border uses the panel palette's `led_accent`, which equals
  the selected device's own accent because `main` mirrors `panel.scheme` from the selected device; a later cleanup could use
  `lp.led_accent` directly. Re-ran gates: `cargo nextest run --workspace` (3163 passed, 1 skipped), clippy `-D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh` → `guide: ok`.
- Scoped re-review of `dfcc7caf` confirmed the README date and flagged the lane-1 chip-fill assertion as tautological
  (the full-lanes background matched) with `panel.scheme` still `Black` for the selected-lane frame. Fixed in `HEAD`:
  `panel.scheme = FestivalCitrus` mirrors the real selection alongside `timeline::mirror`, and the chip assertion compares
  the rect's min/max to `first_chip` within 0.01. Re-ran gates: 3163 passed, 1 skipped; clippy `-D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh` → `guide: ok`.
