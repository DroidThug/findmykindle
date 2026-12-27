#!/bin/sh
# Name: findmykindle
# Icon: data:image/jpeg;base64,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
# Author: DroidThug
# Description: Smart one-tap scriptlet for findmykindle (install, pair, preset, toggle)
# DontUseFBInk
set -eu

EXT_DIR="/mnt/us/extensions/kindle_findmy"
CTRL="${EXT_DIR}/bin/control.sh"
PAIR="${EXT_DIR}/bin/pair_server.sh"
SETTINGS="${EXT_DIR}/settings.conf"
SEED_LOCAL="/var/local/findmy_seed.txt"
SEED_USB="/mnt/us/findmy_seed.txt"
KEY_USB="/mnt/us/haystack.key"
if [ -f "${EXT_DIR}/bin/haystack_beacon" ]; then
    BIN="${EXT_DIR}/bin/haystack_beacon"
else
    BIN="/mnt/us/haystack_beacon"
fi
ENABLED_FLAG="${EXT_DIR}/enabled"

say() {
    echo "$1"
    if command -v eips >/dev/null 2>&1; then
        eips 2 "${2:-30}" "$1" >/dev/null 2>&1 || true
    fi
}

clear_line() {
    if command -v eips >/dev/null 2>&1; then
        eips 2 "$1" "                                              " >/dev/null 2>&1 || true
    fi
}

has_credential() {
    [ -s "$SEED_LOCAL" ] || [ -s "$SEED_USB" ] || [ -s "$KEY_USB" ]
}

is_running() {
    [ -f "$ENABLED_FLAG" ] || pidof haystack_beacon >/dev/null 2>&1
}

batt_pct() {
    cat /sys/class/power_supply/bd71827_bat/capacity 2>/dev/null || echo "?"
}

do_install() {
    echo "Checking dependencies..."
    if [ -e /dev/stpbt ]; then
        echo "  [OK] /dev/stpbt (MediaTek HCI)"
    elif [ -e /dev/ttymxc2 ]; then
        echo "  [MISSING] /dev/stpbt (found Broadcom /dev/ttymxc2 — needs UART backend)"
    else
        echo "  [MISSING] /dev/stpbt (no supported BLE radio found)"
    fi
    for cmd in rtcwake nc; do
        if command -v "$cmd" >/dev/null 2>&1; then
            echo "  [OK] $cmd"
        else
            echo "  [WARN] $cmd not found"
        fi
    done
    if command -v iptables >/dev/null 2>&1; then
        echo "  [OK] iptables"
    else
        echo "  [WARN] iptables not found (pairing port 8787 will not be managed)"
    fi
    if [ -x /mnt/us/extensions/kterm/bin/kterm ]; then
        echo "  [OK] kterm"
    else
        echo "  [WARN] kterm not found (recommended for interactive menu & pairing)"
    fi
    if [ ! -f "$BIN" ]; then
        say "findmykindle: missing $BIN" 30
        say "Copy release files to /mnt/us/ first." 32
        exit 1
    fi
    chmod +x "$BIN" 2>/dev/null || true
    if [ -f "$CTRL" ]; then
        chmod +x "$CTRL" 2>/dev/null || true
    fi
    if [ -f "$PAIR" ]; then
        chmod +x "$PAIR" 2>/dev/null || true
    fi
    if [ ! -f "$CTRL" ]; then
        say "findmykindle: missing extension in $EXT_DIR" 30
        exit 1
    fi
    # Move any USB-staged seed off /mnt/us/ into /var/local/ (0600)
    if [ -s "$SEED_USB" ] && [ ! -s "$SEED_LOCAL" ]; then
        umask 077
        cp "$SEED_USB" "${SEED_LOCAL}.tmp"
        chmod 600 "${SEED_LOCAL}.tmp"
        mv "${SEED_LOCAL}.tmp" "$SEED_LOCAL"
        rm -f "$SEED_USB"
    fi
    say "findmykindle: installed OK" 30
}

do_pair() {
    if [ ! -x "$PAIR" ]; then
        say "findmykindle: pair_server.sh missing" 30
        exit 1
    fi
    exec /bin/sh "$PAIR"
}

do_preset() {
    burst="${1:-60}"
    wake="${2:-900}"
    if [ ! -x "$CTRL" ]; then
        say "findmykindle: not installed" 30
        exit 1
    fi
    /bin/sh "$CTRL" set-preset "$burst" "$wake"
    say "findmykindle: preset ${burst}s / ${wake}s" 30
}

do_status() {
    b="$(batt_pct)"
    if is_running; then
        say "findmykindle: ON (batt ${b}%)" 30
    else
        say "findmykindle: OFF (batt ${b}%)" 30
    fi
    if [ -f "$SETTINGS" ]; then
        grep -E '^(BURST_S|WAKE_INTERVAL_S)=' "$SETTINGS" 2>/dev/null || true
    fi
}

do_toggle() {
    b="$(batt_pct)"
    clear_line 30
    clear_line 32
    if is_running; then
        /bin/sh "$CTRL" stop
        say "findmykindle: STOPPED (batt ${b}%)" 30
    else
        /bin/sh "$CTRL" start-burst
        say "findmykindle: ENABLED (batt ${b}%)" 30
    fi
}

do_menu() {
    while true; do
        b="$(batt_pct)"
        if is_running; then
            st="ON"
        else
            st="OFF"
        fi
        preset="60s / 900s"
        awake_st="OFF"
        if [ -f "$SETTINGS" ]; then
            bs="$(grep '^BURST_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 60)"
            ws="$(grep '^WAKE_INTERVAL_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 900)"
            pa="$(grep '^PAUSE_WHILE_AWAKE=' "$SETTINGS" 2>/dev/null | cut -d= -f2 | tr -d ' \r\t' || echo 0)"
            preset="${bs}s / ${ws}s"
            [ "$pa" = "1" ] && awake_st="ON"
        fi
        clear 2>/dev/null || true
        echo "=================================="
        echo "  findmykindle   [${st}]"
        echo "  Battery: ${b}%   Preset: ${preset}"
        echo "=================================="
        echo "  1) Enable / Disable (Toggle)"
        echo "  2) Receive Key (Pairing Server)"
        echo "  3) Burst Preset"
        echo "  4) Install / Repair"
        echo "  5) Status"
        echo "  6) Use current Wi-Fi as Home"
        echo "  7) Pause while awake [${awake_st}]"
        echo "  0) Exit"
        echo "=================================="
        printf "Choose [0-7]: "
        read -r choice || break
        case "$choice" in
            1)
                echo ""
                do_toggle || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            2)
                echo ""
                if /bin/sh "$PAIR"; then
                    exit 0
                else
                    printf "\nPress Enter..."
                    read -r _ || true
                fi
                ;;
            3)
                echo ""
                echo "  1) 30s / 5m  (Fast)"
                echo "  2) 60s / 15m (Balanced)"
                echo "  3) 60s / 30m (Battery Saver)"
                printf "Preset [1-3]: "
                read -r pchoice || true
                case "$pchoice" in
                    1) do_preset 30 300 || true ;;
                    2) do_preset 60 900 || true ;;
                    3) do_preset 60 1800 || true ;;
                esac
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            4)
                echo ""
                do_install || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            5)
                echo ""
                do_status || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            6)
                echo ""
                if [ -x "$CTRL" ]; then
                    /bin/sh "$CTRL" set-home-ssid || true
                else
                    echo "Install first (option 4)."
                fi
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            7)
                echo ""
                if [ -x "$CTRL" ]; then
                    /bin/sh "$CTRL" toggle-awake-pause || true
                else
                    echo "Install first (option 4)."
                fi
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            0|q|Q)
                break
                ;;
        esac
    done
}

KTERM="/mnt/us/extensions/kterm/bin/kterm"
ACTION="${1:-auto}"
case "$ACTION" in
    menu)
        do_menu
        ;;
    install)
        do_install
        ;;
    pair)
        do_pair
        ;;
    preset)
        do_preset "${2:-60}" "${3:-900}"
        ;;
    status)
        do_status
        ;;
    toggle)
        do_toggle
        ;;
    auto)
        if [ -x "$KTERM" ] && [ ! -t 1 ]; then
            exec "$KTERM" -e "/bin/sh $0 menu" -k 1 -o U -s 7
        fi
        if [ ! -x "$CTRL" ] || [ ! -f "$BIN" ]; then
            do_install
        fi
        if ! has_credential; then
            do_pair
        fi
        do_toggle
        ;;
    *)
        echo "Usage: $0 [auto|menu|install|pair|preset <burst_s> <wake_s>|status|toggle]"
        exit 1
        ;;
esac
