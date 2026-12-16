# Phase 25 follow-up — closer transport buttons and a panic key

## What is wanted

The top-strip tape deck spreads its keys across the whole band, leaving wide gaps. Move the transport keys closer
together and add a **PANIC** key next to them with a danger symbol (a triangle with an exclamation mark, drawn as
shapes — no font glyph). Pressing it must stop every sounding machine immediately, clear held notes and effect tails,
and stop the rack transport.

## Design

- **Layout (`ui/panel.rs::tape_cells`)**: the deck keys keep their catalogue size but use one compact gap and the deck
  centres in the space between the session name and the tempo stepper, so the keys read as one transport cluster.
  `TapeKey::Panic` is appended to the catalogue; no positional list is added.
- **Face (`ui/tape.rs`)**: draw the panic symbol with egui shapes — an outlined triangle, an exclamation bar and a dot —
  and add `Control::Panic` help. Press asks for `transport::Request::Panic`; no notice.
- **Panic path**:
  - `Request::Panic` is handled by `main`; the rack method sets `Transport::Stopped`, releases every device's held
    note set/queue/audition, and stamps a global panic generation.
  - `Mixer::render` sees a new generation before building the block: it calls `AudioRenderer::panic` on every slot,
    clears every strip/rack effect and the master limiter, and renders silence. `AudioRenderer::panic` calls a new
    `Machine::panic` which immediately silences the core machine (Acid voice, drums voices, sampler/FM voices, MIDI
    effects, pending sequencer starts). The audio path does no allocation or locking.
  - Clearing notes/queues on the UI thread makes later blocks silent without a held key re-triggering, and the normal
    Play path starts a clean bar again.

## Tests

- `tests/tape_live.rs`: panic key asks for `Request::Panic`; deck keys are closer together than the old spread
  (adjacent keys gap is compact) while still inside the band; keyboard/other key expectations updated.
- `tests/tape_symbols_live.rs`: the panic key paints a triangle + exclamation shapes and still no text in the deck.
- `tests/panic_live.rs`: a playing rack with a sounding voice and tail is silent after panic (mixer output zero), its
  transport is stopped, held notes/queues are empty, and a later note/play works cleanly.
- Existing `transport_live`, `mixer`, `renderer`, `no_alloc`, `panel` tests stay green.

## Non-goals

- No new audio reset controls elsewhere, no change to save data, no keyboard shortcut for panic, no change to effect
  algorithms or voice tuning.

## Progress

- [x] Implement layout + panic face.
- [x] Implement core/mixer panic silence.
- [x] Tests, guide/reference, gates.
- **Complete.** The deck is a centred compact cluster (gap ~0.14× band height) with a seventh `PANIC` key drawing an
  outlined triangle + exclamation bar and dot as shapes. `Request::Panic` → `Rack::panic` stops transport, releases
  held notes/queues/audition and bumps `GlobalMix::panic`; `Mixer::render` sees the generation before rendering, calls
  `AudioRenderer::panic` and `Machine::panic` on every slot (core voices, MIDI effects, pending starts), clears every
  effect engine/orphan and the master limiter, so that block is exact silence. `tests/panic_live.rs` pins silence and
  clean recovery; tape/panel tests pin key request, danger shape and compact gap. Guide pages 04/09/20 updated and
  `check.sh` pins `PANIC`; `top-strip.png` retaken. All gates green; branch `phase-25-fm-machine`, not pushed.
