# Phase 69 — Classic demo songs and a song-creation skill

This phase grows the built-in demo set from the seven original single-machine sketches into a library of sixteen
full-rack arranged songs, each an original interpretation built from takka-acid's devices, patterns and effects rather
than a transcription of a recording (except the public-domain Pachelbel canon). Copyright clearance is the player's
responsibility. The seven original rows keep their names, order and indexes and their original line/fill/grooves as
`A1–A8`, converted to full racks under the 2026-12-31 design doc.

Full-rack songs:

- **Slow Acid** — A minor / A Dorian acid, 118 BPM, 128 bars (original line/grooves plus dual 303s, pad, keys, 909 drums)
- **Hard Techno Acid** — E Phrygian techno acid, 142 BPM, 128 bars (huge breakdown/effects sweep/massive drop)
- **Blues** — A blues 12-bar band with FM harmonica and guitar, walking bass, drums and organ, 92 BPM, 96 bars, swing 0.35
- **Rock** — E minor intro–verse–pre-chorus–chorus–solo–bridge–final chorus–outro, 126 BPM, 136 bars
- **Funk** — E Dorian funk band with acid, slap bass, drums, clavinet, Rhodes and horns, 104 BPM, 112 bars, swing 0.12
- **Acid Jazz** — A minor jazz 8-bar form, 140 BPM, 112 bars, `1/8T` triplet grid
- **Fast Acid** — E minor uplifting 32nd-grid acid, 152 BPM, 160 bars with a huge final drop
- **Feeling Love** — Donna Summer / "I Feel Love" disco pulse, 126 BPM, 160 bars
- **Stay** — Sly and the Family Stone / "If You Want Me to Stay" funk-soul, 104 BPM, 96 bars
- **Bookem** — LTJ Bukem-style atmospheric drum and bass, 174 BPM, 160 bars, built on the CHOPPER
- **Tabla Trance** — Talvin Singh *HA!*-era Indian fusion, 132 BPM, 128 bars, with CORGY tabla/sitar/tanpura presets
- **Italo Rave** — early-90s Italo piano house, 130 BPM, 128 bars
- **Canon in D** — Pachelbel's public-domain canon, 72 BPM, 64 bars
- **Bristol Rain** — Portishead / Massive Attack-style trip hop, 84 BPM, 96 bars
- **Velvet Soul** — Marvin Gaye "Let's Get It On"-style soul, 105 BPM, 96 bars, Eb major
- **Made to Love** — Stevie Wonder "I Was Made to Love Her"-style Motown, 124 BPM, 112 bars, A major

The workflow for adding demos is captured in:

- `.agents/skills/takkaacid-song/SKILL.md`

Phase plans:

- [`01-feeling-love-and-demos-skill.md`](01-feeling-love-and-demos-skill.md) — Feeling Love and the song-authoring skill
- [`02-feeling-love-full-length.md`](02-feeling-love-full-length.md) — Feeling Love extended to a five-minute track
- [`03-stay.md`](03-stay.md) — Stay
- [`04-bookem-and-tabla-trance.md`](04-bookem-and-tabla-trance.md) — Bookem, Tabla Trance and the Indian presets
- [`05-five-more-classics.md`](05-five-more-classics.md) — Italo Rave, Canon in D, Bristol Rain, Velvet Soul, Made to Love
- [`06-bookem-and-demo-load-fixes.md`](06-bookem-and-demo-load-fixes.md) — Bookem bass algorithm fix, demo loading reliability, Made to Love rework
- [`07-feeling-love-chords.md`](07-feeling-love-chords.md) — Feeling Love chord rework to Cm7-Fm7-Bb7-Eb
- [`08-automation-and-fills.md`](08-automation-and-fills.md) — effect-led automation, restrained volume, drop-ending drum fills

- [`09-feeling-love-harmonic-sync.md`](09-feeling-love-harmonic-sync.md) — Feeling Love harmonic lane alignment fix
- [`10-seven-original-demos-as-songs.md`](10-seven-original-demos-as-songs.md) — convert the seven original sketches into full-rack arranged songs, keep `A1–A8` originals, simple starter first run
- [`11-retire-sketch-demo-paths.md`](11-retire-sketch-demo-paths.md) — remove the sketch-only demo route, sidecar drum array, sketch render/test paths; all 16 songs on the contract
- [`12-browser-paging-and-filter.md`](12-browser-paging-and-filter.md) — `BANKS` card `PREV`/`NEXT` pager and the shared patch/bank card text filter
- [`13-docs-and-screenshots.md`](13-docs-and-screenshots.md) — guide/README/EAR_TESTING/check pins and retaken screenshots
- [`14-split-demo-songs.md`](14-split-demo-songs.md) — split the 38k-line `demo.rs` into per-song files plus a shared authoring library and co-located tests

**State:** complete — implemented, reviewed and open in [PR #118](https://github.com/iansaiccount/takkaacid/pull/118).
