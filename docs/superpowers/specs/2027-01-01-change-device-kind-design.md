# Change a device's kind — design

## Intent

A rack slot holds one machine, and today changing that machine's kind means adding a new device, moving
its patterns over by hand, and removing the old one — which loses the slot's number, name, route, colour
and place in the song. The device card is where a device is set up, so it is where the kind belongs: a
`TYPE` row opens the eleven kinds, and choosing another one turns the same slot into that machine while
keeping everything the new kind can carry.

Patterns are the thing that must not vanish silently. Every kind reads one of four pattern languages:
`ACID` and `SAMPLER` read steps; the roll synths read notes; `DRUMS` reads hit masks; `CHOPPER` reads
slice notes. A change keeps every pattern in the same language, converts step patterns to notes with the
existing `Pattern::notes_from_steps` when moving to a roll synth, and clears only the patterns the new
kind cannot play. When something would be cleared, the card warns with the count and waits for
confirmation before the change happens.

The card also loses its `MUTE OFF` / `MUTE ON` key — mute is already on the strip cell and mixer strip —
and `REMOVE` moves onto the bottom key row beside `DUPLICATE`.

Success is: changing `ACID 1` to `SAMPLER` keeps its patterns and identity; changing an acid line to
`FM` plays the same notes through the FM machine; changing drum patterns to `ACID` shows a warning
naming the number of patterns that will be cleared and applies nothing until confirmed; the card has no
mute key and `REMOVE` sits beside `DUPLICATE`.

## Goals

- Add a `TYPE` row to the device card showing the current `DeviceKind`, opening a list of `DeviceKind::ALL`
  styled like the theme list.
- Change the kind in place through the existing saved-device seam: same device number, name, scheme,
  inputs, mix, mute, solo membership and rack position; a fresh `SharedState` of the new kind so the
  mixer rebuilds that device's machine.
- Carry only the sound state both kinds use: always the mixture and shuffle; the seven tone dials when
  both kinds have a tone stage; both LFOs when both kinds have LFOs; the amp envelope when both kinds
  have one; the sampler patch between `SAMPLER` and `POLYSAMPLER`. Old kind-specific halves are cleared
  to defaults so a later change back cannot resurrect them.
- Preserve the slot's bank patterns according to pattern language:
  - same language: carried verbatim;
  - steps → notes: carried through `Pattern::notes_from_steps`;
  - empty in the source language: becomes `Pattern::empty_in(grid)`, so no hidden half of the old
    language surfaces on the new kind;
  - any other non-empty pattern: cleared to `Pattern::empty_in(grid)`.
- Keep the current bank slot and grid, carry clip envelopes for kept/converted slots, and drop envelopes
  for cleared slots.
- Apply the same conversion/clear rule to that device's owned song clips; linked song clips point at
  the converted/cleared bank slots. Count owned song clips in the warning's lost count so no pattern
  disappears without the warning covering it.
- Warn before applying when any pattern would be cleared: a confirmation state naming the target kind
  and how many patterns will be cleared, with `CANCEL` and `CHANGE` keys. Same-language changes,
  steps → notes conversion, and empty banks apply without a warning.
- Remove the card's `MUTE OFF` / `MUTE ON` key; move `REMOVE` onto the bottom row beside `DUPLICATE`,
  keeping `CLOSE` at the card's right end.
- Mark the session dirty and notice the result after a change; update the guide and pinned facts.

## Non-goals

- No inverse conversion from notes to steps: a non-empty note pattern changing to `ACID`/`SAMPLER` is
  cleared with a warning this round. Notes can be polyphonic and have no lossless step spelling.
- No conversion between `DRUMS`, `CHOPPER` and the other languages; those are incompatible and warned.
- No change to `SAVE_VERSION`, saved field names/order, patch/kit documents, or the audio path.
- No undo stack for a kind change, and no automatic renaming of a device whose name still reads its old
  default (`ACID 1` stays `ACID 1` after changing to `FM`; the player can rename it).
- No MIDI-learn target or shipped mapping template change: the device card's keys are not learnable
  controls, and `TYPE` follows the other card keys.
- No screenshot retake without asking the player first.
- No preservation of an old kind's patch/kit/sample into an unrelated kind; the new kind's own sound
  starts from its document defaults (sampler and polysampler share the sampler half, so a patch moves
  between them). No keeping of the old kind's own sound halves in hidden fields.

## Constraints

- No `_` arm on `DeviceKind` or any new catalogue enum; the kind mapping is written out in full.
- One mapping per question: `DeviceKind::pattern_language` is the single source for which language a
  kind reads, and the conversion decision is one function over two kinds.
- No allocation or lock on the audio path; the change happens on the UI thread and reaches the audio
  thread through `Rack::publish`'s `ArcSwap`.
- The card's rows stay inside the card at 0.65x, 1x and 1.6x, with no overlapping keys and captions that
  fit their keys.
- Gates after every code task: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`.
- Kill any app or `Xvfb` started during verification by exact PID; `pgrep -x takka-acid` must print
  nothing before reporting complete.

## Approaches

1. **Rebuild the device through `SavedDevice` (chosen).** `persist::saved_device_from` already captures
   the live machine (merging the live pattern into the current bank slot), and `Rack::device_from_saved`
   already turns a document back into a `Device` while preserving number, name, colour, route and clip
   automation. Change `kind`, filter/convert `bank`, and replace the slot with the new `Device`; the
   mixer's `Arc::ptr_eq` check then rebuilds the machine on the new kind with no audio-path change.
2. **Mutate `SharedState::kind` in place (rejected).** `SharedState::kind` is documented as fixed at
   construction because `AudioRenderer` and the mixer choose a machine from it once. Making it mutable
   would require a second kind-change path inside the renderer and risk keeping an old machine alive
   under a new face. The saved-device seam already exists and is tested by load and duplicate.
3. **Convert across all languages (rejected as the default).** Converting steps to notes is proven by
   the existing clipboard paste and is included. Converting notes back to steps loses polyphony and
   overlaps, and converting drum hits or slice notes would invent music; those stay incompatible and
   warned.

## Decided parts

- **Pattern languages:** the existing `RollFace::{Steps, Chords, Slices, Hits}` partition is the same
  four-language partition, so it is renamed to `PatternLanguage::{Steps, Notes, Slices, Hits}` (method
  `pattern_language`), with its RANDOM-box uses and `random_chords()` derived from it — one enum, not a
  second hand-kept list. Mapping stays one full `match` on `DeviceKind`: `Acid | Sampler => Steps`, the
  seven roll synths (`PolySampler | Fm | Junior | Texzy | RePlayer | Ceazy | Corgy`) => `Notes`,
  `Chopper => Slices`, `Drums => Hits`.
- **Per-pattern transfer:** `PatternTransfer::{Keep, FromSteps, Clear}` selected from the two languages.
  `Keep` when equal; `FromSteps` when source is `Steps` and target is `Notes`; `Clear` otherwise.
  A pattern is non-empty for the source language when it has an `on` step anywhere in the steps table
  including held steps (`Steps`), a live note (`Notes` and `Slices`), or a hit (`Hits`). Empty patterns
  transfer as `Pattern::empty_in(grid)` to every target; `Clear` clears non-empty patterns the same way.
  `FromSteps` runs `notes_from_steps()` and keeps the step half verbatim, as the existing paste path
  does; nothing is deleted, so a conversion is not a warning, even when held or inaudible steps produce
  no notes (they remain in the retained step half).
- **Sound state across a change:** a `persist` helper normalises the `SavedDevice` before
  `device_from_saved` pours it into the new `SharedState`: identity, scheme, inputs, mix, muted, shuffle,
  random settings and the filtered bank travel; tone dials travel only when both kinds have a tone stage,
  LFOs only when both have LFOs, amp envelope only when both have one, the sampler half's patch/zone/stretch
  only when both have patches; the old kind's own half (`kit`, FM/Junior/Texzy/Ceazy/Corgy/RePlayer/Chopper
  voices and samples) is reset to defaults. Volume is part of the mix/housekeeping and always travels.
- **`Rack::change_kind(index, to)`** returns a report `{ lost, converted }` and `NoSuchDevice` when the
  index is absent. Same-kind is a no-op. It builds the saved document, converts/clears its bank and
  owned song clips, drops clip envelopes and owned-clip envelopes for cleared patterns, sets `kind`,
  builds the new `Device`, preserves the device's solo membership across the new `SharedState`, calls
  `sync_transport`, `sync_solo`, and `publish`.
- **Card mirror:** `Card` gains the current kind's non-empty pattern count (read from the rack each frame
  while the card is open), a `TYPE` row rect and kind-list state with an optional pending warning. `main`
  refreshes `kind` and the pattern count while the card is open, like scheme and kit.
- **Warning interaction:** clicking a different kind in the list:
  - current kind: closes the list;
  - no patterns would be cleared: sends `Request::SetKind(index, kind)` and closes the list;
  - patterns would be cleared: enters a confirmation state in the list's popup area showing
    `CHANGING TO <KIND> CLEARS N PATTERNS` (singular for one) and `CANCEL` / `CHANGE` keys; only
    `CHANGE` sends `Request::SetKind`. Escape, the shield, `CANCEL`, or any other card key clears the
    pending state without sending a request.
- **Request and main:** `Request::SetKind(index, DeviceKind)` is drained by `main`: cancel a patch draft
  and song edit through `switched_device`, clear the song-edit undo history and reset the record undo
  controller (`SongEdit::clear_history` + `record.reset`) so an earlier snapshot cannot restore
  old-language patterns into the new kind, call `rack.change_kind`, mark the session and song sync dirty,
  notice the result (`changed <name> to <KIND>` plus `; N pattern(s) cleared` or `; N pattern(s)
  converted`), and keep the card open on the same device with the new kind mirrored.
- **Card keys:** `Rows` drops `mute`, gains `kind` (TYPE row below NAME), and puts `remove` on the bottom
  row immediately right of `duplicate`, with `close` right-aligned. The two removed/added rows leave the
  card's painted face the same height at the same port count (its `card_rect` room is one row taller, so the
  card's centre anchor sits 12*s higher). `Request::ClickMute` and `tips::Control::DeviceMute`
  remain for the strip cell and mixer strip; only the card's mute key is removed. Add
  `tips::Control::DeviceKind` through the catalogue list.
- **Guide:** page 19 describes `TYPE`, conversion/warning, removes the card's mute bullet and explains
  mute remains on the strip/mixer; page 20's device-card summary and page 24's mute sentence follow;
  `check.sh` pins the new facts. Ask the player before retaking `img/device-card.png` and any other
  picture whose card changed.

## Left to the builder

- Exact card row arithmetic, kind-list and confirmation geometry, key width constants, label fitting,
  and scroll behaviour, with geometry tests at 0.65x, 1x and 1.6x.
- Exact notice/warning wording helpers and their unit tests, including singular/plural.
- The rack tests for identity/mix/solo/publish preservation, sound-state carry/reset rules, all language
  pairs, empty-pattern and held-step handling, live current-slot pattern, clip envelopes, owned and linked
  song clips, undo-history clearing, and mixer visibility of the new state Arc.
- Updating existing device-card and duplicate layout tests for the removed mute key and moved `REMOVE`,
  plus live tests for the type list, warning confirm/cancel, conversion/no-warning path, and tooltip.
- Guide edits, `check.sh` facts, and whether to retake the affected screenshots with the player's
  approval.
