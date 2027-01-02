# Phase 80 — Global automation: tempo and the rack controls

Phase 80 extends the timeline's existing `RACK` automation row into the complete global automation lane. It adds
**tempo/BPM** as a rack automation target (`AutomationTarget::Tempo`), makes a tempo lane drive Song playback, the
timeline clock, recording and the CHOPPER's HI-Q preparation, and makes the MIX face's global controls (master
fader, rack effect rows and rack EQ row) follow the existing automated-display/refusal/takeover rules.

The approved design is in
[`docs/superpowers/specs/2027-01-02-global-automation-design.md`](../../docs/superpowers/specs/2027-01-02-global-automation-design.md).

Take [`01-global-automation-lane.md`](01-global-automation-lane.md) next.
