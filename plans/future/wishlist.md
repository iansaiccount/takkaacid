# Wishlist — ideas that have not earned a round yet

Nothing here is promised or designed. An idea lands here when it is worth remembering and not worth a plan; it leaves when it
gets a design doc and a numbered plan in `plans/phase N/`. One entry per idea: what it would do, why it is not being done now,
and what in today's code would have to move for it.

The player has since put the next five rounds in an order — the section at the end records it. Ordered is not designed: each of
those entries says what the phase is and what would have to move, and none of them is a commitment to a shape.

## Decided, and since shipped

This section holds entries that were decided in an earlier phase and landed in a later one. The reasoning stays because it is why
the shapes are what they are; the heading and the first line say where each one shipped.

### Save the whole rack — **done, phase 5 round 01**

Shipped in `plans/phase 5/01-the-whole-rack.md`: `SavedState::devices` carries every machine, the flat fields stayed device 1's
mirror, `SAVE_VERSION` went to 12, and the picker card's footnote went away. Agreed during phase 2 and deliberately deferred
until then: phase 2 saved the first device only, so device names and every device past the first were lost on restart.

The round that lands it: `SavedState` gains `#[serde(default)] pub devices: Vec<SavedDevice>` where `SavedDevice` holds
`{ name, kind, inputs, bank, knobs }`; the flat fields (`bank`, `knobs`, `bpm`, `swing`, `midi_input`, `cc_map`, `kit`) stay as
device 1's mirror so a file written by a build before this round still loads as a one-device song and a file written by this
build still opens in an older build with device 1 intact. **`SAVE_VERSION` goes to 12** — the drum machine's kit took 11, so
the rack round is 12 — and `tests/persist.rs` gains the new pin next to the old
one, and the picker card's footnote goes away. `sanitize` learns to repair a `devices` list the way it repairs a bank:
one device minimum, at most `MAX_DEVICES`, names made distinct.

### Load and save a rack of its own — **done, phase 8 round 01**

Shipped in `plans/phase 8/01-the-rack-file.md`: `RackDocument`, `save_rack`/`load_rack`, the `RACKS` chip on `BANKS`, and the
never-overwrite rule the songs have. A recall replaces every machine and leaves the song's name and the tempo alone.

Decided by the player while phase 5 was being planned: a rack — the machines, their patches, their banks, their kits, their
ports and their names — becomes a document of its own, written and read without a song around it. It is **not** *Save the whole
rack* above, which is about a song carrying every device; this is a **preset**: build four machines, save the rack, recall it.

**Why not now.** Phase 5 lands the two documents a player needs first — a bank and a whole song — and a rack file is a third
shape of the same bytes with questions of its own that the song does not ask: what a recall does to the song that is open
(replace its rack, or merge into it), and whether the file keeps the song name and transport. Phase 5's job is to make the song
format right once, and a rack file is that format with fields removed.

**What would have to move.** The song document (`SavedState::devices`, *Save the whole rack*) is the shape a rack file reuses:
that list, the knobs and the kits, and no transport and no song name — so it lands after the song, never before. `persist` grows
`save_rack`/`load_rack` beside `save_song`/`load_song`, with the same `sanitize` pass and the same "never overwrite" rule
`import_song` has, and the dialogs stay in `main`. **Phase 5 draws the buttons and wires nothing:** the place on the face is
found and labelled once, and the buttons refuse with a notice naming the round that will make them work.

### Inserts — an effect in the channel rather than beside it — **done, phase 13**

Shipped in `plans/phase 13/02-inserts-and-the-mix-plan.md`: `effects::Routing` (`SEND`/`INSERT`), a routing byte on every slot at
`SAVE_VERSION` 18, the insert in `render_slot` after the strip's EQ and before its mute with the return folded to mono, and the
picker's routing key. The question was asked while the picker was being designed — *"should we make the track effects inserts too
rather than sends with dry/wet?"* — and answered **no, for that round**, because a slot was a send, there was no fourth position on
the row for a mix, and a mono strip cannot take a stereo return. All three were answered in the end without a fourth knob: the
strip's own send knob became the insert's wet/dry mix, the return folds to mono, and the stereo strip is the entry below.

What the entry said would have to move, and did: a routing switch per slot in `SavedSlot` (a bump), `render_slot` rendering the
insert after the EQ and before the mute, and a crossfade rather than a clear on a routing change — the panel's card is the switch.
The fourth control did **not** arrive: `TRK1`/`TRK2` have a second reading instead, and the row keeps its three knobs.

### A mix knob per slot — **answered, by the insert's second reading**

A send sets the wet level against a dry that is always at unity: the right control for a room, an echo or a shimmer, and the wrong
one for a drive someone wants to keep the clean transient under. Phase 13 answered it without a fourth knob: a slot that is
**inserted** puts the same send knob in the wet/dry position, and a slot that is **sent** keeps it as a level. One control, two
readings, exactly as `FREE`/`SYNC` already works on the delay. The face is unchanged and every kind kept its three captions.

## The save file

### A file from a newer build is refused, not relabelled — **done, phase 7 round 01**

Shipped in `plans/phase 7/01-refuse-a-newer-file.md`: `LoadError::Newer { version, path }` from one `load_document`,
`Opened { state, first_run, refused }`, the autosave **and quit** saves gated on the refusal, a notice naming the version,
and `load_song` / `import_song` through the same rule. `SAVE_VERSION` is 14. Kept here as the record of what it was.

**What it would do.** `persist::open`, `load_song` and `import_song` compare a document's `version` with `SAVE_VERSION` and
refuse one that is newer, naming the version it found — instead of today's behaviour, where `upgraded` stamps its own version
over whatever it read and the next save quietly rewrites a newer document as an older one. Phase 4's spec names this exact
loss as a risk: "a version-9 build reading a version-10 file loses the drum steps silently, which `SAVE_VERSION` is there to
prevent." The number does not prevent it today; nothing reads it before `upgraded` overwrites them.

**Why not now.** Phase 4's task 2 bumps the version to 10 and pins it in `tests/persist.rs`, which is what a bump has to do.
Teaching the load path to refuse is a behaviour change to the one path every file goes through, and it needs a decision the
bump does not: what the app opens instead of the file, and what it says about it.

**What would have to move.** `persist::load` already returns a `Result`, so the refusal is a new error variant naming the
version and the file; the decision is in `open`, whose rule is "a wrong save file means start again, so the app always opens".
A newer file needs the second face of that rule — a first run, and a `PanelState::notice` on the status line saying the file was
newer than this build. `import_song` and `load_song` follow it. The comparison belongs in `persist`; the notice and its live test
belong with the panel.

## Transport and racks

### A global transport, with racks under it

Phase 2 keeps `playing` and `tempo_bpm` on the rack, because there is one rack. The next dimension is several racks, and the
player's shape for it is: **scoop the transport out into a global** — start, stop, tempo, MIDI clock — with each rack keeping
a *sub-transport* of its own, which is where looping would live (a rack looping bars 5–12 while the song runs on).

What would have to move:

- Phase 2 already writes the rack's transport as two atomics (`Rack::playing`, `Rack::tempo_bpm`) plus `sync_transport`,
  which fans them out to the devices. Hoisting them means a `Transport` struct owning those atomics, racks holding a
  reference to it, and `sync_transport` becoming the transport's job for every rack it owns. The fan-out is the seam, which
  is why phase 2 does not scatter `playing` writes through `main`.
- A rack sub-transport (loop in/out, its own play state) means the sequencer learns a loop range. `Clock::restart` and
  `Sequencer::start_at` are the two functions that already exist for seeking; a loop is a seek at the out point.
- The panel gets a second strip: racks across the top, devices inside the selected one. That is the strip in
  `ui/strip.rs` nesting inside itself one level, which is why the strip is one module and not painted inline in `draw_panel`.

### Solo

Mute exists; solo is the other half of a mix, and it is not simply "mute everything else" — it needs a remembered mute state
per device so that un-soloing restores what was muted by hand, not by solo. Cheap once `SharedState::mute` exists: a
`Rack::solo: Option<usize>` and a derived mute in `sync_transport`-adjacent code.


### Per-voice sends on the drum machine

Each of a drum device's sixteen voices gets its own send into that track's reverb, so KICK can stay dry while SNARE and CLAP
bloom — the move that makes a drum machine sit in a record. Round 1 of `plans/phase 10/01-the-track-mixer.md` sends at the
machine, and leaves the voice sum tap-able so this is an addition rather than a rewrite.

**Why not now.** The mixer's first round is a console with one effect at machine level; a per-voice send means sixteen more values
per drum device, a page of controls on a 406 px face, and a second tap inside the drum machine, all at once.

**What would have to move.** `Sequencer::render` sums the sixteen voices into the block today; it would take a per-voice send mix
(sixteen ramped gains) and produce the dry sum and a send sum, or render the voices into the send as well. The device document
grows sixteen values per drum device (in the mix, not in the kit: a kit is a sound library, a send is a mix), and the mixer face
grows a voice page — sixteen send knobs, or a row per voice with the voice's own pre/post, which is the sane simplification to
one switch per machine.
### Teaching the mixer to a controller

Faders, pans and sends learnable the way the seven knobs are, so a box with real faders can mix instead of a mouse. Not in round
1 of `plans/phase 10/01-the-track-mixer.md`, which keeps the mixer mouse-only: the learn map is built for eleven controls and
sixteen more would reshape it for a round that is meant to be about the console.

**What would have to move.** `midi::cc::factory_cc` answers a `u8` for every `CcTarget`, and `LEARNABLE` (eleven) plus
`SharedState::cc_map` are sized from it and saved. Four faders, four pans and eight sends are sixteen more targets, so
`factory_cc` has to become an `Option<u8>` — a learn target with no factory number is a new idea — and `LEARNABLE`,
`OUTSIDE_THE_ROW`, `DEFAULT_CC` and every saved `cc_map` change shape with it. `cc::mapped()` and `mapping_lines()` generate the
help card from that pairing, and would then have to draw a control that has no number yet.

## Machine

### A third device type

`device::DeviceKind` is a two-entry catalogue (`ACID`, `DRUMS`) with an exhaustive `match`, on purpose: adding a variant
fails to compile wherever a decision is owed. The drum machine was the first second type, and it landed as
`audio::renderer::Machine` — an enum inside `AudioRenderer`, one arm per kind — rather than as the `Box<dyn Voice>` trait
object this entry used to imagine: two kinds of machine are an enum with every arm written out, and a trait object earns its
place at the third, when the arms stop fitting on a screen. When that third kind arrives, the trait is the shape to reach
for, and the enum stays as the front door that says which one. Note where it lives: not on `device::Device` (`state`,
`bank`, `inputs`, `number`, `name`, `scheme`) but in `audio::renderer::AudioRenderer`, one per mixer slot, built from the
`kind` the device's `SharedState` carries.

### A rate change must not undo the player's mutes

Re-decoding every drum device's kit at a new sample rate (`main`'s rate-change arm) goes through `load_kit_now`, which is a
**load** and calls `SharedState::adopt_kit` — so the kit's own `mute` flags become the mask again, and the player's
shift-clicked mutes come back to life when they switch audio device. That call is right for a kit the player picked and
wrong for a kit being re-decoded; phase 4's task 8 made it audible, because before that the mask reached no machine.

What would have to move: `load_kit_now` grows the one thing it is missing — whether this is a load or a re-decode — or the
rate-change arm publishes with `set_kit` (the edit path, which keeps the mask) and leaves the first load on `adopt_kit`. It
is `main`'s, which has no test, so paying it means the rate-change arm leaving `main` for a function a test can call.

### A synthesized 808 kick, rather than a recording of one

**What it would do.** Give the `808` kit a kick built the way the machine built it: a pitch-swept sine (about 120 Hz down to
50 Hz in 40 ms) with a short click on top, peak-normalised and faded like every other file. It keeps an 808's pitch *and* its
attack, which none of the kicks auditioned from Sonic Pi's set has in both at once (VCSL's bass drums were not auditioned).

**Why not now.** The `808`'s kick was a 40 Hz sine nobody could hear (plan 03, `plans/phase 4/03-the-kick-and-the-voice-keys.md`);
`bd_fat` fixed the report with a recording, which is the smaller change and keeps `CREDITS.md`'s claim true — every file in
`kits/` is a recording from Sonic Pi's set or VCSL, and the page says there are two collections. A synthesized file is a third
provenance kind.

**What would have to move.** `refresh.py` grows one branch that writes a voice from code instead of fetching it, and the credits
generator learns to print "synthesized by this script" for that row with the sweep's numbers beside it.
`every_factory_kick_is_audible_above_the_sub_bass` in `tests/kits.rs` already holds whatever lands.

### A new drum machine arrives on the 808, on purpose

Decided by the player while phase 5 was being planned: a drum device nobody has given a kit to plays the **808**. It already
does, by an accident of order — `kits::fill_if_silent` hands a silent device `factory_kit(kits::default_name(), rate)`, and
`default_name()` is `FACTORY[0]`, which happens to be the 808 — so reordering the `FACTORY` table in `kits.rs` would change the
default and no test would say so.

**What would have to move.** `kits.rs` states the name — `pub const DEFAULT_FACTORY_KIT: &str = "808"`, with `default_name()`
returning it — and a test asserts that name is in `FACTORY` and is the kit a device added from the picker decodes. A constant
and a test, not a round: it can ride in phase 5's plan as a task of its own, or in any round that touches kits.

### The drum machine's gain, and the snap it cannot take

`Engine::set_volume` jumps its smoother when nothing is playing and the drum machine's gain always ramps
(`audio::renderer::apply_volume`), so a VOLUME moved on a stopped drum device fades the next `HIT` in over its 10 ms where a
303 would start at level.

What would have to move: `Drums` needs to answer the same question the engine answers — `Engine::is_playing_something()` is only
half of it, and the condition `set_volume` actually snaps on is `!playing && !voice.is_active()`, so the machine needs both a
"the transport is not running" and a "no voice is sounding" answer over its sixteen voices and its sequencer — and then
`apply_volume` takes them and snaps, exactly as `Engine::set_volume` does. It is deferred because it is one more predicate with
no consumer until something else needs it, and because the fade it costs is 10 ms of a hit that was just pressed. The test that
would see it does not exist yet: it needs the transport **stopped** (which is when the snap fires, and which
`the_volume_knob_sets_a_drum_devices_level` is not — its rack is playing), a `HIT` requested in the block the knob moves, and the
hit's opening level compared against its settled one.

### A drum voice takes no controller, so `LEARN` has half a face on one

`LEARN` is on every face, `VOLUME` answers it on both, and a drum machine's seven dials, filter key and `HIT` do not: there is
no `midi::cc::CcTarget` for a drum voice this phase (the spec's non-goal), so pressing `LEARN` on a drum face and clicking a
dial picks nothing. The dials now stand still while it is choosing — a drag used to turn the voice and, on a factory kit, copy
the whole kit under a free name — but the key still reads as if the face could be taught.

**What would have to move.** Either a `CcTarget` per voice (a filled extension of `midi::cc`, a mapping from `Drum` to a
controller number, and the renderer reading sixteen more CCs — the round that also gives the machine MIDI pads), or hiding
`LEARN` on a drum face the way the 303's rows are hidden, which is a face change and therefore the player's call. Until then
the page says which of the two it is (page 22: "`LEARN` has nothing to teach here").

### The retired `Arc<Kit>` is freed on the audio thread

`audio::renderer`'s module doc names it: when a kit is swapped, the mixer's copy of the old `Arc<Kit>` drops its last
reference during the render call, and `tests/no_alloc.rs` counts allocations, so it cannot see a **free**. It happens once per
published kit, which a dial drag makes once per value — a small, bounded cost on the audio thread that is deliberate and
written down rather than hidden.

What would have to move: publish on pointer release rather than per frame (a `response.drag_stopped()` arm in
`ui::kits::edit`), or hand the retired `Arc` back to the UI thread through a slot the callback only ever pushes to and never
frees. Either is a change to `ui::kits::edit`, which is the one seam a kit edit goes through.


### Per-device audio outs (stems)

One cpal stream and an app-side mix is the phase 2 design, and stems would ride on it: `Mixer` already renders each device
into its own block before summing, so a multi-channel device config plus one channel pair per device is the work. It would
need `audio::Opened` to stop duplicating mono to every channel.

### Pattern length per device — **answered, and the answer is no length field**

**The player's ruling (phase 7).** There is no length separate from the grid. A pattern is always one bar; a "short
pattern" is one whose later steps hold nothing to play, so the bar keeps its length and the empty keys are where the next
notes go. Changing to a narrower grid **stops playing** the outer steps and **keeps** them, so widening plays them again.
That is `plans/phase 7/02-a-grid-change-keeps-the-notes.md`, and it is done. What remains of the wishlist's worry — a
device whose bar is not the bar — is unanswered by design: none is offered.

**The original entry, for the record.** Every pattern is sixteen steps and every clock agrees on the step index. A device with an eight-step pattern would break
"the bar is the same bar for every device", which phase 2 relies on for the pattern swap and `last_position`. It is a
transport change, not a sequencer change.

## Panel

### Drag to reorder devices

Rejected in phase 2 because the rack's selection, the strip's cells and the input filters all key on position and a drag is a
third way to mutate the list. Do it after the save format lands, so a reorder is written once rather than twice.

### Duplicate a device

"Add a device like this one" — the same `Device::new` plus a copy of the source device's bank, knobs and routes. Small, and
only worth it once somebody has built a patch they want a second of.

## The road ahead, as the player ordered it

The next five rounds, in the player's order. Each entry points at the wishlist entry that already holds the detail and then says
only what that entry does not — restating a plan is the bug this repo has paid for twice.

Where they will live: **phase 3 opens `plans/phase 3/`** with a `00-` overview and its first plan, and each of 4 to 7 does the
same when it earns one. Naming a phase here is not opening it.

### Phase 3 — the tape transport, and the row it frees

**What it would do.** A conventional tape transport for the whole instrument — play, pause, stop, back, forward, record — with
the tempo's `+` and `−` beside it, and the song's load and save icons where the session name is. The transport leaves the synth
altogether: the row under the panel loses `RUN`, `STOP`, `TEMPO −`, `TEMPO +` and keeps `VOLUME`, and the four cells it frees
become `REVERSE`, `TBC`, `TRANSPOSE −`, `TRANSPOSE +` (one semitone at a time). Reverse per pattern, so one device can run its
line backwards while the others run forwards; transpose the device on the panel, as plan 09 later settled it. `BACK`, `FORWARD`
and `RECORD`
are drawn and reachable by keyboard now, and recede as not-yet-wired; `LOAD` and `SAVE` wait for the song document, because the
room they would reserve is the status line's (`plans/phase 3/01-the-tape-transport.md`).

**What is asked for and not designed yet.** Whether the tape sits in the top band (where the tempo readout is) or in the row it
empties; what a key whose feature does not exist does when clicked (a notice, or nothing at all); which keys `BACK`, `FORWARD`
and `RECORD` take, given that the arrows already walk the step selection and space already toggles the transport; whether
`REVERSE` and `TRANSPOSE` are per device (they are, today) with a rack-wide transpose as well. Screenshots showing the transport
row change with the row.

**A rename this phase carries.** The panel's `SONGS` browser lists *pattern banks* — the demos and the player's own — not songs.
It becomes `BANKS`; a song stays the saved session, and the day it holds every machine it will be the document the load and save
icons read. The save-bank work belongs to Phase 5 (renamed from 4), which is where bank files land.

**What already exists.** More of this is built than it looks, which is why the entry says where each piece would ride rather
than proposing new seams:

- **Play and stop** are the transport already, and already rack-wide: `Rack::playing` and `Rack::tempo_bpm` (`state.rs`), fanned
  out by `Device::sync_transport`. `RUN`/`STOP` are two of the five cells in the bottom row (`transport::TRANSPORT_CELLS`), and
  `space` toggles them.
- **Transpose** is the surprise: `param::tuning_semitones` is exactly ±12 semitones (`param.rs`), applied at the voice by
  `Voice::set_tuning_semitones` in `apply_pitch`, under everything `base_hz` came from — so it transposes sequencer notes and
  MIDI alike. The tuning path is the transpose; what is missing is a *quantised, rack-wide* control on it rather than a knob per
  device.
- **Seek** exists per device: `AudioRenderer::seek` sets a `pending_seek`, which is how a device that joins a running rack lands
  on the bar everybody else is on (`Engine::start_at`, `Sequencer::start_at`). What is missing is a **rack-level** seek that
  reaches every device mid-run.
- **Reverse of any kind** does not exist.
- **Two transpose controls already collide.** The performance row's octave `-`/`+` transpose by *rewriting the stored pattern*
  and mark the song dirty (`tests/perform_live.rs` pins that). A semitone transpose that is a performance value must either
  retire those keys or say which of the two owns "transpose".

**What it costs, per piece.** For **back and forward**: a rack-level `seek` that fans out like `sync_transport`, and the keys —
the arrows already walk the step selection, so these need their own. For **reverse per pattern**: a direction on the device's
own clock (`last_position` and the sequencer's wrap both assume one direction), and **a flag in memory, not a property of the
pattern**, so it costs no `SAVE_VERSION` bump; if the player wants reverse stored with a pattern, that is a version bump and
lands with the save round. Slides and accents read oddly backwards, so a slide into a step that has already passed is a design
question, not a detail. For **transpose**: riding the tuning path has a consequence the entry must face —
`persist::Knobs.tuning` is a *saved* knob, so "kept out of the pattern" is not "not saved", and a rehearsal would write itself
into the song through the knobs instead. For **pause**: play and stop have no third state today (`Rack::playing` is a bool), so
pause is a new state and every reader of `is_playing` has to decide what it means. For **record**: nothing exists to record into;
the key is drawn and refuses until the song document does.

### Phase 4 — the drum machine

**What it would do.** A second device kind that plays drums rather than a bass line, in the same rack, on its own ports and
channel, with the same transport.

**Why not now.** See *A second device type* — and note the correction the code makes to the obvious reading: the `Engine` is not
owned by `device::Device` (which holds `kind`, `state`, `bank`, `inputs`, `number`, `name`, `scheme`), it lives in
`audio::renderer::AudioRenderer`, one per mixer slot. So the trait object belongs there, and the device kind stays a catalogue
entry.

**What would have to move.** The pattern type is the hard part. A drum machine's step is not `{ note, octave, velocity, accent,
slide }` — it is a set of voices hit at once — so either the pattern grows a shape both machines can hold, or a device carries
its own pattern type and the clipboard, the bank and the save file learn two. Deciding that before writing the machine is the
whole phase.

### Phase 5 — saving and loading banks, patterns and songs

**What it would do.** Two documents written and read as files rather than only as the session, plus a third that is already
text. A **bank** — the sixty-four patterns of `A`..`H`, into any device of either kind and out again. A **song** — the whole
rack: every machine, its patch, its bank, its kit, its ports and its name — which is *Save the whole rack* above,
`SAVE_VERSION` 12, and this phase's first task, because a song that keeps one device is not a song to export. A **pattern** —
the clipboard's own text (`clipboard.rs`) with a name on the file.

**What it does not do.** Both decided by the player while this phase was being planned. A rack of its own is later
(*Load and save a rack of its own* above): phase 5 draws its buttons and puts nothing behind them. An arrangement is later
(*The arrangement* below): the song this phase writes is the rack as it stands, not a sequence of sections.

**What would have to move.** The bank: a `SavedState`-shaped document with a `sanitize` pass of its own, sharing `SAVE_VERSION`
with the song — the clipboard's own `VERSION` and magic line are a private format, not a second save version — plus the
decision where a loaded bank lands (the current slot, the next free slot, or a slot chosen in the dialog). A pattern: the
clipboard's format with a name on it, refusing to overwrite like `import_song` does. The song: `SavedState::devices` and the
rest of the entry above. The dialogs stay in `main`, the path functions in `persist`.

### Phase 6 — 1/32 and 1/8T patterns

**What it would do.** A pattern whose grid is not sixteenths, chosen per pattern: thirty-seconds, which are finer than a
sixteenth, or eighth-note triplets, which are twelve to the bar and *longer* than a sixteenth, so they sit off its grid rather
than inside it.

**Why not now.** Every pattern is sixteen steps and every clock agrees on the step index. *Pattern length per device* holds the
part of this that is about length; this entry is the part it leaves open, and the answer — "the bar" becomes a property of the
pattern that every consumer asks for — is the blocker it did not name. Concretely: `pattern_swap::swap_now` compares
`position + 1 >= STEPS_PER_PATTERN`, so a twelve-step bar would fire the pattern swap on every step. Correcting that one
function is the price of entry, and `STEPS_PER_PATTERN` is imported by everything that thinks it knows the bar.

**What would have to move.** The clock's step length becomes a function of the pattern's grid (`timing.rs` computes
`samples_per_step` from a fixed sixteenth today), and every consumer of "the bar" asks the pattern instead of knowing the
answer. The panel is sixteen keys with sixteen lamps and sixteen numbers: at twelve the row is short, at thirty-two it wraps or
shrinks — `ui/strip.rs` first, sequencer second. Note that this entry and *Pattern length per device* cannot both be designed
separately: they are the same change, and whichever gets a plan should absorb the other.

### Phase 7 — the sampler

**What it would do.** A third device kind that plays recorded sound: load a sample, pitch it from the keyboard, put it under
the same sequencer, transport and rack.

**Why not now.** It is the same trait object as Phase 4, built a second time, and it is the first thing in the project that has
to read a file the player chooses and hold it in memory while the audio thread reads it.

**What would have to move.** The audio callback allocates nothing and holds no locks (`tests/no_alloc.rs` is the gate), so a
sample cannot be loaded on the audio path: it arrives as an `Arc` swapped in through an `ArcSwap`, decoded off-thread, with a
rule for when a half-loaded sample is allowed to sound — not at all, or the previous one until the new one is whole. Memory is
the other half: a bank of samples is the first thing here that can exhaust a machine, so the count and the length need limits
the way devices do. Decoding is a new dependency in `acid-core`'s clean dependency graph, which is a decision about where the
sampler lives, not a detail of its implementation.

### The arrangement — a song that says what plays when

Decided by the player while phase 5 was being planned: in future a song carries an **arrangement** — a sequence of sections over
bars, each naming a bank and a pattern, so the rack plays a tune rather than one pattern repeated. It is the "whole song like a
normal DAW" the player asked for, and the half of it the song document cannot hold yet: phase 5's song is the rack *saved*, this
is the rack *composed*.

**Why not now.** Nothing in the engine sequences patterns over time. `pattern_swap::swap_now` advances one device's current
pattern within its own bank at the bar, and that is the only thing that changes a pattern; there is no section, no timeline, and
no face with room to show one — the tape deck's row is full and the step row is the editor.

**What would have to move.** An `Arrangement` in `acid-core` — sections of N bars, each a bank and a pattern — and the clock asking
it which pattern to play at the bar instead of the device's own index; `pattern_swap` is the seam. A face to write and see it,
which is the expensive part and the player's to decide. And an `arrangement` field on `SavedState`, which is a `SAVE_VERSION`
bump: that is why it sits after phase 5, because bumping twice for one document is the waste the ordering avoids. Whether it takes
a phase number, and where it sits in the queue, is the player's to say.

### A stereo strip — an insert that keeps its width

Phase 13 gave a slot a **routing**, and an inserted slot's return is **folded to mono**. That is the one thing inserts cost: a
`CHORUS` or a `PHASER` inserted is not wide, because the console's strips are mono until their pans. Those two kinds stay better
**sent**, where the return is stereo and the width is the point — but a player who wants a phaser *in line* and still wide cannot
have both today.

**What would have to move.** The strip becomes stereo from the insert onward: the machine's mono output is duplicated, each insert's
return arrives as a stereo pair instead of a folded sum, and then **every stage downstream is re-argued** — the mute's ramp (one
gain over two channels), the meter (one number or two?), the pan (a balance law built for a mono source), the `PRE`/`POST` tap, and
all four sends, each of which feeds a **mono-in** engine and would have to fold the stereo tap back down before it can be sent. The
rack's two slots and every effect in the catalogue are mono-in, so the fold would not disappear; it would move. The face barely
changes and the audio path nearly all of it does, which is why the mono fold came first.

**What it buys.** The two wide kinds in line with the channel — the only effects whose reason is a difference between the ears — and
an insert that does not quietly change a song's image when it is switched on.

### The master's clip light, and a master volume that survives a load

Two gaps in the master the compressor round found and deliberately left: nothing on the console says the mix **clipped**, and the
master volume knob is not in the saved file — the output level is the interface's, so it is `DEFAULT_VOLUME_KNOB` after every launch.

**What would have to move.** The clip light is one `AtomicBool` written by the master's block (the mix went over full scale *before*
the limiter, which is what a clip light means) and read by the master column's lamp; a limiter that never clips the light out would
be a light that never comes on, so the light has to watch the pre-limiter sum. The volume is a `SavedState` field, and a
`SAVE_VERSION` bump with a `serde(default)` at `DEFAULT_VOLUME_KNOB`, because a file written before it must open at unity rather than
at zero. Both are small and both want a design pass on where a "master" ends: the knob is the interface's today because the audio
thread is opened by `main`, and saving it makes it the song's.

### A compressor with makeup gain

`COMPRESSOR` has no makeup knob on purpose — the slot's send knob is the makeup in `SEND`, and the wet/dry mix is in `INSERT`, so the
level is already in the hand. What that costs: a heavily compressed strip cannot be **brought back up** without moving the fader,
which also moves its four sends, and a ducker's pumping cannot be exaggerated past the ratio without the strip also getting quieter.

**What would have to move.** A fourth knob the kind's three slots have no room for, or a second page per row; a `makeup` number in
the engine (it is one multiply on the detector's gain, `Compressor::gain()` already returns it); and a saved field per slot, which is
the third `SAVE_VERSION` bump in a row for one knob. The band's shape — three knobs and at most two keys, whatever the kind — is the
thing that stops it, and that shape is worth more than the knob.

### A delay that can run away — self-oscillation

Decided by the player: "self oscillation later". Phase 11's `FDBK` stops at `0.95`, below unity at every frequency, so a delay
always decays and a knob cannot be asked for a howl.

**Why not now.** A loop gain above one grows without bound: reaching a *level* rather than a runaway needs a nonlinearity in the
loop, and every nonlinearity makes the stability question a different one. `TONE`'s one-pole and the fixed high-pass would have to
be analysed with it, and the answer depends on the input level, which is the point of a self-oscillating delay and also the reason
it cannot be tested with the assertions this round's delay tests use (an echo that decays).

**What would have to move.** A soft-clip in the loop — a `tanh` or a bounded saturator — placed before the feedback multiply, and a
stability test that drives the loop with a burst and asserts the *level* it settles at rather than that it decays; `MAX_FEEDBACK`
becomes a decision (`1.0` and above means "this mode is on"); the panel's `FDBK` knob needs a detent where the loop starts to sing
so the player can find it; and the book needs a paragraph about a delay that becomes a drone, because a knob that can make a sound
forever is a thing to warn about rather than to hide.

### A pre/post switch per send — the console's one asymmetry

Asked for while the send tap was being fixed: a delay could not be thrown with the fader down, and one pair of keys decided four
sends. The fix gives the pair to all four; a DAW gives each send its own, which is the honest shape and the one a player who has
mixed elsewhere will look for first.

**Why not now.** The strip is 183 × 262 design pixels and its send row is four knobs in 34 px. Four switches need somewhere to
live: a key beside each knob does not fit at 0.65×, and a menu or a page per strip is the picker round's face, not this one's. One
pair was what the face could hold, and it is what the fixed rule says.

**What would have to move.** `SharedState::sends_pre` becomes four `AtomicBool`s — or one per *slot*, since a track chooses what
its slots are and a slot list that carries its own tap is the better shape: the slot list already says which sends a track has,
and a per-slot tap is a field on that list rather than four fields on every strip. `persist::Mix` grows the same fields (a
`SAVE_VERSION` bump, or a slot list that carries them), `audio::mixer::render_slot` computes one `tapped` per send instead of one
for the strip, and the tips gain an entry per tap. The face is the expensive half and the player's to decide: four small keys, a
long-press menu on each send knob, or a per-send page behind the band.
