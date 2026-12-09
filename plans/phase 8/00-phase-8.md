# Phase 8 — the instrument as a document you can carry

Phase 8 is the phase where **the rack becomes a file**. A song already holds every machine (phase 5's round 01) and a bank is
already a document; what has never had one is the middle amount — the machines with their patches, banks, kits, routes,
names and colours, kept as a preset and recalled into another session. The keys for it have been drawn on the `BANKS` card
and refusing since phase 5, and `main` answers both with a notice naming "the rack round". This is that round.

It is also the phase where the two edits that were waiting on a document finally land, because each of them changes what a
rack *is*: **duplicate a device** and **drag to reorder devices**. Both were deferred in phase 2 for the same reason — the
selection, the strip's cells and the input filters all key on position — and the rack's shape is what settles that.

**The handover that opened this phase was wrong about one thing, and it is worth writing down so nobody rebuilds it.** It said
`open` still builds a rack from one device and the rest are re-created at launch. Phase 5 shipped the opposite: the session
file carries `devices`, `Rack::from_saved` builds every machine, `main::session_for_disk` writes them all, and
`tests/rack.rs`'s `a_saved_rack_of_three_devices_opens_as_three` pins it. So phase 8 is **not** *Save the whole rack* (that
is done and struck from the wishlist); it is *Load and save a rack of its own*.

Rounds live here as `NN-topic.md`, one per round, in the shape the earlier phases use.

- [`01-the-rack-file`](01-the-rack-file.md) — `persist::RackDocument` and `racks/`, the version rule split so a fourth reader
  gets it, `Rack::replace_devices_from` so a document with no tempo cannot retune the rack, `rack_recall::recall` so the
  recall's decisions are testable, the `RACKS` section with its rows and name field, and `main`'s three arms. The book stops
  saying a rack is not saved. **No `SAVE_VERSION` bump**: a rack is a third kind of document, not a third version.
- [`02-the-card-in-order`](02-the-card-in-order.md) — **done, in PR #15.** The `SONGS` list moved directly under the name field and
  the two keys that save it, so the one document whose field is at the top has its list at the top too. `NOW:` stayed in the
  header. Its branch review found one Important thing it could not settle: with the songs first, a full list takes the *doors* off
  the card — twelve songs stop it drawing `SAVE RACK`, thirteen stop `SAVE BANK`. Round 03 is the answer to that, and the plan's
  Progress says so.
- [`03-the-card-as-a-browser`](03-the-card-as-a-browser.md) — **done, in PR #16.** One searchable,
  kind-filtered, scrolling list replaces the four stacked ones; the save strip follows the chip; a thumb appears only when the list
  overflows. It answers round 02's finding because `SAVE BANK` and `SAVE RACK` stop being rows under a list and become fixed
  furniture. Approved by the player on 2026-11-25, and the card's arithmetic moves into one public `Rects` the painter and both
  live test files read, which is where round 02's `tests/common/` note lands. Design:
  [`2026-11-25-the-card-as-a-browser-design.md`](../../docs/superpowers/specs/2026-11-25-the-card-as-a-browser-design.md).
- [`04-duplicate-a-device`](04-duplicate-a-device.md) — `Rack::duplicate`, built from the source's own `SavedDevice`, so a copy needs
  no fourth description of a machine; a `DUPLICATE` key on the device card's second key row (the arithmetic says a fourth key cannot
  join the first); `AddError::NoSuchDevice` beside `AtCapacity`. The copy carries the source's decoded kit table through
  `adopt_kit` — the load path's seam — so no sample rate is needed and `main` re-decodes nothing. **Done, in PR #20.**
- [`05-drag-to-reorder`](05-drag-to-reorder.md) — **done, in PR #21.** A drag on a strip cell moves that machine to the slot it
  is let go on: `Rack::move_device` keeping the selection on the device it was showing, the cell's existing index-keyed id
  gaining a drag sense, the drag carrying the device's **number** (`PanelState::strip_drag`) for `main` to resolve, and the
  panel following the machine that moved. The lifted cell is a stroke and the destination a marker line; a card being up is
  modal, so a drag behind one moves nothing. The file needs no change: it is already strip order.
- [`06-cards-explain-themselves`](06-cards-explain-themselves.md) — **done, in PR #17.** The one round
  here that is not about a document: every key on every card explains itself on hover, and the keys whose effect depends on state
  the player cannot see say *which* — `SAVE BANK` names the bank. The panel already does this everywhere else (knobs, transport,
  tape, strip, settings, drum face) from one catalogue; no card does. The catalogue grows by seventeen entries, and the strip's
  line comes from `persist::save_target`, the function `main` uses, so a hint cannot describe a save the save does not make.
  Approved by the player on 2026-11-25, in the slot after 04 and 05. Design:
  [`2026-11-25-cards-explain-themselves-design.md`](../../docs/superpowers/specs/2026-11-25-cards-explain-themselves-design.md).
- [`07-the-demos-are-level`](07-the-demos-are-level.md) — the ear check's finding, answered with a number instead of a listening
  judgement: six of the seven demos rendered within 0.2 dB of each other while Acid Jazz sat 11.7 dB above them, because it is a
  square at a long decay left at a saw-wave `VOLUME`. The render moves out of `examples/earcheck-demos.rs` into
  `demo_render` so a test can measure what a player hears, `LEVEL_RMS`/`LEVEL_TOLERANCE_DB` state the level once, and
  `tests/demo_levels.rs` fails when a demo leaves the band. Acid Jazz's `VOLUME` goes 0.90 → 0.46 and nothing else moves. At the
  player's word the example also pipes out each demo **three times** — the line, its drums, and the two through the mixer — which
  is what surfaced the phase's open question: a loaded demo drives the master limiter to its ceiling on every kick, so the drum
  mix needs a target before it can be levelled.
- [`08-the-strip-cells-tip-says-it-drags`](08-the-strip-cells-tip-says-it-drags.md) — round 05 taught the cell a drag and left its
  help describing only the click; the player ruled the wording, so the cell now names both jobs. One sentence, one unit test, and
  the guide's page 20 already had the gesture.

**Spec:** [`docs/superpowers/specs/2026-11-25-rack-documents-design.md`](../../docs/superpowers/specs/2026-11-25-rack-documents-design.md)
— agreed with the player on 2026-11-25 and revised once against a builder check, whose seven findings and their answers are
recorded in its last sections. The plans argue from it; where they disagree, the spec wins and the plan is wrong.

**Gate:** unchanged from phases 1–7 — `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress`
line current, and a commit. The review is of the branch at the pull request, by a subagent that wrote none of it
(`AGENTS.md`).

**State: rounds 01–06 are complete and merged (PR #15, #16, #17, #20 and #21), so every planned round of this phase is built.
The ear check came back with one finding rather than a judgement, and rounds 07 and 08 close it: the demos were not level —
Acid Jazz rendered 11.7 dB above the other six — and a strip cell's help still described only the click. Both are in this
branch, and after them the phase's own list is empty.**

**What phase 8 does not do**, and where each is recorded: merging a saved rack into the open one (the player chose replace —
spec's Non-goals); a rack file that carries tempo, song name or panel state; remembering a rack file's name across a restart
(a `SAVE_VERSION` bump for a convenience, and a bank's is not remembered either); `IMPORT`/`EXPORT` for racks; an
arrangement; stems; a second rack open at once; reordering by keyboard; a reorder that renumbers.

**Rulings this phase rests on, and what they cost if wrong:**

| Ruling | Cost if wrong |
|---|---|
| A rack is a document of its own, and a **recall replaces** the rack | A player who wanted to add a saved rack to the one they have cannot. The alternative (append) has no rule for a full rack and makes "the rack" mean the open list rather than the instrument. |
| The rack file carries **no tempo and no song name** | A preset does not bring its own speed; a player who saved a rack at 150 types it after the recall. The alternative is a preset that retunes the song it is loaded into. |
| The tempo's absence is enforced by **splitting `Rack::replace_from_saved`** into `replace_devices_from` plus a tempo write | A second seam through the function both a song load and a rack load pass. A reader who changes one must look at the other, and the tests must keep both halves honest. |
| A recall **forgets what a restart forgets**: mute off, `REVERSE` forwards, transpose in tune | Four machines come back unmuted, which is the loudest thing this round can do. Carrying them by number would be a second identity mechanism. |
| `rack_file` is **session memory**, not a save-file field | After a restart, `SAVE RACK` under a taken name lands beside it (`Foo (2)`) instead of rewriting it. It is the bank's own behaviour, and the book says so. |
| A duplicate's name is `persist::distinct_name`'s, nothing else | A copy of a copy is `ACID 1 (2) (2)`, which reads oddly. The alternative is a stem-stripping rule `rename` and `sanitize` would need too. |
| The strip's cell keeps its **index-keyed id** and gains a drag sense; the drag carries the device's **number** | One interaction with two senses, and a release whose device has gone moves nothing. If a later egui needs the senses apart, the id has to move. |
| No `SAVE_VERSION` bump: a rack is a **kind** of document at the same version, like a bank | A later change to `SavedDevice` moves the session, song and rack formats together, so the version bump covers all three. A separate number would let them drift. |
| The card lists **what fits** (round 02), and round 02's review showed it costs the doors at twelve songs | Superseded by round 03: a scrolling list with the save keys as fixed furniture. Between the two rounds the cost stands, stated in round 02's Progress. |
