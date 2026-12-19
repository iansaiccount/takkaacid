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

Four committed files, one one-time API call, zero third-party paid services. Everything is an official
GitHub action or a free, widely used community action pinned to a major version.

### 1. `.github/workflows/ci.yml` — the gates on every pull request and push to `main`

One job, `gates`, on `ubuntu-latest`, with `working-directory: rust` (the workspace root is `rust/`,
not the repo root):

1. `actions/checkout@v4`.
2. `dtolnay/rust-toolchain@stable` with components `rustfmt` and `clippy` (the workspace is edition
   2024, so it needs rustc ≥ 1.85; stable is what the dev machine runs, 1.99).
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

Triggers: `push` to `main` and `pull_request`, both filtered to `docs/guide/**` and to the workflow
file itself (a workflow fix should re-run the book's check), plus `workflow_dispatch` for a manual
redeploy.

One job:

1. `actions/checkout@v4`.
2. Install mdBook from its prebuilt release binary, pinned to **0.5.4** — the version the book is
   built with locally (`README.md`'s table says so), so CI cannot drift from the dev machine. The
   binary goes on `PATH` and also into `$MDBOOK`, which is the variable `check.sh` honours before
   falling back to `~/.cargo/bin/mdbook`.
3. `./docs/guide/check.sh` — the book's own gate: the book builds, every page is reachable from
   `SUMMARY.md`, every image and cross-reference resolves, and the pinned facts are still said. This
   runs on pull requests too, so a broken book is caught before merge, not after.
4. `check.sh`'s first step is `mdbook build`, which writes `docs/guide/book/` — the deploy step uploads
   exactly that directory with `actions/upload-pages-artifact@v3`, no second build.
5. `actions/deploy-pages@v4`, guarded to run only on `push` to `main` or a dispatch — a pull request
   checks the book, it does not deploy it.

The job carries `permissions: pages: write, id-token: write` and `environment: github-pages`, which is
what the official deploy action expects.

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

Each job: checkout, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, the same apt libraries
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

## Progress

- (empty — to be kept current, one line per task: what was done, the run or mutation check that proves
  it, what the review found, and any ruling made with what it costs if wrong.)