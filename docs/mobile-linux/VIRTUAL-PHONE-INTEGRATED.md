# VP-04.5 integrated acceptance

Rebuild the virtual-phone guest with the input probe. On a trusted graphical
Linux host run:

    node experiments/mobile-linux/virtual-phone/verify.mjs BUNDLE EVIDENCE_DIRECTORY gtk

The runner creates a private QMP directory, waits for the guest input-ready
marker, captures a nonuniform PPM screenshot, injects a tap and key a,
requires ordered evdev delivery and shutdown markers, and checks base disk
integrity. The report includes screenshot and serial hashes. The interaction
helper has a 25-second host timeout within the guest's 30-second window.
Nonuniform pixels do not prove the expected UI, and evdev delivery does not
prove application interaction. Actual QEMU execution is still pending.
Tests added for integrated marker classification; not executed in this change.
