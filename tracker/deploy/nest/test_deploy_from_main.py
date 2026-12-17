import io
import re
import stat
import tempfile
import unittest
import zipfile
from contextlib import nullcontext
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
        with patch.object(deploy, "api", return_value="https://pipelines.actions.githubusercontent.com/artifact") as api:
            with patch.object(deploy, "fetch", return_value=b"wrong bytes") as fetch:
                with self.assertRaisesRegex(deploy.DeployError, "digest"):
                    deploy.download({"id": 1, "digest": "sha256:" + "a" * 64}, "private")
                self.assertTrue(api.call_args.kwargs["redirect"])
                self.assertIsNone(fetch.call_args.args[0].get_header("Authorization"))

    def test_storage_host_must_be_allowlisted(self):
        with patch.object(deploy, "api", return_value="https://evil.example/artifact"):
            with self.assertRaisesRegex(deploy.DeployError, "allowlist"):
                deploy.download({"id": 1, "digest": "sha256:" + "a" * 64}, "token")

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
            symlink = nullcontext()
            if deploy.os.name == "nt":
                # The production helper runs on Linux; Windows runners may not have symlink privilege.
                def copy_target(path, target, target_is_directory=False):
                    path.write_bytes(Path(target).read_bytes())

                symlink = patch.object(Path, "symlink_to", new=copy_target)
            with patch.object(deploy, "LAUNCHER", launcher), symlink:
                with patch.object(deploy, "service", return_value=True):
                    with patch.object(deploy, "healthy", side_effect=[False, True]):
                        with self.assertRaisesRegex(deploy.DeployError, "previous launcher restored"):
                            deploy.promote(staging, candidate)
            self.assertFalse(launcher.is_symlink())
            self.assertEqual(launcher.read_bytes(), b"old")


class RetentionTest(unittest.TestCase):
    def make_release(self, versions, sha):
        path = versions / sha
        path.mkdir()
        deploy.unpack(bundle(head=sha), path, sha)
        return path

    def test_verified_promotion_prunes_only_inactive_managed_release_bundles(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            versions = root / "deploy"
            versions.mkdir()
            staging = versions / ".deploy-test"
            staging.mkdir()
            old = self.make_release(versions, "b" * 40)
            current = self.make_release(versions, HEAD)
            obsolete = self.make_release(versions, "c" * 40)
            mounted = self.make_release(versions, "d" * 40)
            running = self.make_release(versions, "e" * 40)
            incomplete = versions / ("f" * 40)
            incomplete.mkdir()
            (incomplete / "commit").write_bytes(b"not managed")
            marker = versions / ".failed-other"
            marker.touch()
            fallback = root / "manual-deploy"
            fallback.mkdir()
            outside = fallback / "untouched"
            outside.touch()
            link = versions / ("1" * 40)
            link.symlink_to(fallback, target_is_directory=True)
            downloads = root / "downloads"
            downloads.mkdir()
            (downloads / "LATEST").write_text("1.2.3", encoding="ascii")
            launcher = root / "parallax-server"
            launcher.symlink_to(Path("deploy") / old.name / "parallax-server")
            with patch.object(deploy, "VERSIONS", versions), patch.object(deploy, "LAUNCHER", launcher):
                with patch.object(deploy, "service", return_value=True), patch.object(deploy, "healthy", return_value=True):
                    with patch.object(deploy, "release_pins", return_value={mounted / "site", running / "parallax-server"}):
                        deploy.promote(staging, current)
            self.assertFalse(obsolete.exists())
            self.assertEqual(launcher.resolve(), current / "parallax-server")
            for path in (old, current, mounted, running, incomplete, marker, outside, downloads / "LATEST"):
                self.assertTrue(path.exists(), path)
            self.assertTrue(link.is_symlink())

    def test_failed_promotion_never_prunes_a_managed_bundle(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            versions = root / "deploy"
            versions.mkdir()
            staging = versions / ".deploy-test"
            staging.mkdir()
            old = self.make_release(versions, "b" * 40)
            candidate = self.make_release(versions, HEAD)
            obsolete = self.make_release(versions, "c" * 40)
            launcher = root / "parallax-server"
            launcher.symlink_to(old / "parallax-server")
            with patch.object(deploy, "VERSIONS", versions), patch.object(deploy, "LAUNCHER", launcher):
                with patch.object(deploy, "service", return_value=True), patch.object(deploy, "healthy", side_effect=[False, True]):
                    with self.assertRaisesRegex(deploy.DeployError, "previous launcher restored"):
                        deploy.promote(staging, candidate)
            self.assertEqual(launcher.resolve(), old / "parallax-server")
            for path in (old, candidate, obsolete):
                self.assertTrue(path.exists(), path)

    def test_retention_io_error_does_not_restore_the_previous_launcher(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            versions = root / "deploy"
            versions.mkdir()
            staging = versions / ".deploy-test"
            staging.mkdir()
            candidate = self.make_release(versions, HEAD)
            old = self.make_release(versions, "b" * 40)
            launcher = root / "parallax-server"
            launcher.symlink_to(old / "parallax-server")
            with patch.object(deploy, "VERSIONS", versions), patch.object(deploy, "LAUNCHER", launcher):
                with patch.object(deploy, "service", return_value=True) as service, patch.object(deploy, "healthy", return_value=True):
                    with patch.object(deploy, "release_pins", side_effect=OSError):
                        deploy.promote(staging, candidate)
            service.assert_called_once_with("restart")
            self.assertEqual(launcher.resolve(), candidate / "parallax-server")

    def test_promotion_with_legacy_launcher_defers_pruning_without_managed_rollback(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            versions = root / "deploy"
            versions.mkdir()
            staging = versions / ".deploy-test"
            staging.mkdir()
            candidate = self.make_release(versions, HEAD)
            older = self.make_release(versions, "c" * 40)
            launcher = root / "parallax-server"
            launcher.write_bytes(b"legacy")
            with patch.object(deploy, "VERSIONS", versions), patch.object(deploy, "LAUNCHER", launcher):
                with patch.object(deploy, "service", return_value=True), patch.object(deploy, "healthy", return_value=True):
                    deploy.promote(staging, candidate)
            self.assertEqual(launcher.resolve(), candidate / "parallax-server")
            self.assertTrue(older.exists())


class WorkflowSecurityTest(unittest.TestCase):
    root = Path(__file__).resolve().parents[3]

    def read(self, rel):
        return (self.root / rel).read_text(encoding="utf-8")

    def test_release_signing_secret_not_in_version_job(self):
        text = self.read(".github/workflows/release.yml")
        version_block = text.split("jobs:")[1].split("\n  linux:")[0]
        self.assertNotIn("secrets.PARALLAX_SIGNING_KEY", version_block)
        self.assertNotIn("SIGNING_SECRET", version_block)

    def test_release_publish_verifies_and_no_clobber(self):
        text = self.read(".github/workflows/release.yml")
        publish = text.split("\n  publish:")[1]
        self.assertIn("parallax-release verify", publish)
        self.assertNotIn("--clobber", publish)

    def workflow_actions(self, text):
        return re.findall(r"^\s*(?:-\s+)?uses:\s*([^\s#]+)", text, re.MULTILINE)

    def workflow_paths(self):
        for directory in (".github/workflows", "tracker/.github/workflows"):
            paths = sorted((self.root / directory).glob("*.y*ml"))
            self.assertTrue(paths, directory)
            yield from paths

    def test_external_workflow_actions_use_full_commit_shas(self):
        for path in self.workflow_paths():
            actions = self.workflow_actions(self.read(path))
            self.assertTrue(actions, path)
            for action in actions:
                if not action.startswith("./"):
                    self.assertRegex(action, r"^[^@]+@[0-9a-f]{40}$", path)

    def test_all_checkouts_persist_credentials_false(self):
        for path in self.workflow_paths():
            text = self.read(path)
            count = sum(
                action.startswith("actions/checkout@")
                for action in self.workflow_actions(text)
            )
            self.assertGreater(count, 0, path)
            self.assertEqual(text.count("persist-credentials: false"), count, path)

    def test_tracking_pr_filters_and_fmt_check(self):
        text = self.read(".github/workflows/tracking-pr.yml")
        self.assertIn(".github/workflows/**", text)
        self.assertRegex(text, r"(?m)^\s+run: cargo fmt --all(?: -- --check)?$")

    def test_nest_build_and_dockerfile_require_release_pubkey(self):
        nest = self.read(".github/workflows/nest-build.yml")
        self.assertIn("PARALLAX_RELEASE_PUBKEY:?PARALLAX_RELEASE_PUBKEY is required", nest)
        self.assertIn('grep -aF "$PARALLAX_RELEASE_PUBKEY" "$bundle/parallax-server"', nest)
        docker = self.read("tracker/Dockerfile")
        self.assertIn("PARALLAX_RELEASE_PUBKEY is required", docker)
        self.assertIn('grep -aF "$PARALLAX_RELEASE_PUBKEY"', docker)
