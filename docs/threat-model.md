# Threat model

FaultLab is intended for authorized development and testing. The configured upstream receives the end client's application headers and payload. Use local fixtures or upstreams authorized for the test.

| Boundary | Risk | Control and remaining exposure |
| --- | --- | --- |
| Proxy listener | Remote access or unwanted forwarding | The bind address must be numeric IPv4 or IPv6 loopback. Any local process able to reach the listening port can send requests. The listener has no authentication. |
| Upstream | Misrouting and data exposure | The operator selects one HTTP origin. DNS resolves at session start and stays fixed for that session. Request URLs cannot redirect the proxy to a different origin. Plain HTTP has no transport confidentiality. FaultLab does not follow redirects. |
| Exhaustion | Holding sockets, buffering bodies, delaying replies | At most 32 accepted connections. Bounded request headers, 2 MiB per body, header and body deadlines, and a bounded upstream deadline and a 150-second downstream connection lifetime. A stop allows two seconds to drain before canceling connections. Use an isolated test environment for untrusted local clients. |
| Desktop | Remote content or privileged shell commands | Bundled frontend with a restrictive CSP, no remote application URLs, and a minimal command surface. React renders inspected values as text. No shell, filesystem or network plugins are exposed to the frontend. |
| Configuration | Credentials in URLs or on disk | Upstream URLs accept HTTP origins without credentials, paths or queries. Scenario settings exist in process memory only. |
| Inspector | Credentials and personal data | Queries and body contents are omitted. Header values are masked except for a short metadata allowlist. Paths can contain sensitive identifiers, and header names remain visible. Close the app to drop the session and review screenshots before sharing. |
| Supply chain | Compromised dependencies, actions or release tags | Dependency lockfiles, dependency updates, audit jobs, restricted token permissions and checksum manifests. Protect tag creation and review dependency changes. A checksum verifies integrity against its manifest, whose origin must also be trusted. |

The application has no telemetry, remote account, persistent request log or analytics service. OS crash reports, swap, process inspection, and screenshots are controlled by the host environment. A compromised local user account is outside the trust boundary.
