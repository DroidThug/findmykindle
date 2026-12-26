# Device Compatibility

`findmykindle` currently targets **jailbroken MediaTek-based Kindles** that expose raw HCI H4 over `/dev/stpbt` (`wmt_cdev_bt`) and manage Bluetooth via `btmanagerd` / `acsbtfd`.

> **Honest status:** Only the **Kindle Paperwhite 11th Gen (PW5)** has been verified on real hardware so far. Every other row below is marked explicitly as **Untested** or **Needs backend work**.

## Verified on Hardware

| Model | Gen / Year | SoC / BT Stack | Firmware Tested | Status |
| --- | --- | --- | --- | --- |
| **Kindle Paperwhite 5** (`Bellatrix`) | 11th Gen (2021) | MediaTek `MT8110` / `MT8512` (`/dev/stpbt`, raw HCI H4) | `5.18.2` (`4.9.77-lab126`) | **Verified** — 19h+ continuous Upstart run, 141 Find My reports in 14h, live battery, real `mem` suspend → RTC wake. See [BATTERY_IMPACT.md](BATTERY_IMPACT.md). |

## Likely Compatible (Untested — MediaTek + Bluetooth)

These models use the same MediaTek `MT8110` / `MT8113` lineage with built-in Bluetooth. Compatibility is **expected but not yet confirmed** on physical hardware (submit a PR or issue if you test one!):

| Model | Gen / Year | SoC | Bluetooth | Notes |
| --- | --- | --- | --- | --- |
| Kindle Paperwhite 5 Signature Edition | 11th Gen (2021) | MediaTek `MT8110` / `MT8113` | Yes | Same board family as PW5 (`Bellatrix`). |
| Kindle Basic (2022 / 2024) | 11th Gen | MediaTek `MT8110` / `MT8113` | Yes | Check `/dev/stpbt` and `btmanagerd` before running. |
| Kindle Paperwhite 6 | 12th Gen (2024) | MediaTek `MT8113` | Yes (BT 5.1) | On firmware `5.19.3+`, use **KUAL Next** or `scriptlets/findmykindle.sh`. |
| Kindle Scribe | 1st Gen (2022) & newer | MediaTek `MT8113` | Yes | On firmware `5.19.3+`, use **KUAL Next** or `scriptlets/findmykindle.sh`. |
| Kindle Colorsoft | 2024 | MediaTek `MT8113` | Yes | On firmware `5.19.3+`, use **KUAL Next** or `scriptlets/findmykindle.sh`. |

## Requires Backend Work (Older NXP / Freescale + Bluetooth)

These Kindles include Bluetooth hardware (for Audible/VoiceView) but predate the MediaTek `/dev/stpbt` transition, so they likely use a different kernel BT transport (such as BlueZ / `AF_BLUETOOTH` / `hci0` or vendor UART) instead of raw H4 on `/dev/stpbt`:

- Kindle Paperwhite 4 (10th Gen, 2018)
- Kindle Basic (10th Gen, 2019)
- Kindle Oasis 1 / 2 / 3 (8th–10th Gen, 2016–2019)
- Older Bluetooth-enabled Kindles (verify `/dev/stpbt` vs. `hci0` first)

`haystack_beacon.c` would need an `AF_BLUETOOTH` / `hci0` backend added to support these models.

## Not Supported

- **Kindles without Bluetooth hardware** (e.g., Paperwhite 1/2/3, Voyage, Basic 7th/8th Gen, Kindle Keyboard/Touch) — no BLE radio to advertise from.
- **Non-jailbroken Kindles** — requires root access to `/dev/stpbt`, Upstart, and `/var/local/`.

## How to Check Your Device

Over SSH (or `kterm`), check:

```sh
ls -l /dev/stpbt                      # Present on MediaTek /dev/stpbt Kindles
status btmanagerd acsbtfd             # Expected service names
ls /sys/class/power_supply/*/capacity # Auto-detected by haystack_beacon
```

- **Firmware `5.19.3+` launcher note:** Amazon removed the legacy Java APIs used by classic KUAL. Use **KUAL Next** (reads our existing `config.xml` + `menu.json`) or the standalone **`scriptlets/findmykindle.sh`** scriptlet in `/documents/`.
