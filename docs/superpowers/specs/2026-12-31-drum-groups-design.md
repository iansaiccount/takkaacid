# Drum groups — design

**Intent.** Today a drum machine's only choke group is hardcoded: `Drum::choke_group()` puts `CHH` and `OHH`
in group 1 and nothing else in any group. The player wants that as a per-kit setting: up to four groups per
kit, each voice assigned one or none, and a small button on the left of each grid row that cycles
`OFF`, `1`, `2`, `3`, `4`.

**Goals.**

- Each kit voice carries its own group number: `0` is `OFF` (the voice is unaffected), `1..=4` are the four
  groups. On a hit, every other voice in the same non-zero group fades through its release, so the last hit
  in a group is the one heard — a closed hat cuts an open hat, or any other pair the player groups.
- The group button is on the left of every grid row, before the voice label. It is small, shows `OFF` or
  `1`..`4`, cycles forward on each click, has a hover tip, and is **not learnable** (no `PerformanceTarget`).
- The three factory kits (`808`, `909`, `Acoustic`) ship `CHH` and `OHH` in group 1; every other voice is
  `OFF`.
- Kit documents (`kit.json`) store the group. An older document with no `group` field keeps its old
  behaviour: `CHH` and `OHH` in group 1, everything else `OFF`. Out-of-range values clamp to 4.

**Non-goals.**

- No MIDI learn target for the button, no keyboard shortcut, no new performance template entry.
- No second drum machine kind: this is the `DRUMS` device's kit and face.
- No change to the choke mechanism: it already fades the other voice through its release (no hard cut), and
  a muted voice still chokes its group.

**Approach (one sensible shape).** The group belongs to the kit, not to the `Drum` enum: the audio thread
already holds the current `Kit` behind `ArcSwap` and reads it per block, so `DrumMachine::hit` resolves the
mapped voice and reads its group from that kit — no new atomics, locks, or allocations. Storing it on the
enum would make all kits share one grouping; storing it in the pattern would make the group change with
the pattern instead of the sound.

**Face geometry.** The label gutter is 9% of the grid width (~85 design px at 1×). Split it: the group
button takes the left ~32% of the gutter, the voice label keeps the rest, with one `theme::GAP` between
them. The button is the row's full height so it stays hittable at 0.65×, filled with `p.well`, labelled in
the row's legend font, and prints its number in `p.led_accent` when grouped and `p.silkscreen_dim` at
`OFF`. Clicking the button edits the row's mapped voice's group through `kits::edit` (so a factory kit
copies itself under a free name exactly as a dial move does). While `LEARN` is choosing, a click on the
button does nothing — it is not a learn target, and it must not copy a factory kit.

**Save compatibility.** `KitVoiceDoc` gains `group: Option<u8>` after `mute` with `#[serde(default)]`; the
writer always writes `Some(...)`, and the reader resolves `None` to the legacy grouping (hats 1, others 0)
and clamps `Some(g)` to `MAX_GROUP`. Every other field remains required.
