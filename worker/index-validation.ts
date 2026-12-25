import { DocsIndexError } from "./errors.ts";

export interface Document {
  slug: string;
  locale?: string;
  canonicalSlug?: string;
  title: string;
  description: string;
  audience?: string | null;
  url: string;
  markdown: string;
}

export interface DocsIndex {
  schemaVersion: number;
  generatedAt: string;
  source: string;
  documents: Document[];
}

function isNonBlankString(value: unknown): value is string {
  return typeof value === "string" && Boolean(value.replace(/[\s\u200B\u2060]/gu, ""));
}

function isCanonicalSlug(value: unknown): value is string {
  return isNonBlankString(value) && value === value.replace(/^[\s\u200B\u2060]+|[\s\u200B\u2060]+$/gu, "");
}

function isSafeDocumentUrl(value: unknown): value is string {
  if (!isNonBlankString(value)) return false;
  try {
    const url = new URL(value);
    return (
      url.protocol === "https:" &&
      !url.username &&
      !url.password &&
      ![url.pathname, url.search, url.hash].some((component) => /%(?![0-9A-Fa-f]{2})/.test(component)) &&
      value === url.href
    );
  } catch {
    return false;
  }
}

function isDocument(value: unknown): value is Document {
  if (!value || typeof value !== "object") return false;

  const document = value as Partial<Document>;
  if (!isCanonicalSlug(document.slug)) return false;
  if (document.locale !== undefined && !isCanonicalSlug(document.locale)) return false;
  if (document.canonicalSlug !== undefined && !isCanonicalSlug(document.canonicalSlug)) return false;
  if (document.audience !== undefined && document.audience !== null && !isCanonicalSlug(document.audience)) return false;

  return ["title", "description", "markdown"].every((field) => isNonBlankString(document[field as keyof Document])) && isSafeDocumentUrl(document.url);
}

export function validateIndex(value: unknown): DocsIndex {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new DocsIndexError("not_object", "docs index is not an object");
  }
  const index = value as Partial<DocsIndex>;
  if (index.schemaVersion !== 1) {
    throw new DocsIndexError("unsupported_schema", `unsupported docs index schema ${index.schemaVersion}`);
  }
  if (!isNonBlankString(index.generatedAt) || !isNonBlankString(index.source)) {
    throw new DocsIndexError("invalid_metadata", "docs index has invalid metadata");
  }
  if (!Array.isArray(index.documents) || index.documents.some((document) => !isDocument(document))) {
    throw new DocsIndexError("invalid_document", "docs index contains an invalid document");
  }
  const slugs = new Set<string>();
  for (const document of index.documents) {
    if (slugs.has(document.slug)) {
      throw new DocsIndexError("duplicate_slug", `docs index contains a duplicate slug: ${document.slug}`);
    }
    slugs.add(document.slug);
  }
  return index as DocsIndex;
}
