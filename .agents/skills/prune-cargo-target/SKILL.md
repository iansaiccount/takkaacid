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
  binary, rlib and rmeta are left too — each test binary is ~136 MB;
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

It is **not** the cause of a slow test *run* phase (`cargo test` running 155 test binaries
serially); that is the size of the suite (97 → 155 test binaries since 2026-12-13) and
needs `cargo nextest` to parallelise.

## Prune

One writer only: no other `cargo` may be running. The script runs
`cargo test --workspace --no-run --message-format=json` to ask Cargo which artifacts are
currently live, scans those artifacts for the `.dwo` names they reference, and deletes
everything else in `target/debug/deps` (plus old incremental dirs).

```bash
cd rust
python3 ../.agents/skills/prune-cargo-target/scripts/prune_target.py            # dry-run first if you like
python3 ../.agents/skills/prune-cargo-target/scripts/prune_target.py --dry-run
```

What it keeps and what it removes:

| Kept | Removed |
| --- | --- |
| every file Cargo reports as a live `compiler-artifact` | stale `-<hash>` executables, rlibs, rmeta |
| every `.dwo` whose name appears inside a live artifact | unreferenced `.dwo` (the bulk) |
| all `.d` dep-info files | orphan `.rcgu.o` |
| | `deps/rustc*` temp dirs left by killed builds |
| | `incremental/*` dirs older than `--incremental-days` (default 2) |

It is safe: builds keep working, and the live binaries keep their split debug info
(backtraces/breakpoints still resolve). Deleting an orphaned `.dwo` costs nothing; a
recompiled crate regenerates its own. Deletion runs in-process and managed 2.89 M files
in ~61 s; doing it with `find -delete` or a per-file `rm` loop is several times slower.

Options: `--dry-run`, `--incremental-days N` (0 keeps all incremental dirs),
`--skip-cargo` (reuse `--live-files`), `--target-dir`.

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
