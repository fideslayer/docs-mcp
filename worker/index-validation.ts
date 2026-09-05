export interface Document {
  slug: string;
  title: string;
  description: string;
  audience?: string;
  url: string;
  markdown: string;
}

export interface DocsIndex {
  schemaVersion: number;
  generatedAt: string;
  source: string;
  documents: Document[];
}

function isDocument(value: unknown): value is Document {
  if (!value || typeof value !== "object") return false;

  const document = value as Partial<Document>;
  if (typeof document.slug !== "string" || !document.slug.trim()) return false;
  if (document.audience !== undefined && typeof document.audience !== "string") return false;

  return ["title", "description", "url", "markdown"].every((field) => typeof document[field as keyof Document] === "string");
}

export function validateIndex(value: unknown): DocsIndex {
  if (!value || typeof value !== "object") {
    throw new Error("docs index is not an object");
  }
  const index = value as Partial<DocsIndex>;
  if (index.schemaVersion !== 1) {
    throw new Error(`unsupported docs index schema ${index.schemaVersion}`);
  }
  if (typeof index.generatedAt !== "string" || typeof index.source !== "string") {
    throw new Error("docs index has invalid metadata");
  }
  if (!Array.isArray(index.documents) || index.documents.some((document) => !isDocument(document))) {
    throw new Error("docs index contains an invalid document");
  }
  return index as DocsIndex;
}
