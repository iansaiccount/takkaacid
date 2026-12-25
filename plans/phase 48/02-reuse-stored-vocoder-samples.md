# Reuse vocoder samples already in the store

## What is wrong today

Selecting a modulator sample from the vocoder's own folder (`<data>/vocoder`) goes through
`persist::store_vocoder_sample`, which always copies the file into the same folder under a free name. Choosing
`Vowel.wav` from the store therefore writes `Vowel (2).wav` (then `Vowel (3).wav`, and so on) every time, filling
the store with duplicate copies of the same sample.

The copy exists so a document's saved sample name can resolve inside the data directory without pointing at a
player's arbitrary folder. A file that is already a stored sample needs no such copy.

## Design

- `persist::store_vocoder_sample` returns the existing stored name without reading or writing when `source` is
  already the store file `vocoder_sample_path(data_dir, stem)` for its own file stem and that file exists. This
  makes selecting any stored `<name>.wav` reuse it in place; both `VOCODER` and `ROBOT` slots get the behaviour
  because `main::land_vocoder_sample` already calls this one function.
- A source outside the store (such as Downloads) still copies under a free name, unchanged.
- A non-`.wav` file manually dropped into the store still copies to `<stem>.wav` (the name `vocoder_sample_path`
  resolves), because the store's saved-name contract is `<data>/vocoder/<name>.wav`.

## Tests

- `tests/persist.rs`: selecting a file already stored in `<data>/vocoder` returns its existing name and leaves
  the folder's file list unchanged (no `(2)` duplicate); a file from outside the store still copies beside a
  taken name (existing test covers that; keep it).
- `tests/vocoder_live.rs`/`tests/robot_live.rs` are unchanged: the landing seam is still decode -> store -> set.

## Tasks

1. Add failing persist test, then implement the reuse check in `persist.rs`; update doc comment.
2. Update `docs/guide/src/33-the-vocoder.md` and `34-the-robot-voice.md` so the copy wording says a file already in
   the store is reused rather than copied.
3. Run gates, fresh-context review, record Progress and commit.

## Non-goals

- No change to the sample browser, the stored name format, the save-file field/version, or MIDI.
- No deduplication sweep of copies already on disk.

## Progress

- [x] Task 1 — reuse existing stored sample. Added `stored_vocoder_sample_name` + early return in `persist::store_vocoder_sample`; test `a_sample_already_in_the_vocoder_store_is_reused_not_copied` in `tests/persist.rs` proves selecting `<data>/vocoder/Phrase.wav` keeps its name and file list, while an outside source still copies to `Phrase (2)`.
- [x] Task 2 — guide wording. Updated `33-the-vocoder.md` and `34-the-robot-voice.md` to state a file already in the vocoder sample store is reused in place, and pinned that fact in `docs/guide/check.sh`.
- [x] Task 3 — gates, review and commit. Gates green: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). Fresh-context read-only reviewer (`deepseek/deepseek-v4-pro:high`) verdict **OK, no blocking or should-fix findings**; it raised two optional P2 coverage notes (canonical/relative path branch and non-`.wav`-in-store copy branch). Both were acted on by extending `a_sample_already_in_the_vocoder_store_is_reused_not_copied` with a `..`-detour path reuse assertion and a `Voice.mp3`-in-store copy-to-`Voice.wav` assertion. Re-ran gates green. Branch ready to merge via PR.
