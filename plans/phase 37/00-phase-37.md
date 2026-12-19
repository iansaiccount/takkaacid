# Phase 37 — dependabot updates on a long-lived branch

Phase 37 is a small repo-automation round after phase 36 added `.github/dependabot.yml`:
Dependabot's weekly PRs should collect on a long-lived `dependabot-updates` branch rather than
opening many PRs directly against `main`, and each ecosystem should arrive as one grouped PR.

- [`01-dependabot-updates`](01-dependabot-updates.md) — **the round.** Point both Dependabot
  entries at `dependabot-updates`, group cargo and GitHub Actions updates, protect the branch from
  deletion when it is merged into `main`, and close the existing main-targeted Dependabot PRs.

**State:** complete — implemented in PR #72.
