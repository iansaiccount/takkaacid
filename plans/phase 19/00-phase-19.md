# Phase 19 — the patch editor

Phase 18 gave a zone a movable region and loop, but put it behind a `TRIM` row on the patch card — a flat list row beside the
factory sixteen, appearing only for whichever patch is playing. Editing a patch and picking a patch were two different jobs
wearing the same list, and only the time region was editable. Phase 19 gives the player one **edit card** per patch of their own:
a pencil on their patch rows opens it, and inside it are the patch name, the zone list, the zone editor (root, level, key-range
override and trim) and the add/remove-zone doors. The auto map stays the default; each split between neighbouring zones can be
overridden.

- [`01-the-patch-editor`](01-the-patch-editor.md) — **the design.** The pencil and the edit card, the zone editor, boundary
  overrides on the auto map, rename, the document's new optional field, and the tests that make it safe.
- [`02-the-patch-editor-plan`](02-the-patch-editor-plan.md) — the plan, with a `## Progress` ledger a later session resumes from.

**Why now.** Phase 18 finished the time half of "a zone is a region of a file"; the player's next complaint was the journey
itself ("Trim looking just like another existing patch") and the other half of phase 16's deferred zone editor. Doing both
before more sampler features gives the edit card one home for everything a patch of the player's owns.

**The shape of the round, in one paragraph.** The patch card becomes a picker again: your patches, `NEW PATCH FROM A SAMPLE`,
the factory sixteen — with a small pencil (drawn in egui shapes) at the right edge of every patch you own. The pencil picks
that patch and opens `EDIT <NAME>`, where the patch can be renamed, its zones listed/selected/added/removed, the selected
zone's root and level stepped, its key range shown and overridden (with `AUTO` to return to the geometric split), and its
region/loop trimmed on the same wave. The document gains one optional field per zone (`key_high`) for a split override; the
auto map and a no-gap partition remain the compile rule. `SAVE_VERSION` stays 22; factory patches have no pencil; a patch's
folder moves when it is renamed.

**What this phase is not.** It is not factory-patch editing — a factory is compiled-in code and a copy of one is still a later
`SAVE AS MY PATCH` round. It is not free-form ranges with gaps/overlaps: the map stays a partition, overrides move boundaries.
It is not sample processing, slicing, velocity layers, per-zone sends, shared samples, or a new import format. And it is not a
picture: the wave and the pencil are egui shapes, never glyphs or images.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
and `./docs/guide/check.sh`. A task ends with the gates green, its `## Progress` line current, and a commit; the branch is
reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
