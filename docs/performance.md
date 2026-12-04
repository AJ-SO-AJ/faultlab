# Performance

Run on macOS or Linux from the repository root:

```sh
cargo build --locked --release -p faultlab-engine --example benchmark_proxy
python3 benchmarks/run.py --workers 1 --seconds 5 --rate 200
python3 benchmarks/run.py --workers 16 --seconds 30 --rate 150
```

Each trial runs the same paced loopback workload directly against a Python HTTP/1.1 fixture and then through the optimized Rust proxy. The fixture returns a 12-byte JSON body. The client opens a fresh connection per request and verifies every response. The harness prints response rates, p50 and p95 request latency, elapsed time, and the proxy process's average CPU time as a percentage of one core and peak resident memory.

## Measured on 5 December 2026

Apple M1 Pro, 8 CPU cores, 16 GB RAM, macOS 14.5 arm64, Rust 1.99.0, Python 3.12, release build. All traffic stayed on loopback and faults were disabled. The desktop webview was excluded from proxy process measurements. Other build and verification processes were active on the host.

| Workload | Requests/s direct / proxied | p50 direct / proxied | p95 direct / proxied | Proxy CPU | Proxy peak RSS |
| --- | --- | --- | --- | --- | --- |
| 1 worker, 5 s, 200 offered requests/s | 158 / 130 | 1.640 / 3.614 ms | 7.683 / 18.570 ms | 5.6% | 3.30 MiB |
| 16 workers, 30 s, 150 offered requests/s | 144 / 144 | 1.583 / 4.780 ms | 22.513 / 11.942 ms | 4.9% | 5.62 MiB |

The sustained proxied trial completed 4,329 requests. Median latency increased by 1.974 ms in the single-worker trial and 3.197 ms in the 16-worker trial. The p95 reversal in the second trial illustrates measurement noise from running the two paths sequentially on a shared host. These are paced workload measurements. To estimate saturation or isolate tail latency, repeat trials on an idle dedicated host and vary fixture capacity, payload sizes, concurrency and rate.
