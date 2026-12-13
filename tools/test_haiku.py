"""Conferência offline de alterações no Haiku sem exigir outro checkout."""
from contextlib import redirect_stdout
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import compare_descriptors

from haiku import git, report


class Report(unittest.TestCase):
    def test_changed_descriptors_are_never_compiled(self):
        class ChangedSource(bytes):
            def decode(self):
                raise AssertionError("Fonte não validada chegou à extração de C++")

        data = ChangedSource(b"changed")
        with patch("compare_descriptors.subprocess.check_output", return_value=data), \
                patch("compare_descriptors.subprocess.run") as run:
            with self.assertRaisesRegex(SystemExit, "descriptors.cpp mudou"):
                compare_descriptors.compare("unused")
            run.assert_not_called()

    def test_different_revisions_and_new_source(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            git(root, "init", "-q")

            def commit(path):
                (root / path).write_text("change")
                git(root, "add", "-A")
                git(root, "-c", "user.name=Test", "-c", "user.email=test@localhost",
                    "commit", "-q", "-m", "test")
                return git(root, "rev-parse", "HEAD")

            (root / "boot").mkdir()
            (root / "boot/a").touch()
            old = commit("boot/b")
            new = commit("boot/a")
            (root / "boot/b").unlink()
            commit("boot/c")
            port = dict(local=["code.rs"], tests=["check.rs"], delta="delta")
            data = dict(baseline=old, watch=["boot/"], ports={
                "A": dict(port, revision=old, source=["boot/a"]),
                "B": dict(port, revision=new, source=["boot/b"]),
                "C": dict(port, revision=new, source=["boot/a"]),
            })
            output = io.StringIO()
            with redirect_stdout(output):
                report(root, "HEAD", data)
            result = output.getvalue()
            self.assertIn("M\tboot/a", result)
            self.assertIn("D\tboot/b", result)
            self.assertIn("Sem mapeamento A\tboot/c", result)
            self.assertIn(f"C  {new[:12]}  0 arquivo", result)


if __name__ == "__main__":
    unittest.main()
