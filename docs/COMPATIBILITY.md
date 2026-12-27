# Device Compatibility

`findmykindle` currently targets **jailbroken MediaTek-based Kindles** that expose raw HCI H4 over `/dev/stpbt` (`wmt_cdev_bt`) and manage Bluetooth via `btmanagerd` / `acsbtfd`.

> **Honest status:** Only the **Kindle Paperwhite 11th Gen (PW5)** has been verified on real hardware so far. Every other row below is marked explicitly as **Untested** or **Needs backend work**.

## Verified on Hardware

| Model | Gen / Year | SoC / BT Stack | Firmware Tested | Status |
| --- | --- | --- | --- | --- |
| **Kindle Paperwhite 5** (`Bellatrix`) | 11th Gen (2021) | MediaTek `MT8110` / `MT8512` (`/dev/stpbt`, raw HCI H4) | `5.18.2` (`4.9.77-lab126`) | **Verified** — ~45h continuous Upstart run (`~181` bursts, `0.24%/hr`), 141 Find My reports in 14h, live battery, real `mem` suspend → RTC wake. See [BATTERY_IMPACT.md](BATTERY_IMPACT.md). |

## Likely Compatible (Untested — MediaTek + `/dev/stpbt`)

These models are confirmed **MediaTek** (`/dev/stpbt`, `wmt_cdev_bt.ko`) by real-world reports in [`zampierilucas/kindle-hid-passthrough`](https://github.com/zampierilucas/kindle-hid-passthrough/blob/main/docs/compatibility.md). Compatibility with `findmykindle` is **expected but not yet confirmed** on physical hardware (submit a report using `scripts/probe_kindle.sh --hci-test`!):

| Model | Gen / Year | SoC / BT | Notes |
| --- | --- | --- | --- |
| Kindle Paperwhite 5 Signature Edition | 11th Gen (2021) | MediaTek (`/dev/stpbt`) | Same board family as PW5 (`Bellatrix`). |
| Kindle Basic 4 (`KT5`) | 11th Gen (2022) | MediaTek (`/dev/stpbt`) | Reported working with BLE via `/dev/stpbt`. |
| Kindle Scribe | 1st Gen (2022) & newer | MediaTek (`/dev/stpbt`) | On firmware `5.19.3+`, use **`scriptlets/findmykindle.sh`** (or **KUAL Next**). |
| Kindle Basic 5 (`KT6`) | 11th/12th Gen (2024) | MediaTek (`/dev/stpbt`) | On firmware `5.19.3+`, use **`scriptlets/findmykindle.sh`** (or **KUAL Next**). |
| Kindle Paperwhite 6 & PW6 SE | 12th Gen (2024) | MediaTek (`/dev/stpbt`) | On firmware `5.19.3+`, use **`scriptlets/findmykindle.sh`** (or **KUAL Next**). |
| Kindle Colorsoft | 2024 | MediaTek (`/dev/stpbt`) | On firmware `5.19.3+`, use **`scriptlets/findmykindle.sh`** (or **KUAL Next**). |

> **Regional UI-disabled Bluetooth:** Even on marketplaces where Amazon hides Bluetooth in the Kindle Settings UI (e.g., India), the physical radio is still present. As root, `findmykindle` drives `/dev/stpbt` (and `/usr/bin/wmt_cli bluetooth on`) directly without needing the UI toggle.

## Requires Backend Work (8th–10th Gen Broadcom UART — `/dev/ttymxc2`)

Confirmed **Broadcom** (`/dev/ttymxc2`, `bsa_server`) by [`zampierilucas/kindle-hid-passthrough`](https://github.com/zampierilucas/kindle-hid-passthrough/blob/main/docs/compatibility.md):

- Kindle Basic 2 (2016, `KT3`)
- Kindle Oasis 1 (2016, kernel `3.0.35`)
- Kindle Oasis 2 (2017)
- Kindle Paperwhite 4 (2018)
- Kindle Basic 3 (2019, `Rex`)
- Kindle Oasis 3 (2019)

`haystack_beacon.c` would need a `/dev/ttymxc2` UART warm-handoff backend (`lipc-set-prop com.lab126.btfd BTenable 1:1`, wait for `bsa_server`, `SIGSTOP btd`, `SIGKILL bsa_server`, keep `/proc/bluetooth/sleep/btwake` awake, send H4 commands, `SIGCONT`/`initctl restart btd` on exit).

## Not Supported

- **Kindles without Bluetooth hardware** (e.g., Paperwhite 1/2/3, Voyage, Kindle Keyboard/Touch, Basic 7th Gen) — no BLE radio to advertise from.
- **Non-jailbroken Kindles** — requires root access to `/dev/stpbt`, Upstart, and `/var/local/`.

## How to Check Your Device

Run the read-only probe script over SSH (or `kterm`) and paste its output into a [**Compatibility Report** issue](https://github.com/DroidThug/findmykindle/issues/new?template=compatibility-report.yml):

```sh
sh scripts/probe_kindle.sh            # strictly read-only
sh scripts/probe_kindle.sh --hci-test # optional 5s dummy-key HCI/BLE smoke test (restarts BT)
```

Or run the quick checks manually:

```sh
ls -l /dev/stpbt /dev/ttymxc2 2>/dev/null # /dev/stpbt = MediaTek (supported); /dev/ttymxc2 = Broadcom UART (needs backend)
status btmanagerd acsbtfd bsa_server 2>/dev/null
ls /sys/class/power_supply/*/capacity     # Auto-detected by haystack_beacon
```

- **Firmware `5.19.3+` launcher note:** Amazon removed the legacy Java APIs used by classic KUAL. Use **KUAL Next** (reads our existing `config.xml` + `menu.json`) or the standalone **`scriptlets/findmykindle.sh`** scriptlet in `/documents/`.
