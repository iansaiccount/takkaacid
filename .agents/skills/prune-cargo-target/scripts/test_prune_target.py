#!/usr/bin/env python3
"""Tests for prune_target.py (run: python3 test_prune_target.py)."""
import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "prune_target.py")

spec = importlib.util.spec_from_file_location("prune_target", SCRIPT)
assert spec is not None and spec.loader is not None
prune_target = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prune_target)

OLD_DWO = "dep-0123456789abcdef.dep.fedcba9876543210-cgu.0.rcgu.dwo"
NEW_DWO = "acid_app-fa13396855b1ed89.6yaiat1u0vsqxnf2bdv8qmhqz.0iojgjb.rcgu.dwo"


class DwoRefRegexTest(unittest.TestCase):
    def test_matches_both_naming_schemes(self):
        data = f"/deps/{OLD_DWO}\0/deps/{OLD_DWO}\0/tmp/{NEW_DWO}\0".encode()
        refs = {m.decode() for m in prune_target.DWO_REF.findall(data)}
        self.assertEqual(refs, {OLD_DWO, NEW_DWO})

    def test_ignores_non_dwo(self):
        self.assertEqual(prune_target.DWO_REF.findall(b"foo-0123456789abcdef.o"), [])


class PruneTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = self.tmp.name
        self.deps = os.path.join(root, "target", "debug", "deps")
        self.incremental = os.path.join(root, "target", "debug", "incremental")
        os.makedirs(self.deps)
        os.makedirs(self.incremental)

        def touch(name, data=b""):
            p = os.path.join(self.deps, name)
            with open(p, "wb") as f:
                f.write(data)
            return p

        # live test binary referencing OLD_DWO and NEW_DWO
        self.live = touch(
            "my_test-aaaaaaaaaaaaaaaa",
            f"junk {OLD_DWO} and {NEW_DWO} junk".encode(),
        )
        self.dwo_old = touch(OLD_DWO, b"debug old")
        self.dwo_new = touch(NEW_DWO, b"debug new")
        self.dwo_orphan = touch("deadbeef-0123456789abcdef.d.x.rcgu.dwo", b"orphan")
        self.rcgu_o = touch("my_test-aaaaaaaaaaaaaaaa.abc.0.rcgu.o", b"o")
        self.stale_exe = touch("old_test-bbbbbbbbbbbbbbbb", b"stale")
        self.depinfo = touch("my_test-aaaaaaaaaaaaaaaa.d", b"d")
        self.rustc_tmp = os.path.join(self.deps, "rustcAbCdEf")
        os.makedirs(self.rustc_tmp)
        with open(os.path.join(self.rustc_tmp, "junk"), "wb") as f:
            f.write(b"x")

        self.live_list = os.path.join(root, "live.txt")
        with open(self.live_list, "w") as f:
            f.write(self.live + "\n")

    def tearDown(self):
        self.tmp.cleanup()

    def run_script(self, *extra):
        cmd = [
            sys.executable,
            SCRIPT,
            "--workspace",
            self.tmp.name,
            "--skip-cargo",
            "--live-files",
            self.live_list,
            "--incremental-days",
            "0",
            *extra,
        ]
        return subprocess.run(cmd, capture_output=True, text=True)

    def test_dry_run_deletes_nothing(self):
        p = self.run_script("--dry-run")
        self.assertEqual(p.returncode, 0, p.stderr)
        for path in (self.dwo_old, self.dwo_new, self.dwo_orphan, self.rcgu_o,
                     self.stale_exe, self.depinfo, self.live):
            self.assertTrue(os.path.exists(path), path)

    def test_prune_keeps_live_and_referenced_and_removes_rest(self):
        p = self.run_script()
        self.assertEqual(p.returncode, 0, p.stderr)
        for path in (self.live, self.dwo_old, self.dwo_new, self.depinfo):
            self.assertTrue(os.path.exists(path), path)
        for path in (self.dwo_orphan, self.rcgu_o, self.stale_exe):
            self.assertFalse(os.path.exists(path), path)
        self.assertFalse(os.path.exists(self.rustc_tmp))

    def test_incremental_pruning_respects_days(self):
        old = os.path.join(self.incremental, "dep-0123456789abcdef")
        os.makedirs(old)
        with open(os.path.join(old, "f"), "wb") as f:
            f.write(b"x")
        os.utime(old, (1, 1))  # epoch: very old
        p = self.run_script("--incremental-days", "1")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertFalse(os.path.exists(old))

    def test_incremental_kept_when_disabled(self):
        old = os.path.join(self.incremental, "dep-0123456789abcdef")
        os.makedirs(old)
        os.utime(old, (1, 1))
        p = self.run_script("--incremental-days", "0")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(os.path.exists(old))

    def test_refuses_without_live_artifacts(self):
        open(self.live_list, "w").close()
        p = self.run_script()
        self.assertNotEqual(p.returncode, 0)
        self.assertTrue(os.path.exists(self.dwo_orphan))


if __name__ == "__main__":
    unittest.main()
