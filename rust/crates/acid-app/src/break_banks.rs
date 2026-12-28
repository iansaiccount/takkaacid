//! The CHOPPER's factory break banks: nine genre banks of eight breaks each, and the picker's catalogue.
//!
//! The table mirrors the synth bank catalogues (`junior_banks`, `fm_banks`, `texzy_banks`): the factory banks come first
//! in a fixed order, and the player's own breaks — the WAVs under `<data>/breaks/` — are listed after them as one user
//! bank. A factory break is named by its plain name and its genre bank; a saved CHOPPER stores just that name, and
//! [`crate::persist::load_break`] resolves a factory name back to its bundled bytes, so selecting one never copies it
//! into the player's store.
//!
//! Every factory break's WAV lives at `breaks/<genre>/<name>.wav` beside this crate and is compiled in with
//! `include_bytes!`. Each entry in [`FACTORY_BANKS`] carries its own bundled bytes, so the name, the path and the bytes
//! are one fact: `bundled_break!` derives the path from the `(genre, name)` pair it writes into the row. Each break is
//! a mono 48 kHz 16-bit WAV peak-normalised to [`crate::normalise::CEILING`] (0.89), scrubbed of leading and trailing
//! silence and cut to whole bars of its source loop; `bar_start` is `0.0` and `bar_end` is that loop's length in
//! seconds, so a break's default slice span is the whole file.
//!
//! # Attribution
//!
//! All seventy-two breaks are **CC0 1.0** (public domain dedication,
//! <https://creativecommons.org/publicdomain/zero/1.0/>) sounds downloaded from Freesound (<https://freesound.org>) as
//! the sound's HQ preview and normalised here. The source column is the sound's Freesound page; the author is the
//! uploader named on that page. Four of the classic breaks ship as CC0 *recreations* and never as the original
//! recordings: `amen-recreation` (a from-scratch FL Studio remake), `amen-recreated`, `amen-reprise` and
//! `think-recreation` (synthetic drums in SunVox). `funky-drummer`, `hammerhead-fd`, `grinder-break`, `pure-break`
//! and `indian-slope` are likewise built from the uploader's own drum sounds or drum machine, not sampled from any
//! record.
//!
//! | Bank | Break | Source (freesound.org) | Author | Licence |
//! | --- | --- | --- | --- | --- |
//! | Funk | funky-drummer | /people/vekoN/sounds/653512/ | vekoN | CC0 |
//! | Funk | hammerhead-fd | /people/Bronxio/sounds/239474/ | Bronxio | CC0 |
//! | Funk | funk-loop-120 | /people/Liquid_Tribal/sounds/585466/ | Liquid_Tribal | CC0 |
//! | Funk | funky-stereo-140 | /people/unfa/sounds/259869/ | unfa | CC0 |
//! | Funk | drum-break-funky | /people/Theo_Lusvordes/sounds/777712/ | Theo_Lusvordes | CC0 |
//! | Funk | indian-slope | /people/BillytheFish/sounds/788160/ | BillytheFish | CC0 |
//! | Funk | pure-break | /people/vekoN/sounds/653511/ | vekoN | CC0 |
//! | Funk | funk-d-120 | /people/AKUSTIKA/sounds/512255/ | AKUSTIKA | CC0 |
//! | Hip-Hop | boom-bap-86 | /people/sub33/sounds/591229/ | sub33 | CC0 |
//! | Hip-Hop | beat-n2 | /people/TheFlakesMaster/sounds/404006/ | TheFlakesMaster | CC0 |
//! | Hip-Hop | hip-hop-loop-90 | /people/S0LKER/sounds/808374/ | S0LKER | CC0 |
//! | Hip-Hop | street-beat | /people/KatHakaku/sounds/60234/ | KatHakaku | CC0 |
//! | Hip-Hop | apartment-loop | /people/deleted_user_5042749/sounds/489034/ | deleted_user_5042749 | CC0 |
//! | Hip-Hop | nyhh-loop | /people/vivalavinil/sounds/368757/ | vivalavinil | CC0 |
//! | Hip-Hop | trip-hop-82 | /people/Dpath/sounds/671322/ | Dpath | CC0 |
//! | Hip-Hop | heavy-thump | /people/cheeseymofodude/sounds/157719/ | cheeseymofodude | CC0 |
//! | Jungle/DnB | amen-recreation | /people/JapanYoshiTheGamer/sounds/576562/ | JapanYoshiTheGamer | CC0 |
//! | Jungle/DnB | amen-recreated | /people/extremonomia/sounds/734423/ | extremonomia | CC0 |
//! | Jungle/DnB | amen-reprise | /people/apoplexia.music/sounds/82509/ | apoplexia.music | CC0 |
//! | Jungle/DnB | think-recreation | /people/vekoN/sounds/540737/ | vekoN | CC0 |
//! | Jungle/DnB | grinder-break | /people/vekoN/sounds/540732/ | vekoN | CC0 |
//! | Jungle/DnB | obsidian-break | /people/midge-f/sounds/810427/ | midge-f | CC0 |
//! | Jungle/DnB | jungle-thought | /people/Bronxio/sounds/239078/ | Bronxio | CC0 |
//! | Jungle/DnB | dnb-174 | /people/hardwareshaba/sounds/337825/ | hardwareshaba | CC0 |
//! | Breakbeat | oldskool-break | /people/SiliconMusic/sounds/844832/ | SiliconMusic | CC0 |
//! | Breakbeat | oldskool-pitched | /people/SiliconMusic/sounds/845495/ | SiliconMusic | CC0 |
//! | Breakbeat | acoustic-breakbeat-157 | /people/unfa/sounds/185615/ | unfa | CC0 |
//! | Breakbeat | chunky-chonker-130 | /people/synxwtf/sounds/615758/ | synxwtf | CC0 |
//! | Breakbeat | jungle-study | /people/deleted_user_2906614/sounds/269495/ | deleted_user_2906614 | CC0 |
//! | Breakbeat | gritty-drums-130 | /people/hydroxian/sounds/794324/ | hydroxian | CC0 |
//! | Breakbeat | breakbeat-one | /people/Onethatguylol6252./sounds/751061/ | Onethatguylol6252. | CC0 |
//! | Breakbeat | breakloop-175 | /people/6Thousand/sounds/836265/ | 6Thousand | CC0 |
//! | House | four-on-floor-128 | /people/daveanders/sounds/478853/ | daveanders | CC0 |
//! | House | house-loop-four | /people/zgump/sounds/87440/ | zgump | CC0 |
//! | House | plain-house | /people/kejkz/sounds/16447/ | kejkz | CC0 |
//! | House | funky-house-126 | /people/Ceox/sounds/128673/ | Ceox | CC0 |
//! | House | house-oddity-130 | /people/hello_flowers/sounds/34037/ | hello_flowers | CC0 |
//! | House | whu-houser-120 | /people/CVLTIV8R/sounds/687994/ | CVLTIV8R | CC0 |
//! | House | house-loop-128 | /people/WildBurne/sounds/555678/ | WildBurne | CC0 |
//! | House | house-loop-128-2 | /people/inlinebeats/sounds/619327/ | inlinebeats | CC0 |
//! | Techno | techno-loop-126 | /people/Liquid_Tribal/sounds/585260/ | Liquid_Tribal | CC0 |
//! | Techno | techno-loop-117 | /people/Liquid_Tribal/sounds/584940/ | Liquid_Tribal | CC0 |
//! | Techno | edm-loop-140 | /people/Fupicat/sounds/554146/ | Fupicat | CC0 |
//! | Techno | techno-two-three | /people/nowism/sounds/484480/ | nowism | CC0 |
//! | Techno | techno-ankylosing | /people/carbilicon/sounds/65188/ | carbilicon | CC0 |
//! | Techno | techno-mind-control | /people/carbilicon/sounds/65189/ | carbilicon | CC0 |
//! | Techno | techno-insect-dance | /people/carbilicon/sounds/65192/ | carbilicon | CC0 |
//! | Techno | techno-base06 | /people/frankum/sounds/157319/ | frankum | CC0 |
//! | Dub | reggae-backbeat | /people/bigjoedrummer/sounds/77299/ | bigjoedrummer | CC0 |
//! | Dub | roots-drumloop-99 | /people/zuluonedrop/sounds/168161/ | zuluonedrop | CC0 |
//! | Dub | roots-drumloop-92 | /people/zuluonedrop/sounds/168163/ | zuluonedrop | CC0 |
//! | Dub | roots-drumloop-114 | /people/zuluonedrop/sounds/168162/ | zuluonedrop | CC0 |
//! | Dub | don-gorgon-drums | /people/zuluonedrop/sounds/165917/ | zuluonedrop | CC0 |
//! | Dub | roots-drum-mix | /people/zuluonedrop/sounds/255052/ | zuluonedrop | CC0 |
//! | Dub | dancehall-drum | /people/cheeseymofodude/sounds/157666/ | cheeseymofodude | CC0 |
//! | Dub | reggae-fill | /people/bigjoedrummer/sounds/77306/ | bigjoedrummer | CC0 |
//! | IDM | industrial-glitch-90 | /people/CVLTIV8R/sounds/787193/ | CVLTIV8R | CC0 |
//! | IDM | glitchy-16 | /people/CAT-FOX_ALEX/sounds/882176/ | CAT-FOX_ALEX | CC0 |
//! | IDM | glitched-127 | /people/so6er/sounds/757856/ | so6er | CC0 |
//! | IDM | glitch-beat-128 | /people/tec_studio/sounds/448335/ | tec_studio | CC0 |
//! | IDM | glitch-loop-108 | /people/cubix/sounds/124384/ | cubix | CC0 |
//! | IDM | commander-drummer | /people/KatHakaku/sounds/40125/ | KatHakaku | CC0 |
//! | IDM | glitch-two | /people/KatHakaku/sounds/36585/ | KatHakaku | CC0 |
//! | IDM | son-pattern-lsdj | /people/KatHakaku/sounds/54123/ | KatHakaku | CC0 |
//! | Rock | rock-loop | /people/jmayoff/sounds/256256/ | jmayoff | CC0 |
//! | Rock | casio-rock | /people/mikemunkie/sounds/66885/ | mikemunkie | CC0 |
//! | Rock | rock-beat-loop | /people/bigjoedrummer/sounds/77390/ | bigjoedrummer | CC0 |
//! | Rock | acoustic-rock-120 | /people/YSJ_Sounds/sounds/171600/ | YSJ_Sounds | CC0 |
//! | Rock | rock-fill | /people/xaq9000/sounds/783953/ | xaq9000 | CC0 |
//! | Rock | rock-beat-fill | /people/bigjoedrummer/sounds/77294/ | bigjoedrummer | CC0 |
//! | Rock | roomy-tone | /people/xaq9000/sounds/783954/ | xaq9000 | CC0 |
//! | Rock | acoustic-kit-014 | /people/mika55/sounds/194407/ | mika55 | CC0 |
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
    /// The WAV compiled in from `breaks/<genre>/<name>.wav`.
    pub(crate) bytes: &'static [u8],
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

/// A factory break whose WAV is bundled: the `(genre, name)` pair emits both the table row and the
/// `breaks/<genre>/<name>.wav` path, so the two cannot disagree.
macro_rules! bundled_break {
    ($genre:literal, $name:literal, $bar_start:expr, $bar_end:expr, $grid:expr) => {
        BreakMeta {
            name: $name,
            bar_start: $bar_start,
            bar_end: $bar_end,
            default_grid: $grid,
            bytes: include_bytes!(concat!("../breaks/", $genre, "/", $name, ".wav")),
        }
    };
}

/// The nine factory genre banks, in picker order.
///
/// Every break ships a bundled WAV under `breaks/<genre>/<name>.wav`; `bar_start` is `0.0`, `bar_end` is that break's
/// loop length in seconds and `default_grid` the grid it slices onto by default.
pub const FACTORY_BANKS: &[BreakBank] = &[
    BreakBank {
        name: "Funk",
        breaks: &[
            bundled_break!("Funk", "funky-drummer", 0.0, 2.376, Grid::Sixteenth),
            bundled_break!("Funk", "hammerhead-fd", 0.0, 2.667, Grid::Sixteenth),
            bundled_break!("Funk", "funk-loop-120", 0.0, 2.000, Grid::Sixteenth),
            bundled_break!("Funk", "funky-stereo-140", 0.0, 1.714, Grid::Sixteenth),
            bundled_break!("Funk", "drum-break-funky", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Funk", "indian-slope", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Funk", "pure-break", 0.0, 2.727, Grid::Sixteenth),
            bundled_break!("Funk", "funk-d-120", 0.0, 2.000, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Hip-Hop",
        breaks: &[
            bundled_break!("Hip-Hop", "boom-bap-86", 0.0, 2.791, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "beat-n2", 0.0, 2.675, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "hip-hop-loop-90", 0.0, 2.667, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "street-beat", 0.0, 2.744, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "apartment-loop", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "nyhh-loop", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "trip-hop-82", 0.0, 2.927, Grid::Sixteenth),
            bundled_break!("Hip-Hop", "heavy-thump", 0.0, 2.200, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Jungle/DnB",
        breaks: &[
            bundled_break!("Jungle/DnB", "amen-recreation", 0.0, 2.667, Grid::Sixteenth),
            bundled_break!("Jungle/DnB", "amen-recreated", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Jungle/DnB", "amen-reprise", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!(
                "Jungle/DnB",
                "think-recreation",
                0.0,
                2.121,
                Grid::Sixteenth
            ),
            bundled_break!("Jungle/DnB", "grinder-break", 0.0, 2.743, Grid::Sixteenth),
            bundled_break!("Jungle/DnB", "obsidian-break", 0.0, 2.857, Grid::Sixteenth),
            bundled_break!("Jungle/DnB", "jungle-thought", 0.0, 2.400, Grid::Sixteenth),
            bundled_break!("Jungle/DnB", "dnb-174", 0.0, 2.617, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Breakbeat",
        breaks: &[
            bundled_break!("Breakbeat", "oldskool-break", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Breakbeat", "oldskool-pitched", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!(
                "Breakbeat",
                "acoustic-breakbeat-157",
                0.0,
                1.537,
                Grid::Sixteenth
            ),
            bundled_break!(
                "Breakbeat",
                "chunky-chonker-130",
                0.0,
                1.846,
                Grid::Sixteenth
            ),
            bundled_break!("Breakbeat", "jungle-study", 0.0, 2.832, Grid::Sixteenth),
            bundled_break!("Breakbeat", "gritty-drums-130", 0.0, 1.846, Grid::Sixteenth),
            bundled_break!("Breakbeat", "breakbeat-one", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Breakbeat", "breakloop-175", 0.0, 2.743, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "House",
        breaks: &[
            bundled_break!("House", "four-on-floor-128", 0.0, 1.933, Grid::Sixteenth),
            bundled_break!("House", "house-loop-four", 0.0, 2.168, Grid::Sixteenth),
            bundled_break!("House", "plain-house", 0.0, 2.006, Grid::Sixteenth),
            bundled_break!("House", "funky-house-126", 0.0, 1.905, Grid::Sixteenth),
            bundled_break!("House", "house-oddity-130", 0.0, 1.856, Grid::Sixteenth),
            bundled_break!("House", "whu-houser-120", 0.0, 2.000, Grid::Sixteenth),
            bundled_break!("House", "house-loop-128", 0.0, 1.875, Grid::Sixteenth),
            bundled_break!("House", "house-loop-128-2", 0.0, 1.875, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Techno",
        breaks: &[
            bundled_break!("Techno", "techno-loop-126", 0.0, 1.904, Grid::Sixteenth),
            bundled_break!("Techno", "techno-loop-117", 0.0, 2.053, Grid::Sixteenth),
            bundled_break!("Techno", "edm-loop-140", 0.0, 1.714, Grid::Sixteenth),
            bundled_break!("Techno", "techno-two-three", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Techno", "techno-ankylosing", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Techno", "techno-mind-control", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Techno", "techno-insect-dance", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Techno", "techno-base06", 0.0, 2.200, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Dub",
        breaks: &[
            bundled_break!("Dub", "reggae-backbeat", 0.0, 2.307, Grid::Sixteenth),
            bundled_break!("Dub", "roots-drumloop-99", 0.0, 2.429, Grid::Sixteenth),
            bundled_break!("Dub", "roots-drumloop-92", 0.0, 2.609, Grid::Sixteenth),
            bundled_break!("Dub", "roots-drumloop-114", 0.0, 2.105, Grid::Sixteenth),
            bundled_break!("Dub", "don-gorgon-drums", 0.0, 2.667, Grid::Sixteenth),
            bundled_break!("Dub", "roots-drum-mix", 0.0, 3.077, Grid::Sixteenth),
            bundled_break!("Dub", "dancehall-drum", 0.0, 1.815, Grid::Sixteenth),
            bundled_break!("Dub", "reggae-fill", 0.0, 2.701, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "IDM",
        breaks: &[
            bundled_break!("IDM", "industrial-glitch-90", 0.0, 2.645, Grid::Sixteenth),
            bundled_break!("IDM", "glitchy-16", 0.0, 2.881, Grid::Sixteenth),
            bundled_break!("IDM", "glitched-127", 0.0, 1.890, Grid::Sixteenth),
            bundled_break!("IDM", "glitch-beat-128", 0.0, 1.875, Grid::Sixteenth),
            bundled_break!("IDM", "glitch-loop-108", 0.0, 2.222, Grid::Sixteenth),
            bundled_break!("IDM", "commander-drummer", 0.0, 2.746, Grid::Sixteenth),
            bundled_break!("IDM", "glitch-two", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("IDM", "son-pattern-lsdj", 0.0, 2.200, Grid::Sixteenth),
        ],
    },
    BreakBank {
        name: "Rock",
        breaks: &[
            bundled_break!("Rock", "rock-loop", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Rock", "casio-rock", 0.0, 2.036, Grid::Sixteenth),
            bundled_break!("Rock", "rock-beat-loop", 0.0, 2.693, Grid::Sixteenth),
            bundled_break!("Rock", "acoustic-rock-120", 0.0, 1.976, Grid::Sixteenth),
            bundled_break!("Rock", "rock-fill", 0.0, 2.989, Grid::Sixteenth),
            bundled_break!("Rock", "rock-beat-fill", 0.0, 2.200, Grid::Sixteenth),
            bundled_break!("Rock", "roomy-tone", 0.0, 2.903, Grid::Sixteenth),
            bundled_break!("Rock", "acoustic-kit-014", 0.0, 2.720, Grid::Sixteenth),
        ],
    },
];

/// The bundled WAV bytes of the factory break `(genre, name)`, or `None` when the pair is not in [`FACTORY_BANKS`].
pub fn factory_break_bytes(genre: &str, name: &str) -> Option<&'static [u8]> {
    FACTORY_BANKS
        .iter()
        .find(|bank| bank.name == genre)?
        .breaks
        .iter()
        .find(|brk| brk.name == name)
        .map(|brk| brk.bytes)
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

/// The factory break `name` with its metadata and bundled bytes, or `None` when the name is not a factory break.
pub fn find_factory_break(name: &str) -> Option<(&'static BreakMeta, &'static [u8])> {
    let meta = FACTORY_BANKS
        .iter()
        .flat_map(|bank| bank.breaks.iter())
        .find(|brk| brk.name == name)?;
    Some((meta, meta.bytes))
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
