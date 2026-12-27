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
BIN="/mnt/us/haystack_beacon"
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
        if [ -f "$SETTINGS" ]; then
            bs="$(grep '^BURST_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 60)"
            ws="$(grep '^WAKE_INTERVAL_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 900)"
            preset="${bs}s / ${ws}s"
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
        echo "  0) Exit"
        echo "=================================="
        printf "Choose [0-5]: "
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
