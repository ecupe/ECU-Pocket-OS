"""Tests for scripts/export_to_usb.py safety logic (no real drive needed).

Run:  python -m unittest discover -s scripts/tests
"""
import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("export_to_usb", HERE.parent / "export_to_usb.py")
ex = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ex)


def make_link(link: Path, target: Path) -> bool:
    """Create a junction (Windows, no admin) or symlink. Returns False if unsupported."""
    if os.name == "nt":
        r = subprocess.run(["cmd", "/C", "mklink", "/J", str(link), str(target)], capture_output=True)
        return r.returncode == 0
    os.symlink(target, link)
    return True


class ExportSafety(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.src = self.tmp / "src"
        (self.src / "web").mkdir(parents=True)
        (self.src / "data").mkdir()
        (self.src / "web" / "index.html").write_text("new")
        (self.src / "data" / "README.txt").write_text("readme")
        self.dest = self.tmp / "drive" / "ECU"
        self.dest.mkdir(parents=True)
        self.victim = self.tmp / "victim"
        self.victim.mkdir()
        (self.victim / "precious.txt").write_text("keep me")
        ex.SRC = self.src

    def tearDown(self):
        # remove links first so rmtree never follows them
        for p in sorted(self.tmp.rglob("*"), key=lambda p: -len(p.parts)):
            if ex.is_link(p):
                os.rmdir(p) if os.name == "nt" else p.unlink()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_fresh_copy_plan(self):
        copies, stale = ex.plan(self.dest)
        self.assertEqual(len(copies), 2)
        self.assertEqual(stale, [])

    def test_existing_user_data_is_never_touched_case_insensitive(self):
        (self.dest / "Data").mkdir()
        (self.dest / "Data" / "config.toml").write_text("mine")
        (self.dest / "Data" / "README.txt").write_text("old readme")
        copies, stale = ex.plan(self.dest)
        rels = [d.relative_to(self.dest).as_posix().casefold() for _, d in copies]
        self.assertNotIn("data/readme.txt", rels)
        self.assertFalse(any(p.relative_to(self.dest).parts[0].casefold() == "data" for p in stale))

    def test_nested_junction_is_refused(self):
        if not make_link(self.dest / "web", self.victim):
            self.skipTest("cannot create links here")
        with self.assertRaises(ex.Refused):
            ex.plan(self.dest)
        self.assertEqual((self.victim / "precious.txt").read_text(), "keep me")

    def test_safe_dest_path_rejects_link_component(self):
        if not make_link(self.dest / "web", self.victim):
            self.skipTest("cannot create links here")
        with self.assertRaises(ex.Refused):
            ex.safe_dest_path(self.dest.resolve(), Path("web/index.html"))

    def test_safe_dest_path_rejects_traversal(self):
        with self.assertRaises(ex.Refused):
            ex.safe_dest_path(self.dest.resolve(), Path("../escape.txt"))

    def test_stale_detection(self):
        (self.dest / "old.txt").write_text("x")
        _, stale = ex.plan(self.dest)
        self.assertEqual([p.name for p in stale], ["old.txt"])

    @unittest.skipUnless(os.name == "nt", "Windows drive checks")
    def test_system_drive_refused(self):
        with self.assertRaises(ex.Refused):
            ex.check_target(Path(os.environ.get("SystemDrive", "C:") + "\\"))


if __name__ == "__main__":
    unittest.main()
