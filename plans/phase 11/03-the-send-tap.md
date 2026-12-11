# The send tap: before the fader, after the mute

## What is wrong today

The player, after mixing on the new console, reported two things — and both are real, and both are one line of arithmetic:

1. **A `PRE` send keeps feeding while the strip is muted.** The tap is `frame[i]`, which is the machine after its EQ and nothing
   else: `tapped = if verb_pre { pre } else { dry }` (`audio/mixer.rs:220`). So a muted strip still pours into its reverb. That was
   phase 10's deliberate reading — "`PRE` is before the fader *and* before the mute, and keeps feeding its reverb while the strip
   is muted" (`plans/phase 10/01-the-track-mixer.md`, `24-the-mixer.md`, `EAR_TESTING.md`, `tips::Control::MixVerbPre`, and the test
   `a_pre_fader_send_feeds_the_reverb_while_the_strip_is_muted`). The player's ruling retires it.
2. **A delay cannot be thrown with the fader down.** Both delay sends, and both rack sends, are taken from `dry`
   (`audio/mixer.rs:226,231,232`) — post-fader, post-mute, always. The reverb has a pre/post pair; the delay has none. Set the
   fader to zero and open a delay send and nothing is fed at all.

And a name has stopped being true: `verb_pre` is the field that decides the *strip's* tap, and this change has it deciding four
sends rather than one.

### Why

The player's words, and the ruling taken with them in conversation:

- A console's **mute is a kill switch**: "The pre fade send should not send if the mute is selected. It should only be before the
  volume fader."
- The **delay needs the same choice the reverb has**: "The delay pre does not seem to send at all if the volume is down."

Asked what a DAW does, the answer is that a DAW gives **each send its own pre/post switch**, and mute semantics vary between desks.
This face has one pair of keys and four sends in 34 px of strip, so per-send switches are not this round: the pair is one decision
for the strip, and the wishlist gains the per-send entry for the round that gives an effect its own slot.

## The design

**One tap, one rule.**

```
PRE   = pre × mute                      (after the EQ, after the mute, before the fader)
POST  = pre × fader × mute              (the dry tap: what the strip plays)
```

`render_slot` computes the tap once and every send reads it:

```rust
let tapped = if sends_pre { pre * fade } else { dry };
```

- `VERB`, `GLB`, `DLY` and `GDL` all take `tapped`. The two rack sends stop being hard-wired to `dry`.
- The strip's `PRE`/`POST` pair is therefore **one switch for the strip's sends**, which is what the face can hold and what a
  desk's "all sends pre" does.
- Nothing else moves: the meter is still the dry tap, the pan and the fader are unchanged, the reverb's `PRE`-or-`POST` question
  is still what decides whether a *fader move* takes the send with it.

**The name.** `SharedState::verb_pre` becomes `sends_pre`, because it now governs four sends and a field called `verb_pre` would be
the second answer to "where is this strip's tap". The **saved** field keeps its wire name — `#[serde(rename = "verb_pre")]` on
`persist::Mix::sends_pre` — so a version-16 file still reads and no `SAVE_VERSION` bump is owed: the bytes are unchanged.

**The words.** The pair's tip, the mixer page and the reference say "every send from this strip". `24-the-mixer.md`'s `PRE`/`POST`
table and `25-the-effects.md`'s "the delay sends are always post-fader" paragraph are rewritten; the sentence the guide pins,
*"Muting a strip stops it feeding a reverb; it does not empty one"*, becomes *more* true and stays.

**Superseded.** Three sentences in the approved design (`01-the-effects.md`) and one in phase 10's say the sends are always
post-fader or that `PRE` survives the mute. They get a one-line mark pointing here, because the design is the binding authority
and a plan that quietly contradicts it is a plan nobody can argue with.

## The tests that make it safe

Through the mixer, because the claim is about the chain:

1. `a_pre_send_follows_the_mute_and_not_the_fader` — `PRE`, fader at 0, strip unmuted: the reverb's return is fed (the fader is
   ignored). Then mute: 100 blocks later the output is **exactly zero** (the mute is a kill switch). Replaces
   `a_pre_fader_send_feeds_the_reverb_while_the_strip_is_muted`, which asserted the old rule.
2. `a_pre_delay_send_throws_with_the_fader_down` — `PRE`, fader 0, delay `ON`, `DLY` open: after the transport stops, the echoes
   are heard. Mute: they are gone.
3. `the_rack_sends_follow_the_same_pair` — `PRE`, fader 0: `GLB` feeds the rack's reverb and `GDL` feeds the rack's delay. With
   `POST` neither is fed at zero, which is the half that proves the pair is what decides it.
4. The existing `a_post_fader_send_dies_with_the_mute` is unchanged and must stay green: `POST` still follows both.

And the review's debt, each becoming provable:

5. `a_delay_with_a_shut_send_is_not_processed` — `Mixer::delay_passes()` (a counter, like `rebuilds`) does not move while the
   send is shut and the tail is dead, and moves once the send opens.
6. `the_return_climbs_out_of_an_off_fade` — `Delay::return_gain()` is part-way through the fade when `ON` is pressed again, and
   one sample later it has climbed by one step rather than jumped to 1.0.
7. `a_send_knob_turns_at_the_smallest_window` — `drag_knob` takes the screen it drives, so the 0.65× test drags a send knob for
   real instead of asserting the geometry and trusting the clicks.
8. `only_a_real_change_of_the_eco_flag_reopens_the_stream` — the pure half of `Main::set_eco`, tested by its own function.
9. The v15 leg of `a_v14_file_loads_at_todays_sound_and_a_v15_mix_round_trips` writes a **non-default** mix before removing the
   twelve effect fields, so a thirteenth field added later cannot pass the leg without being removed.

## Review focus

The failure modes this change implies and no single task's tests would otherwise catch:

1. **An idle delay still skipped.** The tap change must not wake the gate: `delay_feeding` has to stay false when the tap is zero,
   or nine lines run for nothing on a silent console.
2. **`PRE` at a fader of exactly zero is not silence.** The dry is exactly zero (the fader snaps), and the return must not be.
3. **The mute's ramp, mid-fade.** `PRE` multiplies by the mute's ramped `fade`, so a mute during a throw fades the send over
   `MUTE_MS` rather than chopping the feed.
4. **A version-16 file opened by this build.** The wire name is unchanged, so `verb_pre: true` must still arrive as `sends_pre`.
5. **The parked report** ("a reverb that still sounds with the track send active and the reverb off") is **not** this round: it
   could not be reproduced and the ten-second check is recorded in the conversation. Left alone deliberately.

## The tasks

1. **The tap, and the name.** `sends_pre` (field, default, `#[serde(rename)]`, converters, panel reads and writes), the tap
   expression, and `render_slot`'s `VERB`/`DLY` sends on it. Tests 1 and 2. Every reference to `verb_pre` in code moves with it.
2. **The rack's two sends follow the pair.** `GLB` and `GDL` take `tapped`, and the comment that called them always-post-fader goes.
   Test 3.
3. **The book, the tips, the ear sheet, the superseded design lines.** `24-the-mixer.md` (the table and the paragraph),
   `25-the-effects.md` (the post-fader section), `20-reference.md` (the gesture row), `tips.rs` (`MixVerbPre`, `MixSendDelay`,
   `MixSendDelayGlobal`, `MixGlobalSend`), `check.sh` (the new pinned sentence), `EAR_TESTING.md` (its check 10 and the mixer's
   `PRE`/`POST` check), and the four superseded sentences in `01-the-effects.md` and phase 10's design. No picture moves: no
   control appears, disappears or changes its word.
4. **The delay's gate, provable.** `Mixer::delay_passes()` and test 5.
5. **The fade's climb, provable.** `Delay::return_gain()` and test 6.
6. **The 0.65× drag.** `drag_knob` takes its screen, the fourteen call sites pass `design_screen()`, the 0.65× test drags a send
   knob at the small size, and test 7 lands.
7. **`Main`'s eco seam.** The pure `store_eco(panel, flag, on) -> bool` and test 8.
8. **The v15 leg's non-default values.** Test 9.
9. **The wishlist.** "A pre/post switch per send", with what would have to move and what it costs.

Each task ends with the gates — `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moved — and one commit.

## Non-goals

- **A `PRE`/`POST` per send.** The face cannot hold four more keys in 34 px of strip; the wishlist records it, with the front-end
  cost (four `AtomicBool`s, four keys or a menu, four tip entries, a save-file field per send) and the reason it is the right
  shape for the picker round rather than this one.
- **A second tap point** ("pre-EQ", "post-EQ"): one pair, one meaning.
- **Teaching the pair to a MIDI controller**: `CcTarget` gains nothing here; the console is still mouse-only.
- **Changing what `POST` means.** It stays the dry tap, and every existing post-fader test stays green.
- **The parked reverb report.** Not reproducible, not reopened.

## Progress

- **All nine tasks are done on `phase-11-effects`, and the gates are green**: `cargo test --workspace` (88 test binaries),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`. Nine commits after the
  phase-11 review. The review of this round is below, and everything it found was settled on the branch.

### Tasks

- **Task 1 — the tap, and the name.** `render_slot` computes `let tapped = if sends_pre { pre * fade } else { dry }`, and the
  strip's own delay send reads it. `SharedState::verb_pre` is `sends_pre`; `persist::Mix::sends_pre` keeps the wire name
  `verb_pre` with `#[serde(rename)]`, so the bytes are unchanged and no version bump is owed.
  `a_pre_send_follows_the_mute_and_not_the_fader` (RED at 0.319 while muted) and `a_pre_delay_send_throws_with_the_fader_down`
  (RED at "heard 0"). The old `a_pre_fader_send_feeds_the_reverb_while_the_strip_is_muted` is **deleted**: it asserted the rule
  this round retires.
- **Task 2 — the rack's two sends follow the pair.** `global_send` and `global_delay_send` take `tapped`.
  `the_rack_sends_follow_the_same_pair` (RED at 0 for the `PRE` halves) measures a fader at zero with `PRE` (both rack returns
  heard) and with `POST` (neither fed).
- **Task 3 — the words.** `24-the-mixer.md`'s four-sends paragraph, its `PRE`/`POST` table and its muting paragraph;
  `25-the-effects.md`'s "always after the fader" section and its chain diagram; `20-reference.md`'s gesture row; four tips;
  `check.sh`'s three new pins; `EAR_TESTING.md`; and superseded marks on the design sentences this round retires. No picture moved
  at that point: no control appears, disappears or changes its word.
- **Task 4 — the idle delay's skip, provable.** `Slot::delay_runs` + `Mixer::delay_passes()` (the counter lives on the slot
  because `render_slot` is a free function). `a_delay_with_a_shut_send_is_not_processed`.
  **Mutation-checked:** the gate's condition forced to `true` fails it.
- **Task 5 — the fade's climb, provable.** `Delay::return_gain()` and `the_return_climbs_out_of_an_off_fade`.
  **Mutation-checked:** restoring the snap fails at "1 from 0.49996474".
- **Task 6 — the 0.65× drag.** `drag_knob` takes the screen it drives; its fourteen call sites name `design_screen()`.
  `a_send_knob_turns_at_the_smallest_window`. **Mutation-checked:** driving that drag at the design size fails at "0 of 0".
- **Task 7 — `Main`'s eco seam.** `store_eco(panel, flag, on) -> bool` is the whole decision, free and pure; `set_eco` reopens only
  when it answers `true`. `only_a_real_change_of_the_eco_flag_reopens_the_stream`.
- **Task 8 — the v15 leg carries values.** The twelve effect fields are written non-default before they are removed, so the leg
  compares against the defaults with something to lose. **Mutation-checked:** dropping one field (and its array length) fails it.
- **Task 9 — the wishlist.** "A pre/post switch per send", with what would have to move and why it belongs with the picker round.

### Rulings, with what they cost if wrong

- **T1 — the delay throw's `FDBK` is 0.3 in its test**, so the tail dies inside the window: "exactly zero" has to be a statement
  about the mute, not about how long the echoes rang.
- **T2 — the `POST` halves cannot assert exact zero**: a delay that is on writes its denormal dither (1e-20) into an empty line,
  so the floor is 1e-12. Cost: a real leak under 1e-12 passes, which is silence.
- **T3 — a pinned phrase may not straddle markdown emphasis.** `the mute takes it away` failed against `the **mute takes it
  away**`; the pin is the inner text.
- **T6 — my own `/tmp/m6.bak` collided** with a backup name from the previous round's probes, and restoring it overwrote
  `tests/mixer_live.rs` with `tests/mixer.rs`. The file was restored with `git checkout --` and the task redone; mutation backups
  now carry names unique to this plan and the restore is verified in the script. Cost if wrong: none — the committed state was
  never in doubt — but a session that trusted the backup would have shipped the wrong tests.

### The review of this round

A `reviewer` subagent that wrote none of it read the nine commits against this plan. **No Critical**; five Important and four
Minor. Its verdict was BLOCK on the words and one guard, not the engine: the tap arithmetic, all four sends and every
review-debt test were confirmed correct and mutation-discriminating. What was done:

- **Important 1 — seven comments still stated the retired rule**, one of them (`render_slot`'s own doc) 100 lines above the code
  that does not. Fixed in all seven places: `render_slot`'s chain description, the strip's delay comment, the rack delay's doc,
  the global reverb's send comment, `state.rs`'s three send fields (one of which invited the exact bug back: "there is no `PRE`
  for it"), `persist.rs`'s two, `device.rs`'s two, and `mixer_panel.rs`'s `pre`/`post` docs and four-send comment.
- **Important 2 — `EAR_TESTING.md` still taught the old rule in three places** (the mixer's check 5, its global-reverb line, and
  the EQ's check 4, which muted a strip to keep a room fed — a thing the mute no longer allows). All three rewritten: the fader
  is what leaves a send where it is, the mute takes it.
- **Important 3 — the mixer page contradicted itself**: `24-the-mixer.md:24` still said the pair taps the `VERB` send, and the
  muting paragraph still offered `PRE` as the way to keep a muted strip feeding. Both rewritten, and two **negative** `gone_re`
  guards in `check.sh` now fail the build if either claim comes back — which is the repo's stated remedy for a retired fact.
- **Important 4 — the F1 card still said `PRE/POST taps the track send`.** Fixed to `taps every send`, and `help-card.png` was
  **retaken** with its `img/README.md` row (the plan said no picture would move; that was true of the strip, not of the card, and
  the plan did not budget for it).
- **Important 5 — the save file's wire name was guarded by a comment, not a test.** `the_send_tap_is_saved_under_its_old_name`
  now saves a document with a device mix, asserts the bytes say `"verb_pre"` and never `"sends_pre"`, and reads it back.
  **Mutation-checked:** deleting the `#[serde(rename)]` fails it.
- **Important 6 — this section did not exist, and three design sentences were superseded without a mark.** Both fixed: the marks
  are on the reverb-pair bullet, the master chain's "post-fader sends" and the Interfaces row in `01-the-effects.md`, and on the
  design's strip figure.
- **Minor, fixed:** the v15 leg's claim was stronger than its code (it protects the twelve that exist; a thirteenth needs the list
  to grow, and the test says so) — the wording is corrected rather than a second hand-kept list added; `Control::MixVerbPre` is
  now `MixSendsPre`, because it governs four sends and the rename was the reason `sends_pre` exists; the rack halves of
  `the_rack_sends_follow_the_same_pair` dispatch on an enum instead of a `&str` with a `panic!` arm; the wishlist's
  "one asymmetries" and `mixer_panel::render_slot` are corrected.
- **Minor, settled:** the reviewer's note that `a_pre_delay_send_throws_with_the_fader_down`'s margin was unverified — the
  executor ran it, and the suite is green.

### What is not verified

- **`PRE` with the fader at exactly zero and a *controller* moving the fader**: the tap is read per block like every other
  parameter, so this is the same path, but no test drives a learned fader against the tap.
- **The parked reverb report** ("a reverb that still sounds with the track send active and the reverb off") is still not
  reopened: it was not reproducible, and the ten-second check lives in the conversation.
- **A `PRE` delay throw at 0.65×**: the geometry and the click path are each tested, not every combination of them.
