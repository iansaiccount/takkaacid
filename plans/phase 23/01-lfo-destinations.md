# Expanded LFO destinations — resonance, envelope amount, decay and LFO 2 rate

## What is wrong today

`acid_core::lfo::Dest` has four variants — `Pitch`, `Cutoff`, `Amp`, `Pan` — and `SamplerMachine` reads them into three numbers
(pitch, cutoff, amp) plus the mixer's pan. The voice already has `RESONANCE`, `ENV MOD` and `DECAY` knobs, and the filter and
both envelopes expose every input they need, but no LFO can reach those three. LFO 2's rate is fixed once per block from its
`RATE` knob; LFO 1 has no way to move it, so the two LFOs cannot cross-modulate and the sampler cannot do slow filter sweeps
with a faster tremolo that speeds up and slows down.

The phase-22 tooltip fix describes the four existing destinations correctly (`PITCH`, `CUTOFF`, `AMP`, `PAN`); this phase
extends the same catalogue and has to keep that description complete. `SavedLfo.dest` stores `Dest::index()` as a byte, so
the four existing variants must keep indices 0..3 and a save written by this phase must not be misread by an older build.

## Design

### Destination catalogue

`Dest` gains four variants **after** the existing four, preserving every old index:

| index | variant | caption | full depth (`DEPTH = 1.0`) |
| --- | --- | --- | --- |
| 0 | `Pitch` | `PITCH` | ±12 semitones |
| 1 | `Cutoff` | `CUTOFF` | ±4 octaves |
| 2 | `Amp` | `AMP` | ±0.5 gain offset (0.5×..1.5×) |
| 3 | `Pan` | `PAN` | ±1.0 (hard left to hard right) |
| 4 | `Resonance` | `RESO` | ±0.5 of the resonance knob's travel (`0.0..=1.0`) |
| 5 | `EnvMod` | `ENV MOD` | ±0.5 of the envelope-amount knob's travel (`0.0..=1.0`) |
| 6 | `Decay` | `DECAY` | ±0.5 of the decay knob's travel (logarithmic 30 ms..2 s, so a knob step is the existing ratio) |
| 7 | `Lfo2Rate` | `LFO 2` | ±0.5 of LFO 2's rate-knob travel (`0.0..=1.0`, so ±half the log range 0.05..8 Hz) |

`Dest::amount` grows the same match (written out, no `_` arm): the new four destinations use `0.5` as their full amount, so
`DEPTH` stays one 0..1 knob and every destination's "all the way" is documented in the one place that owns it. `Dest::ALL` is
the eight-entry catalogue in that order; `index()`/`from_index()` continue to derive from it; a hand-edited byte above 7
clamps to `Lfo2Rate` at `from_index` and is sanitized for LFO 2 below.

`Dest::allowed_on(lfo_index: usize) -> bool` (written out with one arm per variant, no `_`): all destinations are offered on
both LFOs except `Lfo2Rate`, which is offered only on LFO 1 (`lfo_index == 0`). `Dest::next_on(lfo_index, current)` returns the
next allowed destination in `ALL` order, so the UI has one mapping and no second list. A second LFO whose loaded setting names
`Lfo2Rate` falls back to `Pitch` in `SharedState::set_lfo` (and `SamplerMachine` ignores it defensively), so no state can show
`LFO 2` on the LFO that it would self-modulate. LFO 1's `Lfo2Rate` is the cross-modulation route; LFO 2's key cycles the seven
allowed destinations (`PITCH`, `CUTOFF`, `AMP`, `PAN`, `RESO`, `ENV MOD`, `DECAY`).

### Voice modulation

Three new per-sample offsets live on `Voice`, each in the destination's own knob unit and each set by a small method:

- `set_resonance_mod(offset: f32)`: `Voice::tick` computes `param::resonance((resonance_knob + offset).clamp(0.0, 1.0))` and
  sets the filter's resonance for that sample. At offset `0.0` the value is what `set_resonance_knob` already set, so the
  existing sound is a bit-exact no-op.
- `set_env_mod_mod(offset: f32)`: `Voice::tick` computes `let env_mod = (env_mod_knob + offset).clamp(0.0, 1.0)` and uses that
  in `ENV_MOD_OCTAVES * env_mod * filter_level`, in place of the block-level knob. At offset `0.0` it is the old arithmetic.
- `set_decay_mod(offset: f32)`: `Voice` stores the base `decay_knob` alongside its existing envelope state (it currently only
  passes mapped seconds to the envelopes and forgets the knob). When the offset is non-zero, `tick` computes
  `param::decay_seconds((decay_knob + offset).clamp(0.0, 1.0))` and re-states the amp envelope's decay and the filter
  envelope's decay (`FILTER_DECAY_RATIO` of it) for that sample; when the offset returns to zero it restores the base knob's
  seconds. `Envelope::set_decay_seconds` already skips a value that has not changed, so the no-modulation path stays cheap and
  phase-continuous. The base knob setter keeps its current signature and behavior; the 303 voice never receives a non-zero
  offset.

The voice's pitch, cutoff and amp paths are unchanged, as is `SamplerMachine::pan()` for the mixer. No new allocation or lock
enters the audio path.

### SamplerMachine: modulation and LFO 2 rate

`Lfo` stores the clamped `rate_knob` from `Setting.rate` and keeps its cached `step` (the ordinary no-modulation phase increment).
A new method `tick_with_rate_offset(offset: f32)` ticks one sample using `lfo_rate_hz((rate_knob + offset).clamp(0.0, 1.0))
/ sample_rate` when the offset is non-zero and the cached `step` when it is zero. The phase is not reset by a rate change.

`SamplerMachine::render` keeps its allocation-free per-sample loop, in this order:

1. Tick LFO 1 (index 0) normally.
2. If LFO 1's destination is `Lfo2Rate`, its offset is `lfo1_value * lfo1.amount()`; otherwise `0.0`.
3. Tick LFO 2 (index 1) with `tick_with_rate_offset(lfo2_rate_offset)`. `Lfo2Rate` on LFO 2 is ignored (defensive; state and
   persistence already keep it off LFO 2), and is not included in the machine's own modulation.
4. Compute a small `Modulation { pitch, cutoff, amp, resonance, env_mod, decay }` from both LFO values and destinations
   (LFO 1's `Lfo2Rate` contributes nothing there; all other destinations accumulate and clamp where the voice maps them).
5. Apply pitch ratio, cutoff octaves, resonance offset, env-mod offset and decay offset to every active voice, sum the voices,
   and multiply the sum by `1.0 + amp` as today.

Because the rate offset is derived from LFO 1's current value before LFO 2 ticks, LFO 2's phase speeds up and slows down
sample-accurately with LFO 1 and returns to its `RATE` setting when LFO 1's value passes zero. Retrigger countdowns remain in
clock steps and are unaffected by rate modulation. `RATE` at either end clamps through `lfo_rate_hz`'s own clamp.

### UI, help and persistence

- `sampler_panel` cycles `LFO 1`'s destination through all eight and `LFO 2`'s through the seven allowed by
  `Dest::next_on`, and paints `Dest::name()` in the key. The key's off-first-entry light keeps comparing `index()` to
  `Dest::ALL[0].index()`; `Pitch` stays the default first entry. The new captions must fit their cells at 0.65×.
- `tips::Control::SamplerLfoDest` names and describes all eight destinations, including the phase-22 AMP wording ("swings the
  level like a tremolo"), and says `LFO 2` is offered on LFO 1 only. `SamplerLfoDepth` explains the new full-depth amounts
  ("half the resonance, env-mod or decay travel; half LFO 2's rate travel"). `SamplerLfoRate` mentions that LFO 2 can be moved
  by LFO 1's `LFO 2` route.
- `SAVE_VERSION` moves **25 -> 26** with a version note that phase 26 adds the four destinations and a version-25 document
  opens with its existing four destinations unchanged. The `SavedLfo` field list and order do not change; existing indices
  0..3 keep their meaning and the four new values are appended 4..7. A hand-edited second-LFO `dest` of 7 falls back to
  `Pitch` on load. The version-pin test and the existing v24 migration test move to 26; new persistence tests cover v25 old
  destinations, new-destination round trips and the LFO-2 fallback.
- The guide's page 26 destination table and range paragraph, page 20's sampler face description and page 27's shared-LFO
  wording move with the code; `EAR_TESTING.md` gains listening checks for resonance, env-mod, decay and LFO 1 -> LFO 2 rate;
  `check.sh` pins the new words and the LFO-2-only-on-LFO-1 sentence. The default LFO row pictures still read
  `SINE`/`PITCH`/`RATE`/`DEPTH`/`RETRIG OFF` so no image retake is planned unless the final UI changes a default caption.

## Tests that make it safe

- `acid-core/src/lfo.rs` unit tests:
  - `the_four_original_destinations_keep_their_saved_indices` — `index()`/`from_index()` for the first four stay 0..3 and
    the four new ones append 4..7; names are distinct ASCII.
  - `full_depth_has_a_known_amount_for_every_destination` — `Dest::amount` values for all eight in catalogue order, including
    the new half-travel amounts.
  - `lfo_two_cannot_choose_lfo_two_rate` — `Dest::allowed_on`/`next_on` for LFO 1 (eight, includes `Lfo2Rate`) and LFO 2
    (seven, skips `Lfo2Rate`).
  - `a_rate_offset_moves_the_phase_without_resetting_it` — `Lfo::tick_with_rate_offset` with a zero offset matches
    `tick`, positive/negative offsets change phase speed, and a non-zero offset does not wrap/reset the phase.
- `acid-core/src/voice.rs` unit tests (or existing voice test crate):
  - zero modulation offsets are bit-identical to the flat voice;
  - resonance/env-mod/decay offsets move the corresponding filter/envelope response in the expected direction and clamp at
    their knob boundaries;
  - a decay offset that returns to zero restores the base decay seconds.
- `acid-core/tests/sampler.rs`:
  - `an_lfo_on_resonance_sweeps_the_filter_peak` — a resonant filter's brightness/peak moves with the LFO while flat does not;
  - `an_lfo_on_env_mod_sweeps_the_filter_envelope` — the filter attack/body brightness swings with an LFO on `EnvMod`, and a
    zero depth is bit-exact;
  - `an_lfo_on_decay_swings_the_env_tail` — a held note's late-window level moves with an LFO on `Decay` while flat does not;
  - `lfo_one_moves_lfo_two_rate` — with LFO 2 on `Pan`/`Amp` and LFO 1 on `Lfo2Rate`, LFO 2's oscillation rate changes with
    LFO 1's value (and returns to its own rate when LFO 1's depth is zero); LFO 2 set to `Lfo2Rate` does nothing;
  - a `PolySampler` check that the shared machine makes the new destinations and the LFO 1 -> LFO 2 route audible on a chord
    (in `acid-core/tests/poly_sampler.rs`).
- `rust/crates/acid-app/tests/no_alloc.rs`: the sampler window routes one LFO at a new destination and LFO 1 at `Lfo2Rate`
  while the transport plays, and asserts zero allocations in that window.
- `rust/crates/acid-app/tests/sampler_live.rs`:
  - `the_dest_key_walks_eight_on_lfo_one_and_seven_on_lfo_two` — clicks both destination keys through their full cycles,
    checking captions and that LFO 2 never visits `LFO 2`;
  - `every_destination_caption_fits_its_cell_at_the_smallest_window` — all eight captions at 0.65×;
  - update `the_lfo_dest_tip_explains_amp_modulation` (or rename `the_lfo_dest_tip_explains_every_destination`) to require all
    eight destination names, the AMP/tremolo description, and the LFO-2-only-on-LFO-1 wording;
  - `a_loaded_lfo_two_with_lfo_two_rate_falls_back_to_pitch` via the panel/state seam.
- `rust/crates/acid-app/tests/persist.rs`: version pin moves to 26; `a_v25_document_opens_with_its_lfo_destinations_unchanged`;
  a round-trip carrying `Resonance`, `EnvMod`, `Decay` and `Lfo2Rate`; an over-large saved destination clamps and a second-LFO
  `Lfo2Rate` falls back to `Pitch`.
- Update every existing `Dest::ALL`-length assumption and `Setting`/`SavedLfo` literal in tests and code; check
  `tests/renderer.rs`, `tests/mixer.rs`, `tests/rack_recall.rs` and the demo/patch paths still compile and pass.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Tasks

1. **Destination catalogue** — append `Resonance`, `EnvMod`, `Decay`, `Lfo2Rate`; names, amounts, `allowed_on` and
   `next_on`; core lfo tests and all match/literal updates.
2. **Voice modulation** — `Voice` resonance/env-mod/decay offsets and base-decay storage; voice tests; keep zero offsets
   bit-exact.
3. **SamplerMachine and LFO 2 rate** — `Lfo::tick_with_rate_offset`, `Modulation` struct and render ordering, mono/PolySampler
   integration tests, `no_alloc` window.
4. **Destination key and help** — cycle allowed destinations per LFO, captions and 0.65× fit, tooltip rewrites and live tests.
5. **Persistence version 26** — `SAVE_VERSION` bump, version notes, migration/round-trip/fallback tests and test-version pins.
6. **Book, ear checks and pictures check** — pages 26/20/27, `EAR_TESTING.md`, `check.sh` pins, verify default pictures still
   match (retake only if the face changed).
7. **Round review** — fresh read-only subagent over the branch diff; apply findings with tests, record rulings, re-run gates,
   commit and leave the branch ready for PR.

## Non-goals

- No LFO 2 -> LFO 1 rate or feedback loop, no LFO-to-LFO destinations other than LFO 1 -> LFO 2 rate.
- No new LFOs, shapes, phase offset, sync-to-bars, free-ms rate or per-voice LFOs.
- No envelope curve changes (the decay modulation moves the existing linear-envelope time, not its shape).
- No change to the 303 or drum machines' modulation; their voices keep the zero-offset path.
- No new knobs, menus or face rows; the LFO row keeps its five controls and final order.

## Progress

- **Plan written** 2026-12-15. No code yet. Phase 22's retrigger, row order and corrected `LFO DEST` tip are prerequisites
  already on `phase-22-lfo-retrigger`; implementation starts from the updated main/phase-23 branch.
- **Task 1 complete** — `Dest` appends `Resonance`, `EnvMod`, `Decay`, `Lfo2Rate` (indices 4..7, captions `RESO`, `ENV MOD`,
  `DECAY`, `LFO 2`); `amount` gives the new four ±0.5; `allowed_on`/`next_on` offer `Lfo2Rate` on LFO 1 only. Tests:
  `the_four_original_destinations_keep_their_saved_indices`, `full_depth_has_a_known_amount_for_every_destination`,
  `lfo_two_cannot_choose_lfo_two_rate` in `acid-core/tests/lfo.rs` RED→GREEN; workspace test/clippy/fmt green.
  Note: sampler `modulation` has temporary no-op arms for the new variants until Task 3 replaces it with `Modulation`.
- **Task 2 complete** — `Voice` stores `decay_knob` and gains `set_resonance_mod`, `set_env_mod_mod`, `set_decay_mod`. `tick`
  applies env-mod per sample unconditionally (clamped knob sum), resonance/decay lazily only while a non-zero offset or an
  active offset is present so the zero path stays bit-exact and pays no `powf`. Added `acid-core/tests/voice_modulation.rs`:
  zero-offset bit-identity, resonance/env-mod/decay direction and boundary clamping, and decay offset return-to-zero restoring
  base seconds; all RED→GREEN. Ruling: zero-offset resonance/decay restoration is guarded by `*_mod_active` rather than
  recomputing the mapping every sample — keeps 303/drum audio path free of extra `powf`; cost if wrong: only an unobserved
  modulation state edge, covered by the zero-bit-identity and return-to-zero tests. Workspace test/clippy/fmt green.
- **Task 3 complete** — `Lfo` keeps clamped `rate_knob` and gains `tick_with_rate_offset`; zero offset calls the old tick
  arithmetic exactly. `SamplerMachine` gets the private `Modulation { pitch, cutoff, amp, resonance, env_mod, decay }` and
  renders in the planned order: tick LFO 1, derive LFO 2 rate offset only when LFO 1's dest is `Lfo2Rate`, tick LFO 2 with it,
  compute modulation (both LFOs; `Lfo2Rate` adds no voice modulation and LFO 2 self-route is inert), apply all offsets to active
  voices, sum, then apply amp. Tests: unit `a_rate_offset_moves_the_phase_without_resetting_it`; sampler
  `an_lfo_on_resonance_sweeps_the_filter_peak`, `an_lfo_on_env_mod_sweeps_the_filter_envelope` (incl. zero-depth bit-exact),
  `an_lfo_on_decay_swings_the_env_tail`, `lfo_one_moves_lfo_two_rate`; poly
  `new_destinations_and_lfo_two_rate_are_audible_on_a_chord`; `no_alloc` sampler window re-routed to `Lfo2Rate` +
  `Resonance` and green. Ruling: resonance test uses cutoff 0.65 and decay test uses the full 2 s base decay so the peak/tail
  movement is measurable before the sustain plateau; cost if wrong: test sensitivity to tone choice, not behaviour.
  Workspace test/clippy/fmt green.
- **Task 4 complete** — `sampler_panel` cycles `Dest::next_on(lfo, dest)`, paints `Dest::name()` and keeps the first-entry lit
  test; `SharedState::set_lfo` falls back a non-first LFO's forbidden destination to `Pitch` via `allowed_on`. Tooltips updated:
  `LFO DEST` describes all eight destinations + AMP/tremolo + "LFO 2 is offered on LFO 1 only"; `LFO DEPTH` names the half-travel
  new amounts; `LFO RATE` names LFO 1's LFO 2 route. Tests in `sampler_live.rs`: `the_dest_key_walks_eight_on_lfo_one_and_seven_on_lfo_two`,
  `every_destination_caption_fits_its_cell_at_the_smallest_window`,
  `a_loaded_lfo_two_with_lfo_two_rate_falls_back_to_pitch`; `tips::the_lfo_dest_tip_explains_every_destination`; all
  RED→GREEN. Ruling: the LFO keys use `transport_button_fitted`, which shrinks a caption only when `key_font` would overflow
  its cell, keeping `ENV MOD` intact rather than ellipsizing; ordinary `transport_button` keys keep the base font unchanged so
  default faces and pictures do not move (duplicate_live still pins DUPLICATE's width). Cost if wrong: only the LFO caption
  shrinks at small windows. Phase-22 row order, stable ids and shared knob double-click tests remain green. Workspace
  test/clippy/fmt green.
- **Task 5 complete** — `SAVE_VERSION` moved 25 → 26 with the **26** version note in `persist.rs`; `SavedLfo` fields and order
  unchanged. Persistence tests: version pin renamed/updated to 26; v24 migration message and v23 message moved to 26; added
  `a_v25_document_opens_with_its_lfo_destinations_unchanged`, `new_lfo_destinations_round_trip_through_a_document` (all four new
  destinations on LFO 1, the three voice destinations on LFO 2), `an_over_large_saved_destination_clamps_to_the_catalogue`, and
  `a_saved_second_lfo_on_lfo_two_falls_back_to_pitch`. All targeted tests green; workspace test/clippy/fmt green.
- **Task 6 complete** — updated `docs/guide/src/26-the-sampler.md` (all eight destinations, half-travel amounts, cross-modulation and the LFO-2-only-on-LFO-1 sentence), `20-reference.md` (gesture row, face captions, words), `27-the-poly-sampler.md` (shared eight-route wording); added `EAR_TESTING.md` listening checks for `RESO`, `ENV MOD`, `DECAY` and LFO 1 → LFO 2 rate; pinned `RESO`, `ENV MOD`, `LFO 2`, the LFO-2-only sentence and the half-travel sentence in `docs/guide/check.sh`. Default LFO-row captions remain `SINE`/`PITCH`/`RATE`/`DEPTH`/`RETRIG OFF` and only overflow captions shrink (now via `transport_button_fitted` on the LFO keys alone), so no picture was retaken; `sampler-face.png`, `sampler-lfo.png`, `poly-face.png` still match. `./docs/guide/check.sh` and workspace test/clippy/fmt green.
- **Task 7 review** — fresh read-only subagent review of the full branch diff (`abab6e9..HEAD`, diff supplied as a file after the first dispatch reported it had no shell/tool access to git; re-dispatched and judged the actual 1908-line diff). No Critical or Important findings. All Minor findings applied:
  (1) added `a_resonance_offset_returning_to_zero_restores_the_base_resonance` in `voice.rs` unit tests (the lazy
  `resonance_mod_active` restore branch was previously untested) and `a_decay_offset_that_returns_to_zero_mid_decay_restores_the_base_ramp`
  in `tests/voice_modulation.rs` (mid-Decay restore, not only Attack); (2) `SharedState::set_lfo` now asks
  `allowed_on(index)` directly instead of duplicating the `index != 0` rule; (3) sampler `modulation` takes `[f32; LFOS]`
  rather than a magic `2`; (4) `lfo_one_moves_lfo_two_rate` now also asserts an LFO 1 routed elsewhere at full depth leaves LFO 2's
  crossing count equal to the depth-zero baseline (negative speed offset is already pinned by the unit test); (5) persistence
  fallback test now also loads an over-large `LFO 1` saved destination (200) through `load_or_default` and asserts it clamps to
  `Lfo2Rate`; (6) fixed stale comments/text in `rust/crates/acid-core/src/lfo.rs`, `acid-core/tests/lfo.rs`,
  `sampler_panel.rs` (destination key + `next` doc), `state.rs` ("sine-routed-to-amp" -> pitch-routed), `transport.rs`
  ("a ninth" -> narrow cell / both LFO keys), guide page 26 (unbackticked `LFO 2` prose and pin changed to
  `is offered on LFO 1 only`) and page 27 (seven routes on LFO 2, seven/eight wording). `./docs/guide/check.sh` green after the
  doc/pin changes. Ruling: grouped exhaustive `allowed_on` arms were kept (no `_` arm; new variants still fail to compile) —
  cost if wrong: only literal plan wording. Deferred Minor: no extra test pins `key_caption_font` returning the exact base font
  for fitting labels; default *SINE*/*PITCH* fit by the live caption-fit test and code inspection, and the default LFO pictures
  remain unchanged (no retake). Gates after fixes: workspace tests, clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` all green.
