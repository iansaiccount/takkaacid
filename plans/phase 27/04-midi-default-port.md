# Phase 27 — do not choose ALSA's Midi Through as the default input

## What is wrong

On a machine with a real MIDI keyboard, a fresh session (or a saved session from before the keyboard was connected) can
open ALSA's virtual `Midi Through:Midi Through Port-0` port because `opened_by_default` blindly takes the first name.
A device whose filter also names only that virtual port then hears nothing from the keyboard; a newly added device is
silent by design until a port is ticked in its card.

## Design

- `midi::ports::opened_by_default` skips ports whose name contains `Midi Through` (case-insensitive) when a real port is
  listed, falling back to the first name only when no other exists. Add `is_virtual_through`/`only_virtual_through` helpers.
- On startup, a saved `midi_input` that is only a virtual through port is treated as no saved preference so the normal
  first-probe default runs again and picks the keyboard.
- When a saved device's `Ports::Named` names only virtual through ports, load it as `Ports::All` so the device follows the
  newly chosen port instead of staying stuck on the virtual one. Empty `Named([])` (a deliberately silent new device)
  remains silent; ticking `ALL PORTS` or the keyboard in its device card enables it.
- No save-file field changes: the next save writes the corrected port list.

## Tests

- `midi::ports` unit tests for skipping Midi Through, preserving order, and falling back when it is the only port.
- `main.rs` test: a saved through-only port is cleared at startup so the default probe decides.
- `tests/rack.rs`/`persist` test: a saved device naming only Midi Through loads as `Ports::All`; a silent device stays silent.

## Progress

- **Complete.** `opened_by_default` now skips ALSA's `Midi Through` virtual loopback when a real port exists; a
  saved `midi_input` that names only the loopback is forgotten at startup so the first probe picks a real keyboard; and a
  saved device whose `Ports::Named` holds only the loopback loads as `Ports::All`. Empty/silent device filters stay
  silent. Unit tests added in `midi::ports` and `main`; report also noted per-device `PORTS` must be enabled on added
  machines. All gates green; branch `fm-saved-algo-and-worksheet`, not pushed.
- **Review fix:** documented the device-level loopback repair in `docs/guide/src/14-midi.md`; startup test also pins
  `!filled`, and the `Ports` repair match writes all variants out.
