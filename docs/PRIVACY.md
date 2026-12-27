# Privacy & DULT Considerations

`findmykindle` is intended strictly for locating your own Kindle.

## How your data is handled

- The beacon seed stays on the Kindle at `/var/local/findmy_seed.txt` (`chmod 600`, off USB mass storage).
- Your Apple Account password is not saved to disk. Saved sessions (`session.json`) only keep the tokens needed to fetch reports; registering a new item prompts you to re-enter your password in memory.
- There is no telemetry or third-party relay. Location reports are fetched directly from Apple's servers and decrypted locally on your computer.
- Before lending, selling, or giving away your Kindle, stop the service from the `findmykindle` menu, delete `/var/local/findmy_seed.txt`, and remove the item from Apple Find My (if registered).

## Non-connectable BLE & DULT

Official Apple AirTags and Find My accessories implement the IETF **Detecting Unwanted Location Trackers (DULT)** protocol and a connectable Bluetooth GATT service:

- When an owner's iPhone is nearby, it silently connects over a bonded BLE link (SMP) to keep the tracker in **near-owner mode** (15-minute MAC/key rotation).
- When separated from the owner, the tracker slows rotation to **24 hours**, advertises separated/DULT payloads (`0xFCB2` service data), and exposes a GATT service for owner lookup and "Play Sound."

`findmykindle` cannot reproduce that handshake on a Kindle:

- Kindle kernels ship without BlueZ (`# CONFIG_BT is not set`), so the beacon writes raw HCI H4 packets directly to `/dev/stpbt` as a non-connectable broadcaster.
- Implementing L2CAP/ATT/GATT/SMP on raw HCI H4 would fight `btmanagerd` continuously and hurt battery life.
- Even with a full GATT stack, iOS will not auto-connect in the background because the Kindle has not completed Apple's official Find My BLE bonding flow (MFi / software auth tokens).
- A Kindle also has no buzzer or speaker for a remote "Play Sound" alert.

Because of this, `findmykindle` does **not** implement the DULT GATT service or an automatic near-owner / separated state machine.

## Why 15-minute rotation is the default

In **Apple Find My** mode (`--seed findmy_seed.txt`), the beacon rotates its P-224 key and BLE MAC every 15 minutes. Switching unconditionally to 24-hour rotation on a broadcast-only device has real downsides:

- **Owner privacy:** a static BLE MAC for 24 hours makes the Kindle trivially correlatable by any passive BLE scanner.
- **False alerts on your own phone:** without an owner-proximity bond, a broadcast-only tracker cannot tell when you are carrying your own Kindle.

In **Custom Key** mode, you can choose between:

- **Rolling (15-min, default):** writes `findmy_seed.txt` + `accessory.json` for rolling-capable clients (OpenTagViewer, `FindMy.py`, and this app). Uses the same 15-minute rotation as Apple Find My mode without CloudKit registration.
- **Static (single key):** writes `haystack.key` + `kindle.keys` for legacy single-key clients (classic OpenHaystack). Because it does not rotate, nearby scanners can correlate that MAC over time and your own phone may treat it as an unknown tracker.

## Practical mitigations

- **`HOME_SSID` pacing (built in):** checks the current Wi-Fi SSID only while the Kindle is already awake and slows burst cadence at home (`HOME_WAKE_INTERVAL_S`) without adding extra Wi-Fi wakes.
- **Easy pause/removal:** stop broadcasting anytime from the `findmykindle` menu before handing the device to someone else, and wipe `/var/local/findmy_seed.txt` before selling or transferring it.
- **Visible device:** unlike a hidden coin tag, a Kindle is a large e-reader with a screen where the `findmykindle` scriptlet/menu is clearly visible in the library.
- **Physical limit:** because there is no DULT GATT service, keep it on your own devices only.

## References

- [IETF DULT Accessory Protocol draft](https://datatracker.ietf.org/wg/dult/documents/)
- [docs/ARCHITECTURE.md](ARCHITECTURE.md)
