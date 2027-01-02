# Ear testing takka-acid

The test suite pins numbers: RMS, peak, brightness, envelope timing, filter stability, block-size
independence. It cannot tell you whether the thing sounds like acid. That judgement is the **Listen:**
line that appears at the end of most tasks in `plans/`, and it is yours to make. This file is how to make
it without waiting for the panel to be finished.

Two routes: play the app, or render the voice offline to WAVs and A/B them in any player.

## Route 1 — the app

```bash
cd rust
cargo run --release -p acid-app      # or ./target/release/takka-acid
```

The app opens on the full panel: the `takka-acid` wordmark, the transport row, the seven tone knobs, the step row with its
sixteen keys, the strip of devices above and the status line showing the audio device (`48000 Hz - Default Audio Device`).
Everything on that face is wired — a knob turns, a step takes a note, a cell picks a device — so the whole instrument is
playable here, not just a held note.

What you can judge here:

- the attack is a pluck, not a flat drone, and the tone darkens as the note falls away (the filter envelope closing)
- **STOP** is clean — no click, no stuck note — and **RUN** retriggers cleanly
- a knob sweep, live: turn `CUT OFF` while a pattern runs and listen for zipper noise or a step
- a demo from the card: all seventeen are full-rack arranged songs, and every row loads its whole rack, effects, patterns,
  timeline and automation as an unsaved `New song` from any face, including a drum machine and the `PolySampler`; the
  first seven keep their original line and fill as `A1`–`A8` and their original grooves as the Drums device's `A1`–`A8`
- the first run and `NEW`: a simple single-303 starter line named `New song`, not a demo rack
- a second device: the strip's `+` adds one, and the two play in time under one transport

What this route still cannot give you is a fixed, repeatable take to compare against another: that is Route 2.

## Route 2 — offline WAVs (the real ear test)

```bash
cd rust
cargo run --release -p acid-core --example earcheck
```

It prints one line per take and writes 16 files to `rust/earcheck/*.wav` (16-bit mono PCM, 48 kHz).
Those files come from the same `Engine::render` path the tests use, so what you hear is exactly what the
assertions measure. The directory is git-ignored — delete it whenever you like.

```text
01-default                  2.25 s  peak 0.18  rms 0.023   launch patch
02-cutoff-0.10              ...    very dark
...
```

Read the printed `peak` / `rms` next to what you hear: if a take sounds louder but measures quieter than
its neighbour, the filter is doing something you have not accounted for — that is worth a note.

## What each take is for

| File | Listen for | A failure sounds like |
|---|---|---|
| `01-default` | the launch patch as a whole: pluck, sweep down, resonant, musical | a flat drone, or a click at the start |
| `02-cutoff-0.10` | very dark, almost a thumb on a bass string | silence, or a thin buzz with no body |
| `03-cutoff-0.35` | the default: squelchy, darkens as it falls | no audible movement across the note |
| `04-cutoff-0.60` | the saw's edge appearing; still not harsh | a fizzy top end that outshines the fundamental |
| `05-cutoff-0.90` | wide open and buzzy, but *clean* | gritty at the top, doubling of pitch (aliasing) |
| `06-resonance-0.20` | soft, no peak; the reference against 07/08 | a whistle that shouldn't be there |
| `07-resonance-0.60` | the 303 "ow": a clear resonant peak riding the sweep | the peak sounding detached from the note |
| `08-resonance-0.95` | loud, whistling at the edge, and — importantly — **no crackle** | crackle, or a runaway tone that never decays |
| `09-envmod-0.0` | a static filter: the sweep is gone, the note is a shape | movement where there should be none |
| `10-envmod-1.0` | the classic "bwaap": full sweep on every note | a sweep so fast it is a click |
| `11-decay-short` | plucky; the tail is gone quickly | a tail that outlasts the file |
| `12-decay-long` | resonance ringing on after the amp has fallen | ringing that never stops, or a dead tail |
| `13-accent-alternating` | accents clearly louder *and* brighter than plain notes | accents only louder, or not distinguishable |
| `14-slide` | 55 Hz gliding up to 110 Hz on one breath, no retrigger | a re-attack, a level jump, or no glide |
| `15-square` | hollow, more harmonics than the saw | a square that sounds identical to the saw |
| `16-everything-max` | max resonance + env mod + decay + accent + cutoff: extreme, loud, still finite | clipping, crackle, or a runaway feedback tone |

## The demo songs, by ear

Seventeen demos load from the card, and **all seventeen are full-rack arranged songs** — several devices, sixteen one-bar
patterns per device, effects and mix, a full-length timeline, automation and clip envelopes — and every row loads its whole
rack and timeline as an unsaved `New song`, selecting the `SONG` playback source. The seven original rows keep their original
line and fill as their first 303's `A1`–`A8` and their original eight drum grooves as their Drums device's `A1`–`A8`, then
grow into complete songs: **Slow Acid** is a five-device, 128-bar song at 118 BPM in A minor over `Am9 | Fmaj7 | Dm9 | Em7`
(two 303s, JUNIOR `ROUND PAD`, CORGY `RHODES EP`, DRUMS `SLOW DRUMS` on the `909` kit; intro, groove, build, drop, breakdown,
build, drop, bridge, final build, final drop and outro; about four minutes twenty seconds). **Hard Techno Acid** is a
six-device, 128-bar song at 142 BPM in E Phrygian over `Em7 | Fmaj7 | Cmaj7 | Dm9` (two 303s, `909` `TECHNO DRUMS`, CEAZY
`FULL ORGAN`, JUNIOR `DARK CHOIR`, TEXZY `SUB BASS`; intro, chug, build, drop, huge breakdown/build, massive drop return,
groove/bridge, build, final drop and outro; about three minutes thirty-six seconds). **Blues** is a six-device, 96-bar song
at 92 BPM with swing 0.35 over a 12-bar blues in A (`A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7`): the original
square 303 lead, FM `HARMONICA` (`vrc2b` `Harmonica`), FM `GUITAR` (`vrc1a2` `Elec.Guit`), CORGY `FRETLESS` upright bass,
`Acoustic` `BLUES DRUMS` and CEAZY `SOFT ORGAN`; eight 12-bar choruses — intro, head, harmonica solo, guitar solo,
organ-feature breakdown, harp–guitar trade, final head and outro/turnaround — about four minutes ten seconds. **Rock** is a
six-device, 136-bar song at 126 BPM in E minor over verse `Em | G | C | D`, pre-chorus `Am | C | D | B7`, chorus `G | D | Em | C`
and solo/bridge `Am | Em | C | D`: the original square root/fifth 303 bass, FM `Elec.Guit` rhythm guitar, FM `Comp.Lead` lead
guitar, `Acoustic` `ROCK DRUMS`, JUNIOR `WARM ORGAN` and CORGY `SOLO PIANO`; intro, two verse/pre-chorus/chorus cycles, guitar
solo 16, bridge 8, final chorus and outro, about four minutes nineteen seconds. **Funk** is a six-device, 112-bar song at 104
BPM with swing 0.12 in E Dorian over `Em9 | A13 | Dmaj9 | B7#9`: the original ghost 303 line, CORGY `SLAP BASS`, `Acoustic`
`FUNK DRUMS`, CEAZY `CLAV KEYS`, CORGY `RHODES EP` and CORGY `BRASS STAB`; intro groove, verse, hook, percussion breakdown,
clav/synth solo, second verse, second hook, bridge/turnaround and final hook, about four minutes eighteen seconds. **Acid
Jazz** is a six-device, 112-bar song at 140 BPM on the `1/8T` triplet grid with shuffle zero over the 8-bar form
`Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9`: the original walking triplet 303, CORGY `SOLO PIANO`, `TENOR SAX`,
`FRETLESS`, `Acoustic` `JAZZ DRUMS` and `VIBES`; intro, head, sax solo, piano solo, second head, breakdown, trade, final head
and outro, about three minutes twelve seconds. **Fast Acid** is a six-device, 160-bar song at 152 BPM on the `1/32` grid with
shuffle zero over `Em9 | Cmaj7 | G6 | Dsus4`: the original saw 303, a second high square counter-303, `909` `FAST DRUMS`,
TEXZY `DIGI PLUCK` stabs, JUNIOR `PULSE PAD` and CEAZY `SOFT ORGAN`; intro, two grooves, three builds and drops, a 32-bar
layered final drop (bars 120–151) and outro, about four minutes thirteen seconds.

**Feeling Love** is a full-rack arranged song: five devices (acid bass, disco drums, string pad, glass arp and organ stab),
effects and mix, and a 160-bar (about five-minute) C-minor timeline with automation and clip envelopes at 126 BPM. **Stay**
is the second full-rack arranged song: five devices (funk bass, funky drums, clavinet, Rhodes and horn section), effects and
mix, and a 96-bar (about three minutes forty-two seconds) B Dorian funk/soul timeline with automation and clip envelopes at
104 BPM. **Bookem** is the third full-rack arranged song: five devices (a CHOPPER on the factory `dnb-174` break, deep sub
bass, an ambient pad, Rhodes chords and a lead), effects and mix, and a 160-bar (about three minutes forty-one seconds)
E-minor atmospheric drum and bass timeline with automation and clip envelopes at 174 BPM. **Tabla Trance** is the fourth
full-rack arranged song: six devices (CORGY `TABLA BAY`, `TABLA DAY`, `SITAR` and `TANPURA` presets, TEXZY sub bass and a
CHOPPER on the factory `indian-slope` break), effects and mix, and a 128-bar (about three minutes fifty-three seconds) D
Indian-fusion timeline with automation and clip envelopes at 132 BPM. **Italo Rave** is the fifth full-rack arranged song:
six devices (a 909 drum kit, CORGY `RAVE PIANO`, TEXZY `ITALO BASS`, JUNIOR `ITALO STRINGS`, CEAZY `RAVE ORGAN` and CEAZY
`ITALO LEAD`), effects and mix, and a 128-bar (about three minutes fifty-six seconds) A-minor early-90s Italo piano house
timeline with automation and clip envelopes at 130 BPM. **Canon in D** is the sixth full-rack arranged song: five devices
(CORGY `SOLO PIANO`, JUNIOR `VIOLINS`, CORGY `STRINGS`, TEXZY `HORNS` and SAMPLER `CELLO`), effects and mix, and a 64-bar
(about three minutes thirty-three seconds) D-major public-domain Pachelbel *Canon in D* arrangement with automation and clip
envelopes at 72 BPM. **Bristol Rain** is the seventh full-rack arranged song: five devices (a CHOPPER on the factory
`boom-bap-86` break, TEXZY `DARK BASS`, CORGY `TRIP KEYS`, JUNIOR `DARK STRINGS` and CEAZY `EERIE LEAD`), effects and mix,
and a 96-bar (about four minutes thirty-four seconds) D-minor trip-hop timeline with automation and clip envelopes at 84
BPM. **Velvet Soul** is the eighth full-rack arranged song: six devices (DRUMS `SOUL DRUMS` on the `Acoustic` kit, JUNIOR
`SOUL BASS`, CORGY `SOUL KEYS`, JUNIOR `SOUL STRINGS`, CEAZY `CLAVINET` and TEXZY `HORNS`), effects and mix, and a 96-bar
(about three minutes thirty-nine seconds) Eb-major smooth soul timeline with automation and clip envelopes at 105 BPM. **Made
to Love** is the ninth full-rack arranged song: six devices (DRUMS `MOTOWN DRUMS` on the `Acoustic` kit, JUNIOR `MOTOWN BASS`
on `PUNCH BASS`, CORGY `MOTOWN`, CEAZY `MOTOWN CLAV`, TEXZY `MOTOWN HORNS` and JUNIOR `MOTOWN STRINGS`), effects and mix, and
a 112-bar (about three minutes thirty-seven seconds) A-major upbeat Motown timeline with automation and clip envelopes at 124
BPM, more energetic than Velvet Soul.

**Xote da Lua** is a tenth full-rack arranged song: an 80-bar original acoustic forró song at 92 BPM with a B minor
half-time intro, a D major xote, an E major half-time bridge that lifts into baião, and a D major final xote resolving on D.
Seven devices: DRUMS `FORRO TRIO` on the new `Forro` kit (zabumba, bacalhau, triangle, pandeiro and ganzá), PolySampler
`BAIXO` (`BAIXO`), `VIOLAO` (`VIOLAO`), `VIOLINO` (`SOLO VIOLIN`), `SANFONA` (`SANFONA`), `CORO` (`CORO`) and `CAVAQUINHO`
(`CAVAQUINHO`), each with sixteen one-bar patterns on the `1/16` grid. The intro is a half-time feel written on the `1/16`
grid with every strike and note on the even steps — nylon guitar arpeggios, violin melody and wordless choir, no drums or
bass — and the drums and bass enter at bar 8 for the swung xote (`Swing` around 0.32), the zabumba keeping the forró
1-2-3-pause groove and the bass carrying the 3+3+2 baião syncopation. Timeline: 8-bar half-time intro, 16-bar xote verse, 8-bar chorus with choir, 8-bar interlude and breque
(bar 39 a two-beat stop), 8-bar half-time E-major bridge a tone up, 24-bar baião on straight sixteenths (`Swing` around
0.03) and an 8-bar final swung xote returning to D; reverb and synced 1/8 delay sends, warm EQ, strip compressor/chorus
inserts, automation sweeps and one clip envelope per device.

| Demo | Grid | Steps | Bars | BPM | Shuffle | Listen for |
|---|---|---|---|---|---|---|
| Slow Acid | `1/16` | 16 | 128 | 118 | 0.0 | the original line and fill in `A1`–`A8` under the same saw patch, now two 303s with `ACID ECHO` answering over JUNIOR `ROUND PAD` and CORGY `RHODES EP`; the `909` kick four to the floor, the long cutoff/resonance/envmod build, the breakdown/builds and the resolving `Am9` outro |
| Hard Techno Acid | `1/16` | 16 | 128 | 142 | 0.0 | the original chug with `ACID SCREAM` on top, CEAZY organ and JUNIOR pad, TEXZY sub bass; the huge breakdown 48–63 stripping to kick/sub/rim and a long snare roll while reverb/delay/chorus/filter sweeps climb, then the massive drop return at bar 64 with crash and layered drums |
| Blues | `1/16` | 16 | 96 | 92 | 0.35 | the shuffle: the whole band limps together, not against the line; the original square 303 lead, FM harmonica licks and a 12-bar harmonica solo, FM `Elec.Guit` comping and a guitar solo, upright bass, Acoustic kit and organ over the 12-bar `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7` |
| Rock | `1/16` | 16 | 136 | 126 | 0.0 | straight, no shuffle; the original square rock-bass line, FM `Elec.Guit` rhythm and `Comp.Lead` lead guitar, `Acoustic` drums, JUNIOR organ and CORGY piano through the intro–verse–pre-chorus–chorus–verse–pre-chorus–chorus–guitar-solo–bridge–final-chorus–outro arc resolving on Em |
| Funk | `1/16` | 16 | 112 | 104 | 0.12 | ghost notes and the kick around the beat; the original ghost 303 with `SLAP BASS`, clavinet, Rhodes and horn stabs over `Em9 | A13 | Dmaj9 | B7#9`, the percussion breakdown, clav/synth solo and conga/ghost fills, resolving on Em9 |
| Acid Jazz | `1/8T` | 12 | 112 | 140 | 0.0 | a walking line in threes over a ride on every quarter; the triplet grid *is* the swing, so the shuffle stays at zero; the original jam in `A1`–`A8`, piano, tenor sax, fretless walking bass, Acoustic brushes/ride and vibes over the 8-bar `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9`, with sax and piano solos |
| Fast Acid | `1/32` | 32 | 160 | 152 | 0.0 | sixteenth slides broken by thirty-second rolls on the `1/32` grid; the original saw line with `FAST COUNTER` answering, `909` hats/claps/kicks, TEXZY stabs, JUNIOR pad and CEAZY organ over `Em9 | Cmaj7 | G6 | Dsus4`, the dual-303 filter build and the 32-bar final drop with rolls and tom fills |
| Feeling Love | `1/16` | 16 | 160 | 126 | 0.0 | five-machine full-length disco arrangement: acid bass pulse, 909 four-on-the-floor, strings, glass arp and organ over Cm7-Fm7-Bb7-Eb; intro, verses, builds, choruses/drops, breakdowns, instrumental bridge, final build and resolving outro; the filter and sends swell through the 160-bar timeline |
| Stay | `1/16` | 16 | 96 | 104 | 0.0 | five-machine full-length funk/soul arrangement in B Dorian: Junior funk bass, Acoustic drums, clavinet, Rhodes and horn section over a Bm/E vamp; intro, verse, build, chorus, breakdown, build, peak chorus, bridge and resolving outro; every bar audible and no bar at the limiter ceiling |
| Bookem | `1/16` | 16 | 160 | 174 | 0.0 | five-machine full-length atmospheric drum and bass: CHOPPER on the factory `dnb-174` break, TEXZY sub bass, ambient pad, Rhodes and lead over Em9–Cmaj7–Am9–Bm7; intro, two grooves, three builds and drops, two breakdowns, bridge and resolving Em outro; every bar audible and no bar at the limiter ceiling |
| Tabla Trance | `1/16` | 16 | 128 | 132 | 0.0 | six-machine full-length Indian-fusion: CORGY `TABLA BAY`/`TABLA DAY`/`SITAR`/`TANPURA` presets, TEXZY sub bass and CHOPPER on the factory `indian-slope` break in D; intro, groove, three builds and choruses/drops, breakdown, half-time bridge and resolving D outro; every bar audible and no bar at the limiter ceiling |
| Italo Rave | `1/16` | 16 | 128 | 130 | 0.0 | six-machine full-length Italo piano house: 909 kit, CORGY `RAVE PIANO`, TEXZY `ITALO BASS`, JUNIOR `ITALO STRINGS`, CEAZY `RAVE ORGAN` and `ITALO LEAD` over Am–F–C–G; intro, groove, builds, drops with a piano breakdown, bridge and resolving A-minor outro; the piano stabs, offbeat bass, organ/strings swell and lead hook through the 128-bar timeline |
| Canon in D | `1/16` | 16 | 64 | 72 | 0.0 | five-machine full-length public-domain Pachelbel *Canon in D* arrangement: CORGY `SOLO PIANO`, JUNIOR `VIOLINS`, CORGY `STRINGS`, TEXZY `HORNS` and SAMPLER `CELLO` over D, A, Bm, F#m, G, D, G, A; intro, statement, counterpoint, climax and cadence resolving on D; ground bass, descending violin melody, piano broken chords and horn fanfares build through the 64-bar timeline |
| Bristol Rain | `1/16` | 16 | 96 | 84 | 0.0 | five-machine full-length trip hop: CHOPPER on the factory `boom-bap-86` break, TEXZY `DARK BASS`, CORGY `TRIP KEYS`, JUNIOR `DARK STRINGS` and CEAZY `EERIE LEAD` in D minor; intro, verses, choruses, breakdown, bridge/build and resolving outro; dusty chopped drums, dark sub, detuned keys and eerie flute lead over the 96-bar timeline |
| Velvet Soul | `1/16` | 16 | 96 | 105 | 0.0 | six-machine full-length smooth soul: DRUMS `SOUL DRUMS` on the `Acoustic` kit, JUNIOR `SOUL BASS`, CORGY `SOUL KEYS`, JUNIOR `SOUL STRINGS`, CEAZY `CLAVINET` and TEXZY `HORNS` over an Eb-major cycle; intro, verses, choruses, strings-feature breakdown, build, final chorus and resolving outro; laid-back kit, warm keys, clavinet and horn answers over the 96-bar timeline |
| Made to Love | `1/16` | 16 | 112 | 124 | 0.0 | six-machine full-length upbeat Motown: DRUMS `MOTOWN DRUMS` on the `Acoustic` kit with shaker, JUNIOR `MOTOWN BASS` on `PUNCH BASS`, CORGY `MOTOWN`, CEAZY `MOTOWN CLAV`, TEXZY `MOTOWN HORNS` and JUNIOR `MOTOWN STRINGS` over an A-major cycle; intro, verse, pre-chorus, choruses, horn break, build, final chorus and resolving A outro; driving boogie bass, bright piano/clavinet, horn stabs and string swells over the 112-bar timeline |
| Xote da Lua | `1/16` | 16 | 80 | 92 | 0.30 | seven-machine full-length acoustic forró: DRUMS `FORRO TRIO` on the new `Forro` kit (zabumba, bacalhau, triangle, pandeiro, ganzá), `BAIXO`, `VIOLAO`, `VIOLINO` on `SOLO VIOLIN`, `SANFONA`, `CORO` and `CAVAQUINHO` over Bm–G–D–A, D–Bm–G–A, E–C#m–A–B7 and back to D; half-time even-step intro with guitar/violin/choir, drums and bass entering for the swung xote with the zabumba's 1-2-3-pause groove and the bass's 3+3+2 baião syncopation, the bar-39 breque, half-time E-major bridge, straight-16th baião and final xote return to D; every bar audible and no bar at the limiter ceiling |

The triplet and thirty-second rows are the ones that show what a grid is for: twelve keys that are a bar of threes,
thirty-two that are a bar twice as finely divided. A bar is a bar at every one of them, so those demos keep time with the
fifteen above.

**One arranged WAV per song.** `cargo run --release -p acid-app --example earcheck-demos` writes seventeen files under
`rust/earcheck/demos/` — one `<demo>-song.wav` for each demo, 16-bit mono PCM at 48 kHz, each the song's whole timeline at its
own tempo (from Canon in D's 64 bars at 72 BPM to Feeling Love's, Bookem's and Fast Acid's 160 bars) — and prints each take's
peak, RMS and brightness with every bar's RMS and peak. The files are git-ignored; delete them whenever you like.

| File | What is in it | Judge |
|---|---|---|
| `slow-acid-song.wav` | Slow Acid's five-device arranged rack, timeline and automation through the mixer | the original line/fill and 909 groove under two 303s, pad and keys; the long filter build, breakdowns, drops and resolving Am9 outro; every bar audible, all five machines present and no bar at the limiter ceiling |
| `hard-techno-acid-song.wav` | Hard Techno Acid's six-device arranged rack, timeline and automation through the mixer | the chug and `ACID SCREAM` counterline, organ, pad and sub bass; the huge breakdown's riser and the massive bar-64 return with crash and layered drums; final drop tightens; every bar audible, all six machines present and no bar at the limiter ceiling |
| `blues-song.wav` | Blues's six-device arranged rack, timeline and automation through the mixer | the 0.35 shuffle across the whole band, FM harmonica and guitar, organ and upright bass; harmonica solo, guitar solo, organ-feature breakdown and harp–guitar trade; every bar audible, all six machines present and no bar at the limiter ceiling |
| `rock-song.wav` | Rock's six-device arranged rack, timeline and automation through the mixer | the conventional intro/verse/pre-chorus/chorus arc, FM rhythm and lead guitars, organ and piano; the 16-bar guitar solo, bridge and final chorus resolving on Em; every bar audible, all six machines present and no bar at the limiter ceiling |
| `funk-song.wav` | Funk's six-device arranged rack, timeline and automation through the mixer | the ghost-note 303 and slap bass, Acoustic kit, clavinet, Rhodes and horn stabs over `Em9 | A13 | Dmaj9 | B7#9`; percussion breakdown, clav/synth solo, conga fills and resolving Em9; every bar audible, all six machines present and no bar at the limiter ceiling |
| `acid-jazz-song.wav` | Acid Jazz's six-device arranged rack, timeline and automation through the mixer | the `1/8T` walking triplet 303, fretless bass, Acoustic ride/brushes, piano, tenor sax and vibes over the 8-bar changes; sax and piano solos, breakdown, trade and resolving Am9; every bar audible, all six machines present and no bar at the limiter ceiling |
| `fast-acid-song.wav` | Fast Acid's six-device arranged rack, timeline and automation through the mixer | the `1/32` original line and `FAST COUNTER`, `909` hats/claps/kicks, TEXZY stabs, JUNIOR pad and CEAZY organ over `Em9 | Cmaj7 | G6 | Dsus4`; the three builds, the 32-bar layered final drop and drop-end rolls; every bar audible, all six machines present and no bar at the limiter ceiling |
| `feeling-love-song.wav` | Feeling Love's five-device arranged rack, timeline and automation through the mixer | the intro, builds, choruses/drops, breakdowns, instrumental bridge, final build and resolving outro; every bar audible, all five machines present and no bar at the limiter ceiling |
| `stay-song.wav` | Stay's five-device arranged rack, timeline and automation through the mixer | the laid-back B Dorian groove, horn answers and builds, breakdowns, peak chorus and resolving outro; every bar audible, all five machines present and no bar at the limiter ceiling |
| `bookem-song.wav` | Bookem's five-device arranged rack, timeline and automation through the mixer | the intro, two grooves, builds, drops, breakdowns and resolving Em outro; every bar audible, all five machines present (including the `dnb-174` CHOPPER break) and no bar at the limiter ceiling |
| `tabla-trance-song.wav` | Tabla Trance's six-device arranged rack, timeline and automation through the mixer | the Indian-fusion groove, tabla rolls, sitar/tanpura beds, builds and choruses/drops, breakdown, half-time bridge and resolving D outro; every bar audible, all six machines present (including the `indian-slope` CHOPPER break) and no bar at the limiter ceiling |
| `italo-rave-song.wav` | Italo Rave's six-device arranged rack, timeline and automation through the mixer | the four-on-the-floor 909 kit, piano stabs and hook, offbeat bass, organ/strings and lead; intro, builds, drops, piano breakdown, bridge and resolving A-minor outro; every bar audible, all six machines present and no bar at the limiter ceiling |
| `canon-in-d-song.wav` | Canon in D's five-device arranged rack, timeline and automation through the mixer | the ground bass, descending violin melody and counterpoint, piano broken chords, horn fanfares and string swells; intro, statement, counterpoint, climax and cadence resolving on D; every bar audible, all five machines present and no bar at the limiter ceiling |
| `bristol-rain-song.wav` | Bristol Rain's five-device arranged rack, timeline and automation through the mixer | the dusty chopped `boom-bap-86` drums, dark sub bass, detuned keys, choir beds and eerie flute lead in D minor; intro, verses, choruses, breakdown, bridge/build and resolving outro; every bar audible, all five machines present and no bar at the limiter ceiling |
| `velvet-soul-song.wav` | Velvet Soul's six-device arranged rack, timeline and automation through the mixer | the laid-back `Acoustic` kit, warm bass, electric-piano chords, strings, clavinet and horn answers in Eb major; intro, verses, choruses, breakdown, build, final chorus and resolving outro; every bar audible, all six machines present and no bar at the limiter ceiling |
| `made-to-love-song.wav` | Made to Love's six-device arranged rack, timeline and automation through the mixer | the tight `Acoustic` kit with tambourine/shaker, driving `PUNCH BASS` boogie, bright piano comping/hook, clavinet, horn stabs and string swells in A major; intro, verse, pre-chorus, choruses, horn break, build, final chorus and resolving outro; every bar audible, all six machines present and no bar at the limiter ceiling |
| `xote-da-lua-song.wav` | Xote da Lua's seven-device arranged rack, timeline and automation through the mixer | the warm half-time guitar/violin/choir intro, drums and acoustic bass entering at bar 8, the swung xote with the zabumba's 1-2-3-pause groove and the bass's 3+3+2 baião syncopation, the bar-39 breque, the half-time E-major bridge, the straight-16th baião lift and the final swung xote returning to D; every bar audible, all seven machines present and no bar at the limiter ceiling |

All these takes come from one render path (`demo_render`), which `tests/demo_levels.rs` measures too: every bar of every
song's arrangement must be audible (`demo_render::AUDIBLE_RMS`) and every sample finite and strictly below the master limiter
ceiling (`acid_core::limiter::CEILING`), with the whole take not silent. The example prints the same per-bar RMS and peak and
warns on a quiet bar or a ceiling hit; its warnings are how to spot a mix that needs lowering before it becomes a failure.

## Two machines, and what one cannot show you

Everything above judges one voice. The rack holds up to eight devices in one window — the strip's `+` adds one, a click or
`Ctrl+1`..`Ctrl+8` picks which the panel shows, `F3` is that device's card — with one transport over all of them, one
shuffle each, and a mute that is a gain rather than a stop. Three things only a second device can reveal. Add one with `+`,
pick the `ACID` row, and press `RUN`.

- **Phase.** Add the second device while the transport is running. A device added while the rack is playing waits for the bar
  line and comes in with everyone at the top of the next bar, rather than starting on whatever step the rack happens to be on.
  What you want to hear is that it enters on the downbeat with the first device — no doubled attack halfway through the bar and
  no flam — and that both stay locked to the bar from then on.
- **Shuffle, per device.** Turn one device's `SHUFFLE` up and leave the other straight (the knob writes the device the
  panel is showing, so `Ctrl+1`/`Ctrl+2` is how you move between them). You should hear one machine lurching and the other
  not, *without* either of them drifting out of the bar. If the pair drifts apart, the tempo is being read twice instead of
  once from the rack.
- **Mute as a gain.** `M` at a cell's right end silences that device without stopping it — a 10 ms fade, which is too
  short to hear as a fade and long enough not to click. What to listen for is the *absence* of a click on the way out,
  and then that the muted device is still in time when you bring it back: unmute it a bar later and it should be playing
  the step you expect, not repeating the one it was muted on.


## The mixer: does it move the sound it must not?

Phase 10 put a console behind the rack — `MIX` on the switch row ([`docs/guide/src/24-the-mixer.md`](docs/guide/src/24-the-mixer.md)).
Most of what it does is measured (`tests/mixer.rs` compares samples, and `tests/persist.rs` pins the file), so what the ear is
for here is the one thing a test can only approximate: **a song nobody has touched must sound exactly as it did**, and a
send must sound like a room rather than a level.

Take one machine first, on a first run with a song you know.

1. **Nothing moved.** Play the demo, leave every send at zero, `PAN` centred and the master at unity, and listen to a bar.
   Then press `MIX` and listen to the same bar with the console in front of you. There is nothing to compare it against
   except memory, so do the comparison the other way round: **save the session, load an older build's copy of the same song,
   and confirm the level is the same**. What you are listening for on this build alone is the *absence* of a level change: a
   centred strip is unity in both channels, and a centred mix through a stereo device sounds as it did through a mono one.
2. **The fader and the knob are one level.** Press `MIX`, drag the strip's fader up and down, and leave it where it started.
   `MIX` again: the top band's `VOLUME` knob is at the number you left the fader on. Move it a little while you are there and
   press `MIX` — the fader followed. No fade-in on the first note after a fader move on a **stopped** 303, and a fader at the
   bottom is silence rather than very quiet.
3. **A pan is a place, not a level.** Hard-left the strip with the console up. On two speakers the machine should move, and its
   level on the left should be what it was; there is no dip at centre.

Then add a second machine (`+`, the `ACID` row) and put one of them in a room.

4. **The track reverb.** Open `ACID 2`'s `VERB` send, switch `TRACK REVERB`'s `ON` on, and sweep `SIZE` from left to right.
   At the left the machine is in a small tight room; at the right a long bright plate. Sweep `DAMP` at a big `SIZE` and the
   tail should darken without shortening. `PRE-DELAY` at the right-hand end should put the tail clearly behind the note — a
   slap rather than a room — and at the left it starts with the note. **Then switch `ON` off while the tail is ringing**: the
   tail must stop at once, with no click, and switch back on to nothing (no ghost of the old tail).
5. **`PRE` and `POST`.** With the send open and the reverb ringing, mute the strip: the dry sound *and* the feed stop, on
   either setting — the tail already in the room keeps ringing, which is what a muted strip means. Unmute, set `PRE`, and pull
   the **fader** to nothing instead: now the machine is silent and the room keeps being fed, so the tail you get is new.
   Set `POST` and pull the fader down again: the feed goes with it. That is the difference the pair makes, and it is the one
   the guide's sentence claims.
6. **The global reverb** does the same for both strips at once: open both `GLB` sends and you should hear one room with two
   machines in it, not two rooms. Muting a strip takes it out of that room (the mute takes the send) and leaves the tail.
7. **The mute and the fader do not click.** Pull a fader down with a machine sounding, and mute a strip mid-note. Both are
   ramps, not steps; a click here means the smoother was skipped.
8. **The master before the ceiling.** Pull the master fader right down and back up while the line plays. Nothing should ever
   clip, and the mix should not wobble from side to side as it gets loud — the limiter reads the louder channel and turns both
   down together.

What to write down: whether a default session sounds unchanged; whether any of the eight made a click; and whether `SIZE`
and `DAMP` sound like two controls or like one.
## What is true today but is not a bug

- **Everything is quiet, by design** — the voice is staged so a factory pattern measures about −17 dBFS RMS at `VOLUME` 1.0
  with `DRIVE` at 0 (`voice.rs`), which is quieter than a mastered record. Turn your system volume up rather than concluding the
  voice is weak, and note that the demos are full-rack songs mixed inside the limiter ceiling: every arranged bar is asserted
  audible and every sample strictly below `CEILING`, pinned by `tests/demo_levels.rs`.
- **High resonance thins the bass** — an uncompensated ladder loses passband gain as feedback rises
  (`DC gain ≈ 1/(1+k)`), which is why `08-resonance-0.95` measures *quieter* than `06-resonance-0.20`
  even though its peak is stronger. That is the real 303's behaviour too; a bass-boost compensation or a
  nonlinear ladder is in the Phase 12 backlog.

## Recording a verdict

The plan's phase gates ask for a listening note. Write one file per listening session, e.g.
`plans/notes/04-listening.md`:

```markdown
# Phase 04 listening — <date>

Takes heard: 01–16 (`cargo run --release -p acid-core --example earcheck`)

- Default patch: <what it sounds like, in your words>
- Sweep (02–05): <does the cutoff do what you expect? where does it start to fizz?>
- Resonance (06–08): <does the peak sing? any crackle at 0.95?>
- Envelope (09–12): <bwaap or thud? tail length sane?>
- Accent (13): <loud enough? bright enough?>
- Slide (14): <smooth? any click?>
- Square (15): <different enough from the saw?>
- Extremes (16): <anything that breaks up or explodes?>
- Verdict: <ship it / tune X / needs Y>

Numeric context: full suite N tests green, peak/RMS from the run above.
```

Then, if a take sounds wrong, the fix belongs in a **task**, not in a quiet edit: note it here, and either
add a task to `plans/04-filter-vca.md` (if it is this phase's business) or to
`plans/12-deferred-accuracy.md` under Backlog. Every numeric claim the suite makes should survive the fix —
if a change makes the sound better but a test fail, the test is telling you what else you changed.

## Coverage of the plan's Listen: lines

| Phase | Ear check | Status |
|---|---|---|
| 03 oscillator | saw vs square audibly different; tuning sweeps smoothly | covered by `15-square`, `04`–`05` |
| 04 filter/VCA | squelchy resonant bass that darkens as it decays | covered by `01`–`12` |
| 05 sequencer | loop is seamless at the wrap; accents land on the beat | the wrap is pinned by `crates/acid-core/tests/sequencer.rs` (`position_wraps_at_sixteen_and_stop_closes_the_gate`, `a_twelve_step_pattern_wraps_at_twelve`); accents by `13-accent-alternating`. Whether the seam is audible is judged by ear |
| 07 wiring | knob moves heard immediately, no zipper noise | built: the knobs drive the engine live through `param::Smooth`, and `tests/knob_live.rs` pins the panel. Zipper noise is judged by ear |
| 09 master | drive dirties it without crackle; limiter inaudible | the stages are pinned by `crates/acid-core/tests/drive.rs` and `tests/limiter.rs`, including `the_engine_never_leaves_the_ceiling_with_drive_at_maximum`; `16-everything-max` is the take for the sound. Crackle and inaudibility are judged by ear |
| 10 MIDI | keyboard plays the voice at the right pitch | built: `--midi-map` prints what the app makes of every note number, and `tests/learn_live.rs` pins the learn path |
| 11 release | ten-point release checklist in `plans/phase 1/11-polish.md` | covered by the panel's live tests, which are the checklist's items |

When a phase adds a Voice/Engine parameter, add a take for it in `takes()` — one entry, a hint, and a
`with_knobs(...)` call — so the ear check keeps pace with the tests.

## The effects: does the mix move only when I ask it to?

Phase 11 added an EQ on every strip and on the master, a delay on every strip and on the master, and two more sends. Judge it
in this order, because each check assumes the one above it.

1. **A default session sounds exactly as it did.** Load a song written before this round, or a fresh one, and play it. Nothing
   about the level, the tone or the tails may have moved: every EQ band is at its centre, which is a bypass, and both delays
   are off. If you can hear a difference, that is the round's bug, not a matter of taste.
2. **A strip's shelf is the strip's.** Open `MIX`, drag the `EQ` column's track row `LOW` to the top, then `HIGH`. The bottom
   should thicken and then the top should lift, and `VERB` should carry the change too — open the strip's reverb send and the
   room should be fed what you shaped, not what the machine made.
3. **Look for the zipper.** Sweep `LOW` from the centre to the top slowly, then quickly. There must be no stepping, no
   crackle: the band's gain slides rather than jumps. Then click the track `ON` off and on again: off is unfiltered, at once.
4. **The master's EQ reaches the rooms.** Put one strip's `VERB` send at three quarters and its `PRE` on, pull the strip's
   **fader** to nothing, and sweep the `GLOBAL EQ` `LOW`. The tail of the room must move under your hand — if only the strips
   moved, the master's EQ is in the wrong place. (The fader, not the mute: a muted strip feeds nothing at all now.)
5. **One repeat.** Turn a strip's `DLY` send up and its delay `ON`, `FDBK` low, `TIME` at `1/8`, and play one note. One repeat,
   at the division, no click at the start of it.
6. **A throw.** Raise `FDBK` to about three quarters and `TONE` to taste, then hit one accented note. Five or six repeats should
   ring, each darker than the last, and then it should die. It must not run away — the knob stops before it can.
7. **Turn the tempo while it rings.** With a throw ringing, move the tempo a few BPM. The tail should bend — a small wobble in
   pitch — and never click.
8. **`FREE` keeps the knob.** With `TIME` on `1/4`, click `FREE` and then `SYNC` again. The knob must not jump: it keeps the
   position it had in both modes.
9. **`PING` alternates.** Hold a throw with `PING` on: the first repeat is on one side and the next on the other.
10. **The pair governs every send.** With a delay throw ringing and `PRE` lit, pull the strip's fader to nothing: the dry goes
    silent and the repeats must still arrive — that is what a send before the fader is for. Now press `MUTE`: everything stops
    being fed, the reverb's and the delay's, because a muted strip is a strip nobody hears. Flip to `POST` and repeat: the
    echoes now follow the fader down. Check the rack's `GLB` and `GDL` the same way — all four sends move together.
11. **`ON` off fades.** Switch a ringing delay off. It fades over a moment rather than chopping, and switching it back on does
    not replay what it was holding.
12. **The two delay `ON`s are two delays.** `TRACK DELAY` off leaves the rack's delay ringing, and the reverse.
13. **Eco.** In the settings card, turn `ECO` on. The stream reopens — a moment of silence — and after it every effect sounds
    the same except that the synced `TIME` knob has fewer divisions and no `1/2`. Turn `1/2` loose on a full console at 40 BPM
    first, then confirm eco does not offer it.
14. **A saved band comes back.** Set a strip's EQ and delay, save, quit, open the song. Every knob returns where you left it,
    and a song written before this round opens flat and off.

## The picker: six characters, and a slot each

Phase 12 made an effect a **slot** — two per strip, two for the rack, each chosen from six — and added `CHORUS`, `DRIVE`, `PHASER`
and `CRUSH`. The numbers are pinned (`tests/chorus.rs`, `drive.rs`/`shaper.rs`, `phaser.rs`, `crush.rs`, and `tests/persist.rs`);
what follows is what only a pair of ears can settle.

1. **A song written before the picker sounds exactly as it did.** Load one in the old format — its slot 1 opens on `REVERB` and its
   slot 2 on `DELAY`, at the settings it had, with its four sends where they were. Play a bar and compare against the same song saved
   by the older build. Nothing may move: not the level, not the tails, not the pan. If it does, that is the round's bug.
2. **A fresh session is still one room and one echo.** Nothing at launch may differ from the last build: `TRACK REVERB` over
   `GLOBAL REVERB`, `TRACK DELAY` over `GLOBAL DELAY`, every send shut.
3. **The picker in use.** Press `MIX` (or `Tab`), click the `TRACK` heading of slot 1 — `TRACK REVERB` — and the card opens with
   `REVERB` lit. Pick `CHORUS`: the card closes, the heading now reads `TRACK CHORUS`, and the three captions become `RATE`,
   `DEPTH`, `TONE`. **The knobs did not move** — they are where the room left them, so the chorus starts at the room's positions.
   Open the card again, pick `REVERB`: the positions are still the ones you left.
4. **The tail is cut, on purpose.** Raise `TRK2` so the delay is ringing, then switch slot 2 to `CRUSH` while it rings. The repeats
   stop on the block the card closes — no fade, no ghost. That is the one deliberate cut this console makes; if it *fades*, the cut
   is not happening and something is holding the old engine.
5. **`CHORUS`.** On headphones the two sides must differ — one machine that sounds like two. `DEPTH` at zero is a fixed, very short
   delay: the shimmer stops and a hollow comb remains. `RATE` at the top of its travel is a fast shimmer; at the bottom it is a slow
   drift. `TONE` down takes the fizz off without changing the movement.
6. **`DRIVE`.** It is a parallel bus, so the clean transient stays under it — that is the design, not a bug. Push `DRIVE` up: the
   sound thickens and stays about as loud (the return is normalised). `BIAS` is the interesting one: at zero it is a grinder (odd
   harmonics); turned up it becomes a valve (the evens arrive). `TONE` takes the fizz off without changing how hard it bites.
7. **`PHASER`.** A slow sweep at half `DEPTH` should swoosh — notches travelling across the note. `DEPTH` at zero freezes them: a
   static comb, no movement. `FDBK` up sharpens the notches until it nearly whistles; it must never take off or ring forever.
8. **`CRUSH`.** `BITS` at the bottom is a four-bit sampler's shout; at the top it is clean. `RATE` holds each sample longer and
   longer — the sample rate coming down to meet the music — and that is what a delay's feedback loves to chew on. `TONE` decides
   whether that is a texture or a hiss. It is the one effect that is a defect by design; judge it as grit, not as fidelity.
9. **`Tab`.** With no card up, `Tab` swaps the console in and out, exactly as `MIX` does. With a card up it does nothing — the card
   owns the key — and the face behind must not change. Hold `Tab` down: the face must not strobe, because the key does not repeat.
10. **One card at a time.** `Escape` with the picker up closes the picker and `Escape` again gives up the console; a new card puts
    the picker away, and the picker puts a card away. Two cards standing at once is a bug the modal sweep should have caught.


## The inserts: does a slot in the channel sound like a slot in the channel?

Phase 13 gave a slot a **routing**: `SEND`, which is what every slot was, or `INSERT`, which puts it in the channel after the EQ and
before the mute. The channel order is pinned by `tests/mixer.rs` (`the_insert_sits_after_the_eq`, `an_inserted_slot_replaces_the_dry_after_the_fader`,
`the_mute_takes_an_insert`), and so is the mono fold and the flip's crossfade; what follows is what only ears settle.

1. **Nothing moved at launch.** A fresh session, and a song written before this round, open with every slot `SEND`: the same room and
   echo, the same sends, the same sound. If anything is different, the byte's default is wrong, not a matter of taste.
2. **An inserted `DRIVE` is the channel.** Open `TRACK REVERB`'s card, switch its routing to `INSERT`, and pick `DRIVE`. Put its knob
   (the send cell `TRK1`) at the right and play. The dirt should now be the strip: there is no clean sound underneath it any more —
   that is exactly what a send could not do. A `DRIVE` **sent** at the same knob setting has the clean transient over the dirt; the
   two are different sounds, and that difference is the round.
3. **The fader rides it.** With that `DRIVE` inserted, pull the fader down. The whole sound goes, and at the bottom it is **silence** —
   not the dry, and not a whisper of the effect. Now set the pair to `PRE` and pull the fader down again: the inserted slot is still
   silent (the insert is before the fader, so nothing reaches the master through it), but a *sent* effect would still sound. That
   contrast is why the round exists.
4. **Mix at the left is the dry.** Turn `TRK1` (now the insert's mix) all the way left. The strip should be exactly what it was before
   you chose the effect — not quieter, not coloured. Sweep it right and the effect arrives as the dry leaves.
5. **`ON` off is a bypass.** With the inserted `DRIVE` at a mix of 1, click its `ON` off. The strip must be **the strip**, at full
   level — never silence, never a dip. Clicking back on restores the dirt.
6. **A `CHORUS` inserted is not wide.** On headphones, insert a `CHORUS` and listen: both ears get the same thing, because the return
   is folded to mono. Send the same chorus instead and it opens out. That is the cost stated in the guide, and it is why the width
   belongs to sends.
7. **A flip keeps the tail.** Send a delay (`TRK2`, `FDBK` about two thirds) and let it ring. With the repeats still arriving, open
   slot 2's card and switch it to `INSERT`. The repeats must **carry on** — they move into the channel at the insert's mix instead
   of being cut — and there must be no click at the seam and no doubling while it moves. (A *kind* change still cuts; that is the one
   deliberate cut.)
8. **Two inserts are a chain.** Insert a `DRIVE` in slot 1 and a `CRUSH` in slot 2, both at a mix of 1, then swap them. The two are
   not the same sound: the signal order is the band's, left to right, as printed.
9. **The rack cannot insert.** Open a `GLOBAL` row's card: there is no routing key at all, only the kinds. A rack slot is a send and
   nothing else.
10. **A saved routing comes back.** Insert a slot, save, quit and reopen. The heading reads `ACID 1 (INSERT)`, the key is lit, and the
    sound is where you left it. A song written before this round opens sending.
## The compressor: does a ducker duck, and only when it should?

Phase 14 added a seventh kind, `COMPRESSOR` — `THRESH`, `RATIO`, `RELEASE`, the `FAST`/`SLOW` attack key — and gave it one extra:
`SC` opens a card that picks **which track the detector listens to**. `SELF` (the key dark) is its own sound; any other row makes it a
ducker. The threshold curve, the one-block key delay and the fallback to `SELF` when a keying track is removed are pinned by
`acid-core/tests/compressor.rs` and `tests/mixer.rs` (`a_keyed_compressor_ducks_when_the_key_plays`, `the_key_follows_its_sources_fader`,
`the_key_stops_with_its_sources_mute`, `a_removed_source_falls_back_to_the_compressor_itself`); what follows is what only ears settle.

1. **A fresh slot is an ordinary compressor.** Put `COMPRESSOR` in a track's slot, leave `SC` dark, and play that track. With `THRESH`
   near the right and `RATIO` past half, the sound should go flat and stay put — squashed, not distorted. `FAST` should catch the
   front of each note; `SLOW` should let the attack through and then clamp the body. If the two attacks sound the same, the 5 and 35 ms
   are not reaching the detector.
2. **`RELEASE` is a time, not a level.** From a gripped setting, sweep `RELEASE` right while the track plays a repetitive line. The
   sound should *breathe* out at the bottom of each note, slower and slower, without changing how hard it clamps at the top.
3. **The key is what ducks.** With the track playing a held note, open `SC` and pick another track; press that other track's pad (or
   let its pattern run). The first track should **duck** — audibly, in time with the key, and to nothing at all at a high `RATIO`.
   Dark the key again and the ducking must stop, with the slot back to listening to itself.
4. **The key follows its fader, and dies with its mute.** With the ducker working, pull the **key** track's fader down: the ducking
   should ease off as the key gets quieter, and at the bottom there should be none. Now `MUTE` the key track instead: the ducking must
   go **at once** — a muted track is nothing, and it cannot be the loudest thing in a detector.
5. **The key is a track, not a slot.** Key one track by another, then **drag the keying track to a different position** in the strip.
   The ducking must be unchanged: the source is a machine's number, not its place in the rack.
6. **Removing the key puts the light out.** With the ducker working, remove the keying track from its card. The `SC` key must go
   **out** and the slot must fall back to its own sound on the same block — no silent strip that a hidden setting is holding down.
7. **A key is one block old.** Two tracks, one ducking the other, both playing the same bar. The ducking should sit *inside* the beat
   where you put it — one audio buffer is around ten milliseconds, a transient's worth of smear and not a groove's.
8. **It works sent and inserted.** Set the ducker's slot to `SEND` with `TRK1` up: the compressed sound sits beside the channel and
   the knob decides how much comes back. Switch the same slot to `INSERT`: the strip itself is ducked, and the knob is the wet/dry
   mix. Both should duck; the difference is where the compressed sound lands.
9. **A key is kept across a kind change.** Key a slot, pick `REVERB` in it, listen (a room, no ducking), then pick `COMPRESSOR` again:
   the same track is still the key and the `SC` light comes back with it. The knobs keep their positions too — that is the same rule
   every kind change has.
10. **The card fits, and answers once.** At 0.65× — the smallest face the panel draws — `SC`, the card's rows and `CLOSE` must all be
    reachable, and the two title lines must not run into `SELF`. Picking a row must close the card, and `Escape` must give the card up
    before the console.
11. **A saved key comes back.** Key a slot by another track, save, quit and reopen. The `SC` key is lit, the tip names the same track,
    and the sound ducks where it did. A session saved before this round opens with every slot on `SELF`, which is what it was.
12. **The tap is yours to choose.** With the ducker working, open `SC` and click **`PRE`** — the dark half of the pair beside `CLOSE`, which
    stays lit after the click because a tap is a mode. Now pull the **key** track's fader all the way down: the ducking must **stay**, in
    time with a key you can no longer hear. Click `POST` again and the ducking must go with the fader, as it did in 4. Muting the key must
    still stop the duck either way — `PRE` is before the fader, never before the mute. Save and reopen on `PRE`: the key comes back
    pre-fader, and the row's tip says so.
## The sampler: is a recording played, or just triggered?

Phase 15 added the third kind, `SAMPLER`: sixteen factory patches over twenty-nine CC0 recordings, the 303's tone section in front of
them, ten voices and two routable LFOs. The machine's own numbers are pinned by `acid-core/tests/sampler.rs` (a key plays the zone its
range covers, ten voices steal the quietest, a release returns the pool, a slide glides the ratio, both LFOs reach their
destinations), the data by `tests/sampler_patches.rs` (sixteen gapless maps, every root measured against its own file, the pool's
budget, a loop's seam) and the face by `tests/sampler_live.rs`. What only ears settle:

1. **Is it in tune across the keyboard?** Pick `MARIMBA SOFT` and play a chromatic run from the bottom of the range to the top. No step
   should jump an octave or land a semitone out where the next zone takes over — a wrong root is exactly that, and it is the one
   mistake this data could hide from every other test. The same run on `RHODES GLASS`, `STRING BED` and `FLUTE SOLO` covers two- and
   three-zone maps.
2. **Does a pad loop without a click?** `ORGAN PAD`, `STRING BED`, `FLUTE SOLO` and `GLASS WASH` are looped: hold a chord for thirty
   seconds and listen at the wrap, twice a file. A tick or a dip once per loop is the seam; a slow beating is the recording's own pitch
   drifting from its root, which is a different finding.
3. **Is the tone section the 303's?** Play the same patch with `CUT OFF` at the bottom and at the top, then `RESONANCE` up and `ENV
   MOD` up: the sound must close, ring and *bwaap* like a 303 with a recording in it — a closed filter must not merely quieten it.
4. **Does a slide slide?** Write a two-step line with `SLIDE` on the second step on `KOTO PLUCK` or `BASS FINGER`. The pitch must bend
   from one note to the next rather than jump — the tape, not a second sample.
5. **Is it polyphonic, and does it steal where you cannot hear it?** Hold a ten-note chord from a controller, then an eleventh. The
   eleventh must take the quietest voice: nothing you are still holding should vanish, and the oldest of ten sustained notes is the
   first to go.
6. **Do the LFOs go where they say?** `AMP` at full depth must tremble; `CUTOFF` must open and close the filter, not the level; `PITCH`
   must bend ±12 semitones without a click at the turn; `PAN` must move the voice across the image and nothing else. `SINE`, `TRI`,
   `SQR` and `SAW` must sound like four different motions at the same depth.
7. **`ZONE` reads, and answers a hole.** On a factory patch turn `ZONE`: it steps between the patch's zones and nothing audible happens,
   because every factory map covers the whole keyboard. A patch with a gap in its map is where it earns its keep — a key in the gap
   plays the zone the knob names rather than nothing.
8. **A patch is a sound.** Pick each of the sixteen in turn on one held chord: the six dials must move to that patch's launch, `VOLUME`
   and both LFOs must stay where you left them, and no patch should be silent. `SAMPLER INIT` is what a fresh device arrives on.
9. **Two machines, one bar.** A `SAMPLER` on `BASS FINGER` under a 303 line: the sampler must sit in the mix as a machine, at its own
   fader and pan, and the line must keep its place.
10. **The performance row is the 303's, in the 303's place.** Select the sampler, then the 303, and put your finger on `SHUFFLE`
    without looking: it must be the same screen position on both faces, and so must `OCT -`, `CLEAR`, `RANDOM` and the two dials. On
    the sampler, `OCT +` must transpose the sampler's line an octave (audibly, on the next step), `RANDOM` must roll it, and turning
    `SHUFFLE` must swing it — the same behaviour, from the same cell, as the acid's.

## The LFO retrigger: does the sweep restart on the step you asked for?

The LFO row has a fifth control per LFO: a detent `RETRIG` dial, `OFF` at the bottom and 1 to 64 clock steps above it. Free-running
LFOs are checked by the sampler's own tests and the sweep in the section above. What only ears and a transport settle:

1. **Four steps, heard as four.** Choose `AMP` or `PAN` at full depth on a slow, obvious shape, write a held note, and set `RETRIG`
   to 4. The LFO must reset on step 1 and again on steps 5, 9 and 13 — the same point in the sweep on every fourth step, not a
   slowly drifting phase. `RETRIG 1` resets every step, while `RETRIG OFF` lets the sweep drift across the bar.
2. **A count longer than the pattern survives the bar line.** Keep `RETRIG` at 20 on a 16-step pattern and switch patterns at the
   bar line. The sweep must not restart at the switch; it must reset five steps into the second pattern. A second pattern switch
   before the count completes still leaves the original countdown alone.
3. **Reverse counts clock steps.** With `REVERSE` on, `RETRIG 4` must still reset every four playback steps, so the reset lands on
   the fourth step of the sweep through the pattern rather than shifting with the pattern's reading direction.
4. **Pause and resume.** Pausing delivers no clock steps; a start or resume arms the first reset again, so a retriggered LFO
   restarts on the first resumed step rather than continuing the phase it held. `RETRIG OFF` simply keeps running.


## Expanded LFO destinations: do the new routes sound?

Phase 23 added `RESO`, `ENV MOD`, `DECAY` and LFO 1's `LFO 2` rate route to the destination key. The machine's numbers are pinned by
`acid-core/tests/sampler.rs` (resonance, env-mod and decay sweep the voice, LFO 1 moves LFO 2's rate, and LFO 2 cannot route to
itself) and `acid-core/tests/poly_sampler.rs`; what only ears settle:

1. **Resonance sweeps the peak.** On a held `SAMPLER INIT` note with `CUT OFF` around noon, put an LFO at full depth on `RESO` and a
   slow `RATE`: the filter's whistle should travel as the knob would, without the level pumping like `AMP`. With the LFO flat the peak must
   sit still.
2. **Env-mod sweeps the filter envelope.** Put the LFO on `ENV MOD` at full depth while `ENV MOD` sits mid-travel: the attack and body
   should open and close, brighter and duller on each sweep, while the note's late level stays put. `AMP` is not this movement.
3. **Decay swings the tail.** Hold a note with a long `DECAY` and put the LFO on `DECAY` at full depth: the tail must lengthen and shorten
   with the sweep rather than merely change level at the attack. At depth zero the tail must settle exactly as it did before.
4. **LFO 1 moves LFO 2's rate.** Set LFO 2 to `PAN` or `AMP` at a slow rate and full depth, then set LFO 1 to `LFO 2`. With LFO 1's
   `DEPTH` up, LFO 2's motion must speed up and slow down with LFO 1's value and return to its own `RATE` when LFO 1's value passes zero;
   turning LFO 1's `DEPTH` to zero leaves LFO 2 at its own rate. LFO 2's destination key must never offer `LFO 2`.

## The PolySampler and note lengths: does a roll play what it draws?

Phase 21 added the piano roll and `POLYSAMPLER`, plus whole-cell step lengths on the mono sampler. The player is pinned by
`acid-core/tests/poly_sampler.rs`, the pattern table by `acid-core/tests/pattern.rs`, and the roll by
`acid-app/tests/poly_sampler_live.rs`; what only ears settle:

- **A chord.** Add a `POLYSAMPLER`, open `ROLL`, and click three notes on different pitch rows in the same column. Play the
  bar: all three must sound together, not one after another, and a fourth note on a later column must join them while the
  chord is still holding.
- **A long note over rests.** Give a note a length of four cells with rests under it. It must hold through the rests and stop
  at its fourth cell — no re-attack in the gap, and no tail running into the next bar.
- **A short note is cut by the next.** Put a length-1 note beside another that starts on the next cell: the first must end
  as the next begins rather than ringing under it.
- **Same-pitch overlap.** Put two notes on the same pitch whose columns overlap. Both must sound; releasing the first at its
  own length must leave the second sounding until its own end, with no cut or re-attack of the second.
- **Mono length holding through a rest.** On a `SAMPLER`, drag a lit step sideways to make a three-cell note with rests after
  it: it must hold through those rests and stop at its length. A new sounding step before that end cuts it, as it always did.

## Your own samples: does a file you brought in sound like itself?

Phase 16 lets a WAV of yours become a patch. The machine's numbers are pinned — `tests/pitch.rs` measures every pool
recording to its pitch class, `tests/patch_library.rs` imports, appends, re-lays the map and survives a missing file,
`tests/mixer.rs` makes a picked patch audible on its block — and `tests/sampler.rs` proves the map has no gaps. What only
ears settle:

11. **Is your file in tune with itself across the keyboard?** Import one held note, play it at its own pitch and an octave
    up. If the octave is right and the original is right, the root is right. The one failure the suite cannot see is an
    **octave**: a file whose fundamental is above about 3 kHz is measured a twelfth low, and the notice will name the note
    it took. If that note is not the one you played, that is the reason, not a bug in the map.
12. **Does a pad of yours sustain, and a pluck die?** Import a held note: hold a chord for thirty seconds and listen at the
    loop's wrap twice — a tick once per loop is the seam, and the same test as the factory pads. Import a pluck or a kick:
    it must play out and fade, never loop, and never click at the trim.
13. **Does the map split where you would put the split?** Import the same instrument at two notes an octave apart and play
    up through the boundary. It must change files where the two notes are equally far away — halfway in **pitch**, not
    halfway in hertz — and no key between them may be silent or play the wrong file twice.
14. **Does an MP3 of yours sound like the WAV of it?** Import the same held note twice, once as a WAV and once as an MP3.
    Play each and listen for the first fifty milliseconds: an MP3 carries about that much encoder delay at its head, and the
    import's attack trim is what removes it, so a file that opens on a click of silence is that trim failing rather than the
    encoder. Then hold a chord past the file's end: a compressed pad must loop exactly as its WAV does, because by the time
    the machine sees it the file *is* a WAV.
15. **Does a loop point you moved still not click?** Import a held note, open your patch's edit card with the pencil on its row, select the zone, and move the loop start
    or loop end with a drag, `-`/`+` or `SNAP` to a point the import did not choose. Hold a chord across the wrap twice:
    the seam is a 10 ms crossfade at the wrap wherever the loop now is — unless its start is the file's very first sample,
    which has nothing before it to blend into — so a tick once per cycle is the failure.
16. **Can the attack and room tone come back?** Import a recording with a slow attack or some room tone in front of it,
    then in the edit card drag `start` back to the left of where the import put it. The whole recording is kept in the file, so the attack
    and the room tone are still there to recover; silence or a click at the new start is the failure.
17. **Does a shortened end or a toggled loop tick?** In the edit card drag `end` in to cut a held or plucked file early, and toggle `LOOP`
    off on a held pad: the last 10 ms fades to zero at playback, so the note must stop cleanly rather than step.
18. **Does a range override really move the split?** On a two-zone patch of yours, open the edit card and move the lower
    zone's `RANGE` high edge (or the upper zone's low edge) a few keys: keys on the moved boundary must change which zone
    plays, no key may go silent or play two zones, `AUTO` must put that one edge back to halfway in pitch while the other
    edge's override stays, and the first zone's low 0 and the last zone's high 127 must refuse to move.
19. **Does a renamed patch still play under its new name?** Rename a patch of yours in the edit card and press Enter, then
    press `SAVE`: the card, the patch list and every device that was playing it must keep sounding without a re-pick, and a
    name already taken must land as `(2)`. Before `SAVE` the folder stays at the old name; a song file that stored the old
    name needs the patch re-picked and the song saved again.
20. **Does an unsaved edit sound, and does CANCEL take it back?** Open a patch of yours in the edit card and move `ROOT` or
    `LEVEL` — do not press `SAVE`. Play the computer keyboard and hold `PREVIEW` on a typed `NOTE` (or hold Enter): both
    must sound the edited root or level while held and stop on release. Press `CANCEL`: the keyboard and `PREVIEW` must
    sound the saved patch again, and a zone added with `+ ADD A ZONE` while drafting must be gone from the folder.
21. **Does a song bring back which machines were muted?** With two machines, mute one and save the song; load it back (or
    restart): the muted machine must be silent and the other audible. Load a rack instead and every machine must return
    unmuted — rack recall deliberately forgets mutes.
22. **Can you pick the sustain loop and type its time?** On a looped zone of yours, click `SUS START` or `SUS END`: that
    key must light and `TIME` must show its seconds. Type a new value and press Enter — the wave line and the sound must
    move that sustain edge only, leaving start and end where they were; a one-shot zone ignores the sustain keys until
    `LOOP` is on, and non-numeric `TIME` text must show a notice without moving anything. Move `SUS END` past the playback
    end to the end of the sample: the loop must keep sounding to the file end rather than being clamped between start and end.
23. **Does MASH keep the sample sounding?** On a zone of yours, press `MASH` in the edit card a few times: each roll must set
    a valid start, end and sustain loop inside the recording, with playback starting in the first half and at least a quarter
    of the sample long, and the loop — when it is on — starting in the first half and at least an eighth long; play the note
    each time and it must sound from the body rather than just the decay, and a click on `SAVE` keeps the rolled trim.


## MIDI effects: do the notes change, not the sound?

Phase 24 added `MIDI DELAY`, `CHORD` and `ARPEGGIATOR` to pitched tracks' two track slots. The numbers are pinned by
`acid-core/tests/midi_fx.rs`, `engine_midi_fx.rs`, `sampler.rs`, `poly_sampler.rs` and `acid-app/tests/renderer.rs`; what only
ears settle:

1. **MIDI delay echoes notes, not sound.** On a 303 or sampler track put `MIDI DELAY` in slot 1 with `TIME` at `1/16` and `FDBK` high,
   and play a short note. You should hear the dry note, then quieter echoes at the division, each the same pitch and lasting `GATE ×
   TIME`; turning `FDBK` to zero leaves only the dry note, and a held live key echoes before you let go. Bypassing the slot or
   stopping must leave no stuck note and no late echo.
2. **Chord shapes and strum.** Put `CHORD` in slot 1 and play one note: cycle `TYPE` through `5TH`, `MAJ`, `MIN`, `SUS`, `7TH`,
   `MIN7` and hear the chord change; `SPREAD` lifts the top voices (`OPEN`, `WIDE`; the two coincide on `5TH`), `STRUM` rolls the
   notes in from low to high (`UP`) or high to low (`DOWN`), and releasing the key releases the whole chord even mid-strum.
3. **Arpeggiator order, octaves and hold.** Put `ARPEGGIATOR` in slot 1 and hold a three-note chord: the arp should tick in time at
   `RATE` with `GATE` length, `UP` ascending and `DOWN` starting from the highest octave; `OCTAVES` climbs one to four octaves,
   and a single held note repeats as a rhythmic figure. Turn `HOLD` on, release the keys, and the figure keeps running; press a new
   note and the latched set is replaced. `HOLD` must clear on bypass, kind change, stop and pause.
4. **Chord into arp on the mono 303.** Put `CHORD` in slot 1 and `ARPEGGIATOR` in slot 2 on a 303 and play one note: you should hear
   the chord's tones played one after another on the arp ticks, not a chord and not silence. A written pattern step is fed to the
   same chain, and step entry still writes only the dry note you played.
5. **Dry sound unchanged.** With both slots off or holding audio effects, the same pattern and slide should sound exactly as before;
   pause suspends the live MIDI-effect input, and a muted track keeps its MIDI delay/arp running so unmuting rejoins in time.

## Adding or changing a take

`rust/crates/acid-core/examples/earcheck.rs` holds a `takes()` list. Each entry is a name, a one-line
hint, and a `fn() -> Engine` that configures the engine. Non-default gestures (alternating accents, a
slide) are dispatched by name inside `render_take`; add a `match` arm if you need a third kind.

Run it, listen, and if a take is misleading (wrong hint, wrong setting), fix the hint in the same commit —
a mislabelled WAV is worse than no WAV.


## The FM machine: does it sound like six operators and obey ALGO?

Phase 25 added `FM`, a six-operator, thirty-two-algorithm DX7-voice-compatible synth on the pitched sampler's tone stage.
The player is pinned by `acid-core` golden fixtures and `acid-app` live tests; listen for:

- **A chord on `FM INIT`.** Add `FM`, open `ROLL`, click three notes in one column. Eight voices are available; the ninth
  steals the quietest voice, oldest on a tie, and a held voice rings until its own DX7 envelopes finish rather than being cut by a sampler envelope.
- **`ALGO` changes the character.** Turn `ALGO` through several of its 32 detents while a chord holds: the operator routing
  changes, so some positions are bright stacks and others are sparse two-operator tones. Stopping on a detent must match
  the label readout and survive a save and restart (save version 28).
- **Import and fallback.** Import a small `.syx` single-voice file with the card's `IMPORT SYSEX` row; its voice appears in
  the card and plays. A corrupt file writes nothing and shows a status-line notice. A saved session naming a missing voice
  falls back to `FM INIT` with a notice.
- **Tone dials and LFOs.** `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` and `TUNING` shape the FM sum like the
  sampler; the two LFOs modulate it. A MIDI effect in a track slot still writes the dry played note and plays children
  through the machine.
