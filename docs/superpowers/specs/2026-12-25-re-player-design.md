# The RE-PLAYER and roll notes past the bar — design

## Intent and why

The samplers cut every imported file at ten seconds. The limit is in the import (`patch_library::MAX_SECONDS`),
not in playback, and the engine has a second machine-wide bound (`wav::MAX_SAMPLES`, 21.8 s at 48 kHz) shared with the
drum kits. The existing `SAMPLER` and `POLYSAMPLER` are built around a patch of zones with measured roots and a ten-voice
pool; they work well and are not the right home for a whole recording.

The player wants a separate **`RE-PLAYER`** device: a monophonic, single-sample player for long recordings. It keeps the
sampler's tone stage, amp envelope (`ADSR`) and two LFO boxes, and its piano roll, but drops zones, patches and pitch
measurement. A long, unpitched file plays whole. Its controls add a `START` point, a `REPITCH` switch that turns keyboard
pitch tracking on or off, and a `RESTART` switch (default on) that decides whether a new note starts the sample at its start
point or carries on from where the sample already is.

The player also wants piano-roll notes to run past the bar. The current roll clamps every note's length to the cells left in
its bar, and the pattern is always one looping bar. A held note longer than the bar must suppress its own next start rather
than being struck again at every loop, and the roll needs a way to set the highlighted note's length.

The existing samplers, their patches, their ten-second import cap and their ten-voice behaviour stay untouched.

## Goals

- Add an eighth `DeviceKind`, captioned **`RE-PLAYER`**, with one `Voice::sample`, no zone map, no patch folders and no
  measured root.
- The import accepts a file of any length on this path — no ten-second cut and no 21.8-second refusal. Memory grows with
  the decoded file; the audio path still allocates nothing.
- `REPITCH` on: middle C (`C3`, MIDI 48) plays the sample at native speed and each semitone up or down changes its speed.
  `REPITCH` off: every key plays at native speed. The standard per-device `TRANS -/+` transpose shifts playback pitch in
  both modes, and the tone `TUNING` knob does as on every sampler.
- `RESTART` (default on): every new note starts the sample at its start point. With `RESTART` off, a new note while the
  voice is still held and the sample is still advancing keeps its read position, retunes if `REPITCH` is on, and restarts
  the amp envelope; if the voice is idle, released, or the sample has ended, the note starts at the start point.
- `START` sets the offset into the sample at which playback begins, saved in seconds.
- The face keeps the six tone dials, `ADSR`, both LFO boxes (their dials stay captioned `RETRIG`), the shared performance row
  and a `ROLL` face with the piano roll. New face controls are `START`, `REPITCH` and `RESTART`.
- A single sample is imported through the existing sample browser, copied into the app's data directory as WAV, and reloaded
  on song load and audio-rate change.
- Piano-roll note lengths become `u16` cells and may exceed the bar on every roll face (PolySampler, FM, Juno, TX81Z and
  RE-PLAYER). A held sequence note suppresses its own next start until its length ends. The roll shows a `NOTE LEN` field
  for the highlighted note.
- Save data is versioned (`SAVE_VERSION` 46), old files open, and the guide, tooltips and screenshots describe the new
  device and the long-note rule.

## Non-goals

- No change to `SAMPLER`, `POLYSAMPLER`, their patch library, their ten-second import shaping, their zones, or their
  ten-voice behaviour.
- No factory samples or shipped patches for `RE-PLAYER`; a new device starts empty and silent until a file is loaded.
- No looping or sustain loop in `RE-PLAYER`, no end-point trim, no time-stretching (that idea is recorded in
  `plans/future/wishlist.md`), no multi-sample map.
- No change to drum kit sample loading or its `MAX_SAMPLES` refusal.
- No new guide screenshots beyond the new device's face (and the roll's changed presentation in the existing page).
- No sample-store orphan sweep; an unreferenced WAV in the sounds folder is left alone. No change to the existing phase-49
  mute/solo chains.

## Constraints

- The audio callback must not lock, allocate or free on the hot path; a sample is published as one `Arc<[f32]>` through an
  `ArcSwap`, exactly as a sampler patch is. Retired sample `Arc`s are freed on the audio thread only when a swap retires the
  last reference, the same deliberate cost as the sampler's retired patch.
- `DeviceKind` is a catalogue: every `match` over it is written out in full, so adding `RePlayer` must fail to compile
  wherever a decision is owed. `DeviceKind::ALL` order is picker order.
- The save file is a contract: new fields are appended with serde defaults, and `SAVE_VERSION` moves for the new kind,
  the new saved half and the widened note length.
- No font glyphs: continuation markers and any new symbols are egui shapes or ASCII text.
- One catalogue per kind of control: the six tone dials stay `Knob::ALL`'s dials; the new `START`/`REPITCH`/`RESTART`
  controls have their own small catalogue with their labels, tips and learn targets rather than being added to `Knob`.
- Every new face control that can be learned is a player decision (asked at handover); the shipped templates are not
  extended without that answer.

## Approaches considered

- **Add a mono/single-sample mode to the existing samplers.** Rejected: the samplers' zone map, patch library, ten-voice
  stealing and tests are load-bearing; a mode switch inside them would leave dead controls on each face and make the
  working machines harder to reason about.
- **A new device kind reusing the sampler's parts (chosen).** `Voice::sample`, `Tone`, `AmpEnvSettings`, LFOs,
  `Sequencer`, the `PolySurface`/MIDI-effect seam, `row_env`/`row_lfo`, the roll and the sample browser are reused. The new
  parts are a one-voice note runner, a single-sample document, and the two new roll behaviours. This leaves the existing
  samplers alone and uses the compiler's exhaustive `DeviceKind` checks to enumerate the integration points.
- **A separate engine and face from scratch.** Rejected: it would duplicate the 303 tone stage, LFO scheduling, roll
  editing and effects wiring, and drift from the sampler on every later round.

## Design, as approved

### Device and catalogue

- `DeviceKind` gains `RePlayer`; `name()` returns `"RE-PLAYER"`, and `ALL` gains it after `Tx81z` (or at the end of
  `ALL`; picker order is `ALL`'s). Default device name is `"RE-PLAYER n"` via `default_name`.
- Capabilities: `has_kit` false, `has_patch` false, `has_roll` true, `has_lfos` true, `accepts_midi_fx` true, `enabled`
  same as every kind. Add one capability question for the sample reload: the kind that plays a saved WAV needs reloading on
  the first frame and on a rate change, so add a written-out `has_sample` (true only for `RePlayer`) or an equivalent
  explicit arm; do not borrow `has_patch`, which means the sampler's zone patch.
- No factory sample: a new `RE-PLAYER` publishes no sample and is silent. The face reads `NO SAMPLE` until a file is loaded.

### Engine: one voice, one sample

- New `acid-core` module (e.g. `replayer`) with the public `RePlayer` machine the app's renderer owns. It owns exactly one
  `Voice::sample`, the tone and amp-envelope settings, two LFOs, a `Sequencer`, and the MIDI-effect bridge/pattern runner
  needed for track effects. It reuses `Voice`, `Tone`, `AmpEnvSettings`, `lfo`/`Setting`, `PolySurface`, `PolyPatternFx`
  and `FxBridge`'s existing seam; any visibility needed for reuse is a small refactor, not a copy.
- No patch and no zone lookup. The machine holds `sample: Arc<[f32]>` (empty when none), `start_seconds`, `repitch`,
  `restart`. A `set_params`-style call re-states tone, LFOs, start, repitch and restart each block without retriggering a
  sounding voice, matching the sampler's dial restatement.
- **Pitch.** There is no measured root. Pitch ratio in semitones relative to native speed:
  `tone_tuning_semitones + device_transpose + (repitch ? midi - 48 : 0)`, where `midi` is the note number and `48` is
  middle C (the app's `FALLBACK_MIDI`/C3 convention). `REPITCH` and `START` are sampled at note-on; the standard per-device
  transpose keeps its existing behaviour for sounding notes on every device.
- **Start point.** `START` is stored in seconds and converted to a sample offset at the engine rate, clamped into
  `0..=sample.len()`. The played region is `start..sample.len()` with no sustain loop. A start at or past the end plays
  nothing. Changing `START` does not move a sounding voice; the next start uses the new value.
- **Note-on rule.**
  1. No sample (or an empty one) → no voice starts.
  2. `RESTART` on → the voice's read position resets to `start`, the voice takes the new pitch/velocity/accent and the amp
     envelope restarts from its current level (`gate_on`).
  3. `RESTART` off and the voice is currently held (its gate open) with a sample still advancing → the read position is
     left alone, the pitch follows the new note when `REPITCH` is on (and stays native when off), the amp envelope restarts,
     and ownership/velocity/accent update.
  4. `RESTART` off and the voice is idle, already released (a release tail does not count), or its sample has reached the
     end → the note starts at `START` from the beginning of the region, as case 2.
- **Note-off / length.** Keyboard release or a sequence note's length end calls the voice's `note_off`, so the amp envelope
  releases normally; the sample source does not loop and stops at the end. Mono ownership follows the sampler's `Owner`
  rule: a release only closes the voice if its own key/token still holds it, and a panic/stop/pause cuts or releases every
  voice as the sampler does.
- **Monophonic sequence runner.** One active sequence note: `(NoteId, remaining_cells: u16, source_note_slot)`. At each
  delivered step count down and release at zero, then process pattern notes starting at this step in `Pattern::notes`
  table order. Each new note takes the single voice (last note at a cell wins); since it is mono, a new note cuts the
  previous note's gate under the note-on rule above. Keyboard notes and sequence notes share the one voice with the same
  owner rules as the sampler.
- **LFOs, amp envelope, effects.** The 303 tone stage, `ADSR` envelope, both LFOs and their `RETRIG` countdowns, the shared
  performance/transport semantics, track effects and MIDI effects behave as on the sampler; the existing `row_env`,
  `row_lfo` and `lfo_control` code is reused. `REPITCH` off still passes through the tone filter, so cutoff/resonance and
  the filter envelope remain audible.

### Long roll notes and self-suppression

- `pattern::Note.length` widens from `u8` to `u16` cells (`1..=65535`); `Note::end()` and any arithmetic widen with it.
  `Step.length` stays `u8` and bar-bounded. `normalised_note` stops clamping a note's length to the cells left in the bar:
  it keeps `start < PATTERN_SLOTS` and `length >= 1`; a saved length that is too large for `u16` is a serde refusal as any
  out-of-range field is. Old documents' values parse into `u16` unchanged; the save version moves because the binary
  contract changed.
- **The playback rule applies to every roll face** (PolySampler, FM, Juno, TX81Z and RE-PLAYER), on both the direct path
  and the MIDI-effect source path, because they share `Pattern.notes` and the roll:
  - A sequence note's cell countdown is not clipped to the bar; it continues across loop boundaries.
  - Each active sequence note records the pattern note's table slot (its index in `Pattern.notes`) as its identity.
  - At a step, decrement/release first, then trigger starts. When a pattern note's start column matches and a note with the
    **same identity** is still held (its countdown > 0), skip starting it. A note whose countdown reached zero at this very
    step has released and does not suppress, so a 16-cell note on a 16-cell bar still starts once a bar, and a 32-cell
    note starts once every two bars. A release tail after the gate has closed does not suppress.
  - A different note at the same column, or a different pitch, still starts normally. Poly faces may overlap their own
    different notes as today; the mono RE-PLAYER lets the newest note take its one voice.
  - `PatternNoteFx` and the poly/mono active tables widen their `remaining` to `u16` and carry the source slot for the
    suppression check. `MAX_NOTES` and `MAX_HELD_NOTES` stay as they are; a held note still occupies one table slot.
- **Roll UI.** The header keeps its `LEN` selector for the length step-entered chord notes receive (still bar-bounded).
  When a note is highlighted, a `NOTE LEN` numeric field appears in the roll header: it accepts a decimal cell count
  from 1 to 65535, commits on Enter or focus loss, rejects invalid text/zero with the panel's usual notice, and writes
  the note through the same publish/undo path as a drag. The right-edge drag still resizes within the bar. A note block is
  drawn to the bar's right edge, and a note whose length passes the bar carries a small egui-shape continuation marker at
  the bar edge (no font glyph); the `NOTE LEN` field is the exact value. Ctrl+Z treats a field edit as one undo step.
- The `LEN` selector is unchanged; adding length past the bar is done by the highlighted-note field, not by changing the
  entry selector's choices.

### Sample import, storage and reload

- `decoder` gains an uncapped full-decode entry (WAV and the compressed containers) used by the RE-PLAYER door. Existing
  `decode_any` / `MAX_SAMPLES` stay capped for the drum kit decoder and the sampler's patch door, so their refusals and
  ten-second shaping do not move. The compressed arm decodes to the end instead of stopping at a `MAX_SAMPLES` budget.
- The sample browser already returns a chosen path to a door (`SampleDoor`). Add a RE-PLAYER door served by `main`: on
  `LOAD`, decode the whole file to mono at the engine rate, fold/resample with the existing `wav` arithmetic, peak-
  normalise the whole recording to `PEAK` (0.89, the sampler's number), encode mono i16 WAV, and write it under
  `<data>/sounds/` with the source stem folded to a plain name and a `-2`, `-3` suffix if taken (the sampler's
  `free_file_name` rule). Publish the decoded `Arc<[f32]>` to the device, reset or clamp `START`, mark the session dirty,
  and put a decode/write failure on `PanelState::notice` with the existing import vocabulary.
- No trim, fade, loop shaping or end-region arithmetic is applied; the WAV is the whole recording. The stored name is
  saved on the device; file paths are never stored. The existing sample browser preview decodes the chosen file for
  auditioning, using the same uncapped entry so a long file can be auditioned past 21.8 s.
- On song load, the saved name is read from `<data>/sounds/`; a missing or undecodable file leaves the device silent with
  an empty sample, the face showing `MISSING`, and one notice — the sampler's missing-patch-file pattern. On an audio
  rate change the saved WAV is re-decoded at the new rate and republished with `START` preserved in seconds and clamped.
- `plans/future/wishlist.md` records dynamic time-stretching as a later idea; no stretch control ships in this round.

### State and save contract

- `SharedState` gains the RE-PLAYER half behind atomics/`ArcSwap`: the published sound (`ArcSwapOption` of a named sound
  holding `Arc<[f32]>`, so UI and renderer see the same sample), `START` (`AtomicF32`, seconds), `REPITCH` (`AtomicBool`),
  `RESTART` (`AtomicBool`). Tone knobs, `amp_env` and `lfos` reuse the existing per-device fields and LFO setters.
- `SavedDevice` gains an appended `#[serde(default)] pub replayer: SavedRePlayer` after `tx81z`:
  ```
  pub struct SavedRePlayer {
      pub sample: Option<String>,       // file name in <data>/sounds/
      pub start: f32,                   // seconds, default 0
      pub repitch: bool,                // default true
      pub restart: bool,                // default true
      pub lfos: [SavedLfo; LFOS],       // default flat
  }
  ```
  Every field defaults so a v45 document opens with no sample, start 0, repitch on, restart on and flat LFOs. Tone knobs
  and the amp envelope stay in `SavedDevice::knobs`/`amp_env`, not duplicated here.
- `SAVE_VERSION` bumps **45 → 46**. The version note records the new kind, the appended replayer half and the widened note
  length (a v45 file opens; a v46 file with a >255-cell note is refused by older builds through the version check). The
  persist tests pin a v46 round trip and a v45 open.

### Face

- The face is the sampler's panel family without the patch/zone controls:
  - **Tone row:** the six `Knob::ALL` dials (`TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`) in the first
    six cells; the seventh cell is `START`, a dial/readout in the `RePlayerControl` catalogue mapped over `0..sample
    duration` with the tooltip showing seconds. It does nothing to a sounding voice and clamps to the sample's duration.
  - **`ADSR`, `LFO1`, `LFO2` boxes:** the sampler's shared `row_env`, `row_lfo` and `lfo_control` boxes, same cells and
    behaviour; existing LFO controls keep their captions, including the LFO dials' `RETRIG`.
  - **Sample heading:** the open middle of the shared performance row (`layout::patch_cell`) shows the sample name, or
    `NO SAMPLE` / `MISSING`. Clicking it opens a small **sample card** with a waveform of the whole sample, one
    drag-to-set start handle, a `START` seconds text field, a `LOAD` key that opens the sample browser, and `CLOSE`.
    Changes apply live (no draft/save dance); `LOAD` and missing-file failures use `PanelState::notice`.
  - **`REPITCH` and `RESTART` keys:** two toggle keys in the currently unused upper row of the performance band
    (`layout::perform_rows(l.perform.area).top`), drawn with the key/card-button face, lit when on, both defaulting on.
    `REPITCH` toggles key tracking; `RESTART` toggles restart-on-new-note. Exact rects live beside the sampler's geometry
    helpers and scale with the panel like the other keys.
  - **Roll:** `has_roll` true; the shared roll and mini preview are used, including the new `NOTE LEN` field and
    continuation marker. The shared performance/transport/switches rows and the strip/mixer/device-card entries apply as
    on every pitched device. `ZONE`/`PATCH`, the patch card and the sampler edit card are not shown on this face.
- Tooltips/tips catalogue gains entries for the new controls; new keyboard/hover help names `START`, `REPITCH`, `RESTART`
  and the `NOTE LEN` field. The shared `LEARN` key is present as on every face; learnability of the three new controls is
  covered by the player's MIDI answer below.
- **MIDI learnability (player decision to confirm at handover).** Working proposal: `START`, `REPITCH` and `RESTART` are
  device-scoped `PerformanceTarget`s (like the sampler's `ZONE` and LFO controls) and can be learned; shipped controller
  templates are not extended for the new device, because the templates map the generic focused knobs and operations and
  the newer synth kinds likewise ship no device-specific template rows. The sample heading/sample card are not learnable
  targets.

### Book, tips and screenshot

- New guide page `docs/guide/src/35-the-re-player.md`, a line in `src/SUMMARY.md` under Part II after the other
  instruments, and a cross-reference from `18-a-rack-of-devices.md` naming `RE-PLAYER`. The page covers the face, `START`,
  `REPITCH`, `RESTART` (including the restart-off carry-on rule), the sample card/browser, one-shot sample playback and
  the fact that long files import whole.
- Update the roll page (`27-the-poly-sampler.md`, shared by the note faces) for note lengths past the bar, the `NOTE LEN`
  field, the continuation marker and the held-note suppression rule; note the same rule on the other roll/FM pages if
  their wording claims a bar-bounded length. Update `20-reference.md`'s sampler/device reference for the new kind.
- `docs/guide/check.sh` gains pinned facts for the new face/caption and the long-note rule; removed claims about every
  roll note ending at the bar are added to its gone-guards.
- New face screenshot captured through the README recipe (`docs/guide/src/img/README.md` gets its row), with a fresh
  `TAKKA_ACID_DATA_DIR`; the roll page's images are retaken only if the new marker/field changes what they show, per the
  README's state notes. Update `ui/tips.rs` and `ui/help.rs` wording and their tests.

### Tests that make it safe

- **Core (`acid-core/tests` and unit tests):**
  - `RePlayer` plays a sample through one voice; `START` changes the first rendered sample/offset; a sample longer than 10 s
    and longer than `MAX_SAMPLES` at 48 kHz plays past the old boundary; a full decode of a long WAV/compressed file
    returns the whole length.
  - Pitch: `REPITCH` on at MIDI 48 is native speed and at 60 is an octave up; `REPITCH` off leaves every key at native
    speed; `TRANS -/+` shifts in both modes; `TUNING` still shifts through the tone stage; no measured-root control exists.
  - `RESTART` on restarts at `START` on every new note; `RESTART` off preserves read position and restarts the amp
    envelope while held and advancing, retunes when `REPITCH` on, and starts at `START` after release/natural end/idle;
    mono newest-note-wins and owner release rules; stop/pause/panic.
  - Long notes: a note longer than the bar holds across loops and suppresses its own next start until countdown reaches
    zero; a note of exactly one bar starts every bar; a different note at the same column still starts; direct and
    MIDI-FX source paths on PolySampler/FM/Juno/TX81Z and the mono RE-PLAYER; pattern serde round trip with a >255-cell
    length; `normalised_note` keeps long lengths and still rejects zero/start-out-of-bar.
- **App (`tests/*_live.rs`, persist and renderer tests):**
  - `devices_live`: `RE-PLAYER` appears in the picker, adds as a device, has roll/LFOs/MIDI effects and no kit/patch; strip
    and device card name it.
  - `replayer_live`: face draws the six tone dials, `START`, `ADSR`/LFO boxes, sample heading, `REPITCH` and `RESTART`
    keys both lit by default; toggling each changes state and persists; sample card `START` field and `LOAD` door; missing
    sample notice; roll opens and `NOTE LEN` edits a selected note; render path produces the sample at the expected
    pitch/restart behaviour through real blocks.
  - `roll_live`/`bar_edit_live`: `NOTE LEN` appears only with a highlighted note, accepts long values, rejects bad text
    with a notice, draws the continuation marker, drag still clamps inside the bar, undo restores, all roll faces.
  - `persist.rs`: v45 document opens with default replayer half; v46 round trip saves sample name, start, switches and
    LFOs; a >255-cell note survives the save; version pin updated.
  - `renderer`/`mixer`/`no_alloc`: RE-PLAYER has a render machine, receives keyboard/sequence notes and track effects,
    and the audio path still allocates nothing; sample reload on rate change publishes the new-rate sample.
  - `docs/guide/check.sh`: all pins and gone-guards pass.

## What is left to the builder

- File and module placement for the new core machine and the app face/panel, exact module visibility refactors needed
  to reuse the sampler's LFO/tone/MIDI-effect helpers without changing sampler behaviour, exact face/card rects and ids,
  the `SavedRePlayer` write bits in the persist switches, and the numbered task breakdown in the phase plan.
- The exact sample-browser card wording and the waveform-start geometry, settling on the existing card conventions; the
  `NOTE LEN` field's text-edit widget and notice wording follow the existing sampler `TIME` field.
- Whether a held long note on a poly face suppresses only its own table slot or also a same-slot note after the pattern
  was edited live is not a player-facing question: use the table slot identity as specified; tests pin it.
- **One player answer still open at handover:** confirm that `START`, `REPITCH` and `RESTART` should be MIDI-learnable
  (working proposal: yes, as device-scoped targets; shipped templates unchanged). The default `REPITCH` is proposed on;
  say if it should open off.
