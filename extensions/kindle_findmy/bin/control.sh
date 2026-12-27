#!/bin/sh
set -u

EXT_DIR="/mnt/us/extensions/kindle_findmy"
[ -f "$EXT_DIR/settings.conf" ] && . "$EXT_DIR/settings.conf"

WAKE_INTERVAL_S="${WAKE_INTERVAL_S:-900}"
BURST_S="${BURST_S:-60}"
BURST_INTERVAL_MS="${BURST_INTERVAL_MS:-100}"
CONT_INTERVAL_MS="${CONT_INTERVAL_MS:-1000}"
TEST_INTERVAL_MS="${TEST_INTERVAL_MS:-100}"
TEST_SECONDS="${TEST_SECONDS:-1800}"
SEED_FILE="${SEED_FILE:-/mnt/us/findmy_seed.txt}"

if [ -f "$EXT_DIR/bin/haystack_beacon" ]; then
    SRC_BIN="$EXT_DIR/bin/haystack_beacon"
else
    SRC_BIN="/mnt/us/haystack_beacon"
fi
RUN_BIN="/tmp/haystack_beacon"
LOG="/tmp/haystack.log"
PIDFILE="/tmp/kindle_findmy.pid"
LOCKDIR="/tmp/kindle_findmy.lock"
FLAG_FILE="$EXT_DIR/enabled"
UPSTART_CONF="/etc/upstart/findmykindle.conf"
HOME_STATE_FILE="/tmp/kindle_findmy_home"
HOME_SSID="${HOME_SSID:-}"
HOME_WAKE_INTERVAL_S="${HOME_WAKE_INTERVAL_S:-1800}"
AWAY_WAKE_INTERVAL_S="${AWAY_WAKE_INTERVAL_S:-600}"
PAUSE_WHILE_AWAKE="${PAUSE_WHILE_AWAKE:-0}"

effective_wake_interval() {
    if [ -n "$HOME_SSID" ]; then
        if [ -f "$HOME_STATE_FILE" ] && [ "$(cat "$HOME_STATE_FILE" 2>/dev/null)" = "1" ]; then
            echo "$HOME_WAKE_INTERVAL_S"
            return
        fi
        echo "$AWAY_WAKE_INTERVAL_S"
        return
    fi
    echo "$WAKE_INTERVAL_S"
}

update_home_state() {
    [ -z "$HOME_SSID" ] && return
    if command -v iwgetid >/dev/null 2>&1; then
        SSID="$(iwgetid -r 2>/dev/null || true)"
        if [ -n "$SSID" ]; then
            if [ "$SSID" = "$HOME_SSID" ]; then
                echo 1 > "$HOME_STATE_FILE"
                echo "Home check: ssid='$SSID' -> home=1" >> "$LOG"
            else
                echo 0 > "$HOME_STATE_FILE"
                echo "Home check: ssid='$SSID' -> home=0" >> "$LOG"
            fi
        else
            # Fail-safe to away when Wi-Fi is disconnected so a traveling Kindle never stays stuck on the slower home interval.
            echo 0 > "$HOME_STATE_FILE"
            echo "Home check: ssid='' (disconnected -> fail-safe home=0)" >> "$LOG"
        fi
    fi
}

resolve_seed() {
    if [ -f "$SEED_FILE" ]; then
        echo "$SEED_FILE"
    elif [ -f /var/local/findmy_seed.txt ]; then
        echo /var/local/findmy_seed.txt
    else
        echo /mnt/us/findmy_seed.txt
    fi
}

trim_log() {
    if [ -f "$LOG" ]; then
        SZ="$(wc -c < "$LOG" 2>/dev/null || echo 0)"
        if [ "$SZ" -gt 65536 ]; then
            tail -n 200 "$LOG" > "${LOG}.tmp" 2>/dev/null && mv "${LOG}.tmp" "$LOG" 2>/dev/null || true
        fi
    fi
}

acquire_lock() {
    for _ in 1 2 3 4 5; do
        if mkdir "$LOCKDIR" 2>/dev/null; then
            return 0
        fi
        sleep 1
    done
    return 1
}

release_lock() {
    rmdir "$LOCKDIR" 2>/dev/null || true
}

msg() {
    command -v eips >/dev/null 2>&1 && eips 2 35 "$1                                                  " >/dev/null 2>&1 || true
    echo "$1"
}

ensure_bin() {
    if [ ! -x "$RUN_BIN" ]; then
        cp "$SRC_BIN" "$RUN_BIN" || { msg "FindMy: missing $SRC_BIN"; exit 1; }
        chmod +x "$RUN_BIN"
    fi
}

DID_SET_PSS=0

restore_pss() {
    if [ "$DID_SET_PSS" = "1" ]; then
        lipc-set-prop com.lab126.powerd preventScreenSaver 0 >/dev/null 2>&1 || true
        DID_SET_PSS=0
    fi
}

stop_all() {
    if [ -f "$PIDFILE" ]; then
        PID="$(cat "$PIDFILE" 2>/dev/null || true)"
        [ -n "$PID" ] && kill "$PID" >/dev/null 2>&1 || true
        rm -f "$PIDFILE"
    fi
    killall haystack_beacon >/dev/null 2>&1 || true
    sleep 1
    start btmanagerd >/dev/null 2>&1 || true
    start acsbtfd >/dev/null 2>&1 || true
}

run_burst_loop() {
    trap '' HUP
    trap 'echo "Burst loop exiting (signal/exit) at $(date -u +%s)" >> "$LOG"; killall haystack_beacon >/dev/null 2>&1 || true; restore_pss; start btmanagerd >/dev/null 2>&1 || true; start acsbtfd >/dev/null 2>&1 || true; exit 0' EXIT INT TERM
    while true; do
        trim_log
        PWR_STATE="$(lipc-get-prop com.lab126.powerd state 2>/dev/null || true)"
        [ "$PWR_STATE" = "active" ] && update_home_state
        CUR_WAKE="$(effective_wake_interval)"
        CONN="$(lipc-get-prop com.lab126.btfd BTconnectedDevName 2>/dev/null || true)"
        if [ "$PAUSE_WHILE_AWAKE" = "1" ] && [ "$PWR_STATE" = "active" ]; then
            echo "Skipping burst: PAUSE_WHILE_AWAKE=1 and powerd active" >> "$LOG"
        elif [ "$PWR_STATE" = "active" ] && [ -n "$CONN" ]; then
            echo "Skipping burst: active with BT device connected ($CONN)" >> "$LOG"
        else
            DID_SET_PSS=0
            if [ "$PWR_STATE" != "active" ]; then
                OLD_PSS="$(lipc-get-prop com.lab126.powerd preventScreenSaver 2>/dev/null || echo 0)"
                if [ "$OLD_PSS" != "1" ]; then
                    lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true
                    DID_SET_PSS=1
                fi
            fi
            stop acsbtfd >/dev/null 2>&1 || true
            stop btmanagerd >/dev/null 2>&1 || true
            "$RUN_BIN" --seed "$(resolve_seed)" --interval-ms "$BURST_INTERVAL_MS" --seconds "$BURST_S" >> "$LOG" 2>&1 || true
            start btmanagerd >/dev/null 2>&1 || true
            start acsbtfd >/dev/null 2>&1 || true
            restore_pss
        fi

        SLEEP_S=$((CUR_WAKE - BURST_S))
        [ "$SLEEP_S" -lt 30 ] && SLEEP_S=30
        NOW="$(date -u +%s)"
        TARGET=$((NOW + SLEEP_S))
        if command -v rtcwake >/dev/null 2>&1; then
            echo 0 > /sys/class/rtc/rtc0/wakealarm 2>/dev/null || true
            rtcwake -m no -s "$SLEEP_S" >> "$LOG" 2>&1 || true
        elif [ -w /sys/class/rtc/rtc0/wakealarm ]; then
            echo 0 > /sys/class/rtc/rtc0/wakealarm 2>/dev/null || true
            echo "$TARGET" > /sys/class/rtc/rtc0/wakealarm 2>/dev/null || true
        fi
        echo "Burst done at $NOW; sleeping until $TARGET (alarm=$(cat /sys/class/rtc/rtc0/wakealarm 2>/dev/null || echo none))" >> "$LOG"
        MAX_WAIT=$((CUR_WAKE * 2))
        while :; do
            CUR="$(date -u +%s)"
            [ "$CUR" -ge "$TARGET" ] && break
            [ $((TARGET - CUR)) -gt "$MAX_WAIT" ] && break
            sleep 5
        done
    done
}

case "${1:-status}" in
    start-burst)
        acquire_lock || { msg "FindMy: busy"; exit 1; }
        trap release_lock EXIT
        stop_all
        ensure_bin
        : > "$LOG"
        touch "$FLAG_FILE"
        if [ -f "$UPSTART_CONF" ]; then
            start findmykindle >/dev/null 2>&1 || true
            msg "FindMy: enabled (Upstart ${BURST_S}s/${WAKE_INTERVAL_S}s)"
        else
            if command -v setsid >/dev/null 2>&1; then
                setsid /bin/sh "$EXT_DIR/bin/control.sh" _burst-loop >/dev/null 2>&1 < /dev/null &
            else
                nohup /bin/sh -c "exec '$EXT_DIR/bin/control.sh' _burst-loop" >/dev/null 2>&1 < /dev/null &
            fi
            echo $! > "$PIDFILE"
            msg "FindMy: burst started (${BURST_S}s/${WAKE_INTERVAL_S}s)"
        fi
        ;;
    _burst-loop)
        ensure_bin
        run_burst_loop
        ;;
    start-continuous)
        acquire_lock || { msg "FindMy: busy"; exit 1; }
        trap release_lock EXIT
        rm -f "$FLAG_FILE"
        [ -f "$UPSTART_CONF" ] && stop findmykindle >/dev/null 2>&1 || true
        stop_all
        ensure_bin
        : > "$LOG"
        stop acsbtfd >/dev/null 2>&1 || true
        stop btmanagerd >/dev/null 2>&1 || true
        nohup "$RUN_BIN" --seed "$(resolve_seed)" --interval-ms "$CONT_INTERVAL_MS" >> "$LOG" 2>&1 < /dev/null &
        echo $! > "$PIDFILE"
        msg "FindMy: continuous started (${CONT_INTERVAL_MS}ms)"
        ;;
    start-test)
        acquire_lock || { msg "FindMy: busy"; exit 1; }
        trap release_lock EXIT
        rm -f "$FLAG_FILE"
        [ -f "$UPSTART_CONF" ] && stop findmykindle >/dev/null 2>&1 || true
        stop_all
        ensure_bin
        : > "$LOG"
        nohup /tmp/run_beacon.sh --seed "$(resolve_seed)" --interval-ms "$TEST_INTERVAL_MS" --seconds "$TEST_SECONDS" >> "$LOG" 2>&1 < /dev/null &
        echo $! > "$PIDFILE"
        msg "FindMy: test started (${TEST_INTERVAL_MS}ms/${TEST_SECONDS}s)"
        ;;
    stop)
        acquire_lock || { msg "FindMy: busy"; exit 1; }
        trap release_lock EXIT
        rm -f "$FLAG_FILE"
        [ -f "$UPSTART_CONF" ] && stop findmykindle >/dev/null 2>&1 || true
        stop_all
        msg "FindMy: stopped, BT restored"
        ;;
    set-preset)
        NEW_BURST="${2:-}"
        NEW_WAKE="${3:-}"
        if [ -z "$NEW_BURST" ] || [ -z "$NEW_WAKE" ]; then
            msg "FindMy: invalid preset"
            exit 2
        fi
        CONF="$EXT_DIR/settings.conf"
        if [ -f "$CONF" ]; then
            sed -i "s/^BURST_S=.*/BURST_S=$NEW_BURST/" "$CONF"
            sed -i "s/^WAKE_INTERVAL_S=.*/WAKE_INTERVAL_S=$NEW_WAKE/" "$CONF"
        fi
        if [ -f "$FLAG_FILE" ] && [ -f "$UPSTART_CONF" ]; then
            stop findmykindle >/dev/null 2>&1 || true
            sleep 1
            start findmykindle >/dev/null 2>&1 || true
        fi
        msg "FindMy: preset ${NEW_BURST}s / ${NEW_WAKE}s"
        ;;
    set-home-ssid)
        CUR_SSID=""
        if command -v iwgetid >/dev/null 2>&1; then
            CUR_SSID="$(iwgetid -r 2>/dev/null || true)"
        fi
        if [ -z "$CUR_SSID" ] && command -v wpa_cli >/dev/null 2>&1; then
            CUR_SSID="$(wpa_cli -i wlan0 status 2>/dev/null | sed -n 's/^ssid=//p' | head -n 1 || true)"
        fi
        if [ -z "$CUR_SSID" ]; then
            msg "FindMy: not connected to Wi-Fi"
            exit 1
        fi
        CONF="$EXT_DIR/settings.conf"
        ESC_SSID="$(printf '%s' "$CUR_SSID" | sed 's/[\\/&|"]/\\&/g')"
        if [ -f "$CONF" ]; then
            if grep -q '^HOME_SSID=' "$CONF"; then
                sed -i "s|^HOME_SSID=.*|HOME_SSID=\"${ESC_SSID}\"|" "$CONF"
            else
                printf 'HOME_SSID="%s"\n' "$CUR_SSID" >> "$CONF"
            fi
        fi
        echo 1 > "$HOME_STATE_FILE"
        if [ -f "$FLAG_FILE" ] && [ -f "$UPSTART_CONF" ]; then
            stop findmykindle >/dev/null 2>&1 || true
            sleep 1
            start findmykindle >/dev/null 2>&1 || true
        fi
        msg "FindMy: HOME_SSID set to $CUR_SSID"
        ;;
    toggle-awake-pause)
        CONF="$EXT_DIR/settings.conf"
        CUR="0"
        if [ -f "$CONF" ]; then
            CUR="$(sed -n 's/^PAUSE_WHILE_AWAKE=//p' "$CONF" | head -n 1 | tr -d ' \r\t')"
            [ -z "$CUR" ] && CUR="0"
        fi
        if [ "$CUR" = "1" ]; then
            NEXT="0"
            LABEL="OFF (broadcasts while awake)"
        else
            NEXT="1"
            LABEL="ON (pauses while awake)"
        fi
        if [ -f "$CONF" ]; then
            if grep -q '^PAUSE_WHILE_AWAKE=' "$CONF"; then
                sed -i "s/^PAUSE_WHILE_AWAKE=.*/PAUSE_WHILE_AWAKE=$NEXT/" "$CONF"
            else
                printf 'PAUSE_WHILE_AWAKE=%s\n' "$NEXT" >> "$CONF"
            fi
        fi
        if [ -f "$FLAG_FILE" ] && [ -f "$UPSTART_CONF" ]; then
            stop findmykindle >/dev/null 2>&1 || true
            sleep 1
            start findmykindle >/dev/null 2>&1 || true
        fi
        msg "FindMy: pause while awake $LABEL"
        ;;
    status)
        if pidof haystack_beacon >/dev/null 2>&1; then
            LAST="$(grep -E 'Broadcasting|Rotated' "$LOG" 2>/dev/null | tail -n 1 || echo running)"
            msg "ON: $LAST"
        elif [ -f "$UPSTART_CONF" ] && status findmykindle 2>/dev/null | grep -q "start/running"; then
            msg "BURST (Upstart): sleeping"
        elif [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
            msg "BURST: sleeping between broadcasts"
        else
            msg "FindMy: OFF"
        fi
        ;;
    *)
        echo "Usage: $0 {start-burst|start-continuous|start-test|stop|status}"
        exit 2
        ;;
esac
