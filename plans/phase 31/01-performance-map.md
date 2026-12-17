# 31.01 — Rack-level performance map, focus and learn

## What is wrong today

- `midi::cc::LEARNABLE` holds eleven `CcTarget`s per device. A `SharedState` carries `cc_map`, `learn_active`, `learn_cc` and
  `pickup`, and `SavedDevice::cc_map` saves each device's eleven CCs separately. There is no map slot for a button, a note
  trigger, an effect knob/switch/ON, a mixer fader/pan/send, the master fader or a transport/selection action.
- `Router::on_message_at` sends a controller message to every device whose `InputFilter` hears the port/channel, so one CC
  turns the same knob on every device that shares the port unless the player splits devices across channels. There is no
  focused machine or focused effect for relative controls.
- `apply_cc` is CC-only and receives one `SharedState`. It cannot reach another track's mixer atomics, the rack's
  `GlobalMix`, the pattern/device selection, or the transport requests `main` owns. Buttons sent as NoteOn/NoteOff never
  reach learn at all; they only play notes.
- The panel's `LEARN` flow can only choose one of the eleven `CcTarget`s on the visible face. There is no place to see or
  teach a binding for a control with no face key (device/effect select, play/pause/stop/panic, etc.).

## Design

### One rack-level map

Add `rust/crates/acid-app/src/midi/performance.rs` as the one mapping module. It owns a `PerformanceState` shared by the
MIDI thread, the panel and `main`; `BusState` carries an `Arc<PerformanceState>` alongside `GlobalMix`, and `Rack` owns it.

- A `MidiInput` is `Cc { channel: Option<u8>, cc: u8 }` or `Note { channel: Option<u8>, note: u8 }`; `channel` is
  the wire channel `0..=15`, and `None` matches any channel. One binding is `{ input, target }`. A `PerformanceMap` is an
  ordered list of at most `MAX_BINDINGS = 64` bindings, plus the active template name and optional port match. Lookups are
  a short linear scan on the MIDI thread; no allocation or lock is taken there. `PerformanceState` publishes the map
  through `ArcSwap`; the UI thread builds and stores a new map on learn/template/load.
- A binding's input matches messages that pass the map's `port_match` (a substring of the port name, e.g. `Xboard25`;
  `None` matches every open port) and whose channel matches the binding's `channel`. New learn records the arriving channel
  as `Some(channel)` so a per-channel controller like the APC40's eight faders can bind the same CC on different channels;
  a template for a single-channel controller sets `None` where its CCs do not repeat. New learn and templates keep targets
  unique and inputs unique; migration from a v29 file may add explicit-device bindings that share an input, and the router
  applies every binding that matches so an older rig keeps its old multi-device behaviour until it is re-taught.
- Continuous targets keep the existing pickup rule in a fixed `Pickup` slice indexed by binding slot: no jump on load or
  when a fader is parked elsewhere. Waveform and Pattern are the two snapping targets as today. A map replacement resets
  every pickup.
- Button inputs use a press edge: NoteOn with velocity > 0 is pressed, NoteOff or NoteOn velocity 0 is released; a CC is
  pressed at `value >= 64` and released below it. Toggle targets act on the press edge, trigger targets fire once on the
  press edge. NoteOn consumed by a button binding never reaches the note handlers or step-edit queue; NoteOn that matches
  no button binding still follows the note-routing rules below.

### Targets

One catalogue `PerformanceTarget` with a `kind()` of `Dial`, `Toggle` or `Trigger`, a label for the map card, and the
serializable form used by the save file. Every variant is matched out in full everywhere; there is no `_` arm and no
`==` on a catalogue. The catalogue:

- **Focused-device face controls**: `Knob { device, knob }` for the seven `Knob::ALL` entries, `Volume { device }`,
  `Swing { device }`, `Pattern { device }`. `device` is `Focused` or an explicit `Device(number)` (the explicit form is
  what v29 per-device maps migrate into; face learn teaches `Focused`).
- **Focused-device mixer controls**: `Pan { device }`, `Send { device, slot }` (slot 0/1), `GlobalSend { device, slot }`,
  `SendPre { device }` (toggle), `Mute { device }` (toggle). `Volume` is the strip fader.
- **Focused effect controls**: `EffectKnob(0, 1, 2)`, `EffectSwitch(0, 1)`, `EffectOn`. They act on the currently focused
  effect slot (`EffectFocus`), which is one of:
  - `TrackFx0`, `TrackFx1` — the selected device's two slots;
  - `GlobalFx0`, `GlobalFx1` — the rack's two slots;
  - `TrackEq`, `GlobalEq` — the selected strip's / rack's three-band EQ, using the three knob targets and `EffectOn`; the
    two switch targets are no-ops for an EQ focus.
- **Rack controls**: `Tempo` (the shared rack cell), `MasterVolume`.
- **Selection and transport actions**: `FocusDevice(slot 0..3)`, `FocusNext`, `FocusPrev`, `FocusEffect(focus)`,
  `EffectNext`, `EffectPrev`, `PatternNext`, `PatternPrev`, `PatternSlot(0..=7)` (within the current bank), `Play`, `Pause`,
  `Stop`, `Panic`, `Reverse`, `TransposeUp`, `TransposeDown`, `StepMode`, `RollFace`, `MixFace`, `NoteFocus`.
- **Not in the catalogue**: drum kit voice dials, sampler/FM LFO and patch parameters, `GRID`/`CLEAR`/`RANDOM`, copy/paste,
  cards and settings. They are editing controls, not performance controls.

`EffectFocus` is a small catalogue with `ALL`, `index`, `from_index`, `label` (`TRACK FX 1`, `TRACK FX 2`, `GLOBAL FX 1`,
`GLOBAL FX 2`, `TRACK EQ`, `GLOBAL EQ`) and exhaustive matches. Its focus lives in `PerformanceState` as an atomic index;
the default is `TrackFx0`. The UI treats selecting a mixer band heading/control or choosing an effect picker as focusing that
slot, and draws a focus ring on the focused row so the hardware's effect controls have a visible target.

### Focus and routing

`PerformanceState` owns three focus values:

- `focus_device: AtomicUsize` is the device **number** of the selected machine, kept in step by `main` with
  `Rack::selected`. Face/mixer controls with `DeviceScope::Focused` resolve through `Rack`'s published `numbers` list.
- `effect_focus: AtomicU8` is the `EffectFocus` index. Track-slot/EQ focuses resolve against the focused device, global
  slots/EQ against `BusState::global`.
- `note_focus: AtomicBool` is the live keyboard-focus mode (saved in the map). When false, incoming notes follow each
  device's `InputFilter` exactly as today. When true, notes from a port matching the map's `port_match` go only to the
  focused device (its own port/channel filter is bypassed for that controller, so selecting a machine is enough to play
  it); its `Role` still decides whether it plays notes at all. This preserves all existing multi-device routing when the
  mode is off and makes a live template's keyboard follow the selected machine when on.

Actions that `main`/`PanelState` own are left as lock-free request cells in `PerformanceState` (an `AtomicU64` one-shot
mask for transport/mode/transpose/pattern actions, plus atomic cells for the requested device slot, pattern slot and
effect index). `main` drains them once a frame and calls the existing transport, selection, `pattern_swap` and panel
toggle paths. Direct atomics (volume, pan, sends, mute, effect knobs/switches/ON, master, tempo, swing, tone knobs) are
written on the MIDI thread into the same `SharedState`/`GlobalMix` cells the mouse writes.

`Router::on_message_at` checks the performance map before legacy routing: a matching binding consumes the CC or the
button Note; otherwise a CC is ignored (no per-device legacy path remains) and notes take the `note_focus` / device-filter
path. `PerformanceState` also records the first eligible input while a learn is listening: a Dial target accepts CC only; a
Toggle/Trigger target accepts CC or Note; the captured `MidiInput` is read by the UI thread on its next frame.

### Learn and the performance card

`ui::learn::Step` becomes `Idle`, `Choosing`, `Listening(PerformanceTarget)`. `learn::choose` writes the expected kind to
`PerformanceState` and arms `learn_active`; `learn::heard(performance)` returns `Option<MidiInput>`; `learn::bind`
replaces any binding with the same target or the same input and stores the new map with `template = None` (a custom map).

Every face control that is in the catalogue becomes pickable while LEARN is choosing: tone knobs, `VOLUME`, tempo,
pattern, `SHUFFLE`, the mixer strip fader/pan/sends/PRE-POST/MUTE, the effect band's three knobs/two switches/ON (picking
one also focuses that band row) and the tape deck's play/pause/stop/panic keys. Clicking a control in a custom map card
row or on the face calls the same `learn::choose`.

A new folded **`PERFORMANCE`** section on the Settings card (`ui/settings.rs`, painted from a new `ui/performance.rs`
helper) shows:

- the active template name or `CUSTOM`, a `NOTE FOCUS ON/OFF` key, and the current focus (`DEVICE <name>` / `EFFECT <label>`);
- the action targets that have no face control, one row each (`PLAY`, `PAUSE`, `STOP`, `PANIC`, `REVERSE`, `TRANS -`,
  `TRANS +`, `STEP`, `ROLL`, `MIX`, `DEVICE 1..4`, `DEVICE PREV/NEXT`, `EFFECT TRACK FX 1..GLOBAL EQ`, `EFFECT PREV/NEXT`,
  `PATTERN 1..8`, `PATTERN PREV/NEXT`, `NOTE FOCUS`), each showing its bound input or `--`; a click on a row arms learn
  for it, and a second click or Escape cancels;
- the template chooser from plan 02.

The rest of this plan's UI change is the focus ring in the mixer band and the `LEARN` flow's new target type; no face
layout moves; plan 02 updates the guide and retakes the settings screenshot once the template rows complete the section.

### Persistence

`SAVE_VERSION` becomes **30**. `SavedState` gains an appended

```rust
#[serde(default)]
pub performance: SavedPerformance,
```

`SavedPerformance { template: Option<String>, port_match: Option<String>, note_focus: bool, bindings: Vec<SavedBinding> }`
where `SavedBinding { input: SavedInput, target: SavedTarget }` serializes the catalogue exhaustively. `SavedState.cc_map`
and `SavedDevice.cc_map` remain in the structs with `#[serde(default)]` only so v29 files still deserialize; a v30 save
writes them empty. `SavedState::upgraded()` (or `Rack::from_saved` when no performance block is present) migrates a v29
file by adding one binding per reachable legacy slot:

- `Knob`, `Volume`, `Swing`, `Pattern` become `DeviceScope::Device(device.number)` targets for each device that had a
  non-default/non-empty map;
- `Tempo` becomes one rack `Tempo` binding; duplicate inputs from four identical default maps collapse to one binding;
- `Waveform` keeps its snapping rule and `Pattern` keeps its zone mapping;
- each migrated binding keeps a single-channel device filter's channel as `Some(channel)` and otherwise uses `None`;
- the migrated map has `template = None`, `port_match = None`, `note_focus = false`.

`SavedState::sanitize()` repairs the new map: unknown/duplicate targets drop, `MAX_BINDINGS` truncates, `EffectFocus`
indexes clamp, device numbers that no longer exist are dropped. Tests pin a v29 default session, a v29 file with a learned
map, and a v30 round trip.

## Files and interfaces

- Create `rust/crates/acid-app/src/midi/performance.rs`:
  - `MidiInput { Cc { channel, cc }, Note { channel, note } }`, `DeviceScope { Focused, Device(usize) }`, `EffectFocus` catalogue,
    `PerformanceTarget` catalogue + `kind()`, `label()`, `takes_pickup()`;
  - `Binding`, `PerformanceMap`, `PerformanceState` (`map`, `install`, `bind`, `learn_start`, `cancel_learn`,
    `heard`, `focus_device`/`set_focus_device`, `effect_focus`/`set_effect_focus`, `note_focus`/`set_note_focus`,
    `take_requests`, and the `apply_*` / `resolve_*` helpers);
  - `apply(state, bus, port, event) -> bool` and the focus-resolution helper used by both MIDI and UI readback.
- Modify `rust/crates/acid-app/src/midi/cc.rs`: remove `CcTarget`/`LEARNABLE`/`apply_cc`/`set_cc` or keep no forwarding
  wrapper; port the mapping-line helper and its tests to `performance.rs` (help card is generated from the map's labels).
- Modify `rust/crates/acid-app/src/midi/route.rs`: load `bus.performance`, call `performance::apply` before routing notes,
  implement `note_focus` routing, and keep clock handling unchanged.
- Modify `rust/crates/acid-app/src/state.rs`: remove `cc_map`, `learn_active`, `learn_cc`, `pickup` from `SharedState`;
  expose the mixer/effect atomics the map needs already are public. (No new lock or allocation on the audio path.)
- Modify `rust/crates/acid-app/src/device.rs`: `BusState` gains `pub performance: Arc<PerformanceState>`; `Rack` owns it
  and publishes it; `Rack::from_saved`, `replace_devices_from`, `replace_from_saved` install/migrate the map and keep
  focus in step with selected device numbers; add `Rack::performance()`.
- Modify `rust/crates/acid-app/src/main.rs`: fill `PanelState.performance` from the rack, drain `PerformanceState`
  requests after each frame (transport, selection, pattern, transpose, panel mode toggles), update focus when the strip
  selection changes.
- Modify `rust/crates/acid-app/src/ui/mod.rs`, `ui/learn.rs`, `ui/controls.rs`, `ui/row_knobs.rs`, `ui/row_perform.rs`,
  `ui/drum_panel.rs`, `ui/mixer_panel.rs`, `ui/effect_picker.rs`, `ui/tape.rs`, `ui/settings.rs`, `ui/help.rs`,
  `ui/tips.rs`, and add `ui/performance.rs` for the PERFORMANCE section/action rows. Add `Performance` fields to
  `PanelState` (`performance: Arc<PerformanceState>`) and the mixer-band focus readback.
- Modify `rust/crates/acid-app/src/persist.rs`: `SAVE_VERSION = 30`, `SavedPerformance`/`SavedBinding`/`SavedInput`/
  `SavedTarget`, v29 migration, sanitize, and legacy `cc_map` read/write handling.
- Modify `rust/crates/acid-app/tests/*` and `rust/crates/acid-app/src/midi/*` tests that import `midi::cc` or inspect
  `SharedState::cc_map`; add `tests/performance_live.rs` for the panel/card flow and `tests/performance.rs` for the map.

## Tests

- `midi::performance` unit tests:
  - `catalogue_labels_are_ascii_and_distinct_and_kinds_cover_every_target`: every `PerformanceTarget` variant has an ASCII
    label and a kind; `EffectFocus::ALL` round-trips index/label; no duplicate labels among selectable targets.
  - `a_cc_moves_the_focused_machine_and_leaves_its_neighbour_alone`: two devices in a bus, focus device 1, CC bound to
    `Knob { device: Focused, knob: Cutoff }`; only device 1's cutoff moves; focus device 2 moves device 2.
  - `channel_scoped_bindings_keep_two_faders_with_one_cc_apart`: two bindings on `CC 7` with channels `Some(0)` and
    `Some(1)` move rack slot 0 and slot 1 volume respectively; a `None`-channel binding moves both only if both bindings
    target it (the legacy duplicate-input case), and a message on channel 2 matches neither.
  - `a_dial_takes_pickup_and_a_map_replacement_resets_it`: parked fader sends no jump until it crosses the value; the
    same CC after `install` waits for pickup again.
  - `waveform_and_pattern_snap_and_track_controls_write_their_atomics`: waveform snaps to a face, pattern zone selects a
    slot, Volume/Pan/Send/GlobalSend/SendPre/Mute update the focused strip, master updates `GlobalMix`.
  - `the_effect_six_control_the_focused_slot_and_eq`: `EffectKnob/EffectSwitch/EffectOn` edit TrackFx0, then after
    `FocusEffect(GlobalFx1)` edit the rack's second slot; `TrackEq`/`GlobalEq` use the three knobs and on and ignore the
    two switches.
  - `buttons_fire_on_the_press_edge_for_cc_and_notes`: CC 127/0 and NoteOn/NoteOff trigger `Play` once, toggle `Mute`
    once, and a NoteOn consumed as `Play` does not reach `notes` or `waiting`.
  - `learn_accepts_cc_for_dials_and_cc_or_note_for_buttons_and_replaces_both_ends`: `learn_start(Dial)` ignores NoteOn,
    captures CC; `learn_start(Trigger)` captures NoteOn; binding a new input/target removes the old binding at that input
    and target and marks the map custom.
  - `v29_maps_migrate_to_explicit_device_targets_and_collapse_tempo_duplicates`: a v29 default state migrates to one
    binding per target plus one tempo, and a v29 state with a learned value keeps that CC; v30 round-trips all target
    variants.
- `midi::route` tests:
  - `note_focus_routes_the_controller_to_the_selected_machine_and_can_be_turned_off`: with a matching `port_match` and
    `note_focus` true, a note reaches only the focused device; toggling false restores the existing filter routing.
  - `an_unmapped_cc_is_ignored_and_button_notes_do_not_leak_into_step_entry`.
- `tests/performance_live.rs` (driving `draw_panel` with real egui frames, using `tests/common/mod.rs`):
  - `learn_a_mixer_fader_and_an_effect_knob_from_the_face`: click `LEARN`, click a mixer strip fader, send a CC; repeat on
    an effect knob; assert the map stores the bindings and the next CC moves the focused track/focused effect only.
  - `the_performance_card_lists_actions_and_teaches_play`: open settings, click the `PLAY` action row, send NoteOn/Off,
    assert the card shows `NOTE 36`, `Play` starts transport through main's request drain, and Escape cancels a listening
    row.
  - `effect_focus_ring_follows_the_band_heading_and_midi_focus_action`: click a band heading picks that focus; a bound
    `FocusEffect` action changes it; the painter ring appears on the focused row (check the palette rect / focus state).
  - `a_port_match_restricts_a_template_map_and_its_keyboard_focus`: with a template port name, messages from another port
    do not fire the map or steal notes; matching port does.
  - `the_settings_card_fits_the_performance_section_at_both_scale_ends`: geometry at 0.65×/1×/1.6×, non-overlap, labels.
- `tests/persist.rs`: version 30 pins, v29 migration (single-device flat state and multi-device rack), v30 map round trip,
  sanitize of duplicate/out-of-range bindings, legacy `cc_map` write/read contract.
- Update `tests/midi`/`tests/renderer`/`tests/keys_live`/`tests/poly_sampler_live`/`tests/fm_live`/`tests/drum_live`/
  `tests/mixer` tests that call `apply_cc`, `cc_map`, `LEARNABLE`, `set_cc` or `SharedState::learn_*` to use the map;
  keep their same behavioural assertions (default focused CCs move the displayed device, unmapped CCs ignored, pickup).
- `ui::help` test: mapping lines still fit `HELP_LINE_MAX` and name every default binding from the map.

## Tasks

1. **Target catalogue and map types.** Add `midi/performance.rs` with `MidiInput`, `DeviceScope`, `EffectFocus`,
   `PerformanceTarget`, `Binding`, `PerformanceMap`; port the catalogue/label/kind tests. Commit.
2. **Shared state and ownership.** Add `PerformanceState` (map `ArcSwap`, pickups, button press state, focus, learn,
   request cells); add it to `BusState`/`Rack`/`PanelState`; remove the old per-device map fields; update `Rack` focus
   syncing and bus publishing. Commit.
3. **Continuous apply and focus.** Implement target resolution for face/track/effect/global/rack continuous controls,
   pickup, snapping and request-free atomics; wire `Router`/`main` and `BusState`; add the focused-device/effect unit
   tests and route tests for CC. Commit.
4. **Buttons, actions and note focus.** Implement press-edge handling for CC/Note buttons, all toggle/trigger targets,
   request cells, `main` draining into the existing transport/selection/panel/pattern paths, and `note_focus` routing;
   add button/action/note-focus tests. Commit.
5. **Learn flow and face/mixer pickers.** Replace `ui::learn`'s `CcTarget` with `PerformanceTarget`; wire `PerformanceState`
   into `learn::choose`/`heard`/`bind`; make face knobs, tempo/pattern/swing/volume, mixer strip controls, effect band
   controls and tape keys pickable while choosing; add focus ring; update `tests/performance_live.rs` and old live tests.
   Commit.
6. **Performance card and help.** Add `ui/performance.rs` and the `PERFORMANCE` section in settings with action rows,
   focus readback and `NOTE FOCUS`; update `ui/help.rs` mapping lines to derive from the active map; add layout tests,
   geometry tests and tips; commit.
7. **Persistence v30 and migration.** Add saved performance types, `SAVE_VERSION = 30`, v29 migration, sanitize, legacy
   field handling, save/load tests; update `persist.rs` version pins and `tests/persist.rs`. Commit.
8. **Full gates and docs-adjacent cleanup.** Run `cargo test --workspace`, clippy and fmt; fix every old test that named
   `midi::cc`; record guide/doc work in plan 02; commit.

## Non-goals

- No audio-path change: the map is read only on the MIDI thread and UI thread; nothing in the mixer/audio callback takes
  a lock or allocates because of it.
- No change to MIDI note-to-device routing when `note_focus` is off (existing rack tests and multi-device channel rigs
  keep their behaviour).
- No per-device drum voice/patch/LFO mapping; those are editing controls, not live performance controls.
- No multi-template simultaneous profiles: one active map with one optional port match; the per-device `InputFilter`
  remains the fallback for notes when note focus is off.

## Progress

- [x] Task 1: target catalogue and map types — `midi/performance.rs` with `MidiInput`, `DeviceScope`, `EffectFocus`, `PerformanceTarget`, `Binding`, `PerformanceMap`; catalogue/label/kind, pickup, channel-scoping, effect/EQ and button tests pass.
- [x] Task 2: rack-owned `PerformanceState` and state removal — `BusState::performance`, `Rack::performance`/`performance_arc`, `SharedState` old `cc_map`/learn/pickup fields removed, `midi/cc.rs` deleted, `Knob::learn_target` returns `PerformanceTarget`.
- [x] Task 3: continuous targets, focus and CC routing — focused device/effect resolution, pickup/reset, waveform/pattern snapping, track/mixer/effect/EQ/master/tempo atomics, `Router` routes CCs through `performance::apply`; route/performance tests green.
- [x] Task 4: buttons, actions and note focus — press-edge CC/Note buttons, exhaustive toggle/trigger targets, request cells drained by `main`, `note_focus` port/device routing and note-focus off fallback; tests in `tests/performance.rs` and `tests/performance_live.rs`.
- [x] Task 5: generalized learn flow and face/mixer pickers — `ui::learn` uses `PerformanceTarget`/`PerformanceState`; tone knobs, volume, tempo, pattern, shuffle, mixer strip controls, effect band controls and tape keys pickable; effect focus ring and focus-on-click/picker; live tests pass.
- [x] Task 6: performance card, help derivation and layout tests — `ui/performance.rs` `PERFORMANCE` section with template chooser first, `NOTE FOCUS`, focus readback, action rows and scrolling; help mapping lines derive from the active map (default used by the static test wrapper); live geometry tests at 0.65×/1×/1.6× pass.
- [x] Task 7: save version 30 and v29 migration — `SavedPerformance`/`SavedBinding`/`SavedInput`/`SavedTarget`, v29 explicit-device migration with tempo collapse and channel carry, v30 legacy `cc_map` cleared, sanitize drops unknown and exact-duplicate bindings plus out-of-range device numbers; v29/v30 persist tests pass and rack documents carry the map.
- [x] Task 8: workspace gates green — `cargo fmt --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `./docs/guide/check.sh` pass.
- [x] Follow-up branch review (fresh `reviewer`): fixed **P1** EQ focus `EffectKnob` now takes pickup from the current band and clamps out-of-range indices (test added); active-map help lines are capped to the card's factory line budget with `+N more bindings` and tested against every shipped template at 0.65×/1×/1.6×; guide/tooltip claims that controllers were per-device were corrected (`02-install`, `12-songs-and-demos`, `18-a-rack-of-devices`, `19-a-devices-card`, `README`, `tips`). **P2** one `LegacySlot` table now emits the factory CCs, default map and v29 migration; each PERFORMANCE row has a matching tooltip (`PerformanceNoteFocus`/`Row`/`Template`/`Clear`); stale learn-map comments removed; `wheel_in` moved into `tests/common/mod.rs`; added v29 flat/direct/RackDocument migration tests, a MIDI-thread `NoteFocus` save/load test, and full F1/MPK/GENERIC row pins. Gates rerun green after the fixes.
- [x] First branch review (fresh subagent `reviewer`, notes it had no shell so inspected the tree, gates rerun here): **P0** APC40 duplicate-target rows lost on save because sanitize dropped duplicate targets — resolved by defining duplicate as the exact `(input, target)` pair (distinct inputs may share a target, as APC40 grid and track-select/clip-stop require); added both-APC40 save/load and `RackDocument` round-trip tests and updated the sanitize test. **P1** help card now builds its MIDI lines from the active map (`help::paint_help_for`, tested with a custom binding); removed the remaining `_` arms on `PerformanceTarget`; added a testable `apply_performance_requests` drain (Play/focus/pattern) and strengthened the template live test; round-trip test now covers every target variant; template tables pinned for nano/MPK/APC/F1; learned-after-template saves `CUSTOM` and reloads; **P2** MIDI `NoteFocus` no longer clones the map on midir's thread (UI publishes/save reads the atomic), removed the stray pattern-dial request, moved `EffectFocus::for_slot`/`for_eq` onto the catalogue, aligned `CUT OFF` with the face and shared `Knob::caption`, dynamic help, updated `Learn` tip and card-row tooltip, derived v29 knobs from `Knob::ALL`, added the SAVE_VERSION 30 doc block and catalogue-index pin test, and migrated pre-v30 rack documents through the v29 map.
