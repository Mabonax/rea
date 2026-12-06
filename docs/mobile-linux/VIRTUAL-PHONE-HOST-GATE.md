# VP-04 host readiness runner

Run from a trusted checkout on a graphical Linux host with QEMU installed:

    node --test experiments/mobile-linux/virtual-phone/capture.test.mjs
    node experiments/mobile-linux/virtual-phone/verify.mjs BUNDLE EVIDENCE_DIRECTORY gtk

The evidence directory must already exist. The runner validates kernel
configuration and artifact bounds, uses the offline snapshot launcher with
the acceptance boot flag, captures bounded serial output (4 MiB, 180 seconds),
checks ordered readiness markers and clean QEMU exit, and compares base disk
SHA-256 before and after. It writes a fresh report and serial log. A pass
means readiness only, not rendered pixels or delivered input events.

The capture helper's four tests passed on Node 22.16.0 in the development
container using local subprocess fixtures (normal exit, timeout, output
limit, missing executable). The exact host runner has not been executed
with QEMU; QEMU and Weston are unavailable here. No new graphical guest
evidence is present. Screenshot and input event acceptance remain pending.
