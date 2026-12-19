# 37.01 — Dependabot updates on a long-lived branch

## What is wrong today

`.github/dependabot.yml` targets `main` by default. The first weekly run opened ten separate PRs
(#62–#71), so every dependency bump would land in `main`'s history as its own PR. The user wants
Dependabot's work collected on a separate long-lived feature branch rather than clogging `main`, and
wants fewer PRs.

The repository has `delete_branch_on_merge: true` and a ruleset on `main` requiring one approving
review. A target branch is not deleted when Dependabot PRs merge into it (it is their base), but
merging `dependabot-updates` into `main` later would delete it as the PR's head branch unless
deletions are blocked on it.

## Design

- Create the remote branch `dependabot-updates` from `main` before changing Dependabot's config.
- Add a repository ruleset targeting `refs/heads/dependabot-updates` with the `deletion` rule so
  GitHub's automatic branch deletion cannot remove it when it is merged into `main`. Do not add a
  review requirement to that branch: Dependabot PRs into it should merge without a second review gate.
- In `.github/dependabot.yml`, add `target-branch: dependabot-updates` to both entries and group all
  updates per ecosystem:

  ```yaml
  - package-ecosystem: cargo
    directory: /rust
    target-branch: dependabot-updates
    schedule:
      interval: weekly
    groups:
      cargo:
        patterns: ["*"]

  - package-ecosystem: github-actions
    directory: /
    target-branch: dependabot-updates
    schedule:
      interval: weekly
    groups:
      actions:
        patterns: ["*"]
  ```

  This opens at most one cargo PR and one actions PR per weekly run.
- Close the existing Dependabot PRs #62–#71 (which target `main`) after the config change lands, so
  Dependabot recreates its work against `dependabot-updates`.
- This is invisible to the app and guide; no guide change is needed (recorded in Progress).

## Tests

- Validate `.github/dependabot.yml` is valid YAML and carries `target-branch` and `groups` on both
  entries.
- `gh api repos/iansaiccount/takkaacid/rules/branches/dependabot-updates` shows the deletion rule.
- Confirm `dependabot-updates` exists on the remote and is not the default branch.
- Re-run the local gates (workspace tests, clippy, fmt, `./docs/guide/check.sh`).
- After the config merges to `main`, confirm Dependabot's next run targets `dependabot-updates` and
  opens grouped PRs; close #62–#71 first.

## Tasks

1. Create branch `phase-37-dependabot`, this plan and the phase overview.
2. Create `dependabot-updates` on the remote and its deletion-blocking ruleset; update
   `.github/dependabot.yml` with `target-branch` and `groups`.
3. Local gates, fresh-context branch review, findings acted on, open the PR; after merge, close
   #62–#71 and verify Dependabot's next run.

## Non-goals

- No change to the CI, docs or release workflows.
- No change to the repository-wide `delete_branch_on_merge` setting (ordinary branches should still
  be deleted on merge).
- No change to dependency versions or `Cargo.lock` in this round.

## Progress

- **Task 1 — branch, plan, overview.** Created `phase-37-dependabot` off `main`; plan and overview
  written.
- **Task 2 — branch/ruleset/config.** `dependabot-updates` pushed from `main` (`0faeca5`);
  repository ruleset `29994471` ("protect dependabot-updates from deletion", active, `deletion` rule)
  verified by `gh api .../rules/branches/dependabot-updates`. `.github/dependabot.yml` gained
  `target-branch: dependabot-updates` and grouped `cargo` / `actions` updates with `patterns: ["*"]`;
  YAML validated.
