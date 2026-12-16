# MIDI effects — delay, chord generator and arpeggiator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** add three MIDI effects — a tempo-synced note delay, a chord generator and an arpeggiator — to the two per-track
slots, processing the track's pattern steps and live notes before its voices.

**Architecture:** a new `acid-core::midi_fx` module owns the note-event scheduler and the three pure effect processors.
The existing pitched players (303, mono sampler, poly sampler) gain a MIDI-effect path around their voices while their
existing no-effect path stays untouched. `acid-app` appends the three kinds to the slot catalogue, filters the picker for
track/global/drum rows, builds the audio-thread settings from slots, and bumps the save file to version 27.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (eframe/egui 0.37, cpal, midir, serde), cargo
test/clippy/fmt, mdBook.

**Spec:** `docs/superpowers/specs/2026-12-15-midi-effects-design.md`. Read it first; its builder-check settlements and
the design decisions are binding.

**Base:** `main` at `a7a8047`; work on branch `phase-24-midi-effects` (design doc commits `a9dc808` + `3feba37`).

## Global Constraints

- **No allocation or lock on the audio path.** All note buffers, held-note tables, arpeggiator steps and delay repeats are
  fixed arrays; `tests/no_alloc.rs` grows a window with MIDI effects active and must stay at zero.
- **No-effect bit-exactness.** With no MIDI effect active (audio kinds or `ON` off), the 303, samplers, drums and patterns
  produce the same samples, slides, lengths, LFO retriggering and `REVERSE` behaviour as today.
- **Track-only, pitched-only.** MIDI kinds are offered on `ACID`, `SAMPLER` and `POLYSAMPLER` track rows; `GLOBAL` rows and
  `DRUMS` track rows offer audio kinds only, and a loaded/hand-edited MIDI kind there is sanitized to that slot's default
  audio kind.
- **Dry recording only.** Step entry/recording writes the played input note; generated chord/arp/delay notes never enter
  the pattern, clipboard or bank.
- **One catalogue per kind.** Append `MidiDelay`, `Chord`, `Arpeggiator` after `Compressor`; old indices 0–6 and
  `EffectKind::DEFAULT_SLOTS = [Reverb, Delay]` stay unchanged. `Division` is the only tempo-division list.
- **Copy rules.** No `_` arm or `==`/`!=` on catalogue enums (`EffectKind`, `DeviceKind`, `ChordType`, `ChordSpread`,
  `Division`); use written-out matches / `index()`. No new font glyphs. No dead `pub fn`.
- **Save-file contract.** `SavedSlot` fields and order do not change; `SAVE_VERSION` moves 26 → 27 with a version note.
- **The face reads no private helpers as proof:** slot/picker changes get live tests through `draw_panel`; audio changes
  get `renderer`/`mixer`/`no_alloc` tests; core effects get unit tests.
- **AGENTS traps:** trust `cargo check/test` over stale LSP findings; re-read anchors after any formatter/rewrite; one
  cargo writer at a time; gates every task: `cd rust && cargo fmt && cargo test --workspace && cargo clippy --workspace
  --all-targets -- -D warnings && cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **A track with no MIDI effect changing sound.** Tasks 4, 5 and 7 — existing engine/sampler/poly/drum tests stay green,
   bit-identical sample tests for a no-effect track, and a MIDI slot in a neighbouring slot leaves audio untouched.
2. **Timing drifting with block size or UI frame rate.** Tasks 2, 3, 4 and 7 — delay echoes and arp ticks land on identical
   sample offsets at block sizes 1, 17 and 64; live note edges at block boundaries do not retime pattern events.
3. **Note-off collisions / stuck notes.** Tasks 3, 4, 5 and 7 — tokens distinguish overlapping repeats, chord children and
   arp notes; flush/bypass/kind change/stop/pause releases only the notes the effect generated and clears pending events.
4. **A held chord or fast pattern exhausting fixed buffers.** Tasks 2, 3 and 7 — held/pending capacities clamp cleanly,
   excess events drop without allocation or panic, and a chord -> arp chain on a mono 303 still plays in order.
5. **Picker/filter drift or a stale global/drum slot.** Tasks 6 and 8 — track picker offers 10 kinds, global and drum offer
   7, routing/sidechain controls absent on MIDI rows, `TRK` send inert for a MIDI slot, and v26 migration/hand-edited
   global/drum MIDI kinds repair correctly.
6. **Phase-23 slot invariants and old saves.** Tasks 6, 8 and 9 — old `EffectKind` indices/captions/launch/defaults stay
   pinned, `SavedSlot` fields/order unchanged, version pin moves to 27, old v26 documents open unchanged and guide pins
   remain green.
7. **Arp phase / hold semantics under transport and late notes.** Tasks 3, 4 and 5 — first tick on empty->non-empty,
   adding notes does not reset phase, `DOWN` reverses the whole octave list, `HOLD` latches until next new note or flush,
   stopped keys still audition while paused effects are suspended until resume.

## What is wrong today

- The two track slots only host audio engines (`EffectKind` has seven kinds) and process the machine's output in
  `audio/mixer.rs`; there is no note-event layer before the voices.
- Live MIDI/waiting-note state stores only the note number set (`Notes`), with one block-level `midi_velocity` and one
  waiting queue; an audio-side MIDI effect needs per-note presses/releases with velocities.
- Pattern timing lives inside each machine's `Sequencer`/`Performer` (`Voice::step`, `MonoPlayer`, `PolyPlayer`), so passing
  pattern notes through an effect before the voice needs a shared note-event seam without changing the no-effect path.
- On the face, the slot picker and mixer rows assume every kind is an audio effect with routing, sends and an engine; adding
  MIDI kinds needs filtering, a MIDI row painter and inert audio send handling.

## Design summary

- **Scope:** `ACID`, `SAMPLER`, `POLYSAMPLER` tracks. Slot 1 then slot 2 MIDI kinds chain before the voices; audio kinds
  remain post-voice and coexist; `DRUMS` stays dry. `ON` bypasses; kind/bypass/stop/pause flush pending/sounding generated
  notes. Step recording remains dry.
- **Core:** `acid-core::midi_fx` defines `ChordType`, `ChordSpread`, `midi_fx::Setting`, a fixed-capacity `TrackFx` with
  sample-accurate `process(samples, EventBuffer)`, `source_on/off`, and `flush`. The three processors follow the exact
  values in the spec: delay `TIME`/`FDBK`/`GATE` with fixed `GATE × TIME` echoes, chord types/spreads/strum, arp
  rate/gate/octaves/order/hold/phase rules.
- **Machine integration:** each pitched machine gets `set_midi_fx([Option<Setting>; 2])` and raw `midi_note_on/off(note,
  velocity, accent)` entry points; its performer wrapper converts pattern steps into timed source notes (303: one grid cell,
  slides ignored while active; samplers: whole-cell lengths), runs `TrackFx`, splits `render` at timed output events and
  triggers the existing voices. No-effect path delegates to the existing performer unchanged.
- **Face/catalogue:** append MIDI kinds at 7–9 with captions `MIDI DELAY`/`CHORD`/`ARPEGGIATOR`, knob/switch captions and
  launch positions; picker filters by target/device kind; MIDI row shows three knobs, switches, `ON`, no routing/sidechain;
  `TRK` send for that slot is inert with an explanatory tip; tooltips describe the effects.
- **App wiring/persistence:** `Parameters` carries the two MIDI settings built from slots; `Notes` stores per-note
  velocity and renderer diffs live press/release edges for active chains; mixer skips MIDI slots and builds no engine;
  `SAVE_VERSION` 27 with global/drum sanitize; guide pages 25/26/27/20, `EAR_TESTING.md`, README, `check.sh` and the
  effect-picker picture move with the face.

## Tests that make it safe

- `acid-core`: `midi_fx` unit tests for catalogues/parameters, scheduler/block-size independence, delay/chord/arp/chain,
  caps and flush; engine and sampler/poly integration tests for pattern/live routes, slide/bit-exact no-effect behavior,
  chain chord->arp on a mono 303, stop flush.
- `acid-app`: `effects.rs` catalogue tests; `effect_picker`/`mixer_live` tests for filtering/layout/captions/controls;
  `tips` tests for the new descriptions; `state.rs` per-note velocity tests; `renderer`/`mixer` tests for MIDI slot
  transparency and slot mapping; `no_alloc` window with MIDI slots active; `persist` version/migration/round-trip/sanitize tests.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## File Structure

- **Core:** create `rust/crates/acid-core/src/midi_fx.rs`; modify `rust/crates/acid-core/src/lib.rs`,
  `rust/crates/acid-core/src/engine.rs`, `voice.rs` if the performer adapter needs it, `sampler.rs`; tests
  `rust/crates/acid-core/tests/{midi_fx,engine_midi_fx,sampler,poly_sampler}.rs` and unit tests beside `midi_fx`.
- **App state/audio:** modify `rust/crates/acid-app/src/state.rs` (`Notes`, `Parameters`), `midi/message.rs`, `effects.rs`,
  `audio/renderer.rs`, `audio/mixer.rs`, `ui/mod.rs` (computer keyboard velocity default if needed), `persist.rs`; tests
  `state_live.rs`/`renderer.rs`/`mixer.rs`/`no_alloc.rs`/`persist.rs`.
- **App face:** modify `ui/effect_picker.rs`, `ui/mixer_panel.rs`, `ui/tips.rs`, `device.rs` for
  `DeviceKind::accepts_midi_fx`; tests `mixer_live.rs`, `tips_live.rs`, `panel_layout.rs` if card fit changes.
- **Book:** modify `docs/guide/src/25-the-effects.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `20-reference.md`, `EAR_TESTING.md`, `README.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`, retake
  `docs/guide/src/img/effect-picker.png` (and `mixer.png` if the default console face changes — it should not).

---

### Task 1: MIDI-effect parameter catalogues

**Files:**
- Create: `rust/crates/acid-core/src/midi_fx.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`
- Test: unit tests in `midi_fx.rs` (or `acid-core/tests/midi_fx.rs`)

**Interfaces:**
- `pub const MAX_HELD_NOTES: usize = 32;`
- `pub const MAX_PENDING_EVENTS: usize = 64;`
- `pub const MAX_EVENT_BUFFER: usize = 64;`
- `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub enum ChordType { Fifth, Major, Minor, Suspended, Seventh, MinorSeventh }`
  with `pub const ALL: [ChordType; 6]`, `index(self) -> usize`, `from_index(usize) -> Self`, `label(self) -> &'static str`,
  `intervals(self) -> &'static [i8]` (values from the spec).
- `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub enum ChordSpread { Close, Open, Wide }` with `ALL`, `index`,
  `from_index`, `label`.
- `#[derive(Copy, Clone, Debug, PartialEq)] pub enum Setting { MidiDelay { time: Division, feedback: f32, gate: f32 },
  Chord { chord: ChordType, spread: ChordSpread, strum_ms: f32, down: bool },
  Arpeggiator { rate: Division, gate: f32, octaves: u8, down: bool, hold: bool } }` with clamping constructors
  `Setting::midi_delay(time, feedback, gate)`, `Setting::chord(chord, spread, strum_ms, down)` and
  `Setting::arpeggiator(rate, gate, octaves, down, hold)` (`feedback 0..=1`, `gate 0..=1`, `strum_ms 0..=100`,
  `octaves 1..=4`).

- [x] **Step 1: Write the failing catalogue tests** naming exact values:
  `chord_types_pin_their_intervals` (`Fifth=[0,7]`, `Major=[0,4,7]`, `Minor=[0,3,7]`, `Suspended=[0,5,7]`,
  `Seventh=[0,4,7,10]`, `MinorSeventh=[0,3,7,10]`), `chord_spread_lifts_the_expected_tones`
  (`Close=[0,4,7]`, `Open=[0,4,19]`, `Wide=[0,16,19]` for Major; `Open`/`Wide` coincide for Fifth),
  `settings_clamp_continuous_fields`, and `catalogues_round_trip_and_are_named` (ASCII labels, distinct names).
- [x] **Step 2: Run** `cargo test -p acid-core --lib midi_fx` → FAIL (module/variants missing).
- [x] **Step 3: Implement** the catalogue and `Setting` type in `midi_fx.rs`; declare `pub mod midi_fx;` in `lib.rs`.
- [x] **Step 4: Re-run** the unit tests → PASS; existing workspace still compiles.
- [x] **Step 5: Commit** — `feat(core): add MIDI-effect parameter catalogues`.

### Task 2: Sample-accurate note scheduler and MIDI delay

**Files:**
- Modify: `rust/crates/acid-core/src/midi_fx.rs`, `src/lib.rs`
- Test: `rust/crates/acid-core/tests/midi_fx.rs`

**Interfaces:** (consumes Task 1's `Setting`/`Chord*`)
- `pub type Token = u32;`
- `#[derive(Copy, Clone, Debug, PartialEq, Eq)] pub struct NoteEvent { pub token: Token, pub note: u8, pub velocity: u8,
  pub accent: bool, pub on: bool }`
- `#[derive(Copy, Clone, Debug, PartialEq, Eq)] pub struct TimedNoteEvent { pub at: u32, pub event: NoteEvent }`
- `pub struct EventBuffer` with `new()`, `len()`, `is_empty()`, `get(index) -> Option<TimedNoteEvent>`; fixed capacity
  `MAX_EVENT_BUFFER`.
- `pub struct TrackFx` with `new()`, `configure(&mut self, slots: [Option<Setting>; 2], bpm: f32, sample_rate: f32)`,
  `source_on(&mut self, token: Token, note: u8, velocity: u8, accent: bool, length: Option<u32>)`,
  `source_off(&mut self, token: Token)`, `process(&mut self, samples: u32, out: &mut EventBuffer)`,
  `flush(&mut self, out: &mut EventBuffer)`.
- `process` emits outputs in nondecreasing `at` (`0 <= at < samples`) without allocating and retains future deadlines;
  `source_on/off` events are at the current sample before `process`; `flush` emits offs at `at = 0` for all sounding output
  notes and clears pending/held state.

- [x] **Step 1: Write the failing scheduler/delay tests**:
  - `a_track_with_no_effect_passes_source_notes_through_unchanged` (on/off timing, velocity, accent, token).
  - `midi_delay_echoes_at_the_division_with_a_fixed_gate` (`Time = 1/16` at 120 BPM/48 kHz → 6000 samples; echoes at
    6000, 12000, ...; length `GATE × TIME`; velocity falls with `FDBK`; unique tokens).
  - `midi_delay_zero_feedback_has_no_echoes`.
  - `midi_delay_dry_note_off_leaves_scheduled_echoes_running`.
  - `flushing_a_delay_releases_every_sounding_echo_and_clears_pending`.
  - `processing_in_different_block_sizes_lands_events_on_the_same_samples` (drive `process` in 1/17/64-sample spans;
    compare absolute sample offsets).
- [x] **Step 2: Run** `cargo test -p acid-core --test midi_fx` → FAIL (types/methods missing).
- [x] **Step 3: Implement** the fixed-capacity scheduler and MIDI DELAY processor; use `Division::seconds(bpm)` ×
  `sample_rate` rounded to samples; clamp/drop excess entries cleanly.
- [x] **Step 4: Re-run** → PASS; workspace compiles.
- [x] **Step 5: Commit** — `feat(core): schedule MIDI note events and add the MIDI delay`.

### Task 3: Chord, arpeggiator and chaining

**Files:**
- Modify: `rust/crates/acid-core/src/midi_fx.rs`
- Test: `rust/crates/acid-core/tests/midi_fx.rs`

**Interfaces:** (consumes Task 2 `TrackFx`/`EventBuffer`; produces `TrackFx::configure` handling `[Option<Setting>; 2]`)
- `TrackFx::process` feeds slot 1's outputs into slot 2 when both are MIDI settings; audio/`None` slots are transparent.
- Exact semantics from the spec: chord intervals/spread/strum/UP-DOWN; arp first tick on empty→non-empty, free-running
  phase, OCTAVES 1..=4, `DOWN` exact reverse, gate non-overlapping, HOLD latch; bypass/kind/stop/pause flush.

- [x] **Step 1: Write the failing processor tests**:
  - `chord_types_emit_their_documented_intervals_and_drop_duplicate_and_out_of_range_pitches`
  - `chord_spread_places_open_and_wide_voices`
  - `chord_strum_offsets_starts_and_note_off_covers_every_child`
  - `arp_walks_up_across_octaves_and_down_reverses_the_whole_list`
  - `arp_first_tick_fires_on_the_first_note_and_adding_notes_does_not_reset_phase`
  - `arp_gate_ends_notes_before_the_next_tick_and_hold_latches_until_a_new_note`
  - `chord_then_arp_in_two_slots_emits_a_sequence`
  - `bypass_passes_dry_notes_and_overflow_drops_without_growing`
  - `a_live_note_that_arrives_while_arp_runs_joins_without_retriggering`
- [x] **Step 2: Run** `cargo test -p acid-core --test midi_fx` → FAIL (chord/arp not implemented).
- [x] **Step 3: Implement** the CHORD and ARPEGGIATOR processors and slot chaining in `TrackFx`.
- [x] **Step 4: Re-run** → PASS; verify no allocation in processor paths (no `Vec`/boxed collections).
- [x] **Step 5: Commit** — `feat(core): add chord and arpeggiator MIDI effects`.

### Task 4: 303 engine note pipeline

**Files:**
- Modify: `rust/crates/acid-core/src/engine.rs` (and `voice.rs` only if the performer adapter needs a narrow hook)
- Test: create `rust/crates/acid-core/tests/engine_midi_fx.rs`

**Interfaces:** (consumes Task 3 `TrackFx`/`Setting`)
- `Engine::set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2])`
- `Engine::midi_note_on(&mut self, note: u8, velocity: u8, accent: bool)`
- `Engine::midi_note_off(&mut self, note: u8)`
- `Engine::stop`/`pause` flush MIDI-effect state; no active MIDI settings runs the existing `Voice::step` path unchanged.

- [x] **Step 1: Write failing engine tests** in `tests/engine_midi_fx.rs`:
  - `a_303_with_no_midi_effect_is_unchanged` (existing pattern output bits equal with `set_midi_fx([None, None])` and
    calls with all-off/audio settings).
  - `a_303_midi_delay_echoes_a_pattern_step` (a single step produces later echo energy at the division; zero feedback does
    not).
  - `a_303_chord_then_arp_plays_the_chord_tones_in_turn` (two MIDI effect slots; dominant pitch/window differs across
    arp ticks; a single-note pattern or live chord through `midi_note_on`).
  - `a_303_slide_is_ignored_while_a_midi_effect_is_active_and_restored_when_bypassed`.
  - `stopping_or_pausing_the_303_flushes_delay_and_arp_notes`.
  - `bypassing_or_changing_a_midi_slot_releases_its_scheduled_notes`.
- [x] **Step 2: Run** `cargo test -p acid-core --test engine_midi_fx` → FAIL (methods missing).
- [x] **Step 3: Implement** the 303 performer wrapper: pattern steps become one-grid-cell timed source notes; live calls
  become `source_on/off` tokens; `render` splits at `TrackFx` output offsets and triggers `Voice`; no-effect delegate stays
  bit-identical.
- [x] **Step 4: Re-run** `cargo test -p acid-core --test engine_midi_fx` and existing engine/voice tests → PASS.
- [x] **Step 5: Commit** — `feat(core): route 303 notes through MIDI effects`.

### Task 5: Sampler and PolySampler note pipeline

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`, `rust/crates/acid-core/tests/poly_sampler.rs`

**Interfaces:** (consumes Task 3; mirrors Task 4)
- `Sampler::set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2])`, `Sampler::midi_note_on/off(...)`.
- `PolySampler::set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2])`, `PolySampler::midi_note_on/off(...)`.
- `SamplerMachine` adapter maps scheduled output notes onto token-owned voices (`strike`/`release_note`) without mixing
  generated notes with existing keyboard ownership; pattern input durations use mono step lengths and poly note lengths;
  existing no-effect `MonoPlayer`/`PolyPlayer` path stays unchanged.

- [x] **Step 1: Write failing integration tests**:
  - `a_sampler_with_no_midi_effect_keeps_its_slide_and_length_behaviour` (existing behavior plus `set_midi_fx([None,None])`).
  - `a_sampler_chord_plays_all_generated_voices_from_one_step`.
  - `a_sampler_midi_delay_echoes_pattern_notes_and_live_keys`.
  - `a_poly_sampler_arp_plays_held_notes_in_order`.
  - `a_poly_sampler_note_length_through_an_arp_holds_for_its_cells`.
  - `stopping_a_sampler_flushes_scheduled_midi_effect_notes`.
- [x] **Step 2: Run** targeted tests → FAIL (methods missing).
- [x] **Step 3: Implement** the shared sampler note adapter and both wrappers, with fixed-capacity token/voice tables.
- [x] **Step 4: Re-run** sampler, poly sampler and existing LFO/note-length tests → PASS.
- [x] **Step 5: Commit** — `feat(core): route sampler patterns and keys through MIDI effects`.

### Task 6: Slot catalogue, picker and MIDI-effect face row

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs`, `device.rs`, `ui/effect_picker.rs`, `ui/mixer_panel.rs`, `ui/tips.rs`
- Test: `rust/crates/acid-app/tests/mixer_live.rs`, `tips_live.rs`, `panel_layout.rs` (and unit tests in `effects.rs`)

**Interfaces:** (consumes Task 1 `ChordType`/`ChordSpread`/`Setting`, `Division`)
- `EffectKind::ALL: [EffectKind; 10]`, new variants `MidiDelay`, `Chord`, `Arpeggiator`; `EffectKind::is_midi(self) -> bool`
  and `EffectKind::midi_setting(self, slot: &EffectSlot) -> Option<midi_fx::Setting>` written out exhaustively.
- `DeviceKind::accepts_midi_fx(self) -> bool` (Acid/Sampler/PolySampler true, Drums false) and one picker predicate
  `EffectKind::offered_for(self, global: bool, kind: DeviceKind) -> bool`.
- Captions/launch values: `MIDI DELAY` `["TIME","FDBK","GATE"]` launch
  `[position_of(Division::Eighth, &Division::ALL), 0.5, 0.5]`, switches `[None,None]`; `CHORD`
  `["TYPE","SPREAD","STRUM"]` launch
  `[position_of(ChordType::Major, &ChordType::ALL), position_of(ChordSpread::Close, &ChordSpread::ALL), 0.0]`, switch
  `UP`/`DOWN`; `ARPEGGIATOR` `["RATE","GATE","OCTAVES"]` launch
  `[position_of(Division::Sixteenth, &Division::ALL), 0.5, 0.0]`, switches `UP`/`DOWN` + `HOLD`.
- `EffectKind::says` descriptions for all three; `tips::Control` wording for `MixTrackSlots` / send knob says a MIDI slot has
  no audio send; picker rows filtered and `picker_rows`/`picker_rect` adapt to the allowed rows; routing key hidden when
  the current kind is MIDI; MIDI row paints knobs/switches/`ON` with no routing/sidechain controls.

- [x] **Step 1: Update/add failing catalogue and live tests**:
  - `effects::the_finished_catalogue_is_pinned_in_order` grows to 10 with new kinds at 7–9 and old captions/launch/defaults
    unchanged; `effect_kinds_map_to_midi_settings` checks knob/switch mapping and off/disabled `None`.
  - `mixer_live` picker tests: `TRACK` on Acid/Sampler/Poly lists 10, `GLOBAL` and `DRUMS` list 7; card fits at 0.65×;
    selecting a MIDI kind hides routing; MIDI row paints three captions, switches and `ON`; clicking `ON` bypasses; `TRK`
    send tip explains inert send.
  - `tips::the_midi_effect_kinds_explain_themselves` checks each `says` sentence and new captions.
- [x] **Step 2: Run** targeted tests → FAIL.
- [x] **Step 3: Implement** the catalogue additions, `midi_setting`, picker filtering/layout, MIDI row painter and tips.
- [x] **Step 4: Re-run** `mixer_live`, `tips_live`, `panel_layout`, `effects` tests → PASS; existing audio effect picker
  tests updated only where the track list grew.
- [x] **Step 5: Commit** — `feat(app): offer MIDI effects in track slots`.

### Task 7: State, renderer and mixer wiring

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`, `midi/message.rs`, `audio/renderer.rs`, `audio/mixer.rs`,
  `ui/mod.rs` (computer-key velocity default if needed)
- Test: `tests/state_live.rs`/unit tests in `state.rs`, `tests/renderer.rs`, `tests/mixer.rs`, `tests/no_alloc.rs`

**Interfaces:** (consumes Task 4–6)
- `Notes` stores per-note velocity (packed or paired atomic slots): `press_with_velocity(note, velocity)`,
  `iter_with_velocity()`, `last_with_velocity()`, `velocity(note)`; existing `press/last/iter/release` stay. MIDI
  `message::handle` records the actual velocity; UI keyboard uses the default velocity.
- `Parameters` gains `midi_fx: [Option<acid_core::midi_fx::Setting>; 2]`, built once per block in `SharedState::snapshot`
  through `EffectKind::midi_setting`.
- `AudioRenderer` calls `set_midi_fx` on each pitched machine, diffs live held notes with velocities into
  `midi_note_on/off` while a chain is active, seeds held notes when a chain activates, and flushes on stop/pause; the legacy
  `service_note` path stays for no active MIDI effect. Device `MUTE` remains an audio gain and does not flush note effects.
- `audio/mixer.rs` builds no engine for MIDI kinds and treats a MIDI slot as transparent audio-wise; its `TRK` send has no
  effect while the other slot’s audio send/routing still works.

- [x] **Step 1: Write failing tests**:
  - `state::notes_keep_each_notes_velocity_and_release_only_its_own` plus `midi::message` velocity test.
  - `renderer` test: a pitched machine with active MIDI settings receives `midi_note_on/off` edges from live held notes and
    pattern events; inactive/audio slot path stays bit-exact; block-size independence of rendered MIDI-effect timing.
  - `mixer`: an audio slot in slot 1 still processes while slot 2 holds a MIDI kind; MIDI slot send knob does not alter
    audio; global audio slots unchanged.
  - `no_alloc`: extend the sampler (and acid) window to set both track slots to MIDI effects (one delay, one arp/chord),
    press keys, play transport, and assert `count() == 0`.
  - `step_entry_and_recording_write_the_dry_note_while_a_chord_or_arp_plays` (live test through `draw_panel` with `STEP`
    or shift/roll open: the pattern receives the played note once, not generated children).
  - `muting_a_track_keeps_its_midi_effects_running_for_the_unmute` (device `MUTE` is audio-only; unmute rejoins the running
    delay/arp state).
- [x] **Step 2: Run** targeted tests → FAIL (`midi_fx` params/velocity/params fields missing).
- [x] **Step 3: Implement** per-note velocity, `Parameters.midi_fx`, renderer live-edge/flush wiring, mixer transparent
  MIDI slots.
- [x] **Step 4: Re-run** `renderer`, `mixer`, `state_live`, `no_alloc` and existing tests → PASS.
- [x] **Step 5: Commit** — `feat(app): wire MIDI effects into the renderer and mixer`.

### Task 8: Persistence version 27

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`

**Interfaces:** (consumes Task 6 catalogue)
- `SAVE_VERSION: u32 = 27` with the version note; `SavedSlot` fields/order unchanged; existing kind bytes 0..6 unchanged.
- `sanitize_slot`/device sanitization repairs a `MidiDelay`/`Chord`/`Arpeggiator` kind on a `GLOBAL` slot or a `DRUMS`
  device's track slot to that slot's default audio kind (`DEFAULT_SLOTS[slot]`), writing the repair back; pitched track
  slots retain MIDI kinds. `SavedSlot` round-trips new kinds, knobs, switches and `on` state.

- [x] **Step 1: Write failing persistence tests**:
  - version pin renamed to `the_save_version_is_pinned_at_twenty_seven`; update v24/v25/v26 migration messages to 27.
  - `a_v26_document_opens_with_its_audio_slots_unchanged` (old kinds/indices/defaults).
  - `midi_slot_kinds_round_trip_through_track_slots` (all three kinds; knobs/switches/on preserved).
  - `a_saved_global_or_drum_midi_kind_is_repaired_to_audio` (hand-edited `SavedSlot.kind` 7..9 on global and drum; load and
    rebuild; repaired to default audio kind).
  - `the_old_effect_kind_indices_are_pinned` (0..6 values unchanged).
- [x] **Step 2: Run** `cargo test -p acid-app --test persist` → FAIL.
- [x] **Step 3: Implement** the version bump, version note, slot/device sanitize for MIDI kinds and any fixture updates.
- [x] **Step 4: Re-run** persistence and full workspace tests → PASS.
- [x] **Step 5: Commit** — `feat(persist): save version 27 with MIDI effect slots`.

### Task 9: Book, ear checks, README and pictures

**Files:**
- Modify: `docs/guide/src/25-the-effects.md`, `20-reference.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `docs/guide/src/img/README.md`, `docs/guide/check.sh`, `EAR_TESTING.md`, `README.md`
- Retake: `docs/guide/src/img/effect-picker.png` (track picker now has 10 rows); retake `mixer.png` only if the default
  console face changes (it should not).

**Interfaces:** (consumes Task 6–8 face/persistence)
- Document the three MIDI effects, their captions/controls, track-only/pitched-only rule, `ON` bypass, dry recording,
  `TRK` send inert, transport flush/hold/pause behaviour, no automatic pattern writing, and the new save version.
- `check.sh` pins `MIDI DELAY`, `CHORD`, `ARPEGGIATOR`, their knob/switch captions and exact behavioural sentences from the
  guide (track-only/pitched-only, dry recording, bypass, transport flush, `TRK` send inert). `EAR_TESTING.md` adds
  listening checks for delay echoes, chord intervals/strum, arp order/octaves/hold and the chord → arp chain; README lists
  the MIDI effects in the effects feature.
- Picture retake through the documented Xvfb recipe; update `img/README.md` row with the new session/state.

- [x] **Step 1: Update the guide pages and pins**; run `./docs/guide/check.sh` → FAIL until both pages and pins match.
- [x] **Step 2: Retake `effect-picker.png`** on a verified ≥2000×1400 display with fresh scratch dir, window 1960×1340,
  pointer parked; record the command/state in `img/README.md`. Confirm default `mixer.png`/`sampler-face.png`/`poly-face.png`
  still match (no default face change) and do not retake them.
- [x] **Step 3: Re-run** `./docs/guide/check.sh` → PASS.
- [x] **Step 4: Commit** — `docs: document MIDI effects and update the picker picture`.

### Task 10: Round review

**Files:** entire branch; no new code except fixes from findings.
**Interfaces:** the plan's Tasks 1–9, spec and `AGENTS.md`.

- [x] **Step 1:** Run the gates before review: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh`.
- [x] **Step 2:** Dispatch a fresh read-only subagent against the full `git diff main...HEAD` written to a file, the
  plan's Files/Interfaces blocks, `AGENTS.md` and the approved spec. Ask for findings with severity and file:line.
- [x] **Step 3:** Re-grade findings; fix Critical/Important with RED→GREEN tests, record deferred minors and rulings in
  `## Progress`, re-run all gates, commit, and leave the branch ready for PR.

## Non-goals

- No MIDI effects on drum rows or `GLOBAL` slots; no new device kind or face row.
- No recording/generated-note printing into patterns; no scale-aware chord/arp, random arp modes, chord learning, MPE,
  external MIDI output, MIDI CC effects or automation.
- No swing inside MIDI effects, no fractional note lengths, no polyphonic 303, no changes to audio effect behaviour/defaults
  or Phase 23 LFO behaviour.
- No new font glyphs, no new migration for fields not added (`SavedSlot` layout unchanged).

## Progress

- **Plan written** 2026-12-15 on branch `phase-24-midi-effects` cut from `main` at `a7a8047` (design doc commits
  `a9dc808` + `3feba37`). No tasks implemented yet; the builder-check questions are recorded and settled in the spec.

- **Task 1: complete** — created `midi_fx.rs` catalogues (`ChordType`, `ChordSpread`, `Voicing`, `Setting`, caps) and
  unit tests; RED observed (`cargo test -p acid-core --lib midi_fx` failed on missing types), GREEN 4/4. Gates:
  `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
  Commit: `feat(core): add MIDI-effect parameter catalogues`.

- **Task 2: complete** — implemented `EventBuffer`, `NoteEvent`, `Token`, `TrackFx` scheduler (fixed pending queue, source
  note table/expiry, pass-through, MIDI delay) plus the chord/arp state machine scaffolding in the same module (exercised
  by Task 3). Tests in `acid-core/tests/midi_fx.rs`: RED observed (unresolved types), GREEN 6/6; full gates green.
  Commit: `feat(core): schedule MIDI note events and add the MIDI delay`.
  - Ruling: MIDI delay caps at 16 repeats (`MAX_DELAY_ECHOES`), drops the remainder when pending capacity is short, and
    uses accent threshold 100 (`ACCENT_VELOCITY_THRESHOLD`, matching the app's MIDI accent threshold) — the spec left the
    exact count/limit to the builder. Cost if wrong: an echo tail longer than 16 repeats or a threshold different from
    the app's MIDI accent mapping.
  - Ruling: `EventBuffer`/`TrackFx` implement `Default` (clippy `new_without_default`); no behaviour cost.

- **Task 3: complete** — added the nine named processor tests in `acid-core/tests/midi_fx.rs` (chord intervals/spread/strum,
  arp order/octaves/phase/gate/hold, chord→arp chain, bypass, overflow caps, live-note join). All 15 `midi_fx` tests pass;
  full gates green. Deviation: because the chord/arp processor state machine was implemented with the shared scheduler in
  Task 2 (ledgered there), Task 3's tests passed on first run rather than failing; no new production code was needed.
  Commit: `feat(core): add chord and arpeggiator MIDI effects`.
  - Ruling: chord children with a known `length` end at `child_start + length` (duration preserved through strum), while
    an explicit `source_off` cancels pending strummed starts and releases sounding children; arp skips generated octave
    pitches above MIDI 127 rather than clamping them — the spec's "preserving each note's own duration" and "note-off
    covers all generated notes" left the pattern-vs-live split to the builder. Cost if wrong: strummed pattern chords
    hold per-note durations rather than all ending at the cell boundary, and extreme arp octaves can drop notes.

- **Task 4: complete** — `Engine` gained `set_midi_fx`, `midi_note_on/off`, an allocation-free `AcidPerformer` bridge
  (no-effect delegates to `Voice` unchanged; active routes pattern steps/live notes through `TrackFx` and splits render
  at output offsets), stop/pause flush, and active-chain tempo updates. Created `acid-core/tests/engine_midi_fx.rs` with
  the six named tests: RED observed (missing methods), GREEN 6/6; full workspace/clippy/fmt gates green.
  Commit: `feat(core): route 303 notes through MIDI effects`.
  - Ruling: under an active MIDI effect each sounding pattern step is closed by `source_off` at the next step boundary
    (including swing boundaries) rather than precomputing a cell length; `SLIDE` flags are ignored while active and the
    no-effect path still calls `Voice::step` bit-for-bit. Cost if wrong: a step's held length is exactly the grid cell
    at the current tempo/swing, so an effect cannot know a rest's length ahead of time.
  - Ruling: `Engine` tracks a `paused` flag and suppresses `midi_note_on/off` while paused (stop keeps live audition);
    the app must re-seed physically held keys on resume. Cost if wrong: a direct core caller holding keys across pause
    needs to re-send `midi_note_on` after `resume`.

- **Task 5: complete** — added `FxBridge`/`FxVoiceMap` and fixed-capacity `MonoPatternFx`/`PolyPatternFx` adapters in
  `sampler.rs`; both samplers gained `set_midi_fx`, `midi_note_on/off`, active-aware `note_on/off`, tempo propagation and
  stop/pause/bridge flush. Output notes map through `SamplerMachine::strike`/`release_note` (token-owned `Owner::Seq`
  voices), never touching keyboard-owned voices. Added the six named tests to `tests/sampler.rs` and
  `tests/poly_sampler.rs`: RED observed (missing methods), then sampler 49/49 and poly_sampler 19/19; full workspace,
  clippy and fmt gates green. Commit: `feat(core): route sampler patterns and keys through MIDI effects`.
  - Ruling: active pattern durations are enforced by source_off at the cell countdown boundary (mono step length / poly
    note length) rather than precomputing a sample length, so swing boundaries and holds through rests stay exact; live
    keys use their MIDI number as the source token and pattern notes use a separate counter. Cost if wrong: an effect
    sees a pattern note's off only at its cell boundary, and two simultaneous live events with the same MIDI note share a
    token (last press wins).
  - Ruling: existing `note_on`/`note_off` route through the active chain as well as new `midi_note_on/off`; `pause`
    suppresses `midi_note_on/off` while `stop` keeps stopped audition. Cost if wrong: app rendering of live keyboard
    velocity/accent must prefer `midi_note_on` when it has velocity/accent to pass.

- **Task 6: complete** — appended `MidiDelay`/`Chord`/`Arpeggiator` at indices 7–9 with labels, knob/switch captions, launch
  positions, `is_midi`, `midi_setting`, `snap_knob` and `offered_for`; added `DeviceKind::accepts_midi_fx`; picker filters
  by device/global, hides routing on MIDI slots and lays out the filtered rows; MIDI row painter shows three knobs, defined
  switches and `ON`; send tips explain the inert MIDI slot and `MixTrackSlots`/send wording updated. Tests: effects catalogue
  + mapping + offering, `tips::the_midi_effect_kinds_explain_themselves`, `tips_live` MIDI row hover, `mixer_live` picker
  filtering, MIDI row captions/ON bypass, routing-key hiding and inert-send tip. Full workspace/clippy/fmt gates green.
  Deviation: implementation and tests were batch-landed (new exhaustive catalogue matches broke `mixer.rs`/`persist.rs`
  compile immediately), so no isolated RED run; the `tips_live` hover assertion did fail first and was corrected to hover
  the heading where the computed kind sentence lives. Commit: `feat(app): offer MIDI effects in track slots`.
  - Ruling: `picker_rect`/`picker_rows` take `device: DeviceKind` and `current: Option<EffectKind>` so offered rows and
    the routing key derive from one predicate; existing picker test calls pass `DeviceKind::Acid, None`. Cost if wrong: any
    other caller of those helpers must supply the device/current kind explicitly.
  - Ruling: `UP`/`DOWN` switches use `KindSwitch { on: "DOWN", off: "UP" }` so the default false state displays `UP`; `HOLD`
    is `on/off: "HOLD"`. Cost if wrong: the lit word for down/up is the opposite of what a reader might expect.
  - Ruling: `audio/mixer.rs` `build_engine` and `persist.rs` `sanitize_slot` gained minimal compile arms for MIDI kinds in
    this task (no audio engine / no field narrowing); Task 7 wires mixer transparency and Task 8 wires global/drum repair.

- **Task 7: complete** — `Notes` gained paired per-note velocity/accent slots (`press_with_velocity`,
  `iter_with_velocity`, `last_with_velocity`, `velocity`, `accent`); `Parameters.midi_fx` is built from the slot catalogue in
  `SharedState::snapshot`; `AudioRenderer` pushes `set_midi_fx`, diffs live held notes into `midi_note_on/off` edges while a
  chain is active, re-seeds on chain-shape changes/stop/resume, suspends edges while paused, and keeps the legacy path for
  no-effect/audio slots; `Engine`/`Sampler`/`PolySampler` release legacy notes on inactive→active so the renderer can re-seed.
  Tests: `state::notes_keep_each_notes_velocity_and_release_only_its_own`, `midi::message` per-note velocity,
  `renderer::midi_effects_see_live_edges_and_pattern_events_and_are_block_size_independent`, mixer transparency and
  mute-rejoin tests, `step_entry_and_recording_write_the_dry_note_while_a_chord_or_arp_plays`, and extended `no_alloc` with
  MIDI chains on both a 303 and a sampler (count 0). Full workspace/clippy/fmt gates green.
  Commit: `feat(app): wire MIDI effects into the renderer and mixer`.
  - Ruling: the high bit of the velocity slot carries live-note accent; `press` uses default velocity 127 with no accent,
    while `press_with_velocity` derives accent from the 100 threshold. Existing soft-velocity renderer test was updated to
    `press_with_velocity`. Cost if wrong: a live note's accent is derived from velocity rather than the legacy global
    `midi_accent` flag (which is still written for existing readers).
  - Ruling: active→active MIDI-effect parameter changes keep held notes and phase, while kind/enable shape changes clear the
    edge diff and re-seed held notes; pause suspends live edges and resume re-seeds; stop releases but lets stopped keys
    re-seed immediately. Cost if wrong: changing a slot kind while holding a key re-triggers it through the new chain.
  - Ruling: core `set_midi_fx` releases the legacy voice/keyboard notes on inactive→active so the renderer's seed does not
    double-layer direct voices under the effect chain. Cost if wrong: a direct core caller activating MIDI effects while a
    non-effect note is held loses that note until the next trigger.

- **Task 8: complete** — bumped `SAVE_VERSION` to 27 with the version note; `sanitize_slot` takes `allow_midi` and repairs a
  midi kind to the slot default on `GLOBAL` rows and `DRUMS` track rows while pitched track slots keep MIDI kinds;
  `SavedSlot` layout/indices 0..6 unchanged. Tests: version pin renamed and updated to 27, migration messages,
  `a_v26_document_opens_with_its_audio_slots_unchanged`,
  `midi_slot_kinds_round_trip_through_track_slots`,
  `a_saved_global_or_drum_midi_kind_is_repaired_to_audio`, `the_old_effect_kind_indices_are_pinned`; persist 111/111 and
  full workspace/clippy/fmt gates green.
  Commit: `feat(persist): save version 27 with MIDI effect slots`.
  - Ruling: the slot sanitizer takes an explicit `allow_midi` flag (false for global slots, `DeviceKind::accepts_midi_fx()`
    for device mixes) rather than inferring from the fallback kind, because the fallback would not name a MIDI kind.
    Cost if wrong: any future slot context must state whether MIDI kinds are legal there.

- **Task 9: complete** — documented the ten-kind catalogue and all three MIDI effects in `25-the-effects.md` (captions,
  controls, track-only/pitched-only rule, `ON` bypass, dry recording, `TRK` send inert, transport flush/hold/pause, no
  automatic pattern writing, version-27 save note), updated `20-reference.md`, `24-the-mixer.md`, `26-the-sampler.md`,
  `27-the-poly-sampler.md`, `EAR_TESTING.md` (listening checks for delay/chord/arp and chord→arp), `README.md`, and
  `check.sh` pins (captions, switches, exact behavioural sentences plus a `gone_re 'seven kinds'` guard).
  Retook `effect-picker.png` on verified `Xvfb :98 -screen 0 2000x1400x24` (`getdisplaygeometry` 2000 1400, window
  1960x1340) with fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-24-midi`, `MIX` at 1814,1126, `TRACK` slot 1 heading at
  129,840, pointer parked at 1990,1390, whole-window grab; recorded in `img/README.md`. The default console face did not
  change, so `mixer.png`/`sampler-face.png`/`poly-face.png` were not retaken. `./docs/guide/check.sh` passed (`guide: ok`).
  Commit: `docs: document MIDI effects and update the picker picture`.

- **Task 10: complete** — gates before review all green (`cargo test --workspace`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`). Dispatched a fresh read-only subagent over the full
  `git diff main...HEAD` written to `.superpowers/phase24-review/branch.diff`, with the plan's Files/Interfaces blocks,
  spec, `AGENTS.md` and Progress ledgers. Report: 0 Critical, 3 Important, 7 Minor, 4 declined-to-judge.
  - Final: fixed Important 1 (`renderer.rs`: bypassing a MIDI slot while a key is held left the key silent) —
    `bypassing_a_midi_slot_keeps_a_held_key_sounding_on_the_dry_path` RED→GREEN after adding `!fx_live_stale` to the
    no-effect guard and clearing it on the legacy path. Suite green.
  - Final: fixed Important 2 (duplicate `FxKind` enum) — made `midi_fx::SlotKind` and `SlotKind::of` public and used it in
    the renderer; removed `FxKind`/`fx_kind`. Tests and clippy green.
  - Final: fixed Important 3 (missing pause→resume test for held-key re-seed) — added
    `resuming_after_pause_reseeds_a_held_key_into_the_arp`; behaviour already correct, test green.
  - Final: minor (deferred): `midi_velocity`/`midi_accent` are now write-only in `src/` (retained as public state for the
    existing message/route tests; per-note `Notes` is authoritative) — `src/midi/message.rs:124-128`, `src/state.rs:566-569`.
  - Final: minor (deferred): arp octave ceiling `4` is a magic number repeated in `effects.rs`/`midi_fx.rs`.
  - Final: minor (deferred): `ACCENT_VELOCITY` and `ACCENT_VELOCITY_THRESHOLD` are two `pub` constants for 100.
  - Final: minor (deferred): no live panel test pinning MIDI detent knob snap through `draw_panel`.
  - Final: minor (deferred): no test that `HOLD` clears on stop/pause/bypass (implemented via `Stage::reset`).
  - Final: minor (deferred): `effect_picker.rs` rewrite dropped several rationale comments (no-tick glyph, title counting,
    routing mode notes).
  - Final: minor (deferred): `25-the-effects.md` "Elsewhere" bullet links back to the same page.
  - Final: Ruling: reviewer's unverified gates — supervisor ran all four green before and after the fix pass — cost if
    wrong: the gate evidence is only this session's cargo output.
  - Final: Ruling: reviewer's unverified `effect-picker.png` provenance — the file was captured here on verified
    `Xvfb :98 2000x1400` with window `1960x1340` and fresh `/tmp/takka-guide-24-midi`, and visually checked for ten rows;
    cost if wrong: the book picture could show a stale state.
  - Final: Ruling: reviewer declined to judge `no_alloc` coverage of a PolySampler MIDI chain — the bridge/pattern code is
    shared with the covered Sampler path and core poly_sampler tests cover the adapter; cost if wrong: an allocation
    regression unique to PolySampler's active path would not be counted.
  - Final: Ruling: reviewer's unexecuted bit-exactness read — covered by the full workspace test run including the
    `engine_midi_fx`/`sampler`/`renderer` bit-equality tests; cost if wrong: reviewer relied on reading, not cargo.
