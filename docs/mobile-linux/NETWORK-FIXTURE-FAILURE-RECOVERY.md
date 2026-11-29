# Phase 22.13 — partial setup failure recovery

The disposable fixture records namespace and link creation intent before
invoking mutating commands. A timeout after a successful kernel change
therefore does not discard the cleanup obligation. Cleanup inspects the
namespace listing and link state, handles absent resources, and refuses
to delete namespaces with live processes. Drop attempts independent
disconnection, process stop and cleanup as a last resort, without
claiming verified closure.

These changes rely on exclusive fixture ownership, an initially empty
namespace set and the offline ARM64 guest guard. They are not a general
host namespace recovery mechanism. SIGKILL, power loss and restart
recovery still need an external owner; Drop does not run on SIGKILL.
Compilation, lint and failure-injection runtime verification remain
pending. No production networking is enabled.
