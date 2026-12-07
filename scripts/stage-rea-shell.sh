#!/bin/sh
set -eu
[ "$#" = 2 ] || { echo 'Usage: stage-rea-shell.sh VERIFIED_BUNDLE NEW_BUNDLE' >&2; exit 2; }
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
base=$(realpath "$1")
destination=$(realpath -m "$2")
case "$base:$destination:$repo" in *[!a-zA-Z0-9_./:-]*)
    echo 'Use bundle and repository paths without whitespace or debugfs metacharacters' >&2
    exit 2 ;;
esac
(cd "$base"; sha256sum Image effective.config rootfs.ext4 | cmp - artifact-sha256.txt)
mkdir -- "$destination"
cp --reflink=auto --sparse=always "$base/rootfs.ext4" "$destination/rootfs.ext4"
cp "$base/Image" "$base/effective.config" "$destination/"
src=$repo/experiments/mobile-linux/virtual-phone
disk=$destination/rootfs.ext4
for entry in rea-shell.py:/usr/local/libexec shell_data.py:/usr/local/libexec app_registry.py:/usr/local/libexec preferences.py:/usr/local/libexec notifications.py:/usr/local/libexec input_probe.py:/usr/local/libexec/rea-input-probe.py rea-shell.css:/usr/local/share/rea; do
    file=${entry%%:*}
    parent=${entry#*:}
    if [ ! -f "$src/$file" ]; then continue; fi
    case "$file" in input_probe.py) target=$parent ;; *) target=$parent/$file ;; esac
    if debugfs -R "stat $target" "$disk" 2>/dev/null | grep -q '^Inode:'; then
        debugfs -w -R "rm $target" "$disk"
    fi
    debugfs -w -R "write $src/$file $target" "$disk"
    # debugfs can exit zero after a failed command. Verify installed bytes.
    debugfs -R "cat $target" "$disk" 2>/dev/null | cmp - "$src/$file"
done
e2fsck -fn "$disk"
(cd "$destination"; sha256sum Image effective.config rootfs.ext4 > artifact-sha256.txt)
