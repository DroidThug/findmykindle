#!/usr/bin/env python3
"""Interactive onboarding wizard for findmykindle."""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run(cmd: list[str], *, cwd: Path | None = None, check: bool = True) -> int:
    print(f"$ {' '.join(cmd)}")
    res = subprocess.run(cmd, cwd=cwd)
    if check and res.returncode != 0:
        raise SystemExit(res.returncode)
    return res.returncode


def prompt(label: str, default: str = "") -> str:
    suffix = f" [{default}]" if default else ""
    val = input(f"{label}{suffix}: ").strip()
    return val or default


def main() -> None:
    print("=== findmykindle onboarding ===\n")
    print("Choose tracking mode:")
    print("  [1] OpenHaystack / OpenTagViewer / go-haystack (default — no Apple login)")
    print("  [2] Native Apple BeaconStore (optional — appears in official Find My app)")
    mode = prompt("Select mode", "1")

    host = prompt("Kindle SSH target", "root@192.168.0.242")
    port = prompt("Kindle SSH port", "2222")

    # 1. Build haystack_beacon if not already present
    bin_path = ROOT / "haystack_beacon"
    if not bin_path.exists():
        if not shutil.which("zig"):
            print("\nError: 'zig' is not installed and no prebuilt ./haystack_beacon was found.")
            print("Install Zig (e.g. brew install zig) or download haystack_beacon from GitHub Releases.")
            raise SystemExit(1)
        run(["make"], cwd=ROOT)

    # 2. Quick Kindle recon
    print("\nChecking Kindle over SSH...")
    run(
        [
            "ssh", "-p", port, host,
            "ls -la /dev/stpbt && ls -d /mnt/us/extensions && (status findmykindle 2>&1 || true)",
        ]
    )

    # 3. Provision keys
    if mode == "2":
        integration = ROOT / "esp32-findmy-integration"
        if not integration.exists():
            run([str(ROOT / "scripts/setup_host.sh")], cwd=ROOT)
        print("\nStarting Apple ID login (interactive)...")
        run(["./scripts/login.sh"], cwd=integration)
        name = prompt("Find My item name", "Kindle")
        emoji = prompt("Find My emoji", "📖")
        run(["./scripts/register.sh", "prepare", "--name", name, "--emoji", emoji], cwd=integration)
        run(["./scripts/register.sh", "apply"], cwd=integration)
        run([str(integration / ".venv/bin/python"), str(ROOT / "scripts/export_seed.py")], cwd=ROOT)
        seed_path = ROOT / "findmy_seed.txt"
        run(["scp", "-P", port, str(seed_path), f"{host}:/tmp/findmy_seed.txt"])
        run([
            "ssh", "-p", port, host,
            "mv /tmp/findmy_seed.txt /var/local/findmy_seed.txt && chmod 600 /var/local/findmy_seed.txt",
        ])
    else:
        run([sys.executable, str(ROOT / "scripts/keygen.py")], cwd=ROOT)
        run(["scp", "-P", port, str(ROOT / "haystack.key"), f"{host}:/mnt/us/haystack.key"])

    # 4. Deploy binary, KUAL extension, and Upstart job
    print("\nDeploying haystack_beacon, KUAL extension, and Upstart job...")
    run(["scp", "-P", port, str(bin_path), f"{host}:/mnt/us/haystack_beacon"])
    run(["scp", "-r", "-P", port, str(ROOT / "extensions/kindle_findmy"), f"{host}:/mnt/us/extensions/"])
    run(["scp", "-P", port, str(ROOT / "upstart/findmykindle.conf"), f"{host}:/tmp/findmykindle.conf"])
    run([
        "ssh", "-p", port, host,
        "mntroot rw && cp /tmp/findmykindle.conf /etc/upstart/findmykindle.conf "
        "&& chmod 644 /etc/upstart/findmykindle.conf && mntroot ro && rm -f /tmp/findmykindle.conf",
    ])

    print("\nDone! Open KUAL -> Kindle Find My -> Enable (Burst mode) on your Kindle.")
    if mode == "1":
        print(f"Import {ROOT / 'kindle.keys'} into OpenTagViewer or OpenHaystack.")
    else:
        print(f"Check reports anytime with: {ROOT / 'esp32-findmy-integration/.venv/bin/python'} {ROOT / 'scripts/status.py'}")
        print(f"Clear local Apple session when done: cd {ROOT / 'esp32-findmy-integration'} && ./scripts/logout.sh")


if __name__ == "__main__":
    main()
