---
name: takkaacid-song
description: Author a built-in demo song for takka-acid (reference, rack, banks, effects, arrangement, automation, tests, guide, gates). Use when adding or replacing a classic/homage or full-rack arranged demo song, extending `demo::songs()`, or writing a Feeling Love-style song.
---

# Author a takka-acid demo song

This is the repeatable workflow for adding a built-in demo song. It produces a read-only
`Demo` in `rust/crates/acid-app/src/demo.rs`: either a single-machine sketch (one device, no
arrangement) or a full-rack arranged song (several devices, effects, a timeline, automation).
[`plans/phase 69/01-feeling-love-and-demos-skill.md`](../../../plans/phase%2069/01-feeling-love-and-demos-skill.md)
is the worked example — Feeling Love is the eighth demo, a five-device 160-bar full-length arranged song (about five
minutes); [`plans/phase 69/02-feeling-love-full-length.md`](../../../plans/phase%2069/02-feeling-love-full-length.md)
records its full-length extension. [`plans/phase 69/03-stay.md`](../../../plans/phase%2069/03-stay.md) is the second worked
example — Stay is the ninth demo, a five-device 96-bar B Dorian funk/soul arranged song (about three minutes forty-two
seconds at 104 BPM) with its own drum bank, automation and clip envelopes.
[`plans/phase 69/04-bookem-and-tabla-trance.md`](../../../plans/phase%2069/04-bookem-and-tabla-trance.md) is the third worked
example — Bookem is the tenth demo, a five-device 160-bar atmospheric drum and bass song at 174 BPM built on the
CHOPPER's factory `dnb-174` break, and Tabla Trance is the eleventh demo, a six-device 128-bar Indian-fusion song at
132 BPM using the self-authored CORGY `TABLA BAY`, `TABLA DAY`, `SITAR` and `TANPURA` presets with TEXZY sub bass and
the CHOPPER's factory `indian-slope` break. That round also records the rule that new sample sounds ship as presets —
CORGY programs in the `TakkaCorgy` bank, or existing chopper factory breaks — not as newly bundled samples.
[`plans/phase 69/05-five-more-classics.md`](../../../plans/phase%2069/05-five-more-classics.md) is the fourth worked
example — Italo Rave (twelfth, six-device 128-bar Italo piano house at 130 BPM), Canon in D (thirteenth, five-device
64-bar public-domain Pachelbel orchestration at 72 BPM), Bristol Rain (fourteenth, five-device 96-bar trip hop at 84 BPM
using the CHOPPER's factory `boom-bap-86` break), Velvet Soul (fifteenth, six-device 96-bar smooth soul at 105 BPM) and
Made to Love (sixteenth, six-device 112-bar upbeat A-major Motown at 124 BPM). That round adds five new showcase presets to the
built-in `TakkaCorgy` bank (`RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS` and `MOTOWN`), so new sounds ship in
the built-in banks as preset programs rather than as newly bundled samples.

The plan is the contract: write/update the round's plan before touching code, one task per
subagent, and keep its `## Progress` section current.

## 1. Choose the song before touching code

- **Reference, key, tempo, form.** Pick the record or style being honoured, key, BPM, 4/4 bar
  count and section map (for example intro / build / groove / peak / breakdown / turnaround).
  Write original patterns **in the spirit of** the reference; do not transcribe copyrighted
  audio, lyrics or a downloaded MIDI dump.
- **No external assets without clearance.** No recordings, samples or downloaded assets are
  added to the repo unless the player has cleared them. New sample sounds ship as presets — for
  example a CORGY program in the `TakkaCorgy` bank, or an existing chopper factory break — not as
  new bundled audio. Provenance is noted in code and docs as
  an original interpretation; copyright clearance is the player's responsibility.
- **Which kind of demo.** A single-machine sketch keeps the seven existing sketches' shape
  (one device, `A1`–`A8` bank, no arrangement). A full song fills the existing `SavedState`:
  devices, global mix, performance and an `Arrangement`. Do not invent a new device kind, effect
  kind, UI control, save-file field or `SAVE_VERSION` bump for a song.

## 2. Inspect the current catalogues in code — never duplicate them

Read these before choosing sounds; derive everything from them rather than writing a second
hand-kept list:

- `rust/crates/acid-app/src/device.rs`: `DeviceKind::ALL`.
- `rust/crates/acid-app/src/effects.rs`: `EffectKind::ALL`, `Routing` (`Send` / `Insert`).
- `rust/crates/acid-app/src/knobs.rs`: `Knob::ALL`; other machine knob catalogues are
  `junior_knobs.rs`, `ceazy_knobs.rs`, `corgy_knobs.rs` (and the shared face modules in
  `ui/`).
- `rust/crates/acid-core/src/drums.rs`: `Drum::ALL`, `FilterKind::ALL`; factory kits are named
  in `rust/crates/acid-app/src/kits.rs` and `acid_core::drums::default_kit`.
- `rust/crates/acid-core/src/pattern.rs`: `Pattern`, `Step`, `Note`, `Grid`, `PATTERN_SLOTS`;
  `rust/crates/acid-core/src/pitch.rs`: `Pitch`; `bank.rs`: `PatternBank`, `PatternId`.
- Built-in patch and bank names:
  `junior_patches.rs` / `junior_banks.rs`,
  `texzy_patches.rs` / `texzy_banks.rs`,
  `ceazy_patches.rs` / `ceazy_banks.rs`,
  `corgy_patches.rs` / `corgy_banks.rs`,
  `fm_banks.rs`, `sampler_patches.rs`.
  For a TEXZY device in a `SavedState`, set `texzy.algo = patch.algorithm` (0-based; the panel paints `algo + 1`,
  so 7 is `ALGO 08`). A saved default `0` is an explicit ALGO 1 override and will silently mask the patch's
  native algorithm — every demo TEXZY device must keep its patch's algorithm in step.
- Song seams: `rust/crates/acid-app/src/demo.rs` (`Demo`, `songs()`, `drum_banks()`,
  `is_full_song()`), `arrangement.rs` (`Arrangement`, `ClipRef::Bank`, `Placement`,
  `TICKS_PER_BAR`), `automation.rs` (`AutomationLane`, `AutomationTarget`, `ClipEnvelope`,
  `Curve`), `persist.rs` (`SavedState`, `SavedDevice`, `SavedSlot`, `Mix`, `GlobalMix`,
  `sanitize`, `SAVE_VERSION`), `demo_render.rs` (`render_line`, `render_drums`,
  `render_together`, `render_song`).

Match on catalogue enums exhaustively (no `_` arm), use `ALL` and the existing accessors, and
keep one mapping per question. Any `pub fn` you add needs a caller (tests count).

## 3. Select devices, patches and effects

- Append the new demo to `demo::songs()`; **never reorder or rename the existing demos** —
  their indexes, patterns, patches, drum banks and level pins are load-bearing.
- Create a `Demo { name, state, drums }`:
  - `state` is a `SavedState` with the transport, devices (numbered in lane order), global mix
    and arrangement filled, run through `persist::sanitize` before return.
  - `drums` is always eight one-bar drum `Pattern`s, even for a non-drum song; build it once
    and use the same array for the Drums device's bank and `Demo.drums`. `demo::drum_banks()`
    derives from `songs()`, so names cannot drift.
- Pick patches by name from the built-in banks above, and factory kits by name; a test must
  prove every patch name resolves.
- Set each device's knobs, named `state.name`, level/pan, insert/send slots and global sends.
  A full song also enables rack slots (for example reverb in slot 0, delay in slot 1), rack EQ
  and a master below unity. Every effect you enable should be fed by something audible.

## 4. Author banks, patterns, arrangement and automation

- Fill distinct, audible one-bar patterns in the slots the song uses. A short sketch fills `A1`–`A8` and leaves
  `B1` onward empty; a full-length song can fill `B1`–`B8` too (every full song — Feeling Love, Stay, Bookem, Tabla
  Trance, Italo Rave, Canon in D, Bristol Rain, Velvet Soul and Made to Love — fills sixteen slots per device), and
  slots not used stay empty. Write small helpers (step tables via `Step::note`/`Step::hit`, note/chord/arpeggio bars
  via `Pattern::add_note`, `transposed`/`sparser` variants) instead of hand-maintaining duplicates.
- Build the form as a per-bar table of `Option<usize>` bank slots and place it with linked
  `ClipRef::Bank` placements (`Arrangement`, `Placement`, `place_form`). Leave intro/turnaround
  space deliberately; a full song has its section map visible in code comments.
- **Harmonic lanes change chords together every bar.** When a song has multiple chord-playing
  lanes (pad, arp, organ, etc.), changing a chord progression or a lane's form means updating all
  harmonic lanes and verifying per-bar pitch-class alignment across every lane that is playing.
  Forms can use different segment durations or cycles, so check the resulting per-bar chord, not
  just the bank order. A lane that holds or cycles a chord on a different bar grid than the others
  will sound out of key even when every pattern's notes are diatonic.
- Add song automation lanes on `Arrangement` (`rack_automation` for `AutomationTarget::Master`,
  track `automation` for device volume/send/knob targets) with points at absolute ticks
  (`bar * TICKS_PER_BAR`), enabled, non-empty and sorted inside the song range.
- **Effect-led automation, restrained volume.** The cross-song contract test holds every full
  song to these limits; build automation to them from the start:
  - Master lane required, full length from tick `0` to `end_bar() * TICKS_PER_BAR`, values inside
    `0.78..=0.96` with total range `<= 0.16` (a gentle trim, never the dynamic arc). Builds may
    still lift it slightly.
  - Every track `Volume` lane has range `<= 0.12`; remove it where an effect, send or synth-knob
    lane can carry the part. On a drum/percussion/break track (`DeviceKind::Drums` / `Chopper`) have
    no `Volume` lane at all, or a range `<= 0.05` for a brief emphasis bump.
  - Clip `Volume` envelopes span `<= 0.08`; Pan envelopes stay subtle (`<= 0.12`). Effect clip
    envelopes should move audibly (`>= 0.18`) rather than make a small trim.
  - Each full song has at least four non-volume song lanes with range `>= 0.20` and at least one
    reverb/global-send sweep with range `>= 0.25` (`GlobalSend { slot: 0 }` or
    `RackEffectKnob { slot: 0, .. }`). Every track has at least one lane.
  - Carry the motion in effects and parameters, using the real catalogues: rack reverb (`RackEffectKnob`
    slot 0: `0` SIZE, `1` DAMP, `2` PRE-DLY) and delay (slot 1: `1` FDBK, `2` TONE; avoid sweeping
    sync TIME), per-track `GlobalSend` (`0` reverb, `1` delay) and `Send` sweeps, and per-device
    `EffectKnob` for the effect actually in that slot (Drive `0` DRIVE/`1` TONE/`2` BIAS; Compressor
    `0` THRESH/`1` RATIO/`2` RELEASE/`3` MAKEUP; Chorus/Phaser `0` RATE/`1` DEPTH/`2` TONE or FDBK;
    Delay `0` TIME/`1` FDBK/`2` TONE; Reverb `0` SIZE/`1` DAMP/`2` PRE-DLY). Shared 303/tone knobs
    (`Knob::Cutoff`, `Resonance`, `EnvMod`, `Decay`, `Accent`) are only valid on devices that read
    the shared tone engine (`Acid`, `Texzy`, `Chopper`, `Sampler`); never put them on
    CORGY/JUNIOR/CEAZY/DRUMS.
  - Vary the shapes: long arcs plus local gestures — a build rise, a breakdown wash (reverb
    size/send up, damp down), a drop lift (delay feedback/chorus depth up), a drop-end reverb/delay
    swell on the last one or two bars. Do not copy one curve onto every machine, and do not touch
    patches, kits, keys, tempos, effect routing/launch values or arrangement lengths to get there.
- **Drop-ending drum fills.** In dance songs, end each drop's last one or two bars on an existing
  fill/turnaround/roll/percussion pattern from the song's sixteen-slot bank (`CHOPPER` roll
  build/fill, tom fill/turnaround, snare roll, tabla roll) rather than the plain groove, paired
  with a reverb/delay tail. Keep every bank slot used somewhere, every bar placed on every lane,
  and any pinned final-bar crash/chord/bass/lead resolution unchanged.
- Add at least one `ClipEnvelope` on a **used** bank slot (`SavedClipEnvelopes` on the device)
  so both song lanes and one-bar clip envelopes exist. A clip envelope may not shadow a song lane
  on the same target.
- Keep every value inside the model's ranges before `persist::sanitize`. Every placed slot must
  exist and sound; every automation target must name a real device/slot/knob.

## 5. Tests and the ear check

- `rust/crates/acid-app/src/demo.rs` unit tests:
  - the document count and name order (existing demos did not move);
  - `is_full_song()` and the shape (device kinds/names/kits, bar count, lanes);
  - every used bank slot is a distinct audible pattern per device;
  - every arrangement placement references a non-empty, audible used bank slot and is linked;
  - automation lanes are enabled/valid/sorted, clip envelopes are valid;
  - enabled effects are fed and patch names resolve in the built-in banks.
- `rust/crates/acid-app/tests/drum_banks.rs`: update the pinned `NAMES` list in order and the
  out-of-range index; keep the rule that every demo has eight distinct audible grooves.
- `rust/crates/acid-app/tests/demo_levels.rs`: full songs get a `render_song` test — one bar per
  `arrangement.end_bar()`, finite samples, peak below `acid_core::limiter::CEILING`,
  every occupied bar above `demo_render::AUDIBLE_RMS`, the whole take not silent. Keep the
  seven sketches' three-take level pins unchanged.
- `rust/crates/acid-app/src/demo.rs` / `tests/demo_levels.rs` loader tests: prove how the demo loads — a
  full song uses `Demo::load_into` (`Rack::replace_from_saved` plus `PlaybackSource::Song`) so its
  devices, effects, full-length arrangement, automation, clip envelopes and timeline source return; a drum
  machine loads the drum bank without changing tempo or kit, and the `New song`/file-null/dirty state stays
  covered on the loader path.
- Ear check (from `rust/`):
  ```bash
  cargo run --release -p acid-app --example earcheck-demos
  ```
  It writes git-ignored WAVs under `rust/earcheck/demos/`, prints per-bar RMS/peak and warns on
  silent bars or limiter-ceiling hits. Listen/measure every bar; adjust mix only inside the
  song data. Never commit the WAVs.

## 6. Update the book and its fact checks

Functionality is documented before it is pushed:

- `docs/guide/src/01-what-it-is.md`: demo count.
- `docs/guide/src/12-songs-and-demos.md`: the demo row section — count, every demo's name,
  what a sketch loads versus what a full song loads (whole rack + timeline as `New song` from any face;
  a sketch row takes the drum bank only on a drum machine).
- `docs/guide/src/22-the-drum-machine.md`: the demo names under the `DEMOS` chip.
- `docs/guide/src/38-the-corgy.md` and `docs/guide/src/20-reference.md`: if the song adds
  presets to a built-in bank, update the program count, the preset names and the bank's
  `CREDITS.md` together. New sample sounds ship in the built-in banks as preset programs
  (`TakkaCorgy` programs or existing chopper factory breaks), never as newly bundled samples.
- `EAR_TESTING.md` and `README.md`: demo summary, arrangement rows and take counts.
- `README.md` summary if it counts or describes the demos.
- `docs/guide/check.sh`: add positive pins for the exact facts the book must keep (the new demo
  name, demo count, full-song description) and `gone`/`gone_re` guards for the retired count or
  wording. Read the existing `flat` convention: positive pins grep the flattened book, `gone`
  is the negative guard. Avoid brittle wording the guide does not literally say.
- Screenshots: retake a picture whenever the UI/layout **or the content that picture shows** changes — for
  example, adding a demo row changes `banks-card.png` even with no layout change. If nothing visible changes, record
  "no screenshot needed" in the plan's `## Progress`. When retaking, follow `docs/guide/src/img/README.md` and the Xvfb
  procedure in `AGENTS.md`, then kill the exact app and Xvfb processes.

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

Record task results in the plan's `## Progress` (commit, tests, guide/check result, no-screenshot
rationale, review findings). Commit only the task's files on the current branch. Changes reach
`main` through a pull request with an independent read-only reviewer subagent; never push
directly to `main` and never self-review a branch.
