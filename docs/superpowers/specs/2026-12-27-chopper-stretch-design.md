# The CHOPPER's pitch-preserving `STRETCH` — design

## Intent and why

The CHOPPER's `SPEED` control plays the break at half, normal or double rate by repitching like tape: `HALF` is an
octave down and `DOUBLE` an octave up. The player wants to be able to toggle the device between that tape-style `SPEED`
and a pitch-preserving `STRETCH`: speeding the break up or slowing it down changes its duration while its pitch stays
where it was. The toggle is a new MIDI-learnable device-scoped control; the existing `SPEED` detents stay as they are.

This round is CHOPPER-only. Pitch-preserving time-stretching for the pitched sample players (`SAMPLER`,
`POLYSAMPLER`, `RE-PLAYER`) is recorded in `plans/future/wishlist.md`: there tempo must control duration while the
keyboard controls pitch without changing duration, which needs live per-voice stretching rather than this round's
prepared slices.

## Goals

- Add a `STRETCH` toggle to the CHOPPER face (off at launch) and as the fourth MIDI-learnable device-scoped
  `ChopperControl` target. Lit means pitch-preserving stretch; unlit means tape-style `SPEED`.
- In `STRETCH` mode, the `SPEED` detents keep their names (`HALF`, `NORM`, `DOUBLE`) but change duration with pitch
  preserved: `HALF` plays a slice over twice the time at the same pitch, `NORM` is the original, `DOUBLE` plays it over
  half the time at the same pitch. In `SPEED` mode the existing repitch behaviour is unchanged.
- Choose the mode and speed at note-on: a sounding slice keeps the mode/speed it was struck with, as `SPEED` already
  does. `NORM` in either mode reads the original sample.
- No allocation, locking, decoding or DSP work on the audio callback. The stretched break is prepared on the UI thread
  and published as immutable `Arc` data, and playback in the callback only reads sample buffers.
- The library choice is pinned: **Signalsmith Stretch** (MIT), vendored as header-only C++11 with a tiny C++ shim built
  by `cc`. The project stays MIT.
- Save data moves from `SAVE_VERSION` 48 to 49; old documents open with `STRETCH` off.
- The guide, reference page, fact list and screenshots describe the new key and what it does.

## Non-goals

- No time-stretching for `SAMPLER`, `POLYSAMPLER`, `RE-PLAYER` or `DRUMS`; the pitched-player design is on the wishlist.
- No live streaming stretcher in the audio callback, no per-voice stretcher state, no change to `Voice`'s sample reader.
- No Rubber Band GPL dependency, no licence change, no formant preservation, no continuous stretch ratio or automation.
- No change to `SPEED`'s detent captions, the break banks, the break card's markers, `REPEAT RANDOM` or `BARS`.

## Library choice

Signalsmith Stretch is MIT-licensed, header-only C++11, does simultaneous pitch/time without resampling, is designed
for per-instance real-time use, and has a small surface we need only for fixed-buffer offline stretching. Its sweet spot
is 0.75×–1.5×, so the half/double renditions are at the edge and need an ear check, but it has no explicit transient
detector. The alternatives were:

- **Rubber Band** — better on some transient-heavy material, especially R3, and RT-safe in real-time mode, but
  GPL-2.0-or-later (commercial licence otherwise), would relicense the whole project, and R3 is heavy per instance.
  Not justified while the MIT alternative is adequate.
- **SoundTouch** — LGPL-2.1+, WSOLA-like, around 100 ms time-stretch latency, poor for short slices and attacks.
- **`wsola` pure-Rust crate** — MIT, but its streaming API allocates and it is speech-oriented; smears breaks and
  polyphonic material.
- **`timestretch` pure-Rust crate** — MIT, preallocated processing, but a new large session/CLI stack for a job that
  only needs an offline fixed-buffer stretch.

## Runtime design

CHOPPER slices are fixed and the rates are three discrete detents, so the audio callback does not run a stretcher.

- `acid_core::stretch::stretch_offline(input, sample_rate, playback_rate) -> Vec<f32>` wraps Signalsmith Stretch
  `exact()` for a whole mono buffer. `playback_rate` is output/input rate: `0.5` doubles duration, `2.0` halves it,
  `1.0` copies input; pitch is preserved. It pads very short inputs to Signalsmith's minimum exact length and trims the
  result to the expected length, and falls back to the input copy if the library refuses.
- The app prepares **both** renditions (`0.5` and `2.0`) for the current break sample on the UI thread when `STRETCH`
  is on and the break has no renditions yet (`chopper_stretch::prepare`/`pump`), and publishes them in
  `ChopperBreak.stretch: Option<Arc<ChopperStretch>>`. `pump` is called once per frame in `main` where the sample rate
  is known (after break fills/republishes). Marker edits keep the same sample `Arc` and preserve the prepared
  renditions; a break swap or rate change publishes a new sample `Arc` and drops them.
- The renderer passes the latest break, its renditions and `chopper_stretch()` to the `Chopper` each block: one `Arc`
  compare for the break; unchanged breaks cost one pointer compare, no allocation. `ChopperMachine` stores the
  renditions and a `stretch: bool`; `set_break` clears renditions (the renderer reattaches in the same service call).
- At note-on, `ChopperMachine::start_voice` takes the original slice region from the slice table. In `STRETCH` at
  `HALF`/`DOUBLE`, if the matching rendition exists it scales the slice region by `stretched.len() / original.len()`,
  uses that rendition and `NATIVE_HZ` so pitch is unchanged; `NORM` uses the original at `NATIVE_HZ`. In `SPEED`, or
  when the rendition is missing (not yet prepared), it falls back to the original at `NATIVE_HZ * speed_ratio`. The
  slice mapping is uniform because the whole break is stretched on one time axis.
- `TUNING` and rack `TRANS` continue to act on the voice as they always have; the new guarantee is across the `SPEED`
  detent in `STRETCH` mode.

## Face, state and learning

- `ChopperControl::Stretch` is appended after `Amount` in `ChopperControl::ALL` so the existing saved-target bytes
  (Speed=0, RepeatRandom=1, Amount=2) keep their meaning; Stretch is 3 and pinned in the bytes test. Label `STRETCH`,
  toggle target, not pickup, `ON`/`OFF` value text, tip title `STRETCH`.
- Face: a `STRETCH` key in the left side of the performance band's upper row (where the RE-PLAYER keeps
  `REPITCH`/`RESTART`), labelled `STRETCH`, lit when on, default off; it is a learnable target with the same learn
  outline/`LEARN` pick flow as the other chopper controls. Shipped controller templates are unchanged (the standing
  ruling for device-specific controls).
- State: `SharedState::chopper_stretch: AtomicBool`, `chopper_stretch()` / `set_chopper_stretch(bool)`, default
  `DEFAULT_CHOPPER_STRETCH = false`.
- Save: `SavedChopper.stretch: bool` appended after `bars`, serde default false; `SAVE_VERSION = 49`; v48 documents
  open with it false; `SavedTarget::Chopper` index 3.

## Constraints

- The audio callback allocates nothing and calls no C++/library code; `no_alloc` covers a stretching CHOPPER.
- Exhaustive matches on `ChopperControl` and `DeviceKind` have no `_` arms; ASCII captions only, no font glyphs.
- Signalsmith Stretch and Signalsmith Linear headers ship with their MIT licence files; README records the dependency
  and the C++ build requirement (the `cc` build-dependency compiles the shim optimised even in dev/test because the
  upstream header warns debug builds are up to 10× slower).
- The guide and `docs/guide/check.sh` travel with the change; the CHOPPER face screenshot and help card are retaken if
  their previous contents no longer describe the face.

## Approaches considered

- **Per-voice streaming stretcher in the audio callback.** Rejected for CHOPPER this round: Signalsmith's default STFT
  window is ~0.12 s and Rubber Band adds 10–43 ms start delay, which would delay or smear drum slice attacks; ten
  streaming instances also cost ten times the CPU. Reserved for the pitched players in the wishlist.
- **Render one broken-apart slice at a time on demand from the UI thread.** Rejected: a whole-break rendition is one
  call, keeps neighboring audio context at slice edges, and maps slices uniformly.
- **Compute both renditions at load time for every break.** Workable, but spends UI time on tape-only users and test
  fixtures; the UI-thread pump prepares lazily when `STRETCH` is on and reuses the cache.
- **Make `SPEED` a five-detent control (`HALF/NORM/DOUBLE/HALF-STRETCH/...`).** Rejected: the player asked for a
  separate toggle, and the toggle stays independent of the speed detent and learnable as its own target.


## Amendment (2026-12-27): tempo extra and the mode caption

Play testing found that `SPEED`'s absolute detents and the session tempo needed to be independent controls, and that the
mode key's fixed `STRETCH` caption was misleading. This amends the face/runtime section above:

- `SPEED` stays absolute: `HALF = 0.5`, `NORM = 1`, `DOUBLE = 2`. The rack tempo is extra: it scales the playback rate
  relative to the app's default 130 BPM (`tempo_speed = bpm / 130`). In `SPEED` mode raising tempo raises pitch as well
  as speed; in `STRETCH` mode it changes duration with pitch held, while `TRANS`/`TUNING` shift pitch without changing
  duration.
- `ChopperStretch` therefore carries the controls' key (`speed`, `tempo_bpm`, `tuning_knob`, `transpose`, `sample_rate`)
  and one stretched sample for the current controls; `chopper_stretch::prepare` refreshes it when any key field changes.
  `start_voice` rejects a stale/wrong-length rendition and falls back to tape speed.
- The mode key's caption reads `SPEED` when off (the launch state) and `STRETCH` when on; its tooltip follows.

- This amendment supersedes the earlier "`NORM` uses the original sample" rule: `NORM` plays the original sample only
  at the neutral key (default tempo, centred `TUNING`, zero `TRANS`); at any other key it uses the prepared rendition so
  duration scales with `1 / tape_speed` and pitch with `pitch_ratio`.
