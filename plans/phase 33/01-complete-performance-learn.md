# 33.01 — Complete performance MIDI learn, mapping card, sticky learn and Shift shortcuts

**Status: READY FOR IMPLEMENTATION.** Routing, target scope, drum semantics, selector behaviour,
mapping-card editing, sticky session rules and shortcut keys are all decided below. No code has been
written yet.

## What is wrong today

- `LEARN` highlights and accepts picks only for the acid's seven tone knobs, its `SHUFFLE`, the top
  `VOLUME`, `TEMPO`, `PATTERN`, the deck's `PLAY`/`PAUSE`/`STOP`/`PANIC`, and the settings card's
  performance rows. Sampler/FM tone dials share the generic `Knob` targets but never highlight or
  accept picks.
- The sampler, FM and drum faces have almost no learn targets. The drum face has only `SHUFFLE`; its
  seven selected-voice dials, filter key, `HIT`, voice selection and voice mute have no target at all.
  LFO controls, `ZONE`, `ALGO` and the octave keys have no target.
- The mixer's strip controls and effect band's knobs/switches/`ON` have hidden pick rectangles only
  while `LEARN` is already in `Choosing`, but never draw the learn highlight, and every strip pick
  targets `DeviceScope::Focused` regardless of the strip clicked. Picking strip 2's `PAN` while strip
  1 is selected teaches strip 1's `PAN`.
- Existing action targets for `STEP`, `ROLL`, `MIX`, `REVERSE` and `TRANS +/-` are not wired to their
  face keys, and device selection on the strip has no learn pick/highlight.
- The performance map ignores the device card's per-machine `PORTS` / `CHANNEL` filters; those
  filters currently gate ordinary MIDI notes only. The map also has its own template `port_match`
  which survives `bind`, so learning from a different port can create a dead binding.
- Two bindings can overlap when one is channel-agnostic (`channel: None`, as templates use) and one
  is channel-specific (`Some(0)`, as learn records). Both then match the same message.
- `MAX_BINDINGS` is 64. A full surface across four machines, mixer strips, effects and drum targets
  can exceed that.
- `LEARN` is one-shot: after one binding it returns to `Idle`, so every control needs a separate
  `LEARN` press. There is no mapping browser card: the settings `PERFORMANCE` section lists only
  action rows, and the help card lists only a capped summary.
- `CLEAR`, `RANDOM`, `GRID`, `REVERSE`, `STEP`, `ROLL`, `MIX`, `BANKS`, `LEARN` and `SAVE` have no
  Shift/Ctrl face shortcuts, and holding Shift does not reveal shortcut letters on their buttons.
- Selected drum voice is panel view state only (`PanelState::drum.selected`), not published per drum
  machine, so a channel-routed unselected drum machine cannot know which voice its controller targets.
- The MIDI thread cannot clone a kit or pattern, and the LFO setters rewrite a whole five-field
  `Setting` from a stale snapshot, so simply adding targets would introduce allocation/races.

## Design

### Routing and device filters (accepted)

The model follows Ableton's split between direct/locked mappings and selected-device controls,
plus per-machine `PORTS` gating:

- **Explicit targets are direct/locked mappings.** Any binding carrying `DeviceScope::Device(number)`
  (a face control learned on that machine, a mixer strip control, an explicit track effect/EQ, a
  template fader naming a track, or a per-machine action) acts on that machine whenever the device
  `PORTS` and `CHANNEL` filters match. Selection is not required.
  - `PORTS`: the named list must hold the incoming port; an empty list hears nothing.
  - `CHANNEL`: `ONE(k)` requires the message on channel k; `ALL` accepts any channel.
  - The map's template `port_match` still applies as a second port gate at runtime.
- **`DeviceScope::Focused` is the selected-device layer.** It resolves to the selected machine
  (`Rack::selected` / `PerformanceState.focus_device`), and applies that machine's `PORTS` and
  `CHANNEL` filters against the incoming message. With `CHANNEL ALL`, any channel works while
  selected; with `CHANNEL ONE(k)`, the message must arrive on k. Face and strip learn create explicit
  `Device(n)` targets, not focused ones; templates and card actions may keep `Focused`.
- **Rack/global targets are direct mappings** with no machine filter or selection requirement:
  tempo, master, transport, global effects/EQ, device/effect focus and UI-only actions
  (`StepMode`, `RollFace`, `MixFace`, `NoteFocus`, `Focus*`, `EffectNext/Prev`). Per-machine
  pattern actions take a device scope separately.
- **`ROLE` stays about notes.** A `ControlOnly` device still hears controller mappings and button
  triggers; its note routing is unchanged.
- **Notes are unchanged.** `NOTE FOCUS` and ordinary note routing keep their current rules; this
  routing gate governs the performance map only.
- **Learn capture follows the same machine route.** While listening for a machine-targeted control,
  a message is only captured if it passes that machine's `PORTS` and `CHANNEL` gate. The map's
  `port_match` is **not** required to capture: capture records whether the arriving port matched the
  old `port_match`; binding from a matching port keeps it, while binding from a non-matching port
  clears `port_match` (and `template` becomes `None`) so the newly learned binding actually works.
  A newly added device starts with no ports, so its ports must be ticked before it can be taught.
- **Overlapping bindings resolve on learn.** A learned channel-specific input removes any existing
  channel-agnostic binding (`channel: None`) with the same CC/note that would also match the new
  message, in addition to removing the same target or exact input. Sanitize retains its exact
  `(input, target)` dedupe so templates with distinct channels sharing a target (APC40) survive.
- **Per-machine actions carry a device scope** when learned from a face or strip: `Reverse`,
  `TransposeUp`/`TransposeDown`, `PatternNext`/`PatternPrev`/`PatternSlot`, and
  `OctaveUp`/`OctaveDown` accept `Device(n)` as well as `Focused`; templates and card rows default to
  `Focused`. Pattern actions on an unselected device resolve that device's own state/bank and wait
  for the bar independently of the panel's selected machine.
- **Input identity rule.** `MidiInput::channel None` matches any channel; learning records the
  arriving channel as `Some(channel)`. Templates for single-channel controllers may keep `None`.

### Target catalogue

`PerformanceTarget` gains `TargetKind::Selector` and the following variants. Device-scoped variants
use `DeviceScope`; effect targets use one `EffectScope`:

```rust
pub enum DeviceScope { Focused, Device(usize) }

pub enum EffectScope {
    Focused,                         // runtime EffectFocus (v30/template/card behaviour)
    TrackFx { device: DeviceScope, slot: u8 },
    TrackEq { device: DeviceScope },
    GlobalFx { slot: u8 },
    GlobalEq,
}
```

Targets, with kinds and semantics:

- **Tone/machine controls:** `Knob { device, knob }` (seven `Knob::ALL`), `Volume { device }`,
  `Swing { device }`, `Pattern { device }`, `Pan { device }`, `Send { device, slot }`,
  `GlobalSend { device, slot }`, `SendPre { device }` (Toggle), `Mute { device }` (Toggle).
- **Drum selected-voice controls:** `DrumDial { device, dial }` (Dial), `DrumFilter { device }`
  (Selector over `FilterKind::ALL`), `DrumHit { device }` (Trigger), `DrumVoice { device }`
  (Selector over `Drum::ALL`), `DrumVoiceMute { device }` (Toggle). All act on the target machine's
  currently selected drum voice; no fixed-voice per-drum targets.
- **Sampler/FM controls:** `Zone { device }` (Selector over the patch's zone count),
  `Algo { device }` (Selector over 0..=31), `Lfo { device, lfo: u8, control: LfoControl }`.
  `LfoControl`'s `Rate`, `Depth` and `Retrig` are Dial; `Shape` and `Dest` are Selector. LFO 2
  destination cycling uses `Dest::next_on`; absolute selection uses its allowed-destination list.
- **Mixer/effect controls:** `EffectKnob { scope, index }` (Dial 0..2), `EffectSwitch { scope, index }`
  (Toggle 0..1), `EffectOn { scope }` (Toggle). `EffectScope::Focused` keeps v30/template/card
  behaviour and resolves through `state.effect_focus()`; face/mixer picks create explicit
  `TrackFx`/`TrackEq`/`GlobalFx`/`GlobalEq` scopes. EQ has no switch targets (no-op/not offered);
  `EffectOn` toggles EQ on/off. Track scopes resolve their own `Device(number)` state; global scopes
  resolve `BusState.global`.
- **Rack/global:** `Tempo` (Dial), `TempoDown`/`TempoUp` (Trigger, one BPM nudge each),
  `MasterVolume` (Dial).
- **Selection/transport/pattern:** `FocusDevice(slot)` (Trigger), `FocusNext`, `FocusPrev`,
  `FocusEffect(EffectFocus)`, `EffectNext`, `EffectPrev`, `PatternNext { device }`,
  `PatternPrev { device }`, `PatternSlot { device, slot }` (0..7), `Play`, `Pause`, `Stop`, `Panic`,
  `Reverse { device }`, `TransposeUp { device }`, `TransposeDown { device }`,
  `OctaveUp { device }`, `OctaveDown { device }`, `StepMode`, `RollFace`, `MixFace`, `NoteFocus`.
- **Not in the catalogue:** cards/setup, device `PORTS`/`CHANNEL`/`ROLE`, patch/kit/effect-kind
  browsing, effect routing/sidechain, `CLEAR`/`RANDOM`/`GRID`/`COPY`/`PASTE`, pattern cells,
  piano-roll edits, `DENSITY`/`SCALE`, unwired tape keys, and manual numeric/text input edits.

**Selectors.** A `Selector` accepts `MidiInput::Cc` as an absolute position and `MidiInput::Note`
(NoteOn press edge) as "next entry". A CC button cannot be distinguished from an absolute knob, so
CC is always absolute; bind a Note pad/button when cycling is wanted. Absolute mapping uses
`index = (value * len / 128).min(len - 1)`; pickup compares the `(index + 0.5) / len` zone, matching
`Pattern`'s zone rule. Dial/Selector kinds accept the corresponding inputs in learn: Dial accepts CC
only; Toggle/Trigger accept CC or Note; Selector accepts both CC and Note. All catalogue matches in
`kind`, `takes_pickup`, `label`, `apply_*`, save conversion and UI mappings are written out in full
(no `_` arms).

**Shared catalogues.** Promote the drum face's `Dial` catalogue and the sampler/FM `LfoControl`
catalogue out of UI-only files into shared modules so the face, tips, labels and performance map
derive from one list. `Knob::learn_target` takes the explicit `DeviceScope` (face uses
`Device(n)`, card/templates use `Focused`).

### Sticky learn session

`ui::learn::Step` remains `Idle`, `Choosing`, `Listening(PerformanceTarget)`, but becomes a session:

- `LEARN` (or `Shift+L`) while `Idle` enters `Choosing` with all learnable controls highlighted.
  Clicking a learnable control calls `learn::choose(target, performance)` → `Listening(target)`.
- When a controller input is captured, bind it and return to **`Choosing`** (not `Idle`), keeping
  the session active so the next control can be picked immediately. `learn::cancel_learn()` stops
  MIDI capture after each bind until the next pick; the session flag stays live.
- `LEARN` or `Shift+L` toggles the session off (and cancels pending listen). `Escape` also closes the
  session when no card is up. Cards keep their existing Escape precedence: the topmost card closes
  first; if no card is up, Escape ends the learn session. Applying a template or clearing the map
  ends it. Changing device/face (`Ctrl+1..4`), switching roll/mix, or closing a non-mapping card does
  **not** end it (remove today's cancel-on-device-change); the next face shows its own highlights.
  Opening the mapping card ends an active face session (its rows have their own single-shot listen).
- While the session is active (both `Choosing` and `Listening`), all face/mixer controls remain
  guarded from their normal edit/toggle action; clicking another learnable control while `Listening`
  switches the pending target. Only the picked target keeps the ring once `Listening`; outside the
  session normal controls act as before.
- Bind feedback follows the existing notice/status conventions; the map becomes `CUSTOM` on bind.
- `PerformanceState` capture records `port_matched` alongside the captured `MidiInput`; the UI
  applies the port-match ruling on bind above.

### Mapping browser card

A full scrolling card (opened from a new `MAPPINGS` button/row in the settings `PERFORMANCE`
section) lists **every** binding in the active map, not just action rows:

- Header/status: `MAP: <template or CUSTOM>`, `PORT MATCH: <match or ANY>`, `NOTE FOCUS ON/OFF`, and
  `bindings n / MAX_BINDINGS`.
- One row per binding, in map order: input (`CC 74 CH 1`, `NOTE 36 CH 2`, `ANY` where channel is
  `None`), and target label with explicit device name/number resolution when available
  (`FOCUSED` vs `DEV n <name>`, effect/track names, drum/LFO/selector labels).
- Row actions:
  - **`RE-LEARN INPUT`**: starts a card-level single-shot listen for that binding's target. The card
    stays open and shows a `MOVE A CONTROL` hint; the next eligible controller input replaces the
    input (with the same overlap/port-match rules) and returns the card to normal. Escape cancels
    the listen without closing the card.
  - **`CHANGE TARGET`**: closes the card and enters a one-shot face-pick mode retaining the row's
    existing `MidiInput`; all learnable controls highlight and normal edits are guarded. Clicking a
    control moves the binding's input to that target through the same map rules, then reopens the
    card showing the updated row. Escape cancels and reopens the card unchanged.
  - **`DELETE`**: removes one binding; the map becomes `CUSTOM` (`template = None`; `port_match` is
    kept unless cleared by `CLEAR` or a non-matching-port learn); updates help/save/dirty.
- No manual typing of CC numbers, notes or channels; input edits always come from a controller
  message. Target changes come from picking a face/mixer control (or the existing target rows).
- Card `CLOSE`/Escape closes it; scroll handles up to `MAX_BINDINGS` rows with the existing card
  visual language. All edits go through `PerformanceState`/`PerformanceMap` mutation helpers and
  reset pickups/button state via `install`, and mark `PanelState::dirty`.

### Shift shortcuts and shortcut-letter reveal

The player accepted this catalogue for occasional-use commands (existing shortcuts retained):

| Control | Shortcut | Note |
|---|---|---|
| `CLEAR` | `Shift+C` | Same arm-then-clear path as the button; `CLEAR?` still highlights `C` |
| `RANDOM` | `Shift+R` | Same randomise path/seed as the button |
| `GRID` | `Shift+I` | `G` is a musical note key; `I` is the free letter in `GRID` |
| `REVERSE` | `Shift+V` | `reVerse`; same reverse action on the displayed device |
| `LEARN` | `Shift+L` | Toggles the sticky learn session |
| `BANKS` | `Shift+B` | Opens the bank browser |
| `STEP` | `Shift+P` | `S`, `T`, `E` are musical keys; `P` in steP |
| `ROLL` | `Shift+O` | Roll-only faces; same toggle as `ROLL` |
| `MIX` | `Shift+M` | Alias of `Tab` / `MIX` |
| `SAVE` | `Ctrl+S` | Standard Ctrl shortcut; no free Shift letter in SAVE |
| `COPY` / `PASTE` | `Ctrl+C` / `Ctrl+V` | Existing clipboard events |
| `TEMPO -/+` | `Shift+Up` / `Shift+Down` | Existing, repeats while held |
| `PATTERN prev/next` | `Shift+Left` / `Shift+Right` | Existing |

- Extend `shortcuts::Shortcut`/its lookup with the new variants and `Ctrl+S`; every shortcut has one
  key chord and one action path. `CLEAR`/`RANDOM`/`GRID`/`REVERSE`/`STEP`/`ROLL`/`MIX`/`BANKS`/
  `SAVE` action logic is extracted from the click handlers into shared functions called by both the
  draw code and `dispatch` (no second implementation). Clear still arms on first press and clears
  on the second inside its window; RANDOM seeds from the current time; grid changes disarm clear and
  refresh the panel mirror; roll/mix toggles close the other face and end roll session as clicks do.
- **No shortcut may use a musical note key or octave key:** `A W S E D F T G Y H U J K` under Shift
  write steps, and `Z`/`X` change the keyboard octave. Every Shift letter (`C R I V L B P O M`) is
  disjoint from them; tests pin this and key uniqueness.
- **Shift-held reveal:** while Shift is held, each button with a Shift shortcut draws its shortcut
  letter highlighted in the face's accent/underline style; on release it returns to the normal
  legend. Existing permanent key marks (`H` on `HIT`, `L`/`B`/`P` on the drum filter) keep their
  current behaviour. `CLEAR?` still contains `C`; `CLEAR`/`RANDOM`/`GRID`/`REVERSE`/`LEARN`/
  `BANKS`/`STEP`/`ROLL`/`MIX` labels all contain their shortcut letter (`I`, `V`, `P`, `O`, `M`, `B`,
  `L`, `C`, `R`). Use one catalogue/mapping to pass both the key handler and the button's mnemonic
  letter so they cannot drift; `transport_button`/`switch_key` gain a shift-mnemonic mode rather
  than duplicating text drawing.
- **Modality/learning guard:** face/navigation shortcuts (`CLEAR`, `RANDOM`, `GRID`, `REVERSE`,
  `STEP`, `ROLL`, `MIX`, `BANKS`) are refused while a card is up or a learn session is active,
  matching the face controls they emulate; `LEARN`/`Shift+L` and `Escape` remain available, and
  global transport/tempo/pattern/help/settings/device shortcuts keep their existing card rules.
  Tests pin the order.

### State, requests and MIDI-thread safety

No lock or allocation may run on the MIDI thread; the audio path keeps reading the same atomics.

- `MAX_BINDINGS` becomes **256**; pickup/pressed arrays size from it. Existing `install` resets
  pickups/pressed on any map change.
- **LFO:** add per-field atomic setters on `SharedState` (`set_lfo_rate`, `set_lfo_depth`,
  `set_lfo_shape`, `set_lfo_dest`, `set_lfo_retrigger`/equivalent) so a learned CC updates only its
  field and cannot clobber concurrent edits; route the sampler/FM face's per-control writes through
  the same field operations where practical. `Zone`/`Algo` write their existing atomics directly.
- **Drum selected voice:** publish a per-machine `SharedState::drum_voice: AtomicU8` (default Kick,
  not saved like today's view selection). The drum face reads/writes this atomic as the one truth
  (keyboard arrows, clicks and `DrumVoice` controller messages agree); each drum machine remembers
  its own selected voice for channel-routed unselected control. `DrumHit` calls
  `request_audition(selected)` directly; `DrumVoiceMute` toggles that voice's bit in the existing
  `drum_mute` atomic.
- **Drum kit edits:** `DrumDial` and `DrumFilter` cannot clone/publish a kit on the MIDI thread.
  Add lock-free latest-value request mailboxes on `SharedState` (device-local; pack captured voice +
  dial/filter + value/kind) written by the MIDI thread and drained on the UI thread through a
  generalized `kits::edit` seam that targets a specific device number/state (so an unselected drum
  machine can be edited and its `kit_dirty` number recorded). Continuous dial values may coalesce
  to the latest per frame; the captured voice is the selected voice at message time.
- **Pattern octave:** MIDI cannot clone/publish a pattern. Add a per-device lock-free octave delta
  accumulator on `SharedState` (signed steps, `fetch_add`), drained on the UI thread to transpose the
  target device's pattern once per frame, publish its `Arc`, disarm clear and mirror if selected.
- **Per-machine actions/pattern requests:** extend `PerformanceState`'s lock-free request cells to
  carry the target device number (or resolve `Focused` at drain) for `Reverse`, transpose,
  `PatternNext/Prev/Slot` and octave; extend `main`'s drain to resolve the device by stable number
  (not only `self.rack.state()`) and track pending pattern swaps per device so an unselected
  machine can switch at its own bar line. `TempoDown/Up` are rack-wide transport/tempo requests.
  Trigger requests use one-shot press edges as today; repeated rapid presses are covered by the
  octave delta/pattern/kit mailboxes.
- **LFO/target pickup:** target-current reads (`knob`, `kit` Arc for drum dials, `lfo` atomics,
  `effect` atomics, `pattern` selection) are lock-free; `kit()` load_full is allowed (no
  allocation/lock). A missing explicit device resolves to no-op and does not engage pickup.
- `Rack`/device helpers resolve stable numbers to `SharedState`/slot/effect scopes from one place;
  sanitize drops or clamps unavailable devices/indices at load.

### Persistence

`SAVE_VERSION` becomes **31** (session and rack documents). `SavedTarget` gains the new target
variants and serializable `SavedEffectScope`; the map keeps its existing fields and `MAX_BINDINGS`
sanitize truncation at 256.

- Migration from v30: old `EffectKnob(index)`/`EffectSwitch(index)`/`EffectOn` become
  `EffectScope::Focused`; old unscoped `Reverse`, `Transpose*`, `PatternNext/Prev/Slot` gain
  `DeviceScope::Focused`; all existing `DeviceScope` values stay as saved. New face targets do not
  appear in v30 files. v29→v30 migration still runs first (or equivalent v29→v31 conversion), so a
  v29 file still opens.
- `RackDocument` and `Rack::from_saved` carry/convert the same map; `saved_performance_from_map`/
  `performance_from_saved` exhaustively map every target/scope.
- `sanitize` validates target scopes (`TrackFx` slot 0/1, EQ indices, selector/device numbers),
  drops bindings whose explicit device no longer exists (existing rule), and preserves exact
  `(input,target)` dedupe so distinct-channel templates sharing a target survive. Invalid/unknown
  fields clamp/drop without panic.
- Tests pin v29 default/learned migration, v30→v31 migration, v31 round trip for every target family,
  rack-document round trip, and sanitize/truncation at 256.

### Faces, highlights and pick wiring

Every target-bearing control on the visible face/mixer draws `panel::learn_highlight` while
`Choosing` and for its exact target while `Listening`; while `Choosing` a click picks instead of
performing its normal action (guards in both `Choosing` and `Listening` where the control could
otherwise act).

- Acid: existing seven knobs become explicit `Device(n)` targets; `SHUFFLE`, octave keys, top
  volume/tempo/pattern and `CLEAR`/`RANDOM` (not learnable) guards.
- Sampler/PolySampler/FM: six tone dials explicit `Knob` targets, `ZONE`/`ALGO` selectors, both
  LFOs' five controls each, `SHUFFLE`, octave keys. Roll face editing controls stay unrunnable during
  learn; octave face keys remain reachable from keyboard/controller even when roll hides them.
- Drum: selected-voice seven dials, three filter segments, `HIT`, voice grid labels (normal click
  selects a voice, shift-click toggles that voice's mute; while choosing, a label click picks
  `DrumVoice { device }` and a shift-click picks `DrumVoiceMute { device }`), `SHUFFLE`. Grid
  cells/step selection stay pattern editing and are not learnable.
- Mixer: every strip's fader/pan/4 sends/PRE/POST/MUTE targets the clicked strip's explicit
  `Device(n)`; master explicit `MasterVolume`; effect band controls explicit
  `TrackFx`/`TrackEq`/`GlobalFx`/`GlobalEq` scopes (clicking a band row still sets effect focus for
  Focused template bindings), with no switch targets on EQ rows; band heading/card doors stay out.
- Top strip/switches/transport: strip cells learn `FocusDevice(slot)`, strip MUTE learns
  `Mute { Device(n) }`; tape `PLAY`/`PAUSE`/`STOP`/`PANIC` stay; `STEP`/`ROLL`/`MIX`/`REVERSE`/
  `TRANS -/+` gain highlight/pick; `TEMPO_-/+` gain `TempoDown/Up` picks; `LEARN` does not learn
  itself; `SAVE`/`BANKS`/`COPY`/`PASTE`/help/gear/song/`+`/caret stay out.
- Settings `PERFORMANCE` section: existing `NOTE FOCUS`, template chooser, `CLEAR` and action rows
  stay; add `MAPPINGS` entry and any new action rows (e.g. `TEMPO -/+`) derived from the target
  catalogue; action rows/picks cooperate with the sticky session.
- Drum face's selected voice sync (shared atomic ↔ panel view) and strip/mixer explicit device
  resolution are covered by live tests, including unselected-machine channel-routed control.

## Files and interfaces

- `rust/crates/acid-app/src/midi/performance.rs`
  - target/kind/scope/selector catalogue, labels, pickup rules, routing gate + learn capture port
    match, overlap-resolving bind, remove/retarget helpers, request cells with device scopes,
    `MAX_BINDINGS = 256`, exhaustive `apply_dial`/`apply_button`/save conversion.
- `rust/crates/acid-app/src/midi/templates.rs`: adapt template construction to scoped targets
  (`Focused`/explicit `Device(n)`); adjust any wording/tests for `PORTS` gating and 256 cap; keep
  seven shipped templates.
- `rust/crates/acid-app/src/midi/route.rs`: call `performance::apply` with the routing gate;
  learn capture port-match flag; keep note focus/note routing and clock untouched.
- `rust/crates/acid-app/src/state.rs`: per-device `drum_voice`, drum edit request mailboxes, octave
  delta; LFO per-field setters; any helpers for pattern/target state; no locks/allocs on audio path.
- `rust/crates/acid-app/src/knobs.rs`, new shared drum-dial/LFO-control catalogue modules
  (e.g. `rust/crates/acid-app/src/drum_dial.rs` / `lfo_control.rs` or equivalent): one catalogue
  emits face labels, tips mapping, target names, read/write/selector counts; `Knob::learn_target`
  takes `DeviceScope`.
- `rust/crates/acid-app/src/ui/learn.rs`: sticky state transitions, cancel/close helpers, bind
  returns to `Choosing`; card-listen/target-pick helpers; `heard` carries port-match/input.
- `rust/crates/acid-app/src/ui/mapping_card.rs` (new): scrolling full binding card, row actions,
  header/status, scroll/geometry helpers; wired from `ui/settings.rs`/`ui/performance.rs`.
- `rust/crates/acid-app/src/ui/controls.rs`, `ui/transport.rs`, `ui/text.rs`: shift-mnemonic mode,
  learn pick guards/highlights, shared button draw inputs.
- `rust/crates/acid-app/src/ui/shortcuts.rs`, `ui/dispatch.rs`: new shortcut variants/chords
  (`Shift+C/R/I/V/L/B/P/O/M`, `Ctrl+S`), card/learn guards, shared action callers, labels/help.
- `rust/crates/acid-app/src/ui/row_knobs.rs`, `row_perform.rs`, `row_transport.rs`, `tape.rs`,
  `strip.rs`, `drum_panel.rs`, `sampler_panel.rs`, `fm_panel.rs`, `mixer_panel.rs`, `roll.rs`,
  `ui/mod.rs`: explicit targets/highlights/picks, selected-drum-voice shared state, extracted
  action functions shared with shortcuts, mapping-card entry, sticky session preservation.
- `rust/crates/acid-app/src/ui/performance.rs`, `ui/settings.rs`: `MAPPINGS` entry/rows and any new
  action rows; status/hint updates; no permanent layout breakage.
  `ui/tips.rs`: tips/shortcut text for new learnable controls and shortcuts.
- `rust/crates/acid-app/src/device.rs`: stable-device resolution helpers for target scopes and
  per-device action drains; `Rack` performance map persistence.
- `rust/crates/acid-app/src/persist.rs`: `SAVE_VERSION = 31`, new saved target/scope types,
  v29/v30 migrations, sanitize/truncate 256, tests.
- `rust/crates/acid-app/src/main.rs`: drain device-scoped performance requests, drum mailboxes,
  octave deltas, per-device pattern swaps; apply kit edits through device-specific seam; sync
  selected focus/voices and restore panel state.
- Tests: extend `tests/performance.rs`, `tests/templates.rs`, `tests/persist.rs`,
  `tests/performance_live.rs`, `tests/learn_live.rs`, `tests/pickup_live.rs`, `tests/mixer.rs`,
  `tests/poly_sampler_live.rs`, `tests/fm_live.rs`, `tests/drum_live.rs` (or new files
  `tests/performance_complete_live.rs`, `tests/mapping_card_live.rs`, `tests/shortcuts_live.rs`);
  use `tests/common/mod.rs` only.
- Docs: `docs/guide/src/14-midi.md` (routing/PORTS/CHANNEL, sticky learn, mapping card, selectors),
  `29-performance-templates.md` (routing/mapping card/template interaction),
  `10-performance-row.md`, `15-keyboard.md` (Shift shortcuts + note-key disjointness/reveal),
  `20-reference.md` (shortcut table/status), `22-the-drum-machine.md` (selected-voice learn),
  `24-the-mixer.md`, `25-the-effects.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `28-the-fm-machine.md`; add `docs/guide/src/img/mapping-card.png`/update `img/README.md` and
  `docs/guide/check.sh` pins.

## Tests

- **Target catalogue/kind:** every variant has label, kind, pickup/selector rules and exhaustive
  matches; selector index/pickup mappings for Zone/Algo/LfoShape/Dest/Filter/DrumVoice (LFO 2 dest
  allowed list); no note-key shortcut collisions; every new target label ASCII.
- **Routing (`tests/performance.rs`):** explicit target unselected on `CHANNEL ONE(k)` responds only
  on k; explicit target on `CHANNEL ALL` responds any channel unselected; explicit target blocked by
  wrong `PORTS` or empty ports; `Focused` resolves selected machine and applies its `PORTS`/`CHANNEL`
  (One k channel filter, All selected-only inherent); rack/global targets ignore filters; Role
  `ControlOnly` still receives controller and button bindings; learn capture rejects wrong
  channel/port, records port match, and bind from nonmatching port clears `port_match`; overlapping
  channel-agnostic binding removed on learn; MAX_BINDINGS=256 truncation/reset pickups; per-device
  pattern/octave/transpose/reverse request resolution (including unselected).
- **Persistence (`tests/persist.rs`):** v29→v30→v31 migration; v30 session/rack map conversion; v31
  round trip for every target/scope including drums/LFOs/selectors/effects; sanitize missing device,
  slot/index clamps, truncation at 256; saved bytes pin updated.
- **Live learn/highlights:** enter sticky Choosing on each face/mixer/effect band; assert every
  learnable control highlights and each pick creates the expected explicit target; assert non-
  learnable/grid/cards have no pick; bind two controls in one session with no second LEARN press;
  session survives `Ctrl+1..4` device switch; LEARN/Shift+L/Escape rules including card precedence;
  template apply/clear ends session; normal controls are guarded during Choosing and Listening.
- **Targets drive state:** acid/sampler/FM knobs, Zone/Algo selectors, every LFO field, drum selected-
  voice dials/filter/HIT/voice-select/voice-mute (including unselected channel-routed drum), all
  mixer strip/effect/EQ knobs/switches/ON, master, sends, mute, tempo nudges, octave/transpose/
  reverse/pattern actions; pickup behavior on new dials; kit edits reach UI/kit_dirty without
  MIDI-thread allocation; pattern octave mirror/disarm works.
- **Mapping card live:** full binding list (including action and face targets), scrolling beyond 12
  rows, re-learn input via controller (port/channel rules), change target via face pick/reopen,
  delete, header/status updates, help/save/dirty, no manual entry fields; card re-learn Escape cancels
  listen before closing card.
- **Shortcuts/reveal:** each new chord triggers the same action as its button; Shift+C still
  two-click; Shift+R uses randomise; Shift+I grid/disarms clear; Shift+V reverse; Shift+L learn
  toggle; Shift+B banks; Shift+P step; Shift+O roll (only roll faces); Shift+M mix; Ctrl+S save;
  card/learn refusal rules; shortcut letters disjoint from note/octave keys; Shift-held frames paint
  highlighted letters on each button and normal frames do not (including `CLEAR?`).
- **Docs/check:** `./docs/guide/check.sh` passes with updated pinned facts and image README row for
  mapping card screenshot.

## Tasks

1. **Foundation: target catalogue, scopes and persistence.** Add `EffectScope`, new target variants,
   `Selector` kind/helpers, shared drum-dial/LFO catalogues, `MAX_BINDINGS = 256`, labels/kind/
   pickup/routing primitives; bump `SAVE_VERSION` to 31 with v29/v30 migrations and sanitize rules;
   port templates/knob learn targets. Unit + persist/migration tests green. Commit.
2. **Routing and MIDI-thread-safe writes.** Implement the device `PORTS`/`CHANNEL` gate for explicit
   and focused targets, learn-capture gating/port-match, overlap-resolving bind, removal/retarget
   helpers; add per-device drum voice/mailboxes/octave delta, LFO field setters, device-scoped
   request cells and main device resolution (including per-device pattern swap and kit edit seam).
   Routing/state/persistence tests green. Commit.
3. **Wire selected-voice drums and all machine/mixer/effect targets.** Sync per-machine selected
   drum voice with panel view; wire explicit learn picks/highlights across acid, sampler/FM, drum,
   mixer strips/band, device strip cells, transport/switch keys and tempo nudges; guards in Choosing
   and Listening; shared action helpers. Live tests on each face/mixer/effect target; commit.
4. **Sticky learn session.** Make bind return to Choosing without ending session; LEARN/Shift+L/
   Escape/card rules; preserve session across device/face switch; card-level listen/pick separation
   preparation; update existing learn/pickup tests. Live sticky tests green. Commit.
5. **Mapping browser card.** Add `ui/mapping_card.rs`, settings `MAPPINGS` entry, full binding list
   with status/scroll, card re-learn input, face-pick change target, delete; map mutation helpers
   and dirty/help updates; live card tests. Commit.
6. **Shift shortcuts and reveal.** Extend `shortcuts`/`dispatch` with new chords and `Ctrl+S`, extract
   shared button action writers, add shift-mnemonic mode/highlighting and card/learn guards; fix
   `Shift+letter`/note-key disjointness tests and shortcut live tests. Commit.
7. **Documentation, screenshots and gates.** Update all guide pages listed above, retake/add
   `mapping-card.png`, update `img/README.md` and `check.sh` pins; run full gates; record results and
   review/fixes in `## Progress`. Commit.

## Non-goals

- No manual numeric/text entry for CC/note/channel or target lists in the mapping card; tweaks use
  a controller message or a face/mixer pick.
- No fixed-voice per-drum targets; drum controls always follow the machine's selected voice.
- No controller-learnable `CLEAR`/`RANDOM`/`GRID`, patch/kit/effect-kind browsing, effect
  routing/sidechain, pattern cells/piano-roll edits, `DENSITY`/`SCALE`, or setup cards.
- No new host/DAW transport, no audio-path locks/allocations, no save-format edits beyond v31.
- No remapping of computer-keyboard note keys or changing ordinary MIDI note routing/NoteFocus rules.

## Progress

- Plan complete; implementation not started.
- Decisions recorded: Ableton-style explicit/locked vs `Focused` routing with per-machine `PORTS` +
  `CHANNEL` gating and learn-capture port-match ruling; both `OCT -/+` and `TRANS -/+` learnable;
  selected-voice drums with per-machine selected-voice state, voice select/mute/HIT learnable;
  Selector both absolute CC and Note cycle (CC absolute; Note cycles); scope boundary with tempo
  nudges controller-learnable and pattern-edit/card items out; mapping card controller-only tweaks
  (re-learn input, change target, delete; no typing); sticky learn returns to Choosing, LEARN/Escape/
  template/clear end it; shortcut catalogue `C/I/R/V/L/B/P/O/M` + `Ctrl+S` with Shift-held letter
  reveal and note-key disjointness; `MAX_BINDINGS = 256`; `SAVE_VERSION = 31`.
- **Task 1 done (foundation).** Added `TargetKind::Selector`, `EffectScope`, all new
  `PerformanceTarget` variants (drums/LFO/Zone/Algo/effects/tempo nudges/octave), shared `drum_dial` and
  `lfo_control` catalogues, `Knob::learn_target(DeviceScope)`, `MAX_BINDINGS = 256`, `SAVE_VERSION = 31`
  with backward-compatible v30 target deserialization and v29 migration, sanitize/clamp rules and
  truncation tests. Ruling: v30 legacy target shapes (`EffectKnob(index)`, unit `EffectOn`, unscoped
  `Reverse`/`Transpose*`/`Pattern*`) are accepted by a custom `SavedTarget` deserializer and converted to
  explicit `Focused` scopes on load; the v29 migration still runs first. Added unit/persist tests for
  the catalogue, v30->v31 conversion, round trip of every new target family, missing-device drops,
  slot/index clamps and 256 truncation.
- **Task 2 done (routing and MIDI-safe state).** `apply` now enforces each device's `PORTS`/`CHANNEL`
  gate for explicit and `Focused` device targets while rack/global targets bypass machine filters;
  `ControlOnly` still hears controllers/buttons. Learn capture uses the pending target's machine gate,
  records `port_matched`, and `bind_capture` clears a non-matching `port_match`/template; channel-specific
  learn removes overlapping channel-agnostic bindings. Added `add_octave_delta`/`take_octave_delta`,
  per-machine `drum_voice`, drum dial/filter request mailboxes, LFO per-field setters, device-scoped
  request cells, and `main` drains for device-resolved reverse/transpose/pattern/octave and drum edits
  through `kits::edit_device`. Added routing, learn-gate, overlap, selector, drum, effect-scope,
  per-device request/octave and unselected-device drain tests; all targeted tests green.
- **Task 3 done (faces, explicit targets and selected-voice drums).** Added `PanelState::face_device` /
  `face_device_number`; acid, sampler/PolySampler, FM and drum faces now teach explicit `Device(n)` targets
  with highlights and picks, and strip/mixer controls teach the clicked/own device rather than `Focused`.
  Sampler/FM LFO writes route through the per-field setters; mixer strip/band teach explicit `TrackFx`/
  `TrackEq`/`GlobalFx`/`GlobalEq` scopes; top strip learns `FocusDevice(slot)` and `Mute{Device(n)}`,
  transport/switch/tempo controls learn their targets; non-learnable face/mixer/roll/step edits are guarded
  for the whole active session. Drum selected voice is the per-machine `SharedState::drum_voice` truth for
  clicks, keyboard walk, `DrumVoice`, and panel view. Ruling: existing live tests that seeded
  `PanelState::drum.selected` directly now seed the shared voice too; tests that expected old `Focused` learn
  targets were updated to the explicit `Device(n)` model. Added `performance_complete_live.rs` covering sampler,
  FM, drum, unselected channel-routed drum, mixer strip/band, top strip/switch/transport, guards while
  listening and the new action rows; targeted tests green.
- **Task 4 done (sticky learn).** Binding now returns to `Choosing` instead of `Idle`; the panel
  arrival handler applies `bind_capture`, stops capture and posts a `learned <control>` notice, and
  `Step::Choosing` stays live across device/face changes and non-mapping cards. `Click::Learn` toggles
  a `Listening` pick back to `Choosing` and `Click::Ask(ApplyTemplate|ClearPerformance)` ends the
  session; Escape closes the topmost card/help/songs first and ends the learn last. Updated existing
  live tests for the sticky post-bind state; added `tests/sticky_learn_live.rs` covering two
  consecutive binds without pressing LEARN again, device/face/card survival, Escape card precedence,
  non-matching-port bind clearing `port_match`/template, guards across the session, and template/clear
  ending the session. Targeted tests green.
- **Task 5 done (mapping browser card).** Added `ui/mapping_card.rs` with a full scrolling card opened
  from a new `MAPPINGS` row in the settings PERFORMANCE section: header/status (`MAP`, `PORT MATCH`,
  `NOTE FOCUS`, `bindings n / 256`), map-order rows with resolved `FOCUSED`/`DEV n <name>` labels, and
  `RE-LEARN INPUT`, `CHANGE TARGET`, `DELETE` actions. Card-level re-learn uses `PerformanceState`'s
  capture gate and `bind_capture` (port-match and overlap rules); `CHANGE TARGET` closes the card into
  a one-shot face-pick mode with all learnable controls highlighted/guarded and retargets through
  `learn::pick` (all face/mixer pick sites routed through it); `DELETE` uses the map helper and marks the
  session dirty. Opening ends an active face session, Escape cancels a card listen before closing and
  reopens the card after cancelling a target pick, and edits refresh help/save via the shared map.
  Added `tests/mapping_card_live.rs` (status/binding list, MAPPINGS entry, scrolling/delete action,
  channel/port re-learn rules, change-target/pick/reopen, Escape rules, delete/help/save/dirty) and added
  the card to `tests/modal_live.rs`. Targeted tests green.
- **Task 6 done (Shift shortcuts and reveal).** Added `ui/actions.rs` as the one writer for CLEAR,
  RANDOM, GRID, REVERSE, STEP, ROLL, MIX, BANKS, SAVE and the LEARN toggle, called by both the face
  handlers and `dispatch`. Extended `shortcuts::Shortcut`/`shortcut_for` with `Shift+C/R/I/V/L/B/P/O/M`
  and `Ctrl+S`, plus the `SHIFT_SHORTCUTS` table that also supplies the Shift-held mnemonic letters.
  `switch_key` and `transport_button_shifted` underline those letters in the accent ink while Shift is
  held, and release returns the ordinary legend. Face/navigation shortcuts are refused behind cards or
  during a learn, while LEARN/Shift+L and global shortcuts keep their rules. Added `tests/shortcuts_live.rs`
  and unit tests for chord uniqueness, note/octave disjointness, actions, guards and the Shift-held reveal
  (including `CLEAR?`), and updated the tip shortcut lines. Ruling: removed a duplicate `TRANS +`
  interaction block found while editing `row_transport` so one button has one action path. Targeted tests
  green.
- **Task 7 docs, gates and branch review.** Updated the guide pages for routing/PORTS/CHANNEL,
  sticky learn, the mapping browser, selectors, Shift shortcuts/reveal and the new drum/sampler/FM/mixer/
  effect targets; retook `performance-card.png` and added `mapping-card.png` with the new phase-33
  session note in `img/README.md`; added new positive and stale-claim pins to `docs/guide/check.sh`.
  Fixed existing test warnings and one clippy bool comparison so the gates are clean. `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and
  `./docs/guide/check.sh` all pass. Branch review next.

- **Branch review (fresh subagent against the plan).** Verdict: changes needed, two P1s and eight P2s; no disputed findings. Fixed:
  - P1 `_` arms on the target catalogue in `selector_len` and `apply_selector_next`: both matches are now exhaustive over `PerformanceTarget`; `apply_selector_next` delegates to a new exhaustive `selector_next_index`, while LFO `Dest` uses `Dest::next_on` directly (also the P2 finding below).
  - P1 `LEARN`/`Shift+L` during a card-level `RE-LEARN INPUT` listen: `actions::learn_toggle` now cancels `mapping_card.listen` (mirroring `mapping_card.change`) instead of leaving a hidden `Choosing` session and a stuck `MOVE A CONTROL`; added
    `learn_toggle_cancels_a_card_listen_without_starting_a_hidden_face_session` live test.
  - P2 missing MIDI-thread allocation test: added `the_performance_midi_path_never_allocates` in `tests/no_alloc.rs`, driving drum dial/filter/voice/hit/voice-mute, Algo/Zone/LFO/effect knob/ON, octave and pattern-next targets through `performance::apply` and asserting the kit mailboxes; the existing main unit test still pins `kit_dirty`.
  - P2 tautological kind assertion and `==` on catalogue variants: removed the impossible `TargetKind` disjunction and replaced the `Tempo` and selector-kind comparisons with `matches!`.
  - P2 repeated algorithm count: added shared `state::ALGO_COUNT` derived from `acid_core::fm::ALGORITHMS.len()` and used it in performance selectors, state clamping, persist sanitize and the FM face (removed the local `32`).
  - P2 LFO 2 destination cycling: Note "next" now calls `Dest::next_on`; allowed-list helpers stay for absolute positioning only.
  - P2 stale drum-face comment fixed; guide/tooltip Escape wording now says Escape closes a card first and a second Escape cancels the pending pick; dead `ui::learn::{heard,bind}` wrappers removed (`heard_capture` kept for the panel).
  - P2 unreachable selector writes in `apply_dial` removed; selector mutations now live only in `apply_selector_index`.
  - `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `./docs/guide/check.sh` all green after the fixes.

- **Follow-up (user testing): Ctrl-held mnemonic reveal.** Replaced the Shift-only table with
  `LETTER_SHORTCUTS`/`ShortcutModifier` (`Shift`, `Ctrl`) so `shortcut_for` and `mnemonic` read one mapping:
  `Ctrl+S` now comes from the table, while `Ctrl+C`/`Ctrl+V` entries carry `shortcut: None` because
  egui-winit delivers them as clipboard events. `switch_key` passes the held modifier's letter to
  `transport_button_revealed`, filtering to labels that print it: holding Ctrl underlines `C` on `COPY`
  and `S` on `SAVE` (`PASTE` has no `V` in its caption, and holding both modifiers reveals neither).
  Added unit coverage and `holding_ctrl_reveals_ctrl_shortcut_letters_and_release_returns_the_legend`
  live test; updated `15-keyboard.md` and the `check.sh` pin. `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and
  `./docs/guide/check.sh` all green.

- **Follow-up (user testing): PASTE availability and greyed disabled state.** Added
  `PanelState::clipboard_has_pattern`; `dispatch::clipboard` updates it on copy/paste events, `main` polls the OS
  clipboard (via `arboard`) on a 250 ms tick so a copy in another window lights the key, and `ui::mod` draws PASTE lit
  and clickable only when true, otherwise greyed out and unclickable with `transport_button_disabled` (no mnemonic
  reveal). `switch_key` appends a missing shortcut letter while its modifier is held, so PASTE shows and underlines `V`
  only while enabled and Ctrl-held. Added `Clip::is_pastable`, live tests for disabled/enabled click and grey/lit/Ctrl
  reveal, and updated `15-keyboard.md`, `21-copy-and-paste.md`, tips and `check.sh`. Gates green.

- **Follow-up (user testing): mapping card scrolling and blank-face click.** Widened the mapping card scrollbar
  from 4 to 12 design pixels, made it clickable/draggable on its track, and changed wheel/trackpad handling to
  accumulate fractional pixel deltas into whole rows (so small trackpad moves no longer round to zero); the wheel
  now works anywhere over the card. The card face takes its own clicks, so a click on a blank area inside the
  card no longer dismisses it. Added live tests for blank-click survival, trackpad accumulation, track width,
  track click and thumb drag; updated `14-midi.md` and the `check.sh` pin.
