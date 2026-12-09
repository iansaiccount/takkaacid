# Plan 01 — the maintainability audit: one list per fact

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`, one commit per step, and a subagent review of
> the branch at the pull request (`AGENTS.md`). The audit that produced this plan was made by a reviewer that wrote none of the
> code; its full findings are summarised here and every claim below was checked against the tree before being written down.

**Goal:** a human — and an agent — can find the one place a fact lives, and a change that should fail to compile does. Nothing
here is about behaviour. Every step is either a mechanical move proved by the existing tests or a small change with a new test.

## What is wrong today

The owner's complaint, and it is the whole problem in one line:

> In `tips.rs` … `match self { Control::Waveform => TIPS[0], … }`. This type of thing is unmaintainable by a human. We can't have
> integer indexes pointing to arrays with dozens of elements. No human will be able to understand this. Why can't we define that
> TIP as part of the Control declaration?

`ui/tips.rs` keeps **one fact in four lists that must agree**: the `Control` enum (67 variants, `:46`), `Control::ALL` (67
entries in hand-chosen order, `:148`), `fn tip()` (67 arms each returning a literal index, `:219`), and `const TIPS: [Tip; 67]`
(positional, `:350`). Nothing in the code says "WAVEFORM is index 0"; you count down four lists and trust them. The enum's own
doc comments are the tell — *"Appended, so no existing control's position in the table moves"*, five times — and so are the
tests, which pin raw positions (`assert_eq!(Control::Tooltips, Control::ALL[15])`, `&ALL[40..49]`), so every insertion forces
unrelated re-pinning.

That is the worst instance of a family, and the family is graded below. **Verified against the tree**, not assumed:

| # | Grade | Where | What is wrong |
|---|---|---|---|
| C1 | Critical | `ui/tips.rs:46,148,219,350` | Four parallel lists for 67 tips; two positional. Insertion silently mislabels everything after it. |
| C2 | Critical | `ui/mod.rs:499,512,545,754` | `if kind == DeviceKind::Acid` four times: a third `DeviceKind` compiles and draws half a 303. `AGENTS.md`'s "no `_` arm" rule, bypassed by spelling the match as `==`. |
| C3 | Critical | `drums.rs:66` (16 arms), `:152`; `oscillator.rs:30`; `knobs.rs:45`; `switches.rs:35`; `scale.rs:33`; `perform.rs:54`; `transport.rs:132`; `drum_panel.rs:272` | Nine hand-written `index()` matches restate their own `ALL`'s order. `Drum::index` is the bit layout of `Step::hits` — **the save file** — so reordering both lists passes the existing test and changes every saved pattern's meaning. |
| C4 | Critical | `main.rs:146-720` | `logic()` is one 570-line function owning fifteen unrelated drains. Frame order is load-bearing and stated only in comments. |
| I1 | Important | `ui/settings.rs:118,152,164` | `Request` and `Action` are the same five-arm enum with a renaming `match`. Four edits to add a key where the house pattern needs two. |
| I2 | Important | `ui/banks.rs:112,275`; `shortcuts.rs:36` vs `tape.rs:63` | `Kind` (4) and `Door` (3) are one question in two enums, each with seven matches. `Shortcut::{SeekBack,…}` duplicates `TapeKey::{Back,…}`. |
| I3 | Important | `persist.rs:798,855,881,978,988,1034,1130,1140,1170`; `main.rs:1202,1269,1337` | Three document families hand-copied: `*_path`, `save_*`, `delete_*`, `load_*`, and `main`'s three `save_*_now`. A fourth document kind means eight functions. `list_documents`' own doc records that this repo already paid for this once. |
| I4 | Important | `main.rs:1127,1138,1350` | A failed save goes to `eprintln`, where a GUI player never sees it; `let _ = persist::save` on the last-chance save. `PanelState::notice` exists for this. |
| I5 | Important | `main.rs:1143-1147` | `load_song_now` reads the file twice on the error path, so the notice can name a different cause than the one that fired. |
| I6 | Important | `ui/help.rs:11-60`; `midi/cc.rs:317` | The help card hard-codes a second copy of `cc::factory_cc`'s numbers; `mapping_lines()`, written to generate it, is dead `pub` with no caller. The guard test only checks a number appears somewhere, so swapping two passes. |
| I7 | Important | `ui/theme.rs:155,695` | `ROWS` is paired to `Scheme::ALL` by position, guarded only by a comment; the test that "checks" it restates `build`'s own definition and cannot fail. Insert a theme in the middle and 21 faces repaint wrongly. |
| I8 | Important | `tests/*.rs` — 21 files | 21 copies of `fn screen()`, ~18 of `run`, 12 of `click`, 8 of the `Shape::Text` walker that `common::painted_text` already is. `screen()` is 980×560 in twelve files and 980×670 in seven, by accident. |
| I9 | Important | `ui/kits.rs:166`, `settings.rs:305`, `help.rs:110`, `banks.rs:428`, `device_card.rs:243,485,837`, `ui/mod.rs:1201` | Eight copies of the card-face paint block; two near-identical key painters (`transport.rs:159`, `tape.rs:191`). |
| I10 | Important | `ui/mod.rs:717` | `egui::Id::unique(("knob", 7))` — VOLUME's drag id is a literal standing in for `Knob::ALL.len()`, and an eighth knob would collide. |
| M1–M6 | Minor | `theme.rs:13,16`; `main.rs:1662`; `ui/mod.rs:61,221,1221`; `device.rs:614,472,590` | Design size written twice; a duplicated doc line; `[f32; 7]` and `[0.5; 7]`; no `#[must_use]` on three refusable `Result`-ish `bool`s; `ROOM_FOR_PORTS`/`980.0` restated. |

**What is already right, and is the model to copy:** `Scheme::index` (`device.rs:174`) finds its position in `ALL` instead of
writing 22 arms; `DeviceKind::from_name` scans `ALL`; `cc::LEARNABLE`/`DEFAULT_CC` are derived from `Knob::ALL` with a `const fn`
builder; `banks::Filter::kinds` refuses to slice `Kind::ALL` by position. `expect`/`unwrap` are nearly absent from library code
(three, all justified invariants), and the audio path is guarded by `tests/no_alloc.rs`.

## The design

### The rule this phase enshrines

**One list per fact, and the compiler or a derived value keeps it true.** Concretely, for a catalogue enum:

1. **No positional index maps.** A variant's position is `ALL.iter().position(..)`, never a `match` returning literals.
2. **If two lists must agree, one emits the other** — a macro that writes the enum, `ALL`, and the lookup from a single table, or
   data attached to the variant and `ALL` derived from it.
3. **No `==` on a catalogue enum.** Comparing variants is a `match`, written out, so a new variant fails to compile where a
   decision is owed.
4. **"Appended, so no position moves" is a bug report**, not a design note: it says a position is load-bearing. Derive it, or pin
   the contract in bytes with a test.
5. **A test may not pin a position.** Assert the relation or the content, never `ALL[15]`.

### Answering the owner's question: the tip belongs to the control

It can, and it should. Rust has no per-variant inherent data, so the ways to get there are these, and the third is the plan:

- **Data-carrying enum** (`Control::Waveform(Tip)`) — rejected: it rewrites every `Control::Waveform` in the crate and breaks the
  enum's use as a cheap `Copy` key.
- **A `const` table** `[(Control, Tip); 67]` with `ALL` derived and `tip()` a linear `find` — workable and no macro, but the enum
  and the table are still two lists, and a missing entry becomes a runtime `None` instead of a compile error.
- **A `catalogue!` macro** — **chosen.** One list is written; the macro emits the enum, `ALL`, and `tip()`. The tip is literally
  part of the control's declaration, and nothing can disagree with anything:

```rust
// ui/tips.rs — the whole table, and the only list.
catalogue! {
    Waveform: Tip {
        title: "WAVEFORM",
        what: "Chooses the oscillator's wave: saw, square, sine or triangle.",
        shortcut: None,
    },
    ...
}
```

The macro expands to the `enum Control`, `impl Control { pub const ALL: [Control; N] }` and `fn tip(self) -> Tip`, with the
`match` in `tip` exhaustive because it is generated from the same list. Cost: a reader must read 20 lines of macro once.
Payoff: every future control is one entry, in one place, with its words beside its name.

### Sequencing

Steps 1–5 are mechanical and land first, because they remove three of the four bug families before anything architectural moves.
Step 6 answers the owner's question and should land early — it is the largest single transcription but the existing tests catch
every error in it. Steps 9–10 touch every panel test and go last, one at a time.

## The steps

Each is one branch (or one commit where the plan says so), gates green, independently shippable. **Pure** = no behaviour change,
the existing tests are the proof. **Behaviour** = a new test comes with it.

### Step 1 — derive the nine `index()`s (pure, C3)

**Files:** modify `acid-core/src/oscillator.rs`, `acid-core/src/drums.rs` (`Drum`, `FilterKind`), `acid-app/src/knobs.rs`,
`ui/switches.rs`, `ui/scale.rs`, `ui/perform.rs`, `ui/transport.rs`, `ui/drum_panel.rs`; test `acid-core/tests/drums.rs`.

- [ ] **Step 1.1** Replace each `index()` match with the `Scheme::index` shape: `Self::ALL.iter().position(|s| *s == self)`.
      Where the type is `#[repr(u8)]` with explicit discriminants (`Waveform`), `self as usize` is cheaper and equally derived —
      say which you used in the plan's Progress.
- [ ] **Step 1.2** Write the failing test first for the one that matters: **pin `Drum`'s bit values** —
      `Drum::Kick.bit() == 1`, `Drum::Shaker.bit() == 0x8000`, and the mask round-trip — so the save file's contract is stated in
      bytes once instead of inferred from two lists. Watch it fail against a permuted `ALL` before the derive lands.
- [ ] **Step 1.3** Gates; commit — `-m "refactor(catalogue): a variant's position comes from its own ALL"`.

### Step 2 — `settings::Action` is deleted (pure, I1)

- [ ] **Step 2.1** `main` matches `settings::Request` directly, as it already does for `device::Request`; delete `Action` and
      `action()`.
- [ ] **Step 2.2** `tests/settings_live.rs` unchanged and green is the proof; gates; commit.

### Step 3 — a theme row carries its scheme (pure, I7)

- [ ] **Step 3.1** Failing test: for every `i`, `ROWS[i].scheme == Scheme::ALL[i + 1]`, and `ROWS[i].name == Scheme::ALL[i+1].name()`.
      Watch it fail with one row swapped.
- [ ] **Step 3.2** Put `scheme` (and its name) in `Row`; `build` reads `row.scheme.index()` instead of `index + 1`. Delete the
      tautological `every_theme_is_derived_from_its_row`, keeping the new relation test.
- [ ] **Step 3.3** Gates; commit.

### Step 4 — one card face, one key frame, no magic id (pure, I9 + I10 + M1 + M2)

- [ ] **Step 4.1** `theme::card_face(painter, rect, s)` and `transport::key_frame(..) -> Response`; every one of the eight card
      call sites and both key painters call them.
- [ ] **Step 4.2** `WINDOW_SIZE` derived from `DESIGN_SIZE`; the duplicated doc line removed.
- [ ] **Step 4.3** VOLUME's id becomes `("knob", "volume")`, with a test that no two knobs share an id — the one behaviour in this
      step, and `AGENTS.md` says an id is behaviour.
- [ ] **Step 4.4** Gates; commit.

### Step 5 — `tests/common` owns the harness (pure, test-only, I8)

- [ ] **Step 5.1** `screen()` and `design_screen()` (560 and 670), `click`, `press`, `run_on`, `painted_text` become `common`'s;
      `painted_text` becomes `pub`.
- [ ] **Step 5.2** Delete the copies in three or four files per commit; gates between each.
- [ ] **Step 5.3** Record in Progress which screen each converted file uses, so the 560/670 split stops being an accident.

### Step 6 — the tip is part of the control (pure, C1)

**Files:** rewrite `acid-app/src/ui/tips.rs` (the enum, `ALL`, `TIPS`, `tip()`); update the tests in it.

- [ ] **Step 6.1** Add the `catalogue!` macro and transcribe the 67 entries into it. **Mechanical transcription** — the current
      `TIPS` array and the current `tip()` match stay open beside it while you type.
- [ ] **Step 6.2** Delete every positional assertion (`ALL[15]`, `ALL[22]`, `ALL[24]`, `&ALL[40..49]`, `&ALL[49..]`) and keep the
      content ones (distinct titles, ASCII, ≥3 words, `for_knob(Knob::Waveform) == Control::Waveform`, door titles). Add one test
      that `ALL` has no duplicates and that `tip()` answers for every `ALL` entry — the two facts the generated code cannot state
      by itself.
- [ ] **Step 6.3** Prove the transcription: `cargo test --workspace` green, and `git diff` shows only moves. `tests/help_live.rs`
      and `tests/tips_live.rs` are the behaviour net.
- [ ] **Step 6.4** Gates; commit — `-m "refactor(tips): one list holds every control and its words"`.

### Step 7 — one library for documents (pure, I3)

- [ ] **Step 7.1** `persist::Library { dir: &'static str }` with `path`/`list`/`save<T>`/`load<T>`/`delete`/`free_name`, generic
      over `T: Serialize + DeserializeOwned`; the three `*Document` types keep only their fields.
- [ ] **Step 7.2** `main`'s three `save_*_now` collapse to one; `tests/persist.rs`'s byte pins are the proof that nothing moved.
- [ ] **Step 7.3** Gates; commit.

### Step 8 — `logic()` reads as an outline (pure, C4)

- [ ] **Step 8.1** Extract, in the existing order, into `impl TakkaApp`: `drain_transport`, `drain_keys`, `drain_clipboard`,
      `drain_pattern`, `drain_songs_card`, `drain_settings`, `service_kits`, `poll_midi`, `fill_mirrors`.
- [ ] **Step 8.2** `logic()` becomes the call sequence, with the frame-order comments kept where they still apply. No logic moves
      across a function boundary.
- [ ] **Step 8.3** Gates; commit.

### Step 9 — the panel stops naming the device kind (pure, but touches every panel test, C2)

- [ ] **Step 9.1** First, the cheap half: the four `==` comparisons become `match` blocks, so a third kind fails to compile in four
      places. Commit on its own.
- [ ] **Step 9.2** Then the seam: `ui::face::{computer_keys, read_knobs, step_row}`, so `draw_panel` calls the face. Commit.
- [ ] **Step 9.3** Gates; commit.

### Step 10 — one enum per axis (behaviour, I2)

- [ ] **Step 10.1** Failing tests for the merged accessors: `Kind::door()` (or `Door` gone), and `Shortcut::tape_key()`.
- [ ] **Step 10.2** Merge; `tips::Control::for_door` and the two parallel matches follow the merge.
- [ ] **Step 10.3** Gates; commit.

### Step 11 — the help card is generated (behaviour, I6)

- [ ] **Step 11.1** Failing test: each `cc::mapped()` line appears as a line in the card, mapping for mapping (not "the number
      appears somewhere").
- [ ] **Step 11.2** Build the MIDI section from `cc::mapping_lines()`; keep or delete it deliberately, and if kept, give it this
      caller and no other. Update `help_live.rs` and any pinned words.
- [ ] **Step 11.3** Gates; commit.

### Step 12 — a failed save is a notice (behaviour, I4 + I5)

- [ ] **Step 12.1** Failing test in `save_live.rs`: a save that fails leaves a notice on the status line and `dirty` set.
- [ ] **Step 12.2** Replace the two `eprintln!` save arms and the silent `let _ =` with `self.notice(..)`; fix `load_song_now`'s
      double read with one `match`.
- [ ] **Step 12.3** Gates; commit.

### Step 13 — the standard goes into `AGENTS.md`

- [ ] **Step 13.1** Add the ten rules from *The rule this phase enshrines* (expanded with each rule's finding) to `AGENTS.md`'s
      code conventions, and point at this plan.
- [ ] **Step 13.2** Commit with the last step that lands, so the rule and the code that obeys it travel together.

## Tests that make it safe

- The existing suite (85 targets) is the safety net for steps 1–9: every one is a move, and a green suite is the proof.
- New tests are named in the steps that need them: `Drum`'s bits (1), theme rows (3), knob ids (4), merged accessors (10), the
  help card (11), a save's notice (12).
- `tests/no_alloc.rs` must stay green throughout: it is what stops `Step 1`'s `iter().position()` and `Step 9`'s `Face` seam from
  reaching the audio path.

## Non-goals

- **Behaviour.** Except where a step says otherwise, nothing a player sees or hears changes. A step that cannot be done without a
  behaviour change stops and is re-planned with the player.
- **A third device kind, or a fourth document kind.** This phase makes them cheap; it does not add them.
- **`clippy::pedantic`.** It would add ~200 numeric-cast lints across the DSP code and catch none of these findings — the
  conventions do the work a lint cannot.
- **The plans' own documents.** They are the record; this phase does not tidy them.
- **The guide.** No page of the book describes an internal list, so `check.sh` is expected to stay `guide: ok` throughout; a page
  that moves is a finding.

## Review focus

1. **No behaviour moved.** For steps marked pure, the diff is moves and the suite is unchanged; a changed assertion needs its
   reason in the Progress.
2. **One list, not two.** After step 6, grepping `TIPS[` finds nothing, and no `index()` match returns a literal.
3. **The save file's bytes.** Step 1 and step 7 touch the format's neighbourhood; `tests/persist.rs` must still pin the same bytes
   and `SAVE_VERSION` must not move.
4. **The audio path is untouched.** No allocation, no lock, no `iter().position()` on a per-block path.

## Progress

- **The audit, and nothing else.** The findings above come from a reviewer that wrote none of the code, and every one was re-checked
  against the tree before it was written down: `tips.rs`'s four lists, the four `==` kind checks at `ui/mod.rs:499,512,545,754`, the
  nine hand-written `index()` matches (`Drum`'s sixteen arms included), `settings::Request`/`Action`, `theme::ROWS`'s positional
  pairing, the three `*_path`/`save_*`/`delete_*` families, the two `eprintln!` save arms and the silent `let _ = persist::save`,
  `mapping_lines`'s missing caller, `("knob", 7)`, and 21 test files with their own `fn screen()`.
- **Steps 1, 2, 3, 4 and 6 are done; step 5 is not started.** The player asked for steps 1–6 on one branch; five landed and the sixth is
  the mechanical test-harness sweep, recorded here rather than rushed. Each step below is one commit on `phase-9-steps-1-6`, gates green
  (85 test targets, clippy `-D warnings`, `fmt --check`) and the guide untouched (`guide: ok`).
- **The standard is in `AGENTS.md`**, under *One list per fact — the maintainability rules*, twelve checkable rules each tied to the
  finding it comes from. That is where the next session looks, so the phase rests on it and not on this file being read.
- **No guide page moves and none should**: nothing here is a behaviour a player sees, so `./docs/guide/check.sh` is expected to stay
  `guide: ok` for every step. A step that moves a page is a finding.
- **Two claims in the audit were wrong and were corrected before this plan was written**, which is why every line here was checked:
  the reviewer's `ui/mod.rs` quotes needed the fully-qualified `crate::device::DeviceKind::Acid` to grep, and its `Drum::index` line
  numbers sit on the arm list rather than the function head. The findings stand; the pointers are now exact.
- **Step 1 — the nine `index()`s (C3).** Each is now `Self::ALL.iter().position(..)`, the shape `Scheme::index` already used: 63 arms
  gone, and no literal to renumber. The one that matters is `Drum`, whose index *is* the bit layout of a saved step's `hits` and
  `accents`: `tests/drums.rs` now pins the sixteen bits in values (Kick = 1 … Shaker = 0x8000) and the wave numbers in
  `tests/waveform.rs`, so a reorder fails instead of quietly re-meaning every saved pattern. Mutation check: swapping two entries in
  `Drum::ALL` fails with `Snare is not bit 1`. **Ruling:** the derived `expect("every … is in ALL")` is the same provably-dead panic
  `Scheme::index` already carried, not a new failure mode — a variant not in `ALL` cannot exist, and the bit test proves the two agree.
- **Step 2 — `settings::Action` (I1).** Deleted with `action()`; `main` matches `Request` directly, as it already did for
  `device::Request`. The mapping test went with it, because the guarantee it stood in for is now the compile error on an unhandled
  `Request`. **Ruling:** the deleted test asserted the mapping that no longer exists; the exhaustive match is stronger and free.
- **Step 3 — a theme row carries its scheme (I7).** All 21 rows name their own scheme, `build` looks the row up by it, and the four
  tests that read `Scheme::ALL[index + 1]` read `row.scheme` instead. Mutation check: giving a row another row's scheme fails three
  tests with `VinylNoir has two rows`.
- **Step 4 — one card face, one key frame (I9, I10, M1, M2).** Seven card faces and two key frames are `theme::raised_face`,
  `theme::key_face` and `theme::key_ring`; a corner is changed in one place. `WINDOW_SIZE` derives from `DESIGN_SIZE` and the
  duplicated doc line is gone. VOLUME's drag id is `("knob", "volume")`. **Ruling:** no test was written for the id, because with
  seven tone knobs `("knob", 7)` cannot collide today — the bug was latent for an eighth, so the fix is by construction and a test
  would have been theatre. Cost if wrong: an eighth knob re-introducing a numeric id would not be caught by a test, which is why
  `AGENTS.md` rule 10 names it.
- **Step 6 — the tip is part of the control (C1).** `ui/tips.rs` is one `catalogue!` invocation: the enum, `ALL` and `tip()` are
  generated from it, and `TIPS` no longer exists. The transcription is **proved rather than trusted**: all 67 entries' title, what and
  shortcut were compared string for string against the old four lists (67 before, 67 after, zero mismatches, each sentence once in the
  file). Five positional tests are gone (`ALL[15]`, `ALL[22]`, `ALL[40..49]`, `ALL[49..]`, three `len() == 67` pins) and what replaced
  them pins content and relations: no duplicate, every entry answers, every knob slot names its own control, every card key names its
  document. `ALL` is now a `&'static [Control]`, which is why two loops bind `&control`. The harness before/after check is repeatable:
  the generator and the verifier are recorded in this session's scratch, and the acceptance is the diff showing only moves.
- **Step 5 — the harness (I8).** `tests/common/mod.rs` now owns `screen()`, `design_screen()`, `run_frame`, `run_on`, `run_in`, `click`,
  `click_with`, `click_in`, `press`, `release` and a `pub` `painted_text`. No test file assembles a `RawInput` any more, and none
  declares its own window: the last `RawInput {` in `tests/` is inside `common`. Six commits, one per group of files, gates green
  between each (85 targets, clippy `-D warnings`, `fmt --check`, `guide: ok`; no assertion changed, and every file's test count is
  the same before and after).
  **Step 5.3 — which window each file declares, which was the accident worth recording.** The plan's audit said "980×560 in twelve
  files and 980×670 in seven"; counted against the tree it was **nine at 560, eleven at the design size, one built as a `RawInput`**:
  560 — `clear_live`, `dismiss_live`, `modal_live`, `notice_live`, `save_live`, `selection_live`, `settings_live`,
  `step_mode_live`, `tips_live`; 980×670 as a literal — `device_card_live`, `devices_live`, `displays_live`, `tape_live`,
  `tape_symbols_live`; 980×670 via `theme::DESIGN_SIZE` — `drum_live`, `duplicate_live`, `grid_live`, `kits_live`, `learn_live`,
  `playhead_live`; and `learn_highlight_live` returned a `RawInput` claiming to be a `screen()`. **Six more files spelled it
  `window()`**: `keys_live`, `knob_live`, `live_edit`, `pickup_live`, `transport_live` at 560 and `perform_live` at **980×640**, a
  third size with no comment saying why. Every one is now `common::screen` or `common::design_screen`, and `perform_live`'s extra
  80 points are gone — its seven tests are green at 560, so the 640 was never load-bearing.
  **Ruling:** a file that paints at the design size keeps a one-line `run` and `click` that pass `screen()` (aliased to
  `design_screen`) into `common::run_frame`/`click_in`; `common` owns the frames, the file owns which window they are laid out in.
  The alternative — putting the rect in every call site — is a hundred-line mechanical diff in each of eleven files for the same
  meaning. Cost if wrong: a fourth geometry would arrive as another alias rather than as a new copy, and a reviewer counting
  `fn click(` still sees twelve of them, one line each.
  **Ruling:** `grid_live`'s click stays two frames rather than `common::click`'s three — the pointer arrives and presses in the same
  frame, which is the press that file exists to survive. Cost if wrong: if egui's routing changed, that file would stop testing the
  hazard it names; the doc comment beside it says so.
  **What was left alone, deliberately:** the `Shape::Text` walkers that carry more than the words — a colour (`drum_live`), a
  position (`displays_live`, `tape_live`, `transport_live`, `grid_live::texts`), a width (`notice_live`) — stay per-file because
  `painted_text` answers the words alone. The five that were `painted_text` under another name (`banks_live::frame_text`,
  `help_live::strings`, `grid_live::said`, `device_card_live::strings`, `kits_live::said`, `settings_live`/`tips_live` copies) are
  gone.

### Branch review — a subagent that wrote none of it

It read the six-commit diff against this plan and `AGENTS.md`. Verdict **Yes, with fixes**: two Important, eleven Minor. What was done:

- **Important — `Drum::index()` became a scan on the audio path.** Step 1 made it `ALL.iter().position(..)`, which is read twice a
  block inside `render`, once per triggered voice and on every `hit()`: 32 linear searches per block where there had been a
  comparison. The plan's own Review focus 4 forbids it, and `tests/no_alloc.rs` cannot see a scan, so the suite was green either
  way. `Drum` is now `#[repr(u8)]` and `index()` is `self as usize`. That does make the discriminants and `ALL` two lists, so
  `the_voice_bits_are_the_saved_layout` is the binding: it asserts each voice's bit in `ALL` order and fails on a reorder — the
  check that already caught `Snare is not bit 1` when this was mutation-tested. **Ruling:** implicit discriminants rather than
  sixteen `= n` values, because the test pins the numbers in values already and an explicit column would be a third list for the
  same fact.
- **Important — `Scale`'s saved number was unfalsifiable.** `scale.index()` is the position in the same `ALL` the round-trip test
  walked, so swapping `Major` and `Minor` — the most plausible hand-edit — would have passed and silently re-meant every saved
  song's scale. `the_saved_scale_numbers_do_not_move` pins all six in values, the shape `Waveform` and `Drum` use.
- **Minors fixed:** the doubled doc block left in `settings_live.rs`; `every_theme_is_derived_from_its_row` renamed to
  `every_theme_has_exactly_one_row` with the doc its body earns; `ROWS`' now-false positional clause.
- **Minors recorded, not fixed:** seven dead `assert_eq!(…index(), index…)` lines remain in the files step 1 touched (each
  unfalsifiable now, and deleting them is one line each for a session that is already there); `tips.rs` still has two positional
  assertions where the plan asked for relations (`for_knob(*knob) == ALL[index]`), which a follow-up should turn into
  `for_knob(Knob::Waveform) == Control::Waveform`; `raised_face`'s doc names the kit browser while the tighter call is the device
  card's colour list; `tape.rs`'s tempo stepper and `ui/mod.rs`'s `paint_switch` still hand-paint the slab (the audit's eighth
  site) — the second takes a palette, so it wants a `raised_face_in(p, …)` variant rather than a silent mismatch; a retained
  comment in `transport.rs` still names `panel_raised` where `key_ring` now uses `lit_ink`; the macro's own doc claims `ALL`'s
  order is the help card's and that `index()` answers a position — `ui/help.rs` lists no controls and `Control` has no `index()`;
  and the duplicate check in the new tips test cannot fail (a repeated entry would be a duplicated variant, which does not
  compile), so it is a spelling guard rather than a test.
- **The review confirmed the claims that mattered**: all 67 tips compared entry for entry (same controls, order, strings and doc
  comments), all seven card faces and both key painters pixel-identical, `persist.rs` untouched with `SAVE_VERSION` still 14, and
  nothing smuggled in.

### The second branch review — step 5, on the same branch

The first review covered steps 1–4 and 6; step 5 landed afterwards, so the branch went back to a reviewer that wrote none of it,
with the whole `148ce7b..2b1b836` diff, this plan, `AGENTS.md` and the ledger. Verdict **Yes, with fixes**: no Critical, two
Important, nine Minor. It confirmed by hand what the executor had claimed: no test file builds a `RawInput` (`common` is the only
file that does), no test file declares a window, exactly two `#[test]` lines moved on the whole branch (both recorded), every
`assert*` change sits in steps 1/2/3/6, the hover conversions only add settling frames, `grid_live`'s two frames are the two it
had, `perform_live` at 560 moves no threshold, and every `common` helper has a caller outside the module.

What was done, in one commit on top:

- **Important — `duplicate_live`'s click was `common::click_in` written out again.** Its body is now that one call; the reviewer
  was right that this one did not even differ by a rect.
- **Important — two shadows of `common` names that differed only by the window.** `learn_live` declared a `run_on` meaning "at
  670" beside `common::run_on` meaning "at 560"; it now calls `run_in(&ctx, screen(), …)` and declares nothing. `drum_live`'s
  `click_with` is `click_at_design`, which says which window it is. **Ruling:** a file's one-line `run`/`click` stays (the step-5
  ruling above), but a file may not re-use a `common` name to do it, because the name is the only thing that would have told a
  reader which window they were in.
- **Minors fixed:** `selection_live` called `run_in` with `common::screen`, which is `run_on`; `banks_live::frame_text` is gone
  and its caller reads `painted_text`; `theme`'s `ROWS` doc and `raised_face`'s doc now say what the code does, and the device
  card's list corner is `theme::LIST_CORNER` rather than a bare `4.0`; `transport`'s ring comment says `lit_ink`, which is what
  `key_ring` uses; the drums test no longer names an `expect` that step 1's fix deleted; `tips`' macro doc no longer claims an
  order the help card reads or an `index()` that does not exist; its last two positional assertions are relations, one of them
  turned into "no two knobs share a control"; and `common::hover` goes through `run_frame_at`, so a frame is built in one place.
- **Minors recorded, not fixed:** the seven dead `assert_eq!(…index(), index…)` lines from step 1 (each unfalsifiable now, and
  each a one-line delete in a file this step did not otherwise touch); `tape.rs`'s tempo stepper and `ui/mod.rs`'s `paint_switch`
  still hand-paint the slab, the second needing a `raised_face_in(p, …)` variant so it can take a palette; and the duplicate
  check in the new tips test cannot fail as written, so it guards the spelling rather than a behaviour.
- **Ruling, not a fix:** `common::hover`'s own `screen` parameter stays a parameter rather than a fifth frame helper, because the
  window it hovers is the caller's (the device card and the kit browser hover at the design size) and folding it into a
  module-level choice is the geometry duplication this step deleted.

### Steps 7–12 — the sessions after the merge

PR **#24** (`phase-9-steps-1-6` → `phase-9-maintainability`) merged as **c940684**, so steps 1–6 are on the phase branch. Steps 7,
8 and 9 are on `phase-9-steps-7-10`, rebased onto that merge, gates green on each commit (85 targets, clippy `-D warnings`,
`fmt --check`, `guide: ok`). PR **#25** (`phase-9-steps-7-10` → `phase-9-maintainability`) then merged as **4fcd587**, so steps
7–9 are on the phase branch with the review's fixes in. Steps 10–12 were built on `phase-9-steps-10-12`, stacked off that merge so
none of the work could appear in #25's diff as a deletion, and that branch merged as **9346916** (PR #26) with its own review's two
fixes in — so all thirteen steps are on `phase-9-maintainability`.

- **Step 7 — one library for documents (I3).** `persist::Library { dir, noun }` owns what a song, a bank and a rack had each
  written out: `path`, `list`, `bytes`, `load<T>`, `save<T>`, `delete`, `free_name`. `Library::SONGS`/`BANKS`/`RACKS` carry their
  own folder and the one word the errors say ("a **song** needs a name"), which is why the noun is a field and not a `match`.
  `main`'s `save_target`-then-free-name decision is one method, `save_name`. **Ruling:** the plan asked for `main`'s three
  `save_*_now` to become one. What the three share is that decision; what they do not share is which card field they refresh, what
  they stamp into the document and what they say ("saved rack", "saved bank", "saved a copy as"). Folding those would have meant
  abstracting the card's three name fields, which is a design change to `Banks`, not a move. Cost if wrong: a fourth document
  family still writes its own four bookkeeping lines, so the finding is paid down, not gone.
  **Ruling:** `Library::load<T>` does not compare versions, and `load_bank` uses it; `load_song` (upgrade) and `load_rack`
  (refuse a newer file) keep their own rules because they genuinely differ. Cost if wrong: three readers with three version rules
  is the drift this phase dislikes — but changing a bank's rule would change what a hand-written file does, which is a behaviour
  change this pure step may not make.
- **Step 8 — `logic()` reads as an outline (C4).** The 550-line frame is twelve calls in the order the frame depends on:
  `poll_rig`, `drain_transport`, `drain_keys`, `drain_clipboard`, `drain_pattern`, `drain_save`, `drain_songs_card`,
  `drain_settings`, `service_kits`, `poll_midi`, `keep_the_session`, `fill_mirrors`. They live in one `impl TakkaApp` block beside
  the trait impl, and no block moved across a boundary — the split is the plan's nine names plus three the code insisted on:
  `poll_rig` (the first line of the frame, which folding into `drain_transport` would have moved), `drain_save` (SAVE is not a
  pattern) and `keep_the_session` (the repaint clock and the autosave, between two mirrors). Cost if wrong: twelve names instead of
  nine, and the clipboard asks `text_edit_focused` once for itself rather than sharing the keys' answer — the same value, asked
  twice.
- **Step 9 — the panel stops naming the device kind (C2).** 9.1: the four `== DeviceKind::Acid` comparisons are `match` blocks, so
  a third machine fails to compile at the computer keys, the waiting MIDI notes, the seven dial slots and the step row. 9.2:
  `ui::face::{computer_keys, read_knobs, step_row}` hold those three questions and `draw_panel` calls them; it no longer compares a
  kind at all. Cost if wrong: the seam is a file of three functions rather than a trait, so a fourth face-level question would be
  added there without a compile error forcing it.
- **Step 10 — one enum per axis (I2).** `banks::Door` is gone: the strip beside the list is a `Kind`, the same enum the rows
  are, and its seven answers (`field_id`, `field_hint`, `save_label`, `copy_id`, `save_id`, `save_request`, `copy_request`)
  sit on `Kind` beside `tag` / `stem` / `row_id`. `Filter::door()` answers a `Kind`, and the two sites that used to match a
  second enum (`paint`'s field choice, `card_rects`' widths) match the one enum's four arms — the second deriving its save
  share from `copy_id()` rather than from a list of which kinds have a copy key. `Shortcut::tape_key()` is the accessor the
  plan asked for: the keyboard's three unwired keys name the `TapeKey` they press, `dispatch::not_wired`'s parallel match is
  now a one-line delegate to `TapeKey::notice`, and `tips::Control::for_door` takes a `Kind`.
  **Ruling — a demo keeps a strip, and it is the song's.** `Kind::Demo` answers the save questions with the song's answers
  (`Kind::Song | Kind::Demo` arms), and `Filter::Demos.door()` is `Kind::Demo` rather than the song. The alternative — a
  narrowed value type so the strip code never sees a demo — is the second enum this step deletes, and a second way to make
  the arms total was `Option` plus an unwrap at the paint site. Grouping `Demo` with `Song` keeps one enum, no `Option`, no
  unreachable arm, and every id, hint and label the card draws unchanged: the `DEMOS` chip has always drawn the song's strip
  (`song-name`, `song-save`, `song-save-copy`). Cost if wrong: seven matches carry a `Demo` arm grouped with `Song`, so a demo
  that one day grows a file of its own is seven deliberate edits rather than one compile error — and
  `a_demo_draws_the_song_s_strip_because_it_has_no_file_of_its_own` is the test that fails if one of them drifts.
  Tests first: `a_deck_shortcut_names_the_key_the_deck_draws` (ui/shortcuts.rs),
  `a_demo_draws_the_song_s_strip_because_it_has_no_file_of_its_own` and `every_chip_draws_the_strip_of_a_kind_it_lists`
  (ui/banks.rs). Mutation checks, each watched fail and then reverted: `SeekForward` answering `TapeKey::Back`;
  the `DEMOS` chip answering `Kind::Song`; `Kind::Demo.save_id()` answering `"demo-save"`.
- **Step 11 — the help card is generated (I6).** `help_sections()` no longer holds a copy of the map: the `MIDI` section's controller
  lines are `cc::mapping_lines(help::HELP_LINE_MAX)`, built from `mapped()` with a new `CcTarget::word()` giving each control the
  lowercase word the card prints ("cutoff", "env mod"). `mapping_lines` is kept, with this caller and no other, and its contract
  changed from one debug line per controller (`CC 74: Cutoff`) to the wrapped lines the card draws: `CC 20 waveform, 3 tuning,
  74 cutoff, 71 resonance, 76 env mod` then `75 decay, 5 accent, 7 volume, 72 tempo, 21 pattern, 73 swing`. The sections are owned
  data now (`Vec<String>` behind a `LazyLock`), because a generated line is not `'static`; `help_sections()` still returns one
  reference, so the painter, the height formula and the line count read the same value.
  **Ruling — the prose stays typed; only the map is generated.** The three lines above the controllers ("MIDI in…", the `F2` port
  line, the clock) are the card's words about things the map does not know, and generating them would mean inventing a catalogue
  for prose. Cost if wrong: a sentence about the port can still go stale — the numbers and their words cannot.
  **Ruling — the book's controller table stays hand-typed.** `20-reference.md` lists the same eleven pairings. It cannot be
  generated (the book has no page builder the code can call), and pinning eleven rows in `check.sh` would make a third hand-kept copy of
  the map — the thing this phase deletes. Recorded for the next audit rather than fixed here; the card, which is what the player
  reads in the app, is now the map.
  Tests: `the_card_draws_the_controller_lines_the_map_emits` (ui/help.rs) — mutation check: deleting `lines.extend(..)` failed it
  naming the absent line; `the_help_lines_hold_every_controller_once` (midi/cc.rs) — mutation check: dropping the
  wrapping's last line failed it on `75 decay must be named once`. A swapped number in `factory_cc` is no longer a defect the card
  can miss: by construction the card *is* the map, so both move together, which is the finding paid down rather than guarded.
  **The picture moved with it**: the section went from three hand-typed lines to two emitted ones, so
  `docs/guide/src/img/help-card.png` was retaken on a fresh `Xvfb :92 -screen 0 2000x1400x24` (`getdisplaygeometry` said
  `2000 1400` before the launch, `getwindowgeometry` said `1960x1340`), and its row and session log in `img/README.md` were updated
  in the same commit.
- **Step 12 — a failed save is a notice (I4, I5).** The session write's outcome is `PanelState::write_finished(written:
  `Result<(), String>, kit_written: bool)`: clean when the file and the kit both wrote, still dirty when the kit did not — and, on
  a failed write, `could not save: …` on the status line instead of the `eprintln!` a GUI player never sees, with `dirty` left as it
  was (a session that already matched its file stays clean; the review below corrected the wording that said otherwise).
  `save()` hands it `persist::save(..).map_err(|error| error.to_string())`; the song arm's second `eprintln!` is
  `self.notice(..)`; the silent `let _ = persist::save` in `write_song` is a `remembered` that the one "saved …" notice reports
  ("saved Acid 2, but the session file did not: …"), because a failure must not be overwritten by the success notice beside it.
  `load_song_now` reads the file once with a `match`, so the notice can no longer name a different cause than the one that fired.
  **Ruling — the decision lives on `PanelState`, not in `main`.** The plan asked for the test in `save_live.rs`, and it is
  there — but the decision had to move for it: `TakkaApp` needs a `Rig` (an open audio stream and MIDI), so no panel test can
  reach a failed write through `main`. The repo's own precedent is `ui::dispatch` — "it lives here rather than in `main` because
  the order is the behaviour, and `main` is a binary no test can call" — so the panel owns what a write's outcome means (dirty
  and the notice are panel state) and `main` hands the result in. Cost if wrong: `main` could stop calling `write_finished` and
  no test would see the wiring break; the failure path is three lines from the test, and the notice itself is pinned.
  Test first: `a_write_that_fails_says_so_and_leaves_the_session_dirty` (tests/save_live.rs). Mutation checks, each watched fail
  and reverted: the `Err` arm saying nothing (the notice assertion failed with `None`); the `Err` arm clearing `dirty` (the dirty
  assertion failed). The review below added a fourth case to the same test — a session that was already saved stays clean when a
  new write fails — with its own mutation check.
  **The book moved with it**: `12-songs-and-demos`' *Messages and the strip* now says a failed write says `could not save: …` and
  leaves the name as it was — amber if the session was unsaved, plain silk if not — and `check.sh` pins the words so the sentence
  cannot quietly leave.
- **The minors both branch reviews left open.** (1) The seven dead `assert_eq!(… .index(), index)` assertions: a position derived
  from `ALL` cannot fail that, so five are gone from loops that test something else (`knobs`, `switches`, `drum_panel`, `drums` ×2
  — each loop now iterates without an index) and two tests existed only for it and are deleted
  (`transport::the_cells_are_numbered_and_drawn_in_order`, `perform::the_controls_are_numbered_and_drawn_in_order`; the geometry
  tests beside them are the ones that say "drawn in order"). Three names lost "numbered" with the assertion. Every `index()` those
  assertions were the last reader of still has a caller — the `cell`/`key_cell` functions index the layout with it.
  (2) The last two hand-painted slabs are the theme's: the tempo stepper's keys are `theme::key_face(.., false, p)` and
  `theme::key_ring(.., false, p)`, and `paint_switch` is `theme::raised_face_in(.., LIST_CORNER, .., p)` — the palette-taking
  variant both reviews asked for, because the switch row wears the *device's* colours and `raised_face` paints the black face.
  `raised_face` is that body with `&BLACK`, so there is one. No pixel moved: the numbers were read off both sides (4.0 with the
  palette's `panel_raised` / `silkscreen_stroke` for the switch; 3.0, `key_face`, `silkscreen_stroke`, `1.5 * scale` and
  `led_accent` for the stepper), so no screenshot was retaken — nothing on the face changed.
  (3) The tips test's duplicate check could not fail — a repeated entry is a repeated variant, which does not compile — so it now
  pins what the generation cannot state: no two of the 67 controls wear one title. Mutation check: `Tuning`'s title set to
  `"ACCENT"` failed it with `"ACCENT" is two controls' title`. Its neighbour, "no two knobs share a control", was asking whether
  each knob's control appears once in `ALL`, which is the generation again; it compares knob pairs now, and the mutation check
  (`for_knob(Cutoff)` answering `Control::Tuning`) fails it.
- **The branch review of steps 7–9 has not been done yet.** `AGENTS.md` does not let a PR open without it, so the branch is pushed
  and no pull request is open until a reviewer that wrote none of it has read it.
- **The branch review of steps 7–9** (a subagent that wrote none of it; the whole `c940684..71538fb` diff against this plan and
  `AGENTS.md`). Verdict **Yes, with fixes**: two Important, four Minor, and it confirmed the two moves by reading them — every
  removed `persist.rs` line accounted for, the same error strings ("a song needs a name", "that is not a song name"), validation
  before any `create_dir_all`, `load_rack`'s io-error chain preserved, `SAVE_VERSION` still 14 with no test file touched, and
  `logic()`'s twelve calls in the old top-to-bottom order. What was done:
  - **Important — `ui/face.rs`'s doc block was mangled**: `step_row`'s summary sat over `computer_keys` and a sentence was cut in
    half. Fixed: each function has its own summary, and the severed sentence is whole again above `step_row`.
  - **Important — the save-landing rule was still answered twice.** `save_name`'s doc claimed three callers and the song's site
    still did the four lines inline. The song now goes through `save_name` too, with `as_copy` derived from the landed name (a free
    name is never one already taken), so the rule is one place and the claim is true.
  - **Minors fixed:** the duplicated comment blocks at both `face::` call sites; the inert `#[allow(too_many_arguments)]` deleted
    (seven parameters do not trip the lint, and the reviewer was right that an `allow` there would silence the eighth);
    `face.rs` now imports `sounding_step` and `Knob`/`Kind` from their own modules instead of through `ui::mod`'s private `use`s,
    so a cleanup of what looks like three dead imports cannot break a child module; `Library::path`'s doc says the name is not
    checked there, which is the one thing the new type otherwise looks like it owns.
  - **Recorded, not fixed:** `persist::bank_path`, `rack_path`, `free_bank_name` and `free_rack_name` are now one-line delegates
    whose only callers are `tests/persist.rs`; they are not dead `pub` (a test is a caller) and the byte pins must not move, so
    they stand, and the next audit can re-find them with this line to read. Two things the reviewers asked to have written down:
    step 9 touched no panel test because `*_live.rs` drives `draw_panel` and so covers the seam transitively; and nothing names
    the seam itself — "a drum device draws no step row and answers no computer keys" is covered only by the drum tests that happen
    to exercise it, which is a follow-up test, not a blocker.

### The branch review of steps 10–12

A subagent that wrote none of it read the whole `4fcd587..2d4b802` package against this plan, `AGENTS.md` and the review brief,
and looked at the retaken picture. Verdict **Yes, with fixes**: no Critical, two Minor, the rest report-only. It confirmed by
reading: the seven `Door` arms' strings are identical on `Kind`; the `DEMOS` chip still draws `song-name` / `song-save` /
`song-save-copy` / `SAVE`, because `Kind::Demo` answers as the song does and `copy_id()` gates both the copy key and the width;
the save share is the same number on every chip; `Shortcut::tape_key()` still fails to compile for a new shortcut; `mapping_lines`
has exactly one non-test caller; `help_sections()` has one value behind it; nothing in the diff is still silent; `tests/persist.rs`
and `SAVE_VERSION` are untouched; the audio path's only change is inside `#[cfg(test)]`; and the "pixel-identical" slab claims are
the same numbers on both sides (3.0 / `key_face` / `silkscreen_stroke` / `1.5 * scale` / `led_accent`; 4.0 / `panel_raised` /
`silkscreen_stroke`). It opened `help-card.png` and found the two generated lines verbatim, no tooltip, no notice, and the frame
consistent with an uncropped 1960 × 1340 grab.

What was done, in one commit on top:

- **Minor — the guide sentence overclaimed a failed save.** `write_finished`'s `Err` arm does not set `dirty`, so a session that
  already matched its file stays clean when a *new* write fails, and the page said the name "stays amber" always. Fixed by saying
  what the code does — the name is left as it was, amber if the session was unsaved and plain silk if not — in the page and in
  `write_finished`'s doc. `a_write_that_fails…` grew a fourth case for it; mutation check: setting `dirty = true` in the `Err`
  arm fails it with "a failed write does not unsave a session that was already saved". **Ruling:** `dirty` stays false there,
  because the file on disk is still the session's own and an amber lamp would point at a save with nothing to write. Cost if
  wrong: a player whose disk fails can read a plain-silk name beside the notice and wonder; the notice is the channel, and the
  lamp stays the file's truth.
- **Minor — the card's line budget was written twice.** `midi/cc.rs`'s test passed a literal `64` and asserted `<= 64` beside
  `help::HELP_LINE_MAX`. The width assertion is gone — the card's own test holds every emitted line to `HELP_LINE_MAX` — and the
  test keeps the half it uniquely owns (every mapping named once) on whole `", "` pieces rather than substrings, so `"3 tuning"`
  can no longer be satisfied by a line that printed `"13 tuning"`. Mutation check: dropping the wrapping's last line still fails
  it on `75 decay must be named once`.

Recorded, not fixed — each is pre-existing, report-only, or a decision this step does not own:

- **`CcTarget::word()` is one surface's spelling of a control's name** ("cutoff", "env mod"), beside the tips' `CUT OFF` /
  `ENV MOD` and the book's "Cut off". It is an exhaustive catalogue match and the card's prose is lowercase throughout, so this is
  one spelling per surface; unifying them would have to decide which case the card speaks in, which is a change to the face.
- **The book's controller table is still a third hand-kept copy** — ruled on above and confirmed correct today; `check.sh` pins
  none of it.
- **Three pre-existing messages still go only to the terminal**: `main`'s MIDI give-up, and `persist`'s two "ignoring unreadable
  save file" arms. That is rule 8's shape but not this step's arms, so the next audit should take them.
- **`help_line_count` and `help_content_height` have no production caller**: `paint_help` restates the height formula inline and
  the painted-inside-the-rect test is the backstop. Pre-existing; this branch only moved their bodies onto `help_sections()`.
- **`main`'s two new sentences are untested** for the same reason `write_finished`'s wiring is — `main` needs a `Rig`. The song
  arm's "could not save the song …" and `write_song`'s "saved X, but the session file did not: …" sit three lines from the tested
  seam and are covered by reading, not by a test.
- **The strip's ids are not pinned by a live click.** No `tests/` file mentions `song-save-copy`; "the ids are unchanged" is
  structural (the painter only draws through the accessors, and `Kind`'s tests pin the answers). Adequate for a move and stronger
  than before, which is why it stands.

### The phase review — the whole branch, against `main`

The last review before the phase lands: a subagent that wrote none of it read `148ce7b..f17dbae` (35 commits, 62 files,
+2103/−2565) against `AGENTS.md`, both phase documents and the three branch reviews' records, and then checked the **merged tree**
rather than the hunks. Verdict **Yes, with fixes**: one Important, five Minor, and a list of suspicions it closed so they are not
re-checked. It confirmed by reading: eleven `fn index` bodies and none returning a literal (`Drum`'s discriminant with its
audio-path reason); zero `TIPS[` in `rust/`; every `_ =>` on open input and no catalogue enum defaulted; no `== …DeviceKind` left;
one `RawInput {` in `tests/`, inside `common`; `SAVE_VERSION` still 14 with `tests/persist.rs` outside the diff; the audio path and
`tests/no_alloc.rs` untouched; the face refactors' numbers identical on both sides; `mapping_lines(64)` recomputed to the two lines
the picture and the README claim; and `write_finished`'s `Err` arm still not setting `dirty`, so the page's sentence holds.

What was done, in one commit:

- **Important — rule 10's own example was still live in a file step 9 rewrote.** `PanelState::knobs` was `[f32; 7]` and `[0.5; 7]`
  (`ui/mod.rs:58,219`) — the audit's M3, neither fixed nor recorded. It is `[f32; Knob::ALL.len()]` / `[0.5; Knob::ALL.len()]`
  now, with `use crate::knobs::Knob;`.
- **Minors fixed:** the severed comment in `draw_panel` (the same mangling the steps 7–9 review found in `face.rs`); the six
  "Appended, so no position moves" clauses in `tips.rs` — rule 4 calls that sentence a bug report, and there is no table left to
  move a position in — and `ALL`'s doc, which still said the order was the help card's; `help_sections()[2]` in the new card test,
  now a find by heading; `vec2(980.0, 670.0)` in `help_live.rs`, now `screen().size()`; and `Drum`'s binding test, which bound
  `ALL`'s order to the saved layout but never bound `index()` to `ALL`'s positions — the assertion the discriminant-based ruling
  actually rests on.
  **Ruling — the reviewer's own one-liner for that last fix would not have worked.** Iterating `ALL` cannot see a variant *missing*
  from `ALL`, so `all(|drum| *drum as usize < ALL.len())` is unfalsifiable. What is falsifiable is `index() == position` for every
  entry, which binds the two lists the ruling accepted; a voice outside `ALL` is bounded by `Step::hits` being a `u16` and by
  `the_sixteen_voices…` pinning `ALL`'s length. Cost if wrong: a seventeenth `Drum` variant appended to the enum and forgotten in
  `ALL` would still panic at `kit.voices[drum.index()]` with the suite green — a catalogue macro is the answer, and that is the next
  audit's.
- **Recorded, not fixed:** the audit's M4 (`#[must_use]` on three refusable `bool`s) and M5 (`ROOM_FOR_PORTS` and `980.0`
  restated) are still open; both live in files this phase did not touch, so fixing them would smuggle unrelated work into a phase
  branch. Also recorded: `Transport::byte()` in `device.rs` is the last `match` returning literal positions over a catalogue
  (`#[repr(u8)]` plus `ALL` in the same order — three lists for one fact, where `Drum` now has one), and `tests/rack.rs:519` still
  carries a dead `scheme.index()` assertion; both files sit outside this phase's diff.
