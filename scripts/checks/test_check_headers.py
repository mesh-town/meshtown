"""Tests of check_headers.py: each case builds a small tree in a temporary directory and runs the checker on it."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECKER = Path(__file__).resolve().parent / "check_headers.py"
PAGE = "core/web_gui/ui/vue/src"


class HeadersTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        self.addCleanup(self._tmp.cleanup)
        self.write("core/lib.rs", "//! Core.\n")

    def write(self, rel: str, text: str):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def run_checker(self):
        proc = subprocess.run([sys.executable, str(CHECKER), str(self.root)], capture_output=True, text=True)
        return proc.returncode, proc.stdout

    def test_clean_tree_exits_zero(self):
        self.write("core/a/mod.rs", "//! - `b` — does b.\n\nmod b;\n")
        self.write("core/a/b.rs", "//! B.\n")
        self.assertEqual(self.run_checker(), (0, ""))

    def test_module_missing_from_header_is_a(self):
        self.write("core/a/mod.rs", "//! - `b` — does b.\n\nmod b;\nmod c;\n")
        code, out = self.run_checker()
        self.assertEqual(code, 1)
        self.assertIn("core/a/mod.rs:1: A:", out)
        self.assertIn("c", out.split("A:")[1])

    def test_group_covers_prefixed_modules(self):
        self.write("core/a/mod.rs", "//! - `kinds_*` — kinds.\n\nmod kinds_a;\nmod kinds_b;\n")
        self.assertEqual(self.run_checker(), (0, ""))

    def test_cfg_test_module_is_not_needed(self):
        self.write("core/a/mod.rs", "//! A.\n\n#[cfg(test)]\nmod helper;\n#[cfg(test)]\nmod a_tests;\n")
        self.assertEqual(self.run_checker(), (0, ""))

    def test_false_address_is_b(self):
        self.write("core/a/x.rs", "//! See `main.rs` and `nothing/here.rs`.\n")
        code, out = self.run_checker()
        self.assertEqual(code, 1)
        self.assertIn("core/a/x.rs:1: B:", out)
        self.assertEqual(out.count(": B:"), 2)

    def test_name_found_in_module_folder_and_parents(self):
        self.write("core/a/x.rs", "//! See `y.rs`, `z.rs` and `lib.rs`.\n")
        self.write("core/a/x/y.rs", "//! Y.\n")
        self.write("core/z.rs", "//! Z.\n")
        self.assertEqual(self.run_checker(), (0, ""))

    def test_path_tail_found_anywhere_in_core(self):
        self.write("core/a/x.rs", "//! See `deep/leaf.rs`.\n")
        self.write("core/q/deep/leaf.rs", "//! Leaf.\n")
        self.assertEqual(self.run_checker(), (0, ""))

    def test_page_file_without_header_is_c(self):
        self.write(f"{PAGE}/a.ts", "export const a = 1\n")
        self.write(f"{PAGE}/b.ts", "// B.\nexport const b = 1\n")
        code, out = self.run_checker()
        self.assertEqual(code, 1)
        self.assertIn(f"{PAGE}/a.ts:1: C:", out)
        self.assertNotIn("b.ts", out)

    def test_js_instead_of_ts_is_b(self):
        self.write(f"{PAGE}/a.ts", "// Calls `b.js`.\n")
        self.write(f"{PAGE}/b.ts", "// B.\n")
        code, out = self.run_checker()
        self.assertEqual(code, 1)
        self.assertIn(f"{PAGE}/a.ts:1: B:", out)

    def test_missing_core_cannot_check(self):
        empty = tempfile.TemporaryDirectory()
        self.addCleanup(empty.cleanup)
        proc = subprocess.run([sys.executable, str(CHECKER), empty.name], capture_output=True, text=True)
        self.assertEqual(proc.returncode, 2)


if __name__ == "__main__":
    unittest.main()
