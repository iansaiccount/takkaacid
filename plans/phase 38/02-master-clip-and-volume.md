# 38.02 — The master's clip light, and saved volume

## What is wrong today

Nothing on the mixer's master column says the output clipped. The linked limiter holds the ceiling, but
the pre-limiter sum can go over full scale and the player has no witness. The wishlist also listed the
master volume as unsaved; in the current tree both the rack's master fader (`GlobalMix.master` in
`SavedState`/`RackDocument`) and each device's `VOLUME` (`SavedDevice.knobs.volume`) are in fact saved
and applied on load (phase 10 and phase 5 respectively) — this round pins that with a regression test
rather than adding a second field.

## Design

- Add `clip: AtomicBool` to `device::GlobalMix`, false at start, never saved (like `master_peak`).
- In `audio/mixer.rs`'s master loop, mark clipped when `(|l|, |r|) * master > 1.0` **before** the linked
  limiter processes the pair. Store `true` into `published.global.clip` once per block if any sample
  crossed; leave it set until the panel consumes it.
- The master column grows a clip lamp (`mixer_panel::clip_lamp_rect`): a small circle beside the title,
  drawn lit in the accent/alert colour while `PanelState` is holding a clip. In `draw_panel`, each frame
  swaps `global.clip` off; if it was set, `PanelState.clip_until = Some(now + 1200 ms)`; the lamp stays lit
  until that deadline (the meter's repaint cadence already runs while the mixer is up).
- The lamp is an indicator, not a control; its hover tip is `MixClip` ("the output went over full scale
  before the limiter"). It does not write a song field, so solo/clip state stays monitoring-only.
- Regression test: a session/rack with a non-default master fader and machine volume round-trips through
  save/load and rebuilds the running atomics at those values.

## Tests

- `tests/mixer.rs`: a loud block makes `global.clip` true; a quiet block leaves it false; the flag stays
  true until consumed; the pre-limiter check happens before the limiter (a signal that the limiter holds
  below unity still marks clip).
- `tests/mixer_live.rs`: drawing the mixer with a clip pending lights the lamp and the lamp clears after
  its hold (or the state consumes the flag as designed); the master fader drag still works and the tip
  names the lamp.
- `tests/persist.rs`: master fader and machine `VOLUME` survive save/load into rebuilt atomics.
- Full gates plus guide check; update guide 24's master section and `check.sh` pin for the clip lamp.

## Tasks

1. Add `GlobalMix.clip`, audio detection before the limiter, and mixer tests.
2. Add the master-column lamp, `PanelState.clip_until`, tip and live test.
3. Pin volume persistence with the regression test; update guide 24 and `check.sh`.

## Non-goals

- No change to the limiter or master gain; no click-to-clear control or peak-hold history; no new save
  field or `SAVE_VERSION` bump.

## Progress

- **Tasks 1–3 — clip flag, lamp, persistence.** `GlobalMix::clip` set by the mixer when the pre-limiter
  sample exceeds full scale, consumed by `take_clip`; `PanelState::clip_until` holds the master-column lamp
  for 1200 ms; `clip_lamp_rect` and `tips::Control::MixClip` draw/explain it. `tests/mixer.rs`
  (`the_master_clip_flag_watches_the_pre_limiter_sum`), `tests/mixer_live.rs`
  (`the_master_clip_lamp_holds_after_a_clip_and_clears`) and `tests/persist.rs`
  (`the_master_and_machine_volumes_survive_a_save_and_load`) pass; guide 24 and check.sh pin updated.
  **Finding:** both volumes were already saved (phase 5/10); the regression test pins them.
