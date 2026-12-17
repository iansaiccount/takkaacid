# Mapping browser sections, controller source column and re-mapped source retention

## What is wrong today

- The `MAPPINGS` card is one flat list of every binding in every active controller layer. With several templates active, a
  player cannot separate device, pattern, mixer and transport mappings, and the list has to be scrolled past unrelated
  rows to reach the ones they are editing.
- A row shows only its input (`CC 23 ANY`) and target (`FOCUSED CUT OFF`). It does not say which controller layer/template
  the CC belongs to, so CC numbers alone do not identify the physical control or the controller they came from.
- Re-mapping a row (`RE-LEARN INPUT` or `CHANGE TARGET`) clears the layer's template name. The controller source disappears
  even though the binding was learned from a known controller, and a non-matching-port learn clears `port_match` without
  recording which controller supplied the new input.

## Design

### Four sections, selected by a dropdown

Add a target category catalogue in `midi/performance.rs` (one exhaustive `section()` on `PerformanceTarget`, no `_` arm):

| Section | Targets |
| --- | --- |
| `DEVICE MAPPINGS` | `Knob`, `DrumDial`, `DrumFilter`, `DrumHit`, `DrumVoice`, `DrumVoiceMute`, `Zone`, `Algo`, `Lfo` |
| `PATTERN MAPPINGS` | `Swing`, `Pattern`, `PatternNext`, `PatternPrev`, `PatternSlot`, `Reverse`, `TransposeUp`, `TransposeDown`, `OctaveUp`, `OctaveDown`, `StepMode` |
| `MIXER MAPPINGS` | `Volume`, `Pan`, `Send`, `GlobalSend`, `SendPre`, `Mute`, `MasterVolume`, `EffectKnob`, `EffectSwitch`, `EffectOn` |
| `TRANSPORT MAPPINGS` | `Tempo`, `TempoDown`, `TempoUp`, `FocusDevice`, `FocusNext`, `FocusPrev`, `FocusEffect`, `EffectNext`, `EffectPrev`, `Play`, `Pause`, `Stop`, `Panic`, `RollFace`, `MixFace`, `NoteFocus` |

The card's title row gets a dropdown selector in the style of the FM patch card's `BANK:` selector: a button showing
`ALL MAPPINGS` or the active section label with a down arrow, opening a raised option menu over the card behind an
outside-click shield. Options are `ALL MAPPINGS`, `DEVICE MAPPINGS`, `PATTERN MAPPINGS`, `MIXER MAPPINGS` and
`TRANSPORT MAPPINGS`. The card opens on `ALL MAPPINGS`; choosing a section filters the rows, resets the scroll to the top,
and updates the list/scrollbar/count to the filtered set. `bindings n / 256` keeps showing the map's total.

Filtering keeps the underlying flattened binding index for `DELETE`, so deleting a row in a section removes the right
binding from the right layer. `RE-LEARN INPUT` keeps the row's target and section. `CHANGE TARGET` may pick a control in
another section: after retargeting, the dropdown follows the moved row to its new section (unless it is on `ALL MAPPINGS`)
and scrolls the filtered list to that row, so it does not appear to vanish.

### Controller source column

Add a `SOURCE` column before `INPUT`, with compact column headings (`SOURCE`, `INPUT`, `TARGET`) above the scrolling band.
Each row shows the binding's controller source, fitted to the column:

- template bindings show the template's controller name (`E-MU Xboard25`, `Akai APC40 Mk1`, …);
- after `RE-LEARN INPUT` or `CHANGE TARGET`, the source controller is retained or updated to the port that supplied the
  new input; a re-learn from a different controller shows that controller's port name;
- saved files with no stored source fall back to the layer's template name, then its port match, then `CUSTOM / ANY`.

`Binding` gains `pub source: Option<String>` (no longer `Copy`; `Clone` with cheap moves in the UI, no allocation on the
MIDI path). Template application initialises each binding with `Some(template.name.to_string())`. The map resolves and
materialises the layer's template source before clearing `template` in bind/retarget/remove, and a new binding learned
through capture uses the captured port name when it comes from a different controller. A direct API bind with no source
leaves `source` as `None`.

The MIDI learn capture needs the arriving port name without allocating on the MIDI path: add a fixed 64-byte atomic port
buffer and a one-winner claim flag to `PerformanceState`, copied byte-by-byte during capture and exposed as
`LearnedInput::source: Option<String>` by the UI-side `heard_capture()`. `learn::bind_capture_on` passes it through to
`PerformanceState::bind_capture_on`.

### Persistence

`SAVE_VERSION` 32 → 33. `SavedBinding` gains
`#[serde(default, skip_serializing_if = "Option::is_none")] pub source: Option<String>`. Old v31/v32 files load with no
stored source and display the layer fallback above; a v33 save round-trips per-binding sources in every layer. Sanitising
trims/normalises empty or overlong sources and keeps the existing per-input/target duplicate rule.

### Guide and screenshot

- `docs/guide/src/14-midi.md`: mapping browser sections, dropdown behaviour, `SOURCE` column and source retention after
  re-mapping, including that a cross-section `CHANGE TARGET` follows the moved row.
- `docs/guide/src/20-reference.md`: the four section labels, `ALL MAPPINGS`, `SOURCE` column / `CUSTOM / ANY`, state
  description.
- `docs/guide/src/13-settings.md`: the `MAPPINGS` card section/dropdown sentence.
- `docs/guide/src/img/README.md`: retake `mapping-card.png` showing the section dropdown and `SOURCE` column; update the
  row's description and capture command.
- `docs/guide/check.sh`: pin the new section/source facts and guard retired wording if any.

## Files and interfaces

- Modify `rust/crates/acid-app/src/midi/performance.rs`
  - `MappingSection::{Device, Pattern, Mixer, Transport}`, `MappingSection::ALL`, `MappingSection::label`,
    `MappingSection::same`; `PerformanceTarget::section(self) -> MappingSection`.
  - `Binding { input, target, source: Option<String> }`, `Binding::source_label(&self, layer: &PerformanceMap) -> String`.
  - `LearnedInput { input, port_matched, layer, source: Option<String> }`.
  - `CAPTURE_PORT_CAP`, `PerformanceState::{learn_claim, capture_port, capture_port_len}`;
    `PerformanceState::bind_capture_on(..., source: Option<&str>)`, `PerformanceMap::bind_capture_with_source`.
  - `best_port_match_len`/`layer_matches_port` unchanged.
- Modify `rust/crates/acid-app/src/device.rs`: `Rack::apply_template` sets each binding's controller source.
- Modify `rust/crates/acid-app/src/midi/route.rs` only if capture signature needs it (it already passes `port: &str`).
- Modify `rust/crates/acid-app/src/ui/learn.rs`: pass captured source through; call `mapping_card::reveal_target` after
  retarget.
- Modify `rust/crates/acid-app/src/ui/mapping_card.rs`: `Card.section: Option<MappingSection>`,
  `Card.section_open: bool`; `Action::SelectSection(Option<MappingSection>)`; `Rects::source`/`section`;
  `section_menu_rect`/`section_option_rect`; filtered entries with original flattened index; source column; column
  headings; menu/shield; `pub fn reveal_target(state: &mut PanelState, layer: Option<usize>, target: PerformanceTarget)`.
- Modify `rust/crates/acid-app/src/ui/mod.rs`: arrival handler uses captured source; layout call unchanged.
- Modify `rust/crates/acid-app/src/persist.rs`: `SAVE_VERSION = 33`, `SavedBinding.source`, saved/live/sanitize changes.
- Modify `README.md` only if it describes the mapping browser row contents.
- Tests: `rust/crates/acid-app/tests/performance.rs`, `tests/templates.rs`, `tests/persist.rs`,
  `tests/mapping_card_live.rs`, `tests/performance_live.rs`, plus any `Binding` literal updates.

## Tests

- **Categories/source unit tests** (`tests/performance.rs`): every category includes the expected representative targets
  (including `Swing`/`PatternSlot`/`StepMode` in Pattern, effects in Mixer, focus/tempo/transport/NoteFocus in Transport);
  a template carries its controller source; learning and retargeting retain/update source; removing a binding preserves
  source on remaining template rows; `heard_capture` records the actual port name for matching and non-matching ports;
  `tests/no_alloc.rs` still passes with byte-copy capture.
- **Persistence** (`tests/persist.rs`): version pin 33; v31/v32 documents without `source` load with `None` and the
  mapping card displays the layer fallback; a v33 round trip preserves template and learned sources; sanitising clamps
  source strings, drops invalid targets/duplicates and caps layers/bindings; update all `Binding`/version literals.
- **Mapping card live tests** (`tests/mapping_card_live.rs`):
  - open card shows the section dropdown on `ALL MAPPINGS`; menu lists the five options; choosing a section filters rows,
    resets scroll, keeps section while the card is open; outside click closes the menu but not the card.
  - section rows show the `SOURCE` column with template name / port name / `CUSTOM / ANY`; the column sits inside its
    layout rect and does not overlap `INPUT`/`TARGET`/actions.
  - re-learn from the same controller keeps/show the controller source; re-learn from a different controller updates the
    row source and still routes; `CHANGE TARGET` keeps source, and a cross-section target change switches to that section
    and leaves the moved row visible.
  - `DELETE` in a filtered section deletes the underlying flattened binding (not the filtered row index); scrollbar and
    wheel work on filtered counts; empty section says `NO BINDINGS`; existing blank-face/scroll tests updated for the new
    header/column layout.
- **Guide gate**: `./docs/guide/check.sh` passes with updated pins and screenshot.

## Tasks

1. Add `MappingSection`/`PerformanceTarget::section`, `Binding.source`, capture port buffer/claim, source propagation in
   `bind_capture_on`/`retarget_on`/`remove_binding` and template apply; update all `Binding` literals and tests.
2. Bump `SAVE_VERSION` to 33, persist/sanitise `SavedBinding.source`, update version pins/migrations and add source
   round-trip/v32 fallback tests.
3. Rebuild the mapping card layout: section dropdown/menu/shield, filtered entries with original indices, `SOURCE`
   column and column headings, `reveal_target` section follow/scroll; update and add live tests.
4. Update guide pages, `img/README.md`, retake `mapping-card.png`, update `check.sh` pins and `## Progress`.
5. Run full gates, dispatch a fresh reviewer subagent on the branch diff, fix findings, re-run gates, commit and push PR
   #54.

## Non-goals

- No per-row physical control captions (`KNOB 3`) after customisation; source is the controller/template/port name.
- No manual numeric entry on the mapping card; no changes to learn target eligibility, routing rules, pickup, or template
  tables.
- No new saved fields beyond the optional per-binding controller source; no change to MIDI note routing or effects.

## Progress

- **Task 1 — sections, source and capture.** Done. `MappingSection::{Device, Pattern, Mixer, Transport}` with
  `PerformanceTarget::section()` exhaustive over all targets; `Binding::source: Option<String>` with
  `source_label` fallback; `PerformanceState` capture records the arriving port name in a fixed 64-byte atomic
  buffer behind a one-winner claim (no MIDI-thread allocation); `bind_capture_on` resolves template name vs
  arriving port source and materialises template sources before clearing the template in bind/retarget/remove;
  `Rack::apply_template` seeds binding sources with the template name. Tests: section grouping, source
  retention/fallback, capture port names, no-allocation suite.
- **Task 2 — persistence v33.** Done. `SAVE_VERSION` is `33`; `SavedBinding` has optional serialised
  `source`; saved/live/sanitise round-trip, trim, bound to 64 chars and duplicate by input+target; v31/v32
  files load with no source and fall back to layer template/port match. Tests: v32 load + v33 round trip +
  sanitise source test; version pins and migration assertions updated.
- **Task 3 — mapping card dropdown, source column and section follow.** Done. `MAPPINGS` title row has the
  FM-style section dropdown (`ALL MAPPINGS` plus the four section labels) with an outside-click shield and
  option menu; rows filter while keeping the original flattened delete index and reset scroll on change;
  `SOURCE`/`INPUT`/`TARGET` headings and source column are drawn; `reveal_target` switches the dropdown to
  the moved row's section after a cross-section `CHANGE TARGET` and scrolls it into view. Tests: dropdown
  menu/filter/outside-click, template and remapped sources, cross-section target follow + source retention,
  filtered delete, empty section, filtered scroll, layout overlap; existing live tests updated.
- **Task 4 — guide, screenshot and pins.** Done. Updated `14-midi.md`, `13-settings.md`, `20-reference.md`,
  `29-performance-templates.md`, `README.md`, `docs/guide/src/img/README.md`, `docs/guide/check.sh` pins;
  retook `mapping-card.png` on a fresh Xvfb :93 / `/tmp/takka-guide-33` session (2000x1400 display,
  1960x1340 window, app and Xvfb killed afterwards).
- **Gates:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` and `./docs/guide/check.sh` (`guide: ok`) all pass.
- **Branch review:** fresh reviewer subagent read the feature patch (`5704dcd..HEAD`) and plan; it
  verified the section catalogue, source/label fallback, capture ordering/no-allocation, persistence,
  card layout/menu/filtered indices, guide/pins and no dead public functions, and found 2 P1 + 4 P2
  items. All acted on:
  - P1 `reveal_target` matched only the target, so duplicate targets across layers could scroll to the
    wrong layer's row; it now takes `layer: Option<usize>` and prefers the row's own layer, with test
    `change_target_scrolls_to_the_rows_own_layer_when_targets_repeat`.
  - P1 no-allocation suite did not exercise learn capture; added a measured `learn_start` + capture
    block to `the_performance_midi_path_never_allocates` asserting zero allocations and the captured
    port source.
  - P2s: live card asserts `CUSTOM / ANY`, covers `ALL MAPPINGS` staying selected after `CHANGE TARGET`,
    and clicks the filtered scrollbar to its last page; removed the `_` arm in the section-menu lit
    match; refreshed the mapping-card module/Card comments.
  - Noted residual race (accepted, not a regression): a UI-thread cancel/restart can overlap an
    in-flight MIDI-thread capture's byte copy and leave a stale capture for the new listen; it is the
    same class as before and does not affect a single listen or allocation properties. No behaviour
    fix was attempted without a lock-free generation protocol.
  - Gates re-run after the fixes: `cargo fmt --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and
    `./docs/guide/check.sh` (`guide: ok`) all pass.
