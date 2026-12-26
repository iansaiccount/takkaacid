#!/usr/bin/env python3
"""Prune orphaned build clutter from a Cargo target directory.

Asks Cargo which artifacts are live (`cargo test --workspace --no-run` and
`cargo build --workspace`, both with `--message-format=json`), scans those
artifacts for the split-DWARF `.dwo` names they reference, then removes from
target/debug/deps everything else: stale hashed executables/rlibs/rmeta,
unreferenced `.dwo` sidecars, orphaned `.rcgu.o` objects and `rustc*` temp
dirs.  Also prunes old incremental dirs (off when `--incremental-days 0`).

Safe for the build: live artifacts and every `.dwo` on disk that they reference
are kept.  `.dwo` names a live artifact mentions that are no longer on disk
(usually an older per-build disambiguator) are left missing; the next compile
regenerates its own.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time

DWO_REF = re.compile(rb"(?<![A-Za-z0-9_.-])[A-Za-z0-9_]+-[0-9a-f]{16}\.[A-Za-z0-9_.-]+?\.rcgu\.dwo")

CARGO_LIVE_COMMANDS = (
    ["cargo", "test", "--workspace", "--no-run", "--message-format=json"],
    ["cargo", "build", "--workspace", "--message-format=json"],
)


def remove_tree(path):
    try:
        shutil.rmtree(path)
    except OSError as e:
        print(f"  warning: cannot remove {path}: {e}", file=sys.stderr)


def tree_files(path):
    try:
        for root, _dirs, files in os.walk(path):
            for fn in files:
                yield os.path.join(root, fn)
    except OSError as e:
        print(f"  warning: cannot walk {path}: {e}", file=sys.stderr)


def tree_size(path):
    size = 0
    for p in tree_files(path):
        try:
            size += os.path.getsize(p)
        except OSError as e:
            print(f"  warning: {e}", file=sys.stderr)
    return size


def _cargo_artifacts(workspace, cmd):
    print("asking cargo for live artifacts:", " ".join(cmd), flush=True)
    p = subprocess.run(cmd, cwd=workspace, capture_output=True)
    if p.returncode != 0:
        sys.stderr.write(p.stderr.decode(errors="replace")[-4000:])
        raise SystemExit(f"cargo failed ({' '.join(cmd)}); nothing deleted")
    files = set()
    for line in p.stdout.decode(errors="replace").splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            j = json.loads(line)
        except json.JSONDecodeError:
            continue
        if j.get("reason") == "compiler-artifact":
            for f in j.get("filenames") or []:
                files.add(os.path.realpath(f))
    return files


def live_from_cargo(workspace):
    files = set()
    for cmd in CARGO_LIVE_COMMANDS:
        files |= _cargo_artifacts(workspace, cmd)
    return files


def live_dwo_refs(live_files):
    refs = set()
    for path in live_files:
        try:
            with open(path, "rb") as f:
                data = f.read()
        except OSError as e:
            print(f"  warning: cannot scan {path}: {e}", file=sys.stderr)
            continue
        for m in DWO_REF.findall(data):
            refs.add(m.decode())
    return refs


def prune_deps(deps, live_files, live_dwo, dry_run):
    t0 = time.time()
    try:
        entries = list(os.scandir(deps))
    except OSError as e:
        raise SystemExit(f"cannot scan {deps}: {e}") from e
    print(
        f"scanned {len(entries)} entries in {deps} in {time.time() - t0:.1f}s",
        flush=True,
    )

    keep_names = {os.path.basename(p) for p in live_files}
    keep_names |= live_dwo

    delete_files = []
    delete_dirs = []
    kept = 0
    for e in entries:
        if e.is_dir(follow_symlinks=False):
            if e.name.startswith("rustc"):
                delete_dirs.append(e.path)
            else:
                kept += 1
            continue
        if not e.is_file(follow_symlinks=False):
            continue
        if e.name.endswith(".d"):
            kept += 1
            continue
        if os.path.realpath(e.path) in live_files or e.name in keep_names:
            kept += 1
            continue
        delete_files.append(e.path)

    dir_files = []
    for d in delete_dirs:
        dir_files.extend(tree_files(d))

    total_files = len(delete_files) + len(dir_files)
    total_bytes = 0
    for p in delete_files + dir_files:
        try:
            total_bytes += os.lstat(p).st_size
        except OSError as e:
            print(f"  warning: {e}", file=sys.stderr)
    print(
        f"keep {kept} files; delete {total_files} files "
        f"({total_bytes / 1073741824:.1f} GiB) + {len(delete_dirs)} rustc temp dirs",
        flush=True,
    )
    if dry_run:
        return

    t0 = time.time()
    for n, p in enumerate(delete_files, 1):
        try:
            os.unlink(p)
        except OSError as e:
            print(f"  warning: {e}", file=sys.stderr)
        if n % 200000 == 0:
            print(f"  unlinked {n}/{total_files} ({time.time() - t0:.0f}s)", flush=True)
    for p in dir_files:
        try:
            os.unlink(p)
        except OSError as e:
            print(f"  warning: {e}", file=sys.stderr)
    for d in delete_dirs:
        remove_tree(d)
    print(f"deleted {total_files} files in {time.time() - t0:.1f}s", flush=True)


def prune_incremental(incremental, days, dry_run):
    if not incremental or not os.path.isdir(incremental) or days <= 0:
        return
    cutoff = time.time() - days * 86400
    freed = 0
    removed = 0
    try:
        entries = list(os.scandir(incremental))
    except OSError as e:
        print(f"  warning: cannot scan {incremental}: {e}", file=sys.stderr)
        return
    for e in entries:
        try:
            if not (e.is_dir(follow_symlinks=False) and e.stat().st_mtime < cutoff):
                continue
        except OSError as e:
            print(f"  warning: {e}", file=sys.stderr)
            continue
        freed += tree_size(e.path)
        removed += 1
        if not dry_run:
            remove_tree(e.path)
    verb = "would remove" if dry_run else "removed"
    print(
        f"incremental: {verb} {removed} dirs older than {days}d "
        f"({freed / 1073741824:.1f} GiB)"
    )


def resolve_target(workspace, target_dir):
    if target_dir:
        return os.path.abspath(target_dir)
    env = os.environ.get("CARGO_TARGET_DIR")
    if env:
        return os.path.abspath(os.path.join(workspace, env))
    return os.path.join(workspace, "target")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--workspace", default=".", help="cargo workspace dir (default: cwd)")
    ap.add_argument("--target-dir", default="", help="target dir (default: CARGO_TARGET_DIR or <workspace>/target)")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--incremental-days", type=int, default=2)
    ap.add_argument(
        "--skip-cargo", action="store_true", help="use --live-files instead of running cargo"
    )
    ap.add_argument("--live-files", default="", help="file with one live artifact path per line")
    args = ap.parse_args()

    workspace = os.path.abspath(args.workspace)
    target = resolve_target(workspace, args.target_dir)
    deps = os.path.join(target, "debug", "deps")
    incremental = os.path.join(target, "debug", "incremental")

    if args.skip_cargo or args.live_files:
        if not args.live_files:
            raise SystemExit("--skip-cargo needs --live-files")
        try:
            with open(args.live_files) as f:
                live_files = {
                    os.path.realpath(line.strip()) for line in f if line.strip()
                }
        except OSError as e:
            raise SystemExit(f"cannot read --live-files: {e}") from e
    else:
        live_files = live_from_cargo(workspace)

    if not live_files:
        raise SystemExit("no live artifacts found; refusing to delete anything")
    if not os.path.isdir(deps):
        raise SystemExit(f"no deps dir at {deps}")

    print(f"{len(live_files)} live artifacts", flush=True)
    live_dwo = live_dwo_refs(live_files)
    print(f"{len(live_dwo)} referenced .dwo names", flush=True)

    prune_deps(deps, live_files, live_dwo, args.dry_run)
    prune_incremental(incremental, args.incremental_days, args.dry_run)


if __name__ == "__main__":
    main()
