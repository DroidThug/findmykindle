<p align="center">
  <img src="assets/banner.jpg" alt="findmykindle banner" width="100%" />
</p>

<h1 align="center">findmykindle</h1>

<p align="center">
  Turns a jailbroken Kindle into a Bluetooth Find My tracker with on-device key rotation, battery reporting, and a desktop app.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg" alt="Platform: macOS | Windows | Linux" />
  <img src="https://img.shields.io/badge/verified-PW5%20(5.18.2)-brightgreen.svg" alt="Verified: PW5 (5.18.2)" />
  <img src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%20%2B%20C-orange.svg" alt="Stack: Rust + Tauri + C" />
</p>

<p align="center">
  <img src="assets/screenshots/findmy_app.jpg" alt="Kindle appearing in Apple Find My Items" width="88%" />
  <br />
  <sub>A Paperwhite 5 showing up under Items in Apple Find My.</sub>
</p>

---

## What it does

- Pair over Wi-Fi with a 6-digit PIN printed on the Kindle. The desktop app scans your local network, uploads the key, and starts broadcasting right away.
- Runs as a library scriptlet on 5.19.3+ jailbreaks with a `kterm` menu. KUAL and KUAL Next work too if you already use them.
- Supports both Custom Key trackers (OpenTagViewer, go-haystack, or viewing directly inside the app) and registering an item straight into Apple's native Find My app.
- Rotates P-224 keys on the Kindle itself via a standalone C implementation (`src/derive_p224.c`).
- Measured ~45 hours continuous on a Paperwhite 5 (~0.24%/hr including normal idle; isolated BLE transmit draw is ~1.3%/day). See [docs/BATTERY_IMPACT.md](docs/BATTERY_IMPACT.md).
- Includes a Tauri v2 desktop app to check 7-day report history, battery levels, and per-report Apple Maps / Google Maps links.

## Screenshots

<p align="center">
  <img src="assets/screenshots/status.jpg" alt="Device status and report history" width="76%" /><br />
  <sub>Desktop app: 7-day report history, battery tier, and per-row map links.</sub>
</p>

### Setup flow

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="assets/screenshots/mode.jpg" alt="Step 1: Choose tracking mode" width="100%" /><br />
      <sub><strong>1. Pick a mode</strong> — Custom Key (local, no sign-in needed to generate) or Apple Find My (native Items tab).</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <img src="assets/screenshots/keys.jpg" alt="Step 2: Generate keys and icon picker" width="100%" /><br />
      <sub><strong>2. Generate keys</strong> — Name your Kindle, pick an icon, and choose rolling (15-min) or static key.</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center" valign="top">
      <img src="assets/screenshots/pair.jpg" alt="Step 3: Pair over Wi-Fi with 6-digit PIN" width="60%" /><br />
      <sub><strong>3. Pair over Wi-Fi</strong> — Open <em>findmykindle → Receive Key</em> on the Kindle, scan the network, and enter the 6-digit PIN.</sub>
    </td>
  </tr>
</table>

## Architecture

```mermaid
flowchart LR
    APP[Desktop App] -->|Wi-Fi PIN| K[Kindle]
    K -->|BLE Adv| AD[Apple Devices]
    AD --> FM[Find My Servers]
    FM --> APP
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full diagram, burst/sleep cycle, and security notes.

## Prerequisites

- A jailbroken MediaTek Kindle with `/dev/stpbt` (tested on Paperwhite 11th Gen / PW5 `5.18.2`; see [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md)).
- `kterm` on the Kindle so the pairing IP and PIN stay visible.
- `zig` and Rust / Cargo on your computer if building from source.

## Quickstart

### 1. Download or build the Kindle files

Grab `findmykindle-kindle.zip` and either the desktop app (recommended) or `findmykindle-cli` (headless terminal alternative) from [**Releases**](https://github.com/DroidThug/findmykindle/releases), or build from source:

```sh
make
```

Copy these onto your Kindle's USB storage:
- `extensions/kindle_findmy/` (with the built `haystack_beacon` placed in `extensions/kindle_findmy/bin/`)
- `scriptlets/findmykindle.sh` → `documents/findmykindle.sh`
- Recommended for reboot persistence: copy `upstart/findmykindle.conf` → `/etc/upstart/` over SSH / `kterm` (requires `mntroot rw` / `make install-upstart`, since `/etc/upstart/` is on the read-only rootfs and not accessible over USB)

### 2. Run the desktop app

For **Apple Find My** support (`--features apple-core`), first check out `os-findmy-e` next to this repo and apply the patches:

```sh
git clone https://github.com/sacca97/os-findmy-e ../esp32-findmy-integration/.deps/os-findmy-e
git -C ../esp32-findmy-integration/.deps/os-findmy-e checkout 374d838
git -C ../esp32-findmy-integration/.deps/os-findmy-e apply "$PWD/patches/os-findmy-e-macos-x.patch"
git -C ../esp32-findmy-integration/.deps/os-findmy-e apply "$PWD/patches/os-findmy-e-gsa-app-headers.patch"
```

Then run the app:

```sh
cd host-rs/findmykindle-app/src-tauri
cargo run --features apple-core
```

Drop `--features apple-core` if you only want Custom Key support (no `os-findmy-e` checkout needed).

From **Add Device**, pick whichever mode fits:
- **Custom Key** generates a keypair locally. You can track it in OpenTagViewer, go-haystack, or inside this app once signed into an Apple Account.
- **Apple Find My** registers the Kindle straight into your Find My Items tab. Sign in once in Settings (it provisions a local virtual Mac serial you can remove anytime under Apple Account → Devices).

### 3. Pair over Wi-Fi

1. On the Kindle, open **findmykindle** from your library (or KUAL → findmykindle) and pick **Receive Key (Pairing Server)**.
2. In step 3 of the desktop app, click **Scan Network**, type the 6-digit PIN shown on the Kindle, and click **Send Key to Kindle**.
3. The Kindle saves the key to `/var/local/findmy_seed.txt` (`0600`), starts burst mode (`60s` every `15m`), and closes the pairing screen.

### CLI alternative (`findmykindle-cli`)

Download from [**Releases**](https://github.com/DroidThug/findmykindle/releases) or run via `cargo run --manifest-path host-rs/Cargo.toml -p findmykindle-cli --`:

```sh
# Generate a static keypair (writes kindle.keys + haystack.key)
findmykindle-cli keygen --out .

# Convert tracker.private.json into findmy_seed.txt
findmykindle-cli export-seed --tracker tracker.private.json --out findmy_seed.txt

# Send a seed or key to the Kindle pairing server
findmykindle-cli pair --host 192.168.1.100 --pin 123456 --kind seed --file findmy_seed.txt
```

## Configuration

Pick a burst preset from the Kindle menu (`kterm` or KUAL):
- **Fast:** `30s` every `5m`
- **Balanced (default):** `60s` every `15m`
- **Battery Saver:** `60s` every `30m`

Two optional toggles live in the same menu:
- **Use current Wi-Fi as Home** (experimental) — slows bursts to `HOME_WAKE_INTERVAL_S` while connected to your home network and uses `AWAY_WAKE_INTERVAL_S` otherwise. On real `mem` suspend → RTC wakes, Wi-Fi is disconnected (`ssid=''`), so it fail-safes to the away interval (never stuck on `30m` when traveling, though it also uses the away interval during deep sleep at home).
- **Pause while awake** — skips broadcasts while the Kindle screen is active (`OFF` by default). Bursts are also always skipped if you are actively using a Bluetooth device.

<details>
<summary><code>extensions/kindle_findmy/settings.conf</code></summary>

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
| `HOME_SSID` | `""` | Experimental: check SSID while awake (no extra Wi-Fi wakes); fail-safes to away interval when disconnected |
| `HOME_WAKE_INTERVAL_S` | `1800` | Burst interval when last seen on `HOME_SSID` |
| `AWAY_WAKE_INTERVAL_S` | `600` | Escalated burst interval when last seen off `HOME_SSID` |
| `PAUSE_WHILE_AWAKE` | `0` | Set to `1` to skip bursts while the Kindle screen is active |

</details>

## Device Compatibility

| Status | Models | Notes |
| --- | --- | --- |
| **Verified** | **Kindle Paperwhite 5** (11th Gen, `MT8110` / `5.18.2`) | ~45h continuous run (`0.24%/hr`, `~1.3%/day` TX). See [docs/BATTERY_IMPACT.md](docs/BATTERY_IMPACT.md). |
| **Likely (untested)** | PW5 SE, Basic 4 (`KT5`), Basic 5 (`KT6`), Scribe, PW6 / PW6 SE, Colorsoft | Confirmed MediaTek (`/dev/stpbt`). Use `findmykindle.sh` on `5.19.3+`. |
| **Needs backend work** | Basic 2 (`KT3`), Oasis 1/2/3, PW4 (2018), Basic 3 (`Rex`) | Confirmed Broadcom BCM4343 UART (`/dev/ttymxc2`, `bsa_server`). |
| **Unsupported** | Non-BT & non-jailbroken Kindles | No BLE radio or no root access. |

If you have another model, you can run the probe script (with an optional 5s HCI smoke test) and open a **Compatibility Report** issue with the output:

```sh
sh scripts/probe_kindle.sh --hci-test
```

See [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) for what it checks.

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
│   └── findmykindle-app/           # Tauri v2 desktop app
├── patches/                        # os-findmy-e patches (Mac OS X + GSA app headers)
├── scripts/                        # probe_kindle.sh, legacy host helpers
├── docs/                           # ARCHITECTURE.md, BATTERY_IMPACT.md, COMPATIBILITY.md
└── tests/test_derive.c             # Host verifier for derive_p224.c
```

## Notes & Caveats

- **Exclusive `/dev/stpbt` access:** Kindle kernels are built without BlueZ (`# CONFIG_BT is not set`), and `btmanagerd` holds `/dev/stpbt` open exclusively. Each burst stops `acsbtfd` and `btmanagerd`, sends raw HCI H4 packets, and restarts them when finished.
- **Regional UI-disabled Bluetooth:** Even on regions where Amazon hides Bluetooth in Settings (e.g., India), the radio is still present and usable as root.
- **Battery levels:** Apple's Find My BLE payload only carries 2 battery bits (`Full`, `Medium`, `Low`, `Critical`). Exact percentage is only readable locally on the Kindle.
- **First-pin lag:** Nearby Apple devices upload in batches, so a newly created Find My item can take 15–30 minutes before its first pin shows up.

## Privacy & DULT

`findmykindle` is meant for tracking your own Kindle. It is a non-connectable BLE broadcaster (rotating keys and MAC addresses every 15 minutes) and does **not** implement the IETF DULT GATT service—there is no owner-proximity bond, separated state machine, or remote "Play Sound."

Keys stay local (`0600`), Apple Account passwords are never saved to disk, and there is no third-party relay. See [docs/PRIVACY.md](docs/PRIVACY.md) for the full technical breakdown and mitigations (including `HOME_SSID` pacing and cleanup before selling/lending).

## Credits

- Registration host workflow adapted from [`VibeCoderLab/esp32-findmy-integration`](https://github.com/VibeCoderLab/esp32-findmy-integration) (MIT)
- `CoreADI` emulation from [`sacca97/os-findmy-e`](https://github.com/sacca97/os-findmy-e) (GPL-2.0-only; links Unicorn), with `<Mac OS X;...>` patch and Dec 2026 GSA client headers fix from [`FrizzleM/SideInstaller#260`](https://github.com/FrizzleM/SideInstaller/issues/260)
- Kindle chip/transport research cross-checked against [`zampierilucas/kindle-hid-passthrough`](https://github.com/zampierilucas/kindle-hid-passthrough)
- Key & report library from [`parawanderer/FindMy.py`](https://github.com/parawanderer/FindMy.py)

## License

[MIT](LICENSE) *(Binaries built with `--features apple-core` link `os-findmy-e` / Unicorn and are distributed under GPL-2.0-only. Apple's `CoreADI` and `adid` binaries are not covered by this license and must not be redistributed. See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).)*

**Disclaimer:** `findmykindle` is an independent project and is not affiliated with Apple, Amazon, or Google. All trademarks belong to their respective owners. Provided as-is for tracking your own device; modifying system services on a jailbroken Kindle is at your own risk.
