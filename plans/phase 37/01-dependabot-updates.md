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
- **Branch lifecycle:** when `dependabot-updates` is merged into `main`, merge `main` back into
  `dependabot-updates` (or recreate it after temporarily disabling ruleset `29994471`) so the next
  run bases on current `main`. Conflict fixes go through a PR; direct pushes to `dependabot-updates`
  do not trigger `ci.yml` (its `push` trigger is `main` only), so they get no CI. `ci.yml`'s
  `pull_request` trigger has no base filter, so every Dependabot PR into the branch is still gated.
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

  This opens at most one cargo PR and one actions PR per weekly run. Major updates ride in the same
  group and can therefore block that whole group; split a `*-major` group with `update-types` later
  if that becomes a nuisance.
- Close the existing Dependabot PRs #62–#71 (which target `main`) after the config change lands, so
  Dependabot recreates its work against `dependabot-updates`.
- This is invisible to the app and guide; no guide change is needed (recorded under Guide untouched
  in Progress).

## Tests

- Validate `.github/dependabot.yml` is valid YAML and carries `target-branch` and `groups` on both
  entries.
- `gh api repos/iansaiccount/takkaacid/rules/branches/dependabot-updates` shows the deletion rule.
- Confirm `dependabot-updates` exists on the remote and is not the default branch.
- Re-run the local gates (workspace tests, clippy, fmt, `./docs/guide/check.sh`).
- After the config merges to `main`, close #62–#71, then confirm Dependabot's next run targets
  `dependabot-updates` and opens grouped PRs.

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
  YAML validated via `python3 /tmp/check_dependabot.py` → `dependabot.yml OK`;
  `gh api .../rules/branches/dependabot-updates` returned `[{"type":"deletion", ...,
  "ruleset_id":29994471}]`; `git ls-remote origin refs/heads/dependabot-updates` returned
  `0faeca548124bc31715a83ced43fa459f7c960e2`; default branch remains `main`.
- **Task 3 — gates, review, PR.** Local gates green (`cargo test --workspace` exit 0,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`). Fresh-context subagent branch review completed; findings acted on below.
  PR opened.
- **Guide untouched:** Dependabot configuration is repo automation invisible to the player; no guide
  page, screenshot or pinned fact changes.

**Rulings (with what it costs if wrong):**

- **No review requirement on `dependabot-updates`.** Dependabot PRs into the branch can be merged
  without a second approval gate. **Cost if wrong:** an unreviewed dependency bump accumulates on the
  branch and lands in one large merge-to-`main` diff; `ci.yml` still gates every PR into the branch
  (fmt, clippy, tests, 3-OS build-check) and the merge to `main` remains a human decision.
- **Direct pushes to `dependabot-updates` skip CI.** `ci.yml` only pushes on `main`; conflict fixes
  must go through a PR so `ci.yml` runs. **Cost if wrong:** a direct conflict-fix commit gets no CI
  until it is in a PR; add `dependabot-updates` to `ci.yml`'s push branches if that happens.
- **Major updates are grouped with minor/patch.** **Cost if wrong:** a breaking major can hold back
  the whole group's PR; split a major group later with `update-types`.

**Review findings (fresh-context subagent, diff `main...bcd9b8f`):** No Critical issues.
Important:
- **I1 — guide-untouched note claimed as recorded in Progress but absent.** Added the Guide untouched
  bullet under Progress and pointed the Design line at it.
- **I2 — branch lifecycle and CI push gap undocumented.** Added the Branch lifecycle design bullet
  and the related rulings above.
Minors applied: M1 quoted the validation commands and rule/branch output; M2 restored the
CI-gating comment in `.github/dependabot.yml`; M3 recorded the major-update grouping tradeoff;
M4 fixed the merge/close/verify ordering in Tests; M5 added the missing rulings; M6 updated Task 3
Progress and the phase overview.
Declined/deferred: whether GitHub's auto-delete honours the active `deletion` rule is platform
behaviour recorded from the rule API rather than tested by deleting the branch; security-update PRs
are not configured separately; splitting major updates into a separate group stays a follow-up.
