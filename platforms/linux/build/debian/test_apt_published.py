"""update() checks what is already published against its signature before it writes anything."""

import os
import shutil
import unittest
from pathlib import Path

import apt_repo
from apt_repo import RepoError
from apt_support import NOW, POOL, build_debs, keys, published, remove_keys, setup
from test_support import HAS_GPG

REFUSAL = "do not publish again; find out who changed the repository"
PACKAGE = "meshtown_0.3.1_amd64.deb"


def tearDownModule():
    remove_keys()


def tree(root: Path) -> dict:
    """Every entry under root with its content; links are not followed."""
    out = {}
    for folder, dirs, files in os.walk(root):
        for name in dirs + files:
            path = Path(folder) / name
            if path.is_symlink():
                out[str(path)] = ("link", os.readlink(path))
            else:
                out[str(path)] = ("file", path.read_bytes()) if path.is_file() else ("folder",)
    return out


@unittest.skipUnless(HAS_GPG, "gpg, gpgv and gpgconf are required")
class Published(unittest.TestCase):
    def setUp(self):
        self.env = published(self)
        self.secret, self.public = keys("a")
        build_debs(self, self.env.incoming, {"amd64": ["0.3.2"], "arm64": ["0.3.2"]})

    def update(self, secret=None, public=None):
        apt_repo.update(self.env.repo, self.env.incoming, 4, secret or self.secret,
                        pubkey=public or self.public, now=NOW + 60)

    def assert_refused(self, named, **how):
        before = tree(self.env.repo)
        with self.assertRaises(RepoError) as caught:
            self.update(**how)
        self.assertIn(named, str(caught.exception))
        self.assertIn(REFUSAL, str(caught.exception))
        self.assertEqual(tree(self.env.repo), before)

    def test_pool_file_not_listed_in_the_signed_release_is_refused(self):
        build_debs(self, self.env.pool, {"amd64": ["0.3.9"]})
        self.assert_refused("meshtown_0.3.9_amd64.deb")

    def test_any_other_file_in_the_pool_is_refused(self):
        (self.env.repo / "pool" / "notes.txt").write_text("not a package\n")
        self.assert_refused("pool/notes.txt")

    def test_pool_file_with_changed_bytes_is_refused(self):
        build_debs(self, self.env.pool, {"amd64": ["0.3.1"]}, payload=b"other content")
        self.assert_refused(PACKAGE)

    def test_changed_packages_index_is_refused(self):
        build_debs(self, self.env.pool, {"amd64": ["0.3.1"]}, payload=b"other content")
        index = self.env.repo / "dists/stable/main/binary-amd64/Packages"
        index.write_bytes(apt_repo.packages_index([self.env.pool / PACKAGE]))
        self.assert_refused("main/binary-amd64/Packages")

    def test_missing_packages_index_is_refused(self):
        (self.env.repo / "dists/stable/main/binary-arm64/Packages").unlink()
        self.assert_refused("main/binary-arm64/Packages")

    def test_release_signed_by_another_key_is_refused(self):
        secret, public = keys("b")
        self.assert_refused("InRelease", secret=secret, public=public)

    def test_changed_release_with_a_signed_file_as_its_signature_is_refused(self):
        stable = self.env.repo / "dists/stable"
        signed = (stable / "InRelease").read_bytes()
        build_debs(self, self.env.pool, {"amd64": ["0.3.1"]}, payload=b"other content")
        apt_repo.write_dists(self.env.repo, apt_repo.pool_by_arch(self.env.repo), NOW)
        (stable / "InRelease").write_bytes(signed)
        (stable / "Release.gpg").write_bytes(signed)
        self.assert_refused("Release.gpg")

    def test_pool_without_a_signed_release_is_refused(self):
        shutil.rmtree(self.env.repo / "dists")
        self.assert_refused("dists/stable")

    def test_dists_without_stable_is_refused(self):
        shutil.rmtree(self.env.repo / "dists")
        shutil.rmtree(self.env.repo / "pool")
        (self.env.repo / "dists" / "other").mkdir(parents=True)
        self.assert_refused("dists/stable")

    def test_linked_pool_folder_is_refused(self):
        outside = self.env.tmp / "outside"
        self.env.pool.rename(outside)
        self.env.pool.symlink_to(outside, target_is_directory=True)
        self.assert_refused(POOL)

    def test_linked_direct_download_is_refused(self):
        link = self.env.repo / "meshtown_amd64.deb"
        link.unlink()
        link.symlink_to(self.env.pool / PACKAGE)
        self.assert_refused("meshtown_amd64.deb")

    def test_linked_repository_folder_is_refused(self):
        outside = self.env.tmp / "outside"
        self.env.repo.rename(outside)
        self.env.repo.symlink_to(outside, target_is_directory=True)
        self.assert_refused("symbolic link: repo")

    def test_the_same_packages_again_pass(self):
        self.update()
        listed = sorted(p.name for p in self.env.pool.iterdir())
        self.update()
        self.assertEqual(sorted(p.name for p in self.env.pool.iterdir()), listed)

    def test_key_change_in_three_releases_passes(self):
        secret, public = keys("b")
        both = self.env.tmp / "both.gpg"
        both.write_bytes(self.public.read_bytes() + public.read_bytes())
        self.update(public=both)
        self.update(secret=secret, public=both)
        self.update(secret=secret, public=public)
        self.assertEqual((self.env.repo / "meshtown.gpg").read_bytes(), public.read_bytes())

    def test_release_signed_by_the_previous_key_passes_with_both_keys(self):
        secret, public = keys("b")
        both = self.env.tmp / "both.gpg"
        both.write_bytes(self.public.read_bytes() + public.read_bytes())
        self.update(secret=secret, public=both)
        self.assertTrue((self.env.pool / "meshtown_0.3.2_amd64.deb").is_file())


@unittest.skipUnless(HAS_GPG, "gpg, gpgv and gpgconf are required")
class FirstPublication(unittest.TestCase):
    def test_first_publication_needs_no_old_release(self):
        env = setup(self)
        build_debs(self, env.incoming, {"amd64": ["0.3.1"], "arm64": ["0.3.1"]})
        secret, public = keys("a")
        apt_repo.update(env.repo, env.incoming, 4, secret, pubkey=public, now=NOW)
        self.assertTrue((env.repo / "dists" / "stable" / "InRelease").is_file())


if __name__ == "__main__":
    unittest.main()
