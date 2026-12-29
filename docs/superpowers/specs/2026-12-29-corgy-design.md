# CORGY — a Korg M1-style PCM workstation voice

## Intent

Add an eleventh device kind, **CORGY**, inspired by the 1988 Korg M1 AI synthesis
workstation. It brings the M1's PCM-multisound voice architecture to the rack: two
oscillators (single or double programs), 16 voices single / 8 voices double, a
non-resonant low-pass VDF with a 6-stage envelope, VDA with a 6-stage envelope,
pitch EG, pitch/VDF MG LFOs, velocity and keyboard tracking, and a self-authored
hybrid sample bank. It uses the shared patch-card/import seam and the shared
curated face shape.

This is a **functional compatibility** round (Option A), not a bit-accurate
emulation: the 143-byte M1 program parameter layout and its 7-in-8 SysEx packing
are the patch model, so ordinary M1 program dumps can be imported and round-trip
byte-for-byte, while the engine renders the parameters in floating point at the
device sample rate.

The player's rulings for this round:

- **Name/branding:** face, picker and module are `CORGY`; neutral UI captions,
  no "Korg" or "M1" in UI controls. The guide/CREDITS name the inspiration and
  disclaim affiliation.
- **Banks:** a self-authored `TakkaCorgy` 32-program starter bank plus a hybrid
  sample bank: clearly licensed CC0 recordings already shipped in the repo
  (`kits/samples`, `kits/808`, credited in `kits/CREDITS.md`) plus self-authored
  synthesised PCM multisamples. Every sample's source and licence is recorded in
  `corgy_banks/CREDITS.md`. No Korg ROM samples, ROM dumps or factory program
  data are shipped. `/home/ian/Downloads/1491.syx` was examined and found to be
  a Korg M1 All Data Dump containing factory preload data; it is not bundled or
  committed, but the import seam can read a player-supplied all-data dump.
- **Scope:** single and double programs with the full AI voice path, program
  SysEx import (0x40 single, 0x4C all-program, 0x50 all-data extraction), and
  the rack's existing rolls/patterns/songs/effects. No combis or multitimbral
  parts, no drum mode/kits, no M1 sequencer, no M1 internal effects processors,
  no aftertouch/joystick live control.
- **MIDI learn:** deferred — no new CORGY-specific `PerformanceTarget` variants
  or shipped template rows; shared controls keep their existing device-scoped
  targets.

## Research record

- Korg M1 Owner's Manual / Service Manual: AI synthesis, 16-voice single /
  8-voice double, 100 multisounds + 44 drum sounds, non-resonant VDF, 6-stage
  VDF/VDA EGs, pitch EG, pitch/VDF MGs, 8-part combis, two effects processors,
  100 programs/combis, 8-track sequencer.
- Sound On Sound, "A Beginner's Guide to Korg's AI Synthesis" (Apr 1990) and
  "Korg M1 (Retrozone)" / "Korg M1R" reviews (Jul 1989): voice path, no
  resonance, parameters and effects character.
- MAME `src/mame/korg/korgm1.cpp` (BSD-3-Clause): 4 MB 16-bit PCM at 48 kHz,
  TG/VDF/MDE custom chip notes, 16-bit Burr-Brown DAC.
- monstrous-media/patchwork (MIT): documented M1 program SysEx packing
  (7-in-8), 143-byte parameter offsets/ranges, multisound/drum-sound/effect
  lists and program dump functions (0x40 / 0x4C / 0x10 / 0x1C).
- `/home/ian/Downloads/1491.syx`: Korg M1 All Data Dump (function 0x50),
  49,791 bytes; 7-in-8 packed payload with 861-byte global data, 100 combis
  (124 bytes each), 100 programs (143 bytes each) and sequence data. Decoded
  program names are Korg factory preload names (`Universe`, `Piano 16`,
  `Organ 2`…) and combo names (`FilmScore`, `Pankala`, `Rondo'`…), matching
  SysExDB #3977 "M1preld"; SysExDB #1491 carries no author/licence grant.
  Treat as Korg factory preload data: never commit or bundle it.

## Goals and non-goals

- `DeviceKind::Corgy` (caption `CORGY`), appended after `Ceazy` (11 kinds),
  poly/chord-roll device (`has_roll: true`, `roll_face: RollFace::Chords`,
  `has_lfos: false`, `accepts_midi_fx: true`, `has_kit`/`has_patch`/`has_sample`
  false, `patch_folder: None`).
- `acid-core::corgy`: 143-byte packed program and typed M1 parameter accessors;
  Korg 7-in-8 SysEx codec for program, all-program and all-data messages; the
  48-entry `Multisound` catalogue with M1 slot mapping; functional AI voice
  engine and polyphonic machine reusing `PolyPlayer`/`PolySurface`; no
  allocations in render.
- `acid-app`: `TakkaCorgy` 32-program original starter bank; hybrid CC0 +
  self-authored multisample bank compiled at the engine rate; CORGY bank
  catalogue, curated face over the shared layout primitives, shared patch card
  adapter, `IMPORT SYSEX` user banks in `<data>/corgy`, `SavedCorgy` appended
  to the save file (`SAVE_VERSION` 58), and all exhaustive `DeviceKind` arms.
- Guide: new `38-the-corgy.md`, reference/kind/face counts, `check.sh` pins,
  fresh screenshot and `img/README.md` row.
- **Non-goals:** no Korg ROM/factory data or samples; no bit-accurate TG/VDF
  chip emulation; no combis/multitimbral parts; no drum mode or drum-kit
  assignment; no M1 sequencer; no M1 internal effects DSP (effect bytes are
  preserved in imported programs, rack effects supply sound); no live
  aftertouch/joystick; no M1 SysEx export or live MIDI dump/request; no MIDI
  learn targets or shipped template changes for CORGY-specific controls.

## Anti-goals

- Copying Korg ROM samples, factory program/combination data, or `/1491.syx`
  into the repository or tests.
- Claiming Korg/M1 affiliation or putting Korg trademark branding on the face.
- A lying `RESONANCE` control (the real M1 VDF has none), or a face control
  that edits a field it does not name.
- A second hand-kept catalogue/position map, a `_` arm on a catalogue enum, a
  new test harness copy, or a lock/allocation on the audio path.
- Silently rewriting imported M1 program bytes: untouched bytes round-trip.

## The design

### Core program model and codec

`PackedCorgyProgram(pub [u8; 143])` is the canonical raw program; names are 10
ASCII bytes at offsets `0..=9`. `CorgyPatch` wraps the packed bytes and carries a
display `name: String` (initialised from the bytes; app resolution may set a
bank-unique display name without altering raw bytes). Typed setters rewrite only
the field bytes they own.

Offsets follow the M1 Program Parameter Dump (owner's manual / Patchwork):
- 0..9 name; 10 osc mode (0 single, 1 double, 2 drums preserved raw); 11 assign
  bit0 mono + bit1 hold; 12/13 osc1 multisound/octave; 14..18 osc2 multisound/
  octave/interval/detune/delay start; 19..22 pitch MG flags/freq/delay/intensity;
  23..26 vdf MG; 27..31 aftertouch; 32..37 joystick; 38..46 effects 1/2 types,
  balances, output pans, routing; 47..62 effect parameter bytes.
- Voice 1 at 63..=102, voice 2 at 103..=142 (40 bytes each): pitch EG 8 bytes;
  VDF 7 bytes; VDF EG 8 bytes; VDA 6 bytes; VDA EG 7 bytes; EG time switches
  4 bytes.

Public catalogues (each `ALL`/`index`/`from_index`, no `_` on catalogue enums):
`OscMode { Single, Double }`, `Octave { Down16, Normal8, Up4 }`,
`MgWave { Triangle, SawUp, SawDown, Square }`, `Oscillator { One, Two }`, and
`Multisound` (48 samples: 32 pitched + 16 percussion; each has `name()`,
`m1_slot()`, and `Multisound::for_m1_slot(u8)` is the single mapping from the
M1's 100 internal multisound numbers to our bank, with falls back for slots we
do not sample). The 48 variants and M1 slots are pinned in the plan's Task 1.

`CorgyPatch::amp_env()` maps OSC1's VDA EG (attack time, decay time, sustain
level, release time, each /99 into `0.0..=1.0`) to `AmpEnvSettings`, the seed
for the shared `ADSR` box. `default_patch()` is `CORGY INIT`.

`acid-core::corgy::sysex`:
- `pack`/`unpack` Korg 7-in-8 (leading MSB byte + 7 data bytes per group).
- `parse_sysex(&[u8]) -> Result<ImportedCorgyPrograms, SysexError>` accepts:
  * program dump `F0 42 3n 19 40 <164 packed> F7` -> 143 bytes (170 wire bytes);
  * all-program dump `F0 42 3n 19 4C 00 <16343 packed> F7` -> 100 programs;
  * all-data dump `F0 42 3n 19 50 <3 preamble> <packed> F7` -> extract the 100
    programs at the standard layout offset (861 global + 100×124 combis, then
    100×143 programs); reject when the unpacked layout is not the standard
    full-size one;
  * concatenated messages; other manufacturers/functions/lengths/bad packing
    rejected with a typed error, never cross-parsed.
- `encode_single(&PackedCorgyProgram) -> [u8; 170]` and
  `encode_all(&[PackedCorgyProgram]) -> Vec<u8>` (100 programs) for round-trip
  tests.

### Engine

`CorgyBank` holds, for each `Multisound`, a small list of decoded `sampler::Zone`
zones (sample, root, key range, loop region). The app compiles it at the engine
rate; core tests build small synthetic banks. The engine maps a program's OSC
multisound byte to `Multisound::for_m1_slot` and selects the zone for the note.

Voice path per oscillator: sample playback with linear interpolation and loop
support; pitch = MIDI note + octave (16'/-12, 8'/0, 4'/+12) + OSC2 interval and
detune + pitch EG + pitch MG + rack transpose; pitch EG (start/attack/decay/
release); non-resonant low-pass VDF (cutoff 0..99 mapped exponentially, 2-pole,
EG intensity, keyboard tracking center/intensity, velocity sensitivity, VDF MG,
EG time modulation switches); VDA (level, velocity sensitivity, keyboard track,
6-stage VDA EG, EG time switches); shared `ADSR` macro override over both
oscillators' VDA envelopes (while the box equals OSC1's `amp_env()` seed the
native 6-stage VDA EGs play; moving it overrides both until another voice is
loaded); OSC2 delay start; pitch MG and VDF MG (waveform, frequency, delay,
intensity, osc1/osc2 enable, key sync); velocity. Single mode = 16 voices,
double = 8 voices, with dynamic allocation and quietest/oldest stealing; mono
assignment plays one voice (last-note priority); hold ignores note-off until
panic/note_off_all. Drums-mode raw programs fall back to single-oscillator
playback of OSC1's mapped multisound (documented limitation).

The machine exports the same surface as `Ceazy`: `new(sample_rate, patch, bank)`,
`set_patch`, `set_bank`, `set_amp_env`, pattern/transport/transpose/midi_fx/
note methods, `render`, `render_stereo`, `sounding`, `pan` (centre),
`held_into`, and `Corgy` wrapping `PolyPlayer<CorgyMachine>`. No allocation or
lock on the render path.

### Sample bank and starter programs

`corgy_samples.rs` builds `Arc<CorgyBank>` from:
- existing CC0 `kits/samples` recordings (via `sampler_patches::POOL`) and the
  CC0 `808` kit WAVs for the 16 percussion multisounds;
- self-authored procedural PCM waves generated in Rust at the engine rate for
  the remaining synth/digital/keys sounds (piano, DWGS piano/bass/bell,
  saw/square/pulse, etc.).

Every one of the 48 multisounds has zones covering MIDI 0..=127. CREDITS records
all sources and licences; no Korg data.

`corgy_patches.rs` holds 32 original programs (`TakkaCorgy`), names <=10 ASCII,
all in the M1 143-byte layout. `CORGY INIT` first; `HOUSE ORG` (modelled on
Organ 2), `PIANO STAB` (modelled on Piano 16) and `STARFIELD` (pad modelled on
Universe) plus original basses, keys, strings/brass, pads, bells, leads and FX.
No Korg factory bytes or program names copied.

`corgy_banks.rs` mirrors `ceazy_banks`: `TakkaCorgy`, imported user banks,
`resolve`, `has_voice`, `missing_notice_with`, `fill_if_silent_with` (preserving
a moved `amp_env` on load), and unique display names for imported programs
(program name when usable, `VOICE nn` fallback, deduped with numeric suffix).

### Face

Curated shared shape (same primitives as CEAZY: `layout::knob_rows`, `boxed`,
`row_env`, `stepper`, `arrow_selector`):

- tone row: six dials + one selector (`MODE`)
  * dials: `CUTOFF` (OSC1 VDF cutoff 0..99), `VDF EG` (OSC1 VDF EG intensity
    0..99), `KEY TRACK` (OSC1 cutoff kbd track -99..+99), `VEL SENS` (OSC1 VDA
    velocity sens -99..+99), `P MG INT` (pitch MG intensity 0..99), `V MG INT`
    (VDF MG intensity 0..99)
  * selector: `MODE` — `SINGLE` / `DOUBLE`
- shared `ADSR` box: live macro over the oscillators' VDA envelopes, seeded from
  OSC1's VDA EG (same ruling as CEAZY; moved box persists through `SavedDevice.
  amp_env`).
- box `OSC`: pickers `OSC 1`, `OSC 2`, `INTERVAL` (-12..+12) and keys `MONO`,
  `HOLD`.
- box `MOD` (second box): pickers `OCT 1`, `OCT 2` (16'/8'/4'), dial `DETUNE`
  (OSC2 detune -50..+50 cents), keys `P SYNC`, `V SYNC` (MG key sync toggles).
- patch-only: all EG times/levels (6-stage VDF/VDA, pitch EG), MG freq/delay/
  waveform/osc enables, VDF/VDA keyboard and velocity time switches, OSC2 delay
  start, aftertouch/joystick and effects bytes (preserved from imports).
- heading opens the shared `CORGY PATCH` card (`BANK: TakkaCorgy`, imported
  banks, `IMPORT SYSEX`); `CardAnswer::{Play(CorgyVoice), ImportSysex}`.

### Save file and import

`SavedCorgy { patch: Option<String>, bank: String }` appended after `ceazy`,
default bank `"corgy"`; `SAVE_VERSION` 58; no legacy aliases. `SavedCorgyBank {
name: String, voices: Vec<PackedCorgyProgram> }` in `<data>/corgy/*.json`.

`import_corgy_sysex(data_dir, source)` reads the file, parses 0x40 / 0x4C / 0x50
messages, sanitises the bank name from the file stem, lands beside a taken name
(`NAME 2`) and writes atomically. Names are derived from the 10-char program
name when usable, else `VOICE nn`, deduped. Notices: `imported N CORGY voices
from <bank>` / `could not import SysEx: <reason>`. Imported voices never
overwrite and raw program bytes are preserved.

## Global constraints

- Accuracy Option A: functional float AI synthesis; no bit-accurate chip
  emulation, no Korg ROM/factory data. Record reference sources (Patchwork MIT,
  MAME BSD-3) in `rust/crates/acid-core/NOTICE`.
- Names: face/module `CORGY`; no "Korg"/"M1" in UI captions; compatibility prose
  only in guide/CREDITS with non-affiliation disclaimer.
- Catalogue rules: one catalogue per control kind; `ALL`/`index`/`from_index`
  derived; no `_` arms or `==` on catalogue enums; one field mapping per
  control; no hand-kept second list; no new test harness copy; ASCII captions;
  no font glyphs except `…` via `ui::text::fit`.
- Audio path: no locks or allocations in render; patch/bank swaps via `Arc`
  pointer compare per block.
- Save file: `SAVE_VERSION` 58; `tests/persist.rs` byte/JSON pins updated.
- Guide: page/reference/pins/screenshot updated with the documented Xvfb recipe;
  no owned app or Xvfb left running.

## Review Focus

1. **Byte fidelity and SysEx:** every imported program round-trips through
   parse -> encode byte-for-byte; 0x40, 0x4C and synthetic 0x50 parse; wrong
   manufacturer/format/length/bad packing rejected; no Korg factory data in
   the tree; `/1491.syx` never committed.
2. **Voice behaviour:** single 16 / double 8 polyphony with stealing; two
   oscillators, detune/interval/octave/delay-start, non-resonant VDF cutoff/EG,
   6-stage VDA EG, pitch EG, MGs, velocity/keyboard tracking, mono/hold;
   shared ADSR seed vs moved override and save/load preservation; no allocations
   in render.
3. **Face and catalogue discipline:** every face control maps one field and
   reads/writes what its caption says; no lying RESONANCE; exhaustive
   `DeviceKind`/`SavedDevice` arms; MIDI learn unchanged/template rows
   unchanged; shared card reused.
4. **Samples/provenance:** every multisound audible and covered; all samples
   self-authored or CC0 with CREDITS entries and URLs; starter bank original,
   distinct <=10-char ASCII names, `CORGY INIT` first; imported names unique.
5. **Plumbing and docs:** `SAVE_VERSION` 58, old pins updated only where the
   format/kind-count changes; 11-kind picker, chord-face count 7, guide/check
   pins/screenshot current; no owned processes left running.
