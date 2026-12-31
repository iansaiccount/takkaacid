# Factory patch edit and export — design

Date: 2026-12-31
Status: approved in conversation

## Intent

The player wants to inspect and tweak any patch, including a factory patch, and keep the result in their own custom
bank. Factory patches are code and must stay immutable; editing one therefore opens an unsaved copy in `Your Patches`,
with the player able to name it before `SAVE` puts it in the bank.

## Behaviour

- Every sampler patch row, factory and user, carries the pencil. Clicking a user row's pencil opens the existing edit
  card on that patch unchanged. Clicking a factory row's pencil asks `main` to export a copy.
- The export writes the factory patch's zones, samples, roots, levels, loop flags, explicit key splits and launch tone
  into a temporary draft under `<data>/patches/<KIND>/.drafts/<FACTORY NAME>/` (ignored by `list_patches` and
  `list_all_patches`). The suggested name is the first free `NAME (2)`, `NAME (3)`, ... that does not collide with a
  factory name or an existing user folder.
- The edit card opens on that draft with `dirty = true` and the rename field focused, filled with the suggested name.
  The player can type their own name and press Enter/click away to commit it, then adjust the copy's zones/trim/root/
  level/normalise and press `SAVE`. `RENAME` also remains available while the copy is drafted.
- `SAVE` moves the draft folder from `.drafts/` into `<data>/patches/<KIND>/<NAME>/`, writes `patch.json`, sets the
  device's wanted patch to the saved name and refreshes the `Your Patches` bank. `CANCEL` removes the temporary
  folder, restores the factory patch and its wanted name, and leaves nothing in `Your Patches`.
- A pending copy starts unnamed in the bank (it is not listed until `SAVE`). A factory name cannot be used for a copy;
  `fold_rename`'s existing factory-name refusal stays the guard.
- `DELETE PATCH` on a pending copy discards the draft (same as `CANCEL`), never tries to delete a banked folder.
- The factory patches themselves are never written, and no save-format field changes.

## Approaches considered

- **Save the copy immediately under an auto name** (rejected): it appears in `Your Patches` before the player names it,
  and cancel leaves a leftover or surprises the bank.
- **Temporary staging folder under `.drafts/`, land on SAVE** (chosen): preserves the existing draft/edit model and
  `save_draft`, keeps the bank clean until SAVE, and allows `RENAME` before the first write.

## Interfaces (builder details)

- `PatchDraft` gains `pub pending: bool`; `draft_discard` removes the whole folder when pending, otherwise only staged
  files; `save_draft` calls `land_document` when `pending` (moving `.drafts/<name>` to `<dir>/<name>`) and clears
  pending.
- `patch_library::open_factory_draft(dir: &Path, factory: &str, rate: f32) -> Result<PatchDraft, ImportError>`
  writes the temporary folder and WAV copies (`<pool-name>.wav` per unique pool entry) from `sampler_patches::POOL`,
  builds `SavedPatch` with `key_high` overrides preserving every factory zone range, and returns the pending draft.
- `sampler_patches::spec(name)` / `pool_entry(name)` are the one lookups used to build the copy.
- `main`: `Request::EditPatch(factory)` forks then opens the edit card; `DraftSlot` remembers the restore name (factory
  name for a pending copy, saved copy name after SAVE) so `CANCEL` restores the right device patch and wanted name;
  `save_patch_draft` skips `land_rename` while the draft was pending and refreshes the card; `DeletePatch` discards a
  pending draft instead of deleting a folder.
- `sampler_panel`: editable predicate is true on all sampler card rows; `EditState` gains a constructor/path for a
  factory copy that opens the rename field focused; `SamplerEdit` tip text says factory patches are copied to
  `Your Patches` first and can be renamed before `SAVE`.
