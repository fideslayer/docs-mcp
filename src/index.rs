use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DocsIndex {
    pub schema_version: u32,
    pub generated_at: String,
    pub source: String,
    pub documents: Vec<Document>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Document {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub audience: Option<String>,
    pub url: String,
    pub markdown: String,
}

impl DocsIndex {
    pub fn validate(self) -> Result<Self, String> {
        if self.schema_version != 1 {
            return Err(format!(
                "unsupported docs index schema {}",
                self.schema_version
            ));
        }
        if self
            .documents
            .iter()
            .any(|document| document.slug.is_empty())
        {
            return Err("docs index contains an empty slug".into());
        }
        Ok(self)
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&Document> {
        let terms: Vec<_> = query
            .split_whitespace()
            .map(|term| term.to_lowercase())
            .collect();
        if terms.is_empty() {
            return Vec::new();
        }
        self.documents
            .iter()
            .filter(|document| {
                let haystack = format!(
                    "{} {} {}",
                    document.title, document.description, document.markdown
                )
                .to_lowercase();
                terms.iter().all(|term| haystack.contains(term))
            })
            .take(limit)
            .collect()
    }

    pub fn get(&self, slug: &str) -> Option<&Document> {
        self.documents.iter().find(|document| document.slug == slug)
    }
}

#[cfg(test)]
mod tests {
    use super::{DocsIndex, Document};

    fn index() -> DocsIndex {
        DocsIndex {
            schema_version: 1,
            generated_at: "now".into(),
            source: "test".into(),
            documents: vec![Document {
                slug: "quickstart".into(),
                title: "Quickstart".into(),
                description: "Create a Flow".into(),
                audience: None,
                url: "https://docs.fideslayer.com/quickstart/".into(),
                markdown: "Create a Flow and start a Run.".into(),
            }],
        }
    }

    #[test]
    fn search_requires_all_terms_and_returns_documents() {
        let value = index();
        let matches = value.search("create flow", 10);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
        assert!(value.search("missing", 10).is_empty());
    }

    #[test]
    fn validation_rejects_unknown_schema() {
        let mut value = index();
        value.schema_version = 2;
        assert!(value.validate().is_err());
    }
}
