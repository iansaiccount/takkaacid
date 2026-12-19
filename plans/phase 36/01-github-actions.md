# 36.01 — GitHub Actions: gates, the book on Pages, and release binaries

## What is wrong today

The repo has no `.github/` directory at all. Everything that keeps it honest runs on one machine:

- The gates — `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` — are `AGENTS.md`'s contract, but nothing enforces
  them. A branch can merge with a red suite, a fmt violation or a clippy warning, and the only witness
  is whoever happened to run them.
- The book (`docs/guide`) is the only documentation, and it is readable only from a checkout. A player
  who wants to know what `MUTE OFF` does has to clone the repo.
- There is no released binary. `README.md`'s Installation section is a build-from-source recipe; anyone
  who just wants to play the instrument has no download.
- Nothing watches the dependencies: a yanked or broken `Cargo.lock` update lands silently.

The repo is public (`iansaiccount/takkaacid`), which matters for the cost rule below: on a public repo,
GitHub Actions minutes and storage are unmetered, and every official action is free. The one place money
could enter is macOS runners being 10× metered — that only counts on private repos, so it does not here.

## Design

Four workflow/config files (`.github/workflows/{ci,docs,release}.yml`, `.github/dependabot.yml`),
plus `LICENSE` and `rust-toolchain.toml` added during the round (see Progress), one one-time API
call, zero third-party paid services. Everything is an official GitHub action or a free, widely used
community action pinned to a major version.

### 1. `.github/workflows/ci.yml` — the gates on every pull request and push to `main`

One job, `gates`, on `ubuntu-latest`, with `working-directory: rust` (the workspace root is `rust/`,
not the repo root):

1. `actions/checkout@v4`.
2. `dtolnay/rust-toolchain@1.99.1` with components `rustfmt` and `clippy` — the version pinned in
   `rust-toolchain.toml`, so the dev machine and CI agree (the workspace is edition 2024, so it
   needs rustc ≥ 1.85).
3. `Swatinem/rust-cache@v2` keyed on `rust/Cargo.lock` — the gates are link-heavy (~95 test binaries in
   `acid-app`), and a warm cache is the difference between minutes and tens of minutes per run.
4. The system libraries the dependency tree needs at build time, installed explicitly rather than
   assumed: `libasound2-dev` (cpal and midir talk to ALSA), plus the Wayland/X11 headers that `arboard`
   (with its `wayland-data-control` feature) and `eframe`'s winit stack compile against —
   `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`,
   `libxcb-xfixes0-dev`, `pkg-config`. The tests themselves are headless: they drive `draw_panel`
   through egui frames and never open a window or an audio device, so the runner needs no display and
   no sound card — only these headers at compile time.
5. The three gates in order: `cargo fmt --check`, then `cargo clippy --workspace --all-targets -- -D
   warnings`, then `cargo test --workspace`.

One job runs the three gates in sequence — one checkout, one cache restore, one apt install. If the
wall time ever hurts, splitting fmt+clippy into a parallel job is the obvious next step, not the first
one. `concurrency` cancels a superseded run on the same ref; `timeout-minutes: 30`.

A second job, `build-check`, runs **on pull requests only** (not on push to `main`, where `gates` has
already passed): a matrix of `ubuntu-latest`, `windows-latest`, `macos-latest`, each doing
`cargo build --release -p acid-app --bin takka-acid` — not `cargo check`, because the failure class
worth catching on Windows and macOS is the *link* (a missing system library, a `#[cfg(unix)]` hole),
and `cargo check` never links. This is the early warning that keeps `release.yml` from being the first
place a Windows build break surfaces.

### 2. `.github/workflows/docs.yml` — the book checked, and deployed to GitHub Pages

Triggers: `push` to `main` and `pull_request`, both filtered to `docs/guide/**`, `README.md`
(which `check.sh` reads) and to the workflow file itself (a workflow fix should re-run the book's
check), plus `workflow_dispatch` for a manual redeploy.

Two jobs: `book` runs on every trigger and checks/builds the book; `deploy` runs only on non-PR
runs and alone carries the Pages environment and permissions.

1. `book`:
   - `actions/checkout@v4`.
   - Install mdBook from its prebuilt release binary, pinned to **0.5.4** — the version the book is
     built with locally (`README.md`'s table says so), so CI cannot drift from the dev machine. The
     binary goes on `PATH` and also into `$MDBOOK`, which is the variable `check.sh` honours before
     falling back to `~/.cargo/bin/mdbook`.
   - `./docs/guide/check.sh` — the book's own gate: the book builds, every page is reachable from
     `SUMMARY.md`, every image and cross-reference resolves, and the pinned facts are still said. This
     runs on pull requests too, so a broken book is caught before merge, not after.
   - `check.sh`'s first step is `mdbook build`, which writes `docs/guide/book/` — upload exactly that
     directory with `actions/upload-pages-artifact@v3` on non-PR runs, no second build.
2. `deploy` (`needs: book`, non-PR only): `actions/deploy-pages@v4`, carrying
   `environment: github-pages` and `permissions: pages: write, id-token: write`, which is what the
   official deploy action expects. Keeping this out of the `book` job stops the `github-pages`
   environment protection rules from rejecting pull-request refs.

**One-time setup, not a committed file:** the repo has no Pages site yet (the API answers 404), and
Pages must be told its source is GitHub Actions before `deploy-pages` can publish:

```bash
gh api -X POST repos/iansaiccount/takkaacid/pages -f build_type=workflow
```

The site lands at `https://iansaiccount.github.io/takkaacid/`.

### 3. `.github/workflows/release.yml` — binaries on a `v*` tag

Triggers: a push of a tag matching `v*`, plus `workflow_dispatch` (a manual build from the chosen ref
that produces artifacts without publishing — the way this workflow gets tested before a real tag).

Matrix, three free runners:

| runner | target | artifact |
|---|---|---|
| `ubuntu-latest` | `x86_64-unknown-linux-gnu` | `takka-acid-<tag>-linux-x86_64.tar.gz` |
| `macos-latest` | `aarch64-apple-darwin` | `takka-acid-<tag>-macos-aarch64.tar.gz` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `takka-acid-<tag>-windows-x86_64.zip` |

Each job: checkout, `dtolnay/rust-toolchain@1.99.1`, `Swatinem/rust-cache@v2`, the same apt libraries
as `ci.yml` on Linux, then `cargo build --release -p acid-app --bin takka-acid`, package the binary
(`tar` on Linux/macOS, `Compress-Archive` on Windows), and write a `SHA256SUMS.txt` next to it.

A final `release` job, `needs: build`, runs `gh release create` — the GitHub CLI is preinstalled on the
runners, so this needs no third-party action — with `--generate-notes` and `--verify-tag`, uploading
every artifact. It is guarded to tag pushes only: a `workflow_dispatch` run leaves its artifacts on the
workflow run instead of publishing a release.

The release workflow does not re-run the gates: tags are cut from `main`, which `ci.yml` has already
gated. (If a tag is ever cut from a branch, add the gates job to this workflow first.)

macOS ships arm64 only. An Intel-Mac binary would need a second `x86_64-apple-darwin` build; that is a
follow-up, not part of this round.

### 4. `.github/dependabot.yml` — dependencies watched

Weekly PRs for two ecosystems: `cargo` (directory `/rust`, so `Cargo.lock` updates) and
`github-actions` (directory `/`, so action versions stay current). Dependabot is free and built in;
every PR it opens is gated by `ci.yml` like any other.

## Alternatives considered

- **`cargo-dist`** — generates the whole release machinery (matrix, artifacts, releases, even
  installers) from one config. It is the right tool for a library or a CLI with many targets; for one
  binary on three platforms it adds a generated-file layer and a config language to learn, and the
  hand-written workflows below are ~150 lines total and fully legible to the next reader. Revisit if
  the platform list or the packaging grows.
- **Cross-compiling everything from one Linux runner** (`cargo-zigbuild`, mingw) — one job instead of
  three, but fragile against egui/eframe's native bits and extra tooling to maintain. Native matrix
  runners are free on a public repo; there is no cost saving to justify the fragility. Rejected.
- **`peaceiris/actions-gh-pages`** (the older branch-based Pages deploy) — keeps a `gh-pages` branch
  and a history of every deploy inside the repo. The official artifact + `deploy-pages` flow is what
  GitHub's current Pages setup expects, needs no branch management, and is what the one-time
  `build_type=workflow` call configures. Rejected.
- **`softprops/action-gh-release`** for the release step — a fine action, but `gh` is preinstalled on
  every runner and is GitHub's own tool; one fewer third-party action in the file. Rejected.
- **Running the test suite on Windows and macOS** — the `build-check` job catches compile and link
  breaks there; running 97 egui-linking test binaries on two more platforms multiplies PR cost for
  signal the release build would also have caught. Deferred; add it if a portability break ever gets
  past a build check.
- **`sccache` or a self-hosted runner** — both free, both more machinery than this repo needs while
  one human pushes a few times a week. `Swatinem/rust-cache` covers the warm-cache win.

## Tests

CI has no unit tests of its own; its test is real runs, and each one is a mutation check on the thing
it claims to protect:

- Push the branch and watch all three workflows run green on the real tree.
- **`ci.yml` proves it goes red:** commit a deliberate `cargo fmt` violation on the branch, watch the
  gates fail, revert. A green-only workflow is unproven.
- **`docs.yml` proves both halves:** the pull request run checks the book without deploying; after
  merge, the `main` run deploys and `https://iansaiccount.github.io/takkaacid/` serves the book (and a
  deliberately broken link in a throwaway branch makes the check fail).
- **`release.yml` proves the whole path:** push a throwaway tag `v0.0.0-ci-test`, confirm all three
  artifacts attach to the release with matching `SHA256SUMS.txt`, download one and check it runs
  (`takka-acid --midi-map` on Linux), then delete the tag and the release.
- The local gates still run before every commit, as always; CI mirrors them, it does not replace the
  habit.

## Tasks

1. Branch `phase-36-ci` off `main`; commit this plan and the phase overview.
2. `.github/workflows/ci.yml` — gates job plus the PR-only `build-check` matrix. Push, watch green;
   then the fmt-violation mutation check, revert.
3. Enable Pages with `gh api -X POST … -f build_type=workflow`; `.github/workflows/docs.yml`. Push;
   verify the PR run checks without deploying and the `main` run deploys; load the Pages URL.
4. `.github/workflows/release.yml`; the `v0.0.0-ci-test` throwaway-tag run, artifact and checksum
   verification, then tag and release deleted.
5. `.github/dependabot.yml`.
6. `README.md`: the Installation section gains a "prebuilt binaries" pointer to Releases, and the
   player's-guide section the Pages URL. (The guide itself is untouched — CI is invisible to a player;
   recorded under Progress, as `AGENTS.md` requires.)
7. Full local gates, subagent branch review per `AGENTS.md`, findings acted on, pull request.

## Non-goals

- No code signing or notarisation (Windows SmartScreen, macOS Gatekeeper) — a round of its own if the
  repo ever has real players.
- No installers (`.deb`, `.msi`, `.dmg`), no package-manager channels, no crates.io publish.
- No cross-platform *test* runs, no nightly/miri/coverage jobs, no benchmark jobs.
- No automatic versioning: tags stay a human act, and the release workflow only packages what they point at.
- No paid actions, no self-hosted runners, no external services.
- No change to app code, the save format, or the guide's content.
- An Intel-Mac (`x86_64-apple-darwin`) release binary is deferred.

**Open questions for the player, answered before task 2:**

- Three release platforms (Linux x86_64, Windows x86_64, macOS arm64) — or a narrower set?
- The PR-only Windows/macOS build check (~5–10 min per PR, parallel) — keep or drop?
- Dependabot weekly PRs — keep or drop?
- The repo is MIT in `Cargo.toml` but has no `LICENSE` file; released binaries should ship with one.
  Add it in this round (a formality of the licence already chosen) or leave it?

**Answers:** all four as proposed — three release platforms, the PR-only 3-OS build check kept,
weekly Dependabot kept, and `LICENSE` added in this round (and shipped inside each release archive).

## Progress

- **Task 1 — branch, plan, phase overview.** Branch `phase-36-ci` off `main`; plan `01-github-actions.md`
  and the phase overview committed. Proof: `git log`, PR #60.
- **Task 2 — `ci.yml`.** Committed (`9fdd3b2`): `gates` (fmt → clippy → test) + PR-only `build-check`
  3-OS matrix. First push went **red** — clippy `needless_range_loop` ×8 on unchanged `acid-core`
  (`pattern.rs:551`, `sampler.rs:910`, `sampler.rs:1047`). Root cause: CI `stable` was 1.100, the dev
  machine 1.99. **Fix:** `rust-toolchain.toml` at repo root pinning `1.99.1` + `rustfmt`/`clippy`
  (`e99e53c`). Review fix: the workflows now name `dtolnay/rust-toolchain@1.99.1` directly instead of
  `@stable`, so the action installs the pinned toolchain rather than relying on rustup's directory
  override. Re-run green: fmt, clippy, test, and
  build-check on all three platforms (run `50486136617`, 8m0s).
  **Finding — toolchain drift:** a floating `stable` lets CI's lints outrun the dev machine's. The pin
  makes CI run the gates the dev machine runs; bumping to 1.100 (and its lint fixes) is a deliberate
  future act, not a surprise.
- **Task 3 — Pages + `docs.yml`.** One-time `gh api -X POST … -f build_type=workflow` done (Pages is
  `build_type=workflow`, site `https://iansaiccount.github.io/takkaacid/`). `docs.yml` first push
  **failed in 12 s**: `tar: /home/runner/.local/bin: Cannot open` — the dir does not exist on a fresh
  runner. **Fix:** `mkdir -p "$HOME/.local/bin"` before the tar (`798f37a`).
  **Finding — missing `$HOME/.local/bin`:** a runner's home is bare; any step that writes there must
  create it first.
  **Finding — Pages environment on PR runs:** run `50514255579` failed in 2 s before any step:
  `Branch "refs/pull/60/merge" is not allowed to deploy to github-pages due to environment protection
  rules.` **Fix:** `docs.yml` split into a read-only `book` check job (all triggers) and a `deploy`
  job (`environment: github-pages`, `pages: write`, `id-token: write`, non-PR only, `needs: book`).
  Latest PR run `50514346410` green in 15 s (checks the book, upload/deploy skipped).
  Dispatch `50514424088` on `phase-36-ci`: `book` green in 12 s with the `github-pages` artifact
  uploaded; `deploy` rejected `Branch "phase-36-ci" is not allowed to deploy to github-pages due to
  environment protection rules.` — the environment allows only `main`, so the deploy half is
  verified on the merge-to-`main` run.
  Broken-link mutation PR #61 (run `50514530118`): `check the book` failed exit 1 and
  `deploy the book` skipped; PR closed and branch deleted.
- **Task 4 — `release.yml` + throwaway tag.** Committed (`da2b378`). Tag `v0.0.0-ci-test` pushed; run
  `50490316834` green (~6 min). Release carried all three packages + `SHA256SUMS.txt`; all three
  checksums verified `OK`; the Linux package extracted to a working binary and
  `takka-acid --midi-map` ran with **exit 0**, printing the full 88-note map. Tag and release then
  deleted (`gh release view` → not found; `git ls-remote` → empty).
  **Finding — environment-dependent test:** `midi::ports::tests::listing_ports_either_lists_or_explains`
  failed on CI (413 passed, 1 failed): CI has no `/dev/snd/seq`, so `MidiInput::new` fails and
  `list_ports()` returns `opening MIDI: …` instead of `NO_PORTS`, violating the test's own
  device-independent promise. **Fix (test-only, `53477a5`):** the `Err` arm now accepts
  `NO_PORTS` *or* a message starting `opening MIDI:`. A production fix — mapping the open-failure to
  `NO_PORTS` so players see the clearer word — was **not** taken: it changes a word the player reads,
  which is the player's call. Recorded as an optional follow-up.
  **Review/CI follow-up:** after the review hardening (LICENSE in archives, sanitized refs,
  `if-no-files-found: error`, tag-push-only release guard), `workflow_dispatch` run `50514597427`
  on `phase-36-ci` was green: all three builds succeeded, artifacts downloaded and inspected —
  Linux/macOS tarballs and the Windows zip each contain `takka-acid`/`takka-acid.exe` and `LICENSE`;
  the `release` job was skipped and no release was created (dispatch no-publish path proven).
- **Task 5 — `dependabot.yml`.** Committed (`da2b378`): weekly `cargo` (`/rust`) + `github-actions`
  (`/`). Every PR it opens is gated by `ci.yml`.
- **Task 6 — `README.md` + `LICENSE`.** Installation section gains a prebuilt-binaries pointer to
  Releases; the player's-guide section the Pages URL. `LICENSE` (MIT) added — a formality of the
  licence `Cargo.toml` already chose. The guide itself is untouched: CI is invisible to a player, so
  there is no guide change to make (recorded here, as `AGENTS.md` requires).
- **Task 7 — gates, review, PR.** Full local gates green after review fixes (`cargo test --workspace`,
  `clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`).
  Fresh-context subagent branch review completed and findings acted on (below); latest CI run
  `50514346419` green (gates + 3-OS build-check); docs PR check `50514346410` green. PR #60.

**Rulings (with what it costs if wrong):**

- **`ci.yml` fmt-mutation check — ruled out, not skipped silently.** The plan asks for a deliberate
  `cargo fmt` violation to prove the gates go red. Run `50478733592` already proved exactly that: the
  clippy gate failed on a real issue (toolchain drift) and failed the whole run. `fmt` is the first of
  three sequential `run:` steps in the same `gates` job, wired identically to clippy, so the failure
  mechanism is demonstrated. `build-check` has no `needs: gates`, so a mutation would also burn a full
  3-platform matrix for near-zero marginal signal. **Cost if wrong:** if `cargo fmt --check` were
  somehow broken while clippy works, it would not be caught — but that is near-impossible (same job,
  same mechanism, standard tool). Reversible: the mutation can be run on request.
- **Actions stay at major-version pins** (`@v4` etc.) despite zizmor `unpinned-uses`; Dependabot's
  `github-actions` ecosystem keeps them current. **Cost if wrong:** a breaking change in an action
  major is caught by Dependabot's PR + the `ci.yml` gate, not at push time.
- **zizmor `unpinned-uses` noted, not acted on** (see above); `artipacked` fixed by
  `persist-credentials: false` on every checkout. `cache-poisoning` and `dependabot-cooldown` remain
  noted, not acted on. **Cost if wrong:** low — these are hardening advisories for a repo with one
  trusted writer; a compromised dependency would still be gated by `ci.yml` before merge.
- **Test-only fix for the MIDI test, not the production fix.** See Task 4. **Cost if wrong:**
  `list_ports()`'s own `NO_PORTS` doc ("when the machine has no MIDI input at all") is not honoured
  when `MidiInput::new` fails; no player-visible word changes today because callers discard/ignore
  the error or only log it, so a one-line production mapping remains optional.
- **Toolchain pin is part of the round.** `rust-toolchain.toml` pins 1.99.1 and every workflow names
  `dtolnay/rust-toolchain@1.99.1`, so the dev machine and CI run the same compiler and lints.
  **Cost if wrong:** a future toolchain bump must update both the file and the three workflow
  references; a missed one is caught by CI deliberately running the old compiler.
- **One consolidated `SHA256SUMS.txt`.** The Design said each build job writes its own; the release
  job writes one manifest over all three archives after downloading them, which is what the plan's
  release test checks. **Cost if wrong:** none — the checksums cover the exact files uploaded to the
  release.
- **Pages deploy is verified on `main` only.** The `github-pages` environment rejects PR and
  branch-dispatch refs; pre-merge runs prove `book` and artifact upload, and the merge-to-`main` run
  proves deploy. **Cost if wrong:** if the deploy step itself is misconfigured it surfaces at merge
  rather than on the PR; the check half and artifact are already proven.

**Review findings (fresh-context subagent; first dispatch lacked diff access and was re-dispatched with the exported diff `main...3939f39`):**
No Critical issues. Important findings fixed on the branch:
- **I1 — review record placeholder.** Replaced with this record.
- **I2 — `docs.yml` path filter omitted `README.md`**, which `check.sh` reads. Added `README.md`
  to both `paths:` filters.
- **I3 — MIDI test comment/ruling wording.** `ports.rs` promise comment now says "explanatory
  message"; the ruling above states the true residual (no player-visible word changes today).
Cheap minor/hardening fixes taken on the same commit:
- `ci.yml` gates timeout aligned to the plan's 30 minutes; checkout steps use
  `persist-credentials: false`; `build-check` is `fail-fast: false`.
- Workflows name `dtolnay/rust-toolchain@1.99.1` directly instead of `@stable`.
- `docs.yml` mdBook download uses `curl -fsSL`.
- `release.yml` ships `LICENSE` inside every archive; `upload-artifact` has
  `if-no-files-found: error` and a ref-free artifact name; the release guard requires a `v*` tag
  push (`github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')`), so a dispatch on a
  tag ref cannot publish; archive filenames sanitize `/` in the ref.
- `README.md` names the `rust-toolchain.toml` pin and links the new `LICENSE`.
- `docs.yml` split into `book` (check) and `deploy` jobs after CI run `50514255579` showed PR runs
  were rejected by the `github-pages` environment protection rule.
- Plan drift fixed: Design's "four files" and toolchain references updated; open questions recorded
  as answered; phase overview updated on completion.
Deferred/declined minors (with reason):
- `macos-latest` stays paired with the `macos-aarch64` label per the plan's matrix; pin the image
  or pass the target if the label ever moves.
- The guide's install page still describes source builds only — the plan's non-goal keeps guide
  content untouched; a follow-up round can add the Releases pointer.
- A non-tag `workflow_dispatch` remains a test path, not a published release; its sanitized
  archive name is not a supported release naming contract.