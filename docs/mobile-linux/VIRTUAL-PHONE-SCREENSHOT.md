# VP-04.2 QMP screenshot capture

On a graphical Linux host, create a private socket directory:

    work=$(mktemp -d /tmp/rea-qmp.XXXXXX)
    node experiments/mobile-linux/virtual-phone/launch.mjs BUNDLE gtk "$work/qmp.sock"

In another terminal, using the same directory path, after the desktop appears:

    python3 experiments/mobile-linux/virtual-phone/screenshot.py /tmp/rea-qmp.XXXXXX/qmp.sock /absolute/new-screen.ppm

The opt-in local QMP socket grants full VM control; keep it private and
do not expose it to the network. The client negotiates capabilities, requests
screendump, validates binary PPM dimensions and pixel length, and publishes
without overwriting an existing file. The nonuniform flag is diagnostic only;
it does not prove that Weston rendered the expected UI. The readiness runner
is unchanged; screenshot capture is a separate manual step for now.

A local mock UNIX QMP server successfully exercised the Python client with
a two-pixel fixture, including greeting, command IDs, screendump and pixel
validation. Python compilation also passed. No real QEMU screenshot was
captured. The launcher changes have not been executed. QEMU and Weston are
absent in the current container.
