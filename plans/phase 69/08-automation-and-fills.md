# Phase 69.08 — Effect-led automation and drop-ending drum fills

## What is wrong today

Every full-rack song ships with a Master lane, a Volume lane on nearly every machine (including the drums), a few
sends/effect-knob lanes, and one or two clip envelopes. The balance is wrong for the sound the player wants:

- **Drum volume is doing too much work.** `Volume` lanes on the drum/break machines swing widely:
  - Feeling Love (`device 2`): `0.48..0.94`
  - Stay (`device 2`): `0.50..0.94`
  - Bookem (`device 1`, CHOPPER): `0.46..0.82`
  - Tabla Trance (`devices 1/2/6`, tabla/CHOPPER): `0.26..0.72`
  - Italo Rave (`device 1`, 909): `0.50..0.86`
  - Bristol Rain (`device 1`, CHOPPER): `0.54..0.78`
  - Velvet Soul (`device 1`, drums): `0.56..0.78`
  - Made to Love (`device 1`, drums): `0.72..0.94`
- **Master and track volume carry most of the dynamic arc.** Master lanes dip as low as `0.45` (Bookem) or move
  `0.55..0.96` (Feeling Love), and track Volume lanes often span `0.30..0.60`. That is gain automation, not musical
  emphasis; breakdowns and builds should breathe through effects and arrangement, not just turn the fader down.
- **Effect automation is narrow and repetitive.** Most effect-knob lanes only move knob 0 (or knob 1) by about `0.10`,
  and no song automates the rack-level reverb/delay (`RackEffectKnob`). Clip envelopes are mostly narrow knob-1 trims
  and a couple of Volume/Pan envelopes. The rack reverb/delay and the existing per-track Drive/Compressor/Chorus/
  Phaser/Delay/Reverb slots have plenty of unexplored motion.
- **Drops end on ordinary groove bars in the dance songs.** Feeling Love, Bookem, Tabla Trance and Italo Rave have fills
  in their banks, but the last one or two bars of several drops use the ordinary groove pattern instead of a fill or
  turnaround. A tasty drum/break fill and a reverb wash at the end of a drop is a core dance-music gesture the player
  specifically wants.

The player likes Italo Rave and Bookem as they are. This round changes automation and adds drop-ending fills; it must
not touch their patches, keys, chord progressions, device kinds, mixes, or overall character, and every bar must stay
audible below the limiter ceiling.

## Design

### 1. Volume becomes a gentle trim, never the main event

- **Master lane on every full song:** keep the required full-length lane from tick 0 to `end_tick`, but keep it inside
  **`0.78..=0.96`** with a **total range <= `0.16`** (about 1.5 dB). Builds may still lift the master gently so existing
  `end > start` build tests remain true; breakdowns may dip a few points, not 30–40 points. Do not remove the Master
  lane (existing tests expect it).
- **Per-track Volume lanes:** remove them where an effect/parameter lane can carry the track, or keep only a gentle
  trim with **range <= `0.12`**. No long crossfades; entry/exit is handled by arrangement placements and sends/effects.
- **Drum-volume rule:** the drum/percussion/break track must have **no `Volume` lane, or a range <= `0.05`** used only
  for a brief emphasis bump. Prefer removing the drum Volume lane entirely and replacing it with compressor/drive
  effect motion or a reverb send sweep.
- **Clip envelopes:** any `Volume` clip envelope must span **<= `0.08`**; replace the existing Feeling Love bass volume
  clip envelope with an effect/filter envelope. Pan envelopes stay subtle (`<= 0.12` range). Effect knob clip envelopes
  should have audible movement (`>= 0.18` range), not a 0.1 trim.

### 2. Effects and parameters carry the movement

Every full song should have varied, musical motion across its existing effect and synth controls. Use the real knob
catalogues rather than inventing new ones:

- **Rack/global reverb + delay (currently unused):**
  - `RackEffectKnob { slot: 0, knob: 0 }` = global reverb **SIZE**, `knob: 1` = **DAMP**, `knob: 2` = **PRE-DLY**.
  - `RackEffectKnob { slot: 1, knob: 1 }` = global delay **FDBK**, `knob: 2` = **TONE** (avoid sweeping sync TIME).
  - `GlobalSend { device, slot: 0 }` = track -> rack reverb; `slot: 1` = track -> rack delay. Sweeps this wide
    (`0.10..0.75` where sensible) around breakdowns, builds, drop endings and outros create the reverb wash/trail.
- **Per-device `EffectKnob { device, slot, knob }`** — use the actual effect kind in that slot:
  - Drive/Shaper: `0` DRIVE, `1` TONE, `2` BIAS
  - Compressor: `0` THRESH, `1` RATIO, `2` RELEASE, `3` MAKEUP (keep makeup/threshold motion modest on drums;
    prefer send/reverb/compressor character over a loudness boost)
  - Chorus: `0` RATE, `1` DEPTH, `2` TONE
  - Phaser: `0` RATE, `1` DEPTH, `2` FDBK
  - Delay: `0` TIME, `1` FDBK, `2` TONE
  - Reverb: `0` SIZE, `1` DAMP, `2` PRE-DLY
- **Per-track sends:** `Send { device, slot }` (track's own FX send, e.g. `slot: 0` for a track's delay/reverb send,
  `slot: 1` where a second send slot exists) and `GlobalSend` sweeps.
- **Synth tone knobs:** `Knob::Cutoff`, `Knob::Resonance`, `Knob::EnvMod`, `Knob::Decay`, `Knob::Accent` are valid
  only on devices that read the shared 303/tone engine (`Acid`, `Texzy`, `Chopper`, `Sampler`). Never put a shared
  `Knob` lane on CORGY/JUNIOR/CEAZY/DRUMS — those ignore it. Keep existing pinned cutoff lanes on the devices the
  tests already name; widen their arcs and add resonance/env/decay/drive motion where the device reads it.
- **Varied shapes:** use long arcs plus local gestures — a build rise, a breakdown wash (reverb size/send up, damp
  down), a drop lift (delay feedback/chorus depth up), a drop-end reverb/delay swell on the last 1–2 bars. Do not just
  copy the same 16-point curve onto every machine.
- **Do not touch effects' `on`/routing/launch values, patches, kits, device kinds, keys, tempos or arrangement lengths**
  except the drop-ending fill placements described below. The sound design stays the same; automation gives it life.

**Concrete effect map by song** (device indices are 1-based lane/device numbers; confirm in the existing
`*_effects_are_on_and_fed` test and `saved_device` calls before editing):

- **Feeling Love** (160 bars): 1 Acid bass (Drive insert; shared Cutoff/Resonance), 2 Disco drums (Compressor insert),
  3 Strings (Chorus insert + reverb send), 4 Glass arp (Delay send + both global sends), 5 Organ (Chorus insert +
  reverb send); global Reverb + Delay. Widen bass cutoff, add acid resonance + drive tone; automate strings chorus
  depth + reverb send swell; arp delay feedback/tone + reverb/delay sends; organ chorus depth + reverb send; drums:
  no Volume lane, use compressor tone/character + reverb send wash at breakdowns/drop ends; add rack reverb SIZE and
  rack delay FDBK sweeps.
- **Italo Rave** (128 bars): 1 909 drums (Compressor insert), 2 Rave piano (Chorus insert + Delay send), 3 Italo bass
  (Compressor + Drive inserts; shared Cutoff), 4 Italo strings (Chorus insert + reverb send), 5 Rave organ (Chorus +
  reverb send), 6 Italo lead (Delay send + sends); global Reverb + Delay. Remove drum Volume lane; add drum reverb/
  delay send sweeps into the piano build/drop ends and compressor character; piano chorus depth + delay send; bass
  cutoff/resonance + drive drive/tone; strings/organ chorus depth + reverb swells; lead delay feedback/tone + delay/
  reverb sends; rack reverb SIZE/DAMP + rack delay FDBK sweeps. Preserve the existing piano/organ/strings/lead sound
  and all pinned ending/arrangement checks.
- **Bookem** (160 bars): 1 CHOPPER `dnb-174` break (Compressor insert; shared Cutoff), 2 Texzy deep bass (Drive +
  Compressor inserts; shared Cutoff), 3 Ambient pad (Chorus insert + reverb send), 4 Rhodes (Chorus insert + both
  sends), 5 Lead (Delay send + both sends); global Reverb + Delay. Remove break Volume lane; keep/widen break cutoff,
  add resonance/env motion and drum reverb send wash at breakdowns/drop ends; bass cutoff + drive/compressor motion
  without wide volume; pad chorus depth + reverb send swell; Rhodes chorus depth + delay/reverb sends; lead delay
  feedback/tone + reverb/delay sends; rack reverb SIZE + delay FDBK sweeps. Preserve the `DEEP BASS` algo, key,
  chord progression, lead identity and ending checks.
- **Tabla Trance** (128 bars): 1 Tabla bay (`Compressor` insert), 2 Tabla day (`Reverb` send), 3 Sitar (`Chorus` +
  `Delay`), 4 Tanpura (`Chorus`), 5 Texzy sub bass (`Compressor`; shared Cutoff), 6 CHOPPER break (`Compressor`;
  shared Cutoff); global Reverb + Delay. Remove/reduce volume lanes on the tabla/percussion/break tracks; use
  compressor/drive character, tabla/break reverb/delay sends, pan only subtly; sitar chorus depth + delay feedback;
  tanpura reverb send swell; bass cutoff/resonance + compressor/drive motion; rack reverb SIZE/DAMP + delay FDBK
  sweeps.
- **Stay** (96 bars): 1 Funk bass (Drive + Compressor), 2 Funky drums (Compressor), 3 Clavinet (Phaser), 4 Rhodes
  (Chorus + reverb send), 5 Horns (Chorus + reverb/delay sends); global Reverb + Delay. Drums no Volume lane /
  compressor + reverb send; bass drive/tone/compressor motion; clav phaser rate/depth/feedback; Rhodes chorus depth
  + reverb/delay swells; horns chorus depth + delay feedback/reverb send; rack reverb/delay sweeps.
- **Canon in D** (64 bars): 1 Solo piano (Chorus insert), 2 Violins (Chorus insert), 3 Strings (Chorus insert),
  4 Horns (Delay send; shared Cutoff), 5 Cello (Compressor insert; shared Cutoff); global Reverb + Delay. Narrow all
  track Volume lanes; piano/violins/strings chorus depth/rate + reverb send swells; horns delay feedback/tone + sends
  + cutoff; cello compressor character + cutoff; rack reverb SIZE/DAMP sweeps.
- **Bristol Rain** (96 bars): 1 CHOPPER `boom-bap-86` break (Compressor; shared Cutoff), 2 Dark bass (Compressor +
  Drive; shared Cutoff), 3 Trip keys (Chorus), 4 Dark strings (Chorus), 5 Eerie lead (Delay; second send); global
  Reverb + Delay. Break no/light Volume lane, compressor + reverb send wash; bass cutoff/resonance + drive/compressor;
  keys/strings chorus depth + reverb sends; lead delay feedback/tone + reverb/delay sends; rack reverb/delay sweeps.
- **Velvet Soul** (96 bars): 1 Soul drums (Compressor), 2 Soul bass (Compressor + Drive), 3 Soul keys (Chorus),
  4 Soul strings (Chorus), 5 Clavinet (Phaser), 6 Horns (Chorus); global Reverb + Delay. Drums compressor + no/light
  Volume; bass drive/compressor; keys/strings chorus depth + reverb swells; clav phaser depth/feedback; horns chorus
  depth + delay/reverb sends; rack reverb/delay sweeps.
- **Made to Love** (112 bars): 1 Motown drums (Compressor), 2 Motown bass (Compressor + Drive), 3 Motown keys
  (Chorus), 4 Motown clav (Phaser), 5 Motown horns (Chorus; shared Cutoff), 6 Motown strings (Chorus); global Reverb +
  Delay. Same effect-led approach; narrow all track volumes, add rack reverb/delay sweeps and per-track send/effect
  movement.

### 3. Drop-ending drum fills for the dance songs

For **Feeling Love, Bookem, Tabla Trance and Italo Rave**, make the last one or two bars of each drop a real fill or
turnaround using patterns that already exist in the song's 16-pattern bank (or improve an existing fill pattern while
keeping all 16 patterns distinct and audible). Keep every bank slot used somewhere (`lane_used.iter().all` tests),
every drop fully placed across all lanes, every bar audible, and the pinned final-bar crash/chord/bass/lead resolutions
unchanged.

- **Italo Rave** (128 bars, drops 32–47, 72–87, 104–119): end Drop 1, Drop 2 and the Final Drop with fill/turnaround
  patterns — e.g. last two bars use `rave_snare_roll` / `rave_tom_push` / `rave_turnaround` rather than the plain
  groove; keep the final bar 127 `rave_ending` (closing crash) and the all-16-slots-used check. Keep the 909 groove
  leading into each fill, and pair the fill with a reverb/delay tail.
- **Bookem** (160 bars, drops 32–47, 64–79, 120–135): end each drop with CHOPPER fill/roll patterns (e.g. the existing
  roll build + tight fill patterns 12/7 or 14/7) instead of the ordinary break re-edit; keep the final bar 159 sparse
  resolution and all 16 chopper slots used. Keep the bass, pad, Rhodes and lead forms untouched.
- **Feeling Love** (160 bars, drop ends around bars 46–47, 94–95, and the existing final-chorus tom-fill ending):
  ensure the last two bars of the first and second drops use tom-fill/turnaround patterns (slots 12 and/or 7) while
  keeping every drum slot used and the final bar 159 crash.
- **Tabla Trance** (128 bars, three drops): ensure each drop ends on a tabla/break fill or turnaround pattern with
  extra percussion/tom/roll activity; keep all 16 slots used on every lane and existing final-bar resolution.

### 4. Tests that make it safe

1. **Per-song automation validity tests** (`*_automation_and_clip_envelopes_are_valid` in `demo.rs`):
   - Keep the existing endpoint/sorted/finite/enabled/owner checks, clip-slot-in-use checks, and unshadowed clip
     envelope checks (add the shadow check to Feeling Love too).
   - Update the asserted target list for each song to the new effect-led lanes (e.g. expect rack reverb
     `RackEffectKnob { slot: 0, .. }`, widened EffectKnob/Send/GlobalSend, and no heavy drum Volume).
   - Keep/extend the dance drop-fill checks in the four arrangement tests or add a dedicated test.
2. **New cross-song contract test** (near the end of `demo.rs` tests; inspect full songs by `is_full_song`):
   - Master lane exists and its value range is `<= 0.16` (and within `0.78..=0.96`).
   - Every track Volume lane has range `<= 0.12`; for the drum/break track the Volume lane is absent or its range
     is `<= 0.05`; no clip Volume envelope spans `> 0.08`.
   - Each full song has at least four non-volume lanes with range `>= 0.20`, and at least one reverb/global-send
     sweep with range `>= 0.25` (e.g. `GlobalSend { slot: 0 }` or `RackEffectKnob { slot: 0, .. }`).
   - Each full song has a non-empty automation lane on every track (existing invariant).
3. **New drop-fill test** for the four dance songs: at the last bar(s) of each drop, the drum/break/percussion lane
   uses a fill/turnaround slot with extra percussive activity (toms/snare roll/chopper fill) rather than the plain
   groove; assert the pinned final-bar crash/resolution and all-slots-used invariants still hold.
4. **Render/audibility tests stay green:** `tests/demo_levels.rs` renders every full song; every bar must remain
   above `AUDIBLE_RMS`, finite, and strict peak `< acid_core::limiter::CEILING`. Target changes are verified against
   this, especially Italo Rave and Bookem.
5. **Gates:** `cargo fmt`, `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo fmt --check`, `./docs/guide/check.sh`.

### 5. Docs / skill

- Update `.agents/skills/takkaacid-song/SKILL.md` with the automation guidance (effect-led, volume restrained, rack
  reverb/delay sweeps, drop-ending drum fills).
- Update `docs/guide/src/12-songs-and-demos.md` / `EAR_TESTING.md` / README only where the description of the demos
  would otherwise be stale; keep guide pins in `docs/guide/check.sh` passing. No screenshots or UI change expected.

## Tasks

1. **Dance songs A — Feeling Love and Italo Rave.** Rework both songs' song lanes, rack/global lanes and clip
   envelopes to the design; remove wide drum Volume automation; add reverb/delay sweeps and effect-knob motion; add
   drop-ending fills in both (preserve Italo Rave's patches, key, form, piano/organ/strings/lead and final crash).
   Update their per-song tests, run targeted tests + fmt/clippy, record Progress and commit.
2. **Dance songs B — Bookem and Tabla Trance.** Same for Bookem (preserve `DEEP BASS` algo, key, progression, lead,
   ending) and Tabla Trance; add drop-ending fills for each; update tests; gates; Progress + commit.
3. **Remaining full songs — Stay, Canon in D, Bristol Rain, Velvet Soul, Made to Love.** Rework automation and clip
   envelopes to the same effect-led, volume-restrained design (no new fills required, but keep existing fills);
   update per-song tests; gates; Progress + commit.
4. **Cross-song contract, docs and final verification.** Add the shared contract test and drop-fill test; update
   `takkaacid-song/SKILL.md` and any guide/EAR/README wording; run all gates; update Progress and commit. Then run the
   independent read-only reviewer over the phase diff against this plan, apply findings, re-run gates, commit.

## Non-goals

- No changes to device kinds, patches, kits, keys, tempos, chord progressions, pattern banks' size, or save-file
  format / `SAVE_VERSION`.
- No UI/panel/layout changes and no new sample recordings.
- No new demos or rearrangement of the demo list; no changes to the seven single-machine sketches.
- No changes to automation engine semantics, target catalogue, or audio engine; only the demo data and tests.
- Do not make quiet sections inaudible or push any rendered bar onto the limiter ceiling; verify with
  `tests/demo_levels.rs`.

## Progress

- [x] **Task 1 — Feeling Love and Italo Rave.** Reworked both songs' automation to the effect-led, volume-restrained
  design.
  - Feeling Love: Master lane restored to a gentle trim in `0.80..=0.95` (range `0.15`), drums carry no Volume lane
    (compressor ratio/release + reverb/delay send washes instead), wide pad/arp/organ Volume lanes removed in favour
    of bass cutoff/resonance/envmod + drive tone/drive, chorus depth/rate, delay feedback/tone, and per-track
    reverb/delay sends. Added rack reverb SIZE/DAMP/PRE-DLY and delay FDBK/TONE sweeps. Replaced the bass Volume
    clip envelope with a Decay envelope, widened the drum Pan envelope (subtle), and added chorus-tone / filter
    clip envelopes on strings, arp and organ (all unshadowed). Drop endings 46-47 and 94-95 now play tom fill +
    turnaround (slots 12/7); final chorus tom-fill ending and final bar 159 crash kept, all 16 slots still used.
  - Italo Rave: Master lane now `0.80..=0.95` (range `0.15`) while the build tests still lift master and bass cutoff;
    drum Volume lane removed and replaced by modest compressor threshold/ratio/release and reverb/delay send washes.
    Piano chorus depth + delay send + both global sends, bass cutoff/resonance + drive drive/tone, strings/organ
    chorus depth/rate + reverb sends, lead delay feedback/tone + delay/reverb sends; added rack reverb SIZE/DAMP/
    PRE-DLY and delay FDBK/TONE. Widespread track Volume lanes removed. Widened clip envelopes (piano/strings/organ
    chorus tone; runs of >=0.28) with Pan envelopes left subtle and unshadowed. Drops 32-47, 72-87 and 104-119 now
    end on tom push / snare roll / turnaround bars (slots 10/11/7), preserving bar 127 `rave_ending` crash and all
    16 drum slots used. Patches, kits, key, progressions, device kinds, effect routing/launch values, tempos and
    arrangement lengths untouched.
  - Tests: updated both `*_automation_and_clip_envelopes_are_valid` tests for the new effect-led targets, master
    range, no/light drum Volume, and clip-envelope shadowing (Feeling Love now checks shadowing too); added
    drop-ending fill assertions to both arrangement tests. `cd rust && cargo nextest run -p acid-app` 2510 passed
    (1 skipped), including both `demo_levels` full-song render/audibility tests; `cargo clippy --workspace
    --all-targets -- -D warnings` green; `cargo fmt --check` green; `./docs/guide/check.sh` ok. Remaining tasks
    (Bookem/Tabla Trance, other full songs, cross-song contract/docs/review) are untouched by this task.
- [x] **Task 2 — Bookem and Tabla Trance.** Reworked both songs to the effect-led, volume-restrained design and added
  drop-ending fills.
  - Bookem: Master lane now `0.80..=0.95` (range `0.15`), with the build assertions still lifting master and break
    cutoff. Removed every track Volume lane (including the break's `0.46..0.82`), kept/widened the break and bass
    cutoff arcs, and added resonance/envmod, compressor ratio, drive, chorus depth, delay feedback and per-track
    reverb/delay send sweeps plus rack reverb SIZE/DAMP/PRE-DLY and delay FDBK/TONE. Widened and re-targeted the
    break, pad, Rhodes and lead clip envelopes to unshadowed effect knobs (break release, chorus/delay tone); the bass
    Pan envelope stays subtle. Drops 32-47, 64-79 and 120-135 now end on CHOPPER roll build/fill pairs (slots 12/7,
    14/7, 12/7); bass, pad, Rhodes and lead forms, final bar 159 resolve, all 16 chopper slots and the `DEEP BASS`
    algo/key/progression/lead identity are untouched.
  - Tabla Trance: Master lane now `0.80..=0.95` (range `0.15`) with build assertions intact. Removed the wide Volume
    lanes on the bayan, tabla dayan, break and all other tracks; tabla/break tracks now move through compressor
    threshold/release, reverb size/damp, reverb/delay sends, pan trims, chorus depth/tone, sitar delay feedback and
    extra global sends; bass and break have widened cutoff/resonance/envmod and compressor/delay/chorus motion; rack
    reverb SIZE/DAMP and delay FDBK/TONE sweeps added. All six clip envelopes widened and unshadowed (dayan/bayan
    compressor knobs, sitar/tanpura chorus tone, break release, bass subtle pan). Each drop ends on a dense dayan roll
    fill (slots 13 then 7) and a CHOPPER roll build/fill (slots 7/12); all 16 bank slots used on every lane and the
    final-bar D resolve and chopper thinning are unchanged.
  - Tests: updated both `*_automation_and_clip_envelopes_are_valid` tests for the new effect-led targets, master
    range, no/light drum/percussion/break Volume, unshadowed clip envelopes and clip-range rules; added drop-ending
    fill assertions to both arrangement tests. `cd rust && cargo nextest run -p acid-app` 2510 passed (1 skipped),
    including the full-length `demo_levels` render tests for Bookem and Tabla Trance; `cargo clippy --workspace
    --all-targets -- -D warnings` green; `cargo fmt --check` green; `./docs/guide/check.sh` ok.
- [x] **Task 3 — Stay, Canon in D, Bristol Rain, Velvet Soul, Made to Love.** Reworked all five songs to the
  effect-led, volume-restrained design without touching patches, kits, keys, progressions, device kinds, effect routing/launch
  values or arrangement lengths.
  - Stay: Master lane now `0.80..=0.94` (range `0.14`) with both builds still lifting master and bass Drive TONE; the
    drum Volume lane (`0.50..0.94`) and all other track Volume lanes removed. Bass Drive DRIVE/TONE + Compressor ratio +
    FX send; drums Compressor THRESH/RELEASE + reverb send wash; clav Phaser RATE/DEPTH/FDBK + reverb send; Rhodes Chorus
    RATE/TONE + reverb send; horns Chorus RATE/DEPTH + Cutoff/Resonance + both global sends; rack reverb SIZE/DAMP/PRE-DLY
    and delay FDBK/TONE sweeps. Clip envelopes (drum ratio, Rhodes depth) widened to `>= 0.20` and unshadowed.
  - Canon in D: Master `0.80..=0.95` (range `0.15`), preserving the climax/cadence and counterpoint arc checks. Removed all
    track Volume lanes in favour of chorus RATE/TONE, reverb/delay sends, horn delay TONE and cello compressor
    THRESH/RELEASE/Decay; shared Cutoff/Resonance kept on the Texzy horns and Sampler cello only. All five clip envelopes
    widened (`>= 0.20`) and unshadowed, with the one-per-machine count kept. Rack reverb SIZE/DAMP + delay
    FDBK/TONE sweeps added.
  - Bristol Rain: Master `0.80..=0.95` (range `0.15`) with the chorus/bridge/ending checks and 64->71 build rise on
    Master and both Cutoff lanes intact. Removed all track Volume lanes. Break and bass carry widened Cutoff/Resonance/EnvMod
    plus compressor/drive motion and reverb send wash; keys/strings chorus RATE/TONE + sends; lead delay FDBK + both sends;
    rack reverb SIZE/DAMP + delay FDBK/TONE. All five clip envelopes widened (`>= 0.20`) and unshadowed.
  - Velvet Soul: Master `0.80..=0.94` (range `0.14`) with the chorus/bridge/build/ending checks intact. Drum Volume lane
    removed (compressor THRESH/RELEASE + reverb wash instead); strings and horns keep gentle `<= 0.12` Volume trims to
    satisfy the pinned breakdown/build tests, while bass, keys, clav and horn lanes move through drive/compressor, chorus
    depth/tone, phaser RATE/FDBK, sends and global sends; horns keep Cutoff/Resonance. Rack reverb SIZE/DAMP + delay
    FDBK/TONE sweeps; all six clip envelopes widened (`>= 0.20`) and unshadowed.
  - Made to Love: Master `0.80..=0.95` (range `0.15`) preserving the intro/chorus/verse-2/break/build/ending checks.
    Drum Volume lane removed (compressor + reverb wash); horns and strings keep gentle `<= 0.12` Volume trims for the pinned
    break/build tests, with horns Cutoff/Resonance and chorus/phaser/drive/compressor + send motion across the other tracks.
    Rack reverb SIZE/DAMP + delay FDBK/TONE sweeps; all six clip envelopes widened (`>= 0.20`) and unshadowed.
  - Tests: updated all five `*_automation_and_clip_envelopes_are_valid` tests with the new effect-led targets, master-range,
    volume-trim, rack-sweep, shared-tone-device and clip-envelope span checks; added the no-drum-Volume assertions for Stay,
    Bristol Rain, Velvet Soul and Made to Love. `cd rust && cargo nextest run -p acid-app` 2510 passed (1 skipped),
    including all five full-length `demo_levels` render/audibility tests; `cargo clippy --workspace --all-targets -- -D
    warnings` green; `cargo fmt --check` green; `./docs/guide/check.sh` ok. Long test log at `/tmp/task3_nextest.log`.
- [x] **Task 4 — Cross-song contract, docs and final verification.** Added the shared full-song automation
  contract test and the dedicated dance drop-fill test, updated the song-authoring skill, verified docs and ran all gates.
  - `full_song_automation_contract_holds` iterates all nine full songs via `is_full_song`: Master lane required, within
    `0.78..=0.96` and range `<= 0.16`; every track Volume lane `<= 0.12`; drum/break (`Drums`/`Chopper`) Volume lane
    absent or `<= 0.05`; no clip Volume envelope span `> 0.08`; at least four non-volume lanes per song with range
    `>= 0.20`; at least one reverb/global-send sweep (`GlobalSend { slot: 0 }` or `RackEffectKnob { slot: 0, .. }`) with
    range `>= 0.25`; and every track has at least one automation lane. All nine songs already satisfied the contract, so
    no song data needed changing.
  - `dance_songs_end_every_drop_on_a_fill_or_turnaround` covers Feeling Love (drums slots 12/7 on bars 46-47 and 94-95),
    Bookem (CHOPPER roll build/fill slots 12/14 then 7 on drops 32-47, 64-79, 120-135), Tabla Trance (dayan roll fills
    slots 13 then 7 and CHOPPER slots 7/12 on drops 32-47, 64-79, 104-119), and Italo Rave (slots 7/10/11 with tom/snare
    percussion on bars 46-47, 86-87, 118-119). Existing pinned final-bar and all-16-slots-used arrangement tests remain
    green.
  - Updated `.agents/skills/takkaacid-song/SKILL.md` with the effect-led automation limits, the real effect/knob catalogues,
    rack reverb/delay sweep guidance, shared-tone-device restriction, and drop-ending drum-fill rules.
  - Docs checked: `docs/guide/src/12-songs-and-demos.md`, `EAR_TESTING.md`, `README.md` and `docs/guide/check.sh` only
    describe the demos generically ("with automation and clip envelopes") and their listen-for notes remain accurate, so no
    wording was stale; no guide pins or screenshots changed.
  - Gates: `cargo fmt`; `cargo nextest run --workspace` 3260 passed, 1 skipped; `cargo clippy --workspace --all-targets --
    -D warnings` green; `cargo fmt --check` green; `./docs/guide/check.sh` `guide: ok`. Long log at `/tmp/task4_gates.log`.
  - Independent read-only review: no P0/P1 findings; data, conventions, song identity and docs were clean. Two P2
    test-guard findings were fixed:
    - Feeling Love and Italo Rave per-song tests lacked the clip-envelope span guards the other songs had, and the
      cross-song contract only guarded clip Volume. Added the EffectKnob `>= 0.18`, Volume `<= 0.08` and Pan `<= 0.12`
      guards to both per-song tests and to `full_song_automation_contract_holds`, and asserted that each full song has
      exactly one Master lane so a duplicate cannot evade the range check.
    - Fill assertions were duplicated in the four arrangement tests while the dedicated drop-fill test relied on
      those tests for the final-bar/all-slots-used invariants. Removed the duplicate fill blocks from the four
      arrangement tests: the dedicated drop-fill test owns the fill assertions and the arrangement tests retain the
      pinned final-bar/resolution and all-16-slots-used invariants.
  - Re-ran gates after review fixes: `cargo nextest run --workspace` 3260 passed, 1 skipped; `cargo clippy
    --workspace --all-targets -- -D warnings` green; `cargo fmt --check` green; `./docs/guide/check.sh` `guide: ok`.
