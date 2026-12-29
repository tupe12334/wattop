#!/bin/sh
# Draws every state of the Power Flow widget, without installing it.
# Output: widget/build/states-{dark,light}.png with every state, and
# widget/build/widget-{dark,light}.png, the README picture. Copy those two to docs/media/.
# The cases are in Preview/States.swift. Needs the Xcode command line tools.
set -eu
cd "$(dirname "$0")"

# Every failure names this run, as in build.sh.
RUN=$(date -u +%Y%m%dT%H%M%SZ)-$$
on_exit() {
  code=$?
  [ "$code" -eq 0 ] || echo "widget/preview.sh [run $RUN]: stopped with exit code $code. Read the output above for the cause." >&2
}
trap on_exit EXIT

mkdir -p build
xcrun swiftc -O -parse-as-library -target arm64-apple-macos14.0 \
    Sources/PowerSample.swift Sources/PowerPresentation.swift Sources/Views.swift \
    Sources/LoopView.swift Sources/LoopRing.swift Preview/States.swift -o build/states
./build/states build
