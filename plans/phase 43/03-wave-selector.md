# Follow-up — a wave-picture selector, shared by ACID and JUNO

A face change the player asked for, reviewed in code before the guide screenshot is retaken.

## Intent, and why

The Juno's `WAVE` selector currently prints the wave *name* (`SAW` / `PULSE`) as seven-segment text, and the acid's
`WAVEFORM` is a rotatable knob that snaps to detents — two different controls for the same idea. The player wants one
generic **wave selector**: a picture of the wave shape drawn in the cell, stepped with up/down keys (the selector the
Juno already has), shared by both machines, and the acid's `WAVEFORM` moved to the last cell of its knob row (where the
Juno keeps its `WAVE`).

## Goals

- A generic wave **picture**: each wave drawn as a small polyline (saw, square, sine, triangle for the acid;
  saw, pulse for the Juno) in the selector's display area, replacing the seven-segment text.
- The acid's `WAVEFORM` becomes that selector (click/arrows step, a picture shows the wave) instead of a rotatable
  knob, and moves to the **last** cell of `Knob::ALL` — the seventh cell, where the sampler/FM/Juno keep their selector.
- The Juno's `WAVE` shows the same picture (its options are `SAW`/`PULSE`, not the acid's four).
- One geometry, one interaction: the shared selector is `stepper` with a display hook, so `ALGO`/`ZONE`/`WAVE`/
  `WAVEFORM` all draw through the same keys/arrows/focus code. No second selector implementation.

## Non-goals

- No `SAVE_VERSION` bump and no migration: `persist::Knobs` is a name-keyed struct (`waveform`, `tuning`, …); reordering
  `Knob::ALL` changes only the in-memory `[f32; 7]` order, which `Knobs::positions`/`from_positions` derive from `Knob::ALL`
  by variant, never by position. The saved bytes do not move.
- No change to the sampler/poly/FM tone rows (they draw the six dials via `dials()`, which still returns the same six in
  the same order) or to their `ZONE`/`ALGO` selectors beyond the mechanical `stepper` signature change.
- No new machine kind, no new catalogue beyond the wave glyphs.

## Design, as decided

1. **`ui/wave_picture.rs`** (new): normalized polyline glyphs (x `0..1`, y `0..1`) for Saw, Square, Pulse, Sine,
   Triangle, and a `stroke_points(painter, rect, points, ink, width)` that scales them into a rect. Two draw entry
   points — `draw_waveform(painter, rect, Waveform, …)` and `draw_wave(painter, rect, juno::Wave, …)` — one `match` per
   catalogue, both reusing the shared glyph constants and `stroke_points`.
2. **`stepper.rs`**: `draw` gains a `paint_display: impl FnOnce(&Painter, Rect)` parameter; `Selector` loses its `text`
   field. The three existing selectors pass `|p, r| display::paint_display(p, r, &number_text, s, p)`. This is the
   one interaction path every selector shares.
3. **`knobs.rs`**: reorder `Knob::ALL` to `[Tuning, Cutoff, Resonance, EnvMod, Decay, Accent, Waveform]` (waveform last).
   `Kind::Switch` stays the non-dial marker for the waveform.
4. **`row_knobs.rs`**: the `Kind::Switch` arm (now only the waveform, in the last cell) draws the wave selector via
   `stepper::draw` with `draw_waveform` as its display, stepping `shared.waveform()` through `Waveform::ALL`; the
   `waveform_detents` helper is deleted. The `Kind::Dial` arm is unchanged.
5. **`juno_panel.rs`**: `draw_wave` swaps its seven-segment `text` for `draw_wave` as the display; caption stays `WAVE`.
6. **Tests**: `knobs.rs` order/caption tests, `row_knobs`-adjacent live tests, and any `face_groups_live`/`juno_live`
   assertion that assumed `WAVEFORM` was first, updated to the new order. No `tests/persist.rs` byte change.

## Review focus (for the player, before the docs picture)

- The acid face now shows `TUNING CUT OFF RESONANCE ENV MOD DECAY ACCENT` then the `WAVEFORM` selector (picture) last.
- The wave picture reads as the wave: a rising saw, a square with a narrow duty for the Juno's `PULSE`, a sine, a triangle.
- `ALGO`/`ZONE` selectors are unchanged visually (seven-segment), only re-plumbed through the display hook.
- No saved byte changed; `tests/persist.rs` passes unchanged.

## Progress

- **Done (2026-12-23).** The generic wave-picture selector is in: `ui/wave_picture.rs` draws each wave as a polyline
  (saw, square, sine, triangle; the Juno's narrow-duty pulse); `stepper::draw` gained a `paint_display` hook so
  `ALGO`/`ZONE`/`WAVE`/`WAVEFORM` share one interaction path; `Knob::ALL` is reordered with `WAVEFORM` last and drawn
  as a selector (up/down keys, wraps at the ends); the Juno's `WAVE` shows the same picture. `Dial::for_knob` was remapped
  so the drum face's seven dials keep their `ATTACK DECAY SUSTAIN RELEASE CUT OFF RESONANCE TUNE` order despite the
  reorder. No `SAVE_VERSION` move — `persist::Knobs` is name-keyed, so the saved bytes are unchanged. All four gates green.
  The guide screenshots were retaken the same day — `first-sound.png`, `knob-row.png`, `running.png` and `juno-face.png` — in the "phase-43 wave-selector retake" session recorded in `docs/guide/src/img/README.md`; `./docs/guide/check.sh` is green.
