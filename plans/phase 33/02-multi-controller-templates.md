# Multiple controller templates, mapping re-learn and controller setup guide

## What is wrong today

- A rack owns one `PerformanceMap` with one `port_match`. Applying a shipped template replaces the
  whole map, so an APC40 for the mixer/effects and an X-Board25 for the focused machine cannot be
  active at once. The settings card marks only one template `[x]`.
- `RE-LEARN INPUT` on the mapping card removes the row's old binding and appends the new one at the
  end of the flat map. When the map is longer than the visible page the row appears to disappear;
  a conflicting input binding is dropped, and the row no longer sits where the player clicked it.
- The guide's template pages list the target table but do not explain how to make the hardware send
  those messages (for example the X-Board's `Edit` → move knob → CC number → `Enter` sequence and
  `Store`).

## Design

### Several controller layers in one rack

- Keep `PerformanceMap` as one controller layer (`template`, `port_match`, `note_focus`,
  `bindings`). Add `PerformanceSet` with `layers: Vec<Arc<PerformanceMap>>` and make
  `PerformanceState` publish one `ArcSwap<PerformanceSet>`. The MIDI thread scans every layer once,
  allocates nothing and uses a global slot offset (total bindings capped at `MAX_BINDINGS = 256`)
  for pickup/pressed arrays.
- A layer answers only messages matching its own `port_match`; rack/global targets still ignore
  device filters. `NOTE FOCUS` (global) focuses notes only on ports whose matching layer has
  `note_focus` set; template defaults are mixed without overwriting each other.
- Applying a template:
  - when no template layer is active, replaces the custom/default layer (single-template behaviour
    and old tests stay true);
  - when another template layer is active, adds a new layer (or updates the existing layer of the
    same name);
  - clicking an active template in `PERFORMANCE` removes that layer (`Rack::toggle_template`);
  - `CLEAR` removes every layer and leaves one empty custom layer.
- `PerformanceState::map()` remains the single-layer view for callers/tests that only use one
  layer, and returns a flattened snapshot for several layers; new UI/persistence code uses
  `layers()`/`PerformanceSet`.
- Learn capture records the matching layer index in the spare bits of the atomic capture word.
  A learned binding edits that layer; a target already in a layer replaces its input **in place**
  (fixing the row-disappearing bug) and removes any other binding using the same input in that
  layer so the displaced target is unmapped. Re-learn on the mapping card also removes conflicting
  input bindings while keeping the row's position.

### Persistence

- `SAVE_VERSION` 31 → 32. `SavedPerformance` keeps its v31 primary fields for old readers and adds
  `#[serde(default, skip_serializing_if = "Vec::is_empty")] extra_layers: Vec<SavedPerformanceLayer>`.
  A single-layer map serialises byte-for-byte like v31 (except the version number); a multi-layer map
  writes every layer in `extra_layers` and mirrors the first in the legacy fields. v31 files load as
  one layer; v29 migration is unchanged. Sanitise/clamp every layer and apply the 256 total cap.

### Mapping card and guide

- Flatten layers for the mapping browser; header shows all active template names and port matches;
  rows carry their layer for `RE-LEARN INPUT`, `CHANGE TARGET` and `DELETE`. The existing
  scrollbar/blank-face behaviour stays.
- `10-performance-row.md`/`13-settings.md`/`14-midi.md`/`29-performance-templates.md` explain
  selecting multiple templates, active `[x]` toggling and per-port matching.
- `29-performance-templates.md` gains concrete hardware setup steps, especially the E-MU Xboard25
  knob CC procedure (Edit → move knob → data entry/slider → Enter, repeat for CC 21–36, MIDI channel,
  Store patch), plus the other templates' setup/verification notes.

## Tests

- `tests/templates.rs`: applying APC40 + Xboard keeps both layers; APC mixer/effects moves on the
  APC40 port while Xboard moves focused face on the Xboard port; either port cannot drive the other
  layer's inputs; save/load round-trips layers, version 32, v31 loads as one layer; toggling a
  template off removes only its layer; total binding cap.
- `tests/performance.rs` / `tests/performance_live.rs`: per-layer routing, note focus per port,
  cross-layer duplicate target, legacy single-map APIs; mapping card re-learn keeps row position and
  clears a conflicting input's target (marked unmapped in `PERFORMANCE` actions).
- `tests/mapping_card_live.rs`: relearn in place; conflict unmaps other binding; card headers with
  multiple templates.
- Guide `check.sh` pins the new controller setup sentences; full gates.

## Tasks

1. Add `PerformanceSet`/layer plumbing to `PerformanceState` and `Rack` template activation/toggle;
   preserve single-layer APIs.
2. Route every layer by its own port/note focus, capture layer index on learn, and make binding
   edits in-place/conflict-resolving.
3. Persist multiple layers with v32 migration, sanitise all layers and update rack/song round trips.
4. Flatten the mapping card over layers with layer-aware actions; verify re-learn conflict and row
   placement.
5. Expand the guide with controller setup instructions and multi-template instructions; update
   check.sh pins and Progress.
6. Run full gates and record results.

## Non-goals

- No remote/network MIDI, no controller LED feedback, no automatic template detection on port open.
- No manual numeric entry in the mapping card.
- No split of a single template into per-control roles; overlapping template targets are allowed in
  separate layers.

## Progress

- **Tasks 1–2 — layers, routing and in-place learn edits.** Done. `PerformanceState` publishes
  `PerformanceSet`; `apply` scans every layer with its own `port_match` and a global slot offset;
  `NOTE FOCUS` uses `focuses_port`; capture records the matching layer index. `PerformanceMap::bind_capture`
  and `retarget` edit in place and drop a conflicting input binding so the displaced target is
  unmapped. `Rack::apply_template`/`toggle_template`/`clear_performance_map` manage layers.
  Tests: `tests/templates.rs` (two active templates route only their own ports; toggling removes one
  layer and leaves a custom layer; two active templates survive save/load and focus only the keyboard
  port) and `tests/mapping_card_live.rs` (`re_learn_keeps_the_row_in_place_and_unmaps_the_target_using_the_new_input`,
  `the_card_lists_bindings_from_every_active_controller_layer`).
- **Task 3 — persistence.** Done. `SAVE_VERSION` is `32`; `SavedPerformance` adds optional
  `extra_layers` (`SavedPerformanceLayer`), singles serialise like v31 and v31 loads as one layer;
  `saved_performance_from_layers`/`performance_layers_from_saved` and the layered sanitiser enforce
  the 256 total cap. Tests: `tests/persist.rs` version pin and v31 compatibility; `tests/templates.rs`
  round trip; `tests/performance.rs` literals updated with empty `extra_layers`.
- **Task 4 — mapping card.** Done. The card flattens every layer, joins active template names and
  port matches in the header, and carries layer indexes on `RE-LEARN INPUT`/`CHANGE TARGET`/`DELETE`;
  re-learn keeps the row position and unmaps conflicting inputs. Tests in
  `tests/mapping_card_live.rs` listed above.
- **Task 5 — guide and pins.** Done. Updated `13-settings.md`, `14-midi.md`,
  `20-reference.md`, `29-performance-templates.md` (multi-template selection/toggling, per-layer
  port matching, shared-machine `PORTS`/`CH ANY` note, full E-MU Xboard25 CC 21–36 programming
  and Store steps, setup notes for nanoKONTROL2, MPK mini, APC40 Mk1/Mk2, F1 and GENERIC),
  `02-install.md`, `12-songs-and-demos.md`, `18-a-rack-of-devices.md`, `README.md` and
  `docs/guide/check.sh` pins (including a guard against the retired one-active-map claim).
- **Task 6 — gates.** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (all suites green) and `./docs/guide/check.sh` (`guide: ok`) all pass.
- **Branch review (first pass):** fresh subagent reviewed HEAD `775f76e` against both phase-33 plans;
  it had no shell/git access, so it inspected the files rather than the branch diff. It raised 3 P1 and
  8 P2 findings, all acted on:
  - P1 multi-drum kit writes: `PanelState::kit_dirty` is now a `BTreeSet<usize>`, `kit_names` names
    every device's current kit, `kits::edit` copies reserved (including `Init`) and factory kits
    against all rack names, and `write_owed_kits` writes every owed folder; `two_drum_devices_edited_before_a_save_get_distinct_kits_and_both_folders`
    covers both folders and distinct names.
  - P1 multi-layer `RE-LEARN INPUT`: `learn_start_on(Some(layer), target)` records the intended card
    layer, and `apply` rules the arriving port against that layer only; a non-matching port clears
    that layer's `port_match` instead of making a dead binding. Covered by
    `re_learning_a_non_first_layer_from_another_port_clears_that_layers_gate`.
  - P1 stale docs: `20-reference.md` and `README.md` no longer say `ZONE`/`ALGO`/LFO/drum controls
    are mouse-only or untouchable; `check.sh` pins the learnable fact and guards the retired claims.
  - P2 `DeviceKind` comparison replaced with an exhaustive `match`; dead `bind_learned`,
    `PerformanceState::retarget` removed and `PerformanceSet::binding_count` used by the card;
    cross-layer cap now evicts the oldest binding across layers so the newest survives (test
    `the_binding_cap_is_shared_across_layers_and_keeps_the_newest`); packed one-word
    `PatternSlot` requests; `MAX_DEVICES` replaces hard-coded `4`/`3`.
  - P2 test coverage added: v31 load + multi-layer JSON serde round trip, cross-layer duplicate
    target routing, multi-layer `CLEAR`, non-first-layer `RE-LEARN`/`CHANGE TARGET`/`DELETE`;
    mixed `MAP: <template> + CUSTOM` heading documented and pinned; stale drum test comment fixed.
  - Gates re-run after the fixes: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
    `cargo test --workspace` and `./docs/guide/check.sh` (`guide: ok`) all pass.
- **Branch review (second pass):** re-dispatched a fresh reviewer with the branch diff written to
  `.superpowers/review-diff.patch`/`.superpowers/review-multi.patch` because the first had no git
  access. It verified the earlier fixes and found 1 P1 and 6 P2 items, all acted on:
  - P1 overlapping port substrings (`APC40` matched `APC40 mkII`): added
    `best_port_match_len`/`layer_matches_port`, used by routing, learn capture and `focuses_port`;
    the longest specific match wins so one port does not drive two template layers. Test
    `the_longer_port_match_wins_when_mk1_and_mk2_are_both_active` covers the double NOTE FOCUS
    toggle and a Mk1-only pad; guide records the rule and `check.sh` pins it.
  - P2 cross-layer cap evicting a binding added to an empty earlier layer: the eviction loop skips
    the just-added index-0 binding while another layer holds older bindings; test
    `the_cross_layer_cap_keeps_a_new_binding_added_to_an_empty_earlier_layer`.
  - P2 unmatched-port face learn stripping a template layer: multi-layer unmatched learns now use
    an existing untagged custom layer or add one instead of editing the target-owning template;
    test `a_face_learn_from_an_unlisted_port_adds_a_custom_layer_without_touching_templates`.
  - P2 duplicated/shared non-reserved kit names: `kits::edit` copies when the name is reserved or
    another rack machine holds it (with a distinct notice) and `Init` uses `is_reserved` for the
    kit card's read-only state; test `duplicating_an_edited_drum_keeps_two_distinct_kit_folders`.
  - P2 multi-layer sanitising: added `MAX_LAYERS = 16`, truncated in `sanitize_performance` and
    `install_layers_with_note_focus`, and test `sanitize_repairs_and_caps_extra_performance_layers`
    (gone-device drop, per-layer duplicate drop, 256 total cap, layer-list cap).
  - P2 guide/comment truth: `13-settings`/`14-midi` wording (`<match(es)>`, binding removed,
    `FOCUSED` scope, lone custom layer replacement), `SavedPerformanceLayer` doc comment, and the
    new `check.sh` pin.
  - Deliberately untested: the two-notice glue in `main`'s `Request::ApplyTemplate`/
    `Request::ClearPerformance` handler needs a constructed `TakkaApp` (which requires an audio
    device); `Rack::toggle_template`/`clear_performance_map` are tested directly in
    `tests/templates.rs` and the settings card's request emission is tested in the live tests.
    This is deferred for lack of a headless app harness, not forgotten.
  - Gates re-run after the second-pass fixes: `cargo fmt --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and
    `./docs/guide/check.sh` (`guide: ok`) all pass.
