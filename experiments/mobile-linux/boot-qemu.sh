#!/bin/sh
set -eu
bundle=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec qemu-system-aarch64 \
  -machine virt -cpu cortex-a57 -m 512M -smp 2 -accel tcg \
  -display none -serial stdio -monitor none -nic none -no-reboot \
  -kernel "$bundle/Image" -initrd "$bundle/initramfs.cpio.gz" \
  -append 'console=ttyAMA0 rdinit=/init panic=1'
