# Sampler root DETECT design

## Intent

The sampler already measures a root when a recording lands (`patch_library::land_one` calls
`pitch::root_of`), but the edit card only offers semitone `ROOT -` / `ROOT +` steppers. After a trim, or when the
import's automatic root landed on the wrong partial or note, the player has no way to ask the machine to measure the
zone again. A `DETECT` key on the edit card's `ROOT` row re-runs that measurement on the zone's current playback region
and writes the measured root into the draft.

Success is: clicking `DETECT` makes a wrong-rooted zone play at the measured pitch, with the key ranges re-laid from the
new root, still unsaved until `SAVE`; clicking it on a recording with no clear pitch leaves the root and the draft
untouched and says so on the status line.

## Goals

- Add `DETECT` to the sampler edit card beside `ROOT -` / `ROOT +`.
- Measure the selected zone's **current playback region** (the trimmed `start..end` the card's wave handles show), using
  the same estimator as import.
- On a measured pitch: set the draft zone's root to the measured frequency, mark the draft dirty, publish the recompiled
  draft, and notice the note/frequency.
- On no measured pitch (silence, short region, unpitched recording): leave the root and dirty state alone and notice
  `no pitch found in ZONE N; root unchanged`.
- Keep the existing import measurement unchanged.

## Non-goals

- No change to the estimator itself (`acid_core::analysis::dominant_hz` / `pitch::root_of` semantics for whole files).
- No change to the save format, the patch document, or the audio path.
- No detection in the sample browser; import keeps its automatic measurement.
- No new MIDI-learn target or shipped mapping template edit: the edit card's keys (`ROOT -/+`, `AUTO`, trim keys) are
  face-only actions, not performance targets, and `DETECT` follows them.

## Constraints

- All face text ASCII; key label exactly `DETECT`.
- A recording with no honest fundamental must not be silently rooted at C3 by the button (that fallback belongs to
  import, where a drum must still land as a patch).
- The measurement window is the zone's current playback region, clamped to the sample; the existing estimator's
  loudest-4096-sample-window-after-a-short-attack-skip applies to that region, and regions shorter than 4096 samples
  yield no pitch.
- One writer, gates green after every task: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo fmt --check`; guide task also runs `./docs/guide/check.sh`.
- Screenshots are taken only after checking with the player.

## Approaches

1. **DETECT key in the edit card, measuring the current playback region (chosen).** The edit card is where the root is
   shown and where a trim can be moved, so measuring the trimmed region matches what the player hears. Reuses
   `pitch::root_of` through a new region slice helper and the existing draft root-edit path.
2. **Detect in the sample browser preview.** Shows the detected note before `LOAD`, but cannot help an existing patch
   after a trim, and import already measures automatically. Rejected as the only placement.
3. **Re-measure the whole file.** Simpler, but ignores the trim the player just made; a recording with silence plus a
   note or a long tail would measure material outside the playback region. Rejected.

## Decided parts

- `pitch::root_of_region(samples, rate, region)` slices the clamped region and calls the existing `root_of`; no change
  to the whole-file import call.
- `patch_library::draft_detect_zone_root(draft, zone, rate)` compiles the draft once, measures the compiled zone's
  sample and region, and on `Some(hz)` writes the document root, marks `dirty`, updates the compiled zone root and
  re-lays key ranges in place (one shared layout helper with `build_zones`). On `None` it returns the compiled patch
  unchanged and leaves `draft.document` and `draft.dirty` untouched.
- `patch_library::detect_notice(zone, Option<hz>)` owns the notice wording so main and tests agree:
  `detected ZONE N root A3 220 Hz` / `no pitch found in ZONE N; root unchanged`.
- Panel: new `EditLayout::root_detect` rect in the root row after `root_plus`; a `DETECT` key using
  `tips::Control::RootDetect`; `EditAnswer::DetectZoneRoot { zone }` -> `device::Request::DetectZoneRoot { zone }`;
  `main` runs the draft detect, publishes the patch on a hit, mirrors the card dirty state, and notices.
- UI layout reserves a named width constant for the key and keeps the root readout wide enough to fit at 0.65x–1.6x.

## Left to the builder

- Exact key width constant / layout arithmetic and the fit assertions at 0.65x, 1x and 1.6x.
- The extra tests in `tests/patch_library.rs` and `tests/sampler_live.rs`, following existing harness helpers.
- Guide text updates and picture handling (ask the player before retaking the edit-card screenshot).
