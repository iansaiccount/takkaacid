# Sampler banks and a CC0 sample library — design

Date: 2026-12-31
Status: approved in conversation; ready for plan

## Intent and why

The sampler currently has one flat list of sixteen patches and a bespoke patch card with no banks and no search.
Every other synth on the panel browses its voices through a bank dropdown and a filter, so the sampler is the odd
machine out. At the same time sixteen patches is a small sound set for a sampler: a piano should map several real
recordings across the keyboard, and a patch should be able to put a bass in the lower zone and a lead in the upper
one. The goal is to make the sampler browse like the other synths and give it six substantial banks of free,
redistributable recordings, with credits generated from the same table that fetched them.

## Goals

- The sampler and polyphonic sampler patch card becomes the shared bank card: bank dropdown, search filter, paged
  voice list, `PREV`/`NEXT`, `CLOSE`, and the import door. It keeps the sampler's own audition button, its pencil
  editor for the player's patches, and `NEW PATCH FROM A SAMPLE`.
- The current sixteen patches remain unchanged as the first bank, `TakkaSampler`, with `SAMPLER INIT` still first
  and still the fresh-device default.
- Add six factory banks, each with at least sixteen patches: `Acoustic`, `Electronic`, `Vocal`, `Orchestral`,
  `Percussion`, and `Crazy`.
- Every bundled recording is CC0 or public domain with explicit licence wording, is normalised and shaped by
  `kits/refresh.py` like the existing pool, and has a generated credit in `kits/CREDITS.md` naming the collection,
  source URL and licence.
- Zones are used deliberately: multisampled instruments span registers; some patches split the keyboard between two
  different sounds (for example bass low and lead high); sustained sounds loop; one-shot and unpitched sounds use
  nominal roots and are marked unpitched for the tests.
- The patches are playable and balanced: every patch covers the keyboard without gaps, every pitched zone's root is
  the recording's own fundamental, and the tone launch is chosen to suit the sound.

## Non-goals

- No new device, no new sampler DSP, no change to `STRETCH`, effects, mixer, MIDI learn targets or the audio path.
- No save-file format change: sampler patches remain identified by their globally unique name string.
- No user-visible editing of factory patches: factory patches stay code; the pencil remains only on the player's
  own patches.
- No paid, login-gated, unclear-licence or attribution-required sample sources. CC BY packs are excluded.
- No new audio dependency and no change from bundled mono 48 kHz WAV storage in this round.
- No compression format change for the pool (raw `include_bytes!` WAV, expanded within a stated budget).

## Constraints

- Panel stays 980 x 670 design px; all geometry scales at 0.65x, 1.0x and 1.6x, and card tests run through
  `draw_panel` with `tests/common/mod.rs`.
- Patch names are uppercase ASCII letters and spaces only, globally unique across every factory bank, because the
  save file stores a single patch name.
- Every factory patch remains a gapless partition of MIDI 0..=127, with each zone's root inside its range and level
  in `(0.0, 1.0]`.
- Existing `egui::Id`s on other machines' cards and on sampler controls stay unchanged. Any renamed or new control
  gets a new id.
- No font glyphs and no `_` arm on catalogue enums; no `pub fn` without a caller; one catalogue per fact.
- Audio callback never locks or allocates; decoding remains UI-thread work cached per engine rate.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` when the guide moves. Any launched app or Xvfb is killed by exact
  PID and the task ends with `pgrep -x takka-acid` silent.

## Approaches considered

### A. Shared patch card with optional sampler extras (chosen)

Use the same `PanelState::patch_card` state and `ui::patch_card` renderer as the other synths. Add optional extras to
the shared card:
- an editable-row predicate and a pencil control that answers `Edit { bank, name }`;
- an optional audition toggle with its headphone icon, tip and hovered-row output;
- a fitted caption on the import key so `NEW PATCH FROM A SAMPLE` stays legible in the shared title row;
- a default-bank helper so opening the card selects the bank containing the playing patch.

This gives the sampler the exact bank dropdown, search field, bank menu paging and `NOTHING MATCHES` behaviour the
other synths already have, with one geometry and one interaction implementation. The cost is a small, guarded
extension of the shared card and updating tests that assumed the sampler card was separate.

### B. Keep the bespoke sampler card and copy the bank chrome into it

This avoids touching the shared card but creates a second bank menu, a second filter field and a second paging
implementation. It would drift from the other synths and violates the project's "one list per fact / one geometry"
rule. Rejected.

### C. Compress bundled samples to FLAC/OGG

This would reduce bytes but adds decoding work and a second storage path for bundled samples, and the existing pool
tests and pitch guard are built around 16-bit WAV. The pool's new size fits a stated raw-WAV budget, so WAV stays
for this round. Rejected for now.

## Design

### 1. Bank catalogue and patch identity

`sampler_banks` becomes the single bank catalogue:

```rust
pub struct SamplerBankSpec {
    pub key: &'static str,
    pub title: &'static str,
    pub patches: &'static [PatchSpec],
}

pub const TAKKA_BANK: &str = "sampler";
pub const USER_BANK: &str = "user";
pub const BANKS: [SamplerBankSpec; 7] = [
    sampler bank, acoustic, electronic, vocal, orchestral, percussion, crazy
];
```

Note: the final `BANKS` implementation uses `pub static BANKS: &[SamplerBankSpec]` so each bank task appends its entry
without changing a second length constant. `TAKKA_BANK` is `"sampler"` (distinct from FM's `"takka"`).

- `sampler` / `TakkaSampler`: the current sixteen `PatchSpec`s, moved or re-exported without changing their names,
  order, roots, zones or launch tones. Its first patch is `SAMPLER INIT`.
- `acoustic` / `Acoustic`, `electronic` / `Electronic`, `vocal` / `Vocal`, `orchestral` / `Orchestral`,
  `percussion` / `Percussion`, `crazy` / `Crazy`: sixteen patches each (at least sixteen; exactly sixteen keeps the
  banks balanced and testable).
- Bank data is split into `src/sampler_banks/<bank>.rs` submodules, each exporting an array of `PatchSpec`. The
  existing sixteen stay together and are referenced as the first bank.
- `sampler_banks::banks(user: &[String]) -> Vec<PatchBank>` emits the seven factory banks in order, then a
  `user` / `Your Patches` bank only when the player has patches (the same shape as break banks). Each bank's voices
  are its patch names.
- `sampler_banks::bank_of(name: &str) -> Option<&'static str>` derives the factory bank key from `BANKS`.
- `sampler_patches` keeps one lookup per question and searches every bank: `named`, `ships`, `launch`,
  `zone_count`, `preview_sample`, `first_name`, `first_patch`. `first_name` remains `SAMPLER INIT`. Remove the
  separate flattened `PATCHES` constant so `BANKS` is the only list; expose `all_patches()` if a flat iterator is
  needed by tests or callers.
- Factory names are globally unique; `tests/sampler_patches.rs` enforces ASCII uppercase-plus-space, uniqueness and
  that the first patch is `SAMPLER INIT`. Existing import name refusal against `ships` then protects factory names
  without a save change.
- `TAKKA_BANK`'s key is `"sampler"`, not `"takka"` (which FM uses), so the adapters' existing first-bank identity
  guards cannot mistake one catalogue for the other; the full factory bank list is built even when `banks(&[])` is
  called, so an `open_on` of a factory bank survives the first frame before `main` refreshes user patches.
- Collision ruling: a pre-existing user patch whose name matches a newly added factory patch is shadowed by the
  factory patch, because resolution has always asked code before the player's folder and import refuses factory
  names; no migration or precedence change is made this round. The plan's Progress records the cost: in that rare
  case a saved song naming the user patch would resolve to the factory patch instead.

### 2. Sampler patch card on the shared bank card

- `PanelState::patch_card: PatchCardState` replaces the sampler's `sampler_card` and `sampler_card_scroll` state.
  The sampler heading opens `patch_card.open_on(bank)` where `bank` is `sampler_banks::bank_of(current)` or `user`
  when the playing patch is the player's; it sets `refresh = true`.
- `ui::patch_card` gains an optional extras value (passed only where needed, or defaulted for existing adapters):
  - `editable: Option<&dyn Fn(&str, &str) -> bool>` draws the existing pencil shape at the right edge of matching
    rows and prevents the pencil click from also picking the row; clicking the pencil answers
    `PatchAnswer::Edit { bank, name }`. Only the sampler's `user` bank rows are editable.
  - `audition: Option<&mut bool>` draws the existing headphone glyph and accent ring in the title row (left of
    the import key), toggles the sampler's preview, exposes the `SamplerAudition` tip and records the hovered row
    on a mutable `Option<String>` output. Only the sampler passes this; the other synths see the same card and
    ids as before.
  - The import key's width is part of the extras (`import_width: Option<f32>`): the sampler passes about 176 design px
    so `NEW PATCH FROM A SAMPLE` stays legible at 0.65x, while every other synth keeps `CARD_IMPORT_WIDTH = 108` and
    its existing geometry and click rects. `import_rect(area, s)` stays the 108 default; the sampler uses a
    width-aware helper for its own click targets. The import answer maps to the existing sample-browser door.
- `PatchAnswer` gains `Edit { bank, name }`; adapters that never pass an editable predicate ignore it.
- The sampler adapter in `sampler_panel::patch_card` (for `Sampler` and `PolySampler` only) passes the sampler title
  `PATCH`, the current bank/name, sampler tips, `NEW PATCH FROM A SAMPLE`, editable = `bank == user`, and the
  audition toggle/hover outputs. It maps `Play { name, .. }` to `CardAnswer::Play(name)`, `Edit { name, .. }` to
  `CardAnswer::Edit(name)`, and `Import` to `CardAnswer::NewFromWav`.
- Opening/closing semantics: Escape, outside click, `CLOSE` and row picks close the shared card; the sampler
  wrapper clears `sampler_preview`, `sampler_hover`, `sampler_audition`, the cache and the global preview when the
  card closes, as `close_sampler_card` does today. `service_preview` keys off the sampler card being open and the
  audition being enabled. `sampler_preview`, `sampler_hover`, `sampler_audition`, `sampler_audition_cache` stay
  sampler-specific.
- `main`'s `patch_card.refresh` branch handles `Sampler`/`PolySampler` separately from FM: it reads the existing
  `list_all_patches(patches_dir)` list and installs `sampler_banks::banks(&user_patches)`. The sampler card's
  existing user-patch list field is replaced by this bank list; delete/replace `sampler_refresh` plumbing so
  imports, renames, deletes and saves still refresh the card.
- The audition still previews a user or factory patch by its single name through the existing
  `patch_library::preview_sample_for_kind` path; factory patches decode one zone through
  `sampler_patches::preview_sample`.

### 3. Sample pool, sources and normalisation

- `PoolEntry` gains `pitched: bool`; all existing 29 entries are `true`. Unpitched percussion/noise one-shots are
  `false`: they keep a nominal root at the key where they sound at recorded speed, and the root-periodicity checks
  skip them while the root-inside-zone and decode checks still apply.
- New pool entries continue the existing naming convention `<instrument>-<register>` (or descriptive hyphenated
  names), all included with `include_bytes!` from `kits/samples/<name>.wav`.
- `kits/refresh.py` grows source adapters and licence strings for the verified strict-CC0 collections:
  - VCSL (`sgossner/vcsl`, CC0)
  - VSCO-2-CE (`sgossner/VSCO-2-CE`, CC0)
  - Sonic Pi sample mirror (`smpldsnds/sonic-pi-samples`, CC0)
  - Meta Open Sound instruments only (`meta-piano`, `meta-nylon-guitar`, `meta-steel-guitar`,
    `meta-electric-bass`, CC0; Oculus pack excluded as CC BY)
  - FreePats CC0 repositories (per-repo CC0)
  - Producer Space CC0 sample library on archive.org (CC0)
  - Karoryfer 272 Merry Orks (CC0; Marie Ork excluded)
- Each POOL row names source, source path, root Hz, description, seconds, looped and pitched. The script downloads
  through its cache, decodes with ffmpeg, folds to mono, resamples to 48 kHz, shapes exactly like today (one-shot:
  trim attack, cap at 3 s, 10 ms tail fade; looped: skip attack, cut rising zero-crossing to rising zero-crossing at
  an integer number of periods, blend the last 10 ms into the preceding material), peak-normalises to 0.89, and
  verifies periodicity for pitched rows. `--measure-only` and `--pool-only` keep working; add a small pitch-probe
  helper mode if needed to find a recording's root before entering it in the table.
- `refresh.py` generates `kits/CREDITS.md` from the same table. It records each collection's quoted CC0/public-domain
  wording, every recording's name, description, root/register, loop flag, source URL and licence. No hand-editing of
  WAVs or credits.
- Budget: the existing 29 recordings stay unchanged; new recordings target 8–14 per bank, keeping the whole pool
  under 32 MiB and every recording <= 3.0 s. Reuse a recording across patches in the same bank (different launch
  tones or zone splits) before adding a new file.

### 4. How zones are used

Zones are key splits, not layers (`Patch::zone_for` returns the first covering zone). Every patch covers MIDI
0..=127 with no gaps or overlaps, roots inside their ranges, and levels in `(0.0, 1.0]`.

- **Multisampled pitched instruments** (piano, strings, guitars, voices, synth pads, brass, winds): 2–4 zones across
  registers, roots measured from the recordings, with boundaries between neighbouring roots. The same recording set
  can back several patches when the launch tone changes the character (soft/bright/dirty/plucked).
- **Keyboard splits** (explicitly requested): one instrument low and another high, for example `BASS AND LEAD`,
  `CHOIR SPLIT`, `BASS AND FLUTE`, or `CELLO / VIOLIN`-style splits; boundary at a musical key (usually middle C or
  the bass's upper range) and each root inside its zone.
- **Sustained sounds** (pads, strings, choirs, winds, drones, glass): looped recordings, root periodicity checked.
- **Struck/plucked sounds** (piano, mallets, plucks, one-shot percussion, stabs): one-shot zones with fade, no loop.
- **Unpitched one-shots** (drum hits, scrapes, glitch/noise textures): marked `pitched = false`, nominal root at the
  key where the sample plays at natural speed; if used as a split, the zone starts at that key's range.
- **Tone launch**: each patch chooses the six launch positions (`tuning`, `cutoff`, `resonance`, `env_mod`, `decay`,
  `accent`) to suit the instrument: soft/closed for pads and DUB basses, open for glass/bright pianos and bells,
  resonant for acid basses, plucky for mallets/guitars. Amp ADSR/LFOs remain device state, untouched by a patch pick.

### 5. Bank content

All names are uppercase ASCII and unique across the seven factory banks. The exact sixteen patch specs and sample
rows per bank are fixed in the implementation plan's bank tasks; the intended shape is:

- **TakkaSampler**: the existing sixteen, unchanged, first patch `SAMPLER INIT`.
- **Acoustic**: multisampled grand/upright pianos (three velocity/register or tone variants from shared zones), nylon
  and steel guitars, classical guitar, electric bass, concert harp, harpsichord, harmonica, ocarina, ukulele, hang
  drum, tenor sax, dan tranh.
- **Electronic**: FM pianos/keys, TX Clavisynth, synth/FM basses, four synth leads including a bass-low/lead-high
  split `BASS AND LEAD`, synth brass/strings/choir/pad, synth bell, fifths, digital keys, and an electro drum kit.
- **Vocal**: choir sustains (`CHOIR AAH`, `CHOIR OOH`), vocal pads/stabs, diva and house/trance vocal one-shots,
  ad-libs, whispers, breath, growl/grunt, spoken word, robot/computer voice, vocal percussion, and a `CHOIR SPLIT`.
- **Orchestral**: string ensemble and pizzicato, solo violin, cello and cello pizzicato, contrabass, trumpet,
  French horn, trombone, tuba, flute, oboe, clarinet, bassoon, timpani, orchestral harp.
- **Percussion**: marimba, vibraphone, xylophone, glockenspiel, kalimba, tabla, darbuka, bongos, congas, woodblock,
  claves, anvil, brake drum, gong, shaker, and a four-zone acoustic drum kit.
- **Crazy**: glitch robot, train whistle, brick scrape, computer "access denied", siren, flexatone, bubbles, zap,
  alien, vinyl, bowed glass, didgeridoo, ocean drum, bowed cymbal, sci-fi sweep, robot speak.

### 6. Tests and documentation

- Data tests in `tests/sampler_patches.rs`: bank order and sizes; first bank is the unchanged sixteen; every factory
  name uppercase ASCII and globally unique; every patch covers the keyboard gaplessly with valid roots/levels; every
  bundled sample decodes, is non-silent, within 0.1–3.0 s and within the pool byte budget; pitched zones pass
  periodicity at their root; loop seams pass the click test; every pool recording is used by at least one zone.
- `tests/pitch.rs`: derive every pool entry from all banks; keep the existing pinned pitch-class guard for the old 29
  and assert every new recording's measurement sits within 50 cents of its zone root; every pool entry is reachable.
- New `tests/sampler_banks.rs`: `sampler_banks::banks` order/titles/keys, user bank presence, `bank_of`, each bank
  resolves its patches through `named`/`launch`/`zone_count`/`preview_sample`, `first_name` is `SAMPLER INIT`, and
  `CREDITS.md` names all sources, CC0 wording and every pool recording.
- Live tests updated/added: sampler card is the shared card (`patch_card.open`), bank dropdown switches banks,
  filter narrows the selected bank and resets paging, picking a patch from a new bank emits `SetPatch(name)`,
  user bank rows carry the pencil and emit `Edit(name)`, `NEW PATCH FROM A SAMPLE` opens the sample browser,
  audition button and hover still preview user and factory patches, and the card closes/cleans up audition like
  before. Update `patch_paging_live.rs`, `patch_filter_live.rs`, `sampler_live.rs`, `poly_sampler_live.rs`,
  `face_groups_live.rs`, `device_box_live.rs` to the shared card state.
- Guide: update `26-the-sampler.md` and `27-the-poly-sampler.md` to describe the bank card, bank list, search,
  zones/multisampling and splits, and the new banks; update `docs/guide/check.sh` pins (remove the old "sampler card
  keeps its own layout without a filter" pin, add bank and CC0/credits facts) and retake `sampler-card.png` with the
  new bank card per `img/README.md`.

## What is left to the builder

- Choose the exact recordings per new bank from the verified collections (research report at
  `.superpowers/sampler-sources-research.md` is scratch, not part of the repo; credits must live in `kits/CREDITS.md`
  and the refresh table), measure roots, and write the sixteen patch specs per bank. Keep the pool within budget.
- Pick concrete launch-tone values and zone boundaries per patch so every bank sounds distinct and balanced.
- Implement the shared-card extension and sampler adapter without changing other synth card behaviour or ids.
- Keep the test suite and guide pins honest, and verify the final gates plus the ear check in `EAR_TESTING.md` for
  representative new patches (piano multisample, bass/lead split, looped choir, unpitched percussion).
