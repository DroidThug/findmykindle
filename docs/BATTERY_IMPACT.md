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
| `16.06 h` | `36%` | `4%` | **`0.25%/hr`** | **`~6.0%/day`** | **`~16.7 days`** | `idx 77` |

- **Wake reliability:** **100%** — every single burst logged at `901–906s` cadence with zero missed RTC wakes, zero crashes, and `status: 0x00 (OK)` on every HCI command.
- **Note:** Total drain includes the Kindle's normal idle / deep-sleep baseline (not isolated beacon-only draw), since `bd71827_bat/capacity` reports whole percents.
- **Cosmetic log note:** `rtcwake: write error: Invalid argument` appears on wake, though the kernel RTC wakealarm (`alarm=<epoch>`) is set and fires on schedule.

## Reporting Quality (`60s / 15 min`)

Queried directly against rotated P-224 keys (14h window, 65 keys):

- **Total decrypted Apple Find My reports:** **`141`**
- **Overnight streak (`21:22` → `04:40 IST`):** **30 / 30 consecutive 15-minute bursts hit (0% loss)**
- **Morning bursts (`06:09` → `08:25 IST`):** resumed automatically (`06:09`, `06:40`, `07:40`, `08:25`); the `04:40–06:09` gap reflects nearby Apple devices not uploading rather than missed Kindle bursts.
- **Typical accuracy:** `33–100m` (mostly `50–85m`)
- **Battery tier encoding:** accurately transitioned `0x80` (Low) → `0x40` (Medium) once charged.

## Power Budget & Tuning Notes

The measured `~0.25%/hr` combines three components:

1. **Idle baseline** — Kindle `mem` suspend, RAM refresh, and background services (typically `~0.08–0.15%/hr` on its own).
2. **Per-wake overhead** — RTC wakeup, stopping/restarting `btmanagerd` and `acsbtfd`, spawning `haystack_beacon`, and deriving the P-224 key.
3. **BLE TX** — 60 seconds of advertising at 100 ms interval.

### Shrinking burst (`30s / 15m`) vs. stretching interval (`60s / 30m`)

- **`30s / 15m`** only halves component #3 (BLE TX), so it will **not** halve total drain to `0.125%/hr` — expect roughly `~0.16–0.21%/hr`, with a smaller window to catch nearby Apple devices.
- **`60s / 30m`** halves **both** #2 (wake/BT-restart overhead) and #3 (TX) while preserving the proven 60s broadcast window.

For most users, the default **`60s / 15m`** preset hits a strong balance: ~16+ days per charge with near-100% 15-minute reporting reliability.
