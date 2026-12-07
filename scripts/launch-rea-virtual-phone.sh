#!/bin/sh
set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 3 ]; then
    echo 'Usage: launch-rea-virtual-phone.sh BUNDLE [gtk|sdl [QMP_SOCKET]]' >&2
    exit 2
fi

for command in node qemu-system-aarch64 sha256sum; do
    command -v "$command" >/dev/null || {
        printf 'Required command missing: %s\n' "$command" >&2
        exit 1
    }
done

repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
bundle=$(CDPATH='' cd -- "$1" && pwd) || exit 1
shift
for artifact in Image rootfs.ext4 effective.config artifact-sha256.txt; do
    if [ ! -s "$bundle/$artifact" ] || [ -L "$bundle/$artifact" ]; then
        printf 'Missing or unsafe bundle artifact: %s\n' "$bundle/$artifact" >&2
        exit 1
    fi
done

(
    cd -- "$bundle"
    if ! sha256sum Image effective.config rootfs.ext4 | cmp - artifact-sha256.txt; then
        echo 'Bundle checksums do not match artifact-sha256.txt.' >&2
        exit 1
    fi
)
exec node "$repo/experiments/mobile-linux/virtual-phone/launch.mjs" "$bundle" "$@"
