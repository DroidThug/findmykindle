#!/bin/sh
# Name: findmykindle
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

ACTION="${1:-auto}"
case "$ACTION" in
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
        if [ ! -x "$CTRL" ] || [ ! -f "$BIN" ]; then
            do_install
        fi
        if ! has_credential; then
            do_pair
        fi
        do_toggle
        ;;
    *)
        echo "Usage: $0 [auto|install|pair|preset <burst_s> <wake_s>|status|toggle]"
        exit 1
        ;;
esac
