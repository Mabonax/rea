# Phase 23.2e.3b — message credential receiver

The new receiver uses Linux SO_PASSCRED and recvmsg with SCM_CREDENTIALS.
It accepts record-oriented sockets only (datagram or sequenced packet),
rejects missing or duplicate credentials and truncated records, and closes
all delivered SCM_RIGHTS descriptors before rejecting their message.
MSG_CMSG_CLOEXEC prevents received descriptors leaking through exec.
The buffer is bounded to 512 request bytes and fixed ancillary storage.
The caller must enable credentials before data is queued and set a
read timeout. No listener or broker execution path is connected yet.

The receiver reports real message credentials, not a TrustedCaller;
a later sequenced-packet transport must compare them with connection
credentials and authorize only the request received in that record.
Linux permits privileged credential overrides; trusted root and processes
with relevant capabilities are outside the ordinary app threat model.
No activation, grant changes or privileged listener is introduced.

Three tests cover kernel credentials, absent credentials, truncation and
stream rejection. Descriptor-transfer, cross-process and multi-UID tests
are still required, as is compilation and ARM64 verification.
