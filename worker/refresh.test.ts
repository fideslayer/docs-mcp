import assert from "node:assert/strict";
import test from "node:test";

import { ConfigError, DocsIndexError } from "./errors.ts";
import { validateIndex } from "./index-validation.ts";
import { refreshSeconds } from "./refresh.ts";

// Largest refresh interval whose millisecond value stays a safe integer.
const maxSafeRefreshSeconds = Math.floor(Number.MAX_SAFE_INTEGER / 1000);

const validDocument = {
  slug: "quickstart",
  title: "Quickstart",
  description: "Start here",
  url: "https://docs.fideslayer.com/quickstart/",
  markdown: "Create a Flow.",
};

test("accepts a complete docs index before it is cached", () => {
  const index = { schemaVersion: 1, generatedAt: "now", source: "test", documents: [validDocument] };

  assert.equal(validateIndex(index), index);
});

test("accepts an empty docs index before it is cached", () => {
  const index = { schemaVersion: 1, generatedAt: "now", source: "test", documents: [] };

  assert.equal(validateIndex(index), index);
});

test("accepts a document with an optional audience before it is cached", () => {
  const index = {
    schemaVersion: 1,
    generatedAt: "now",
    source: "test",
    documents: [{ ...validDocument, audience: "operators" }],
  };

  assert.equal(validateIndex(index), index);
});

test("accepts a document with an optional locale before it is cached", () => {
  const index = {
    schemaVersion: 1,
    generatedAt: "now",
    source: "test",
    documents: [{ ...validDocument, locale: "fr" }],
  };

  assert.equal(validateIndex(index), index);
});

test("accepts a document with an optional canonical slug before it is cached", () => {
  const index = {
    schemaVersion: 1,
    generatedAt: "now",
    source: "test",
    documents: [{ ...validDocument, canonicalSlug: "quickstart" }],
  };

  assert.equal(validateIndex(index), index);
});

test("rejects non-object docs indexes before they can be cached", () => {
  for (const index of [null, [], "docs-index"] as const) {
    assert.throws(() => validateIndex(index), /docs index is not an object/);
  }
});

test("uses the documented default refresh interval", () => {
  assert.equal(refreshSeconds(undefined), 300);
});

test("accepts positive whole-second refresh intervals", () => {
  assert.equal(refreshSeconds("1"), 1);
  assert.equal(refreshSeconds("300"), 300);
  assert.equal(refreshSeconds(String(maxSafeRefreshSeconds)), maxSafeRefreshSeconds);
});

test("rejects refresh intervals that cannot produce safe cache-header milliseconds", () => {
  // "9007199254741" is the first interval above the safe millisecond boundary.
  for (const value of ["", "0", "-1", "+1", "1.5", "1e3", " 1 ", "١", "NaN", "Infinity", "9007199254740991", "9007199254740992", "9007199254741"]) {
    assert.throws(() => refreshSeconds(value), /invalid DOCS_REFRESH_SECONDS/);
  }
});

test("rejects leading-zero refresh intervals instead of normalizing them", () => {
  for (const value of ["01", "0300"]) {
    assert.throws(() => refreshSeconds(value), /invalid DOCS_REFRESH_SECONDS/, value);
  }
});

test("rejects unsupported docs index schema versions before caching", () => {
  for (const schemaVersion of [undefined, 0, 2, "1"] as const) {
    assert.throws(
      () => validateIndex({ schemaVersion, generatedAt: "now", source: "test", documents: [validDocument] }),
      /unsupported docs index schema/,
    );
  }
});

test("rejects whitespace-only document slugs before caching the docs index", () => {
  assert.throws(
    () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, slug: " \t\n" }] }),
    /docs index contains an invalid document/,
  );
});

test("rejects non-string document slugs before caching the docs index", () => {
  for (const slug of [null, 42, {}]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, slug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects blank, non-canonical, null, or non-string optional document locales before caching", () => {
  for (const locale of [" \t\n", " fr", "fr ", "\tfr\n", null, 42]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, locale }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects blank, non-canonical, or non-string optional document canonical slugs before caching", () => {
  for (const canonicalSlug of ["", " \t\n", " quickstart", "quickstart ", "\tquickstart\n", null, 42, {}]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, canonicalSlug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects Unicode whitespace around optional document canonical slugs before caching", () => {
  for (const canonicalSlug of ["\u2003quickstart", "quickstart\u2003"]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, canonicalSlug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects invisible-format characters around optional document canonical slugs before caching", () => {
  for (const canonicalSlug of ["\u200Bquickstart", "quickstart\u200B", "\u2060quickstart", "quickstart\u2060"]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, canonicalSlug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects invisible-format characters around document slugs before caching", () => {
  for (const slug of ["\u200Bquickstart", "quickstart\u200B", "\u2060quickstart", "quickstart\u2060"]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, slug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects document slugs with leading or trailing whitespace before caching", () => {
  for (const slug of [" quickstart", "quickstart ", "\tquickstart\n"]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, slug }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects duplicate document slugs before caching the docs index", () => {
  assert.throws(
    () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [validDocument, validDocument] }),
    /docs index contains a duplicate slug: quickstart/,
  );
});

test("rejects duplicate slugs from distinct documents before caching the docs index", () => {
  assert.throws(
    () => validateIndex({
      schemaVersion: 1,
      generatedAt: "now",
      source: "test",
      documents: [validDocument, { ...validDocument, title: "Updated quickstart" }],
    }),
    /docs index contains a duplicate slug: quickstart/,
  );
});

test("rejects non-adjacent duplicate slugs before caching the docs index", () => {
  assert.throws(
    () => validateIndex({
      schemaVersion: 1,
      generatedAt: "now",
      source: "test",
      documents: [
        validDocument,
        { ...validDocument, slug: "flows" },
        { ...validDocument, title: "Updated quickstart" },
      ],
    }),
    /docs index contains a duplicate slug: quickstart/,
  );
});

test("rejects duplicate slugs across localized documents before caching the docs index", () => {
  assert.throws(
    () => validateIndex({
      schemaVersion: 1,
      generatedAt: "now",
      source: "test",
      documents: [validDocument, { ...validDocument, locale: "fr", canonicalSlug: "demarrage" }],
    }),
    /docs index contains a duplicate slug: quickstart/,
  );
});

test("rejects invalid documents at every position before caching", () => {
  const documents = [validDocument, { ...validDocument, slug: "flows" }, { ...validDocument, slug: "runs" }];
  const index = { schemaVersion: 1, generatedAt: "now", source: "test", documents };

  assert.equal(validateIndex(index), index);
  for (const invalidPosition of documents.keys()) {
    assert.throws(
      () => validateIndex({
        ...index,
        documents: documents.map((document, position) => position === invalidPosition ? { ...document, markdown: "" } : document),
      }),
      /docs index contains an invalid document/,
      `invalid document at position ${invalidPosition} must be rejected`,
    );
  }
});

test("rejects absent or non-array document collections before caching", () => {
  for (const documents of [undefined, {}, "quickstart"] as const) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects absent, non-string, or blank index metadata before caching", () => {
  for (const [field, value] of [
    ["generatedAt", undefined],
    ["source", 42],
    ["generatedAt", " \t\n"],
    ["source", " \t\n"],
    ["generatedAt", "\u200B"],
    ["source", "\u2060"],
  ] as const) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [validDocument], [field]: value }),
      /docs index has invalid metadata/,
    );
  }
});

test("rejects blank, invisible-format-only, or non-string document fields used by Worker tools", () => {
  for (const field of ["title", "description", "url", "markdown"] as const) {
    for (const value of [" \t\n", "\u200B", "\u2060", 42]) {
      assert.throws(
        () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, [field]: value }] }),
        /docs index contains an invalid document/,
      );
    }
  }
});

test("rejects non-HTTPS or credential-bearing document URLs before caching", () => {
  for (const url of [
    "http://docs.fideslayer.com/quickstart/",
    "https://reader:secret@docs.fideslayer.com/quickstart/",
    "https://docs.fideslayer.com/quickstart/%zz",
    "https://docs.fideslayer.com/quickstart/?redirect=%zz",
    "https://docs.fideslayer.com/quickstart/#section%zz",
    "not-a-url",
  ]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, url }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("accepts canonical document URLs with valid percent escapes before caching", () => {
  const url = "https://docs.fideslayer.com/guides/caf%C3%A9/?section=%E2%9C%93#r%C3%A9sum%C3%A9";

  assert.equal(
    validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, url }] }).documents[0].url,
    url,
  );
});

test("rejects HTTPS document URLs without an explicit host before caching", () => {
  for (const url of ["https:/quickstart/", "https:///quickstart/", "https://:443/quickstart/"]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, url }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("rejects published document URLs that require URL normalization before caching", () => {
  for (const url of [
    "HTTPS://docs.fideslayer.com/quickstart/",
    "https://docs.fideslayer.com:443/quickstart/",
    "https://docs.fideslayer.com",
    " https://docs.fideslayer.com/quickstart/",
    "https://docs.fideslayer.com/quickstart/ \t",
  ]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, url }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("accepts document URLs with lowercase percent-escape hex digits before caching", () => {
  for (const url of [
    "https://docs.fideslayer.com/quickstart/%7e",
    "https://docs.fideslayer.com/quickstart/%2f",
    "https://docs.fideslayer.com/quickstart/?redirect=%2f",
    "https://docs.fideslayer.com/quickstart/#section%7eone",
  ]) {
    assert.equal(
      validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, url }] }).documents[0].url,
      url,
    );
  }
});

test("accepts a document with a nullable optional audience before it is cached", () => {
  const index = {
    schemaVersion: 1,
    generatedAt: "now",
    source: "test",
    documents: [{ ...validDocument, audience: null }],
  };

  assert.equal(validateIndex(index), index);
});

test("rejects blank, non-canonical, invisible-format-only, or non-string optional document audience", () => {
  for (const audience of ["", " \t\n", " internal", "internal ", "\tinternal\n", "\u200B", "\u2060", 42]) {
    assert.throws(
      () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument, audience }] }),
      /docs index contains an invalid document/,
    );
  }
});

test("reports docs index failures with a typed kind", () => {
  assert.throws(
    () => validateIndex(null),
    (error) => error instanceof DocsIndexError && error.kind === "not_object" && error instanceof Error,
  );
  assert.throws(
    () => validateIndex({ schemaVersion: 2, generatedAt: "now", source: "test", documents: [] }),
    (error) => error instanceof DocsIndexError && error.kind === "unsupported_schema",
  );
  assert.throws(
    () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{ ...validDocument }, { ...validDocument }] }),
    (error) => error instanceof DocsIndexError && error.kind === "duplicate_slug",
  );
  assert.throws(
    () => validateIndex({ schemaVersion: 1, generatedAt: "", source: "test", documents: [] }),
    (error) => error instanceof DocsIndexError && error.kind === "invalid_metadata",
  );
  assert.throws(
    () => validateIndex({ schemaVersion: 1, generatedAt: "now", source: "test", documents: [{}] }),
    (error) => error instanceof DocsIndexError && error.kind === "invalid_document",
  );
});

test("reports invalid refresh intervals with a typed kind", () => {
  assert.throws(
    () => refreshSeconds("0"),
    (error) =>
      error instanceof ConfigError && error.name === "ConfigError" && error.kind === "invalid_refresh_seconds",
  );
});

test("reports an overflowing refresh interval with a typed kind", () => {
  assert.throws(
    () => refreshSeconds(String(maxSafeRefreshSeconds + 1)),
    (error) => error instanceof ConfigError && error.name === "ConfigError" && error.kind === "invalid_refresh_seconds",
  );
});
