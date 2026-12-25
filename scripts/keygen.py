#!/usr/bin/env python3
"""Generate a standalone OpenHaystack / OpenTagViewer P-224 keypair (no Apple login required)."""

import base64
import hashlib
import os
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric import ec


def main() -> None:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]
    out_dir.mkdir(parents=True, exist_ok=True)

    priv = ec.generate_private_key(ec.SECP224R1())
    priv_bytes = priv.private_numbers().private_value.to_bytes(28, "big")
    adv_bytes = priv.public_key().public_numbers().x.to_bytes(28, "big")
    hashed_adv = hashlib.sha256(adv_bytes).digest()

    priv_b64 = base64.b64encode(priv_bytes).decode()
    adv_b64 = base64.b64encode(adv_bytes).decode()
    hashed_b64 = base64.b64encode(hashed_adv).decode()

    keys_path = out_dir / "kindle.keys"
    adv_path = out_dir / "haystack.key"

    fd = os.open(keys_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(
            f"Private key: {priv_b64}\n"
            f"Advertisement key: {adv_b64}\n"
            f"Hashed adv key: {hashed_b64}\n"
        )

    adv_path.write_text(adv_b64 + "\n")

    mac_msb = adv_bytes[0] | 0xC0
    mac = f"{mac_msb:02X}:{adv_bytes[1]:02X}:{adv_bytes[2]:02X}:{adv_bytes[3]:02X}:{adv_bytes[4]:02X}:{adv_bytes[5]:02X}"

    print(f"Wrote {keys_path} (keep private — import into OpenTagViewer / OpenHaystack)")
    print(f"Wrote {adv_path} (copy to Kindle)")
    print(f"BLE MAC: {mac}")
    print("\nNext:")
    print(f"  scp -P 2222 {adv_path} root@192.168.0.242:/mnt/us/haystack.key")
    print(f"  adb push {keys_path} /sdcard/Download/kindle.keys  # for OpenTagViewer")


if __name__ == "__main__":
    main()
