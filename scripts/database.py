#!/usr/bin/env python3
"""Create checksummed PostgreSQL dumps or restore into an empty disposable database."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import urllib.parse


def digest(path):
    checksum = hashlib.sha256()
    with Path(path).open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            checksum.update(block)
    return checksum.hexdigest()


def environment(key):
    value = os.environ.get(key)
    if not value:
        raise ValueError(f"set {key} to the intended database")
    parsed = urllib.parse.urlsplit(value)
    if parsed.scheme not in ("postgres", "postgresql") or parsed.fragment or not parsed.path.strip("/"):
        raise ValueError(f"{key} must be a PostgreSQL URI with a database name")
    env = os.environ.copy()
    # libpq does not expand a URI supplied through PGDATABASE, so split it into
    # individual connection settings while keeping secrets out of argv.
    env.update({"PGDATABASE": urllib.parse.unquote(parsed.path.lstrip("/")),
                "PGHOST": parsed.hostname or "", "PGPORT": str(parsed.port or 5432)})
    if parsed.username is not None:
        env["PGUSER"] = urllib.parse.unquote(parsed.username)
    if parsed.password is not None:
        env["PGPASSWORD"] = urllib.parse.unquote(parsed.password)
    options = {"sslmode": "PGSSLMODE", "sslrootcert": "PGSSLROOTCERT", "sslcert": "PGSSLCERT",
               "sslkey": "PGSSLKEY", "host": "PGHOST", "port": "PGPORT", "options": "PGOPTIONS",
               "application_name": "PGAPPNAME", "connect_timeout": "PGCONNECT_TIMEOUT"}
    for name, setting in urllib.parse.parse_qsl(parsed.query, keep_blank_values=True):
        if name not in options:
            raise ValueError(f"unsupported connection option: {name}")
        env[options[name]] = setting
    # Credentials stay in the child environment, not stdout or command arguments.
    return env


def query(sql, env):
    return subprocess.check_output(["psql", "--no-password", "-XAt", "-v", "ON_ERROR_STOP=1", "-c", sql], env=env, text=True).strip()


def validate_backup(path):
    path = Path(path)
    manifest = json.loads(path.with_suffix(path.suffix + ".json").read_text())
    if manifest.get("schema_version") != 1 or digest(path) != manifest["sha256"] or path.stat().st_size != manifest["bytes"]:
        raise ValueError("backup does not match its checksum/size manifest")
    subprocess.run(["pg_restore", "--list", str(path)], stdout=subprocess.DEVNULL, check=True)
    return manifest


def backup(path):
    env = environment("DATABASE_URL")
    path = Path(path)
    if path.exists() or path.with_suffix(path.suffix + ".json").exists():
        raise ValueError("backup destination already exists")
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".partial")
    if temporary.exists():
        raise ValueError("partial backup already exists; investigate before retrying")
    temporary.touch(mode=0o600, exist_ok=False)
    started = time.monotonic()
    try:
        subprocess.run(["pg_dump", "--no-password", "--format=custom", "--no-owner", "--no-acl", "--file", str(temporary)], env=env, check=True)
        temporary.replace(path)
        record = {"schema_version": 1, "created_at": datetime.now(timezone.utc).isoformat(),
                  "bytes": path.stat().st_size, "sha256": digest(path),
                  "duration_s": time.monotonic() - started, "format": "pg_dump custom",
                  "encrypted": False, "restore_verified": False}
        manifest = path.with_suffix(path.suffix + ".json")
        with manifest.open("x") as out:
            out.write(json.dumps(record, indent=2) + "\n")
        manifest.chmod(0o600)
        return record
    except BaseException:
        temporary.unlink(missing_ok=True)
        raise


def restore(path):
    record = validate_backup(path)
    env = environment("PARALLAX_RESTORE_DATABASE_URL")
    if os.environ.get("DATABASE_URL"):
        source = environment("DATABASE_URL")
        keys = ("PGHOST", "PGPORT", "PGDATABASE")
        if all(env.get(key) == source.get(key) for key in keys):
            raise ValueError("restore target must differ from DATABASE_URL")
    count = int(query("SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%' AND c.relkind IN ('r','p','v','m','S','f')", env))
    if count:
        raise ValueError("restore target must be empty; existing relations will not be overwritten")
    started = time.monotonic()
    # An empty dbname option makes libpq use PGDATABASE; pg_restore still enters direct restore mode.
    subprocess.run(["pg_restore", "--no-password", "--dbname=", "--exit-on-error", "--single-transaction", "--no-owner", "--no-acl", str(path)], env=env, check=True)
    tables = query("SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename", env).splitlines()
    counts = {table: int(query('SELECT count(*) FROM public."' + table.replace('"', '""') + '"', env)) for table in tables}
    return {"schema_version": 1, "backup_sha256": record["sha256"], "restored_at": datetime.now(timezone.utc).isoformat(),
            "restore_duration_s": time.monotonic() - started, "public_table_rows": counts,
            "application_smoke_verified": False, "note": "Run application and authorization smoke tests against this isolated restore before claiming recovery readiness."}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("backup", "verify", "restore"))
    parser.add_argument("file", type=Path)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    try:
        value = {"backup": backup, "verify": validate_backup, "restore": restore}[args.action](args.file)
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        # Subprocess errors have no connection strings in their argv.
        parser.error(str(exc))
    text = json.dumps(value, indent=2) + "\n"
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(text)
    print(text, end="")


if __name__ == "__main__":
    main()
