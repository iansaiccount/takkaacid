//! The sampler's patches: the recordings that ship with the binary, and the patches built over them.
//!
//! The factory patches are grouped into banks by [`crate::sampler_banks`]; every lookup here searches all of them through
//! [`crate::sampler_banks::all_patches`].
//!
//! A patch is **code**, for the same reason a factory kit is: its samples are `include_bytes!`, so a bundled patch costs no
//! file handling, and a saved song can name one without carrying it. [`SampleSource`] is the seam the next phase uses for the
//! file handling, and a saved song can name one without carrying it. A zone's *unresolved* form is a pool name here and a
//! file name in the player's own patch document, which [`crate::patch_library`] owns; both are resolved to samples off the
//! audio path, and that — not one enum over two tables — is the seam.
//!
//! The pool and the patches are *data*, and `kits/refresh.py` beside them is the tool that made the data: it fetched each
//! recording, folded it to one channel, measured its fundamental, cut it, and generated the credits page from the same table.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::patch_library::ImportError;

use acid_core::sampler::{Patch, Tone, Zone};

use crate::state::SharedState;
use crate::wav;

/// One recording in the pool: the name a zone asks for, and the bytes the binary carries.
pub struct PoolEntry {
    /// The pool name a [`SampleSource::Bundled`] names — `<instrument>-<register>`, never a word a player reads. The
    /// *patch* has the name a player picks by.
    pub name: &'static str,
    pub bytes: &'static [u8],
    /// Whether the recording has a pitch a root can be checked against. Unpitched one-shots carry a nominal root at the
    /// key where they play at natural speed, and the periodicity checks skip them.
    pub pitched: bool,
}

/// The recordings that ship: one note of one instrument each.
///
/// Several instruments, and one recording per register, because a pitched machine that stretches one file across the
/// keyboard is a Mellotron and not a multisample. The instrument an entry belongs to is the part of its name before the
/// first `-`, so the instruments are *derived* from these names rather than listed a second time.
///
/// Every root below is the recording's **own fundamental**, measured from the file when it was shaped rather than read off the
/// name: the libraries number their octaves differently, and a wine glass sits 20 cents off equal temperament.
/// `tests/sampler_patches.rs` proves the half of that a test can prove — the file repeats at the root its zones play it at, so a
/// fifth or a third out fails — and the octave itself is an ear's: a recording with a weak fundamental repeats an octave down
/// just as well, which is what `EAR_TESTING.md`'s first sampler item is for. `kits/refresh.py` is what measured it.
pub const POOL: [PoolEntry; 150] = [
    PoolEntry {
        name: "organ-low",
        bytes: include_bytes!("../kits/samples/organ-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "organ-high",
        bytes: include_bytes!("../kits/samples/organ-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "organ-stab-low",
        bytes: include_bytes!("../kits/samples/organ-stab-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "organ-stab-high",
        bytes: include_bytes!("../kits/samples/organ-stab-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-low",
        bytes: include_bytes!("../kits/samples/strings-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-high",
        bytes: include_bytes!("../kits/samples/strings-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-pluck-low",
        bytes: include_bytes!("../kits/samples/strings-pluck-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-pluck-high",
        bytes: include_bytes!("../kits/samples/strings-pluck-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "flute-low",
        bytes: include_bytes!("../kits/samples/flute-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "flute-high",
        bytes: include_bytes!("../kits/samples/flute-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-soft-low",
        bytes: include_bytes!("../kits/samples/marimba-soft-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-soft-mid",
        bytes: include_bytes!("../kits/samples/marimba-soft-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-soft-high",
        bytes: include_bytes!("../kits/samples/marimba-soft-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-hard-low",
        bytes: include_bytes!("../kits/samples/marimba-hard-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-hard-mid",
        bytes: include_bytes!("../kits/samples/marimba-hard-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "marimba-hard-high",
        bytes: include_bytes!("../kits/samples/marimba-hard-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "rhodes-low",
        bytes: include_bytes!("../kits/samples/rhodes-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "rhodes-mid",
        bytes: include_bytes!("../kits/samples/rhodes-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "rhodes-high",
        bytes: include_bytes!("../kits/samples/rhodes-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "koto-low",
        bytes: include_bytes!("../kits/samples/koto-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "koto-high",
        bytes: include_bytes!("../kits/samples/koto-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "koto-trem-low",
        bytes: include_bytes!("../kits/samples/koto-trem-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "koto-trem-high",
        bytes: include_bytes!("../kits/samples/koto-trem-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bass-round",
        bytes: include_bytes!("../kits/samples/bass-round.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bass-deep",
        bytes: include_bytes!("../kits/samples/bass-deep.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glass-bell-low",
        bytes: include_bytes!("../kits/samples/glass-bell-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glass-bell-high",
        bytes: include_bytes!("../kits/samples/glass-bell-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glass-wash-low",
        bytes: include_bytes!("../kits/samples/glass-wash-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glass-wash-high",
        bytes: include_bytes!("../kits/samples/glass-wash-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "piano-low",
        bytes: include_bytes!("../kits/samples/piano-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "piano-high",
        bytes: include_bytes!("../kits/samples/piano-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "upright-mid",
        bytes: include_bytes!("../kits/samples/upright-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "nylon-low",
        bytes: include_bytes!("../kits/samples/nylon-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "nylon-high",
        bytes: include_bytes!("../kits/samples/nylon-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "steel-low",
        bytes: include_bytes!("../kits/samples/steel-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "steel-high",
        bytes: include_bytes!("../kits/samples/steel-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "harp-mid",
        bytes: include_bytes!("../kits/samples/harp-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "harpsichord-mid",
        bytes: include_bytes!("../kits/samples/harpsichord-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "harmonica-mid",
        bytes: include_bytes!("../kits/samples/harmonica-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "ocarina-mid",
        bytes: include_bytes!("../kits/samples/ocarina-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "sax-mid",
        bytes: include_bytes!("../kits/samples/sax-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "ukulele-mid",
        bytes: include_bytes!("../kits/samples/ukulele-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "hang-mid",
        bytes: include_bytes!("../kits/samples/hang-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "clavisynth-mid",
        bytes: include_bytes!("../kits/samples/clavisynth-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "synth-bass-mid",
        bytes: include_bytes!("../kits/samples/synth-bass-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "acid-bass-mid",
        bytes: include_bytes!("../kits/samples/acid-bass-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "synth-lead-mid",
        bytes: include_bytes!("../kits/samples/synth-lead-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "square-lead-mid",
        bytes: include_bytes!("../kits/samples/square-lead-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "synth-brass-mid",
        bytes: include_bytes!("../kits/samples/synth-brass-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "synth-strings-mid",
        bytes: include_bytes!("../kits/samples/synth-strings-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "choir-mid",
        bytes: include_bytes!("../kits/samples/choir-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bell-mid",
        bytes: include_bytes!("../kits/samples/bell-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "fifths-mid",
        bytes: include_bytes!("../kits/samples/fifths-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "kit-kick",
        bytes: include_bytes!("../kits/samples/kit-kick.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "kit-snare",
        bytes: include_bytes!("../kits/samples/kit-snare.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "kit-hat",
        bytes: include_bytes!("../kits/samples/kit-hat.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "kit-clap",
        bytes: include_bytes!("../kits/samples/kit-clap.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "choir-aah",
        bytes: include_bytes!("../kits/samples/choir-aah.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "choir-ooh",
        bytes: include_bytes!("../kits/samples/choir-ooh.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-pad",
        bytes: include_bytes!("../kits/samples/vox-pad.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-stab",
        bytes: include_bytes!("../kits/samples/vox-stab.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vox-diva",
        bytes: include_bytes!("../kits/samples/vox-diva.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-house",
        bytes: include_bytes!("../kits/samples/vox-house.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-trance",
        bytes: include_bytes!("../kits/samples/vox-trance.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-adlib",
        bytes: include_bytes!("../kits/samples/vox-adlib.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-whisper",
        bytes: include_bytes!("../kits/samples/vox-whisper.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vox-perc",
        bytes: include_bytes!("../kits/samples/vox-perc.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vox-breath",
        bytes: include_bytes!("../kits/samples/vox-breath.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vox-growl",
        bytes: include_bytes!("../kits/samples/vox-growl.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vox-spoken",
        bytes: include_bytes!("../kits/samples/vox-spoken.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vox-robot",
        bytes: include_bytes!("../kits/samples/vox-robot.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "strings-ens-low",
        bytes: include_bytes!("../kits/samples/strings-ens-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-ens-mid",
        bytes: include_bytes!("../kits/samples/strings-ens-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-ens-high",
        bytes: include_bytes!("../kits/samples/strings-ens-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-pizz-low",
        bytes: include_bytes!("../kits/samples/strings-pizz-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-pizz-mid",
        bytes: include_bytes!("../kits/samples/strings-pizz-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "strings-pizz-high",
        bytes: include_bytes!("../kits/samples/strings-pizz-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "violin-mid",
        bytes: include_bytes!("../kits/samples/violin-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "contrabass-mid",
        bytes: include_bytes!("../kits/samples/contrabass-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "trumpet-low",
        bytes: include_bytes!("../kits/samples/trumpet-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "trumpet-high",
        bytes: include_bytes!("../kits/samples/trumpet-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "horn-low",
        bytes: include_bytes!("../kits/samples/horn-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "horn-high",
        bytes: include_bytes!("../kits/samples/horn-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "trombone-low",
        bytes: include_bytes!("../kits/samples/trombone-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "trombone-high",
        bytes: include_bytes!("../kits/samples/trombone-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "tuba-low",
        bytes: include_bytes!("../kits/samples/tuba-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "tuba-high",
        bytes: include_bytes!("../kits/samples/tuba-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "flute-orch-low",
        bytes: include_bytes!("../kits/samples/flute-orch-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "flute-orch-high",
        bytes: include_bytes!("../kits/samples/flute-orch-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "oboe-low",
        bytes: include_bytes!("../kits/samples/oboe-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "oboe-high",
        bytes: include_bytes!("../kits/samples/oboe-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "clarinet-low",
        bytes: include_bytes!("../kits/samples/clarinet-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "clarinet-high",
        bytes: include_bytes!("../kits/samples/clarinet-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bassoon-low",
        bytes: include_bytes!("../kits/samples/bassoon-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bassoon-high",
        bytes: include_bytes!("../kits/samples/bassoon-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "timpani-low",
        bytes: include_bytes!("../kits/samples/timpani-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "timpani-mid",
        bytes: include_bytes!("../kits/samples/timpani-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "timpani-high",
        bytes: include_bytes!("../kits/samples/timpani-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "harp-low",
        bytes: include_bytes!("../kits/samples/harp-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "harp-high",
        bytes: include_bytes!("../kits/samples/harp-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vibraphone-low",
        bytes: include_bytes!("../kits/samples/vibraphone-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "vibraphone-high",
        bytes: include_bytes!("../kits/samples/vibraphone-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "xylophone-low",
        bytes: include_bytes!("../kits/samples/xylophone-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "xylophone-high",
        bytes: include_bytes!("../kits/samples/xylophone-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glockenspiel-low",
        bytes: include_bytes!("../kits/samples/glockenspiel-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "glockenspiel-high",
        bytes: include_bytes!("../kits/samples/glockenspiel-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "kalimba-mid",
        bytes: include_bytes!("../kits/samples/kalimba-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "tabla-low",
        bytes: include_bytes!("../kits/samples/tabla-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "tabla-high",
        bytes: include_bytes!("../kits/samples/tabla-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "darbuka-low",
        bytes: include_bytes!("../kits/samples/darbuka-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "darbuka-high",
        bytes: include_bytes!("../kits/samples/darbuka-high.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "bongos-low",
        bytes: include_bytes!("../kits/samples/bongos-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "bongos-high",
        bytes: include_bytes!("../kits/samples/bongos-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "congas-low",
        bytes: include_bytes!("../kits/samples/congas-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "congas-high",
        bytes: include_bytes!("../kits/samples/congas-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "woodblock-hit",
        bytes: include_bytes!("../kits/samples/woodblock-hit.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "claves-hit",
        bytes: include_bytes!("../kits/samples/claves-hit.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "anvil-hit",
        bytes: include_bytes!("../kits/samples/anvil-hit.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "brake-drum-hit",
        bytes: include_bytes!("../kits/samples/brake-drum-hit.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "gong-hit",
        bytes: include_bytes!("../kits/samples/gong-hit.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "shaker-hit",
        bytes: include_bytes!("../kits/samples/shaker-hit.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "acoustic-kick",
        bytes: include_bytes!("../kits/samples/acoustic-kick.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "acoustic-snare",
        bytes: include_bytes!("../kits/samples/acoustic-snare.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "acoustic-hat",
        bytes: include_bytes!("../kits/samples/acoustic-hat.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "acoustic-clap",
        bytes: include_bytes!("../kits/samples/acoustic-clap.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "glitch-robot",
        bytes: include_bytes!("../kits/samples/glitch-robot.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "train-whistle",
        bytes: include_bytes!("../kits/samples/train-whistle.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "brick-scrape",
        bytes: include_bytes!("../kits/samples/brick-scrape.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "access-denied",
        bytes: include_bytes!("../kits/samples/access-denied.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "siren-whoop",
        bytes: include_bytes!("../kits/samples/siren-whoop.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "flexatone-wobble",
        bytes: include_bytes!("../kits/samples/flexatone-wobble.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "bubbles",
        bytes: include_bytes!("../kits/samples/bubbles.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "zap",
        bytes: include_bytes!("../kits/samples/zap.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "alien",
        bytes: include_bytes!("../kits/samples/alien.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "vinyl-hiss",
        bytes: include_bytes!("../kits/samples/vinyl-hiss.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "didgeridoo-sus",
        bytes: include_bytes!("../kits/samples/didgeridoo-sus.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "ocean-drum",
        bytes: include_bytes!("../kits/samples/ocean-drum.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "bowed-cymbal",
        bytes: include_bytes!("../kits/samples/bowed-cymbal.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "scifi-sweep",
        bytes: include_bytes!("../kits/samples/scifi-sweep.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "robot-speak",
        bytes: include_bytes!("../kits/samples/robot-speak.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "sanfona-low",
        bytes: include_bytes!("../kits/samples/sanfona-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "sanfona-high",
        bytes: include_bytes!("../kits/samples/sanfona-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "rabeca-low",
        bytes: include_bytes!("../kits/samples/rabeca-low.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "rabeca-high",
        bytes: include_bytes!("../kits/samples/rabeca-high.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "cavaquinho-mid",
        bytes: include_bytes!("../kits/samples/cavaquinho-mid.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "baixo-pizz",
        bytes: include_bytes!("../kits/samples/baixo-pizz.wav"),
        pitched: true,
    },
    PoolEntry {
        name: "triangle-open",
        bytes: include_bytes!("../kits/samples/triangle-open.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "zabumba-low",
        bytes: include_bytes!("../kits/samples/zabumba-low.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "zabumba-stick",
        bytes: include_bytes!("../kits/samples/zabumba-stick.wav"),
        pitched: false,
    },
    PoolEntry {
        name: "pandeiro-open",
        bytes: include_bytes!("../kits/samples/pandeiro-open.wav"),
        pitched: false,
    },
];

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

/// The patch a sampler opens on, and the one a session that names no patch opens on.
///
/// The electric piano, on the 303's own launch tone: the most ordinary of the sixteen, so a device added to a rack sounds
/// like an instrument before a player has chosen anything.
pub const INIT: PatchSpec = PatchSpec {
    name: "SAMPLER INIT",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-low"),
            root_hz: 32.23,
            key_low: 0,
            key_high: 41,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-mid"),
            root_hz: 260.74,
            key_low: 42,
            key_high: 71,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-high"),
            root_hz: 1045.90,
            key_low: 72,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone::LAUNCH,
};

/// A held pad from the organ's soft open-flute stop: the slow, breathy bed, looped so a chord outlasts its file.
pub const ORGAN_PAD: PatchSpec = PatchSpec {
    name: "ORGAN PAD",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("organ-low"),
            root_hz: 131.84,
            key_low: 0,
            key_high: 59,
            level: 1.0,
            looped: true,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("organ-high"),
            root_hz: 521.48,
            key_low: 60,
            key_high: 127,
            level: 1.0,
            looped: true,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.5,
        resonance: 0.25,
        env_mod: 0.15,
        decay: 0.8,
        accent: 0.2,
    },
};

/// The same stop struck: the loud recording, a fast decay, and enough `ENV MOD` to bite.
pub const ORGAN_STAB: PatchSpec = PatchSpec {
    name: "ORGAN STAB",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("organ-stab-low"),
            root_hz: 131.10,
            key_low: 0,
            key_high: 53,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("organ-stab-high"),
            root_hz: 261.47,
            key_low: 54,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.4,
        env_mod: 0.6,
        decay: 0.3,
        accent: 0.55,
    },
};

/// Bowed psaltery, held: the ensemble bed. Two registers, an octave apart, so the top of the keyboard is a stretched string
/// rather than a stretched tape.
pub const STRING_BED: PatchSpec = PatchSpec {
    name: "STRING BED",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("strings-low"),
            root_hz: 524.41,
            key_low: 0,
            key_high: 77,
            level: 1.0,
            looped: true,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("strings-high"),
            root_hz: 1045.90,
            key_low: 78,
            key_high: 127,
            level: 1.0,
            looped: true,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.45,
        resonance: 0.2,
        env_mod: 0.12,
        decay: 0.85,
        accent: 0.15,
    },
};

/// The same instrument plucked: short, and the filter envelope does the pluck.
pub const STRING_PIZZ: PatchSpec = PatchSpec {
    name: "STRING PIZZ",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("strings-pluck-low"),
            root_hz: 523.44,
            key_low: 0,
            key_high: 77,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("strings-pluck-high"),
            root_hz: 1045.90,
            key_low: 78,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.35,
        env_mod: 0.55,
        decay: 0.35,
        accent: 0.45,
    },
};

/// A recorder's sustained note: the solo voice, looped, with the resonance low so it stays breath rather than buzz.
pub const FLUTE_SOLO: PatchSpec = PatchSpec {
    name: "FLUTE SOLO",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("flute-low"),
            root_hz: 524.41,
            key_low: 0,
            key_high: 77,
            level: 1.0,
            looped: true,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("flute-high"),
            root_hz: 1045.90,
            key_low: 78,
            key_high: 127,
            level: 1.0,
            looped: true,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.58,
        resonance: 0.15,
        env_mod: 0.3,
        decay: 0.8,
        accent: 0.25,
    },
};

/// Marimba, soft mallet, three registers: `DECAY` is most of this patch's character.
pub const MARIMBA_SOFT: PatchSpec = PatchSpec {
    name: "MARIMBA SOFT",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-soft-low"),
            root_hz: 87.89,
            key_low: 0,
            key_high: 55,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-soft-mid"),
            root_hz: 524.41,
            key_low: 56,
            key_high: 77,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-soft-high"),
            root_hz: 987.30,
            key_low: 78,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.5,
        resonance: 0.2,
        env_mod: 0.3,
        decay: 0.45,
        accent: 0.3,
    },
};

/// Marimba, hard mallet: the loud recordings, a brighter filter and more of everything.
pub const MARIMBA_HARD: PatchSpec = PatchSpec {
    name: "MARIMBA HARD",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-hard-low"),
            root_hz: 87.89,
            key_low: 0,
            key_high: 55,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-hard-mid"),
            root_hz: 524.41,
            key_low: 56,
            key_high: 77,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("marimba-hard-high"),
            root_hz: 2091.80,
            key_low: 78,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.75,
        resonance: 0.35,
        env_mod: 0.7,
        decay: 0.5,
        accent: 0.6,
    },
};

/// The electric piano with the filter open: glassy, and the patch `CUTOFF` and the LFO like most.
pub const RHODES_GLASS: PatchSpec = PatchSpec {
    name: "RHODES GLASS",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-low"),
            root_hz: 32.23,
            key_low: 0,
            key_high: 41,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-mid"),
            root_hz: 260.74,
            key_low: 42,
            key_high: 71,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-high"),
            root_hz: 1045.90,
            key_low: 72,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.82,
        resonance: 0.22,
        env_mod: 0.4,
        decay: 0.7,
        accent: 0.35,
    },
};

/// The same piano pushed through a closed, resonant filter: a dirty electric piano, the 303's filter doing the work.
pub const RHODES_DIRT: PatchSpec = PatchSpec {
    name: "RHODES DIRT",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-low"),
            root_hz: 32.23,
            key_low: 0,
            key_high: 41,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-mid"),
            root_hz: 260.74,
            key_low: 42,
            key_high: 71,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("rhodes-high"),
            root_hz: 1045.90,
            key_low: 72,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.32,
        resonance: 0.72,
        env_mod: 0.75,
        decay: 0.6,
        accent: 0.7,
    },
};

/// A plucked zither, dying: `DECAY` and `ACCENT` own this patch.
pub const KOTO_PLUCK: PatchSpec = PatchSpec {
    name: "KOTO PLUCK",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("koto-low"),
            root_hz: 486.33,
            key_low: 0,
            key_high: 76,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("koto-high"),
            root_hz: 987.30,
            key_low: 77,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.65,
        resonance: 0.3,
        env_mod: 0.5,
        decay: 0.45,
        accent: 0.5,
    },
};

/// The same zither's tremolo, recorded — not an LFO, because an LFO belongs to the machine and this belongs to the sound.
pub const KOTO_TREM: PatchSpec = PatchSpec {
    name: "KOTO TREM",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("koto-trem-low"),
            root_hz: 246.09,
            key_low: 0,
            key_high: 70,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("koto-trem-high"),
            root_hz: 984.38,
            key_low: 71,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.4,
        env_mod: 0.35,
        decay: 0.75,
        accent: 0.3,
    },
};

/// A plucked electric bass: the sampler under a 303 line.
pub const BASS_FINGER: PatchSpec = PatchSpec {
    name: "BASS FINGER",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("bass-round"),
        root_hz: 64.45,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.35,
        env_mod: 0.55,
        decay: 0.4,
        accent: 0.45,
    },
};

/// The thick electric bass with the filter almost shut: a sub, for a 303 line to sit on.
pub const BASS_SUB: PatchSpec = PatchSpec {
    name: "BASS SUB",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("bass-deep"),
        root_hz: 64.45,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.22,
        resonance: 0.2,
        env_mod: 0.3,
        decay: 0.8,
        accent: 0.2,
    },
};

/// A struck wine glass: a bell, two registers, and the brightest patch in the box.
pub const GLASS_BELL: PatchSpec = PatchSpec {
    name: "GLASS BELL",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("glass-bell-low"),
            root_hz: 629.88,
            key_low: 0,
            key_high: 79,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("glass-bell-high"),
            root_hz: 1180.66,
            key_low: 80,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.85,
        resonance: 0.3,
        env_mod: 0.45,
        decay: 0.55,
        accent: 0.4,
    },
};

/// A wine glass rubbed into a sustained ring, looped: the patch a `CUTOFF` LFO is for.
pub const GLASS_WASH: PatchSpec = PatchSpec {
    name: "GLASS WASH",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("glass-wash-low"),
            root_hz: 735.35,
            key_low: 0,
            key_high: 81,
            level: 1.0,
            looped: true,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("glass-wash-high"),
            root_hz: 1177.73,
            key_low: 82,
            key_high: 127,
            level: 1.0,
            looped: true,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.5,
        env_mod: 0.2,
        decay: 0.85,
        accent: 0.15,
    },
};

/// The `TakkaSampler` bank's patches, in the order the patch card offers them.
///
/// Sixteen, and the first is the one a fresh device opens on: a patch box is the machine's first journey, so it is a list a
/// player reads rather than a set a loader happens to find.
pub const TAKKA_PATCHES: [PatchSpec; 16] = [
    INIT,
    ORGAN_PAD,
    ORGAN_STAB,
    STRING_BED,
    STRING_PIZZ,
    FLUTE_SOLO,
    MARIMBA_SOFT,
    MARIMBA_HARD,
    RHODES_GLASS,
    RHODES_DIRT,
    KOTO_PLUCK,
    KOTO_TREM,
    BASS_FINGER,
    BASS_SUB,
    GLASS_BELL,
    GLASS_WASH,
];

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
        .map(|zone| {
            let sample = match zone.sample {
                SampleSource::Bundled(name) => decoded(name, rate),
            };
            let len = sample.len() as f32;
            let region = acid_core::sampler::Region {
                start: 0.0,
                end: len,
                sustain: zone.looped.then_some(acid_core::sampler::Loop {
                    start: 0.0,
                    end: len,
                }),
            };
            Zone {
                sample,
                root_hz: zone.root_hz,
                key_low: zone.key_low,
                key_high: zone.key_high,
                level: zone.level,
                region,
            }
        })
        .collect();
    Arc::new(Patch {
        name: spec.name.to_string(),
        zones,
        launch: spec.launch,
    })
}

/// The factory patch spec `name` names, or `None` for a name this build does not ship.
pub fn spec(name: &str) -> Option<&'static PatchSpec> {
    crate::sampler_banks::all_patches().find(|spec| spec.name == name)
}

/// The pool recording `name` names, or `None` when the pool carries no such entry.
pub fn pool_entry(name: &str) -> Option<&'static PoolEntry> {
    POOL.iter().find(|entry| entry.name == name)
}

/// The patch `name` names, at `rate` — or `None` for a name this build does not ship. The one lookup of "which patch is this
/// name", so a session's word and the card's row cannot mean two patches.
pub fn named(name: &str, rate: f32) -> Option<Arc<Patch>> {
    spec(name).map(|spec| compile(spec, rate))
}

/// The first sounding zone's recording of the patch `name` at `rate` — the single sample an audition loops, so the
/// card's preview decodes only the zone it plays rather than compiling the whole patch.
///
/// `None` for a name nobody ships or a patch whose zones carry no audio; a bundled recording is never empty, so the
/// first zone of every shipped patch answers.
pub fn preview_sample(name: &str, rate: f32) -> Option<Arc<[f32]>> {
    let spec = spec(name)?;
    spec.zones.iter().find_map(|zone| {
        let sample = match zone.sample {
            SampleSource::Bundled(pool) => decoded(pool, rate),
        };
        (!sample.is_empty()).then_some(sample)
    })
}

/// The six launch positions of the patch `name`, or `None` for a name nobody ships.
///
/// The tone a patch hands the knobs, read off the spec: a pick seeds the six atomics from this, which needs no sample rate —
/// only the samples wait for the stream.
pub fn launch(name: &str) -> Option<Tone> {
    spec(name).map(|spec| spec.launch)
}

/// Whether `name` is one of the patches that ships — the question a document's repair asks, and one that needs no rate: a
/// spec's zones are descriptions, not samples.
pub fn ships(name: &str) -> bool {
    spec(name).is_some()
}

/// How many zones the patch `name` names has, or `None` for a name nobody ships.
///
/// The count a saved `ZONE` knob is clamped to. Read off the spec, so a load does not decode a recording to find out how many
/// zones its patch has.
pub fn zone_count(name: &str) -> Option<usize> {
    spec(name).map(|spec| spec.zones.len())
}

/// The name of the patch a sampler opens on, and the one a session that names nothing opens on.
///
/// The name, not the patch: a file that names no patch means this one, and `sanitize` asks for this word to know how many
/// zones "no name" has. Compiling it needs a rate; naming it does not.
pub fn first_name() -> &'static str {
    TAKKA_PATCHES[0].name
}

/// The patch a sampler opens on, and the one a session that names nothing opens on.
pub fn first_patch(rate: f32) -> Arc<Patch> {
    named(TAKKA_PATCHES[0].name, rate).expect("the first patch is one this build ships")
}

/// A patch with no zones: the machine the audio thread builds for a sampler whose patch cannot be resolved at all.
///
/// It **carries the name it stands for**, and that is not a detail: `fill_if_silent` compares the published patch's name
/// against the name it was asked for once a frame, so a silent patch with no name would never match and would republish an
/// allocation every frame for ever.
pub fn silent(name: &str) -> Arc<Patch> {
    Arc::new(Patch {
        name: name.to_string(),
        zones: Vec::new(),
        launch: Tone::LAUNCH,
    })
}

/// Re-resolve every sampler at a new rate: the audio device changed, so every decoded recording is the wrong length.
///
/// Through **the one lookup** (`patch_library::resolve_for_kind`), because a player's patch is a folder and its files have
/// to be re-read at the new rate too, from the folder of the device's own kind (falling back to the other kind and the
/// legacy root). Asking the factory table alone leaves a user patch's files at the old rate and the machine playing them
/// at the wrong pitch — sharp or flat for ever, and silent about it. A device that names no patch, or names one with nothing
/// behind it, is left alone: it is already playing the silence it means.
///
/// Answers how many were republished, which is what a test has to see.
/// `root` is `<data>/patches`, a parameter for `fill_if_silent`'s reason: a function that reads the player's own data
/// directory makes a test read the developer's.
pub fn republish_samplers(rack: &crate::device::Rack, rate: f32, root: &Path) -> usize {
    let mut republished = 0;
    for device in rack.devices() {
        if !device.state.kind.has_patch() {
            continue;
        }
        let Some(name) = device.state.patch().map(|patch| patch.name.clone()) else {
            continue;
        };
        let mut problems = Vec::new();
        if let Some(patch) = crate::patch_library::resolve_for_kind(
            root,
            device.state.kind,
            &name,
            rate,
            &mut problems,
        ) {
            device.state.set_patch(patch);
            republished += 1;
        }
    }
    republished
}

/// Land a patch an import produced: it is the sound this machine plays, from this frame.
///
/// **A publish and not a wait.** [`fill_if_silent`] settles on the patch's *name*, and `ADD A ZONE` adds to the patch that is
/// already playing — the name on both sides of the import is the same — so a frame that waits for a name to resolve has nothing
/// to do. Waiting was a player adding a zone, reading `ADDED TO PIANO - 2 ZONES, ROOTED A4, ONE SHOT` on the status line and
/// hearing the one-zone patch until the next load. The name still goes into the wait, because a rate change re-reads through it.
pub fn land_import(state: &SharedState, imported: &crate::patch_library::ImportedPatch) {
    state.set_want_patch(Some(imported.name.clone()));
    state.set_patch(Arc::new(imported.patch.clone()));
}

/// Follow a renamed patch across the rack: every device of `kind` whose wanted patch is `old` keeps wanting the renamed
/// name, and every device of `kind` still publishing a patch called `old` gets `renamed.patch`. Devices of the other
/// patch kind are left alone — their same-named copy is a different patch. Answers how many devices it touched.
pub fn land_rename(
    rack: &crate::device::Rack,
    kind: crate::device::DeviceKind,
    old: &str,
    renamed: &crate::patch_library::RenamedPatch,
) -> usize {
    let mut touched = 0;
    for device in rack.devices() {
        if device.state.kind.patch_folder() != kind.patch_folder() {
            continue;
        }
        let mut changed = false;
        if device.state.want_patch().as_deref() == Some(old) {
            device.state.set_want_patch(Some(renamed.name.clone()));
            changed = true;
        }
        if device.state.patch().is_some_and(|patch| patch.name == old) {
            device.state.set_patch(Arc::clone(&renamed.patch));
            changed = true;
        }
        if changed {
            touched += 1;
        }
    }
    touched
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
/// rate was not yet known, and where a name whose patch is gone lands on **silence that keeps the name** rather than a
/// substitute — the same promise the book makes for a kit.
///
/// `set_patch`, not `adopt_patch`: a document's six tone knobs are poured before this runs, and a *pick* seeds them itself
/// through [`SharedState::seed_tone`], which needs no rate. A patch arriving here must never move a hand's work.
pub fn fill_if_silent(
    state: &SharedState,
    rate: f32,
    dir: &Path,
    problems: &mut Vec<(String, ImportError)>,
) -> bool {
    if !state.kind.has_patch() {
        return false;
    }
    let wanted = state.want_patch();
    let name = wanted.as_deref().unwrap_or_else(|| first_name());
    // Already playing the one it was asked for: the common case, once a frame, and one compare.
    if state.patch().is_some_and(|patch| patch.name == name) {
        return false;
    }
    // Code first, then the player's folder. A name with nothing behind it is **silence carrying that name** — the book's
    // rule for a kit whose folder has gone, and what lets a restored folder bring the sound back.
    let patch =
        crate::patch_library::resolve(name, rate, dir, problems).unwrap_or_else(|| silent(name));
    state.set_patch(patch);
    true
}
