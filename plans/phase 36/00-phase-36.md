# Phase 36 — the repo checks itself

Phase 36 is the round after phase 35's song recording: no new face, no new sound — the round that makes
the repo police itself. The gates in `AGENTS.md` (workspace tests, clippy, fmt, the guide's `check.sh`)
run only on a developer's machine today; a branch can reach `main` with any of them red and nothing says
so. The book is readable only from a checkout, and there is no released binary for anyone to try.

- [`01-github-actions`](01-github-actions.md) — **the round.** GitHub Actions: the gates on
  every pull request, the guide built and deployed to GitHub Pages on every push to `main`, and release
  binaries for Linux, Windows and macOS on a `v*` tag. Free actions only.

**State:** complete — implemented and merged in PR #60.