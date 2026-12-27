#!/bin/sh
set -u

BIN="/mnt/us/haystack_beacon"
PREVENT_SLEEP=1

# Pass --no-wake to skip preventScreenSaver 1
ARGS=""
for arg in "$@"; do
    if [ "$arg" = "--no-wake" ]; then
        PREVENT_SLEEP=0
    else
        ARGS="$ARGS $arg"
    fi
done

cleanup() {
    if [ "$PREVENT_SLEEP" = "1" ]; then
        lipc-set-prop com.lab126.powerd preventScreenSaver 0 >/dev/null 2>&1 || true
    fi
    start btmanagerd >/dev/null 2>&1 || true
    start acsbtfd >/dev/null 2>&1 || true
}
trap cleanup EXIT INT TERM

if [ "$PREVENT_SLEEP" = "1" ]; then
    lipc-set-prop com.lab126.powerd preventScreenSaver 1 >/dev/null 2>&1 || true
fi

stop acsbtfd >/dev/null 2>&1 || true
stop btmanagerd >/dev/null 2>&1 || true

"$BIN" $ARGS
