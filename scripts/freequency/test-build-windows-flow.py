#!/usr/bin/env python3
"""Isolated shell orchestration tests; do not compile Rust or generate a real installer."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("build-windows.sh")
NAME = "FREEQUENCY-0.6.0-setup.exe"


class WindowsFlow(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.root = base / "repo"
        self.root.mkdir()
        self.scripts = self.root / "scripts/freequency"
        self.scripts.mkdir(parents=True)
        shutil.copyfile(SCRIPT, self.scripts / SCRIPT.name)
        (self.root / ".gitignore").write_text("/dist/\n")
        (self.root / "tracked.txt").write_text("original")
        for name in ("validate-source", "validate-stage-030", "validate-release-060"):
            (self.scripts / f"{name}.py").write_text(
                f'import os\nwith open(os.environ["FLOW_LOG"], "a") as f: f.write("{name}\\n")\n'
            )
        (self.scripts / "test-release-windows.sh").write_text(
            'echo regressions >> "$FLOW_LOG"\n'
            'if [[ "${FAIL_GATE:-}" == 1 ]]; then exit 17; fi\n'
            'if [[ "${MUTATE:-}" == 1 ]]; then echo changed > tracked.txt; fi\n'
        )
        (self.scripts / "audit-windows-dependencies.sh").write_text('echo audit >> "$FLOW_LOG"\n')
        self.git("init", "-q")
        self.git("add", ".")
        self.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "fixture")
        self.log = base / "events"
        self.log.touch()
        self.bin = base / "bin"
        self.bin.mkdir()
        self.env = {**os.environ, "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
                    "FLOW_LOG": str(self.log), "MSYSTEM": "UCRT64"}
        for name in ("cargo", "rustc", "ninja", "pkg-config", "msgfmt"):
            self.stub(name, 'exit 0\n')
        self.stub("cygpath", 'printf "%s\\n" "$2"\n')
        self.stub("cmake", '''
if [[ "$1" == --preset ]]; then
  echo configure >> "$FLOW_LOG"
  [[ "$*" == *"-DRUFIN_ARTIFACT_DIR:PATH=$RUFIN_ARTIFACT_ROOT"* ]] || exit 21
else
  echo package >> "$FLOW_LOG"
  if [[ "${NO_OUTPUT:-}" != 1 ]]; then
    printf 'fixture-new' > "$RUFIN_ARTIFACT_ROOT/FREEQUENCY-0.6.0-setup.exe"
  fi
fi
''')
        self.dist = self.root / "dist"
        self.dist.mkdir()
        self.installer = self.dist / NAME
        self.installer.write_bytes(b"fixture-old")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    def stub(self, name, body):
        path = self.bin / name
        path.write_text("#!/usr/bin/env bash\nset -euo pipefail\n" + body)
        path.chmod(0o755)

    def run_flow(self, *args, **env):
        return subprocess.run(["bash", str(self.scripts / SCRIPT.name), *args],
                              cwd=self.root, env={**self.env, **env}, capture_output=True, text=True)

    def test_verified_success(self):
        result = self.run_flow("--verify")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text().splitlines(), [
            "validate-source", "validate-stage-030", "validate-release-060",
            "regressions", "audit", "configure", "package",
        ])
        self.assertEqual(self.installer.read_bytes(), b"fixture-new")
        digest = hashlib.sha256(b"fixture-new").hexdigest()
        self.assertEqual((self.dist / (NAME + ".sha256")).read_text(), f"{digest}  {NAME}\n")
        self.assertEqual(list(self.dist.glob(".build-*")), [])

    def test_failed_regression_stops_before_packaging(self):
        result = self.run_flow("--verify", FAIL_GATE="1")
        self.assertEqual(result.returncode, 17)
        self.assertNotIn("configure", self.log.read_text())
        self.assertEqual(self.installer.read_bytes(), b"fixture-old")

    def test_changed_source_stops_before_packaging(self):
        result = self.run_flow("--verify", MUTATE="1")
        self.assertEqual(result.returncode, 5)
        self.assertNotIn("configure", self.log.read_text())
        self.assertEqual(self.installer.read_bytes(), b"fixture-old")

    def test_existing_installer_does_not_count_as_new_output(self):
        result = self.run_flow(NO_OUTPUT="1")
        self.assertEqual(result.returncode, 4)
        self.assertEqual(self.installer.read_bytes(), b"fixture-old")
        self.assertEqual(list(self.dist.glob(".build-*")), [])

    def test_dirty_checkout_blocks_verified_build(self):
        (self.root / "tracked.txt").write_text("modified")
        result = self.run_flow("--verify")
        self.assertEqual(result.returncode, 5)
        self.assertEqual(self.log.read_text(), "")
        self.assertEqual(self.installer.read_bytes(), b"fixture-old")


if __name__ == "__main__":
    unittest.main()
