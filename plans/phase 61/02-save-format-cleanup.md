# Save-format cleanup — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of the task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove the historical save-version migration and legacy-compatibility debt from
`rust/crates/acid-app/src/persist.rs` (and its old-version tests), keeping one current format with serde defaults so
old song files still load without crashing.

**Architecture:** `SavedState`/`SavedDevice` keep the current format's modern fields (including phase-61
`SavedDevice.random`); delete `SavedState::upgraded` and every version-gated upgrade function, legacy fields and
decoders/aliases/fallbacks, and the long version-history comment. `SAVE_VERSION` stays one current value (54 after
plan 01) with a one-line statement; `< SAVE_VERSION` documents are deserialized directly with serde defaults (no
migration); `> SAVE_VERSION` still returns the existing clean refusal; unparseable data returns a clean `LoadError`
handled as a notice. Old files keep loading safely (defaults for absent fields; unknown fields ignored; no panic),
and `Rack::from_saved` handles an empty `devices` list with a default device.

**Tech Stack:** Rust workspace (`acid-app` persistence/tests), serde_json.

**Spec:** `docs/superpowers/specs/2026-12-29-random-roll-modes-and-save-cleanup-design.md`

## Global Constraints

- **Remove**, do not hide, legacy save-version debt: `SavedState::upgraded`, `upgrade_midi_inputs`,
  `upgrade_effect_kinds`, `upgrade_amp_env`, `migrate_v29_performance`/`saved_performance_from_map`,
  `SavedDevice::from_mirror`, `SavedState.cc_map`/`SavedDevice.cc_map`, `LEGACY_FACTORY_CC`, top-level first-device
  mirror fields (`SavedState.bank`/`knobs`/`swing`/`kit`), legacy reverb/delay fields + `fold_legacy_effects`,
  legacy 3-knob array deserializer, legacy `SavedTarget` parsing branches/aliases, old-version sanitize branches
  keyed by `version`/`old_kinds`, and old-version migration tests.
- **Keep** modern current-format fields and their serde defaults (old files missing fields pick up defaults), the
  version field + refusal of newer documents (`> SAVE_VERSION`), current-format round-trip/sanitize tests, and the
  clean error path (no panics on malformed/old JSON). Filesystem store migrations (sounds/patches/breaks folders) are
  not save-version compatibility and stay.
- Old song files must load without crashing: absent fields default; unknown/removed legacy fields are ignored by
  serde; malformed/unparseable data returns a clean `LoadError` (the app shows its notice) rather than panicking;
  `devices: []` (very old flat files) loads to a safe default rack/device.
- No UI/behaviour change beyond save load/save; no change to the current JSON field names/order of kept fields; no
  new deps; ASCII docs/comments.
- Gates from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh` green from repo root (update guide wording only if it claims old-version
  migration behaviour that no longer happens).

## Review Focus

1. **Old files safe:** stripped/minimal/unknown-field old-format JSON loads with defaults (or returns clean Err) and
   never panics; empty `devices` produces a usable default device; newer-version document still refused cleanly.
2. **No leftover debt:** no version-gated upgrade paths, no legacy fields/aliases/decoders, no legacy migration
   tests; `persist.rs` and its comments describe one current format only.
3. **Round-trip intact:** current-format save/load/sanitize tests (rack, song, bank, recovery, performance map,
   devices, phase-61 per-device random fields) still pass and keep field names/order.

## Files and Interfaces

- Modify `rust/crates/acid-app/src/persist.rs` (main cleanup), `rust/crates/acid-app/src/device.rs` (safe empty
  `devices` handling), `rust/crates/acid-app/src/midi/performance.rs` (remove `legacy_factory_ccs` if unused),
  `rust/crates/acid-app/src/main.rs`/`ui` only where load paths/callers of removed helpers change.
- Modify `rust/crates/acid-app/tests/persist.rs` (delete old-version tests/legacy fixtures; update current-round-trip
  tests for removed mirror fields; add old-file-safe tests), other tests referencing removed legacy fields/helpers.
- Optional guide check: grep guide for old-version migration claims; update if contradicted; `./docs/guide/check.sh`.

---

### Task 1: Remove old save-version migrations and legacy compatibility

**Files:**
- Modify: `rust/crates/acid-app/src/{persist.rs, device.rs, midi/performance.rs, main.rs}`, any caller of removed helpers
- Test: `rust/crates/acid-app/tests/persist.rs` and any test file referencing removed fields/helpers

**Interfaces:**
- Consumes: post-plan-01 `SavedState`/`SavedDevice` (with `SavedDevice.random`, `SAVE_VERSION = 54`), current `load`/`load_song`/`load_rack`/`saved_device_to_shared`/`sanitize` APIs.
- Produces: cleaned `persist.rs` with one current format, no upgrade/legacy compatibility code, safe default handling for missing fields/empty devices; updated tests.

- [ ] **Step 1: Failing/updated tests.** Rewrite/remove old-version tests: delete the migration tests listed by
  `rg "fn (a_v|a_version|the_v[0-9])" tests/persist.rs` (keep current-format round-trip/sanitize/performance/save
  tests), replace legacy-field setup with current `SavedState`/`SavedDevice` fields. Add tests: a minimal old JSON
  with only `version`, `bpm`, and a pattern/device skeleton (missing modern fields, containing unknown legacy fields
  like `density`, `scale`, `cc_map`, top-level `bank`/`knobs`/`swing`, legacy target forms) either deserializes via
  `load_document` with defaults (devices default/empty safe) or returns a clean `Err` without panic; `Rack::from_saved`
  on a document with empty `devices` produces a usable default device (no panic, strip/panel works); current-format
  round-trip/sanitize tests still pass; `SAVE_VERSION` refusal of newer docs unchanged.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** In `persist.rs`: delete `SavedState::upgraded` + `upgrade_*`/`migrate_*` functions and
  their calls in `load`/`load_recovery`/`load_or_default`/`load_song`/`load_rack`/`save_song` etc; delete legacy
  fields (`cc_map` on state/device, top-level mirror fields `bank`/`knobs`/`swing`/`kit` and `from_mirror`, legacy
  reverb/delay fields + `fold_legacy_effects`, legacy 3-knob deserializer, `LEGACY_FACTORY_CC`,
  `legacy_factory_ccs`) and simplify `sanitize_*`/`sanitize_devices` to current invariants only (no `version`/
  `old_kinds` branches except keeping the newer-version refusal); simplify `SavedTarget` deserialization to the
  current format (drop legacy string/old-shape branches; malformed data is a clean error); keep serde defaults on all
  retained fields so missing fields default; make `SavedState::default()`/`devices_for`/`Rack::from_saved` handle an
  empty `devices` list by building the default single Acid device; replace the long `SAVE_VERSION` history comment
  with a one-line current-format statement; update main/demo/test setup using removed mirror fields
  (`SavedState.bank`/`knobs`/`swing`) to `SavedDevice` fields; fix all compile errors across workspace.
- [ ] **Step 4: Run gates** from `rust/`; also run `./docs/guide/check.sh` (grep guide for old-version migration
  claims and update if contradicted; record in Progress).
- [ ] **Step 5: Update `## Progress`** in this plan with summary/gates/commit hash; commit with message
  `Remove old save-version migrations and legacy compatibility`.

---

## Progress

- **Planning** — done: player ruled whole save-format cleanup as a separate task; keep one current format with
  defaults, old songs load without crashing.
- **Task 1 (Save-format cleanup)** — done (commit `f40f324`): deleted `SavedState::upgraded`, all `upgrade_*`/`migrate_*` functions, legacy fields (`cc_map`, top-level `bank`/`knobs`/`swing`/`kit`, legacy reverb/delay/knob/target forms), `LEGACY_FACTORY_CC`/`legacy_factory_ccs`, and old-version migration tests/fixture; `SavedDevice`/`SavedState` have serde defaults (empty `devices` builds default Acid in `sanitize`/`Rack::from_saved`), derived current `SavedTarget` serde, and short current-format docs. Added old-JSON-safe/default-device/legacy-target-clean-error tests. Guide migration claims on pages 12/17/20/24/25 updated with gone guards; `./docs/guide/check.sh` ok. Gates: `cargo nextest run --workspace` 2865 passed/1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` green, `cargo fmt --check` green.
