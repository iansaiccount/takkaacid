# Timeline tidy-up — design

Date: 2026-12-31

## Intent

The timeline view now arranges full songs, but its transport, navigation and automation readback still behave like a
first draft. This round makes timeline mode work the way the player expects a DAW arrangement view to work: scrub and
loop the song, follow the playhead, see where and when you are, see what automation is doing to the device in front of
you, and stop the transport the way Ableton's Arrangement view does.

## Goals

- **Stop once keeps the playhead; stop twice rewinds.** From `Playing` or `Paused`, `STOP` stops in place and `PLAY`
  resumes from there. A second `STOP` while already stopped seeks the SONG playhead to the loop start (`loop_in`) when
  `LOOP` is on, else to bar zero. Pattern source is unaffected: its next play always starts a bar. MIDI `STOP` uses the
  same helper so the deck key and a learned pad cannot disagree.
- **Selecting a timeline lane or clip selects that device on the panel.** Clicking a lane background or a clip block
  asks the rack to select the device (`device::Request::Select`), just as clicking its strip cell does. The device view's
  face then belongs to the track the player just selected in the timeline.
- **The device face shows automation while the song drives it.** `automation::shown_automation(rack)` resolves the
  same `device_overrides` / `strip_overrides` / `rack_overrides` the audio path uses at the current playhead (SONG) or
  clip envelope tick (PATTERN), only while the transport is playing. `main::fill_mirrors` mirrors it into
  `PanelState::automation`. The shared tone dials (`Knob::ALL` dials) show the automated value and paint an accent ring;
  `VOLUME` and `SHUFFLE` show the automated value too (with an `(automated)` hover suffix). A dial the song is driving
  ignores the hand (drawing into a scratch value) and never writes the manual base; an unautomated dial publishes its
  manual value as before. Automation still never writes the manual atomics, so stopping, saving and loading keep them.
- **Only offer automation targets a device can actually hear.** `DeviceKind` gains `has_tone_stage()` (`Acid`,
  `Sampler`, `PolySampler`, `Fm`, `Texzy`, `RePlayer`, `Chopper`); `AutomationTarget::catalogue` takes
  `Option<(usize, DeviceKind)>` and omits the six shared tone `Knob` targets for `Drums`, `Junior`, `Ceazy` and `Corgy`.
  The lane picker, the clip-envelope picker and the automation recorder all read that one catalogue. Timelines already
  saved with a dead tone lane are left alone by this round (sanitise remains kind-blind).
- **`FOLLOW` in the timeline header, `Ctrl+F`.** New `Request`-free view flag `timeline::View::follow` (default on).
  While `follow` is on and SONG is playing, when the playhead bar leaves the visible bar window the view pages so the
  playhead sits one bar in from the left (`scroll_bar = play_bar.saturating_sub(1)`). The header key is `FOLLOW`, lit when
  on, placed after `EDIT`; `Ctrl+F` toggles it and underlines the key while Ctrl is held.
- **`BAR` readout shows bar/total and time/total.** The readout box paints two lines: `BAR 12/64` and `0:42 / 3:10`
  (whole seconds, truncated). Total bars = `arrangement.end_bar()`, raised to `loop_out` when `LOOP` is on, min 1. Time
  comes from tempo: one bar is `240 / BPM` seconds (96 ticks/bar, 4/4). `ui::display::format_clock` and
  `ui::display::song_seconds` own the arithmetic.
- **Loop handles are visible and easy to grab.** The two loop markers in the bar ruler are drawn as full-ruler-height
  handles (`loop_handle_rect`, 10 design px wide), bright when `LOOP` is off and accent-coloured when on; the region
  between them is tinted dimly even when off. Dragging starts when the press is within 8 design px of either handle, and
  a drag sets the loop region (turning `LOOP` on as today). Tooltips and the guide say how to drag them.
- **The playhead marks the automation strip.** In the inline song-automation strip a vertical accent cursor is drawn at
  the playhead tick mapped onto the strip's `0..max_tick` axis (`auto_playhead_x`), and in the clip-envelope strip at the
  local bar tick when the envelope's bar is the playhead bar in SONG source. The main playhead line still crosses the
  ruler and lanes.

## Non-goals

- No save-file change and no `SAVE_VERSION` bump. `follow` is view state; automation values are derived, not saved.
- Automating `JUNIOR` / `CEAZY` / `CORGY`'s own patch dials or the drum machine's kit dials is not in this round;
  this round makes the catalogue stop offering the dead shared-tone targets to those kinds.
- Mixer strip/effect automation readback stays manual in this round; the face tone dials, `VOLUME` and `SHUFFLE` are the
  face controls this round shows.
- No change to the arrangement model, undo stacks, recording semantics, or the audio path's resolution rules.
- Pattern-source `STOP` behaviour and the natural end-of-song stop stay as they are.

## Approaches considered

- **Show automation by writing resolved values into the manual atomics.** Rejected: it destroys the manual base and
  breaks stopping/saving/loading. The panel derives a display value and keeps writing only the hand.
- **Double-stop via a timestamp/press counter on `PanelState`.** Rejected: transport lives on the rack; a stopped
  transport is already the second-press state, and a helper on `Rack` keeps the deck key and MIDI `STOP` identical.
- **A separate loop-point marker beside the loop region.** Rejected by the player: looping is the existing region, and
  `loop_in` when `LOOP` is on is the rewind point; dragging the handles sets it.

## Tests that make it safe

- Stop/rewind unit and integration tests over `transport::stop` (playing stop keeps tick; paused stop keeps tick; second
  stop rewinds to `loop_in` when LOOP on, else zero; clears `finished`; pattern source never seeks).
- Timeline live tests: lane and clip clicks emit `Select`; `FOLLOW` button + `Ctrl+F` + auto-paging when the playhead
  leaves the window; readout paints `BAR 01/…` and time/total; loop handles are painted and draggable from inside their
  width; loop handles/region visible with LOOP off.
- Automation tests: `shown_automation` matches the audio overrides for SONG and PATTERN and is empty when stopped;
  kind-aware catalogue omits tone dials for `Junior`, `Drums`, `Ceazy`, `Corgy` and keeps them for `Acid`; live face test
  proves an automated Cutoff dial ignores the drag while an unautomated Decay dial still publishes during SONG playback;
  automation strip and clip-envelope strip paint the playhead cursor at the expected x.
- Display tests for `song_seconds` / `format_clock`; guide pins and `./docs/guide/check.sh`; retaken `img/song.png`.
