# findmykindle

Turn a jailbroken MediaTek Kindle (e.g., `MT8110 Bellatrix`, kernel `4.9.77-lab126`, `/dev/stpbt`) into an Apple Find My / OpenHaystack BLE beacon with:

- **Raw HCI H4 over `/dev/stpbt`** — works with no BlueZ / `CONFIG_BT` kernel support.
- **Zero-dependency on-device P-224 key rotation** (`src/derive_p224.c`) — derives rolling 15-minute keys forever from `/mnt/us/findmy_seed.txt` (verified bit-for-bit against `FindMy.py`).
- **Live battery reporting** — reads `/sys/class/power_supply/*/capacity` and maps it into Apple's Offline Finding status byte (`0x00` Full, `0x40` Medium, `0x80` Low, `0xC0` Critical).
- **KUAL extension** (`extensions/kindle_findmy/`) — stays open (`exitmenu: false`), supports RTC wake-and-burst across `mem` suspend via `rtcwake`, skips bursts when active with a BT audio device connected, and restores `btmanagerd` / `acsbtfd` after every burst.

## Layout

- `src/haystack_beacon.c` — main C beacon (supports `--seed`, `--rolling`, or single static `--key`, plus `--seconds` and `--interval-ms`).
- `src/derive_p224.{c,h}` — self-contained FIPS 180-4 SHA-256, ANSI X9.63 KDF, and `secp224r1` scalar multiplication.
- `extensions/kindle_findmy/` — KUAL extension (`config.xml`, `menu.json`, `settings.conf`, `bin/control.sh`).
- `scripts/setup_host.sh` — sets up pinned host registration tools (no ESP32 firmware/`platformio`/`esptool`) and applies `patches/os-findmy-e-macos-x.patch`.
- `scripts/export_seed.py` — exports `findmy_seed.txt` from `tracker.private.json`.
- `scripts/status.py` — checks decrypted report count, last-seen age, battery tier, and accuracy.
- `scripts/run_beacon.sh` — standalone SSH runner for quick tests outside KUAL.
- `patches/os-findmy-e-macos-x.patch` — fixes Apple's HTTP 503 GSA rejection of `<macOS;...>` by sending `<Mac OS X;...>` (see `sacca97/os-findmy-e#3`).
- `tests/test_derive.c` — host CLI harness to cross-check `derive_p224.c` against `FindMy.py`.

## Build & Deploy

Requires `zig` on your host (no compiler needed on the Kindle).

```sh
make
make deploy KINDLE_HOST=root@192.168.0.242 KINDLE_PORT=2222
```

## Onboarding (Apple `BeaconStore` Registration)

Optional—if you only want passive OpenHaystack tracking (e.g., OpenTagViewer on Android), put any 28-byte base64/hex public key in `/mnt/us/haystack.key` and skip this section.

To register a new `MasterBeaconRecord` + `BeaconNamingRecord` in your iCloud `BeaconStore` (using host scripts from `VibeCoderLab/esp32-findmy-integration`, MIT License, with our `Mac OS X` patch applied—no ESP32 hardware required):

```sh
./scripts/setup_host.sh
cd esp32-findmy-integration
./scripts/login.sh
./scripts/register.sh prepare --name 'Kindle' --emoji '📖'
./scripts/register.sh apply
cd ..
./esp32-findmy-integration/.venv/bin/python scripts/export_seed.py
scp -P 2222 findmy_seed.txt root@192.168.0.242:/mnt/us/findmy_seed.txt
```

Then run `./esp32-findmy-integration/.venv/bin/python scripts/status.py` to check decrypted reports, and `./esp32-findmy-integration/scripts/logout.sh` when finished to clear local Apple session tokens.

## Configuration (`extensions/kindle_findmy/settings.conf`)

| Key | Default | Purpose |
| --- | --- | --- |
| `WAKE_INTERVAL_S` | `900` | Total seconds between burst starts (15 min) |
| `BURST_S` | `60` | Broadcast duration per burst |
| `BURST_INTERVAL_MS` | `100` | Advertising interval during bursts |
| `CONT_INTERVAL_MS` | `1000` | Advertising interval in Continuous mode |
| `TEST_INTERVAL_MS` | `100` | Advertising interval in Test mode |
| `TEST_SECONDS` | `1800` | Duration for Test mode |
| `SEED_FILE` | `/mnt/us/findmy_seed.txt` | On-device P-224 seed path |

## Known Behavior & Caveats

- Because `btmanagerd` exclusively owns `/dev/stpbt`, each burst stops `acsbtfd` and `btmanagerd`, then restores them afterward. In Burst mode, if `powerd state == active` and `BTconnectedDevName` is non-empty, that burst is skipped so active BT audio is not dropped.
- On the Kindle, `/sys/class/rtc/rtc0/wakealarm` wakes the SoC from `mem` suspend reliably to the second; Wi-Fi typically stays off during headless RTC wakes.
- Apple's native Find My app can lag behind `status.py` / OpenTagViewer when displaying the first location pin for a newly created `BeaconStore` item.

## Credits

- Registration host workflow adapted from [`VibeCoderLab/esp32-findmy-integration`](https://github.com/VibeCoderLab/esp32-findmy-integration) (MIT)
- `CoreADI` emulation from [`sacca97/os-findmy-e`](https://github.com/sacca97/os-findmy-e) (GPL-2.0-only), with `<Mac OS X;...>` fix from PR #3
- Key & report library from [`parawanderer/FindMy.py`](https://github.com/parawanderer/FindMy.py)
