import { useEffect, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  buildConfig,
  empty,
  faults,
  filterEntries,
  initial,
  inputs,
  outcomes,
  type Draft,
  type Entry,
  type Fault,
  type NumericField,
  type Snapshot,
} from "./model";

const clock = new Intl.DateTimeFormat(undefined, { timeStyle: "medium" });
function HeaderList({
  title,
  headers,
}: {
  title: string;
  headers: Entry["request_headers"];
}) {
  return (
    <div>
      <h4>{title}</h4>
      {headers.length ? (
        <dl className="headers">
          {headers.map(([name, value], index) => (
            <div key={index}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className="muted">No headers recorded.</p>
      )}
    </div>
  );
}

export function App({ call = invoke }: { call?: typeof invoke }) {
  const [draft, setDraft] = useState<Draft>(initial);
  const [addr, setAddr] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [readError, setReadError] = useState("");
  const [snapshot, setSnapshot] = useState<Snapshot>(empty);
  const [query, setQuery] = useState("");
  const [outcome, setOutcome] = useState("all");
  const [selected, setSelected] = useState<Entry | null>(null);
  const [theme, setTheme] = useState("system");

  useEffect(() => {
    if (!addr) return;
    let cancelled = false;
    let next: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const data = await call<Snapshot>("read_inspector");
        if (!cancelled) {
          setSnapshot(data);
          setReadError("");
        }
      } catch {
        if (!cancelled) setReadError("Inspector unavailable. Retrying…");
      }
      if (!cancelled) next = setTimeout(poll, 750);
    }
    void poll();
    return () => {
      cancelled = true;
      clearTimeout(next);
    };
  }, [addr, call]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  function field<K extends keyof Draft>(key: K, value: Draft[K]) {
    setDraft((previous) => ({ ...previous, [key]: value }));
  }

  async function toggle(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError("");
    setBusy(true);
    try {
      if (addr) {
        await call("stop_proxy");
        setAddr("");
        setReadError("");
        setSnapshot(await call<Snapshot>("read_inspector"));
      } else {
        const address = await call<string>("start_proxy", {
          config: buildConfig(draft),
        });
        setSnapshot(empty);
        setSelected(null);
        setAddr(address);
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  function numeric(key: NumericField) {
    const { label, min, max } = inputs[key];
    return (
      <label>
        {label}
        <input
          type="number"
          required
          value={draft[key]}
          min={min}
          max={max}
          onChange={(event) => field(key, event.target.value)}
        />
      </label>
    );
  }

  const entries = filterEntries(snapshot.entries, query, outcome);
  return (
    <>
      <header className="masthead">
        <div className="brand">
          <span className="mark" aria-hidden="true">
            ∿
          </span>
          <div>
            <h1>FaultLab</h1>
            <p>Break your software before reality does.</p>
          </div>
        </div>
        <label className="appearance">
          Appearance
          <select
            value={theme}
            onChange={(event) => setTheme(event.target.value)}
          >
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </label>
      </header>
      <main>
        <form className="panel settings" onSubmit={toggle}>
          <div className="section-heading">
            <h2>Proxy</h2>
            <span className={addr ? "state live" : "state"} role="status">
              <i />
              {addr ? "Listening" : "Stopped"}
            </span>
          </div>
          <fieldset disabled={!!addr || busy}>
            <label>
              Listening address
              <input
                value={draft.listen}
                required
                onChange={(event) => field("listen", event.target.value)}
                spellCheck={false}
              />
            </label>
            <label>
              Upstream origin
              <input
                value={draft.upstream}
                required
                onChange={(event) => field("upstream", event.target.value)}
                spellCheck={false}
              />
            </label>
          </fieldset>
          {addr && (
            <p className="endpoint">
              <code>http://{addr}</code>
            </p>
          )}
          <div className="rule" />
          <div className="section-heading">
            <h2>Fault scenario</h2>
          </div>
          <fieldset disabled={!!addr || busy}>
            <div className="pair">
              {numeric("latency_ms")}
              {numeric("jitter_ms")}
            </div>
            <label>
              Terminal fault
              <select
                value={draft.fault}
                onChange={(event) =>
                  field("fault", event.target.value as Fault)
                }
              >
                {Object.entries(faults).map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <div className="pair">
              {numeric("seed")}
              {draft.fault !== "none" && numeric("probability")}
            </div>
            {draft.fault === "http_error" && numeric("status")}
            {draft.fault === "timeout" && numeric("timeout_ms")}
          </fieldset>
          {error && (
            <p role="alert" className="error">
              {error}
            </p>
          )}
          <button className="primary" disabled={busy}>
            {busy
              ? addr
                ? "Stopping…"
                : "Starting…"
              : addr
                ? "Stop proxy"
                : "Start proxy"}
          </button>
          {addr && (
            <p className="muted helper">Stop the proxy to edit its scenario.</p>
          )}
        </form>
        <section className="panel inspector" aria-labelledby="inspector-title">
          <div className="section-heading">
            <h2 id="inspector-title">Request inspector</h2>
            <span className="muted">Last 300 requests</span>
          </div>
          <dl className="metrics">
            <div>
              <dt>Requests</dt>
              <dd>{snapshot.success + snapshot.failure}</dd>
            </div>
            <div>
              <dt>Successes</dt>
              <dd>{snapshot.success}</dd>
            </div>
            <div>
              <dt>Failures</dt>
              <dd>{snapshot.failure}</dd>
            </div>
          </dl>
          <div className="filters">
            <label>
              Search requests
              <input
                type="search"
                placeholder="Method, path or status"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
              />
            </label>
            <label>
              Outcome
              <select
                value={outcome}
                onChange={(event) => setOutcome(event.target.value)}
              >
                <option value="all">All outcomes</option>
                {Object.entries(outcomes).map(([key, name]) => (
                  <option key={key} value={key}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {readError && (
            <p className="error" role="alert">
              {readError}
            </p>
          )}
          {entries.length ? (
            <div
              className="table-scroll"
              tabIndex={0}
              aria-label="Request results"
            >
              <table>
                <thead>
                  <tr>
                    {[
                      "Method",
                      "Path",
                      "Status",
                      "Duration",
                      "Outcome",
                      "Time",
                    ].map((heading) => (
                      <th scope="col" key={heading}>
                        {heading}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {entries.map((entry) => (
                    <tr
                      key={entry.id}
                      data-selected={entry.id === selected?.id}
                    >
                      <td>{entry.method}</td>
                      <td>
                        <button
                          className="request"
                          aria-pressed={entry.id === selected?.id}
                          onClick={() => setSelected(entry)}
                        >
                          {entry.path}
                        </button>
                      </td>
                      <td>{entry.status ?? "—"}</td>
                      <td>{entry.duration_ms} ms</td>
                      <td>{outcomes[entry.outcome]}</td>
                      <td>{clock.format(entry.timestamp_ms)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <div className="empty">
              <h3>
                {snapshot.entries.length
                  ? "No matching requests"
                  : "No requests yet"}
              </h3>
              <p>
                {snapshot.entries.length
                  ? "Change the search or outcome filter."
                  : addr
                    ? "Send a request to the listening address to inspect it here."
                    : "Start the proxy and send a request to its listening address."}
              </p>
            </div>
          )}
          {selected && (
            <section className="detail" aria-label="Request details">
              <div className="section-heading">
                <h3>Request {selected.id}</h3>
                <button className="secondary" onClick={() => setSelected(null)}>
                  Close details
                </button>
              </div>
              <p className="muted">
                {selected.method} {selected.path} · {faults[selected.fault]} ·{" "}
                {selected.delay_ms} ms added delay
              </p>
              <div className="header-grid">
                <HeaderList
                  title="Request headers"
                  headers={selected.request_headers}
                />
                <HeaderList
                  title="Response headers"
                  headers={selected.response_headers}
                />
              </div>
            </section>
          )}
        </section>
      </main>
    </>
  );
}
