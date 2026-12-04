import { test } from "node:test";
import assert from "node:assert/strict";
import { buildConfig, filterEntries, initial, type Entry } from "./model.ts";

test("default proxy settings produce typed wire values", () => {
  const config = buildConfig(initial);
  assert.equal(config.listen, "127.0.0.1:8080");
  assert.equal(config.probability, 100);
  assert.equal(config.fault, "none");
});

test("configuration rejects blank addresses and invalid fault controls", () => {
  for (const value of ["", "1.2", "-1", "101"]) {
    assert.throws(
      () => buildConfig({ ...initial, probability: value }),
      /Probability/,
    );
  }
  assert.throws(() => buildConfig({ ...initial, upstream: " " }), /upstream/);
});

test("request inspection combines search and outcome filters", () => {
  const success = {
    method: "GET",
    path: "/health",
    status: 200,
    outcome: "success",
  } as Entry;
  const injected = {
    method: "GET",
    path: "/health",
    status: 503,
    outcome: "injected",
  } as Entry;
  assert.deepEqual(
    filterEntries([success, injected], " GET /HEALTH ", "injected"),
    [injected],
  );
  assert.deepEqual(filterEntries([success, injected], "200", "all"), [success]);
});
