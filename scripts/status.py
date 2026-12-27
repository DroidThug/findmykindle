#!/usr/bin/env python3
"""Print report count, last seen time, and battery status for the registered Kindle tracker."""

import asyncio
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INTEGRATION = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "esp32-findmy-integration"
sys.path.insert(0, str(INTEGRATION / "host"))

from common import account, tracker  # noqa: E402

STATUS_LABELS = {
    0x00: "Full",
    0x10: "Full",
    0x40: "Medium",
    0x80: "Low",
    0xC0: "Critical",
}


async def main() -> None:
    acc = account()
    try:
        reports = await acc.fetch_location_history(tracker())
    finally:
        await acc.close()

    if not reports:
        print("Reports: 0")
        return

    reports.sort(key=lambda r: r.timestamp)
    last = reports[-1]
    age_s = max(0, int((datetime.now(timezone.utc) - last.timestamp).total_seconds()))
    mins, secs = divmod(age_s, 60)
    hrs, mins = divmod(mins, 60)
    age_str = f"{hrs}h {mins}m {secs}s ago" if hrs else f"{mins}m {secs}s ago"
    batt_tier = STATUS_LABELS.get(last.status & 0xC0, f"unknown (0x{last.status:02X})")

    print(f"Reports:   {len(reports)}")
    print(f"Last seen: {last.timestamp.isoformat()} ({age_str})")
    print(f"Battery:   {batt_tier} (status=0x{last.status:02X})")
    print(f"Accuracy:  {last.horizontal_accuracy}m")


if __name__ == "__main__":
    asyncio.run(main())
