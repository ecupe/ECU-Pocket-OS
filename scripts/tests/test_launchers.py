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
        for name in ("ecu.sh", "ECU.command", "shell/env.sh"):
            data = (LAUNCHERS / name).read_bytes()
            self.assertTrue(data.startswith(b"#!/bin/sh\n"), name)
            self.assertNotIn(b"\r", data, f"{name} must use LF line endings")

    @unittest.skipUnless(shutil.which("sh"), "needs a POSIX sh")
    def test_unix_launchers_parse(self):
        for name in ("ecu.sh", "ECU.command", "shell/env.sh"):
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

    def test_windows_terminal_argument_order(self):
        """wt.exe only accepts window options (-w, --size) before the new-tab
        subcommand; after it, it shows an 'argument was not expected' dialog
        (the v1.0.0 bug)."""
        text = (LAUNCHERS / "ECU.cmd").read_text(encoding="utf-8")
        line = next(l for l in text.splitlines() if l.startswith("set WT_ARGS="))
        args = line.split("=", 1)[1]
        self.assertIn(" new-tab ", args, "use an explicit new-tab subcommand")
        head, tail = args.split(" new-tab ", 1)
        for window_opt in ("-w new", "--size"):
            self.assertIn(window_opt, head, f"{window_opt} must come before new-tab")
            self.assertNotIn(window_opt, tail)
        for tab_opt in ("--title", "--tabColor", "-d "):
            self.assertIn(tab_opt, tail, f"{tab_opt} belongs to new-tab")
            self.assertNotIn(tab_opt, head)
        # The new window runs the ECU shell, given relative to -d so that
        # folder names with spaces, ( ) or & never need quoting.
        self.assertTrue(tail.endswith('"%ECU_CMD%" /k shell\\ecu-shell.cmd'), tail)
        self.assertIn('set "ECU_CMD=%SystemRoot%\\System32\\cmd.exe"', text, "cmd.exe by absolute path")
        self.assertIn("setlocal DisableDelayedExpansion", text)

    def test_ecu_shell_rules(self):
        text = (LAUNCHERS / "shell" / "ecu-shell.cmd").read_text(encoding="utf-8")
        lines = [l.strip().lower() for l in text.splitlines()]
        self.assertNotIn("setlocal", lines, "settings must persist into the interactive prompt")
        for line in lines:
            if line.startswith("if "):
                self.assertNotIn("(", line, f"parenthesised block: {line}")
        # ECU's folder is appended, so system tools win over files on the drive,
        # and cmd never runs programs from the current folder.
        self.assertIn('set "path=%path%;%ecu_root%\\bin\\windows-%ecu_arch%"', lines)
        self.assertIn('set "nodefaultcurrentdirectoryinexepath=1"', lines)
        self.assertIn('if not defined ecu_shell_no_dashboard "%ecu_exe%" dashboard', lines)
        prompts = [l for l in lines if not l.startswith("rem") and " prompt " in f" {l}"]
        self.assertEqual(len(prompts), 2, "ECU prompt with colour (Windows Terminal) and without")
        self.assertTrue(all("ecu" in p for p in prompts), prompts)

    def test_mac_launcher_drops_into_a_shell(self):
        text = (LAUNCHERS / "ECU.command").read_text(encoding="utf-8")
        self.assertIn('. "$DIR/shell/env.sh"', text)
        self.assertIn('exec "${SHELL:-/bin/zsh}" -i', text)
        self.assertIn('"$ECU_BIN" dashboard', text, "ecu by absolute path")
        env = (LAUNCHERS / "shell" / "env.sh").read_text(encoding="utf-8")
        self.assertIn('PATH="$PATH:$_ecu_root/bin/', env, "appended, not prepended")


class PackageContents(unittest.TestCase):
    """Builds a package from a dummy binary and inspects the zip."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp())
        dummy = cls.tmp / "ecu"
        dummy.write_bytes(b"#!/bin/sh\necho dummy\n")
        # Build into a temporary folder: the test must never overwrite ./dist,
        # which may hold a real release being staged for a USB drive.
        cls.out = cls.tmp / "dist"
        r = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "package.py"), "--bin", f"linux-x86_64={dummy}",
             "--dist", str(cls.out)],
            capture_output=True, text=True, cwd=ROOT,
        )
        if r.returncode != 0:
            raise RuntimeError(r.stdout + r.stderr)
        import tomllib

        version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        cls.zip_path = cls.out / f"ecu-pocket-os-v{version}.zip"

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

    def test_shell_folder_is_packaged(self):
        _, shell_cmd = self.entry("ECU/shell/ecu-shell.cmd")
        self.assertNotIn(b"\n", shell_cmd.replace(b"\r\n", b""), "ecu-shell.cmd must be CRLF")
        _, env_sh = self.entry("ECU/shell/env.sh")
        self.assertNotIn(b"\r", env_sh, "env.sh must be LF")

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

    def test_repo_dist_is_untouched(self):
        self.assertNotEqual(self.out.resolve(), (ROOT / "dist").resolve())
        self.assertTrue(self.zip_path.is_file())

    def test_checksums_cover_launchers(self):
        _, sums = self.entry("ECU/SHA256SUMS.txt")
        for name in (b"ECU.cmd", b"ECU.command", b"ecu.sh"):
            self.assertRegex(sums, rb"[0-9a-f]{64}  " + name + rb"\n")


if __name__ == "__main__":
    unittest.main()
