"""Refresh the factory samples and CREDITS.md from their CC0 sources.

Every source in `SOURCE_URLS` is a strict-CC0 collection, and `COLLECTIONS` records the exact licence
wording and collection page each credit names:

  * smpldsnds/sonic-pi-samples       — CC0 per its README, which links a freesound page per sample
  * sgossner/vcsl                    — CC0 per its README and LICENSE
  * sgossner/VSCO-2-CE               — CC0 per its LICENSE and site
  * facebookincubator/Meta-open-sound — instruments CC0; the Oculus pack is excluded
  * freepats CC0 repositories        — per-repo CC0 (non-CC0 repos excluded)
  * Producer Space on archive.org    — CC0 1.0
  * sfzinstruments/karoryfer.272-merry-orks — CC0; Marie Ork excluded
  * MckAudio/MckSamplePacks             — CC0 per its LICENSE and README
  * EwonRael/BushDrum                   — CC0 per its LICENSE and README
  * sfzinstruments/karoryfer.gogodze-phu-vol-i — CC0 per its README and LICENSE
  * pkied/Roda-CT-pack                  — CC0 1.0 (zip-in-zip pack)

This is the only place the mapping from a voice (or a sampler pool entry) to a recording is written
down: CREDITS.md is generated from the same table, so a file's credit and the bytes beside it cannot
disagree. To change a sound, change this table and re-run; do not hand-edit a WAV or the credits.

Usage:  python3 rust/crates/acid-app/kits/refresh.py [--measure-only] [--pool-only] [--cache DIR]
        python3 rust/crates/acid-app/kits/refresh.py --credits-only
        python3 rust/crates/acid-app/kits/refresh.py --probe SOURCE PATH

`--credits-only` writes CREDITS.md from the static tables and the committed recordings' measured lengths,
without fetching, decoding or writing any WAV — so the page can be regenerated offline.

Every drum voice becomes 16-bit mono 44.1 kHz, trimmed to at most `KIT_SECONDS.get(kit, MAX_SECONDS)`
with a fade at the tail, and peak-normalised — `include_bytes!` puts every byte in the binary, and a clip
plays back as a click. `KIT_SECONDS` raises the ceiling per kit (`vox` keeps vocal phrases up to 3 s).

Every sampler pool entry becomes 16-bit mono 48 kHz, at most POOL_MAX_SECONDS long, peak-normalised, and
starts and ends at a rising zero crossing when it is meant to loop, so the wrap back to its first sample
is a continuation of the wave rather than a click. A one-shot starts and ends at exact zero: a short
raised-cosine fade-in at the head and a 120 ms raised-cosine fade-out (or natural silence) at the tail.
"""

import argparse
import io
import math
import os
import struct
import subprocess
import sys
import tempfile
import wave
import zipfile
from urllib.parse import quote, unquote

MAX_SECONDS = 0.6
TARGET_RATE = 44100
PEAK = 0.89
FADE = 0.010  # seconds of fade at the tail, so a cut sample cannot click

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = HERE

# The strict-CC0 collections this folder draws on. Every URL is a direct raw file: no login, no store
# checkout, no attribution-required pack. The licence strings are the exact wording recorded in the
# source's own README or LICENSE file.
SOURCE_URLS = {
    "sp": "https://raw.githubusercontent.com/smpldsnds/sonic-pi-samples/main/samples/{path}.ogg",
    "vcsl": "https://raw.githubusercontent.com/sgossner/vcsl/master/{path}",
    "vsco": "https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/{path}",
    "meta": "https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/{path}",
    "freepats": "https://raw.githubusercontent.com/freepats/{repo}/main/{path}",
    "producerspace": "https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/{path}",
    "karoryfer": "https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/{path}",
    "mck": "https://raw.githubusercontent.com/MckAudio/MckSamplePacks/main/{path}",
    "bush": "https://raw.githubusercontent.com/EwonRael/BushDrum/main/{path}",
    "gogodze": "https://raw.githubusercontent.com/sfzinstruments/karoryfer.gogodze-phu-vol-i/master/{path}",
    "roda": "https://raw.githubusercontent.com/pkied/Roda-CT-pack/main/Roda%20Sample%20CT%20Pack.zip",
}
LICENCES = {
    "sp": "CC0 (Sonic Pi's sample set)",
    "vcsl": "CC0 (VCSL — Versilian Community Sample Library)",
    "vsco": "CC0 (VSCO-2-CE — Versilian Community Sample Library)",
    "meta": "CC0 (Meta Open Sound instruments)",
    "freepats": "CC0 (FreePats)",
    "producerspace": "CC0 (Producer Space)",
    "karoryfer": "CC0 (Karoryfer 272 Merry Orks)",
    "mck": "CC0 (MckSamplePacks)",
    "bush": "CC0 (BushDrum)",
    "gogodze": "CC0 (Karoryfer Gogodze Phu Vol I)",
    "roda": "CC0 (Roda CT pack)",
}
# source -> (display name, collection page, quoted licence wording from that collection)
COLLECTIONS = {
    "sp": (
        "Sonic Pi's sample set",
        "https://github.com/smpldsnds/sonic-pi-samples",
        "All other samples in this directory are from http://freesound.org and have also been "
        "placed in the public domain via the Creative Commons 0 License: "
        "http://creativecommons.org/publicdomain/zero/1.0/",
    ),
    "vcsl": (
        "VCSL — Versilian Community Sample Library",
        "https://github.com/sgossner/vcsl",
        "This collection is under a Creative Commons 0 license. Essentially it's Public Domain- "
        "you can do whatever you want with these sounds (even make commercial software), no "
        "royalties, no credit, no special terms.",
    ),
    "vsco": (
        "VSCO-2-CE — Versilian Community Sample Library",
        "https://github.com/sgossner/VSCO-2-CE",
        "The library is under a Creative Commons 0 (i.e. public domain) license.",
    ),
    "meta": (
        "Meta Open Sound instruments",
        "https://github.com/facebookincubator/Meta-open-sound",
        "The instruments are public domain under CC0 1.0 Universal (LICENSE): use them "
        "commercially, change them, and redistribute them, and you don't need to credit anyone.",
    ),
    "freepats": (
        "FreePats",
        "https://github.com/freepats",
        "Published under the terms of Creative Commons CC0 public domain dedication: "
        "https://creativecommons.org/publicdomain/zero/1.0/",
    ),
    "producerspace": (
        "Producer Space",
        "https://producerspace.com/license",
        "All Producer Space samples are released to the public domain under the Creative Commons "
        "CC0 1.0 Universal (Public Domain Dedication).",
    ),
    "karoryfer": (
        "Karoryfer 272 Merry Orks",
        "https://github.com/sfzinstruments/karoryfer.272-merry-orks",
        "All our free sample libraries are under a Creative Commons Zero license. Older downloads "
        "may include a less permissive license, but we changed that and now they are all CC0. "
        "Only Marie Ork has a different license.",
    ),
    "mck": (
        "MckSamplePacks",
        "https://github.com/MckAudio/MckSamplePacks",
        "Creative Commons Legal Code / CC0 1.0 Universal (LICENSE). "
        "I made recordings of my drum machines / synthesizers to use them in a different context "
        "without the need to have the hardware available.",
    ),
    "bush": (
        "BushDrum",
        "https://github.com/EwonRael/BushDrum",
        "BushDrum, named after Kate Bush, is a sfz instrument made from 44.1 kHz samples of the "
        "original LinnDrum drum machine. Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).",
    ),
    "gogodze": (
        "Karoryfer Gogodze Phu Vol I",
        "https://github.com/sfzinstruments/karoryfer.gogodze-phu-vol-i",
        "This instrument is open source, and you can do whatever you want with it. "
        "Royalty-free for all commercial and non-commercial use. Copyright 2018 Karoryfer Lecolds. "
        "Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).",
    ),
    "roda": (
        "Roda CT pack",
        "https://github.com/pkied/Roda-CT-pack",
        "Creative Commons Legal Code / CC0 1.0 Universal (LICENSE).",
    ),
}

# The voice order is `Drum::ALL`: Kick, Snare, Rim, Clap, ClosedHat, OpenHat, LowTom, MidTom,
# HighTom, Crash, Ride, Cowbell, LowConga, HighConga, Clave, Shaker. A seventeenth voice is a
# third mask, not a row here.
VOICES = [
    "KICK", "SNR", "RIM", "CLAP", "CHH", "OHH", "LOT", "MID",
    "HTOM", "CRS", "RDE", "CWB", "LCO", "HCO", "CLV", "SHK",
]

# (source, path or name, what the recording is) per voice, per kit.
KITS = {
    "acoustic": [
        ("vcsl", "Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v5_rr1_Sum.wav", "Bass Drum 1, hard hit"),
        ("vcsl", "Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v5_rr1_Mid.wav", "Snare Drum, Modern 1, stick hit"),
        ("vcsl", "Membranophones/Struck Membranophones/Tom 1/TomH_rimS_v2_rr1_Mid.wav", "Tom 1, rim shot"),
        ("vcsl", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", "Claps, single"),
        ("vcsl", "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v2_rr1_Mid.wav", "Hi-hat, closed"),
        ("vcsl", "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitO_rr1_Mid.wav", "Hi-hat, open"),
        ("vcsl", "Membranophones/Struck Membranophones/Tom 2/Stick/TomL_HitS_v3_rr1_Mid.wav", "Tom 2, low, stick hit"),
        ("vcsl", "Membranophones/Struck Membranophones/Legacy Toms/tenor_lower/tenor_mf_rr1.wav", "Legacy tenor tom, lower, medium"),
        ("vcsl", "Membranophones/Struck Membranophones/Tom 1/Stick/TomH_HitS_v3_rr1_Mid.wav", "Tom 1, high, stick hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Suspended Cymbal 1/susCymb1_hit_fff1.wav", "Suspended cymbal, hardest hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Suspended Cymbal 1/susCymb1_hit_bell_mf1.wav", "Suspended cymbal, on the bell"),
        ("vcsl", "Idiophones/Struck Idiophones/Cowbells/Cowbell1_Normal_v2_rr1_Mid.wav", "Cowbell 1, normal"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Tumba_HitN_v2_rr1_Sum.wav", "Conga, tumba (low), open tone"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Quinto_HitN_v2_rr1_Sum.wav", "Conga, quinto (high), open tone"),
        ("vcsl", "Idiophones/Struck Idiophones/Claves/Claves1_Hit_v2_rr1_Mid.wav", "Claves 1, hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Small/Mid_Shaker_Slap_rr1.wav", "Small shaker, slap"),
    ],
    "808": [
        # `bd_808` is a 40 Hz sine with almost nothing above it: on any speaker smaller than a subwoofer the kit's kick
        # was silent (5.4% of its RMS above 200 Hz). `bd_fat` keeps the pitch of a drum machine kick and has an attack.
        ("sp", "bd_fat", "fat bass drum"),
        ("sp", "sn_dolf", "snare drum"),
        ("sp", "elec_tick", "electro tick"),
        ("sp", "perc_snap2", "hand clap"),
        ("sp", "hat_cats", "hi-hat"),
        ("sp", "hat_zild", "hi-hat"),
        ("sp", "elec_bong", "electro bongo"),
        ("sp", "elec_wood", "electro wood block"),
        ("sp", "elec_fuzz_tom", "electro fuzz tom"),
        ("sp", "elec_cymbal", "electro cymbal"),
        ("vcsl", "Idiophones/Struck Idiophones/Suspended Cymbal 1/susCymb1_hit_stick_mp1.wav", "Suspended cymbal, stick, medium"),
        ("sp", "drum_cowbell", "cowbell"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Tumba_HitFM_v2_rr1_Sum.wav", "Conga, tumba (low), muted tone"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Quinto_HitFM1_v2_rr1_Sum.wav", "Conga, quinto (high), muted tone"),
        ("vcsl", "Idiophones/Struck Idiophones/Claves/Claves2_Hit_v2_rr1_Mid.wav", "Claves 2, hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Large/LShaker_Hit_rr1_Mid.wav", "Large shaker, hit"),
    ],
    "909": [
        ("sp", "bd_haus", "haus bass drum"),
        ("sp", "sn_generic", "snare drum"),
        ("sp", "elec_pop", "electro pop"),
        ("sp", "perc_snap", "hand clap"),
        ("sp", "hat_tap", "hi-hat"),
        ("sp", "hat_psych", "hi-hat"),
        ("vcsl", "Membranophones/Struck Membranophones/Tom 2/Mallet/TomL_HitM_v3_rr1_Mid.wav", "Tom 2, low, mallet"),
        ("vcsl", "Membranophones/Struck Membranophones/Tom 1/Mallet/TomH_HitM_v3_rr1_Mid.wav", "Tom 1, high, mallet"),
        ("vcsl", "Membranophones/Struck Membranophones/Legacy Toms/tenor_higher/tenorH_mf_rr1.wav", "Legacy tenor tom, higher, medium"),
        ("sp", "drum_cymbal_hard", "cymbal, hard"),
        ("sp", "drum_cymbal_soft", "cymbal, soft"),
        ("vcsl", "Idiophones/Struck Idiophones/Cowbells/Cowbell2_Normal_v2_rr1_Mid.wav", "Cowbell 2, normal"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Tumba_HitN_v3_rr1_Sum.wav", "Conga, tumba (low), open tone"),
        ("vcsl", "Membranophones/Struck Membranophones/Conga/Conga_HitN_v2_rr1_Sum.wav", "Conga, open tone"),
        ("vcsl", "Idiophones/Struck Idiophones/Claves/Legacy/claves_ff.wav", "Claves, loud"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Large/LShaker_Shake1D_rr2_Mid.wav", "Large shaker, shake down"),
    ],
    "606": [
        ("mck", "RD6/BD/001.wav", "RD-6 bass drum"),
        ("mck", "RD6/SD/001.wav", "RD-6 snare drum"),
        ("mck", "DR5/PERC/007_Wood_Block.wav", "DR-5 wood block"),
        ("mck", "RD6/CLAP/001.wav", "RD-6 hand clap"),
        ("mck", "RD6/HATS/001.wav", "RD-6 closed hi-hat"),
        ("mck", "RD6/HATS/002.wav", "RD-6 open hi-hat"),
        ("mck", "RD6/TOMS/001.wav", "RD-6 low tom"),
        ("mck", "RD6/TOMS/003.wav", "RD-6 mid tom"),
        ("mck", "RD6/TOMS/005.wav", "RD-6 high tom"),
        ("mck", "TR8/HATS/024_606_Cymbal.wav", "606 cymbal"),
        ("mck", "DR5/HATS/014_Ride_Cymbal.wav", "DR-5 ride cymbal"),
        ("mck", "DR5/PERC/036_TR-808_Cowbell.wav", "TR-808 cowbell"),
        ("mck", "DR5/PERC/013_Conga_Low_Open.wav", "DR-5 low conga open"),
        ("mck", "DR5/PERC/012_Conga_High_Open.wav", "DR-5 high conga open"),
        ("mck", "DR5/PERC/015_Claves.wav", "DR-5 claves"),
        ("mck", "DR5/PERC/020_Shaker.wav", "DR-5 shaker"),
    ],
    "707": [
        ("mck", "TR8/BD/009_707_Bass_Drum_1.wav", "707 bass drum"),
        ("mck", "TR8/SD/008_707_Snare_Dum_1.wav", "707 snare drum"),
        ("mck", "TR8/PERC/012_707_Rim_Shot.wav", "707 rim shot"),
        ("mck", "TR8/PERC/021_707_Hand_Clap.wav", "707 hand clap"),
        ("mck", "TR8/HATS/012_707_Closed_HiHat.wav", "707 closed hi-hat"),
        ("mck", "TR8/HATS/011_707_Open_HiHat.wav", "707 open hi-hat"),
        ("mck", "TR8/TOMS/025_707_Low_Tom.wav", "707 low tom"),
        ("mck", "TR8/TOMS/026_707_Mid_Tom.wav", "707 mid tom"),
        ("mck", "TR8/TOMS/027_707_High_Tom.wav", "707 high tom"),
        ("mck", "TR8/HATS/022_707_Crash_Cymbal.wav", "707 crash cymbal"),
        ("mck", "TR8/HATS/028_707_Ride_Cymbal.wav", "707 ride cymbal"),
        ("mck", "TR8/PERC/015_727_Agogo_Mid.wav", "727 agogo mid"),
        ("mck", "TR8/PERC/001_727_Low_Conga.wav", "727 low conga"),
        ("mck", "TR8/PERC/002_727_Open_High_Conga.wav", "727 open high conga"),
        ("mck", "TR8/PERC/010_808_Claves_1.wav", "808 claves 1"),
        ("mck", "TR8/PERC/036_707_Tambourine.wav", "707 tambourine"),
    ],
    "727": [
        ("mck", "TR8/BD/009_707_Bass_Drum_1.wav", "707 bass drum (borrowed rhythm section)"),
        ("mck", "TR8/SD/008_707_Snare_Dum_1.wav", "707 snare drum (borrowed)"),
        ("mck", "TR8/PERC/031_727_Quijada.wav", "727 quijada"),
        ("mck", "TR8/PERC/021_707_Hand_Clap.wav", "707 hand clap (borrowed)"),
        ("mck", "TR8/HATS/012_707_Closed_HiHat.wav", "707 closed hi-hat (borrowed)"),
        ("mck", "TR8/HATS/011_707_Open_HiHat.wav", "707 open hi-hat (borrowed)"),
        ("mck", "TR8/PERC/004_727_Low_Timbale.wav", "727 low timbale"),
        ("mck", "TR8/PERC/005_727_High_Timbale.wav", "727 high timbale"),
        ("mck", "TR8/PERC/007_727_High_Bongo.wav", "727 high bongo"),
        ("mck", "TR8/HATS/022_707_Crash_Cymbal.wav", "707 crash cymbal (borrowed)"),
        ("mck", "TR8/PERC/016_727_Agogo_High.wav", "727 agogo high"),
        ("mck", "TR8/PERC/014_727_Agogo_Low.wav", "727 agogo low"),
        ("mck", "TR8/PERC/001_727_Low_Conga.wav", "727 low conga"),
        ("mck", "TR8/PERC/002_727_Open_High_Conga.wav", "727 open high conga"),
        ("mck", "TR8/PERC/035_727_Star_Chime.wav", "727 star chime"),
        ("mck", "TR8/PERC/028_727_Cabasa.wav", "727 cabasa"),
    ],
    "linndrum": [
        ("bush", "kick.wav", "LinnDrum kick"),
        ("bush", "snare-m.wav", "LinnDrum snare"),
        ("bush", "stick-h.wav", "LinnDrum high stick"),
        ("bush", "clap.wav", "LinnDrum hand clap"),
        ("bush", "hihat-closed.wav", "LinnDrum closed hi-hat"),
        ("bush", "hihat-open.wav", "LinnDrum open hi-hat"),
        ("bush", "tom-l.wav", "LinnDrum low tom"),
        ("bush", "tom-m.wav", "LinnDrum mid tom"),
        ("bush", "tom-h.wav", "LinnDrum high tom"),
        ("bush", "crash.wav", "LinnDrum crash cymbal"),
        ("bush", "ride.wav", "LinnDrum ride cymbal"),
        ("bush", "cowb.wav", "LinnDrum cowbell"),
        ("bush", "conga-l.wav", "LinnDrum low conga"),
        ("bush", "conga-h.wav", "LinnDrum high conga"),
        ("bush", "stick-m.wav", "LinnDrum mid stick"),
        ("bush", "cabasa.wav", "LinnDrum cabasa"),
    ],
    "rx5": [
        ("mck", "RX5/BD/001_Bass_Drum_1.wav", "RX5 bass drum 1"),
        ("mck", "RX5/SD/001_Snare_Drum_1.wav", "RX5 snare drum 1"),
        ("mck", "RX5/SD/004_Rim_Shot_1.wav", "RX5 rim shot 1"),
        ("mck", "RX5/PERC/001_Claps.wav", "RX5 hand claps"),
        ("mck", "RX5/HATS/001_HiHat_Closed.wav", "RX5 closed hi-hat"),
        ("mck", "RX5/HATS/002_HiHat_Open.wav", "RX5 open hi-hat"),
        ("mck", "RX5/TOMS/001_Tom_1.wav", "RX5 tom 1"),
        ("mck", "RX5/TOMS/002_Tom_2.wav", "RX5 tom 2"),
        ("mck", "RX5/TOMS/003_Tom_3.wav", "RX5 tom 3"),
        ("mck", "RX5/HATS/005_Crash_Cymbal.wav", "RX5 crash cymbal"),
        ("mck", "RX5/HATS/004_Ride_Edge.wav", "RX5 ride cymbal edge"),
        ("mck", "RX5/PERC/003_Cowbell.wav", "RX5 cowbell"),
        ("mck", "RX5/PERC/007_Conga_Low.wav", "RX5 low conga"),
        ("mck", "RX5/PERC/006_Conga_High_Open.wav", "RX5 high conga open"),
        ("mck", "RX5/PERC/015_Castanet.wav", "RX5 castanet"),
        ("mck", "RX5/PERC/004_Shaker.wav", "RX5 shaker"),
    ],
    "synth perc": [
        ("freepats", "synthesizer-percussion/samples/Kick04.flac", "synth kick"),
        ("freepats", "synthesizer-percussion/samples/Snare09.flac", "synth snare"),
        ("mck", "DR5/PERC/007_Wood_Block.wav", "wood block fill"),
        ("freepats", "synthesizer-percussion/samples/Clap01.flac", "synth clap"),
        ("freepats", "synthesizer-percussion/samples/ClosedHiHat01-01.flac", "synth closed hi-hat"),
        ("freepats", "synthesizer-percussion/samples/OpenHiHat02-01.flac", "synth open hi-hat"),
        ("freepats", "synthesizer-percussion/samples/LowTom02-01.flac", "synth low tom"),
        ("freepats", "synthesizer-percussion/samples/MidTom02-01.flac", "synth mid tom"),
        ("freepats", "synthesizer-percussion/samples/HighTom02-01.flac", "synth high tom"),
        ("freepats", "synthesizer-percussion/samples/Cymbal01-01.flac", "synth crash cymbal"),
        ("freepats", "synthesizer-percussion/samples/Cymbal02.flac", "synth ride cymbal"),
        ("mck", "DR5/PERC/036_TR-808_Cowbell.wav", "TR-808 cowbell fill"),
        ("mck", "DR5/PERC/013_Conga_Low_Open.wav", "low conga fill"),
        ("mck", "DR5/PERC/012_Conga_High_Open.wav", "high conga fill"),
        ("freepats", "synthesizer-percussion/samples/Claves01.flac", "synth claves"),
        ("freepats", "synthesizer-percussion/samples/Shaker04.flac", "synth shaker"),
    ],
    "african": [
        ("vcsl", "Membranophones/Struck Membranophones/Frame Drum/HDrumL_Hit_v3_rr1_Sum.wav", "frame drum, low hit"),
        ("gogodze", "Samples/bobobo/bobobo_tenor_s_vl2_rr1.wav", "bobobo tenor, soft hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Slit Drum/LogDrumHi_MedM_v2_rr1_Sum.wav", "slit/log drum, high medium"),
        ("vcsl", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", "hand clap"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerHighFaster_Down_rr1.wav", "small shaker, fast down"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Large/LShaker_Shake1D_rr2_Mid.wav", "large shaker, shake down"),
        ("gogodze", "Samples/bobobo/bobobo_bass_vl2_rr1.wav", "bobobo bass drum"),
        ("gogodze", "Samples/bobobo/bobobo_tenor_l_vl2_rr1.wav", "bobobo tenor, low hit"),
        ("gogodze", "Samples/bobobo/bobobo_treble_l_vl2_rr1.wav", "bobobo treble, low hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Bell Tree/Stroke/BellTree_Stroke_1_Mid.wav", "bell tree stroke"),
        ("vcsl", "Idiophones/Struck Idiophones/Balafon/Traditional Mallet/EthnicXylo_tradM_C4_vl2_rr1_Mid.wav", "balafon, traditional mallet"),
        ("vcsl", "Idiophones/Struck Idiophones/Agogo Bells/Agogo_Low_v2_rr1_Mid.wav", "agogo low"),
        ("gogodze", "Samples/bobobo/bobobo_tenor_l2_vl2_rr1.wav", "bobobo tenor, low hit 2"),
        ("gogodze", "Samples/bobobo/bobobo_treble_s_vl2_rr1.wav", "bobobo treble, soft hit"),
        ("vcsl", "Idiophones/Struck Idiophones/Agogo Bells/Agogo_High_v2_rr1_Mid.wav", "agogo high"),
        ("vcsl", "Idiophones/Struck Idiophones/Cabasa/Cabasa1_Hit_rr1_Mid.wav", "cabasa hit"),
    ],
    "darbuka": [
        ("freepats", "world-percussion/samples/Darbuka/doom_01_01.flac", "darbuka doom bass stroke"),
        ("freepats", "world-percussion/samples/Darbuka/tak_02_01.flac", "darbuka tak stroke"),
        ("sp", "tabla_na_s", "tabla na soft"),
        ("vcsl", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", "hand clap"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerHighFaster_Down_rr1.wav", "small shaker"),
        ("vcsl", "Idiophones/Struck Idiophones/Shaker, Large/LShaker_Shake1D_rr2_Mid.wav", "large shaker"),
        ("sp", "tabla_ghe1", "tabla ghe low"),
        ("sp", "tabla_ghe2", "tabla ghe mid"),
        ("sp", "tabla_na_o", "tabla na open"),
        ("vcsl", "Membranophones/Struck Membranophones/Darbuka/Darbuka_1_hit_vl2_rr1.wav", "darbuka hit"),
        ("sp", "tabla_na", "tabla na"),
        ("vcsl", "Idiophones/Struck Idiophones/Cowbells/Cowbell1_Normal_v2_rr1_Mid.wav", "cowbell"),
        ("sp", "tabla_ghe4", "tabla ghe 4"),
        ("sp", "tabla_te_ne", "tabla te ne"),
        ("sp", "tabla_ke1", "tabla ke"),
        ("freepats", "world-percussion/samples/EggShaker/fast_01.flac", "egg shaker"),
    ],
    "samba": [
        ("mck", "DR5/PERC/028_Surdo_Open.wav", "surdo open"),
        ("mck", "DR5/PERC/030_Tamborim.wav", "tamborim"),
        ("mck", "DR5/PERC/007_Wood_Block.wav", "wood block"),
        ("vcsl", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", "hand clap"),
        ("mck", "DR5/PERC/020_Shaker.wav", "shaker"),
        ("mck", "DR5/PERC/026_Pandiero_Open.wav", "pandeiro open"),
        ("mck", "DR5/PERC/029_Surdo_Mute.wav", "surdo muted"),
        ("mck", "DR5/PERC/027_Pandiero_Mute.wav", "pandeiro muted"),
        ("mck", "DR5/PERC/022_Whistle_Short.wav", "apito short whistle"),
        ("mck", "DR5/PERC/025_Cuica.wav", "cuica"),
        ("roda", "samples/sample_33.wav", "berimbau open stroke (Solto_02)"),
        ("mck", "DR5/PERC/024_Agogo.wav", "agogo"),
        ("mck", "DR5/PERC/013_Conga_Low_Open.wav", "low conga open"),
        ("mck", "DR5/PERC/012_Conga_High_Open.wav", "high conga open"),
        ("mck", "DR5/PERC/015_Claves.wav", "claves"),
        ("mck", "DR5/PERC/021_Cabasa.wav", "cabasa"),
    ],
    "bahia": [
        ("mck", "DR5/PERC/013_Conga_Low_Open.wav", "atabaque/conga low open"),
        ("mck", "DR5/PERC/012_Conga_High_Open.wav", "atabaque/conga high open"),
        ("mck", "DR5/PERC/007_Wood_Block.wav", "wood block"),
        ("vcsl", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", "hand clap"),
        ("roda", "samples/sample_10.wav", "caxixi hit 3 (Caxixi_03)"),
        ("mck", "DR5/PERC/026_Pandiero_Open.wav", "pandeiro open"),
        ("mck", "DR5/PERC/029_Surdo_Mute.wav", "surdo muted"),
        ("mck", "DR5/PERC/027_Pandiero_Mute.wav", "pandeiro muted"),
        ("mck", "DR5/PERC/023_Whistle_Long.wav", "apito long whistle"),
        ("mck", "DR5/PERC/025_Cuica.wav", "cuica"),
        ("roda", "samples/sample_32.wav", "berimbau open stroke (Solto_01)"),
        ("mck", "DR5/PERC/024_Agogo.wav", "agogo"),
        ("mck", "DR5/PERC/009_Bongo_Low.wav", "bongo low"),
        ("mck", "DR5/PERC/008_Bongo_High.wav", "bongo high"),
        ("mck", "DR5/PERC/015_Claves.wav", "claves"),
        ("roda", "samples/sample_14.wav", "caxixi hit 7 (Caxixi_07)"),
    ],
    "vox": [
        ("pool", "vox-perc", "vocal percussion kick hit"),
        ("pool", "vox-stab", 'vocal "ah" stab'),
        ("pool", "vox-breath", "inhale breath"),
        ("pool", "vox-house", 'sung "Come On" phrase'),
        ("pool", "vox-adlib", "trance ad-lib"),
        ("pool", "vox-diva", 'sung "Hey"'),
        ("pool", "vox-growl", "vocal growl vowel"),
        ("pool", "vox-spoken", 'spoken "Change the World"'),
        ("pool", "vox-trance", 'sung "Remember" phrase'),
        ("pool", "robot-speak", 'computer voice "Please Try Again"'),
        ("pool", "vox-robot", "computer voice warning"),
        ("pool", "access-denied", "computer voice access denied"),
        ("pool", "glitch-robot", "robotic glitch texture"),
        ("pool", "vox-pad", "sustained vocal vowel"),
        ("pool", "vox-whisper", 'whispered "Sweet"'),
        ("mck", "RX5/MISC/001_Hey.wav", 'RX5 vocal "Hey" hit'),
    ],
}
KIT_SECONDS = {"vox": 3.0}

# Kits generated inside the repository rather than fetched from any source. `refresh.py` never fetches these:
# the note below and the provenance rows are all this script contributes to their credits.
NATIVE_KITS = {
    "oddity": {
        "note": "A self-authored original synthesis kit: sixteen voices synthesised deterministically by"
                " `rust/crates/acid-app/src/oddity_kit.rs` from our own Rust instruments"
                " (acid-core's oscillator, filters, envelope and 303 Engine, with fixed-seed noise and"
                " ring modulation) and written to WAV by `rust/crates/acid-app/examples/oddity_kit.rs`."
                " No external recording is used and no third-party sample or licence applies.",
        "provenance": "self-authored original synthesis synthesised by"
                      " rust/crates/acid-app/src/oddity_kit.rs and written by"
                      " rust/crates/acid-app/examples/oddity_kit.rs",
    },
    "forro": {
        "note": "A self-authored original forró percussion kit: sixteen voices synthesised deterministically by"
                " `rust/crates/acid-app/src/forro_kit.rs` from our own Rust oscillators, filters, envelopes and"
                " fixed-seed noise (zabumba mallet, bacalhau, triangle, agogô, pandeiro, palmas, woodblock, ganzá"
                " and zabumba rim) and written to WAV by `rust/crates/acid-app/examples/forro_samples.rs`."
                " No external recording is used and no third-party sample or licence applies.",
        "provenance": "self-authored original synthesis synthesised by"
                      " rust/crates/acid-app/src/forro_kit.rs and written by"
                      " rust/crates/acid-app/examples/forro_samples.rs",
    },
}

# Pool recordings generated inside the repository rather than fetched: the Forró bank's ten self-authored samples,
# rendered by `rust/crates/acid-app/src/forro_samples.rs` and written by `examples/forro_samples.rs`. `refresh.py`
# never fetches or writes these files; the note and rows below are all this script contributes to their credits.
NATIVE_POOL = [
    # name, root in hertz, what the recording is, seconds, looped, pitched
    ("sanfona-low", 220.00, "accordion, dry-tuned 8'+4' reeds, low register", 1.20, True, True),
    ("sanfona-high", 880.00, "accordion, dry-tuned 8'+4' reeds, high register", 1.20, True, True),
    ("rabeca-low", 220.00, "rabeca, nasal bowed folk fiddle, low register", 1.20, True, True),
    ("rabeca-high", 880.00, "rabeca, nasal bowed folk fiddle, high register", 1.20, True, True),
    ("cavaquinho-mid", 523.25, "cavaquinho, bright steel pluck, middle register", 0.90, False, True),
    ("baixo-pizz", 73.42, "plucked acoustic bass, low register", 1.30, False, True),
    ("triangle-open", 1046.50, "forró triangle, struck open, unpitched", 0.50, False, False),
    ("zabumba-low", 65.41, "open zabumba mallet, unpitched", 0.45, False, False),
    ("zabumba-stick", 261.63, "bacalhau stick and buzz, unpitched", 0.22, False, False),
    ("pandeiro-open", 523.25, "open pandeiro jingle and head, unpitched", 0.35, False, False),
]
NATIVE_POOL_PROVENANCE = (
    "self-authored original synthesis synthesised by rust/crates/acid-app/src/forro_samples.rs"
    " and written by rust/crates/acid-app/examples/forro_samples.rs"
)
NATIVE_POOL_LICENCE = "self-authored (no third-party licence)"

KIT_NOTES = {
    "acoustic": "A kit of real drums and percussion: every voice is a recording from the Versilian"
                " Community Sample Library.",
    "808": "A drum machine kit, long and dark. The kick, snare, hats and electro voices are CC0"
           " freesound one-shots collected by Sonic Pi; the ride, congas, claves and shaker are"
           " Versilian recordings.",
    "909": "A drum machine kit, brighter and tighter than `808`. The kick, snare, hats and cymbals"
           " are CC0 freesound one-shots collected by Sonic Pi; the toms, cowbell and percussion are"
           " Versilian recordings.",
    "606": "A classic analog drum machine kit: RD-6 kick, snare, clap, hats and toms with DR-5 fills"
           " and a TR-606 cymbal, all recordings of the hardware from MckSamplePacks.",
    "707": "A classic digital drum machine kit: TR-707 kick, snare, rim, clap, hats, toms and cymbals"
           " with 727 congas and agogo and 808 claves, from MckSamplePacks.",
    "727": "A Latin percussion machine kit: TR-727 quijada, timbales, bongo, agogos, congas, star chime"
           " and cabasa over a borrowed 707 rhythm section, from MckSamplePacks.",
    "linndrum": "A classic sampled drum machine kit: the LinnDrum LM-2 from EwonRael's CC0 BushDrum"
                " SFZ instrument.",
    "rx5": "A classic digital drum machine kit: a full Yamaha RX5 set of bass drum, snare, rim, claps,"
           " hats, toms, cymbals, cowbell, congas, castanet and shaker, from MckSamplePacks.",
    "synth perc": "Analog synth percussion: FreePats' CC0 synthesizer-percussion kick, snare, clap,"
                  " hats, toms, cymbals, claves and shaker with MckSamplePacks DR-5 wood block, cowbell"
                  " and congas.",
    "african": "A West African percussion kit: Karoryfer's Gogodze Phu Vol I bobobo drums with VCSL"
               " frame drum, slit drum, bell tree, balafon, agogo, cabasa and claps.",
    "darbuka": "A North African and Middle-Eastern percussion kit: FreePats' darbuka and egg shaker"
               " with VCSL claps, cowbell and shakers, over Sonic Pi tabla strokes.",
    "samba": "A Rio batucada kit: MckSamplePacks DR-5 surdo, tamborim, pandeiro, cuica, agogo, apito,"
             " congas, claves, cabasa and wood block, a VCSL clap, and Roda CT pack berimbau.",
    "bahia": "An Afro-Bahian percussion kit: MckSamplePacks DR-5 congas, bongos, surdo, pandeiro,"
             " cuica, agogo, claves and apito, a VCSL clap, and Roda CT pack caxixi and berimbau.",
    "vox": "A vocal soundboard kit: the sampler pool's vocal recordings (Sonic Pi, Producer Space and"
           " Karoryfer) re-shaped for the drum machine, with an MckSamplePacks RX5 vocal hit.",
}


def url(source, path):
    # Quoted, not merely space-replaced: half of VCSL's note names carry a `#`, which a URL reads as a fragment.
    if source == "roda":
        return SOURCE_URLS[source]
    if source == "freepats":
        repo, rest = path.split("/", 1)
        return SOURCE_URLS[source].format(repo=repo, path=quote(rest, safe="/"))
    if source == "sp":
        return SOURCE_URLS[source].format(path=quote(path))
    return SOURCE_URLS[source].format(path=quote(path, safe="/"))


def licence(source):
    return LICENCES[source]


def fetch_roda(path, cache):
    """Pull one sample out of the Roda CT pack: an outer zip holding a `.circuittrackspack` zip of WAVs."""
    outer = os.path.join(cache, "roda.zip")
    if not (os.path.exists(outer) and os.path.getsize(outer) > 0):
        subprocess.run(["curl", "-sfL", "--max-time", "120", "-o", outer, url("roda", path)],
                       check=True)
        if os.path.getsize(outer) == 0:
            raise SystemExit("empty download: roda.zip")
    local = os.path.join(cache, "roda-" + path.replace("/", "_"))
    if os.path.exists(local) and os.path.getsize(local) > 0:
        return local
    with zipfile.ZipFile(outer) as pack:
        members = [info for info in pack.infolist()
                   if unquote(info.filename).lower().endswith(".circuittrackspack")]
        if len(members) != 1:
            raise SystemExit(f"roda.zip has {len(members)} .circuittrackspack members, not 1")
        inner = pack.read(members[0])
    with zipfile.ZipFile(io.BytesIO(inner)) as tracks:
        try:
            data = tracks.read(path)
        except KeyError:
            raise SystemExit(f"roda.zip has no member {path}") from None
    if not data:
        raise SystemExit(f"empty sample in roda.zip: {path}")
    try:
        with open(local, "wb") as handle:
            handle.write(data)
    except OSError as error:
        raise SystemExit(f"could not write {local}: {error}") from None
    return local


def fetch(source, path, cache):
    if source == "roda":
        return fetch_roda(path, cache)
    local = os.path.join(cache, source + "-" + path.replace("/", "_"))
    if os.path.exists(local) and os.path.getsize(local) > 0:
        return local
    subprocess.run(["curl", "-sfL", "--max-time", "120", "-o", local, url(source, path)],
                   check=True)
    if os.path.getsize(local) == 0:
        raise SystemExit(f"empty download: {path}")
    return local


def samples_of(local, rate=TARGET_RATE):
    """Decode anything ffmpeg knows into mono float32 at `rate`."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", local, "-ac", "1", "-ar", str(rate),
         "-f", "f32le", "-"],
        capture_output=True, check=True).stdout
    return [value for (value,) in struct.iter_unpack("<f", raw[:len(raw) // 4 * 4])]


def shape(samples, seconds=MAX_SECONDS):
    # Trim the leading silence below -60 dBFS, leaving 1 ms of it, so a hit lands on time.
    floor = 10 ** (-60 / 20)
    start = 0
    while start < len(samples) and abs(samples[start]) < floor:
        start += 1
    start = max(0, start - TARGET_RATE // 1000)
    samples = samples[start:start + int(seconds * TARGET_RATE)]
    peak = max((abs(value) for value in samples), default=0.0)
    if peak <= 0.0:
        raise SystemExit("a silent sample")
    samples = [value * (PEAK / peak) for value in samples]
    fade = min(len(samples), int(FADE * TARGET_RATE))
    for index in range(fade):
        samples[-1 - index] *= index / fade
    return samples


def write_wav(path, samples, rate=TARGET_RATE):
    frames = bytearray()
    for value in samples:
        frames += struct.pack("<h", int(round(max(-1.0, min(1.0, value)) * 32767)))
    with wave.open(path, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(bytes(frames))


def crossing_rate(samples, rate=TARGET_RATE):
    """Zero crossings a second: a gross check that a file is the sort of sound its name says."""
    crossings = sum(1 for a, b in zip(samples, samples[1:], strict=False) if (a < 0) != (b < 0))
    return crossings / 2.0 / max(len(samples) / rate, 1e-9)


# --- The sampler's pool -----------------------------------------------------
#
# The sampler is a pitched machine, so one file per register, and a register's own fundamental is the root
# a zone plays it at. The names carry their instrument as a prefix — `strings-low`, `marimba-hard-high` —
# because the "pool of eight" the design names is eight instruments and one instrument is several
# recordings; `acid-app/tests/sampler_patches.rs` derives the eight from that prefix.
#
# The root column is a measurement, not a reading: it is the recording's own fundamental, and `periodicity`
# refuses a file that does not repeat there — a root a fifth out is every key in that zone out of tune.
SAMPLES = "samples"  # the pool's folder, beside the drum kits'

POOL_RATE = 48000
POOL_MAX_SECONDS = 3.0
POOL_PEAK = 0.89
POOL_FADE_IN = 0.001  # seconds of raised-cosine fade-in from exact zero at a one-shot's head
POOL_FADE_OUT = 0.120  # seconds of raised-cosine fade-out to exact zero at a one-shot's tail
LOOP_FADE = 0.010  # seconds of a looped recording blended into the material before the cut, so the wrap is a wave
ATTACK = 0.12  # seconds skipped before a loop starts: the loop is the steady part of a note

POOL = [
    # name, source, path or name, root in hertz, what the recording is, maximum seconds, looped, pitched,
    # frames at POOL_RATE (the committed WAV's length, so `--credits-only` can write accurate credits offline)
    #
    # The roots are *measured* from the recordings, not read off the names: the two libraries number their
    # octaves differently — a VCSL `C4` is a piano's `C5` — and some glasses are 20 cents off equal
    # temperament, which a name cannot say. `refresh.py` checks each one by correlation, and so does
    # `acid-app/tests/sampler_patches.rs`.
    ("organ-low", "vcsl",
     "Aerophones/Edge-blown Aerophones/Pipe Organ/Quiet/NT5_Man3Quiet_C2_rr1.wav",
     131.84, "pipe organ, open flute stop, soft", 2.5, True, True, 119676),
    ("organ-high", "vcsl",
     "Aerophones/Edge-blown Aerophones/Pipe Organ/Quiet/NT5_Man3Quiet_C4_rr1.wav",
     521.48, "pipe organ, open flute stop, soft", 2.5, True, True, 119983),
    ("organ-stab-low", "vcsl",
     "Aerophones/Edge-blown Aerophones/Pipe Organ/Loud/Rode_Man3Open_C2.wav",
     131.10, "pipe organ, open flute stop, loud", 1.4, False, True, 67200),
    ("organ-stab-high", "vcsl",
     "Aerophones/Edge-blown Aerophones/Pipe Organ/Loud/Rode_Man3Open_C4.wav",
     261.47, "pipe organ, open flute stop, loud", 1.4, False, True, 67200),
    ("strings-low", "vcsl",
     "Chordophones/Zithers/Psaltery, Bowed and Plucked/LongBow/BowedPsaltery_C4_Main_LongBow_rr1.wav",
     524.41, "bowed psaltery, long bow", 2.5, True, True, 119983),
    ("strings-high", "vcsl",
     "Chordophones/Zithers/Psaltery, Bowed and Plucked/LongBow/BowedPsaltery_C5_Main_LongBow_rr1.wav",
     1045.90, "bowed psaltery, long bow", 2.5, True, True, 119978),
    ("strings-pluck-low", "vcsl",
     "Chordophones/Zithers/Psaltery, Bowed and Plucked/Pluck/BowedPsaltery_C4_Main_Pluck_rr1.wav",
     523.44, "bowed psaltery, plucked", 1.4, False, True, 67200),
    ("strings-pluck-high", "vcsl",
     "Chordophones/Zithers/Psaltery, Bowed and Plucked/Pluck/BowedPsaltery_C5_Main_Pluck_rr1.wav",
     1045.90, "bowed psaltery, plucked", 1.4, False, True, 67200),
    ("flute-low", "vcsl",
     "Aerophones/Edge-blown Aerophones/Baroque Soprano Recorder/Sustain/SopRecorder_Sus_C4_rr1_Main.wav",
     524.41, "baroque soprano recorder, sustained", 2.5, True, True, 119920),
    ("flute-high", "vcsl",
     "Aerophones/Edge-blown Aerophones/Baroque Soprano Recorder/Sustain/SopRecorder_Sus_C5_rr1_Main.wav",
     1045.90, "baroque soprano recorder, sustained", 2.5, True, True, 119999),
    ("marimba-soft-low", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_F1_soft_01.wav",
     87.89, "marimba, soft mallet", 1.4, False, True, 67200),
    ("marimba-soft-mid", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_C4_soft_01.wav",
     524.41, "marimba, soft mallet", 1.4, False, True, 67200),
    ("marimba-soft-high", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_B4_soft_01.wav",
     987.30, "marimba, soft mallet", 1.4, False, True, 48404),
    ("marimba-hard-low", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_F1_loud_01.wav",
     87.89, "marimba, hard mallet", 1.4, False, True, 67200),
    ("marimba-hard-mid", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_C4_loud_01.wav",
     524.41, "marimba, hard mallet", 1.4, False, True, 67200),
    ("marimba-hard-high", "vcsl",
     "Idiophones/Struck Idiophones/Marimba/Marimba_hit_Outrigger_C6_loud_01.wav",
     2091.80, "marimba, hard mallet", 1.4, False, True, 54357),
    ("rhodes-low", "vcsl", "Electrophones/TX81Z/FM Piano/FMPiano_C1_vl2.wav",
     32.23, "TX81Z FM piano", 2.0, False, True, 96000),
    ("rhodes-mid", "vcsl", "Electrophones/TX81Z/FM Piano/FMPiano_C4_vl2.wav",
     260.74, "TX81Z FM piano", 2.0, False, True, 96000),
    ("rhodes-high", "vcsl", "Electrophones/TX81Z/FM Piano/FMPiano_C6_vl2.wav",
     1045.90, "TX81Z FM piano", 1.8, False, True, 86400),
    ("koto-low", "vcsl", "Chordophones/Zithers/Dan Tranh/Normal/B3_ff_1.wav",
     486.33, "dan tranh, plucked", 1.4, False, True, 67200),
    ("koto-high", "vcsl", "Chordophones/Zithers/Dan Tranh/Normal/B4_ff_1.wav",
     987.30, "dan tranh, plucked", 1.4, False, True, 67200),
    ("koto-trem-low", "vcsl", "Chordophones/Zithers/Dan Tranh/Tremolo/B2_Trem_1.wav",
     246.09, "dan tranh, tremolo", 1.8, False, True, 86400),
    ("koto-trem-high", "vcsl", "Chordophones/Zithers/Dan Tranh/Tremolo/B4_Trem_1.wav",
     984.38, "dan tranh, tremolo", 1.8, False, True, 86400),
    ("bass-round", "sp", "bass_woodsy_c", 64.45, "electric bass, plucked", 1.6, False, True, 76800),
    ("bass-deep", "sp", "bass_thick_c", 64.45, "electric bass, thick", 1.6, False, True, 76800),
    ("glass-bell-low", "vcsl",
     "Idiophones/Friction Idiophones/Wine Glasses/Releases/Fast/glass1_D#4_Fast_1_Decay.wav",
     629.88, "a wine glass, struck", 1.4, False, True, 67200),
    ("glass-bell-high", "vcsl",
     "Idiophones/Friction Idiophones/Wine Glasses/Releases/Fast/glass4_D5_Fast_1_Decay.wav",
     1180.66, "a wine glass, struck", 1.4, False, True, 63382),
    ("glass-wash-low", "vcsl",
     "Idiophones/Friction Idiophones/Wine Glasses/Sustains/Slow/glass2_F#4_Slow_1_Main.wav",
     735.35, "a wine glass, rubbed", 2.5, True, True, 119980),
    ("glass-wash-high", "vcsl",
     "Idiophones/Friction Idiophones/Wine Glasses/Sustains/Slow/glass4_D5_Slow_2_Main.wav",
     1177.73, "a wine glass, rubbed", 2.5, True, True, 119989),
    # The Acoustic bank. The grand piano set backs GRAND PIANO, PIANO SOFT and PIANO BRIGHT with one
    # register set; the nylon set backs NYLON GUITAR and CLASSIC GTR; the Dan Tranh and electric bass
    # patches reuse the koto and bass rows above.
    ("piano-low", "meta",
     "meta-piano/ogg/INSPiano_Vel03_C3_01.ogg",
     130.81, "piano, velocity layer 3, low register", 2.5, False, True, 120000),
    ("piano-high", "meta",
     "meta-piano/ogg/INSPiano_Vel03_C5_01.ogg",
     523.25, "piano, velocity layer 3, high register", 2.5, False, True, 120000),
    ("upright-mid", "vsco",
     "Keys/Upright Nr1/UR1_C4_mf_RR1.wav",
     261.63, "upright piano, medium touch", 2.5, False, True, 120000),
    ("nylon-low", "meta",
     "meta-nylon-guitar/ogg/INSGuitarNylon_StringLowE_Vel01Finger_C3_01.ogg",
     130.81, "nylon-string guitar, fingerstyle, low register", 1.4, False, True, 67200),
    ("nylon-high", "meta",
     "meta-nylon-guitar/ogg/INSGuitarNylon_StringG_Vel02Pick_C5_01.ogg",
     523.25, "nylon-string guitar, picked, high register", 1.4, False, True, 67200),
    ("steel-low", "meta",
     "meta-steel-guitar/ogg/INSGuitarSteel_StringLowE_Vel01_C3_01.ogg",
     130.81, "steel-string guitar, low register", 1.8, False, True, 86400),
    ("steel-high", "meta",
     "meta-steel-guitar/ogg/INSGuitarSteel_StringHighE_Vel01_C5_01.ogg",
     523.25, "steel-string guitar, high register", 1.8, False, True, 86400),
    ("harp-mid", "vsco",
     "Strings/Harp/KSHarp_D4_mf.wav",
     293.66, "orchestral harp, plucked, middle register", 2.5, False, True, 120000),
    ("harpsichord-mid", "vcsl",
     "Chordophones/Zithers/Harpsichord, English/Sustains/Normal/ZuckermannKitHarpsi_Normal_Sus_C3_rr1.wav",
     261.63, "harpsichord, English, plain stop", 2.0, False, True, 96000),
    ("harmonica-mid", "vcsl",
     "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C/Sustains/Normal/Hohner-Special20_Normal_C4.wav",
     523.25, "harmonica, sustained, middle register", 2.5, True, True, 120000),
    ("ocarina-mid", "vcsl",
     "Aerophones/Edge-blown Aerophones/Ocarina, Typical/Sustains/Sus/StdOcarina_Sus_C5.wav",
     1046.50, "ocarina, sustained, high register", 2.5, True, True, 119992),
    ("sax-mid", "vcsl",
     "Aerophones/Reed Aerophones/Tenor Saxophone/Non-Vibrato/BrettTenor_NV_Main_C4_vl2_rr1.wav",
     523.25, "tenor saxophone, sustained, middle register", 2.5, True, True, 119991),
    ("ukulele-mid", "freepats",
     "ukulele1/samples/C4.flac",
     261.63, "ukulele, plucked, middle register", 1.4, False, True, 67200),
    ("hang-mid", "freepats",
     "hang-D-minor/samples/D4_01.flac",
     293.66, "hang drum, D minor tuning, middle register", 2.0, False, True, 96000),
    # The Electronic bank. FM piano and FM keys reuse the VCSL FM piano register set above, and the
    # bass-low/lead-high split reuses the Sonic Pi electric bass record; the synth basses, leads, brass,
    # strings, choir, bell, fifths and the electro kit come from FreePats' CC0 sets.
    ("clavisynth-mid", "vcsl",
     "Electrophones/TX81Z/Clavisynth/Clavisynth_C4_vl2.wav",
     1046.50, "TX81Z clavisynth, middle register", 1.6, False, True, 74775),
    ("synth-bass-mid", "freepats",
     "synth-bass-1/samples/C2.flac",
     65.41, "synth bass, low register", 1.6, False, True, 76800),
    ("acid-bass-mid", "freepats",
     "synth-bass-2/samples/C3.flac",
     65.41, "FM synth bass, acid register", 1.6, False, True, 76800),
    ("synth-lead-mid", "freepats",
     "synth-bass-lead/samples/C4.flac",
     261.63, "synth bass and lead, middle register", 1.6, False, True, 76800),
    ("square-lead-mid", "freepats",
     "synth-square/samples/C4.flac",
     261.63, "synth square-wave lead, middle register", 1.6, False, True, 76800),
    ("synth-brass-mid", "freepats",
     "synth-brass-1/samples/C4.flac",
     261.63, "synth brass, middle register", 1.6, False, True, 76800),
    ("synth-strings-mid", "freepats",
     "synth-strings-1/samples/C4.flac",
     261.63, "synth strings, middle register", 2.5, True, True, 119869),
    ("choir-mid", "freepats",
     "synth-pad-choir/samples/C4.flac",
     261.63, "synth choir pad, middle register", 2.5, True, True, 119959),
    ("bell-mid", "freepats",
     "synth-crystal/samples/C4.flac",
     261.63, "synth crystal bell, middle register", 2.0, False, True, 96000),
    ("fifths-mid", "freepats",
     "synth-fifths/samples/C4.flac",
     261.63, "synth lead in fifths, middle register", 1.6, False, True, 76800),
    ("kit-kick", "freepats",
     "synthesizer-percussion/samples/Kick04.flac",
     8.18, "synth drum machine kick", 0.6, False, False, 10352),
    ("kit-snare", "freepats",
     "synthesizer-percussion/samples/Snare09.flac",
     65.41, "synth drum machine snare", 0.5, False, False, 10548),
    ("kit-hat", "freepats",
     "synthesizer-percussion/samples/ClosedHiHat01-01.flac",
     261.63, "synth drum machine closed hi-hat", 0.3, False, False, 8451),
    ("kit-clap", "freepats",
     "synthesizer-percussion/samples/Clap01.flac",
     1046.50, "synth drum machine hand clap", 0.5, False, False, 24000),
    # The Vocal bank. The choir aah comes from Sonic Pi's choir pad and the choir ooh from Producer Space's
    # sustained house vowel; Karoryfer's 272 Merry Orks supplies the sustained vowel pad, the growl and the
    # breath, and Producer Space's vocal packs supply the stabs, ad-libs, whispers, percussion, spoken quote
    # and computer voice. `VOCAL GRUNT` reuses the growl row.
    ("choir-aah", "sp", "ambi_choir",
     622.25, "choir aah pad, sustained", 2.5, True, True, 69572),
    ("choir-ooh", "producerspace",
     "Packs/Soulful House Vocals/SHV - Ab minor - 124 BPM - Ooh 1.wav",
     554.37, "sung house choir ooh, sustained", 2.5, True, True, 119967),
    ("vox-pad", "karoryfer",
     "samples/vowels/ea_from_meat_rr1.wav",
     493.88, "sustained vowel pad", 0.8, True, True, 38377),
    ("vox-stab", "producerspace",
     "Packs/Vocal Percussion FX/VPFX - Ah 1.wav",
     261.63, "short sung ah vowel stab", 0.3, False, False, 9419),
    ("vox-diva", "producerspace",
     "Packs/Soulful House Vocals/SHV - Ab minor - 124 BPM - Hey.wav",
     329.63, "sung house diva hey stab", 0.45, False, True, 21600),
    ("vox-house", "producerspace",
     "Packs/Soulful House Vocals/SHV - Ab minor - 124 BPM - Come On.wav",
     392.00, "sung house vocal phrase", 0.6, False, True, 28800),
    ("vox-trance", "producerspace",
     "Packs/Euphoric Trance Vocals/Phrases/ETV Phrase - 008 - Remember - 136 BPM - Eb minor.wav",
     207.65, "sung trance vocal phrase", 2.8, False, True, 133707),
    ("vox-adlib", "producerspace",
     "Packs/Euphoric Trance Vocals/Ad-Libs/ETV Adlib - 001 - 136 BPM - Eb minor.wav",
     269.42, "sung trance ad-lib", 0.9, False, True, 43200),
    ("vox-whisper", "producerspace",
     "Packs/Provocative Whispers/PW - Sweet.wav",
     440.00, "whispered word, unpitched", 1.5, False, False, 44823),
    ("vox-perc", "producerspace",
     "Packs/Vocal Percussion FX/VPFX - Kick 5.wav",
     130.81, "beatbox kickdrum, unpitched", 0.3, False, False, 12183),
    ("vox-breath", "karoryfer",
     "samples/misc/inhale_rr1.wav",
     261.63, "inhaled breath, unpitched", 0.5, False, False, 23898),
    ("vox-growl", "karoryfer",
     "samples/vowels/a_from_car_rr1.wav",
     392.00, "growled vowel as in car", 1.7, False, True, 81600),
    ("vox-spoken", "producerspace",
     "Packs/Spoken Quotes/SQ - Change the World.wav",
     261.63, "spoken quote, unpitched", 3.0, False, False, 144000),
    ("vox-robot", "producerspace",
     "Packs/Computer World/CW - Warning.wav",
     261.63, "computer voice warning, unpitched", 0.6, False, False, 27097),
    # The Orchestral bank. The VSCO-2-CE string sections back STRINGS FULL and STRINGS PIZZ with three
    # register zones each; the low cello and cello pizz recordings are also the CELLO and CELLO PIZZ
    # patches. The solo violin, contrabass, brass, winds and harp come from VSCO-2-CE, and the three
    # timpani hits from VCSL's Timpani 1. ORCH HARP reuses the VSCO harp already in the pool for its
    # middle register.
    ("strings-ens-low", "vsco",
     "Strings/Cello Section/susvib/susvib_C1_v1_1.wav",
     65.41, "cello section, sustained vibrato, low register", 2.5, True, True, 119912),
    ("strings-ens-mid", "vsco",
     "Strings/Violin Section/susVib/VlnEns_susVib_D3_v1.wav",
     293.66, "violin section, sustained vibrato, middle register", 2.5, True, True, 119955),
    ("strings-ens-high", "vsco",
     "Strings/Violin Section/susVib/VlnEns_susVib_D5_v1.wav",
     1174.66, "violin section, sustained vibrato, high register", 2.5, True, True, 119995),
    ("strings-pizz-low", "vsco",
     "Strings/Cello Section/pizzT/pizzT_C1_v1_RR1.wav",
     65.41, "cello section, pizzicato, low register", 1.4, False, True, 67200),
    ("strings-pizz-mid", "vsco",
     "Strings/Violin Section/Pizz/VlnEns_Pizz_A2_v1_rr1.wav",
     220.00, "violin section, pizzicato, middle register", 1.4, False, True, 60084),
    ("strings-pizz-high", "vsco",
     "Strings/Violin Section/Pizz/VlnEns_Pizz_D5_v1_rr1.wav",
     587.33, "violin section, pizzicato, high register", 1.4, False, True, 30651),
    ("violin-mid", "vsco",
     "Strings/Solo Violin/Arco Vib/LLVln_ArcoVib_C5_f.wav",
     523.25, "solo violin, arco with vibrato, middle register", 2.5, True, True, 119921),
    ("contrabass-mid", "vsco",
     "Strings/Solo Contrabass/SusVib/BKCtbss_SusVib_C1_v1_rr1.wav",
     65.41, "solo contrabass, sustained vibrato, middle register", 2.5, True, True, 119844),
    ("trumpet-low", "vsco",
     "Brass/Trumpet/sus/Sum_SHTrumpet_sus_C3_v1_rr1.wav",
     261.63, "trumpet, sustained, low register", 2.5, True, True, 119897),
    ("trumpet-high", "vsco",
     "Brass/Trumpet/sus/Sum_SHTrumpet_sus_C5_v1_rr1.wav",
     1046.50, "trumpet, sustained, high register", 2.5, True, True, 119966),
    ("horn-low", "vsco",
     "Brass/F Horn/sus/MOHorn_sus_C1_v1_1.wav",
     65.41, "french horn, sustained, low register", 2.5, True, True, 119949),
    ("horn-high", "vsco",
     "Brass/F Horn/sus/MOHorn_sus_C3_v1_1.wav",
     261.63, "french horn, sustained, high register", 2.5, True, True, 119868),
    ("trombone-low", "vsco",
     "Brass/Tenor Trombone/sus/tenortbn_sus_D2_v1_1.wav",
     146.83, "tenor trombone, sustained, low register", 2.5, True, True, 119681),
    ("trombone-high", "vsco",
     "Brass/Tenor Trombone/sus/tenortbn_sus_C3_v1_1.wav",
     261.63, "tenor trombone, sustained, high register", 2.5, True, True, 119985),
    ("tuba-low", "vsco",
     "Brass/Tuba/sus/Tuba3_sus_F1_v1_rr1_Mid.wav",
     87.31, "tuba, sustained, low register", 2.5, True, True, 119791),
    ("tuba-high", "vsco",
     "Brass/Tuba/sus/Tuba3_sus_D2_v1_rr1_Mid.wav",
     146.83, "tuba, sustained, high register", 2.5, True, True, 119775),
    ("flute-orch-low", "vsco",
     "Woodwinds/Flute/susvib/LDFlute_susvib_C4_v1_1.wav",
     523.25, "orchestral flute, sustained vibrato, low register", 2.5, True, True, 119986),
    ("flute-orch-high", "vsco",
     "Woodwinds/Flute/susvib/LDFlute_susvib_C5_v1_1.wav",
     1046.50, "orchestral flute, sustained vibrato, high register", 2.5, True, True, 120000),
    ("oboe-low", "vsco",
     "Woodwinds/Oboe/Sus/Oboe_Sus_D3_v1_Main.wav",
     293.66, "oboe, sustained, low register", 2.5, True, True, 119984),
    ("oboe-high", "vsco",
     "Woodwinds/Oboe/Sus/Oboe_Sus_D5_v1_Main.wav",
     1174.66, "oboe, sustained, high register", 2.5, True, True, 119982),
    ("clarinet-low", "vsco",
     "Woodwinds/Clarinet/susLong/DCClar_susLong_D3_v1_rr1_sum.wav",
     293.66, "clarinet, sustained, low register", 2.5, True, True, 119962),
    ("clarinet-high", "vsco",
     "Woodwinds/Clarinet/susLong/DCClar_susLong_D5_v1_rr1_sum.wav",
     1174.66, "clarinet, sustained, high register", 2.5, True, True, 119977),
    ("bassoon-low", "vsco",
     "Woodwinds/Bassoon/sus/PSBassoon_C2_v1_1.wav",
     130.81, "bassoon, sustained, low register", 2.5, True, True, 119987),
    ("bassoon-high", "vsco",
     "Woodwinds/Bassoon/sus/PSBassoon_C3_v1_1.wav",
     261.63, "bassoon, sustained, high register", 2.5, True, True, 119966),
    ("timpani-low", "vcsl",
     "Membranophones/Struck Membranophones/Timpani 1/Hit/Timpani2_Hit_v4_rr1_Sum.wav",
     30.23, "timpani, low drum, struck", 2.5, False, True, 120000),
    ("timpani-mid", "vcsl",
     "Membranophones/Struck Membranophones/Timpani 1/Hit/Timpani2_Hit_v2_rr1_Sum.wav",
     60.29, "timpani, middle drum, struck", 2.5, False, True, 120000),
    ("timpani-high", "vsco",
     "Percussion/Timpani/Timpani1_Hit_v1_rr1_Sum.wav",
     91.20, "timpani, high drum, struck", 2.5, False, True, 92759),
    ("harp-low", "vsco",
     "Strings/Harp/KSHarp_D2_mf.wav",
     73.42, "orchestral harp, plucked, low register", 2.5, False, True, 120000),
    ("harp-high", "vsco",
     "Strings/Harp/KSHarp_D6_mf.wav",
     1174.66, "orchestral harp, plucked, high register", 2.5, False, True, 113412),
    # The Percussion bank. `MARIMBA` reuses the two register sets the pool already carries; the vibraphone,
    # xylophone, glockenspiel, kalimba, bongos, congas, woodblock, anvil, brake drum and acoustic kit come from
    # VCSL, the gong from VSCO-2-CE, the darbuka, claves and shaker from FreePats' world-percussion set, and the
    # tabla from Sonic Pi. Pitched mallets and hand drums are rooted at the shaped file's measured fundamental;
    # woodblock, claves, anvil, brake drum, shaker, darbuka tak and the four kit hits are unpitched one-shots
    # with a nominal root where they play at recorded speed.
    ("vibraphone-low", "vcsl",
     "Idiophones/Struck Idiophones/Vibraphone/Soft Mallets/Vibes_soft_A2_v2_rr1_Main.wav",
     235.36, "vibraphone, soft mallet, low register", 2.5, False, True, 120000),
    ("vibraphone-high", "vcsl",
     "Idiophones/Struck Idiophones/Vibraphone/Soft Mallets/Vibes_soft_C5_v2_rr1_Main.wav",
     1046.40, "vibraphone, soft mallet, high register", 2.5, False, True, 120000),
    ("xylophone-low", "vcsl",
     "Idiophones/Struck Idiophones/Xylophone/Hard Mallets/Xylo_Hard_G3_ff_01_far.wav",
     389.69, "xylophone, hard mallet, low register", 2.0, False, True, 85918),
    ("xylophone-high", "vcsl",
     "Idiophones/Struck Idiophones/Xylophone/Hard Mallets/Xylo_Hard_C5_ff_01_far.wav",
     1052.88, "xylophone, hard mallet, high register", 1.8, False, True, 49237),
    ("glockenspiel-low", "vcsl",
     "Idiophones/Struck Idiophones/Glockenspiel/glock_soft_C5_02.wav",
     1053.21, "glockenspiel, soft mallet, low register", 2.5, False, True, 120000),
    ("glockenspiel-high", "vcsl",
     "Idiophones/Struck Idiophones/Glockenspiel/glock_soft_C6_01.wav",
     2077.74, "glockenspiel, soft mallet, high register", 2.5, False, True, 120000),
    ("kalimba-mid", "vcsl",
     "Idiophones/Plucked Idiophones/Kalimba, Kenya/Mbira6_Normal_MainSpirit_A4_k1_vl3_rr2.wav",
     431.54, "kalimba, plucked, middle register", 2.0, False, True, 96000),
    ("tabla-low", "sp", "tabla_ghe1",
     132.44, "tabla, low bayan stroke", 0.6, False, True, 28379),
    ("tabla-high", "sp", "tabla_na_o",
     305.75, "tabla, high dayan stroke", 0.8, False, True, 38400),
    ("darbuka-low", "freepats",
     "world-percussion/samples/Darbuka/doom_01_01.flac",
     132.83, "darbuka, low doom stroke", 0.9, False, True, 27914),
    ("darbuka-high", "freepats",
     "world-percussion/samples/Darbuka/tak_02_01.flac",
     146.83, "darbuka, high tak stroke, unpitched", 0.7, False, False, 21617),
    ("bongos-low", "vcsl",
     "Membranophones/Struck Membranophones/Bongos/BongoL_Hit1_v1_rr1_Mid.wav",
     258.12, "bongos, low drum, open hit", 1.1, False, True, 39123),
    ("bongos-high", "vcsl",
     "Membranophones/Struck Membranophones/Bongos/BongoH_Hit1_v1_rr1_Mid.wav",
     300.86, "bongos, high drum, open hit", 1.0, False, True, 34098),
    ("congas-low", "vcsl",
     "Membranophones/Struck Membranophones/Conga/Tumba_HitN_v2_rr1_Sum.wav",
     70.21, "congas, tumba (low), open tone", 1.0, False, True, 38935),
    ("congas-high", "vcsl",
     "Membranophones/Struck Membranophones/Conga/Quinto_HitN_v2_rr1_Sum.wav",
     108.63, "congas, quinto (high), open tone", 1.0, False, True, 34383),
    ("woodblock-hit", "vcsl",
     "Idiophones/Struck Idiophones/Woodblock/wood_click_f_rr1.wav",
     261.63, "woodblock, hit, unpitched", 0.6, False, False, 19995),
    ("claves-hit", "freepats",
     "world-percussion/samples/Claves/01.flac",
     261.63, "claves, hit, unpitched", 0.6, False, False, 17165),
    ("anvil-hit", "vcsl",
     "Idiophones/Struck Idiophones/Anvil/Anvil_Hit1_v2_rr1_Mid.wav",
     261.63, "anvil, hit, unpitched", 1.4, False, False, 55412),
    ("brake-drum-hit", "vcsl",
     "Idiophones/Struck Idiophones/Brake Drum/BrakeDrum1_Hammer_v2_rr1_Mid.wav",
     261.63, "brake drum, hammer hit, unpitched", 1.8, False, False, 44216),
    ("gong-hit", "vsco", "Percussion/gongHit_f.wav",
     141.57, "gong, struck forte", 3.0, False, True, 144000),
    ("shaker-hit", "freepats",
     "world-percussion/samples/EggShaker/fast_01.flac",
     261.63, "egg shaker, fast hit, unpitched", 0.4, False, False, 12759),
    ("acoustic-kick", "vcsl",
     "Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v5_rr1_Sum.wav",
     8.18, "acoustic kit bass drum, hard hit, unpitched", 1.2, False, False, 57600),
    ("acoustic-snare", "vcsl",
     "Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v5_rr1_Mid.wav",
     65.41, "acoustic kit snare drum, stick hit, unpitched", 0.8, False, False, 38400),
    ("acoustic-hat", "vcsl",
     "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v2_rr1_Mid.wav",
     261.63, "acoustic kit closed hi-hat, unpitched", 0.4, False, False, 19200),
    ("acoustic-clap", "vcsl",
     "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav",
     1046.50, "acoustic kit hand clap, unpitched", 0.6, False, False, 28800),
    # The Crazy bank. `BOWED GLASS` reuses the looped wine-glass pair already in the pool; the other fifteen
    # patches draw on Sonic Pi glitch/vinyl, VCSL's toy train whistle, flexatone, siren, didgeridoo and ocean drum,
    # VSCO-2-CE Miscellania Raw and bowed suspended cymbal, Producer Space's Computer World voices (two distinct
    # files for ACCESS DENIED and ROBOT SPEAK) and FreePats' sweep pad. Sustained recordings loop; foley textures
    # are unpitched one-shots with a nominal root where they play at recorded speed.
    ("glitch-robot", "sp", "glitch_robot1",
     261.63, "robotic glitch texture, unpitched", 1.2, False, False, 47975),
    ("train-whistle", "vcsl",
     "Aerophones/Edge-blown Aerophones/Train Whistle, Toy/Main_TrainLow_Fall-001.wav",
     155.56, "toy train whistle, falling pitch, unpitched", 2.2, False, False, 100982),
    ("brick-scrape", "vsco", "Miscellania Raw/Misc 1/brick_scrape.wav",
     261.63, "brick scrape, unpitched", 1.2, False, False, 54925),
    ("access-denied", "producerspace", "Packs/Computer World/CW - Access Denied.wav",
     261.63, "computer voice access denied, unpitched", 1.3, False, False, 58940),
    ("siren-whoop", "vcsl",
     "Aerophones/Free Aerophones/Siren/Main_SirenWhistle-002.wav",
     261.63, "siren whistle, unpitched", 3.0, False, False, 144000),
    ("flexatone-wobble", "vcsl",
     "Idiophones/Struck Idiophones/Flexatone/flexatone1.wav",
     261.63, "flexatone wobble, unpitched", 3.0, False, False, 144000),
    ("bubbles", "vsco", "Miscellania Raw/Misc 1/bubbles.wav",
     261.63, "water bubbles, unpitched", 2.6, False, False, 124800),
    ("zap", "vsco", "Miscellania Raw/Misc 1/zap1.wav",
     261.63, "electric zap, unpitched", 1.5, False, False, 72000),
    ("alien", "vsco", "Miscellania Raw/Misc 1/alien1.wav",
     261.63, "alien voice texture, unpitched", 3.0, False, False, 144000),
    ("vinyl-hiss", "sp", "vinyl_hiss",
     261.63, "vinyl crackle and hiss, unpitched", 3.0, False, False, 144000),
    ("didgeridoo-sus", "vcsl",
     "Aerophones/Lip Aerophones/Didgeridoo/Didgeridoo1_Sus2_Main.wav",
     69.30, "didgeridoo, sustained drone", 3.0, True, True, 143957),
    ("ocean-drum", "vcsl",
     "Membranophones/Other Membranophones/Ocean Drum/OceanDrum_Sus_1_Mid.wav",
     87.31, "ocean drum, sustained surf, unpitched", 3.0, True, False, 143985),
    ("bowed-cymbal", "vsco", "Percussion/susCymb1-bow-1.wav",
     554.37, "bowed suspended cymbal, sustained", 2.0, True, True, 95979),
    ("scifi-sweep", "freepats", "sweep-pad/samples/C4.flac",
     261.63, "sci-fi sweep pad, sustained", 3.0, True, True, 143984),
    ("robot-speak", "producerspace", "Packs/Computer World/CW - Please Try Again.wav",
     261.63, "computer voice phrase, unpitched", 1.2, False, False, 56640),
]


def pool_row(name):
    """The pool row named `name`, as (source, path, what): one lookup keeps a kit row from drifting."""
    for row in POOL:
        if row[0] == name:
            return row[1], row[2], row[4]
    raise SystemExit(f"no pool row named {name}")


def pool_entry(source, path, root_hz, seconds, looped, pitched, what):
    """One rendered pool row: the credit's shape, whether the file was fetched or self-authored."""
    note, octave, cents = note_of(root_hz)
    native = source == "self"
    return {
        "note": note,
        "octave": octave,
        "root_hz": root_hz,
        "cents": cents,
        "seconds": seconds,
        "looped": looped,
        "pitched": pitched,
        "source": source,
        "path": path,
        "url": NATIVE_POOL_PROVENANCE if native else url(source, path),
        "licence": NATIVE_POOL_LICENCE if native else licence(source),
        "what": what,
        "native": native,
    }


def static_kits_manifest():
    """The drum-kit rows of the credits page, built from `KITS` alone."""
    manifest = {}
    for kit, voices in KITS.items():
        if len(voices) != len(VOICES):
            raise SystemExit(f"{kit} has {len(voices)} voices, not {len(VOICES)}")
        for voice, (source, path, what) in zip(VOICES, voices, strict=True):
            if source == "pool":
                source, path, _ = pool_row(path)
            manifest.setdefault(kit, {})[voice] = {
                "voice": voice,
                "source": source,
                "path": path,
                "url": url(source, path),
                "licence": licence(source),
                "what": what,
            }
    return manifest


def static_pool_manifest():
    """The sampler pool's rows, both fetched and self-authored, from the static tables alone."""
    pool = {}
    for name, source, path, root_hz, what, _max_seconds, looped, pitched, frames in POOL:
        pool[name] = pool_entry(source, path, root_hz, frames / POOL_RATE, looped, pitched, what)
    for name, root_hz, what, seconds, looped, pitched in NATIVE_POOL:
        pool[name] = pool_entry("self", None, root_hz, seconds, looped, pitched, what)
    return pool


NOTES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def note_of(hz):
    """The nearest note name, its octave, and how far the measurement sits from it in cents."""
    midi = 69 + 12 * math.log2(max(hz, 1.0) / 440.0)
    nearest = round(midi)
    return NOTES[nearest % 12], nearest // 12 - 1, (midi - nearest) * 100


_COUNT_WORDS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"]


def count_word(count):
    """`count` spelled out for the small counts the prose names, else its digits."""
    return _COUNT_WORDS[count] if 0 <= count < len(_COUNT_WORDS) else str(count)


def loudest_window(samples, size):
    """Where the loudest `size` samples begin: a note is measured in its body, not in its attack."""
    if len(samples) <= size:
        return 0
    running = sum(value * value for value in samples[:size])
    best, best_level = 0, running
    for index in range(1, len(samples) - size + 1):
        running += samples[index + size - 1] ** 2 - samples[index - 1] ** 2
        if running > best_level:
            best, best_level = index, running
    return best


def periodicity(samples, hz):
    """How strongly the recording repeats at `hz`, `0.0..=1.0`: the claim a zone's root makes.

    The same measurement `acid-app/tests/sampler_patches.rs` makes, for the same reason: a root a fifth
    away from the recording's fundamental correlates at roughly nothing, and every key that zone answers
    would then play the file at the wrong speed — a machine out of tune across its keyboard.
    """
    lag = int(round(POOL_RATE / hz))
    window = min(len(samples), int(0.10 * POOL_RATE))
    if len(samples) < window + lag:
        raise SystemExit("a pool recording too short to hold one period of its own root")
    start = loudest_window(samples, window + lag)
    first = samples[start:start + window]
    second = samples[start + lag:start + lag + window]
    energy = math.sqrt(sum(a * a for a in first) * sum(b * b for b in second))
    product = sum(a * b for a, b in zip(first, second, strict=True))
    return product / energy if energy > 0.0 else 0.0


def probe_window(samples, size=8192, skip=0.15):
    """The loudest `size`-sample window that starts at or after `skip` seconds."""
    start = int(skip * POOL_RATE)
    if len(samples) <= start + size:
        return samples[start:]
    running = sum(value * value for value in samples[start:start + size])
    best, best_level = start, running
    for index in range(start + 1, len(samples) - size + 1):
        running += samples[index + size - 1] ** 2 - samples[index - 1] ** 2
        if running > best_level:
            best, best_level = index, running
    return samples[best:best + size]


def probe(samples):
    """The best three MIDI-note candidates for a recording's root, by the periodicity measure."""
    frame = probe_window(samples)
    if len(frame) < 1024:
        raise SystemExit("a probe needs a recording long enough to hold an 8192-sample window past 0.15 s")
    candidates = []
    for midi in range(24, 97):
        hz = 440.0 * 2.0 ** ((midi - 69) / 12.0)
        candidates.append((periodicity(frame, hz), midi, hz))
    candidates.sort(reverse=True)
    return candidates[:3]


def rising(samples, index):
    """The index at or after `index` where the signal crosses zero going up, or `None`."""
    while index + 1 < len(samples):
        if samples[index] <= 0.0 < samples[index + 1]:
            return index + 1
        index += 1
    return None


def rising_before(samples, index, span):
    """The last rising zero crossing in `index - span ..= index`, or `None`."""
    for candidate in range(min(index, len(samples) - 2), max(index - span, 1), -1):
        if samples[candidate - 1] <= 0.0 < samples[candidate]:
            return candidate
    return None


def attack_end(samples):
    """Where a struck recording's attack begins, less 1 ms, so a hit lands on time."""
    highest = max((abs(value) for value in samples), default=0.0)
    if highest <= 0.0:
        raise SystemExit("a silent sample")
    floor = highest * 10 ** (-60 / 20)
    start = 0
    while start < len(samples) and abs(samples[start]) < floor:
        start += 1
    return max(0, start - POOL_RATE // 1000)


def trim_end(samples):
    """Where a recording stops being sound: its last sample above -60 dBFS."""
    highest = max((abs(value) for value in samples), default=0.0)
    floor = highest * 10 ** (-60 / 20)
    end = len(samples)
    while end > 0 and abs(samples[end - 1]) < floor:
        end -= 1
    return end


def raised_cosine_fade_in(region, seconds):
    """Attenuate the head of `region` from exact zero up to unity with a raised cosine."""
    fade = min(int(seconds * POOL_RATE), len(region) // 4)
    if fade <= 1:
        return
    for index in range(fade):
        region[index] *= 0.5 - 0.5 * math.cos(math.pi * index / (fade - 1))


def raised_cosine_fade_out(region, seconds):
    """Attenuate the tail of `region` down to exact zero with a raised cosine."""
    fade = min(int(seconds * POOL_RATE), len(region) // 4)
    if fade <= 1:
        return
    for index in range(fade):
        region[-1 - index] *= 0.5 - 0.5 * math.cos(math.pi * index / (fade - 1))


def pool_shape(samples, seconds, looped, root_hz):
    """One pool recording: mono 48 kHz, one velocity, at most `seconds` long, peak-normalised.

    A looped recording is cut from one rising zero crossing to another, an integer number of its own periods
    apart, and then its last `LOOP_FADE` seconds are blended with the material that *precedes* the cut: that
    material is what leads into the first sample, so the wrap back to the head continues the wave instead of
    stepping off it. A one-shot keeps its attack, starts at exact zero with a short raised-cosine fade-in,
    and ends at its natural silence or at the requested cap with a long raised-cosine fade-out to exact zero.

    `root_hz` is the recording's own fundamental, measured once: the cut lands on a whole number of periods
    rather than three quarters of one.
    """
    seconds = min(seconds, POOL_MAX_SECONDS)
    if looped:
        start = rising(samples, int(ATTACK * POOL_RATE))
        if start is None:
            raise SystemExit("a looped recording with no zero crossing after its attack")
        # A recording's own tail — a decay into silence — is not part of a loop, so the cut cannot be later
        # than the last sample above the floor.
        span = max(int(0.05 * POOL_RATE), int(2 * POOL_RATE / root_hz) + 4)
        target = min(start + int(seconds * POOL_RATE), trim_end(samples))
        end = rising_before(samples, target, span)
        if end is None or end <= start:
            raise SystemExit(f"a looped recording with no zero crossing within {span} samples of its cut")
        region = samples[start:end]
        # The seam, blended: the recording's own noise is not periodic, so a cut at a crossing alone still leaves a
        # step. The tail becomes the material just before the cut — which is exactly what precedes the head.
        fade = min(int(LOOP_FADE * POOL_RATE), start, len(region) // 4)
        for index in range(fade):
            weight = (index + 1) / fade
            tail = len(region) - fade + index
            region[tail] = region[tail] * (1.0 - weight) + samples[start - fade + index] * weight
    else:
        start = attack_end(samples)
        end = min(start + int(seconds * POOL_RATE), trim_end(samples))
        if end <= start:
            raise SystemExit("a one-shot recording with no sound past its attack")
        region = samples[start:end]
        raised_cosine_fade_in(region, POOL_FADE_IN)
        raised_cosine_fade_out(region, POOL_FADE_OUT)
    peak = max((abs(value) for value in region), default=0.0)
    if peak <= 0.0:
        raise SystemExit("a pool recording that shapes to silence")
    return [value * (POOL_PEAK / peak) for value in region]


def pool_credits(manifest):
    prefixes = []
    for name in manifest:
        prefix = name.split("-", 1)[0]
        if prefix not in prefixes:
            prefixes.append(prefix)
    instruments = ", ".join(f"`{prefix}`" for prefix in prefixes)
    native_prefixes = []
    for name, *_ in NATIVE_POOL:
        prefix = name.split("-", 1)[0]
        if prefix not in native_prefixes:
            native_prefixes.append(prefix)
    if len(native_prefixes) > 1:
        native_instruments = ", ".join(f"`{prefix}`" for prefix in native_prefixes[:-1])
        native_instruments += f" and `{native_prefixes[-1]}`"
    elif native_prefixes:
        native_instruments = f"`{native_prefixes[0]}`"
    else:
        native_instruments = ""
    native_sentence = (
        f" The {count_word(len(NATIVE_POOL))} {native_instruments} recordings are self-authored original synthesis from"
        " `rust/crates/acid-app/src/forro_samples.rs`, written by `rust/crates/acid-app/examples/forro_samples.rs`;"
        " no external recording is used and no third-party licence applies to them."
        if NATIVE_POOL
        else ""
    )
    lines = [
        "## The sampler's pool",
        "",
        "The sampler is a pitched machine: each file is one note of one instrument, and a patch maps several"
        f" of them across the keyboard. {len(prefixes)} instruments and {len(manifest)} recordings —"
        f" {instruments} — and every pool name begins with its own instrument prefix."
        + native_sentence,
        "",
        "**A recording's root is measured from the file, not read off its name.** The libraries number their"
        " octaves differently — a VCSL `C4` is a piano's `C5` — and a wine glass sits 20 cents off equal"
        " temperament. A zone whose root is a semitone out is a machine out of tune in every key it answers, so"
        " `refresh.py` writes each root from a measurement of the recording and refuses one that does not"
        " repeat there, and the app's own tests refuse the same. An unpitched one-shot has no repeat to"
        " check: its root is only the key where it plays at natural speed.",
        "",
        "| file | pool | recording | root | length | loop | pitched | source | licence |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for name, entry in manifest.items():
        lines.append(
            f"| `samples/{name}.wav` | `{name}` | {entry['what']}"
            f" | {entry['note']}{entry['octave']} ({entry['root_hz']:.2f} Hz)"
            f" | {entry['seconds']:.2f} s | {'yes' if entry['looped'] else 'no'}"
            f" | {'yes' if entry['pitched'] else 'no'}"
            f" | {entry['url'] if entry['native'] else f'<{entry['url']}>'}"
            f" | {entry['licence']} |")
    lines += [
        "",
        "## What was done to them",
        "",
        "Each file was decoded, folded to one channel, and resampled to 48 kHz, at one velocity. A struck"
        " recording keeps its attack, starts at exact zero with a 1 ms raised-cosine fade-in, and ends at its"
        " natural silence or at most three seconds, with a 120 ms raised-cosine fade-out to exact zero. A"
        " sustained one — the pads, the glass and the winds — skips its attack and is cut from a rising zero"
        " crossing to another, an integer number of the recording's own periods apart. Its last 10 ms are then"
        " blended with the material that precedes the cut, so the wrap back to the first sample continues the"
        " wave instead of stepping off it: a loop region is not saved with a sample, so the whole file is the"
        " loop. Both are peak-normalised to 0.89. Nothing else: no EQ, no compression, no pitch shift. What"
        " makes one patch sound like itself is the tone section's settings, which are the same tone section a"
        " 303 has.",
        "",
    ]
    return lines


def used_collections(manifest):
    used = {entry["source"] for entry in manifest["pool"].values()}
    for kit, voices in manifest.items():
        if kit == "pool":
            continue
        used.update(entry["source"] for entry in voices.values())
    return [source for source in COLLECTIONS if source in used]


def credits(manifest):
    native_kits = " and ".join(f"`{kit}`" for kit in NATIVE_KITS)
    native_pool_names = ", ".join(f"`{name}`" for name, *_ in NATIVE_POOL)
    lines = [
        "# The factory kits' and sampler pool's samples",
        "",
        "Every fetched WAV in this folder is **CC0 (public domain dedication)**. Nothing here is merely"
        " \"royalty-free\": a bundled sample is redistributed inside the app, which is a different"
        " right, so nothing goes in this folder that does not say CC0 in its own source's words."
        f" The {native_kits} kits and the {count_word(len(NATIVE_POOL))} self-authored forró pool recordings"
        f" ({native_pool_names}) are the exception: they are original synthesis written in this"
        " repository, not recordings from any collection.",
        "",
        "`refresh.py` beside this page fetched every third-party recording and shaped it (the self-authored"
        " recordings are rendered by the Rust examples named below), and generated this page from the same"
        " table — so a credit and the bytes beside it cannot disagree.",
        "",
        "## Collections",
        "",
    ]
    for source in used_collections(manifest):
        name, page, quote = COLLECTIONS[source]
        lines += [
            f"### {name}",
            "",
            f"- **Source:** <{page}>",
            f"- **Licence:** {licence(source)}",
            "",
            f"> {quote}",
            "",
        ]
    used = used_collections(manifest)
    unused = [source for source in COLLECTIONS if source not in used]
    if unused:
        lines += [
            "Collections that are not used here but belong to the allowed set are listed in `refresh.py`"
            f" ({', '.join(f'`{source}`' for source in unused)}) and appear once a bank draws on them.",
            "",
        ]
    lines += [
        "## What was done to the drum kits",
        "",
        "Each file was decoded, folded to one channel, resampled to 44.1 kHz, trimmed to at most"
        " 0.6 s — except `vox`, whose vocal phrases keep up to 3.0 s — with a 10 ms fade at the tail,"
        " and peak-normalised. Nothing else: no EQ, no"
        " compression, no pitch shift. What makes an `808` kick sound like an `808` rather than like"
        " the recording it came from is the kit's own per-voice defaults, not the file.",
        "",
    ]
    for kit in KITS:
        lines += [
            f"## `{kit}`",
            "",
            KIT_NOTES[kit],
            "",
            "| file | voice | recording | source | licence |",
            "| --- | --- | --- | --- | --- |",
        ]
        for voice in VOICES:
            entry = manifest[kit][voice]
            lines.append(f"| `{kit}/{voice}.wav` | {voice} | {entry['what']} "
                         f"| <{entry['url']}> | {entry['licence']} |")
        lines.append("")
    for kit, native in NATIVE_KITS.items():
        lines += [
            f"## `{kit}`",
            "",
            native["note"],
            "",
            "| file | voice | provenance |",
            "| --- | --- | --- |",
        ]
        for voice in VOICES:
            lines.append(f"| `{kit}/{voice}.wav` | {voice} | {native['provenance']} |")
        lines.append("")
    return "\n".join(lines + pool_credits(manifest["pool"]))


def write_credits(manifest):
    credits_path = os.path.join(OUT, "CREDITS.md")
    try:
        with open(credits_path, "w") as handle:
            handle.write(credits(manifest) + "\n")
    except OSError as error:
        raise SystemExit(f"cannot write {credits_path}: {error}") from None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--measure-only", action="store_true",
                        help="decode and report, without writing any WAV")
    parser.add_argument("--pool-only", action="store_true",
                        help="refresh the sampler's pool and leave the drum kits alone")
    parser.add_argument("--credits-only", action="store_true",
                        help="write CREDITS.md from the static tables and existing files, without fetching or writing WAVs")
    parser.add_argument("--probe", nargs=2, metavar=("SOURCE", "PATH"),
                        help="measure the top three root candidates for one source recording and exit")
    parser.add_argument("--cache", default=os.path.join(tempfile.gettempdir(), "takka-kits"),
                        help="where the downloads are kept between runs")
    args = parser.parse_args()

    if args.credits_only:
        manifest = static_kits_manifest()
        manifest["pool"] = static_pool_manifest()
        write_credits(manifest)
        return 0

    try:
        os.makedirs(args.cache, exist_ok=True)
    except OSError as error:
        raise SystemExit(f"cannot create cache folder {args.cache}: {error}") from None

    if args.probe:
        source, path = args.probe
        samples = samples_of(fetch(source, path, args.cache), POOL_RATE)
        for correlation, midi, hz in probe(samples):
            note, octave, cents = note_of(hz)
            print(f"{note}{octave} (midi {midi}) {hz:8.2f} Hz  correlation {correlation:.2f}"
                  f"  {cents:+4.0f}c")
        return 0

    # The page is generated from the tables, not from what this run happened to fetch — so `--pool-only`
    # still writes the drum kits' rows, and a kit nobody re-shaped keeps its credit.
    manifest = static_kits_manifest()

    if not args.pool_only:
        for kit, voices in KITS.items():
            folder = os.path.join(OUT, kit)
            if not args.measure_only:
                try:
                    os.makedirs(folder, exist_ok=True)
                except OSError as error:
                    raise SystemExit(f"cannot create kit folder {folder}: {error}") from None
            for voice, (source, path, what) in zip(VOICES, voices, strict=True):
                if source == "pool":
                    source, path, _ = pool_row(path)
                samples = shape(samples_of(fetch(source, path, args.cache)),
                                KIT_SECONDS.get(kit, MAX_SECONDS))
                if not args.measure_only:
                    write_wav(os.path.join(folder, voice + ".wav"), samples)
                print(f"{kit:9s} {voice:5s} {len(samples) / TARGET_RATE:5.3f}s "
                      f"{len(samples) * 2 // 1024:4d}K ~{crossing_rate(samples):6.0f}Hz  {what}")

    pool = {}
    folder = os.path.join(OUT, SAMPLES)
    if not args.measure_only:
        try:
            os.makedirs(folder, exist_ok=True)
        except OSError as error:
            raise SystemExit(f"cannot create pool folder {folder}: {error}") from None
    for name, source, path, root_hz, what, seconds, looped, pitched, _frames in POOL:
        shaped = pool_shape(samples_of(fetch(source, path, args.cache), POOL_RATE),
                            seconds, looped, root_hz)
        # The root is a claim about the recording, and this is the check that it is true: a fifth or an
        # octave out, and every key the zone answers plays the file at the wrong speed. An unpitched
        # one-shot has no repeat to check: its root is only the key where it plays at natural speed.
        correlation = periodicity(shaped, root_hz) if pitched else 0.0
        if pitched and correlation < 0.30:
            raise SystemExit(f"{name}: the recording does not repeat at {root_hz:.2f} Hz "
                             f"(correlation {correlation:.2f}) — a wrong root, or the wrong file")
        if not args.measure_only:
            write_wav(os.path.join(folder, name + ".wav"), shaped, POOL_RATE)
        note, octave, cents = note_of(root_hz)
        print(f"{name:20s} {len(shaped) / POOL_RATE:5.2f}s {len(shaped) * 2 // 1024:4d}K "
              f"{root_hz:8.2f}Hz {note}{octave} {cents:+4.0f}c ac {correlation:.2f}"
              f" {'loop' if looped else '    '} {'pitch' if pitched else '  one'}  {what}")
        pool[name] = {
            "note": note,
            "octave": octave,
            "root_hz": root_hz,
            "cents": cents,
            "seconds": len(shaped) / POOL_RATE,
            "looped": looped,
            "pitched": pitched,
            "source": source,
            "path": path,
            "url": url(source, path),
            "licence": licence(source),
            "what": what,
            "native": False,
        }
    for name, root_hz, what, seconds, looped, pitched in NATIVE_POOL:
        pool[name] = pool_entry("self", None, root_hz, seconds, looped, pitched, what)
    manifest["pool"] = pool

    if args.measure_only:
        return
    write_credits(manifest)
    total = sum(os.path.getsize(os.path.join(OUT, kit, voice + ".wav"))
                for kit in KITS for voice in VOICES)
    total += sum(os.path.getsize(os.path.join(OUT, SAMPLES, name + ".wav")) for name in manifest["pool"])
    print(f"\ntotal {total / 1024 / 1024:.2f} MiB across {len(KITS) * len(VOICES)} drum voices "
          f"and {len(manifest['pool'])} sampler recordings")


if __name__ == "__main__":
    sys.exit(main())
