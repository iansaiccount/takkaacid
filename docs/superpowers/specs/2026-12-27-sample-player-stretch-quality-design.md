# The pitched sample players' `STRETCH` quality — `HI-Q` and `LIVE` — design

## Intent and why

Phase 56 gave `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` a `STRETCH` mode whose live engine is WSOLA (granular, per voice).
Phase 58 gave the CHOPPER a `QUALITY` choice between its existing prepared Signalsmith rendering (`HI-Q`) and the live
WSOLA engine (`LIVE`). The player wants the same `HI-Q`/`LIVE` option on the three pitched sample players — `SAMPLER`,
`POLYSAMPLER` and `RE-PLAYER` — and not on the drum machine. The guide must state plainly that **the main benefit is
for strings and pads** (sustained tonal/chordal material), that `HI-Q` **can have a performance hit** (more CPU per
sounding voice, especially with many voices, and the spectral workspace is reserved per sample-player voice once the
option exists, about 0.6 MB per voice even while `LIVE` plays), and that `LIVE` is the lighter default in use.

`HI-Q` here cannot be the CHOPPER's offline pre-render: a pitched sample player has arbitrary samples, zones, keys,
tempo, glide, pitch LFO, tuning/transpose automation, sustain loops and polyphony; pre-rendering a rendition per zone ×
key × tempo is impractical and would lose live control. The pitched players need a live spectral engine per voice
behind the existing `LiveStretch` seam.

## Goals

- Give `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` a `QUALITY` face key beside their `STRETCH` key: `LIVE` (the existing
  WSOLA engine) or `HI-Q` (a live spectral Signalsmith port). `STRETCH` off stays the tape path in both qualities.
- Default quality is **`LIVE`** for the sample players so every existing session and new device keeps today's sound
  and lighter CPU; `STRETCH` still launches off. `HI-Q` is opted into when quality matters, chiefly for strings and
  pads. `LIVE` does not reduce the preallocated spectral workspace once the option exists — see the memory note below
  — so the guide must describe the performance hit without claiming `LIVE` uses less memory. (CHOPPER's default stays
  `HI-Q`, because that was its original path.)
- Add a pure-Rust `audio-stretch` 0.1.0 (MIT, Signalsmith Stretch 1.3.2 port) engine behind `LiveStretch`: streaming,
  pre-roll/seek, transpose factor, one-shots and loops, preallocated, no allocation/lock/C++ on the audio callback.
- Sample players add a preallocated spectral engine per sample voice (except CHOPPER's voices, which keep its offline
  `HI-Q` and WSOLA-only voices). Quality is sampled at note-on like `STRETCH`: a sounding note keeps the quality it
  was struck with; live tempo/pitch/glide/LFO changes keep applying.
- Add the quality key as a face-only, **not MIDI-learnable** control on all three sample-player faces (same ruling as
  CHOPPER's quality key): no `PerformanceTarget`, no saved-target byte, no controller-template change.
- Save data moves `SAVE_VERSION` `51 → 52`: append `SavedSampler.stretch_live` and `SavedRePlayer.stretch_live` after
  `stretch` with serde default `true` (`LIVE`), so old v51 documents open with today's sound. CHOPPER's existing
  `stretch_live` stays default `false` (`HI-Q`).
- The guide, tips, pinned facts, screenshots and tests document the benefit (strings and pads), the performance hit,
  the default `LIVE`, the short percussive one-shot caveat, and the save/face contract.

## Non-goals

- No change to CHOPPER (it already has its `QUALITY` key and offline `HI-Q`); no quality or stretch for `DRUMS`,
  `FM`, `JUNO`, `TX81Z` or `ACID`.
- No offline pre-render for the pitched players; no per-key/per-zone renditions; no formant shifting/formant controls;
  no new `LiveStretch` public behaviour change for WSOLA.
- No quality learnability, saved-target byte, MIDI CC/note mapping or controller-template binding; no `ChopperControl`
  or `PerformanceTarget` change.
- No change to `STRETCH`'s meaning, `RE-PLAYER`'s `REPITCH`/`RESTART` rules, zones/loops/START, or existing saves'
  field names/order/meanings apart from the appended version-52 fields.
- No new C++ on the audio callback; no new DSP algorithm written from scratch (use the MIT port behind the seam).

## Constraints from the repository

- Audio callback: no heap allocation, lock, decode or C++ call. `audio-stretch` documents its `process`, `seek`,
  `output_seek`, `flush` and `reset` as real-time safe (`#[nonblocking]` under its `rtsan` feature); all workspaces and
  streaming buffers are allocated when the voice/machine is built. Prove with `no_alloc` (a `HI-Q` chord/replayer in
  the mix path over 25 blocks, zero allocator calls).
- Dependency/licence: add `audio-stretch = "0.1.0"` to `acid-core` (its transitive deps include `rustfft`,
  `num-complex`, `num-traits`); all MIT/Apache-compatible; update `README.md`'s dependency/licence note. No `cc` change
  (the vendored Signalsmith headers remain for CHOPPER's offline `HI-Q`).
- Catalogues/mappings: one shared `StretchQuality` catalogue (`HI-Q`/`LIVE`) owns the two-state axis, captions, state
  read/publish (`SharedState::stretch_live`, default per kind) and toggle; family-specific hover tips stay in
  `tips::Control` (`ChopperQuality*` and new sample-quality titles, all distinct/ASCII). No `_` arm, no `==` on the
  enum, one mapping per question. `ChopperControl` stays the four learnable controls; sample `STRETCH` stays the shared
  learnable target; quality is face-only. Every exhaustive `DeviceKind` match is written out.
- Save: append `stretch_live` after `stretch` in `SavedSampler` and `SavedRePlayer`, serde default true; bump
  `SAVE_VERSION` to 52; keep existing field order/bytes; v51 opens `LIVE`; v52 round-trips; pinned in `tests/persist.rs`.
- Face: ASCII only (`HI-Q`, `LIVE`), no font glyphs; `QUALITY` key sits immediately right of `STRETCH` on
  `SAMPLER`/`POLYSAMPLER`, and is the fourth upper-row switch after `REPITCH`/`RESTART`/`STRETCH` on `RE-PLAYER`;
  derived from existing geometry, clear of the right cluster at design and small scales; not learnable (no outline/pick).
- Audio path performance: quality is opt-in; measuring on this machine with `audio-stretch 0.1.0` default preset gave
  ~0.6 MB/voice (~6.2 MB for a ten-voice sampler) and ~6.7% of one core for ten active voices at 48 kHz. Because every
  sample-player voice must preallocate both engines to keep note-on sampling allocation-free, that spectral workspace
  is reserved for the life of the voice whether `STRETCH`/`QUALITY` is `HI-Q` or `LIVE` (up to ~50 MB in a rack of
  eight sampler-family devices; CHOPPER voices reserve none). `HI-Q` costs more CPU than `LIVE` while playing,
  especially at light stretch or many voices; `LIVE` stays default and the docs must name both the per-voice CPU hit
  and the reserved memory without claiming `LIVE` is lighter in memory. (WSOLA is tiny-memory and early-exits near
  identity; its search is heavier under large shifts; docs should not claim HI-Q is universally cheaper or dearer.)
- Guide is the documentation: edit `26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`,
  `20-reference.md`, `04-the-face.md`, `10-performance-row.md`, tips/help if they fit, `docs/guide/check.sh` pins/gone
  guards, and affected screenshots with `img/README.md` rows.

## Approaches considered

1. **Pure-Rust `audio-stretch 0.1.0` (MIT) streaming per voice behind `LiveStretch` (chosen).** Same Signalsmith Stretch
   1.3.2 algorithm, differential-tested against the C++ library, RTSan-annotated non-blocking methods, supports
   streaming/seek/output-seek/flush, transpose factor, loops/one-shots and f32. ~0.6 MB and ~0.67% of one core per
   active voice at default preset (measured); no C++ on the callback. Cost: new MIT dependency chain and streaming
   wrapper work (pre-roll, short regions, flush/tail, pitch updates).
2. **Extend the vendored C++ Signalsmith shim with streaming methods.** No new dependency, same header, but C++ on the
   audio callback reverses the phase-56 rule and we would own new FFI/lifecycle/streaming code. Not chosen.
3. **`signalsmith-stretch-rust` zero-dependency port.** No rustfft deps, but its README says it was largely generated
   with little human oversight and it has no differential/RTSan suite comparable to `audio-stretch`. Not chosen.
4. **Offline pre-rendered `HI-Q` (CHOPPER style).** Needs a rendition per zone × key × tempo/tuning/transpose and loses
   live glide/LFO/automation; huge work/memory and stale fallbacks. Only root-static one-shots would fit; rejected for
   general sample-player playback.
5. **Default `HI-Q` / make it the only engine.** Rejected: would change every existing session's sound and impose the
   memory/CPU hit on all players; `LIVE` stays default and the quality key is opt-in.

## Design

### Engine behind `LiveStretch`

- Add `audio-stretch = "0.1.0"` to `acid-core`; add a new engine module (e.g. `hi_q_stretch.rs`) implementing
  `LiveStretch` with an `AudioStretch<f32>` configured with the default preset (mono, voice sample rate). It follows
  the same `SampleWindow`/`Region`/loop/fade rules as `Wsola` — source positions go through `SampleWindow` so the tape
  and both engines hear the same region.
- **`Send`:** `audio-stretch`'s `AudioStretch<T>` is `!Send` because it stores a private optional custom frequency
  map (`Option<Box<dyn Fn(T) -> T>>`, set only by `set_freq_map`), while `LiveStretch: Send` and the mixer crosses to
  the audio thread as `Send`. The wrapper keeps the `AudioStretch` private, never calls or exposes `set_freq_map` (it
  uses `set_transpose_factor` only, which leaves the closure `None`), and records the `unsafe impl Send` safety
  invariant in a comment; a compile-time test asserts `HiqStretch: Send`. No other field is `!Send` (the builder
  check confirmed the sole error is the closure).
- Streaming plan for `next_sample(source, tempo_speed, pitch_ratio)`: time-stretch input at `tempo_speed` source
  samples per output sample (`process` input/output ratio) and set `AudioStretch::set_transpose_factor(pitch_ratio, 0)`
  at a small fixed block granularity (so live glide/LFO/tuning changes apply smoothly); start a note with
  `output_seek`/pre-roll from the source start (random-access `SampleWindow` supplies lookahead, padded with zeros/end
  fade for short regions) so attacks stay aligned and the STFT latency is not heard as a note delay; one-shots flush
  the tail, apply a short stop fade, trim to the stretched span and report `finished`; sustain loops wrap via
  `SampleWindow` and never finish; empty/malformed/short inputs stay finite and never panic. `reset` re-arms without
  allocating; `panic` resets it.
- All engines/workspaces are allocated off the audio callback when a sample `Voice` is built. Every sample player
  voice owns both engines so the note-on quality sample allocates nothing, which reserves the spectral workspace
  (~0.6 MB/voice; ~6.2 MB per ten-voice sampler, ~0.6 MB for RE-PLAYER) even while `LIVE` or `STRETCH` off is selected;
  CHOPPER's voice pool builds only the WSOLA engine (its `HI-Q` is offline) so it pays no spectral memory. `Voice`
  snapshots `STRETCH` and quality at note-on:
  `active` and `active_live` select which engine `Source::next` pulls; `note_continue` (RE-PLAYER `RESTART` off) keeps
  the sounding engine/position and follows pitch changes; `note_at` resets the selected engine.
- Live tempo/pitch/glide/LFO behaviour matches the current `STRETCH` rule: duration follows tempo (`span /
  tempo_speed`), pitch follows the voice's `hz / root_hz`; no pitch change alters duration.

### State, save and face

- One shared `stretch_live: AtomicBool` per device state replaces the CHOPPER-specific field's role (keep
  `chopper_live`/`set_chopper_live` wrappers or call sites consistent): default `false` (`HI-Q`) for `CHOPPER`,
  `true` (`LIVE`) for `SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`; other kinds unused. `stretch_live()`/`set_stretch_live()`
  read/publish it. One shared `StretchQuality` catalogue (`HiQ`, `Live`; labels `HI-Q`, `LIVE`; `other`, `read`,
  `publish`) is used by CHOPPER and the sample players; hover tips are family-specific in `tips::Control` (distinct
  ASCII titles, e.g. `HI-Q`/`LIVE` for CHOPPER and distinct sample-player ones) so no two controls share a title.
- `SAVE_VERSION = 52`: append `SavedSampler.stretch_live` and `SavedRePlayer.stretch_live` after `stretch`, serde
  default true (`LIVE`), migration comment; `saved_sampler`/`saved_replayer` write it for their kinds (default for
  others), `apply_sampler`/`apply_replayer` land it; CHOPPER's v51 field unchanged default false. Old v51 documents
  open `LIVE`; pinned field order/bytes and round-trip/fallback tests updated.
- Face: `SAMPLER` and `POLYSAMPLER` draw `QUALITY` immediately right of `STRETCH` in the upper row's left side (same
  `quality_cell` geometry the CHOPPER uses); `RE-PLAYER` adds it as the fourth upper-row switch slot after
  `REPITCH`/`RESTART`/`STRETCH`. It reads `LIVE` (lit, launch default on sample players) or `HI-Q` (dark), toggles the
  remembered state while `STRETCH` is off, marks the session dirty, has stable per-kind ids
  (`sampler-quality`, `poly-sampler-quality`, `replayer-quality`), and is not learnable (no outline/pick; clicks
  ignored while choosing a learn target, matching CHOPPER). Renderer `service_sampler`/`service_replayer` pass
  `state.stretch_live()`; CHOPPER keeps passing its value to `set_live` (offline `HI-Q`/WSOLA `LIVE`).

### Documentation

`26-the-sampler.md`, `27-the-poly-sampler.md` and `35-the-re-player.md` gain a `QUALITY` subsection/paragraph beside
their `STRETCH` text and the `20-reference.md` key/learn lines, `04-the-face.md` and `10-performance-row.md` mention the
key. The guide must say:

- **`QUALITY` picks `LIVE` or `HI-Q` when `STRETCH` is on**; `STRETCH` off plays tape in either quality; `LIVE` is the
  default and lighter engine; `HI-Q` is opt-in.
- **Main benefit: strings and pads** (sustained tonal/chordal material, held notes, loops) where WSOLA can sound
  granular; spectral `HI-Q` is cleaner under pitch/tempo shifts (measured ~8–11 dB lower sideband energy on a
  harmonic-rich test signal under stretch; at identity both are near identical).
- **Performance hit:** `HI-Q` runs a spectral engine per sounding voice in the audio callback and can cost more CPU
  than `LIVE`, especially with many voices/chords; use `LIVE` when light/live playing matters. Its workspace is
  reserved per sample-player voice (~0.6 MB, ~6 MB for a ten-voice sampler) whether `HI-Q` or `LIVE` is selected, so
  the guide says that too rather than claiming `LIVE` saves memory. (Do not claim HI-Q is always cheaper.)
- Short percussive one-shots may not benefit (120 ms spectral frame can soften/smear transients); `STRETCH` off or
  notes at exact identity (root, 130 BPM, no modulation) sound essentially the same.
- `QUALITY` is sampled at note-on, not learnable, saved with the session; old sessions open with `LIVE`.
- Pinned facts in `docs/guide/check.sh` and gone guards for retired claims; retake affected face screenshots
  (`sampler-face.png`, `poly-face.png`, `re-player-face.png`, and `help-card.png` if the help lines change) and update
  `img/README.md`; update `README.md` dependency/licence notes (`audio-stretch` + its MIT/Apache-compatible crates).

## Tests

- Core engine (`acid-core/tests/hi_q_stretch.rs` plus existing `live_stretch`/sampler/replayer tests): pitch and
  duration correctness at pitch/tempo ratios, onset/attack alignment vs `exact`/tape, one-shot finish and silence
  after, sustain loop, empty/short/malformed finite/no panic, live tempo/pitch/glide/LFO changes, reset/panic, no
  allocation of the engine after construction (app `no_alloc`).
- Machines (`acid-core/tests/sampler.rs`, `poly_sampler.rs`, `replayer.rs`): `HI-Q` vs `LIVE` selection at note-on,
  quality sampled at note-on, `STRETCH` off unchanged, `RE-PLAYER` `REPITCH`/`RESTART` interplay with `HI-Q`,
  pitch/duration of HI-Q output, voice stealing/panic.
- App: `chopper_live.rs`/new `sampler_live.rs`/`replayer_live.rs` face tests for the quality key (LAUNCH LIVE lit,
  toggle HI-Q dark + dirty, stable ids, tooltips, non-learnable/no learn pick, layout at scales); renderer wiring
  (HI-Q chosen renders through the spectral engine/plays correct pitch and duration; LIVE still WSOLA); persist v52
  tests (field order `stretch` → `stretch_live`, round trip, v51 opens LIVE, other kinds default); `no_alloc` test
  for HI-Q sampler chord and re-player over 25 blocks; existing `saved_chopper_control_bytes_are_pinned` unchanged.
- Guide/check pins: strings and pads, performance hit, default LIVE/LIGHT, `STRETCH` off, old sessions open LIVE,
  non-learnable; screenshots capture session; README dependency note.

## What's left to the builder

The exact streaming wrapper/pre-roll/flush algorithm for `HiqStretch`, block/update granularity, the shared quality
catalogue's exact module placement and tip wordings, test fixture/tone choices, and screenshot capture session. The
rulings above (audio-stretch dependency + streaming spectral engine with the documented `Send` wrapper, default
`LIVE`, not learnable, CHOPPER/DRUMS untouched, save v52 `stretch_live`, docs naming strings/pads as the main benefit
and the CPU/reserved-memory performance hit) are this plan's base.
