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

export function validateIndex(value: unknown): DocsIndex {
  if (!value || typeof value !== "object") {
    throw new Error("docs index is not an object");
  }
  const index = value as Partial<DocsIndex>;
  if (index.schemaVersion !== 1) {
    throw new Error(`unsupported docs index schema ${index.schemaVersion}`);
  }
  if (!Array.isArray(index.documents) || index.documents.some((document) => !document.slug?.trim())) {
    throw new Error("docs index contains an invalid document");
  }
  return index as DocsIndex;
}
