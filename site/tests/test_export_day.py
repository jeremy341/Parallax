import builtins
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "export-day.py"
SPEC = importlib.util.spec_from_file_location("export_day", SCRIPT)
export_day = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(export_day)


class ExportDayTests(unittest.TestCase):
    def test_export_records_the_rule_used_for_counted_totals(self):
        date = "2026-11-25"
        spans = [{"start": 0, "end": 10, "project": "sample", "class": "typing"}]
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "day.json"
            log_dir = Path(temp) / "logs"
            log_dir.mkdir()
            real_open = builtins.open

            def open_output(path, *args, **kwargs):
                candidate = Path(path)
                if candidate.name == "day.json" and "src" in candidate.parts:
                    return real_open(output, *args, **kwargs)
                return real_open(path, *args, **kwargs)

            with patch.object(export_day.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(spans))) as run:
                with patch("builtins.open", side_effect=open_output):
                    export_day.main(date, str(log_dir), "parallax")

            self.assertEqual(run.call_args.args[0], [
                "parallax", "report", "--date", date, "--rule", "v8", "--json", "--spans",
            ])
            self.assertEqual(json.loads(output.read_text(encoding="utf-8"))["rule"], "v8")

    def test_export_reports_a_clear_error_when_no_time_was_counted(self):
        with tempfile.TemporaryDirectory() as temp:
            with patch.object(export_day.subprocess, "run", return_value=SimpleNamespace(stdout="[]")):
                with self.assertRaisesRegex(SystemExit, "(?i)no counted spans"):
                    export_day.main("2026-11-25", temp, "parallax")

    def test_exact_half_hour_does_not_create_an_empty_trailing_bin(self):
        self.assertEqual(len(export_day.views([], 0, 1800)["bins"]), 1)
        self.assertEqual(len(export_day.views([], 0, 1800.5)["bins"]), 2)


if __name__ == "__main__":
    unittest.main()
