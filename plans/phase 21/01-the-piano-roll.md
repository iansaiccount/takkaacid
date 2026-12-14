# The piano roll and the PolySampler

## What is wrong today

- **The sampler's pattern player is monophonic.** The sound engine is already ten-voice polyphonic for the keyboard
  (`SamplerMachine` has ten `Voice`s and stealing), but `impl Performer for SamplerMachine` keeps one `sequence_note` and
  releases it at every step: a sampler pattern is one note at a time.
- **A pattern step has no length.** A note starts at its step and is released at the next step boundary, whether that is a
  rest or another note. There is no way to hold a note through rest, tie two steps, or express a note longer than one grid
  cell. The sampler's filter and release tails are on the sample, not on a gate, so today's longest note is one step.
- **There is no place to write a chord or overlap.** The step row is a fixed bar of cells with one `Step` each, and the
  face spends 104 design pixels on it (80 after phase 15). It cannot draw or edit several pitches at once, and there is no
  pattern type that holds more than one note per step.
- **The sampler is one device kind.** `DeviceKind` has three entries, and every `has_patch`/`has_kit`/face/route decision
  names `Sampler` by equality in places; a second sampler kind would be a second copy of the face, patch box, LFOs and
  save half unless the sound base is split out first.

## The player's calls

Settled 2026-12-14 in the design conversation:

- **A new `POLYSAMPLER` kind beside the working `SAMPLER`.** The current sampler stays as it is; the new machine has
  every current sampler control (six tone knobs + `ZONE`, two LFOs, the shared performance row, the switches, the transport,
  the patch card and edit card, the mixer strip) and adds a **piano roll** for polyphonic patterns. The sampler's sound,
  voice pool, patch, LFO and tone code is one base shared by both kinds; how a pattern is played is separate, one playback
  layer per kind.
- **Note lengths are whole grid cells.** A note is N cells of the pattern's grid (`1/16`, `1/32`, `1/8T`), snapped to
  cells; there is no fractional gate shorter than a cell this round. Length 1 is today's sampler note.
- **The poly note carries pitch, start cell, length, velocity and accent.** No `slide` flag on a poly note: slide is a
  single-line glide and the mono sampler keeps it.
- **The mono sampler gets a per-step length modifier**: drag a lit step key sideways to set its length (`1..=cells left
  in the bar`), drawn as a tail strip across the keys it covers; drag up/down still changes pitch, and the drag locks to
  whichever axis it moved in first. A longer note holds through following rests; a new note still cuts and retriggers it
  as today, and slide still glides. Shift+drag remains fine pitch.
- **The roll lives in a `ROLL` mode like `MIX`.** A `ROLL` key on the PolySampler swaps the five middle bands (
  knob band + LFO/performance bands + step band — about 948 × 410 design pixels) for a full piano roll; the top strip,
  switches row and transport stay live, and the same key brings the control face back. Outside `ROLL` mode the PolySampler
  face is the sampler face with a small read-only summary of the roll in the step band.
- **Roll gestures**: click an empty cell adds a note (length 1); drag a note moves time and pitch; drag its right edge
  resizes; double-click deletes; Shift+click toggles accent; the wheel scrolls pitch; the playhead follows `REVERSE`. Up
  to 128 notes a bar.
- **`SAVE_VERSION` 24**; one shared `Pattern` gains a fixed note list beside `steps`, so old mono files write identical
  bytes and banks/saves/copy/clear/transpose keep one path.

## Goals

- A `POLYSAMPLER` device kind in the picker, rack, strip, mixer, save files, banks, demos and the book, with the same
  face, controls, patch card/edit card, LFOs, tone and `SavedSampler` half as `SAMPLER`.
- Polyphonic pattern playback: any number of notes up to the bar's 128-note cap, each with a whole-cell length, velocity
  and accent, played on the sampler's ten voices with its existing stealing.
- A piano roll in `ROLL` mode that makes poly patterns writable and readable: pitch grid with labels, bar columns, beat
  framing, note blocks, selection, playhead, add/move/resize/delete/accent, wheel pitch scroll, and keyboard/MIDI step
  entry.
- A per-step note length on the mono sampler's step row, with a sideways-drag gesture and a visible tail, defaulting to
  length 1 so every existing pattern sounds identical.
- One shared sound/patch/LFO/voice base (`SamplerMachine`) with separate pattern playback layers (`MonoPlayer` for
  `Sampler`, `PolyPlayer` for `PolySampler`); future sound/control features added to the base apply to both machines.
- Documentation of the new machine and roll in the guide, reference, `check.sh` pins, `EAR_TESTING.md` and screenshots.

## Non-goals (this round)

- No fractional or sub-step note lengths (staccato shorter than one cell). Whole grid cells only.
- No micro-timing offsets, swing per note, velocity editor drag or per-note automation; velocity comes from MIDI/keyboard
  entry and defaults to 127, accent is Shift+click as on the step row.
- No polyphonic `slide`; poly notes carry no slide flag. The mono sampler's slide is unchanged.
- No new clock: `Sequencer` stays the shared step clock for every machine. "Playback separate" means separate
  `Performer` playback layers, not a second clock.
- No change to 303 or drum-machine behaviour: they ignore `Step.length` and `Pattern.notes`; their patterns write no new
  bytes.
- No automatic conversion from notes back to steps, and no note-to-step/chord-to-single-line flattening when pasting on a
  mono machine. A mono pattern pasted onto a PolySampler converts steps to notes (below); a bank written on another
  machine still warns and loads verbatim.
- No patch/zone/trim/import changes, no factory patches for the new kind beyond reusing the sampler's sixteen, no second
  LFO row, no `ROLL` on `ACID`/`DRUMS`/`SAMPLER`, no keyboard shortcut for every roll gesture beyond the small map
  below, no solo/clip-light/makeup-gain wishlist items.

## Anti-goals

- A second copy of the sampler sound, face, patch card, edit card, LFO row or `SavedSampler` half. If a control or sound
  feature lands on `SAMPLER` and not `POLYSAMPLER`, the split failed.
- Two pattern banks or two save formats for the two sampler kinds.
- A roll that leaves the face or hides the transport: it lives in the five middle bands, and `MIX`/`ROLL` alternate.
- A note list that allocates on the audio path. `Pattern` stays `Copy`; the note table is a fixed array.

## Constraints

- **No allocation and no lock on the audio path.** `Pattern` stays `Copy` with a fixed `[Option<Note>; MAX_NOTES]`
  table; `MonoPlayer`/`PolyPlayer` keep fixed arrays; the base keeps fixed voice/note/token tables; `tests/no_alloc.rs`
  gains a PolySampler window.
- **The save file is a contract.** `SAVE_VERSION` bumps 23 → 24; `Step.length` defaults to 1 and is skipped when 1;
  `Pattern` notes serialize only when non-empty; old v23 documents open with no notes and every step length 1; pinned
  byte fixtures are regenerated for 24 in the same change.
- **One catalogue per control, no `_` arms.** `DeviceKind` gains a variant and every match is written out;
  `DeviceKind::ALL` is the picker order; `Switch::ROLL` is one switch in the switches catalogue shown only on a face
  whose kind has a roll; every new control has a `tips::Control`; no positional lists; no `==` on a catalogue enum.
- **One mapping per question.** Note conversion `notes_from_steps`, note geometry/hit testing (`ui/roll.rs`), velocity
  conversion (`velocity_to_gain`) and the note-duration countdown arithmetic each exist once.
- **Tests through the panel.** Face/roll behaviour is tested in `rust/crates/acid-app/tests/*_live.rs` through
  `draw_panel`; pure geometry/rules are tested beside their modules; no private helper is the only proof of a gesture.
- **No font glyphs.** ASCII labels and egui shapes only; `edit::pitch_name`'s fixed table supplies note names.
- **Book travels with the code.** New page for the poly sampler and roll, pages that describe changed behaviour updated,
  `check.sh` pins the new facts, screenshots and `img/README.md` rows updated.

## Approaches, and why these won

| Decision | Alternatives | Chosen, and why |
|---|---|---|
| Where the roll lives | **A** `ROLL` mode like `MIX`; **B** the roll is the face and controls move behind a toggle/card; **C** a modal roll card | **A.** The five middle bands are 948 × 410 design px and free for a takeover the app already does (`MIX`); the top strip, switches and transport stay usable; the trade (no knobs while the roll is up) is one key away on the same face. B stops the new machine having the sampler's face; C hides the controls and transport behind a modal `CLOSE`. |
| Length model | **L1** whole grid cells; **L2** fractions of a grid step | **L1.** Note-on/off always land on step boundaries, so the shared clock, swing, reverse and the existing timing tests stay exact. Trade: nothing shorter than a cell; the grid's finest division is 1/32. L2 would add sub-step events to the clock every machine uses. |
| Pattern model | **P1** fixed note table beside `steps` in the one `Pattern`; **P2** a separate `PolyPattern` and `PolyBank`; **P3** make `Pattern` an enum of step/note bodies | **P1.** `Step` already carries fields for more than one machine (drum masks sit beside 303 notes) and each machine reads its half; `Pattern` stays `Copy` and every bank/save/clipboard/transpose/grid path keeps one type. P2 duplicates the whole bank and document plumbing; P3 touches every `.steps` site (254 of them) and adds a match at sites that only have one body. |
| Engine split | **E1** shared `SamplerMachine` base + `MonoPlayer`/`PolyPlayer` `Performer`s; **E2** copy the sampler module for the new kind; **E3** make the machine generic over a playback policy | **E1.** The pool/sound/patch/LFO/tone/keys are the future-feature surface and must exist once; the two pattern readers are small and different enough to be two types. E2 fails the anti-goal; E3 makes every control method monomorphised for a difference only `step` needs. |

## The how

### 1. `acid-core/src/pattern.rs` — the shared pattern with note lengths and notes

```rust
/// Notes one bar can hold. 32 cells × four voices at the widest grid; a full slot table keeps `Pattern` `Copy`.
pub const MAX_NOTES: usize = 128;
/// The length of a step that has not asked for one, and the length of a rest.
pub const DEFAULT_STEP_LENGTH: u8 = 1;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Note {
    pub start: u8,          // grid cell, 0..PATTERN_SLOTS
    pub length: u8,         // whole cells, 1..=PATTERN_SLOTS - start
    pub pitch: Pitch,
    pub octave_offset: i8,
    pub velocity: u8,       // MIDI 0..=127, default DEFAULT_VELOCITY
    pub accent: bool,
}
```

- `Note` methods: `midi()` (via `step_midi`), `audible()` (`NOTE_LOW..=NOTE_HIGH`), `end()`, `transposed`,
  `new(pitch, octave, velocity, accent, start, length)`; the playable range and canonical `(Pitch, i8)` spelling are the
  same lattice `Step` uses.
- `Step` gains `#[cfg_attr(feature = "serde", serde(default = "default_step_length", skip_serializing_if = "..."))]
  pub length: u8`. `Step::rest()` and `Step::note()` have `length: 1`; `Step::transposed` and toggle/flag edits preserve
  it; `Step::rest()` resets it to 1 (Clear). `DEFAULT_STEP_LENGTH` and a serde default/skip helper are one pair.
- `Pattern` gains `pub notes: [Option<Note>; MAX_NOTES]`. `Pattern::default/empty/empty_in/from_steps*` start it empty;
  `Copy`, `PartialEq`, `Eq` unchanged in shape; `Pattern` equality now includes notes and step lengths.
- One note table invariant, applied on deserialisation and in one `Pattern` normaliser: `start < PATTERN_SLOTS`,
  `length >= 1`, `length <= PATTERN_SLOTS - start`, `velocity <= 127`, canonical `(Pitch, octave_offset)` spelling
  (a `CHigh` folds into `C` + one octave), at most `MAX_NOTES` live notes; invalid slots are dropped (with a note slot's
  `length == 0` or `start` out of range) and excess notes truncated. Pitch is **not** required to be inside the playable
  range: like `Step`, an out-of-range note stays stored and `audible()` answers false, so the octave/transpose buttons
  round-trip (transpose out, transpose back) and playback skips it; the roll's click/move clamps new edits to the range
  and hides out-of-range notes in the two-octave view. A note at `start >= grid.len()` is **held**: it stays in the table
  and plays nothing, exactly like a step a narrower grid stopped playing; widening brings it back.
- `Pattern` note helpers (one place for the arithmetic): `notes()` iterator over live slots, `notes_mut`/`add_note`,
  `remove_note(slot)`, `set_note(slot, Option<Note>)`, `note_count()`, `held_notes_beyond(grid)`, and
  `notes_from_steps(self) -> Self`: for each sounding, audible step in the current bar, append a `Note` at that step with
  the step's pitch/octave/velocity/accent and its `length` clipped to the bar (slide dropped). It is the one conversion
  from a mono pattern to a note pattern, used for a new PolySampler's starter, a demo loaded on a PolySampler, and a
  clipboard paste of a pattern with no notes onto a PolySampler.
- `with_grid` keeps notes unchanged (playback clips notes to the bar; notes starting outside are held); `transposed`
  transposes live notes through the same helper `Step::transposed` uses; the serde reader/writer writes `notes: Vec<Note>`
  in document order, skipped when empty, and reads a missing field as empty. `PatternFile` keeps writing only the steps
  that play plus held steps for mono as today; a note past the current grid is written in `notes` so widening after a
  save still restores it. `held_steps_beyond` keeps its meaning for mono; PolySampler's `GRID` status uses
  `held_notes_beyond`.
- Mono machines ignore `notes` and `Step.length`; drums ignore both; 303 ignores both. Because `Step.length` is skipped
  when 1 and `notes` when empty, a pre-24 mono pattern serialises to the same bytes (pinned by a fixture test).

### 2. `acid-core/src/sampler.rs` and `sequencer.rs` — one sound base, two playback layers

**`Performer` grows the position and the pattern.** The clock must tell a poly player *which* step and *what bar* it is
delivering; the current `fn step(&mut self, step: &Step)` cannot say that. `acid-core/src/sequencer.rs`:

```rust
pub trait Performer: Sized {
    /// Make the step at pattern index `at` sound; `pattern` is the whole bar for a player that reads notes.
    fn step(&mut self, at: usize, pattern: &Pattern);
    fn release(&mut self);
    fn render(&mut self, out: &mut [f32]);
    fn arm(&mut self);
}
```

`Sequencer::deliver` calls `performer.step(sounding_step(position, self.reverse, len), &self.pattern)`, so `at` is the
sounding step index exactly as `sounding_step` publishes the playhead. The 303's `Voice` and `DrumMachine` read
`pattern.steps[at]` and behave unchanged; the clock, swing, bar line, start/pause/stop/resume and `bar_line` are
untouched.

**`SamplerMachine` becomes the base**: patch, `[Voice; VOICES]`, per-voice note/token ownership, ages/stealing, `[Lfo;
LFOS]`, transpose, settings (tone/LFO/zone), `apply_settings`, `note_on`/`note_off`/`note_off_all`, `strike`, modulation,
`pan`, `render`, `sounding`, `is_held`, `held`, `set_patch`, `set_params`, and `set_transpose`. It loses `sequence_note`,
`prev_slide` and its `Performer` impl.

- **Tokens and ownership.** A voice remembers why it sounds: `Key` (the keyboard/MIDI set) or `Seq(NoteId)` where
  `NoteId` is a monotonically issued `u64`. `SamplerMachine::note_on` (keyboard) marks `Key`; `note_off(midi)` releases
  only the newest `Key` voice playing that midi; `held()` and `is_held(midi)` report **keyboard-held** voices only (the
  set `renderer::follow_keys` compares against), so a sequence note can never be released by letting go of a key, a held
  key cannot be cut by a sequence release, and pressing a key of a pitch a sequence note is sounding gets its own voice.
  `SamplerMachine::strike(midi, velocity, accent) -> Option<NoteId>` is the sequence entry point; `release_note(id)`
  releases the voice only if its token still holds; `glide_note(id, midi)` retunes that voice without retriggering (the
  mono slide path); `note_off_all()` releases everything. A stolen voice's token is retired, so a later `release_note` is
  a harmless no-op. One token/track array per voice, fixed size, no allocation.
  **Voice taking** keeps the existing precedence for a keyboard note (`free` → newest `Key` voice already playing that
  midi → quietest → oldest) and uses `free` → quietest → oldest for a sequence strike, so a sequence note never reuses a
  sounding same-pitch voice: two overlapping poly notes on one pitch get two voices and each token releases only its own.
  Any strike may steal the quietest/oldest voice in the ten-voice pool, including a held `Key` voice when the pool is
  full; ownership protects release matching, not a voice against stealing.
- **`MonoPlayer`** (private to `sampler.rs`, implements `Performer`) keeps `machine: SamplerMachine`, `note: Option<NoteId>`,
  `midi: Option<u8>`, `prev_slide: bool`, `remaining: u8`. On `step(at, pattern)`:
  1. Read `step = pattern.steps[at]`; `sounding = step.on && step.audible()`; `length = step.length.max(1).min(cells
     left in the bar)`.
  2. **Slide first.** If `sounding` and `prev_slide` and the previous note is still held: `glide_note` to the new midi,
     update `midi`, set `remaining = length` (the slide step's own length replaces the old note's), `prev_slide =
     step.slide`, return. Doing this before the expiry decrement is what keeps a length-1 slide gliding: the old note's
     step boundary is the slide's trigger, not its expiry.
  3. Otherwise decrement `remaining` if a sequence note is held; at zero `release_note` and clear it.
  4. If `!sounding`: clear `prev_slide` and return — a note still inside its own `remaining` keeps holding through the
     rest.
  5. Otherwise (sounding, no slide): release the held sequence note if it is still sounding (a new note cuts the held
     one), `strike` with `velocity_to_gain(step.velocity)` and `step.accent`, record its token, set `remaining = length`,
     and `prev_slide = step.slide`.
  With the default length 1 and no slide: step 3 releases the previous note at every next boundary before step 5 strikes
  or step 4 rests, exactly today's behaviour and the existing sampler tests. `release()` releases only the sequence
  token; `arm()` clears `prev_slide` (and any stale token after a stop).
- **`PolyPlayer`** keeps `machine: SamplerMachine` and a fixed active table of `(NoteId, remaining: u8)` sized
  `VOICES` plus a count. On `step(at, pattern)`: first decrement every active `remaining`, release and prune those at
  zero and any whose token is no longer active in the base (a stolen voice); then for each live note in `pattern.notes()`
  with `note.start as usize == at` and `note.audible()`, `strike(midi, velocity_to_gain(note.velocity), note.accent)`
  and record `(id, note.length.clamp to cells left in the bar)`; prune the table against the base's live tokens after
  each strike so stealing cannot leak a slot. Notes whose start is outside `pattern.len()` are held and skipped. A note
  lasts its length in **playback** steps from where it starts: under `REVERSE` a note triggers when its `start` reaches
  the sounding index and counts its length forward in clock steps, the same rule the mono note and slide follow.
  `release()` releases every active token; `arm()` releases any leftover sequence tokens and clears the table.
- **`Sampler` and `PolySampler`** keep the same private shape: `{ sequencer: Sequencer, player: MonoPlayer|PolyPlayer }`
  and the same public API (`new`, `set_patch`, `set_params`, `note_on`, `note_off`, `note_off_all`, `sounding`,
  `is_held`, `held`, `pan`, `render`, `set_pattern`, `set_bpm`, `set_swing`, `position`, `start`, `start_at`,
  `start_later`, `stop`, `pause`, `resume`, `set_reverse`, `is_reverse`, `bar_line`, `set_transpose`). Every method
  forwards to the base or the sequencer; `render` does `let Self { sequencer, player } = self;
  sequencer.render(player, out)`. `stop`/`pause` call the base's `note_off_all()` (releasing keyboard and sequence
  voices alike, exactly as `Sampler` does today) and then stop/pause the clock; the clock's own `Performer::release`
  closes only sequence tokens (what a gate close means). `resume` resumes the clock.

Future features on the machine (a new LFO, another tone knob, a patch/zone change) are added to `SamplerMachine` and
both kinds inherit them through the same forwarding methods; a new pattern-playback behaviour is a change to the
relevant player only.

### 3. `acid-app` — the fourth kind, and sharing the sampler everywhere

- **`device.rs`**: `DeviceKind { Acid, Drums, Sampler, PolySampler }`, `ALL: [DeviceKind; 4]` in that order,
  `name()` → `"POLYSAMPLER"` (the picker caption, the default-name stem `POLYSAMPLER 3`, and the save-file string),
  `has_kit()` false, `has_patch()` true, `has_roll()` true (new, written out; only PolySampler), `enabled()` the rack cap
  for all four. `DeviceKind::from_name` derives from `ALL`. `Device::on` builds the starter pattern for a kind: for a
  face with a roll, the starter is converted with `notes_from_steps` so a new PolySampler's roll opens on a phrase rather
  than silence.
- **`persist.rs`**: `SAVE_VERSION = 24`, with its version note (24 adds `Pattern.notes`, `Step.length` and the
  `POLYSAMPLER` kind). `SavedDevice` and `SavedSampler` need no new field: the new kind reuses the `sampler` half
  (`patch`, `zone`, `lfos`) and the same `tone` knobs. `sanitize`, `bank_kind_notice`, `RackDocument`, `BankDocument`
  all use the kind catalogue and carry the new name. `from_mirror`/`SavedDevice` default for old files unchanged. Pinned
  fixture bytes move to version 24; a v23-shaped JSON fixture without `notes`/`length` is kept and asserted to open with
  no notes and every step length 1. `tests/persist.rs` pins a v24 song with a PolySampler: kind string, bank notes with
  lengths, `SavedSampler` patch/zone/lfos, and both sampler kinds in one rack.
- **Every `DeviceKind::Sampler` decision becomes a shared question**: the compiler walks the exhaustive matches, and
  `has_patch`/`has_roll`/`matches!(kind, Sampler | PolySampler)` replaces equality where the answer is "this is a
  sampler". Named sites: `audio/renderer.rs` (`Machine::of`, `render`, `service_note`, `service_sampler`, `is_quiet`,
  `pan`, all the delegating methods), `ui/mod.rs` face selection and waiting notes, `ui/face.rs` computer keys/knob
  mirror, `ui/dispatch.rs` panel keys, `ui/sampler_panel.rs` edit-card guard, `ui/banks.rs` armed hints, `main.rs`
  demo load and patch/rate paths, `demo_render.rs`, `ui/device_card.rs` picker/tests. `sampler_patches::fill_if_silent`
  and the rate reload already ask `has_patch` and so cover both.
- **`audio/renderer.rs`**: `Machine` gains `PolySampler { sampler: Box<PolySampler>, patch: Option<Arc<Patch>> }` beside
  `Sampler`. Because both sampler types have the same public surface, a private `SamplerSurface` trait implemented for
  both carries `service_sampler` (one `Arc` compare for the patch, `notes_stale` on swap, the six tone knobs/both
  LFOs/`ZONE` every block) and `follow_keys` (the fixed-size key-set scratch compared with `held()`/`is_held`, striking
  new keys and releasing let-go ones), so the fourth kind adds one arm and one implementation, not a second copy of the
  per-block wiring. `is_quiet` (`sounding() == 0`) and `pan()` include both; the note gate path copies the same
  `NOTE_SLOTS` set and velocity for both. No allocation in any path; `tests/no_alloc.rs` gains a PolySampler window
  (chord playback, overlap, keyboard, patch swap).
- **`state.rs`**: `SharedState`'s kind is `PolySampler` for the new device; its pattern edits stay clone-on-write
  through `ArcSwap<Pattern>`, with note edits going through `SharedState` methods modelled on `set_step` (`add_note`,
  `update_note`, `remove_note` or one `edit_pattern` helper) so the UI never mutates a published `Pattern` in place.
  `for_kind`/`with_tempo_for` need no sampler-specific field change: LFOs, zone, patch and the tone atomics are already
  shared by every kind that asks.
- **The sampler's shared half works for both**: `sampler_panel::draw` (knobs, LFO row, patch heading, shared performance
  row) is painted for both kinds; the patch card and edit card guard on `has_patch` (not `== Sampler`), so a PolySampler
  gets the same sixteen patches, the same picker, the same edit card and the same draft/preview flow. `ui::dispatch`'s
  computer keyboard plays notes on a PolySampler as on a Sampler (`face::computer_keys`), `read_knobs` reads the same six
  tone atomics plus `ZONE`, and the mixer treats the strip as any other sampler.
- **Demos and loaders**: loading a demo on a PolySampler enters the same arm as Acid/Sampler (`main.rs`), then converts
  the loaded bank's patterns through `notes_from_steps` (and republishes the current pattern) so the roll has the
  demo's notes. A named bank written on another machine still loads verbatim and `bank_kind_notice` warns; a bank written
  on a PolySampler carries its notes.

### 4. The face: the PolySampler and the `ROLL` mode

**Layout.** `layout::roll_area(&l)` is the rectangle from `l.knobs.area.min` to `l.steps.bottom()` at the panel's inset
width — the same 948 × 410 design pixels `MIX` takes over (knob band + performance band + step band incl. gaps). No band
constant changes; the top strip, switches band and transport band stay where they are and the volume knob on the top strip
stays visible.

**Face outside `ROLL`.** The PolySampler face draws the sampler's knob band, LFO row and shared performance row exactly
as `SAMPLER` does, using `sampler_panel::draw`. Its step band is a **read-only summary of the roll**
(`roll::preview`): the bar's columns across the band, the live notes drawn as blocks with the pitch span of the notes
present compressed into the band (minimum 2 px block height; an empty roll is an empty well), beat framing and the
playhead wash on the sounding column; no labels, no editing. Clicking it opens `ROLL` mode. The switches row shows a
`ROLL` key on a face whose kind `has_roll()` is true (other faces keep their eight switches and their rects); `ROLL` is
lit while the mode is up. `ROLL` and `MIX` are mutually exclusive faces over the same bands: opening one closes the
other. `PanelEdit` remembers per device whether its roll was open, its pitch scroll and its selected note, like the step
selection; a device without a roll ignores the flag.

**`ROLL` mode.** The face skips `sampler_panel::draw` and the step band, and draws `roll::draw` into `roll_area` (the
top strip, switches and transport still draw; `MIX` remains available and closes the roll if opened). `View`:

- **Gutter** at the left (about 52 design px) names each visible row with `edit::pitch_name` (`C#3`, `A1`); rows are
  shaded by black/white key, every beat column is framed (`Grid::is_beat`), the bar is outlined.
- **Grid** is the whole bar across: `columns = pattern.len()`, each cell `grid.width() / columns`; no horizontal scroll.
  **`VISIBLE_ROWS = 24`** pitch rows (two octaves) give a ~17 design px row, so even at 0.65× a row is > 10 screen px.
  `roll_low` is the lowest visible MIDI note, clamped `0..=83 - VISIBLE_ROWS + 1`; default 24 (C1–B2, which shows the
  starter phrase). Higher pitches are higher on screen. The mouse wheel over the grid moves `roll_low` (clamped) and
  the state remembers it per device.
- **Notes** are rounded blocks from `note_rect` spanning start..start+length cells and one pitch row: normal fill from
  the palette's silkscreen/led light, accent fill `led_accent`, selected with an outline and a face-colour gutter like
  the step selection; the selected note shows a brighter right-edge handle (last ~6 design px) for resizing. Hex ids are
  behaviour: grid cell hit area and note interactions use stable ids (`("roll-grid",)`, `("roll-note", slot)`), and a
  drag stays routed by the note slot's id.
- **Playhead**: the wash at `sounding_step(position, shared.is_reverse_active(), len)` while `state.playing`, drawn over
  the grid, using the existing playhead wash colour.
- **Hit testing and gestures** (pure helpers in `ui/roll.rs`, tested without a window):
  - click (no drag) on an empty cell: add a `Note { start: at, length: 1, pitch/octave from the row, velocity
    DEFAULT_VELOCITY, accent: false }` into the first free slot, select it, set `state.selected = at` and
    `last_pitch/last_octave` to the clicked row;
  - click a note: select it and `state.selected = note.start`;
  - drag a note body: move by whole cells horizontally and semitones vertically, clamped so `start` stays in
    `0..len - 1` and pitch inside the playable range; the note keeps its length; publish live on each frame (clone-on-
    write, like the step pitch drag);
  - drag the right edge: set `length` from the pointer column delta, clamped `1..=len - start`, publishing live;
  - double-click a note: remove it from the pattern and clear the selection if it was selected;
  - Shift+click a note: toggle `accent` (matching the step row's accent gesture);
  - click empty space/model changes elsewhere: selection is validated each frame against the live pattern and cleared if
    its slot is empty or out of range.
  Every edit goes through the `SharedState` clone-on-write note methods, sets `state.dirty = true`, and disarms a pending
  `CLEAR` like any pattern edit.
- **Keyboard and step entry in the roll**: `state.selected` is the selected column (walked by left/right, clamped like
  the step editor), `left`/`right` move it, `up`/`down` transpose the selected note (or `last_pitch` when none is
  selected), `Enter` toggles a length-1 note at the selected column and `last_pitch/last_octave`, `Delete`/`Backspace`
  removes the selected note. `is_panel_key` claims these only on a PolySampler in `ROLL` mode; other faces keep their
  keys. **Step entry requires `ROLL` to be open**: with the roll open, the existing rule (`STEP` mode or Shift held,
  and no card) makes a note arriving from the MIDI queue or the computer keyboard's step entry write a note at
  `state.selected` and the played pitch (replacing an existing note at that column and pitch, keeping other notes in the
  column), with the incoming velocity and `is_accent`, then walk the column right as the mono step editor does. Outside
  `ROLL` mode the mini preview is read-only and the waiting queue is drained without writing, so `STEP` left armed on
  the control face cannot write invisible notes; it takes effect when the roll opens. Shift+click on a note in the roll
  still toggles accent while Shift+note is step entry, as on the mono sampler. The computer keyboard still plays notes
  on a PolySampler outside and inside the roll (`face::computer_keys`).
- **The mono sampler's step length**: `face::step_row` is shared by Acid and Sampler. Add `Step.length` editing only on
  `Sampler` (Acid ignores lengths): a drag that starts on a lit step key tracks the pointer; the first movement past a
  small threshold locks the drag to the dominant axis. Vertical continues today's pitch drag (Shift = fine, unchanged);
  horizontal sets `length = clamp(round(start_length + dx / key_width), 1..=len - index)`, publishes live and draws the
  tail strip across the keys `[index, index+length)` (a thin bar over the keys, clearly distinct from the slide strip).
  Click gestures are unchanged: plain selects, Ctrl toggles, Shift accents, Alt slides, double-click clears; a rest does
  not change length on a sideways drag. The step length is clamped on edit to the cells left in the bar; a stored
  length past a narrower grid is kept and clipped on playback.
- **New tips**: `tips::Control::Roll` (title `ROLL`, ASCII) for the switch and the mini preview's hover; the roll cells
  are a grid like the drum/step cells and take no per-cell tip. No other pointer-landable control is added.

### 5. Controls and pattern operations on a PolySampler

Every existing control works on a PolySampler with the same meaning, through the kind-aware branches:

- **Knobs and LFOs**: the six tone knobs + `ZONE`, both LFOs, `Dest`/`Rate`/`Shape`/`Depth`, patch heading, patch card,
  edit card and draft/preview flow — identical to `SAMPLER` (`has_patch` paths).
- **Shared performance row**: `OCT -`/`OCT +` transpose the pattern (`Pattern::transposed`, notes included); `CLEAR`
  empties the pattern (steps and notes; two-click arming unchanged); `SHUFFLE` is the device's swing; `RANDOM` calls a
  new `ui::randomise::randomised_notes(pattern, seed, density, scale)` for a note face: it replaces the live notes with
  length-1 notes, one per rolled cell at that probability, pitches from the scale and nearest octave inside range,
  velocity default, accent false, guaranteed at least one note and seeded so a result replays; `DENSITY`/`SCALE` are the
  same dials. `RANDOM` on step faces keeps `randomised` unchanged.
- **Grid**: `GRID` cycles the same `Grid` catalogue; a narrower grid **holds** notes whose start is outside it (playback
  skips them; widening restores them), and the status line counts notes held for a note face (`held_notes_beyond`) and
  steps held for a step face.
- **Switches**: `COPY`/`PASTE` carry the whole `Pattern` (notes and step lengths included; clipboard `VERSION` 3, so a
  v2 text is refused). Pasting a pattern with no notes onto a PolySampler converts it with `notes_from_steps`; pasting
  onto a mono machine keeps the steps half as today. `STEP` mode works in the roll as above; `ROLL` opens the roll only
  on PolySampler; `MIX`, `SAVE`, `BANKS` unchanged; `BANK`/`PATTERN` remain engraving.
- **Transport, banks, songs, racks, mixer**: unchanged shared paths; `REVERSE` playhead/`sounding_step` feeds the roll;
  `pause`/`stop`/`resume` follow the existing sampler rules; the mixer strip, effects, pan, mute, fader, duplication,
  rename, colour, device card and MIDI routing work as for `SAMPLER` through the kind catalogue and `has_patch`.
- **`REVERSE` and lengths**: a note starts at its sounding step and lasts its length in playback steps (notes do not
  reach backwards); the roll's playhead follows the same `sounding_step` the step row and drum grid use.

### 6. Persistence, clipboard and documents

- `Step.length` serialises only when it is not 1; deserialising a missing length gives 1. A pre-24 mono pattern
  serialises byte-for-byte as before.
- `Pattern.notes` serialises as a list of `Note` only when non-empty; a missing field reads as no notes; the normaliser
  rejects/clamps as in §1. A mono file from any version opens with no notes; a v24 PolySampler song round-trips its notes
  and lengths.
- `SAVE_VERSION = 24`; `RackDocument`, `BankDocument`, songs, sessions and the state fixture move with it; a v23 JSON
  fixture without the new fields is kept as a load test; pinned bytes are regenerated deliberately.
- `clipboard::VERSION = 3` with its test updated; `Clip::Pattern` holds the whole `Pattern` so notes and step lengths
  travel; a v2 clipboard is refused.
- `SavedDevice.kind` is `"POLYSAMPLER"` for the new kind; `SavedSampler` is unchanged and reused; the rate change, patch
  resolution and `fill_if_silent` all use `has_patch`, so a PolySampler gets a patch on launch and on rate change exactly
  as a Sampler does. `Device::duplicate`, rack save/load, song save/load and `sanitize` keep the kind and bank notes via
  the existing file mapping.

### 7. The book and ear testing

- **New page `27-the-poly-sampler.md`** in `docs/guide/src/SUMMARY.md` under Part II after the sampler, with a
  cross-reference from page 26 (`the-sampler`) and from the picker page (`19-a-devices-card`): what `POLYSAMPLER` is,
  the same controls and patch box as the sampler, the `ROLL` key and the roll's two-octave pitch view, the gestures
  (click to add, drag to move, right edge to resize, double-click to delete, Shift+click accent, wheel to scroll), note
  lengths in grid cells, poly play, and how a note lasts under `REVERSE`.
- **Changed pages in place**: page 26 gains the note-length gesture and links to 27; page 8 (`writing-steps`) gains the
  sideways-drag step length on a sampler and step entry in the roll; page 10 (`the-performance-row`) says the row works
  on a PolySampler and `RANDOM` rolls notes; page 20 (`reference`) gains `POLYSAMPLER`, `ROLL`, the roll gestures and
  the note-length rule; page 23 (`pattern-grids`) documents notes held past a narrower grid; page 21
  (`copy-and-paste`) says a note pattern travels in the clipboard and pasting onto a PolySampler converts a step
  pattern; page 19's picker lists four kinds.
- **`check.sh` pins**: a sentence that `POLYSAMPLER` is a kind and has the roll, the `ROLL` key and the roll gestures, the
  sideways note-length drag and its "whole grid cells" rule, and the "notes held past a narrower grid" rule; negative
  guard that the guide does not say the sampler's pattern is monophonic.
- **Pictures**: retake `picker.png` (four rows, `POLYSAMPLER` included); add `poly-face.png` (a PolySampler face in a
  fresh run with the mini roll preview and `ROLL` key) and `poly-roll.png` (the roll open on a chord/overlapping-note
  pattern); `img/README.md` records each state, fresh `TAKKA_ACID_DATA_DIR`, display check, rects from
  `switches::cell`/`roll::layout`, and the parked pointer. `sampler-face.png` only if its face changed (it does not:
  `ROLL` is only on the PolySampler's switches row).
- **`EAR_TESTING.md`**: a poly sampler section — a chord through the roll, a long note over rests, a short note cut by
  the next, same-pitch overlap triggering a second voice, and the mono sampler's length holding through a rest.

## Files and interfaces

| File | Change |
|---|---|
| `rust/crates/acid-core/src/pattern.rs` | `MAX_NOTES`, `DEFAULT_STEP_LENGTH`, `Note`, `Step.length`, `Pattern.notes` + helpers (`notes`, `add_note`, `set_note`, `remove_note`, `notes_from_steps`, `held_notes_beyond`), serde and normaliser, grid/transpose rules. |
| `rust/crates/acid-core/src/sequencer.rs` | `Performer::step(&mut self, at: usize, pattern: &Pattern)`; `deliver` passes the sounding index and `self.pattern`; no clock change. |
| `rust/crates/acid-core/src/sampler.rs` | `SamplerMachine` base with tokens/key-vs-sequence ownership; `MonoPlayer` and `PolyPlayer` `Performer`s; `Sampler` and new `PolySampler` with the same public API; note-duration countdown and bar clipping in one place per player. |
| `rust/crates/acid-core/src/voice.rs`, `drums.rs` | `Performer` impl signatures updated to read `pattern.steps[at]`; behaviour unchanged. |
| `rust/crates/acid-app/src/device.rs` | `DeviceKind::PolySampler`, `ALL` 4, `has_roll`, starter conversion in `Device::on`. |
| `rust/crates/acid-app/src/state.rs` | `SharedState` clone-on-write pattern/note edit methods; nothing new on the audio path. |
| `rust/crates/acid-app/src/persist.rs` | `SAVE_VERSION` 24, version note, fixtures, `has_patch` paths, v23 fixture and v24 round-trip tests. |
| `rust/crates/acid-app/src/clipboard.rs` | `VERSION` 3; notes/step lengths in the payload. |
| `rust/crates/acid-app/src/audio/renderer.rs` | `Machine::PolySampler`; private `SamplerSurface` shared by both sampler kinds for `service_sampler`/`follow_keys`; all delegating arms. |
| `rust/crates/acid-app/src/ui/roll.rs` (new) | `RollLayout` (`VISIBLE_ROWS = 24`, gutter, grid, `cell_rect`, `note_rect`, `hit`, `apply_move`, `apply_resize`), `draw`, `preview`, pure tests. |
| `rust/crates/acid-app/src/ui/mod.rs`, `face.rs`, `dispatch.rs` | `ROLL` mode face swap, `Roll` switch, `PanelEdit` fields, PolySampler arms in keys/knobs/waiting-note drain, per-device roll state. |
| `rust/crates/acid-app/src/ui/randomise.rs`, `clear.rs`, `row_perform.rs`, `row_transport.rs`, `selection.rs` | Note-face `randomised_notes`; clear/transpose/grid-held status/paste and step entry act on notes for a PolySampler; mono step length gesture on the sampler row. |
| `rust/crates/acid-app/src/ui/sampler_panel.rs`, `device_card.rs`, `banks.rs`, `tips.rs` | `has_patch` guards, four-kind picker/tests/hints, `tips::Control::Roll`, same face for both sampler kinds. |
| `rust/crates/acid-app/src/main.rs`, `demo_render.rs`, `sampler_patches.rs` | PolySampler arms in demo/patch/rate paths; demo bank note conversion. |
| `docs/guide/src/27-the-poly-sampler.md`, `SUMMARY.md`, pages 8/10/12/19/20/21/23/26, `check.sh`, `img/README.md`, `img/picker.png`, `img/poly-face.png`, `img/poly-roll.png`, `EAR_TESTING.md` | The book and ear checks. |

## The tests that make it safe

- **Pattern (`acid-core` `pattern.rs` tests):** `a_step_length_round_trips_and_defaults_to_one`; `a_pre_24_pattern_reads_without_notes_or_length`;
  `a_note_table_round_trips_and_skips_when_empty`; `malformed_notes_are_normalised_to_the_bar`;
  `notes_are_held_by_a_narrower_grid_and_return_when_widened`; `transposing_a_pattern_moves_its_notes`;
  `an_out_of_range_note_is_kept_silent_and_transposes_back`; `notes_from_steps_keeps_pitch_velocity_accent_and_length`.
- **Mono playback (`acid-core/tests/sampler.rs` + new cases):** existing sampler tests stay green unchanged; `length_one_is_exactly_todays_note`;
  `a_longer_note_holds_through_rests_and_ends_at_its_length`; `a_new_note_still_cuts_the_held_one`;
  `a_length_one_slide_still_glides_and_takes_the_slide_steps_length`; `a_rest_clears_slide_even_when_the_note_holds`;
  `length_clips_at_the_bar_end`; a keyboard note and a sequence note of the same pitch do not release each other
  (token ownership); `held()`/`is_held()` report keyboard notes only.
- **Poly playback (`acid-core/tests/poly_sampler.rs`, new):** `a_chord_sounds_all_its_notes` (sounding count, output
  energy); `notes_release_at_their_own_lengths`; `overlapping_notes_keep_their_own_voices`; `same_pitch_overlap_retriggers_a_second_voice_and_releases_the_right_one`;
  `more_notes_than_voices_steal_by_the_existing_rule` (a full pool may steal a held key voice, but its release token
  cannot cut another); `a_note_outside_the_bar_is_held_not_played`;
  `reverse_starts_notes_in_reverse_and_plays_their_length_forward`; `stop_and_pause_release_all_voices_as_the_sampler_does`
  and the clock's `Performer::release` closes only sequence tokens (a held key survives a bare release, not a stop);
  `arm_clears_a_started_bar`; `bar_clipping_keeps_a_note_inside_the_bar`;
  `velocity_and_accent_reach_the_voice_as_on_a_step`.
- **Sequencer:** existing sequencer/timing/Feel tests pass with the new `Performer::step` signature; a test that `deliver`
  passes the sounding index under `REVERSE`.
- **App, through the panel (`tests/poly_sampler_live.rs`, new):** picker adds `POLYSAMPLER`; its face has the sampler
  knobs/LFO row/performance row/patch heading and the mini preview; `ROLL` key appears only on a PolySampler, is lit when
  up, and alternates with `MIX`; roll layout fills `roll_area` at 1× and 0.65× with no overlap; click an empty cell adds
  a length-1 note at that row/column and publishes it; click selects, drag moves in cells/semitones (clamped), right
  edge resizes (clamped to the bar), double-click deletes, Shift+click toggles accent; wheel scrolls pitch and clamps;
  playhead follows `position`/`is_reverse_active`; mini preview click opens the roll; Step mode writes a note at the
  selected column and walks only while the roll is open (outside the roll the queue writes nothing); all shared controls
  (`OCT`, `CLEAR`, `RANDOM`, `SHUFFLE`, grid, copy/paste, transport, patch card/edit card, mixer strip) behave on a
  PolySampler; a pattern with held notes past a narrow grid reports the note count on `GRID`; `RANDOM` on a PolySampler
  rolls notes in the scale/density and at least one; step entry and note-entry velocity/accent.
- **Mono sampler length (`tests/sampler_live.rs`):** `dragging_a_step_sideways_sets_its_length` (horizontal drag changes
  length, vertical drag still changes pitch, Shift+drag still sets fine pitch, click gestures unchanged, tail strip
  paints across the covered keys, clamped to the bar); a step length saved in a pattern and played back holds through a
  rest; Acid's step row does not change length.
- **Persistence and clipboard (`tests/persist.rs`, `tests/clipboard.rs`, `tests/no_alloc.rs`, `tests/mixer.rs`):**
  `the_save_version_is_24`; a v23 JSON fixture opens with no notes/length 1; a PolySampler song/rack/bank round-trips
  kind, notes, lengths and its `SavedSampler` half; a bank written on a PolySampler names it; `clipboard::VERSION` 3
  carries notes/lengths and refuses v2; pasting a mono pattern onto a PolySampler yields notes; PolySampler renders
  through `Machine::PolySampler` with `service_sampler`/`follow_keys` and `is_quiet`/`pan`; the `no_alloc` sampler window
  passes for a PolySampler playing a chord.
- **Device/face integration:** `device_card`/`devices` live tests cover four picker rows, the caption `POLYSAMPLER`
  (ASCII, fits the picker at 0.65×), add/duplicate/rename/remove/colour/MIDI of a PolySampler, patch edit card guard
  using `has_patch`, duplicate copies notes, demo load on a PolySampler converts the bank to notes, and the `POLYSAMPLER`
  default name.

## What is left to the builder

- Exact design-pixel constants inside the roll (gutter width, note corner radius, resize-handle width, wheel step,
  row-label font size) and the look's final polish, as long as the 948 × 410 area, 24-row pitch window, whole-bar width
  and 0.65× readability hold.
- The exact internal shape of `SharedState` note mutators and `PanelState`/`PanelEdit` roll fields, and whether the roll
  selection is a slot or a stable id, provided selection cannot survive into a removed note and every edit is
  clone-on-write.
- The exact `randomised_notes` spread (it must be deterministic from seed/density/scale, in-range, length 1, at least
  one note, and never touch anything but notes).
- The task breakdown, file-by-file ordering and commit plan, to be written in the phase's implementation plan
  (`02-the-piano-roll-plan.md`), then built task by task with the gates green.
