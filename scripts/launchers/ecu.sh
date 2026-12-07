#!/bin/sh
# ECU Pocket OS launcher for Linux and macOS - MECU Interactive.
# Runs only when you start it. Picks the binary matching this system.
# If the drive is mounted noexec, binaries cannot run from it at all — see
# docs/usb-layout.md for the copy-to-home workaround.
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "$(uname -s)" in
  Linux) OS=linux ;;
  Darwin) OS=macos ;;
  *) echo "ECU Pocket OS: unsupported OS $(uname -s)"; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64|amd64) ARCH=x86_64 ;;
  aarch64|arm64) ARCH=aarch64 ;;
  *) echo "ECU Pocket OS: unsupported CPU $(uname -m)"; exit 1 ;;
esac
BIN="$ROOT/bin/$OS-$ARCH/ecu"
if [ ! -f "$BIN" ]; then
  echo "ECU Pocket OS: no $OS-$ARCH build in this package ($BIN)."
  echo "The offline dashboard still works: open web/index.html in a browser."
  exit 1
fi
exec "$BIN" "$@"
