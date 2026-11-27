#!/usr/bin/env python3
"""Project an explicit workload and all-in prices; never certify capacity."""
import argparse
from datetime import date
import json
import math
from pathlib import Path


PRICE_FIELDS = ("app_compute_usd", "database_compute_usd", "storage_usd_per_gb", "backup_usd_per_gb",
                "egress_usd_per_gb", "monitoring_usd", "other_usd")


def number(data, key, *, positive=False):
    value = data[key]
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0 or (positive and value == 0):
        raise ValueError(f"{key} must be a finite {'positive' if positive else 'nonnegative'} number")
    return float(value)


def calculate(spec):
    workload, prices = spec["workload"], spec["prices"]
    hours = number(workload, "logged_hours_per_month", positive=True)
    mau = number(workload, "monthly_active_users", positive=True)
    events = hours * number(workload, "events_per_logged_hour", positive=True)
    monthly_gb = events * number(workload, "bytes_per_event_with_indexes", positive=True) / 1_000_000_000
    # Retention includes the declared replay context; never omit it from storage.
    retention = number(workload, "visible_retention_days", positive=True) + number(workload, "replay_context_days")
    stored_gb = monthly_gb * retention / 30.4375 + number(workload, "derived_and_packet_gb")
    headroom = number(workload, "storage_headroom_fraction")
    if headroom >= 1:
        raise ValueError("storage_headroom_fraction must be less than 1")
    provisioned_gb = stored_gb / (1 - headroom)
    backup_gb = stored_gb * number(workload, "backup_equivalent_copies")
    output = {"schema_version": 1, "basis": spec.get("basis", "illustrative"),
              "monthly_events": events, "mean_events_per_second": events / (30.4375 * 86400),
              "hours_per_active_user": hours / mau, "monthly_event_gb": monthly_gb,
              "retained_data_gb": stored_gb, "provisioned_gb": provisioned_gb, "backup_gb": backup_gb,
              "target_monthly_cap_usd": 500, "capacity_validated": False}
    missing = [key for key in PRICE_FIELDS if prices.get(key) is None]
    if missing:
        return {**output, "status": "incomplete_prices", "missing": missing, "total_usd": None, "within_budget": None}
    values = {key: number(prices, key) for key in PRICE_FIELDS}
    items = {"app_compute": values["app_compute_usd"], "database_compute": values["database_compute_usd"],
             "persistent_storage": provisioned_gb * values["storage_usd_per_gb"],
             "backups": backup_gb * values["backup_usd_per_gb"],
             "egress": number(workload, "egress_gb_per_month") * values["egress_usd_per_gb"],
             "monitoring": values["monitoring_usd"], "other": values["other_usd"]}
    subtotal = sum(items.values())
    items["cost_headroom"] = subtotal * number(workload, "cost_headroom_fraction")
    total = sum(items.values())
    quote = prices.get("quote_date")
    if quote:
        date.fromisoformat(quote)
    return {**output, "status": "estimate_only", "items_usd": items, "total_usd": total,
            "within_budget": total <= 500, "quote_date": quote, "price_source": prices.get("source"),
            "limitation": "Requires measured representative load, restore evidence and current complete provider pricing; this calculation does not prove the bounty cap."}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        report = calculate(json.loads(args.input.read_text()))
    except (ValueError, KeyError, OSError) as exc:
        parser.error(str(exc))
    text = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(text)
    print(text, end="")


if __name__ == "__main__":
    main()
