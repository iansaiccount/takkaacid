# The CORGY bank's programs and samples

Everything CORGY plays in this build is either **self-authored** code or **CC0 (public domain
dedication)** material already carried by the repository. Nothing here is a Korg sample, a Korg
ROM dump, or factory program data. The source recordings underneath `kits/samples` and `kits/808`
are documented in full in [`kits/CREDITS.md`](../kits/CREDITS.md); this page records what CORGY
uses and the licensing statement for the rest.

## Programs

The `TakkaCorgy` starter bank — 41 programs in `src/corgy_patches.rs`, including `CORGY INIT`,
`HOUSE ORG`, `PIANO STAB`, `STARFIELD`, `SITAR`, `TABLA BAY`, `TABLA DAY`, `TANPURA`, `RAVE PIANO`,
`SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS` and `MOTOWN` — is original
data authored for takka-acid in the 143-byte M1 program layout. No Korg factory program bytes or factory program names are bundled.
`HOUSE ORG` is modelled on Organ 2, `PIANO STAB` on Piano 16 and `STARFIELD` on Universe, each
written from scratch as original parameter data. There is no bundled third-party bank.

Imported bank files (`<data>/corgy/*.json`) are **player-supplied**: they are not shipped with
the app, and the importer only parses files the player chooses to load. The importer accepts
standard M1 program dumps, but no Korg factory data is bundled or redistributed.

## Korg factory preload (player-supplied, not bundled)

Korg publishes the M1 factory preload data at
<https://www.korg.com/us/support/download/software/1/139/3374/> (`M1 - Factory Preload Data`,
KORG USA), as `M1_Preload.zip`. It is Korg's copyrighted material, governed by Korg's Software
Licensing Agreement on that page: Korg grants the original purchaser a non-exclusive right to use
the licensed program and data on associated Korg product(s) and/or a single computer under their
control, used by one person at a time, and restricts duplication, modification, distribution and
resale (with a carve-out for derivative works based on the data file(s)). Nothing from it is
bundled, committed or redistributed by takka-acid; a player may download it from Korg and load it
through `IMPORT SYSEX` as a user bank under `<data>/corgy/`.

## Self-authored procedural samples

The following multisounds are PCM generated in Rust by `src/corgy_samples.rs` at the engine rate.
They are self-authored, written for takka-acid, and carry no external sample data or licence
obligations:

- `APiano`, `EPiano2`
- `MagicOrgan`
- `Fretless`, `SynthBass1`
- `PanFlute`
- `Voices`, `Choir`
- `Brass1`, `Brass2`, `TenorSax`
- `DwgsPiano`, `DwgsBass`, `DwgsBell`
- `SquareWave`, `SawWave`, `Pulse25`
- `Vibes`, `Tubular`

## CC0 recordings reused from `kits/samples`

These multisounds reuse CC0 recordings already shipped in the repository through
`sampler_patches::POOL` (the `kits/samples` pool). Sources are the Versilian Community Sample
Library (VCSL, <https://github.com/sgossner/vcsl>, dedicated to CC0) and Sonic Pi's sample set
(<https://github.com/smpldsnds/sonic-pi-samples>, CC0). Full processing notes are in
[`kits/CREDITS.md`](../kits/CREDITS.md).

| pool recording | CORGY multisound(s) | source | licence |
| --- | --- | --- | --- |
| `organ-low`, `organ-high` | `Organ1` | VCSL pipe organ, open flute stop, soft — <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Quiet/NT5_Man3Quiet_C2_rr1.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Quiet/NT5_Man3Quiet_C4_rr1.wav> | CC0 (Versilian Community Sample Library) |
| `organ-stab-low`, `organ-stab-high` | `Organ2` | VCSL pipe organ, open flute stop, loud — <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Loud/Rode_Man3Open_C2.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Loud/Rode_Man3Open_C4.wav> | CC0 (Versilian Community Sample Library) |
| `rhodes-low`, `rhodes-mid`, `rhodes-high` | `EPiano1` | VCSL TX81Z FM piano — <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C1_vl2.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C4_vl2.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C6_vl2.wav> | CC0 (Versilian Community Sample Library) |
| `strings-low`, `strings-high` | `Strings` | VCSL bowed psaltery, long bow — <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/LongBow/BowedPsaltery_C4_Main_LongBow_rr1.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/LongBow/BowedPsaltery_C5_Main_LongBow_rr1.wav> | CC0 (Versilian Community Sample Library) |
| `strings-pluck-low`, `strings-pluck-high` | `Guitar1` | VCSL bowed psaltery, plucked — <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/Pluck/BowedPsaltery_C4_Main_Pluck_rr1.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/Pluck/BowedPsaltery_C5_Main_Pluck_rr1.wav> | CC0 (Versilian Community Sample Library) |
| `flute-low`, `flute-high` | `Flute` | VCSL baroque soprano recorder, sustained — <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Baroque%20Soprano%20Recorder/Sustain/SopRecorder_Sus_C4_rr1_Main.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Baroque%20Soprano%20Recorder/Sustain/SopRecorder_Sus_C5_rr1_Main.wav> | CC0 (Versilian Community Sample Library) |
| `marimba-soft-low`, `marimba-soft-mid`, `marimba-soft-high` | `Karimba` | VCSL marimba, soft mallet — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_F1_soft_01.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C4_soft_01.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_B4_soft_01.wav> | CC0 (Versilian Community Sample Library) |
| `marimba-hard-low`, `marimba-hard-mid`, `marimba-hard-high` | `SynMallet` | VCSL marimba, hard mallet — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_F1_loud_01.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C4_loud_01.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C6_loud_01.wav> | CC0 (Versilian Community Sample Library) |
| `koto-low`, `koto-high` | `Sitar1` | VCSL dan tranh, plucked — <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Normal/B3_ff_1.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Normal/B4_ff_1.wav> | CC0 (Versilian Community Sample Library) |
| `koto-trem-low`, `koto-trem-high` | `KotoTrem` | VCSL dan tranh, tremolo — <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Tremolo/B2_Trem_1.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Tremolo/B4_Trem_1.wav> | CC0 (Versilian Community Sample Library) |
| `bass-deep` | `ABass` | Sonic Pi electric bass, thick — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bass_thick_c.ogg> | CC0 (Sonic Pi's sample set) |
| `bass-round` | `PickBass` | Sonic Pi electric bass, plucked — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bass_woodsy_c.ogg> | CC0 (Sonic Pi's sample set) |
| `glass-bell-low`, `glass-bell-high` | `Bell` | VCSL wine glasses, struck — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Releases/Fast/glass1_D%234_Fast_1_Decay.wav>, <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Releases/Fast/glass4_D5_Fast_1_Decay.wav> | CC0 (Versilian Community Sample Library) |

## CC0 percussion from the `808` kit

The 16 percussion multisounds reuse the CC0 `808` kit WAVs already carried in `kits/808` (through
`kits::factory_voice_bytes`). Sources are Sonic Pi's sample set
(<https://github.com/smpldsnds/sonic-pi-samples>) and VCSL
(<https://github.com/sgossner/vcsl>), all CC0; see [`kits/CREDITS.md`](../kits/CREDITS.md) for the
per-file source URLs and processing notes.

| of the 808 kit | CORGY multisound | source | licence |
| --- | --- | --- | --- |
| `808/KICK.wav` | `Kick` | Sonic Pi `bd_fat.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bd_fat.ogg> | CC0 (Sonic Pi's sample set) |
| `808/SNR.wav` | `Snare` | Sonic Pi `sn_dolf.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/sn_dolf.ogg> | CC0 (Sonic Pi's sample set) |
| `808/RIM.wav` | `Rim` | Sonic Pi `elec_tick.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_tick.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CLAP.wav` | `Clap` | Sonic Pi `perc_snap2.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/perc_snap2.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CHH.wav` | `ClosedHat` | Sonic Pi `hat_cats.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_cats.ogg> | CC0 (Sonic Pi's sample set) |
| `808/OHH.wav` | `OpenHat` | Sonic Pi `hat_zild.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_zild.ogg> | CC0 (Sonic Pi's sample set) |
| `808/LOT.wav` | `TomLow` | Sonic Pi `elec_bong.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_bong.ogg> | CC0 (Sonic Pi's sample set) |
| `808/MID.wav` | `TomMid` | Sonic Pi `elec_wood.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_wood.ogg> | CC0 (Sonic Pi's sample set) |
| `808/HTOM.wav` | `TomHigh` | Sonic Pi `elec_fuzz_tom.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_fuzz_tom.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CRS.wav` | `Crash` | Sonic Pi `elec_cymbal.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_cymbal.ogg> | CC0 (Sonic Pi's sample set) |
| `808/RDE.wav` | `Ride` | VCSL suspended cymbal, stick — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Suspended%20Cymbal%201/susCymb1_hit_stick_mp1.wav> | CC0 (Versilian Community Sample Library) |
| `808/CWB.wav` | `Cowbell` | Sonic Pi `drum_cowbell.ogg` — <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/drum_cowbell.ogg> | CC0 (Sonic Pi's sample set) |
| `808/LCO.wav` | `CongaLow` | VCSL conga, tumba, muted — <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Tumba_HitFM_v2_rr1_Sum.wav> | CC0 (Versilian Community Sample Library) |
| `808/HCO.wav` | `CongaHigh` | VCSL conga, quinto, muted — <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Quinto_HitFM1_v2_rr1_Sum.wav> | CC0 (Versilian Community Sample Library) |
| `808/CLV.wav` | `Clave` | VCSL claves 2 — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claves/Claves2_Hit_v2_rr1_Mid.wav> | CC0 (Versilian Community Sample Library) |
| `808/SHK.wav` | `Shaker` | VCSL large shaker — <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Large/LShaker_Hit_rr1_Mid.wav> | CC0 (Versilian Community Sample Library) |

## Non-affiliation

CORGY is an independent, functional compatibility instrument written for takka-acid. It is **not affiliated with, endorsed by, or sponsored by Korg**. Korg and M1 are trademarks of their
respective owner and are named only to describe the program layout, multisound mapping and SysEx
compatibility. No Korg ROM samples, ROM/firmware dumps, or factory program/combination data are
bundled, and no Korg M1 ROM or factory bytes are used to build the sample bank or starter bank.
