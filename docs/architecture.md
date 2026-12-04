# Architecture

The React application calls three Tauri commands for start, stop, and inspector snapshots. The desktop adapter serializes lifecycle operations. The independent Rust engine owns the listener, Tokio tasks, validated configuration, and request history. The proxy binds one numeric loopback address and forwards to a single explicit HTTP origin using Hyper HTTP/1.

## Decisions

### Separate the proxy engine from the desktop

A library with no Tauri dependency makes network tests and release benchmarking independent of the webview. Tauri uses the platform webview and bundles local frontend assets. React and TypeScript provide typed configuration controls and an inspector without adding a component framework. The independently locked desktop crate keeps desktop system dependencies out of engine-only development.

### Buffer bounded bodies and connect once per request

A 2 MiB limit applies independently to each request and each upstream response. Buffering lets FaultLab return a coherent local error on body read failure and gives request timing a clear boundary. The cost is additional memory and latency for larger bodies. A fresh upstream HTTP/1 connection eliminates pool reuse and any retry path. The resulting connection overhead is included in the benchmarks.

Origin-form paths and queries reach the upstream. The proxy rewrites Host and removes connection-specific fields, including fields named by Connection. HTTP framing is rebuilt as necessary. HTTP trailers, interim responses, CONNECT, upgrades, TLS, HTTP/2, streaming and long polls are outside this implementation. Redirects and upstream status codes pass through as responses.

### Keep session data in memory

The engine retains the latest 300 completed entries and cumulative counts. No database is required for the current session workflow. Starting a new session resets the inspector and sequence. Stopping keeps the completed entries visible until the next successful start or app exit.

### Adopt MIT

MIT has short attribution terms and broad compatibility. Apache-2.0 provides an explicit patent grant and patent termination language with additional notice obligations. MIT keeps reuse and redistribution straightforward for this project. Review dependency licenses independently when the lockfiles change.

- [OSI MIT License](https://opensource.org/license/mit)
- [OSI Apache License 2.0](https://opensource.org/license/apache-2-0)
