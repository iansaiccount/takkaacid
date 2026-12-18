# 35.02 — Pattern performance capture

## What is wrong today

A `SONG` record pass refuses unless a lane or the `RACK` row is armed (`ARM A TRACK`), and the
pattern already selected when the pass starts is not written: only a later bank change creates a
linked launch. A performance of pattern selections therefore cannot be captured by pressing
`RECORD` and playing; the starting pattern is missing even when a track was armed.

## Design

- With `SONG` target on and playback source `SONG`, `RECORD` starts a pass with no track arm:
  note/auto arms stay optional and gate played notes/automation as before. `CLIP`-only passes still
  require a note arm.
- When the pass starts at bar `B`, every device whose mute is off writes its currently selected
  bank pattern as a linked clip on its lane at bar `B` and becomes an active launch. Muted devices
  write nothing.
- While recording, each active launch extends at each new bar line while its device is unmuted.
  Muting a device removes its active launch so later bars are silent; unmuting it writes its
  current selected pattern again at the next bar line (or current bar on a bar line). Pattern
  switches on unmuted devices write a launch at the next bar line, as before; switches on muted
  devices are remembered and written when the device becomes audible again.
- A song record pass starts without a track arm: `request_record` accepts `targets.song` in song
  source with no `armed_devices`, and `start_pass` does not abort for the same case. Passes whose
  first write is the initial pattern capture push one undo snapshot, so `UNDO REC` drops the take.

## Tests

- `tests/song_record.rs`: song-only pass with no note/auto arm starts and captures the current
  pattern at bar 0; a muted device writes nothing at start; unmuting mid-bar writes at the next
  bar; muting stops bar-line extension; unmuting later writes again; switching patterns while
  unmuted still launches at the next bar; existing loop/Replace and note tests stay green.
- Existing refusal test updated: song source with no arms now arms a pass; clip-only with no arms
  still refuses `ARM A TRACK`.

## Tasks

1. Update `record.rs` request/start conditions and initial capture; add `last_song_muted` tracking,
   bar-line mute handling and unmute capture; update tests and guide page 30/check.sh pin. Commit.

## Non-goals

- No per-pattern mute; mute is the device's existing `M`/mute state.
- No note/automation recording semantics change, no new save fields, no new screenshots.

## Progress

- [x] Task 1: pattern performance capture — done. `SONG` passes start with no track arm; `start_pass` captures every unmuted device's selected pattern as a linked clip at the pass-start bar, with one undo snapshot; bar-line extension skips muted devices; unmuting or switching writes the next bar (or current bar on a bar line) while muted switches are remembered. Tests: `song_record_requires_song_source_and_captures_the_current_pattern_without_arms`, `muted_track_is_skipped_at_pass_start_and_written_when_unmuted`, `song_performance_capture_extends_switches_and_honours_mute`; updated `replace_clears_a_bar_lazily_and_leaves_bars_without_events_alone` and held-note expectations; full gates green.
- Branch review finding fixed: an eager mid-bar switch launch at the next bar survived a mute before that bar. `SongLaunch` now marks eager future placements, and muting clears the future bar before the pass writes at the bar line. Test added: `muting_cancels_an_eager_switch_launch_and_remembers_muted_switches` (also covers switching patterns while muted).
