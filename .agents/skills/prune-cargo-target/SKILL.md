---
name: prune-cargo-target
description: Diagnose and prune orphaned clutter in a Cargo target/ directory (.dwo sidecars, orphan .rcgu.o, stale hashed binaries, old incremental dirs). Use when cargo builds, relinks or test binaries feel slow, target/ has grown to tens of GB, or target/debug/deps has hundreds of thousands of entries.
---

# Prune a bloated Cargo `target/`

`cargo` never garbage-collects old outputs. With `split-debuginfo = "unpacked"` (which
`rust/Cargo.toml` sets) this goes wrong fast:

- every compile of a test crate writes per-CGU `.dwo` sidecars into `target/debug/deps`
  (hard-linked to the incremental copy), and old names are never removed;
- killed `rustc` runs leave `.rcgu.o` objects behind;
- when a crate's hash changes (dependency/profile/feature change), the old `-<hash>`
  binary, rlib and rmeta are left too — each `acid-app` test binary is ~136 MB;
- old `target/debug/incremental/<crate>-<hash>` dirs pile up.

The killer is not the disk space. **`rustc` scans `target/debug/deps` with `getdents64`
while linking**, and with millions of entries the scan takes seconds per unit, while
24 parallel `rustc` processes serialize on the btrfs directory inode lock
(`btrfs_inode_lock`). Measured in this repo on 2026-12-26: `deps/` had **2.89 M entries**
(2.75 M stale `.dwo`, 87 k `.rcgu.o`), `target/` was 54 GB, and relinking after touching
`crates/acid-app/src/lib.rs` took **55 s** (2 min 43 s user, 3 min 03 s sys). After the
prune: 6 k entries, 19 GB, **18.7 s** (sys 59 s).

## When to run it

Check the cheap signal first:

```bash
ls -U rust/target/debug/deps | wc -l   # healthy: a few thousand. > 100k = prune now
du -sh rust/target
```

Rules of thumb:

- before/after a long round of agent work in `rust/` (every relink adds ~6 k `.dwo` names);
- whenever a warm `touch rust/crates/acid-app/src/lib.rs && time cargo test --workspace --no-run`
  is much slower than ~20 s (it was documented as 7–8 s when the suite was smaller);
- when `rustc` / `ld` processes look slow in `ps` — confirm with
  `cat /proc/<rustc-pid>/task/*/wchan`; `__x64_sys_getdents64` or `btrfs_inode_lock` means this.

It is **not** the cause of a slow test *run* phase: the gates use `cargo nextest run
--workspace` (2588 tests, whose wall time is ~8 s apart from one test), and the ~3 min 22 s
run is the single test `acid-app::no_alloc the_audio_path_never_allocates` at ~194 s.

## Prune

One writer only: no other `cargo` may be running. The script asks Cargo which artifacts
are live by running `cargo test --workspace --no-run --message-format=json` and
`cargo build --workspace --message-format=json` (so both test harnesses and the dev
`takka-acid` binary count as live), scans those artifacts for the `.dwo` names they
reference, and deletes everything else in `target/debug/deps` (plus old incremental dirs).

```bash
cd rust
python3 ../.agents/skills/prune-cargo-target/scripts/prune_target.py --dry-run
python3 ../.agents/skills/prune-cargo-target/scripts/prune_target.py
```

What it keeps and what it removes:

| Kept | Removed |
| --- | --- |
| every file Cargo reports as a live `compiler-artifact` (tests *and* dev build) | stale `-<hash>` executables, rlibs, rmeta |
| every `.dwo` on disk whose name is referenced by a live artifact | unreferenced `.dwo` (the bulk) |
| all `.d` dep-info files | orphan `.rcgu.o` |
| | `deps/rustc*` temp dirs left by killed builds |
| | `incremental/*` dirs older than `--incremental-days` (default 2) |

Safety notes:

- It never deletes a `.dwo` that is on disk and referenced by a live artifact, and it
  never deletes a live artifact. `.dwo` names a live artifact mentions that are already
  absent stay absent (usually an older per-build disambiguator); the next compile of that
  crate regenerates its own. Backtraces/breakpoints for the current binaries therefore
  stay exactly as good as they were before the prune, not better.
- `--incremental-days` (default 2) deletes old `incremental/<crate>-<hash>` caches,
  including those of up-to-date dependencies that have not been recompiled recently;
  the only cost is a recompile of such a crate if it next changes. Pass
  `--incremental-days 0` to keep them all.
- It honours `CARGO_TARGET_DIR` (and `--target-dir`); `--skip-cargo --live-files FILE`
  reuses a previous artifact list.
- Deletion runs in-process and managed 2.89 M files in ~61 s; doing it with `find -delete`
  or a per-file `rm` loop is several times slower.

Tests for the keep/delete rules and the `.dwo` name matcher:

```bash
python3 ../.agents/skills/prune-cargo-target/scripts/test_prune_target.py
```

## Verify

```bash
cd rust
ls -U target/debug/deps | wc -l     # should be back to a few thousand
touch crates/acid-app/src/lib.rs
time cargo test --workspace --no-run
cargo test --workspace
```

## Do not

- Do not `cargo clean` just for this — it deletes the warm cache (all 155 test links
  rebuild from scratch) and takes just as long to delete the old tree.
- Do not delete anything by hand except via the script; the live-artifact list is what
  makes the deletion safe.
- Do not run two `cargo` commands at once in this workspace (they serialise on the target
  directory and both appear to hang).
