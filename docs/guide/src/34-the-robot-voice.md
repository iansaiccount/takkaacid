# The robot voice

![The robot voice in a track slot: the SOURCE key reading DEVICE beside the MOD door, the MIX and SHIFT dials, the third knob cell blank, and ON at the wall](img/robot-face.png)

`ROBOT` is the simplified 1970s robot-voice vocoder: a held synth chord talking in a mechanical, speech-like voice, with the
tuning fixed so its defaults are the whole sound. It is the fourteenth kind a slot can hold, appended after `VOCODER`, and it
is the same 16-band vocoder engine behind a much smaller face — no `RELEASE`, `RES` or `ATTACK` to set, and no second page.

If you have never used a vocoder, the idea is two signals. The **carrier** is the sound of the device the slot sits on — your
synth chord — and the **modulator** is what decides which frequencies of that chord are heard at every instant. The vocoder
splits both into bands and lets the modulator's moving spectrum shape the carrier's, so the chord takes on a voice's shape:
the pitch stays yours, the vowel comes from the modulator. `ROBOT` sets that up in the classic 70s way.

It is an **insert** effect, like `PUMP` and `VOCODER`: a vocoded signal *is* the carrier, not a copy beside it, so a track
slot has no `SEND`/`INSERT` toggle. The heading reads `TRACK ROBOT` with `ACID 1 (INSERT)` under it, the picker row reads
`ROBOT (INS)` once it is the slot's kind, and the slot's own send knob (`TRK1` or `TRK2`) is the insert's wet/dry mix as it
is for every inserted slot ([`25-the-effects`](25-the-effects.md)); `MIX` is the robot's own blend of the dry carrier inside
it. A `GLOBAL` slot has no channel to insert into, so a rack robot is a send return whose send knob is the level it comes back
at.

## The face

Two dials, the `SOURCE` key, the `MOD` door and `ON`:

| Control | What it does |
|---|---|
| `SOURCE` key | which modulator the robot listens to: `DEVICE` or `SAMPLE`. Each press cycles between them and the key prints the current source in its own word. `DEVICE` with no track picked is `SELF`, picked from the sidechain card's device list |
| `MIX` | the blend inside the robot: `0%` is the dry carrier through, `100%` the vocoded carrier alone, `90%` at launch |
| `SHIFT` | moves the analysis bands up or down by up to an octave, centred at no shift |
| `MOD` | the current source's door: `SAMPLE` opens the sample browser, `DEVICE` opens the sidechain card where `SELF` is the first row; the door is dark until the source has something behind it |
| `ON` | whether the robot runs at all; off is a bypass, not silence |

`SOURCE` is a **key**, not a dial: it sits beside the `MOD` door, and a press cycles `DEVICE ↔ SAMPLE`. A fresh robot launches
at `SOURCE` = `DEVICE` with no track picked — `SELF`, the robot listening to its own sound — `MIX` 90% and `SHIFT` centred,
so a held chord is audible at once with nothing to load and no track to choose.

## The fixed robot tuning

The band bank and envelope followers are the vocoder's ([`33-the-vocoder`](33-the-vocoder.md)): **16 log-spaced bands**, from
80 Hz to 8 kHz, built as second-order band-passes with a one-pole follower on each. What the robot fixes is the tuning that
makes the 70s voice, in place of the vocoder's three extra dials:

- the envelope follower's attack is about **8 ms** and its release about **25 ms** — fast enough to catch a consonant and gate
  between syllables rather than smoothing into a legato pad;
- the band-pass sharpness is a **Q of 6**, narrower than the vocoder's default, so each band rings and the result is nasal
  and mechanical rather than round.

Those three values are not controls on the robot: they are part of the kind, and the last two knob cells and the `1/2` page
key are absent. `SHIFT` moves the analysis bands' formants, and `MIX` blends the dry carrier back in, as on the vocoder.
`ON` off is a **bypass**: the engine writes exact silence and forgets its filters and envelopes, and the strip passes its own
dry sound at unity.

## Classic robot voice setup

1. **Put `ROBOT` in a track slot on the synth you want to talk** — the carrier. Open the mixer (`MIX` or `Shift+Tab`), click
   the `TRACK` slot heading to open the picker, and pick `ROBOT` (a track slot is first, not the rack's `GLOBAL` row). A
   bright saw or pulse patch on the `ACID` works well, because it has plenty of harmonics for the bands to shape.
2. **Hold the carrier:** hold a chord or a sustained note on that track. The carrier must sound continuously while the modulator moves; the
   robot shapes the carrier, so silence on the carrier is silence from the robot. Have the notes playing before you tune
   anything.
3. **Best: `SAMPLE` with a dry spoken phrase.** Click `SOURCE` until the key reads `SAMPLE`, click `MOD` to open the sample
   browser, and load a **dry spoken phrase** recording — a WAV, MP3, FLAC, OGG or M4A of someone talking without music or
   reverb behind it, with pauses between words. The whole file loops from first sample to last, always on while the slot is
   on, so the pauses become the gaps between the robot's syllables. `MIX` blends the dry carrier back in and `SHIFT` places
   the formants; no track needs to be keyed.
4. **Or `DEVICE` keyed to a voice-like track.** Click `SOURCE` until it reads `DEVICE`, click `MOD`, and pick another track
   from the `SIDECHAIN` card — one carrying speech-like or rhythmic phrasing, itself held or playing while the carrier
   sounds. The key is taken before the source track's mute, at both taps, as on the vocoder; a source that is playing but
   muted still modulates. `DEVICE` with no track picked is `SELF`.
5. **`SELF` is the fallback.** With nothing loaded and no track keyed, `DEVICE` listens to the carrier's own sound: the
   chord partially shapes itself into a metallic robot texture rather than talking. It needs nothing set up and is audible on
   a held chord at once, which is why it is the launch state; it is not a spoken robot voice.

## Learning and saving

The `SOURCE` key drives the slot's first knob, so `SOURCE`, `MIX` and `SHIFT` are learnable through the slot's existing
effect-knob targets — `KNOB 1`, `KNOB 2` and `KNOB 3` on a `TRACK FX` or `GLOBAL FX` row; `KNOB 4` through `KNOB 9` are
inert. `MUTATOR` is a new fifteenth kind appended after `ROBOT`. The shipped templates map the first three knob slots (`SOURCE`, `MIX` and `SHIFT`), and no new template row is needed.
`MOD` is a door, not a learnable control, like `SC` and the vocoder's `MOD`.

A `SAMPLE` robot's file already in the vocoder sample store is reused in place; a file from anywhere else is copied into the
store in the data directory beside a taken name, never overwriting. The slot's sample name is saved with the song and rack
exactly as a vocoder's is: the robot shares the
existing vocoder sample-name field, so `SAVE_VERSION` is unchanged and there is no new field. A saved name whose file has gone
opens with a silent modulator and a notice naming it, and `SOURCE=SAMPLE` with no file is a silent modulator, not an error —
the dry half of `MIX` still passes.

As for the vocoder, saving a session sweeps the shared store: files in `vocoder/` that no slot in the session names are removed, named files are kept and non-store files are left alone. The sweep reads only the session being saved — a song that is not open does not keep its samples.

## Elsewhere

- **The full vocoder** ([`33-the-vocoder`](33-the-vocoder.md)) — pages, `RELEASE`, `RES` and `ATTACK`, the band bank and the
  sample browser.
- **The effects band, the picker and routing** ([`25-the-effects`](25-the-effects.md)).
- **The mixer** ([`24-the-mixer`](24-the-mixer.md)).
