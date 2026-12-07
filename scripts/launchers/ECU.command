#!/bin/sh
# ECU Pocket OS launcher for macOS Finder - MECU Interactive.
# Double-click this file in Finder: Terminal opens and runs ECU.
# Nothing runs unless you start it.
#
# First run of a downloaded copy: macOS may say it "cannot be opened because
# it is from an unidentified developer". Control-click (right-click) the file,
# choose Open, then Open again. See docs/compatibility.md.

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
cd "$DIR" || exit 1

if [ -t 1 ]; then
  printf '\033]0;ECU Pocket OS\007'  # window title
  printf '\033[8;36;120t'            # ask Terminal for 120x36, sized for the dashboard
fi

# Run through sh so the launcher works even where the exec bit was lost
# (e.g. after copying through some file systems or zip tools).
exec /bin/sh "$DIR/ecu.sh" "$@"
