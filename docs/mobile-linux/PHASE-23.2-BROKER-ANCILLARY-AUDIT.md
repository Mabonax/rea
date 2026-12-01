# Phase 23.2e.3g — ancillary descriptor audit

Restrict the credential receiver itself to AF_UNIX, validate the returned control length and each header before dereferencing, and reject and close kernel-delivered SCM_PIDFD descriptors in addition to SCM_RIGHTS. The numeric SCM_PIDFD value 0x04 is the Linux UAPI value. The broker does not enable SO_PASSPIDFD. Unknown ancillary types remain denied. Extend the descriptor cleanup regression to two independent descriptors with both normal and oversized data records, checking EOF on each observer. MSG_CMSG_CLOEXEC remains mandatory.

These are source changes only. Actual SCM_PIDFD delivery and ancillary truncation tests on Linux 6.12, compiler validation, nonroot positive authorization and full guest acceptance remain outstanding. No listener or production network activation is added.
