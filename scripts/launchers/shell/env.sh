#!/bin/sh
# ECU Pocket OS shell environment for Linux and macOS - MECU Interactive.
#
# Source it to put `ecu` on the PATH of the current terminal only:
#
#     . /media/<you>/<drive>/ECU/shell/env.sh
#
# Nothing on the host is changed; closing the terminal undoes it.
# ECU.command (macOS) sources this automatically.

if [ -n "${ECU_ROOT:-}" ] && [ -d "$ECU_ROOT/bin" ]; then
  _ecu_root=$ECU_ROOT
else
  if [ -n "${BASH_SOURCE:-}" ]; then
    _ecu_dir=$(dirname -- "$BASH_SOURCE")
  elif [ -n "${ZSH_VERSION:-}" ]; then
    eval '_ecu_dir=$(dirname -- "${(%):-%x}")'   # zsh-only syntax, kept out of sh's parser
  else
    _ecu_dir=./shell                               # plain sh: run from the ECU folder
  fi
  _ecu_root=$(CDPATH= cd -- "$_ecu_dir/.." 2>/dev/null && pwd)
fi

case "$(uname -s)" in
  Linux) _ecu_os=linux ;;
  Darwin) _ecu_os=macos ;;
  *) _ecu_os=unknown ;;
esac
case "$(uname -m)" in
  x86_64|amd64) _ecu_arch=x86_64 ;;
  aarch64|arm64) _ecu_arch=aarch64 ;;
  *) _ecu_arch=unknown ;;
esac

if [ -x "$_ecu_root/bin/$_ecu_os-$_ecu_arch/ecu" ]; then
  ECU_ROOT=$_ecu_root
  PATH="$_ecu_root/bin/$_ecu_os-$_ecu_arch:$PATH"
  export ECU_ROOT PATH
  echo "ecu is on your PATH for this terminal ($_ecu_os-$_ecu_arch). Try: ecu help"
else
  echo "ECU: no $_ecu_os-$_ecu_arch build found under $_ecu_root/bin" >&2
fi
unset _ecu_root _ecu_dir _ecu_os _ecu_arch
