# FM golden fixtures

These `.hex` (128-byte DX7 packed voice) and `.i32` (little-endian signed
32-bit raw blocks) files pin the Rust FM core against the Apache-2.0
MSFA/FM1 reference.

- Reference: `m-vave/fm1_open` commit
  `1c93fc6b3cf8a121b0cd1f96c117583972779087`, files `web/synth/dx7note.c`,
  `dx7core.c`, `dx7env.c`, `dx7lfo.c`, `dx7pitchenv.c` and their Apache-2.0
  headers, plus the reference's fixed-point math support files. The
  reference was cloned to `/tmp` purely as a development oracle and was not
  committed; only this directory's numeric fixtures and original Rust port
  are in the repository.
- Timeline for every fixture: sample rate 44100, MIDI note 60, MIDI velocity
  100, `blocks_down = 16` 64-sample blocks with the key down, then key-up and
  `blocks_up = 12` blocks (28 blocks, 1792 raw `i32` samples = 7168 bytes).
- Control state: `pitchbend = 0x2000`, `opswitch = 0x3f`, pitch bend range
  12/12, `eg_mod = 127`, no pitch/amp modulation wheel input, zero mod cache.
- Harness: expand the 128-byte packed voice to the reference's 156-byte
  expanded layout (set `patch[155] = 0x3f`), initialise with
  `dx7pitchenv_init(64, 44100)`, `freq_lut_acquire(44100)`,
  `dx7lfo_reset(&lfo, patch + 137, 44100, 64)`, `dx7lfo_keydown(&lfo)`,
  `dx7note_init(&note, patch, 60, (100 * 100) >> 7, 0)`; for each block call
  `dx7lfo_getsample` / `dx7lfo_getdelay`, zero the 64-sample output buffer,
  call `dx7note_compute_64(&note, out, scratch, lfo_val, lfo_delay, &ctrl,
  &mod)`, and write the 64 `int`s little-endian. Call `dx7note_keyup` before
  block 16.
- Build command (from a pinned checkout in `/tmp/fm1_open`; `cc` with
  `-I third_party/synth -I sdk/include -I web/synth` and the sources listed
  above plus `web/synth/dx7math.c`, `web/synth/fixed.c`) and run it for each
  `.hex` with `60 100 16 12 44100 NAME.i32`.
- Fixture voices (all original test data):
  - `algo01_ratio` — algorithm 1, feedback 0, ratio operators.
  - `algo04_fb` — algorithm 4, feedback 6, full sustain levels (exercises
    the special feedback path).
  - `algo06_fb` — algorithm 6, feedback 7.
  - `algo32_fb` — algorithm 32, feedback 5.
  - `fixed_mode` — algorithm 16, fixed/ratio mix, detune, fine, keyboard
    level and rate scaling.
  - `pitch_env_lfo` — algorithm 11, pitch envelope movement, LFO delay/sync/
    sine modulation and amp-mod sensitivity operators.
- `tests/fm_core.rs` reads these files directly; `cargo test` needs no
  network and no C compiler.
