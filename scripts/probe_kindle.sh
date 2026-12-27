#!/bin/sh
# Hardware & Bluetooth compatibility probe for jailbroken Kindles.
# Default mode is strictly read-only (zero changes, zero secrets).
# Pass --hci-test to also run a brief 5s HCI / BLE advertising smoke test on /dev/stpbt
# (temporarily stops btmanagerd/acsbtfd and restores them on exit).
set -u

DO_HCI_TEST=0
if [ "${1:-}" = "--hci-test" ]; then
    DO_HCI_TEST=1
fi

echo "=== findmykindle compatibility probe ==="
echo "Firmware:"
cat /etc/version.txt 2>/dev/null || cat /etc/prettyversion.txt 2>/dev/null || echo "  (unknown)"
echo "Kernel: $(uname -a)"
echo "Board / Hardware:"
grep -E '^(Hardware|Model|Model name|model name)' /proc/cpuinfo 2>/dev/null | head -n 4 || true

echo "BT Device Nodes:"
ls -l /dev/stpbt /dev/ttymxc2 /dev/hci* 2>/dev/null || echo "  (none found)"

echo "BT Services:"
for svc in btmanagerd acsbtfd bsa_server btd bluetoothd; do
    status "$svc" 2>/dev/null || true
done
ps w 2>/dev/null | grep -E 'bsa_server|btd|btmanagerd|acsbtfd' | grep -v grep | head -n 6 || true
echo "BT Kernel Modules:"
grep -E 'wmt_cdev_bt|bt_drv|btusb|hci_uart' /proc/modules 2>/dev/null || echo "  (none loaded)"
[ -x /usr/bin/wmt_cli ] && echo "  wmt_cli: yes" || echo "  wmt_cli: no"
echo "BT Proc Nodes:"
ls -l /proc/bluetooth/btenable /proc/bluetooth/sleep/* 2>/dev/null || echo "  (none)"

echo "Battery sysfs:"
FOUND_BATT=0
for cap in /sys/class/power_supply/*/capacity; do
    if [ -r "$cap" ]; then
        FOUND_BATT=1
        echo "  $cap = $(cat "$cap" 2>/dev/null || echo '?')%"
    fi
done
[ "$FOUND_BATT" = "0" ] && echo "  (none readable)"

echo "Tools:"
command -v rtcwake >/dev/null 2>&1 && echo "  rtcwake: yes" || echo "  rtcwake: no"
command -v iptables >/dev/null 2>&1 && echo "  iptables: yes" || echo "  iptables: no"
command -v nc >/dev/null 2>&1 && echo "  nc: yes" || echo "  nc: no"

echo "Launchers:"
[ -x /mnt/us/extensions/kterm/bin/kterm ] && echo "  kterm: yes" || echo "  kterm: no"
[ -d /mnt/us/extensions/KUAL ] && echo "  KUAL ext: yes" || echo "  KUAL ext: no"
[ -d /mnt/us/documents ] && echo "  documents/: yes" || echo "  documents/: no"

if [ "$DO_HCI_TEST" = "1" ]; then
    echo "=== HCI / BLE smoke test (5s, dummy key) ==="
    BIN=""
    if [ -f /mnt/us/extensions/kindle_findmy/bin/haystack_beacon ]; then
        BIN="/mnt/us/extensions/kindle_findmy/bin/haystack_beacon"
    elif [ -f /mnt/us/haystack_beacon ]; then
        BIN="/mnt/us/haystack_beacon"
    fi

    if [ ! -e /dev/stpbt ]; then
        echo "SKIP: /dev/stpbt not present (Broadcom /dev/ttymxc2 backend not yet supported)."
    elif [ -z "$BIN" ]; then
        echo "SKIP: haystack_beacon binary not found in /mnt/us/extensions/kindle_findmy/bin/ or /mnt/us/."
    else
        TMP_BIN="/tmp/findmy_probe_beacon"
        TMP_SEED="/tmp/findmy_probe_seed.txt"
        BT_RESTART=0
        cleanup_hci() {
            rm -f "$TMP_BIN" "$TMP_SEED"
            if [ "$BT_RESTART" = "1" ]; then
                start btmanagerd >/dev/null 2>&1 || true
                start acsbtfd >/dev/null 2>&1 || true
            fi
        }
        trap cleanup_hci EXIT INT TERM

        cp "$BIN" "$TMP_BIN" && chmod +x "$TMP_BIN"
        # Throwaway dummy seed (28-byte master key = 56 hex, 32-byte skn = 64 hex)
        printf '%s %s %s\n' "$(date +%s)" \
            "00000000000000000000000000000000000000000000000000000001" \
            "0000000000000000000000000000000000000000000000000000000000000002" > "$TMP_SEED"
        chmod 600 "$TMP_SEED"

        BT_RESTART=1
        stop acsbtfd >/dev/null 2>&1 || true
        stop btmanagerd >/dev/null 2>&1 || true
        sleep 1

        "$TMP_BIN" --seed "$TMP_SEED" --interval-ms 100 --duration 5 2>&1 | grep -E '\[RESET\]|\[SET_RAND_ADDR\]|\[SET_ADV_PARAMS\]|\[SET_ADV_DATA\]|\[ADV_ENABLE_|status:|Broadcasting|error|fail' || true
        echo "HCI_TEST_DONE"
    fi
fi

echo "=== end probe ==="
