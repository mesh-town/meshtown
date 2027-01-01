"""Tests of check_sums.py: the downloaded files must match the sums of the build."""

import hashlib
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check_sums.py")
HOW = ("shasum -a 256 assets-dist/SHA256SUMS", "job dist-release, step Checksums", "Do not compute it from a downloaded file")


class CheckSums(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        (self.folder / "a.tar.gz").write_text("first")
        (self.folder / "b.zip").write_text("second")
        self.number = self.write_sums(f"{sum_of('first')}  a.tar.gz\n{sum_of('second')} *b.zip\n")

    def write_sums(self, text):
        (self.folder / "SHA256SUMS").write_text(text)
        return sum_of(text)

    def assert_refused(self, number, reason):
        done = run(self.folder, number)
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn(reason, done.stderr)

    def test_both_forms_of_a_line_pass(self):
        done = run(self.folder, self.number)
        self.assertEqual((done.returncode, done.stderr), (0, ""))

    def test_empty_sum_is_refused(self):
        for number in ("", self.number + "\n", self.number.upper(), self.number[:-1]):
            with self.subTest(number=number):
                self.assert_refused(number, "64 lowercase hex digits")
                for way in HOW:
                    self.assert_refused(number, way)

    def test_another_sum_is_refused(self):
        self.assert_refused(sum_of("other"), "SHA256SUMS is not the file of this build")
        for way in HOW:
            self.assert_refused(sum_of("other"), way)

    def test_missing_sums_file_is_refused(self):
        (self.folder / "SHA256SUMS").unlink()
        self.assert_refused(self.number, "there is no SHA256SUMS")

    def test_file_outside_the_sums_is_refused(self):
        (self.folder / "c.tar.gz").write_text("third")
        self.assert_refused(self.number, "c.tar.gz is not in SHA256SUMS")

    def test_file_with_changed_bytes_is_refused(self):
        (self.folder / "b.zip").write_text("changed")
        self.assert_refused(self.number, "b.zip does not match")

    def test_listed_file_that_was_not_downloaded_is_fine(self):
        (self.folder / "b.zip").unlink()
        self.assertEqual(run(self.folder, self.number).returncode, 0)

    def test_link_or_folder_is_refused(self):
        entry = self.folder / "b.zip"
        entry.rename(self.folder / "c")
        entry.symlink_to("c")
        self.assert_refused(self.number, "b.zip is not a plain file")
        entry.unlink()
        (self.folder / "c").unlink()
        entry.mkdir()
        self.assert_refused(self.number, "b.zip is not a plain file")

    def test_malformed_line_is_refused(self):
        good = f"{sum_of('first')}  a.tar.gz\n"
        for line in ("", "text", f"{sum_of('second')} b.zip", f"{sum_of('second')[:-1]}  b.zip"):
            with self.subTest(line=line):
                self.assert_refused(self.write_sums(good + line + "\n"), "malformed line")

    def test_wrong_number_of_arguments_is_refused(self):
        for args in ((self.folder,), (self.folder, self.number, "more")):
            with self.subTest(count=len(args)):
                done = run(*args)
                self.assertEqual(done.returncode, 2)
                self.assertIn("usage:", done.stderr)


def sum_of(text):
    return hashlib.sha256(text.encode()).hexdigest()


def run(*args):
    return subprocess.run([sys.executable, str(SCRIPT), *map(str, args)], capture_output=True, text=True)


if __name__ == "__main__":
    unittest.main()
