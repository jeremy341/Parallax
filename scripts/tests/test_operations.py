import copy
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]


def module(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / (name + ".py"))
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


load = module("load")
cost = module("cost")
database = module("database")
footprint = module("footprint")


class CostTests(unittest.TestCase):
    def setUp(self):
        self.spec = json.loads((ROOT / "docs/cost-input.example.json").read_text())

    def test_unknown_prices_cannot_claim_a_budget_pass(self):
        report = cost.calculate(self.spec)
        self.assertIsNone(report["within_budget"])
        self.assertIsNone(report["total_usd"])
        self.assertFalse(report["capacity_validated"])
        self.assertGreater(report["provisioned_gb"], report["retained_data_gb"])

    def test_retention_backups_egress_and_buffer_all_count(self):
        self.spec["prices"].update({key: 1 for key in cost.PRICE_FIELDS})
        report = cost.calculate(self.spec)
        self.assertGreater(report["items_usd"]["backups"], 0)
        self.assertEqual(report["items_usd"]["egress"], 50)
        self.assertAlmostEqual(report["total_usd"], sum(v for k, v in report["items_usd"].items() if k != "cost_headroom") * 1.2)
        self.assertFalse(report["capacity_validated"])
        before = report["provisioned_gb"]
        self.spec["workload"]["replay_context_days"] = 0
        self.assertLess(cost.calculate(self.spec)["provisioned_gb"], before)

    def test_invalid_values_fail_closed(self):
        for value in (-1, float("nan"), float("inf"), True):
            bad = copy.deepcopy(self.spec)
            bad["workload"]["logged_hours_per_month"] = value
            with self.assertRaises(ValueError):
                cost.calculate(bad)


class WorkloadTests(unittest.TestCase):
    def test_no_remote_or_credentialed_target_by_default(self):
        for url in ("https://example.com", "http://user:secret@localhost", "http://localhost/api", "file:///tmp/secret"):
            with self.assertRaises(ValueError):
                load.base_origin(url)
        self.assertEqual(load.base_origin("http://127.0.0.1:1234/"), "http://127.0.0.1:1234")

    def test_boundaries_and_env_headers(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "workload.json"
            def write(request):
                path.write_text(json.dumps({"schema_version": 1, "sessions": [{"id": "one", "requests": [request]}]}))
            write({"path": "/api", "headers": {"Authorization": {"env": "PARALLAX_TEST_TOKEN", "prefix": "Bearer "}}})
            with patch.dict(os.environ, {"PARALLAX_TEST_TOKEN": "private-test-value"}):
                sessions, _, count = load.prepare_workload(path)
            self.assertEqual(count, 1)
            self.assertEqual(sessions[0][1][0]["headers"]["Authorization"], "Bearer private-test-value")
            for request in ({"path": "//evil.example"}, {"path": "/api", "repeat": 10001}, {"path": "/api", "body_file": "../outside.json"}):
                write(request)
                with self.assertRaises(ValueError):
                    load.prepare_workload(path)

    def test_serial_order_failure_stop_and_no_redirect_follow(self):
        seen = []
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                seen.append(self.path)
                if self.path == "/redirect":
                    self.send_response(302)
                    self.send_header("Location", "/secret")
                else:
                    self.send_response(200)
                self.end_headers()
                self.wfile.write(b'{"accepted": 3}')
            def log_message(self, *args):
                pass
        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        def request(path):
            return {"name": "read", "path": path, "method": "GET", "headers": {}, "body": None, "repeat": 1, "interval": 0, "expected": [200]}
        try:
            report, rows = load.run(f"http://127.0.0.1:{server.server_port}", [("one", [request("/first"), request("/redirect"), request("/after")])], rate=1000)
            self.assertEqual(seen, ["/first", "/redirect"])
            self.assertEqual(report["errors"], 1)
            self.assertEqual(report["accepted_events"], 3)
            self.assertEqual(report["completed_sessions"], 0)
            self.assertNotIn("headers", json.dumps(rows))
        finally:
            server.shutdown()
            server.server_close()


class RecoveryAndDeploymentTests(unittest.TestCase):
    def test_database_uri_credentials_are_decoded_without_command_arguments(self):
        with patch.dict(os.environ, {"PARALLAX_TEST_URI": "postgres://tester:p%40ss@127.0.0.1:55432/test_db?sslmode=require"}):
            env = database.environment("PARALLAX_TEST_URI")
        self.assertEqual(env["PGDATABASE"], "test_db")
        self.assertEqual(env["PGPASSWORD"], "p@ss")
        self.assertEqual(env["PGSSLMODE"], "require")

    def test_backup_checksum_checked_before_restore(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "db.dump"
            path.write_bytes(b"original")
            path.with_suffix(".dump.json").write_text(json.dumps({"schema_version": 1, "sha256": database.digest(path), "bytes": 8}))
            path.write_bytes(b"tampered")
            with patch.object(database.subprocess, "run") as run:
                with self.assertRaises(ValueError):
                    database.validate_backup(path)
                run.assert_not_called()

    @unittest.skipIf(os.name == "nt", "production entrypoint is a Linux container shell script")
    def test_production_image_rejects_mock_and_plain_http(self):
        base = {**os.environ, "DATABASE_URL": "unused", "HCA_CLIENT_ID": "test", "HCA_CLIENT_SECRET": "test"}
        for values in ({"PARALLAX_AUTH": "mock", "PUBLIC_URL": "https://tracker.example"},
                       {"PARALLAX_AUTH": "hca", "PUBLIC_URL": "http://localhost"},
                       {"PARALLAX_AUTH": "hca", "PUBLIC_URL": "https://tracker.example", "PARALLAX_ALLOW_MOCK_AUTH": "1"}):
            result = subprocess.run(["sh", str(ROOT / "deploy/entrypoint.sh")], env={**base, **values}, capture_output=True)
            self.assertEqual(result.returncode, 64)
            self.assertNotIn(b"unused", result.stderr)

    def test_cpu_time_parser_handles_days_and_fractional_seconds(self):
        self.assertEqual(footprint.cpu_seconds("01:02.50"), 62.5)
        self.assertEqual(footprint.cpu_seconds("2-01:02:03"), 176523)


if __name__ == "__main__":
    unittest.main()
