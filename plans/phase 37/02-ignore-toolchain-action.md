# 37.02 — keep Dependabot off `dtolnay/rust-toolchain`

## What is wrong today

The first grouped `github-actions` PR opened against `dependabot-updates` (#73) bumped
`dtolnay/rust-toolchain@1.99.1` to `@1.120.0`. That action's version is the Rust toolchain it
installs, and Rust 1.120.0 does not exist yet, so all CI jobs fail before building. The project pins
1.99.1 deliberately in `rust-toolchain.toml` and in the workflows; Dependabot must not propose
bumping the action independently.

## Design

Add an `ignore` entry to the `github-actions` Dependabot config:

```yaml
    ignore:
      - dependency-name: "dtolnay/rust-toolchain"
```

Dependabot will drop that dependency from the grouped actions PR on its next update. Toolchain bumps
stay deliberate commits that update `rust-toolchain.toml` and the workflow action refs together.

## Tests

- Parse `.github/dependabot.yml` and assert the actions entry ignores `dtolnay/rust-toolchain`.
- After merge, refresh #73 (e.g. `@dependabot recreate`) and confirm it has no
  `dtolnay/rust-toolchain` bump.
- Re-run the local gates.

## Tasks

1. Branch `phase-37-ignore-toolchain`, plan and overview update.
2. Add the `ignore`, validate, run local gates, fresh-context review, PR; after merge confirm #73
   refreshes without the invalid toolchain bump.

## Non-goals

- No change to the toolchain pin itself or to other action updates.
- No change to the `dependabot-updates` branch/ruleset or grouping.

## Progress

- **Task 1 — branch, plan, overview.** Created `phase-37-ignore-toolchain` off `main`; plan written.
- **Task 2 — ignore config.** Added `ignore` for `dtolnay/rust-toolchain` to the `github-actions`
  entry; `python3 /tmp/check_dependabot.py` → `dependabot.yml OK`; YAML parses. No Rust, guide or
  workflow files changed; guide is unaffected repo automation.
- **Task 3 — gates, review, PR.** Local gates green on this branch: `cargo test --workspace` exit 0,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`; YAML assertion `dependabot.yml OK`. Fresh-context review completed and P2
  findings acted on below. PR pending.

**Rulings (with what it costs if wrong):**

- **Ignore all versions of `dtolnay/rust-toolchain`.** The action tag is the Rust toolchain version,
  so its bumps stay deliberate commits updating `rust-toolchain.toml` and the workflow refs together.
  **Cost if wrong:** a genuine fix release of the action itself would not be proposed automatically;
  bump it manually with the next toolchain update.

**Review findings (fresh-context subagent, diff `main...2299d41`):** No P0/P1 issues; two-line config
byte-checked against the plan. P2 fixes applied: scoped the phase overview State line; added a
rationale comment above the `ignore` and adjusted the actions comment; re-ran the local gates and
recorded them below; kept the YAML assertion reproducible via `/tmp/check_dependabot.py`; added the
ignore-all-versions ruling above. Declined: platform confirmation of #73's refresh is post-merge.
