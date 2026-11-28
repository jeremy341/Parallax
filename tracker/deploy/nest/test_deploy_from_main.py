import io
import stat
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import deploy_from_main as deploy

HEAD = "a" * 40


def bundle(extra=(), head=HEAD):
    header = bytearray(20)
    header[:6] = b"\x7fELF\x02\x01"
    header[18:20] = b"\x3e\x00"
    memory = io.BytesIO()
    with zipfile.ZipFile(memory, "w") as archive:
        archive.writestr("commit", head + "\n")
        archive.writestr("parallax-server", header)
        for page in deploy.REQUIRED:
            archive.writestr(page, "<html>OK</html>")
        for name, content in extra:
            archive.writestr(name, content)
    return memory.getvalue()


class BundleTest(unittest.TestCase):
    def test_valid_archive(self):
        with tempfile.TemporaryDirectory() as tmp:
            deploy.unpack(bundle(), Path(tmp), HEAD)
            self.assertTrue((Path(tmp) / deploy.REQUIRED[1]).is_file())

    def test_site_path_escape(self):
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(deploy.DeployError):
            deploy.unpack(bundle([("site/../../outside", "bad")]), Path(tmp), HEAD)

    def test_zip_symlink(self):
        entry = zipfile.ZipInfo("site/bad")
        entry.create_system = 3
        entry.external_attr = stat.S_IFLNK << 16
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(deploy.DeployError):
            deploy.unpack(bundle([(entry, "nowhere")]), Path(tmp), HEAD)

    def test_incorrect_commit(self):
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(deploy.DeployError):
            deploy.unpack(bundle(head="0" * 40), Path(tmp), HEAD)

    def test_selects_only_current_successful_main_workflow(self):
        good = {"id": 12, "head_sha": HEAD, "head_branch": "main", "event": "push",
                "conclusion": "success", "head_repository": {"full_name": deploy.REPO}}
        old = {**good, "id": 11, "head_sha": "0" * 40}
        item = {"id": 25, "digest": "sha256:" + "f" * 64,
                "name": f"parallax-nest-{HEAD}", "expired": False}
        with patch.object(deploy, "api", side_effect=[
            {"workflow_runs": [old, good]}, {"artifacts": [item]},
        ]) as api:
            self.assertEqual(deploy.select_artifact("token", HEAD), item)
            self.assertIn("/actions/runs/12/artifacts?", api.call_args.args[0])

    def test_storage_request_has_no_bearer_token(self):
        with patch.object(deploy, "api", return_value="https://storage.example/artifact") as api:
            with patch.object(deploy, "fetch", return_value=b"wrong bytes") as fetch:
                with self.assertRaisesRegex(deploy.DeployError, "digest"):
                    deploy.download({"id": 1, "digest": "sha256:" + "a" * 64}, "private")
                self.assertTrue(api.call_args.kwargs["redirect"])
                self.assertIsNone(fetch.call_args.args[0].get_header("Authorization"))

    def test_launch_entry_rolls_back_on_failed_health(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            launcher = path / "launcher"
            launcher.write_bytes(b"old")
            staging = path / "staging"
            staging.mkdir()
            candidate = path / "candidate"
            candidate.mkdir()
            (candidate / "parallax-server").write_bytes(b"new")
            with patch.object(deploy, "LAUNCHER", launcher):
                with patch.object(deploy, "service", return_value=True):
                    with patch.object(deploy, "healthy", side_effect=[False, True]):
                        with self.assertRaisesRegex(deploy.DeployError, "previous launcher restored"):
                            deploy.promote(staging, candidate)
            self.assertFalse(launcher.is_symlink())
            self.assertEqual(launcher.read_bytes(), b"old")
