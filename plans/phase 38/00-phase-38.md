# Phase 38 — more containers, the master's lamp, and solo

Phase 38 takes the three most likely wishlist entries in one round:

- [`01-more-containers`](01-more-containers.md) — **the round.** Add OGG/Vorbis and M4A/AAC through the
  sampler's existing import door; the book promises the five formats the decoder reads.
- [`02-master-clip-and-volume`](02-master-clip-and-volume.md) — **the round.** A master clip lamp that
  watches the pre-limiter sum, and proof/pinning that the master volume (and each machine's volume)
  survives a load (already saved since phase 10; this round adds the lamp and the regression test).
- [`03-solo`](03-solo.md) — **the round.** A SOLO key beside each mixer strip's MUTE, with manual mutes
  remembered so un-soloing restores them, and derived gating in the mixer so solo is monitoring only.

- [`04-solo-strip-and-midi`](04-solo-strip-and-midi.md) — **follow-up.** Add the `S` solo key to the top
  strip's device cells, make solo learnable, update the nanoKONTROL2 template's SOLO buttons, and add the
  AGENTS rule to ask the player about MIDI learn for every new control.

**State:** 01–03 complete in PR #78; 04 in PR #79.

## Review findings

Fresh-context subagent review of the branch (`main...8319f4a`) found no functional defect or save-file regression. Findings acted on:

- **Important — stale screenshots:** `mixer.png`, `effect-picker.png` and `sidechain-card.png` retaken on fresh `Xvfb :108` / `/tmp/takka-guide-38b` with the SOLO/MUTE pair and the master clip lamp visible; their `img/README.md` rows updated to the new states and recipes.
- **Important — missing plan-promised tests:** added recall-clears-solo assertions to `tests/rack_recall.rs`; extended the live solo test for painted `SOLO ON`/`SOLO OFF` and the learning-mode skip; added `a_device_added_or_duplicated_during_solo_starts_gated` to `tests/mixer.rs`.
- **Minor fixes:** `resolve_strip` now shares `SharedState::solo_mutes` with `is_silenced`; guide 20/24 list `SOLO ON`/`SOLO OFF` and the learning exception; guide 24 and the `MixSolo` tip say mute automation is suspended while solo is on; guide 26 names OGG/Vorbis and M4A/AAC; recall doc, wishlist intro and plan 01's broken-file wording corrected; `set_solo` stores `solo_me` before activating and clears `solo_active` before `solo_me`.
- **Rulings kept:** solo suspends mute automation while active (documented); the half-width key labels fit across the panel's 0.65×–1.6× range (no text-fit change below that floor); the `solo_active`/`solo_me` two-store transition is bounded by the mute ramp.
