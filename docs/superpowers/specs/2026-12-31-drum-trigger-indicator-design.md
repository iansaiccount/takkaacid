# Drum trigger row indicator — design

**Intent.** When a drum sound fires — from the pattern, `HIT`/`h`, or a linked MIDI pad — the grid gives
no visual sign of which row triggered. The panel shows only the selected row's static band/label and the
column playhead.

**Root cause.** `DrumMachine::hit` records nothing about what fired; `SharedState` carries only the
audition request, not a hit report; the drum face has no transient lit state; and a live MIDI note wakes
no frame while the UI is idle.

**Design.**

- `DrumMachine` accumulates a `u16` mask of the trigger rows struck since the last take
  (`Drums::take_hit_mask`); every hit path — sequenced step, `audition`, `midi_note_on` — sets the row's
  `Drum::bit()`. No allocation or lock is added to the audio path.
- The renderer drains that mask after a drum render and ORs it into `SharedState::drum_hits`
  (`note_drum_hits` / `take_drum_hits`), a single `AtomicU32` with the same lock-free discipline as
  `drum_mute`. The panel drains it once per frame.
- `DrumView` holds a `flash_until: [Option<Instant>; 16]` per trigger row, lit for 140 ms when a row is
  drained, clicked via `HIT`, pressed via `h`, or immediately when a GM drum MIDI note arrives in
  `ui::mod`'s waiting-note drain. A lit row paints its label as the accent plate (even when not selected)
  and gets an accent outline around its row band; its band also brightens. The row stays lit for the
  short pulse and the grid requests 16 ms frames while any row is flashing or the drum face is playing,
  so the pulse and playhead animate.
- The MIDI handler requests an egui repaint on note messages and controller messages (`MidiEvent::wakes_panel`)
  so a live drum pad or a mapped controller lights its row while the app is otherwise idle; clock and
  transport messages do not wake the panel. No learn target, mapping, save change, or new glyph is added.

**Non-goals.** No per-cell flash, no envelope meters, no change to the step editor or choke grouping, and
no change to what triggers the audio itself.
