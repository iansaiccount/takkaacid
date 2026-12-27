# Pitch-preserving `STRETCH` for the pitched sample players — design

## Intent and why

The CHOPPER's `SPEED`/`STRETCH` round made pitch-preserving stretching possible for fixed break slices. The pitched
sample players — `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` — still tie pitch and speed together like a tape. The player
wants to play chords with a vocal sample: higher keys should change pitch without making the sample finish sooner, and
a sample that plays as a 1/16th at the launch tempo should stay a 1/16th as the session tempo changes.

The rule the player asked for:

- **`STRETCH` off:** everything works exactly as today. Keyboard pitch and playback speed stay coupled; tempo does not
  alter a sample's read rate.
- **`STRETCH` on:** pitch follows the keyboard (plus `TUNING`, `TRANS`, glide and pitch LFO) with no change of
  duration; **duration follows tempo** relative to the app's default `130` BPM, so output length is
  `source span / tempo_speed` with `tempo_speed = bpm / 130`. A sample that is a 1/16th at `130` BPM is a 1/16th at
  every tempo. Raised tempo shortens the sample at the same pitch, including for a note already sounding; lowered tempo
  lengthens it.
- On `RE-PLAYER`, `REPITCH` keeps its meaning: with `STRETCH` on, `REPITCH` off means keys do not change pitch (only
  `TUNING`/`TRANS` do), while duration still follows tempo; `REPITCH` on means keys change pitch only, duration follows
  tempo. `STRETCH` and `REPITCH` are separate switches.
- `STRETCH` is sampled at note-on, like the CHOPPER's mode and speed: a sounding note keeps the mode it was struck
  with. Live tempo changes and live pitch changes (keyboard re-strike, `START`/`RESTART` rules, glide, LFO, automated
  `TUNING`) apply to the stretched voice while it sounds.

The player chose a **pure-Rust WSOLA/granular** engine to start with, keeping the other options on record and designing
the seam so another algorithm can be dropped in later. The next phase will consider replacing the CHOPPER's signal path
with the same engine; a future quality setting (`LIVE-Q`/`HI-Q`) may use WSOLA live and Signalsmith for pre-rendering.

## Goals

- A pure-Rust, sampler-native, per-voice live stretch engine with fixed preallocated buffers: no heap allocation, lock,
  decode or C++ call in the audio callback after construction.
- Independent duration (tempo) and pitch (keyboard/tuning/transpose/glide/LFO) for `SAMPLER`, `POLYSAMPLER` and
  `RE-PLAYER`, preserving existing `Region`, sustain-loop, `START`, zone-root/level, 10 ms fade, ADSR, filter, LFO and
  polyphony behaviour.
- A clean engine seam (`LiveStretch` / equivalent) so another algorithm (pure-Rust Signalsmith port, C++ Signalsmith
  streaming, or a prepared-rendition engine) can be dropped in without changing the sample machines or `Voice`'s
  public behaviour.
- Per-device `STRETCH` toggle, off at launch, on each of the three faces, saved as `SAVE_VERSION` `49 → 50` with old
  documents opening with `STRETCH` off.
- The guide, pinned facts, help text and affected screenshots updated with the feature; the README's licence note stays
  true (no new dependency or licence this round).
- Tests covering the stretch rule, one-shots and loops, live tempo/pitch, note-on mode snapshot, RE-PLAYER interplay,
  save round-trip and old-document fallback, face/learn behaviour if learnable, and a `no_alloc` test with a stretched
  chord through the mixer.

## Non-goals and anti-goals

- No `LIVE-Q`/`HI-Q` selector, no Signalsmith streaming for sample players and no pre-rendered hi-quality path this
  round; the seam and the options are recorded for a later round.
- No change to the CHOPPER's signal path this round. Replacing CHOPPER with this engine/module is the next phase.
- No `DRUMS` stretch, no formant preservation, no stretch automation, no time-stretch editing/warp markers, no offline
  sample-player rendering.
- No change to stretch-off sound, behaviour or saved meaning; no new external crate/dependency, no licence change.
- No `_` arm on a catalogue enum, no hand-kept second positional list, no second pitch mapping.

## Constraints from the repository

- Audio callback: no allocation, no lock, no decode. Engines allocate their workspaces when the voice/machine is built
  or configured on the UI thread; `reset`, `set_controls` and `render` only write preallocated state. Prove it with
  `acid-app/tests/no_alloc.rs` across a stretching chord.
- The save file is a contract: append `SavedSampler.stretch` and `SavedRePlayer.stretch` with `#[serde(default)]`,
  bump `SAVE_VERSION` to 50, keep all existing field meanings/bytes and pin field order and old-document opening.
- Catalogues and mappings: one catalogue per kind of control; every exhaustive `match` on `DeviceKind`, `RePlayerControl`
  and any new catalogue is written out; one mapping for pitch (`Voice`'s `hz / root_hz` or the shared `param` helpers)
  and one mapping for source position/loop/fade shared by the tape and stretch paths.
- Face: everything ASCII, no font glyphs; layout derived from existing geometry constants and tested through real
  `draw_panel` frames. `STRETCH` is a per-device face control; whether it is MIDI-learnable/template-bound is the
  player's decision before code (proposal below).
- The guide is the documentation: affected pages (`26-the-sampler`, `27-the-poly-sampler`, `35-the-re-player`,
  `20-reference`, `04-the-face`, `10-performance-row` if wording moves) and `docs/guide/check.sh` pins/gone guards travel
  with the code; affected screenshots and `img/README.md` rows are retaken with the documented recipe.

## Approaches considered (recorded)

1. **Live C++ Signalsmith streaming per voice.** Proven quality, already vendored MIT, but C++ on the callback, per-voice
   memory/latency, and no new algorithm. Kept as fallback; not this round.
2. **Pure-Rust Signalsmith port (`audio-stretch` 0.1.0 MIT, or `ss-port` MIT git).** Same spectral algorithm, pure Rust,
   zero-alloc `process` after `configure`, measured ~10 voices at 6.5% of one core and ~2.1 MB at a 2048/512 block
   (~21 ms side latency), with differential tests against C++ 1.3.2. Best low-risk spectral option if LIVE-Q/HI-Q is
   revisited. Kept on record, not this round.
3. **Own pure-Rust WSOLA/granular engine (chosen).** No new dependencies/FFT, tiny per-voice memory, no fixed FFT
   latency; first sample can start at the note's own tick because the source buffer is random-access in memory. Risk is
   sound quality on chords/loops and pitch/time coupling. The research crates are references, not drop-ins: `wsola`
   allocates in `push` and is tempo-only; `rodio-wsola` is donor code; `cathar` is offline. We build the fixed-buffer
   sampler-native version.
4. **Prepared whole-sample renditions on the UI thread (CHOPPER style).** Rejected for pitched players: arbitrary keys ×
   tempo × zones × long samples blow up work/memory and lose glides/LFO/live tempo. Useful only as a later HI-Q
   pre-render option.

## Design

### Stretch rule and shared maths

- `tempo_speed(bpm) = clamp_bpm(bpm) / DEFAULT_BPM` (`DEFAULT_BPM = 130`), invalid/non-finite falling back to `1.0`.
  Output duration = source region span / `tempo_speed`; this is one helper in `acid-core` (or the live stretch module)
  and later reused by the CHOPPER replacement.
- Pitch ratio is the voice's existing pitch mapping: `hz / root_hz`, where `hz` already includes keyboard pitch (when
  the machine applies it), `TUNING`, `TRANS`, glide and the pitch LFO multiplier. Do not add a second pitch mapping.
- At default tempo and root key, stretched output has the same duration and pitch as the tape path; `STRETCH` only
  decouples them.
- A `SampleWindow`/source view maps a logical source position to a sample while applying the same `Region` start/end,
  sustain-loop wrap and 10 ms loop/end fades as the tape path. Factor the existing `read_sample` logic so the tape and
  stretch paths share one source-position mapping (no duplicated loop/fade rules).

### Engine seam

Put the live engine behind a small trait, in its own `acid-core` module separate from sampler/UI/state code, so a
future algorithm or the CHOPPER can use it:

```rust
/// A per-voice live duration/pitch engine. All state is preallocated; `reset` and
/// `next_sample` allocate nothing.
pub trait LiveStretch {
    fn reset(&mut self);
    /// Pull one output sample. `tempo_speed = bpm / DEFAULT_BPM`; `pitch_ratio = hz / root_hz`.
    /// Controls arrive per sample, so glide/LFO pitch and live tempo changes are continuous,
    /// never latched at a grain or hop boundary.
    fn next_sample(
        &mut self,
        source: &SampleWindow<'_>,
        tempo_speed: f32,
        pitch_ratio: f32,
    ) -> StretchSample;
}
```

- The exact method/return shapes may be adjusted for borrow ergonomics, but the boundary must stay: engine owns
  duration/pitch policy, any internal buffering and its workspace; `Voice`/sampler provide the immutable sample window
  + region/loop/fade; no engine touches `SharedState`, `Voice`, UI or save data.
- Engines are created/configured when a sample voice is constructed (machines are built off the audio thread); reset
  re-arms a note with no allocation. A single factory/config point chooses the implementation; this round only `Wsola`
  exists, so adding a future engine is adding an implementation and a selector, not editing sampler machines.
- The WSOLA workspace is tiny (grain buffers and tuning state, no input ring needed because `SampleWindow` reads the
  sample buffer by position). A future Signalsmith engine can preallocate its own larger workspace and internal
  output FIFO behind the same per-sample `next_sample` API (latching its block controls at its own interval); do not
  assume WSOLA's memory or latency model in the trait.

### WSOLA engine

- Fixed grain schedule: grain length `G` ~40 ms scaled with sample rate, output hop `H = G/2` (≥50% overlap), smooth
  complementary window (Hann/sin² crossfade) so overlapping grains sum to unity; tail/loop fades.
- Macro source start for grain `k` advances by `tempo_speed * H` per output hop (so total source span over the output
  duration is `span`, tying duration to tempo independently of pitch). Use an accumulator for `tempo_speed` so tempo
  changes while sounding adjust the advance with no drift.
- Inside a grain, source is read at `pitch_ratio` per output sample (integrated across the grain so glide/LFO pitch
  changes are smooth); because the source is random-access, the first grain starts at source 0 at the note's own tick
  with no lookahead delay. Preserve note attack with a short/no start fade rather than a full 40 ms fade-in.
- WSOLA similarity search: for each grain after the first, search a bounded radius around the nominal macro start for
  the offset whose resampled overlap best correlates with the previous grain's continuation (normalized correlation,
  low-energy/silence fallback to nominal). Keep search radius, template length and grain size as constants/config so
  ear and CPU tests can tune them.
- One-shot regions: when the logical source reaches the region end (with its existing source-domain end fade),
  stop scheduling and apply a short output-time grain fade so stopping never clicks; mark finished only after the
  output tail is drained. On a live tempo change mid-note, continue from the current logical source position with the
  new advance, no position jump or timeline recomputation — `output length = source span / tempo_speed` describes a
  note played at a constant tempo. Sustain loops: `SampleWindow` wraps while `STRETCH` is on so a held loop runs
  forever, with tempo driving forward motion and pitch driving resampling. Very short samples/loops and
  non-finite/malformed inputs must stay finite and never panic.
- Fades stay in the domains they own: source loop/end fades are evaluated in source position through the shared
  `SampleWindow` mapping (so a 10 ms source fade occupies `10 ms / tempo_speed` of output), and the grain window plus
  short stop fade prevents output-time clicks.
- `STRETCH` mode is snapshotted at note-on: tape path stays untouched when off; a stretched voice resets its engine on a
  restarting note. `RE-PLAYER`'s `note_continue` (with `RESTART` off) keeps the current source path/position and mode;
  a mode change takes effect on the next restarting note. Panic resets the engine and clears its internal state.

### Voice and machine wiring

- `Voice` gains the per-sample-voice stretch slot; its `tick()` calls the engine's `next_sample` with the current
  `tempo_speed` and pitch ratio on every sample, so pitch glide/LFO/tuning changes are continuous at audio rate. Any
  block buffering (for a future Signalsmith engine) lives inside that engine, not in a Voice FIFO. Amp envelope, filter,
  VCA, accent and voice stealing stay unchanged after the source sample.
- `Voice` tracks whether the current source is stretched separately from the machine's current toggle; note-on
  snapshots it. `sample_finished()` reflects a drained one-shot and ignores loops. Existing tape path (`Source::next`)
  remains for `STRETCH` off and for oscillator voices; no stretch allocation in oscillator-only voices (only sample
  voices pay).
- `VoicePool` carries `tempo_speed` and `stretch` from the machine to the voices: adding `set_tempo_speed`/`set_stretch`
  on the pool/machines (or passing tempo to `SamplerMachine`/`RePlayerMachine::set_bpm`) updates all voices with no
  allocation. `SamplerMachine` and `RePlayerMachine` receive tempo from `set_bpm` (already called by the renderer each
  block for Sampler, PolySampler and RePlayer) and `stretch` from the renderer's per-block service. Chopper keeps its
  own mode until the next phase.
- `SharedState` gains the sample-player `stretch` atomic (`stretch()`/`set_stretch(bool)`, default false); CHOPPER's
  existing `chopper_stretch` accessors can delegate to the same backing atomic so there is one state field without
  changing CHOPPER's behaviour this round.
- `RE-PLAYER` scale/root: its existing `root_hz`/`hz` rule supplies the pitch ratio; `REPITCH` off leaves key out of
  `hz` while `TUNING`/`TRANS` still apply. `STRETCH` on makes duration follow tempo in either `REPITCH` state.
- Patch/sample swaps keep the `Arc` a sounding voice was struck with; the voice's `SampleWindow` reads its own `Arc`,
  so a swap mid-note never changes the sample under a running engine. Marker/region/START edits behave as they do
  today for tape; zone/region changes apply to the next note.

### Controls, face, save and learning

- One shared sample-player `STRETCH` control concept (label `STRETCH`, tip `STRETCH`, read/publish the state boolean,
  stable face ids per kind) used by all three faces; no duplicated tip/label/state mappings.
- Face placement: `STRETCH` key at the far left of the performance band's upper row on `SAMPLER`/`POLYSAMPLER` (the
  side left empty by the right-aligned `REPEAT RANDOM`/`BARS` cluster, where the CHOPPER keeps its key); on
  `RE-PLAYER`, extend its upper-row key row with `STRETCH` beside `REPITCH`/`RESTART` using the existing derived slot
  geometry. Key is lit when on, click toggles and marks the session dirty, learn outline/pick uses the same controls
  helper. Layout tests prove keys fit and do not overlap the right cluster at the design size and small scales.
- Save: `SAVE_VERSION = 50`; append `stretch: bool` with `#[serde(default)]` after the existing fields of
  `SavedSampler` and `SavedRePlayer` (record the field order in the migration doc comment); `SavedChopper` unchanged;
  v49 documents open with all sample-player `STRETCH` off; v50 round-trips true. Add pinned field-order/bytes tests and
  old-document tests.
- **Learnability (player ruling: yes):** `STRETCH` is MIDI-learnable as one shared device-scoped toggle target valid
  across all three sample-player faces (`PerformanceTarget::Stretch { device }`, not one target shape per face), with
  the saved-target variant appended after the existing bytes and pinned in the bytes test; shipped controller templates
  stay unchanged (the standing ruling for device-specific controls). Every exhaustive `PerformanceTarget`/`SavedTarget`
  arm, the learn outline/pick on all three faces, live learn tests and the guide's learnable/MIDI list are updated.
  The RE-PLAYER's key-row layout includes the extra switch without duplicating the control's state/tip mapping.
- Tips/help: `STRETCH` tip explains the tempo-sets-duration / pitch-follows-key rule and `STRETCH` off = tape; update
  `RE-PLAYER`'s `REPITCH` tip to mention `STRETCH`; update the help card CHOPPER-family line only if it fits the 0.65×
  card, otherwise record why in Progress.
- Guide pages: `26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`, `20-reference.md` (face, gesture,
  learnable list if applicable, MIDI list), plus `04-the-face`/`10-performance-row` where the upper-row description
  changes; add `check.sh` pins for the rule (`tempo` sets duration, keyboard sets pitch, 1/16 stays 1/16, `REPITCH`
  interplay) and gone guards for the retired "no time-stretch on pitched players" claims; retake affected face
  screenshots (sampler, poly sampler, re-player, help card if changed) via `img/README.md` with fresh display/data dirs
  and record rows; README licence note unchanged (no new dependency).

## Tests

- **Engine unit tests (acid-core):**
  - independent duration/pitch: a 1 s 600 Hz source at `tempo_speed = 1` keeps length and pitch; at `tempo_speed = 2`
    halves length at 600 Hz; at `tempo_speed = 0.5` doubles at 600 Hz; at pitch ratio 2 keeps length and doubles pitch;
    at pitch ratio 0.5 keeps length and halves pitch; both together combine independently.
  - attack/alignment: a burst at a known time lands at the scaled time with no leading delay; first sample starts on
    the note's tick; no large click at grain boundaries.
  - one-shot tail and sustain loop: one-shot finishes at the expected duration and drains; loop wraps indefinitely
    with continuous audio across the seam; `START` offset region reads the right span.
  - live controls: changing tempo mid-render changes duration without repitching; changing pitch mid-render changes
    pitch without changing remaining duration; extreme/non-finite/malformed inputs stay finite; short samples shorter
    than a grain behave.
  - workspace: reset/retrigger emits a clean attack; no allocation after construction.
- **Machine/renderer live tests (acid-app):**
  - `SAMPLER`/`POLYSAMPLER` and `RE-PLAYER` with stretch on/off through `AudioRenderer`: at `HALF`-like key change
    pitch rises and duration stays, at tempo 260 duration halves and pitch stays, at tempo 65 doubles and pitch stays;
    stretch off matches current tape output; a held chord's voices end together; `RE-PLAYER` `REPITCH` off + `STRETCH`
    on keys stay at root pitch while tempo still scales duration; `RE-PLAYER` `RESTART` off carry-on preserves stretch
    position; a stretch-on note keeps its mode when the toggle flips before the next note.
  - live panel tests: each face paints `STRETCH`, clicking toggles state/dirty, learn target if approved; layout geometry
    fits; save round-trip and v49 fallback tests in `persist.rs`.
  - `no_alloc.rs`: a stretching 10-voice chord (or max voices) through `Mixer` renders audible output over 25 blocks with
    zero Rust allocator calls.
- **Performance/ear (not a hard gate):** record per-voice CPU/memory and the player's ear check of a vocal chord,
    one-shot and loop at a few tempos/pitches in the plan Progress; tune WSOLA grain/search constants from that.
- **Docs:** `./docs/guide/check.sh` green; pinned facts and gone guards cover the new rule and RE-PLAYER interplay.

## Future hooks (recorded, not built this round)

- `LIVE-Q` / `HI-Q`: the `LiveStretch` seam lets a quality selector pick WSOLA live and a Signalsmith-based engine
  (or prepared renditions for HI-Q) later without changing `Voice`/machines; the research notes on `audio-stretch`,
  `ss-port` and C++ Signalsmith are the options to revisit.
- **Next phase:** replace the CHOPPER's signal path/offline stretch with the shared engine/module where it helps, while
  keeping CHOPPER's note-on `SPEED`/tempo rules and the existing save contract; the engine module must remain free of
  sampler-player-specific assumptions so CHOPPER can reuse it.
- The wishlist entry "Time-stretching for the pitched sample players" moves into this phase's plan once the design is
  approved.
