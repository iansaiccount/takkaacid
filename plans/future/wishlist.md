# Wishlist — ideas that have not earned a round yet

Nothing here is promised or designed. An idea lands here when it is worth remembering and not worth a plan; it leaves when it gets a
design doc and a numbered plan in `plans/phase N/`. One entry per idea: what it would do, why it is not being done now, and what in
today's code would have to move for it.

**An entry that shipped has left this file.** Phases 1 to 14 are done, and each phase directory keeps the reasoning for what it decided —
`plans/phase 13/` still says why an insert folds to mono, `plans/phase 14/03-the-keys-tap.md` still says why the key's tap belongs to the
listener. What is below is what is left, in rough order of what a round would cost.

**The sampler has left too, and shipped**: it earned `plans/phase 15/` — a design, a plan and sixteen factory patches — which is what
"leaves" means for an entry that earned its round, and the guide's page 26 is what a player reads.

## The next round, most likely

### Compressed imports — `MP3` and `FLAC` (decided: phase 17)

**Decided by the player on 2026-12-13**, while phase 16 was being executed: a WAV is what the sampler can bring in today,
and a player's file is not always a WAV. The round is small **because the format is input-only**: `patch_library::land_one`
decodes the chosen file, shapes it and writes a **WAV** into the patch's folder, so nothing downstream — the zones, the
audio path, the save file — ever sees a compressed file. There is no new playback path and no new save-file field.

**What would have to move.** `wav::decode` is a hand-written RIFF reader with `resample` inside it; compressed needs a real
decoder, so `decode_any(bytes, rate)` sniffs the container and hands WAV to `wav::decode` (keeping the pool, the kits and
the 29 measured roots on the decoder they are pinned against). The recommendation is **`symphonia`**, feature-gated to
`mp3` + `flac` — pure Rust, no C toolchain, one path for both — and its cold-build cost measured before it is accepted,
because `AGENTS.md` records what a careless dependency does to this tree. Three consequences that are decisions, not
details: `ImportError::Undecodable` prints *"is not a WAV file this build can read"*, which phase 16 pinned in
`check.sh`, so that sentence, the pin and the page move together; the `rfd` filter gains `mp3` and `flac`; and the design's
non-goal line changes with a sentence saying why. Tests need small committed fixtures (CC0 or synthesised) — a test that
shells out to `ffmpeg` would fail on a machine without it. MP3 carries ~50 ms of encoder delay at the head, which the
import's attack trim already removes.

### A sample's start, length and loop points — a real sampler's trim (asked for 2026-12-13)

**The player's words:** "In a future phase I will have to be able to pick the start, length and loop sections like any
other sampler." They are right, and phase 16 is where the gap became visible: it makes those three decisions **for** the
player, once, at import.

**What exists today, and why it cannot do this.** `Zone.looped` is a `bool` that wraps the *whole* file — phase 15's
ruling, because a `bool` carries no region. So the import bakes its decisions into the bytes: `patch_library::shape` trims
the attack, cuts a loop at a zero crossing, blends the seam, fades the tail and peak-normalises, then writes a new WAV into
the patch's folder. The patch document records a file name and a root; the file is already what the import decided. Nothing
downstream can move a loop point because there are none to move.

**What would have to move — and the point of no return is where the trim lives.** Either the file stays as it was recorded
and the *document* carries the region (`start`, `end`, `loop_start`, `loop_end` in samples, per zone), or the face writes a
new shaped file on every edit, which is a save-shaped operation behind a drag. The first is the one every sampler has, and
it is the one to take:

- `sampler::Zone` gains a region; `voice.rs`'s sample `Source` stops wrapping the whole file and wraps `loop_start..
  loop_end`, which is a change to the one seam phase 15 was built around (`Source::Sample` and its `position`/`ratio`).
- `SavedPatchZone` gains the four numbers, so `patch.json` changes — a library-document change, and the document is a
  contract (`AGENTS.md`), so it needs its own migration and a test.
- The import stops doing the surgery and keeps the recording whole: `shape`'s trim, seam and fade move from *import* to
  *playback* or are dropped. Peak normalisation has to stay somewhere, because it is the one thing that cannot be a field.
- **The face is the expensive half and the player's to decide**: the sampler's band is the nine-cell LFO row with the
  performance row under it, and the seven knobs are full. A trim editor wants a waveform and drag targets — a page, a card
  with a zoomed picture, or a row of four dials in a card. The design's non-goal ("a face that needs a page") was written
  before anybody had a file to trim; that non-goal is what this round would overrule, deliberately.
- It follows that the "no zone editor" non-goal goes with it: a region per zone *is* a zone editor's first field.

Cheap first slice if the whole thing is too big for one round: **loop points only** on a zone, set from the card, with the
start and the length left as the import's. That is one seam, one document field, and a card that already exists.

### The master's clip light, and a master volume that survives a load

Two gaps in the master the compressor round found and deliberately left: nothing on the console says the mix **clipped**, and the master
volume knob is not in the saved file — the output level is the interface's, so it is `DEFAULT_VOLUME_KNOB` after every launch.

**What would have to move.** The clip light is one `AtomicBool` written by the master's block (the mix went over full scale *before* the
limiter, which is what a clip light means) and read by the master column's lamp; a limiter that never clips the light out would be a light
that never comes on, so the light has to watch the pre-limiter sum. The volume is a `SavedState` field, and a `SAVE_VERSION` bump with a
`serde(default)` at `DEFAULT_VOLUME_KNOB`, because a file written before it must open at unity rather than at zero. Both are small and
both want a design pass on where a "master" ends: the knob is the interface's today because the audio thread is opened by `main`, and
saving it makes it the song's.

### A compressor with makeup gain

`COMPRESSOR` has no makeup knob on purpose — the slot's send knob is the makeup in `SEND`, and the wet/dry mix is in `INSERT`, so the level
is already in the hand. What that costs: a heavily compressed strip cannot be **brought back up** without moving the fader, which also
moves its four sends, and a ducker's pumping cannot be exaggerated past the ratio without the strip also getting quieter.

**What would have to move.** A fourth knob the kind's three slots have no room for, or a second page per row; a `makeup` number in the
engine (it is one multiply on the detector's gain, `Compressor::gain()` already returns it); and a saved field per slot, which is the third
`SAVE_VERSION` bump in a row for one knob. The band's shape — three knobs and at most two keys, whatever the kind — is the thing that stops
it, and that shape is worth more than the knob.

### Solo

Mute exists; solo is the other half of a mix, and it is not simply "mute everything else" — it needs a remembered mute state per device so
that un-soloing restores what was muted by hand, not by solo. Cheap once `SharedState::mute` exists: a `Rack::solo: Option<usize>` and a
derived mute in `sync_transport`-adjacent code.

## The console


### A pre/post switch per send — the console's one asymmetry

Asked for while the send tap was being fixed: a delay could not be thrown with the fader down, and one pair of keys decided four sends. The
fix gives the pair to all four; a DAW gives each send its own, which is the honest shape and the one a player who has mixed elsewhere will
look for first.

**Why not now.** The strip is 183 × 262 design pixels and its send row is four knobs in 34 px. Four switches need somewhere to live: a key
beside each knob does not fit at 0.65×, and a menu or a page per strip is the picker round's face, not this one's. One pair was what the
face could hold, and it is what the fixed rule says.

**What would have to move.** `SharedState::sends_pre` becomes four `AtomicBool`s — or one per *slot*, since a track chooses what its slots
are and a slot list that carries its own tap is the better shape: the slot list already says which sends a track has, and a per-slot tap is
a field on that list rather than four fields on every strip. `persist::Mix` grows the same fields (a `SAVE_VERSION` bump, or a slot list that
carries them), `audio::mixer::render_slot` computes one `tapped` per send instead of one for the strip, and the tips gain an entry per tap.
The face is the expensive half and the player's to decide: four small keys, a long-press menu on each send knob, or a per-send page behind
the band.

### A delay that can run away — self-oscillation

Decided by the player: "self oscillation later". Phase 11's `FDBK` stops at `0.95`, below unity at every frequency, so a delay always decays
and a knob cannot be asked for a howl.

**Why not now.** A loop gain above one grows without bound: reaching a *level* rather than a runaway needs a nonlinearity in the loop, and
every nonlinearity makes the stability question a different one. `TONE`'s one-pole and the fixed high-pass would have to be analysed with it,
and the answer depends on the input level, which is the point of a self-oscillating delay and also the reason it cannot be tested with the
assertions this round's delay tests use (an echo that decays).

**What would have to move.** A soft-clip in the loop — a `tanh` or a bounded saturator — placed before the feedback multiply, and a stability
test that drives the loop with a burst and asserts the *level* it settles at rather than that it decays; `MAX_FEEDBACK` becomes a decision
(`1.0` and above means "this mode is on"); the panel's `FDBK` knob needs a detent where the loop starts to sing so the player can find it;
and the book needs a paragraph about a delay that becomes a drone, because a knob that can make a sound forever is a thing to warn about
rather than to hide.

### Per-voice sends on the drum machine

Each of a drum device's sixteen voices gets its own send into that track's reverb, so KICK can stay dry while SNARE and CLAP bloom — the move
that makes a drum machine sit in a record. Round 1 of `plans/phase 10/01-the-track-mixer.md` sends at the machine, and leaves the voice sum
tap-able so this is an addition rather than a rewrite.

**Why not now.** The mixer's first round is a console with one effect at machine level; a per-voice send means sixteen more values per drum
device, a page of controls on a 406 px face, and a second tap inside the drum machine, all at once.

**What would have to move.** `Sequencer::render` sums the sixteen voices into the block today; it would take a per-voice send mix (sixteen
ramped gains) and produce the dry sum and a send sum, or render the voices into the send as well. The device document grows sixteen values
per drum device (in the mix, not in the kit: a kit is a sound library, a send is a mix), and the mixer face grows a voice page — sixteen send
knobs, or a row per voice with the voice's own pre/post, which is the sane simplification to one switch per machine.

### Teaching the mixer to a controller

Faders, pans and sends learnable the way the seven knobs are, so a box with real faders can mix instead of a mouse. Not in round 1 of
`plans/phase 10/01-the-track-mixer.md`, which keeps the mixer mouse-only: the learn map is built for eleven controls and sixteen more would
reshape it for a round that is meant to be about the console.

**What would have to move.** `midi::cc::factory_cc` answers a `u8` for every `CcTarget`, and `LEARNABLE` (eleven) plus `SharedState::cc_map`
are sized from it and saved. Four faders, four pans and eight sends are sixteen more targets, so `factory_cc` has to become an `Option<u8>` —
a learn target with no factory number is a new idea — and `LEARNABLE`, `OUTSIDE_THE_ROW`, `DEFAULT_CC` and every saved `cc_map` change shape
with it. `cc::mapped()` and `mapping_lines()` generate the help card from that pairing, and would then have to draw a control that has no
number yet.

## The machine

### A rate change must not undo the player's mutes

Re-decoding every drum device's kit at a new sample rate (`main`'s rate-change arm) goes through `load_kit_now`, which is a **load** and calls
`SharedState::adopt_kit` — so the kit's own `mute` flags become the mask again, and the player's shift-clicked mutes come back to life when
they switch audio device. That call is right for a kit the player picked and wrong for a kit being re-decoded; phase 4's task 8 made it
audible, because before that the mask reached no machine.

What would have to move: `load_kit_now` grows the one thing it is missing — whether this is a load or a re-decode — or the rate-change arm
publishes with `set_kit` (the edit path, which keeps the mask) and leaves the first load on `adopt_kit`. It is `main`'s, which has no test,
so paying it means the rate-change arm leaving `main` for a function a test can call.

### A synthesized 808 kick, rather than a recording of one

**What it would do.** Give the `808` kit a kick built the way the machine built it: a pitch-swept sine (about 120 Hz down to 50 Hz in 40 ms)
with a short click on top, peak-normalised and faded like every other file. It keeps an 808's pitch *and* its attack, which none of the kicks
auditioned from Sonic Pi's set has in both at once (VCSL's bass drums were not auditioned).

**Why not now.** The `808`'s kick was a 40 Hz sine nobody could hear (plan 03, `plans/phase 4/03-the-kick-and-the-voice-keys.md`); `bd_fat`
fixed the report with a recording, which is the smaller change and keeps `CREDITS.md`'s claim true — every file in `kits/` is a recording from
Sonic Pi's set or VCSL, and the page says there are two collections. A synthesized file is a third provenance kind.

**What would have to move.** `refresh.py` grows one branch that writes a voice from code instead of fetching it, and the credits generator
learns to print "synthesized by this script" for that row with the sweep's numbers beside it.
`every_factory_kick_is_audible_above_the_sub_bass` in `tests/kits.rs` already holds whatever lands.

### The drum machine's gain, and the snap it cannot take

`Engine::set_volume` jumps its smoother when nothing is playing and the drum machine's gain always ramps (`audio::renderer::apply_volume`), so
a VOLUME moved on a stopped drum device fades the next `HIT` in over its 10 ms where a 303 would start at level.

What would have to move: `Drums` needs to answer the same question the engine answers — `Engine::is_playing_something()` is only half of it,
and the condition `set_volume` actually snaps on is `!playing && !voice.is_active()`, so the machine needs both a "the transport is not
running" and a "no voice is sounding" answer over its sixteen voices and its sequencer — and then `apply_volume` takes them and snaps, exactly
as `Engine::set_volume` does. It is deferred because it is one more predicate with no consumer until something else needs it, and because the
fade it costs is 10 ms of a hit that was just pressed. The test that would see it does not exist yet: it needs the transport **stopped**
(which is when the snap fires, and which `the_volume_knob_sets_a_drum_devices_level` is not — its rack is playing), a `HIT` requested in the
block the knob moves, and the hit's opening level compared against its settled one.

### A drum voice takes no controller, so `LEARN` has half a face on one

`LEARN` is on every face, `VOLUME` answers it on both, and a drum machine's seven dials, filter key and `HIT` do not: there is no
`midi::cc::CcTarget` for a drum voice (the spec's non-goal), so pressing `LEARN` on a drum face and clicking a dial picks nothing. The dials
now stand still while it is choosing — a drag used to turn the voice and, on a factory kit, copy the whole kit under a free name — but the key
still reads as if the face could be taught.

**What would have to move.** Either a `CcTarget` per voice (a filled extension of `midi::cc`, a mapping from `Drum` to a controller number,
and the renderer reading sixteen more CCs — the round that also gives the machine MIDI pads), or hiding `LEARN` on a drum face the way the
303's rows are hidden, which is a face change and therefore the player's call. Until then the page says which of the two it is (page 22:
"`LEARN` has nothing to teach here").

### The retired `Arc<Kit>` is freed on the audio thread

`audio::renderer`'s module doc names it: when a kit is swapped, the mixer's copy of the old `Arc<Kit>` drops its last reference during the
render call, and `tests/no_alloc.rs` counts allocations, so it cannot see a **free**. It happens once per published kit, which a dial drag
makes once per value — a small, bounded cost on the audio thread that is deliberate and written down rather than hidden.

What would have to move: publish on pointer release rather than per frame (a `response.drag_stopped()` arm in `ui::kits::edit`), or hand the
retired `Arc` back to the UI thread through a slot the callback only ever pushes to and never frees. Either is a change to `ui::kits::edit`,
which is the one seam a kit edit goes through.

### Per-device audio outs (stems)

One cpal stream and an app-side mix is the phase 2 design, and stems would ride on it: `Mixer` already renders each device into its own block
before summing, so a multi-channel device config plus one channel pair per device is the work. It would need `audio::Opened` to stop
duplicating mono to every channel.

## The song

### The arrangement — a song that says what plays when

Decided by the player while phase 5 was being planned: in future a song carries an **arrangement** — a sequence of sections over bars, each
naming a bank and a pattern, so the rack plays a tune rather than one pattern repeated. It is the "whole song like a normal DAW" the player
asked for, and the half of it the song document cannot hold yet: phase 5's song is the rack *saved*, this is the rack *composed*.

**Why not now.** Nothing in the engine sequences patterns over time. `pattern_swap::swap_now` advances one device's current pattern within its
own bank at the bar, and that is the only thing that changes a pattern; there is no section, no timeline, and no face with room to show one —
the tape deck's row is full and the step row is the editor.

**What would have to move.** An `Arrangement` in `acid-core` — sections of N bars, each a bank and a pattern — and the clock asking it which
pattern to play at the bar instead of the device's own index; `pattern_swap` is the seam. A face to write and see it, which is the expensive
part and the player's to decide. And an `arrangement` field on `SavedState`, which is a `SAVE_VERSION` bump. Whether it takes a phase number,
and where it sits in the queue, is the player's to say.

### A global transport, with racks under it

Phase 2 keeps `playing` and `tempo_bpm` on the rack, because there is one rack. The next dimension is several racks, and the player's shape
for it is: **scoop the transport out into a global** — start, stop, tempo, MIDI clock — with each rack keeping a *sub-transport* of its own,
which is where looping would live (a rack looping bars 5–12 while the song runs on).

What would have to move:

- Phase 2 already writes the rack's transport as two atomics (`Rack::playing`, `Rack::tempo_bpm`) plus `sync_transport`, which fans them out
  to the devices. Hoisting them means a `Transport` struct owning those atomics, racks holding a reference to it, and `sync_transport`
  becoming the transport's job for every rack it owns. The fan-out is the seam, which is why phase 2 does not scatter `playing` writes
  through `main`.
- A rack sub-transport (loop in/out, its own play state) means the sequencer learns a loop range. `Clock::restart` and `Sequencer::start_at`
  are the two functions that already exist for seeking; a loop is a seek at the out point.
- The panel gets a second strip: racks across the top, devices inside the selected one. That is the strip in `ui/strip.rs` nesting inside
  itself one level, which is why the strip is one module and not painted inline in `draw_panel`.

## Settled, and kept so it is not re-argued

### Pattern length per device — the answer is no length field

**The player's ruling (phase 7).** There is no length separate from the grid. A pattern is always one bar; a "short pattern" is one whose
later steps hold nothing to play, so the bar keeps its length and the empty keys are where the next notes go. Changing to a narrower grid
**stops playing** the outer steps and **keeps** them, so widening plays them again. That is
`plans/phase 7/02-a-grid-change-keeps-the-notes.md`, and it is done. A device whose bar is not the bar is unanswered by design: none is
offered.

### Why the shipped entries are not here

They left this file when they shipped, and each phase directory keeps the reasoning: the whole-rack save and the rack file
(`plans/phase 5/`, `plans/phase 8/`), refusing a newer file (`plans/phase 7/`), the inserts and with them the answer to "a mix knob per
slot" (`plans/phase 13/`), the picker (`plans/phase 12/`), the mixer and its console (`plans/phase 10/`), and the compressor with its
key and its tap (`plans/phase 14/`), and the sampler with its patch box and its two LFOs (`plans/phase 15/`). A device drag, a device
duplicate and a new drum machine arriving on the 808 shipped in the rounds
that named them, and `kits::DEFAULT_FACTORY_KIT` is the constant the last of those asked for.
