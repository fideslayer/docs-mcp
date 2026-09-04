import assert from "node:assert/strict";
import test from "node:test";

import { refreshSeconds } from "./refresh.ts";

test("uses the documented default refresh interval", () => {
  assert.equal(refreshSeconds(undefined), 300);
});

test("accepts positive whole-second refresh intervals", () => {
  assert.equal(refreshSeconds("1"), 1);
  assert.equal(refreshSeconds("300"), 300);
  assert.equal(refreshSeconds(String(Number.MAX_SAFE_INTEGER)), Number.MAX_SAFE_INTEGER);
});

test("rejects invalid refresh intervals before they reach cache headers", () => {
  for (const value of ["", "0", "-1", "1.5", "1e3", " 1 ", "NaN", "Infinity", "9007199254740992"]) {
    assert.throws(() => refreshSeconds(value), /invalid DOCS_REFRESH_SECONDS/);
  }
});
