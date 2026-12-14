# The trim — a zone's region, a seam that moves to playback, and a card that draws the wave

A zone is a whole file today, and a loop is a `bool` that wraps all of it, so phase 16's import had to make the three
decisions a sampler's owner makes — where the sound starts, how much of it to keep, and where it loops — **before** writing the
file. This phase moves those three decisions into the patch's document, where the player can move them, and adds the card that
moves them.

## The player's call

Settled in the conversation that produced this (2026-12-13):

- **All three sections, on a card with a drawn waveform and drag handles.** Chosen over the same card with four stepped
  numbers ("you are nudging numbers at a picture instead of dragging on it") and over the wishlist's cheap first slice, loop
  points only. The card is the expensive half of the round and it is the half the request was about.
- **Your own patches only.** A factory zone is code: `PatchSpec`/`ZoneSpec` in `sampler_patches.rs` has no document to write
  to, so trimming one would need a `SAVE AS MY PATCH` — a later round. The `TRIM` row appears only while a patch of yours is
  playing, exactly as `ADD A ZONE` does.

## What is here today, and why it cannot move a loop point

| Piece | Today | The shape it has to become |
|---|---|---|
| A zone | `Zone { sample: Arc<[f32]>, root_hz, key_low, key_high, level, looped: bool }` (`sampler.rs:29`) | `+ region: Region { start, end, loop: Option<Loop { start, end }> }`, in samples at the engine's rate, resolved at compile; `looped` becomes `region.loop.is_some()` and the compiler names the sites |
| A voice's source | `Source::Sample { sample, position, ratio, root_hz, looped }` (`voice.rs:70`) reads the whole file and wraps at `sample.len()` | reads only `start..end`, wraps within `loop.start..loop.end`, blends a 10 ms crossfade at the wrap and fades 10 ms at a non-looping end — no allocation, one branch |
| What an import keeps | `shape` (`patch_library.rs:446`) trims the attack, blends the seam, fades the tail, peak-normalises, and the **shaped remains are the file** | the file is the whole recording, peak-normalised; the trim, the blend and the tail fade become the region's numbers and the voice's behaviour. `shape` shrinks to `normalise` |
| A document | `SavedPatchZone { source, root_hz, level, looped }` (`:56`), `looped` with `#[serde(default)]` | `+ region: Option<SavedRegion>` — absent means "the whole file", which is what a v16 folder is |
| The face | the patch card lists patches; `ZONE` selects the zone a key outside the map falls back to (`ui/sampler_panel.rs:272`) | a `TRIM` row on the patch card, and a trim card: the waveform, four handles, `-`/`+` a period, `SNAP`, `LOOP`, `RESET`, `CLOSE` |
| The seam | 10 ms of the last samples blended with the material *before* the cut, at import, into the bytes | 10 ms of crossfade at the wrap, at playback, reading the span behind the loop start — so a loop point the player moved is still a wave |

**Why the seam has to move, said plainly.** Today `shape` writes `region[i] = region[i] * (1-w) + samples[start-fade+i] * w`
over the last 10 ms — the fade is *in the file*, so it is welded to the loop point that the import chose. Change the loop
point to another zero crossing and the weld is next to it, not on it: the wrap steps, and the step is the click the blend
existed to remove. A seam a player can move therefore has to be applied where the wrap happens, which is `Source::next`.

**What the file becomes, and why it is the right change.** The import writes the recording whole (mono, at the engine's rate,
peak-normalised, still cut at the ten-second default) and records the region `shape` used to bake. Two properties follow:
a re-imported file can be trimmed *backwards*, because the room tone and the attack are still there (phase 16's own
`sound_start` fix found 1.55 s of it in the player's recording); and a document written by this build still opens in a build
that has never heard of a region, because the file it names is still a playlist of the same sound from its first sample —
only the trim, which the old build does not implement, is absent.

## Goals

- **A zone's region is a number in a document**, not a consequence of a file: `start`, `end`, and a `loop` pair, moveable,
  saved, and honoured by every voice.
- **A loop point the player moves is still a wave.** The 10 ms blend is at the wrap, so it is where the loop is, whatever the
  loop is; the suite's existing seam measurement is the test.
- **A shortened end is not a click.** A non-looping region fades over its last 10 ms at playback, for the reason `shape`
  fades a one-shot's tail today.
- **The import keeps the whole recording** and records the region it used to bake, so a fresh import sounds like a phase-16
  import while its numbers are now editable.
- **Nothing that already ships moves.** A v16 patch document — no `region` — plays exactly as it does today, and
  `the_console_still_writes_these_bytes` and the session pins are untouched (`SAVE_VERSION` does not move).
- **A trim card, drawn in egui shapes**, no font glyph but the ellipsis rule, no image file, tested through `draw_panel` at
  0.65× like every other card.
- **The book has a page for it**: what a region is, the four handles, `SNAP` and `-`/`+`, and the one thing that will surprise
  a player — a trim is a change to the patch, so the next `NEW PATCH FROM A WAV` of the same file does not inherit it.

## Non-goals

- **No slicing, no velocity layers, no per-zone send, no key-range editing.** Phase 16's map is derived from roots and stays
  derived; this round edits a *time* region, not a *key* region.
- **No sample processing.** No normalise knob, no reverse, no gain, no time-stretch, no fade control, no destructive write of
  the file. Peak normalisation stays at import, because it is the one number that cannot be a region.
- **No factory-patch editing.** `TRIM` is absent for a factory patch, as `ADD A ZONE` is.
- **No zoom lane, no scroll, no waveform file.** The card is one overview of the whole region (see `## The face`), and a
  longer file's detail is reached with `-`/`+`, which move by a period — two facts the machine already measured.
- **No auto-slice, no transient detection, no "find the loop for me".** `SNAP` finds the nearest rising crossing; nothing
  guesses a musical loop.
- **No second format of region.** One `Region`, in samples at playback and in seconds in the document — see `## Approaches`.
- **No picture in the book of the card's waveform** — a screenshot is still a screenshot, but the card is a face and its
  picture goes through `img/README.md` like every other.

## Anti-goals

- **A region that is a `bool` plus a saved pair.** `looped` and `loop: Option<Loop>` would be two facts that can disagree
  (a `true` with no points, a pair that never plays); `Zone` carries the region and `looped` is derived, once.
- **A click the suite cannot see.** Every rule here — the seam, the end fade, the clamp — gets a measurement, and the seam
  measurement is the one phase 16 already has, pointed at a *moved* loop.
- **A second place that decides the file's shape.** `shape` after this round normalises and nothing else, so "what the file
  is" and "what the region is" cannot both be answers to where a sound starts.
- **A drag that writes a file per frame.** A commit is a drag release or a key press, and it is one `Request`.
- **An allocation on the audio path.** The crossfade reads the same `Arc` the voice already holds; `tests/no_alloc.rs` gains
  a window over a **looped, crossfaded** voice, which is the genuinely new state.
- **A card whose `egui::Id` is a literal.** A drag is routed by id (`AGENTS.md`): every id comes from a catalogue index.
- **A test that pins a position.** `Control::ALL[15]`-style assertions are what `AGENTS.md` rule 5 forbids; the trim card's
  tests assert relations and drawn text.

## Constraints

- **`SAVE_VERSION` stays 22.** The session file carries a patch *name* (phase 16's ruling) and knows nothing of zones. The
  field this round adds is in `patch.json`, which has no version number — it gains an **optional** field instead, and
  `a_v16_patch_document_opens_as_the_whole_file` pins that a folder written by phase 16 plays as it did.
- **The region is stored in seconds and played in samples.** The document holds `f32` seconds because a file's duration does
  not change when the engine's rate does: the file is written at the import's rate and re-decoded (resampled) at a new one,
  so seconds convert to samples with the *current* rate on every load. A region stored in samples of the file would need the
  file's own rate, which no field records; a region stored in samples of the *engine* would move on a device change. The
  error a rate change introduces is under one sample, which the crossfade absorbs — and there is a test for the pitch and one
  for the seam across a rate change.
- **The loop is spelled `sustain` in the code.** A sampler calls the loop a held note sustains into its *sustain loop*, and
  `loop` is a Rust keyword: `Region.sustain: Option<Loop>`, and the document's field is `"sustain"` for the same reason. The
  sketches above write `loop:`; the code says `sustain`, and this line is the decision.
- **Invariants live in one function.** `Region::clamped(len)` is the only place that decides `0 <= start < end <= len` and
  `start <= loop.start < loop.end <= end`; load, import and the card all go through it, so a hand-edited `patch.json` cannot
  produce a region the voice would read backwards.
- **`Zone` is built at compile time, never on the audio path.** `sampler_patches::compile`, `patch_library::build_zones` and
  the card's republish are the only constructors; the audio thread receives finished `Arc<Patch>`es.
- **The voice's read stays branch-and-multiply.** No `Vec`, no iterator over a region, no float division per sample beyond
  the one `ratio` already computed; the crossfade's weights are computed from `position` arithmetically.
- **No `_` arm, no `==` on a catalogue.** A `Region` is a struct, but a handle kind (`Start`, `End`, `LoopStart`,
  `LoopEnd`) is a catalogue: `ALL`, a derived `index()`, matched in full.
- **The card's geometry follows the patch card's.** `card_rect`, `card_rows`, `WIDTH`/`MAX_HEIGHT`/`MIN_WIDTH` in
  `ui/sampler_panel.rs`; the trim card is a sibling there, and it fits at 0.65×, which is a test.
- **Panel behaviour is tested through `draw_panel`** in `tests/sampler_live.rs` with `tests/common/mod.rs`'s harness — the
  drag is a `RawInput` pointer move and a button hold, not a call to a private helper.
- **Dialogs in `main`, paths in `patch_library`.** The card edits a region; the write is `patch_library::set_region`, a plain
  path function.

## Approaches

### A. What a zone carries

| | How | What it trades |
|---|---|---|
| **A1** | **`Zone.region: Region`, `Region { start, end, loop: Option<Loop> }`**, resolved at compile; `looped` derived and deleted | One fact in one place; the compiler walks every `looped` reader, which is 5 production sites and 4 tests |
| **A2** | Keep `Zone.looped: bool` and add four `f32` fields beside it | Nothing to refactor, and two facts that can disagree: `looped == true` with `loop_start == loop_end`, or a loop pair on a zone that never loops |
| **A3** | `Zone.loop: Option<(f32, f32)>` only — loop points, the start and the length still baked | The wishlist's cheap slice, and the player gets two thirds of what they asked for |

**A1.** A2 is the bug the repo's rules are written about. A3 does not answer the request.

### B. Where the file's shaping happens

| | How | What it trades |
|---|---|---|
| **B1** | **The import writes the whole recording, peak-normalised, and stores the region `shape` used to bake** | The player can trim backwards; a v16 folder keeps its sound with no migration; `shape` shrinks to `normalise`; three phase-16 tests move from the bytes to the region |
| **B2** | Keep baking the file, record a region *inside the baked file* | A re-import is bit-identical, and the attack and the room tone the trim threw away are gone for good — "pick the start" means picking inside what the import already decided, which is the request answered halfway |
| **B3** | Write a new shaped file on every edit | Nothing new in the voice; every drag is a save-shaped operation behind a knob, and the loop blend would still be welded to the old point |

**B1.** B2's bit-identity buys nothing a seam test cannot, and costs the one thing the player asked for.

### C. The seam

| | How | What it trades |
|---|---|---|
| **C1** | **A 10 ms crossfade at the wrap, in `Source::next`**, reading the span behind `loop.start` | Correct wherever the loop is, rate-independent, no allocation; it is the only genuinely new audio-path state, and it costs a multiply-add while the voice is inside the fade |
| **C2** | Keep the baked blend and refuse a loop point that is not a "good" crossing | No new audio-path code; a loop point that still clicks, or a control that refuses the player's choice and has to explain itself |
| **C3** | Crossfade at load time into a new `Arc` | Bit-exact and inaudible, and every region edit re-allocates the whole patch on the UI thread, which is the same cost as B3 with none of the escape hatch |

**C1**, and the same 10 ms is the end fade: one `fade` concept, two places it applies, which is the one thing `shape` already
knew.

### D. What the card lets the player hold

| | How | What it trades |
|---|---|---|
| **D1** | **Four handles on one overview**: `start`, `end`, `loop start`, `loop end`, with `-`/`+` nudging the selected one by a **period derived from `root_hz`** and `SNAP` to the nearest rising crossing | A whole 10 s file on ~400 px is 25 ms a pixel — a drag cannot land a sample-exact loop, and `-`/`+` by a period is exactly the step a loop wants. Two facts the machine already measured do the precise work |
| **D2** | One overview **and** a zoomed loop lane (the 200 ms around the loop start) | Sample-level placement by eye, at the cost of a second geometry, a second hit-test, and a lane that has to scroll when the loop moves |
| **D3** | Four numbers, stepped | Cheapest, and the player is not looking at the wave they are trimming |

**D1.** D2 is the better editor and the worse round; if the player wants it later it is a lane added to a card that exists.

### E. How a change reaches the sound

| | How | What it trades |
|---|---|---|
| **E1** | **One `device::Request::TrimZone { zone, region }` per commit** (a drag release or a key press); `main` republishes from the published patch by swapping one zone's region (no disk read, no decode) and writes the document | The change is heard on release; one write and one `Arc` swap per gesture, never per frame |
| **E2** | Publish on every frame of the drag | The sound follows the handle exactly, at 60 `Arc` swaps and 60 seam re-latches a second |
| **E3** | Write the document only when the card closes | Fewer writes, and a trim you forgot to close is a trim you lost |

**E1**, and `E3`'s loss is why the write is on the gesture rather than on the close.

## The face

The card is a sibling of the patch card in `ui/sampler_panel.rs`, so it inherits `card_rect`, the scroll window if it needs
one, and the 0.65× fit test. Its rows, top to bottom:

```
TRIM  MY PIANO  ZONE 1/3      <- the title: the patch, and which zone
[ the wave, drawn as one filled polyline per pixel column, with four vertical handles ]
start 0.000 s   end 2.140 s   loop 0.120 s - 2.140 s     <- the readout of the selected handle, in bold
-  +  SNAP  LOOP  RESET  CLOSE                              <- keys, all ASCII, each with a tip
```

- **The `TRIM` row on the patch card** appears only when the playing patch is the player's, beside `ADD A ZONE` and
  `DELETE`. It opens the card on the zone the `ZONE` knob points at.
- **Which zone.** The `ZONE` knob already names one zone (`SharedState::zone`), and the card's own `PREV`/`NEXT` step keys
  write **that same atomic** rather than a second selector, so the face and the card cannot disagree about which zone is
  being edited.
- **The wave** is `Painter::add(Shape::line(...))` over the published `Arc<[f32]>`: one min/max column per design pixel,
  computed on the UI thread from the samples already in memory. No image, no glyph.
- **The handles** are four `Shape::line_segment`s with 8 px grab zones, and one selected at a time; a pointer press inside a
  grab zone selects and starts a drag, and the drag's `drag_stopped()` is the commit (`E1`).
- **`-`/`+`** move the selected handle by one period of `root_hz` (so a 220 Hz tone's loop steps 4.5 ms at a time), clamped
  by `Region::clamped`. **`SNAP`** moves the selected loop handle to the nearest rising crossing within a period — the same
  rule the pool's own loops were cut with, so the answer the player gets by hand is the one the import would have chosen.
- **`LOOP`** toggles `region.loop` (from `Some` to `None` restores the whole region as the loop, so the pair is never lost),
  **`RESET`** restores the region the import recorded, and **`CLOSE`** dismisses the card.
- **You hear it by playing it**: the keys still reach the machine while the card is open, so a held note is the audition and
  there is no `PREVIEW` row.

## The document

```json
"region": { "start": 0.0, "end": 2.14, "loop": { "start": 0.12, "end": 2.14 } }
```

`Option<SavedRegion>` with `#[serde(default)]` on the zone. **Absent means the whole file**, looped or not according to the
`looped` field that is still written — which is what makes a phase-16 folder play unchanged. `looped: false` with no region
is a one-shot of the whole file, which is what a phase-16 one-shot already is on disk.

## The tests that make it safe

The seven phase-16 tests that have to move, named so nobody discovers them one at a time:

| Test | Today | After |
|---|---|---|
| `a_loop_is_cut_from_the_sound_and_not_from_the_room_before_it` (`tests/patch_library.rs:348`) | measures the **written file** | measures the **region's loop start** against the same room-tone fixture: the fact moved, the rule did not |
| `a_looped_import_is_a_wave_at_its_seam` (`:482`) | measures the written file's seam | measures the **voice's** output across the wrap, which is where the seam lives now |
| `a_file_too_short_to_hold_a_loop_plays_out` (`:457`) | no loop in the file | no `loop` in the region |
| `an_import_writes_a_document_and_its_wav` (`:31`) | one file, `looped` | one file, a region |
| `tests/sampler_patches.rs:248` (`if !zone.looped`) | reads the bool | reads `zone.region.loop` |
| `tests/sampler.rs`'s five `Zone` literals | `looped:` | `region:` |
| `main.rs:721`'s notice | `LOOPED` / `ONE SHOT` | unchanged words, read from the region |

New, and each one owns a failure the design implies:

- `a_region_that_is_clamped_cannot_read_backwards` — `Region::clamped` on every boundary and crossed pair.
- `a_loop_point_the_player_moved_is_still_a_wave` — the seam, at a loop the import did not choose. **The round's headline.**
- `a_shortened_end_fades_instead_of_stepping` — a region cut mid-wave decays over 10 ms, measured against the file's own
  step, as the seam is.
- `a_looped_region_allocates_nothing` — `tests/no_alloc.rs`, 1,000 blocks inside the fade.
- `a_v16_patch_document_opens_as_the_whole_file` — the phase-16 document, its bytes pinned, plays the whole file.
- `a_rate_change_keeps_the_region_and_the_pitch` — the same trim at twice the rate: same seconds, same root, seam still a wave.
- `the_trim_card_fits_the_smallest_window` — 0.65×, a long patch name, all rows and keys inside the panel.
- `dragging_the_start_handle_moves_the_start` — a real pointer press/move/release through `draw_panel`, asserting the request.
- `a_factory_patch_has_no_trim_row` — the door is absent, not greyed.

## What is left to the builder

- The waveform's column count and the handle hit-test width at 0.65× — a number to measure at the smallest window rather than
  to guess.
- Whether the card needs the scroll window the patch card has: a trim card is a fixed number of rows, so probably not, and
  the fit test is what decides.
- The end fade's length: 10 ms is `shape`'s number for the seam; if a one-shot's end wants something shorter, the constant
  says so in one place.
- Whether `RESET` should also be reachable after a `CLOSE` (an accidental trim is the one thing a player will ask to undo;
  the cheapest answer may be a `RESET` that survives the card in `PanelState`).
