from pathlib import Path
import unittest


class ReleaseWorkflowTest(unittest.TestCase):
    def test_artifacts_are_downloaded_into_the_shell_working_directory(self):
        repo = Path(__file__).resolve().parents[3]
        workflow = (repo / ".github/workflows/release.yml").read_text()
        self.assertIn("working-directory: tracker", workflow)
        publish = workflow.split("\n  publish:\n", 1)[1]
        for folder in ("release-artifact", "extension-dist"):
            self.assertRegex(publish, rf"(?m)^\s+path: tracker/{folder}$")
        self.assertIn('tar -xzf "release-artifact/parallax-dist-$VERSION.tar.gz"', publish)
        self.assertIn('extension-dist/*.zip', publish)

    def test_only_the_protected_job_reads_the_signing_secrets(self):
        repo = Path(__file__).resolve().parents[3]
        workflow = (repo / ".github/workflows/release.yml").read_text()
        package = workflow.split("\n  package:\n", 1)[1].split("\n  extensions:\n", 1)[0]
        self.assertIn("environment: ${{ needs.version.outputs.dry == 'false' && 'release' || 'release-dry-run' }}", package)
        self.assertNotIn("rust-cache", package)
        for other in (repo / ".github/workflows").glob("*.yml"):
            text = other.read_text()
            if other.name == "release.yml":
                text = text.replace(package, "")
            self.assertNotRegex(text, r"secrets\.PARALLAX_(P256_)?SIGNING_KEY", other.name)


if __name__ == "__main__":
    unittest.main()
