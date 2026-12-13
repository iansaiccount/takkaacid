//! The sampler's patches: the recordings that ship with the binary, and the patches built over them.
//!
//! A patch is **code**, for the same reason a factory kit is: its samples are `include_bytes!`, so a bundled patch costs no
//! file handling, and a saved song can name one without carrying it. [`SampleSource`] is the seam the next phase uses for the
//! player's own WAVs — `Bundled` here, `File` there — resolved by [`compile`] either way, always off the audio path.

use std::sync::{Arc, Mutex};

use acid_core::sampler::{Patch, Tone, Zone};

use crate::state::SharedState;
use crate::wav;

/// One recording in the pool: the name a zone asks for, and the bytes the binary carries.
pub struct PoolEntry {
    /// The pool name a [`SampleSource::Bundled`] names. Not a word a player reads: the *patch* has the name a player picks by.
    pub name: &'static str,
    pub bytes: &'static [u8],
}

/// The name of the one recording this build carries — see [`POOL`] for why there is one.
const INIT_SAMPLE: &str = "init";

/// The recordings that ship.
///
/// **One entry, and it is a placeholder.** The file beside this table is a synthesised 110 Hz tone, not a pooled sample: a
/// sampler needs *something* to play before Task 8 of this phase fetches the real pool, and a generated tone is cheaper than
/// an early fetch. Task 8 replaces both this table and that file; until it does, nothing in the book describes its sound.
pub const POOL: [PoolEntry; 1] = [PoolEntry {
    name: INIT_SAMPLE,
    bytes: include_bytes!("../kits/samples/init.wav"),
}];

/// Where a zone's recording comes from.
///
/// One variant today, and the next phase adds `File(PathBuf)` for the player's own WAV — so every consumer matches on this
/// and the compiler names the sites. This is the sample-identity seam: *what a zone points at*, not the samples themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleSource {
    /// A recording the binary carries, by its [`POOL`] name.
    Bundled(&'static str),
}

/// One zone before its recording is decoded: `sampler::Zone`'s shape with a source where the samples go.
#[derive(Clone, Copy, Debug)]
pub struct ZoneSpec {
    pub sample: SampleSource,
    pub root_hz: f32,
    pub key_low: u8,
    pub key_high: u8,
    pub level: f32,
    pub looped: bool,
}

/// One patch before its recordings are decoded — a [`Patch`] whose zones are sources rather than samples.
pub struct PatchSpec {
    pub name: &'static str,
    pub zones: &'static [ZoneSpec],
    pub launch: Tone,
}

/// The patch a sampler opens on: one recording over the whole keyboard.
///
/// The sixteen real patches arrive in Task 8; this one exists so the machine sounds the block it is added, which is what the
/// review's "a freshly added sampler is silent" is about.
pub const INIT: PatchSpec = PatchSpec {
    name: "SAMPLER INIT",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled(INIT_SAMPLE),
        // The placeholder's own fundamental, so the machine is in tune across the keyboard instead of stretched.
        root_hz: 110.0,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        // Struck, not sustained: a tone with a decay in it lets its recording run out, which is what the file is.
        looped: false,
    }],
    launch: Tone::LAUNCH,
};

/// Every patch that ships, in the order the patch card offers them: one today, the sixteen in Task 8.
pub const PATCHES: [PatchSpec; 1] = [INIT];

/// The pool decoded at `rate`, and the rate it was decoded at.
///
/// A decode is a file's worth of resampling; a patch over it is a few refcounts. So the samples are cached per rate — which is
/// also the answer to a rate change, since a sample at another rate is a different set of numbers — and the patches are not.
/// A `Mutex`, like `kits::factory_kits`'s: this is UI-thread work, and the audio thread only ever reads the `Arc` the panel
/// publishes.
/// One pool recording, decoded: the name a zone asks for, and its samples at one rate.
type Decoded = (&'static str, Arc<[f32]>);

/// The whole pool as last decoded, keyed by the rate it was decoded at.
type DecodedPool = (u32, Vec<Decoded>);

static DECODED: Mutex<Option<DecodedPool>> = Mutex::new(None);

/// One pool recording at `rate`, decoded once per rate.
fn decoded(name: &'static str, rate: f32) -> Arc<[f32]> {
    let mut slot = DECODED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let key = rate.to_bits();
    // A pool cached at another rate is a pool of the wrong pitch: drop it rather than mix two rates in one map.
    if slot.as_ref().is_none_or(|(cached, _)| *cached != key) {
        *slot = Some((key, Vec::new()));
    }
    let pool = &mut slot.as_mut().expect("the slot was just filled").1;
    if let Some((_, sample)) = pool.iter().find(|(entry, _)| *entry == name) {
        return Arc::clone(sample);
    }
    // Both of these are build-time truths, not player mistakes: a patch naming a recording the binary does not carry, or a
    // bundled file that does not decode, is a bug that must not ship silently.
    let entry = POOL
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("no bundled recording is called {name}"));
    let sample: Arc<[f32]> = wav::decode(entry.bytes, rate)
        .unwrap_or_else(|error| panic!("the bundled recording {name} does not decode: {error}"));
    pool.push((name, Arc::clone(&sample)));
    sample
}

/// Resolve a patch at `rate`: every zone's recording decoded and resampled, every key range carried over.
///
/// The place a [`SampleSource`] becomes samples, and therefore the only work a new patch costs. It is called where a patch is
/// published — `main`'s add, pick and rate-change arms — and never from the audio thread.
pub fn compile(spec: &PatchSpec, rate: f32) -> Arc<Patch> {
    let zones = spec
        .zones
        .iter()
        .map(|zone| Zone {
            sample: match zone.sample {
                SampleSource::Bundled(name) => decoded(name, rate),
            },
            root_hz: zone.root_hz,
            key_low: zone.key_low,
            key_high: zone.key_high,
            level: zone.level,
            looped: zone.looped,
        })
        .collect();
    Arc::new(Patch {
        name: spec.name,
        zones,
        launch: spec.launch,
    })
}

/// The patch `name` names, at `rate` — or `None` for a name this build does not ship. The one lookup of "which patch is this
/// name", so a session's word and the card's row cannot mean two patches.
pub fn named(name: &str, rate: f32) -> Option<Arc<Patch>> {
    PATCHES
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| compile(spec, rate))
}

/// The six launch positions of the patch `name`, or `None` for a name nobody ships.
///
/// The tone a patch hands the knobs, read off the spec: a pick seeds the six atomics from this, which needs no sample rate —
/// only the samples wait for the stream.
pub fn launch(name: &str) -> Option<Tone> {
    PATCHES
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| spec.launch)
}

/// Whether `name` is one of the patches that ships — the question a document's repair asks, and one that needs no rate: a
/// spec's zones are descriptions, not samples.
pub fn ships(name: &str) -> bool {
    PATCHES.iter().any(|spec| spec.name == name)
}

/// How many zones the patch `name` names has, or `None` for a name nobody ships.
///
/// The count a saved `ZONE` knob is clamped to. Read off the spec, so a load does not decode a recording to find out how many
/// zones its patch has.
pub fn zone_count(name: &str) -> Option<usize> {
    PATCHES
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| spec.zones.len())
}

/// The name of the patch a sampler opens on, and the one a session that names nothing opens on.
///
/// The name, not the patch: a file that names no patch means this one, and `sanitize` asks for this word to know how many
/// zones "no name" has. Compiling it needs a rate; naming it does not.
pub fn first_name() -> &'static str {
    INIT.name
}

/// The patch a sampler opens on, and the one a session that names nothing opens on.
pub fn first_patch(rate: f32) -> Arc<Patch> {
    named(INIT.name, rate).expect("the first patch is one this build ships")
}

/// A patch with no zones: the machine the audio thread builds for a sampler whose patch has not been published yet.
///
/// Its name is empty on purpose — it is not a patch anybody chose, and `sanitize` reads a name nobody ships as the first one.
pub fn silent() -> Arc<Patch> {
    Arc::new(Patch {
        name: "",
        zones: Vec::new(),
        launch: Tone::LAUNCH,
    })
}

/// Give the first patch to a sampler that has none, resolving it at `rate`. Answers whether it filled it.
///
/// The mirror of `kits::fill_if_silent`, and for the same reason: a `SharedState` cannot decode a WAV, and the rate is only
/// known when the stream opens, so a device added from the picker arrives silent and this is the half that makes it audible.
/// `main` asks once a frame, and the answer is `false` on every frame the machine is already playing the patch it was asked
/// for — which is all of them after the first.
///
/// **Which** patch is the state's to say: a document pours the name it carried into [`SharedState::want_patch`], a pick
/// overwrites it, and a device that named nothing opens on the first one. So this is also where a pick lands when the sample
/// rate was not yet known, and where a name this build no longer ships falls back to the first — `sanitize` repaired the file
/// already, and a file is a weaker promise than the table.
///
/// `set_patch`, not `adopt_patch`: a document's six tone knobs are poured before this runs, and a *pick* seeds them itself
/// through [`SharedState::seed_tone`], which needs no rate. A patch arriving here must never move a hand's work.
pub fn fill_if_silent(state: &SharedState, rate: f32) -> bool {
    if !state.kind.has_patch() {
        return false;
    }
    let wanted = state.want_patch();
    let name = wanted.as_deref().unwrap_or_else(|| first_name());
    // Already playing the one it was asked for: the common case, once a frame, and one compare.
    if state.patch().is_some_and(|patch| patch.name == name) {
        return false;
    }
    let patch = named(name, rate).unwrap_or_else(|| first_patch(rate));
    state.set_patch(patch);
    true
}
