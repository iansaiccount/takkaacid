# Wishlist — ideas that have not earned a round yet

Nothing here is promised or designed. An idea lands here when it is worth remembering and not worth a plan; it leaves when it gets a
design doc and a numbered plan in `plans/phase N/`. One entry per idea: what it would do, why it is not being done now, and what in
today's code would have to move for it.

**An entry that shipped has left this file.** Phases 1 to 14 are done, and each phase directory keeps the reasoning for what it decided —
`plans/phase 13/` still says why an insert folds to mono, `plans/phase 14/03-the-keys-tap.md` still says why the key's tap belongs to the
listener. What is below is what is left, in rough order of what a round would cost.

## The next round, most likely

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

### A stereo strip — an insert that keeps its width

Phase 13 gave a slot a **routing**, and an inserted slot's return is **folded to mono**. That is the one thing inserts cost: a `CHORUS` or
a `PHASER` inserted is not wide, because the console's strips are mono until their pans. Those two kinds stay better **sent**, where the
return is stereo and the width is the point — but a player who wants a phaser *in line* and still wide cannot have both today.

**What would have to move.** The strip becomes stereo from the insert onward: the machine's mono output is duplicated, each insert's return
arrives as a stereo pair instead of a folded sum, and then **every stage downstream is re-argued** — the mute's ramp (one gain over two
channels), the meter (one number or two?), the pan (a balance law built for a mono source), the `PRE`/`POST` tap, and all four sends, each
of which feeds a **mono-in** engine and would have to fold the stereo tap back down before it can be sent. The rack's two slots and every
effect in the catalogue are mono-in, so the fold would not disappear; it would move. The face barely changes and the audio path nearly all
of it does, which is why the mono fold came first.

**What it buys.** The two wide kinds in line with the channel — the only effects whose reason is a difference between the ears — and an
insert that does not quietly change a song's image when it is switched on.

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

### A third device type — the sampler

`device::DeviceKind` is a two-entry catalogue (`ACID`, `DRUMS`) with an exhaustive `match`, on purpose: adding a variant fails to compile
wherever a decision is owed. The drum machine was the first second type, and it landed as `audio::renderer::Machine` — an enum inside
`AudioRenderer`, one arm per kind — rather than as the `Box<dyn Voice>` trait object this entry used to imagine: two kinds of machine are an
enum with every arm written out, and a trait object earns its place at the third, when the arms stop fitting on a screen. When that third kind
arrives, the trait is the shape to reach for, and the enum stays as the front door that says which one. Note where it lives: not on
`device::Device` (`state`, `bank`, `inputs`, `number`, `name`, `scheme`) but in `audio::renderer::AudioRenderer`, one per mixer slot, built
from the `kind` the device's `SharedState` carries.

A **sampler** is the kind that would earn it: recorded sound, pitched from the keyboard, under the same sequencer, transport and rack.

**Why not now.** It is the trait object built for the first time, and it is the first thing in the project that has to read a file the player
chooses and hold it in memory while the audio thread reads it.

**What would have to move.** The audio callback allocates nothing and holds no locks (`tests/no_alloc.rs` is the gate), so a sample cannot be
loaded on the audio path: it arrives as an `Arc` swapped in through an `ArcSwap`, decoded off-thread, with a rule for when a half-loaded
sample is allowed to sound — not at all, or the previous one until the new one is whole. Memory is the other half: a bank of samples is the
first thing here that can exhaust a machine, so the count and the length need limits the way devices do. Decoding is a new dependency in
`acid-core`'s clean dependency graph, which is a decision about where the sampler lives, not a detail of its implementation.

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
key and its tap (`plans/phase 14/`). A device drag, a device duplicate and a new drum machine arriving on the 808 shipped in the rounds
that named them, and `kits::DEFAULT_FACTORY_KIT` is the constant the last of those asked for.
