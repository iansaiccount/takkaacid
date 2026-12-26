# Device-kind patch folders — design

## Intent and why

Custom sampler patches currently share one flat library at `<data>/patches/<PATCH>/`. The folder does not say which
kind of device a patch was made for, and a Sampler and a PolySampler using the same patch name share one folder, so an
edit, rename or delete on one affects both.

The player chose **device kind** (not a specific rack device): a patch belongs under the folder of the kind of device it
was created for, and a second device kind using it gets a copy in its own kind's folder.

## Goals

- Store custom patches at `<data>/patches/SAMPLER/<PATCH>/` and `<data>/patches/POLYSAMPLER/<PATCH>/`.
- Import and edit patches in the selected device kind's folder.
- When a device kind uses a custom patch that lives only in the other kind's folder, copy the whole patch folder into
  the using kind's folder first. The copy belongs to that kind and can be edited independently.
- Keep one patch-card list of custom patch names for the player: names from both kind folders, de-duplicated, with the
  current kind's copy preferred when both kinds have that name.
- Rename, edit and delete act on the selected kind's own copy only; deleting clears the patch name only from devices of
  that kind.
- Migrate old flat `<data>/patches/<PATCH>/` folders into the kind folders so no existing patch is lost.

## Non-goals

- Per-rack-device patch folders; same-kind devices share one kind folder.
- No `SAVE_VERSION` bump: the save files still store the bare patch name and the device kind already says which folder
  resolves it.
- No change to factory patches, the RE-PLAYER sound store, kits, vocoder, audio path, or the patch card's visual
  layout/screenshot.

## Design

- `DeviceKind` owns the patch folder name for the two kinds with `has_patch()` (`SAMPLER`, `POLYSAMPLER`). `persist`
  exposes `<data>/patches` as the root and the per-kind directory beside it.
- `patch_library` keeps its existing per-directory path functions; the kind directory is passed in. Add the cross-kind
  helpers: list the union of patch names, copy a missing patch from another patch folder into a kind folder, and
  resolve/preview with fallback to the other kind or a legacy flat folder.
- `main` selects the patch kind from the selected device:
  - import (`NEW PATCH FROM A SAMPLE`) writes under that kind;
  - picking a custom patch ensures a copy in that kind's folder before resolving/playing it;
  - pencil/edit opens a draft in that kind's folder after ensuring the copy;
  - rename updates only devices of that kind; delete targets only that kind's folder and clears only that kind's
    devices.
- `sampler_patches::fill_if_silent` / `republish_samplers` resolve each patch device against its own kind folder; a
  device whose wanted custom patch is only in the other kind's folder or the legacy root receives a copy first.
- Legacy migration: on startup, each old flat folder `<data>/patches/<PATCH>/` is copied into both patch-kind folders
  where absent and the flat folder removed; kind folders already containing a same-named patch are left alone.

## Tests

- Layout: import on a Sampler writes under `patches/SAMPLER/<PATCH>/`; import on a PolySampler writes under
  `patches/POLYSAMPLER/<PATCH>/`.
- Copy-on-second-kind: selecting/picking a custom patch on the other kind copies its folder (document and WAVs); later
  editing, renaming or deleting one kind's copy leaves the other kind's copy untouched.
- Listing: union names are de-duplicated and sorted; the current kind's copy wins.
- Migration: a legacy flat patch moves into both kind folders (or fills only the missing kind folder when one already
  has it) and the flat folder is gone; an existing same-named patch in a kind folder is not overwritten.
- Resolution/fill/rate reload: a device resolves its own kind's copy; missing cross-kind patch is copied before load.
- Guide: `02-install`, `20-reference`, `26-the-sampler`, and `check.sh` pins describe the kind folders and copy rule.
