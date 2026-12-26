#!/bin/sh
# One-shot, PIN-gated HTTP pairing receiver for findmykindle.
# Listens on TCP 8787 for a single valid upload (seed or key), writes it atomically,
# and exits immediately (or after 300 seconds).
set -eu

PORT="${PAIR_PORT:-8787}"
TIMEOUT_S="${PAIR_TIMEOUT_S:-300}"
MAX_BYTES=4096
SEED_DST="/var/local/findmy_seed.txt"
KEY_DST="/mnt/us/haystack.key"
TMP_REQ="/tmp/findmy_pair_req.$$"
TMP_BODY="/tmp/findmy_pair_body.$$"
RESP_FILE="/tmp/findmy_pair_resp.$$"

cleanup() {
    rm -f "$TMP_REQ" "$TMP_BODY" "$RESP_FILE"
}
trap cleanup EXIT INT TERM

# Generate a 6-digit one-time PIN (or use PAIR_PIN for testing).
if [ -n "${PAIR_PIN:-}" ]; then
    PIN="$PAIR_PIN"
else
    RAW="$(od -An -N4 -tu4 /dev/urandom 2>/dev/null | tr -d ' ' || date +%s)"
    PIN="$(printf '%06d' "$((RAW % 1000000))")"
fi

IP="$(ip route get 1.1.1.1 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i=="src") print $(i+1)}' | head -n 1 || true)"
[ -z "$IP" ] && IP="<kindle-ip>"

echo "Pairing server listening: http://${IP}:${PORT}"
echo "One-time PIN: ${PIN} (expires in ${TIMEOUT_S}s)"

if command -v eips >/dev/null 2>&1; then
    eips 2 30 "findmykindle pairing server" >/dev/null 2>&1 || true
    eips 2 32 "IP:  ${IP}:${PORT}" >/dev/null 2>&1 || true
    eips 2 33 "PIN: ${PIN} (one-shot, 5m)" >/dev/null 2>&1 || true
fi

send_resp() {
    code="$1"
    msg="$2"
    len="$(printf '%s' "$msg" | wc -c | tr -d ' ')"
    printf 'HTTP/1.1 %s\r\nContent-Type: text/plain\r\nContent-Length: %s\r\nConnection: close\r\n\r\n%s' \
        "$code" "$len" "$msg"
}

START_TS="$(date +%s)"
while :; do
    NOW_TS="$(date +%s)"
    if [ $((NOW_TS - START_TS)) -ge "$TIMEOUT_S" ]; then
        echo "Pairing server timed out."
        exit 1
    fi

    : > "$TMP_REQ"
    : > "$TMP_BODY"

    # Handle one HTTP request via nc (BusyBox/traditional)
    nc -l -p "$PORT" < "$RESP_FILE" > "$TMP_REQ" 2>/dev/null || {
        # Fallback syntax without -p
        nc -l "$PORT" < "$RESP_FILE" > "$TMP_REQ" 2>/dev/null || true
    }

    if [ ! -s "$TMP_REQ" ]; then
        sleep 1
        continue
    fi

    REQ_LINE="$(head -n 1 "$TMP_REQ" | tr -d '\r')"
    METHOD="$(printf '%s' "$REQ_LINE" | awk '{print $1}')"
    PATH_REQ="$(printf '%s' "$REQ_LINE" | awk '{print $2}')"
    GOT_PIN="$(grep -i '^X-Pair-PIN:' "$TMP_REQ" | head -n 1 | cut -d':' -f2- | tr -d ' \r\n' || true)"
    CONTENT_LEN="$(grep -i '^Content-Length:' "$TMP_REQ" | head -n 1 | cut -d':' -f2- | tr -d ' \r\n' || echo 0)"

    if [ "$METHOD" != "POST" ]; then
        send_resp "405 Method Not Allowed" "Use POST /seed or POST /key" > "$RESP_FILE"
        echo "Rejected non-POST request ($METHOD)"
        continue
    fi

    if [ "$GOT_PIN" != "$PIN" ]; then
        send_resp "403 Forbidden" "Invalid pairing PIN" > "$RESP_FILE"
        echo "Rejected request: invalid PIN"
        continue
    fi

    case "$CONTENT_LEN" in
        ''|*[!0-9]*)
            send_resp "400 Bad Request" "Invalid Content-Length" > "$RESP_FILE"
            continue
            ;;
    esac
    if [ "$CONTENT_LEN" -le 0 ] || [ "$CONTENT_LEN" -gt "$MAX_BYTES" ]; then
        send_resp "400 Bad Request" "Invalid payload size" > "$RESP_FILE"
        continue
    fi

    # Extract body after the blank CRLF/LF separator line
    awk 'body{print; next} /^\r?$/{body=1}' "$TMP_REQ" | head -c "$CONTENT_LEN" > "$TMP_BODY"

    case "$PATH_REQ" in
        /seed)
            DST="$SEED_DST"
            TMP_DST="/var/local/.findmy_seed.txt.tmp"
            umask 077
            cp "$TMP_BODY" "$TMP_DST"
            chmod 600 "$TMP_DST"
            mv "$TMP_DST" "$DST"
            echo "Saved seed to $DST (0600)."
            ;;
        /key)
            DST="$KEY_DST"
            TMP_DST="/mnt/us/.haystack.key.tmp"
            cp "$TMP_BODY" "$TMP_DST"
            mv "$TMP_DST" "$DST"
            echo "Saved key to $DST."
            ;;
        *)
            send_resp "404 Not Found" "Unknown path; use /seed or /key" > "$RESP_FILE"
            continue
            ;;
    esac

    send_resp "200 OK" "Saved to Kindle successfully" > "$RESP_FILE"
    if command -v eips >/dev/null 2>&1; then
        eips 2 35 "Pairing complete! Saved." >/dev/null 2>&1 || true
    fi
    exit 0
done
