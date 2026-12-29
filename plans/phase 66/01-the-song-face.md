# The Song face — all eight lanes, a real rack lane and inline automation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The SONG timeline fills the middle of the panel, always lays out all eight fixed-height device lanes with `RACK` as its own lane, keeps the track list visible while automation/clip envelopes are edited in an inline strip, and turns the `LANE`/`ENV` picker into a card.

**Architecture:** `layout::timeline_area` gives the Song face the knob+step+performance bands (`16,151`..`964,611` design). `ui::timeline` stacks header, ruler, lanes, rack lane and a taller clip/selection band inside its `PAD = 6` inner rect. Lanes divide `tracks_rect` into `MAX_DEVICES` fixed slots; the automation strip eats `AUTO_PANEL_H = 88` design px from the bottom of the lanes region when open, above the rack lane. The picker is a card centred over the lanes. No engine, save, MIDI or arrangement-model changes.

**Tech Stack:** Rust, egui/eframe (`acid-app`), cargo nextest, mdBook guide.

**Spec:** [`docs/superpowers/specs/2026-12-29-song-view-layout-design.md`](../../docs/superpowers/specs/2026-12-29-song-view-layout-design.md)

## Global Constraints

- Panel stays **980 × 670 design px**; all geometry scales with the band/area unit at 0.65×, 1.0×, 1.6×.
- No change to the save file / `SAVE_VERSION`, MIDI mappings, learn targets, arrangement model, undo stacks or audio path.
- No new controls, no new fonts/glyphs (existing ASCII text and shapes only).
- No `_` arm on catalogue enums; no new `pub fn` without a caller (tests count); one catalogue per control.
- Keep `roll_area` and the bar-editor strip (`draw_bar_strip` in `ui/mod.rs` still uses `layout::roll_area`) unchanged.
- Gates after each code task: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Guide task also runs `./docs/guide/check.sh` from the repo root.
- No screenshot retake or `docs/guide/src/img/README.md` change: the guide has no Song-face image.

## Review Focus

- **An 8-device rack** — all eight device names must be painted and lane 8 must be clickable/selectable, never covered by `RACK` (Task 1 test `eight_devices_paint_and_select_their_eight_lanes`).
- **More automation lanes than visible rows** — the lane list window must follow the selected lane so the selected row is shown and clickable (Task 2 test in `automation_live.rs`).
- **Picker with the largest catalogue (37 targets)** at 0.65×/1.0×/1.6× — every key inside the timeline area and no two keys overlapping (Task 2 geometry test).
- **Fewer than eight devices** — lane slots keep the fixed eight-slot height; existing devices keep slots 0..n and nothing else appears/selects (Task 1 geometry + 8-device tests).
- **`ENV` on a bar with no clip** — no `CLIP ENVELOPE` strip opens and lanes keep full height; with a clip the strip opens and tracks stay painted (Task 2 `clip_automation_live.rs` tests).

---

### Task 1: Expanded Song face, eight fixed lanes, rack lane and clearer band

**Files:**
- Modify: `rust/crates/acid-app/src/ui/layout.rs`
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (line ~1592 timeline draw call)
- Test: `rust/crates/acid-app/tests/panel_layout.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/record_live.rs`
- Test: `rust/crates/acid-app/tests/bar_edit_live.rs`

**Interfaces:**
- Consumes: existing `layout::PanelLayout`, `layout::drum_boxes(l)`, `timeline::*` callers/tests.
- Produces:
  - `layout::timeline_area(l: &PanelLayout) -> egui::Rect` — `Rect::from_min_max(l.knobs.area.min, Pos2::new(l.knobs.area.right(), drum_boxes(l).bottom()))`; design `(16,151)..(964,611)`.
  - `timeline::timeline_area(layout: &layout::PanelLayout) -> Rect` delegates to `layout::timeline_area`.
  - constants in `timeline.rs`: `BAND_H = 32.0` (was 26), `RACK_H = 26.0` (new).
  - `timeline::rack_row_rect(area, s) -> Rect`: `RACK_H` tall, full inner width, bottom at `band_rect(area, s).top()`.
  - `timeline::lanes_rect(area, s) -> Rect`: from `ruler_rect(...).bottom()` to `rack_row_rect(...).top()`.
  - `timeline::lane_rect(area: Rect, s: f32, index: usize) -> Rect`: slot `index` of `crate::device::MAX_DEVICES` equal slots in `lanes_rect`, top aligned (no `count` parameter; fixed eight slots).
  - `timeline::lane_note_cell` / `lane_auto_cell` keep names; arm key height capped to `((lane.height() - 6.0 * s).min(28.0 * s)).max(1.0)`.

- [ ] **Step 1: Write the failing layout and geometry tests**

In `tests/panel_layout.rs`, import `timeline_area` from `acid_app::ui::layout` and add:

```rust
#[test]
fn timeline_area_covers_the_knob_step_and_performance_bands() {
    for (w, h) in [(700.0, 400.0), (980.0, 670.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        let l = layout(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h)));
        let scale = l.panel.height() / acid_app::ui::theme::DESIGN_SIZE.y;
        let a = timeline_area(&l);
        assert!((a.top() - l.knobs.area.top()).abs() < 0.01);
        assert!((a.bottom() - drum_boxes(&l).bottom()).abs() < 0.01);
        assert!((l.actions.top() - a.bottom() - 6.0 * scale).abs() < 0.05);
        assert!((a.left() - l.knobs.area.left()).abs() < 0.01);
        assert!((a.right() - l.knobs.area.right()).abs() < 0.01);
        assert!(!a.intersects(l.actions));
    }
}
```

In `tests/timeline_live.rs`, update `timeline_geometry_fits_its_area_and_controls_do_not_overlap` so its per-scale area is `let area = timeline::timeline_area(&layout::layout(Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 670.0 * scale))));` for `for scale in [0.65f32, 1.0, 1.6]` and assert:

```rust
let header = timeline::header_rect(area, scale);
let ruler = timeline::ruler_rect(area, scale);
let lanes = timeline::lanes_rect(area, scale);
let rack = timeline::rack_row_rect(area, scale);
let band = timeline::band_rect(area, scale);
assert!(header.bottom() <= ruler.top() + 0.01);
assert!(ruler.bottom() <= lanes.top() + 0.01);
assert!(lanes.bottom() <= rack.top() + 0.01);
assert!(rack.bottom() <= band.top() + 0.01);
assert!((band.height() - 32.0 * scale).abs() < 0.05);
assert!(!lanes.intersects(rack));
assert!(!rack.intersects(band));
// fixed eight slots, equal height, inside lanes, none overlapping rack
let first = timeline::lane_rect(area, scale, 0);
let eighth = timeline::lane_rect(area, scale, 7);
assert!((first.height() - lanes.height() / 8.0).abs() < 0.05);
assert!(eighth.bottom() <= lanes.bottom() + 0.05);
assert!(!eighth.intersects(rack));
```

Add a new test in `tests/timeline_live.rs`:

```rust
#[test]
fn eight_devices_paint_and_select_their_eight_lanes() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(DeviceKind::Acid).expect("room for eight");
    }
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for number in 1..=8 {
        assert!(texts.contains(&format!("ACID {number}")), "track {number} missing: {texts}");
    }
    let a = area();
    let scale = s();
    let rack_row = timeline::rack_row_rect(a, scale);
    let eighth = timeline::lane_rect(a, scale, 7);
    assert!(eighth.bottom() <= rack_row.top() + 0.01, "lane 8 is covered by the rack lane");
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        eighth.center().y,
    );
    click_in(&ctx, screen(), &mut panel, &shared, pos, Modifiers::default());
    assert_eq!(panel.timeline_view.selected_device, Some(8));
}
```

Update every existing `lane_rect(area, scale, index, count)` call in `timeline_live.rs`, `record_live.rs` and `bar_edit_live.rs` to the new 3-argument fixed-slot API (`lane_rect(area, scale, 0)`, etc.).

- [ ] **Step 2: Run the failing tests**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test panel_layout`
Expected: FAIL — `layout::timeline_area` missing and `lane_rect`/`rack_row_rect`/`lanes_rect` geometry does not satisfy the new assertions.

- [ ] **Step 3: Implement `layout::timeline_area` and wire the Song draw**

In `layout.rs` add:

```rust
/// The song face's area: the knob, step and performance bands at the panel inset, ending six design px above the action row.
pub fn timeline_area(l: &PanelLayout) -> Rect {
    Rect::from_min_max(
        l.knobs.area.min,
        Pos2::new(l.knobs.area.right(), drum_boxes(l).bottom()),
    )
}
```

In `ui/mod.rs` change the timeline branch (`if state.timeline`) to call `timeline::draw(ui, state, shared, layout::timeline_area(&l), s, p);` (keep `draw_bar_strip` on `layout::roll_area(&l)`).

- [ ] **Step 4: Implement the timeline geometry and clearer track/rack/band drawing**

In `timeline.rs`:
- `BAND_H = 32.0`, add `RACK_H = 26.0`.
- `timeline_area` delegates to `layout::timeline_area`.
- `band_rect` uses `BAND_H`; `rack_row_rect` is `RACK_H` tall directly above `band_rect`; `lanes_rect` ends at `rack_row_rect(...).top()`.
- `lane_rect(area, s, index)` returns `lanes.height() / MAX_DEVICES` slot `index` (top aligned, clip height to `lanes.bottom()`).
- `bar_rect` and `clip_rect` use `lanes_rect` (which now excludes the rack lane). In `draw`, vertical bar grid lines end at `lanes.bottom()`; lane rects come from `lane_rect(area, s, lane_index)`; clip blocks still clamp vertically to `lane_box.top() + 3*s .. lane_box.bottom() - 3*s`.
- Cap arm-key height in `lane_note_cell` / `lane_auto_cell` to `((lane.height() - 6.0 * s).min(28.0 * s)).max(1.0)` while keeping their horizontal positions.
- Draw a 1 design-px vertical divider at `run_left(area, s)` from `ruler_rect(...).bottom()` to `rack_row_rect(...).bottom()` so the header column reads as a column.
- Keep the existing `RACK` label and `AUTO` key on `rack_row_rect`; clicking the rack row still selects `selected_rack = true`.
- The clip/selection band keeps the readout and seven keys; `band_key` already derives key height from `band_rect`, so the 32 px band gives taller keys automatically.

- [ ] **Step 5: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test panel_layout --test record_live --test bar_edit_live`
Expected: PASS.
Then run `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; fix any test that assumed the old 26 px band or 22 px rack overlay.

- [ ] **Step 6: Update the plan Progress and commit**

Add a Task 1 entry to `## Progress` with the tests/evidence, then:

```bash
git add rust/crates/acid-app/src/ui/layout.rs rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/src/ui/mod.rs rust/crates/acid-app/tests/panel_layout.rs rust/crates/acid-app/tests/timeline_live.rs rust/crates/acid-app/tests/record_live.rs rust/crates/acid-app/tests/bar_edit_live.rs "plans/phase 66/01-the-song-face.md"
git commit -m "feat(ui): expand the song timeline with all eight lanes and a rack lane"
```

---

### Task 2: Inline automation / clip-envelope strip and picker card

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Test: `rust/crates/acid-app/tests/automation_live.rs`
- Test: `rust/crates/acid-app/tests/clip_automation_live.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/record_live.rs`
- Test: `rust/crates/acid-app/tests/bar_edit_live.rs`

**Interfaces:**
- Consumes: Task 1's `lanes_rect`, `rack_row_rect`, `band_rect`, `lane_rect`.
- Produces:
  - `AUTO_PANEL_H = 88.0` design px.
  - `timeline::tracks_rect(area: Rect, s: f32, auto_open: bool) -> Rect`: `lanes_rect` when `false`; `lanes_rect` with its bottom `AUTO_PANEL_H * s` removed when `true`.
  - `timeline::lane_rect(area: Rect, s: f32, index: usize, auto_open: bool) -> Rect`: slot `index` of `MAX_DEVICES` in `tracks_rect`.
  - `timeline::auto_panel_rect(area, s) -> Rect`: bottom `AUTO_PANEL_H` of `lanes_rect`, full inner width.
  - `timeline::auto_list_rect(area, s) -> Rect`: left `min(220*s, panel.width() * 0.4)` of the panel, full panel height.
  - `timeline::auto_lane_row_rect(area, s, index) -> Rect`: top = `list.top() + (24.0 + index as f32 * 20.0) * s`, height `18.0 * s` clipped to list bottom, left/right = list inset `4*s`.
  - `timeline::auto_lane_on_cell` width `30*s`, height `row.height() - 4*s`; `auto_lane_delete_cell` at `row.left() + 34*s`, width `20*s`, same height.
  - `timeline::auto_strip_rect(area, s) -> Rect`: `list.right() + 4*s, panel.top() + 26*s` to `panel.right() - 4*s, panel.bottom() - 4*s`.
  - `timeline::auto_curve_cell` / `auto_delete_point_cell` unchanged formulas relative to `auto_panel_rect`.
  - `timeline::auto_picker_key(area: Rect, s: f32, index: usize, total: usize) -> Rect`: keys inside a card centred in `lanes_rect`, 5 columns, key height `18*s`, gap `4*s`, padding `6*s`, header `26*s`, card width `lanes_rect.width() - 12*s`; card height `(26 + 6 + rows*18 + (rows-1)*4 + 6) * s` clipped to `lanes_rect.height()` where `rows = total.div_ceil(5).max(1)`. Key `(col, row)` = `col = index % 5`, `row = index / 5`; key left = `card.left() + 6*s + col as f32 * (key_w + 4*s)`, key top = `card.top() + (26 + 6)*s + row as f32 * (18 + 4)*s`, key width = `(card.width() - 12*s - 4*s * 4) / 5`.

- [ ] **Step 1: Write the failing tests**

In `tests/automation_live.rs` update `automation_geometry_and_header_keys` and add:

```rust
#[test]
fn automation_strip_keeps_the_eight_tracks_and_rack_lane_visible() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid).expect("room for eight");
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }));
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    for number in 1..=8 {
        assert!(texts.contains(&format!("ACID {number}")), "track {number} missing: {texts}");
    }
    let a = area();
    let scale = s();
    let tracks = timeline::tracks_rect(a, scale, true);
    let panel_rect = timeline::auto_panel_rect(a, scale);
    assert!(tracks.bottom() <= panel_rect.top() + 0.01);
    assert!(panel_rect.bottom() <= timeline::rack_row_rect(a, scale).top() + 0.01);
    for slot in 0..8 {
        let lane = timeline::lane_rect(a, scale, slot, true);
        assert!(tracks.contains_rect(lane), "lane {slot} outside tracks");
        assert!(lane.height() > 20.0 * scale, "lane {slot} too short");
    }
    let eighth = timeline::lane_rect(a, scale, 7, true);
    let pos = Pos2::new(
        timeline::run_left(a, scale) + timeline::bar_width(scale) * 0.5,
        eighth.center().y,
    );
    click_in(&ctx, screen(), &mut panel, &shared, pos, Modifiers::default());
    assert_eq!(panel.timeline_view.selected_device, Some(8));
}

#[test]
fn the_lane_list_windows_to_the_selected_lane() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    for knob in [
        acid_app::knobs::Knob::Cutoff,
        acid_app::knobs::Knob::Resonance,
        acid_app::knobs::Knob::EnvMod,
        acid_app::knobs::Knob::Decay,
        acid_app::knobs::Knob::Accent,
    ] {
        arrangement
            .track_mut_or_insert(1)
            .automation
            .push(AutomationLane::new(AutomationTarget::Knob {
                device: 1,
                knob,
            }));
    }
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_rack = false;
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_lane = 4;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("ACID 1 ACCENT"), "{texts}");
    assert!(!texts.contains("ACID 1 CUT OFF"), "{texts}");
    let a = area();
    let scale = s();
    let list = timeline::auto_list_rect(a, scale);
    let rows: Vec<Rect> = (0..3)
        .map(|index| timeline::auto_lane_row_rect(a, scale, index))
        .collect();
    for (index, row) in rows.iter().enumerate() {
        assert!(list.contains_rect(*row), "row {index} escapes the list");
        for other in &rows[index + 1..] {
            assert!(!row.intersects(*other), "rows overlap");
        }
    }
}
```

In `tests/automation_live.rs` geometry test, add at each scale `0.65/1.0/1.6`:

```rust
let a = timeline::timeline_area(&layout::layout(Rect::from_min_size(Pos2::ZERO, vec2(980.0 * scale, 670.0 * scale))));
let panel = timeline::auto_panel_rect(a, scale);
let list = timeline::auto_list_rect(a, scale);
let strip = timeline::auto_strip_rect(a, scale);
assert!(panel.contains_rect(list));
assert!(panel.contains_rect(strip));
assert!(panel.bottom() <= timeline::rack_row_rect(a, scale).top() + 0.01);
let row = timeline::auto_lane_row_rect(a, scale, 0);
assert!(list.contains_rect(row));
assert!(row.contains_rect(timeline::auto_lane_on_cell(a, scale, 0)));
assert!(row.contains_rect(timeline::auto_lane_delete_cell(a, scale, 0)));
let total = AutomationTarget::catalogue(Some(1)).len();
let keys: Vec<Rect> = (0..total)
    .map(|i| timeline::auto_picker_key(a, scale, i, total))
    .collect();
for (i, key) in keys.iter().enumerate() {
    assert!(a.contains_rect(*key), "picker key {i} escapes at {scale}x");
    assert!(key.width() > 0.0 && key.height() > 0.0);
    for other in &keys[i + 1..] {
        assert!(!key.intersects(*other), "picker keys overlap at {scale}x");
    }
}
```

In `tests/clip_automation_live.rs` update `envelope_geometry_and_tips` to use `timeline::timeline_area(&layout::layout(screen()))` and assert `auto_panel_rect` is above `rack_row_rect` and inside `lanes_rect`. Add:

```rust
#[test]
fn env_view_keeps_tracks_painted_and_does_not_open_without_a_clip() {
    let mut rack = Rack::from_saved(&SavedState::default());
    while rack.devices().len() < 8 {
        rack.add(acid_app::device::DeviceKind::Acid).expect("room for eight");
    }
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement.owned_bar(1, 1, Pattern::empty_in(Grid::Sixteenth));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState {
        timeline: true,
        ..PanelState::default()
    };
    fill(&rack, &mut panel);
    panel.timeline_view.selected_device = Some(1);
    panel.timeline_view.selected_bar = 0;
    panel.timeline_view.selected_placement = Some((1, 0));
    panel.timeline_view.env_view = true;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(texts.contains("CLIP ENVELOPE"), "{texts}");
    for number in 1..=8 {
        assert!(texts.contains(&format!("ACID {number}")), "track {number} missing: {texts}");
    }
    panel.timeline_view.selected_bar = 20;
    fill(&rack, &mut panel);
    let out = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let texts = painted_text(&out).join(" | ");
    assert!(!texts.contains("CLIP ENVELOPE"), "{texts}");
}
```

Update existing `lane_rect` calls in `timeline_live.rs`, `record_live.rs`, `bar_edit_live.rs` to pass the new fourth `false` (or `true` where automation is open).

- [ ] **Step 2: Run the failing tests**

Run: `cd rust && cargo nextest run -p acid-app --test automation_live --test clip_automation_live`
Expected: FAIL — new geometry/assertions and `tracks_rect`/4-arg `lane_rect` are not implemented.

- [ ] **Step 3: Implement the inline strip geometry and picker card**

In `timeline.rs`:
- Add `AUTO_PANEL_H = 88.0`.
- Add `tracks_rect`, change `lane_rect` to take `auto_open` and divide `tracks_rect`.
- Replace `auto_panel_rect` body with the bottom `AUTO_PANEL_H * s` of `lanes_rect`; update `auto_list_rect`, `auto_lane_row_rect`, `auto_lane_on_cell`, `auto_lane_delete_cell`, `auto_strip_rect` to the values above.
- Add private `picker_card_rect(area, s, total)` and rewrite `auto_picker_key` to lay keys out inside it (5 columns, 18 px keys, 4 px gap, 6 px pad, 26 px header).
- Add private `auto_visible_rows(area, s) -> usize` = `(((auto_panel_rect(area, s).height() - 24.0 * s) / (20.0 * s)).floor() as usize).max(1)`.

- [ ] **Step 4: Wire drawing to the inline strip without hiding the track list**

In `timeline.rs` `draw`:
- Add private `fn auto_editor_open(state: &PanelState, arrangement: &Arrangement) -> bool`:
  - `env_view`: selected device (or first lane's device) is `Some(d)` and `arrangement.clip_ref_at(d, view.selected_bar).is_some()`.
  - otherwise: owner is `None` when `selected_rack`, else `selected_device` or first lane device; lanes are owner's track automation or rack automation; open when `view.picker_open || !lanes.is_empty()`.
- Compute `let auto_open = auto_editor_open(state, &arrangement);` early and use `tracks_rect(area, s, auto_open)` for `lane_rect`, grid-line bottom and clip `visible_rect` intersection. Keep `lanes_rect` for the lane-area background fill and `auto_panel_rect` placement.
- Keep the automation draw block's requests and semantics identical; change only its placement/painting (no longer covers lanes) and window the lane list to `visible_rows`:
  - automation: `let rows = auto_visible_rows(area, s); let lane_start = selected_lane_idx.saturating_sub(rows - 1); ... .skip(lane_start).take(rows)`
  - clip envelope: same window using `env_start = selected_lane.saturating_sub(rows - 1)`.
- Keep picker drawing after lanes/clips (as today), using the card geometry; ensure its fill is opaque (`p.panel`) and bordered (`p.led_accent`).
- Ensure painting order leaves the eight track labels/arms painted before the strip/card, and the rack lane drawn with its `AUTO` key as in Task 1.

- [ ] **Step 5: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test automation_live --test clip_automation_live --test timeline_live --test record_live --test bar_edit_live`
Expected: PASS.
Then run `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.

- [ ] **Step 6: Update the plan Progress and commit**

Add a Task 2 entry to `## Progress` with evidence, then:

```bash
git add rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/tests/automation_live.rs rust/crates/acid-app/tests/clip_automation_live.rs rust/crates/acid-app/tests/timeline_live.rs rust/crates/acid-app/tests/record_live.rs rust/crates/acid-app/tests/bar_edit_live.rs "plans/phase 66/01-the-song-face.md"
git commit -m "feat(ui): keep the track lanes visible while editing automation"
```

---

### Task 3: Guide prose and pins

**Files:**
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Modify: `docs/guide/check.sh`

**Interfaces:**
- Consumes: Task 1–2 behaviour and geometry.
- Produces: guide page 30 describing the expanded Song face, fixed eight lanes, the `RACK` lane, the inline automation/clip-envelope strip and picker card; `check.sh` pins for the new claims.

- [ ] **Step 1: Update the guide page**

In `docs/guide/src/30-song-and-timeline.md`, update the opening/intro layout description to say:
- the face fills the middle of the panel: bar ruler over one lane per device, always **all eight lane slots** at a **fixed height**, so the eighth track is never covered;
- the **`RACK` row is its own lane** beneath the device lanes, with its `AUTO` arm;
- the clip selection band (readout + `UNDO`, `SPLIT`, `DUP`, `MAKE UNIQUE`, `CAPTURE`, `PLACE`, `DELETE`) is taller;
- automation and clip envelopes open in a strip under the lanes — they **never hide the track list** — and the `LANE` / `ENV` picker is a **picker card** over the lanes (dismissed by choosing a target or closing).

Update the `## Automation` and `## Clip envelopes` sections' description of `LANE`/`ENV` opening panels/lanes so they describe the strip and card while keeping all existing pinned words (`RACK`, `LANE`, `ENV`, `CLIP ENVELOPE`, `HOLD`, `LINEAR`, `SMOOTH`, etc.).

- [ ] **Step 2: Add the guide pins**

In `docs/guide/check.sh`'s Song fact list (around line 261-270) add these exact pinned strings:

```bash
'all eight lane slots' 'fixed height' '`RACK` row is its own lane' 'never hide the track list' 'picker card' \
```

Do not remove existing pins or add a screenshot/`img/README.md` row.

- [ ] **Step 3: Run the guide check and gates**

Run: `./docs/guide/check.sh`
Expected: PASS (book builds, pages/images/links resolve, all pinned facts present).
Run from `rust`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 4: Update the plan Progress and commit**

Add a Task 3 entry to `## Progress` with evidence, then:

```bash
git add docs/guide/src/30-song-and-timeline.md docs/guide/check.sh "plans/phase 66/01-the-song-face.md"
git commit -m "docs: guide for the song face layout and inline automation"
```

---

## Non-goals

- No arrangement model, clip data, undo, save-format, `SAVE_VERSION`, MIDI template or learn-target change.
- No new controls, fonts/glyphs, vertical track scrolling, per-track resizing, clip-launcher/scene view or screenshots.
- No change to the roll face or the bar-editor strip (`roll_area` unchanged).

## Progress

- [x] Design approved by the player ("Yep" to the inline-lane layout and keeping the linear timeline); design doc
  [`docs/superpowers/specs/2026-12-29-song-view-layout-design.md`](../../docs/superpowers/specs/2026-12-29-song-view-layout-design.md)
  committed on branch `phase-66-song-view` (`d45fe65`).
- [x] Task 1 — expanded Song face, eight fixed lanes, rack lane and clearer band. Implemented `layout::timeline_area`
  `(16,151)..(964,611)` design and wired the Song draw to it; `BAND_H = 32`, `RACK_H = 26`, rack row as its own lane above
  the band, fixed eight `MAX_DEVICES` slots in `lane_rect(area, s, index)`, arm keys capped at `min(lane-6,28)*s`, and
  the header divider line. Evidence: `panel_layout::timeline_area_covers_the_knob_step_and_performance_bands` and
  `timeline_live::eight_devices_paint_and_select_their_eight_lanes` added; updated geometry plus all `lane_rect` callers in
  `timeline_live.rs`, `record_live.rs`, `bar_edit_live.rs`. Gates: `cargo nextest run --workspace` (3154 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Ruling (supervisor): the plan's
  test assertions `!lanes.intersects(rack)` / `!rack.intersects(band)` / `!eighth.intersects(rack)` conflict with the
  contiguous design rows because egui `Rect::intersects` counts touching edges; kept the exact design geometry and changed
  those to non-overlap-by-height checks (`intersect(...).height() <= 0.01`) beside the `<= top + 0.01` checks. No Task 2/3
  work done.
- [x] Task 2 — inline automation/clip-envelope strip and picker card. Implemented `AUTO_PANEL_H = 88`,
  `tracks_rect(area, s, auto_open)`, four-arg `lane_rect(area, s, index, auto_open)`, the inline
  `auto_panel_rect`/`auto_list_rect`/`auto_lane_row_rect`/`auto_lane_on_cell`/`auto_lane_delete_cell`/`auto_strip_rect`
  geometry (rows at 24 px + 20 px steps, 18 px tall; strip `list.right+4` x `panel.top+26` to `panel.right-4` x
  `panel.bottom-4`), private `picker_card_rect` centred in `lanes_rect` (5 columns, 18 px keys, 4 px gap, 6 px pad,
  26 px header; `auto_picker_key` lays keys inside it), and private `auto_visible_rows` (3 rows at design scale).
  `draw` computes `auto_editor_open` early; lanes, grid lines and clip hit/paint rects use `tracks_rect` while the
  lane-area background and strip keep `lanes_rect`; both lane lists window to `auto_visible_rows` following the
  selected lane; both pickers draw their opaque `p.panel`/`p.led_accent` card over the lanes. Evidence: new
  `automation_live::{automation_strip_keeps_the_eight_tracks_and_rack_lane_visible,
  the_lane_list_windows_to_the_selected_lane}` and
  `clip_automation_live::env_view_keeps_tracks_painted_and_does_not_open_without_a_clip`; updated geometry tests
  (`automation_geometry_and_header_keys` and `envelope_geometry_and_tips` now lay out the design timeline area at
  0.65/1.0/1.6 and check the strip/card geometry; 37-target picker keys all inside the timeline area and
  non-overlapping) and 4-arg `lane_rect` callers in `timeline_live.rs`, `record_live.rs`, `bar_edit_live.rs`.
  Gates: targeted 42 tests passed, `cargo nextest run --workspace` (3157 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Ruling: the plan named only
  the automation picker card, but the `ENV` picker uses the same `auto_picker_key`; it draws the same opaque
  card over the lanes so its keys are not painted over bare lanes. (The original claim that its `CLIP ENVELOPE`
  title stayed on the strip panel was wrong — the card covered that title; see the branch review fixes below,
  which paint the existing `CLIP ENVELOPE` title in the card header and skip the strip panel while the picker
  is up.) No Task 3 work done.
- [x] Task 3 — guide prose and pins. Updated `docs/guide/src/30-song-and-timeline.md`: the intro now describes the face
  filling the middle of the panel, always all eight lane slots at a fixed height, the `RACK` row as its own lane with
  its `AUTO` arm, the taller clip selection band, the inline automation/clip-envelope strip that never hides the track
  list and the picker card over the lanes; the `## Automation` and `## Clip envelopes` sections describe the strip and
  card (including the lane-list window and the no-clip case) while keeping every existing pinned word. Added the five
  new pins to the Song fact list in `docs/guide/check.sh` (`all eight lane slots`, `fixed height`, `` `RACK` row is
  its own lane ``, `never hide the track list`, `picker card`); no pins removed, no screenshot or `img/README.md`
  change. Verified against `rust/crates/acid-app/src/ui/timeline.rs`. Evidence: `./docs/guide/check.sh` -> `guide: ok`;
  `cargo nextest run --workspace` (3157 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green. No Rust code changed; Task 3 complete.

## Branch review fixes

Branch review (`phase 66`, `3c7cb080..259b4cdb`) found no Critical issues, two Important (I-1, I-2) and eight
Minor (M-1..M-8); all applied in `fix(ui): keep lanes fixed under the picker and title the clip-envelope card`.

- **I-1 — the `LANE` picker shrank the eight lanes.** `auto_editor_open` no longer ORs `view.picker_open`
  into the open condition; lanes are full height exactly when no strip is drawn. (The first-round fix left
  the automation branch returning `!empty` and the env branch returning `has_clip`, which still shortened
  the lanes under either picker when its strip would have been drawn; corrected in the second review round
  below.) Ruling: the lanes are fixed-height, `picker_card_rect` is centred in `lanes_rect` and needs no
  shortened lane region, and the spec and guide both promise eight fixed slots. Tests:
  `automation_live::lane_picker_does_not_shrink_the_eight_lanes` (no automation),
  `automation_live::lane_picker_with_automation_keeps_the_lanes_full_height` (automation present), and
  `clip_automation_live::env_picker_card_paints_the_clip_envelope_title` (env picker on a clip bar).
- **I-2 — the `ENV` picker card was untitled and covered the strip's `CLIP ENVELOPE` title.** The env picker
  branch now paints the existing `{prefix} CLIP ENVELOPE` title in the card header and skips the strip panel
  while the picker is open, mirroring the automation card; the Task 2 ruling above is corrected. No new face
  word or glyph. Test: `clip_automation_live::env_picker_card_paints_the_clip_envelope_title`.
- **M-1 — duplicated geometry constants.** Added module consts `PICKER_COLS`, `PICKER_HEADER_H`,
  `PICKER_KEY_H`, `PICKER_GAP`, `PICKER_PAD`, `AUTO_LIST_HEAD_H`, `AUTO_ROW_STRIDE`; `picker_card_rect`,
  `auto_picker_key`, `auto_lane_row_rect` and `auto_visible_rows` all consume them.
- **M-2 — guide put the record controls in the clip selection band.** `30-song-and-timeline.md` now lists
  `CLIP`, `SONG`, the `OVERDUB`/`REPLACE` mode key and `UNDO REC` in the header-row sentence; all pins kept.
- **M-3 — guide named no dismissal control.** Reworded to "dismissed by choosing a target, or by pressing
  `LANE` again"; tests assert choosing a target clears `picker_open` / `env_picker_open`
  (`automation_live::snap_mode_rack_auto_picker_and_point_editing_work_through_the_face`,
  `clip_automation_live::env_view_edits_linked_and_owned_envelopes_with_undo`).
- **M-4 — test details.** `automation_live::the_lane_list_windows_to_the_selected_lane` derives the
  visible-row count and clicks a windowed row asserting `selected_lane` changes; added
  `clip_automation_live::the_clip_envelope_list_windows_to_the_selected_lane` for the clip-envelope list.
- **M-5 — full-height lanes on a no-clip bar.** `clip_automation_live::env_view_keeps_tracks_painted_and_
  does_not_open_without_a_clip` covers the no-clip bar; its first-round height assertions were tautological
  and were replaced with rendered-frame observations in the second review round below.
- **M-6 — fewer than eight devices.** Added `timeline_live::fewer_than_eight_devices_show_only_their_lanes_
  and_ignore_other_slots` (two devices: no `ACID 3` text, clicking slot 5 leaves `selected_device` unchanged).
- **M-7 — stale 34-target figure.** Corrected to 37 targets in the spec and this plan (Review Focus and
  Progress).
- **M-8 — timeline picker not in `a_card_is_up`.** Pre-existing, report-only; added a wishlist entry in
  `plans/future/wishlist.md`.

Gates after fixes: `cargo nextest run --workspace` (3161 passed, 1 skipped), `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green.

## Second review fixes

Scoped re-review of `27388a65` found two P1s (P1-1, P1-2) and two P2s (P2-1, P2-2); all applied in
`fix(ui): keep lanes full height under either picker card`.

- **P1-1 — the lanes still shrank under either picker when its strip would have been drawn.**
  `auto_editor_open` now requires the matching picker closed: env branch
  `!view.env_picker_open && clip_ref_at(device, selected_bar).is_some()`, automation branch
  `!view.picker_open && !empty`. Ruling: this supersedes the first-round I-1 wording, which only removed the
  `picker_open` OR; the strip is suppressed while the card is up (both the `LANE` and `ENV` picker branches
  paint the card in place of the strip), so lanes are now full height exactly when no strip is drawn —
  including the `LANE` picker on a track with automation present and the `ENV` picker open on a clip bar.
  Cost if wrong: none identified; the card is still centred in `lanes_rect` and the extra lane height is
  exposed only when no strip exists.
- **P1-2 — the I-1/M-5 height assertions were tautological.** Rewrote them to observe the rendered frame:
  `painted_text_rects` asserts the `ACID 8` lane label sits at the full-height slot centre, and a click at
  `lane_rect(a, s, 7, false).center()` with eight devices asserts `selected_device == Some(8)`. Covered:
  `LANE` picker with automation present
  (`automation_live::lane_picker_with_automation_keeps_the_lanes_full_height`), `LANE` picker with no
  automation (`automation_live::lane_picker_does_not_shrink_the_eight_lanes`), `ENV` view no-clip
  (`clip_automation_live::env_view_keeps_tracks_painted_and_does_not_open_without_a_clip`), and `ENV`
  picker on a clip bar (`clip_automation_live::env_picker_card_paints_the_clip_envelope_title`). Pre-fix
  check: the two picker-on-strip cases failed on `27388a65` (`ACID 8` label at y 444.2 vs full-height
  526.8; 10 passed, 2 failed), then passed 12/12 with the fix.
- **P2-1 — restated geometry constants in tests.** `auto_visible_rows` is now `pub`, called by
  `automation_live::the_lane_list_windows_to_the_selected_lane` and
  `clip_automation_live::the_clip_envelope_list_windows_to_the_selected_lane`; the duplicated 24/20
  visible-row formula and the literal `20.0 * scale` lane threshold are gone (the strip test derives slot
  height from `MAX_DEVICES`).
- **P2-2 — strip title could paint under the env picker card.**
  `clip_automation_live::env_picker_card_paints_the_clip_envelope_title` now asserts exactly one
  `CLIP ENVELOPE` occurrence.

Gates after second-round fixes: `cargo nextest run --workspace` (3162 passed, 1 skipped), `cargo clippy
--workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all
green.
