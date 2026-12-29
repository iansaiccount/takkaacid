# The Song face — all eight lanes, a real rack lane and inline automation — design

## Intent and why

The player opened the Song face with an 8-device rack and found it unusable: not all eight tracks
showed, the `RACK` arm row and the selection/action rows were cramped and unclear, and the automation
and clip-envelope views erased the track list completely. The face also left the whole performance
band (112 design px) blank below itself. The player asked what other DAWs do and said they were
concerned about the linear song timeline.

The answer from the design conversation: keep the **linear arrangement** (Ableton Arrangement / FL
Playlist / Reaper / Logic): a time grid over bars with one lane per track, a fixed track-header column,
and clips as blocks. A clip-launcher grid (Ableton Session) is the other model, and this app already
records a performance pass into the arrangement and plays pattern vs song, so the linear arrangement
is the right one. Keep it; do not replace it with a launcher.

The player approved the **inline-lane** layout: expand the Song face into the unused performance band,
give every track a fixed-height lane so all eight show, make `RACK` its own lane instead of an overlay,
and show automation/clip envelopes as an inline strip under the lanes so the track list stays visible.
The picker becomes a card over the lanes rather than a full-panel replacement. The player said "Yep"
to this direction.

## Goals

- The Song face fills the middle of the panel: from the knob band's top (`151` design y) to the bottom
  of the performance band (`611` design y), the same height the mixer uses, ending 6 design px above
  the action row. The song's `timeline_area` is a real `layout::timeline_area(l)` — `948 × 460` design
  px at `(16,151)..(964,611)`.
- All eight device lanes are always laid out as eight fixed slots: each lane is
  `tracks_rect.height() / MAX_DEVICES` tall, top-aligned in slot order. The 8th track is never covered
  by anything. With `auto_open` off, at design size each lane is ~40.5 px tall.
- `RACK` is its own lane row below the eight device lanes and above the clip/selection band, not an
  overlay on the last lane. It keeps the `AUTO` arm key in the same left header column.
- The clip/selection band grows from 26 to **32 design px** so the readout and its seven keys
  (`UNDO`, `SPLIT`, `DUP`, `MAKE UNIQUE`, `CAPTURE`, `PLACE`, `DELETE`) have room. The header row is
  unchanged in height (46 design px) and the ruler stays 20 design px.
- The track header column is clearer: a vertical divider at `run_left` separates the left
  name/arm column from the time grid; device lanes carry their label and the note/auto arm keys;
  the rack lane carries `RACK` and `AUTO`. Arm keys are capped to a readable height instead of
  stretching across a tall lane.
- Automation, clip envelopes and the target picker no longer hide the track list:
  - The automation / clip-envelope editor opens as an inline strip (`AUTO_PANEL_H = 88` design px)
    at the bottom of the lanes region, directly above the `RACK` lane. The eight track lanes shrink
    to fit above it (`(324 - 88) / 8 = 29.5` design px each) and stay painted and clickable.
  - Inside the strip: the title (`AUTOMATION` or `<track> CLIP ENVELOPE`), the lane list on the
    left (rows of `ON` / `X` / label, 18 px tall, stride 20, the visible window follows the selected
    lane), `DEL PT` and `CURVE` at the top right, and the automation graph strip filling the rest.
    The graph strip is still click/drag edited with the same requests and snap/curve semantics.
  - `LANE` / `ENV` target pickers open as a compact card centred over the lanes (`5` columns,
    `18` design-px rows, header `26` px, `6` px padding, `4` px gap) instead of clearing the panel.
    The tracks remain painted behind the card and return fully when the card closes.
- The linear timeline, clip model, requests, undo, save format, MIDI mappings and audio path are
  untouched.

## Non-goals and anti-goals

- No change to the arrangement model, clip data, undo stacks, save format or `SAVE_VERSION`.
- No new controls, no new learn targets, no MIDI template changes.
- No new fonts or glyphs: everything is existing ASCII text, shapes and bundled font.
- No vertical scrolling of the track list, no per-track resizing, no clip-launcher/scene grid.
- No new screenshot: the guide has no Song-face image today, so no `img/README.md` row changes.
- No change to `roll_area` for the roll faces or the bar-editor strip: the bar editor still opens
  the machine's own editor over `roll_area` with the slim `BAR nn` strip.

## Approaches considered

1. **Inline-lane layout (chosen):** expand into the performance band; fixed eight-slot lanes; rack
   lane below; automation/clip-envelope strip at the bottom of the lanes region; picker as a card.
   Trades ~10 design px of lane height while automation is open for keeping the whole arrangement
   visible. Matches DAW behaviour (Ableton shows automation inside the arrangement; Logic/Cubase use
   a lower detail panel) while fitting the fixed 8-device rack without vertical scrolling.
2. **Bottom detail panel:** keep the arrangement above and give the automation/clip-envelope editor a
   tall fixed panel at the bottom (Logic/Cubase style). Cleaner separation, but it costs a chunk of
   lane height all the time and leaves the eight lanes shorter than the inline strip does.
3. **Minimal enlarge:** only enlarge the existing lanes rect and move the rack row off the last lane.
   Cheapest, but leaves automation/ENV replacing the track list, the picker filling the panel and
   the cramped selection rows, so it does not answer the player's report.

## Design details (design pixels at 1×)

Song face area `(16,151)..(964,611)`, inner padded by `PAD = 6` → `(22,157)..(958,605)`, height 448.

| band | y (design) | height |
| --- | --- | --- |
| header | 157..203 | 46 |
| ruler | 203..223 | 20 |
| lanes (device lanes + inline strip when open) | 223..547 | 324 |
| rack lane | 547..573 | 26 |
| clip/selection band | 573..605 | 32 |

- Device lanes: `lanes_rect` is the whole 223..547 region. `tracks_rect(area, s, auto_open)` is
  `lanes_rect` when closed and `lanes_rect` minus the bottom 88 px when open. `lane_rect(area, s,
  index, auto_open)` returns slot `index` of `MAX_DEVICES` equal slots inside `tracks_rect`, top
  aligned. Height at design: 40.5 closed, 29.5 open.
- `rack_row_rect` is the 26 px row directly above `band_rect`. `rack_auto_cell` stays inside its
  left header column.
- `auto_panel_rect` is the bottom `AUTO_PANEL_H = 88` of `lanes_rect` when open, full inner width.
  `auto_list_rect` is the left `min(220, panel.width * 0.4)`. `auto_lane_row_rect(area, s, index)`
  is `(24 + index * 20)` down from the list top, 18 tall clipped to the list. `auto_strip_rect` is
  `list.right + 4` to `panel.right - 4`, `panel.top + 26` to `panel.bottom - 4`.
- Picker card: `picker_card_rect(area, s, total)` is centred in `lanes_rect`; its height is
  `26 + 6 + rows * 18 + (rows - 1) * 4 + 6` with `rows = total.div_ceil(5)`, clipped to the lanes
  height; width is `lanes_rect.width - 12`. `auto_picker_key` returns the keys inside the card.
- Clip blocks still span `lane_box.top + 3 .. lane_box.bottom - 3`; the bar grid vertical lines end
  at `tracks_rect.bottom`.
- The clip/selection band keeps its readout and seven keys; `band_key` derives its height from the
  32 px band.

## Tests that make it safe

- `layout::timeline_area` is `(16,151)..(964,611)` at design, equals knob top through
  `drum_boxes` bottom, ends 6 design px above the action row, and scales.
- Geometry at 0.65×, 1.0×, 1.6×: header/ruler/lanes/rack/band stack without overlap; rack row is
  between lanes and band; eight `lane_rect` slots are equal, inside `tracks_rect`, and do not
  intersect the rack row; band keys fit the 32 px band.
- An 8-device rack paints all eight device names and the 8th lane is clickable/selects its device.
- With an automation lane open on one device of an 8-device rack, all eight device names stay
  painted, `tracks_rect(auto_open=true)` is above `auto_panel_rect`, rack row stays below the strip,
  and clicking another device's lane still selects it.
- Automation strip geometry: list/strip/row keys inside the panel, rows inside the list, keys inside
  the timeline area; with more lanes than visible rows the selected lane's row is the one shown.
- Clip-envelope view keeps all track lanes painted too; on a bar with no clip the strip does not
  open and the lanes keep full height (no `CLIP ENVELOPE` panel painted).
- Picker card: for the largest target catalogue (37 targets) every key fits inside the timeline
  area and keys do not overlap at 0.65×, 1.0× and 1.6×.

## Constraints

- `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` green; `./docs/guide/check.sh` green after the guide edit.
- Keep panel 980 × 670 design; all measurements scale with the area/band unit as the existing
  geometry does.
- One catalogue per control; no new pub fn without a caller; no `_` arms on catalogue enums.

## What is left to the builder

Names of private helpers (the automation-open predicate, picker card rect, visible row count),
drawing order, and the exact guide prose beyond the pinned facts. The public geometry names above
are the contract the tests use.
