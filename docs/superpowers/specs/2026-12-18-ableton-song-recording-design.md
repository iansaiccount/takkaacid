# Design: Ableton-style song recording

## Intent and why

Today, recording onto the timeline is a ceremony: recording into the song (`SONG` target) refuses to
start while `PATTERN` is the playback source (`SET SOURCE SONG`), switching source stops the
transport, and a pass rewrites whatever was at the start bar — including material the player never
touched. Worse, the next bar's clip is published on a UI frame *after* the bar line, so the speaker
runs dry for a bar while the pass keeps writing: the machine audibly stops and silently records.

The player wants what Ableton does. Patterns are session clips: they keep playing while you record.
Recording writes what is heard onto the timeline. Where the timeline already has material, it keeps
playing untouched; only what the player actually changes — a pattern switch, a mute, played notes,
automation — lands on top of it. Recording should never surprise the ear.

## Goals

- **Seamless takeover.** While a record pass is armed or running, per device, the audible result at
  each bar is: the timeline clip where one exists, the playing pattern where it does not. No source
  switching by hand, no transport stop, no dry bar at the boundary.
- **Only changes overwrite.** A pass leaves existing timeline material exactly as it was, except at
  the bars where the player changed something: a pattern switch writes the new pattern from the next
  bar line; played notes make that bar unique (overdub/replace per the mode); automation moves write
  lanes. The gap bars are filled with linked clips of the pattern that was sounding, so the timeline
  after the pass is exactly what was heard.
- **One button.** `RECORD` always records. `CLIP` lit is the one opt-in exception: record into the
  selected pattern instead. `SONG` becomes an indicator of what `RECORD` will capture, never a gate.

## Non-goals and anti-goals

- No session-view launch grid, no per-pattern mute, no scenes. Mute stays the machine's mute
  (device-global, silences the timeline too, and writes nothing to the timeline for a mute).
- No change to `CLIP` recording semantics, note/automation arms, or the automation lane model.
- No change to the save format: `SAVE_VERSION` stays 36, no new persisted fields. The fill is a
  compile-time preview, never persisted; only the real clips the recorder writes are saved.
- **Anti-goal:** playback after the pass must be what the player heard, and the audio thread's
  rendering path must not change (no new per-block branches, no allocations). A fill that changes
  what `SONG` plays after recording, or a fix that touches the four engine render paths, is a
  failure even if it technically works.
- No removal of learnable controls. The `SONG`/`CLIP` target keys have no learn targets today
  (`target: None`, no `PerformanceTarget` variant) and gain none this round; the arm icons, deck
  `RECORD` and `BAR` keys keep theirs.

## Constraints (from the code as it is)

- `AudioRenderer::song_pattern_for(compiled, bar)` already resolves per device per bar: a placement
  from the compiled song, else `empty_pattern` (silence). The renderer re-reads the compiled
  snapshot at bar transitions. The compiled snapshot is shared through
  `SongRuntime.compiled: ArcSwap<CompiledSong>`, published from the UI thread
  (`Rack::compile_song` → `publish_compiled`); the source is an `AtomicU8` on the same runtime.
- `arrangement::compile(arrangement, rack)` builds `CompiledSong` from the arrangement alone; gaps
  are simply absent placements.
- The record controller (`record::Controller`) owns the pass: `request_record` (arm/cancel/end),
  `start_pass` (initial capture, undo snapshot), `pump_song` (bar-line extension, mute handling,
  eager launch bookkeeping), `publish_song` (recompile + publish). `record_extend` on the runtime
  keeps an unlooped transport rolling past `end_bar` while a song pass is active.
- `record_launch(device, bar, id)` clears that bar and extends a contiguous same-id linked clip;
  `clear_bar` is the one-bar removal. `tidy()` keeps placements ordered/non-overlapping and grows
  `end_bar` as bars are written.
- REPLACE/OVERDUB today: on each loop traversal REPLACE resets the arrangement to the pre-loop
  snapshot and the pass's first event clears the target; OVERDUB merges notes. That wholesale
  clearing contradicts "only changes apply" and goes.
- The timeline face has `CLIP` and `SONG` target keys (both learnable), `RECORD` on the deck
  (`R`/`F9`), and `request_record` gates: `ARM CLIP OR SONG` when no target, `SET SOURCE SONG` when
  song target meets pattern source, `ARM A TRACK` for clip-only with no note arm.

## Approaches considered

1. **Compile-time fill (chosen).** While a song record pass is armed or running, `compile()` fills
   every gap bar with a `CompiledPlacement` carrying the device's live pattern (clip = the device's
   current `Bank` id, so envelope resolution matches the real linked clip that will be written).
   The fill covers from the pass start to a horizon (loop region when looping, else current
   `end_bar` plus a few bars' margin, rebuilt every pump). The renderer is untouched: it already
   plays whatever the compiled song contains. Publishing order (fill compile first, source flip
   second) makes the handover atomic from the audio thread's point of view. The recorder writes the
   real linked clips at each bar line, so persistence lags the sound by at most a bar and the
   written arrangement is exactly what played.
2. **Audio-thread fallback.** Teach the renderer "no placement → play the live pattern" per block.
   Rejected: a per-block branch on four engines' render paths, risk to the sample-identical
   playback tests and the no-allocations-on-audio-path rule, for nothing the fill does not give.
3. **Write-ahead arrangement writes.** Write the next bar's real clip ahead of the playhead.
   Rejected: a mid-bar pattern switch makes the written-ahead bar wrong and needs correcting — the
   arrangement would transiently contain material that never sounded.

## The decided behaviour, end to end

- **Arming.** `RECORD` while stopped starts the transport and arms; while playing it arms and the
  pass begins at the next bar line. The pass starts at the **current song playhead's bar** (where
  the `BAR` keys or the last song playback left it), quantized up to the next bar line — punching
  in at a chosen bar is a feature, and the earlier bars keep their material. No refusal for pattern
  source, no `SET SOURCE SONG`. On arming, the filled compile is built and published immediately.
  At the pass-start bar line the source flips to `Song` and the handshake **issues a seek to that
  bar**: the renderer only learns its `song_bar` from a seek (`apply_song_seek`) and
  `settle_transport_song` early-returns on a same-transport source flip, so the flip alone would
  leave the renderer on its stale Pattern-source clock — the seek is what makes the boundary
  seamless. The transport is never stopped.
- **The pass.** At each bar line, per unmuted device: if a placement covers the new bar, leave it —
  the clip keeps playing untouched. If not, write a linked clip of the device's current pattern,
  extending the contiguous linked run. A pattern switch on an unmuted device writes the new pattern
  at the next bar line over that bar and onward (existing `record_launch` semantics, eager-launch
  mute cancelation kept). A muted device writes nothing and its fill bars stay silent. Unmuting
  resumes writing at the next bar line. Notes (note arm) make the touched bar unique as today;
  automation (auto arm) writes lanes as today.
- **Ending.** `RECORD` again or `STOP` ends the pass; the transport keeps playing (no forced stop).
  A pause holds the pass: it does not end it, and resuming continues the same take (an accidental
  pause never loses a take). The fill drops out of the next compile; what remains is the real
  timeline, which is what was heard. `UNDO REC` drops the pass's real writes via the existing pass
  snapshot (the fill was never part of the arrangement).
- **Modes.** `REPLACE`/`OVERDUB` keep their meaning for notes in the bar being touched (replace the
  bar's notes vs merge). What goes: the song-arrangement wholesale resets — a traversal no longer
  resets the arrangement to a pre-loop state, and the pass no longer clears a lane at its start.
  What stays, because the non-goal forbids changing them this round: `CLIP`-target `REPLACE`
  behaviour (working-pattern and clip-envelope resets) and automation `REPLACE` (a lane's first
  touch still replaces the whole lane) — noted as a retained rough edge, not a promise.
- **The face.** `SONG` defaults lit and is an indicator; `RECORD` with it unlit re-lights it and
  captures to the timeline. `CLIP` lit alone (SONG unlit) records into the selected pattern as
  today; both lit records both. The `ARM CLIP OR SONG` and `SET SOURCE SONG` notices go; the guide
  and `check.sh` pins change with them.
- **After the pass.** `SONG` source plays the written timeline exactly as today (empty = silent);
  `PATTERN` source plays patterns. The fill exists only during a pass.

## What is left to the builder

- The exact `compile()` signature for the fill and the fill-horizon arithmetic (loop region vs
  `end_bar` + margin). The fill spec must live where **every** compile sees it — on the rack (or
  its runtime), set and updated by the controller at arming and on every switch/mute/arrangement
  change, cleared when the pass ends — so the recorder's `publish_song` and the every-frame
  `SongSync::sync` republish produce the same filled snapshot and no publisher can clobber the fill
  mid-pass (the clip-target pointer swap that `SongSync` watches is exactly such a moment).
- The order and shape of the arming handshake (publish-then-flip-source) and its interaction with
  `record_extend` and `seek`.
- Which existing tests are rewritten vs removed (pass-start capture tests become gap-fill tests;
  `SET SOURCE SONG`/`ARM CLIP OR SONG` notice tests; REPLACE lane-reset tests; `SONG`-key live
  tests), and the new regression tests: the filled compile exists while armed, the audio-boundary
  dry bar is gone, untouched bars survive a pass bit-for-bit, a switch over an existing clip
  overwrites only from the next bar line, muted gaps stay empty, undo restores pre-pass.
- Guide page 30's recording section, `check.sh` pins/guards, help-card and tips wording, and the
  timeline screenshot if the header's default lamp state changes it.
