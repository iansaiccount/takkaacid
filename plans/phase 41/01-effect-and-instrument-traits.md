# Phase 41 — one interface for a sound, in one file

A design for making a new effect or instrument a one-file change, with the amp sim as the proof.

## Intent, and why

The player wants the code easy to maintain and extend, and came at it from an object-oriented background: "define an interface
for sound input/processing/output" and "make it easy to create new effects and instruments." Today both families already speak a
common language — every audio effect has `set`/`process`/`is_silent`/`clear`, every instrument has ~18 methods — but that language is
spelled as an enum plus one `match` arm per method per variant, and adding a new effect means touching ~8 files and ~40 arms plus
the save file, the picker and the help text. Phase 9 already solved the *metadata* half of this for controls (`catalogue!`); this
phase solves the *signal* half for effects and instruments.

**Why now:** it is the natural continuation of phase 9's "one list per fact", and the amp sim is the concrete probe that keeps the
interface honest instead of speculative.

## Goals

- **A `trait Effect`** is the contract a new audio effect implements: `set`, `process`, `is_silent`, `clear` plus one uniform
  `process` signature via an `EffectCtx` that carries the sidechain key and the beat clock (unifying the compressor's `key` and
  the pump's `beat`).
- **Adding an effect is one file:** one struct + one `impl Effect` + one catalogue row. The compiler fails at every place that
  owes a decision, and nothing is silently defaulted.
- **Composition by value:** a composite effect (`Amp`) holds its sub-effects (`Shaper`, `Eq`, `Cab`) as concrete fields and calls
  them in `process` — no `Box`, no `dyn`, no heap, no vtable on the render path.
- **The same recipe for instruments:** a `trait Instrument` for the `Machine` enum's ~18 methods, no new instrument yet.
- **A real amp sim** as the acceptance test: drive → tone → cab, ~6 knobs over two face pages, real-time-feasible cabinet
  convolution.

## Non-goals

- **Not player-facing routing** (the deferred "Meaning B"): no `Vec<Box<dyn Effect>>` data-driven chains, no reorderable graph in
  the GUI. Compile-time, developer-facing only.
- **Not a plugin system:** no VST/CLAP hosting, no loading effects that weren't compiled in.
- **Not a new instrument kind** in this phase.
- **No sound or save-file change** in the pure rounds (1 and 3); the amp sim (round 2) is the only behaviour change and carries
  its own save bump.

## Anti-goals (what would make this a failure even if it "works")

- A trait that cannot express the amp sim — i.e. composition-by-value turns out not to fit, and we have to fake it with dyn.
- Any allocation, lock, or per-block scan introduced on the render path (the `Drum::index` lesson, repeated).
- A pure refactor that changes a rendered byte or a saved byte with a green suite (the phase 9 trap: a behaviour change without a
  new test is a defect).
- An "optimization" round that changes code without a measurement saying it was hot.

## Constraints

- `tests/no_alloc.rs` forbids allocation inside the render callback; effects and the mixer are allocation-free and lock-free.
- The save file is a contract (`persist::SavedState`); only round 2 bumps `SAVE_VERSION`, and `tests/persist.rs` pins the bytes.
- `AGENTS.md`'s maintainability rules apply to the new code: no `_` arm on a catalogue enum, one list per fact, no `==` on a
  catalogue enum, no positional index maps, a `pub fn` has a caller.
- The effect face is 3 knobs + up to 2 keys today; the amp sim's two pages are a *general* capability ("an effect may have up to
  6 knobs over two pages"), not a one-off for `AMP`.
- The trait refactor must not add `dyn` dispatch; the `Engine`/`Machine` enums stay as zero-cost dispatch whose arms call the
  trait on the concrete type.

## Approaches considered

1. **`Box<dyn Effect>`, the literal OO translation.** A trait with `process` and a `Vec<Box<dyn Effect>>` chain. Rejected: heap
   per effect and a vtable call per block on the allocation-free path; loses the exhaustive-match safety this repo's rules depend
   on; still needs a context struct for the odd signatures.
2. **Keep the enum, kill the metadata with a macro, no trait.** Phase 9's `catalogue!` extended to `EffectKind`. Rejected alone:
   the "interface" would be a convention the compiler cannot enforce, so a new effect could omit `process` and only fail at
   runtime.
3. **A real `trait` as the contract, the enum kept as the zero-cost engine. Chosen.** The trait is compiler-checked and is what
   the player asked for; the enum keeps zero indirection and exhaustive match; `catalogue!` owns the metadata.

## The design, as decided

### Round 1 — `trait Effect` (pure, audio-only)

`acid-core` gains a `trait Effect` (or `AudioEffect`, named to not collide) with one uniform `process(&mut self, input, out_l,
out_r, ctx)` and a small `EffectCtx { key: &[f32], beat: Beat }`. Each of the eight audio effects implements it; the two odd
signatures (compressor key, pump beat) read from `ctx`. `set` takes **already-resolved values**, so the delay's knob→seconds
mapping stays in the mixer where `bpm` lives rather than moving into `acid-core`. The `Engine` enum in `audio/mixer.rs` stays,
and its `set`/`process`/`is_silent`/`clear`/`take_line` arms become one line each delegating to the concrete type's trait method.
`EffectKind`'s ~15 metadata methods collapse into a `catalogue!` table (label, knobs, switches, launch, says, routable, snap…). No
behaviour change: the suite is the proof, `tests/persist.rs` pins the same bytes, `SAVE_VERSION` does not move, the guide does not
move.

**The trait is audio-only.** The three MIDI effects (MIDI delay, chord, arpeggiator) are a note-path pipeline (`midi_fx::TrackFx`
with its own `Processor` enum), not an audio-buffer `process`, so they stay where they are. A `trait MidiEffect` with a note-path
signature is a deferred follow-on, the same recipe — not this phase.

### Round 2 — the amp sim (the proof)

`Cab` (speaker emulation) as a new atom, `Amp` as a composite `Amp { drive: Shaper, tone: Eq, cab: Cab }` whose `process` chains
them. `Eq` keeps its in-place mono shape and the composite calls it directly, rather than bending it to the stereo trait. The cab
is a **short FIR + biquad approximation** — no FFT, no new dependency, still a speaker's sound — with full IR convolution a
deferred refinement. Its buffer is allocated once at construction, never in `process`.

**The slot stores six values, not three.** `EffectSlot`'s fixed `FX_KNOBS = 3` generalizes to a per-kind knob count, which is a
`SAVE_VERSION` bump and a change that ripples through automation, MIDI learn and the picker. The face grows a general two-page
capability (6 knobs over 2 pages, a page key) so `AMP` shows gain/bass/mid on page one and treble/presence/master on page two.
Help text from the catalogue, a guide page, and the acceptance test: the amp sim was added as one struct + one impl + one
catalogue row.

### Round 3 — `trait Instrument` (pure)

The same recipe on the `Machine` enum in `audio/renderer.rs`, with one honest difference: the five machines are not uniform, so
`trait Instrument` holds the **common core** (~12 methods — `set_pattern`, `start`, `pause`, `resume`, `stop`, `position`,
`bar_line`, `is_reverse`, `is_quiet`, `panic`, `render`…), and the genuinely divergent ones (drums take no velocity, only samplers
pan, the parameter push differs) stay as explicit match arms rather than being forced into one signature. `DeviceKind`'s metadata
(has_kit/has_patch/has_roll/has_lfos/accepts_midi_fx) collapses into a `catalogue!` table. No new instrument, no behaviour change.

### Round 4 — measured optimization

Starts from a profile, not a hunch: measure the audio callback's CPU per block (and the render loop's hot spots), fix what is
actually hot, re-measure, and record the before/after. Structural efficiency (no alloc/lock/scan/dyn on the render path) is a
constraint carried through rounds 1–3, not this round's subject.

## Deferred (not this phase)

- **`trait MidiEffect`** — the same trait+enum+catalogue recipe for the three note-path effects, when "add a MIDI effect in one
  file" is wanted.
- **Full IR convolution** for the cab — FFT-based partitioned convolution (a new dependency), if the short-FIR cab proves not
  enough.

## What is left to the builder

The exact trait name and module placement in `acid-core`; how `EffectCtx` is passed without a per-block allocation (it is a
borrowed context, not owned); how the slot stores N knobs (a fixed `[f32; 6]` vs. a per-kind size); the short-FIR length and
biquad count; the face's page mechanism (a page key vs. a second knob row); and the concrete CPU-headroom target for round 4.
