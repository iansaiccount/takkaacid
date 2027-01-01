# Song key and FORCE KEY — design

**Intent.** Give a song one global key (`OFF` or one of 24 Major/Minor keys) selected left of
the BPM. A per-device `KEY` toggle in the `RANDOM` box makes random generation and played notes
follow that song key; while it is on, the scale selector is replaced by a `FORCE NOW` key that
snaps the current pattern into the key. With the global key set, the piano roll highlights
in-key rows.

**Approaches considered.**

- **A — root plus any of the 16 existing scales (192 keys).** Most expressive, but a single
  picker would have 192 stops and two pickers would take roughly twice the top-band room.
  Rejected by the player.
- **B — 24 keys, Major/Minor (chosen).** `OFF` plus 12 roots × Major/Minor = 25 stops in one
  compact picker, matching a standard song-key control.
- **C — root only, mode from the per-device scale.** Conflicts with replacing/greying the scale
  control when key mode is active. Rejected.
- **Force-key control shape.** One `KEY` toggle at the bottom-left of the `RANDOM` box; when on,
  the scale picker cell becomes a `FORCE NOW` key. Rejected: separate pattern-box `FORCE` and
  `FORCE NOW` keys, and a separate `SCALE`/`KEY` switch. The chosen shape keeps every key action
  in the `RANDOM` box and works on every face with a scale.

## Goals

- Add a global song key catalogue: `OFF` plus 24 keys (C..B × Major/Minor), saved with the song
  and shared across the rack.
- Add the `KEY` picker in the top band to the left of the BPM stepper; the tape deck moves left
  to make room, and the band still fits at the smallest and largest windows.
- Add a per-device `KEY` toggle in `RANDOM` at the bottom-left, before `POLY`/`MONO` when that
  key exists. It is learnable as a device-scoped `RANDOM` toggle and saved with the device.
- When `KEY` is on and the song key is set: `NOW` and `REPEAT RANDOM` draw from the song key's
  scale and root; played notes (MIDI, computer keyboard, step/roll entry) snap to the nearest
  in-key note; the scale selector is replaced by a `FORCE NOW` key.
- `FORCE NOW` snaps every pitch in the current pattern to the nearest in-key note, preserving
  timing, lengths, accents, slides and velocities. It is learnable as a device-scoped `RANDOM`
  trigger.
- When the song key is set, the piano roll highlights in-key rows (labels/markers); CHOPPER
  slice rows are unaffected.
- With `KEY` off (or the song key `OFF`), all behaviour is exactly as before.
- Persist both settings with a `SAVE_VERSION` bump; update the guide and pictures with the
  change; all gates green.

## Non-goals / anti-goals

- No 192-key catalogue, no key root selector separate from the mode, no per-device root.
- No key picker MIDI learn (the player explicitly declined that). No shipped mapping-template
  edits for any new control.
- No pattern-box `FORCE`/`FORCE NOW` keys and no separate `SCALE`/`KEY` switch.
- No change to drums or CHOPPER behaviour (their hits/slices have no pitched key).
- No automatic snap of the existing pattern merely by toggling `KEY` on; `FORCE NOW` is the
  explicit action.
- No change to save-format fields other than the additive song-key and device force-key fields,
  and no change to pattern bytes or audio behaviour with the feature off.

## Constraints

- Repo conventions in `AGENTS.md`: one catalogue per kind of control; no `_` arm or `==` on a
  catalogue enum; all face text ASCII; no allocation or lock on the audio path; save format
  contract; guide and screenshots travel with code.
- `RandomBoxControl` order is the saved-target byte order: append `Key` and `ForceNow` after
  `SwapReset` so existing indices do not move.
- `SAVE_VERSION` moves 59 → 60; old documents default the new fields to `Off` and `false`.
- Gates after every code task: `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also
  runs `./docs/guide/check.sh`. Never leave `takka-acid` or `Xvfb` running.

## Design

### Key catalogue and pitch sets — `acid-app/src/song_key.rs`

- `KeyMode { Major, Minor }`: catalogue `ALL`, `index`/`from_index`, label `MAJ`/`MIN`, and
  `scale()` returning `Scale::Major` / `Scale::Minor`.
- `SongKey { root: Pitch, mode: KeyMode }` for the 12 natural pitch classes (C..B; no
  `CHigh`). `SongKey::ALL: [SongKey; 24]` in picker order (root chromatic, Major then Minor per
  root, or the exact order pinned by the save-index test). `index()` derives from `ALL`;
  `from_index` clamps; `root_name()`/`label()` produce ASCII names (`C`, `C#`, … plus `MAJ`/`MIN`).
- Picker value is `Option<SongKey>`: `OFF` is picker index `0`, keys are `1..=24`. Save byte
  `0` is `OFF`; bytes past 24 clamp to the last key in sanitize. Pin the byte numbers in tests so
  reordering `ALL` cannot silently re-meaning saved songs.
- `PitchSet { root: u8, scale: Scale }` is the one root-aware note source: `of_scale` roots at
  C (root 0), `of_key` uses the key's root semitone and `KeyMode::scale()`. It exposes member
  iteration/len, harmony members plus root, `contains_pitch_class`, and
  `snap_midi(midi: i32) -> i32` (nearest member pitch class; ties pick the lower note; already
  in-key notes are unchanged; no range clamping so out-of-range pattern notes round-trip).
- `snap_pattern(pattern: Pattern, key: SongKey) -> Pattern` snaps every step and every live note
  through `snap_midi`, preserving all non-pitch fields. `Pattern::mapped_pitches` in `acid-core`
  or a shared canonical-pair helper supplies the canonical `(Pitch, octave_offset)` spelling.

### Song-level key state

- `SongRuntime` gains `song_key: AtomicU8`, with `song_key() -> Option<SongKey>` and
  `set_song_key(Option<SongKey>)`. It is already the rack-wide `Arc` shared by every device's
  `SharedState` and by the MIDI thread, so no new constructor plumbing is needed.
- `Rack` exposes `song_key()/set_song_key()` delegating to the song runtime. `Rack::from_saved`
  and `replace_from_saved` load `SavedState::song_key`; `replace_devices_from` (rack recall)
  leaves the song key untouched like the tempo. `rack_to_saved` and `shared_to_saved` write it.
- `SharedState` exposes `song_key()`, `set_song_key()`, `force_key()`, `set_force_key()`, and
  `random_pitch_set()`: when `force_key` is on and a song key exists, `PitchSet::of_key(key)`;
  otherwise `PitchSet::of_scale(self.random_scale())`. A non-effective force (`key` off) never
  changes behaviour.

### RANDOM box

- `RandomBoxLayout` gains `key: Rect` (heading spare index 0) on every scale-bearing face
  (ACID, SAMPLER, POLYSAMPLER, FM, JUNIOR, TEXZY, CEAAZY, CORGY, RE-PLAYER; not DRUMS or
  CHOPPER). `mode` moves to heading spare index 1 when `random_chords()`; DRUMS keeps its
  `SWAP RESET` at index 0; CHOPPER has neither. `FORCE NOW` uses the `scale_picker` rect when
  active.
- `KEY` button:
  - label `KEY`; lit while `force_key` is active (toggled on and a song key exists).
  - disabled/greyed and face-inert while the song key is `OFF`; hover tip explains to pick a
    `KEY` first. If the key is turned off while stored on, behaviour returns to normal and the
    stored toggle resumes when a key is next set.
  - learnable as `RandomBoxControl::Key` (device-scoped toggle); click in LEARN picks it.
  - click toggles `SharedState::force_key` and marks the session dirty.
- When active, the scale picker is not drawn; `draw_force_now_key` draws a `FORCE NOW` key in
  the scale cell. It is learnable as `RandomBoxControl::ForceNow` (device-scoped trigger).
  `actions::force_now` snaps the current live pattern with the song key, publishes it, mirrors
  it to the panel, clears/ends stale roll/step state like `NOW`, and marks the session dirty.
- When inactive, the scale picker is drawn exactly as today (including its greyed/inert rule
  while `SWAP` is lit on drums, where `KEY` does not exist).
- Random generation: `actions::randomise_shared` and `repeat_random::regenerate` use
  `shared.random_pitch_set()`. `randomised`, `randomised_mono`, and `randomised_chords` take a
  `PitchSet` and apply its root to pitch classes and chord triads; chords stay diatonic to the
  key's Major/Minor scale. Drums/slices keep their current randomisers.

### Played-note automap

- `SharedState::snap_note(midi: u8) -> u8` returns `snap_midi` clamped to `0..=127` when
  `KEY` is active, else the input unchanged.
- Live notes: `Notes` gains an origin table. A press may carry `(origin, played)`; release and
  release-by-key look up the origin slot and clear the played note, so a changed key never
  strands a held note. `Notes::iter/last` expose the played note; velocity/accent stay paired.
- MIDI thread `midi::message::handle`: note-on maps the raw note through `snap_note` for
  `Notes` and record events; note-off releases by origin and records the played note. The
  waiting queue keeps the raw note so step/roll chord release sources still match.
- Panel drains of waiting notes and the computer keyboard map at the point they write a step, a
  roll note or a live note: mono step placement converts the snapped MIDI note to
  `(Pitch, octave)`, roll step entry uses the snapped MIDI as its pending note, chain auditions
  map per target device. `hold`/release records keep the raw origin for `Notes`.
- Preview auditions (`play_preview`, `play_preview_midi`) map through `snap_note` too.
- Drums (GM note mapping) and CHOPPER slices are not snapped. Computer keyboard edits and MIDI
  step mode follow the same snapped values as live playing.

### Top-band KEY picker

- `panel.rs` gains `KEY_STEPPER_CELLS = 3`, `KEY_WELL` (~0.10 of top width), `key_stepper_cells`
  and `key_display_rect`: stacked down/up arrows at the left of a value well, laid out right
  before the tempo stepper (its right edge is `tempo_stepper_cells(top)[0].left() - GAP`).
  `tape_cells` takes its right bound from the key stepper's left edge, moving the deck left.
- The well shows `OFF` (dim ink) or `ROOT MODE` (e.g. `C MAJ`, `A MIN`, accent ink) with caption
  `KEY`; arrows clamp at `OFF` and the highest key (no wrap). Pressing writes the song runtime
  key, marks the panel dirty. Not learnable; has a hover tip (`Control::SongKey`). Top-band
  layout tests assert deck → key → tempo → pattern order, no overlap, and containment at
  500×340, design, and 1600×1040. `notice_live` excludes the new picker from the session-name
  corridor.
- `tips::Control` gains entries for the song picker, the `KEY` toggle, and `FORCE NOW`; dynamic
  random tips mention the song key when active.

### Piano roll highlight

- In `roll::draw`, when a song key is set and the roll is the full keyboard (not CHOPPER slice
  rows), rows whose MIDI pitch class is in the key are marked: the gutter label uses
  `p.led_accent` and a small accent marker is painted at the gutter edge; the grid row keeps
  its black/white shading otherwise. Out-of-key rows and all rows with key `OFF` are unchanged.
  Drum/slice rolls are untouched.

### Persistence

- `SavedState` appends `song_key: u8` (`#[serde(default)]`, `0` = `OFF`, `1..=24` keys) and
  `SAVE_VERSION` becomes `60`. Sanitize clamps the byte to `0..=24`.
- `SavedRandom` appends `force_key: bool` (`#[serde(default)]`, default `false`), saved and
  applied with the rest of the RANDOM settings.
- Loading a song sets the song runtime key before/when applying the document; saving a rack or
  session writes the live key. A version-59 document loads with `OFF` and `force_key: false`.

### Guide and pictures

- Update `docs/guide/src/04-the-face.md` (top band KEY picker, RANDOM KEY/FORCE NOW, scale
  replacement), `10-performance-row.md` / `29-performance-templates.md` (new learnable targets
  and dynamic tips), sampler/roll pages that describe SCALE/RANDOM and roll highlighting as
  needed, `20-reference.md` where top-band/RANDOM controls are listed, and add pinned facts to
  `docs/guide/check.sh`. Retake or add pictures whose visible faces changed (top strip + RANDOM
  box; a key set with FORCE NOW visible; roll in-key highlight) and update
  `docs/guide/src/img/README.md` with the exact state/command rows.
- Document an easy non-musician harmonic workflow: a prominent "Harmonic tracks without music theory"
  section in `10-performance-row.md` (cross-linked from `04-the-face.md`) explaining KEY selection, KEY on,
  POLY NOW / REPEAT RANDOM, FORCE NOW, roll highlighting, and turning KEY off; drums/CHOPPER unaffected.

## Tests

- `song_key` unit tests: 24 keys, labels ASCII/distinct, picker/save index pinning, member and
  harmony root shift, snap nearest/tie/contains for C Major and A Minor, out-of-range round trip.
- State/rack/save tests: song key defaults `Off`, set/read across shared states, `force_key`
  per-device isolation, `random_pitch_set`, save round-trip, version-59 default load, version
  pin 60, clamp of bad bytes, rack/song load behavior.
- Randomisation tests: `NOW` and `REPEAT RANDOM` in Major/Minor keys use root+mode notes/chords;
  `KEY` off uses the device scale exactly as before; FORCE NOW snaps step and note patterns and
  preserves non-pitch fields; drums/slices unaffected.
- Live panel tests: KEY picker steps/clamps/writes/dirty + layout order at three sizes; RANDOM
  `KEY` button position before mode, disabled when OFF, lit when active, scale replaced by
  FORCE NOW, click writes/dirty, FORCE NOW snaps current pattern, learnable targets resolve and
  MIDI triggers work; notes from MIDI/keyboard/step/roll snap when KEY is on and release
  correctly; roll gutter highlight changes with the song key; with KEY off or key OFF nothing
  changes.
- Guide check and full gates after every code task.
