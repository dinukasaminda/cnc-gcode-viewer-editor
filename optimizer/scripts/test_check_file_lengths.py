"""Exercise the file-size policy against real temporary Git working trees."""

from pathlib import Path
import subprocess
import tempfile
import unittest

from check_file_lengths import check_repository


class FileLengthTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.git("init", "--quiet")

    def git(self, *args):
        subprocess.run(
            ["git", *args], cwd=self.root, check=True, stdout=subprocess.PIPE
        )

    def write(self, name, content):
        (self.root / name).write_bytes(content)

    def test_exact_limit_and_unterminated_last_line(self):
        self.write("limit.rs", b"// line\r\n" * 800)
        self.write("unterminated.md", b"line\n" * 799 + b"last")
        self.assertEqual(check_repository(self.root), [])
        self.write("unterminated.md", b"line\n" * 800 + b"last")
        self.assertEqual(
            check_repository(self.root),
            ["unterminated.md: 801 lines (maximum 800)"],
        )

    def test_tracked_and_untracked_files_are_both_checked(self):
        self.write("tracked.rs", b"\n" * 801)
        self.git("add", "tracked.rs")
        self.write("new document.md", b"\n" * 802)
        self.assertEqual(
            check_repository(self.root),
            [
                "new document.md: 802 lines (maximum 800)",
                "tracked.rs: 801 lines (maximum 800)",
            ],
        )

    def test_ignored_outputs_do_not_hide_tracked_violations(self):
        self.write("tracked.rs", b"\n" * 801)
        self.git("add", "tracked.rs")
        self.write(".gitignore", b"*.rs\n")
        self.write("generated.rs", b"\n" * 900)
        self.assertEqual(
            check_repository(self.root),
            ["tracked.rs: 801 lines (maximum 800)"],
        )

    def test_lockfile_and_binary_assets_are_exempt(self):
        self.write("Cargo.lock", b"\n" * 900)
        self.write("image.png", b"\x89PNG\r\n\x00" + b"\n" * 900)
        self.write("empty.rs", b"")
        self.assertEqual(check_repository(self.root), [])

    def test_only_recorded_vendored_packages_are_exempt(self):
        (self.root / "third_party/pkg/src").mkdir(parents=True)
        self.write("third_party/pkg/src/big.py", b"\n" * 900)
        self.assertEqual(
            check_repository(self.root),
            ["third_party/pkg/src/big.py: 900 lines (maximum 800)"],
        )
        self.write("third_party/pkg/VENDORED.md", b"\n" * 801)
        self.assertEqual(
            check_repository(self.root),
            ["third_party/pkg/VENDORED.md: 801 lines (maximum 800)"],
        )
        self.write("third_party/pkg/VENDORED.md", b"Upstream: example\n")
        self.assertEqual(check_repository(self.root), [])

    def test_deleted_tracked_file_is_not_a_violation(self):
        self.write("removed.rs", b"\n" * 801)
        self.git("add", "removed.rs")
        (self.root / "removed.rs").unlink()
        self.assertEqual(check_repository(self.root), [])


if __name__ == "__main__":
    unittest.main()
