"""Launcher and package checks.

Run:  python -m unittest discover -s scripts/tests
"""
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LAUNCHERS = ROOT / "scripts" / "launchers"


class LauncherFiles(unittest.TestCase):
    def test_unix_launchers_have_shebang_and_lf(self):
        for name in ("ecu.sh", "ECU.command"):
            data = (LAUNCHERS / name).read_bytes()
            self.assertTrue(data.startswith(b"#!/bin/sh\n"), name)
            self.assertNotIn(b"\r", data, f"{name} must use LF line endings")

    @unittest.skipUnless(shutil.which("sh"), "needs a POSIX sh")
    def test_unix_launchers_parse(self):
        for name in ("ecu.sh", "ECU.command"):
            r = subprocess.run(["sh", "-n", str(LAUNCHERS / name)], capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, f"{name}: {r.stderr}")

    def test_cmd_launcher_rules(self):
        text = (LAUNCHERS / "ECU.cmd").read_text(encoding="utf-8")
        # Folder names may contain ( ) or &: no parenthesised blocks at all.
        for line in text.splitlines():
            if line.strip().lower().startswith("if "):
                self.assertNotIn("(", line, f"parenthesised block: {line}")
        self.assertIn('"%~dp0."', text, "working dir must not end in a backslash before a quote")
        self.assertIn("if defined WT_SESSION goto inline", text, "no nested Windows Terminal windows")
        self.assertIn("ECU_NO_WT", text, "opt-out must exist")
        self.assertIn("exit /b %ERRORLEVEL%", text, "exit codes must pass through")


class PackageContents(unittest.TestCase):
    """Builds a package from a dummy binary and inspects the zip."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp())
        dummy = cls.tmp / "ecu"
        dummy.write_bytes(b"#!/bin/sh\necho dummy\n")
        r = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "package.py"), "--bin", f"linux-x86_64={dummy}"],
            capture_output=True, text=True, cwd=ROOT,
        )
        if r.returncode != 0:
            raise RuntimeError(r.stdout + r.stderr)
        import tomllib

        version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        cls.zip_path = ROOT / "dist" / f"ecu-pocket-os-v{version}.zip"

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def entry(self, name):
        with zipfile.ZipFile(self.zip_path) as z:
            return z.getinfo(name), z.read(name)

    def test_launchers_present_with_exec_bits(self):
        for name in ("ECU/ecu.sh", "ECU/ECU.command", "ECU/bin/linux-x86_64/ecu"):
            info, _ = self.entry(name)
            mode = info.external_attr >> 16
            self.assertTrue(mode & stat.S_IXUSR, f"{name} lost its exec bit (mode {oct(mode)})")

    def test_line_endings(self):
        _, cmd = self.entry("ECU/ECU.cmd")
        self.assertIn(b"\r\n", cmd)
        self.assertNotIn(b"\n", cmd.replace(b"\r\n", b""), "ECU.cmd must be CRLF throughout")
        _, command = self.entry("ECU/ECU.command")
        self.assertNotIn(b"\r", command)

    def test_start_here_explains_every_launcher(self):
        _, text = self.entry("ECU/START-HERE.txt")
        for needle in (b"ECU.cmd", b"ECU.command", b"ecu.sh", b"web/index.html"):
            self.assertIn(needle, text)

    def test_checksums_cover_launchers(self):
        _, sums = self.entry("ECU/SHA256SUMS.txt")
        for name in (b"ECU.cmd", b"ECU.command", b"ecu.sh"):
            self.assertRegex(sums, rb"[0-9a-f]{64}  " + name + rb"\n")


if __name__ == "__main__":
    unittest.main()
