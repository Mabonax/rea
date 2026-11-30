# Phase 23.2a — read-only authenticated transport

An explicitly selected --offline-dbus mode publishes a separate network
bus name after offline initialization and withdraws it before shutdown.
GetStatus and GetCapabilities require the configured nonroot administrator
UID resolved from the unique sender by the system bus, matching rea-core's
credential lookup. No caller supplies its UID in method parameters.
The interface holds no mutable Service and cannot create sessions.
No bus policy, automatic installation, application-scoped permissions,
or session methods are enabled by this increment. The existing offline
mode is unchanged. REA_ADMIN_UID is trusted launch configuration; a
future installer must pin it and restrict bus-name ownership. A real
system-bus integration test and ARM64 regression are required before
this increment is verified. No test execution is claimed.
