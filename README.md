<p align="center">
  <img src="assets/banner.jpg" alt="findmykindle banner" width="100%" />
</p>

<h1 align="center">findmykindle</h1>

Turn a jailbroken MediaTek Kindle (`MT8110 Bellatrix`, kernel `4.9.77-lab126`, `/dev/stpbt`) into an Apple Find My / OpenHaystack BLE beacon with zero BlueZ dependencies, infinite on-device `secp224r1` key rotation, live battery reporting, and Upstart-supervised RTC wake-and-burst across deep `mem` suspend.

## Highlights

- **Raw HCI H4 over `/dev/stpbt`** — works on Kindle kernels compiled with `# CONFIG_BT is not set` (no BlueZ or `hcitool`).
- **On-device P-224 key rotation** (`src/derive_p224.c`) — zero-dependency FIPS 180-4 SHA-256, ANSI X9.63 KDF, and `secp224r1` scalar multiplication. Verified bit-for-bit against `FindMy.py`.
- **Live battery status** — reads `/sys/class/power_supply/*/capacity` and encodes Apple's Offline Finding status byte (`0x00` Full, `0x40` Medium, `0x80` Low, `0xC0` Critical).
- **KUAL + Upstart supervision** — survives KUAL exits, KOReader sessions, crashes, and reboots. Includes tap-to-switch burst presets and `exitmenu: false`.
- **Bluetooth-friendly & KOReader-safe** — skips bursts while `powerd state == active` with a BT device connected, restores `btmanagerd`/`acsbtfd` after every burst, and never clobbers another app's `preventScreenSaver` lock.
- **Seed off USB storage** — supports `/var/local/findmy_seed.txt` (`chmod 600`) so keys aren't exposed over USB Mass Storage.

## Architecture

```mermaid
flowchart TD
    subgraph Kindle["Kindle (MT8110 / MT8512)"]
        KUAL["KUAL Menu (UI Toggle & Presets)"] --> UP["Upstart (findmykindle.conf)"]
        UP --> CTRL["control.sh (Burst Loop)"]
        SEED["/var/local/findmy_seed.txt"] --> BEACON["haystack_beacon + derive_p224.c"]
        BAT["bd71827_bat/capacity"] --> BEACON
        CTRL --> BEACON
        BEACON -->|"Raw HCI H4"| STP["/dev/stpbt (wmt_cdev_bt)"]
    end

    STP -->|"BLE Adv (0x004C, Type 0x12)"| APPLE["Nearby Apple Devices"]
    APPLE -->|"Encrypted Reports"| ICLOUD["Apple Find My Servers"]
    ICLOUD --> STATUS["scripts/status.py"]
    ICLOUD --> OTV["OpenTagViewer / Find My App"]
```

## Burst & Sleep Cycle

```mermaid
flowchart TD
    A["Upstart starts _burst-loop"] --> B{"active & BT connected?"}
    B -- "Yes" --> S["Log skip & wait until next cycle"]
    B -- "No" --> C["Stop acsbtfd & btmanagerd"]
    C --> D["Save & raise preventScreenSaver (if sleeping)"]
    D --> E["Run haystack_beacon (derive current 15m key + battery)"]
    E --> F["Restore btmanagerd, acsbtfd & preventScreenSaver"]
    F --> S
    S --> G["Arm /sys/class/rtc/rtc0/wakealarm via rtcwake"]
    G --> H["Loop waits; powerd suspends to mem only if idle"]
    H -->|"Timer expires (or RTC IRQ wakes SoC)"| A
```

## Quickstart

For a guided setup covering both OpenHaystack/OpenTagViewer and optional `BeaconStore` registration:

```sh
python3 scripts/onboard.py
```

Or run the steps manually:

### 1. Build & Deploy

Requires `zig` on your host (no compiler needed on the Kindle).

```sh
make
make deploy KINDLE_HOST=root@192.168.0.242 KINDLE_PORT=2222
make install-upstart KINDLE_HOST=root@192.168.0.242 KINDLE_PORT=2222
```

### 2. Provision Keys (Choose One)

**Default (Recommended) — OpenHaystack / OpenTagViewer / `go-haystack`:**
No Apple ID login, no `CoreADI`, and works in ~1 second. Generate a standalone P-224 keypair locally:

```sh
python3 scripts/keygen.py
scp -P 2222 haystack.key root@192.168.0.242:/mnt/us/haystack.key
adb push kindle.keys /sdcard/Download/kindle.keys   # import into OpenTagViewer (Android)
```

*(You can also generate keys with [`hybridgroup/go-haystack`](https://github.com/hybridgroup/go-haystack) and place the 28-byte base64/hex public key in `/mnt/us/haystack.key`.)*

**Optional (Advanced) — Native Apple `BeaconStore` Registration:**
Registers a new `MasterBeaconRecord` + `BeaconNamingRecord` in your iCloud `BeaconStore` using host scripts from `VibeCoderLab/esp32-findmy-integration` (MIT) with our `<Mac OS X;...>` patch applied—no ESP32 hardware required:

```sh
./scripts/setup_host.sh
cd esp32-findmy-integration
./scripts/login.sh
./scripts/register.sh prepare --name 'Kindle' --emoji '📖'
./scripts/register.sh apply
cd ..
./esp32-findmy-integration/.venv/bin/python scripts/export_seed.py
scp -P 2222 findmy_seed.txt root@192.168.0.242:/tmp/findmy_seed.txt
ssh -p 2222 root@192.168.0.242 \
  "mv /tmp/findmy_seed.txt /var/local/findmy_seed.txt && chmod 600 /var/local/findmy_seed.txt"
```

Run `./esp32-findmy-integration/scripts/logout.sh` when finished to clear local Apple session tokens.

### 3. Control via KUAL

Open **KUAL → Kindle Find My**:
- **Enable (Burst mode)** — creates the `enabled` flag and starts the `findmykindle` Upstart job.
- **Burst Preset** — switch between `30s / 5m (Fast)`, `60s / 15m (Balanced)`, and `60s / 30m (Battery Saver)`.
- **Start (Continuous: 1s)** — continuous AirTag-style 1000 ms advertising while awake.
- **Start (Test: 100ms, 30m)** — short high-rate test run.
- **Stop & Restore BT** — removes the `enabled` flag, stops Upstart, and restores `btmanagerd` / `acsbtfd`.
- **Status** — prints active mode, MAC, rotation index, and battery tier via `eips`.

### 4. Check Reports from Host

```sh
./esp32-findmy-integration/.venv/bin/python scripts/status.py
```

## Configuration (`extensions/kindle_findmy/settings.conf`)

| Key | Default | Purpose |
| --- | --- | --- |
| `WAKE_INTERVAL_S` | `900` | Total seconds between burst starts (`15 min`) |
| `BURST_S` | `60` | Broadcast duration per burst |
| `BURST_INTERVAL_MS` | `100` | Advertising interval during bursts |
| `CONT_INTERVAL_MS` | `1000` | Advertising interval in Continuous mode |
| `TEST_INTERVAL_MS` | `100` | Advertising interval in Test mode |
| `TEST_SECONDS` | `1800` | Duration for Test mode |
| `SEED_FILE` | `/var/local/findmy_seed.txt` | On-device P-224 seed path (falls back to `/mnt/us/findmy_seed.txt`) |
| `HOME_SSID` | `""` | Optional: check SSID while awake only (zero extra Wi-Fi wakes) |
| `HOME_WAKE_INTERVAL_S` | `1800` | Burst interval when last seen on `HOME_SSID` |
| `AWAY_WAKE_INTERVAL_S` | `600` | Escalated burst interval when last seen off `HOME_SSID` |

## Repository Layout

```text
findmykindle/
├── Makefile                        # Build (zig cc), test, deploy, install-upstart
├── src/
│   ├── haystack_beacon.c           # Raw HCI H4 beacon + battery reporting
│   └── derive_p224.{c,h}           # Zero-dependency SHA-256, X9.63 KDF, secp224r1
├── extensions/kindle_findmy/
│   ├── config.xml                  # KUAL extension manifest
│   ├── menu.json                   # KUAL menu with Burst Preset submenu
│   ├── settings.conf               # User-editable runtime configuration
│   └── bin/control.sh              # Lock-safe burst loop, RTC alarm, BT/PSS guards
├── upstart/findmykindle.conf       # Native Kindle Upstart supervision
├── patches/os-findmy-e-macos-x.patch # Fixes Apple GSA HTTP 503 (<Mac OS X;...>)
├── scripts/
│   ├── keygen.py                   # Default: standalone OpenHaystack / OpenTagViewer keygen
│   ├── setup_host.sh               # Optional: host-only BeaconStore registration deps
│   ├── export_seed.py              # Optional: exports findmy_seed.txt from tracker.private.json
│   ├── status.py                   # Decrypted report count, age, battery, accuracy
│   └── run_beacon.sh               # Standalone SSH runner
└── tests/test_derive.c             # Host CLI verifier for derive_p224.c
```

## Device Compatibility

| Status | Models | Notes |
| --- | --- | --- |
| **Verified** | **Kindle Paperwhite 5** (11th Gen, `MT8110` / `5.18.2`) | Tested live (`19h+`, 0 crashes, ~`1.3%/day` TX). See [docs/BATTERY_IMPACT.md](docs/BATTERY_IMPACT.md). |
| **Likely (untested)** | PW5 SE, Basic 11th Gen (2022/2024), PW6 (12th Gen), Scribe, Colorsoft | MediaTek `MT8110` / `MT8113` with Bluetooth. Verify `/dev/stpbt` first. |
| **Needs backend work** | PW4, Basic 10th Gen, Oasis 2/3 | Older NXP/Freescale Bluetooth (not MediaTek `/dev/stpbt`). |
| **Unsupported** | Non-BT & non-jailbroken Kindles | No BLE radio or no root access. |

See [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) for full details and the 3-command check to test your device.

## Notes & Caveats

- **Exclusive `/dev/stpbt` access:** `btmanagerd` holds `/dev/stpbt` open exclusively, so each burst temporarily stops `acsbtfd` and `btmanagerd`, then restarts them afterward.
- **Suspend behavior:** MediaTek's `MT8512` radio suspends with the SoC during `mem` suspend; periodic RTC wake-and-burst provides reliable tracking without draining the battery in a day.
- **Headless Wi-Fi:** Wi-Fi typically stays off during headless RTC wakes, so `HOME_SSID` escalation intentionally updates only while `powerd state == active`.
- **Find My app lag:** Nearby Apple devices cluster uploads roughly every `~5 min`; the native Find My app can take `~30 min` to display the first pin on a newly created `BeaconStore` item even after `status.py` and OpenTagViewer show decrypted reports.

## Credits

- Registration host workflow adapted from [`VibeCoderLab/esp32-findmy-integration`](https://github.com/VibeCoderLab/esp32-findmy-integration) (MIT)
- `CoreADI` emulation from [`sacca97/os-findmy-e`](https://github.com/sacca97/os-findmy-e) (GPL-2.0-only), with `<Mac OS X;...>` fix from PR #3
- Key & report library from [`parawanderer/FindMy.py`](https://github.com/parawanderer/FindMy.py)
