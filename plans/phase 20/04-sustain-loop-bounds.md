# Sustain loop bounds — independent of the playback region

## What is wrong today

`Region::clamped` (`acid-core/src/sampler.rs`) clamps `sustain.start`/`sustain.end` into `[region.start, region.end]` and
requires `start <= sustain.start < sustain.end <= end`. That makes a sustain loop that starts at the playback end and runs
to the end of the file either shrink to an empty span (and vanish) or clamp to the playback end, and the edit card's
`SNAP`/drag/time edits inherit the same clamp. The player wants the normal playback `start`/`end` and the sustain loop to be
independent: the sustain may begin at the playback end and continue to the end of the sample.

## Design

- `Region::clamped(len)` keeps the playback invariable `0 <= start < end <= len`, and clamps the optional sustain loop
  independently to the file: `0 <= sustain.start < sustain.end <= len`. A crossed pair still swaps; a pair clamped to an
  empty span is still dropped. A loop may lie outside the playback region, including starting at `region.end` and ending
  at `len`.
- Voice playback already wraps at `sustain.end` back to `sustain.start`; no audio-path change is needed.
- `TrimKey::Snap` bounds for the sustain handles use the file's bounds (`0..len`) rather than `region.start..region.end`.
- The edit card's `TIME` field and `-`/`+`/drag already clamp through `Region::clamped(len)`, so they inherit the relaxed
  bounds; `Handle::set` is unchanged.
- Book page 26 says the sustain loop is independent of playback start/end and can run to the end of the sample;
  `EAR_TESTING.md` adds a check; `check.sh` pins the sentence. The card's face does not change, so no screenshot retake.

## Tests

- `acid-core/tests/sampler.rs`: update `assert_region_invariants` to the file-bound sustain invariant; add a unit test that
  `Region { start: 100, end: 400, sustain: 400..1000 }.clamped(1000)` keeps `sustain: 400..1000`, and a sustain wholly
  beyond the file clamps to the file end.
- `acid-core/tests/voice_trim.rs`: a loop starting at `region.end` and ending at the file end, clamped through
  `Region::clamped`, renders the loop's tone long after the playback end rather than falling silent.
- `acid-app/tests/patch_library.rs`: `set_region`/`load_patch` round-trip a region with playback `0.2..0.8 s` and sustain
  `0.8..1.8 s` on a 2 s file, preserving the sustain loop; update the hand-edited-region invariant.
- `acid-app/tests/sampler_live.rs`: from the trim card, set `END` to 1.000 s, `SUS START` to 1.000 s and `SUS END` to
  1.900 s on a 2 s sample: each `TrimZone` keeps the playback start/end and independent sustain; the sustain loop starts at
  the playback end and runs to the sample end.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Non-goals

- No audio-path change, no new format field (`SavedRegion` already stores arbitrary seconds), no change to the card face.
- No change to how `LOOP` toggles or remembers its pair; no change to zone/range arithmetic.

## Progress

- **Complete.** `Region::clamped` clamps the optional sustain loop to the file (`0..len`) independently of the playback
  region; sustain start may equal/be past the playback end up to the file end. `TrimKey::Snap` sustain bounds use the file
  bounds. Tests RED→GREEN: `a_sustain_loop_can_start_at_the_playback_end_and_run_to_the_file_end` (acid-core sampler),
  `a_loop_starting_at_the_playback_end_sustains_to_the_file_end` (voice_trim),
  `a_sustain_loop_can_run_past_the_playback_end_to_the_sample_end` (patch_library),
  `a_sustain_loop_can_start_at_the_end_point_and_run_to_the_sample_end` (sampler_live); page 26/20, EAR_TESTING check 22
  and check.sh pins updated. Gates: cargo test/clippy/fmt green, `./docs/guide/check.sh` → `guide: ok`; face unchanged so
  `sampler-edit.png` not retaken.
