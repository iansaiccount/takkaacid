# Round 1 — the keyboard lock and the automation lock

Two locks on each device let one machine be played live while another is driven by the controller's mapped knobs/CCs.
Today the selected device is the target for both: selecting a cell moves the controller's focused mappings, `NOTE FOCUS`
notes and the computer keyboard with it, so editing or automating one machine pulls your live playing onto it too.

## Goals

- A **keyboard lock** per rack (single target, like solo): while set to a device, every note from an open MIDI port and
  from the computer keyboard plays only that device, whatever cell is selected and whatever `NOTE FOCUS` says.
- An **automation lock** per rack (single target): while set to a device, every performance-map target whose device scope
  is `DeviceScope::Focused` resolves that scope to the locked device instead of the selected one. Explicit `DEV n`
  targets, rack/global targets and selection actions are unchanged; recorded song/clip automation already carries its
  device number and is untouched.
- Both locks appear as two small icon keys next to `S` and `M` in every strip cell and as two keys beneath `SOLO` and
  `MUTE` in every mixer channel strip (`KEY LOCK` and `AUTO LOCK` in the help/tip words; the face draws shapes, not font
  glyphs). Clicking a cell's unlit lock key locks it to that device; clicking another cell's moves the lock there; clicking
  the lit key clears it.
- Both keys are learnable through `LEARN` from the strip and the mixer, using two new `PerformanceTarget` variants
  (`KeyboardLock { device }`, `AutomationLock { device }`). No shipped template gains a binding: every template's
  documented controls are already assigned.
- Locks are live performance state, not saved with the session; removing the locked device or loading a rack/song clears
  the lock that named it.

## Non-goals

- No MIDI CC / controller-channel locking beyond notes: the keyboard lock affects note messages (note on/off) only;
  controllers still follow the performance map and the automation lock.
- No second lock targets, no lock groups, and no lock of rack/global mappings (tempo, master, global effects, transport).
- No new keyboard shortcut for either lock; the face keys and `LEARN` are the entry points.
- No change to recorded song lanes or clip envelopes — they already resolve per device.
- No new shipped controller template bindings, and no migration of existing saved documents beyond accepting v43.

## Design

- **State.** `PerformanceState` (`midi/performance.rs`) gains two lock-free `AtomicUsize` cells, `keyboard_lock` and
  `automation_lock`, sentinel `NO_LOCK = usize::MAX` (the existing `REQ_NONE`), with `Option<usize>` getters/setters.
  `automation_device(&self) -> usize` returns `automation_lock().unwrap_or_else(|| focus_device())` and is the one
  resolution of `FOCUSED` for device-scoped mappings/requests. The MIDI thread reads/writes these atomics directly, like
  `note_focus`; nothing allocates or locks.
- **MIDI note routing.** In `midi/route.rs`, after `midi::performance::apply` and the per-port gate, a set keyboard lock
  takes the note branch before `focuses_port`: the locked device's `Role` must be `PlayAndControl`; its `PORTS`/`CHANNEL`
  filter and `NOTE FOCUS` are bypassed, exactly as the focused-machine path bypasses them. With no keyboard lock the
  existing note-focus and per-device-filter paths are unchanged.
- **Focused mapping resolution.** `resolve_device`, `device_hears`, `is_mapped`, `mapped_detail`, the focused arm of
  `apply_button` (`Solo`), and the learn gate's focused comparison use `automation_device()` in place of `focus_device()`.
  `main.rs`'s `request_device_index` and `arm_number` resolve `DeviceScope::Focused` through
  `rack.performance().automation_device()`. `FocusDevice`/`FocusNext`/`FocusPrev` and the lock targets' own `Focused`
  scope resolve against `focus_device()` (the selected device), so a controller can still select cells and toggle a lock.
- **Locks as learn targets.** `PerformanceTarget::KeyboardLock { device }` and
  `PerformanceTarget::AutomationLock { device }` are `Toggle` targets in the `Mixer` section, resolving like `Solo`:
  `Focused` is the selected device, explicit `Device(n)` that cell's device. `apply_button` toggles the lock for that
  device (clear when it is already that number, else set it), after checking `bus.numbers` holds it. Every written-out
  match over `PerformanceTarget` is extended; no `_` arm. `SavedTarget` gains the two variants and the save version moves
  from 43 to 44 with a version note; v43 documents load with no lock bindings.
- **Computer keyboard.** `play_computer_keys` in `ui/mod.rs` resolves the note target from `PanelState`: the keyboard
  lock's cell in `state.strip.cells` maps to its `Arc<SharedState>` in `state.states`; with no lock (or the locked cell
  missing) it is the selected `shared` as today. When the target is a non-selected device, letter keys, `Z`/`X` and
  record events go only to that device and no step write, roll chord or `Backspace` rest edit happens; the selected
  device's face is untouched. Keys held across a lock/selection change are released on the device they were pressed on
  before the target moves.
- **Face.** Strip cells show `key_locked`/`auto_locked` mirrored from the performance locks; the two lock keys sit left of
  `S`/`M` in the cell and are part of `on_a_key` (a press on one never starts a cell drag). Mixer strips gain one row
  beneath `SOLO`/`MUTE` inside the existing 262 px strip height: the rows above compact by 20 design px (fader becomes
  `26..120`, pan `124..160`, sends `164..198`, `PRE`/`POST` `202..218`, `SOLO`/`MUTE` `222..238`, locks `242..258` at the
  old strip gap of 4 px). Lock keys are painted by one shared shape painter (keyboard icon: a small rounded keycap with
  three key ticks; automation icon: a small frame with a stepped envelope line), lit in the accent colour when active,
  no font glyph. Both strip and mixer keys hover-help through new `tips::Control` entries and teach the explicit
  `Device(cell.number)` target while `LEARN` is active.

## Tasks

### Task 1 — Lock state, removal clearing and MIDI note routing

**Files:**
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/midi/route.rs`
- Modify: `rust/crates/acid-app/src/device.rs`
- Test: `rust/crates/acid-app/tests/performance.rs`, inline `midi/route.rs` tests

**Interfaces:**
- `PerformanceState::{keyboard_lock, set_keyboard_lock, automation_lock, set_automation_lock, automation_device}`
- `Rack::remove` clears both locks when they name the removed device; `Rack::replace_devices_from` clears both locks.
- `Router::on_message_at` routes controller notes only to a set keyboard lock's device (`Role::PlayAndControl` gate).

- [ ] **Step 1:** In `tests/performance.rs` add failing tests: `keyboard_lock_sends_controller_notes_only_to_the_locked_device`
  (two-device rack, lock to device 2's number, select device 1, both `note_focus` states; note lands only on device 2,
  release closes only device 2), `keyboard_lock_overrides_device_filters_but_not_role` (device 2 with a channel/port filter
  that would exclude the message still hears it under the lock; a `ControlOnly` device hears no note even when locked),
  and `removing_a_device_clears_its_locks` (`Rack::remove` clears matching `keyboard_lock`/`automation_lock`).
- [ ] **Step 2:** Run `cargo test -p acid-app --test performance keyboard_lock` and confirm the tests fail to compile /
  fail on the missing API.
- [ ] **Step 3:** Add the two atomics, getters/setters and `automation_device`; clear locks in `Rack::remove` and
  `replace_devices_from`; add the keyboard-lock branch in `route.rs` ahead of the focused note branch.
- [ ] **Step 4:** Run the new tests and the existing `tests/performance.rs` suite; expect PASS.
- [ ] **Step 5:** Commit.

### Task 2 — The automation lock redirects focused device mappings

**Files:**
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/performance.rs`, `main.rs` unit tests

**Interfaces:**
- `FOCUSED` resolution in `resolve_device`, `device_hears`, `is_mapped`, `mapped_detail`, `apply_button`'s `Solo` arm,
  and the learn gate's device comparison uses `state.automation_device()`.
- `main::request_device_index` and the `arm_number` closure resolve `DeviceScope::Focused` to
  `rack.performance().automation_device()`; `FocusDevice`/`FocusNext`/`FocusPrev` still use `focus_device()`.
- Lock targets' own `Focused` scope will resolve to `focus_device()` (implemented with Task 3).

- [ ] **Step 1:** Add failing tests in `tests/performance.rs`: `automation_lock_sends_focused_ccs_to_the_locked_device`
  (select device 1, lock automation to device 2; focused CC 74 moves device 2's cutoff and leaves device 1's alone),
  `automation_lock_keeps_explicit_and_global_mappings_on_their_targets` (an explicit `Device(device1)` binding still
  moves device 1; tempo/master still global), `automation_lock_covers_focused_mixer_and_track_effect_controls` (focused
  mute/solo and a track-effect focused mapping follow device 2), and
  `mapping_hints_resolve_focused_bindings_to_the_locked_device` (`is_mapped`/`mapped_detail` match an explicit target on
  the locked device and not on the selected one). Add a `main.rs` unit test
  `automation_lock_redirects_focused_requests_to_the_locked_device` driving `apply_performance_requests` with a focused
  reverse/arm request.
- [ ] **Step 2:** Run those tests and confirm they fail (focused mapping still lands on the selected device).
- [ ] **Step 3:** Thread `automation_device()` through the resolution sites listed above; keep selection actions on
  `focus_device()`; make `main.rs` resolve focused device requests through the rack's performance state and validate the
  number exists in the rack.
- [ ] **Step 4:** Run `tests/performance.rs` plus `cargo test -p acid-app --bin takka-acid`; expect PASS.
- [ ] **Step 5:** Commit.

### Task 3 — Learnable lock targets and save version 44

**Files:**
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/performance.rs`, `rust/crates/acid-app/tests/persist.rs`

**Interfaces:**
- `PerformanceTarget::{KeyboardLock { device: DeviceScope }, AutomationLock { device: DeviceScope }}` with labels
  `"KEY LOCK"` / `"AUTO LOCK"`, `section() == MappingSection::Mixer`, `kind() == TargetKind::Toggle`,
  `takes_pickup() == false`, `device_scope() == Some(device)`.
- `apply_button` toggles the lock for the target's device (its `Focused` scope uses `state.focus_device()`; an explicit
  `Device(number)` uses `number`; require `bus.numbers.contains(&number)`).
- `SavedTarget::{KeyboardLock { device }, AutomationLock { device }}` with strings `"KeyboardLock"` /
  `"AutomationLock"`, saved/live conversions, `SAVE_VERSION = 44` and a version note.

- [ ] **Step 1:** Add failing tests in `tests/performance.rs`:
  `a_learned_keyboard_lock_binding_toggles_the_lock_for_its_device` (bind a button to explicit `KeyboardLock` on device 2,
  press toggles `keyboard_lock == Some(number)`, second press clears),
  `a_focused_lock_target_toggles_the_selected_device_even_with_automation_locked` (automation lock on device 2, a
  `Focused` `AutomationLock` binding toggles device 1's lock and leaves device 2's lock alone). In `tests/persist.rs`
  update the version pin and add `the_lock_targets_round_trip_through_the_save_file` plus acceptance of a v43 document.
- [ ] **Step 2:** Run the new tests and confirm failure.
- [ ] **Step 3:** Add the target variants across every written-out match in `performance.rs` (section, kind, pickup,
  scope, label/mapping label, `concrete_target`, dial/selector/button apply paths, `target_current`), implement
  `apply_button`, add `SavedTarget` variants + conversions + `SAVE_VERSION = 44` note, and bump persist test pins. No
  template bindings are added; record that ruling in `## Progress`.
- [ ] **Step 4:** Run `cargo test -p acid-app --test performance --test persist`; expect PASS.
- [ ] **Step 5:** Commit.

### Task 4 — Strip keys, mixer keys, tips and requests

**Files:**
- Create: `rust/crates/acid-app/src/ui/locks.rs` (or a shared painter in an existing UI module)
- Modify: `rust/crates/acid-app/src/device.rs` (`Request` variants + `Rack::{toggle_keyboard_lock, toggle_automation_lock}`)
- Modify: `rust/crates/acid-app/src/ui/strip.rs`, `rust/crates/acid-app/src/ui/mixer_panel.rs`,
  `rust/crates/acid-app/src/ui/tips.rs`, `rust/crates/acid-app/src/ui/help.rs`, `rust/crates/acid-app/src/main.rs`
- Test: `tests/devices_live.rs`, `tests/mixer_live.rs`, `tests/learn_live.rs`, `tests/learn_highlight_live.rs`,
  `tests/help_live.rs`, inline geometry tests in `strip.rs` and `mixer_panel.rs`

**Interfaces:**
- `device::Request::{ToggleKeyboardLock(usize), ToggleAutomationLock(usize)}`; `main::apply_device_request` calls
  `rack.toggle_keyboard_lock(index)` / `rack.toggle_automation_lock(index)`.
- `StripCell` gains `key_locked: bool`, `auto_locked: bool`, filled by `main::fill_mirrors` from
  `performance.keyboard_lock()` / `automation_lock()`.
- `strip::{key_lock_rect, auto_lock_rect}`; `on_a_key` includes both; `name_rect`/`lamp_rect` clear them.
- `mixer_panel::StripRects` gains `key_lock: Rect`, `auto_lock: Rect`; rows are the compacted table in **Design**.
- `tips::Control::{DeviceKeyLock, DeviceAutoLock, MixKeyLock, MixAutoLock}` with hover title/what.
- Learn mode clicks call `learn::pick` with `KeyboardLock { device: Device(cell.number) }` /
  `AutomationLock { device: Device(cell.number) }`; normal clicks set the request, never toggle under learn.

- [ ] **Step 1:** Add failing geometry tests (strip: `key_lock`/`auto_lock` sit left of `solo`, do not overlap `solo`,
  `mute`, `lamp` or the name at 0.65x/1.0x/1.6x and 1..4 devices; `on_a_key` true on both; mixer: new row inside the
  strip, no overlaps, band still below). Add failing live tests in `devices_live.rs` and `mixer_live.rs` clicking the
  drawn lock keys (via the new rect helpers) asserts the `Request` and that no selection/drag is triggered; a learn-mode
  click records the matching `Listening(target)`; `help_live.rs` expects the updated strip/mixer help lines.
- [ ] **Step 2:** Run those tests and confirm they fail.
- [ ] **Step 3:** Implement requests/rack toggles, mirrors, geometry, shared icon painter, tips, help text and learn
  picks in both surfaces.
- [ ] **Step 4:** Run the geometry tests and `tests/devices_live.rs`, `tests/mixer_live.rs`, `tests/learn_live.rs`,
  `tests/learn_highlight_live.rs`, `tests/help_live.rs`; expect PASS.
- [ ] **Step 5:** Commit.

### Task 5 — The computer keyboard plays the keyboard-locked device

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (and `ui/face.rs` if the signature changes)
- Test: `rust/crates/acid-app/tests/keys_live.rs`

**Interfaces:**
- `play_computer_keys` resolves its target `SharedState` (and target kind) from `state.performance.keyboard_lock()` via
  `state.strip.cells` → `state.states`; falls back to the selected `shared` when unset or missing.
- With a non-selected lock target: letter keys, `Z`/`X` and record events act on the target state only; no step write,
  roll entry or `Backspace` rest edit. Keys held across a lock/selection change release on the device they were pressed
  on.

- [ ] **Step 1:** Add failing tests in `tests/keys_live.rs`:
  `the_keyboard_lock_plays_its_device_while_another_is_selected` (two `SharedState`s wired into `panel.states` and two
  strip cells, lock the second, select the first; `Key::A` press opens the second's gate at 33 Hz and leaves the first's
  empty; release clears the second),
  `a_locked_note_key_does_not_write_the_selected_devices_step` (selected device in `STEP` mode, lock on the other;
  pressing `A` leaves the selected pattern unchanged), and
  `changing_the_keyboard_lock_while_a_key_is_held_releases_the_old_device` (press on a locked device, move the lock,
  release/next frame leaves no note on either device).
- [ ] **Step 2:** Run those tests and confirm they fail.
- [ ] **Step 3:** Implement target resolution, selected-vs-locked editing guard, and held-key release on target change in
  `ui/mod.rs`.
- [ ] **Step 4:** Run `cargo test -p acid-app --test keys_live --test keys --test step_mode_live`; expect PASS.
- [ ] **Step 5:** Commit.

### Task 6 — The guide and the pins

**Files:**
- Modify: `docs/guide/src/18-a-rack-of-devices.md`, `24-the-mixer.md`, `14-midi.md`, `29-performance-templates.md`,
  `15-keyboard.md`, `20-reference.md` (if its strip/key table lists the strip keys)
- Modify: `docs/guide/check.sh`
- Test: `./docs/guide/check.sh`

- [ ] **Step 1:** Update the pages: the strip's two new icon keys (`KEY LOCK`, `AUTO LOCK`) and what each pins; the
  mixer's two new keys under `SOLO`/`MUTE`; both are learnable through `LEARN` and not saved; the keyboard lock follows
  controller and computer-keyboard notes, overrides `NOTE FOCUS` and device filters (not `CTRL ONLY`), and laptop keys
  only audition when the locked device is not on the panel; the automation lock redirects `FOCUSED` mappings while
  explicit `DEV n` and rack/global targets stay; removing the device or loading clears the lock.
- [ ] **Step 2:** Add `check.sh` pins for the exact new sentences (e.g. the `KEY LOCK`/`AUTO LOCK` words and the
  "`FOCUSED` mappings follow the lock, explicit and rack targets do not" claim) and a `gone` guard for any retired claim.
- [ ] **Step 3:** Run `./docs/guide/check.sh`; expect PASS.
- [ ] **Step 4:** Commit.

### Task 7 — Screenshots, all gates and the graph

**Files:**
- Modify: `docs/guide/src/img/README.md` and the retaken `docs/guide/src/img/*.png` files that show the strip or mixer
  (including `strip.png`, `mixer.png`, `help-card.png`, and every other row whose state shows the strip above the panel
  or the mixer strips)
- Test: all gates

- [ ] **Step 1:** Retake each affected picture using its row's recorded state and command in `img/README.md`, checking
  `getdisplaygeometry` (`2000 1400`) and `getwindowgeometry` (`1960x1340`) before grabbing, with a fresh
  `TAKKA_ACID_DATA_DIR`; record the retake in each row; kill the app and any `Xvfb` started for it and verify with
  `pgrep`.
- [ ] **Step 2:** Run `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check` and `./docs/guide/check.sh`; expect all green.
- [ ] **Step 3:** Run `graphify update .` at the repo root.
- [ ] **Step 4:** Commit.

## Review Focus

- **Held laptop keys across a lock change:** pressing a key on a keyboard-locked device and toggling the lock or
  selection must not wedge the note on the old device or write the next press into the wrong device's step.
- **Explicit vs focused under the automation lock:** a mapping naming an explicit device, a rack target and a selection
  action must not be redirected by the automation lock; only `FOCUSED` device-scoped targets are.
- **Device removal and load:** removing or replacing the locked device must clear the lock in the same step, so notes
  never vanish into a number the rack no longer holds.
- **A lock target's own scope:** a `Focused` `KeyboardLock`/`AutomationLock` binding toggles the selected device even
  while an automation lock is active; it must not resolve through the automation lock and clear itself.
- **The face at every scale:** the two new strip keys and the mixer row must not overlap the name, lamp, `S`/`M`,
  neighbours or the effects band at 0.65x, 1.0x and 1.6x and four devices, and a `LEARN` click must pick rather than
  toggle.

## Progress

- **Planning — done.** Scope confirmed with the player: controller/knob automation (`FOCUSED` mappings, option A), both
  tests learnable via `LEARN`, plus the mixer strip keys beneath `SOLO`/`MUTE`. Rulings: locks are single-target live
  performance state (not saved); keyboard lock overrides `NOTE FOCUS`/device filters except `Role::ControlOnly`; no
  shipped template bindings since every template's documented controls are fully assigned; adding `SavedTarget` variants
  bumps `SAVE_VERSION` 43 → 44.
- **Task 1 — done.** `PerformanceState` gains `keyboard_lock`/`automation_lock` (`AtomicUsize`, sentinel is the existing `REQ_NONE`; no second `NO_LOCK` constant), `keyboard_lock`/`set_keyboard_lock`/`automation_lock`/`set_automation_lock`, and `automation_device()` (Task 2 is its first caller). `Rack::remove` clears a lock naming the removed device; `Rack::replace_devices_from` clears both. `Router::on_message_at` resolves a note target as keyboard lock → `focuses_port` → per-device filters, so a lock bypasses `NOTE FOCUS` and the device's `PORTS`/`CHANNEL` filter but still requires `Role::PlayAndControl`; a lock naming a device the bus no longer holds plays nothing rather than falling back. Tests: `tests/performance.rs` — `keyboard_lock_sends_controller_notes_only_to_the_locked_device`, `keyboard_lock_overrides_device_filters_but_not_role`, `removing_a_device_clears_its_locks`; inline `midi/route.rs` — `a_keyboard_lock_routes_notes_only_to_its_device_and_the_role_still_gates`. Ran `cargo test -p acid-app --test performance` (34 passed), `cargo test -p acid-app --lib` (454 passed), `cargo test -p acid-app --test rack --test persist` (38 + 156 passed), `cargo clippy -p acid-app --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean). No guide change yet — Task 6. Ruling: the lock sentinel reuses `REQ_NONE` rather than a duplicate `NO_LOCK` constant, since the plan calls it the existing sentinel. Code commit `b00532a` (this Progress line in the following commit).
- **Task 2 — done.** `FOCUSED` resolution now goes through `automation_device()` in `resolve_device`, `device_hears`, `is_mapped`, `mapped_detail`, `apply_button`'s `Solo` arm, and the learn gate's device comparison; `main::request_device_index` and the `arm_number` closure resolve `DeviceScope::Focused` through `rack.performance().automation_device()` and check the number exists in the rack. `FocusDevice`/`FocusNext`/`FocusPrev` and `scope_is_focused` stay on `focus_device()` (the latter was not in the plan's list and explicit `DEV n` bindings keep their own gate rules). Tests: `tests/performance.rs` — `automation_lock_sends_focused_ccs_to_the_locked_device`, `automation_lock_keeps_explicit_and_global_mappings_on_their_targets` (passes pre-change too; guards the ruling), `automation_lock_covers_focused_mixer_and_track_effect_controls`, `mapping_hints_resolve_focused_bindings_to_the_locked_device`; `main.rs` unit — `automation_lock_redirects_focused_requests_to_the_locked_device`. Ran `cargo test -p acid-app --test performance` (38 passed), `cargo test -p acid-app --bin takka-acid` (20 passed), `cargo test -p acid-app --lib` (454 passed), `cargo clippy -p acid-app --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean). Guide change is Task 6. Code commit `76b26f2` (this Progress line in the following commit).
- **Task 3 — done.** `PerformanceTarget::{KeyboardLock, AutomationLock}` added: `scoped("KEY LOCK"/"AUTO LOCK", device)` labels (`DEV 2 KEY LOCK` for an explicit device, like `SOLO`/`MUTE`), `section() == Mixer`, `kind() == Toggle`, no pickup, `device_scope() == Some(device)`; added across every written-out match in `midi/performance.rs` (`concrete_target`, selector/dial fallthroughs, `target_current`, `apply_button`) and `device::place_on_device` for exhaustiveness. `apply_button` resolves the target's own `Focused` scope through `focus_device()` (never `automation_device()`, so a focused lock toggle cannot read the lock it is changing and clear itself), explicit `Device(n)` through `n`, requires `bus.numbers.contains(&n)`, and toggles (clear when the lock already names that device, else set). `SavedTarget::{KeyboardLock, AutomationLock}` with `"KeyboardLock"`/`"AutomationLock"` strings and saved/live conversions; `SAVE_VERSION` 43 → 44 with a version note (a v43 document opens with no lock bindings). No shipped template bindings added, as ruled: every template's documented controls are already assigned. Tests: `tests/performance.rs` — `a_learned_keyboard_lock_binding_toggles_the_lock_for_its_device` (explicit device toggle/clear, focused binding naming a missing device sets nothing), `a_focused_lock_target_toggles_the_selected_device_even_with_automation_locked` (focused `AutomationLock`/`KeyboardLock` act on the selected device while the automation lock sits on another), `lock_targets_are_learnable_mixer_toggles`; lock targets also added to `mapping_targets_are_grouped_into_the_four_browser_sections` and the inline catalogue test in `performance.rs`. `tests/persist.rs` — version pin renamed `the_save_version_is_pinned_at_forty_four`, `the_lock_targets_round_trip_through_the_save_file`, `a_v43_document_opens_with_no_lock_bindings`. Ran `cargo test -p acid-app --test performance` (41 passed), `cargo test -p acid-app --test persist` (158 passed), `cargo test -p acid-app --lib` (454 passed), `cargo test -p acid-app --test performance_live --test mapping_card_live --test templates --test learn_live` (all passed), `cargo clippy -p acid-app --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean). Ruling: `is_mapped`/`mapped_detail` still compare focused scopes through `concrete_target` with the automation device (Task 2's rule) rather than special-casing lock targets; a focused lock binding is reported against the locked device, while its press still acts on the selected one. Guide change is Task 6. Code commit `bf8d71d` (this Progress line in the following commit).
- **Task 4 — done.** Added `ui/locks.rs` (`LockIcon::{Keyboard, Automation}`, shared `paint_lock_key`: rounded keycap with three key ticks / framed stepped envelope; accent outline and icon when lit; no font glyph). `device::Request::{ToggleKeyboardLock, ToggleAutomationLock}` drain in `main::apply_device_request` through new `Rack::{toggle_keyboard_lock, toggle_automation_lock}` (set when another/none, clear when already naming the device); `StripCell` gains `key_locked`/`auto_locked`, filled by `main::fill_mirrors` from `performance.keyboard_lock()`/`automation_lock()`. Strip: `key_lock_rect`/`auto_lock_rect` sit left of `SOLO` (KEY then AUTO), `on_a_key` includes both, `lamp_rect` clears them and `name_rect` clears the lamp; both keys hover-help, wear learn outlines, `learn::pick` with `KeyboardLock`/`AutomationLock { device: Device(cell.number) }` while learning (no toggle), and set the request normally. Mixer: `StripRects` gains `key_lock`/`auto_lock`; rows compacted to the Design table (fader `26..120`, pan `124..160`, sends `164..198`, PRE/POST `202..218`, SOLO/MUTE `222..238`, locks `242..258`, band unchanged below); keys paint through the same shared painter, hover-help, highlight/pick the explicit device target, and set the request normally. `tips::Control::{DeviceKeyLock, DeviceAutoLock, MixKeyLock, MixAutoLock}` added (titles `KEY LOCK`/`AUTO LOCK` and `MIX KEY LOCK`/`MIX AUTO LOCK`); `help.rs` strip/mixer lines now name both locks. Rulings: strip lock keys are half the width of `S`/`M` so the two icon keys together take the width of one lettered key — this keeps the cell centre and the 4-device name readable, and old 3-device drag tests off the keys (a full-width pair made the cell centre a lock key, which a live drag test caught). The mixer's name row stays at `6..22` (the Design table starts at the fader); its gap to the fader is the old 4 px and nothing overlaps. Tests: inline `strip.rs` lock-key geometry at 0.65x/1.0x/1.6x and 1..4 devices plus `on_a_key`; inline `mixer_panel.rs` row table/inside-strip/no-overlap/band-below geometry; `device.rs` rack toggle set/move/clear/out-of-range; `devices_live.rs` `the_lock_keys_ask_to_toggle_that_cells_lock_and_are_learnable`, `the_lock_keys_light_in_the_accent_colour_when_that_cell_is_locked`, `a_drag_that_starts_on_a_lock_key_moves_nothing`, tooltip bounds extended; `mixer_live.rs` `the_lock_keys_toggle_that_strips_locks_and_are_learnable`, strip tooltip list extended; `learn_highlight_live.rs` `the_lock_keys_wear_the_mapped_cue_when_bound_and_the_pick_cue_otherwise`; `help_live.rs` pinned the updated strip/mixer lines; all `StripCell` test literals updated with the two mirror fields. Ran inline geometry/toggle lib tests (2 + 1 passed), `cargo test -p acid-app --test devices_live --test mixer_live --test learn_live --test learn_highlight_live --test help_live` (28 + 64 + 8 + 9 + 3 passed), also `--test performance_live --test performance_complete_live --test tips_live --test device_card_live` (7 + 8 + 6 + 44 passed), `cargo clippy -p acid-app --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean). Guide change is Task 6. Code commit `53a3954` (this Progress line in the following commit).
- **Task 5 — done.** `ui/mod.rs`: `play_computer_keys` resolves its target (`SharedState`, kind and stable number) through `keyboard_target` from `state.performance.keyboard_lock()` via `state.strip.cells` → `state.states`, falling back to the selected `shared` and kind when the lock is unset, names the selected device, or its cell/state is missing. With a non-selected lock target `editing` is forced off, so letter keys audition on the target only, Z/X, notes and record events go to the target, and the selected device sees no step write, roll entry, `Backspace` rest edit or `placed` change. Added transient `PanelState::held_keys: Vec<HeldKey>` (key, device number, note or `None` for an edit) and `settle_held_keys`: any key whose device is no longer the target is let go on the device it was pressed on before the frame reads new input, and lost focus/release sweeps let go per device too; `placed` entries on the old editor are dropped without walking. `ui/face.rs`: `computer_keys` resolves the locked target's kind (a locked acid plays while a drum face is selected; a locked drum answers none and lets held keys go). Tests: `tests/keys_live.rs` — `the_keyboard_lock_plays_its_device_while_another_is_selected`, `a_locked_note_key_does_not_write_the_selected_devices_step`, `changing_the_keyboard_lock_while_a_key_is_held_releases_the_old_device`, plus `changing_the_selection_while_a_key_is_held_releases_the_old_device` covering the selection half of the ruling. Ran `cargo test -p acid-app --test keys_live --test keys --test step_mode_live` (9 + 7 + 18 passed), affected live `--test poly_sampler_live --test drum_live --test device_card_live --test shortcuts_live --test record_live` (44 + 38 + 44 + 12 + 8 passed), `cargo clippy -p acid-app --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean). Ruling: releases and lock/selection-change flushes look the pressed device up by its stable number in the strip mirror, falling back to the selected `shared` for single-device panels, so a removed device releases nothing rather than hitting its neighbour. Guide change is Task 6. Code commit `155df62` (this Progress line in the following commit).
- **Task 6 — done.** Guide pages updated: `18-a-rack-of-devices.md` (strip bullets, drag keys, new `## Two locks` section, restart/recall clearing, hover help), `24-the-mixer.md` (strip bullets, `### The two lock keys`, not-saved line, learnable-controls list), `14-midi.md` (what each device hears, `LEARN` targets, mapping-browser mixer section), `29-performance-templates.md` (port matching, `NOTE FOCUS`, focus and scope, mixer-strip targets, setup step), `15-keyboard.md` (locked target, off-panel audition-only, held-key release, editor caveat), `20-reference.md` (mixer/strip gesture tables, learnable-controls paragraph, focused-target resolution, strip/mixer word lists); also `04-the-face.md` (strip cell now names the lock keys) and `12-songs-and-demos.md` (locks are not saved). `docs/guide/check.sh` gained a dedicated lock pin block (flattened positive pins: `KEY LOCK`, `AUTO LOCK`, keyboard-lock tip, live-state wording, notes/every port, "`FOCUSED` mappings follow the lock, explicit and rack targets do not", `PORTS` override, audition-only, no shipped template) and `gone` guards for the retired absolute focused-target claim and the old strip/mixer control lists. Ran `./docs/guide/check.sh` from the repo root: `guide: ok`. No Rust files touched, so no `cargo fmt --check` or cargo suite was needed. Ruling: `04-the-face.md` and `12-songs-and-demos.md` were edited as contradiction checks even though not in the Task 6 file list, since each described the strip or the save contract. Code/docs commit `c2379db` (this Progress line in the following commit).
- **Task 7 — done.** Retook 28 guide pictures on one fresh `Xvfb :310 -screen 0 2000x1400x24` (`getdisplaygeometry` `2000 1400` and window `1960x1340` checked before every grab, pointer parked at 1990,1390, fresh `/tmp/takka-guide-46-*` data directory per session): every image showing the strip or the mixer strips, plus `strip.png`, `mixer.png` and `help-card.png` — `first-sound`, `running`, `help-card`, `device-card`, `theme-list`, `picker`, `clipboard-notice`, `two-devices`, `strip` (second `-crop 1960x76+0+24 +repage` grab), `drum-face`, `sampler-face`, `sampler-card`, `sampler-edit`, `poly-face`, `poly-roll`, `fm-face`, `fm-card`, `juno-face`, `tx81z-face`, `mixer`, `effect-picker`, `sidechain-card`, `amp-face`, `amp-face-page2`, `compressor-face`, `compressor-face-page2`, `vocoder-face`, `vocoder-face-page2`. Each retake is appended to its row in `docs/guide/src/img/README.md` with its command and data directory, and a phase-46 session bullet records the batch; the picker row's state text now names all seven kinds. The retakes also refreshed pictures that predated the `WAVE` selector (device/theme/two-device/picker/clipboard), the patch card's headphone key and the seven-kind picker. Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` printed `guide: ok`. `graphify update .` ran with no topology changes. Killed `Xvfb :310` and the debug app; `pgrep` showed no `takka-acid` or `Xvfb` process of the session remained (the human's release instance was left alone; it had exited before the final check). Code/picture commit `cf37539` (this Progress line in the following commit).
- **Review — done (first pass).** A fresh read-only reviewer on the strong tier read the branch at HEAD against the plan and found one P2 nit: the per-image state cells for `strip.png` and `mixer.png` (and the other retaken mixer rows that enumerate `SOLO OFF`/`MUTE OFF`) omitted the new lock keys. Fixed the state descriptions in `docs/guide/src/img/README.md` for `strip.png`, `mixer.png`, `effect-picker.png` and `sidechain-card.png`; `./docs/guide/check.sh` re-ran `guide: ok`; no code changed. Fix commit `be8dced` (this Progress line in the following commit).
- **Review — second pass (with the full branch diff) — done.** A second fresh read-only reviewer on the strong tier read the plan, `.superpowers/phase46-review.diff` (the actual `main...HEAD` diff) and source at HEAD. It found one P1: the learn-capture gate for an explicit device had been changed to `automation_device()`, so an explicit `DEV n` learn could bypass its `PORTS`/`CHANNEL` filter while the automation lock named `n`, even though `scope_is_focused` keeps explicit apply on `focus_device()`; fixed `number == state.focus_device()` and added `explicit_device_learn_does_not_follow_the_automation_lock` in `tests/performance.rs`. Its P2 nit — a focused lock binding is reported by `is_mapped`/`mapped_detail` against the automation-locked cell while its press acts on the selected cell — stands with the Task 3 ruling (face/mixer picks teach explicit targets and no template maps locks). Full gates re-run after the fix: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` `guide: ok`. Fix commit `54115c2` (this Progress line in the following commit).
- **Review — follow-up fixes — done.** Resolved the remaining P2: `is_mapped`/`mapped_detail` now pass both the selected device and the automation device into `concrete_target`, which resolves `KeyboardLock`/`AutomationLock`'s own `Focused` scope through the selected device (matching `apply_button`) while other focused scopes still follow the automation lock; added `mapping_hints_resolve_focused_lock_bindings_to_the_selected_device`. Also cleared the pi-lens findings in the two changed files: replaced the three `expect()` calls in `midi/performance.rs` (`Focus::index` now falls back with `unwrap_or_default`; `bind_capture` and `retarget` use `if let`) and replaced test `unwrap`/`expect` calls with `must`, `must_some` and `install_template` helpers. Full gates re-run: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` `guide: ok`. Fix commit `acf028e` (this Progress line in the following commit).
