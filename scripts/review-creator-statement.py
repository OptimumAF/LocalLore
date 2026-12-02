"""Check the illustrative creator-split worksheet offline. Never initiates payments."""

import argparse
import csv
import json
from decimal import Decimal, InvalidOperation, ROUND_HALF_EVEN
from pathlib import Path


def reconcile(path, unit):
    fields = ("customer_paid_after_discounts", "transaction_tax", "actual_refunds_before_steam_share",
              "steam_share", "distributable_receipts", "creator_allocation", "locallore_allocation",
              "creator_paid_by_valve", "creator_balance_before_withholding")
    seen = {}
    totals = {}
    statement_currency = None
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        required = {"reference", "adjusts", "currency", "policy", "period", *fields}
        if not required.issubset(reader.fieldnames or []):
            raise ValueError("missing columns: " + ", ".join(sorted(required - set(reader.fieldnames or []))))
        for row in reader:
            ref = row["reference"]
            group = (row["currency"], row["policy"], row["period"])
            if statement_currency is not None and group[0] != statement_currency:
                raise ValueError(f"{ref}: separate each currency before reconciling its minor units")
            statement_currency = group[0]
            if row["policy"] != "draft-90-10" or not all(group):
                raise ValueError(f"row {reader.line_num}: missing group or unsupported split policy")
            if not ref or ref in seen:
                raise ValueError(f"row {reader.line_num}: missing or repeated reference")
            adjustment = row["adjusts"]
            if adjustment and seen.get(adjustment) != group[:2]:
                raise ValueError(f"{ref}: correction needs a preceding reference in the same currency and policy")
            seen[ref] = group[:2]
            try:
                amounts = [Decimal(row[key]) for key in fields]
                if any(not value.is_finite() or value != value.quantize(unit) for value in amounts):
                    raise ValueError(f"{ref}: amounts must be finite currency units")
            except (TypeError, InvalidOperation) as exc:
                raise ValueError(f"{ref}: invalid settlement amount") from exc
            gross, tax, refund, platform, net, creator, publisher, direct, balance = amounts
            if gross - tax - refund - platform != net:
                raise ValueError(f"{ref}: reported distributable receipts do not match the statement entries")
            if creator + publisher != net or creator - direct != balance:
                raise ValueError(f"{ref}: reported shares or remaining creator balance do not reconcile")
            totals[group] = [a + b for a, b in zip(totals.get(group, [Decimal(0)] * 5),
                                                   (net, creator, publisher, direct, balance))]
    if not seen:
        raise ValueError("no settlement rows")
    result = []
    for (currency, policy, period), (net, creator, publisher, direct, balance) in sorted(totals.items()):
        if (net * Decimal("0.9")).quantize(unit, rounding=ROUND_HALF_EVEN) != creator:
            raise ValueError(f"{period} {currency}: creator total differs from the draft period split")
        result.append(dict(period=period, currency=currency, policy=policy,
                           distributable=str(net), creator=str(creator), locallore=str(publisher),
                           direct=str(direct), balance_before_withholding=str(balance)))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worksheet", type=Path, help="one title and currency per worksheet")
    parser.add_argument("--decimal-places", type=int, choices=range(5), default=2,
                        help="minor-unit precision for this worksheet (default 2)")
    args = parser.parse_args()
    try:
        print(json.dumps(reconcile(args.worksheet, Decimal(1).scaleb(-args.decimal_places)), indent=2))
    except (OSError, ValueError, InvalidOperation) as exc:
        parser.exit(1, f"Worksheet requires review: {exc}\n")
