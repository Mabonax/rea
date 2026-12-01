#!/usr/bin/env bash
# Native/ARM64 build acceptance only; does not certify guest runtime.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
if [[ $# != 1 ]]; then
    echo "Usage: bash integration/verify-broker.sh /absolute/new-evidence-directory" >&2
    exit 2
fi
if [[ $1 != /* ]]; then
    echo "Evidence path must be absolute" >&2
    exit 2
fi
if [[ $(id -u) == 0 ]]; then
    echo "Run as an ordinary nonroot Linux user" >&2
    exit 2
fi
for tool in cargo rustc git tee grep sha256sum aarch64-linux-gnu-readelf; do
    command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 2; }
done
umask 077
mkdir -- "$1"
out=$1
trap 'rc=$?; printf "%s\n" "$rc" > "$out/exit-code.txt"' EXIT
git rev-parse HEAD > "$out/commit.txt"
git status --porcelain=v1 --untracked-files=all > "$out/working-tree.txt"
if [[ -s "$out/working-tree.txt" ]]; then
    echo "Refusing to certify a dirty working tree; put evidence outside the repository" >&2
    exit 2
fi
run() {
    local name=$1
    shift
    printf '%q ' "$@" > "$out/$name.command"
    printf '\n' >> "$out/$name.command"
    "$@" 2>&1 | tee "$out/$name.log"
}
run rustc rustc --version
run cargo cargo --version
run format cargo fmt --all --check
run clippy cargo clippy --locked --workspace --all-targets -- -D warnings
run workspace cargo test --locked --workspace
run positive cargo test --locked -p rea-networkd --lib broker_transport::tests::exact_grant_over_socket_and_one_lookup_per_connection -- --exact --nocapture
grep -F 'test broker_transport::tests::exact_grant_over_socket_and_one_lookup_per_connection ... ok' "$out/positive.log"
grep -F 'test result: ok. 1 passed; 0 failed; 0 ignored;' "$out/positive.log"
run arm64 cargo build --locked --release --target aarch64-unknown-linux-gnu
for name in rea-core rea-mobile rea-networkd; do
    binary="target/aarch64-unknown-linux-gnu/release/$name"
    aarch64-linux-gnu-readelf -h -l -d "$binary" > "$out/$name.elf"
    grep -E 'Machine:[[:space:]]+AArch64' "$out/$name.elf"
    if grep -E 'INTERP|\(NEEDED\)' "$out/$name.elf"; then exit 1; fi
    sha256sum "$binary" >> "$out/arm64-sha256.txt"
done
git diff --exit-code HEAD --
git status --porcelain=v1 --untracked-files=all > "$out/final-working-tree.txt"
test ! -s "$out/final-working-tree.txt"
test "$(git rev-parse HEAD)" = "$(cat "$out/commit.txt")"
printf '%s\n' 'NATIVE_AND_ARM64_BUILD_GATE_PASSED' > "$out/result.txt"
printf '%s\n' 'Guest runtime, D-Bus containment and multi-UID acceptance are NOT certified.'
