#!/bin/sh
# A launch check for a CI job (platform.yml ran it until 2026-12-20) or a Linux machine: starts the packaged Sid with an empty data
# folder, waits, and passes only if the process is still running and no Rust panic was printed.
# It needs a display: run it under xvfb-run on a machine without one. It is the first real test of
# "does the Linux build start at all", which nothing else can answer without a Linux machine.
#
#   smoke.sh <folder with the sid executable> [seconds, default 20]
#
# Output: the last 100 lines of Chromium's log ($SID_DATA_DIR/chromium/debug.log) and of Sid's own
# output, so that a failure shows why. The scratch data folder is removed at the end.

set -u

folder=${1:-}
seconds=${2:-20}
[ -n "$folder" ] || {
    echo "usage: smoke.sh <folder> [seconds]" >&2
    exit 2
}
[ -x "$folder/sid" ] || {
    echo "smoke.sh: $folder/sid is missing or not executable" >&2
    exit 2
}

data=$(mktemp -d "${TMPDIR:-/tmp}/sid-smoke.XXXXXX") || exit 2
output="$data/output.log"
SID_DATA_DIR="$data/data"
export SID_DATA_DIR
mkdir -p "$SID_DATA_DIR"

pid=
cleanup() {
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        kill "$pid" 2>/dev/null
        sleep 2
        kill -9 "$pid" 2>/dev/null
    fi
    rm -rf "$data"
}
trap cleanup EXIT INT TERM

"$folder/sid" >"$output" 2>&1 &
pid=$!

elapsed=0
status=0
while [ "$elapsed" -lt "$seconds" ]; do
    sleep 1
    elapsed=$((elapsed + 1))
    if ! kill -0 "$pid" 2>/dev/null; then
        wait "$pid"
        echo "smoke.sh: Sid exited after ${elapsed}s with status $?" >&2
        status=1
        break
    fi
done

echo "---- Sid's output (last 100 lines)"
tail -n 100 "$output"
log="$SID_DATA_DIR/chromium/debug.log"
if [ -f "$log" ]; then
    echo "---- Chromium's log (last 100 lines)"
    tail -n 100 "$log"
else
    echo "---- no Chromium log at $log"
fi

if grep -q "panicked at" "$output"; then
    echo "smoke.sh: a Rust panic was printed" >&2
    status=1
fi
if [ "$status" -eq 0 ]; then
    echo "smoke.sh: Sid was still running after ${seconds}s"
fi
exit "$status"
