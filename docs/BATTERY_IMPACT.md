# Battery Impact — Kindle Paperwhite 11th Gen (PW5)

Measured live on a jailbroken **Kindle Paperwhite 11th Gen (PW5)** running `findmykindle` under Upstart supervision across deep `mem` suspend.

## Test Configuration

| Parameter | Value |
| --- | --- |
| **Device** | Kindle Paperwhite 11th Gen (PW5, `MT8110 Bellatrix`) |
| **Kernel / Firmware** | `4.9.77-lab126` / `5.18.2` |
| **Radio** | MediaTek `MT8512 / Connsys soc2_1` (`/dev/stpbt`, raw HCI H4) |
| **Supervision** | Upstart (`findmykindle.conf`, single PID `25249`, 0 restarts) |
| **Preset** | `BURST_S=60`, `WAKE_INTERVAL_S=900` (15 min), `BURST_INTERVAL_MS=100` |
| **Key Rotation** | On-device `secp224r1` (`derive_p224.c`) from `/var/local/findmy_seed.txt` |
| **Battery Source** | `/sys/class/power_supply/bd71827_bat/capacity` (whole-percent integer) |

## Measured Results (`60s` burst / `15 min` sleep)

| Elapsed | Battery | Drop | Drain Rate | Est. Daily | Est. Full Charge | Key Index |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `0.00 h` | `40%` | `0%` | — | — | — | `~idx 13` |
| `12.04 h` | `37%` | `3%` | **`0.25%/hr`** | `~6.0%/day` | `~16.7 days` | `idx 61` |
| `16.06 h` | `36%` | `4%` | **`0.25%/hr`** | `~6.0%/day` | `~16.7 days` | `idx 77` |
| `19.07 h` | `35%` | `5%` | **`0.26%/hr`** | `~6.3%/day` | `~15.9 days` | `idx 89` |
| `~45.0 h` | `29%` | `11%` | **`0.24%/hr`** | **`~5.9%/day`** | **`~17.0 days`** | `idx 193` |

- **Wake reliability:** **100%** — ran ~181 consecutive 15-minute bursts (`idx 12` → `idx 193`, stopped cleanly on signal when opening pairing) with zero crashes and `status: 0x00 (OK)` on every HCI command.
- **Battery tier transitions:** automatically stepped `0x40` (Medium, 32%) → `0x80` (Low, 29%).
- **Note:** Total drain includes the Kindle's normal idle / deep-sleep baseline (not isolated beacon-only draw), since `bd71827_bat/capacity` reports whole percents.
- **Cosmetic log note:** `rtcwake: write error: Invalid argument` appears on wake, though the kernel RTC wakealarm (`alarm=<epoch>`) is set and fires on schedule.

## Reporting Quality (`60s / 15 min`)

Queried directly against rotated P-224 keys (14h window, 65 keys):

- **Total decrypted Apple Find My reports:** **`141`**
- **Overnight streak (`21:22` → `04:40 IST`):** **30 / 30 consecutive 15-minute bursts hit (0% loss)**
- **Morning bursts (`06:09` → `08:25 IST`):** resumed automatically (`06:09`, `06:40`, `07:40`, `08:25`); the `04:40–06:09` gap reflects nearby Apple devices not uploading rather than missed Kindle bursts.
- **Typical accuracy:** `33–100m` (mostly `50–85m`)
- **Battery tier encoding:** accurately transitioned `0x80` (Low) → `0x40` (Medium) once charged.

## Isolated Beacon TX Current (Live Fuel-Gauge A/B Test)

Measured via `/sys/class/power_supply/bd71827_bat/{current_now,voltage_now}` (1s sampling, `1702 mAh` pack):

| Phase | Samples | Mean | Median | Avg Voltage |
| --- | ---: | ---: | ---: | ---: |
| **Idle baseline (`BASE`)** | 30 | `33.21 mA` | `30.47 mA` | `3.814 V` |
| **Active TX (`haystack_beacon`, 100 ms)** | 30 | `46.66 mA` | `44.29 mA` | `3.810 V` |
| **Post-TX recovery (`POST`)** | 30 | `33.98 mA` | `31.97 mA` | `3.813 V` |

- **Isolated BLE TX delta:** **`+13.5 mA` (`+51.4 mW`)** median (`+13.1 mA` / `+49.8 mW` mean).

### Projected Beacon-TX-Only Cost (`1702 mAh` pack, excluding idle/wake baseline)

| Preset | Duty Cycle | mAh / day | % / day | % / hr |
| --- | ---: | ---: | ---: | ---: |
| **`60s / 15m` (default)** | `6.67%` | **`21.6 mAh`** | **`1.27%`** | **`0.053%`** |
| `30s / 15m` | `3.33%` | `10.8 mAh` | `0.63%` | `0.026%` |
| `60s / 30m` | `3.33%` | `10.8 mAh` | `0.63%` | `0.026%` |
| Continuous | `100%` | `323.7 mAh` | `19.02%` | `0.792%` |

## Power Budget & Tuning Notes

Comparing the isolated TX cost (`0.053%/hr`) against the measured overnight total (`0.25%/hr`):

- **~79% (`~0.197%/hr` / `~4.7%/day`)** is the Kindle's own idle / deep-sleep + periodic wake/BT-restart baseline.
- **~21% (`~0.053%/hr` / `~1.3%/day`)** is the BLE advertising itself.

### Shrinking burst (`30s / 15m`) vs. stretching interval (`60s / 30m`)

- **`30s / 15m`** only cuts the TX portion (`0.053%/hr` → `0.026%/hr`), saving **`~0.63%/day`** total — so it will **not** halve total drain to `0.125%/hr` — while giving nearby Apple devices half the time to catch a burst.
- **`60s / 30m`** cuts **both** TX (`~0.63%/day`) and per-wake/BT-restart overhead in half while preserving the proven 60s broadcast window.

For most users, the default **`60s / 15m`** preset hits the sweet spot: **~1.3%/day beacon TX** (~6.0%/day total including idle) with near-100% 15-minute reporting reliability.
