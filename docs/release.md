# Release procedures

The release workflow runs on tags of the form `vX.Y.Z`. It reruns the CI matrix and audit, builds packages on each target OS, and publishes packages with a SHA-256 manifest and generated GitHub release notes. The repository has to be hosted on GitHub for this workflow to run.

Before tagging, update both Rust manifests, the Tauri configuration, npm manifest and lockfiles, and the changelog. Review audited dependency licenses and check installer launch on each supported platform. Compare a downloaded file's SHA-256 digest with the release manifest.

The configured macOS build uses ad-hoc signing. A public, notarized macOS release requires a Developer ID Application certificate and Apple notarization credentials configured as protected secrets. An Authenticode-signed Windows installer requires an appropriate signing identity and protected signing service credentials. Linux artifacts have SHA-256 checksums. Never store certificates or tokens in source. Follow the platform-specific [Tauri distribution documentation](https://v2.tauri.app/distribute/) for signing setup.

## Repository settings

Configure these settings in GitHub before publication:

- Require pull requests, an approving review, and all three **Verify** checks plus **Dependency audit** on `main`. Block branch deletion and force pushes.
- Restrict tag creation and updates for `v*` to maintainers. Use protected environments for signing credentials if added.
- Keep default workflow permissions read-only and allow release writes only in the publishing job.
- Enable private vulnerability reporting, secret scanning and push protection where the repository plan supports them.

The checked-in workflows, Dependabot configuration and issue templates take effect from the repository. The branch and tag rules, reporting, and scanning settings require configuration in GitHub.

## Dependency review

The runtime dependency license notices are bundled with the app. Regenerate them with `python3 script/notices.py` after installing the locked npm dependencies when changing the lockfiles. Platform system components have their own terms. The notice lists source releases for MPL-covered runtime dependencies such as `option-ext` and `cssparser`.

The Rust audit reports the informational `chrono` maintenance warning in the desktop lockfile. The crate is absent from the active runtime dependency tree for all three desktop targets. Audits still report informational warnings and fail for vulnerability advisories or yanked dependencies. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)

## Local packaging verification

The macOS arm64 app bundle was built, its ad-hoc signature was verified, and the optimized app passed a native forwarding smoke test. The Tauri DMG bundler could not create its staging image in the execution environment. A plain HFS disk image was produced with `hdiutil makehybrid`, compressed to DMG, and validated with `hdiutil verify`. The environment also blocked mounting it, so a ZIP containing the same app bundle is available. Hosted release workflows and the Windows and Linux installers require verification on their target runners.
