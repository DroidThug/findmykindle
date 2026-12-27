#!/usr/bin/env python3
"""Export findmy_seed.txt from esp32-findmy-integration/private/tracker.private.json."""

import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INTEGRATION = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "esp32-findmy-integration"
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "findmy_seed.txt"

sys.path.insert(0, str(INTEGRATION / "host"))
from common import tracker  # noqa: E402


def main() -> None:
    acc = tracker()
    fd = os.open(OUT, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(f"{int(acc.paired_at.timestamp())} {acc.master_key.hex()} {acc.skn.hex()}\n")
    print(f"Wrote {OUT} (paired_at={int(acc.paired_at.timestamp())}, interval={int(acc.interval.total_seconds())}s)")


if __name__ == "__main__":
    main()
