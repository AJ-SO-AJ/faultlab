export const faults = {
  none: "No terminal fault",
  http_error: "HTTP error",
  timeout: "Timeout",
  disconnect: "Disconnect",
  malformed: "Malformed JSON",
} as const;
export type Fault = keyof typeof faults;
export const outcomes = {
  success: "Success",
  upstream_status: "Upstream status",
  upstream_error: "Upstream error",
  proxy_error: "Proxy error",
  injected: "Injected",
} as const;
export type Entry = {
  id: number;
  method: string;
  path: string;
  status: number | null;
  duration_ms: number;
  timestamp_ms: number;
  delay_ms: number;
  fault: Fault;
  outcome: keyof typeof outcomes;
  request_headers: [string, string][];
  response_headers: [string, string][];
};
export type Snapshot = { success: number; failure: number; entries: Entry[] };
export const empty: Snapshot = { success: 0, failure: 0, entries: [] };
export const inputs = {
  seed: { label: "Seed", min: 0, max: 4294967295, initial: "42" },
  latency_ms: { label: "Latency (ms)", min: 0, max: 30000, initial: "0" },
  jitter_ms: { label: "Jitter (ms)", min: 0, max: 30000, initial: "0" },
  probability: { label: "Probability (%)", min: 0, max: 100, initial: "100" },
  status: { label: "HTTP status", min: 400, max: 599, initial: "503" },
  timeout_ms: { label: "Timeout (ms)", min: 1, max: 60000, initial: "1000" },
} as const;
export type NumericField = keyof typeof inputs;
export type Draft = {
  listen: string;
  upstream: string;
  fault: Fault;
} & Record<NumericField, string>;
export const initial: Draft = {
  listen: "127.0.0.1:8080",
  upstream: "http://127.0.0.1:8000",
  fault: "none",
  seed: inputs.seed.initial,
  latency_ms: inputs.latency_ms.initial,
  jitter_ms: inputs.jitter_ms.initial,
  probability: inputs.probability.initial,
  status: inputs.status.initial,
  timeout_ms: inputs.timeout_ms.initial,
};
export function buildConfig(draft: Draft) {
  if (!draft.listen.trim() || !draft.upstream.trim()) {
    throw new Error("Enter a listener and an upstream HTTP origin.");
  }
  const numbers = (Object.keys(inputs) as NumericField[]).map((key) => {
    const { label, min, max } = inputs[key];
    const value = Number(draft[key]);
    if (
      !/^\d+$/.test(draft[key]) ||
      !Number.isInteger(value) ||
      value < min ||
      value > max
    ) {
      throw new Error(`${label} must be a whole number from ${min} to ${max}.`);
    }
    return [key, value];
  });
  return {
    ...draft,
    listen: draft.listen.trim(),
    upstream: draft.upstream.trim(),
    ...Object.fromEntries(numbers),
  };
}
export function filterEntries(
  entries: Entry[],
  query: string,
  outcome: string,
) {
  const needle = query.trim().toLowerCase();
  return entries.filter(
    (entry) =>
      (outcome === "all" || entry.outcome === outcome) &&
      `${entry.method} ${entry.path} ${entry.status ?? ""}`
        .toLowerCase()
        .includes(needle),
  );
}
