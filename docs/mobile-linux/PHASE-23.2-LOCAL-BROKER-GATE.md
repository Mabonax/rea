# Local broker build gate

On a clean checkout, as a nonroot Linux user with the pinned Rust toolchain and ARM64 cross compiler installed, run from the repository root:

```sh
bash mobile/system/integration/verify-broker.sh /tmp/rea-broker-evidence-01
```

Choose a new absolute evidence directory outside the checkout. The script records the commit, toolchain, command logs, exit code, ELF headers and SHA-256 hashes. It rejects root, dirty trees, missing tools and a zero-test positive-control result. A pass covers native workspace tests and ARM64 static build checks only; it does not certify guest runtime, D-Bus containment, distinct-UID isolation or privileged networking. No host system service is installed. The script itself still requires validation with the actual toolchain.
