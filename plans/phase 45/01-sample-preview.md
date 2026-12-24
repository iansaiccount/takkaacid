# Round 1 — the sample browser (preview before choosing)

The sample doors (`rfd`) can't audition audio, so finding a modulator or a sample is name-guessing. This round replaces both
with one shared **sample browser**: a modal that lists the audio files in a folder, lets you navigate, and **loops the selected
file through the output** while you browse, so you hear it before you load it. The sampler's imported patch library gets the
same audition on hover.

## Goals

- A shared in-app **sample browser** modal (egui, not `rfd`): lists the files in one directory that the decoder can read
  (`WAV`/`MP3`/`FLAC`/`OGG`/`M4A`, the `decoder::Container` catalogue), walks into and up out of folders, and previews the
  selected file.
- A **preview audio path**: a decoded sample published by the UI is looped into the mixer's output until the UI clears it.
  Nothing on the audio thread allocates or locks (the published `Arc` is read once a block, a playhead wraps).
- The vocoder's `SOURCE=SAMPLE` `MOD` door opens the browser; "load" decodes, stores and sets the sample exactly as the old
  `rfd` path did (reuse `persist::load_vocoder_sample` + `store_vocoder_sample`).
- The sampler/polysampler's import opens the browser; "load" runs the existing `patch_library::import_sample`/`add_zone`.
- The sampler's imported patch library rows audition their sample on hover (publish the patch's `Arc<[f32]>` as the preview).

## Non-goals

- No waveform drawing in the browser (a later nicety). The preview is a name list + live loop.
- No search/filter box yet; no remembered "last directory" across runs.
- No preview for the drum kit's voices or the factory banks — only the two sample doors and the patch library.

## Design

- **Preview publish/clear.** `SharedState` gains `preview: ArcSwap<Option<Arc<[f32]>>>` (or the equivalent), written by the
  panel (after a decode) and read by the mixer once a block. A new `Mixer` field carries the playhead; `render` adds the looped
  preview (mono, folded to both sides) after the rack's returns and before the ceiling, so it is audible however the rack is
  set. A `None` clears it.
- **The browser.** A new `ui::sample_browser` modal: a directory listing (the decoder's extensions, plus folders), up/into
  navigation, the selected file decoded through `decoder::decode_any` and published as the preview, and a `LOAD`/`CANCEL`
  pair. It lives in `main` for the same reason the dialogs do — the decode is a path function (`persist`/`decoder`), the
  directory is the browser's.
- **The two doors.** `apply_vocoder_sample_request` and the sampler's import request open the browser instead of `rfd`, and the
  browser's `LOAD` hands back the chosen `PathBuf` to the existing handler, so the decode/store/import logic is unchanged.

## Tasks

- [x] **Task S1 — the preview audio path.** `SharedState.preview` + the mixer loop (a playhead, mono→stereo, cleared on
  `None`); `tests/no_alloc.rs` still green; a render test that a published preview loops into the output and clears on `None`.
- [ ] **Task S2 — the sample browser modal.** `ui::sample_browser` (list/navigate/preview/load/cancel), decoded through
  `decoder::decode_any`; a live test that it lists the decoder's extensions and publishes the selected file as the preview.
- [x] **Task S3 — the vocoder's door.** `SOURCE=SAMPLE`'s `MOD` opens the browser; `LOAD` decodes/stores/sets the sample (the
  old `apply_vocoder_sample_request` body, now fed a `PathBuf` from the browser).- [ ] **Task S4 — the sampler's import + patch-library audition.** The import opens the browser and `LOAD` runs the existing
  import; the patch library rows publish their sample as the preview on hover.
- [ ] **Task S5 — the book and gates.** Page updates (`33-the-vocoder.md`, the sampler page), a screenshot, `check.sh` pins;
  all four gates green.

## Progress

- **Task S1 — done.** The preview lives on `GlobalMix` (`device::GlobalMix::preview`), not on the per-device `SharedState`:
  a preview is one rack-wide sound, the panel already holds `Arc<GlobalMix>` (`PanelState::global`), and the mixer already
  loads `published.global` once a block — so this is the "equivalent" the design allowed, and it follows the same
  `ArcSwap<Option<Arc<[f32]>>>` shape as `EffectSlot::sample`. `GlobalMix::preview()` / `set_preview(Option<Arc<[f32]>>)`
  are the UI's publish/clear accessors for S2–S4. `Mixer` carries `preview_playhead: usize`, reads the `Arc` once at the
  top of `render`, and `render_preview` loops the mono sample into both sides after every return and before the ceiling
  (the rack's sends/effects/mutes cannot gate it); `None` or an empty sample resets the playhead and adds nothing, and a
  newly published sample shorter than the old playhead restarts at 0. Test: `a_published_preview_loops_into_the_output_until_cleared`
  in `tests/mixer.rs` (64-sample impulse loops across a 256-sample block on both channels, carries across blocks, and
  clears on `None`). `tests/no_alloc.rs` stayed green. Gates: `cargo test --workspace`, clippy `-D warnings`, `cargo fmt
  --check` all green.
- **Task S2 — done.** `ui::sample_browser` holds `Browser` on `PanelState` (`open`, `dir`, `entries` of
  `Entry { name, path, kind: Folder|File }`, `selected`, `refresh`, `preview_request`, `loaded`, `scroll`) with
  `PanelState::open_sample_browser(dir)` / `close_sample_browser()` and `sample_browser::open`/`close`. The card is a
  full-panel modal (the kit browser's `panel.shrink(MARGIN)` shape, the banks card's row constants) painting
  `CHOOSE A SAMPLE`, the directory, a `..` row when `dir.parent()` exists, a wheel-scrolled window of rows (folders first
  with a trailing `/`, then files, both sorted case-insensitively), the selected file's name and `LOAD`/`CANCEL`.
  `main`'s frame drains `sample_browser::service(&mut panel, self.sample_rate())` in `logic`: it reads the directory when
  `refresh` is set (only `decoder::Container::ALL` extensions, case-insensitively) and decodes a `preview_request`
  through `decoder::decode_any` at the engine's rate into `panel.global.set_preview(Some(..))`. Selecting a file sets the
  request; selecting a folder or `..` navigates, clears the listing and clears the preview; `CANCEL`, the shield,
  Escape, `close` and `LOAD` clear the preview; `LOAD` stores the chosen `PathBuf` in `sample_browser.loaded` (kept across
  `close`, reset by `open`) for S3/S4's handlers to take. `a_card_is_up` and `dispatch::escape` include the browser
  (painted topmost, Escape closes it first). Ruling: the path-function half (`service`) lives in the library beside the
  card rather than in the binary so the live test drives the same listing and decode `main` runs; the card's `draw`
  itself touches no disk. `sample_browser_live.rs` (shared harness, design screen) proves: the listing shows `sub/`,
  `Loop.MP3` (case-insensitive extension) and `tone.wav` with `notes.txt` excluded in parent→folders→files order; clicking
  a file then servicing publishes a non-empty preview; `CANCEL` closes and clears it; a folder row walks in and `..`
  walks back; `LOAD` hands back the path, closes and clears the preview. Gates: `cargo test --workspace`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Task S3 — done.** `ui::open_vocoder_mod`'s `Sample` arm now sets `vocoder_sample_request` (the `SlotTarget` the
  existing field already held) and opens the sample browser through `state.open_sample_browser(vocoder_browser_dir())`,
  where a private `vocoder_browser_dir()` picks the first folder that exists: `<data>/vocoder`, else the data directory,
  else `$HOME`. `main`'s `apply_vocoder_sample_request` no longer touches `rfd`: while `sample_browser.open` it leaves the
  request alone; once the browser has closed it takes the request and `sample_browser.loaded.take()`, returns on `None`
  (a cancelled or dismissed browse — the browser's `close` already cleared the preview), and otherwise runs the old
  decode/store/set body unchanged (`persist::load_vocoder_sample` at the engine rate -> `persist::store_vocoder_sample`
  -> `slot.set_sample` + `slot.set_sample_name`, same `notice` sentences for a missing stream, a failed decode and a
  failed store). `LOAD` itself clears the preview through `sample_browser::close`, so both leaving paths are silent.
  `vocoder_live.rs`: `the_mod_door_opens_the_sample_browser_for_sample` replaces the old file-picker test (browser open,
  starting dir exists, `SlotTarget` recorded); `a_loaded_sample_lands_on_the_slot_the_door_names` now drives the modal
  from the MOD click through selecting the fixture and pressing `LOAD`, asserts the preview is cleared and the path
  handed back, and then runs the decode/store/set body on that path and checks the slot's sample and stored name. Gates:
  `cargo test --workspace` (155 test binaries ok), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt
  --check` all green.
- **Task S4 — done.** The sampler's `NEW PATCH FROM A SAMPLE` row now opens the shared sample browser instead of `rfd`,
  and the patch library auditions a hovered patch through the preview path. Ruling on the doors: `PanelState`'s
  `vocoder_sample_request` became one `sample_door: Option<SampleDoor>` (`Vocoder(SlotTarget)` or
  `SamplerImport { into: Option<String> }`), so the two doors cannot cross-wire or leave a stale target behind; the row
  opens the browser through `ui::open_sampler_import` (the mirror of `open_vocoder_mod`, starting on `patches_dir`, then
  `data_dir`, then `$HOME`), which also retires `device::Request::NewPatchFromWav` — the face no longer asks `main` for
  a file dialog. `main`'s `apply_sample_door` runs after `draw_panel` once the browser closes and matches the door: the
  vocoder arm is the old decode/store/set body (`land_vocoder_sample`), the sampler arm is the old import body
  (`import_sample_from`: `patch_library::import_sample` or `add_zone`, `import_notice`, `land_import`, the same notices)
  fed the browser's `loaded` path; a cancelled browse takes the door and leaves nothing imported. Audition: `patch_card`
  records the row under the pointer in `PanelState::sampler_hover`; `sampler_panel::service_audition` (called from
  `main::logic`, beside `service_sample_browser`) resolves that name through `patch_library::resolve` at the engine rate
  — the same lookup playback uses — and publishes its first non-empty zone's `Arc<[f32]>` via `global.set_preview`, only
  when the hovered name changes; leaving the row, closing the card (`close_sampler_card`) or closing the device card
  clears it. Tests: `sampler_live.rs` gains `the_new_patch_row_opens_the_sample_browser` (replaces the old request
  test), `a_chosen_file_imports_a_new_patch_from_the_browser` (drives the modal through selecting a WAV and `LOAD`, then
  runs the import body and checks the patch list and landed patch), and `hovering_a_patch_row_auditions_its_sample`
  (hover publishes the patch's sample, leaving the row and CLOSE clear it); `vocoder_live.rs`'s two assertions move to
  `SampleDoor::Vocoder`. Gates: `cargo test --workspace` (155 test binaries ok), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check` all green.
## Round 2 — the audition button and a readable browser

Two UX fixes the player asked for after trying the browser.

- **Patch audition is an option, not hover.** The sampler's patch library no longer auditions on hover. A **headphone toggle
  button** at the top right of the patch browser auditions the *selected* patch's sample when on (publishes it as the preview,
  loops it), and is silent when off. Drawn with egui shapes (no font glyph); an ASCII fallback label if a shape is awkward.
  Turning it off, selecting nothing, or closing the card clears the preview.
- **The file browser reads like a unix browser.** The entry font is larger (readable, not tiny), and a **left sidebar** lists the
  quick-start points — the **home folder** and the **project/data folder** (and the vocoder/patches stores when they exist) —
  so a player knows where to start. Clicking a sidebar point navigates the right-hand listing there.

### Task T1 — the headphone button (patch audition opt-in)

- `acid-app/src/ui/sampler_panel.rs` + `ui/mod.rs`: remove the hover-audition (the `service_audition` hover plumbing). Add a
  `preview: bool` toggle (the headphone button) in the patch browser's top right; when on and a patch is selected, publish that
  patch's sample as the preview (resolve via `patch_library::resolve`, the same `Arc` playback uses); clear on off / deselect /
  card close. The button is drawn with egui shapes (or an ASCII label) — no font glyph.
- Tests: hovering a row no longer publishes; toggling the headphone on publishes the selected patch and off clears it.

### Task T2 — the readable file browser (sidebar + larger font)

- `acid-app/src/ui/sample_browser.rs`: a two-column modal — a left sidebar of quick-start points (home, the data dir, and the
  vocoder/patches dirs when they exist), and the right-hand file listing in a larger, readable font. Clicking a sidebar point
  navigates the listing there (the same `enter`/refresh path). Keep the existing LOAD/CANCEL, selection preview, and the
  `read_dir` notice.
- Tests: the sidebar lists home + data dir; clicking a sidebar point navigates; the listing font is the readable size.

### Task T3 — the book and the gates

- Update `26-the-sampler.md`/`20-reference.md` (audition is the headphone button, not hover) and the sample-browser paragraph
  (the sidebar + start points); retake `sample-browser.png` if the layout changed; update `check.sh` pins (`gone`-guard
  "Hovering a patch row auditions it", pin the new wording). All four gates green.
- **Branch review (2026-12-24).** A read-only reviewer (`deepseek-v4-pro:high`) read the phase-45 branch tip against the plan
  and AGENTS.md. Verdict: **OK with notes** — the preview audio path (read once a block, mono→stereo, playhead wraps, cleared on
  `None`, no alloc/lock), the browser (the decoder's `Container::ALL` extensions, no hand-kept list), the `SampleDoor` enum (no
  `_` arm, doors cannot cross-wire), the unchanged decode/store/import bodies, and the guide/`check.sh` all match the plan. One
  P2 finding: the `into: Some` browser route for `ADD A ZONE` and the `import_sample_from` `add_zone` arm were **dead** (the face
  stages `ADD A ZONE` through `draft_stage_zone` instead). Fixed by the executor: `SampleDoor::SamplerImport` is now a unit
  variant, `open_sampler_import`/`import_sample_from` dropped the `into` parameter, and the `add_zone` call site was removed —
  `patch_library::add_zone` itself is kept, because `tests/patch_library.rs` builds multi-zone patches with it (a documented
  test-helper, now noted in its doc comment). Nits left standing: the browser lists an empty directory silently when `read_dir`
  fails (a future `notice`), and the factory-patch hover audition / a cancelled-import path lack explicit tests (they ride the
  same `resolve`/early-return code already exercised).
- **Task S5 — done.** The book describes the sample browser and the hover audition, and all four gates are green. Pages
  updated: `33-the-vocoder.md` (`MOD`'s `SAMPLE` door opens the **sample browser**, not a file dialog: `CHOOSE A SAMPLE`,
  folders (`name/`) then files, `..`, the folded preview of the selected file, `SELECTED: <name>` / `NO FILE SELECTED`,
  lit `LOAD` and `CANCEL`, `could not preview <name>: …`, and the sampler's import opens the same browser + the
  `sample-browser.png` picture); `26-the-sampler.md` (hovering a patch row auditions it, `NEW PATCH FROM A SAMPLE` opens
  the shared browser, and `+ ADD A ZONE` is corrected to the system's file chooser since it still runs `rfd`); 
  `27-the-poly-sampler.md` (the shared patch card's browser and hover audition); `24-the-mixer.md` and
  `25-the-effects.md` (the `MOD` door's wording); `20-reference.md` (`NEW PATCH FROM A SAMPLE` and `+ ADD A ZONE` rows,
  the sample browser in the `escape` order and a sample-browser reference paragraph). `sample-browser.png` was captured
  from the real debug app on a fresh `Xvfb :250` (`getdisplaygeometry` `2000 1400`, `getwindowgeometry` `1960x1340`,
  `WINIT_X11_SCALE_FACTOR=2` software GL, fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-s5` with `vocoder/loop.wav`,
  `vocoder/voice.wav` and `vocoder/stems/pad.wav`) via `MIX` 1828,1126 → `TRACK` slot 1 heading 130,840 → picker
  `VOCODER` 980,1186 → `MOD` 130,874 → `voice.wav` 980,262, pointer parked at 1990,1390, `import -window` uncropped; the
  `img/README.md` session note and image-table row record it, and the throwaway `examples/print_rects.rs` was deleted. The
  debug app and `Xvfb :250` were killed and `pgrep` confirmed none of the session's processes remained. `docs/guide/check.sh`
  pins `CHOOSE A SAMPLE`, `the **sample browser**`, `loops it through the output`, `SELECTED: <name>`, `NO FILE SELECTED`,
  `could not preview <name>`, `opens the same browser`, `Hovering a patch row auditions it`, `loops that patch`, `the same
  modal the vocoder`, `img/sample-browser.png`, and `gone` guards for the retired `a file dialog`, `the file dialog`,
  `choose a file`, `pick a file` and `Choose a vocoder modulator` wording. Gates: `cargo test --workspace` (all test binaries
  ok), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` — all green.
- **Post-review tidy-up (2026-12-24).** Two loose ends left by the branch review are closed. **A `read_dir` failure is a
  notice:** `sample_browser::list_entries` now returns `Result<Vec<Entry>, std::io::Error>` and `sample_browser::service`
  clears the listing and calls `state.notify("could not read <dir>: <error>")` on `Err` — a folder deleted mid-browse is
  a player-caused failure, so rule 8 forbids the old silent empty list. Test:
  `a_missing_directory_notifies_and_shows_no_rows` in `tests/sample_browser_live.rs` opens the browser on a missing folder,
  services it, and asserts the empty listing, an open modal, and a notice naming the folder. **`+ ADD A ZONE` opens the
  shared browser, not `rfd`:** `SampleDoor` gains a unit `DraftZone` variant (the draft lives in `main`'s `patch_draft`),
  `ui::open_sampler_draft_zone` sets it and opens the browser on `sampler_browser_dir()` (the import door's start), and
  `EditAnswer::AddZone` calls that helper instead of setting `device_request`. Ruling: the helper calls
  `state.close_edit_card()` before `open_sample_browser`, because `sample_browser::open`'s `put_cards_away` runs
  `dismiss_cards` and answers an open edit card with `Request::CancelPatch` — doing it first keeps the draft alive while
  still putting every card away and leaving the browser topmost. `main::stage_draft_zone` lost its `rfd` picker: its
  remaining body is `stage_draft_zone_from(path: PathBuf)`, called from `apply_sample_door`'s `DraftZone` arm with the
  browser's `loaded` path; the draft/publish/`draft_stage_zone` notice logic is unchanged. `device::Request::AddZoneToPatch`
  and its `main` arm are removed (the face was the only caller), and `decoder::Container::dialog_filter` with its
  `the_dialog_offers_every_container` test is removed too — the retired `rfd` add-zone dialog was its only production
  caller, and the container label-is-extension-in-capitals relation moves into
  `the_filter_and_the_sentence_name_every_container`. Tests: `the_edit_card_lists_a_zero_zone_patch_and_accepts_a_zone`
  now asserts `ADD A ZONE` opens the browser on an existing folder with `SampleDoor::DraftZone`, no `device_request`, and
  the edit card replaced; `a_chosen_file_stages_a_zone_into_the_open_draft_from_the_browser` drives the modal through
  selecting a fixture WAV and `LOAD`, asserts the `DraftZone` door and handed-back path, then runs
  `patch_library::draft_stage_zone` on that path into an open draft and checks the second zone and staged WAV (the same
  body `main` runs). Guide corrected: `26-the-sampler.md` and `20-reference.md` now say `+ ADD A ZONE` opens the sample
  browser (`CHOOSE A SAMPLE`) rather than the system file chooser. Gates: `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh` all green.

### Round 2 progress

- **Task T1 — done.** The sampler patch card no longer auditions on hover: `PanelState::sampler_hover` and the
  hover-tracking in `patch_card` are gone, and `sampler_panel::service_audition` became
  `sampler_panel::service_preview(state, shared, rate, dir)`. `PanelState::sampler_preview: bool` is the headphone
  toggle (off by default, reset by `close_sampler_card` and `close_device_card`), drawn at `CardRows::preview` — the
  top right of the card — as a small headphone outline painted with egui shapes (`paint_headphones`: an arched band
  and two ear cups, `theme::key_face` under it, `lit` while on, hover ring) and given the new
  `tips::Control::SamplerAudition` (`AUDITION`) tip. While the card is up and the toggle is on, `service_preview`
  resolves the selected patch — `shared.patch()`'s name, `None` when nothing is loaded — through
  `patch_library::resolve` (the same `Arc` playback uses) and publishes its first non-empty zone's sample via
  `global.set_preview`; the name is kept in `sampler_audition` for dedupe. Toggling off clears the preview and
  `sampler_audition` synchronously in the card; a changed selection republishes through `service_preview`, and no
  selection, `CLOSE`, the shield, or `put_cards_away` clear it (`close_sampler_card`). `main::service_sampler_preview`
  passes `self.rack.state()`. The existing row-click `CardAnswer::Play` path and the sample-door wiring are unchanged.
  Tests in `sampler_live.rs` replace the hover test with `hovering_a_patch_row_does_not_publish_a_preview`,
  `the_headphone_button_auditions_the_selected_patch` (on publishes the resolved sample, off clears, CLOSE clears and
  resets the toggle) and `the_headphone_button_publishes_nothing_without_a_selected_patch`. Gates:
  `cargo test --workspace` (155 test binaries ok), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green.
- **Task T2 — done.** The sample browser is now a two-column modal. `sample_browser::Browser` carries
  `starts: Vec<Start>` (`Start { label, path }`): the sidebar's quick-start points. `sample_browser::start_points(home, data)`
  builds the catalogue from explicit roots — `HOME`, then `DATA` always, then `VOCODER` and `PATCHES` only when those stores
  exist under the data directory — and `quick_starts()` calls it with `$HOME` and `persist::data_dir()`; `open` and the
  refresh half of `service` fill it, keeping disk checks out of `draw`. `rows(panel, s, dir, starts)` lays the sidebar in a
  150 px left column (`start-browser-start-n` keys) and the parent row, entry window and footer keys in the right column
  (`LOAD` under the listing, `CANCEL` at the right wall). Clicking a sidebar point runs the same `enter` path as `..` and a
  folder row (clears the preview, clears the listing/selection/scroll, sets `refresh`), and the key whose path equals `dir` is
  lit. Entries, the parent row and sidebar keys are drawn with `transport::card_button_at_font` at `entry_font(s)` =
  `theme::legend(12.0 * s)` (the old rows used `card_button`'s 22 px `key_font`, 8.45 px at the design size); the selected
  entry stays lit. Selection preview, `LOAD`/`CANCEL`, and the `read_dir` failure notice are unchanged. Tests in
  `sample_browser_live.rs` (shared harness): `the_sidebar_lists_the_home_and_data_start_points` (frame paints `HOME`/`DATA`
  and any existing `VOCODER`/`PATCHES`; start paths match the roots), `the_sidebar_adds_the_vocoder_and_patches_stores_only_when_they_exist`
  (temp roots: `["HOME","DATA"]` then `["HOME","DATA","VOCODER","PATCHES"]`), `clicking_a_sidebar_point_navigates_the_listing_there`
  (current dir key lit in `lit_ink`, other unlit; clicking `HOME` sets `dir` and services the new listing) and
  `the_entry_font_is_the_readable_card_size` (font size at least 11 × scale). Existing browser tests and the `vocoder_live` /
  `sampler_live` row lookups were updated for the new `rows` signature. Gates: `cargo test --workspace` (155 test binaries ok),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Round 2 review (2026-12-24).** A read-only reviewer (`deepseek-v4-pro:high`) read the round-2 diff against "## Round 2"
  and AGENTS.md. Verdict: **OK** — Q1 (does it do what T1–T3 said, and only that): yes — hover no longer auditions, the headphone
  toggle auditions the *selected* patch and clears on toggle-off/deselect/card-close, the sidebar (`HOME`/`DATA`/the stores)
  navigates through the same `enter` path, the entry font is larger, and the book/`check.sh` match; no `SAVE_VERSION` bump, no
  renamed `egui::Id`. Q2 (conventions): no break — the headphone icon is `egui::Shape` (line + rects, no font glyph), the
  audition resolves through the same `patch_library::resolve` playback uses, the start points derive from the persist
  constants (no hand-kept path list), the audio path still allocates/locks nothing, and `check.sh` `gone`-guards the retired
  hover wording. Q3 (untested): nothing reachable — a selection change can't occur while the card is open (picking a row
  closes the card), and the one untested `rate == None` guard is trivial and low-risk. No findings to apply.
- **Task T3 — done.** The book now matches round 2. `26-the-sampler.md` replaces the hover-audition paragraph with the
  opt-in **headphone button** at the patch card's top right (tip `AUDITION`) that loops the selected patch's first sounding
  zone while lit and is silenced by a second click or closing the card, and describes the sample browser's left sidebar
  (`HOME`, `DATA`, `VOCODER`, `PATCHES` when present, the current point lit) and readable entry text; `20-reference.md`
  adds the headphone gesture row and the card's button and rewrites the sample-browser paragraph as the two-column modal
  with its sidebar; `27-the-poly-sampler.md` names the headphone button; `33-the-vocoder.md` describes the sidebar and
  readable font and updates the image caption. `img/sample-browser.png` was retaken on a fresh `Xvfb :260`
  (`getdisplaygeometry` `2000 1400`, `getwindowgeometry` `1960x1340`, `WINIT_X11_SCALE_FACTOR=2` software GL, fresh
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-t3` holding `vocoder/loop.wav`, `vocoder/voice.wav`, `vocoder/stems/pad.wav` and an
  empty `patches/`) via `MIX` 1828,1126 -> `TRACK` slot 1 heading 130,840 -> picker `VOCODER` 980,1186 -> `MOD` 130,874 ->
  right-column `voice.wav` 1138,262 (rows start after the 150 px sidebar), pointer parked at 1990,1390, `import -window`
  uncropped; the `img/README.md` session note and image row record it, the throwaway `examples/print_rects.rs` was deleted,
  and the app and `Xvfb :260` were killed with `pgrep` confirming none of the session's processes remained.
  `docs/guide/check.sh` `gone`-guards `Hovering a patch row auditions it`, `hover audition` and `resting the pointer on one
  of your patches`, replaces the retired `Hovering a patch row auditions it` / `loops that patch` pins, and pins
  `headphone button`, `AUDITION`, `loops the selected patch`, `left sidebar`, `quick-start points`, `HOME`, `DATA`,
  `PATCHES` and `readable text size` (globally and on page 33). Gates: `cargo test --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check` and `./docs/guide/check.sh` all green.

### Round 3 — the audition follows the pointer, and only decodes one zone

The player's three reports after round 2: the headphone audition always played the loaded patch rather than the row under
the pointer; switching it on took ages; and the sample browser had no working preview.

- **Bug 1 — the audition follows the hovered row.** `PanelState::sampler_hover: Option<String>` is recorded by
  `patch_card` on every frame: cleared at the top of the draw, set from the row's own rect to the `Factory`/`Yours` name
  (the `NEW PATCH FROM A SAMPLE` door leaves no patch hovered). `sampler_panel::service_preview` now auditions
  `state.sampler_hover` instead of `selected_patch_name(shared)` (the loaded patch), and still only while
  `sampler_card && sampler_preview`; the button off, leaving every row, `CLOSE`/shield, `close_sampler_card` and
  `close_device_card` all clear it. Hovering alone turns nothing on.
- **Bug 2 — one zone decoded, cached per patch.** `sampler_patches::preview_sample(name, rate)` returns the first
  sounding bundled recording of a factory patch without compiling its other zones; `patch_library::preview_sample(name,
  rate, dir, problems)` reads a player's document and decodes zones in order until one yields audio, recording each bad
  zone exactly as `load_patch` does. The per-zone read/decode/error mapping is now one helper (`read_zone_sample`) shared
  with `build_zones`, so the two cannot drift. `PanelState::sampler_audition_cache: BTreeMap<(String, u32), Arc<[f32]>>`
  keeps each hovered patch's decoded first sounding zone per name and rate (`rate.to_bits()`), so re-hovering reuses the
  same `Arc`; a hovered patch equal to the loaded patch's name reuses the loaded patch's own zone `Arc` and adds nothing
  to the cache. Both caches are cleared when the sampler card or device card closes (and the edit card replaces the patch
  card, so a cached patch cannot outlive an edit). `service_preview` still skips republishing while the same name stays
  hovered.
- **Bug 3 — the sample browser preview: verified, guarded, no defect found.** The path (`draw` sets `preview_request` on
  a file click → `sample_browser::service` decodes through `decoder::decode_any` → `GlobalMix::set_preview`) was
  exercised end-to-end in the real debug app: `takka-acid` on a fresh `Xvfb :87` with PulseAudio, driven by `xdotool`
  through both the vocoder `MOD`/`SAMPLE` door and the sampler's `NEW PATCH FROM A SAMPLE` door, clicking `voice.wav`.
  Temporary logging (reverted) showed `set_preview len=Some(119676)` and `sample_browser service req=...
  preview=Some(119676)` from both doors, including after the patch-card audition had been turned on and off, and a 1.2 s
  capture of the sink monitor peaked 29163/32768, so the preview is published and audible. No production defect was found
  in that path, so the path is unchanged; the one way the new audition could have regressed it — the sampler's
  `service_preview` running after the browser's in `main::logic` — is now pinned by a test, as is selecting a second file
  replacing the preview.
- **Tests.** `tests/sampler_live.rs`: `hovering_a_patch_row_does_not_publish_a_preview` (records the hover, publishes
  nothing with the button off), `the_headphone_button_auditions_the_hovered_patch_not_the_loaded_one` (two imported patches;
  hovering the unloaded HIGH row publishes its sample, not the loaded LOW one; leaving the row clears; re-hovering
  returns the same cached `Arc`), `hovering_the_loaded_patch_reuses_its_loaded_sample` (`Arc::ptr_eq` with the loaded
  patch's zone, cache stays empty; off and `CLOSE` clear it and drop the cache), and
  `the_headphone_button_publishes_nothing_without_a_hovered_row`. `tests/sample_browser_live.rs`:
  `selecting_a_file_previews_it_and_the_sampler_audition_leaves_it_alone` (the published preview survives
  `sampler_panel::service_preview` in the same frame order `main` uses, and a second selection replaces it with a
  different decode).
- **Guide.** Since the book claimed the audition looped the *selected* patch and that "hovering a row does nothing",
  `26-the-sampler.md` and `20-reference.md` now say the loop follows the patch row the pointer is on (leaving the rows
  silences it), and `docs/guide/check.sh` pins `the patch row the pointer is on` and `gone`-guards `hovering a row does
  nothing`.
- **Gates.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  and `./docs/guide/check.sh` all green. The throwaway debug app and `Xvfb :87` were killed and `pgrep` confirmed none
  remained.
