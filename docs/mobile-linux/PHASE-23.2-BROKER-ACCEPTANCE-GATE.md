# Phase 23.2e.3h — acceptance gate

The existing Mobile Linux Rust services workflow now explicitly requires a
nonroot native test runner, runs the broker positive-control test separately,
and checks the static ARM64 rea-networkd executable alongside rea-core and
rea-mobile. ARM64 readelf reports and SHA-256 hashes are uploaded as evidence.

## Local reproduction

From the repository root, on a nonroot Linux account:

```sh
cd mobile/system
test "$(id -u)" -ne 0
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p rea-networkd broker_transport::tests::exact_grant_over_socket_and_one_lookup_per_connection -- --exact --nocapture
cargo build --locked --release --target aarch64-unknown-linux-gnu
```

The Rust workflow must pass on the exact candidate commit. A zero-test
positive-control filter is not acceptable; inspect the result for one
executed passing test. Separately execute the existing Mobile Linux network
runtime workflow on the same candidate and inspect all 23 ordered markers,
five positive resource counters, filesystem and host integrity evidence.

These are necessary but not sufficient conditions: actual distinct-UID
authorization, pidfd and ancillary truncation tests, and the staged D-Bus
service's runtime and containment checks in the disposable ARM64 guest
remain mandatory before enabling any privileged broker listener.
No new runtime acceptance is claimed here. No production activation.
