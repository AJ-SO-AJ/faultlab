import "./test-dom";
import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { App } from "./App";
import type { Snapshot } from "./model";

afterEach(cleanup);

test("shows pending and error states and allows retry after start fails", async () => {
  let fail!: (reason: string) => void;
  const call = <T,>() =>
    new Promise<T>((_, reject) => {
      fail = reject;
    });
  render(<App call={call} />);
  fireEvent.click(screen.getByRole("button", { name: "Start proxy" }));
  assert.equal(
    (screen.getByRole("button", { name: "Starting…" }) as HTMLButtonElement)
      .disabled,
    true,
  );
  fail("Cannot bind 127.0.0.1:8080");
  assert.match(
    (await screen.findByRole("alert")).textContent ?? "",
    /Cannot bind/,
  );
  assert.equal(
    (screen.getByRole("button", { name: "Start proxy" }) as HTMLButtonElement)
      .disabled,
    false,
  );
});

test("submits fault controls and inspects a filtered response", async () => {
  const inspector: Snapshot = {
    success: 0,
    failure: 1,
    entries: [
      {
        id: 1,
        method: "GET",
        path: "/health",
        status: 503,
        duration_ms: 4,
        timestamp_ms: 1_760_000_000_000,
        delay_ms: 0,
        fault: "http_error",
        outcome: "injected",
        request_headers: [["authorization", "[masked]"]],
        response_headers: [],
      },
    ],
  };
  let settings: unknown;
  const call = async <T,>(command: string, args?: unknown) => {
    if (command === "start_proxy") {
      settings = args;
      return "127.0.0.1:8080" as T;
    }
    return (command === "read_inspector" ? inspector : undefined) as T;
  };
  render(<App call={call} />);
  fireEvent.change(screen.getByLabelText("Terminal fault"), {
    target: { value: "http_error" },
  });
  fireEvent.change(screen.getByLabelText("Probability (%)"), {
    target: { value: "75" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Start proxy" }));
  assert.partialDeepStrictEqual(settings, {
    config: { fault: "http_error", probability: 75, status: 503 },
  });
  fireEvent.click(await screen.findByRole("button", { name: "/health" }));
  assert.ok(screen.getByText("[masked]"));
  fireEvent.change(screen.getByLabelText("Search requests"), {
    target: { value: "404" },
  });
  assert.ok(screen.getByText("No matching requests"));
  fireEvent.click(screen.getByRole("button", { name: "Stop proxy" }));
  assert.ok(await screen.findByRole("button", { name: "Start proxy" }));
});
