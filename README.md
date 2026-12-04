# FaultLab

**Break your software before reality does.**

FaultLab is a desktop application for testing how your software behaves when a local HTTP dependency slows down, returns an error, disconnects, or serves invalid JSON. Route a client through a loopback reverse proxy, choose a seeded fault scenario, and inspect each completed request.

## Quick start

1. Start the local fixture from the repository root with `python3 examples/upstream.py`.
2. Open FaultLab. Keep the listener at `127.0.0.1:8080` and upstream at `http://127.0.0.1:8000`.
3. Choose **HTTP error**, keep **503** and **100%**, then select **Start proxy**.
4. Run `curl -i http://127.0.0.1:8080/health`. The inspector shows the injected 503. Stop the proxy and select **No terminal fault** to forward the same request to the fixture.

Keep the client pointed at the listener for the duration of your test. See the [fault semantics](docs/faults.md) for precedence and replay.

See the [native smoke-test demonstration](docs/demo.md).

## Installation and platform status

Build from source with Rust 1.92 or newer, Node.js 24, and [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/). Run these commands from the repository root:

```sh
cd apps/desktop
npm ci
npm run tauri -- dev
```

| Platform | Installer target | Build prerequisites |
| --- | --- | --- |
| macOS Apple Silicon | DMG | Xcode Command Line Tools for app builds, full Xcode for the release workflow |
| Windows x64 | NSIS | MSVC C++ Build Tools and WebView2 |
| Ubuntu 24.04 x64 | AppImage | WebKitGTK 4.1 development libraries, appindicator and librsvg |

These are the intended release targets. The repository contains release automation and source installation instructions. Check [release procedures](docs/release.md) for publication, signing, and verification details.

## Project documentation

- [Architecture and decisions](docs/architecture.md)
- [Fault semantics and inspector behavior](docs/faults.md)
- [Threat model](docs/threat-model.md)
- [Development and verification](CONTRIBUTING.md)
- [Performance procedure and measurements](docs/performance.md)
- [Release procedures and repository settings](docs/release.md)
- [Roadmap](ROADMAP.md) and [changelog](CHANGELOG.md)

FaultLab is licensed under the [MIT License](LICENSE).
