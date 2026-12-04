# Fault scenarios

Configure a scenario before starting the proxy. A running session uses an immutable configuration. Stop and restart it to apply changes.

1. The proxy assigns the request an ordinal when its handler begins. Unsupported request forms receive 400 before injection.
2. Latency adds a fixed pause. Jitter adds a seeded integer pause between zero and the configured maximum, inclusive.
3. The configured probability gates one terminal fault. When the gate does not fire, the request is forwarded once.
4. All terminal faults occur before any upstream request.

| Fault | Client observes |
| --- | --- |
| HTTP error | Configured 400–599 status and plain-text body |
| Timeout | Configured additional pause, followed by HTTP 504 if the client is still waiting |
| Disconnect | Connection termination before response headers |
| Malformed JSON | HTTP 200 with a correctly framed, deliberately invalid JSON payload |

A selected terminal fault receives an **Injected** outcome even if its HTTP status is 200. Upstream 4xx and 5xx responses are **Upstream status**. Failure to connect or read a complete bounded response is **Upstream error**. Local validation and request body errors are **Proxy error**. Other forwarded outcomes count as success. Client disconnects or shutdown cancellation can prevent completion and therefore prevent an entry from being recorded.

To replay a scenario, use the same settings and seed, restart the proxy, and submit requests in the same order. Concurrent requests consume ordinals in handler arrival order, which can vary across runs. A seed reproduces fault decisions for ordinals, and elapsed times still depend on scheduling and the upstream.

The inspector includes method, path without query, status, timestamps, elapsed time through response preparation, applied fault, added delay, and masked headers. Completion order can differ from arrival order. Inspector timings exclude downstream response transmission.
