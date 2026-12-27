<p align="center">
  <img src="assets/banner.jpg" alt="findmykindle banner" width="100%" />
</p>

<h1 align="center">findmykindle</h1>

<p align="center">
  Turn a jailbroken Kindle into a Bluetooth Find My tracker with on-device key rotation, live battery reporting, and a cross-platform desktop app.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg" alt="Platform: macOS | Windows | Linux" />
  <img src="https://img.shields.io/badge/verified-PW5%20(5.18.2)-brightgreen.svg" alt="Verified: PW5 (5.18.2)" />
  <img src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%20%2B%20C-orange.svg" alt="Stack: Rust + Tauri + C" />
</p>

---

## Highlights

### For Users
- **Zero-SSH pairing** — the Kindle displays an IP + 6-digit PIN; the desktop app scans your Wi-Fi, uploads the key, and starts broadcasting automatically.
- **Desktop app (`findmykindle-app`)** — manage devices (**Home**), check 7-day battery tier + report history with **Apple Maps / Google Maps** buttons, set up **Custom Key** or **Apple Find My** (**Add Device**), and manage your **Apple Account** + backups (**Settings**).
- **Scriptlet-first (no KUAL required)** — works as a library booklet on modern jailbreaks (`5.19.3+`) with a crisp `256×384` e-ink cover and interactive `kterm` menu. KUAL / KUAL Next is supported as an optional extra.
- **Multi-week battery life** — verified **~45h continuous run** on PW5 (`40% → 29%`, `~0.24%/hr`, zero crashes; isolated BLE TX draw is **`~1.3%/day`**). See [docs/BATTERY_IMPACT.md](docs/BATTERY_IMPACT.md).

### Under the Hood
- **Raw HCI H4 over `/dev/stpbt`** — works on Kindle kernels compiled with `# CONFIG_BT is not set` (no BlueZ or `hcitool`).
- **On-device P-224 key rotation** (`src/derive_p224.c`) — zero-dependency SHA-256, ANSI X9.63 KDF, and `secp224r1` scalar multiplication verified bit-for-bit against `FindMy.py`.
- **Hardened key handling** — Kindle seed lives at `/var/local/findmy_seed.txt` (`chmod 600`, off USB storage); pairing server opens a temporary `iptables` rule for one upload only; CloudKit registration is strictly CREATE-only.
- **Upstart supervision & BT safety** — survives KUAL/KOReader exits and reboots, skips bursts when a BT device is actively connected, and restores `btmanagerd` / `acsbtfd` after each burst.

## Preview

<p align="center">
  <img src="assets/booklet_cover.jpg" alt="findmykindle Kindle booklet cover" width="160" />
</p>

*(Desktop app screenshots coming in the first tagged release.)*

## Architecture

```mermaid
flowchart LR
    APP[Desktop App] -->|Wi-Fi PIN| K[Kindle]
    K -->|BLE Adv| AD[Apple Devices]
    AD --> FM[Find My Servers]
    FM --> APP
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full system diagram, burst/sleep cycle, and security boundaries.

## Prerequisites

- **Kindle:** jailbroken MediaTek Kindle with `/dev/stpbt` (verified on Paperwhite 11th Gen / PW5 `5.18.2`; see [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md)).
- **On Kindle:** `kterm` (recommended so the pairing IP & PIN stay visible inside the interactive menu).
- **Host (building from source):** `zig` (to cross-compile `haystack_beacon`) and Rust / Cargo (for the desktop app and CLI).

## Quickstart

### 1. Build & Copy the Kindle Package

Prebuilt `findmykindle-kindle.zip` bundles will be attached starting with the first tagged release. For now, build from source:

```sh
make
```

Copy these onto your Kindle's USB storage:
- `extensions/kindle_findmy/` (with the built `haystack_beacon` placed in `extensions/kindle_findmy/bin/`)
- `scriptlets/findmykindle.sh` → `documents/findmykindle.sh`
- Optional: `upstart/findmykindle.conf` → `/etc/upstart/` for reboot supervision

### 2. Run the Desktop App

```sh
cd host-rs/findmykindle-app/src-tauri
cargo run --features apple-core
```

*(Omit `--features apple-core` for a standalone Custom Key-only build.)*

Choose a mode in **Add Device**:
- **Custom Key (Recommended)** — generate a key locally (`No sign-in to register`); view in **OpenTagViewer**, **go-haystack**, or inside this app once signed into an Apple Account.
- **Apple Find My** — sign in once under **Settings** (uses a local `FINDKINDLExx` virtual Mac, removable anytime in Apple Account → Devices), create a new item directly in your Find My **Items** tab, and pair over Wi-Fi.

### 3. Pair Over Wi-Fi (No SSH Needed)

1. On your Kindle, open **findmykindle** from your library (or **KUAL → findmykindle**) → **Receive Key (Pairing Server)**.
2. In the desktop app **Step 3**, click **Scan Network**, enter the 6-digit PIN shown on screen, and click **Send Key to Kindle**.
3. The Kindle saves the key (`0600`), auto-starts burst mode (`60s` every `15m`), and closes the pairing screen.

## Configuration

<details>
<summary>Configuration reference (<code>extensions/kindle_findmy/settings.conf</code>)</summary>

<br />

| Key | Default | Purpose |
| --- | --- | --- |
| `WAKE_INTERVAL_S` | `900` | Seconds between burst starts (`15 min`) |
| `BURST_S` | `60` | Broadcast duration per burst |
| `BURST_INTERVAL_MS` | `100` | Advertising interval during bursts |
| `CONT_INTERVAL_MS` | `1000` | Advertising interval in Continuous mode |
| `TEST_INTERVAL_MS` | `100` | Advertising interval in Test mode |
| `TEST_SECONDS` | `1800` | Duration for Test mode |
| `SEED_FILE` | `/var/local/findmy_seed.txt` | On-device P-224 seed path (falls back to `/mnt/us/findmy_seed.txt`) |
| `HOME_SSID` | `""` | Optional: check SSID while awake only (zero extra Wi-Fi wakes) |
| `HOME_WAKE_INTERVAL_S` | `1800` | Burst interval when last seen on `HOME_SSID` |
| `AWAY_WAKE_INTERVAL_S` | `600` | Escalated burst interval when last seen off `HOME_SSID` |

</details>

## Device Compatibility

| Status | Models | Notes |
| --- | --- | --- |
| **Verified** | **Kindle Paperwhite 5** (11th Gen, `MT8110` / `5.18.2`) | ~45h continuous run (`0.24%/hr`, `~1.3%/day` TX). See [docs/BATTERY_IMPACT.md](docs/BATTERY_IMPACT.md). |
| **Likely (untested)** | PW5 SE, Basic 4 (`KT5`), Basic 5 (`KT6`), Scribe, PW6 / PW6 SE, Colorsoft | Confirmed MediaTek (`/dev/stpbt`). Use `findmykindle.sh` on `5.19.3+`. |
| **Needs backend work** | Basic 2 (`KT3`), Oasis 1/2/3, PW4 (2018), Basic 3 (`Rex`) | Confirmed Broadcom BCM4343 UART (`/dev/ttymxc2`, `bsa_server`). |
| **Unsupported** | Non-BT & non-jailbroken Kindles | No BLE radio or no root access. |

Help test your model by running our read-only probe (with optional 5s HCI smoke test):
```sh
sh scripts/probe_kindle.sh --hci-test
```
and submitting the output via the **Compatibility Report** issue template. See [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) for details.

## Repository Layout

```text
findmykindle/
├── Makefile                        # Build (zig cc), test, deploy, install-upstart
├── src/
│   ├── haystack_beacon.c           # Raw HCI H4 beacon + battery reporting
│   └── derive_p224.{c,h}           # Zero-dependency SHA-256, X9.63 KDF, secp224r1
├── extensions/kindle_findmy/       # Core Kindle scripts + KUAL/KUAL Next menu
├── scriptlets/findmykindle.sh      # Library scriptlet (256x384 cover + kterm menu)
├── upstart/findmykindle.conf       # Native Kindle Upstart supervision
├── host-rs/
│   ├── findmykindle-core/          # Shared Rust core (keys, seed, pairing, CloudKit)
│   ├── findmykindle-cli/           # Cross-platform CLI
│   └── findmykindle-app/           # Tauri v2 desktop app (Home / Add Device / Settings)
├── patches/                        # os-findmy-e patches (Mac OS X + GSA app headers)
├── scripts/                        # probe_kindle.sh, legacy host helpers
├── docs/                           # ARCHITECTURE.md, BATTERY_IMPACT.md, COMPATIBILITY.md
└── tests/test_derive.c             # Host verifier for derive_p224.c
```

## Notes & Caveats

- **Exclusive `/dev/stpbt` access:** `btmanagerd` holds `/dev/stpbt` open exclusively, so each burst temporarily stops `acsbtfd` and `btmanagerd`, then restarts them afterward.
- **Regional UI-disabled Bluetooth:** Even where Amazon hides Bluetooth in Settings (e.g., India), the physical chip is still present and driven directly as root.
- **Battery levels:** Apple's Find My BLE payload carries 2 battery bits (4 coarse levels: `Full`, `Medium`, `Low`, `Critical`). Exact `%` is available locally on the Kindle.
- **Find My app lag:** Nearby Apple devices cluster uploads; a newly created `Apple Find My` item can take ~15–30 minutes for its first pin.

## Credits

- Registration host workflow adapted from [`VibeCoderLab/esp32-findmy-integration`](https://github.com/VibeCoderLab/esp32-findmy-integration) (MIT)
- `CoreADI` emulation from [`sacca97/os-findmy-e`](https://github.com/sacca97/os-findmy-e) (GPL-2.0-only), with `<Mac OS X;...>` patch and Dec 2026 GSA client headers fix from [`FrizzleM/SideInstaller#260`](https://github.com/FrizzleM/SideInstaller/issues/260)
- Kindle chip/transport research cross-checked against [`zampierilucas/kindle-hid-passthrough`](https://github.com/zampierilucas/kindle-hid-passthrough)
- Key & report library from [`parawanderer/FindMy.py`](https://github.com/parawanderer/FindMy.py)

## License

[MIT](LICENSE) *(Note: optional `--features apple-core` builds link `os-findmy-e`, which is GPL-2.0-only.)*
