//! The CHOPPER's factory break banks: nine genre banks of eight breaks each, and the picker's catalogue.
//!
//! The table mirrors the synth bank catalogues (`juno_banks`, `fm_banks`, `tx81z_banks`): the factory banks come first
//! in a fixed order, and the player's own breaks — the WAVs under `<data>/breaks/` — are listed after them as one user
//! bank. A factory break is named by its plain name and its genre bank; a saved CHOPPER stores just that name, and
//! [`crate::persist::load_break`] resolves a factory name back to its bundled bytes, so selecting one never copies it
//! into the player's store.
//!
//! Every factory break's WAV lives at `breaks/<genre>/<name>.wav` beside this crate and is compiled in with
//! `include_bytes!`. Each entry in [`FACTORY_BANKS`] carries its own bundled bytes, so the name, the path and the bytes
//! are one fact: `bundled_break!` derives the path from the `(genre, name)` pair it writes into the row. Task 8 bundles
//! only a seed set (`Funk`'s first two breaks) to prove the decode → normalise → publish pipeline; Task 9 fills all nine
//! genres, sets each break's real `bar_start`/`bar_end` markers and `default_grid`, and records the attribution beside the
//! table. Until then a break whose WAV is not bundled has `bytes: None`, `bar_end == 0.0` (the whole sample, the
//! save-file convention) and `factory_break_bytes` answers `None` for it.

use acid_core::pattern::Grid;

use crate::patch::PatchBank;

/// One break in a factory bank: its name, the bar's span in seconds and the grid it slices onto.
///
/// `bar_end == 0.0` means the whole sample and resolves to the decoded duration on load, the same convention
/// [`SavedChopper`](crate::persist::SavedChopper) uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakMeta {
    pub name: &'static str,
    pub bar_start: f32,
    pub bar_end: f32,
    pub default_grid: Grid,
    /// The WAV compiled in from `breaks/<genre>/<name>.wav`, or `None` until Task 9 bundles it.
    pub(crate) bytes: Option<&'static [u8]>,
}

/// One factory bank: a genre and its eight breaks, in the order the picker lists them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakBank {
    pub name: &'static str,
    pub breaks: &'static [BreakMeta],
}

/// The picker key of the bank that holds the player's own breaks under `<data>/breaks/`.
pub const USER_BANK_KEY: &str = "user";
/// The title that bank shows in the picker.
pub const USER_BANK_TITLE: &str = "YOUR BREAKS";

/// A break that ships in the binary, plain-named and sliced on the sixteenth grid unless it says otherwise.
const fn brk(name: &'static str, bar_start: f32, bar_end: f32, default_grid: Grid) -> BreakMeta {
    BreakMeta {
        name,
        bar_start,
        bar_end,
        default_grid,
        bytes: None,
    }
}

/// A factory break whose WAV is bundled: the `(genre, name)` pair emits both the table row and the
/// `breaks/<genre>/<name>.wav` path, so the two cannot disagree.
macro_rules! bundled_break {
    ($genre:literal, $name:literal, $bar_start:expr, $bar_end:expr, $grid:expr) => {
        BreakMeta {
            name: $name,
            bar_start: $bar_start,
            bar_end: $bar_end,
            default_grid: $grid,
            bytes: Some(include_bytes!(concat!(
                "../breaks/",
                $genre,
                "/",
                $name,
                ".wav"
            ))),
        }
    };
}

/// The nine factory genre banks, in picker order.
///
/// The names are the table's contract with Task 9's content: each break's WAV must be bundled under
/// `breaks/<genre>/<name>.wav` with the markers and grid recorded here. The two `Funk` seeds carry their true span (one
/// second); every other break's `bar_end` is `0.0` (the whole sample) until Task 9's content sets it.
pub const FACTORY_BANKS: &[BreakBank] = &[
    BreakBank {
        name: "Funk",
        breaks: &[
            bundled_break!("Funk", "funk-one", 0.0, 1.0, Grid::Sixteenth),
            bundled_break!("Funk", "cold-sweat", 0.0, 1.0, Grid::Sixteenth),
            brk("naked-groove", 0.0, 0.0, Grid::Sixteenth),
            brk("clav-hit", 0.0, 0.0, Grid::Sixteenth),
            brk("wah-drums", 0.0, 0.0, Grid::Sixteenth),
            brk("tight-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("soul-kick", 0.0, 0.0, Grid::Sixteenth),
            brk("raw-funk", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Hip-Hop",
        breaks: &[
            brk("boom-bap", 0.0, 0.0, Grid::Sixteenth),
            brk("dusty-loop", 0.0, 0.0, Grid::Sixteenth),
            brk("crate-dig", 0.0, 0.0, Grid::Sixteenth),
            brk("street-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("vinyl-kick", 0.0, 0.0, Grid::Sixteenth),
            brk("head-nod", 0.0, 0.0, Grid::Sixteenth),
            brk("block-party", 0.0, 0.0, Grid::Sixteenth),
            brk("swing-hat", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Jungle/DnB",
        breaks: &[
            brk("amen-recreation", 0.0, 0.0, Grid::Sixteenth),
            brk("think-recreation", 0.0, 0.0, Grid::Sixteenth),
            brk("apache-recreation", 0.0, 0.0, Grid::Sixteenth),
            brk("ragga-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("liquid-loop", 0.0, 0.0, Grid::Sixteenth),
            brk("half-time", 0.0, 0.0, Grid::Sixteenth),
            brk("jungle-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("dnb-roll", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Breakbeat",
        breaks: &[
            brk("big-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("funky-mule", 0.0, 0.0, Grid::Sixteenth),
            brk("classic-break", 0.0, 0.0, Grid::Sixteenth),
            brk("acid-break", 0.0, 0.0, Grid::Sixteenth),
            brk("rock-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("scratch-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("heavy-kick", 0.0, 0.0, Grid::Sixteenth),
            brk("b-boy", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "House",
        breaks: &[
            brk("four-on-floor", 0.0, 0.0, Grid::Sixteenth),
            brk("chicago-hat", 0.0, 0.0, Grid::Sixteenth),
            brk("deep-loop", 0.0, 0.0, Grid::Sixteenth),
            brk("disco-kick", 0.0, 0.0, Grid::Sixteenth),
            brk("garage-shuffle", 0.0, 0.0, Grid::Sixteenth),
            brk("jack-track", 0.0, 0.0, Grid::Sixteenth),
            brk("warehouse", 0.0, 0.0, Grid::Sixteenth),
            brk("piano-house", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Techno",
        breaks: &[
            brk("detroit-loop", 0.0, 0.0, Grid::Sixteenth),
            brk("dark-kick", 0.0, 0.0, Grid::Sixteenth),
            brk("industrial", 0.0, 0.0, Grid::Sixteenth),
            brk("minimal-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("techno-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("acid-drums", 0.0, 0.0, Grid::Sixteenth),
            brk("rave-break", 0.0, 0.0, Grid::Sixteenth),
            brk("club-kick", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Dub",
        breaks: &[
            brk("reggae-skank", 0.0, 0.0, Grid::Sixteenth),
            brk("one-drop", 0.0, 0.0, Grid::Sixteenth),
            brk("steppers", 0.0, 0.0, Grid::Sixteenth),
            brk("dub-chamber", 0.0, 0.0, Grid::Sixteenth),
            brk("roots-riddim", 0.0, 0.0, Grid::Sixteenth),
            brk("echo-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("rockers", 0.0, 0.0, Grid::Sixteenth),
            brk("studio-one", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "IDM",
        breaks: &[
            brk("glitch-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("broken-loop", 0.0, 0.0, Grid::Sixteenth),
            brk("click-roll", 0.0, 0.0, Grid::Sixteenth),
            brk("granular", 0.0, 0.0, Grid::Sixteenth),
            brk("skitter", 0.0, 0.0, Grid::Sixteenth),
            brk("machine-drums", 0.0, 0.0, Grid::Sixteenth),
            brk("micro-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("drill-core", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Rock",
        breaks: &[
            brk("rock-steady", 0.0, 0.0, Grid::Sixteenth),
            brk("garage-rock", 0.0, 0.0, Grid::Sixteenth),
            brk("punk-beat", 0.0, 0.0, Grid::Sixteenth),
            brk("led-riff", 0.0, 0.0, Grid::Sixteenth),
            brk("heavy-rock", 0.0, 0.0, Grid::Sixteenth),
            brk("stadium", 0.0, 0.0, Grid::Sixteenth),
            brk("classic-rock", 0.0, 0.0, Grid::Sixteenth),
            brk("riff-drums", 0.0, 0.0, Grid::Sixteenth),
        ],
    },
];

/// The bundled WAV bytes of the factory break `(genre, name)`, or `None` when that break's WAV is not bundled yet (or
/// the pair is not in [`FACTORY_BANKS`]).
pub fn factory_break_bytes(genre: &str, name: &str) -> Option<&'static [u8]> {
    FACTORY_BANKS
        .iter()
        .find(|bank| bank.name == genre)?
        .breaks
        .iter()
        .find(|brk| brk.name == name)?
        .bytes
}

/// The genre bank `name` belongs to, or `None` when it is not one of the factory break names.
pub fn bank_of(name: &str) -> Option<&'static str> {
    FACTORY_BANKS
        .iter()
        .find(|bank| bank.breaks.iter().any(|brk| brk.name == name))
        .map(|bank| bank.name)
}

/// Whether `name` is one of the factory break names: the names a saved break and a user import must never take.
pub fn is_factory_break_name(name: &str) -> bool {
    bank_of(name).is_some()
}

/// The factory break `name` with its metadata and bundled bytes, or `None` when the name is not a factory break or its
/// WAV is not bundled yet.
pub fn find_factory_break(name: &str) -> Option<(&'static BreakMeta, &'static [u8])> {
    let meta = FACTORY_BANKS
        .iter()
        .flat_map(|bank| bank.breaks.iter())
        .find(|brk| brk.name == name)?;
    Some((meta, meta.bytes?))
}

/// The bank key the picker opens on when the loaded break names no genre: the first factory bank.
pub fn default_bank_key() -> &'static str {
    FACTORY_BANKS
        .first()
        .map_or(USER_BANK_KEY, |bank| bank.name)
}

/// Whether `key` names one of the picker's banks: a factory genre or the user bank.
pub fn is_bank_key(key: &str) -> bool {
    key == USER_BANK_KEY || FACTORY_BANKS.iter().any(|bank| bank.name == key)
}

/// Every bank the break picker lists: the nine factory genre banks in table order, then the player's own breaks — the
/// WAV names under `<data>/breaks/` — as one user bank when there are any.
///
/// The shared synth card carries a bank's entries in [`PatchBank::voices`]; for the CHOPPER they are break names.
pub fn banks(user_breaks: &[String]) -> Vec<PatchBank> {
    let mut out = Vec::with_capacity(FACTORY_BANKS.len() + 1);
    for bank in FACTORY_BANKS {
        out.push(PatchBank {
            key: bank.name.to_string(),
            title: bank.name.to_string(),
            voices: bank.breaks.iter().map(|brk| brk.name.to_string()).collect(),
        });
    }
    if !user_breaks.is_empty() {
        out.push(PatchBank {
            key: USER_BANK_KEY.to_string(),
            title: USER_BANK_TITLE.to_string(),
            voices: user_breaks.to_vec(),
        });
    }
    out
}
