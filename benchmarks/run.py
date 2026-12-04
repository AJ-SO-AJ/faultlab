"""Compare direct loopback requests with FaultLab, using Unix process metrics."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
import json
from pathlib import Path
import resource
import subprocess
import sys
from threading import Thread
from time import perf_counter, sleep

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from upstream import Handler, ThreadingHTTPServer


class Fixture(ThreadingHTTPServer):
    request_queue_size = 64


def sample(port, workers, seconds, rate):
    def load(index):
        sleep(index / rate)
        times = []
        while perf_counter() < end:
            start = perf_counter()
            conn = HTTPConnection("127.0.0.1", port, timeout=5)
            try:
                conn.request("GET", "/health", headers={"Connection": "close"})
                response = conn.getresponse()
                if response.status != 200 or response.read() != Handler.payload:
                    raise RuntimeError(f"Unexpected benchmark response: {response.status}")
            finally:
                conn.close()
            times.append((perf_counter() - start) * 1000)
            sleep(max(0, start + workers / rate - perf_counter()))
        return times

    with ThreadPoolExecutor(max_workers=workers) as pool:
        start = perf_counter()
        end = start + seconds
        jobs = [pool.submit(load, index) for index in range(workers)]
        times = sorted(value for job in jobs for value in job.result())
        elapsed = perf_counter() - start
    return {
        "requests": len(times),
        "elapsed_s": round(elapsed, 2),
        "requests_per_s": round(len(times) / elapsed),
        "p50_ms": round(times[len(times)//2], 3),
        "p95_ms": round(times[int(len(times) * .95)], 3),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--workers", type=int, default=16)
    parser.add_argument("--rate", type=int, default=200, help="aggregate requests per second target")
    args = parser.parse_args()
    if args.seconds < 1 or not 1 <= args.workers <= 32 or args.rate < args.workers:
        parser.error("Use at least one second, 1–32 workers and a rate at least as large as the worker count")
    binary = ROOT / "target/release/examples/benchmark_proxy"
    with Fixture(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        port = server.server_port
        direct = sample(port, args.workers, args.seconds, args.rate)
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        try:
            with subprocess.Popen(
                [str(binary), f"http://127.0.0.1:{port}"],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
            ) as proxy:
                try:
                    listener = int(proxy.stdout.readline())
                    proxied = sample(listener, args.workers, args.seconds, args.rate)
                finally:
                    proxy.stdin.close()
                    proxy.wait(timeout=10)
                if proxy.returncode:
                    raise RuntimeError("Proxy did not exit successfully")
        finally:
            server.shutdown()
            thread.join()
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
        print(json.dumps({
            "workers": args.workers,
            "offered_requests_per_s": args.rate,
            "direct": direct,
            "proxied": proxied,
            "p50_delta_ms": round(proxied["p50_ms"] - direct["p50_ms"], 3),
            "proxy_cpu_percent_of_one_core": round(cpu / proxied["elapsed_s"] * 100, 1),
            "proxy_peak_rss_mib": round(after.ru_maxrss / (1048576 if sys.platform == "darwin" else 1024), 2),
        }, indent=2))


if __name__ == "__main__":
    main()
