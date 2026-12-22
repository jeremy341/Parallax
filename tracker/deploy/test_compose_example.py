from pathlib import Path
import re
import unittest


class ComposeExampleTest(unittest.TestCase):
    root = Path(__file__).resolve().parents[1]

    def test_container_example_does_not_enable_loopback_only_mock_auth(self):
        env = (self.root / "deploy/.env.example").read_text(encoding="utf-8")
        dockerfile = (self.root / "Dockerfile").read_text(encoding="utf-8")
        readme = (self.root / "README.md").read_text(encoding="utf-8")
        self.assertRegex(dockerfile, r"(?m)^ENV BIND=0\.0\.0\.0:8787$")
        self.assertRegex(env, r"(?m)^PARALLAX_AUTH=hca$")
        self.assertIn("The Compose example uses Hack Club Auth", readme)
        self.assertIn("Docker bridge networking", readme)


if __name__ == "__main__":
    unittest.main()
