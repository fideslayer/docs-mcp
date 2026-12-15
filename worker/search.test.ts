import assert from "node:assert/strict";
import test from "node:test";

import type { Document } from "./index-validation.ts";
import { searchDocuments } from "./search.ts";

const quickstart: Document = {
  slug: "quickstart",
  title: "Quickstart",
  description: "Create a Flow",
  url: "https://docs.fideslayer.com/quickstart/",
  markdown: "Create a Flow and start a Run.",
};

const flows: Document = {
  slug: "flows",
  title: "Flows",
  description: "Review a Flow",
  url: "https://docs.fideslayer.com/flows/",
  markdown: "Review Flow runs.",
};

const localizedQuickstart: Document = {
  ...quickstart,
  slug: "inicio-rápido",
  title: "Inicio rápido",
  description: "Crea un Flujo",
};

test("requires all terms to match and returns matching documents", () => {
  const results = searchDocuments([quickstart], "create flow", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "quickstart");
  assert.deepEqual(searchDocuments([quickstart], "missing", 10), []);
  assert.deepEqual(searchDocuments([quickstart], "create missing", 10), []);
  assert.deepEqual(searchDocuments([quickstart], "missing flow", 10), []);
});

test("requires all terms to match across several documents", () => {
  const documents = [quickstart, flows];

  assert.deepEqual(
    searchDocuments(documents, "review flow", 10).map((result) => result.slug),
    ["flows"],
  );
  assert.deepEqual(searchDocuments(documents, "create review", 10), [], "terms split across two documents must not match");
});

test("splits query terms across repeated whitespace", () => {
  const results = searchDocuments([quickstart], "create\t  flow\n", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "quickstart");
});

test("splits query terms across Unicode whitespace", () => {
  const results = searchDocuments([quickstart], "create\u{2003}flow", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "quickstart");
});

test("matches repeated query terms", () => {
  const results = searchDocuments([quickstart], "create flow create", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "quickstart");
});

test("matches regular-expression punctuation literally", () => {
  const document: Document = {
    ...quickstart,
    markdown: "Use file.json with C++ and [draft] documents.",
  };
  const nonMatch: Document = {
    ...flows,
    markdown: "Use fileXjson with C and draft documents.",
  };

  for (const query of ["file.json", "C++", "[draft]"]) {
    assert.deepEqual(
      searchDocuments([nonMatch, document], query, 10).map((result) => result.slug),
      ["quickstart"],
    );
  }
});

test("returns no documents for a blank query", () => {
  for (const query of ["", " \t\n"]) {
    assert.deepEqual(searchDocuments([quickstart], query, 10), []);
  }
});

test("matches all query terms when they occur in different searchable fields", () => {
  const document: Document = {
    ...quickstart,
    title: "Create",
    description: "a",
    markdown: "Flow",
  };

  assert.deepEqual(
    searchDocuments([document], "create flow", 10).map((result) => result.slug),
    ["quickstart"],
  );
});

test("does not join adjacent searchable fields into a single query term", () => {
  const document: Document = {
    ...quickstart,
    title: "alpha",
    description: "beta",
    markdown: "gamma",
  };

  for (const query of ["alphabeta", "betagamma"]) {
    assert.deepEqual(searchDocuments([document], query, 10), [], query);
  }
  assert.equal(searchDocuments([document], "alpha beta gamma", 10).length, 1);
});

test("matches titles, descriptions, and markdown", () => {
  const titleMatch: Document = { ...quickstart, slug: "title-match", title: "Title-only phrase", description: "No match", markdown: "No match" };
  const descriptionMatch: Document = { ...quickstart, slug: "description-match", title: "No match", description: "Description-only phrase", markdown: "No match" };
  const markdownMatch: Document = { ...quickstart, slug: "markdown-match", title: "No match", description: "No match", markdown: "Markdown-only phrase" };
  const documents = [titleMatch, descriptionMatch, markdownMatch];

  for (const [query, slug] of [
    ["title-only", "title-match"],
    ["description-only", "description-match"],
    ["markdown-only", "markdown-match"],
  ]) {
    const results = searchDocuments(documents, query, 10);
    assert.equal(results.length, 1);
    assert.equal(results[0].slug, slug);
  }
});

test("matches case-insensitively", () => {
  const results = searchDocuments([quickstart], "CREATE FLOW", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "quickstart");
});

// README: search_docs searches title, description, and Markdown content only.
test("does not search document slugs or URLs", () => {
  const document: Document = {
    ...quickstart,
    slug: "slug-only-marker",
    url: "https://docs.fideslayer.com/url-only-marker/",
  };

  for (const [field, query] of [
    ["slug", "slug-only-marker"],
    ["url", "url-only-marker"],
  ]) {
    assert.deepEqual(searchDocuments([document], query, 10), [], `${field} must not be searched`);
  }
});

test("matches Unicode letters case-insensitively", () => {
  const results = searchDocuments([localizedQuickstart], "INICIO RÁPIDO", 10);

  assert.equal(results.length, 1);
  assert.equal(results[0].slug, "inicio-rápido");
});

test("limits matching documents while preserving index order", () => {
  const documents = [quickstart, flows];

  assert.deepEqual(
    searchDocuments(documents, "flow", 1).map((document) => document.slug),
    ["quickstart"],
  );
  assert.deepEqual(
    searchDocuments(documents, "flow", 2).map((document) => document.slug),
    ["quickstart", "flows"],
  );
});

test("applies the limit after filtering nonmatching documents", () => {
  const nonmatching: Document = {
    ...quickstart,
    slug: "unrelated",
    title: "Unrelated",
    description: "No matching terms",
    url: "https://docs.fideslayer.com/unrelated/",
    markdown: "Nothing relevant here.",
  };
  const documents = [nonmatching, quickstart, nonmatching, flows];

  assert.deepEqual(
    searchDocuments(documents, "flow", 2).map((document) => document.slug),
    ["quickstart", "flows"],
  );
  assert.deepEqual(
    searchDocuments(documents, "flow", 1).map((document) => document.slug),
    ["quickstart"],
  );
});

test("a zero limit returns no documents", () => {
  assert.deepEqual(searchDocuments([quickstart], "flow", 0), []);
});

test("a negative limit returns no documents", () => {
  assert.deepEqual(searchDocuments([quickstart, flows], "flow", -1), []);
});

test("returns only the fields Worker tools expose", () => {
  const results = searchDocuments([quickstart], "flow", 10);

  assert.deepEqual(results[0], {
    slug: "quickstart",
    title: "Quickstart",
    description: "Create a Flow",
    url: "https://docs.fideslayer.com/quickstart/",
  });
});

test("returns result records independently from the cached documents", () => {
  const results = searchDocuments([quickstart], "flow", 10);

  results[0].title = "Changed by a caller";

  assert.equal(quickstart.title, "Quickstart");
});

test("preserves the cached document array across limited searches", () => {
  const documents = [quickstart, flows];
  const original = structuredClone(documents);

  assert.deepEqual(
    searchDocuments(documents, "flow", 1).map((document) => document.slug),
    ["quickstart"],
  );
  assert.deepEqual(documents, original);
  assert.deepEqual(
    searchDocuments(documents, "review", 1).map((document) => document.slug),
    ["flows"],
  );
  assert.deepEqual(documents, original);
});

test("preserves documentation URL query strings and fragments in search results", () => {
  const document: Document = {
    ...quickstart,
    url: "https://docs.fideslayer.com/quickstart/?source=mcp#next-steps",
  };

  assert.equal(searchDocuments([document], "flow", 10)[0].url, document.url);
});
