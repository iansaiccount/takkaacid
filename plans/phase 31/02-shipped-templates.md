# 31.02 — Shipped controller templates

## What is missing today

The learn map is empty of known-controller knowledge: a player has to teach every control one at a time, and there is no
way to move a working layout between sessions or to ship layouts for controllers whose factory CC/note maps are known.
A template must be data, not a special case in `main` or in the router.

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
    pub input: MidiInput,
    pub target: TemplateTarget, // a PerformanceTarget, plus slot placement for faders
}
```
```rust
pub enum TemplateTarget {
    Direct(PerformanceTarget),
    TrackAt { slot: usize, target: PerformanceTarget }, // target's Focused scope resolves to this slot's device number
}
```

`TemplateTarget` carries the plan 01 `PerformanceTarget` and the one template-only placement `TrackAt { slot, target }`
for a fader that addresses a rack strip by position. Applying a template resolves placement to the device number currently
in that rack slot, builds a `PerformanceMap` with `template = Some(name)`, `port_match` and `note_focus`, and installs it
through `Rack::apply_template`. The selected focus is left on the machine/effect the player already had; `note_focus` is
the template's default and can still be switched in the performance card. Applying a template marks the session dirty and
does not touch patterns, patches, kits, mixes or the tempo.

`Rack::apply_template` takes the template catalogue; `main` handles the settings-card request in the same way it handles
song/rack loads. `PerformanceMap::bind` and `CLEAR` clear the active template name to `CUSTOM`; saving a session keeps
the resolved bindings (not a pointer to the template), so a later edit to a shipped template cannot silently change an
old song.

### The first shipped templates

- **`E-MU Xboard25`** — port match `Xboard25`, `note_focus = true`. The Xboard's 16 programmable knobs are assigned
  CC 21–36 (the guide gives the controller's own Edit → knob → data → Enter steps):
  1 Waveform, 2 Tuning, 3 Cutoff, 4 Resonance, 5 Env Mod, 6 Decay, 7 Accent, 8 Volume (track level), 9 Pan, 10 Send 0,
  11 Send 1, 12 Effect Knob 0, 13 Effect Knob 1, 14 Effect Knob 2, 15 Swing, 16 Tempo. It is the player's own keyboard,
  so it is the first template.
- **`Korg nanoKONTROL2`** — port match `nanoKONTROL2`, `note_focus = false` (a fader/knob surface, no keyboard). The
  template uses its factory-default CC layout, pinned in `templates.rs` and the guide: faders 1–4 → track levels of rack
  slots 1–4 (resolved to device numbers on apply), fader 5 → `MasterVolume`, fader 6 → focused `Pan`, faders 7/8 →
  focused `Send(0/1)`; knobs 1–3 → focused `EffectKnob(0/1/2)`, knobs 4–7 → focused Cutoff/Resonance/Env Mod/Decay,
  knob 8 → focused Volume; Solo/Mute/Rec and transport rows → `Mute`, `StepMode`, `Play`, `Pause`, `Stop`, `Panic`,
  `PatternPrev/Next` and `FocusPrev/Next` as listed in the data table. (The exact factory CC/note numbers are transcribed
  from Korg's nanoKONTROL2 Parameter Guide and pinned by the tests.)
- **`Akai MPK mini`** — port match `MPK mini`, `note_focus = true`. Eight knobs CC 70–77 and pads notes 36–43: knobs
  1–3 → focused `EffectKnob(0/1/2)`, knobs 4–7 → Cutoff/Resonance/Env Mod/Decay, knob 8 → focused Volume; pads 1–4 →
  `FocusDevice(0..3)`, pad 5 → `EffectPrev`, pad 6 → `EffectNext`, pad 7 → `EffectOn`, pad 8 → `Panic`. Pads consumed by
  bindings never play notes or write steps.
- **`GENERIC 8K/8P`** — no port match, `note_focus = true`, exact table: knobs CC 21–28 → the seven face tone knobs and
  `Volume`; pads notes 36–43 → `FocusDevice(0..3)`, `EffectPrev`, `EffectNext`, `EffectOn`, `Panic`. This is the fallback
  template for any unlisted controller with the common 8-knob/8-pad layout.

Every template is a static data table. No template contains a `_` arm or a hand-written second list of targets: entries
are built from the `PerformanceTarget` constructors, and the tests check uniqueness, port matches, note-focus values and
the exact first/last entries. Templates do not auto-apply on port open; the player applies one explicitly in
`PERFORMANCE`, so a saved session's custom map is never overwritten by plugging in a controller.

## Files and interfaces

- Create `rust/crates/acid-app/src/midi/templates.rs` with `ControllerTemplate`, `TemplateBinding`, `TemplateTarget`,
  `templates()`, `by_name(name)` and the four static template tables. Declare `pub mod templates;` in `midi/mod.rs`.
- Modify `rust/crates/acid-app/src/device.rs`: `Rack::apply_template` and `Rack::clear_performance_map`, plus the two `settings::Request` variants (or
  `PerformanceState::install` through the rack), resolving `TrackAt` slots to device numbers and preserving selected
  focus; tests for dirty/notice state live where the rack/settings request is handled.
- Modify `rust/crates/acid-app/src/main.rs` and `ui/settings.rs` / `ui/performance.rs`: the `PERFORMANCE` section's template
  list shows each template name, marks the active one, and emits a `settings::Request::ApplyTemplate(&'static str)` or
  `settings::Request::ClearPerformance` request; `main` applies it, publishes the map and sets the panel notice (`loaded the
  X template`) and dirty.
- Modify `docs/guide/src/14-midi.md`, `13-settings.md`, `20-reference.md`, `README.md`, `docs/guide/check.sh`, and
  `docs/guide/src/img/README.md`; add an open-PERFORMANCE-card screenshot and retake `settings-card.png` if its folded
  layout changes. Pins: the four template names, `E-MU Xboard25`, `NOTE FOCUS`, `CUSTOM`, and the saved map wording.

## Tests

- `midi::templates`:
  - `the_template_catalogue_has_unique_names_ports_and_complete_bindings`: the four names in order, distinct non-empty
    port substrings, `note_focus` flags exact, every binding has an ASCII label and unique input/target within its table.
  - `applying_a_template_resolves_track_slots_to_device_numbers`: four-device rack; apply `Korg nanoKONTROL2`; fader CC 0
    moves the device in slot 0's volume; move that device to slot 1, re-apply, and CC 0 follows the new slot 0; the
    stored target is a device number and survives a rack round trip.
  - `the_xboard_template_uses_the_documented_sixteen_knobs_and_note_focus`: all CC 21–36 map to the exact target list and
    `port_match = Some("Xboard25")`, `note_focus = true`.
  - `the_generic_and_mpk_templates_consume_their_pads_without_playing_notes`: a pad NoteOn bound to `FocusDevice` changes
    focus and never reaches `notes`/`waiting`; unmapped pad notes still follow normal note routing.
  - `applying_and_clearing_a_template_names_the_map_custom_or_the_template`: active name shown, `bind`/`CLEAR` sets
    `CUSTOM`, save/load keeps resolved bindings, and an old saved map is not rewritten when a template table changes in
    code.
- `tests/performance_live.rs`:
  - `the_performance_card_applies_a_template_and_shows_its_name`: open settings, unfold `PERFORMANCE`, click the
    `E-MU Xboard25` row; assert its name is marked, a CC from that template moves the focused machine, note focus is on,
    and the session is dirty; apply `GENERIC 8K/8P` and assert its pad selects a device.
  - `a_template_port_match_only_hears_its_controller`: router with `"Xboard25"` and `"Other"`; only the matching port
    triggers template bindings/note focus, the other port keeps the device-filter fallback and unmapped CCs are ignored.
  - `the_template_list_fits_the_performance_section_at_both_scale_ends`: all four rows plus the focus/note-focus rows
    are inside the settings card and do not overlap at 0.65×/1×/1.6×.
- `tests/persist.rs`: a session saved after applying a template reloads the resolved bindings and the template name; a
  map learned after applying saves as `CUSTOM`.
- `docs/guide/check.sh`: passes with the new pins; `img/README.md` records the new screenshot's state and command.

## Tasks

1. **Template data types.** Add `midi/templates.rs` with `ControllerTemplate`, `TemplateBinding`, `TemplateTarget`,
   `templates()`, `by_name`; add the catalogue tests. Commit.
2. **Apply/clear through the rack.** Add `Rack::apply_template`/`PerformanceState::install` resolution, group selection
   for `TrackAt`, dirty/notice path in `main`; add the slot-resolution and port-match tests. Commit.
3. **Settings performance template list.** Draw the template rows/active mark/`CUSTOM` and apply requests in
   `ui/performance.rs` + `ui/settings.rs`; wire `main`; add the live template/selection tests and layout geometry tests.
   Commit.
4. **Shipped data.** Add and pin the four tables (`E-MU Xboard25`, `Korg nanoKONTROL2`, `Akai MPK mini`,
   `GENERIC 8K/8P`) with the guide's captions and setup note for the Xboard's programmable knobs; commit.
5. **Guide, README and screenshots.** Update pages 14, 13, 20, README and `check.sh` pins, retake `settings-card.png`
   and add the open-`PERFORMANCE` screenshot with its `img/README.md` row; run `./docs/guide/check.sh`. Commit.
6. **Gates.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
   `./docs/guide/check.sh`; commit.

## Non-goals

- No USB vendor/product auto-detection or automatic template application; matching is an explicit row click and a port
  name substring.
- No multiple simultaneous controller profiles; one active map per rack/session.
- No template editor/export beyond learn; a custom map is learned and saved, not shipped as a new file.
- No LED/display feedback protocol or MIDI aftertouch/pitch-bend mapping.

## Progress

- [ ] Task 1: template catalogue types and tests.
- [ ] Task 2: rack apply/clear and slot resolution.
- [ ] Task 3: settings template list and live tests.
- [ ] Task 4: four shipped data tables pinned.
- [ ] Task 5: guide, README, screenshots and pins.
- [ ] Task 6: gates green.
