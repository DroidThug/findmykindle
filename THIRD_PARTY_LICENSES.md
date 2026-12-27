# Third-Party Notices

This repository (`findmykindle`) is licensed under the [MIT License](LICENSE).

Distributed binaries built with `--features apple-core` link [`sacca97/os-findmy-e`](https://github.com/sacca97/os-findmy-e) (which in turn links Unicorn / QEMU-derived code) and are distributed under the **GNU GPL, version 2 only (`GPL-2.0-only`)**.

## Proprietary Apple binaries

Apple's `CoreADI` and `adid` binaries are **not** covered by this license and are **not** part of this repository. Do not redistribute them or any binary/app bundle that embeds them.

## Upstream projects

### `sacca97/os-findmy-e` (optional `--features apple-core`)
- **Source:** https://github.com/sacca97/os-findmy-e
- **License:** GPL-2.0-only (`Copyright (c) 2026 sacca`)
- **Notes:** The ADI emulators link **Unicorn** (GPL-2.0; a few QEMU-derived files are GPL-2.0-only), so binaries built with `--features apple-core` are distributed under **GPL-2.0-only**. Upstream also notes that some transitive Rust dependencies (e.g. `prost`, `ring` under Apache-2.0) have licenses the FSF considers incompatible with GPL-2.0-only; that question remains open upstream.
- **Full transitive license dump:** https://github.com/sacca97/os-findmy-e/blob/main/THIRD_PARTY_LICENSES

### `VibeCoderLab/esp32-findmy-integration`
- **Source:** https://github.com/VibeCoderLab/esp32-findmy-integration
- **License:** MIT (`Copyright (c) 2026 ESP32 Find My contributors`)
- **Use:** Registration host workflow adaptation.

### `parawanderer/FindMy.py`
- **Source:** https://github.com/parawanderer/FindMy.py
- **License:** MIT (`Copyright (c) 2023 FindMy.py Contributors`)
- **Use:** Reference for Find My key derivation and report fetching.

### `zampierilucas/kindle-hid-passthrough`
- **Source:** https://github.com/zampierilucas/kindle-hid-passthrough
- **Use:** Research reference for Kindle Bluetooth chipsets and transports (no code vendored).

### `FrizzleM/SideInstaller`
- **Reference:** https://github.com/FrizzleM/SideInstaller/issues/260
- **Use:** Reference for the Dec 2026 Apple GrandSlam (`-20970`) client header fix (`patches/os-findmy-e-gsa-app-headers.patch`).

## Rust / Tauri dependencies

Desktop and CLI crates are built from crates.io dependencies (predominantly MIT / Apache-2.0 / BSD-3-Clause), including Tauri v2, `serde`, `serde_json`, `p224`, `sha2`, `hmac`, `hkdf`, `aes-gcm`, `base64`, `hex`, `thiserror`, and `rand_core`.

## Disclaimer

`findmykindle` is an independent project and is not affiliated with Apple, Amazon, or Google. All trademarks belong to their respective owners. Provided as-is for tracking your own device; modifying system services on a jailbroken Kindle is at your own risk.
