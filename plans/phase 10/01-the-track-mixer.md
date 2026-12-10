# The track mixer — design

> **Status: approved, and planned.** This is the design the player approved in conversation on 2026-12-09. Its task list is
> [`02-the-track-mixer-plan`](02-the-track-mixer-plan.md); nothing here is built yet.

## Why

The rack has no mixing stage. Four machines sum into one `Limiter` with nothing between them: each machine's `VOLUME` is the only
level, and it is the machine's own output gain, not a mix position. Two machines at unity already reach the ceiling; a player who
wants one machine to sit behind another has to turn a *machine* down and live with what that does to its send into the limiter.

The player wants the rack to mix like a record: four channel strips, a fader each, pan, and reverb as a send so a machine can be
placed in a space without losing its dry position. Round 1 builds the whole console around one effect, so the plumbing — stereo,
sends, returns, meters, a per-track effect, a saved mix — is proved end to end and the next effect is a slot rather than a
project.

## Goals

1. **Mix while it plays.** Four channel strips and a master, with faders, pan, mute and a moving meter each, on the same face; the
   machines are hidden while the mixer is up.
2. **Reverb as a send, per track and global.** Each strip has its own reverb instance; one global reverb is shared by every strip.
   The track send is **pre or post fader** by a switch on the strip; the global send is post-fader. Both reverbs are 100% wet — the
   send amount *is* the mix.
3. **Stereo, from the returns and the pans.** The machines stay mono; the dry is panned and the wet returns wide. The limiter
   becomes one gain for both channels so the image cannot wobble.
4. **Nothing at default changes the sound of an existing song.** A v14 file loads with every send at zero and pan centred, and a
   centred pan is unity in both channels.
5. **No allocation, no lock, no scan on the audio path**, and no work at all when a reverb is off or its tail has died.

## Non-goals

- **Per-voice drum sends.** The next round: KICK dry, SNARE and CLAP wet. This round leaves the drum machine's voice sum tap-able
  (the design keeps the tap point honest rather than baking the sum into the reverb input), and the wishlist entry records what it
  costs.
- **Teaching the mixer to a controller.** Faders, pans and sends are mouse-only this round; the wishlist entry records the cost
  (`factory_cc` growing an `Option`, the saved `cc_map` reshaping, sixteen factory numbers to choose).
- **Any second effect**, insert chains, or an FX slot with more than one member. Reverb is a struct field, not a plugin API.
- **Solo.** It stays in the wishlist; it needs a remembered hand-mute state.
- **Pan or level on the machine face.** Mixing lives in the mixer; the machine's `VOLUME` knob keeps working and *is* the fader.
- **Automation, scenes, an arrangement.**

## Anti-goals

What would make this a. failure even if it works:

- A mixer that changes an existing song's loudness at defaults. (The pan law is chosen for this; see *Pan*.)
- A reverb whose tail is cut **with a click** — on removal, or when the view changes. A removed device's tail fades over 50 ms and
  dies with the strip; muting is the control that keeps a room ringing.
- Two controls for one level, or two places that answer "how loud is this machine".
- A fader that jumps when you grab it, or a meter that moves when nothing is sounding.
- An effect that costs CPU while it is silent.

## Constraints the code imposes

- **Mono machines.** `Engine` and `Drums` render one channel. `AudioRenderer::render_mono` fills a mono frame;
  `Mixer::render_mono` sums them under a `Limiter`; the stream copies the one frame to every channel (it prefers a device with
  ≥ 2 channels). Stereo therefore enters at the bus, not at the machines.
- **The audio callback allocates nothing.** `tests/no_alloc.rs` is the gate. `Mixer::reconcile` has one named exception — the
  `Vec` it rebuilds on a device add/remove — and this design adds to that exception deliberately (see *The reverbs*).
- **The panel writes atomics; the callback reads them.** Parameters travel as a per-block `Parameters` snapshot in
  `audio/renderer.rs`, one read per block, ramped with `param::Smooth`.
- **The save file is a contract.** `SAVE_VERSION` is 14; a mix is a bump to 15. Song and rack documents both carry devices; a bank
  carries patterns only and so carries no mix.
- **The face is 980 × 670 at 1×**, in six bands plus the strip band above them (`ui/layout.rs`). The mixer replaces the knob,
  performance and step bands: 406 px from y 114 to y 520. Cards dim the face and swallow clicks, which is why the reverb controls
  are on the face and not in a card.
- **No font glyphs.** Every value, arrow and meter segment is a shape or ASCII text from the bundled font.
- **Catalogue rules** (AGENTS.md): one list per fact, no `_` arm on a catalogue enum, no derived-by-hand positions, a new control
  joins a catalogue rather than a second list.

## Approaches considered, and what was picked

| Fork | Options | Picked, and why |
|---|---|---|
| **Where the mixer lives** | A: strips + a reverb band under them · B: full-height faders, reverb in a card · C: narrow strips + a selected-channel panel + master | **A.** The only shape where a reverb tweak and a fader move happen in the same gesture; B's card swallows fader clicks while you are mixing, C hides a strip's sends behind a selection. |
| **How wide** | mono · mono in, stereo wet only · full stereo bus | **Mono in, stereo wet** — plus pan, which the player asked for next, so the bus is stereo either way. Costs a linked limiter and a second sum buffer, not a rewrite of the machines. |
| **What the fader is** | the machine's `VOLUME` · a second gain in series | **`VOLUME` itself.** One atomic, two views. It requires moving the 303's volume out of `Engine` and into the renderer, where a drum device's already sits — one gain per machine, in one place, with the pre/post tap trivially either side. |
| **What a "sound" is** | a machine · a voice inside a drum machine | **A machine this round**, voices next. The player wants per-voice sends; the design leaves the voice sum tap-able so it is an addition, not a rewrite. |
| **Learning the mixer** | now · later | **Later.** Sixteen new learn targets would reshape `set` and the saved `cc_map` for a round that must stay about the console. |
| **The reverb** | Freeverb-shaped · a single FDN · a spring | **Freeverb-shaped**, mono in / stereo out: cheap, known, and `SIZE` + `DAMP` span a tight room to a bright plate. A spring is a guitar's, and an FDN costs twice for a character only long tails reveal. |

## The design

### Signal path, per block

```
machine (mono)
  ├─► pre tap ──────────────► verb send (when PRE) ─────────────────► [strip reverb] ─► wet L/R
  └─► fader (VOLUME) ─► mute ─┬─► post tap ─► verb send (when POST) ─► [strip reverb] ─► wet L/R
                              ├─► post tap ─► global send ───────────► [global reverb] ─► wet L/R
                              ├─► meter (post-mute, pre-pan)
                              └─► dry × pan L/R ────► strip L/R sum
strip L/R sum + strip wet L/R ─► master L/R sum
master L/R sum + global wet L/R ─► master fader ─► linked limiter ─► out
```

- **The fader is the machine's `VOLUME`**: `param::master_volume(knob)` with a `param::Smooth` ramp, the same curve the knob has
  today, applied by the **mixer** (see *The engine change*). PAN does not touch it.
- **The strip's chain has one order**: machine → pre tap → fader → mute → post taps → dry and meter. So a **`PRE`** track send is
  taken before the fader *and* before the mute, and keeps feeding its reverb while the strip is muted — which *(**superseded
  by [`03-the-send-tap`](../phase%2011/03-the-send-tap.md)**, the player, 2026-12-10: `PRE` is before the fader and after
  the mute, so a muted strip feeds nothing. Read "and before the mute" below as retired.)* is what pre-fader
  means, and why the two are not the same question. Muting a strip silences its dry, its post-fader sends (the global one, and the
  track reverb when the switch says `POST`) and its meter; **the returns keep sounding whatever tail is already in the room**, because
  muting stops a strip feeding a reverb, it does not empty one. `24-the-mixer.md` says this in one sentence.
- **Pan** is a **balance law with unity at centre**: `L = if p > 0 { 1 - p } else { 1 }`, `R = if p < 0 { 1 + p } else { 1 }`. A
  centred strip sums exactly as today (no 3 dB dip), and a hard-panned strip gives one channel unity and the other silence.
  Trade, stated: a hard-panned strip carries 3 dB less total power than a centred one, which is physics, not a taper; the
  alternative (constant power, −3 dB centre) would quietly change every existing song and is rejected for that reason.
- **The limiter is linked**: `max(|L|, |R|)` is taken **per sample** into the same envelope `Limiter` already runs — instantaneous
  attack, the release it has today — and that one gain is applied to both channels. Per sample, not per block: a block-wide gain
  would re-time the limiter and change the level of every existing song, which is anti-goal 1. Two independent limiters would move
  the image whenever one side peaks, which is why they are linked.
- **Meters**: per strip a peak over the block of the post-mute, pre-pan signal; the master's peak is `max(|L|,|R|)` after the
  limiter. Published per block into one atomic each; the panel applies the fall-off (so ballistics cost the audio thread nothing).


### The output

The bus is stereo and the device may not be:

- **Two or more channels**: `L` into channel 0, `R` into 1, and every further channel silent. Interleaved, which is what
  `Opened::spawn` writes today, one frame at a time.
- **One channel**: `(L + R) × 0.5`. A centred strip folds down to exactly its own level (`L == R`), so a default session on a mono
  device sounds as it does today; a hard-panned strip sits 6 dB lower there than it does in stereo, which is what a fold-down costs
  and what any console does. The guide says so in the sentence about mono outputs.

`RenderFn` becomes `FnMut(&mut [f32], &mut [f32])` — two mono frames, one per side — and `spawn` does the fold-down itself, so the
mixer never has to know how many channels the device has.
### The face

`MIX` joins the switch row as an eighth key (`ui::switches::Switch::Mix`; the row's geometry derives from `Switch::ALL.len()`, so
it widens by itself). The mixer replaces `knobs`, `perform` and `steps` — 406 px — and nothing else moves: strip band, title band,
switch row and bottom band stay, so the song name, tempo, pattern and transport are all still visible and usable.

```
mixer area, 948 × 406 at 1×
┌──────────┬──────────┬──────────┬──────────┬──────────┐
│ ACID 1   │ DRUMS 2  │ ACID 2   │ DRUMS 3  │ MASTER   │   strip row, 262 px
│ ▮ fader  │ ▮ fader  │ ▮ fader  │ ▮ fader  │ ▮ fader  │   meter + fader
│  PAN     │  PAN     │  PAN     │  PAN     │          │
│ VERB GLB │ VERB GLB │ VERB GLB │ VERB GLB │          │   two send knobs
│ PRE POST │ PRE POST │ PRE POST │ PRE POST │          │
│  MUTE    │  MUTE    │  MUTE    │  MUTE    │          │
├──────────┴──────────┴──────────┴──────────┴──────────┤
│ TRACK REVERB — ACID 1    SIZE  DAMP  PRE-DELAY  [ON] │   reverb band, 136 px
│ GLOBAL REVERB            SIZE  DAMP  PRE-DELAY  [ON] │
└──────────────────────────────────────────────────────┘
```

- **Strip width is fixed, the master is at the wall.** Five columns of 183 px is what four devices need; a rack of one, two or three
  keeps that width and leaves the dark face at the right of the last strip, with the master pinned to the panel's right edge — a
  console with unused channels, which is what it is. A single strip stretched to 900 px would be a different instrument. (The
  player's call, taken as this; the mockup showed the four-device case.)
- **The top band's `VOLUME` knob is not drawn while the mixer is up.** It is the same atomic as the selected strip's fader, and two
  live views of one level on one screen is the confusion this round exists to remove. The knob returns with the machine face.
- **The meters need a faster clock than the session's.** `keep_the_session` asks for a repaint every 200 ms; with the mixer up it
  asks every 16 ms instead, and only then — a 60 fps idle app is not the price of a moving meter, and the mixer is the one face
  where motion is the point.
- **Selection is the rack's**: clicking a strip selects that device for the panel (the same `device::Request::Select` the strip
  band sends), so the strip band's lit cell and the FX band cannot disagree. The FX band names the selected strip. The master
  strip has no reverb — the global one lives on the band's second row.
- **The master strip** holds the output meter and the master fader — the control the wishlist has been holding a place for, which
  this face finally gives a home (that entry leaves the wishlist).
- **The fader is a drag**, relative like the knobs (`PanelState::drag`), with the same pickup rules; the meter is a column of
  segments beside it.
- **Tuning is not here**: the tape deck, tempo and pattern readouts stay in the title band where they are.
- Leaving: `MIX` again, or `Escape` when no card is up (the existing Escape ladder gains the mixer at its bottom rung).

### Where the state lives

`SharedState` (per device), read by the renderer per block and written by the panel:

| Field | Type | Meaning |
|---|---|---|
| `pan` | `AtomicF32` | −1 left … +1 right, 0 centre |
| `verb_send` | `AtomicF32` | 0…1 into this strip's reverb |
| `global_send` | `AtomicF32` | 0…1 into the global reverb |
| `verb_pre` | `AtomicBool` | the track send taps before the fader |
| `reverb` | four atomics (`on`, `size`, `damp`, `predelay`) | this strip's instance |

A new `device::GlobalMix` (an `Arc` of atomics, cloned into `BusState` at publish) holds the global reverb's four and the master
fader position; `BusState` gains an `Arc<GlobalMix>` so the mixer keeps reading it without a republish per knob move. It also
holds the master peak atomic.

The `Parameters` snapshot in `audio/renderer.rs` grows these fields, so the renderer still reads the world once per block.

### The engine change

`Engine::render` stops multiplying by its volume:

```
today:  *sample = self.limiter.process(self.drive.process(*sample)) * volume;
after:  *sample = self.limiter.process(self.drive.process(*sample));
```

and **the mixer** applies `param::master_volume(knob)` with one `Smooth` per slot, for both machine kinds. The mixer, not the
renderer: the strip is where the pre-fader tap is, and `AudioRenderer::render_mono(&mut [f32])` keeps its one-buffer contract — the
interface the stream closure, `demo_render` and a dozen test files are built on. The renderer hands over the machine's frame; the
mixer owns the gain, so the pre tap is that frame and the post tap is exactly that frame times the fader's *ramped* value, not a
second smoother's opinion of the same knob.

`audio/renderer.rs::apply_volume` and `Machine::Drums { volume }`'s ramp move into the mixer's strip gain, with the 303's
exact-silence-at-zero rule, so one path serves both kinds. Two consequences:

- the pre/post tap becomes possible for a 303 at all — the gain is outside the machine — and it is exact;
- the fader's idle snap moves with it. `AudioRenderer` grows `pub fn is_quiet(&self) -> bool` — `Engine`'s `!playing &&
  !voice.is_active()`, unchanged — and the mixer snaps its smoother on that answer, so a fader moved on a stopped 303 takes effect
  at once, as the knob does today. `Drums` answers `false`: a drum device keeps today's ramp-only behaviour, so the wishlist entry
  (*The drum machine's gain, and the snap it cannot take*) stands, and this round makes fixing it a one-function change rather than
  a second path.

The 303's limiter stays inside the engine, where it is: the chain is voice → drive → limiter → the mixer's volume, the same
arithmetic in a new place. `the_engine_output_does_not_move_when_the_volume_does` compares the two, sample for sample.

### The reverbs

One Freeverb-shaped instance per strip and one global, built at `Mixer::new(sample_rate, …)`:

- **Topology**: 8 parallel feedback combs into 4 series allpasses, per channel; the right channel's delay lengths offset by 23
  samples so the tail is wide. `SIZE` scales comb feedback (0.70…0.98); `DAMP` is the one-pole coefficient in each comb's
  feedback path; `PRE-DELAY` is one mono delay line (0…100 ms) ahead of the combs; input is mono, output is stereo.
- **Memory**: at 48 kHz a channel is roughly 25 000 samples of comb and allpass delay, so an instance is ~100 KB per channel;
  five instances ~1 MB. Allocated once, at open, and never in the callback.
- **Rate changes**: the mixer is rebuilt off the audio thread with the stream, as it is today.
- **Bypass and silence**: a reverb whose `on` is false clears its state (so switching it back on does not dump a stale tail) and
  is skipped. A running reverb with a zero send and a decayed tail is skipped too, by a "blocks since the last audible sample"
  counter — the effect costs nothing when it is not doing anything.
- **Denormals**: each feedback path carries an alternating ±1e-20 offset — the cheapest portable flush, and it keeps a decaying
  tail from landing in denormal arithmetic.
- **A tail outlives an unrelated change and fades when its own strip goes.** The reverb belongs to the *slot*, and
  `Mixer::reconcile` reuses the slot of a device that survives a change, so an unrelated add or remove never cuts a tail. When the
  device the reverb belongs to **is** removed, its instance moves to a small orphan pool and its return fades to zero over
  `REVERB_DYING_MS = 50` while it keeps decaying; then it is dropped. No click, and no ghost — the tail dies with its strip, because
  a removed machine is already gone instantly and a reverb hanging on after it would be a sound with nothing behind it. A player who
  wants the room to keep ringing mutes instead of removing.
  **Cost, stated:** the orphan pool is a `Vec` with `MAX_DEVICES` slots allocated with the mixer, so a removal *moves* a reverb
  (a few `Vec` pointers) and `reconcile` gains no second allocation site. A genuinely new device still allocates its reverb inside
  `reconcile` — the path that already allocates its `Vec` — rather than off the audio thread: ~200 KB on a user gesture, not on a
  per-block path. The alternative (building the slot in the panel and publishing it in `BusState`) is the pattern a sampler would
  need and is deferred with it.
- **No locks, no scans**: everything the reverb needs is in the slot, sized at construction; the parameters are atomics read once
  per block and ramped.

### The save file

`SAVE_VERSION` 15. A new `persist::Mix` travels with each device document:

```rust
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Mix {
    pub pan: f32,
    pub verb_send: f32,
    pub global_send: f32,
    pub verb_pre: bool,
    pub reverb_on: bool,
    pub reverb_size: f32,
    pub reverb_damp: f32,
    pub reverb_predelay: f32,
}

#[serde(default)]
pub struct GlobalMix {  // on SavedState and on the rack document
    pub reverb_on: bool,
    pub reverb_size: f32,
    pub reverb_damp: f32,
    pub reverb_predelay: f32,
    pub master: f32,
}
```

- Every field defaults, so a **v14 file loads at exactly the sound it has today**: sends 0, pan 0, master 1.0.
- `sanitize` clamps pan to −1…1, sends to 0…1, the reverb parameters to the range each knob can reach, and the master to the
  knob's curve; a NaN becomes the default rather than a silent mute.
- **Song and rack documents carry the mix; a bank does not** — a bank is patterns and the machine they were written for, and the
  mix is the rack's.
- `tests/persist.rs` gains the v14→v15 pin: a v14 byte string loads to a v15 state whose mix is all defaults, and a v15 file's
  bytes are pinned as the rest are.

### Tests that make it safe

- **Unit, the bus**: a centred strip sums L = R at unity; a hard-left strip is silent in R; a pre-fader send is unaffected by the
  fader and by mute, and a post-fader send follows the fader and dies with mute; the linked limiter takes `max(|L|,|R|)` per sample
  and gives one gain to both; a mono output folds `(L+R)/2`; the meter matches the block's post-mute peak and a muted strip's meter
  reads zero.
- **Unit, the reverb**: a bypassed instance outputs exact silence; a zero send with a dead tail skips; `on` cleared then set does not
  replay the old tail; the tail survives a `reconcile` that adds or removes *another* device; a removed device's reverb fades over
  50 ms while it decays and is gone after it, with no discontinuity at either end; the orphan pool never allocates.
- **Unit, the engine change**: `the_engine_output_does_not_move_when_the_volume_does` compares the engine's own output, sample for
  sample, with the mixer's gain applied where the engine's used to be; a drum device keeps today's ramp-only behaviour (the snap is
  the 303's); a fader moved on a stopped 303 takes effect at once.
- **`tests/no_alloc.rs`**: green, and the steady-state allocation count unchanged.
- **Panel live** (`tests/mixer_live.rs`, `tests/common` harness): `MIX` swaps the face and the machines are gone; a fader drag
  writes `SharedState::volume` (the same atomic the knob writes — the "one level" claim, as a test); the PRE/POST key flips
  `verb_pre`; the reverb `ON` key flips its atomic; clicking a strip selects that device; a meter segment lights when the peak
  atomic is set; `Escape` leaves the mixer when no card is up.
- **Persist**: the v14→v15 pin above, plus sanitize's clamps.
- **Ear**: `EAR_TESTING.md` gains the mixer: with every send at zero and pan centred, a song must sound as it did; then the same
  bar with one strip's verb send opened and its `SIZE` swept.

### Efficiency, in numbers

- Five reverbs at 48 kHz: ~1 MB of delay lines, allocated once. Per sample, a Freeverb is ~30 multiply-adds per channel, so ~3 M
  ops/s per instance, ~15 M ops/s for all five — well under 1 % of a modern core, and silent when bypassed or decayed.
- The machines are untouched: no per-sample work is added outside the reverb and the pan/limiter gains.
- Per block: one atomic read per parameter (already the pattern), one atomic store per meter, and no allocation.
- The pan and fader gains are multiplied in the existing sum loop; the stereo sum adds one more buffer pass.

## What is left to the builder

- The exact comb and allpass tunings and the `SIZE`/`DAMP` curves; the pre-delay's taper; the meter's fall-off and segment count.
- The strip's proportions inside 183 × 262 px, the fader's travel and hit area, the drag's pickup rule, the knob sizes in the
  reverb band, and which of `SIZE` / `DAMP` / `PRE-DELAY` is which reading left to right.
- The words: `VERB`, `GLB`, `PRE`, `POST`, `MIX`, `TRACK REVERB`, `GLOBAL REVERB` are what the mockups say; the tip catalogue's
  entries for them are the builder's to write in the house style.
- The order `Escape` gives things up in, and whether `MIX` is lit or plain while the mixer is up.
- Whether the strip's send knobs are drawn at all on a narrow window — they must be; the layout has the room at every scale the
  panel supports (`ui::layout::scale`, 0.65 … 1.6).

## What lands with it

- `docs/guide`: a new page `24-the-mixer.md` (the face, the strips, the two sends, the two reverbs, what pre/post means), a row in
  `SUMMARY.md`, the cross-reference from `05-the-three-cards` and `20-reference`'s control table, the reference page's new words,
  and a screenshot taken the documented way (`pre-defined state, fresh data dir, Xvfb, 1960×1340`).
- `plans/future/wishlist.md`: the master-fader entry leaves (this round gives it a home); two entries arrive — **per-voice drum
  sends** and **teaching the mixer to a controller** — each with what would have to move.
- `EAR_TESTING.md`: the mixer's ear check.
