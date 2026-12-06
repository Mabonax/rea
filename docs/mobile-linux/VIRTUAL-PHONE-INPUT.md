# VP-04.3 virtual pointer and keyboard

Use the private QMP socket from the screenshot guide. On a trusted host:

    python3 experiments/mobile-linux/virtual-phone/input_control.py "$work/qmp.sock" tap 16384 16384
    python3 experiments/mobile-linux/virtual-phone/input_control.py "$work/qmp.sock" swipe 16384 28000 16384 4000
    python3 experiments/mobile-linux/virtual-phone/input_control.py "$work/qmp.sock" key ret

Coordinates are normalized QEMU absolute axes 0..32767, not screen pixels.
Swipe is a left-button pointer drag, not native multitouch. Commands are
sequential and bounded; a failed connection during a press may leave a
button held until manually released or the disposable VM is restarted.
Use only the private trusted socket. No guest delivery claim is made.

Four local Python 3.13.5 unit tests passed for event construction and
invalid inputs. QMP transport and guest input delivery remain untested.
QEMU is absent in the development container.

    cd experiments/mobile-linux/virtual-phone
    python3 -m unittest -v test_input_control

Next: mock QMP transport tests and guest-side input evidence, then real
graphical boot and REA shell.
