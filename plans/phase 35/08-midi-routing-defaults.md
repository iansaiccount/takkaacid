# 35.08 — MIDI input routing defaults and selected-device takeover

**Spec:** [`docs/superpowers/specs/2026-12-19-midi-routing-defaults-design.md`](../../docs/superpowers/specs/2026-12-19-midi-routing-defaults-design.md)

## What is wrong today

A machine added with `+` starts silent (`Device::on` sets `InputFilter::silent()`), and the Phase 33
routing gate (`target_passes_gate` / learn `gate_ok`) checks the target machine's `PORTS`/`CHANNEL` even
when that machine is the selected one. `NOTE FOCUS` notes bypass the device filter, so an E‑MU Xboard
template on a selected machine with an empty `PORTS` list plays keys but its knobs and learn capture do
nothing.

## Design

- **Default all inputs.** `Device::on` no longer overrides `adopted`'s `InputFilter::everything()`; a new
  machine hears every open port on any channel. `InputFilter::silent()` stays as the explicit no-ports
  filter. Bump `SAVE_VERSION` to 37; a shared upgrade helper turns `Ports::Named([])` into `Ports::All`
  for version < 37 devices in `SavedState::upgraded` and `load_rack`. A version 37 file with an explicit
  empty list stays silent.
- **Selected-device exemption.** `scope_is_focused(state, scope)` is true for `DeviceScope::Focused` and
  for `Device(n)` where `n == state.focus_device()`. `target_passes_gate` allows a focused target
  unconditionally; an unselected explicit device still calls `device_hears`. Learn capture's `gate_ok`
  matches: `REQ_NONE` and `REQ_FOCUSED` / the selected device pass, an unselected device number still
  calls `device_hears`.
- **Docs.** Guide 14, 19, 29 describe the all-inputs default and the selected-machine takeover; `check.sh`
  pins the new facts and guards the old "starts with no ports ticked" / "Template bindings still follow
  the selected machine's PORTS/CHANNEL gate" wording.

## Tests

- `route.rs` / `device.rs`: a new device defaults to `InputFilter::everything`; `silent()` still blocks.
- `persist.rs`: v36 empty `PORTS` upgrades to `Ports::All` (session and rack); v36 named ports survive;
  v37 explicit empty stays silent; `SAVE_VERSION` pin updates to 37 in `persist.rs`/`clip_automation.rs`.
- `performance.rs`: selected device with silent/restricted `PORTS` gets its focused template knob and
  learn capture; explicit target to an unselected device still obeys its `PORTS`/`CHANNEL`; update the
  Phase 33 gate tests to the new rule.
- `performance_live.rs`: an E‑MU template drives the focused machine when its ports are empty.
- Full workspace, clippy, fmt and `./docs/guide/check.sh`.

## Tasks

1. Change the default and persistence migration; update the routing gate/learn capture and tests; update
   guide/check.sh/phase 00; run full gates and commit.

## Non-goals

- No change to `NOTE FOCUS`, ordinary note routing when off, rack/global targets, `ROLE`, mapping card or
  saved fields; no ALSA client-number normalisation in saved port names.

## Progress

- [x] Task 1: MIDI input routing defaults and selected-device takeover — done. `Device::on` keeps `everything()` so a new machine hears every port; `SAVE_VERSION` is 37 and `upgrade_midi_inputs` turns version < 37 empty `PORTS` into `Ports::All` in `SavedState::upgraded` and `load_rack` (a version 37 explicit empty list stays silent). `scope_is_focused` lets `target_passes_gate` and learn capture bypass the selected machine's `PORTS`/`CHANNEL`, while unselected explicit targets and learn still call `device_hears`. Tests: `a_template_knob_targets_the_selected_machine_without_its_ports`, `learn_capture_on_the_selected_machine_ignores_its_ports_and_unselected_still_obeys_them`, updated Phase 33 gate tests, `a_v36_device_with_an_empty_port_list_upgrades_to_all_ports`, `a_v36_rack_document_upgrades_its_empty_ports_to_all`, `the_bus_carries_the_route_beside_the_slot`, updated `SAVE_VERSION` pins; guide 14/19/29, `check.sh` pins/guards and phase 00 updated. Full gates green (`/tmp/gates-08b.log`, `/tmp/clippy-08.log`, FMT_OK, GUIDE_OK). Ruling: saved device 7's explicit old ALSA port name (`28:0`) is left as-is (non-goal); the migration only replaces the old empty-port default, and explicit non-empty port lists are preserved.
- Full-branch review: added live coverage in `performance_live::the_template_card_applies_a_template_and_marks_the_name` (focused machine's ports silent before the CC sweep); extended the v37 explicit-empty test to build the `Rack` and assert the device stays silent; updated guide 29's MkII note to `ALL PORTS`. Full gates green after fixes.
