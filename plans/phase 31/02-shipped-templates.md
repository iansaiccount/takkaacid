# 31.02 — Shipped controller templates and their documentation

## What is missing today

The learn map is empty of known-controller knowledge: a player has to teach every control one at a time, and there is no
way to move a working layout between sessions or to ship layouts for controllers whose factory CC/note maps are known.
A template must be data, not a special case in `main` or in the router. The player also needs to know, without reading the
source, what each inbuilt template binds and which controls of a controller it leaves alone.

## Design

Add `rust/crates/acid-app/src/midi/templates.rs` with an immutable catalogue of `ControllerTemplate` values:

```rust
pub struct ControllerTemplate {
    pub name: &'static str,
    pub port_match: Option<&'static str>, // substring matched against the open port name
    pub note_focus: bool,
    pub bindings: &'static [TemplateBinding],
}

pub struct TemplateBinding {
    pub control: &'static str, // the physical caption in the guide, e.g. "KNOB 1"
    pub input: MidiInput,      // plan 01's channel-aware CC/Note input
    pub target: TemplateTarget,
}

pub enum TemplateTarget {
    Direct(PerformanceTarget),
    TrackAt { slot: usize, target: PerformanceTarget }, // Focused scope resolves to this slot's device number
}
```

`TrackAt` is the one template-only placement: a fader or knob addressing a rack strip by position. Applying a template
resolves placement to the device number currently in that rack slot, builds a `PerformanceMap` with
`template = Some(name)`, `port_match` and `note_focus`, and installs it through `Rack::apply_template`. The selected focus
is left on the machine/effect the player already had; `note_focus` is the template's default and can still be switched in
the performance card. Applying a template marks the session dirty and does not touch patterns, patches, kits, mixes or
the tempo.

`main` handles the settings-card request in the same way it handles song/rack loads (`settings::Request::ApplyTemplate`
and `settings::Request::ClearPerformance`). `PerformanceMap::bind` and `CLEAR` clear the active template name to
`CUSTOM`; saving a session keeps the resolved bindings (not a pointer to the template), so a later edit to a shipped
template cannot silently change an old song. No template auto-applies when a port opens.

### The seven shipped templates

Port matching is a case-insensitive substring of the open port name; the one active map is the only one checked, so
`APC40` and `APC40 mkII` can both serve the two APC40 generations as separate chosen rows.

1. **`E-MU Xboard25`** — port match `Xboard25`, `note_focus = true`. The Xboard's 16 programmable knobs are assigned
   CC 21–36 (the guide gives the controller's own Edit → knob → data → Enter steps):
   1 Waveform, 2 Tuning, 3 Cutoff, 4 Resonance, 5 Env Mod, 6 Decay, 7 Accent, 8 Volume (track level), 9 Pan, 10 Send 0,
   11 Send 1, 12 Effect Knob 0, 13 Effect Knob 1, 14 Effect Knob 2, 15 Swing, 16 Tempo. It is the player's own keyboard,
   so it is the first template. Its keys play the focused machine when `NOTE FOCUS` is on.
2. **`Korg nanoKONTROL2`** — port match `nanoKONTROL2`, `note_focus = false` (a fader/knob surface, no keyboard). The
   template uses its factory-default CC layout, pinned in `templates.rs` and the guide: faders 1–4 → track levels of rack
   slots 1–4 (`TrackAt`), fader 5 → `MasterVolume`, fader 6 → focused `Pan`, faders 7/8 → focused `Send(0/1)`; knobs
   1–3 → focused `EffectKnob(0/1/2)`, knobs 4–7 → focused Cutoff/Resonance/Env Mod/Decay, knob 8 → focused Volume;
   Solo/Mute/Rec and transport rows → `Mute`, `StepMode`, `Play`, `Pause`, `Stop`, `Panic`, `PatternPrev/Next` and
   `FocusPrev/Next` as listed in the data table. (The exact factory CC/note numbers are transcribed from Korg's
   nanoKONTROL2 Parameter Guide and pinned by the tests.)
3. **`Akai MPK mini`** — port match `MPK mini`, `note_focus = true`. Eight knobs CC 70–77 and pads notes 36–43: knobs
   1–3 → focused `EffectKnob(0/1/2)`, knobs 4–7 → Cutoff/Resonance/Env Mod/Decay, knob 8 → focused Volume; pads 1–4 →
   `FocusDevice(0..3)`, pad 5 → `EffectPrev`, pad 6 → `EffectNext`, pad 7 → `EffectOn`, pad 8 → `Panic`. Pads consumed by
   bindings never play notes or write steps.
4. **`Akai APC40 Mk1`** — the player's primary APC40 template; port match `APC40`, `note_focus = false`. Pinned to the
   **Communications Protocol for Akai APC40 Controller, Rev 1 (May 1, 2009)**. The Mk1's clip grid is channel-per-column
   and note-per-row (unlike the Mk2's sequential notes), so the channel-aware input is what makes one template possible:
   - faders 1–4 (CC 7, channels 0–3) → rack strip volumes 1–4 (`TrackAt`); faders 5–8 (CC 7, channels 4–7) → focused
     `Send(0)`, `Send(1)`, `GlobalSend(0)`, `GlobalSend(1)`; master fader (CC 14) → `MasterVolume`;
   - device knobs 1–3 (CC 16–18, any channel) → focused `EffectKnob(0/1/2)`; knobs 4–8 (CC 19–23, any channel) → focused
     Cutoff, Resonance, Env Mod, Decay, Accent;
   - clip-grid pads: row 1 note 0x35 channels 0–3 → `FocusDevice(0..3)`; row 2 note 0x36 channels 0–3 → track mutes for
     slots 1–4 (`TrackAt`); row 3 note 0x37 channels 0–7 → `PatternSlot(0..7)`; row 4 note 0x38 channels 0–3 →
     `EffectPrev`, `EffectNext`, `EffectOn`, `Panic`; row 5 note 0x39 channels 0–3 → `FocusEffect(TrackFx0, TrackFx1,
     GlobalFx0, GlobalFx1)`;
   - track-select buttons (note 0x33, channels 0–3) → `FocusDevice(0..3)`; clip-stop buttons (note 0x34, channels 0–3) →
     track mutes for slots 1–4; scene launches (notes 0x52–0x56) → `Pause`, `Panic`, `PatternPrev`, `PatternNext`,
     `EffectOn`; transport Play/Stop/Record (notes 0x5B/0x5C/0x5D) → `Play`, `Stop`, `StepMode`, and Shift (note 0x62) →
     `NoteFocus`.
   - Documented Mk1 caveats: the track-select buttons may not transmit in generic Mode 0 on some firmware, so the grid's
     note-0x35 row provides the same device focus; the crossfader (CC 15), PAN/SEND A-C buttons, record-arm/solo/
     activator/clip-track/device-bank/navigation/tap-tempo/footswitch controls and LED output are unmapped.
5. **`Akai APC40 Mk2`** — kept as an extra; port match `APC40 mkII`, `note_focus = false`. Uses the APC40 MkII
   Communications Protocol (v1.2) factory map:
   - faders 1–4 (CC 7, channels 0–3) → rack strip volumes 1–4 (`TrackAt`); faders 5–8 (CC 7, channels 4–7) → focused
     `Send(0)`, `Send(1)`, `GlobalSend(0)`, `GlobalSend(1)`; master fader (CC 14) → `MasterVolume`;
   - device knobs 1–3 (CC 16–18) → focused `EffectKnob(0/1/2)`; knobs 4–8 (CC 19–23) → focused Cutoff, Resonance,
     Env Mod, Decay, Accent;
   - clip-grid pads (notes 0x00–0x27): row 1 notes 0x00–0x03 → `FocusDevice(0..3)`; row 2 notes 0x08–0x0B → track mutes
     for slots 1–4 (`TrackAt`); row 3 notes 0x10–0x17 → `PatternSlot(0..7)`; row 4 notes 0x18–0x1B → `EffectPrev`,
     `EffectNext`, `EffectOn`, `Panic`; row 5 notes 0x20–0x23 → `FocusEffect(TrackFx0, TrackFx1, GlobalFx0, GlobalFx1)`;
   - track-select buttons (note 0x33, channels 0–3) → `FocusDevice(0..3)`; clip-stop buttons (note 0x34, channels 0–3) →
     track mutes for slots 1–4; scene launches (notes 0x52–0x56) → `Pause`, `Panic`, `PatternPrev`, `PatternNext`,
     `EffectOn`; transport Play/Stop/Record (notes 0x5B/0x5C/0x5D) → `Play`, `Stop`, `StepMode`, and Shift (note 0x62) →
     `NoteFocus`.
   - The guide lists every unmapped Mk2 control (remaining grid pads, columns 5–8 of the row mutes/focus, STOP ALL CLIPS,
     Master button, detail view, and LED output) explicitly; no hidden fallback plays them as notes.
6. **`Traktor Kontrol F1`** — port match `Kontrol F1` / `Traktor Kontrol F1`, `note_focus = false`. It is a mixer
   sidecar beside the Xboard: four faders, four filter knobs and sixteen pads, configured once in Native Instruments
   Controller Editor with the exact programmed input table the guide prints (MIDI mode on the controller; assignments:
   faders CC 21–24, knobs CC 25–28, mute/STOP notes 60–63, pads notes 36–51):
   - faders 1–4 (CC 21–24) → rack strip volumes 1–4 (`TrackAt`); filter knobs 1–4 (CC 25–28) → rack strip pans 1–4
     (`TrackAt`); Mute/STOP buttons 1–4 (notes 60–63) → rack strip mutes 1–4;
   - pad row 1 notes 36–39 → `FocusDevice(0..3)`; row 2 notes 40–43 → `FocusEffect(TrackFx0, TrackFx1, GlobalFx0,
     GlobalFx1)`; row 3 notes 44–47 → `EffectPrev`, `EffectNext`, `EffectOn`, `StepMode`; row 4 notes 48–51 → `Play`,
     `Pause`, `Stop`, `Panic`.
   - The dual-function encoder, SHIFT, SYNC/QUANT/CAPTURE/REVERSE/TYPE/SIZE and BROWSE buttons are left to the F1 /
     Controller Editor and are listed as unmapped; the guide explains SHIFT+BROWSE enters MIDI mode and gives the
     Controller Editor setup table once. It is deliberately limited to mixing and selection because the Xboard covers
     playing and effect knobs.
7. **`GENERIC 8K/8P`** — no port match, `note_focus = true`, exact table: knobs CC 21–28 → the seven face tone knobs and
   `Volume`; pads notes 36–43 → `FocusDevice(0..3)`, `EffectPrev`, `EffectNext`, `EffectOn`, `Panic`. This is the fallback
   template for any unlisted controller with the common 8-knob/8-pad layout.

Every template is a static data table built from the `PerformanceTarget` constructors; tests pin uniqueness, port
matches, note-focus values, channel-qualified inputs and the exact control tables. Template rows never contain a `_` arm
or a second hand-written target list.

### Documentation of the inbuilt templates

A new guide page `docs/guide/src/29-performance-templates.md` (added to `SUMMARY.md` under Part IV after MIDI) is the one
reference for every shipped template and the template concept:

- how applying works (`PERFORMANCE` card, `CUSTOM`, `NOTE FOCUS`, one active map, saved resolved bindings, port matching,
  how to override with `LEARN`, clearing);
- a shared glossary of what the targets do (focused machine, focused effect/EQ with the three-knob/two-switch/ON template,
  track level/pan/sends/PRE-POST/MUTE, master, transport/selection/pattern actions);
- **one section per template** with: port match, note-focus default, the exact input setup (none for the fixed APC40/MPK/
  nanoKONTROL maps; Xboard CC 21–36; F1 Controller Editor table), a full table of physical control → MIDI input → target,
  and a table/paragraph of unmapped controls and practical limitations; separate sections for `Akai APC40 Mk1` and
  `Akai APC40 Mk2` state their differing clip-grid encodings and both list what is left unmapped;
- cross-links from `14-midi.md`, `13-settings.md`, `20-reference.md` and `README.md`; `docs/guide/check.sh` pins all seven
  template names, both APC40 generation headings, the new page's links/sections, the Xboard/F1 setup terms and the
  unmapped-control honesty for both APC40s and the F1.

## Files and interfaces

- Create `rust/crates/acid-app/src/midi/templates.rs` with `ControllerTemplate`, `TemplateBinding`, `TemplateTarget`,
  `templates()`, `by_name(name)` and the seven static template tables. Declare `pub mod templates;` in `midi/mod.rs`.
- Modify `rust/crates/acid-app/src/device.rs`: `Rack::apply_template` and `Rack::clear_performance_map`, plus the two
  `settings::Request` variants, resolving `TrackAt` slots to device numbers and preserving selected focus.
- Modify `rust/crates/acid-app/src/main.rs` and `ui/settings.rs` / `ui/performance.rs`: the `PERFORMANCE` section's template
  list shows all seven names, marks the active one, scrolls if the card is short, emits `ApplyTemplate`/`ClearPerformance`,
  and sets the panel notice (`loaded the X template`) and dirty.
- Create `docs/guide/src/29-performance-templates.md`; modify `docs/guide/src/SUMMARY.md`, `14-midi.md`,
  `13-settings.md`, `20-reference.md`, `README.md`, `docs/guide/check.sh`, and `docs/guide/src/img/README.md`; add an
  open-`PERFORMANCE`-card screenshot showing the template list and retake `settings-card.png` if its folded layout
  changes. Pins: all seven template names, `E-MU Xboard25`, `Akai APC40 Mk1`, `Akai APC40 Mk2`, `Traktor Kontrol F1`,
  `NOTE FOCUS`, `CUSTOM`, the F1 Controller Editor setup note, and the saved map wording.
- Modify `rust/crates/acid-app/tests/*` to cover the template catalogue and router; add `tests/templates.rs` for the data
  tables and keep `tests/performance_live.rs` for the settings-card flow and layout.

## Tests

- `midi::templates`:
  - `the_template_catalogue_has_unique_names_ports_and_complete_bindings`: seven names in order (`E-MU Xboard25`,
    `Korg nanoKONTROL2`, `Akai MPK mini`, `Akai APC40 Mk1`, `Akai APC40 Mk2`, `Traktor Kontrol F1`, `GENERIC 8K/8P`),
    distinct port substrings, exact `note_focus` flags, every binding has an ASCII caption and a unique channel-aware
    input/target within its table.
  - `applying_a_template_resolves_track_slots_to_device_numbers`: four-device rack; apply `Korg nanoKONTROL2`; fader CC 0
    moves slot 0's volume; move that device to slot 1, re-apply, and CC 0 follows the new slot 0; the stored target is a
    device number and survives a rack round trip.
  - `the_xboard_template_uses_the_documented_sixteen_knobs_and_note_focus`: CC 21–36 map to the exact list, port match
    `Xboard25`, `note_focus = true`.
  - `the_apc40_mk1_template_maps_channels_and_note_rows`: CC 7 channel 0 moves slot 0 volume and channel 1 slot 1; CC 7
    channel 4 moves focused `Send(0)`; note 0x33 channel 0 selects slot 0 and channel 1 slot 1; grid note 0x35 channels 0–3
    select devices 0–3, 0x36 channels 0–3 mute slots 0–3, 0x37 channels 0–7 hit `PatternSlot(0..7)`, 0x38 channels 0–3
    hit `EffectPrev`/`EffectNext`/`EffectOn`/`Panic`, 0x39 channels 0–3 focus TrackFx0/TrackFx1/GlobalFx0/GlobalFx1;
    0x5B/0x5C hit `Play`/`Stop`, 0x5D hits `StepMode`, 0x62 hits `NoteFocus`; an unmapped control (e.g. crossfader CC 15
    or note 0x30) is not consumed.
  - `the_apc40_mk2_template_keeps_its_sequential_grid_on_its_own_row`: port match `APC40 mkII`; notes 0x10–0x17 hit
    `PatternSlot(0..7)`, 0x5B/0x5C/0x5D hit `Play`/`Stop`/`StepMode`, 0x62 hits `NoteFocus`; CC 7 channel 0/1 still
    addresses slot 0/1 volume; note 0x24 is not consumed as a button.
  - `the_f1_template_maps_four_faders_four_pans_four_mutes_and_sixteen_pads`: exact CC 21–24/25–28 and notes 60–63/36–51
    targets, port match `Kontrol F1`, `note_focus = false`; the encoder/mode buttons labels are documented as unmapped.
  - `the_generic_and_mpk_templates_consume_their_pads_without_playing_notes`: a pad NoteOn bound to `FocusDevice` changes
    focus and never reaches `notes`/`waiting`; unmapped pad notes still follow normal note routing.
  - `applying_and_clearing_a_template_names_the_map_custom_or_the_template`: active name shown, `bind`/`CLEAR` sets
    `CUSTOM`, save/load keeps resolved bindings, and an old saved map is not rewritten when a template table changes in
    code.
- `tests/performance_live.rs`:
  - `the_performance_card_applies_a_template_and_shows_its_name`: open settings, unfold `PERFORMANCE`, click `E-MU
    Xboard25`; assert its name is marked, a template CC moves the focused machine, note focus is on, and the session is
    dirty; apply `Akai APC40 Mk1`/`Akai APC40 Mk2` and assert their first faders control rack slot 1 volume, and
    `GENERIC 8K/8P`'s pad selects a device.
  - `a_template_port_match_only_hears_its_controller`: router with `"Xboard25"` and `"Other"`; only matching port triggers
    template bindings/note focus; other port keeps the device-filter fallback and unmapped CCs are ignored.
  - `the_template_list_shows_all_seven_rows_and_scrolls_at_both_scale_ends`: all seven names are reachable in the settings
    card at 0.65×/1×/1.6×, no overlaps, active/custom mark follows the applied template.
- `tests/persist.rs`: a session saved after applying a template reloads resolved bindings/template name; a map learned
  after applying saves as `CUSTOM`.
- `docs/guide/check.sh`: passes with the new pins; `img/README.md` records the new screenshot's state and command.
- `tests/templates.rs` may additionally verify the exact count/uniqueness against the guide's pinned names; the guide
  itself remains the human table and `check.sh` guards its vocabulary.

## Tasks

1. **Template data types.** Add `midi/templates.rs` with `ControllerTemplate`, `TemplateBinding`, `TemplateTarget`,
   `templates()`, `by_name`; add catalogue tests. Commit.
2. **Apply/clear through the rack.** Add `Rack::apply_template`/`PerformanceState::install` resolution for `TrackAt`,
   channel-aware input matching, dirty/notice path in `main`; add slot-resolution and port-match tests. Commit.
3. **Settings performance template list.** Draw all seven template rows/active mark/`CUSTOM` with scrolling when needed in
   `ui/performance.rs` + `ui/settings.rs`; wire `main`; add live template/selection tests and geometry tests. Commit.
4. **Shipped data.** Add and pin the seven tables (`E-MU Xboard25`, `Korg nanoKONTROL2`, `Akai MPK mini`,
   `Akai APC40 Mk1`, `Akai APC40 Mk2`, `Traktor Kontrol F1`, `GENERIC 8K/8P`), including the APC40 Mk1 channel/note-row
   grid, the APC40 Mk2 sequential grid, and the F1 Controller Editor table; verify the protocol references during
   implementation and commit.
5. **Template guide page and links.** Write `docs/guide/src/29-performance-templates.md` with the shared glossary, all seven
   template sections, exact physical-control tables, setup steps (Xboard knobs, F1 MIDI/Controller Editor, APC40 Mk1/Mk2 no setup)
   and explicit unmapped-control/limitations lists; add it to `SUMMARY.md`; cross-link `14-midi.md`, `13-settings.md`,
   `20-reference.md` and `README.md`; update `check.sh` pins. Commit.
6. **Screenshots.** Add the open-`PERFORMANCE`-section screenshot showing the template rows and update/retake
   `settings-card.png` if its folded layout changed; record rows in `docs/guide/src/img/README.md`; run
   `./docs/guide/check.sh`. Commit.
7. **Gates.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
   `./docs/guide/check.sh`; commit.

## Non-goals

- No USB vendor/product auto-detection or automatic template application; matching is an explicit row click and a port
  name substring.
- No multiple simultaneous controller profiles; one active map per rack/session.
- No template editor/export beyond learn; a custom map is learned and saved, not shipped as a new file.
- No LED/display feedback protocol, MIDI aftertouch/pitch-bend mapping, or MIDI output to the controller.
- No APC40 shift-layer, clip-grid page navigation or LED feedback; both Mk1 and Mk2 tables are pinned from their own
  protocol documents and list their unmapped controls.

## Progress

- [x] Task 1: template catalogue types and tests — `midi/templates.rs` (`ControllerTemplate`, `TemplateBinding`, `TemplateTarget`, `templates()`, `by_name`), catalogue uniqueness/port/note-focus tests.
- [x] Task 2: rack apply/clear, channel-aware resolution — `Rack::apply_template` resolves `TrackAt` to device numbers (template or name), `clear_performance_map`, settings `ApplyTemplate`/`ClearPerformance` request path in `main` with dirty/notice; slot-resolution, channel and rack round-trip tests.
- [x] Task 3: settings template list and live tests — `PERFORMANCE` card lists all seven templates first (visible at design size, scrollable at 0.65×/1×/1.6×), active `[x]`/`CUSTOM`, `NOTE FOCUS`, focus readback, action rows, `CLEAR`; `tests/performance_live.rs` covers the card and layout.
- [x] Task 4: seven shipped data tables pinned — E-MU Xboard25, Korg nanoKONTROL2, Akai MPK mini, Akai APC40 Mk1 (channel-per-column grid), Akai APC40 Mk2 (sequential grid), Traktor Kontrol F1 (Controller Editor table), GENERIC 8K/8P; `tests/templates.rs` pins exact rows, APC40 generations, F1 rows and pad consumption.
- [x] Task 5: template guide page, links and pins — `docs/guide/src/29-performance-templates.md` with applying, glossary, all seven sections, setup steps and unmapped lists; `SUMMARY.md`, `14-midi.md`, `13-settings.md`, `20-reference.md`, `README.md` cross-linked; `docs/guide/check.sh` pins all names, APC40 headings/protocols, F1 Controller Editor, `NOTE FOCUS`, `CUSTOM` and saved-map wording; `./docs/guide/check.sh` passes.
- [x] Task 6: screenshots and image provenance — `settings-card.png` retaken for the PERFORMANCE header and `performance-card.png` added (open section with all seven templates), both recorded in `docs/guide/src/img/README.md` with the phase-31 session note; app and Xvfb stopped.
- [x] Task 7: gates green — fmt, workspace tests, clippy and guide check pass.
- [x] Follow-up branch review (fresh `reviewer`): resolved all remaining findings — EQ-focus pickup/clamp, bounded active-map help lines with fit tests for every template, corrected every guide/tooltip sentence that still called controllers per-device (including the `DUPLICATE` tip), single `LegacySlot` factory/migration table, per-row PERFORMANCE tooltips, shared `wheel_in` harness, and added exact remaining F1/MPK/GENERIC rows plus v29 flat/rack-document/NoteFocus save tests. Gates rerun green.
- [x] First branch review (fresh subagent): findings resolved in the same commit chain before PR — **P0** APC40 Mk1/Mk2 duplicate-target bindings (grid row vs track-select/clip-stop, 58 rows) now survive save/load and rack-document round trips because duplicate sanitizing compares the exact `(input, target)` pair; both templates are round-trip tested with 58 rows. **P1** active-map help lines, `_`-free catalogue matches, main request-drain test, strengthened template-card live test (active mark, note focus, dirty, CC motion), all-variant save round trip, exact nano/MPK/F1/APC table pins, and a learned-after-template `CUSTOM` save/load test. **P2** removed MIDI-thread map clone for `NoteFocus`, dropped the stray pattern request, centralized `EffectFocus` band mapping, aligned `CUT OFF`, updated the `Learn` tip and card-row tooltip, derived v29 knob slots from `Knob::ALL`, documented and pinned saved catalogue indices, migrated pre-v30 rack documents, kept the first learn capture, and embedded `performance-card.png` in the templates page. Ruling: APC40 requires two inputs sharing one target, so a duplicate binding is the exact input+target pair; the cost if wrong is that a hand-edited duplicate-target file with distinct inputs keeps both (matching the shipped table).
