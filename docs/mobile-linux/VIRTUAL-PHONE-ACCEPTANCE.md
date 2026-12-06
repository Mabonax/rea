# VP-04 readiness gate

The virtual-phone profile now includes wayland-utils and an opt-in guest
acceptance service. Both boot flags rea.virtual-phone=1 and
rea.graphics-accept=1 are required. The launcher exports phoneArguments
with acceptance:true for a future host capture runner. The ordinary
interactive launch is unchanged.

The guest verifies a connected DRM connector, nonroot Weston process,
Wayland protocol round trip, advertised output and pointer/keyboard seat
capabilities, and service stop before powering down. The classifier rejects
missing, duplicated, reordered or failed markers and nonzero QEMU exit.

This is readiness evidence only, not a screenshot or proof of rendered
pixels or delivered input events. The host capture runner is still pending.
QEMU and Weston are not available in the current container; guest execution
and exact repository tests have not been verified. The three uploaded
archives are historical persistence/bootstrap evidence, not graphical logs.
