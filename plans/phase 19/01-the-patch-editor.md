# The patch editor — a pencil on your patches, a zone editor inside, and a map that can be overridden

A patch of the player's is a folder with a document and samples. Phase 16 gave it zones derived from roots; phase 18 gave a
zone a movable region and loop behind a `TRIM` row. This phase makes the patch itself editable from one card: its name, its
zone list, each zone's root/level/range and its trim. The auto map stays the default and is still derived from roots; each
boundary between neighbouring zones can be overridden without ever leaving a gap or an overlap.

## The player's call

Settled in the conversation that produced this (2026-12-14):

- **A pencil on each patch you own, not a `TRIM` row.** The patch card is for picking or starting a patch; editing belongs to
  the patch row it edits. Clicking the pencil opens the edit card for that patch (and makes it the playing patch so you hear
  what you edit). Clicking the row still picks the patch.
- **The full zone editor, with the auto map kept as the default.** Root, level and key range per zone, plus the trim already
  built. Key ranges are a **boundary override on the auto map**, not free-form ranges: the map remains a gapless partition of
  the keyboard, and `AUTO` returns a split to the geometric midpoint.
- **Rename is in the edit card.** A patch of yours can be renamed; the folder moves with it, a taken name lands beside with the
  app's usual `(2)` suffix, and devices that named it follow.

## What is here today, and why it cannot do this

| Piece | Today | The shape it has to become |
|---|---|---|
| The patch card | rows: your patches, `NEW PATCH FROM A SAMPLE`, `ADD A ZONE`, `TRIM`, factory sixteen; `DELETE`/`CLOSE` foot | your patches (each with a pencil), `NEW PATCH FROM A SAMPLE`, factory sixteen, `CLOSE`; no `TRIM`/`ADD A ZONE`/`DELETE` rows |
| The patch of a row | a name only; choosing it resolves `patch.json` through `main` | a pencil opens the edit card on that patch, selecting it first so audition and edits land on the same machine |
| A zone's fields | `source`, `root_hz`, `level`, `region`; `key_low`/`key_high` are derived at compile by `lay_out` from the roots | optional `key_high` split override in the document; `lay_out` stays the auto map and the override moves one boundary |
| The trim card | a separate card opened by the `TRIM` row for the current zone only | the lower half of the edit card for the selected zone; zone selection writes `SharedState::zone` |
| The patch name | folder name + document `name`, set at import, never changed | editable in the edit card; folder and document move together, devices pointing at the old name follow |
| Adding/removing a zone | `ADD A ZONE` on the patch card; no remove | both inside the edit card; removing the last zone leaves a silent patch with the add door still there |

## Goals

- **One edit card per patch of the player's**, opened by a pencil on that patch's row, with rename, zone list, per-zone
  root/level/range and the trim on the selected zone.
- **The auto map remains the default.** With no overrides, every range is exactly `lay_out(roots)` as today; one function
  decides ranges from roots + overrides, so the document, the loader, the editor and the keyboard cannot disagree.
- **A boundary override is still a partition.** Every zone has at least one key; no key is in two zones or in none; `AUTO`
  restores the geometric split; an override is clamped if it would squeeze a neighbour out of the keyboard.
- **Rename keeps one answer to a patch name.** The folder and document agree after a rename, factory names are refused, a
  collision lands at a free `(2)` name, and every device whose `want_patch` or playing patch named the old name follows.
- **One commit per gesture.** A trim drag commits on release; a key or stepper commits on the press; a rename commits on
  Enter/blur; one `Request`, one document write, one `Arc` swap. Zone selection is a `SharedState::zone` write, not a document
  write.
- **Nothing that already ships moves.** Factory patches, the 303, drums, mixer, `SAVE_VERSION` 22, the session file shape and
  the audio path are untouched; a patch with no `key_high` compiles as it did in phase 18.
- **The book has the journey**: the pencil, `EDIT`, `RENAME`, `AUTO`, the zone editor and the boundary override; plus a new
  picture of the edit card and the retaken patch card.

## Non-goals

- **No factory patch editing and no `SAVE AS MY PATCH`.** A factory row has no pencil; copying one remains later work.
- **No free-form key ranges.** No gaps, no overlaps and no explicit low/high fields that can disagree with their neighbours;
  the map is a partition and an override moves one boundary.
- **No reordering zones or reordering samples.** The zone list stays document order and `ZONE` knob order; deletion removes an
  entry, adding appends one.
- **No sample processing, slicing, velocity layers, per-zone sends, shared sample pool or format change.**
- **No rename of the files inside a patch folder** and no rename of a factory name; the WAV names stay as they are.
- **No sample-file deletion when a zone is removed.** `DELETE ZONE` removes the entry from `patch.json`; an unreferenced
  WAV stays in the folder (deleting a shared source could break another zone, and `DELETE PATCH` already removes a whole
  folder). Re-adding the same file later lands beside as `name-2.wav` like any taken file name.
- **No song-file rewrite on rename.** A song file that names the old patch name is the player's document and is not edited by
  a patch rename; the guide says so.
- **No waveform/pencil image or font glyph.** Both are egui shapes from the bundled font's ASCII/ellipsis rule.
- **No picture inside the UI code.** The edit card's wave is the phase-18 drawn wave, moved into the edit card.

## Anti-goals

- **Two answers to "which keys does this zone play".** The auto map, the override and the edge display all come from one range
  calculation; the UI never re-derives a boundary.
- **A second list of zones or controls.** The zone list is `Patch.zones`; the pencil is a per-row affordance, not a second
  `Row` variant that looks like a patch; every new pointer control has one `tips::Control` entry.
- **A rename that leaves the folder and document disagreeing**, or a playing device holding a name whose folder moved.
- **A gap or overlap a player can create by accident.** Editing one edge moves the shared boundary and clamps against the
  neighbouring zone's one-key minimum.
- **A card that writes a file per frame or reads the disk from the face.** Every request goes through `main` and
  `patch_library`; the face paints the compiled `Arc<Patch>`.
- **An allocation or a lock on the audio path.** Compile and range edits happen on the UI thread and publish a new `Arc<Patch>`.

## Constraints

- **`SAVE_VERSION` stays 22.** The session file still carries a patch *name* per device; no new session field. The document
  (`patch.json`, no version number) gains one optional per-zone field: `key_high: Option<u8>` with `#[serde(default,
  skip_serializing_if = "Option::is_none")]`. Absent means the auto map. An override on the highest-root zone is ignored at
  compile (the last zone always ends at 127).
- **One range function.** `lay_out_with_overrides(roots_hz, key_high) -> Vec<(u8, u8)>` owns the geometric midpoints and
  the override clamp; `lay_out(roots)` is its all-`None` case, so every existing map test still describes the auto path.
  Zones are grouped into **pitch slots** by the same distinct-note rule `lay_out` already uses, so a hand-built pair rooted
  on one note keeps sharing one range (`two_zones_on_one_note_share_their_range`) and an override on that slot moves both
  zones together (the first `Some(key_high)` in document order within the group wins; the path function stores it on the
  group's first zone). In order of increasing pitch: first slot low 0; each slot's high is its override if present else the
  auto boundary, clamped to `prev_high + 1 ..= 127 - remaining_slots`; the last slot's high is 127; the next slot's low is
  `high + 1`. A tie group is still one slot, not two partitioned ones.
  scroll window for the zone list, and the 0.65× fit test; `put_cards_away`, `a_card_is_up`, `dispatch::escape` and
  `tests/modal_live.rs` include it, and the trim card as a separate modal disappears.
- **One device, one card.** Clicking the pencil sends `Request::EditPatch(name)`; `main` resolves and adopts the patch and
  only then opens the card on that name, so it never paints a patch the player did not ask for. If the selected device
  stops being a sampler or the published patch name stops matching the open name, the card closes itself. Zone edits
  publish on the selected device only, like phase 18's trim; another sampler playing the same patch catches up on its next
  load. Rename is the exception: it follows every device that named the old name.
- **The face never reads the disk.** `main` holds `persist::patches_dir()` and resolves/edits; `patch_library` owns the path
  functions; `PanelState` holds card selection/preview/handle/rename field and the compiled values come from
  `SharedState::patch()`.
- **Every new path function compiles once and answers the compiled `Arc<Patch>`** like `set_region`; a failure is a notice
  and clears any preview.
- **No `_` arm, no `==` on a catalogue.** `EditKey`/`RangeEdge` (if introduced) are catalogues with `ALL`, derived `index()`
  and full matches; the pencil is drawn with `Shape::line_segment`/`Shape::convex_polygon`, not a glyph.
- **`ZONE` is one selector.** Clicking a zone row or using the edit card's zone navigation writes `SharedState::zone`; the
  knob behind and the edit card read the same atomic, so they cannot name different zones.
- **Tests drive `draw_panel`** through `tests/common/mod.rs`; path functions are tested without a display in
  `tests/patch_library.rs`; the audio path is unchanged and `tests/no_alloc.rs` stays green.
- **The book is part of the round.** Page 26 gains the pencil/edit-card/zone-editor/rename journey, reference gains the
  gestures, `check.sh` pins the new words, `img/README.md` records the retaken patch card and new edit-card picture, and
  `EAR_TESTING.md` gains an ear check for a range override and a renamed patch.

## Approaches

### A. Where editing lives

| | How | What it trades |
|---|---|---|
| **A1** | **Pencil drawn at the right edge of each owned patch row**; row still picks; pencil picks the patch and opens `EDIT <NAME>`; all patch editing moves into that card | One clear home; patch card is picker/new only; requires a hit target beside the row and a new card |
| **A2** | Pencil only on the playing patch's heading or row | Simpler, but editing needs loading the patch first and leaves a door that appears for one patch only |
| **A3** | Keep the patch card and add an edit mode toggle on it | No new card, but picking and editing share one card and one scroll list; crowded at 0.65× |

**A1.** It matches the request ("edit next to patches that can be edited") and removes the flat `TRIM` row.

### B. How a key range keeps the auto map and allows an override

| | How | What it trades |
|---|---|---|
| **B1** | Free per-zone optional `low`/`high`; gaps fall back to `ZONE`, overlaps go to the first zone | Literal low/high editing; breaks the gapless-map premise and lets two facts disagree |
| **B2** | **Auto map from roots + optional `key_high` split override per zone**; editing low or high moves that one boundary, clamped so every zone keeps at least one key; `AUTO` clears the override | Map is always a partition, one calculation owns it; a player cannot make a deliberate gap |
| **B3** | A separate map/curve editor lane for ranges | Most visual, but a second geometry and a big card for a boundary that is one number |

**B2.** It keeps phase 16's derived-map property, has one stored fact per boundary, and maps directly to the zone editor's
`LOW`/`HIGH` readout.

### C. How rename keeps one answer to a patch name

| | How | What it trades |
|---|---|---|
| **C1** | **`patch_library::rename_patch` moves the folder, rewrites `name`, lands on `free_patch_name` on collision, and answers the compiled patch; `main` rewrites every device's `want_patch`/playing patch that named the old name** | Folder and document cannot disagree; a device keeps playing without silence; a saved song naming the old name needs the player to re-pick (documented) |
| **C2** | Change only the document `name`, leave the folder name | No filesystem rename, but `list_patches` (folder names) and the document name diverge immediately |
| **C3** | A rename that refuses a taken name instead of suffixing | More predictable, unlike the app's import and device rename, which suffix `(2)` |

**C1**, matching the app's free-name rule; the notice names the name that actually landed if a suffix was added.

## The face

### The patch card, after

```
PATCH
MY PIANO                    [pencil]
OTHER PATCH                 [pencil]
NEW PATCH FROM A SAMPLE
SAMPLER INIT
ORGAN PAD
...
                       CLOSE
```

- **The pencil** is a small drawn shape at the right edge of a `YOURS` row, with its own hit rect and `EDIT` tip; row click is
  unchanged (pick), pencil click is `CardAnswer::Edit(name)`. A factory row has no pencil. `TRIM`, `ADD A ZONE` and `DELETE`
  leave this card.

### The edit card

```
EDIT  MY PIANO                         RENAME
ZONES                                  (wheel-scroll window)
  ZONE 1  C1-B2   A3 220 Hz  100%      [selected]
  ZONE 2  C3-G7   A4 440 Hz  100%
  + ADD A ZONE            DELETE ZONE
RANGE  low C1 [ - ] [ + ] AUTO    high B2 [ - ] [ + ] AUTO
ROOT   A3 220 Hz   [ - ] [ + ]    LEVEL 100% [ - ] [ + ]
[ the wave, drawn as one filled polyline per design pixel column, four handles ]
start 0.000 s   end 2.140 s   sustain 0.120 - 2.140 s
-  +  SNAP  LOOP  RESET  CLOSE
```

- **Title row**: `EDIT  <fitted name>` and a `RENAME` key. `RENAME` swaps the row for a one-line text field prefilled with
  the current name; Enter (or losing focus) commits `Request::RenamePatch { old, typed }`, Escape cancels the field before it
  closes the card, an invalid/blank/factory name is a notice and leaves the old name. The card title takes the answered name.
- **Zone list**: one row per `Patch.zones` entry in document order, showing index, effective range, root note/Hz and level.
  Clicking a row writes `SharedState::zone` (same atomic as the `ZONE` knob) and selects it for the trim/wave below. The list is
  a fixed-height wheel window; `+ ADD A ZONE` asks for the existing `ADD A ZONE` file door, `DELETE ZONE` asks twice (like
  `DELETE PATCH`) and removes the selected zone's document entry (the WAV stays in the folder); a patch may be left with no
  zones (silent, `+ ADD A ZONE` still there). `DELETE PATCH` stays a two-click key in the card, moving from the patch card.
- **The name typist's rule.** Typed text folds through `patch_library::name_from_stem` (the import's upper-case ASCII
  rule); nothing printable, blank, or a factory name is refused with a notice, a fold equal to the current name is a no-op,
  and a different taken name lands with the usual `(2)` suffix. Case-only changes are therefore no-ops, because patch names
  are upper-case ASCII everywhere.
- **Range row**: `low` and `high` show the effective compiled keys, each with `-`/`+` one-key steppers and its own `AUTO`
  key. `-`/`+` on `high` writes the selected pitch slot's `key_high`; `-`/`+` on `low` writes the previous pitch slot's
  `key_high` so the two zones share one boundary. `AUTO` clears that edge's override (`Option::None`); at the keyboard's
  fixed ends (first slot low 0 / last slot high 127) the steppers and `AUTO` do nothing. Duplicate-root zones share one
  pitch slot, so editing either zone's range moves the slot.
- **Root and level rows**: `ROOT -`/`+` move the selected zone by a semitone (`root_hz * 2^(±1/12)`, preserving the measured
  cents), showing the nearest note name and Hz; `LEVEL -`/`+` step by 5% (0–100%). Each press is one request and one publish.
- **Trim section**: the phase-18 wave, handles, readout and `-`/`+`/`SNAP`/`LOOP`/`RESET` keys for the selected zone, then
  `CLOSE`. The wave and key geometry follow phase 18; the card's zone list/range/root/level rows share the wheel and fit at
  0.65× with a long patch name.
- **Tips**: `Control` entries for the pencil, `RENAME`, `ADD ZONE`, `DELETE ZONE`, `DELETE PATCH`, `RANGE LOW/HIGH`, each
  range/root/level stepper and `AUTO`; the trim keys keep their entries. Every title distinct, ASCII; `CLOSE` shares
  `CardClose`.

## The document and the map

```json
{
  "source": "guide.wav",
  "root_hz": 220.0,
  "level": 1.0,
  "looped": true,
  "region": { "start": 0.0, "end": 2.0, "sustain": { "start": 0.0, "end": 2.0 } },
  "key_high": 60
}
```

`key_high` is optional per zone and omitted from JSON unless overridden. A zone with no `key_high` takes its auto boundary;
a document with no `key_high` anywhere compiles exactly as phase 18's did. `lay_out_with_overrides` groups zones into pitch
slots by the same distinct-note rule `lay_out` uses, applies the overrides in root-pitch order and clamps so every slot keeps
at least one key and the map remains `0..=127`; zones sharing a root share one slot and one range, as today. The UI's
`LOW`/`HIGH` readout is read from the compiled zones, never recomputed in the view. Editing a low edge writes the previous
pitch slot's representative zone's `key_high`; editing a high edge writes the selected pitch slot's representative zone's
`key_high` (and clears any other member of a duplicate slot so one slot has one stored override). `AUTO` writes `None` for
that edge only. A hand-edited bad override is clamped the same way and never makes a backwards range.

## The parts that move

- **`acid-core/src/sampler.rs`** gains the one range calculation with overrides (and `lay_out` as its no-override case) plus
  tests for auto parity, a moved boundary, clamping at both ends, ties and one-key minimums.
- **`acid-app/src/patch_library.rs`** gains `SavedPatchZone.key_high`, `build_zones` using the overrides, and path functions:
  `set_zone_range(dir, name, zone, edge: RangeEdge, key: Option<u8>, rate) -> Result<Arc<Patch>, ImportError>`,
  `set_zone_root(dir, name, zone, root_hz, rate) -> Result<Arc<Patch>, ImportError>`,
  `set_zone_level(dir, name, zone, level, rate) -> Result<Arc<Patch>, ImportError>`,
  `remove_zone(dir, name, zone, rate) -> Result<Arc<Patch>, ImportError>`,
  `rename_patch(dir, old, typed, rate) -> Result<RenamedPatch, ImportError>` with
  `RenamedPatch { name: String, patch: Arc<Patch> }` (the actual landed name may carry `(2)`). `RangeEdge { Low, High }` is a
  catalogue with `ALL`, derived `index()` and full matches; `None` is `AUTO` for that edge.
- **`acid-app/src/device.rs` / `main.rs`**: new requests (`EditPatch`, `RenamePatch`, `SetZoneRange`, `SetZoneRoot`,
  `SetZoneLevel`, `RemoveZone`; `AddZoneToPatch` reused), `main`'s arms publish the answered patch, refresh the patch list,
  rewrite matching devices' `want_patch`/playing patch on rename, mark dirty only when the session's names changed, and
  notice the result (`renamed OLD to NEW`, `removed ZONE N`, etc.). `AddZoneToPatch` from the edit card leaves the card up.
- **`acid-app/src/ui/sampler_panel.rs`**: patch card loses `TRIM`/`ADD A ZONE`/delete; pencil affordance on owned rows;
  new `edit_card` (zone list + range/root/level rows + phase-18 wave/keys), one modal, one scrollable card; `ui/mod.rs` state
  replaces `sampler_trim` with `sampler_edit` (open patch name/zone/selected handle/preview/rename field/rate), keeps one-card
  and Escape rules, updates `modal_live.rs` sweep.
- **`ui/tips.rs`**: the new controls above.
- **The book**: page 26's `### Trimming a zone` becomes the patch-editor section (pencil, rename, zone list, root/level/range,
  trim); page 20 reference; a retaken `sampler-card.png` (no `TRIM` row, pencil visible) and a new `sampler-edit.png`; img
  README rows; `check.sh` pins `EDIT`, `RENAME`, `AUTO` and the range sentence; `EAR_TESTING.md` item for a split override and
  a renamed patch.

## The tests that make it safe

- **Auto map unchanged**: `every_existing_map_is_the_no_override_case` — for every root set and factory patch, `lay_out` and
  `lay_out_with_overrides(all None)` answers the same ranges; a v16/phase-18 document with no `key_high` compiles unchanged;
  `two_zones_on_one_note_share_their_range` still holds and a duplicate-root override moves both zones' shared range.
- **Override moves one boundary**: `an_override_moves_the_split_and_its_neighbour` — two zones, key_high 60 moves zone 2's low
  to 61 and leaves zone 1 low 0; the next key goes to zone 2; a third zone follows.
- **No gaps, no overlaps, one-key minimum**: `an_override_is_clamped_to_keep_every_zone_one_key` — setting a boundary past a
  neighbour clamps; first low 0 and last high 127 never move; hand-edited crossing overrides load and play.
- **AUTO round trip**: `auto_restores_the_geometric_split` — setting key_high, reloading, clearing it restores `lay_out`;
  clearing one edge's `AUTO` leaves the other edge's override alone.
- **Path functions write once and answer**: `set_zone_range_writes_the_document_and_answers_the_patch`,
  `set_zone_root_and_level_round_trip_through_the_document`,
  `remove_zone_drops_the_entry_leaves_the_wav_and_compiles_the_rest`.
- **Rename**: `rename_moves_the_folder_and_keeps_the_document_agreeing`,
  `rename_a_taken_name_lands_beside_with_the_suffix`, `rename_refuses_a_factory_or_invalid_name`,
  `renaming_to_the_same_folded_name_is_a_no_op`,
  `rename_updates_every_device_that_named_the_patch` (through the `main` seam helper).
- **Panel journey**: `the_patch_card_offers_a_pencil_on_your_patches_and_not_factory_ones`,
  `clicking_the_pencil_picks_the_patch_and_opens_the_edit_card`,
  `the_edit_card_lists_zones_and_selects_the_shared_zone`,
  `editing_a_key_edge_asks_for_one_boundary_change` (through `draw_panel` counting requests),
  `root_and_level_steppers_ask_for_one_edit_per_press`,
  `renaming_in_the_card_asks_for_the_new_name_once`,
  `deleting_a_zone_takes_two_clicks`, `the_edit_card_fits_the_smallest_window`,
  `the_edit_card_closes_if_the_published_patch_changes`, and the trim tests moved from `sampler_live.rs` to the edit card
  (drag/period/snap/loop/reset/one-request-per-gesture still pass on the new card).
- **The modal sweep** includes the edit card and the old trim card is gone; `tests/no_alloc.rs` stays green; `SAVE_VERSION`
  and `tests/persist.rs` bytes untouched.
- **The book**: `check.sh` pins the new words and `./docs/guide/check.sh` passes; the screenshot rows match their state.

## What is left to the builder

- Exact vertical split of the edit card at 0.65×: how many zone rows fit in the scroll window, the wave's minimum height, and
  whether the card needs a wider `WIDTH` than the patch card; measure with the fit test rather than guess.
- Whether `DELETE PATCH` sits in the edit card foot or behind a small menu; both fit, the cleanest face wins.
- The exact `Request`/`ZoneEdit` grouping (one enum with a `RangeEdge` catalogue or one request each) so long as one gesture
  is one request and `main`'s drain stays exhaustive.
- How the root/level readouts format (nearest note + Hz, percent integer) and whether a root step keeps the measured cents
  (the design says it does).
- Whether the zone list shows the sample file stem (`Patch` does not carry it today; adding it to `Zone` is allowed only if it
  earns its place) or just `ZONE n` with range/root/level.
- Failure ordering in `rename_patch` between writing the document and moving the folder, and whether a partial failure is
  rolled back or reported.
