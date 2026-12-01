# Phase 23.2e.3f — positive and lifecycle controls

Use a fixture registry with an exact grant bound to the actual kernel UID. A nonroot runner must observe GrantMatches and exactly one registry lookup even with two records queued. A root runner must observe denial and no lookup; root execution does not satisfy the positive-control gate. Assert that the second record receives no response, allowing EOF or ECONNRESET. Add a disconnected-client regression with no registry access.

Run these tests as an ordinary unprivileged Linux user; repeat as root for negative coverage. The fixture does not change any actual registry or network state. Native compilation, multi-UID guest acceptance, D-Bus runtime tests and ancillary descriptor audit remain pending. No privileged listener or network activation is introduced.
