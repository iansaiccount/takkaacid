# Phase 42 — drum MIDI note docs, `Shift+Tab`, and a hard main-protection rule

Three small changes, one branch, one PR. No audio change, no save-file change, no drum-code change.

## Round list

1. **Never push directly to `main`** — a hard rule added to `AGENTS.md`, landed first.
2. **`Shift+Tab` swaps device/mix view** — the console's keyboard key moves from `Tab` to `Shift+Tab`; plain `Tab` is freed.
3. **Document the drum machine's MIDI note map** — the guide currently claims a drum machine "takes no notes" and that "MIDI pads … are a later round", which contradicts the code (which has mapped GM-percussion notes to the sixteen voices all along). Fix the prose and add the table.

## Task 1 — the main-protection rule

**Files:** `AGENTS.md`

Add to the `## Review at the pull request` section, as its first bullet: a change reaches `main` only through a pull request — never by a direct push, even when a ruleset's bypass list would allow it. Wording in the repo's own voice:

> - **Every change reaches `main` through a pull request — never a direct push.** The ruleset's bypass list lets the owner push straight to `main`; that is a trap, not a licence. If a push would be rejected, the branch is on the wrong path; open a PR and let the review flow do its work.

## Task 2 — `Shift+Tab` for the console

**Files:** `rust/crates/acid-app/src/ui/dispatch.rs` (claim + handler + comments + the two tests), `docs/guide/src/{20-reference,15-keyboard,24-the-mixer,25-the-effects}.md`

- `dispatch.rs:84` `if matches!(key, Key::Tab) {` → `if matches!(key, Key::Tab) && shift {`; `dispatch.rs:275` `if matches!(press.key, Key::Tab) {` → `if matches!(press.key, Key::Tab) && press.shift {`; update the two comments.
- Tests: `tab_swaps_…` and `tab_is_a_panel_key_…` use `shift: true`; add one assertion that plain `Tab` is **not** a panel key.
- Guide: every `` `Tab` `` that means the console becomes `` `Shift+Tab` `` (grep `docs/guide/src` for `Tab`). `Shift+M` is untouched.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`.

## Task 3 — document the drum MIDI note map

**Files:** `docs/guide/src/22-the-drum-machine.md`, `docs/guide/src/14-midi.md`, `docs/guide/check.sh`

The sixteen voices map to **General MIDI percussion** note numbers, in grid order (this is `Drum::midi_note()`, unchanged this round — the docs catch up to it):

| Voice | Note | | Voice | Note |
|---|---|---|---|---|
| `KICK` | 36 | | `HTOM` | 50 |
| `SNR` | 38 | | `CRS` | 49 |
| `RIM` | 37 | | `RDE` | 51 |
| `CLAP` | 39 | | `CWB` | 56 |
| `CHH` | 42 | | `LCO` | 63 |
| `OHH` | 46 | | `HCO` | 62 |
| `LOT` | 45 | | `CLV` | 75 |
| `MID` | 47 | | `SHK` | 82 |

- In `22-the-drum-machine.md`, replace the "**No notes.** … a MIDI note on its channel is silent … MIDI pads and fixed-voice targets are a later round" bullet with a correct one: a MIDI note on the device's channel strikes the voice at that General MIDI percussion note number, and add the table (in grid order, one row per voice). Reference it from the `### What is not here` section's replacement.
- In `14-midi.md`, replace "**A drum machine takes no notes from a keyboard this phase** — … a note arriving there changes nothing …" with the correct sentence and a cross-reference to the drum page's table.
- In `check.sh`: the `gone` facts that pin the old "no notes" / "MIDI pads … later round" wording must be reconciled with the new prose, and a new fact should pin that the guide says the drums are GM-mapped (e.g. the table header or "General MIDI"). Read `check.sh` first; `./docs/guide/check.sh` must stay green.

## Review focus

- Plain `Tab` is genuinely free (the test pins it), and every guide `Tab`-as-console moved to `Shift+Tab`.
- The guide no longer says drums take no notes anywhere; the table's sixteen note numbers match `drums.rs` exactly.
- The AGENTS rule is in the PR section and is the branch's first commit.

## Non-goals

- No drum-code change (the GM mapping stays as it is).
- No change to `Shift+M` or any other shortcut; no `SAVE_VERSION` move.

## Progress

- **Task 2** — `Shift+Tab` replaces `Tab` as the console key: `is_panel_key_at`, the press handler, the comments and the two dispatch tests; plain `Tab` is pinned free by `tab_is_a_panel_key_and_a_held_one_does_not_repeat`, and the held-event test now sends `Modifiers::SHIFT` so it still exercises the repeat rule. Guide pages 15/20/24/25 updated, `Shift+Tab` pinned in `check.sh`, and the help card / `MIX` tip text in `ui/help.rs` and `ui/tips.rs` updated so the panel no longer names `Tab`. `sticky_learn_live.rs`'s face-switch press moved to `shift: true`. All gates green.
- **Task 3** — the drum machine's MIDI note map. Page 22's `What is not here` lost the "**No notes.** … a MIDI note on its channel
  is silent … MIDI pads and fixed-voice targets are a later round" bullet for "**No notes from the keyboard.**", and a new
  `## The MIDI note map` section before it states the sixteen voices are General MIDI percussion numbers in the grid's own
  4×4 order (`KICK` 36 … `SHK` 82); a note strikes the voice and never writes a step. Page 14's "takes no notes from a keyboard
  this phase" paragraph now says incoming notes map to the sixteen voices on their GM numbers and links
  `22-the-drum-machine.md#the-midi-note-map`. Wording choice: the table is the 4×4 grid layout with the note beside the
  voice rather than the plan's 2-pair Voice|Note table, so it reads row-for-row against the grid table above. Two pages
  outside the plan's file list carried the same claim and were brought along: page 20's "the machine takes no notes this
  round" and the README's "a MIDI note on its channel is silent". `check.sh` gained `General MIDI percussion` in the positive
  list, three `gone` guards for the retired wording (`takes no notes`, `a MIDI note on its channel is silent`, `MIDI pads and
  fixed-voice targets are a later round` — the old guard watched a wording the book never printed), and a loop pinning every
  one of the sixteen table rows on page 22. `./docs/guide/check.sh` green.

- **Task 1** — the PR-only rule is the first entry of `## Review at the pull request` in `AGENTS.md` (commit `a36f9ec`): every change reaches `main` through a pull request, never a direct push, even where the ruleset's bypass list would allow it.

- **Branch review** (fresh `reviewer`, `deepseek-v4-pro:high`, on `phase-42-polish` vs `origin/main`): verdict "needs fixes" with one should-fix — the new drum prose said a MIDI note "never writes a step", but `record.rs`'s note-armed record pass does write a drum step (`pattern.steps[cell].hit(drum, accent)`), so "never" contradicted the panel. Fixed in commit `5214db7`: page 22 and the README now say a note "strikes a voice … but does not edit the grid on its own (a note-armed record pass writes the step)". Everything else — plain `Tab` freed and pinned, the sixteen GM numbers matching `drums.rs` exactly, the retired "no notes" wording gone — the reviewer confirmed clean. `./docs/guide/check.sh` re-green.
