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
- **No step is started.** The player asked for the review, the plan and the standard; the steps are for a session that has read them,
  and a refactor begun before the plan was read would be the thing this plan exists to prevent.
- **The standard is in `AGENTS.md`**, under *One list per fact — the maintainability rules*, twelve checkable rules each tied to the
  finding it comes from. That is where the next session looks, so the phase rests on it and not on this file being read.
- **No guide page moves and none should**: nothing here is a behaviour a player sees, so `./docs/guide/check.sh` is expected to stay
  `guide: ok` for every step. A step that moves a page is a finding.
- **Two claims in the audit were wrong and were corrected before this plan was written**, which is why every line here was checked:
  the reviewer's `ui/mod.rs` quotes needed the fully-qualified `crate::device::DeviceKind::Acid` to grep, and its `Drum::index` line
  numbers sit on the arm list rather than the function head. The findings stand; the pointers are now exact.
