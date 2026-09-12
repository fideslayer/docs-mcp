import type { Document } from "./index-validation";

export interface SearchResult {
  slug: string;
  title: string;
  description: string;
  url: string;
}

export function searchDocuments(documents: Document[], query: string, limit: number): SearchResult[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [];

  return documents
    .filter((document) => {
      const haystack = `${document.title} ${document.description} ${document.markdown}`.toLowerCase();
      return terms.every((term) => haystack.includes(term));
    })
    .slice(0, Math.max(0, limit))
    .map(({ slug, title, description, url }) => ({ slug, title, description, url }));
}
