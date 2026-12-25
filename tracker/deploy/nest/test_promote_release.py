import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import promote_release as p


class PromoteTest(unittest.TestCase):
    def test_accepts_only_official_complete_stable_asset(self):
        tag = "v0.1.21"
        name = "parallax-dist-0.1.21.tar.gz"
        url = f"https://github.com/{p.REPO}/releases/download/{tag}/{name}"
        release = {"draft": False, "prerelease": False, "tag_name": tag,
                   "assets": [{"name": name, "browser_download_url": url, "state": "uploaded"}]}
        self.assertEqual(p.candidate(release), ("0.1.21", url))
        for overrides in ({"prerelease": True}, {"draft": True}, {"assets": []}, {"tag_name": "v0.1.21-rc1"}):
            with self.subTest(overrides=overrides), self.assertRaises(ValueError):
                p.candidate(dict(release, **overrides))

    def test_rejects_archive_entries_outside_the_release_layout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("../manifest.json", "windows-x86_64/../../LATEST", "/manifest.json"):
                with self.subTest(name=name):
                    with tarfile.open(root / "test.tar.gz", "w:gz") as tar:
                        entry = tarfile.TarInfo(name)
                        entry.size = 3
                        tar.addfile(entry, io.BytesIO(b"bad"))
                    with self.assertRaises(ValueError):
                        p.extract(root / "test.tar.gz", root)
            self.assertFalse((root / "LATEST").exists())

    def test_accepts_the_installer_signature_and_nothing_else_beside_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, accepted in (("manifest.json.p256.sig", True), ("manifest.json.other.sig", False)):
                with self.subTest(name=name):
                    archive = root / f"{name}.tar.gz"
                    with tarfile.open(archive, "w:gz") as tar:
                        entry = tarfile.TarInfo(f"./{name}")
                        entry.size = 3
                        tar.addfile(entry, io.BytesIO(b"sig"))
                    stage = root / f"stage-{name}"
                    stage.mkdir()
                    if accepted:
                        p.extract(archive, stage)
                        self.assertEqual((stage / name).read_bytes(), b"sig")
                    else:
                        with self.assertRaises(ValueError):
                            p.extract(archive, stage)

    def test_rejects_archives_with_too_many_entries(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archive = root / "many-files.tar.gz"
            with tarfile.open(archive, "w:gz") as tar:
                for index in range(5):
                    entry = tarfile.TarInfo(f"linux-aarch64/file-{index:04}.bin")
                    tar.addfile(entry, io.BytesIO())
            stage = root / "stage"
            stage.mkdir()
            with patch.object(p, "MAX_ARCHIVE_ENTRIES", 4):
                with self.assertRaisesRegex(ValueError, "too many archive entries"):
                    p.extract(archive, stage)

    def test_trusts_no_downgrades(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "LATEST").write_text("0.1.21\n")
            with patch.object(p, "response") as response:
                p.promote("0.1.20", "unused", root=root)
                response.assert_not_called()

    def test_public_failure_never_changes_pointer(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "LATEST").write_text("0.1.19\n")
            with (patch.object(p, "response", return_value=io.BytesIO(b"bundle")),
                  patch.object(p, "extract"), patch.object(p, "validate", return_value={}),
                  patch.object(p, "verify_windows", side_effect=ValueError("not reachable")),
                  patch.object(p, "write_pointer") as pointer):
                with self.assertRaises(ValueError):
                    p.promote("0.1.21", "unused", root=root)
                pointer.assert_not_called()
            self.assertEqual((root / "LATEST").read_text().strip(), "0.1.19")

    def test_public_status_failure_rolls_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "LATEST").write_text("0.1.19\n")
            with (patch.object(p, "response", return_value=io.BytesIO(b"bundle")),
                  patch.object(p, "extract"), patch.object(p, "validate", return_value={}),
                  patch.object(p, "verify_windows"), patch.object(p, "read_small", return_value={"version": "0.1.19"}),
                  patch.object(p, "write_pointer") as pointer):
                with self.assertRaises(ValueError):
                    p.promote("0.1.21", "unused", root=root)
                self.assertEqual([call.args[1] for call in pointer.call_args_list], ["0.1.21", "0.1.19"])


if __name__ == "__main__":
    unittest.main()
