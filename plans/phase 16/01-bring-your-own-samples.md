# Bring your own samples — a patch library, a measured root, and a map that lays itself out

Phase 15's sampler plays sixteen patches that ship with the binary. This phase lets the player bring a WAV: it is copied
into a patch of their own, rooted at the note it is actually sounding, and mapped across the keyboard beside the other
files in that patch — with the key ranges derived from the roots rather than set by a control nobody has room for.

This is the phase phase 15 designed for. Its `## The seam phase two uses` named four decisions — a sample is a
`SampleSource` and not a name, `SavedSampler.zones` exists now and is written empty, a missing sample plays silent and
says so, resolution is already off the audio path — and all four hold here. What the seam did *not* decide is where a
patch lives, and that is what this document spends most of its words on, because it is the one answer that cannot be
changed later without a migration.

## The player's calls

Settled in the conversation that produced this (2026-12-13), in the order they were asked, each with the alternative it
beat and why.

- **A saved song carries a patch *name*, not audio.** A user patch is a **library entry** — `<data>/patches/<NAME>/`, a
  document and its WAVs beside it — and a session stores the name only. The decisive argument is that the file must have
  one meaning for "a saved sound": a drum device's kit is a name into `<data>/kits`, and a patch must be the same shape
  or two fields in one file mean different things by "and if it is gone".
- **The player builds a real multisample, with no editor.** Each import appends a zone; the ranges are arithmetic over
  the roots. "Keyboard mapping of multiple samples", which phase 15 named as the request, without a low/high/level
  control per zone.
- **The root is measured, not declared.** The importer finds the file's fundamental. Chosen over "hold the key you want"
  (no new surface, but no way to confirm the note before the fact) and over a note control on the face.
- **The loop is decided from the file.** A file still sounding at its end is cut and blended into a loop; one that has
  decayed to silence plays out. Chosen over "imported files never loop" — which would leave a pad dying at the end of its
  recording, so that only the factory sixteen could sustain — and over a loop key on the face.
- **The card gains import and delete.** Not rename. A library you can only add to leaves nineteen auditions you cannot
  remove from the app, and "delete the folder by hand" is not a face.
- **Two rows, two jobs.** `NEW PATCH FROM A WAV` always starts a patch named from the file; `ADD A ZONE` appears when one
  of yours is playing and appends to it. Chosen over one contextual `IMPORT A WAV` that appends or starts depending on
  what is playing — which is obvious to whoever wrote it and never to whoever uses it, and which also leaves no way to
  begin a second patch without first selecting a factory one.

## What is already here, and what is not

| Piece | Today | For the player's own samples |
|---|---|---|
| The sample-identity seam | `SampleSource::Bundled(&'static str)`, matched exhaustively in `compile` (`sampler_patches.rs`) | a second variant, `File(String)` — a file name inside the patch's own folder, as `kit.json`'s `file` field already is |
| A patch | `Patch { name: &'static str, zones: Vec<Zone>, launch: Tone }` (`acid-core/src/sampler.rs`) | `name` becomes owned: a user patch's name exists only at runtime |
| The patch table | `PATCHES: [PatchSpec; 16]`, `&'static [ZoneSpec]`, `&'static str` names, with `named`/`launch`/`ships`/`zone_count` reading it | one table becomes two sources behind **one** lookup — code and disk. Unlike `SampleSource`, **the compiler will not name these sites** |
| A sound the player chose | kits only: `<data>/kits/<NAME>/`, `persist::{import_kit, load_kit, save_kit}`, `KitError` | the same shape once more, for patches, reusing the vocabulary |
| A folder that has gone | the book's rule (`18-a-rack-of-devices.md`): "said on the status line when the machine tries to load it, and the machine keeps the silence rather than a substitute" | the same rule for a patch, and it is what the seam's "silent and says so" already meant |
| Importing | `rfd::FileDialog` in `main`, the work in a plain path function | unchanged; `import_sample` is the plain function |
| Decoding | `wav::decode(bytes, rate)` and `wav::encode(samples, rate)` | reuse both: an import writes the *shaped* file, as `import_kit` re-writes rather than copies |
| The zone's map | `Zone { key_low, key_high }`, set by hand in the factory table; `Patch::zone_for`, and the `ZONE` knob answering a gap | ranges derived from roots, so the no-gap rule holds by construction |
| `SavedSampler.zones` | `Vec<SavedZone>`, written empty and skipped | moves off the device and into the patch's own document |

What does not exist: any pitch measurement in Rust. The pool's 29 roots are measured values pinned as literals in
`refresh.py`'s table — they sit cents off equal temperament, which a name could not produce — but the script only
**checks** each one, with a single-lag normalised autocorrelation that a fifth fails and an octave passes
(`periodicity`, `refresh.py:316`). There is no loop cut in Rust either (same script, same place), no library of user
patches, and no second source for a patch name.

## Goals

- **Import a WAV** into a patch of the player's own, rooted at its measured pitch, with a notice naming what landed.
- **A multisample map that lays itself out**: zones ordered by root, boundaries at the midpoint **in pitch**, key 0 to key
  127 with no gaps.
- **A loop that is right for the file**: a tail still sounding is cut at a zero crossing and blended 10 ms into a seam;
  a tail at silence plays out.
- **A patch library on disk** at `<data>/patches/<NAME>/`, with `import`, `load`, `save`, `list`, `delete`, a reserved
  name rule, a free name on collision, and never an overwrite.
- **A saved song that names its patch**, and a name whose folder has gone **keeps the name, plays silence and says so** —
  the book's rule for a kit, and the seam's third decision made visible.
- **`SAVE_VERSION` 22**, `tests/persist.rs` pinning the bytes and the migration.
- Nothing allocated or locked on the audio path; `tests/no_alloc.rs` gains a window over a **silent zone**.

## Non-goals

- **A zone editor.** No control sets a low key, a high key, a root, or a level. The roots are the map.
- **Editing the sample.** No trim, normalise, reverse, or loop points you can move. The import does its surgery once.
- **Velocity layers, slicing, time-stretch, or a per-zone send.**
- **A shared sample folder.** A file belongs to the patch whose folder it sits in; two patches wanting the same piano
  hold two copies, and moving one does not affect the other.
- **Rename.** A patch is named by the file it came from.
- **Measuring a chord or a drum.** A file without a single fundamental lands at C3 and says so.
- **The format's second half**: no compressed formats, no multi-channel beyond `wav::decode`'s existing fold, no
  resampling beyond the one `decode` already does.

## Anti-goals

- **A second answer to "where is the map".** The document holds it; the session holds a name. If the save file also
  carried zones, one of the two would drift, and the file a player edits by hand would stop meaning anything.
- **A second answer to "which patch is this name".** One function resolves factory and disk together, or a card row and
  a session's word can mean two patches.
- **A hand-kept range table.** If a root and a range can disagree, they will, in somebody's hand-edited `patch.json`.
- **A save that depends on a file and does not say so.**
- **A detector the suite pretends to check.** The corpus can settle a fifth and not an octave; a test that claims
  otherwise is worse than one that says what it holds.
- **A silence that costs an allocation a frame.** A missing patch is a state, not a retry.

## Constraints

- **`SAVE_VERSION` 22.** `SavedSampler.zones` and `SavedZone` leave (they shipped empty and skipped, so nothing is lost);
  everything else at 21 stays. The pin is renamed to `the_save_version_is_pinned_at_twenty_two`, and
  `a_v21_document_opens_as_it_was` is a test **this round writes** — there is no such test today.
- **`sanitize` does not touch the disk.** It runs on every save through `rack_to_saved` and takes no directory; a
  filesystem check there would make the suite read the developer's own `~/.local/share`, and would drop a name while a
  disk was unmounted. `sanitize` keeps repairing *factory* names only; a user name resolves on the load path in `main`,
  which owns the directory.
- **The one lookup.** `sampler_patches::named` answers for a factory name and a library name alike; a pick, a document
  and the card all go through it. `ships()` keeps meaning *compiled in*.
- **`SampleSource` gains a variant, and stops being `Copy`.** `File(String)` makes `ZoneSpec` `Clone` rather than `Copy`;
  the compiler names every site, which is the seam doing the job it was written for.
- **`Patch.name` is owned.** One `String` per compile, on the UI thread, never on the audio path.
- **No allocation, no lock on the audio path.** A file-backed patch resolves where it is published (`compile`), exactly
  as a bundled one does.
- **A silent patch carries the name it stands for**, so the once-a-frame compare in `fill_if_silent` settles instead of
  republishing an allocation every frame.
- **Names are upper-case ASCII.** They sit beside the factory sixteen in the bundled font, and `AGENTS.md` allows no font
  glyphs; a stem with anything else is folded, and the folder takes the same name so display and disk cannot disagree.
- **No `_` arm, no `==` on a catalogue.** `SampleSource` is matched in full wherever it is matched.
- **A zone's root is a frequency.** `root: u8` would throw the measurement away — the pool's own roots are cents off
  equal temperament, and `Zone.root_hz` is already an `f32`.
- **Panel behaviour is tested through `draw_panel`** in `tests/*_live.rs`, with `tests/common/mod.rs`'s harness.
- **Dialogs in `main`, paths in `persist`/`patch_library`.** The import's work is a plain function so it is testable
  without a display.

## Approaches

### A. What a saved song carries

| | How | What it trades |
|---|---|---|
| **A1** | **A patch library by name** — `<data>/patches/<NAME>/`, the song stores the name | A song's sound depends on a folder surviving; two devices can share a patch; a kit already works this way |
| **A2** | The device carries its zones; samples in a shared `<data>/samples/` | A song is self-describing and a sample is stored once — but "the patch box" stops being a box, and reusing a piano on a second sampler means rebuilding the map |
| **A3** | The audio in the song | Portable and self-contained, at ~576 KB per 3 s mono zone — eight zones is the whole factory pool's budget — and the save stops being a document that can be read, diffed or hand-repaired |

**A1.** The file already has one shape for "a saved sound that is not compiled in", and it is a name into a library
whose absence is *said* rather than substituted.

### B. How much map the player builds

| | How | What it trades |
|---|---|---|
| **B1** | One WAV, one zone, whole keyboard | Cheapest; "multiple samples" becomes "one sample" |
| **B2** | **Several zones, laid out from their roots** | A real multisample with no editor: the ranges are arithmetic. A wrong root moves a boundary. |
| **B3** | A zone editor — low, high, root, level per zone | The most control, and a new card with four controls per zone on a face whose top row is already the nine-cell LFO row |

**B2**, with the layout defined rather than left to taste: sort by root; the boundary between two neighbours is the
midpoint **in pitch** — the geometric mean of the two frequencies, which between 32 Hz and 261 Hz is 92 Hz and not the
146 Hz an arithmetic midpoint would give; the first zone starts at key 0 and the last ends at 127. Phase 15's no-gap
rule then holds by construction, and `every_patch_covers_the_keyboard_without_a_gap` covers a user patch the same way it
covers a factory one, including its "the root falls inside its own range" clause.

### C. Where a zone's root comes from

| | How | What it trades |
|---|---|---|
| **C1** | The key you are holding (or the last you played, or C3) | No new surface at all; and no confirmation before the fact, because nothing on the face prints the keyboard's note |
| **C2** | **Measured: the importer finds the file's fundamental** | Magic when it lands; needs a detector in Rust, and an octave error is the classic failure of one |
| **C3** | A note control you step through | Real geometry, and slow for a decision that is usually one note |

**C2**, and the detector is tested in two halves because the corpus settles only one of them. Synthetic sines at known
frequencies settle the octave, where the answer is unambiguous. The pool's 29 measured roots settle **pitch class** —
they are real recordings, several with weak or missing fundamentals, and the single-lag check they were built with
passes an octave out just as well as it passes the right one. A test that ran the detector over them and demanded exact
notes would be asserting something the corpus cannot know.

**A file whose pitch cannot be heard lands at C3 and the notice says so.** A kick drum, a chord, a noise sweep: the
import succeeds and the player can move it by re-importing, rather than being refused.

### D. What the importer does to the end of the file

| | How | What it trades |
|---|---|---|
| **D1** | Never loop an imported file | No new code and no click — and a pad you recorded dies at the end of its file, so only the factory sixteen sustain |
| **D2** | **Loop if the file is still sounding at its end** | One derived rule, no control; costs 10 ms of audible surgery on the file, and is wrong for a quiet tail the player wanted looped — which plays out instead of clicking |
| **D3** | A loop key at import | A control per file, on a card that has none to spare |

**D2.** `Zone.looped` is a `bool` that wraps the whole file (phase 15's ruling, because a `bool` carries no region), so a
loop is only honest if the seam is a wave. The importer cuts at a zero crossing and blends the last 10 ms with the
material that precedes the cut — the same surgery `refresh.py` performs (`LOOP_FADE`), and the property the pool's
`a looped file's seam is a wave and not a step` already measures.

### E. What the face gains

| | How | What it trades |
|---|---|---|
| **E1** | Import only | The smallest card; a library that only grows |
| **E2** | **Import and delete** | A `YOURS` group above the factory sixteen, and a delete key per user row with `CLEAR`'s two-click rule |
| **E3** | Import, delete, rename | Full management, and typed text on a card that has never held a dialog |

**E2.** Delete is what keeps a library; rename is the one worth least, because the stem is usually the name you wanted and
re-importing is the correction.

### F. Which patch an import lands in

| | How | What it trades |
|---|---|---|
| **F1** | **Two rows, two jobs** — `NEW PATCH FROM A WAV`, and `ADD A ZONE` when one of yours is playing | One label, one meaning; the destination is the row that was clicked. Two rows, one of them conditional. |
| **F2** | One contextual `IMPORT A WAV` that appends to a user patch and starts a new one from a factory patch | One row — and no way to begin a second patch without first selecting a factory one |

**F1.** A factory patch is code, so an import can never write into one; the row that says "new patch" is also the row
that makes the fork unnecessary.

## The how

**The player's words.** `IMPORTED PIANO C3 - 3 ZONES, ROOTED C3, LOOPED` after a new patch; `ADDED PIANO C4 - 3 ZONES,
ROOTED C4, LOOPED` after an append; `PIANO C3: THAT IS NOT A WAV FILE` when it goes wrong, in the kit browser's voice.
A patch whose folder has gone says so on the status line when its machine tries to load it, keeps the silence, and keeps
its name — and the card's heading carries the count afterwards (`PIANO C3 (1 MISSING)`), because a three-second notice
is a thing a player can be looking away from.

**`acid-core/src/sampler.rs`.** `Patch.name` becomes `String`. `Zone` is unchanged. The map's arithmetic joins it as a
free function over roots — `lay_out(&[f32]) -> Vec<(u8, u8)>` — because a map is a `Zone` fact and because it is the
piece with an invariant worth testing in the crate that has no UI. `Tone` gains the serde derives it needs to be a
document field (`acid-core`'s `serde` is already a default feature), or the document carries six floats; that is the
builder's pick and this document does not care which.

**`acid-app/src/sampler_patches.rs`** stays the factory table: the pool, the sixteen specs, `compile`, and the name
lookup. `named(name, rate, dir)` consults the code table first, then the library, so a factory name can never be
shadowed; import refuses a name a factory patch already has. `compile` grows a `problems: Vec<ImportError>` alongside
the patch — the shape `LoadedKit` already has — so a load can say which zone played nothing without `Zone` growing a
name it does not need at block rate.

**`acid-app/src/patch_library.rs`** (new) is the disk half, and reads like `kits`' playbook:

```rust
pub struct SavedPatch { name: String, zones: Vec<SavedPatchZone>, launch: Tone }
pub struct SavedPatchZone { source: String, root_hz: f32, level: f32, looped: bool }
```

- **A zone stores its root and not its range.** Ranges are derived on load, which is the only way "no gap" cannot be
  broken by a hand editor, and the reason `SavedZone`'s `low`/`high` do not travel into this document.
- `import_sample(from, patch_dir, rate, launch) -> Result<ImportedPatch, ImportError>` — measure the root, decide the
  loop, shape and write the WAV with `wav::encode`, append the zone, re-lay the map, write the document. Lands anyway
  with a zone that did not decode, named, as `import_kit` does.
- `load_patch`, `save_patch`, `list_patches`, `delete_patch`, `free_patch_name`, and `ImportError` on `KitError`'s
  eight-variant pattern (`Missing`, `Unreadable`, `Undecodable`, `NotAName`, `NoDocument`, `UnreadableDocument`,
  `BadName`, `Write`).
- A patch's `launch` is **the six knob positions at the moment it was made** — what makes a user patch a sound rather
  than a sample set, and what a pick hands back, exactly as a factory patch's launch does.

**`acid-app/src/pitch.rs`** (new) is the two measurements, both over a decoded `Arc<[f32]>` at the engine's rate:
`note(samples, rate) -> Option<f32>` (the fundamental in hertz, or `None` when there is no honest one — the *frequency*,
so the measurement survives), `tail_is_sounding(samples, rate) -> bool`, and the loop cut that uses both.

**`acid-app/src/persist.rs`.** `SAVE_VERSION = 22`; `SavedSampler.zones` and `SavedZone` leave. `SavedSampler.patch`
already carries the name. `fill_if_silent` gains the rule the book already states: a wanted name that is a factory name
resolves as it does today; a wanted name that is a user patch whose folder has gone publishes a **silent patch carrying
that name** — not a substitute, and not a name that changes — and reports the problem once through the same channel a
missing kit uses. Deleting a patch clears `want_patch` on every device that named it, and each lands on the first patch
with a notice.

**`main`.** The `rfd` dialog for the WAV (a fourth, beside the three that exist), two `device::Request` variants
(`NewPatchFromWav`, `AddZoneToPatch`), the delete's request, and the notices. Nothing on the audio path changes: a
published `Arc<Patch>` is still what the machine reads.

**`ui/sampler_panel::patch_card`** gains the `YOURS` group, `NEW PATCH FROM A WAV`, a conditional `ADD A ZONE`, and the
two-click delete; the heading keeps printing the patch name and adds the missing count when there is one. `tips::Control`
gains an entry per new pointer-landable control, each with a named `egui::Id` built from its catalogue index.

**The book.** Page 26 gains "your own samples" — importing, what a root is and why it is measured, the layout rule,
loops, delete, where the files live, and the words. `20-reference.md` gains the gestures; `EAR_TESTING.md` gains the
octave blind spot on real material, a loop's seam, and a pad that must sustain; `check.sh` pins the new sentences; the
card's picture is retaken.

## What the next phase inherits

1. **A zone is a document field with a root frequency and a level, and no range** — a zone editor adds a range field and a
   precedence rule, and nothing else.
2. **One lookup for a patch name**, so a third source (a shareable pack, a second library) is a third arm of one function.
3. **A pitch measurement with a corpus that knows what it can and cannot settle**, so a later round that measures
   something else has the shape — and the honesty — to copy.
4. **A library directory with import/delete/naming** that a sample *pool* could reuse if a later round lets two patches
   share a file.
5. **The `launch`-on-creation rule**, which a later round's "save my tone as a patch" would extend.
6. **`problems` on the compile path**, so anything a load cannot decode has somewhere to be said that is not a `Zone`
   field.

## What is left to the builder

- The detector itself: which estimator, over how long a window, and the guard that catches a file it should not answer
  for. Synthetic sines settle the octave; the pool's 29 roots settle pitch class; `EAR_TESTING.md` carries the rest.
- The loop's thresholds — what fraction of peak counts as "still sounding", the crossfade's exact length (`refresh.py`'s
  10 ms, and the pool's seam test is the shape of the check) — and what a very short file does.
- The midpoint rule's edges: two zones at the same root, a root at 0 or 127, and an import onto a patch whose existing
  roots leave no room.
- Whether the document stores `Tone` or six floats, and whether `ships()` keeps its name now that "does this build ship
  it" and "is this name real" are two questions.
- The card's geometry at 0.65× with a `YOURS` group whose length is the player's, not a constant.
- The notice wording's exact case and punctuation, against the kit browser's rows.
