# MIDI effects — delay, chord generator and arpeggiator

Date: 2026-12-15

## Intent and why

The instrument already has audio effects in a track's two slots, but it cannot manipulate the notes a track plays before they reach its voices. This round adds three **MIDI effects** — a MIDI delay, a chord generator and an arpeggiator — so a single written line or a held chord can become a richer part without leaving the box.

They fit into the existing track slots for now: no new device kind, no new panel band, and no separate MIDI-effects device.

## Goals

- Put a MIDI delay, a chord generator and an arpeggiator in the **track slots** (`TRACK` rows only; the two shared `GLOBAL` slots stay audio-only).
- Feed them **everything a pitched track plays**: the device's pattern steps and live notes from MIDI and the computer keyboard. Step entry/recording still writes the dry notes the player played; generated notes are never written back into the pattern.
- Keep audio effects usable alongside them: a track's two slots can be any mix of audio and MIDI kinds, and MIDI effects chain in slot order before the voices.
- Keep the audio path allocation-free and lock-free, with sample-accurate timing driven by the track's clock and tempo.
- Preserve existing sound and behaviour exactly when no MIDI effect is active: all audio effect kinds, patterns, slides, note lengths, LFO retriggering and saved default slots stay unchanged.
- Make the three effects simple enough to fit the existing slot face: three knobs, two spare switches and an `ON` key, with the current picker and slot persistence extended rather than replaced.

## Non-goals

- No MIDI effects on the drum machine's hit grid, and no pitched-note path added to drums this round.
- No MIDI effects in `GLOBAL` slots, on the master, or as a new device/rack type.
- No recording, auto-writing or printing of generated chord/arp/delay notes into patterns.
- No new LFOs, pattern grids, scale-aware chord/arp logic, chord-learning, random arp modes, MPE, external MIDI output, or per-note probability/chance.
- No swing applied inside the MIDI effects themselves; they follow tempo and the existing track clock.
- No MIDI CC/control-change effects and no automation lanes.

## Anti-goals (what would make this wrong)

- A track with no MIDI effect enabled sounding different from today, even by a block of latency or a retriggered note.
- A chord or arpeggio that writes extra notes into a pattern and changes what the player saved.
- An effect whose timing drifts from the track's clock or depends on UI frame rate.
- A MIDI slot breaking the `TRK1`/`TRK2` send path of an audio slot in the other slot, or offering a `GLOBAL` row a kind it cannot render.
- An old build misreading a saved document because new kinds moved existing `EffectKind` indices.

## Constraints and current shape

- A track's two slots live on `SharedState::slots`, persist as `SavedSlot` bytes, and run in `audio/mixer.rs` after the instrument. `EffectKind::ALL` order is a save-file contract; new kinds append after `Compressor`.
- A slot has one kind, `ON`, `SEND`/`INSERT` routing, three knobs, two switches and sidechain/key fields. The effects picker and mixer rows derive their layout from `EffectKind`.
- Live MIDI currently arrives on the midir thread and writes per-device `Notes`, velocity/accent and waiting-note atomics; the audio thread reads held notes once per block. Computer-keyboard notes use the same held-note state. Pattern notes are produced by each machine's sequencer inside the audio thread.
- `AudioRenderer` owns the per-device machine (`Acid`, `Drums`, `Sampler`, `PolySampler`), calls its sequencer/player and services held notes once per block. `acid-core` owns `Sequencer`, `Performer`, `Engine`, samplers and drums; it has no UI and no allocation on the audio path.
- `acid-core::delay::Division` is the existing tempo-synced division catalogue (`1/16`, `1/8T`, `1/8`, `1/8.`, `1/4`, `1/4.`, `1/2`); MIDI timing should reuse it rather than make a second list.

## Approaches considered

1. **Core note pipeline before the voices (chosen).** Add a note-event layer in `acid-core`: pattern steps and live notes become note events with pitch, velocity, accent, start and duration; a pure MIDI-effect stage schedules note-on/off events sample-accurately, and the pitched machines' voices are triggered from those events. The sequencer splits playback at scheduled events as well as step boundaries. The effect logic is directly unit-testable and allocation-free. This touches the note-trigger seam currently owned separately by the 303, mono sampler and poly sampler, so their slide/length/LFO behaviour must be pinned as unchanged.
2. **Wrapper around the existing players in the app renderer.** Leave the core players mostly intact and intercept notes at the renderer seam, scheduling transformed notes in the app layer. Less core churn, but timing and note ownership split between app and core, and the three players each need an adapter; it risks two sources of truth for step timing. Rejected.
3. **Rewrite the pattern into a shadow pattern on the UI thread.** Could generate chords or repeating notes into a copied pattern, but fails for live input, delay tails across steps and sample-accurate arp timing, and bloats the fixed pattern note table. Rejected.

## Design

### Scope and signal flow

- MIDI effects act on the note streams of **ACID**, **SAMPLER** and **POLYSAMPLER** tracks. Drums remain dry (their grid triggers voices directly and has no pitched note stream).
- For a pitched track, the two track slots are examined in order (`SLOT 1` then `SLOT 2`). Audio kinds do not enter the note path; MIDI kinds pass note events through in that order, then the resulting events trigger the track's voices.
- Audio effects continue to process the machine's audio as today. A MIDI kind in slot 1 and an audio kind in slot 2 (or vice versa) coexist: the MIDI kind is a pre-voice insert and the audio kind stays in its existing post-voice path. The audio routing/send for a slot holding a MIDI kind is inert.
- A slot's `ON` key is the bypass: off passes notes straight through. Changing a MIDI slot's kind, bypassing it, or stopping/pausing the transport must release any notes the effect had scheduled and clear its pending repeats/latches so no note sticks. A device `MUTE` is only the strip's audio gain and leaves the note effects running, so unmuting rejoins in time.
- Input events come from both:
  - **Pattern steps** at their exact clock sample, carrying the step's note, velocity and accent. Sampler and poly-sampler steps/notes carry their whole-cell length; for the 303 under an active MIDI effect each sounding step is one grid cell long (it ends at the next step boundary) and its `SLIDE` flag is ignored — the existing gate/slide path is untouched when no MIDI effect is active.
  - **Live notes** from MIDI and the computer keyboard, merged into the same per-track note stream at block boundaries. The existing held-note state remains the UI/recording source of truth; the audio-side stream carries the note-on/off edges with velocity so MIDI effects see presses and releases rather than only the currently held set.
- **Dry recording rule:** the MIDI waiting queue still receives the original played note; with `STEP`/shift or the roll open, the panel writes the dry input note into the pattern. Generated chord/arp/delay notes are audition/playback only.
- While an active MIDI effect is in the path, pattern `SLIDE` flags are treated as ordinary note triggers for the transformed stream; with no active MIDI effect (all audio kinds or `ON` off), the existing slide/glide path is untouched bit-for-bit.

### Note events and timing

- Define a small `NoteEvent` (note number, velocity, accent, on/off or start/duration) and a fixed-capacity, allocation-free event scheduler in `acid-core`. It runs on the audio thread, driven by the track's tempo/clock and sample rate; no locks or heap allocations per block.
- The scheduler advances per sample or splits the block at the next scheduled event, the same way the sequencer already splits at step boundaries, so an arpeggio tick or delay repeat lands on its exact sample regardless of audio block size.
- The existing `Sequencer`/`Performer` seam is extended so a performer can expose its next scheduled event sample and accept explicit note-on/off/glide events. The 303, mono sampler and poly sampler adapters drive their existing voices/machines from those events; drums keep their existing performer path untouched.
- `Division` from `acid_core::delay` is the one tempo-division catalogue for synced MIDI delay and arpeggiator rates. A division becomes a sample duration from the shared tempo cell at the start of a block; tempo changes take effect at the next block like the rest of the rack.
- Note-off edges are generated by the effect stage (input duration for chords, gate length for arps, fixed `GATE × TIME` for delay repeats) with a fixed cap on live/repeating events so a pathological held chord cannot grow memory or spin indefinitely.

### Slots, picker and face

- Append three variants to `EffectKind`: `MidiDelay`, `Chord`, `Arpeggiator` (indices 7, 8, 9), after `Compressor`. Names in headings/picker: `MIDI DELAY`, `CHORD`, `ARPEGGIATOR`.
- The picker offers audio + MIDI kinds on pitched (`ACID`, `SAMPLER`, `POLYSAMPLER`) track rows and audio kinds only on `GLOBAL` rows and `DRUMS` track rows. A hand-edited or saved MIDI kind on a global slot or a drum slot is sanitized to that slot's default audio kind.
- Audio kinds remain at indices 0..6 and keep every existing caption, launch position, switch, painter and default. `EffectKind::DEFAULT_SLOTS` stays `[Reverb, Delay]`.
- A track slot holding a MIDI kind is painted by a shared MIDI-effect row (three labelled knobs, spare switches where defined, `ON`; no routing/sidechain controls). The strip's `TRK1`/`TRK2` send knob for that slot still exists in the fixed strip layout but has no audio path and its tip says so. The other slot's audio send continues to work normally.
- Knob captions come from `EffectKind::knobs` and switch words from `EffectKind::switches` in the one catalogue, as for audio kinds. Discrete controls (division, chord type, octaves) use the existing detent/snap idiom so they land on whole choices.

#### `MIDI DELAY`

- Three knobs: `TIME` (detent over `Division`, default `1/8`), `FDBK` (echo repeats/feedback, 0 = no echoes), `GATE` (echo note length as a proportion of `TIME`).
- No spare switches for now (`[None, None]`).
- Each incoming note passes through dry and schedules echoes at multiples of `TIME`, with each repeat's velocity attenuated by `FDBK` (and accent preserved only if it remains above the accent threshold) until the repeat count/decay limit. An echo's length is fixed at note-on as `GATE × TIME`, independent of the input note's duration, so a held live note can echo before its release is known; an input note-off releases only the dry note and never cancels scheduled echoes. All pending repeats are cleared on bypass/kind change/stop/pause.
- The original note remains on its original timing; MIDI delay does not delay the dry note, and it is additive (dry note plus echoes).
#### `CHORD`

- Three knobs: `TYPE` (detent over a six-entry chord catalogue), `SPREAD` (detent over `CLOSE`, `OPEN`, `WIDE`), `STRUM` (0..100 ms cumulative delay between chord notes).
- `TYPE` intervals above the root: `5TH` = [0, 7]; `MAJ` = [0, 4, 7]; `MIN` = [0, 3, 7]; `SUS` = [0, 5, 7] (sus4); `7TH` = [0, 4, 7, 10] (dominant seventh); `MIN7` = [0, 3, 7, 10].
- `SPREAD`: `CLOSE` keeps the intervals as listed; `OPEN` lifts the highest chord tone one octave; `WIDE` lifts every chord tone above the root one octave. (For the two-note `5TH`, `OPEN` and `WIDE` therefore coincide.)
- One switch: `UP` / `DOWN` strum order (default `UP`); the second spare switch is unused (`None`).
- Each incoming note emits the root plus the chord type's intervals, clamped to MIDI 0..127 and dropping duplicate pitches. Added notes copy the input velocity and accent. `STRUM` offsets successive note starts while preserving each note's own duration; a note-off covers all generated notes even if a strummed start is still pending.
- On a mono 303 track the chord's notes are still emitted as a stream; with no arpeggiator after it, last-note priority means one sounds at a time. With an `ARPEGGIATOR` in the next slot, the arpeggiator consumes the chord as its held set.
#### `ARPEGGIATOR`

- Three knobs: `RATE` (detent over `Division`, default `1/16`), `GATE` (note length as a proportion of `RATE`, default about half), `OCTAVES` (detent 1..4, default 1).
- Two switches: `UP` / `DOWN` order (default `UP`); `HOLD` (off by default) latches the current note set after keys release, replaces it on the next new note-on, and clears on bypass/kind change/stop/pause.
- The arpeggiator **replaces** its input notes: while it is on, input notes feed its held set and are not also passed downstream; it emits its own tick notes and note-offs. On bypass/off it passes dry notes normally again.
- **Phase:** the first tick fires on the same sample the held set transitions from empty to non-empty; the tick clock is then free-running at `RATE` from that anchor, using the rack tempo even while the transport is stopped. Adding or removing notes while the set is non-empty never resets the phase. It re-anchors on the next empty-to-non-empty transition, bypass/kind change, stop/pause, or `HOLD` clear. A pattern note at a step boundary therefore ticks on that same sample.
- **Order:** for `OCTAVES = N`, build the ascending list by octave then sorted note (`note + 12*octave`, octaves `0..N`); `UP` plays that list in order and `DOWN` plays its exact reverse (so `DOWN` starts at the highest octave, not repeated at each octave).
- Each output note lasts `GATE × RATE`, clamped so it ends before the next tick (v1 stays non-overlapping). With no input and `HOLD` off it emits nothing. A single held note repeats at the rate (and octaves), so it acts as a rhythmic note generator too.
- **Transport:** `Stopped` and `Paused` both flush scheduled repeats/ticks and release generated notes and clear `HOLD`. While `Stopped`, live held keys remain live input and re-seed the effect immediately (so the keyboard still auditions stopped); while `Paused`, MIDI-effect ticking and live input are suspended until `Resumed`, when keys still physically held seed a fresh arp phase. Starting/resuming the transport re-anchors the next arp tick on its first note event.

### Persistence and compatibility

- `SavedSlot` fields and order do not change; the three new kinds append as indices 7, 8, 9.
- Bump `SAVE_VERSION` from 26 to 27 with a version note: version-27 adds MIDI effect kinds in track slots; a version-26 document opens with its existing audio kinds and indices unchanged. A document written with a MIDI kind on a global slot or a drum slot is repaired to that slot's default audio kind.
- All existing audio effect kinds, slots, defaults and saves stay byte-compatible where they do not use the new kinds.

### Tests that make it safe

- **Core note/effect units:** `NoteEvent` and each effect processor operate without audio hardware: delay timing/repeats/velocity falloff/stop flush; chord intervals/duplicate removal/strum timing; arp order/octaves/gate/hold; no-input silence; no allocation in processor steps.
- **Sequencer timing:** block-size independence (a tiny block and a large block place arp ticks and delay echoes on identical sample positions); tempo/division mapping; transport stop clears pending events; live input merges with pattern events.
- **Machine integration:** a 303 and both samplers pass pattern notes and live keys through an enabled MIDI effect; chord -> arp chain on a mono 303 produces sequential notes; an active MIDI effect ignores slide flags while a bypassed/audio-only track remains bit-exact with today's output; drums are unaffected.
- **Persistence:** version pin moves to 27; v26 migration preserves old slots and defaults; round-trips for each new kind; hand-edited global or drum MIDI kind sanitizes; old indices 0..6 remain pinned.
- **UI/live tests:** picker offers MIDI kinds on pitched TRACK rows only (not `GLOBAL` or `DRUMS`); routing/sidechain controls absent on MIDI slots; knob captions/tooltips present; `ON` bypasses; `TRK` send inert on a MIDI slot while the other audio slot still works; no allocation while a track renders with MIDI slots active under `tests/no_alloc.rs`; guide check passes when documentation moves.

## What is left to the builder

- Exact event buffer/ring layout and how live MIDI/computer-keyboard edges reach the audio thread without changing the existing held-note/recording semantics.
- Exact internal split of the `Performer`/`Sequencer` extension and how the existing 303/mono/poly adapters consume note events without regressing slides, lengths, LFO retrigger or `REVERSE` behaviour.
- The fixed cap/heap-free storage for held notes, pending arp ticks and delay repeats, and how note identifiers are tracked so echoed/generated note-offs never release an unrelated still-held note.
- Exact detent/snap mapping for `TIME`, `RATE`, `TYPE`, `SPREAD` and `OCTAVES` within the existing slot row painter.
- The concrete parameter tests and guide page updates.

## Decisions taken in conversation

- Scope: MIDI effects see the track's **pattern steps plus live keyboard/MIDI notes** (option 2).
- Approach: a **core note pipeline before the voices** (approach 1).
- Starting controls: `MIDI DELAY` (`TIME`, `FDBK`, `GATE`), `CHORD` (`TYPE`, `SPREAD`, `STRUM`), `ARPEGGIATOR` (`RATE`, `GATE`, `OCTAVES`; `UP`/`DOWN` and `HOLD`).
