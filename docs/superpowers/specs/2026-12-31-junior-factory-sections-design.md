# JUNIOR factory bank sections — design

**Intent.** The bundled Juno-106 factory bank holds 128 voices in one flat alphabetical list, which is
ten pages in the 12-row patch card. The player wants it split into sections by instrument type so each
section is one or two pages, following the shape the FM machine's factory banks already use.

**Goals.**

- Split the 128 factory presets into ten named `Factory ...` sections by instrument type:
  `Factory Bass` (4), `Factory Brass` (11), `Factory Keys` (16), `Factory Plucked` (10),
  `Factory Organ` (11), `Factory Strings` (9), `Factory Winds` (10), `Factory Percussion` (20),
  `Factory Synth & Pads` (16), `Factory Effects` (21). Every preset appears exactly once and no
  section needs more than two 12-row pages.
- Each section is a bank in the `JUNIOR PATCH` bank menu, after `TakkaJunior` and before imported
  banks, with its own stable key `factory:<slug>`; selecting a voice records that section key.
- Old sessions that saved bank `factory` and a voice name still resolve: the loader normalizes them to
  the voice's section bank. A voice listed under the wrong section is not a voice.

**Non-goals.**

- No change to the JUNIOR face, patch card layout, filter row, paging or the `.syx`/`.names` data.
- No change to the other synths' banks or to self-authored `TakkaJunior` or imported banks.

**Approach.** The parsed 128-voice factory `.syx` stays the data source. `junior_banks.rs` owns one
`FactorySection` catalogue (key, title, member names) whose coverage is asserted against the parsed
names; `banks()` emits one `PatchBank` per section. Legacy key `factory` is accepted only for
resolution and normalized to the voice's section key; new section keys accept only their own members.
