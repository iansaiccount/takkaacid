# The sampler — a third machine kind, a patch box, and the seam phase two uses

The player's request, in their words: a **sampler as a new device type** with "the existing 303 style envelope, cutoff, resonance etc…
some lfos with routing and keyboard mapping of multiple samples", a "great user journey", and "about 16" really nice default patches. This
document is the design for that, cut to a **patch box first** — the sixteen ship with the app and are the first journey — with
**bring-your-own-samples designed for now and built next phase**.

That last clause is the reason this document is longer than the feature. A sampler's expensive part is not playing a sample; it is
*sample identity* — what a zone points at, what happens when it is gone, and what a saved song has to carry. Getting that shape right once
now is what makes phase two an addition rather than a rewrite.

## The player's calls, and the two that took a second round

In the conversation that produced this (2026-12-12): the 303's envelope, cutoff and resonance shape the sample; "some LFOs with routing";
keyboard mapping of **multiple** samples; a **patch box first**; bring-your-own **designed for now, built next**.

The two that took a second round, and their answers:

- **The knobs are the machine's, not the zones'.** One set of seven per device, and the mapped zones are "purely to let us change the
  sample" — so a zone is a key range and a sample, and nothing else.
- **The sampler is polyphonic.** The player's word: "it needs to be polyphonic". That is what makes the drum machine the right *skeleton* for
  it (see `## The how`), and the 303 the right *sound*.

## What is already here, and what is not

| Piece | Today | For a sampler |
|---|---|---|
| A **polyphonic sample player** | `drums.rs`: `DrumMachine` runs sixteen `DrumVoice`s a block, each an `Arc<[f32]>` through an ADSR and a `MultimodeFilter`; allocation-free, with a `no_alloc` window | the **pool shape** — voices, publishing, rendering. Its per-voice `tune` is not pitch-by-note, and its voices are one per drum rather than allocated, so allocation and stealing are new |
| The **303's tone** | `voice.rs`: an envelope-modulated `MultimodeFilter`, an accent pulse, glide (`current_hz`/`glide_target_hz`), velocity and tuning, over an `Oscillator` — with nine test files around it | the **sound**: the same tone stage with a sample reader where the oscillator was |
| Decoding | `wav::decode(bytes, rate)` → `Arc<[f32]>`, resampled **off** the audio path | reuse unchanged |
| Bundled sounds | factory kits are `include_bytes!` (`kits.rs`) | reuse unchanged |
| Publishing | `adopt_kit` stores an `Arc` through an `ArcSwap`; `Machine::Drums` keeps the last `Arc` so an unchanged kit is one refcount compare | `adopt_patch` for an `Arc<CompiledPatch>` |
| Sequencing | `sequencer::Performer { step, release, render, arm }` — the 303's `Voice` reads the note, the drums read the masks | a `SamplerMachine` implements the same four methods |
| The kind | `DeviceKind` is a two-entry catalogue with every `match` written out | a third variant, and the compiler walks the sites |

What does **not** exist: pitch by note across a mapped range, **polyphonic note state** (the keyboard's note is one shared pair, and
`AudioRenderer` returns early for anything but a 303 — so getting MIDI to the sampler is real work), any LFO as a module (`chorus.rs` and
`phaser.rs` each carry their own internal one), and allocation with stealing.

## Goals

- A third kind, `SAMPLER`, in the picker, the rack, the strip, the save file and the book, with `Device::default_name` and a colour like
  every other machine.
- **A patch box**: sixteen patches, playable on the first launch of a device with nothing else done.
- **Keyboard mapping of multiple samples**: a patch is 1..=8 **zones**, each a key range and a sample with a root key, so the instrument is
  in tune across the keyboard rather than a stretched tape.
- **The 303's tone** over the sample: `TUNING`, `CUTOFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`, envelope-modulated, accented, glided.
- **Polyphony of ten voices**, from the keyboard and from a sequence, stealing the quietest.
- **Two LFOs with routing**: rate, shape, one destination each, depth.
- Nothing allocated or locked on the audio path; `tests/no_alloc.rs` gains a sampler window.

## Non-goals (this phase)

- **Loading a WAV the player chooses.** Phase two — the seam is `## The seam phase two uses`.
- Shaping a zone: the tone is the machine's, so `ZONE` picks a sample to hear, it does not edit one.
- Editing, trimming, normalising or looping a sample from the face; loop points are patch data.
- Velocity layers (the step's velocity and accent drive level and filter, as on the 303).
- Slicing, time-stretch, or separating pitch from time.
- Teaching the sampler's tone knobs to a controller (`VOLUME` learns like every machine's; the rest do not, as the drum machine's dials do not).
- Per-voice sends, per-zone effects, a second LFO page.

## Anti-goals

- **A mapping editor before a single patch plays.**
- **A face that needs a page.** The LFOs are one row, the zones are one knob, the patch is one card.
- **A saved song that depends on a file existing.** Phase one's patches are compiled into the binary.
- **A second copy of the 303's tone.** If the sampler's filter does not sound like a 303's, the feature has failed its own request.

## Constraints

- **`SAVE_VERSION` 21** — `SavedDevice.sampler` is new; every field `#[serde(default)]`, so a version-20 document opens with every sampler on
  the first factory patch, both LFOs flat.
- **No allocation, no lock on the audio path.** Samples resolve where a patch is published; `Arc` swaps are what `adopt_kit` already does.
- **One catalogue per kind of control**: `DeviceKind` gains a variant; `SamplerKnob`, `Lfo::Dest` and `Lfo::Shape` are catalogues with `ALL`
  and derived indices; every `match` on them written out, no `_` arm, no `==`.
- **`Knob::ALL` is the acid's and stays the acid's.** The sampler's seven labels are its own catalogue drawn by its own face; `row_knobs` is
  not bent to serve two machines.
- **A `tips::Control` for every pointer-landable control** the face adds, each with a named `egui::Id`.
- **The save file is a contract**: factory patches are *code*, so a session stores a patch **name**; the player's own zones (phase two) are
  the only sample data a file ever carries.
- **Tests through the panel**: a face feature is tested through `draw_panel` in `tests/*_live.rs`.

## Approaches

### A. How a sample maps to the keyboard

| | How | What it trades |
|---|---|---|
| **A1** | One sample stretched across the keyboard | A Mellotron's charm and limit; the sixteen patches become one instrument in sixteen settings. |
| **A2** | **Zones: 1..=8 key ranges, each a sample and a root key** | What "multisample" means on an Akai or an E-mu. Costs a zone table in the patch, and a rule for the gaps. |
| **A3** | Zones plus velocity layers | Doubles the sample count for what the step's accent already approximates. |

**A2**, and the gap rule is decided: **no gap** — a zone's range runs to the next zone's low key minus one, and the last to the top.

### B. What the seven knobs are

| | How | What it trades |
|---|---|---|
| **B1** | **Six of the acid's meanings plus a sample chooser** — `TUNING`, `CUTOFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`, `ZONE` | One face a 303 player can already drive; the seventh knob turns through the patch's samples so you can hear each one. |
| **B2** | A sampler-specific set (sample start, loop…) | A second parameter layer for a machine nobody has played. |
| **B3** | A macro per patch | A third layer on top of the two this round adds (`zone`, LFOs). |

**B1** — and the player's ruling closes what B1 left open: the six are the **machine's**, one set per device. `ZONE` chooses which sample of
the map you hear; it shapes nothing.

### C. The LFOs and their routing

| | How | What it trades |
|---|---|---|
| **C1** | Fixed destinations | Not what the player asked for. |
| **C2** | A 2 × 4 matrix | Eight depths and a grid nobody learns. |
| **C3** | **Two LFOs, each rate + shape + one destination + depth** | Eight cells in one row — the strip's idiom; one destination at a time, like the drum face's filter key. |

**C3.** Destinations `PITCH` (±12 semitones), `CUTOFF` (±4 octaves), `AMP` (±0.5), `PAN` (±1); shapes sine, triangle, square, saw; the two LFOs
**run free**, not retriggered by a note. Depth is a saved knob position `0..1` mapped per destination.

### D. Where the voice comes from — the round's real decision

| | How | What it trades |
|---|---|---|
| **D1** | Start from `DrumVoice` alone | Polyphony, sample playback and publishing for free — and a drum machine's tone: no glide, an ADSR the kit sets, no 303 filter feel. The sixteen patches would sound sampled, not played. |
| **D2** | Start from `Voice` alone | The 303's tone exactly, and no polyphony at all: `Voice` is one gated note owned by `Engine`, its `release` closes a single gate, and it has no note identity. Ten of them is a pool written from scratch. |
| **D3** | **The drum machine's pool, the 303's tone, and one seam between them: `Voice` gains a source** | `Voice` keeps its tone stage (envelope-modulated filter, accent pulse, glide, velocity, tuning) and takes an `enum Source { Oscillator, Sample }`. `Engine` owns one with an oscillator; the sampler owns ten with sample readers, plus note ids and stealing. One copy of the tone, the drum machine untouched, and nine test files proving the 303 did not move. |

**D3**, the player's steer — "based on the 303 and everything else starts from there" — with the drum machine's polyphony as the skeleton. A
sample reader is a `position` and a `ratio`; `glide` then makes `slide` a pitch slide and the accent pulse makes an accent an accent,
which is precisely the character the sixteen patches are for.

### E. Pitch character

| | How | What it trades |
|---|---|---|
| **E1** | **Varispeed with linear interpolation**, soft loop crossfade on sustained patches | Speed and pitch together, as tape does; aliasing at the top of a stretch is a sound, and `DRIVE`/`CRUSH` are downstream for anyone who wants more. |
| **E2** | Windowed-sinc | Cleaner, more arithmetic, and a quality knob nobody asked for. |

**E1.**

## The how

**`acid-core/src/voice.rs` — the seam.** `Voice` gains a private `enum Source { Oscillator(Oscillator), Sample { sample: Arc<[f32]>, position: f32 } }`
and keeps every other field it has: `amp_env`, the envelope-modulated filter, `accent`, `current_hz`/`glide_target_hz`/`glide_coeff`,
`base_hz`, `tuning_semitones`, the struck level. `note_on(hz, velocity, accent)` sets the source's ratio (`hz / root_hz` for a sample), and
the render loop advances whichever source it holds. `Engine` builds `Voice::oscillator()`; nothing else about the 303 changes, and
`tests/voice_*.rs` and `tests/accent.rs` are the net that says so.

**`acid-core/src/sampler.rs` — the machine.**
- `SamplerVoice` = a `Voice` with a sample source, plus its zone's `level` and its note id.
- `SamplerMachine` — **ten** voices and ten note ids. Implements `Performer`: `step` takes a voice (last-note priority over the sequence's
  own previous note), `release` releases it, `arm` clears the glide, `render` sums. Polyphony lives in two places beyond the sequence: the
  performed note set (below) and the release tail of the note before.
- Stealing: the lowest envelope level, then the oldest (`age` counter in the machine, not in `Envelope`).
- `Sampler` = a `Sequencer` and a `SamplerMachine`, as `Drums` is a `Sequencer` and a `DrumMachine`.
- `Lfo` — phase, `rate_hz(input)`, `shape`, `sample() -> f32` in `-1..=1`, advanced once per sample; `param::lfo_rate_hz` already exists.
- `Patch` (data: zones of `SampleSource` + root + range + level, a name, six launch positions) and `CompiledPatch` (each zone's resolved
  `Arc<[f32]>`). Resolution happens where a patch is published.

**The note set, in `acid-app`.** `SharedState`'s single note pair becomes a small **note set** per device — eight slots of atomics. The
**303 reads the last** note in it (last-note priority, exactly today's behaviour through a different door) and the **sampler reads all of
them**; the MIDI handler writes the set once. This is the one change to a shared type, and it is what makes "polyphonic" a property of the
machine rather than a special case in `AudioRenderer`.

**`acid-app` — the device.**
- `DeviceKind::Sampler`, a `Machine::Sampler { sampler, patch: Arc<CompiledPatch> }` arm (the compiler enumerates every site), and
  `SharedState::adopt_patch` beside `adopt_kit`.
- `sampler_patches.rs`: the pool and the sixteen patches, in code beside `kits.rs`'s factory table.
- **Who compiles a patch**: `main`, which already owns decoding for kits — on a device being added, on a patch being chosen, and on the
  rate change that reloads kits today. A `CompiledPatch` is never built on the audio thread.
- `ui/sampler_panel.rs`: the seven sampler knobs, the step row and the switch row as the 303 has them (a sampler plays the same `Pattern`,
  so the step editor, clipboard, `REVERSE`, `TRANS +-`, `GRID` and the octave keys work untouched), **one row of eight cells in the band the
  acid gives its performance row** — `DEST`, `RATE`, `SHAPE`, `DEPTH` twice — and the patch name as the heading, opening a card of the
  sixteen, exactly as an effect's heading opens the picker.
- `persist`: `SavedDevice.sampler: SavedSampler { patch: Option<String>, zone: u8, lfos: [SavedLfo; 2], tone: [f32; 6], zones: Vec<SavedZone> }`
  — all `#[serde(default)]`, `zones` empty in this phase — plus `SAVE_VERSION` 21, and `sanitize` opening the first factory patch for a name
  nobody ships.

**Choosing a patch** writes the name **and** its six launch positions, as `EffectKind::launch()` seeds a kind change — a patch is a sound,
not only a sample set — clamps `zone` to the new patch's zone count, and leaves `volume` and both LFOs alone: those are the machine's.

**The book**: a new page for the machine, reached from the picker's page and from the drum machine's, with the sixteen patches named
because a player picks by name; the reference page's words; the picker; pictures; `check.sh`'s pins.

## The seam phase two uses

Phase two is "bring your own": four decisions here make it an addition.

1. **A sample is a `SampleSource`, not a name.** `Bundled(&'static str)` now; `File(PathBuf)` next, through the same `wav::decode`. Every
   consumer matches on the enum, so the compiler names the sites.
2. **Saved zones exist now, empty.** `SavedSampler.zones: Vec<SavedZone>` is written as `[]` (skipped when empty); a user patch is a name
   plus that list.
3. **A missing sample is silent and says so, not a dropped zone** — `state::a_live_source`'s rule applied to samples: the range and the name
   survive, the zone plays nothing, the card names it.
4. **Resolution is already off the audio path** — phase two changes *what* resolution reads, never *where*.

## The sixteen

A **pool of eight source instruments** and sixteen patches over them — a patch is mostly its tone positions, and a 90s rack worked that way.
Mono, 48 kHz, one velocity, with **loop regions on the sustained patches** so a pad's note is longer than its file; the embedded budget is
**six megabytes**.

| Pool entry | Zones | What it is for |
|---|---|---|
| `choir` | 3 | the "ahh" pad every rack opened with — looped |
| `strings` | 3 | an ensemble bed — looped |
| `flute` | 2 | the Mellotron-adjacent solo voice — looped |
| `marimba` | 2 | a struck, short-decay pitch |
| `rhodes` | 3 | an electric piano the tone section makes glassy or dirty |
| `koto` | 2 | a plucked, dying voice that `DECAY` and `ACCENT` own |
| `bass` | 2 | a plucked bass, the sampler under a 303 line |
| `glass` | 2 | a bright struck pad, the one `CUTOFF` loves most — looped |

The sixteen, by what they are for: `CHOIR AHH`, `CHOIR STAB`, `STRING BED`, `STRING PIZZ`, `FLUTE SOLO`, `MARIMBA SOFT`, `MARIMBA HARD`,
`RHODES GLASS`, `RHODES DIRT`, `KOTO PLUCK`, `KOTO TREM` (LFO on amp), `BASS FINGER`, `BASS SUB`, `GLASS BELL`, `GLASS WASH` (LFO on
cutoff), `SAMPLER INIT`.

Sourcing is the long pole, not the code: the pool comes from the same two collections the drum kits do (VCSL and Sonic Pi's set),
`refresh.py` gains the fetch, `CREDITS.md` and the book's credits page gain the rows.

## What is left to the builder

- The face's exact geometry at 0.65×: eight cells in the performance band (948 × 62 design px — about 113 px each), the labels, and whether
  the patch card is the effect picker's shape exactly.
- The loop crossfade's length and the interpolation guard.
- The ordering of `note_on`/`note_off` against the step's own gate, and the stealing tie-break.
- The final pool: which recordings, at what roots and lengths, and the sixteen patches' knob positions by ear.
- Whether `SAMPLER INIT` is a real sixteenth patch or the state a fresh device is in.
