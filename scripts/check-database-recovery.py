#!/usr/bin/env python3
"""Exercise dump/checksum/empty-target restore with two throwaway PostgreSQL databases."""
import argparse
import json
import os
from pathlib import Path
import secrets
import tempfile
import urllib.parse

import database


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=Path("artifacts/recovery-smoke.json"))
    args = parser.parse_args()
    test_url = os.environ.get("PARALLAX_TEST_DATABASE_URL")
    if not test_url:
        parser.error("PARALLAX_TEST_DATABASE_URL must identify a disposable test cluster")
    parsed = urllib.parse.urlsplit(test_url)
    if parsed.scheme not in ("postgres", "postgresql"):
        parser.error("use a PostgreSQL URI for the test database")
    admin = database.environment("PARALLAX_TEST_DATABASE_URL")
    tag = secrets.token_hex(6)
    names = ["ops_source_" + tag, "ops_restore_" + tag]
    made = []
    try:
        for name in names:
            database.query('CREATE DATABASE "' + name + '"', admin)
            made.append(name)
        urls = [urllib.parse.urlunsplit(parsed._replace(path="/" + name)) for name in names]
        os.environ["DATABASE_URL"], os.environ["PARALLAX_RESTORE_DATABASE_URL"] = urls
        source_env = database.environment("DATABASE_URL")
        database.query("CREATE TABLE recovery_fixture (id integer PRIMARY KEY, label text NOT NULL); INSERT INTO recovery_fixture VALUES (1, 'synthetic-one'), (2, 'synthetic-two')", source_env)
        with tempfile.TemporaryDirectory() as temporary:
            dump = Path(temporary) / "synthetic.dump"
            saved = database.backup(dump)
            restored = database.restore(dump)
            rows = database.query("SELECT string_agg(id::text || ':' || label, ',' ORDER BY id) FROM recovery_fixture", database.environment("PARALLAX_RESTORE_DATABASE_URL"))
            if rows != "1:synthetic-one,2:synthetic-two":
                raise RuntimeError("restored rows differ")
            try:
                database.restore(dump)
            except ValueError as error:
                if "empty" not in str(error):
                    raise
            else:
                raise RuntimeError("restore did not refuse an occupied database")
        report = {"synthetic": True, "round_trip_verified": True, "occupied_target_refused": True,
                  "backup": saved, "restore": restored,
                  "production_recovery_validated": False}
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2) + "\n")
        print("Synthetic PostgreSQL backup/restore and occupied-target refusal passed.")
    finally:
        for name in reversed(made):
            database.query('DROP DATABASE "' + name + '"', admin)


if __name__ == "__main__":
    main()
