#!/bin/sh
# ECU Pocket OS launcher for macOS Finder - MECU Interactive.
# Double-click this file in Finder: Terminal opens the ECU shell, which shows
# the dashboard first, then a prompt with `ecu` on the PATH of that window
# only. Nothing runs unless you start it, and nothing on the Mac is changed.
#
# First run of a downloaded copy: macOS may say it "cannot be opened because
# it is from an unidentified developer". Control-click (right-click) the file,
# choose Open, then Open again. See docs/compatibility.md.

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
cd "$DIR" || exit 1

# With arguments, behave like ecu.sh: run that one command.
if [ "$#" -gt 0 ]; then
  exec /bin/sh "$DIR/ecu.sh" "$@"
fi

if [ -t 1 ]; then
  printf '\033]0;ECU Pocket OS\007'  # window title
  printf '\033[8;36;120t'            # ask Terminal for 120x36, sized for the dashboard
fi

_ECU_LAUNCH_ROOT=$DIR
. "$DIR/shell/env.sh" >/dev/null
unset _ECU_LAUNCH_ROOT
if [ -n "${ECU_BIN:-}" ] && [ -x "$ECU_BIN" ]; then
  "$ECU_BIN" dashboard
  echo
  "$ECU_BIN" version
  echo
  echo "  ecu help      list ECU commands        ecu         reopen the dashboard"
  echo "  ecu doctor    check this Mac           exit        close this session"
  echo "  macOS commands work here too: ifconfig, ping, ssh, git"
  echo
else
  /bin/sh "$DIR/ecu.sh"   # prints which build is missing
fi

# Stay in an interactive shell with ecu on the PATH.
exec "${SHELL:-/bin/zsh}" -i
