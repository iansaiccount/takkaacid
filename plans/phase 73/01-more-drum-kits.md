# More Factory Drum Kits Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Ship twelve new CC0/self-authored factory kits on top of the existing three (`808`, `909`, `Acoustic`), for
fifteen factory kits total.

**Architecture:** `rust/crates/acid-app/kits/refresh.py` gains the approved strict-CC0 source adapters, the twelve
new kit tables (with `Vox` reusing existing sampler `POOL` rows through one lookup), a per-kit length ceiling for
`Vox`, and generated credits. `acid-app` gains a deterministic native-kit generator (`oddity_kit`) and example that
writes `kits/oddity/*.wav`. `src/kits.rs` compiles all fifteen kits in lexicographic name order; Rust tests pin the
new roster, lengths, budget, crediting and native-kit reproduction. The guide, README and kit-browser screenshot move
with the code.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, Python 3 stdlib +
ffmpeg/curl/zipfile in `kits/refresh.py`, mdBook guide, Xvfb/xdotool/ImageMagick for the screenshot.

**Spec:** [`docs/superpowers/specs/2026-12-31-more-drum-kits-design.md`](../../docs/superpowers/specs/2026-12-31-more-drum-kits-design.md)

## Global Constraints

- Every bundled sample is strict CC0/public domain, with collection wording in generated `kits/CREDITS.md`. Never
  add a login/account/checkout/CC-BY/unclear-licence source (rejected list is in the design).
- Save contract unchanged: no `SAVE_VERSION`, `SavedState`/`SavedDevice` or `kit.json` changes.
- No new drum voice, face control, MIDI learn target or kit-browser layout change. All factory kits keep `CHH` and
  `OHH` in choke group 1.
- Existing `808`, `909` and `Acoustic` samples and shapes stay unchanged; `808` stays the default kit. Factory names
  are reserved and the `FACTORY` table stays in lexicographic name order (`kit_names()` sorts them).
- No `_` arm on a catalogue enum, no second hand-kept list, no font glyphs, no audio-path allocation or lock.
- `refresh.py` remains the only source for fetched kit WAVs and `CREDITS.md`; `oddity_kit` remains the only source
  for `Oddity` WAVs. Vox WAVs are re-shaped from original sources at 44.1 kHz, not copied from the 48 kHz pool.
- Gates after every code task: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo fmt --check`; docs/screenshot tasks also run `./docs/guide/check.sh`.
- Branch: `phase-73-drum-kits` from `main`. Every task commits on the branch. Kill any app/Xvfb by exact PID;
  `pgrep -x takka-acid` must print nothing before reporting complete.

## Review Focus

- **A missing/404 source file or wrong mapping:** `refresh.py` must fail loudly, and every factory voice must decode
  to a real file named after its slot; no silent fallback to an empty sample.
- **Vox length vs budget:** Vox phrases up to 3.0 s survive, while every other factory kit voice stays ≤ 0.6 s; the
  binary size test covers the measured growth instead of keeping the old 2 MB ceiling.
- **Small-speaker kick audibility:** every factory kick, including surdo/conga/beatbox/native kicks, keeps ≥ 10% of
  its RMS above 200 Hz (`every_factory_kick_is_audible_above_the_sub_bass`).
- **Native reproducibility:** committed `Oddity` WAVs match `oddity_kit::voices()` within 2 LSB on every platform;
  the generator is deterministic (fixed noise seed, no random/time input).
- **Unchanged existing kits:** re-running `refresh.py` leaves `kits/808`, `kits/909`, `kits/acoustic` byte-identical
  and their entries in `src/kits.rs` unchanged.
- **Sorted catalogue + browser:** all fifteen factory names are listed in sorted order on the real kit browser and
  fit above `MY KITS` and the footer without overlap.

---

### Task 1: Refresh pipeline and the six classic electronic/percussion kits

**Files:**
- Modify: `rust/crates/acid-app/kits/refresh.py`
- Create (generated): `rust/crates/acid-app/kits/606/*.wav`, `kits/707/*.wav`, `kits/727/*.wav`,
  `kits/linndrum/*.wav`, `kits/rx5/*.wav`, `kits/synth perc/*.wav` (16 `<LABEL>.wav` each)
- Modify (generated): `rust/crates/acid-app/kits/CREDITS.md`

**Interfaces:**
- `SOURCE_URLS`, `LICENCES`, `COLLECTIONS` gain:
  - `"mck"` → `https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/{path}`,
    licence `CC0 (MckSamplePacks)`, page `https://github.com/MckAudio/MckSamplePacks`, quoted
    `Creative Commons Legal Code / CC0 1.0 Universal` from `LICENSE` plus the README sentence
    `I made recordings of my drum machines / synthesizers to use them in a different context without the need to have the hardware available.`
  - `"bush"` → `https://raw.githubusercontent.com/EwonRael/BushDrum/main/{path}`,
    licence `CC0 (BushDrum)`, page `https://github.com/EwonRael/BushDrum`, quoted
    `BushDrum, named after Kate Bush, is a sfz instrument made from 44.1 kHz samples of the original LinnDrum drum machine.`
    and `LICENSE` CC0 1.0 Universal.
- `shape(samples, seconds=MAX_SECONDS)` gains an optional seconds argument; `KIT_SECONDS = {}` sits beside `KITS`
  and the kit loop uses `KIT_SECONDS.get(kit, MAX_SECONDS)`. (Task 2 adds `"Vox": 3.0`.)
- Add `KIT_NOTES` entries for each new kit; add `KITS` entries in exact voice order
  `KICK, SNR, RIM, CLAP, CHH, OHH, LOT, MID, HTOM, CRS, RDE, CWB, LCO, HCO, CLV, SHK`
  (each tuple `(source, path, what)`; `what` is human-readable and descriptive):

**`606`** (all `mck` except where noted):
| slot | source/path | what |
| --- | --- | --- |
| KICK | `RD6/BD/001.wav` | RD-6 bass drum |
| SNR | `RD6/SD/001.wav` | RD-6 snare drum |
| RIM | `DR5/PERC/007_Wood_Block.wav` | DR-5 wood block |
| CLAP | `RD6/CLAP/001.wav` | RD-6 hand clap |
| CHH | `RD6/HATS/001.wav` | RD-6 closed hi-hat |
| OHH | `RD6/HATS/002.wav` | RD-6 open hi-hat |
| LOT | `RD6/TOMS/001.wav` | RD-6 low tom |
| MID | `RD6/TOMS/003.wav` | RD-6 mid tom |
| HTOM | `RD6/TOMS/005.wav` | RD-6 high tom |
| CRS | `TR8/HATS/024_606_Cymbal.wav` | 606 cymbal |
| RDE | `DR5/HATS/014_Ride_Cymbal.wav` | DR-5 ride cymbal |
| CWB | `DR5/PERC/036_TR-808_Cowbell.wav` | TR-808 cowbell |
| LCO | `DR5/PERC/013_Conga_Low_Open.wav` | DR-5 low conga open |
| HCO | `DR5/PERC/012_Conga_High_Open.wav` | DR-5 high conga open |
| CLV | `DR5/PERC/015_Claves.wav` | DR-5 claves |
| SHK | `DR5/PERC/020_Shaker.wav` | DR-5 shaker |

**`707`** (all `mck`):
| slot | path | what |
| --- | --- | --- |
| KICK | `TR8/BD/009_707_Bass_Drum_1.wav` | 707 bass drum |
| SNR | `TR8/SD/008_707_Snare_Dum_1.wav` | 707 snare drum |
| RIM | `TR8/PERC/012_707_Rim_Shot.wav` | 707 rim shot |
| CLAP | `TR8/PERC/021_707_Hand_Clap.wav` | 707 hand clap |
| CHH | `TR8/HATS/012_707_Closed_HiHat.wav` | 707 closed hi-hat |
| OHH | `TR8/HATS/011_707_Open_HiHat.wav` | 707 open hi-hat |
| LOT | `TR8/TOMS/025_707_Low_Tom.wav` | 707 low tom |
| MID | `TR8/TOMS/026_707_Mid_Tom.wav` | 707 mid tom |
| HTOM | `TR8/TOMS/027_707_High_Tom.wav` | 707 high tom |
| CRS | `TR8/HATS/022_707_Crash_Cymbal.wav` | 707 crash cymbal |
| RDE | `TR8/HATS/028_707_Ride_Cymbal.wav` | 707 ride cymbal |
| CWB | `TR8/PERC/015_727_Agogo_Mid.wav` | 727 agogo mid |
| LCO | `TR8/PERC/001_727_Low_Conga.wav` | 727 low conga |
| HCO | `TR8/PERC/002_727_Open_High_Conga.wav` | 727 open high conga |
| CLV | `TR8/PERC/010_808_Claves_1.wav` | 808 claves 1 |
| SHK | `TR8/PERC/036_707_Tambourine.wav` | 707 tambourine |

**`727`** (all `mck`):
| slot | path | what |
| --- | --- | --- |
| KICK | `TR8/BD/009_707_Bass_Drum_1.wav` | 707 bass drum (borrowed rhythm section) |
| SNR | `TR8/SD/008_707_Snare_Dum_1.wav` | 707 snare drum (borrowed) |
| RIM | `TR8/PERC/031_727_Quijada.wav` | 727 quijada |
| CLAP | `TR8/PERC/021_707_Hand_Clap.wav` | 707 hand clap (borrowed) |
| CHH | `TR8/HATS/012_707_Closed_HiHat.wav` | 707 closed hi-hat (borrowed) |
| OHH | `TR8/HATS/011_707_Open_HiHat.wav` | 707 open hi-hat (borrowed) |
| LOT | `TR8/PERC/004_727_Low_Timbale.wav` | 727 low timbale |
| MID | `TR8/PERC/005_727_High_Timbale.wav` | 727 high timbale |
| HTOM | `TR8/PERC/007_727_High_Bongo.wav` | 727 high bongo |
| CRS | `TR8/HATS/022_707_Crash_Cymbal.wav` | 707 crash cymbal (borrowed) |
| RDE | `TR8/PERC/016_727_Agogo_High.wav` | 727 agogo high |
| CWB | `TR8/PERC/014_727_Agogo_Low.wav` | 727 agogo low |
| LCO | `TR8/PERC/001_727_Low_Conga.wav` | 727 low conga |
| HCO | `TR8/PERC/002_727_Open_High_Conga.wav` | 727 open high conga |
| CLV | `TR8/PERC/035_727_Star_Chime.wav` | 727 star chime |
| SHK | `TR8/PERC/028_727_Cabasa.wav` | 727 cabasa |

**`LinnDrum`** (all `bush`): `kick.wav` (LinnDrum kick), `snare-m.wav` (snare), `stick-h.wav` (high stick),
`clap.wav` (clap), `hihat-closed.wav`, `hihat-open.wav`, `tom-l.wav`, `tom-m.wav`, `tom-h.wav`, `crash.wav`,
`ride.wav`, `cowb.wav` (cowbell), `conga-l.wav`, `conga-h.wav`, `stick-m.wav` (mid stick/clave substitute),
`cabasa.wav` (shaker substitute).

**`RX5`** (all `mck`): `RX5/BD/001_Bass_Drum_1.wav`, `RX5/SD/001_Snare_Drum_1.wav`, `RX5/SD/004_Rim_Shot_1.wav`,
`RX5/PERC/001_Claps.wav`, `RX5/HATS/001_HiHat_Closed.wav`, `RX5/HATS/002_HiHat_Open.wav`,
`RX5/TOMS/001_Tom_1.wav`, `RX5/TOMS/002_Tom_2.wav`, `RX5/TOMS/003_Tom_3.wav`,
`RX5/HATS/005_Crash_Cymbal.wav`, `RX5/HATS/004_Ride_Edge.wav`, `RX5/PERC/003_Cowbell.wav`,
`RX5/PERC/007_Conga_Low.wav`, `RX5/PERC/006_Conga_High_Open.wav`, `RX5/PERC/015_Castanet.wav`,
`RX5/PERC/004_Shaker.wav` (what strings name each sound).

**`Synth Perc`**:
| slot | source/path | what |
| --- | --- | --- |
| KICK | `fp` `synthesizer-percussion/samples/Kick04.flac` | synth kick |
| SNR | `fp` `synthesizer-percussion/samples/Snare09.flac` | synth snare |
| RIM | `mck` `DR5/PERC/007_Wood_Block.wav` | wood block fill |
| CLAP | `fp` `synthesizer-percussion/samples/Clap01.flac` | synth clap |
| CHH | `fp` `synthesizer-percussion/samples/ClosedHiHat01-01.flac` | synth closed hi-hat |
| OHH | `fp` `synthesizer-percussion/samples/OpenHiHat02-01.flac` | synth open hi-hat |
| LOT | `fp` `synthesizer-percussion/samples/LowTom02-01.flac` | synth low tom |
| MID | `fp` `synthesizer-percussion/samples/MidTom02-01.flac` | synth mid tom |
| HTOM | `fp` `synthesizer-percussion/samples/HighTom02-01.flac` | synth high tom |
| CRS | `fp` `synthesizer-percussion/samples/Cymbal01-01.flac` | synth crash cymbal |
| RDE | `fp` `synthesizer-percussion/samples/Cymbal02.flac` | synth ride cymbal |
| CWB | `mck` `DR5/PERC/036_TR-808_Cowbell.wav` | TR-808 cowbell fill |
| LCO | `mck` `DR5/PERC/013_Conga_Low_Open.wav` | low conga fill |
| HCO | `mck` `DR5/PERC/012_Conga_High_Open.wav` | high conga fill |
| CLV | `fp` `synthesizer-percussion/samples/Claves01.flac` | synth claves |
| SHK | `fp` `synthesizer-percussion/samples/Shaker04.flac` | synth shaker |

- [ ] **Step 1: Add the source adapters and kit tables**

Edit `refresh.py` in the existing style (no new Python packages; stdlib only). Add the two source keys and
licence/collection entries, the six `KITS` entries and `KIT_NOTES`, and optional `KIT_SECONDS` / `seconds` parameter.
Keep existing kit tables and definitions byte-for-byte compatible.

- [ ] **Step 2: Refresh and verify the fetched data**

Run from the repo root:
```bash
python3 rust/crates/acid-app/kits/refresh.py
git diff --exit-code -- rust/crates/acid-app/kits/808 rust/crates/acid-app/kits/909 rust/crates/acid-app/kits/acoustic
```
Expected: script exits 0 with 16 lines per new kit; every new folder has exactly 16 `<LABEL>.wav` files and the
existing three kit folders show no diff. `CREDITS.md` has new collection sections and kit tables. Check every new
WAV is non-silent (the script's peak/shape check does this) and record the measured new total size in Progress.

- [ ] **Step 3: Run gates**

Run sequentially:
```bash
cd rust
cargo nextest run --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Expected: PASS (existing tests are still green; the factory table is still the old three until Task 4).

- [ ] **Step 4: Update Progress and commit**

Record Task 1 in `## Progress`, then commit the script, generated WAVs and CREDITS:
```bash
git add rust/crates/acid-app/kits/refresh.py rust/crates/acid-app/kits/606 rust/crates/acid-app/kits/707 rust/crates/acid-app/kits/727 rust/crates/acid-app/kits/linndrum rust/crates/acid-app/kits/rx5 "rust/crates/acid-app/kits/synth perc" rust/crates/acid-app/kits/CREDITS.md "plans/phase 73/01-more-drum-kits.md"
git commit -m "feat(kits): add classic electronic factory kit samples and pipeline"
```

---

### Task 2: World, African, Brazilian and Vox kitchen

**Files:**
- Modify: `rust/crates/acid-app/kits/refresh.py`
- Create (generated): `rust/crates/acid-app/kits/african/*.wav`, `kits/darbuka/*.wav`, `kits/samba/*.wav`,
  `kits/bahia/*.wav`, `kits/vox/*.wav`
- Modify (generated): `rust/crates/acid-app/kits/CREDITS.md`

**Interfaces:**
- Add sources:
  - `"gogodze"` → `https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/{path}`,
    licence `CC0 (Karoryfer Gogodze Phu Vol I)`, page `https://github.com/sfzinstruments/karoryfer.gogodze-phu-vol-i`,
    quoted `This instrument is open source, and you can do whatever you want with it` and `Royalty-free for all
    commercial and non-commercial use. Copyright 2018 Karoryfer Lecolds.` plus `LICENSE` CC0 1.0 Universal.
  - `"roda"` → `https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip`,
    licence `CC0 (Roda CT pack)`, page `https://github.com/pkied/Roda-CT-pack`, quoted
    `Creative Commons Legal Code / CC0 1.0 Universal`.
- `fetch("roda", path, cache)` downloads the zip once into `<cache>/roda.zip`, opens the outer zip, finds the
  `.circuittrackspack` member (URL-decoded/UTF-8 name), opens that inner zip in memory, reads `path`
  (e.g. `samples/sample_33.wav`) and writes it to a cache file; returns the local path to ffmpeg. Use only
  `zipfile`/`io` from stdlib. `url("roda", path)` returns the zip URL and the credits `what` names the sample
  (Solto_02, Caxixi_03, etc.).
- Pool lookup for Vox: add `def pool_row(name)` that finds a row in `POOL` by its first element and returns
  `(source, path, what)`; in the manifest and fetch loops resolve any `KITS` entry whose source is `"pool"` to the
  pool row's real `source`/`path` (keeping the Kits entry's `what` description). Do not duplicate any `POOL` path in
  `KITS`.
- `KIT_SECONDS = {"vox": 3.0}` (all other kits default `MAX_SECONDS = 0.6`). `credits()`'s "What was done to the
  drum kits" paragraph mentions the Vox 3.0 s exception while other kits stay 0.6 s.

**Kit tables** (same 16-voice order):

**`African`**:
| slot | source/path | what |
| --- | --- | --- |
| KICK | `vcsl` `Membranophones/Struck Membranophones/Frame Drum/HDrumL_Hit_v3_rr1_Sum.wav` | frame drum, low hit |
| SNR | `gogodze` `Samples/bobobo/bobobo_tenor_s_vl2_rr1.wav` | bobobo tenor, soft hit |
| RIM | `vcsl` `Idiophones/Struck Idiophones/Slit Drum/LogDrumHi_MedM_v2_rr1_Sum.wav` | slit/log drum, high medium |
| CLAP | `vcsl` `Idiophones/Struck Idiophones/Claps/Clap_rr1.wav` | hand clap |
| CHH | `vcsl` `Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerHighFaster_Down_rr1.wav` | small shaker, fast down |
| OHH | `vcsl` `Idiophones/Struck Idiophones/Shaker, Large/LShaker_Shake1D_rr2_Mid.wav` | large shaker, shake down |
| LOT | `gogodze` `Samples/bobobo/bobobo_bass_vl2_rr1.wav` | bobobo bass drum |
| MID | `gogodze` `Samples/bobobo/bobobo_tenor_l_vl2_rr1.wav` | bobobo tenor, low hit |
| HTOM | `gogodze` `Samples/bobobo/bobobo_treble_l_vl2_rr1.wav` | bobobo treble, low hit |
| CRS | `vcsl` `Idiophones/Struck Idiophones/Bell Tree/Stroke/BellTree_Stroke_1_Mid.wav` | bell tree stroke |
| RDE | `vcsl` `Idiophones/Struck Idiophones/Balafon/Traditional Mallet/EthnicXylo_tradM_C4_vl2_rr1_Mid.wav` | balafon, traditional mallet |
| CWB | `vcsl` `Idiophones/Struck Idiophones/Agogo Bells/Agogo_Low_v2_rr1_Mid.wav` | agogo low |
| LCO | `gogodze` `Samples/bobobo/bobobo_tenor_l2_vl2_rr1.wav` | bobobo tenor, low hit 2 |
| HCO | `gogodze` `Samples/bobobo/bobobo_treble_s_vl2_rr1.wav` | bobobo treble, soft hit |
| CLV | `vcsl` `Idiophones/Struck Idiophones/Agogo Bells/Agogo_High_v2_rr1_Mid.wav` | agogo high |
| SHK | `vcsl` `Idiophones/Struck Idiophones/Cabasa/Cabasa1_Hit_rr1_Mid.wav` | cabasa hit |

**`Darbuka`**:
| slot | source/path | what |
| --- | --- | --- |
| KICK | `fp` `world-percussion/samples/Darbuka/doom_01_01.flac` | darbuka doom bass stroke |
| SNR | `fp` `world-percussion/samples/Darbuka/tak_02_01.flac` | darbuka tak stroke |
| RIM | `sp` `tabla_na_s.ogg` | tabla na soft |
| CLAP | `vcsl` `Idiophones/Struck Idiophones/Claps/Clap_rr1.wav` | hand clap |
| CHH | `vcsl` `Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerHighFaster_Down_rr1.wav` | small shaker |
| OHH | `vcsl` `Idiophones/Struck Idiophones/Shaker, Large/LShaker_Shake1D_rr2_Mid.wav` | large shaker |
| LOT | `sp` `tabla_ghe1.ogg` | tabla ghe low |
| MID | `sp` `tabla_ghe2.ogg` | tabla ghe mid |
| HTOM | `sp` `tabla_na_o.ogg` | tabla na open |
| CRS | `vcsl` `Membranophones/Struck Membranophones/Darbuka/Darbuka_1_hit_vl2_rr1.wav` | darbuka hit |
| RDE | `sp` `tabla_na.ogg` | tabla na |
| CWB | `vcsl` `Idiophones/Struck Idiophones/Cowbells/Cowbell1_Normal_v2_rr1_Mid.wav` | cowbell |
| LCO | `sp` `tabla_ghe4.ogg` | tabla ghe 4 |
| HCO | `sp` `tabla_te_ne.ogg` | tabla te ne |
| CLV | `sp` `tabla_ke1.ogg` | tabla ke |
| SHK | `fp` `world-percussion/samples/EggShaker/fast_01.flac` | egg shaker |

**`Samba`**:
| slot | source/path | what |
| --- | --- | --- |
| KICK | `mck` `DR5/PERC/028_Surdo_Open.wav` | surdo open |
| SNR | `mck` `DR5/PERC/030_Tamborim.wav` | tamborim |
| RIM | `mck` `DR5/PERC/007_Wood_Block.wav` | wood block |
| CLAP | `vcsl` `Idiophones/Struck Idiophones/Claps/Clap_rr1.wav` | hand clap |
| CHH | `mck` `DR5/PERC/020_Shaker.wav` | shaker |
| OHH | `mck` `DR5/PERC/026_Pandiero_Open.wav` | pandeiro open |
| LOT | `mck` `DR5/PERC/029_Surdo_Mute.wav` | surdo muted |
| MID | `mck` `DR5/PERC/027_Pandiero_Mute.wav` | pandeiro muted |
| HTOM | `mck` `DR5/PERC/022_Whistle_Short.wav` | apito short whistle |
| CRS | `mck` `DR5/PERC/025_Cuica.wav` | cuica |
| RDE | `roda` `samples/sample_33.wav` | berimbau open stroke (Solto_02) |
| CWB | `mck` `DR5/PERC/024_Agogo.wav` | agogo |
| LCO | `mck` `DR5/PERC/013_Conga_Low_Open.wav` | low conga open |
| HCO | `mck` `DR5/PERC/012_Conga_High_Open.wav` | high conga open |
| CLV | `mck` `DR5/PERC/015_Claves.wav` | claves |
| SHK | `mck` `DR5/PERC/021_Cabasa.wav` | cabasa |

**`Bahia`**:
| slot | source/path | what |
| --- | --- | --- |
| KICK | `mck` `DR5/PERC/013_Conga_Low_Open.wav` | atabaque/conga low open |
| SNR | `mck` `DR5/PERC/012_Conga_High_Open.wav` | atabaque/conga high open |
| RIM | `mck` `DR5/PERC/007_Wood_Block.wav` | wood block |
| CLAP | `vcsl` `Idiophones/Struck Idiophones/Claps/Clap_rr1.wav` | hand clap |
| CHH | `roda` `samples/sample_10.wav` | caxixi hit 3 (Caxixi_03) |
| OHH | `mck` `DR5/PERC/026_Pandiero_Open.wav` | pandeiro open |
| LOT | `mck` `DR5/PERC/029_Surdo_Mute.wav` | surdo muted |
| MID | `mck` `DR5/PERC/027_Pandiero_Mute.wav` | pandeiro muted |
| HTOM | `mck` `DR5/PERC/023_Whistle_Long.wav` | apito long whistle |
| CRS | `mck` `DR5/PERC/025_Cuica.wav` | cuica |
| RDE | `roda` `samples/sample_32.wav` | berimbau open stroke (Solto_01) |
| CWB | `mck` `DR5/PERC/024_Agogo.wav` | agogo |
| LCO | `mck` `DR5/PERC/009_Bongo_Low.wav` | bongo low |
| HCO | `mck` `DR5/PERC/008_Bongo_High.wav` | bongo high |
| CLV | `mck` `DR5/PERC/015_Claves.wav` | claves |
| SHK | `roda` `samples/sample_14.wav` | caxixi hit 7 (Caxixi_07) |

**`Vox`**:
| slot | entry | what |
| --- | --- | --- |
| KICK | `pool` `vox-perc` | vocal percussion kick hit |
| SNR | `pool` `vox-stab` | vocal "ah" stab |
| RIM | `pool` `vox-breath` | inhale breath |
| CLAP | `pool` `vox-house` | sung "Come On" phrase |
| CHH | `pool` `vox-adlib` | trance ad-lib |
| OHH | `pool` `vox-diva` | sung "Hey" |
| LOT | `pool` `vox-growl` | vocal growl vowel |
| MID | `pool` `vox-spoken` | spoken "Change the World" |
| HTOM | `pool` `vox-trance` | sung "Remember" phrase |
| CRS | `pool` `robot-speak` | computer voice "Please Try Again" |
| RDE | `pool` `vox-robot` | computer voice warning |
| CWB | `pool` `access-denied` | computer voice access denied |
| LCO | `pool` `glitch-robot` | robotic glitch texture |
| HCO | `pool` `vox-pad` | sustained vocal vowel |
| CLV | `pool` `vox-whisper` | whispered "Sweet" |
| SHK | `mck` `RX5/MISC/001_Hey.wav` | RX5 vocal "Hey" hit |

- [ ] **Step 1: Implement Roda fetch, pool lookup and kit tables**

Add the adapters, `pool_row` resolution, `KIT_SECONDS`, the five `KITS` entries and `KIT_NOTES`, then run:
```bash
python3 rust/crates/acid-app/kits/refresh.py
```
Expected: every new kit has 16 WAVs; all existing kit folders untouched (`git diff --exit-code -- ...808 ...909 ...acoustic`); `CREDITS.md` lists African/Darbuka/Samba/Bahia/Vox and the new collection sections. Check the Vox WAVs include some longer than 0.6 s (but none longer than 3.0 s) and that `--measure-only` exits 0 if supported by the script.

- [ ] **Step 2: Update Progress and commit**

Run gates (`cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`), record the measured sizes/counts in Progress, and commit:
```bash
git add rust/crates/acid-app/kits/refresh.py rust/crates/acid-app/kits/african rust/crates/acid-app/kits/darbuka rust/crates/acid-app/kits/samba rust/crates/acid-app/kits/bahia rust/crates/acid-app/kits/vox rust/crates/acid-app/kits/CREDITS.md "plans/phase 73/01-more-drum-kits.md"
git commit -m "feat(kits): add African, darbuka, Brazilian and Vox factory kits"
```

---

### Task 3: Native self-authored `Oddity` kit generator

**Files:**
- Create: `rust/crates/acid-app/src/oddity_kit.rs`
- Create: `rust/crates/acid-app/examples/oddity_kit.rs`
- Modify: `rust/crates/acid-app/src/lib.rs` (add `pub mod oddity_kit;`)
- Create (generated): `rust/crates/acid-app/kits/oddity/*.wav` (16 files)
- Modify: `rust/crates/acid-app/kits/refresh.py` (native credits section only)
- Modify: `rust/crates/acid-app/kits/CREDITS.md`
- Test: `rust/crates/acid-app/src/oddity_kit.rs` (unit tests) and `rust/crates/acid-app/tests/kits.rs`
  (integration equality test)

**Interfaces:**
- `pub const RATE: f32 = 44_100.0;`
- `pub const MAX_SECONDS: f32 = 0.6;`
- `pub fn voices() -> [Vec<f32>; Drum::ALL.len()]` — sixteen deterministic mono f32 renders in `Drum::ALL`
  order, each at `RATE`, length `1..=((MAX_SECONDS * RATE) as usize)`, peak-normalised (~0.89) with a short
  fade-in/out; no `rand`, no clock, no environment input.
- `voice_recipes` use acid-core's `Engine` (303 saw/square, note_on with Hz, cutoff/resonance/env_mod/decay/
  accent/drive/waveform), `Oscillator`, `LadderFilter`/`MultimodeFilter`, `Envelope` and deterministic noise/ring
  modulation. Pick distinct eccentric recipes per drum slot: 303-style kick with high-frequency click above 200 Hz,
  resonant snare, clicky rim, multi-burst clap, tinfoil closed/open hats, pitched toms, glass crash, zippy ride,
  alarm cowbell, frog-chirp low/high congas, drip clave and rattling shaker. Keep the kick's RMS above 200 Hz ≥ 10%.
- `examples/oddity_kit.rs` writes `kits/oddity/<LABEL>.wav` (using `acid_app::wav::encode` at `RATE`) under
  `CARGO_MANIFEST_DIR`, prints each voice's length/peak/RMS, and creates the folder if absent.
- `refresh.py` does not fetch `oddity`; add a `NATIVE_KITS` / separate credits section (or equivalent) so generated
  `CREDITS.md` includes `## \`oddity\`` with the note: self-authored original synthesis generated by
  `rust/crates/acid-app/examples/oddity_kit.rs` from our own Rust instruments, no external recording, and a table of
  the 16 voice files or a clear provenance statement. Do not add a third-party URL or licence claim for Oddity.
- Integration test decodes `kits/oddity/<LABEL>.wav` at `RATE`, asserts 16 files match `oddity_kit::voices()` in
  length and sample values within 2 LSB (`2.0 / 32768.0`), and that all are non-silent.

- [ ] **Step 1: Implement the module and example (test-first where practical)**

Add unit tests in `oddity_kit.rs` for: sixteen non-empty voices, each within the 0.6 s ceiling, peak > 0.05, voices
pairwise distinct, and deterministic repeated calls equal. Write the module and example to satisfy them. Then run
the example:
```bash
cd rust
cargo run -p acid-app --example oddity_kit
```
Expected: writes 16 WAVs to `rust/crates/acid-app/kits/oddity/`, all 16-bit mono 44.1 kHz and ≤ 0.6 s.

- [ ] **Step 2: Add credits section and integration equality test**

Extend `refresh.py` credits for the native kit without fetching it, run
`python3 rust/crates/acid-app/kits/refresh.py` from the repo root (verify existing/new fetched WAVs unchanged and
`CREDITS.md` gains the Oddity section), then add the integration test in `tests/kits.rs` comparing committed WAVs to
`oddity_kit::voices()` within 2 LSB.

- [ ] **Step 3: Run gates and commit**

Run `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
Record the measured sizes in Progress and commit:
```bash
git add rust/crates/acid-app/src/oddity_kit.rs rust/crates/acid-app/src/lib.rs rust/crates/acid-app/examples/oddity_kit.rs rust/crates/acid-app/kits/oddity rust/crates/acid-app/kits/refresh.py rust/crates/acid-app/kits/CREDITS.md rust/crates/acid-app/tests/kits.rs "plans/phase 73/01-more-drum-kits.md"
git commit -m "feat(kits): add self-authored Oddity native factory kit"
```

---

### Task 4: Compile the fifteen factory kits and pin the new invariants

**Files:**
- Modify: `rust/crates/acid-app/src/kits.rs`
- Modify: `rust/crates/acid-app/src/ui/kits.rs` (comments + layout test)
- Modify: `rust/crates/acid-app/tests/kits.rs`
- Modify: `rust/crates/acid-app/tests/kits_live.rs`, `src/persist.rs`, `src/ui/kits.rs` comments as needed
- Test: `rust/crates/acid-app/tests/kits.rs`, `tests/kits_live.rs`, `src/ui/kits.rs` unit tests

**Interfaces:**
- `const FACTORY: [FactoryKit; 15]` in lexicographic order:
  `"606"`, `"707"`, `"727"`, `"808"`, `"909"`, `"Acoustic"`, `"African"`, `"Bahia"`, `"Darbuka"`,
  `"LinnDrum"`, `"Oddity"`, `"RX5"`, `"Samba"`, `"Synth Perc"`, `"Vox"`.
  Existing `808`, `909`, `Acoustic` entries unchanged (same bytes/tune/decay/cutoff/group). New entries use
  `include_bytes!("../kits/<folder>/<LABEL>.wav")` with folders `606`, `707`, `727`, `808`, `909`, `acoustic`,
  `african`, `bahia`, `darbuka`, `linndrum`, `oddity`, `rx5`, `samba`, `synth perc`, `vox` (folder name matches
  kit name case-insensitively). All kits put `CHH` and `OHH` in `grouped(..., 1)`; other groups 0.
  Use intent-appropriate `shaped` numbers (new drum kits ~150-600 ms decay, open hats/crashes/rides ~300-600 ms,
  `Vox` `decay_ms` 3000.0 and cutoff 1.0 so long phrases sustain, `Oddity` shaped from the generator). `808`
  remains `DEFAULT_FACTORY_KIT`.
- Update `src/kits.rs` doc comments: fifteen kits, 15×16 voices, no "three kits"/"forty-eight samples"/"two
  megabytes" stale claims. `factory_names()`, `is_factory()`, `is_reserved()`, `factory_kits()` keep signatures.
- Update `tests/kits.rs`:
  - rename/rewrite factory test to assert `kits.len() == factory_names().len()` (and `>= 10`), exact catalogue
    order matches `factory_names()`, sixteen voices per kit, every voice non-empty, finite, peak > 0.05, Vox voices
    ≤ 3.0 s and every other kit voice ≤ 0.6 s.
  - replace the 2 MB budget test with the measured 20 MiB ceiling (assert `bytes <= 20 * 1024 * 1024` and
    `bytes > 8 * 1024 * 1024`; record actual bytes in Progress). Keep header/sample equality check using
    `factory_kits(44_100.0).len() * Drum::ALL.len()` voices (all WAVs 16-bit mono 44.1 kHz).
  - keep `factory_kits_ship_the_hats_in_group_one` passing for all 15.
  - ensure `every_factory_kick_is_audible_above_the_sub_bass` passes by choosing/intent-shaping kicks (do not weaken
    the 10% threshold; if a chosen kick fails, swap that slot to an approved CC0 kick-like sample and regenerate
    via `refresh.py`, recording the ruling in Progress).
  - add credits test assertions: `CREDITS.md` contains every factory kit name as a `## \`name\`` section and the new
    collections `MckSamplePacks`, `BushDrum`, `Karoryfer Gogodze Phu Vol I`, `Roda CT pack`, plus `self-authored`
    for Oddity.
  - keep `the_native_oddity_wavs_match_the_generator` from Task 3.
- Update `src/ui/kits.rs`: module/field comments no longer say "three kits"; layout unit test uses
  `factory_names()` count (or asserts every factory row is laid out with one player kit and `MY KITS` sits below
  the last factory row; no hardcoded `3`).
- Update stale "factory three"/"the three that ship" comments in `persist.rs`, `tests/kits_live.rs` (no behavior
  change).

- [ ] **Step 1: Add/update failing tests first**

Update `tests/kits.rs` and `src/ui/kits.rs` tests as above; run targeted:
```bash
cd rust && cargo nextest run -p acid-app --test kits --test kits_live
```
Expected before implementation: fail because the factory catalogue still has three kits / no new names. (The
native equality test from Task 3 can pass already.)

- [ ] **Step 2: Extend `FACTORY` to 15 and fix the shape numbers**

Add the twelve new `FactoryKit` entries in lexicographic order with all 16 voices, `CHH`/`OHH` grouped 1, and
reasonable shape constants. Keep existing three entries byte-for-byte the same. Ensure `Vox` decay is long enough to
let phrases run. Run:
```bash
cd rust && cargo nextest run -p acid-app --test kits --test kits_live
```
Expected: PASS, including kick audibility, credits, native equality, browser listing and layout tests. If a new kick
fails the >200 Hz share, replace that kick source with an approved CC0 kick-like sample, update `refresh.py`, re-run
it, and record the substitution in Progress; do not change the threshold.

- [ ] **Step 3: Run full gates and commit**

Run sequentially:
```bash
cd rust
cargo nextest run --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Then update Progress with actual byte total, renamed tests, any kick substitution/ruling, and commit:
```bash
git add rust/crates/acid-app/src/kits.rs rust/crates/acid-app/src/ui/kits.rs rust/crates/acid-app/src/persist.rs rust/crates/acid-app/tests/kits.rs rust/crates/acid-app/tests/kits_live.rs "plans/phase 73/01-more-drum-kits.md"
git commit -m "feat(kits): ship fifteen factory kits in the drum catalogue"
```

---

### Task 5: Guide, README, guide facts and kit-browser screenshot

**Files:**
- Modify: `README.md`
- Modify: `docs/guide/src/22-the-drum-machine.md`
- Modify: `docs/guide/src/19-a-devices-card.md`
- Modify: `docs/guide/src/05-the-three-cards.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/check.sh`
- Modify/retake: `docs/guide/src/img/kit-browser.png`, `docs/guide/src/img/README.md`

**Interfaces / exact content:**
- Every occurrence of "the three kits"/"three that ship"/"the three that ship" in the guide and README is updated
  to describe the fifteen factory kits (name all fifteen on the drum guide's **The kits** section and mention which
  are electronic, African, Brazilian, Vox and self-authored Oddity; `kits/CREDITS.md` generated provenance; Vox
  phrases up to 3.0 s is optional prose but do not contradict `refresh.py`).
- `docs/guide/check.sh` pins updated for the new roster (at minimum all fifteen kit names on the drum page, the
  `Vox` and `Oddity` descriptions, and `kits/CREDITS.md` provenance; keep existing pins and update any pin that
  asserted "three kits"). Run `./docs/guide/check.sh` and fix any contradicted fact or retired wording guard.
- Screenshot `kit-browser.png`: retake with the real app using the AGENTS screenshot recipe (fresh
  `TAKKA_ACID_DATA_DIR`, 2× scale, Xvfb geometry checked with `xdotool getdisplaygeometry` → must be ≥ 2000×1400;
  window `1960x1340`; open the kit browser from a drum machine with the kit picker/card row). Kill the exact app
  and Xvfb PIDs, check `pgrep -x takka-acid` prints nothing. Update the `kit-browser.png` row in
  `docs/guide/src/img/README.md` with the new state and command/crop (or note no crop if full window).

- [ ] **Step 1: Update prose and pins**

Edit README and the four guide pages; update check.sh pins/gone guards. Run:
```bash
./docs/guide/check.sh
```
Expected: PASS.

- [ ] **Step 2: Retake `kit-browser.png`**

Use the AGENTS recipe; remember to check display geometry and window geometry before grabbing, park pointer away,
kill exact PIDs, and verify `pgrep -x takka-acid` is empty. Update `docs/guide/src/img/README.md` row. Run
`./docs/guide/check.sh` again.

- [ ] **Step 3: Run full gates and commit**

Run `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
and `./docs/guide/check.sh`. Record Progress and commit:
```bash
git add README.md docs/guide/src/22-the-drum-machine.md docs/guide/src/19-a-devices-card.md docs/guide/src/05-the-three-cards.md docs/guide/src/20-reference.md docs/guide/check.sh docs/guide/src/img/kit-browser.png docs/guide/src/img/README.md "plans/phase 73/01-more-drum-kits.md"
git commit -m "docs(guide): document the fifteen factory drum kits"
```

---

## Progress

- Task 0 — done. Design approved by the player; builder check asked five questions (Vox selection/length,
  `Oddity` placement, equality tolerance, refresh selection, source-failure policy); all settled in the design:
  Vox is 12 existing `vox-*` rows + `robot-speak` + `access-denied` + `glitch-robot` + Mck RX5 `001_Hey.wav`,
  ceiling 3.0 s reshaped from original 44.1 kHz sources; `Oddity` lives in `acid-app/src/oddity_kit.rs` + example,
  equality within 2 LSB; full refresh must keep existing three kits byte-identical; fallback only within approved
  CC0 collections. Research report is `.superpowers/kit-research.md`; source URL spot-check found two corrected
  paths (`TR8/PERC/015_727_Agogo_Mid.wav`, `TR8/PERC/016_727_Agogo_High.wav`); Roda zip confirmed contains named
  Solto/Caxixi/Baixo WAVs.
- Task 1 — done. `refresh.py` gained strict-CC0 sources `mck` (MckSamplePacks) and `bush` (BushDrum) with
  licence/collection wording, `KIT_SECONDS = {}` and the `shape(samples, seconds=MAX_SECONDS)` parameter, and the six
  classic kit tables/notes (`606`, `707`, `727`, `linndrum`, `rx5`, `synth perc`). Refresh run from repo root exited 0:
  each new folder has exactly 16 `<LABEL>.wav` files (all non-silent per `shape`), `808`/`909`/`acoustic` show no diff,
  and `CREDITS.md` gained MckSamplePacks/BushDrum collection sections plus the six kit tables. Measured: new six kit
  WAVs total 4,417,730 bytes (~4.21 MiB); full refresh total 28.85 MiB across 144 drum voices and 140 pool recordings.
  Ruling: `KITS` keys and generated folders are lowercase (`linndrum`, `rx5`, `synth perc`) matching existing
  `acoustic`, so `CREDITS.md` headings for those three are lowercase (`## \`linndrum\``, `## \`rx5\``,
  `## \`synth perc\``); Task 4's credits assertion must match the factory name case-insensitively (or lowercase it)
  rather than expecting mixed case. Gates from `rust/` all green: nextest 3426 passed / 1 skipped, clippy clean,
  `cargo fmt --check` clean. Committed as `feat(kits): add classic electronic factory kit samples and pipeline`.
- Task 2 — done. `refresh.py` gained strict-CC0 sources `gogodze` (Karoryfer Gogodze Phu Vol I) and
  `roda` (Roda CT pack) with licence/collection wording; Roda fetch downloads the outer zip once to
  `<cache>/roda.zip`, opens the `.circuittrackspack` member with stdlib `zipfile`/`io`, extracts the named
  sample and caches it (failure on missing/ambiguous members raises `SystemExit`). Added `pool_row` so
  `vox` `KITS` rows with source `pool` resolve to their `POOL` source/path without duplicating paths;
  `KIT_SECONDS = {"vox": 3.0}`; the five kit tables/notes (`african`, `darbuka`, `samba`, `bahia`, `vox`);
  and the credits paragraph documents the Vox 3.0 s exception. Refresh from repo root exited 0 and
  `--measure-only` exited 0: each new folder has exactly 16 mono 16-bit 44.1 kHz WAVs and all existing
  kits (`808`, `909`, `acoustic`, plus the six Task 1 kits and `samples/`) show no diff. Measured new
  folder sizes: `african` 810,258 B; `darbuka` 657,760 B; `samba` 838,778 B; `bahia` 821,138 B; `vox`
  2,017,226 B — 5,145,160 B (~4.91 MiB) total; full refresh 33.76 MiB across 224 drum voices and 140
  pool recordings. Vox lengths: min 0.196 s, max 3.000 s, 12 of 16 voices longer than 0.6 s, none over
  3.0 s; the other four new kits max 0.600 s. `CREDITS.md` lists the five kit sections, the Karoryfer
  Gogodze Phu Vol I and Roda CT pack collection sections, and the Vox length exception. Rulings: (1) KITS
  keys/folders are lowercase (`african`, `darbuka`, `samba`, `bahia`, `vox`) per Task 1, so their CREDITS
  headings are lowercase; Task 4's credits assertion should match case-insensitively. (2) The plan's
  `sp` table paths carried `.ogg` (`tabla_na_s.ogg`), but `SOURCE_URLS["sp"]` already appends `.ogg` and
  existing rows use bare names, so `darbuka` entries store bare names (`tabla_na_s`, `tabla_ghe1`, etc.)
  and generated credit URLs end in `.ogg`. (3) `pool_row` returns the pool row's `(source, path, what)`
  as specified; the kit loops keep the `KITS` entry's `what` description for credits. Gates from `rust/`
  all green: nextest 3426 passed / 1 skipped, clippy clean, `cargo fmt --check` clean. Committed as
  `feat(kits): add African, darbuka, Brazilian and Vox factory kits`.
- Task 3 — done. Added `rust/crates/acid-app/src/oddity_kit.rs` (`RATE = 44_100.0`,
  `MAX_SECONDS = 0.6`, `voices()` in `Drum::ALL` order) and `rust/crates/acid-app/examples/oddity_kit.rs`,
  wired `pub mod oddity_kit;` in `lib.rs`, and generated the 16 committed WAVs in `kits/oddity/`
  (`cargo run -p acid-app --example oddity_kit`). The kit uses acid-core's `Engine` (303 kick and snare),
  `Oscillator`, `LadderFilter`/`MultimodeFilter`, `Envelope`, deterministic xorshift noise and ring
  modulation: 303 kick with high-passed click, resonant snare, clicky rim, multi-burst clap, tinfoil
  hats, pitched toms, glass crash, zippy ride, alarm cowbell, frog-chirp congas, drip clave and
  rattling shaker. Unit tests in `oddity_kit.rs` cover sixteen non-empty bounded audible voices,
  pairwise distinctness, determinism and the kick >200 Hz share (≥ 10%); `tests/kits.rs` adds
  `the_native_oddity_wavs_match_the_generator` comparing every committed WAV to `voices()` within
  2 LSB and pinning 16 WAVs. `refresh.py` gained `NATIVE_KITS` and emits an `oddity` credits
  section (self-authored original synthesis generated by
  `rust/crates/acid-app/examples/oddity_kit.rs`, no external URL/licence), with the CREDITS opening
  paragraph narrowed to fetched WAVs; a re-run of `refresh.py` from the repo root exited 0 and left
  all fetched WAVs and folders byte-identical. Measured: `kits/oddity` 469,486 bytes across 16 WAVs
  (~0.45 MiB; ~458.5 KiB), full refresh total still 33.76 MiB across 224 fetched drum voices and 140
  pool recordings. Ruling: Oddity WAVs are not counted in `refresh.py`'s printed total because the
  script does not fetch or write them; the native section's provenance rows and `self-authored`
  wording are the only credit. Gates from `rust/` all green: nextest 3431 passed / 1 skipped, clippy
  clean, `cargo fmt --check` clean. Committed as `feat(kits): add self-authored Oddity native factory kit`.
- Task 4 — done. `src/kits.rs` compiles all fifteen factory kits in lexicographic order (`606`, `707`, `727`, `808`,
  `909`, `Acoustic`, `African`, `Bahia`, `Darbuka`, `LinnDrum`, `Oddity`, `RX5`, `Samba`, `Synth Perc`, `Vox`), each with
  all sixteen voices, `CHH`/`OHH` in group 1 and the rest group 0; the existing `808`, `909` and `Acoustic` entries are
  byte-for-byte unchanged and `808` remains the default. New kits are intent-shaped (roughly 70–600 ms decays; `Vox`
  uses `decay_ms: 3000.0` and `cutoff: 1.0` on every voice so phrases up to 3.0 s sustain). `tests/kits.rs` now pins:
  `factory_kits` matches `factory_names()` exactly and in sorted order, `len >= 10`, every voice non-empty/finite/peak
  > 0.05, `Vox` voices ≤ 3.0 s and every other factory voice ≤ 0.6 s; the budget test `the_factory_kits_fit_in_the_twenty_mib_budget`
  asserts 8 MiB < `factory_sample_bytes()` ≤ 20 MiB and compares bytes to `44 * voices + decoded * 2` using
  `factory_kits(44_100.0).len() * Drum::ALL.len()` voices (measured 12,117,132 bytes, ~11.56 MiB); the new
  `the_credits_page_names_every_factory_kit_and_collection` matches each kit's credits heading case-insensitively and
  checks `MckSamplePacks`, `BushDrum`, `Karoryfer Gogodze Phu Vol I`, `Roda CT pack` and `self-authored`;
  `the_native_oddity_wavs_match_the_generator` is kept. Renamed:
  `factory_kits_are_three_kits_of_sixteen_audible_voices` →
  `factory_kits_are_the_factory_catalogue_of_sixteen_audible_voices`;
  `the_three_kits_fit_in_the_binary_the_spec_budgeted` → `the_factory_kits_fit_in_the_twenty_mib_budget`.
  `src/ui/kits.rs` comments and its layout unit test now derive from `factory_names()` (no hardcoded `3`), and stale
  "three kits"/"factory three" comments in `src/kits.rs`, `persist.rs` and `tests/kits_live.rs` are updated. No kick failed
  the ≥ 10% above-200 Hz bar, so no source substitution or `refresh.py` change was needed. Gates from `rust/` all green:
  nextest 3432 passed / 1 skipped, clippy clean, `cargo fmt --check` clean. Committed as
  `feat(kits): ship fifteen factory kits in the drum catalogue`.
- Task 5 — done. `README.md` now describes fifteen factory kits and their groupings; `docs/guide/src/22-the-drum-machine.md`
  lists all fifteen in sorted order on **The kits** (electronic, Acoustic, African/Brazilian hand percussion, Vox up to 3.0 s,
  self-authored Oddity), explains the generated `kits/CREDITS.md` provenance and removes every "three kits"/"three that ship"
  claim; `19-a-devices-card.md`, `05-the-three-cards.md`, `20-reference.md` and `02-install.md` carry the same fifteen-kit
  roster and provenance wording. `docs/guide/check.sh` pins every factory kit name on page 22, the categories, the Vox 3.0 s
  and self-authored Oddity statements, the CC0/CREDITS provenance, and gone guards against the retired three-kit phrases.
  Retook `docs/guide/src/img/kit-browser.png` on fresh `Xvfb :730 -screen 0 2000x1400x24` (`getdisplaygeometry` said
  `2000 1400` before launch, window `1960x1340`) with fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-73`: `+` at 1898,104,
  `DRUMS` at 980,472, kit picker at 336,1054, pointer parked at 1990,1390, `import -window` uncropped. The picture shows all
  fifteen factory rows sorted with `- READ ONLY`, `MY KITS` empty, `NOW: 808 - READ ONLY`; `docs/guide/src/img/README.md`
  records the retake, recipe and no crop. The app, `Xvfb :730` were killed by exact PID and `pgrep -x takka-acid` and
  `pgrep -a Xvfb` printed nothing. `./docs/guide/check.sh` passed; gates from `rust/` all green: nextest 3432 passed /
  1 skipped, clippy clean, `cargo fmt --check` clean. Committed as `docs(guide): document the fifteen factory drum kits`.
- Review 1 — first (read-only, file-level) PR review found two P1 + P2s, all fixed in commit 667c7cbe. P1: `oddity_kit::finish`'s fade-out ramp was reversed
  (`0.5 + 0.5*cos(pi*t)` while iterating back from the last sample), leaving the tail at full level instead of decaying to
  zero; changed to `0.5 - 0.5*cos(pi*t)`, added the unit test `every_voice_starts_and_ends_near_zero` (first and last
  sample within 0.01 of zero for all sixteen voices), regenerated all 16 `kits/oddity/*.wav` via the example (5 files
  changed bytes; the others' tails were already silent), and kept `the_native_oddity_wavs_match_the_generator` passing.
  P1: README updated from the retired "three ship" lines to the fifteen-kit roster and fetched-CC0/self-authored-Oddity
  provenance, and `docs/guide/check.sh` gained README positive and gone guards for those phrases. P2: `tests/kits.rs`
  now pins the factory count to exactly 15, asserts the longest decoded `Vox` voice is longer than 0.6 s (with the
  existing ≤ 3.0 s check), and the native equality comment states the 2 LSB (`2.0 / 32768.0`) tolerance and records that
  it was not measured on another architecture; stale "two megabytes" comments in `src/main.rs`, `src/ui/mod.rs` and
  `tests/mixer.rs` now refer to the kit's WAVs without a stale number. P2: the "all CC0" wording is scoped in README,
  `docs/guide/src/22-the-drum-machine.md` and `docs/guide/src/19-a-devices-card.md` to fetched samples being CC0 with
  `Oddity` self-authored synthesis; the matching `check.sh` pin was updated and a gone guard added against the
  unscoped claim. Ruling: the existing `808`/`909`/`acoustic` byte identity remains a one-time `git diff --exit-code`
  gate from the refresh plan, not a permanent test, and the 2 LSB native tolerance is recorded as unmeasured on another
  architecture rather than tightened. Also added `try`/`except OSError` failure-path guards in `refresh.py` for the five
  file/cache calls the automated lens checker flagged (no generated-output change). Gates: `cargo nextest run --workspace`
  3433 passed / 1 skipped, clippy clean, `cargo fmt --check` clean, `./docs/guide/check.sh` ok. Committed as one fix
  commit on `phase-73-drum-kits`.
- Review 2 — second PR review, against `.superpowers/review/phase-73.diff`, found no P0/P1 and only P2 notes.
  Addressed here: removed the duplicated `share_above` helper and its unit assertion from `oddity_kit.rs` so the
  kick-above-200 Hz measurement lives in one place (`every_factory_kick_is_audible_above_the_sub_bass` in
  `tests/kits.rs`, which covers all factory kits including Oddity); corrected Oddity provenance wording in
  `refresh.py` `NATIVE_KITS` to say the voices are synthesised by `src/oddity_kit.rs` and written by
  `examples/oddity_kit.rs`, regenerated `CREDITS.md` with `refresh.py` from the repo root (fetched WAVs unchanged),
  and updated the matching prose/pins in `docs/guide/src/22-the-drum-machine.md` and `docs/guide/check.sh`.
  Report-only rulings recorded without code change: the pinned 15-kit count is the approved-roster contract (a
  deliberate count pin whose failure message explains it); `refresh.py`'s curl/zip calls fail loudly as tracebacks
  per the script's existing style (acceptable for a developer script); `docs/guide/src/02-install.md` was an
  out-of-Files truthfulness edit disclosed in Progress; the 2 LSB native tolerance was not measured on another
  architecture; and the existing `808`/`909`/`acoustic` byte identity is a one-time `git diff --exit-code` gate from
  the refresh plan, not a permanent test. Gates: `cargo nextest run --workspace` 3432 passed / 1 skipped, clippy
  clean, `cargo fmt --check` clean, `./docs/guide/check.sh` ok.
- PR — opened as <https://github.com/iansaiccount/takkaacid/pull/122> from `phase-73-drum-kits` to `main`. Final gates
  re-run by the orchestrator: `cargo nextest run --workspace` 3432 passed / 1 skipped, clippy `-D warnings` clean,
  `cargo fmt --check` clean, `./docs/guide/check.sh` ok; no `takka-acid` or Xvfb process left running.
