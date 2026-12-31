# More factory drum kits — design

**Intent.** The drum machine ships only three kits (`808`, `909`, `Acoustic`). The player asked for at least ten
or so factory kits: classic electronic machines, a variety of acoustic/ethnic percussion including African
styles and Brazilian percussion, an additional `Vox` soundboard kit of vocal hits and phrases, and a native
self-authored kit whose sounds are generated from our own instruments rather than sampled from elsewhere. The
16 drum voices are fixed, so a sound without an exact General MIDI equivalent goes in the closest pad, as a
rough guess.

**Approved roster.** Twelve new kits on top of the existing three (fifteen factory kits total):

| Kit | Style / sources | Why |
| --- | --- | --- |
| `606` | Roland TR-606-style: Mck `RD6` + `TR8` 606 bank + DR-5 fills | Classic analog drum machine |
| `707` | Roland TR-707-style: Mck `TR8` 707 bank + 727/808 fills | Classic digital drum machine |
| `727` | Roland TR-727 Latin percussion: Mck `TR8` 727 bank + 707 rhythm section | Classic Latin percussion machine |
| `LinnDrum` | LinnDrum LM-2: EwonRael `BushDrum` | Classic sampled machine, full kit |
| `RX5` | Yamaha RX5: Mck `RX5` | Classic digital machine, full kit |
| `Synth Perc` | FreePats `synthesizer-percussion` + DR-5 fills | Vintage analog synth percussion |
| `African` | Karoryfer `Gogodze Phu Vol I` bobobo drums + VCSL frame drum/balafon/agogo/slit drum/shakers | West African hand-drum and idiophone kit |
| `Darbuka` | FreePats/VCSL darbuka + frame drum + Sonic Pi tabla + VCSL shakers/cymbals | North African / Middle-Eastern percussion |
| `Samba` | Mck DR-5 Brazilian percussion + VCSL clap + Roda berimbau/caxixi | Rio batucada: surdo, tamborim, pandeiro, cuica, agogo, apito |
| `Bahia` | DR-5 Brazilian percussion, VCSL clap, Roda berimbau/caxixi, DR-5 congas/bongos | Second Brazilian kit, Afro-Bahian colour |
| `Vox` | Existing CC0 vocal recordings in the sampler pool + Mck RX5 vocal hit | 16-voice vocal soundboard: hits, ad-libs, spoken/robot phrases |
| `Oddity` | Self-authored, generated offline from our own Rust instruments | Eccentric native kit, no external recording |

**Approach (one sensible shape).**

- **Sample pipeline.** Extend `rust/crates/acid-app/kits/refresh.py` with the new strict-CC0 source adapters
  (MckSamplePacks, BushDrum, Karoryfer Gogodze Phu, FreePats synthesizer-percussion, Roda CT pack) and kit tables.
  The Vox kit reuses rows already in the sampler `POOL` through one lookup, so a source path is not written twice;
  its WAVs are re-shaped from the original source rows at 44.1 kHz (not copied from the 48 kHz pool files).
  `CREDITS.md` stays generated from the same manifest. `refresh.py` keeps its default full refresh; the existing
  `808`, `909` and `Acoustic` WAVs must stay byte-identical after a re-run. Nothing is fetched from a login,
  checkout, or unclear-licence source.
- **Vox length.** Drum kits keep the 0.6 s ceiling; `Vox` may keep up to 3.0 s per voice (the sampler pool's own
  ceiling), so vocal phrases are not cut off mid-word. The sixteen distinct Vox recordings are the twelve existing
  `vox-*` rows plus `robot-speak`, `access-denied`, `glitch-robot` and the Mck RX5 `001_Hey.wav` hit. This is a
  per-kit ceiling in `refresh.py` and in the factory-kit test, not a global relaxation of the drum-kit budget.
- **Native kit.** `Oddity` is generated deterministically by `acid-app/src/oddity_kit.rs` and the example
  `acid-app/examples/oddity_kit.rs` using acid-core's own oscillator, filter, envelope and 303 `Engine` code. Its 16
  WAVs are committed like the other factory WAVs and written at 16-bit mono 44.1 kHz. The module is compiled into the
  library but only called by the example and tests (the shipped binary does not run it). A test decodes the committed
  WAVs and compares them to the generator at sample level within 2 LSB, so libm ULP differences across platforms cannot
  make it flaky. No external source or third-party licence applies; `CREDITS.md` records it as self-authored original
  synthesis.
- **Catalogue.** Add the twelve kits to `kits::FACTORY` in lexicographic name order (so `kit_names()` stays
  sorted), keep `808` as `DEFAULT_FACTORY_KIT`, and update comments/tests that say "three kits". All factory kits,
  including `Vox`, keep `CHH`/`OHH` in choke group 1.
- **No face or save-format change.** The kit browser already lists up to about twenty-three rows at the design
  size; fifteen factory kits plus the player's own fit without scrolling or a new card. `kit.json` and
  `SAVE_VERSION` are unchanged.

**Mapping rules.** The 16 fixed slots are `KICK, SNR, RIM, CLAP, CHH, OHH, LOT, MID, HTOM, CRS, RDE, CWB, LCO, HCO,
CLV, SHK`. Where a kit has no exact GM equivalent, the nearest natural sound fills the slot (e.g. surdo as `KICK`,
tamborim as `SNR`, cuica as `CRS`, berimbau as `RDE`, agogo as `CWB`, balafon as `RDE`). `Vox` maps vocal hits and
phrases across the sixteen pads as a soundboard; each voice keeps its existing recording's character rather than
being pitched. Every factory kick must still keep enough level above 200 Hz to be audible on a small speaker.

**Sources and licensing.** Only strict CC0/public-domain collections with direct downloadable files are added:

- `MckAudio/MckSamplePacks` — CC0 1.0 (DR-5, RD-6, TR-8, RX5)
- `EwonRael/BushDrum` — CC0 1.0 (LinnDrum LM-2)
- `sfzinstruments/karoryfer.gogodze-phu-vol-i` — CC0 1.0 (Ghana bobobo drums; existing Karoryfer collection)
- `freepats/synthesizer-percussion` — CC0 1.0 (existing FreePats collection)
- `pkied/Roda-CT-pack` — CC0 1.0 (berimbau samples, zip-in-zip; auditioned as usable — `Solto`, `Toque`, `Baixo`,
  `Caxixi`; DR-5 agogo remains the fallback if extraction fails)
- Existing collections: VCSL, VSCO-2-CE, Sonic Pi, Producer Space, Karoryfer 272 Merry Orks

Rejected: `smpldsnds/drum-abuse-*` and `drum-machines` (no CC0 grant / README-only), Chico Correa Brazilian pack
(no licence), archive.org `brazilian-percussion` (commercial archival copy), Selekt Audio (account required),
Freesound direct (login), and Karoryfer Marie Ork (excluded by Karoryfer's own CC0 statement). No account is needed
for any recommended source. If a planned source fails verification or download, fall back only inside the already
approved CC0 collections (VCSL, VSCO-2-CE, FreePats CC0 repos, Sonic Pi, Producer Space, Karoryfer); if that cannot
fill the kit honestly, stop and ask the player rather than adding an unapproved source.

**Native kit recipes.** `Oddity` has sixteen distinct self-authored voices, rendered at 44.1 kHz 16-bit mono, at most
0.6 s, peak-normalised, with a short fade at each end. Recipes combine our 303 `Engine` (saw/square voices, pitch
and filter sweeps, drive, resonance) with acid-core's `Oscillator`, `LadderFilter`/`MultimodeFilter` and `Envelope`,
plus deterministic noise/ring modulation for the eccentric hits: a 303 kick, resonant snare, clicky rim, burst clap,
tinfoil hats, pitched toms, glass crash, zippy ride, alarm cowbell, frog chirps for congas, drip clave and a rattling
shaker. The module exposes the rendered voices; the example writes them to `kits/oddity/<LABEL>.wav`; a test proves
the committed WAVs match the generator's output within 2 LSB.

**Goals.**

- Fifteen factory kits ship, reserved and read-only, all decoding to sixteen audible voices at both 44.1 and 48 kHz.
- Every new sample has a credit row and collection licence wording in generated `kits/CREDITS.md`; `Vox` voices
  cite the same recordings the sampler pool already credits; `Oddity` is recorded as self-authored.
- `Vox` phrases longer than 0.6 s survive up to 3.0 s; all other kits remain at or below 0.6 s.
- Existing `808`, `909` and `Acoustic` bytes and shapes are unchanged; `808` remains the default.
- Guide, README, guide facts and the kit-browser screenshot describe the new roster.

**Non-goals / anti-goals.**

- No new drum voice, no change to the drum grid, dials, choke groups or kit browser layout.
- No save-file change, no new user-facing control, no new MIDI learn target.
- No account-gated, login-gated, CC-BY or unclear-licence source is added. No hand-edited WAVs or credits: to
  change a fetched sound, change `refresh.py` and re-run; to change `Oddity`, change the generator and re-run.
- No sample deduplication/compression scheme across kits; the binary grows by the committed WAVs, and the test
  budget is updated to a measured new ceiling.

**Constraints.**

`AGENTS.md` in full: catalogues with no `_` arm, one list per fact, no font glyphs, no audio-thread allocation or
lock, guide updated with code, gates green after every task (`cargo nextest run --workspace`, `cargo clippy
--workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh` when the guide moves).
