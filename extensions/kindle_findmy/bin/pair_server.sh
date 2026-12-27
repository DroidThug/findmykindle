#!/bin/sh
# One-shot, PIN-gated HTTP pairing receiver for findmykindle.
# Uses BusyBox `nc -l -p PORT -e` for true request/response handling and
# opens/closes a temporary iptables rule only while waiting for one upload.
set -eu

PORT="${PAIR_PORT:-8787}"
TIMEOUT_S="${PAIR_TIMEOUT_S:-300}"
MAX_BYTES=4096
SEED_DST="${PAIR_SEED_DST:-/var/local/findmy_seed.txt}"
KEY_DST="${PAIR_KEY_DST:-/mnt/us/haystack.key}"
DONE_FILE="/tmp/findmy_pair_done.$$"
HANDLER="/tmp/findmy_pair_handler.$$"
IPTABLES_ADDED=0
NC_PID=""

cleanup() {
    if [ -n "$NC_PID" ]; then
        kill "$NC_PID" >/dev/null 2>&1 || true
        wait "$NC_PID" >/dev/null 2>&1 || true
        NC_PID=""
    fi
    if [ "$IPTABLES_ADDED" = "1" ] && command -v iptables >/dev/null 2>&1; then
        iptables -D INPUT -p tcp --dport "$PORT" -j ACCEPT >/dev/null 2>&1 || true
    fi
    rm -f "$DONE_FILE" "$HANDLER"
}
trap cleanup EXIT INT TERM

# Internal per-connection handler mode invoked by `nc -e`.
if [ "${1:-}" = "--handle" ]; then
    PIN="$2"
    SEED_DST="$3"
    KEY_DST="$4"
    DONE_FILE="$5"
    MAX_BYTES=4096

    send_resp() {
        code="$1"
        msg="$2"
        len="$(printf '%s' "$msg" | wc -c | tr -d ' ')"
        printf 'HTTP/1.1 %s\r\nContent-Type: text/plain\r\nContent-Length: %s\r\nConnection: close\r\n\r\n%s' \
            "$code" "$len" "$msg"
    }

    IFS= read -r REQ_LINE || exit 0
    REQ_LINE="$(printf '%s' "$REQ_LINE" | tr -d '\r')"
    METHOD="$(printf '%s' "$REQ_LINE" | awk '{print $1}')"
    PATH_REQ="$(printf '%s' "$REQ_LINE" | awk '{print $2}')"

    GOT_PIN=""
    CONTENT_LEN=0
    while IFS= read -r HLINE; do
        HLINE="$(printf '%s' "$HLINE" | tr -d '\r')"
        [ -z "$HLINE" ] && break
        KEY_LOW="$(printf '%s' "$HLINE" | cut -d':' -f1 | tr 'A-Z' 'a-z')"
        VAL="$(printf '%s' "$HLINE" | cut -d':' -f2- | sed 's/^[[:space:]]*//')"
        case "$KEY_LOW" in
            x-pair-pin) GOT_PIN="$VAL" ;;
            content-length) CONTENT_LEN="$VAL" ;;
        esac
    done

    if [ "$METHOD" != "POST" ]; then
        send_resp "405 Method Not Allowed" "Use POST /seed or POST /key"
        exit 0
    fi
    if [ "$GOT_PIN" != "$PIN" ]; then
        send_resp "403 Forbidden" "Invalid pairing PIN"
        exit 0
    fi
    case "$CONTENT_LEN" in
        ''|*[!0-9]*)
            send_resp "400 Bad Request" "Invalid Content-Length"
            exit 0
            ;;
    esac
    if [ "$CONTENT_LEN" -le 0 ] || [ "$CONTENT_LEN" -gt "$MAX_BYTES" ]; then
        send_resp "400 Bad Request" "Invalid payload size"
        exit 0
    fi

    TMP_BODY="/tmp/findmy_pair_body.$$"
    head -c "$CONTENT_LEN" > "$TMP_BODY"

    case "$PATH_REQ" in
        /seed)
            DST="$SEED_DST"
            TMP_DST="${SEED_DST}.tmp.$$"
            umask 077
            cp "$TMP_BODY" "$TMP_DST"
            chmod 600 "$TMP_DST"
            mv "$TMP_DST" "$DST"
            ;;
        /key)
            DST="$KEY_DST"
            TMP_DST="${KEY_DST}.tmp.$$"
            cp "$TMP_BODY" "$TMP_DST"
            mv "$TMP_DST" "$DST"
            ;;
        *)
            rm -f "$TMP_BODY"
            send_resp "404 Not Found" "Unknown path; use /seed or /key"
            exit 0
            ;;
    esac

    rm -f "$TMP_BODY"
    : > "$DONE_FILE"
    send_resp "200 OK" "Saved to Kindle successfully"
    exit 0
fi

# When launched from KUAL (non-tty) and kterm is installed, open inside kterm so IP/PIN stay visible.
if [ "${1:-}" != "--handle" ] && [ ! -t 1 ] && [ -x /mnt/us/extensions/kterm/bin/kterm ] && [ -z "${NO_KTERM:-}" ]; then
    exec /mnt/us/extensions/kterm/bin/kterm -e "/bin/sh $0" -k 1 -o U -s 7
fi

# Generate a 6-digit one-time PIN (or use PAIR_PIN for testing).
if [ -n "${PAIR_PIN:-}" ]; then
    PIN="$PAIR_PIN"
else
    RAW="$(od -An -N4 -tu4 /dev/urandom 2>/dev/null | tr -cd '0-9' | sed 's/^0*//' || true)"
    [ -z "$RAW" ] && RAW="$(date +%s | tr -cd '0-9' | sed 's/^0*//')"
    [ -z "$RAW" ] && RAW="123456"
    PIN="$(printf '%06d' "$((RAW % 1000000))")"
fi

LOG_FILE="/tmp/findmy_pair.log"
# Avoid SIGPIPE when launched from KUAL with exitmenu:true (closed stdout pipe).
if [ ! -t 1 ]; then
    exec >>"$LOG_FILE" 2>&1
fi
log() {
    printf '%s %s\n' "$(date '+%H:%M:%S' 2>/dev/null || echo '--')" "$1"
}

IP="$(ip route get 1.1.1.1 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i=="src") print $(i+1)}' | head -n 1 || true)"
[ -z "$IP" ] && IP="<kindle-ip>"

# Write tiny wrapper because BusyBox `nc -e` takes a single program path.
SELF="$0"
cat > "$HANDLER" <<EOF
#!/bin/sh
exec /bin/sh "$SELF" --handle "$PIN" "$SEED_DST" "$KEY_DST" "$DONE_FILE"
EOF
chmod +x "$HANDLER"

if command -v iptables >/dev/null 2>&1; then
    iptables -I INPUT -p tcp --dport "$PORT" -j ACCEPT >/dev/null 2>&1 && IPTABLES_ADDED=1 || true
fi

log "Pairing server listening: http://${IP}:${PORT}"
log "One-time PIN: ${PIN} (expires in ${TIMEOUT_S}s)"

if command -v eips >/dev/null 2>&1; then
    sleep 1
    eips 2 29 "======================================" >/dev/null 2>&1 || true
    eips 2 30 "  findmykindle pairing server         " >/dev/null 2>&1 || true
    eips 2 31 "  IP:  ${IP}:${PORT}                  " >/dev/null 2>&1 || true
    eips 2 32 "  PIN: ${PIN} (one-shot, 5m)          " >/dev/null 2>&1 || true
    eips 2 33 "======================================" >/dev/null 2>&1 || true
fi

START_TS="$(date +%s)"
while [ ! -f "$DONE_FILE" ]; do
    NOW_TS="$(date +%s)"
    if [ $((NOW_TS - START_TS)) -ge "$TIMEOUT_S" ]; then
        log "Pairing server timed out."
        if command -v eips >/dev/null 2>&1; then
            eips 2 34 "  Pairing server timed out.           " >/dev/null 2>&1 || true
        fi
        exit 1
    fi
    # Run BusyBox nc in background so timeout and Ctrl+C work reliably instead of blocking forever.
    nc -l -p "$PORT" -e "$HANDLER" >/dev/null 2>&1 &
    NC_PID=$!
    while kill -0 "$NC_PID" >/dev/null 2>&1; do
        [ -f "$DONE_FILE" ] && break
        NOW_TS="$(date +%s)"
        if [ $((NOW_TS - START_TS)) -ge "$TIMEOUT_S" ]; then
            kill "$NC_PID" >/dev/null 2>&1 || true
            wait "$NC_PID" >/dev/null 2>&1 || true
            NC_PID=""
            log "Pairing server timed out."
            if command -v eips >/dev/null 2>&1; then
                eips 2 34 "  Pairing server timed out.           " >/dev/null 2>&1 || true
            fi
            exit 1
        fi
        sleep 1
    done
    wait "$NC_PID" >/dev/null 2>&1 || true
    NC_PID=""
done

log "Pairing complete! Saved."
if [ "${PAIR_NO_START:-0}" != "1" ] && [ -x /mnt/us/extensions/kindle_findmy/bin/control.sh ]; then
    /bin/sh /mnt/us/extensions/kindle_findmy/bin/control.sh start-burst >/dev/null 2>&1 || true
    log "Beacon started (burst mode)."
fi
if command -v eips >/dev/null 2>&1; then
    eips 2 34 "  Pairing complete! Saved & started.  " >/dev/null 2>&1 || true
fi
# Give kterm users a brief confirmation before the window closes automatically.
if [ -t 1 ]; then
    sleep 1.5 2>/dev/null || sleep 2
fi
