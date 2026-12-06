# VP-04.4 guest evdev evidence

The virtual phone image now includes Python and an optional evdev probe.
The phoneArguments API accepts inputAcceptance:true together with
acceptance:true. This adds rea.graphics-input=1; the ordinary readiness
test and interactive launcher are unchanged.

The probe opens the uniquely identified virtio keyboard and tablet without
exclusive grabs, emits REA_GRAPHICS_INPUT_READY, then waits up to 30 seconds
for KEY_A and BTN_LEFT press/release pairs on their respective devices.
It emits REA_GRAPHICS_INPUT_DELIVERED only after both pairs. Missing input
fails the guest acceptance service. The existing host readiness classifier
does not require these new markers; it must not be used to claim input
delivery. A host orchestrator must still wait for READY, capture the screen,
send tap and key a via QMP, and require DELIVERED before shutdown.

Four local tests of the Evidence class passed on Python 3.13.5 with
synthetic native-format event records. The full guest probe, device names,
host orchestration, QEMU and Weston remain unverified. Kernel event
delivery is not proof of application-level interaction.
