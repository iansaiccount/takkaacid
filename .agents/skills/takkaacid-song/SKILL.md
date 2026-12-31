---
name: takkaacid-song
description: Author a full-rack arranged demo song for takka-acid (devices, patches, effects, 16-pattern banks, timeline, automation, tests, guide, gates). Use when adding or converting a built-in demo song, extending `demo::songs()`, or writing a Feeling Love-style arranged song.
---

# Author a takka-acid demo song

This is the repeatable workflow for authoring a built-in demo song. It produces a read-only `Demo` in
`rust/crates/acid-app/src/demo/<song>.rs`: a **full-rack arranged song** with several devices, sixteen one-bar patterns
per device, effects/mix, a timeline, automation and clip envelopes. `rust/crates/acid-app/src/demo.rs` is the module
facade (`Demo`, `songs()`, `seed()`, `NEW_SONG`); shared pattern/device/mix/automation builders live in
`rust/crates/acid-app/src/demo/authoring.rs`, shared test helpers in `rust/crates/acid-app/src/demo/test_support.rs`,
and cross-song contract tests in `rust/crates/acid-app/src/demo/contract_tests.rs`.

**Every demo is a full-rack arranged song.** The seven original rows (Slow Acid, Hard Techno Acid, Blues, Rock,
Funk, Acid Jazz, Fast Acid) are converted from the old single-machine sketches under
[`docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md`](../../../docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md).
There is no single-machine sketch route, no `Demo.drums` sidecar, no `Demo::route`/`is_full_song`, and no
`drum_banks()`/`load_drum_bank` path. Every demo row adds its whole rack, effects, sixteen patterns per device,
timeline and `PlaybackSource::Song` as an unsaved `New song`, from every face including `DRUMS` and `PolySampler`.

The seven conversions are landed in their `src/demo/<song>.rs` files, not pending: Slow Acid (5 devices, 128 bars, 118 BPM), Hard Techno Acid
(6, 128, 142), Blues (6, 96, 92 with swing 0.35), Rock (6, 136, 126), Funk (6, 112, 104 with swing 0.12), Acid Jazz (6,
112, 140 on `Grid::EighthTriplet`) and Fast Acid (6, 160, 152 on `Grid::ThirtySecond`), each with its original line/fill in
the first Acid's `A1–A8` and its original eight grooves in the Drums device's `A1–A8`. `demo::seed()` is the single-303
`persist::new_song()` starter named `New song`, never a demo rack.

[`plans/phase 69/01-feeling-love-and-demos-skill.md`](../../../plans/phase%2069/01-feeling-love-and-demos-skill.md) and
[`plans/phase 69/02-feeling-love-full-length.md`](../../../plans/phase%2069/02-feeling-love-full-length.md) are the
worked Feeling Love examples (five devices, 160 bars, 126 BPM, C minor).
[`plans/phase 69/03-stay.md`](../../../plans/phase%2069/03-stay.md), `04-bookem-and-tabla-trance.md`,
`05-five-more-classics.md`, `06-bookem-and-demo-load-fixes.md`, `07-feeling-love-chords.md`,
`08-automation-and-fills.md` and `09-feeling-love-harmonic-sync.md` record the conventions earned since. The
2026-12-31 design doc holds the approved plans for converting the seven original demos (their original line, fill
and patch become the first Acid device's `A1–A8`; the original eight Groove bank becomes the new Drums device's
`A1–A8`; every device gains `B1–B8`), plus the browser paging/filter work.

## 1. Choose the song before touching code

- **Reference, key, tempo, form.** Pick the record or style being honoured, key, BPM, 4/4 bar count and section map
  (for example intro / verse / build / drop / breakdown / solo / outro). Write original patterns **in the spirit
  of** the reference; do not transcribe copyrighted audio, lyrics or a downloaded MIDI dump.
- **No external assets without clearance.** No recordings, samples or downloaded assets are added to the repo unless
  the player has cleared them. New sample sounds ship as presets — for example a CORGY program in the `TakkaCorgy`
  bank, an FM factory voice, or an existing chopper factory break — not as newly bundled audio. Provenance is noted
  in code and docs as an original interpretation; copyright clearance is the player's responsibility.
- **Song shape.** A demo fills the existing `SavedState`: devices (numbered in lane order), global mix, performance
  and an `Arrangement`. Every device carries sixteen one-bar patterns (`A1–A8` + `B1–B8`) and all sixteen slots are
  used somewhere in the arrangement. Do not invent a new device kind, effect kind, UI control, save-file field or
  `SAVE_VERSION` bump for a song.
- **The seven original rows keep their start.** Keep their names, order and indexes. Their original line/fill and
  patch character become the first Acid device's `A1–A8`; their original eight-groove drum bank becomes the Drums
  device's `A1–A8`. Normalise old patch `TUNING` to `0.5` (A440) so added pitched instruments sit in tune; keep
  waveform/filter/envelope/volume character, tempo and shuffle. A swinging song sets the same `swing` on **every**
  device (Blues 0.35, Funk 0.12), so the whole band shares the feel.

## 2. Inspect the current catalogues in code — never duplicate them

Read these before choosing sounds; derive everything from them rather than writing a second hand-kept list:

- `rust/crates/acid-app/src/device.rs`: `DeviceKind::ALL`.
- `rust/crates/acid-app/src/effects.rs`: `EffectKind::ALL`, `Routing` (`Send` / `Insert`).
- `rust/crates/acid-app/src/knobs.rs`: `Knob::ALL`; other machine knob catalogues are `junior_knobs.rs`,
  `ceazy_knobs.rs`, `corgy_knobs.rs` (and the shared face modules in `ui/`).
- `rust/crates/acid-core/src/drums.rs`: `Drum::ALL`, `FilterKind::ALL`; factory kits are named in
  `rust/crates/acid-app/src/kits.rs` and `acid_core::drums::default_kit`.
- `rust/crates/acid-core/src/pattern.rs`: `Pattern`, `Step`, `Note`, `Grid`, `PATTERN_SLOTS`;
  `rust/crates/acid-core/src/pitch.rs`: `Pitch`; `bank.rs`: `PatternBank`, `PatternId`.
- Built-in patch and bank names:
  `junior_patches.rs` / `junior_banks.rs`, `texzy_patches.rs` / `texzy_banks.rs`,
  `ceazy_patches.rs` / `ceazy_banks.rs`, `corgy_patches.rs` / `corgy_banks.rs`, `fm_banks.rs`,
  `fm_patches.rs`, `sampler_patches.rs`.
  - **TEXZY:** in a `SavedState`, set `texzy.algo = patch.algorithm` (0-based; the panel paints `algo + 1`, so 7
    is `ALGO 08`). A saved default `0` is an explicit ALGO 1 override and will silently mask the patch's native
    algorithm — every demo TEXZY device must keep its patch's algorithm in step.
  - **FM:** the bundled factory banks include `vrc1a2` (Guitars & Basses) and `vrc2b` (Flutes & Leads). The names the
    converted Blues and Rock songs resolve and pin are `vrc2b`/`Harmonica` (stored `fm.algo` 2),
    `vrc1a2`/`Elec.Guit` (stored `fm.algo` 13) and `vrc1a2`/`Comp.Lead` (stored `fm.algo` 5) — the FM patch list also
    carries `Guitar1`, `Guitar2`, `Guitar3`, `Folk Guitar`, `Guit Mute`, etc. Set the `SavedFm` `bank` key and `patch`
    name and set `fm.algo = patch.algorithm` too; a saved default `0` can override the voice's native algorithm just
    like TEXZY. Verify the real parsed voice names with `fm_banks` before pinning a demo test.
- Song seams: `rust/crates/acid-app/src/demo.rs` (`Demo`, `songs()`, `seed()`, `NEW_SONG`, module declarations),
  `rust/crates/acid-app/src/demo/authoring.rs` (`bank_of`, `line`, `bar`, `variations`, `place_form` etc.), each song
  in `rust/crates/acid-app/src/demo/<song>.rs`,
  `arrangement.rs` (`Arrangement`, `ClipRef::Bank`, `Placement`, `TICKS_PER_BAR`), `automation.rs`
  (`AutomationLane`, `AutomationTarget`, `ClipEnvelope`, `Curve`), `persist.rs` (`SavedState`, `SavedDevice`,
  `SavedSlot`, `Mix`, `GlobalMix`, `sanitize`, `SAVE_VERSION`), `demo_render.rs` (`render_song` — the old sketch
  `render_line`/`render_drums`/`render_together` helpers are retired).

Match on catalogue enums exhaustively (no `_` arm), use `ALL` and the existing accessors, and keep one mapping per
question. Any `pub fn` you add needs a caller (tests count).

## 3. Select devices, patches and effects

- Append a new demo to `demo::songs()`, or convert one of the seven original rows in place. **Never reorder or rename
  the existing demos** — their indexes, names and list positions are load-bearing. There are sixteen demos at
  indexes 0–15.
- Create a `Demo { name, state }`:
  - `state` is a `SavedState` with the transport, devices (numbered in lane order), global mix and arrangement filled,
    run through `persist::sanitize` before return.
  - There is no per-demo sidecar drum array and no sketch loader; the Drums device's own bank holds the grooves.
- Pick patches by name from the built-in banks above, and factory kits by name; a test must prove every patch name
  resolves. For FM, also prove `fm_banks::has_voice` / `fm.algo` match the resolved voice.
- Set each device's knobs, named `state.name`, level/pan, insert/send slots and global sends. A song enables rack
  slots (for example reverb in slot 0, delay in slot 1), rack EQ and a master below unity. Every effect you enable
  should be fed by something audible.
- Keep `persist::sanitize` happy and keep every value inside model ranges.

## 4. Author banks, patterns, arrangement and automation

- Fill sixteen distinct, audible one-bar patterns per device (`A1–B8`); every slot is used somewhere in the
  arrangement. Write small helpers (step tables via `Step::note`/`Step::hit`, note/chord/arpeggio bars via
  `Pattern::add_note`, `transposed`/`sparser` variants) instead of hand-maintaining duplicates.
- Build the form as a per-bar table of `Option<usize>` bank slots and place it with linked `ClipRef::Bank`
  placements (`Arrangement`, `Placement`, `place_form`). Leave intro/turnaround space deliberately; a song has its
  section map visible in code comments.
- **Harmonic lanes change chords together every bar.** When a song has multiple chord-playing lanes (pad, arp,
  organ, etc.), changing a chord progression or a lane's form means updating all harmonic lanes and verifying
  per-bar pitch-class alignment across every lane that is playing. Forms can use different segment durations or
  cycles, so check the resulting per-bar chord, not just the bank order. A lane that holds or cycles a chord on a
  different bar grid than the others will sound out of key even when every pattern's notes are diatonic; add a
  regression test that compares the placed pitch-class sets per bar and asserts the progression's chord pitch-class
  sets.
- Make the chords/progression distinct from the other fifteen demos; match the harmony to the original sketch's
  key/line. For electronic songs use syncopated/dark or uplifting modal cycles, for blues use the 12-bar form, for
  rock use verse/pre-chorus/chorus changes, for jazz use extended 8-bar changes.
- Add song automation lanes on `Arrangement` (`rack_automation` for `AutomationTarget::Master`, track `automation`
  for device volume/send/knob targets) with points at absolute ticks (`bar * TICKS_PER_BAR`), enabled, non-empty and
  sorted inside the song range.
- **Effect-led automation, restrained volume.** The cross-song contract test holds every full song to these limits;
  build automation to them from the start:
  - Master lane required, full length from tick `0` to `end_bar() * TICKS_PER_BAR`, values inside `0.78..=0.96`
    with total range `<= 0.16` (a gentle trim, never the dynamic arc). Builds may still lift it slightly.
  - Every track `Volume` lane has range `<= 0.12`; remove it where an effect, send or synth-knob lane can carry the
    part. On a drum/percussion/break track (`DeviceKind::Drums` / `Chopper`) have no `Volume` lane at all, or a
    range `<= 0.05` for a brief emphasis bump.
  - Clip `Volume` envelopes span `<= 0.08`; Pan envelopes stay subtle (`<= 0.12`). Effect clip envelopes should
    move audibly (`>= 0.18`) rather than make a small trim.
  - Each song has at least four non-volume song lanes with range `>= 0.20` and at least one reverb/global-send
    sweep with range `>= 0.25` (`GlobalSend { slot: 0 }` or `RackEffectKnob { slot: 0, .. }`). Every track has at
    least one lane.
  - Carry the motion in effects and parameters, using the real catalogues: rack reverb (`RackEffectKnob` slot 0:
    `0` SIZE, `1` DAMP, `2` PRE-DLY) and delay (slot 1: `1` FDBK, `2` TONE; avoid sweeping sync TIME), per-track
    `GlobalSend` (`0` reverb, `1` delay) and `Send` sweeps, and per-device `EffectKnob` for the effect actually in
    that slot (Drive `0` DRIVE/`1` TONE/`2` BIAS; Compressor `0` THRESH/`1` RATIO/`2` RELEASE/`3` MAKEUP;
    Chorus/Phaser `0` RATE/`1` DEPTH/`2` TONE or FDBK; Delay `0` TIME/`1` FDBK/`2` TONE; Reverb `0` SIZE/`1`
    DAMP/`2` PRE-DLY). Shared 303/tone knobs (`Knob::Cutoff`, `Resonance`, `EnvMod`, `Decay`, `Accent`) are only
    valid on devices that read the shared tone engine (`Acid`, `Texzy`, `Chopper`, `Sampler`); never put them on
    CORGY/JUNIOR/CEAZY/DRUMS.
  - **Automation is composition, not a formula.** Use genre knowledge and the song's section map to decide where
    tension should come from. A long slow cutoff/resonance opening over 8–32 bars, a delay feedback/send bloom in
    the middle of a groove, a phaser/chorus rate change across a verse, a reverb size/damp wash through a
    breakdown, a drive/tone swell into a chorus, or a filter/resonance lift before a drop are all stronger than
    reflexively sweeping everything in the last two bars. Place intensity where the arrangement wants it — intros,
    verse-to-chorus lifts, mid-section breakdowns, build crests, drop endings, bridges, outros — and vary sweep
    length, direction, target and spacing from song to song and section to section. Give each song its own
    automation fingerprint, repeat a motif with variation, and do not copy one curve onto every machine or make
    every drop end the same way.
  - **Genre-informed motion:**
    - Acid/techno: slow multi-section filter cutoff/resonance/envmod growth on the 303s, drive/resonance
      interplay, delay feedback/send blooms, second-303 quirky counterlines; long builds (8–16 bars) and one
      deliberate huge breakdown/return rather than constant last-2-bar lifts.
    - House/disco/trance: chorus depth/rate and delay feedback/tone moves, reverb size/sends swelling over piano
      breakdowns and builds, filter opening across the arrangement, drop-end washes where phrases resolve.
    - DnB/trip-hop: filter/chopper slice character, delay/reverb sends on breaks/pads, slow low-pass and feedback
      sweeps across breakdowns, subtle drive/chorus on keys.
    - Soul/funk/jazz/blues/rock: effect character and performance dynamics — phaser/chorus/drive/tone, delay and
      reverb sends, tremolo/pan, organ rotary, guitar drive and solo boosts — shaped over 4–16 bars with the section
      map, not electronic build-drop formulas; let arrangement, solos and fills carry the arc.
    - Orchestral/ambient/Canon-style: slow reverb size/damp, chorus depth, pan and gentle send/volume trims across
      movements.
  - Electronic songs should have plenty of automation: a slow multi-section filter/drive build on the acid voices,
    quirky second-303 lines, and huge effects sweeps into massive drops. A giant drop needs a long breakdown/build
    that strips to kick/sub/roll while reverb/delay/phaser/chorus/filter sweeps climb, then slams back in with all
    machines, open filters, crash and layered drums.
- **Drop endings are a gesture, not a stamp.** In dance/electronic songs, end a drop with a deliberate gesture that
  fits the phrase: sometimes an existing fill/turnaround/roll/percussion pattern from the bank (CHOPPER roll
  build/fill, tom fill/turnaround, snare roll, tabla roll), sometimes a delay/reverb wash, a filter/resonance lift,
  or a sudden stop into the next section. Where the song's tests or design require fill/turnaround bars, keep them,
  but vary which drops use fills, how long the fill runs, and what effects ride it; do not make every drop ending the
  same. Keep every bank slot used somewhere, every bar placed on every lane, and any pinned final-bar crash/chord/
  bass/lead resolution unchanged.
- Add at least one `ClipEnvelope` on a **used** bank slot (`SavedClipEnvelopes` on the device) so both song lanes
  and one-bar clip envelopes exist. A clip envelope may not shadow a song lane on the same target. Every harmonic
  device should carry one effect clip envelope where useful.
- Keep every value inside the model's ranges before `persist::sanitize`. Every placed slot must exist and sound;
  every automation target must name a real device/slot/knob.

## 5. Tests and the ear check

- `rust/crates/acid-app/src/demo/<song>.rs` unit tests (one `#[cfg(test)] mod tests` per song; shared helpers in
  `src/demo/test_support.rs`, cross-song contracts in `src/demo/contract_tests.rs`):
  - the document count and name order (sixteen demos, existing rows did not move);
  - each song's shape: BPM, grid/shuffle, key/chord progression, device kinds/names/kits/patches, bar count, lanes,
    ending chords/resolutions;
  - every used bank slot is a distinct audible pattern per device and all sixteen slots are arranged somewhere;
  - every arrangement placement references a non-empty, audible used bank slot and is linked;
  - harmonic lanes agree per bar (pitch-class equality) and the intended chord sets appear;
  - automation lanes are enabled/valid/sorted, clip envelopes are valid/unshadowed, and the cross-song automation
    contract holds for all sixteen songs (master range, volume limits, >=4 non-volume lanes, reverb sweep);
  - enabled effects are fed and every patch/bank/FM voice name resolves; FM/TEXZY algorithm overrides stay in step;
  - deliberate drop endings/fills for dance/electronic songs, with pinned final-bar/all-slots-used invariants.
- `rust/crates/acid-app/tests/demo_levels.rs`: every demo gets a `render_song` test — one bar per
  `arrangement.end_bar()`, finite samples, peak strictly below `acid_core::limiter::CEILING`, every occupied bar
  above `demo_render::AUDIBLE_RMS`, the whole take not silent. There are no sketch three-take/level pins to keep.
- `rust/crates/acid-app/tests/songs_live.rs` / loader tests: every demo uses `Demo::load_into`
  (`Rack::replace_from_saved` plus `PlaybackSource::Song`) so its devices, effects, full-length arrangement,
  automation, clip envelopes and timeline source return; all demo rows load whole-rack from any face; the
  `New song`/file-null/dirty state stays covered. Test the original seven's original line/fill/grooves live inside
  their new arranged banks.
- Old `tests/drum_banks.rs` is retired with the sketch/drum-bank path; its "every demo has original grooves" rule
  becomes a per-song Drums-device A1–A8 assertion in that song's tests.
- Keep the first-run starter simple: `demo::seed()` / `NEW` use the single-303 starter, not a full arranged demo.
- Ear check (from `rust/`):
  ```bash
  cargo run --release -p acid-app --example earcheck-demos
  ```
  The updated example writes one git-ignored WAV per full song under `rust/earcheck/demos/`, prints per-bar
  RMS/peak and warns on silent bars or limiter-ceiling hits. Listen/measure every bar; adjust mix only inside the
  song data. Never commit the WAVs.

## 6. Update the book and its fact checks

Functionality is documented before it is pushed:

- `docs/guide/src/01-what-it-is.md`: demo count.
- `docs/guide/src/03-first-sound.md`: first run still opens a simple single-303 "line that already plays", not a
  full demo rack.
- `docs/guide/src/12-songs-and-demos.md`: the demo row section — all sixteen are full-rack arranged songs, every
  row loads its whole rack + timeline as `New song` from any face, no sketch drum-bank path, and each song's
  tempo/bar count/key/chords/devices/structure/story. Document `BANKS` search, chips, `PREV`/`NEXT` paging and
  `PAGE n / m`, and the patch-card text filter.
- `docs/guide/src/04-the-face.md`, `05-the-three-cards.md`: the browser controls and the new pager/filter.
- `docs/guide/src/22-the-drum-machine.md` and `27-the-poly-sampler.md`: retire sketches; every demo row loads the
  whole rack from these faces too.
- `docs/guide/src/38-the-corgy.md`, `20-reference.md`: if a song adds presets to a built-in bank, update the
  program count, preset names and `CREDITS.md` together. New sample sounds ship in built-in banks/voices or
  existing chopper factory breaks, never as newly bundled samples.
- `EAR_TESTING.md` and `README.md`: demo summary, arrangement rows, one arranged take per song (sixteen WAVs), and
  each song's listen-for notes.
- `docs/guide/check.sh`: add positive pins for the exact facts the book must keep (new demo descriptions, browser
  controls) and `gone`/`gone_re` guards for retired sketch/sixteen/old-count wording. Read the existing `flat`
  convention: positive pins grep the flattened book, `gone` is the negative guard. Avoid brittle wording the guide
  does not literally say.
- Screenshots: retake a picture whenever the UI/layout **or the content that picture shows** changes — the new
  `BANKS` pager changes `banks-card.png`; the patch-card filter changes any image showing the shared patch/bank
  card (and CHOPPER break picker if applicable). Follow `docs/guide/src/img/README.md` and the Xvfb procedure in
  `AGENTS.md`, then kill the exact app and Xvfb processes. If nothing visible changes, record "no screenshot needed"
  in the plan's `## Progress`.
- Browser feature tests: pure helper tests for filtered voice/bank lists and page counts; live egui tests through
  real frames for BANKS paging/search/chip reset and patch-card filtering/paging/empty state/focus; break picker
  shares the filter.

## 7. Gates, cleanup and commit

From `rust/`:

```bash
cargo nextest run --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

From the repo root:

```bash
./docs/guide/check.sh
```

If you launched `takka-acid` or `Xvfb`, kill the exact processes before reporting done:

```bash
pkill -x takka-acid 2>/dev/null || true
pgrep -x takka-acid || true   # must print nothing
pgrep -a Xvfb                 # no server you opened
```

Record task results in the plan's `## Progress` (commit, tests, guide/check result, no-screenshot rationale, review
findings). Commit only the task's files on the current branch. Changes reach `main` through a pull request with an
independent read-only reviewer subagent; never push directly to `main` and never self-review a branch. Use the
design doc dated 2026-12-31 for the seven-demo conversion and browser work.
