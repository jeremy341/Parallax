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


if __name__ == "__main__":
    unittest.main()
