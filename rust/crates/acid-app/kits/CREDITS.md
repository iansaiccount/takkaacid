# The factory kits' and sampler pool's samples

Every fetched WAV in this folder is **CC0 (public domain dedication)**. Nothing here is merely "royalty-free": a bundled sample is redistributed inside the app, which is a different right, so nothing goes in this folder that does not say CC0 in its own source's words. The `oddity` and `forro` kits and the ten self-authored forró pool recordings (`sanfona-low`, `sanfona-high`, `rabeca-low`, `rabeca-high`, `cavaquinho-mid`, `baixo-pizz`, `triangle-open`, `zabumba-low`, `zabumba-stick`, `pandeiro-open`) are the exception: they are original synthesis written in this repository, not recordings from any collection.

`refresh.py` beside this page fetched every third-party recording and shaped it (the self-authored recordings are rendered by the Rust examples named below), and generated this page from the same table — so a credit and the bytes beside it cannot disagree.

## Collections

### Sonic Pi's sample set

- **Source:** <https://github.com/smpldsnds/sonic-pi-samples>
- **Licence:** CC0 (Sonic Pi's sample set)

> All other samples in this directory are from http://freesound.org and have also been placed in the public domain via the Creative Commons 0 License: http://creativecommons.org/publicdomain/zero/1.0/

### VCSL — Versilian Community Sample Library

- **Source:** <https://github.com/sgossner/vcsl>
- **Licence:** CC0 (VCSL — Versilian Community Sample Library)

> This collection is under a Creative Commons 0 license. Essentially it's Public Domain- you can do whatever you want with these sounds (even make commercial software), no royalties, no credit, no special terms.

### VSCO-2-CE — Versilian Community Sample Library

- **Source:** <https://github.com/sgossner/VSCO-2-CE>
- **Licence:** CC0 (VSCO-2-CE — Versilian Community Sample Library)

> The library is under a Creative Commons 0 (i.e. public domain) license.

### Meta Open Sound instruments

- **Source:** <https://github.com/facebookincubator/Meta-open-sound>
- **Licence:** CC0 (Meta Open Sound instruments)

> The instruments are public domain under CC0 1.0 Universal (LICENSE): use them commercially, change them, and redistribute them, and you don't need to credit anyone.

### FreePats

- **Source:** <https://github.com/freepats>
- **Licence:** CC0 (FreePats)

> Published under the terms of Creative Commons CC0 public domain dedication: https://creativecommons.org/publicdomain/zero/1.0/

### Producer Space

- **Source:** <https://producerspace.com/license>
- **Licence:** CC0 (Producer Space)

> All Producer Space samples are released to the public domain under the Creative Commons CC0 1.0 Universal (Public Domain Dedication).

### Karoryfer 272 Merry Orks

- **Source:** <https://github.com/sfzinstruments/karoryfer.272-merry-orks>
- **Licence:** CC0 (Karoryfer 272 Merry Orks)

> All our free sample libraries are under a Creative Commons Zero license. Older downloads may include a less permissive license, but we changed that and now they are all CC0. Only Marie Ork has a different license.

### MckSamplePacks

- **Source:** <https://github.com/MckAudio/MckSamplePacks>
- **Licence:** CC0 (MckSamplePacks)

> Creative Commons Legal Code / CC0 1.0 Universal (LICENSE). I made recordings of my drum machines / synthesizers to use them in a different context without the need to have the hardware available.

### BushDrum

- **Source:** <https://github.com/EwonRael/BushDrum>
- **Licence:** CC0 (BushDrum)

> BushDrum, named after Kate Bush, is a sfz instrument made from 44.1 kHz samples of the original LinnDrum drum machine. Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).

### Karoryfer Gogodze Phu Vol I

- **Source:** <https://github.com/sfzinstruments/karoryfer.gogodze-phu-vol-i>
- **Licence:** CC0 (Karoryfer Gogodze Phu Vol I)

> This instrument is open source, and you can do whatever you want with it. Royalty-free for all commercial and non-commercial use. Copyright 2018 Karoryfer Lecolds. Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).

### Roda CT pack

- **Source:** <https://github.com/pkied/Roda-CT-pack>
- **Licence:** CC0 (Roda CT pack)

> Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).

## What was done to the drum kits

Each file was decoded, folded to one channel, resampled to 44.1 kHz, trimmed to at most 0.6 s — except `vox`, whose vocal phrases keep up to 3.0 s — with a 10 ms fade at the tail, and peak-normalised. Nothing else: no EQ, no compression, no pitch shift. What makes an `808` kick sound like an `808` rather than like the recording it came from is the kit's own per-voice defaults, not the file.

## `acoustic`

A kit of real drums and percussion: every voice is a recording from the Versilian Community Sample Library.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `acoustic/KICK.wav` | KICK | Bass Drum 1, hard hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Bass%20Drum%201/BDrumNew_hit_v5_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/SNR.wav` | SNR | Snare Drum, Modern 1, stick hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Snare%20Drum%2C%20Modern%201/Snare2_HitSN_v5_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/RIM.wav` | RIM | Tom 1, rim shot | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Tom%201/TomH_rimS_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/CLAP.wav` | CLAP | Claps, single | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/CHH.wav` | CHH | Hi-hat, closed | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Hi-Hat%20Cymbal/HiHat_HitC_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/OHH.wav` | OHH | Hi-hat, open | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Hi-Hat%20Cymbal/HiHat_HitO_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/LOT.wav` | LOT | Tom 2, low, stick hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Tom%202/Stick/TomL_HitS_v3_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/MID.wav` | MID | Legacy tenor tom, lower, medium | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Legacy%20Toms/tenor_lower/tenor_mf_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/HTOM.wav` | HTOM | Tom 1, high, stick hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Tom%201/Stick/TomH_HitS_v3_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/CRS.wav` | CRS | Suspended cymbal, hardest hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Suspended%20Cymbal%201/susCymb1_hit_fff1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/RDE.wav` | RDE | Suspended cymbal, on the bell | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Suspended%20Cymbal%201/susCymb1_hit_bell_mf1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/CWB.wav` | CWB | Cowbell 1, normal | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Cowbells/Cowbell1_Normal_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/LCO.wav` | LCO | Conga, tumba (low), open tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Tumba_HitN_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/HCO.wav` | HCO | Conga, quinto (high), open tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Quinto_HitN_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/CLV.wav` | CLV | Claves 1, hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claves/Claves1_Hit_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `acoustic/SHK.wav` | SHK | Small shaker, slap | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Small/Mid_Shaker_Slap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |

## `808`

A drum machine kit, long and dark. The kick, snare, hats and electro voices are CC0 freesound one-shots collected by Sonic Pi; the ride, congas, claves and shaker are Versilian recordings.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `808/KICK.wav` | KICK | fat bass drum | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bd_fat.ogg> | CC0 (Sonic Pi's sample set) |
| `808/SNR.wav` | SNR | snare drum | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/sn_dolf.ogg> | CC0 (Sonic Pi's sample set) |
| `808/RIM.wav` | RIM | electro tick | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_tick.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/perc_snap2.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CHH.wav` | CHH | hi-hat | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_cats.ogg> | CC0 (Sonic Pi's sample set) |
| `808/OHH.wav` | OHH | hi-hat | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_zild.ogg> | CC0 (Sonic Pi's sample set) |
| `808/LOT.wav` | LOT | electro bongo | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_bong.ogg> | CC0 (Sonic Pi's sample set) |
| `808/MID.wav` | MID | electro wood block | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_wood.ogg> | CC0 (Sonic Pi's sample set) |
| `808/HTOM.wav` | HTOM | electro fuzz tom | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_fuzz_tom.ogg> | CC0 (Sonic Pi's sample set) |
| `808/CRS.wav` | CRS | electro cymbal | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_cymbal.ogg> | CC0 (Sonic Pi's sample set) |
| `808/RDE.wav` | RDE | Suspended cymbal, stick, medium | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Suspended%20Cymbal%201/susCymb1_hit_stick_mp1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `808/CWB.wav` | CWB | cowbell | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/drum_cowbell.ogg> | CC0 (Sonic Pi's sample set) |
| `808/LCO.wav` | LCO | Conga, tumba (low), muted tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Tumba_HitFM_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `808/HCO.wav` | HCO | Conga, quinto (high), muted tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Quinto_HitFM1_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `808/CLV.wav` | CLV | Claves 2, hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claves/Claves2_Hit_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `808/SHK.wav` | SHK | Large shaker, hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Large/LShaker_Hit_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |

## `909`

A drum machine kit, brighter and tighter than `808`. The kick, snare, hats and cymbals are CC0 freesound one-shots collected by Sonic Pi; the toms, cowbell and percussion are Versilian recordings.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `909/KICK.wav` | KICK | haus bass drum | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bd_haus.ogg> | CC0 (Sonic Pi's sample set) |
| `909/SNR.wav` | SNR | snare drum | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/sn_generic.ogg> | CC0 (Sonic Pi's sample set) |
| `909/RIM.wav` | RIM | electro pop | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/elec_pop.ogg> | CC0 (Sonic Pi's sample set) |
| `909/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/perc_snap.ogg> | CC0 (Sonic Pi's sample set) |
| `909/CHH.wav` | CHH | hi-hat | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_tap.ogg> | CC0 (Sonic Pi's sample set) |
| `909/OHH.wav` | OHH | hi-hat | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/hat_psych.ogg> | CC0 (Sonic Pi's sample set) |
| `909/LOT.wav` | LOT | Tom 2, low, mallet | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Tom%202/Mallet/TomL_HitM_v3_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/MID.wav` | MID | Tom 1, high, mallet | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Tom%201/Mallet/TomH_HitM_v3_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/HTOM.wav` | HTOM | Legacy tenor tom, higher, medium | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Legacy%20Toms/tenor_higher/tenorH_mf_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/CRS.wav` | CRS | cymbal, hard | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/drum_cymbal_hard.ogg> | CC0 (Sonic Pi's sample set) |
| `909/RDE.wav` | RDE | cymbal, soft | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/drum_cymbal_soft.ogg> | CC0 (Sonic Pi's sample set) |
| `909/CWB.wav` | CWB | Cowbell 2, normal | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Cowbells/Cowbell2_Normal_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/LCO.wav` | LCO | Conga, tumba (low), open tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Tumba_HitN_v3_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/HCO.wav` | HCO | Conga, open tone | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Conga_HitN_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/CLV.wav` | CLV | Claves, loud | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claves/Legacy/claves_ff.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `909/SHK.wav` | SHK | Large shaker, shake down | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Large/LShaker_Shake1D_rr2_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |

## `606`

A classic analog drum machine kit: RD-6 kick, snare, clap, hats and toms with DR-5 fills and a TR-606 cymbal, all recordings of the hardware from MckSamplePacks.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `606/KICK.wav` | KICK | RD-6 bass drum | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/BD/001.wav> | CC0 (MckSamplePacks) |
| `606/SNR.wav` | SNR | RD-6 snare drum | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/SD/001.wav> | CC0 (MckSamplePacks) |
| `606/RIM.wav` | RIM | DR-5 wood block | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/007_Wood_Block.wav> | CC0 (MckSamplePacks) |
| `606/CLAP.wav` | CLAP | RD-6 hand clap | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/CLAP/001.wav> | CC0 (MckSamplePacks) |
| `606/CHH.wav` | CHH | RD-6 closed hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/HATS/001.wav> | CC0 (MckSamplePacks) |
| `606/OHH.wav` | OHH | RD-6 open hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/HATS/002.wav> | CC0 (MckSamplePacks) |
| `606/LOT.wav` | LOT | RD-6 low tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/TOMS/001.wav> | CC0 (MckSamplePacks) |
| `606/MID.wav` | MID | RD-6 mid tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/TOMS/003.wav> | CC0 (MckSamplePacks) |
| `606/HTOM.wav` | HTOM | RD-6 high tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RD6/TOMS/005.wav> | CC0 (MckSamplePacks) |
| `606/CRS.wav` | CRS | 606 cymbal | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/024_606_Cymbal.wav> | CC0 (MckSamplePacks) |
| `606/RDE.wav` | RDE | DR-5 ride cymbal | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/HATS/014_Ride_Cymbal.wav> | CC0 (MckSamplePacks) |
| `606/CWB.wav` | CWB | TR-808 cowbell | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/036_TR-808_Cowbell.wav> | CC0 (MckSamplePacks) |
| `606/LCO.wav` | LCO | DR-5 low conga open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/013_Conga_Low_Open.wav> | CC0 (MckSamplePacks) |
| `606/HCO.wav` | HCO | DR-5 high conga open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/012_Conga_High_Open.wav> | CC0 (MckSamplePacks) |
| `606/CLV.wav` | CLV | DR-5 claves | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/015_Claves.wav> | CC0 (MckSamplePacks) |
| `606/SHK.wav` | SHK | DR-5 shaker | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/020_Shaker.wav> | CC0 (MckSamplePacks) |

## `707`

A classic digital drum machine kit: TR-707 kick, snare, rim, clap, hats, toms and cymbals with 727 congas and agogo and 808 claves, from MckSamplePacks.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `707/KICK.wav` | KICK | 707 bass drum | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/BD/009_707_Bass_Drum_1.wav> | CC0 (MckSamplePacks) |
| `707/SNR.wav` | SNR | 707 snare drum | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/SD/008_707_Snare_Dum_1.wav> | CC0 (MckSamplePacks) |
| `707/RIM.wav` | RIM | 707 rim shot | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/012_707_Rim_Shot.wav> | CC0 (MckSamplePacks) |
| `707/CLAP.wav` | CLAP | 707 hand clap | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/021_707_Hand_Clap.wav> | CC0 (MckSamplePacks) |
| `707/CHH.wav` | CHH | 707 closed hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/012_707_Closed_HiHat.wav> | CC0 (MckSamplePacks) |
| `707/OHH.wav` | OHH | 707 open hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/011_707_Open_HiHat.wav> | CC0 (MckSamplePacks) |
| `707/LOT.wav` | LOT | 707 low tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/TOMS/025_707_Low_Tom.wav> | CC0 (MckSamplePacks) |
| `707/MID.wav` | MID | 707 mid tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/TOMS/026_707_Mid_Tom.wav> | CC0 (MckSamplePacks) |
| `707/HTOM.wav` | HTOM | 707 high tom | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/TOMS/027_707_High_Tom.wav> | CC0 (MckSamplePacks) |
| `707/CRS.wav` | CRS | 707 crash cymbal | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/022_707_Crash_Cymbal.wav> | CC0 (MckSamplePacks) |
| `707/RDE.wav` | RDE | 707 ride cymbal | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/028_707_Ride_Cymbal.wav> | CC0 (MckSamplePacks) |
| `707/CWB.wav` | CWB | 727 agogo mid | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/015_727_Agogo_Mid.wav> | CC0 (MckSamplePacks) |
| `707/LCO.wav` | LCO | 727 low conga | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/001_727_Low_Conga.wav> | CC0 (MckSamplePacks) |
| `707/HCO.wav` | HCO | 727 open high conga | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/002_727_Open_High_Conga.wav> | CC0 (MckSamplePacks) |
| `707/CLV.wav` | CLV | 808 claves 1 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/010_808_Claves_1.wav> | CC0 (MckSamplePacks) |
| `707/SHK.wav` | SHK | 707 tambourine | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/036_707_Tambourine.wav> | CC0 (MckSamplePacks) |

## `727`

A Latin percussion machine kit: TR-727 quijada, timbales, bongo, agogos, congas, star chime and cabasa over a borrowed 707 rhythm section, from MckSamplePacks.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `727/KICK.wav` | KICK | 707 bass drum (borrowed rhythm section) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/BD/009_707_Bass_Drum_1.wav> | CC0 (MckSamplePacks) |
| `727/SNR.wav` | SNR | 707 snare drum (borrowed) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/SD/008_707_Snare_Dum_1.wav> | CC0 (MckSamplePacks) |
| `727/RIM.wav` | RIM | 727 quijada | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/031_727_Quijada.wav> | CC0 (MckSamplePacks) |
| `727/CLAP.wav` | CLAP | 707 hand clap (borrowed) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/021_707_Hand_Clap.wav> | CC0 (MckSamplePacks) |
| `727/CHH.wav` | CHH | 707 closed hi-hat (borrowed) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/012_707_Closed_HiHat.wav> | CC0 (MckSamplePacks) |
| `727/OHH.wav` | OHH | 707 open hi-hat (borrowed) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/011_707_Open_HiHat.wav> | CC0 (MckSamplePacks) |
| `727/LOT.wav` | LOT | 727 low timbale | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/004_727_Low_Timbale.wav> | CC0 (MckSamplePacks) |
| `727/MID.wav` | MID | 727 high timbale | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/005_727_High_Timbale.wav> | CC0 (MckSamplePacks) |
| `727/HTOM.wav` | HTOM | 727 high bongo | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/007_727_High_Bongo.wav> | CC0 (MckSamplePacks) |
| `727/CRS.wav` | CRS | 707 crash cymbal (borrowed) | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/HATS/022_707_Crash_Cymbal.wav> | CC0 (MckSamplePacks) |
| `727/RDE.wav` | RDE | 727 agogo high | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/016_727_Agogo_High.wav> | CC0 (MckSamplePacks) |
| `727/CWB.wav` | CWB | 727 agogo low | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/014_727_Agogo_Low.wav> | CC0 (MckSamplePacks) |
| `727/LCO.wav` | LCO | 727 low conga | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/001_727_Low_Conga.wav> | CC0 (MckSamplePacks) |
| `727/HCO.wav` | HCO | 727 open high conga | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/002_727_Open_High_Conga.wav> | CC0 (MckSamplePacks) |
| `727/CLV.wav` | CLV | 727 star chime | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/035_727_Star_Chime.wav> | CC0 (MckSamplePacks) |
| `727/SHK.wav` | SHK | 727 cabasa | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/TR8/PERC/028_727_Cabasa.wav> | CC0 (MckSamplePacks) |

## `linndrum`

A classic sampled drum machine kit: the LinnDrum LM-2 from EwonRael's CC0 BushDrum SFZ instrument.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `linndrum/KICK.wav` | KICK | LinnDrum kick | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/kick.wav> | CC0 (BushDrum) |
| `linndrum/SNR.wav` | SNR | LinnDrum snare | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/snare-m.wav> | CC0 (BushDrum) |
| `linndrum/RIM.wav` | RIM | LinnDrum high stick | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/stick-h.wav> | CC0 (BushDrum) |
| `linndrum/CLAP.wav` | CLAP | LinnDrum hand clap | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/clap.wav> | CC0 (BushDrum) |
| `linndrum/CHH.wav` | CHH | LinnDrum closed hi-hat | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/hihat-closed.wav> | CC0 (BushDrum) |
| `linndrum/OHH.wav` | OHH | LinnDrum open hi-hat | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/hihat-open.wav> | CC0 (BushDrum) |
| `linndrum/LOT.wav` | LOT | LinnDrum low tom | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/tom-l.wav> | CC0 (BushDrum) |
| `linndrum/MID.wav` | MID | LinnDrum mid tom | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/tom-m.wav> | CC0 (BushDrum) |
| `linndrum/HTOM.wav` | HTOM | LinnDrum high tom | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/tom-h.wav> | CC0 (BushDrum) |
| `linndrum/CRS.wav` | CRS | LinnDrum crash cymbal | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/crash.wav> | CC0 (BushDrum) |
| `linndrum/RDE.wav` | RDE | LinnDrum ride cymbal | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/ride.wav> | CC0 (BushDrum) |
| `linndrum/CWB.wav` | CWB | LinnDrum cowbell | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/cowb.wav> | CC0 (BushDrum) |
| `linndrum/LCO.wav` | LCO | LinnDrum low conga | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/conga-l.wav> | CC0 (BushDrum) |
| `linndrum/HCO.wav` | HCO | LinnDrum high conga | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/conga-h.wav> | CC0 (BushDrum) |
| `linndrum/CLV.wav` | CLV | LinnDrum mid stick | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/stick-m.wav> | CC0 (BushDrum) |
| `linndrum/SHK.wav` | SHK | LinnDrum cabasa | <https://raw.githubusercontent.com/EwonRael/BushDrum/main/cabasa.wav> | CC0 (BushDrum) |

## `rx5`

A classic digital drum machine kit: a full Yamaha RX5 set of bass drum, snare, rim, claps, hats, toms, cymbals, cowbell, congas, castanet and shaker, from MckSamplePacks.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `rx5/KICK.wav` | KICK | RX5 bass drum 1 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/BD/001_Bass_Drum_1.wav> | CC0 (MckSamplePacks) |
| `rx5/SNR.wav` | SNR | RX5 snare drum 1 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/SD/001_Snare_Drum_1.wav> | CC0 (MckSamplePacks) |
| `rx5/RIM.wav` | RIM | RX5 rim shot 1 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/SD/004_Rim_Shot_1.wav> | CC0 (MckSamplePacks) |
| `rx5/CLAP.wav` | CLAP | RX5 hand claps | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/001_Claps.wav> | CC0 (MckSamplePacks) |
| `rx5/CHH.wav` | CHH | RX5 closed hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/HATS/001_HiHat_Closed.wav> | CC0 (MckSamplePacks) |
| `rx5/OHH.wav` | OHH | RX5 open hi-hat | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/HATS/002_HiHat_Open.wav> | CC0 (MckSamplePacks) |
| `rx5/LOT.wav` | LOT | RX5 tom 1 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/TOMS/001_Tom_1.wav> | CC0 (MckSamplePacks) |
| `rx5/MID.wav` | MID | RX5 tom 2 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/TOMS/002_Tom_2.wav> | CC0 (MckSamplePacks) |
| `rx5/HTOM.wav` | HTOM | RX5 tom 3 | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/TOMS/003_Tom_3.wav> | CC0 (MckSamplePacks) |
| `rx5/CRS.wav` | CRS | RX5 crash cymbal | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/HATS/005_Crash_Cymbal.wav> | CC0 (MckSamplePacks) |
| `rx5/RDE.wav` | RDE | RX5 ride cymbal edge | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/HATS/004_Ride_Edge.wav> | CC0 (MckSamplePacks) |
| `rx5/CWB.wav` | CWB | RX5 cowbell | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/003_Cowbell.wav> | CC0 (MckSamplePacks) |
| `rx5/LCO.wav` | LCO | RX5 low conga | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/007_Conga_Low.wav> | CC0 (MckSamplePacks) |
| `rx5/HCO.wav` | HCO | RX5 high conga open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/006_Conga_High_Open.wav> | CC0 (MckSamplePacks) |
| `rx5/CLV.wav` | CLV | RX5 castanet | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/015_Castanet.wav> | CC0 (MckSamplePacks) |
| `rx5/SHK.wav` | SHK | RX5 shaker | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/PERC/004_Shaker.wav> | CC0 (MckSamplePacks) |

## `synth perc`

Analog synth percussion: FreePats' CC0 synthesizer-percussion kick, snare, clap, hats, toms, cymbals, claves and shaker with MckSamplePacks DR-5 wood block, cowbell and congas.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `synth perc/KICK.wav` | KICK | synth kick | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Kick04.flac> | CC0 (FreePats) |
| `synth perc/SNR.wav` | SNR | synth snare | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Snare09.flac> | CC0 (FreePats) |
| `synth perc/RIM.wav` | RIM | wood block fill | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/007_Wood_Block.wav> | CC0 (MckSamplePacks) |
| `synth perc/CLAP.wav` | CLAP | synth clap | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Clap01.flac> | CC0 (FreePats) |
| `synth perc/CHH.wav` | CHH | synth closed hi-hat | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/ClosedHiHat01-01.flac> | CC0 (FreePats) |
| `synth perc/OHH.wav` | OHH | synth open hi-hat | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/OpenHiHat02-01.flac> | CC0 (FreePats) |
| `synth perc/LOT.wav` | LOT | synth low tom | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/LowTom02-01.flac> | CC0 (FreePats) |
| `synth perc/MID.wav` | MID | synth mid tom | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/MidTom02-01.flac> | CC0 (FreePats) |
| `synth perc/HTOM.wav` | HTOM | synth high tom | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/HighTom02-01.flac> | CC0 (FreePats) |
| `synth perc/CRS.wav` | CRS | synth crash cymbal | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Cymbal01-01.flac> | CC0 (FreePats) |
| `synth perc/RDE.wav` | RDE | synth ride cymbal | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Cymbal02.flac> | CC0 (FreePats) |
| `synth perc/CWB.wav` | CWB | TR-808 cowbell fill | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/036_TR-808_Cowbell.wav> | CC0 (MckSamplePacks) |
| `synth perc/LCO.wav` | LCO | low conga fill | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/013_Conga_Low_Open.wav> | CC0 (MckSamplePacks) |
| `synth perc/HCO.wav` | HCO | high conga fill | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/012_Conga_High_Open.wav> | CC0 (MckSamplePacks) |
| `synth perc/CLV.wav` | CLV | synth claves | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Claves01.flac> | CC0 (FreePats) |
| `synth perc/SHK.wav` | SHK | synth shaker | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Shaker04.flac> | CC0 (FreePats) |

## `african`

A West African percussion kit: Karoryfer's Gogodze Phu Vol I bobobo drums with VCSL frame drum, slit drum, bell tree, balafon, agogo, cabasa and claps.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `african/KICK.wav` | KICK | frame drum, low hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Frame%20Drum/HDrumL_Hit_v3_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/SNR.wav` | SNR | bobobo tenor, soft hit | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_tenor_s_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/RIM.wav` | RIM | slit/log drum, high medium | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Slit%20Drum/LogDrumHi_MedM_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/CHH.wav` | CHH | small shaker, fast down | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Small/Mid_ShakerHighFaster_Down_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/OHH.wav` | OHH | large shaker, shake down | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Large/LShaker_Shake1D_rr2_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/LOT.wav` | LOT | bobobo bass drum | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_bass_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/MID.wav` | MID | bobobo tenor, low hit | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_tenor_l_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/HTOM.wav` | HTOM | bobobo treble, low hit | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_treble_l_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/CRS.wav` | CRS | bell tree stroke | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Bell%20Tree/Stroke/BellTree_Stroke_1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/RDE.wav` | RDE | balafon, traditional mallet | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Balafon/Traditional%20Mallet/EthnicXylo_tradM_C4_vl2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/CWB.wav` | CWB | agogo low | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Agogo%20Bells/Agogo_Low_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/LCO.wav` | LCO | bobobo tenor, low hit 2 | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_tenor_l2_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/HCO.wav` | HCO | bobobo treble, soft hit | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/Samples/bobobo/bobobo_treble_s_vl2_rr1.wav> | CC0 (Karoryfer Gogodze Phu Vol I) |
| `african/CLV.wav` | CLV | agogo high | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Agogo%20Bells/Agogo_High_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `african/SHK.wav` | SHK | cabasa hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Cabasa/Cabasa1_Hit_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |

## `darbuka`

A North African and Middle-Eastern percussion kit: FreePats' darbuka and egg shaker with VCSL claps, cowbell and shakers, over Sonic Pi tabla strokes.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `darbuka/KICK.wav` | KICK | darbuka doom bass stroke | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/Darbuka/doom_01_01.flac> | CC0 (FreePats) |
| `darbuka/SNR.wav` | SNR | darbuka tak stroke | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/Darbuka/tak_02_01.flac> | CC0 (FreePats) |
| `darbuka/RIM.wav` | RIM | tabla na soft | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_na_s.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `darbuka/CHH.wav` | CHH | small shaker | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Small/Mid_ShakerHighFaster_Down_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `darbuka/OHH.wav` | OHH | large shaker | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Shaker%2C%20Large/LShaker_Shake1D_rr2_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `darbuka/LOT.wav` | LOT | tabla ghe low | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_ghe1.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/MID.wav` | MID | tabla ghe mid | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_ghe2.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/HTOM.wav` | HTOM | tabla na open | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_na_o.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/CRS.wav` | CRS | darbuka hit | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Darbuka/Darbuka_1_hit_vl2_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `darbuka/RDE.wav` | RDE | tabla na | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_na.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/CWB.wav` | CWB | cowbell | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Cowbells/Cowbell1_Normal_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `darbuka/LCO.wav` | LCO | tabla ghe 4 | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_ghe4.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/HCO.wav` | HCO | tabla te ne | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_te_ne.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/CLV.wav` | CLV | tabla ke | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_ke1.ogg> | CC0 (Sonic Pi's sample set) |
| `darbuka/SHK.wav` | SHK | egg shaker | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/EggShaker/fast_01.flac> | CC0 (FreePats) |

## `samba`

A Rio batucada kit: MckSamplePacks DR-5 surdo, tamborim, pandeiro, cuica, agogo, apito, congas, claves, cabasa and wood block, a VCSL clap, and Roda CT pack berimbau.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `samba/KICK.wav` | KICK | surdo open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/028_Surdo_Open.wav> | CC0 (MckSamplePacks) |
| `samba/SNR.wav` | SNR | tamborim | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/030_Tamborim.wav> | CC0 (MckSamplePacks) |
| `samba/RIM.wav` | RIM | wood block | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/007_Wood_Block.wav> | CC0 (MckSamplePacks) |
| `samba/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samba/CHH.wav` | CHH | shaker | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/020_Shaker.wav> | CC0 (MckSamplePacks) |
| `samba/OHH.wav` | OHH | pandeiro open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/026_Pandiero_Open.wav> | CC0 (MckSamplePacks) |
| `samba/LOT.wav` | LOT | surdo muted | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/029_Surdo_Mute.wav> | CC0 (MckSamplePacks) |
| `samba/MID.wav` | MID | pandeiro muted | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/027_Pandiero_Mute.wav> | CC0 (MckSamplePacks) |
| `samba/HTOM.wav` | HTOM | apito short whistle | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/022_Whistle_Short.wav> | CC0 (MckSamplePacks) |
| `samba/CRS.wav` | CRS | cuica | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/025_Cuica.wav> | CC0 (MckSamplePacks) |
| `samba/RDE.wav` | RDE | berimbau open stroke (Solto_02) | <https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip> | CC0 (Roda CT pack) |
| `samba/CWB.wav` | CWB | agogo | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/024_Agogo.wav> | CC0 (MckSamplePacks) |
| `samba/LCO.wav` | LCO | low conga open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/013_Conga_Low_Open.wav> | CC0 (MckSamplePacks) |
| `samba/HCO.wav` | HCO | high conga open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/012_Conga_High_Open.wav> | CC0 (MckSamplePacks) |
| `samba/CLV.wav` | CLV | claves | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/015_Claves.wav> | CC0 (MckSamplePacks) |
| `samba/SHK.wav` | SHK | cabasa | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/021_Cabasa.wav> | CC0 (MckSamplePacks) |

## `bahia`

An Afro-Bahian percussion kit: MckSamplePacks DR-5 congas, bongos, surdo, pandeiro, cuica, agogo, claves and apito, a VCSL clap, and Roda CT pack caxixi and berimbau.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `bahia/KICK.wav` | KICK | atabaque/conga low open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/013_Conga_Low_Open.wav> | CC0 (MckSamplePacks) |
| `bahia/SNR.wav` | SNR | atabaque/conga high open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/012_Conga_High_Open.wav> | CC0 (MckSamplePacks) |
| `bahia/RIM.wav` | RIM | wood block | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/007_Wood_Block.wav> | CC0 (MckSamplePacks) |
| `bahia/CLAP.wav` | CLAP | hand clap | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `bahia/CHH.wav` | CHH | caxixi hit 3 (Caxixi_03) | <https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip> | CC0 (Roda CT pack) |
| `bahia/OHH.wav` | OHH | pandeiro open | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/026_Pandiero_Open.wav> | CC0 (MckSamplePacks) |
| `bahia/LOT.wav` | LOT | surdo muted | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/029_Surdo_Mute.wav> | CC0 (MckSamplePacks) |
| `bahia/MID.wav` | MID | pandeiro muted | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/027_Pandiero_Mute.wav> | CC0 (MckSamplePacks) |
| `bahia/HTOM.wav` | HTOM | apito long whistle | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/023_Whistle_Long.wav> | CC0 (MckSamplePacks) |
| `bahia/CRS.wav` | CRS | cuica | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/025_Cuica.wav> | CC0 (MckSamplePacks) |
| `bahia/RDE.wav` | RDE | berimbau open stroke (Solto_01) | <https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip> | CC0 (Roda CT pack) |
| `bahia/CWB.wav` | CWB | agogo | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/024_Agogo.wav> | CC0 (MckSamplePacks) |
| `bahia/LCO.wav` | LCO | bongo low | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/009_Bongo_Low.wav> | CC0 (MckSamplePacks) |
| `bahia/HCO.wav` | HCO | bongo high | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/008_Bongo_High.wav> | CC0 (MckSamplePacks) |
| `bahia/CLV.wav` | CLV | claves | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/DR5/PERC/015_Claves.wav> | CC0 (MckSamplePacks) |
| `bahia/SHK.wav` | SHK | caxixi hit 7 (Caxixi_07) | <https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip> | CC0 (Roda CT pack) |

## `vox`

A vocal soundboard kit: the sampler pool's vocal recordings (Sonic Pi, Producer Space and Karoryfer) re-shaped for the drum machine, with an MckSamplePacks RX5 vocal hit.

| file | voice | recording | source | licence |
| --- | --- | --- | --- | --- |
| `vox/KICK.wav` | KICK | vocal percussion kick hit | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Vocal%20Percussion%20FX/VPFX%20-%20Kick%205.wav> | CC0 (Producer Space) |
| `vox/SNR.wav` | SNR | vocal "ah" stab | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Vocal%20Percussion%20FX/VPFX%20-%20Ah%201.wav> | CC0 (Producer Space) |
| `vox/RIM.wav` | RIM | inhale breath | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/misc/inhale_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `vox/CLAP.wav` | CLAP | sung "Come On" phrase | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Soulful%20House%20Vocals/SHV%20-%20Ab%20minor%20-%20124%20BPM%20-%20Come%20On.wav> | CC0 (Producer Space) |
| `vox/CHH.wav` | CHH | trance ad-lib | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Euphoric%20Trance%20Vocals/Ad-Libs/ETV%20Adlib%20-%20001%20-%20136%20BPM%20-%20Eb%20minor.wav> | CC0 (Producer Space) |
| `vox/OHH.wav` | OHH | sung "Hey" | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Soulful%20House%20Vocals/SHV%20-%20Ab%20minor%20-%20124%20BPM%20-%20Hey.wav> | CC0 (Producer Space) |
| `vox/LOT.wav` | LOT | vocal growl vowel | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/vowels/a_from_car_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `vox/MID.wav` | MID | spoken "Change the World" | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Spoken%20Quotes/SQ%20-%20Change%20the%20World.wav> | CC0 (Producer Space) |
| `vox/HTOM.wav` | HTOM | sung "Remember" phrase | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Euphoric%20Trance%20Vocals/Phrases/ETV%20Phrase%20-%20008%20-%20Remember%20-%20136%20BPM%20-%20Eb%20minor.wav> | CC0 (Producer Space) |
| `vox/CRS.wav` | CRS | computer voice "Please Try Again" | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Please%20Try%20Again.wav> | CC0 (Producer Space) |
| `vox/RDE.wav` | RDE | computer voice warning | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Warning.wav> | CC0 (Producer Space) |
| `vox/CWB.wav` | CWB | computer voice access denied | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Access%20Denied.wav> | CC0 (Producer Space) |
| `vox/LCO.wav` | LCO | robotic glitch texture | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/glitch_robot1.ogg> | CC0 (Sonic Pi's sample set) |
| `vox/HCO.wav` | HCO | sustained vocal vowel | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/vowels/ea_from_meat_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `vox/CLV.wav` | CLV | whispered "Sweet" | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Provocative%20Whispers/PW%20-%20Sweet.wav> | CC0 (Producer Space) |
| `vox/SHK.wav` | SHK | RX5 vocal "Hey" hit | <https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/RX5/MISC/001_Hey.wav> | CC0 (MckSamplePacks) |

## `oddity`

A self-authored original synthesis kit: sixteen voices synthesised deterministically by `rust/crates/acid-app/src/oddity_kit.rs` from our own Rust instruments (acid-core's oscillator, filters, envelope and 303 Engine, with fixed-seed noise and ring modulation) and written to WAV by `rust/crates/acid-app/examples/oddity_kit.rs`. No external recording is used and no third-party sample or licence applies.

| file | voice | provenance |
| --- | --- | --- |
| `oddity/KICK.wav` | KICK | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/SNR.wav` | SNR | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/RIM.wav` | RIM | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/CLAP.wav` | CLAP | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/CHH.wav` | CHH | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/OHH.wav` | OHH | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/LOT.wav` | LOT | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/MID.wav` | MID | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/HTOM.wav` | HTOM | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/CRS.wav` | CRS | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/RDE.wav` | RDE | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/CWB.wav` | CWB | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/LCO.wav` | LCO | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/HCO.wav` | HCO | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/CLV.wav` | CLV | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |
| `oddity/SHK.wav` | SHK | self-authored original synthesis synthesised by rust/crates/acid-app/src/oddity_kit.rs and written by rust/crates/acid-app/examples/oddity_kit.rs |

## `forro`

A self-authored original forró percussion kit: sixteen voices synthesised deterministically by `rust/crates/acid-app/src/forro_kit.rs` from our own Rust oscillators, filters, envelopes and fixed-seed noise (zabumba mallet, bacalhau, triangle, agogô, pandeiro, palmas, woodblock, ganzá and zabumba rim) and written to WAV by `rust/crates/acid-app/examples/forro_samples.rs`. No external recording is used and no third-party sample or licence applies.

| file | voice | provenance |
| --- | --- | --- |
| `forro/KICK.wav` | KICK | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/SNR.wav` | SNR | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/RIM.wav` | RIM | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/CLAP.wav` | CLAP | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/CHH.wav` | CHH | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/OHH.wav` | OHH | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/LOT.wav` | LOT | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/MID.wav` | MID | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/HTOM.wav` | HTOM | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/CRS.wav` | CRS | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/RDE.wav` | RDE | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/CWB.wav` | CWB | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/LCO.wav` | LCO | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/HCO.wav` | HCO | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/CLV.wav` | CLV | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |
| `forro/SHK.wav` | SHK | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_kit.rs and written by rust/crates/acid-app/examples/forro_samples.rs |

## The sampler's pool

The sampler is a pitched machine: each file is one note of one instrument, and a patch maps several of them across the keyboard. 75 instruments and 150 recordings — `organ`, `strings`, `flute`, `marimba`, `rhodes`, `koto`, `bass`, `glass`, `piano`, `upright`, `nylon`, `steel`, `harp`, `harpsichord`, `harmonica`, `ocarina`, `sax`, `ukulele`, `hang`, `clavisynth`, `synth`, `acid`, `square`, `choir`, `bell`, `fifths`, `kit`, `vox`, `violin`, `contrabass`, `trumpet`, `horn`, `trombone`, `tuba`, `oboe`, `clarinet`, `bassoon`, `timpani`, `vibraphone`, `xylophone`, `glockenspiel`, `kalimba`, `tabla`, `darbuka`, `bongos`, `congas`, `woodblock`, `claves`, `anvil`, `brake`, `gong`, `shaker`, `acoustic`, `glitch`, `train`, `brick`, `access`, `siren`, `flexatone`, `bubbles`, `zap`, `alien`, `vinyl`, `didgeridoo`, `ocean`, `bowed`, `scifi`, `robot`, `sanfona`, `rabeca`, `cavaquinho`, `baixo`, `triangle`, `zabumba`, `pandeiro` — and every pool name begins with its own instrument prefix. The ten `sanfona`, `rabeca`, `cavaquinho`, `baixo`, `triangle`, `zabumba` and `pandeiro` recordings are self-authored original synthesis from `rust/crates/acid-app/src/forro_samples.rs`, written by `rust/crates/acid-app/examples/forro_samples.rs`; no external recording is used and no third-party licence applies to them.

**A recording's root is measured from the file, not read off its name.** The libraries number their octaves differently — a VCSL `C4` is a piano's `C5` — and a wine glass sits 20 cents off equal temperament. A zone whose root is a semitone out is a machine out of tune in every key it answers, so `refresh.py` writes each root from a measurement of the recording and refuses one that does not repeat there, and the app's own tests refuse the same. An unpitched one-shot has no repeat to check: its root is only the key where it plays at natural speed.

| file | pool | recording | root | length | loop | pitched | source | licence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `samples/organ-low.wav` | `organ-low` | pipe organ, open flute stop, soft | C3 (131.84 Hz) | 2.49 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Quiet/NT5_Man3Quiet_C2_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/organ-high.wav` | `organ-high` | pipe organ, open flute stop, soft | C5 (521.48 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Quiet/NT5_Man3Quiet_C4_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/organ-stab-low.wav` | `organ-stab-low` | pipe organ, open flute stop, loud | C3 (131.10 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Loud/Rode_Man3Open_C2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/organ-stab-high.wav` | `organ-stab-high` | pipe organ, open flute stop, loud | C4 (261.47 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Pipe%20Organ/Loud/Rode_Man3Open_C4.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/strings-low.wav` | `strings-low` | bowed psaltery, long bow | C5 (524.41 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/LongBow/BowedPsaltery_C4_Main_LongBow_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/strings-high.wav` | `strings-high` | bowed psaltery, long bow | C6 (1045.90 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/LongBow/BowedPsaltery_C5_Main_LongBow_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/strings-pluck-low.wav` | `strings-pluck-low` | bowed psaltery, plucked | C5 (523.44 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/Pluck/BowedPsaltery_C4_Main_Pluck_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/strings-pluck-high.wav` | `strings-pluck-high` | bowed psaltery, plucked | C6 (1045.90 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Psaltery%2C%20Bowed%20and%20Plucked/Pluck/BowedPsaltery_C5_Main_Pluck_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/flute-low.wav` | `flute-low` | baroque soprano recorder, sustained | C5 (524.41 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Baroque%20Soprano%20Recorder/Sustain/SopRecorder_Sus_C4_rr1_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/flute-high.wav` | `flute-high` | baroque soprano recorder, sustained | C6 (1045.90 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Baroque%20Soprano%20Recorder/Sustain/SopRecorder_Sus_C5_rr1_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-soft-low.wav` | `marimba-soft-low` | marimba, soft mallet | F2 (87.89 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_F1_soft_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-soft-mid.wav` | `marimba-soft-mid` | marimba, soft mallet | C5 (524.41 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C4_soft_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-soft-high.wav` | `marimba-soft-high` | marimba, soft mallet | B5 (987.30 Hz) | 1.01 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_B4_soft_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-hard-low.wav` | `marimba-hard-low` | marimba, hard mallet | F2 (87.89 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_F1_loud_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-hard-mid.wav` | `marimba-hard-mid` | marimba, hard mallet | C5 (524.41 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C4_loud_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/marimba-hard-high.wav` | `marimba-hard-high` | marimba, hard mallet | C7 (2091.80 Hz) | 1.13 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Marimba/Marimba_hit_Outrigger_C6_loud_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/rhodes-low.wav` | `rhodes-low` | TX81Z FM piano | C1 (32.23 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C1_vl2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/rhodes-mid.wav` | `rhodes-mid` | TX81Z FM piano | C4 (260.74 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C4_vl2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/rhodes-high.wav` | `rhodes-high` | TX81Z FM piano | C6 (1045.90 Hz) | 1.80 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/FM%20Piano/FMPiano_C6_vl2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/koto-low.wav` | `koto-low` | dan tranh, plucked | B4 (486.33 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Normal/B3_ff_1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/koto-high.wav` | `koto-high` | dan tranh, plucked | B5 (987.30 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Normal/B4_ff_1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/koto-trem-low.wav` | `koto-trem-low` | dan tranh, tremolo | B3 (246.09 Hz) | 1.80 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Tremolo/B2_Trem_1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/koto-trem-high.wav` | `koto-trem-high` | dan tranh, tremolo | B5 (984.38 Hz) | 1.80 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Dan%20Tranh/Tremolo/B4_Trem_1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/bass-round.wav` | `bass-round` | electric bass, plucked | C2 (64.45 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bass_woodsy_c.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/bass-deep.wav` | `bass-deep` | electric bass, thick | C2 (64.45 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/bass_thick_c.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/glass-bell-low.wav` | `glass-bell-low` | a wine glass, struck | D#5 (629.88 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Releases/Fast/glass1_D%234_Fast_1_Decay.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glass-bell-high.wav` | `glass-bell-high` | a wine glass, struck | D6 (1180.66 Hz) | 1.32 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Releases/Fast/glass4_D5_Fast_1_Decay.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glass-wash-low.wav` | `glass-wash-low` | a wine glass, rubbed | F#5 (735.35 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Sustains/Slow/glass2_F%234_Slow_1_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glass-wash-high.wav` | `glass-wash-high` | a wine glass, rubbed | D6 (1177.73 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Friction%20Idiophones/Wine%20Glasses/Sustains/Slow/glass4_D5_Slow_2_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/piano-low.wav` | `piano-low` | piano, velocity layer 3, low register | C3 (130.81 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-piano/ogg/INSPiano_Vel03_C3_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/piano-high.wav` | `piano-high` | piano, velocity layer 3, high register | C5 (523.25 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-piano/ogg/INSPiano_Vel03_C5_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/upright-mid.wav` | `upright-mid` | upright piano, medium touch | C4 (261.63 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Keys/Upright%20Nr1/UR1_C4_mf_RR1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/nylon-low.wav` | `nylon-low` | nylon-string guitar, fingerstyle, low register | C3 (130.81 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-nylon-guitar/ogg/INSGuitarNylon_StringLowE_Vel01Finger_C3_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/nylon-high.wav` | `nylon-high` | nylon-string guitar, picked, high register | C5 (523.25 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-nylon-guitar/ogg/INSGuitarNylon_StringG_Vel02Pick_C5_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/steel-low.wav` | `steel-low` | steel-string guitar, low register | C3 (130.81 Hz) | 1.80 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-steel-guitar/ogg/INSGuitarSteel_StringLowE_Vel01_C3_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/steel-high.wav` | `steel-high` | steel-string guitar, high register | C5 (523.25 Hz) | 1.80 s | no | yes | <https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/meta-steel-guitar/ogg/INSGuitarSteel_StringHighE_Vel01_C5_01.ogg> | CC0 (Meta Open Sound instruments) |
| `samples/harp-mid.wav` | `harp-mid` | orchestral harp, plucked, middle register | D4 (293.66 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Harp/KSHarp_D4_mf.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/harpsichord-mid.wav` | `harpsichord-mid` | harpsichord, English, plain stop | C4 (261.63 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Chordophones/Zithers/Harpsichord%2C%20English/Sustains/Normal/ZuckermannKitHarpsi_Normal_Sus_C3_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/harmonica-mid.wav` | `harmonica-mid` | harmonica, sustained, middle register | C5 (523.25 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Free%20Aerophones/Harmonica-Hohner-Special20-C/Sustains/Normal/Hohner-Special20_Normal_C4.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/ocarina-mid.wav` | `ocarina-mid` | ocarina, sustained, high register | C6 (1046.50 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Ocarina%2C%20Typical/Sustains/Sus/StdOcarina_Sus_C5.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/sax-mid.wav` | `sax-mid` | tenor saxophone, sustained, middle register | C5 (523.25 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Reed%20Aerophones/Tenor%20Saxophone/Non-Vibrato/BrettTenor_NV_Main_C4_vl2_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/ukulele-mid.wav` | `ukulele-mid` | ukulele, plucked, middle register | C4 (261.63 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/freepats/ukulele1/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/hang-mid.wav` | `hang-mid` | hang drum, D minor tuning, middle register | D4 (293.66 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/freepats/hang-D-minor/main/samples/D4_01.flac> | CC0 (FreePats) |
| `samples/clavisynth-mid.wav` | `clavisynth-mid` | TX81Z clavisynth, middle register | C6 (1046.50 Hz) | 1.56 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Electrophones/TX81Z/Clavisynth/Clavisynth_C4_vl2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/synth-bass-mid.wav` | `synth-bass-mid` | synth bass, low register | C2 (65.41 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-bass-1/main/samples/C2.flac> | CC0 (FreePats) |
| `samples/acid-bass-mid.wav` | `acid-bass-mid` | FM synth bass, acid register | C2 (65.41 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-bass-2/main/samples/C3.flac> | CC0 (FreePats) |
| `samples/synth-lead-mid.wav` | `synth-lead-mid` | synth bass and lead, middle register | C4 (261.63 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-bass-lead/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/square-lead-mid.wav` | `square-lead-mid` | synth square-wave lead, middle register | C4 (261.63 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-square/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/synth-brass-mid.wav` | `synth-brass-mid` | synth brass, middle register | C4 (261.63 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-brass-1/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/synth-strings-mid.wav` | `synth-strings-mid` | synth strings, middle register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/freepats/synth-strings-1/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/choir-mid.wav` | `choir-mid` | synth choir pad, middle register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/freepats/synth-pad-choir/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/bell-mid.wav` | `bell-mid` | synth crystal bell, middle register | C4 (261.63 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-crystal/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/fifths-mid.wav` | `fifths-mid` | synth lead in fifths, middle register | C4 (261.63 Hz) | 1.60 s | no | yes | <https://raw.githubusercontent.com/freepats/synth-fifths/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/kit-kick.wav` | `kit-kick` | synth drum machine kick | C-1 (8.18 Hz) | 0.22 s | no | no | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Kick04.flac> | CC0 (FreePats) |
| `samples/kit-snare.wav` | `kit-snare` | synth drum machine snare | C2 (65.41 Hz) | 0.22 s | no | no | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Snare09.flac> | CC0 (FreePats) |
| `samples/kit-hat.wav` | `kit-hat` | synth drum machine closed hi-hat | C4 (261.63 Hz) | 0.18 s | no | no | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/ClosedHiHat01-01.flac> | CC0 (FreePats) |
| `samples/kit-clap.wav` | `kit-clap` | synth drum machine hand clap | C6 (1046.50 Hz) | 0.50 s | no | no | <https://raw.githubusercontent.com/freepats/synthesizer-percussion/main/samples/Clap01.flac> | CC0 (FreePats) |
| `samples/choir-aah.wav` | `choir-aah` | choir aah pad, sustained | D#5 (622.25 Hz) | 1.45 s | yes | yes | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/ambi_choir.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/choir-ooh.wav` | `choir-ooh` | sung house choir ooh, sustained | C#5 (554.37 Hz) | 2.50 s | yes | yes | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Soulful%20House%20Vocals/SHV%20-%20Ab%20minor%20-%20124%20BPM%20-%20Ooh%201.wav> | CC0 (Producer Space) |
| `samples/vox-pad.wav` | `vox-pad` | sustained vowel pad | B4 (493.88 Hz) | 0.80 s | yes | yes | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/vowels/ea_from_meat_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `samples/vox-stab.wav` | `vox-stab` | short sung ah vowel stab | C4 (261.63 Hz) | 0.20 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Vocal%20Percussion%20FX/VPFX%20-%20Ah%201.wav> | CC0 (Producer Space) |
| `samples/vox-diva.wav` | `vox-diva` | sung house diva hey stab | E4 (329.63 Hz) | 0.45 s | no | yes | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Soulful%20House%20Vocals/SHV%20-%20Ab%20minor%20-%20124%20BPM%20-%20Hey.wav> | CC0 (Producer Space) |
| `samples/vox-house.wav` | `vox-house` | sung house vocal phrase | G4 (392.00 Hz) | 0.60 s | no | yes | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Soulful%20House%20Vocals/SHV%20-%20Ab%20minor%20-%20124%20BPM%20-%20Come%20On.wav> | CC0 (Producer Space) |
| `samples/vox-trance.wav` | `vox-trance` | sung trance vocal phrase | G#3 (207.65 Hz) | 2.79 s | no | yes | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Euphoric%20Trance%20Vocals/Phrases/ETV%20Phrase%20-%20008%20-%20Remember%20-%20136%20BPM%20-%20Eb%20minor.wav> | CC0 (Producer Space) |
| `samples/vox-adlib.wav` | `vox-adlib` | sung trance ad-lib | C#4 (269.42 Hz) | 0.90 s | no | yes | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Euphoric%20Trance%20Vocals/Ad-Libs/ETV%20Adlib%20-%20001%20-%20136%20BPM%20-%20Eb%20minor.wav> | CC0 (Producer Space) |
| `samples/vox-whisper.wav` | `vox-whisper` | whispered word, unpitched | A4 (440.00 Hz) | 0.93 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Provocative%20Whispers/PW%20-%20Sweet.wav> | CC0 (Producer Space) |
| `samples/vox-perc.wav` | `vox-perc` | beatbox kickdrum, unpitched | C3 (130.81 Hz) | 0.25 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Vocal%20Percussion%20FX/VPFX%20-%20Kick%205.wav> | CC0 (Producer Space) |
| `samples/vox-breath.wav` | `vox-breath` | inhaled breath, unpitched | C4 (261.63 Hz) | 0.50 s | no | no | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/misc/inhale_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `samples/vox-growl.wav` | `vox-growl` | growled vowel as in car | G4 (392.00 Hz) | 1.70 s | no | yes | <https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/samples/vowels/a_from_car_rr1.wav> | CC0 (Karoryfer 272 Merry Orks) |
| `samples/vox-spoken.wav` | `vox-spoken` | spoken quote, unpitched | C4 (261.63 Hz) | 3.00 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Spoken%20Quotes/SQ%20-%20Change%20the%20World.wav> | CC0 (Producer Space) |
| `samples/vox-robot.wav` | `vox-robot` | computer voice warning, unpitched | C4 (261.63 Hz) | 0.56 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Warning.wav> | CC0 (Producer Space) |
| `samples/strings-ens-low.wav` | `strings-ens-low` | cello section, sustained vibrato, low register | C2 (65.41 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Cello%20Section/susvib/susvib_C1_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/strings-ens-mid.wav` | `strings-ens-mid` | violin section, sustained vibrato, middle register | D4 (293.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Violin%20Section/susVib/VlnEns_susVib_D3_v1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/strings-ens-high.wav` | `strings-ens-high` | violin section, sustained vibrato, high register | D6 (1174.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Violin%20Section/susVib/VlnEns_susVib_D5_v1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/strings-pizz-low.wav` | `strings-pizz-low` | cello section, pizzicato, low register | C2 (65.41 Hz) | 1.40 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Cello%20Section/pizzT/pizzT_C1_v1_RR1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/strings-pizz-mid.wav` | `strings-pizz-mid` | violin section, pizzicato, middle register | A3 (220.00 Hz) | 1.25 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Violin%20Section/Pizz/VlnEns_Pizz_A2_v1_rr1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/strings-pizz-high.wav` | `strings-pizz-high` | violin section, pizzicato, high register | D5 (587.33 Hz) | 0.64 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Violin%20Section/Pizz/VlnEns_Pizz_D5_v1_rr1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/violin-mid.wav` | `violin-mid` | solo violin, arco with vibrato, middle register | C5 (523.25 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Solo%20Violin/Arco%20Vib/LLVln_ArcoVib_C5_f.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/contrabass-mid.wav` | `contrabass-mid` | solo contrabass, sustained vibrato, middle register | C2 (65.41 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Solo%20Contrabass/SusVib/BKCtbss_SusVib_C1_v1_rr1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/trumpet-low.wav` | `trumpet-low` | trumpet, sustained, low register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Trumpet/sus/Sum_SHTrumpet_sus_C3_v1_rr1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/trumpet-high.wav` | `trumpet-high` | trumpet, sustained, high register | C6 (1046.50 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Trumpet/sus/Sum_SHTrumpet_sus_C5_v1_rr1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/horn-low.wav` | `horn-low` | french horn, sustained, low register | C2 (65.41 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/F%20Horn/sus/MOHorn_sus_C1_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/horn-high.wav` | `horn-high` | french horn, sustained, high register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/F%20Horn/sus/MOHorn_sus_C3_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/trombone-low.wav` | `trombone-low` | tenor trombone, sustained, low register | D3 (146.83 Hz) | 2.49 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Tenor%20Trombone/sus/tenortbn_sus_D2_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/trombone-high.wav` | `trombone-high` | tenor trombone, sustained, high register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Tenor%20Trombone/sus/tenortbn_sus_C3_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/tuba-low.wav` | `tuba-low` | tuba, sustained, low register | F2 (87.31 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Tuba/sus/Tuba3_sus_F1_v1_rr1_Mid.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/tuba-high.wav` | `tuba-high` | tuba, sustained, high register | D3 (146.83 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Brass/Tuba/sus/Tuba3_sus_D2_v1_rr1_Mid.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/flute-orch-low.wav` | `flute-orch-low` | orchestral flute, sustained vibrato, low register | C5 (523.25 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Flute/susvib/LDFlute_susvib_C4_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/flute-orch-high.wav` | `flute-orch-high` | orchestral flute, sustained vibrato, high register | C6 (1046.50 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Flute/susvib/LDFlute_susvib_C5_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/oboe-low.wav` | `oboe-low` | oboe, sustained, low register | D4 (293.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Oboe/Sus/Oboe_Sus_D3_v1_Main.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/oboe-high.wav` | `oboe-high` | oboe, sustained, high register | D6 (1174.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Oboe/Sus/Oboe_Sus_D5_v1_Main.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/clarinet-low.wav` | `clarinet-low` | clarinet, sustained, low register | D4 (293.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Clarinet/susLong/DCClar_susLong_D3_v1_rr1_sum.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/clarinet-high.wav` | `clarinet-high` | clarinet, sustained, high register | D6 (1174.66 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Clarinet/susLong/DCClar_susLong_D5_v1_rr1_sum.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/bassoon-low.wav` | `bassoon-low` | bassoon, sustained, low register | C3 (130.81 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Bassoon/sus/PSBassoon_C2_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/bassoon-high.wav` | `bassoon-high` | bassoon, sustained, high register | C4 (261.63 Hz) | 2.50 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Woodwinds/Bassoon/sus/PSBassoon_C3_v1_1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/timpani-low.wav` | `timpani-low` | timpani, low drum, struck | B0 (30.23 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Timpani%201/Hit/Timpani2_Hit_v4_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/timpani-mid.wav` | `timpani-mid` | timpani, middle drum, struck | B1 (60.29 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Timpani%201/Hit/Timpani2_Hit_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/timpani-high.wav` | `timpani-high` | timpani, high drum, struck | F#2 (91.20 Hz) | 1.93 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Percussion/Timpani/Timpani1_Hit_v1_rr1_Sum.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/harp-low.wav` | `harp-low` | orchestral harp, plucked, low register | D2 (73.42 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Harp/KSHarp_D2_mf.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/harp-high.wav` | `harp-high` | orchestral harp, plucked, high register | D6 (1174.66 Hz) | 2.36 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Harp/KSHarp_D6_mf.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/vibraphone-low.wav` | `vibraphone-low` | vibraphone, soft mallet, low register | A#3 (235.36 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Vibraphone/Soft%20Mallets/Vibes_soft_A2_v2_rr1_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/vibraphone-high.wav` | `vibraphone-high` | vibraphone, soft mallet, high register | C6 (1046.40 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Vibraphone/Soft%20Mallets/Vibes_soft_C5_v2_rr1_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/xylophone-low.wav` | `xylophone-low` | xylophone, hard mallet, low register | G4 (389.69 Hz) | 1.79 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Xylophone/Hard%20Mallets/Xylo_Hard_G3_ff_01_far.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/xylophone-high.wav` | `xylophone-high` | xylophone, hard mallet, high register | C6 (1052.88 Hz) | 1.03 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Xylophone/Hard%20Mallets/Xylo_Hard_C5_ff_01_far.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glockenspiel-low.wav` | `glockenspiel-low` | glockenspiel, soft mallet, low register | C6 (1053.21 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Glockenspiel/glock_soft_C5_02.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glockenspiel-high.wav` | `glockenspiel-high` | glockenspiel, soft mallet, high register | C7 (2077.74 Hz) | 2.50 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Glockenspiel/glock_soft_C6_01.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/kalimba-mid.wav` | `kalimba-mid` | kalimba, plucked, middle register | A4 (431.54 Hz) | 2.00 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Plucked%20Idiophones/Kalimba%2C%20Kenya/Mbira6_Normal_MainSpirit_A4_k1_vl3_rr2.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/tabla-low.wav` | `tabla-low` | tabla, low bayan stroke | C3 (132.44 Hz) | 0.59 s | no | yes | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_ghe1.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/tabla-high.wav` | `tabla-high` | tabla, high dayan stroke | D#4 (305.75 Hz) | 0.80 s | no | yes | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/tabla_na_o.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/darbuka-low.wav` | `darbuka-low` | darbuka, low doom stroke | C3 (132.83 Hz) | 0.58 s | no | yes | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/Darbuka/doom_01_01.flac> | CC0 (FreePats) |
| `samples/darbuka-high.wav` | `darbuka-high` | darbuka, high tak stroke, unpitched | D3 (146.83 Hz) | 0.45 s | no | no | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/Darbuka/tak_02_01.flac> | CC0 (FreePats) |
| `samples/bongos-low.wav` | `bongos-low` | bongos, low drum, open hit | C4 (258.12 Hz) | 0.82 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Bongos/BongoL_Hit1_v1_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/bongos-high.wav` | `bongos-high` | bongos, high drum, open hit | D4 (300.86 Hz) | 0.71 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Bongos/BongoH_Hit1_v1_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/congas-low.wav` | `congas-low` | congas, tumba (low), open tone | C#2 (70.21 Hz) | 0.81 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Tumba_HitN_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/congas-high.wav` | `congas-high` | congas, quinto (high), open tone | A2 (108.63 Hz) | 0.72 s | no | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Conga/Quinto_HitN_v2_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/woodblock-hit.wav` | `woodblock-hit` | woodblock, hit, unpitched | C4 (261.63 Hz) | 0.42 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Woodblock/wood_click_f_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/claves-hit.wav` | `claves-hit` | claves, hit, unpitched | C4 (261.63 Hz) | 0.36 s | no | no | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/Claves/01.flac> | CC0 (FreePats) |
| `samples/anvil-hit.wav` | `anvil-hit` | anvil, hit, unpitched | C4 (261.63 Hz) | 1.15 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Anvil/Anvil_Hit1_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/brake-drum-hit.wav` | `brake-drum-hit` | brake drum, hammer hit, unpitched | C4 (261.63 Hz) | 0.92 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Brake%20Drum/BrakeDrum1_Hammer_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/gong-hit.wav` | `gong-hit` | gong, struck forte | C#3 (141.57 Hz) | 3.00 s | no | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Percussion/gongHit_f.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/shaker-hit.wav` | `shaker-hit` | egg shaker, fast hit, unpitched | C4 (261.63 Hz) | 0.27 s | no | no | <https://raw.githubusercontent.com/freepats/world-percussion/main/samples/EggShaker/fast_01.flac> | CC0 (FreePats) |
| `samples/acoustic-kick.wav` | `acoustic-kick` | acoustic kit bass drum, hard hit, unpitched | C-1 (8.18 Hz) | 1.20 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Bass%20Drum%201/BDrumNew_hit_v5_rr1_Sum.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/acoustic-snare.wav` | `acoustic-snare` | acoustic kit snare drum, stick hit, unpitched | C2 (65.41 Hz) | 0.80 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Struck%20Membranophones/Snare%20Drum%2C%20Modern%201/Snare2_HitSN_v5_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/acoustic-hat.wav` | `acoustic-hat` | acoustic kit closed hi-hat, unpitched | C4 (261.63 Hz) | 0.40 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Hi-Hat%20Cymbal/HiHat_HitC_v2_rr1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/acoustic-clap.wav` | `acoustic-clap` | acoustic kit hand clap, unpitched | C6 (1046.50 Hz) | 0.60 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Claps/Clap_rr1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/glitch-robot.wav` | `glitch-robot` | robotic glitch texture, unpitched | C4 (261.63 Hz) | 1.00 s | no | no | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/glitch_robot1.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/train-whistle.wav` | `train-whistle` | toy train whistle, falling pitch, unpitched | D#3 (155.56 Hz) | 2.10 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Edge-blown%20Aerophones/Train%20Whistle%2C%20Toy/Main_TrainLow_Fall-001.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/brick-scrape.wav` | `brick-scrape` | brick scrape, unpitched | C4 (261.63 Hz) | 1.14 s | no | no | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Miscellania%20Raw/Misc%201/brick_scrape.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/access-denied.wav` | `access-denied` | computer voice access denied, unpitched | C4 (261.63 Hz) | 1.23 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Access%20Denied.wav> | CC0 (Producer Space) |
| `samples/siren-whoop.wav` | `siren-whoop` | siren whistle, unpitched | C4 (261.63 Hz) | 3.00 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Free%20Aerophones/Siren/Main_SirenWhistle-002.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/flexatone-wobble.wav` | `flexatone-wobble` | flexatone wobble, unpitched | C4 (261.63 Hz) | 3.00 s | no | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Idiophones/Struck%20Idiophones/Flexatone/flexatone1.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/bubbles.wav` | `bubbles` | water bubbles, unpitched | C4 (261.63 Hz) | 2.60 s | no | no | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Miscellania%20Raw/Misc%201/bubbles.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/zap.wav` | `zap` | electric zap, unpitched | C4 (261.63 Hz) | 1.50 s | no | no | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Miscellania%20Raw/Misc%201/zap1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/alien.wav` | `alien` | alien voice texture, unpitched | C4 (261.63 Hz) | 3.00 s | no | no | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Miscellania%20Raw/Misc%201/alien1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/vinyl-hiss.wav` | `vinyl-hiss` | vinyl crackle and hiss, unpitched | C4 (261.63 Hz) | 3.00 s | no | no | <https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/vinyl_hiss.ogg> | CC0 (Sonic Pi's sample set) |
| `samples/didgeridoo-sus.wav` | `didgeridoo-sus` | didgeridoo, sustained drone | C#2 (69.30 Hz) | 3.00 s | yes | yes | <https://raw.githubusercontent.com/sgossner/vcsl/master/Aerophones/Lip%20Aerophones/Didgeridoo/Didgeridoo1_Sus2_Main.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/ocean-drum.wav` | `ocean-drum` | ocean drum, sustained surf, unpitched | F2 (87.31 Hz) | 3.00 s | yes | no | <https://raw.githubusercontent.com/sgossner/vcsl/master/Membranophones/Other%20Membranophones/Ocean%20Drum/OceanDrum_Sus_1_Mid.wav> | CC0 (VCSL — Versilian Community Sample Library) |
| `samples/bowed-cymbal.wav` | `bowed-cymbal` | bowed suspended cymbal, sustained | C#5 (554.37 Hz) | 2.00 s | yes | yes | <https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Percussion/susCymb1-bow-1.wav> | CC0 (VSCO-2-CE — Versilian Community Sample Library) |
| `samples/scifi-sweep.wav` | `scifi-sweep` | sci-fi sweep pad, sustained | C4 (261.63 Hz) | 3.00 s | yes | yes | <https://raw.githubusercontent.com/freepats/sweep-pad/main/samples/C4.flac> | CC0 (FreePats) |
| `samples/robot-speak.wav` | `robot-speak` | computer voice phrase, unpitched | C4 (261.63 Hz) | 1.18 s | no | no | <https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/Packs/Computer%20World/CW%20-%20Please%20Try%20Again.wav> | CC0 (Producer Space) |
| `samples/sanfona-low.wav` | `sanfona-low` | accordion, dry-tuned 8'+4' reeds, low register | A3 (220.00 Hz) | 1.20 s | yes | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/sanfona-high.wav` | `sanfona-high` | accordion, dry-tuned 8'+4' reeds, high register | A5 (880.00 Hz) | 1.20 s | yes | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/rabeca-low.wav` | `rabeca-low` | rabeca, nasal bowed folk fiddle, low register | A3 (220.00 Hz) | 1.20 s | yes | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/rabeca-high.wav` | `rabeca-high` | rabeca, nasal bowed folk fiddle, high register | A5 (880.00 Hz) | 1.20 s | yes | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/cavaquinho-mid.wav` | `cavaquinho-mid` | cavaquinho, bright steel pluck, middle register | C5 (523.25 Hz) | 0.90 s | no | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/baixo-pizz.wav` | `baixo-pizz` | plucked acoustic bass, low register | D2 (73.42 Hz) | 1.30 s | no | yes | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/triangle-open.wav` | `triangle-open` | forró triangle, struck open, unpitched | C6 (1046.50 Hz) | 0.50 s | no | no | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/zabumba-low.wav` | `zabumba-low` | open zabumba mallet, unpitched | C2 (65.41 Hz) | 0.45 s | no | no | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/zabumba-stick.wav` | `zabumba-stick` | bacalhau stick and buzz, unpitched | C4 (261.63 Hz) | 0.22 s | no | no | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |
| `samples/pandeiro-open.wav` | `pandeiro-open` | open pandeiro jingle and head, unpitched | C5 (523.25 Hz) | 0.35 s | no | no | self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs and written by rust/crates/acid-app/examples/forro_samples.rs | self-authored (no third-party licence) |

## What was done to them

Each file was decoded, folded to one channel, and resampled to 48 kHz, at one velocity. A struck recording keeps its attack, starts at exact zero with a 1 ms raised-cosine fade-in, and ends at its natural silence or at most three seconds, with a 120 ms raised-cosine fade-out to exact zero. A sustained one — the pads, the glass and the winds — skips its attack and is cut from a rising zero crossing to another, an integer number of the recording's own periods apart. Its last 10 ms are then blended with the material that precedes the cut, so the wrap back to the first sample continues the wave instead of stepping off it: a loop region is not saved with a sample, so the whole file is the loop. Both are peak-normalised to 0.89. Nothing else: no EQ, no compression, no pitch shift. What makes one patch sound like itself is the tone section's settings, which are the same tone section a 303 has.

