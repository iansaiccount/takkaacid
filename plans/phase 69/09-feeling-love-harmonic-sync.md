# Phase 69.09 — Feeling Love harmonic alignment

## What is wrong today

The player reports Feeling Love feels out of key in its chords and lead line, and asks whether something is
detuned. Investigation of the rendered arrangement (per-bar pitch classes on the three harmonic lanes: STRING PAD
device 3, GLASS ARP device 4, ORGAN STAB device 5) found the actual cause is **harmonic desynchronisation**, not
mistuned patterns or wrong notes:

- **Build 1 bars 24–31:** strings and arp cycle `Cm7 → Fm7 → Bb7 → Eb` every bar (`cycle(&[4,5,6,7], 2)`), while
  organ holds each chord for two bars (`[(4,2),(5,2),(6,2),(7,2)]`). From bar 25 onward organ is on the previous
  chord for half the build (e.g. bar 25 strings/arp Fm7 against organ Cm7, bar 26 Bb7 against Fm7, etc.).
- **Verse 2 bars 48–63:** strings and organ change chords every bar `Cm7 Fm7 Bb7 Eb` each half, while arp uses
  `cycle(&[0,4,1,5,2,6,3,7], 2)`, which changes chords on the off-bar and clashes through bars 49–54 and 57–62.
- **Build 2 bars 72–79:** strings and arp hold each chord for two bars, while organ cycles every bar, clashing on
  bars 73–78.
- **Outro bars 156–157:** strings and arp play `Cm7` then `Fm7`, while organ holds `Cm7` through both bars.

All the voicings themselves are diatonic C minor (`Cm7 | Fm7 | Bb7 | Eb`) and all pattern pitches are in key; the
clash comes from differing bar/segment timing between the harmonic lanes. No pitch/detune problem was found in the
303 BASS PULSE (TUNING 0.5 centre) or GLASS BELL TEXZY patch (all operator detunes centred at 3, LFO pitch mod
off). The chord presets' built-in Juno/CEAZY chorus/vibrato is their normal timbre and is not changed here.

## Design

Make the three harmonic lanes (STRING PAD device 3, GLASS ARP device 4, ORGAN STAB device 5) play the same chord
on every bar from bar 0 to 159. Keep the existing Cm7 | Fm7 | Bb7 | Eb progression, all 16 bank slots used per
lane, all pinned section lengths, the final C-minor-7 resolution on bars 158–159, and the existing automation/clip
envelopes.

Form fixes in `feeling_love()`:

- **Build 1 organ:** change `[(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]` to
  `cycle(&[4, 5, 6, 7], 2)` so organ changes chord every bar with strings/arp.
- **Verse 2 arp:** replace `cycle(&[0, 4, 1, 5, 2, 6, 3, 7], 2)` with
  `cycle(&[0, 1, 2, 3], 2)` for the first 8 bars and `cycle(&[4, 5, 6, 7], 2)` for the second 8 bars, matching
  strings/organ every bar.
- **Build 2 organ:** change `cycle(&[8, 9, 10, 11], 2)` to `[(Some(8), 2), (Some(9), 2), (Some(10), 2), (Some(11), 2)]`
  so organ holds each chord for two bars with strings/arp.
- **Outro organ:** change `(Some(12), 2)` to `(Some(5), 2)` so bars 156–157 play Fm7 with strings/arp, leaving bars
  158–159 on slot 4 (`Cm7`) for the final chord.

## Tests

Add a regression test in `demo.rs` (`feeling_love_harmonic_lanes_agree_every_bar`): for every bar of the 160-bar
arrangement, compare the pitch-class sets of the placed harmonic patterns on devices 3, 4 and 5; where all three
are placed, all three sets must be equal. Also assert the progression cycles through the four chord pitch-class
sets (`Cm7`, `Fm7`, `Bb7`, `Eb`) and that bars 158–159 are Cm7, so a future desync or wrong voicing cannot pass.
Keep the existing final-chord, all-slots-used and automation tests unchanged. Run the full gates and confirm the
Feeling Love render test still passes below the limiter ceiling.

## Tasks

1. [x] Fix the four form misalignments in `feeling_love()`, add the regression test, update the song-authoring skill
   with the "all harmonic lanes must change chords together every bar" rule, run gates, record Progress and commit.

## Non-goals

- No changes to the chord progression, voicings, patches, presets, detune/vibrato settings, effects, automation,
  arrangement lengths, save format, UI, or any other demo.
- No changes to the 303 BASS PULSE line or GLASS BELL algorithm.

## Progress

- [x] Root cause identified (harmonic lane form misalignment); fix, test and gates done.
  - Applied: Build 1 organ -> `cycle(&[4, 5, 6, 7], 2)`; Verse 2 arp -> `cycle(&[0, 1, 2, 3], 2)` then
    `cycle(&[4, 5, 6, 7], 2)`; Build 2 organ -> `[(8, 2), (9, 2), (10, 2), (11, 2)]`.
  - Outro organ correction: the plan's literal `(Some(5), 2)` for bars 156–157 put Fm7 on both bars while
    strings and arp play Cm7 then Fm7, so the regression test failed at bar 156. Ruled by the supervisor:
    use `(Some(12), 1), (Some(13), 1)` (Cm7 swell then Fm7 swell) with `(Some(4), 2)` for bars 158–159 Cm7.
  - Added `feeling_love_harmonic_lanes_agree_every_bar` (per-bar pitch-class equality on devices 3/4/5,
    all four chord sets present, bars 158–159 Cm7).
  - Updated `.agents/skills/takkaacid-song/SKILL.md` with the harmonic-lane alignment rule.
  - Gates: `cargo nextest run --workspace` (3261 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
    `cargo fmt --check`, `./docs/guide/check.sh` all green.
