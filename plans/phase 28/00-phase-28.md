# Phase 28 — FM patch banks

Turn the FM patch card into a bank chooser: `TakkaAcid` first, carrying the existing self-authored 32 voices, then the
eight Yamaha DX7 factory ROM banks bundled from [Yamaha Black Boxes](https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/).
The eight banks are supplied under CC0 1.0 Universal and are credited in the README, the guide and the bank provenance
file. A saved FM device records its bank as well as its voice, so voices with the same DX7 name in different banks do
not collide.

- [`01-fm-patch-banks`](01-fm-patch-banks.md) — design, files, interfaces, tests, tasks and `## Progress`.

**Non-goal for this phase:** curating new `ALGO` values for the TakkaAcid voices. That worksheet
(`plans/phase 27/02-fm-algorithm-worksheet.md`) is still being completed and its algorithm-selection piece is deferred
until after phase 28; this phase must not change the stored algorithms of the existing TakkaAcid bank.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` when the book moves.
