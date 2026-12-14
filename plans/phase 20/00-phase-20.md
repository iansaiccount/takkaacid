# Phase 20 — draft editing, note preview, and the muted device

Phase 19 gave each patch of the player's one edit card, but every gesture in it wrote `patch.json` on the spot: there was no
undo and no explicit save. Three requests from the player follow from using it: hold a whole edit card as a draft with
`SAVE`/`CANCEL`; preview notes through the draft, either from the keyboard or from a typed note and a `PREVIEW` key; and
carry every device's mute state in a song.

- [`01-draft-editing-preview-and-mute`](01-draft-editing-preview-and-mute.md) — **the design.** The draft model, the
  save/cancel lifecycle, the preview note path, the mute field and its version bump.
- [`02-draft-editing-preview-and-mute-plan`](02-draft-editing-preview-and-mute-plan.md) — the plan, with a `## Progress`
  ledger a later session resumes from.
- [`03-patch-editor-feedback`](03-patch-editor-feedback.md) — **the follow-up round** from using the card: click safety inside
  the card, explicit handle selection and typed trim times, and a held NOTE/PREVIEW row.
- [`04-sustain-loop-bounds`](04-sustain-loop-bounds.md) — **the sustain-loop fix:** loop points are independent of the
  playback region and may start at its end and run to the end of the sample.
- [`05-mash`](05-mash.md) — **the MASH key:** one click in the edit card rolls a random start, end and sustain loop that
  always keeps a substantial span in the body so the sample still sounds.

**Why now.** The edit card is one place for everything a patch owns; writing the document per gesture makes an accidental
stepper or drag permanent and leaves no way to audition an edit before committing it. Previewing the draft closes that
loop, and a song that forgets which machines were muted reopens with a different mix than the player left.

**The shape of the round, in one paragraph.** `patch_library` gains a `PatchDraft`: an in-memory `SavedPatch` and
compiled `Arc<Patch>` over the existing folder, with every edit operation mutating the draft instead of the document, a
staged add-zone WAV, a deferred folder rename, and one `save_draft` that writes the document and moves the folder together.
`main` holds one open draft tied to its device; edit requests publish the compiled draft on that device so the keyboard and
a typed-note `PREVIEW` sound the unsaved edit; `SAVE` writes, `CANCEL` (and `CLOSE`/Escape/outside) discards, removes staged
WAVs and restores the saved patch. `SavedDevice` gains `muted: bool`, bumping `SAVE_VERSION` to 23 so a song, the session
and a rack document remember each machine's mute on load (a rack recall still starts every machine unmuted, which is the
pinned recall rule).

**What this phase is not.** It is not undo/redo, multiple named drafts, or saving a draft to a library. It is not free-form
patch key ranges, factory-patch editing, sample deletion on zone removal, or song-file rewriting on rename. It is not a
change to the audio path or the `ZONE`/range/trim arithmetic; it is not a new format or sample processing. It is not rack
recall remembering mute — the player asked for the song save, and rack recall's existing unmute rule stays.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
and `./docs/guide/check.sh` when the book moves. A task ends with the gates green, its `## Progress` line current, and a
commit; the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
