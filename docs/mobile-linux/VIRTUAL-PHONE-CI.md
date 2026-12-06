# VP-05.6 repository host validation

The virtual prototype branch has a dedicated GitHub Actions workflow for
Node build-plan and virtual-phone tests, Python unit tests and syntax
checks, and guest shell syntax checks. It records the checkout commit and
runtime versions in a downloadable log. A manual workflow dispatch is
also available on this branch.

Six existing classifier/capture tests were rerun in the local temporary
source-copy directory under Node 22.16.0 and all passed. The new workflow
has not been executed at the time of authoring. It does not build a kernel,
start QEMU, or verify the GTK interface. A green host gate is not a
graphical runtime pass. See VIRTUAL-PHONE-VALIDATION.md for the separate
graphical acceptance and interactive shell gates.
