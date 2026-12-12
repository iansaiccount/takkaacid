# The key's tap — a compressor can listen before the source's fader

Phase 14's compressor listens to another track, and the design fixed the tap there as **post-mute, post-fader, pre-pan**: the signal
the player hears from that strip. The player found the consequence the round after it shipped — *"so I can get the pump still if I drop
the volume of the source track"* — and it is a real one. A kick that is pulled down to sit under the mix takes the ducking with it,
because the key *is* the post-fader signal. On a console the same need is met by taking the key **pre-fader**: the detector hears the
track before the fader, so the fader becomes a monitor of the key rather than its level.

This is a small change to one round: one byte per slot, one more tap per strip, two keys on a card that already exists, and
`SAVE_VERSION` 20.

## What is wrong today

`audio/mixer.rs`'s `render_slot` computes, per sample, `pre = frame[i]` (after the strip's EQ and inserts), `dry = pre * level * fade`
(post-mute, post-fader) and `tapped = if sends_pre { pre * fade } else { dry }`. The key tap is written once: `key_out[i] = dry`. A
keyed slot resolves its source to a rack position and reads that strip's row (`Taps::key_for`), so **the only tap a key can have is
the post-fader one**, and there is no control anywhere that says otherwise.

## The one thing that is not obvious

The choice belongs to the **listener**, not to the source. Two duckers may key the same kick and want different taps — a bass keyed
pre-fader so it pumps with the kick fader down, and a room keyed post-fader so it follows the fader like a send. A per-strip flag
("this track publishes pre or post") would force those two to agree, and would also make the fader's meaning depend on who is
listening, which is the wrong place for it.

So the **strip publishes both taps**: the key bus grows a second row per device, written in the same per-sample loop as the first (two
stores instead of one), and `Taps::key_for` picks the row by the *listening slot's* byte. The double buffer becomes four arrays
(`keys`/`next_keys` post-fader, `keys_pre`/`next_keys_pre` pre-fader), all laid out in `Mixer::new` — still nothing allocated per
block.

## Approaches

| | How | What it trades |
|---|---|---|
| **A** | The key follows the strip's existing `PRE`/`POST` pair (`sends_pre`) | No new control, no save bump, and the console has one tap rule. But it **couples** the key to the sends — POST sends with a PRE key becomes impossible — and it silently **reinterprets** every saved song whose sends are `PRE`: those songs open with their keys moved pre-fader, a change to a mix nobody edited. |
| **B** | A per-slot byte, answered by two keys — `PRE` dark, `POST` lit — in the `SIDECHAIN` card, beside `CLOSE` | One byte per slot, `SAVE_VERSION` 20, one more tap row per strip, two keys on the card. The card already answers "where does this key come from"; the row keeps its shape (three knobs, two keys); and a saved song defaults to `POST`, which is exactly what it does today. |
| **C** | A third key on the compressor's row | The band's shape — three knobs and at most two keys, whatever the kind — has no room for it at 0.65×. Rejected. |

**B is the player's pick** (2026-12-12, in the conversation that reopened the round). A is the cheaper half and the reason it was not
taken is the reinterpretation of saved songs, which is the one thing a `SAVE_VERSION` bump exists to avoid.

## The design

**The byte.** `EffectSlot` gains `key_pre: AtomicBool` and `key_pre()`/`set_key_pre(bool)`, beside `sidechain`/`sidechain()`. A bool, not
a two-variant enum: the console already spells this exact question as a bool — the strip's `sends_pre` — and a second spelling of "pre
or post" is the second list this repo keeps paying for. `false` is `POST`, so a slot nobody has touched, a song from before this round,
and a zeroed document all mean what they mean today.

**The file.** `SavedSlot.key_pre: bool` under `#[serde(default)]`, so a version-19 document opens with every key post-fader. **`SAVE_VERSION`
20.** `saved_slot`/`apply_slot` carry it; `sanitize` has nothing to repair here, because a bool has no wild value.

**The audio path.** `Mixer`'s key bus grows `keys_pre`/`next_keys_pre` (a row per device, `MAX_DEVICES` rows, laid out in `new`, zeroed
once per callback like the other pair and cleared by `reconcile` when the rack's list changes). `render_slot` writes both rows in the
loop it already runs — `post[i] = dry`, `pre[i] = pre * fade` — and `Taps` gains `prev_pre` so `key_for` can answer
`if slot.key_pre() { &prev_pre[position] } else { &prev_post[position] }`. `render_rack` passes `None` for its own position and reads
the same rows.

**The face.** The `SIDECHAIN` card gains two mode keys under the track list, in the row `CLOSE` already sits in: **`PRE`** (dark) and
**`POST`** (lit), one switch drawn twice exactly as the strip's send pair is. A click writes the byte, lights the key, and **leaves the
card open**, because a tap is a mode rather than an answer — the picker's `SEND`/`INSERT` precedent. The `SC` key's tip names the tap
(`Keyed from ACID 2, pre-fader.`), and the two keys get one `tips::Control` of their own.

**What does not change.** `SELF` yields no key at all, so the byte is inert for a slot listening to itself — a compressor in the channel
already hears its own channel. The **mute** still takes everything: `PRE` in this console is "before the fader and **after** the mute",
so muting the source still stops the duck, and a muted strip is still nothing in a detector. The sends' pair is untouched; a routing is
untouched; the card's list is untouched.

## Non-goals

- A **per-send** tap, or moving the strip's pair. It stays one pair for the strip.
- Keying from the **master bus**, from a return, or from a second source; a filtered key, a stereo key, a lookahead.
- A **third key** on the band's row, or a second page per row.
- Any change to the effects picker: kinds only, as the round before this one decided.

## What it touches

`state.rs` (the byte), `persist.rs` (the field, `SAVE_VERSION`, the two conversions), `audio/mixer.rs` (the second row, the zeroing, the
clear, `Taps::key_for`, `render_slot`'s two stores), `ui/sidechain_card.rs` (two keys, the writes, the tips), `ui/tips.rs` (one entry),
`tests/{mixer,mixer_live,persist,no_alloc}.rs`, and the book: `25-the-effects.md`'s `SC` section and `20-reference.md`'s gesture table,
with the pins in `check.sh`.

## What is left to the builder

The exact geometry of the two keys in the card's bottom row, the wording of the tip, and whether the card's own height needs a pixel or
two — the same kind of thing the sidechain card's two-line title needed when a picture showed it.
