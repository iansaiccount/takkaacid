# Editor normalise, raw import and sample folders — design

## Intent and why

The phase-50 round put the `STD`/`MAX` normalise choice in the sample browser, so importing a file normalised it before
the player ever reached the sample editor, and importing the same external file repeatedly piled up `-2`/`-3` copies in
the stores. The player wants a simpler journey:

- importing brings the file in **raw**, once, with no normalisation and without duplicating audio already stored;
- the sample editor opens automatically after the import, and after `+ ADD A ZONE` returns to the card;
- normalisation is an explicit action **in the sample editor**, rewriting the stored WAV in place and never creating a
  copy;
- each instrument's samples live in one folder, like the vocoder's store: sampler/polysampler patches stay
  `<data>/patches/<PATCH>/`, and each RE-PLAYER sample gets `<data>/sounds/<SAMPLE>/<SAMPLE>.wav`.

The player approved this layout choice (option 1: one folder per instrument bundle, vocoder left flat).

## Goals

- Remove normalisation from every import path. `import_sample`, `add_zone`, `draft_stage_zone` and `import_sound` store
  the decoded sample raw (still shaped/resampled/capped as before: samplers keep the ten-second slice, RE-PLAYER keeps the
  whole file).
- Dedupe import writes: identical audio already in the instrument's folder is reused in place, not copied beside a new
  suffix. A source file already inside the patch folder is reused by its own name. The samplers' existing free-name rule
  (`name-2.wav`, `name-3.wav`) still applies to genuinely different audio under the same stem; the RE-PLAYER uses
  `sounds/name-2/name-2.wav` and so on.
- RE-PLAYER store layout becomes `<data>/sounds/<NAME>/<NAME>.wav`; an old flat `<data>/sounds/<NAME>.wav` is migrated
  into its folder on load/import (rename, no copy). `vocoder/` stays flat and unchanged.
- Sample editors open after load: `NEW PATCH FROM A SAMPLE` lands on the new patch's `EDIT <NAME>` draft card; `+ ADD A
  ZONE` returns to the edit card; RE-PLAYER `LOAD` reopens the `SAMPLE` card.
- Normalisation is an explicit action in both editors: two keys, `NORM STD` and `NORM MAX`, apply that mode to the
  selected zone's stored WAV (samplers, ten-second slice) or the whole stored sound (RE-PLAYER) **in place**, rewriting the
  same file path atomically, with no extra WAV and no renaming. The sample browser loses its `NORM` key and its
  `Browser::normalise`/`Rows::normalise` fields; `SampleDoor::offers_normalise` is removed.
- The explicit action uses the existing `normalise` module (`Standard` = peak to `0.89`; `Max` = peak, then RMS target
  `0.25` under the same `0.89` lookahead ceiling, already-loud unchanged). No algorithm change.
- Guide prose, tooltips, `check.sh` pins, and the `sampler-edit.png` screenshot (new keys) are updated. The vocoder sample
  browser screenshot is unchanged.

## Non-goals

- No normalising at import, no import-time mode selector, no vocoder normalise action.
- No migration that deletes existing duplicate files; old flat RE-PLAYER sounds are renamed into folders on first load,
  and old duplicate `-2`/`-3` files are left where they are.
- No change to pitch measurement, loop/one-shot region selection, the ten-second sampler cap, or the RE-PLAYER decode.
- No save-version change for `Normalise` (not saved); the on-disk path change for RE-PLAYER sounds is a file-layout fact
  only, and `SavedRePlayer.sample` keeps storing the name.
- No undo for an in-place normalise: like `DELETE PATCH`, it is an immediate file write done only on an explicit click.
  Sampler draft `CANCEL` restores the document's edits but the normalised WAV stays normalised on disk; the draft's saved
  baseline is recompiled after the write so the device is consistent.

## Constraints

- One normalise implementation: `normalise::apply`, called by both `patch_library::draft_normalise_zone` and
  `persist::normalise_sound`. One store-path rule per store (`sound_path` is `<sounds>/<name>/<name>.wav`; every caller
  goes through it).
- Save contract untouched: `SAVE_VERSION` stays `46`; `SavedRePlayer.sample` still stores the bare name.
- Audio path untouched: normalise runs on the UI thread from a card key; no lock/allocation on the audio callback.
- No `_` arms or `==` on catalogue enums; no font glyphs; existing `egui::Id`s unchanged/new keys get new ids; existing
  tests/harness reused.
- Gates after every Rust task: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide moves. Kill any `takka-acid`/`Xvfb` launched.

## Approaches considered

- **Keep browser normalise and add a separate post-import normalise**: rejected — two normalise controls and a normalised
  import still make the `-2` duplicate pile-up and contradict "normalise in place".
- **Stage a new WAV for a manual normalise so CANCEL can restore raw**: rejected by the player — normalise in place, no
  copy; the write is an explicit immediate action like `DELETE PATCH`.
- **One folder per device kind (`replayer/`, `sampler/`, `vocoder/`) or per rack device**: rejected in favour of option 1
  (one folder per instrument bundle), matching `patches/<PATCH>/` and `kits/<KIT>/`.

## Design

### Storage and import

- `patch_library`: `shape` no longer calls `normalise::apply`; it still caps at `MAX_SECONDS`, derives the loop/one-shot
  region, and refuses an empty/zero-peak slice as before. `import_sample`, `add_zone`, `draft_stage_zone` lose their
  normalise parameter; the `*_with` import variants are removed.
- Sampler file landing (`land_one`): encode the raw shaped samples to WAV bytes; if `from` is already a `.wav` inside the
  patch folder and fits the ten-second cap, reuse its own file name and do not write. Otherwise scan `stem.wav`,
  `stem-2.wav`, …: if an existing file's bytes equal the encoded bytes, reuse that name (no write); at the first free
  name write the bytes atomically and report `created = true`. `land_one` returns `(zone, created)`; only
  `draft_stage_zone` adds newly created files to `draft.staged`, so cancelling never deletes a reused pre-existing file.
- RE-PLAYER store (`persist`): `sound_path(data_dir, name)` is `<data>/sounds/<name>/<name>.wav`; add
  `sound_folder(data_dir, name) -> Option<PathBuf>`. `import_sound(source, wanted, rate, data_dir)` decodes raw whole,
  encodes raw; if `source` is already the stored path (new or legacy flat) reuse/migrate and return its name without
  writing; otherwise scan `name`, `name-2`, …: reuse a candidate whose stored WAV bytes equal the encoded bytes, or write
  the first free candidate folder + WAV atomically. `load_sound` lazily migrates a legacy flat
  `<data>/sounds/<name>.wav` with `create_dir_all` + rename to the folder path before decoding; a missing path is still
  `Read`, an undecodable file `Decode`. `fill_replayer_samples`/`republish_replayer_samples` continue to use `load_sound`.
- Explicit normalise functions:
  - `patch_library::draft_normalise_zone(draft, zone, rate, normalise) -> Result<Arc<Patch>, ImportError>`: read the
    selected zone's stored WAV at `folder/<source>`, apply `normalise::apply` to the whole kept slice, write
    `wav::encode` back to the same path atomically (`persist::write_atomic` made `pub(crate)`), recompile the working
    document and return it. A silent/zero-peak WAV returns new `ImportError::Silent` (`holds no sound to normalise`).
    Add `patch_library::draft_original(draft, rate) -> Arc<Patch>` compiling `draft.saved` against the current folder so
    `main` can refresh `slot.original` after the in-place write.
  - `persist::normalise_sound(name, rate, data_dir, normalise) -> Result<Arc<[f32]>, SoundError>`: load the stored sound
    through `load_sound` (migrating a legacy flat file), apply `normalise::apply` (false -> `SoundError::Empty`), write
    the encoded WAV back to the same `sound_path` atomically, return the new samples. No new path/name.

### Editors and actions

- After a sampler import, `main::import_sample_from` calls `self.open_patch_draft(&done.name)` after `land_import`, so
  the draft `EDIT <NAME>` card opens immediately. After `stage_draft_zone_from`, `main` calls
  `self.panel.open_edit_card(&name)` after saving the slot so `+ ADD A ZONE` returns to the card. After
  `replayer_panel::land_replayer_sample`, `panel.replayer_card = true` so the `SAMPLE` card reappears.
- Sampler edit card: `TrimKey` gains `NormaliseStd` and `NormaliseMax` appended before `Close` (labels `NORM STD`,
  `NORM MAX`; tips `NormaliseStd`/`NormaliseMax`), and `EditAnswer::Normalise { zone: u8, normalise: Normalise }` is
  emitted for the selected zone. `egui` ids are `sampler-edit-key-normalise-std` and `sampler-edit-key-normalise-max`
  (the existing key id scheme). `device::Request::NormaliseZone { zone, normalise }` reaches `main`, which runs
  `draft_normalise_zone`, sets the device patch, refreshes `slot.original = draft_original(...)`, marks `panel.dirty`,
  mirrors the card and notices `normalised ZONE n (STD|MAX)`; an error notices `<name> <error>` and leaves the patch.
- RE-PLAYER sample card: `SampleCardLayout` gains `normalise_std` and `normalise_max` rects in the bottom row beside
  `LOAD` and `CLOSE` (four keys: `LOAD`, `NORM STD`, `NORM MAX`, `CLOSE`; ids `replayer-normalise-std` /
  `replayer-normalise-max`; no answer when no sample is loaded). `SampleCardAnswer::Normalise(Normalise)` becomes
  `device::Request::NormaliseRePlayerSample { device, normalise }`; `main` calls new
  `replayer_panel::normalise_replayer_sample(panel, shared, rate, normalise, data_dir)` -> `persist::normalise_sound`,
  republishes the same name with the new samples (duration unchanged, `START` kept/clamped), marks `panel.dirty` and
  notices `normalised <name> (STD|MAX)`; an error leaves the old sound and notices it.
- `sample_browser.rs` reverts to its pre-normalise footer: no `NORM` key, no `Browser::normalise`, no `Rows::normalise`;
  `main::apply_sample_door` passes no mode, `replayer_panel::land_replayer_sample` and `persist::import_sound_with`/
  `patch_library::*_with` disappear. `ui::open_replayer_sample` still opens the browser from the card's `LOAD`; the
  landing reopens the card.
- `normalise::Normalise` stays `Standard`/`Max` with `label()`; the browser's cycle `next` is removed (no cycling key).
- Tips: add `tips::Control::NormaliseStd` / `NormaliseMax` shared by both cards; no browser tip existed.

## Tests that make it safe

- Import is raw: `patch_library`/`persist` tests import a quiet high-crest file and assert the stored samples keep their
  original amplitude (no peak-0.89 lift); `_with` imports absent; existing region/cap behaviour unchanged.
- Dedupe and folders: importing the same external bytes twice reuses one file/name and returns the existing name; two
  different files with the same stem land at `-2`; a source already inside the patch folder/stored folder is reused in
  place; replayer paths are `<sounds>/<name>/<name>.wav`; old flat `<sounds>/<name>.wav` loads by migrating into the
  folder without duplicating; `draft_stage_zone` cancels only files it created.
- In-place normalise: sampler `draft_normalise_zone` with `Standard` and `Max` rewrites the same file path (no new WAV),
  peak `<= 0.89`, `Max` RMS louder than `Standard`, `draft_original` sees the new sample, silent file returns `Silent`;
  replayer `normalise_sound` rewrites the same `<name>/<name>.wav`, updates the shared sound and keeps the name; a
  second normalise is not blocked and never creates a copy.
- UI journey: browser has no `NORM` key for any door and the vocoder footer is unchanged; sampler edit card paints
  `NORM STD`/`NORM MAX`, clicking each sends `Request::NormaliseZone` for the selected zone and a `panel.dirty` after
  main handling (or the request path is pinned in live tests); `+ ADD A ZONE` returns to the edit card; RE-PLAYER
  `land_replayer_sample` sets `replayer_card = true`, the card's `NORM STD`/`NORM MAX` keys send
  `Request::NormaliseRePlayerSample` only with a sample, and `normalise_replayer_sample` makes `Max` louder with the same
  stored path.
- Guide pins: `NORM STD`/`NORM MAX` in the edit sections, import raw/no copy/dedupe, RE-PLAYER folder path, browser has
  no normalise key; `sampler-edit.png` retaken and its img README row updated.
