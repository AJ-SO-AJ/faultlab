# Contributing

Use [the desktop setup](README.md#installation-and-platform-status) for frontend work. The engine runs independently with Rust and requires no webview libraries.

```sh
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

cd apps/desktop
npm ci
npm run format:check
npm run lint
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked -- -D warnings
npm run tauri -- build --no-bundle -- --locked
```

Tests use ephemeral loopback ports. Add a regression test for a reproduced bug where practical. Run dependency audits and review new licenses across both Rust workspaces and npm when changing lockfiles. Triage security reports through the [security policy](SECURITY.md).

Small contributions to protocol compatibility, accessibility, examples, documentation and performance are welcome. Discuss new protocol or fault types in an issue so reviewers can evaluate the behavior and supporting tests.

On macOS, `./script/build_and_run.sh` builds a local debug bundle and opens it in the desktop session. The Codex Run action uses the same entry point.
