# Phase 21 verification gate

The last observed successful network runtime is Phase 20, commit d9e51b8,
run 46184455396. At 401cb46 GitHub returned zero workflow and check runs
for that commit. The reason is not established; repository Actions
settings were not accessible through the connector.

The network runtime workflow now also supports manual dispatch and runs
workspace formatting, clippy and tests before building the expensive guest.
It includes config-store changes in the push filter and explicitly runs
the serial acceptance parser regression test.

Use the Rust services and network runtime workflows on
codex/mobile-linux-foundation. If manual dispatch is unavailable because
the workflow is absent from the default branch, do not merge unverified
code to main merely to dispatch it. Instead use a trusted local checkout:

    git fetch origin codex/mobile-linux-foundation
    git switch --detach origin/codex/mobile-linux-foundation
    cd mobile/system
    cargo fmt --all --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo test --locked --workspace
    cd ../..
    node --test mobile/system/integration/network-kernel.test.mjs mobile/system/integration/network-boot.test.mjs experiments/mobile-linux/persistent.test.mjs

Record the exact commit, exit status and outputs. Do not run the fixture
scripts directly on the host. The full network workflow must retain
signed bootstrap verification, offline QEMU and all seven ordered
runtime markers. Phase 21 is not accepted until the actual guest
evidence passes. Production launcher networking stays disabled.
