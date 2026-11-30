# Phase 23.2e.3a — bounded broker protocol

Version 1 accepts one complete JSON record of at most 512 bytes.
The sole operation is inspect_tcp. The record contains version,
operation, application, generation, destination and port. Unknown
fields (including UID), duplicates, unsupported operations, invalid
UTF-8, invalid endpoints and trailing records are rejected.
The existing policy validates the request shape; actual identity
and grant verification remain the broker's responsibility.

Responses are fixed versioned JSON observations, with no credentials,
grant details or activation tokens. No socket listener or network
operation is introduced. The next increment must bound input before
allocation, authenticate each message, reject ancillary descriptors,
enforce timeouts and bind the request to its direct peer. A positive
observation is not authorization to execute a later operation.

Four protocol tests are included. Compilation and test execution
remain pending. Production networking remains disabled.
