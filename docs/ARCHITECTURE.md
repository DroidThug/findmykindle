# Architecture

`findmykindle` has two parts: a cross-platform Rust host (`host-rs/`, with a Tauri v2 desktop app and CLI) and a lightweight static C beacon running on the Kindle (`src/`).

## System Overview

```text
+----------------------------------+       Wi-Fi (one-shot PIN)       +-----------------------------+
| Host Desktop App (Tauri v2)      | -------------------------------> | Kindle (MediaTek /dev/stpbt)|
|  - Home (Devices & 7d Status)    |       POST :8787 /seed or /key   |  - findmykindle.sh (kterm)  |
|  - Add Device (4-step wizard)    |                                  |  - control.sh + Upstart     |
|  - Settings (Apple Account/Keys) |                                  |  - haystack_beacon (C)      |
+----------------------------------+                                  |  - derive_p224.c (P-224)    |
                 ^                                                    +-----------------------------+
                 |  Encrypted reports                                                |
                 |  (battery tier + Maps link)                        BLE Adv        |
                 |                                                    (0x004C, 0x12) v
+----------------------------------+                                  +-----------------------------+
| Apple Find My Servers            | <------------------------------- | Nearby Apple Devices        |
+----------------------------------+       Encrypted upload           +-----------------------------+
```

## Burst & Sleep Cycle (`control.sh`)

```text
Upstart starts _burst-loop
        |
        v
[powerd active & BT connected?] -- Yes --> log skip & wait
        |
        No
        v
1. Stop acsbtfd & btmanagerd (via initctl)
2. Save & raise preventScreenSaver (if sleeping)
3. Run haystack_beacon (derive 15m P-224 key + 2-bit battery tier)
4. Restore btmanagerd, acsbtfd & preventScreenSaver
        |
        v
Arm /sys/class/rtc/rtc0/wakealarm via rtcwake
        |
        v
Wait; powerd suspends to mem when idle
        |
        +--- Timer expires / RTC IRQ wakes SoC ---> (repeat)
```

## Key Security Boundaries

- **Kindle seed storage:** `/var/local/findmy_seed.txt` (`chmod 600`), kept off USB Mass Storage.
- **Pairing receiver (`pair_server.sh`):** one-shot HTTP server on port `8787`, gated by a random 6-digit PIN, opens/closes a temporary `iptables` rule, writes atomically (`0600`), auto-starts burst mode, and exits.
- **Desktop app storage:** `~/Library/Application Support/findmykindle/` (or platform equivalent) holds `CoreADI.x86_64`, `machine.json` (`FINDKINDLExx` virtual Mac), `session.json`, `devices.json`, and `registration.json` — all `0600`.
- **CloudKit registration:** strictly CREATE-only (`save_semantics = 2`), checks `baseline_ids` before writing, and uses a single-attempt checkpoint (`recovery-blocked.json`) before keychain recovery.
