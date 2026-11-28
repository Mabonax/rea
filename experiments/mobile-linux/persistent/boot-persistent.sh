#!/bin/sh
set -eu
bundle=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec node "$bundle/qemu.mjs" "$bundle" "$@"
