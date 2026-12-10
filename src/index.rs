use std::collections::HashSet;

use reqwest::Url;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsIndex {
    pub schema_version: u32,
    pub generated_at: String,
    pub source: String,
    pub documents: Vec<Document>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub slug: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(
        default,
        alias = "canonicalSlug",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_canonical_slug",
        serialize_with = "serialize_canonical_slug"
    )]
    pub canonical_slug: Option<String>,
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
        if !is_non_blank(&self.generated_at) || !is_non_blank(&self.source) {
            return Err("docs index has invalid metadata".into());
        }
        let mut slugs = HashSet::new();
        for document in &self.documents {
            if !is_non_blank(&document.slug) {
                return Err("docs index contains an empty slug".into());
            }
            if !is_canonical(&document.slug) {
                return Err("docs index contains a non-canonical slug".into());
            }
            if let Some(canonical_slug) = &document.canonical_slug {
                if !is_non_blank(canonical_slug) {
                    return Err("docs index contains an empty canonical slug".into());
                }
                if !is_canonical(canonical_slug) {
                    return Err("docs index contains a non-canonical canonical slug".into());
                }
            }
            if !is_non_blank(&document.locale) {
                return Err("docs index contains an empty locale".into());
            }
            if !is_canonical(&document.locale) {
                return Err("docs index contains a non-canonical locale".into());
            }
            if [
                &document.title,
                &document.description,
                &document.url,
                &document.markdown,
            ]
            .iter()
            .any(|value| !is_non_blank(value))
            {
                return Err("docs index contains an invalid document".into());
            }
            if document
                .audience
                .as_deref()
                .is_some_and(|audience| !is_non_blank(audience))
            {
                return Err("docs index contains an empty audience".into());
            }
            if document
                .audience
                .as_deref()
                .is_some_and(|audience| audience != audience.trim())
            {
                return Err("docs index contains a non-canonical document audience".into());
            }
            if !is_safe_document_url(&document.url) {
                return Err("docs index contains an invalid document URL".into());
            }
            if !slugs.insert(document.slug.as_str()) {
                return Err(format!(
                    "docs index contains a duplicate slug: {}",
                    document.slug
                ));
            }
        }
        Ok(self)
    }

    pub fn search(&self, query: &str, limit: usize, locale: Option<&str>) -> Vec<&Document> {
        let terms: Vec<_> = query
            .split_whitespace()
            .map(|term| term.to_lowercase())
            .collect();
        if terms.is_empty() {
            return Vec::new();
        }
        self.documents
            .iter()
            .filter(|document| locale.is_none_or(|value| document.locale == value))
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

fn is_non_blank(value: &str) -> bool {
    value.chars().any(|character| {
        !character.is_whitespace() && !matches!(character, '\u{200B}' | '\u{2060}')
    })
}

fn is_canonical(value: &str) -> bool {
    value
        == value.trim_matches(|character: char| {
            character.is_whitespace() || matches!(character, '\u{200B}' | '\u{2060}')
        })
}

fn is_safe_document_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| !host.is_empty())
        && [
            url.path(),
            url.query().unwrap_or_default(),
            url.fragment().unwrap_or_default(),
        ]
        .iter()
        .all(|component| !has_malformed_percent_escape(component))
        && value == url.as_str()
}

fn has_malformed_percent_escape(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len()
                || !bytes[index + 1].is_ascii_hexdigit()
                || !bytes[index + 2].is_ascii_hexdigit()
            {
                return true;
            }
            index += 3;
        } else {
            index += 1;
        }
    }
    false
}

fn serialize_canonical_slug<S>(
    canonical_slug: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(canonical_slug.as_deref().unwrap_or_default())
}

fn deserialize_canonical_slug<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<Option<String>>::deserialize(deserializer)?
        .ok_or_else(|| D::Error::custom("canonicalSlug must be omitted or a non-null string"))
}

fn default_locale() -> String {
    "en".into()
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
                locale: "en".into(),
                canonical_slug: Some("quickstart".into()),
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
        let matches = value.search("create flow", 10, Some("en"));
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
        assert!(value.search("missing", 10, Some("en")).is_empty());
    }

    #[test]
    fn search_returns_no_documents_for_a_blank_query() {
        let value = index();

        for query in ["", " \t\n"] {
            assert!(value.search(query, 10, Some("en")).is_empty());
        }
    }

    #[test]
    fn search_splits_terms_across_unicode_whitespace() {
        let value = index();

        let matches = value.search("create\u{2003}flow", 10, Some("en"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
    }

    #[test]
    fn search_matches_titles_descriptions_and_markdown() {
        let mut value = index();
        value.documents.push(Document {
            slug: "title-match".into(),
            locale: "en".into(),
            canonical_slug: Some("title-match".into()),
            title: "Title-only phrase".into(),
            description: "No matching description".into(),
            audience: None,
            url: "https://docs.fideslayer.com/title-match/".into(),
            markdown: "No matching Markdown".into(),
        });
        value.documents.push(Document {
            slug: "description-match".into(),
            locale: "en".into(),
            canonical_slug: Some("description-match".into()),
            title: "No matching title".into(),
            description: "Description-only phrase".into(),
            audience: None,
            url: "https://docs.fideslayer.com/description-match/".into(),
            markdown: "No matching Markdown".into(),
        });
        value.documents.push(Document {
            slug: "markdown-match".into(),
            locale: "en".into(),
            canonical_slug: Some("markdown-match".into()),
            title: "No matching title".into(),
            description: "No matching description".into(),
            audience: None,
            url: "https://docs.fideslayer.com/markdown-match/".into(),
            markdown: "Markdown-only phrase".into(),
        });

        for (query, slug) in [
            ("title-only", "title-match"),
            ("description-only", "description-match"),
            ("markdown-only", "markdown-match"),
        ] {
            let matches = value.search(query, 10, Some("en"));
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0].slug, slug);
        }
    }

    #[test]
    fn search_matches_when_a_query_term_is_repeated() {
        let value = index();

        let matches = value.search("create flow create", 10, Some("en"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
    }

    #[test]
    fn search_is_case_insensitive() {
        let value = index();

        let matches = value.search("CREATE FLOW", 10, Some("en"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
    }

    #[test]
    fn search_is_case_insensitive_for_unicode_letters() {
        let mut value = index();
        value.documents.push(Document {
            slug: "demarrage".into(),
            locale: "fr".into(),
            canonical_slug: Some("quickstart".into()),
            title: "Démarrage rapide".into(),
            description: "Créer un Flow".into(),
            audience: None,
            url: "https://docs.fideslayer.com/fr/demarrage/".into(),
            markdown: "Créer un Flow et démarrer un Run.".into(),
        });

        let matches = value.search("DÉMARRAGE", 10, Some("fr"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "demarrage");
    }

    #[test]
    fn gets_documents_by_exact_slug() {
        let value = index();

        assert_eq!(
            value
                .get("quickstart")
                .map(|document| document.title.as_str()),
            Some("Quickstart")
        );
        assert!(value.get("Quickstart").is_none());
    }

    #[test]
    fn gets_exact_slug_after_a_prefix_match() {
        let mut value = index();
        let mut extended = value.documents[0].clone();
        extended.slug = "quickstart/advanced".into();
        extended.title = "Advanced quickstart".into();
        value.documents.insert(0, extended);

        for (slug, title) in [
            ("quickstart", "Quickstart"),
            ("quickstart/advanced", "Advanced quickstart"),
        ] {
            assert_eq!(
                value.get(slug).map(|document| document.title.as_str()),
                Some(title)
            );
        }
        for slug in ["quick", "quickstart/", " quickstart", "quickstart "] {
            assert!(value.get(slug).is_none(), "unexpected match for {slug:?}");
        }
    }

    #[test]
    fn search_filters_matching_documents_by_locale() {
        let mut value = index();
        value.documents.push(Document {
            slug: "demarrage".into(),
            locale: "fr".into(),
            canonical_slug: Some("quickstart".into()),
            title: "Démarrage rapide".into(),
            description: "Créer un Flow".into(),
            audience: None,
            url: "https://docs.fideslayer.com/fr/demarrage/".into(),
            markdown: "Créer un Flow et démarrer un Run.".into(),
        });

        let matches = value.search("flow", 10, Some("fr"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "demarrage");
    }

    #[test]
    fn search_requires_an_exact_locale_match() {
        let value = index();

        assert_eq!(value.search("flow", 10, Some("en")).len(), 1);
        for locale in ["e", "en-US", "EN", " en ", ""] {
            assert!(
                value.search("flow", 10, Some(locale)).is_empty(),
                "unexpected match for locale {locale:?}"
            );
        }
    }

    #[test]
    fn search_without_a_locale_returns_matches_from_every_locale() {
        let mut value = index();
        value.documents.push(Document {
            slug: "demarrage".into(),
            locale: "fr".into(),
            canonical_slug: Some("quickstart".into()),
            title: "Démarrage rapide".into(),
            description: "Créer un Flow".into(),
            audience: None,
            url: "https://docs.fideslayer.com/fr/demarrage/".into(),
            markdown: "Créer un Flow et démarrer un Run.".into(),
        });

        let matches = value.search("flow", 10, None);

        assert_eq!(
            matches
                .iter()
                .map(|document| document.slug.as_str())
                .collect::<Vec<_>>(),
            ["quickstart", "demarrage"]
        );
    }

    #[test]
    fn search_limits_matching_documents() {
        let mut value = index();
        value.documents.push(Document {
            slug: "flows".into(),
            locale: "en".into(),
            canonical_slug: Some("flows".into()),
            title: "Flows".into(),
            description: "Review a Flow".into(),
            audience: None,
            url: "https://docs.fideslayer.com/flows/".into(),
            markdown: "Review Flow runs.".into(),
        });

        let matches = value.search("flow", 1, Some("en"));

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "quickstart");
    }

    #[test]
    fn search_preserves_index_order_when_limited() {
        let mut value = index();
        value.documents.push(Document {
            slug: "flows".into(),
            locale: "en".into(),
            canonical_slug: Some("flows".into()),
            title: "Flows".into(),
            description: "Review a Flow".into(),
            audience: None,
            url: "https://docs.fideslayer.com/flows/".into(),
            markdown: "Review Flow runs.".into(),
        });

        let matches = value.search("flow", 2, Some("en"));

        assert_eq!(
            matches
                .iter()
                .map(|document| document.slug.as_str())
                .collect::<Vec<_>>(),
            ["quickstart", "flows"]
        );
    }

    #[test]
    fn search_with_a_zero_limit_returns_no_documents() {
        let value = index();

        assert!(value.search("flow", 0, Some("en")).is_empty());
    }

    #[test]
    fn search_does_not_match_slugs_or_urls() {
        let mut value = index();
        value.documents[0].slug = "slug-only-marker".into();
        value.documents[0].url = "https://docs.fideslayer.com/url-only-marker/".into();

        for (field, query) in [("slug", "slug-only-marker"), ("url", "url-only-marker")] {
            assert!(
                value.search(query, 10, Some("en")).is_empty(),
                "{field} must not be searched"
            );
        }
    }

    #[test]
    fn validation_rejects_unknown_schema() {
        let mut value = index();
        value.schema_version = 2;
        assert!(value.validate().is_err());
    }

    #[test]
    fn validation_accepts_an_empty_document_collection() {
        let mut value = index();
        value.documents.clear();

        assert!(value.validate().is_ok());
    }

    #[test]
    fn validation_rejects_blank_index_metadata() {
        for value in ["", " \t\n"] {
            let mut generated_at = index();
            generated_at.generated_at = value.into();
            assert_eq!(
                generated_at.validate().unwrap_err(),
                "docs index has invalid metadata"
            );

            let mut source = index();
            source.source = value.into();
            assert_eq!(
                source.validate().unwrap_err(),
                "docs index has invalid metadata"
            );
        }
    }

    #[test]
    fn validation_rejects_blank_document_slugs() {
        for slug in ["", " \t\n"] {
            let mut value = index();
            value.documents[0].slug = slug.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an empty slug"
            );
        }
    }

    #[test]
    fn validation_rejects_document_slugs_with_leading_or_trailing_whitespace() {
        for slug in [" quickstart", "quickstart ", "\tquickstart\n"] {
            let mut value = index();
            value.documents[0].slug = slug.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains a non-canonical slug"
            );
        }
    }

    #[test]
    fn validation_rejects_nonempty_canonical_slugs_with_leading_or_trailing_whitespace() {
        for canonical_slug in [
            " quickstart",
            "quickstart ",
            "\tquickstart\n",
            "\u{2003}quickstart\u{2003}",
        ] {
            let mut value = index();
            value.documents[0].canonical_slug = Some(canonical_slug.into());
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains a non-canonical canonical slug"
            );
        }
    }

    #[test]
    fn validation_rejects_blank_document_locales() {
        for locale in ["", " \t\n"] {
            let mut value = index();
            value.documents[0].locale = locale.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an empty locale"
            );
        }
    }

    #[test]
    fn validation_rejects_document_locales_with_leading_or_trailing_whitespace() {
        for locale in [" fr", "fr ", "\tfr\n"] {
            let mut value = index();
            value.documents[0].locale = locale.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains a non-canonical locale"
            );
        }
    }

    #[test]
    fn validation_rejects_blank_document_audiences() {
        for audience in ["", " \t\n"] {
            let mut value = index();
            value.documents[0].audience = Some(audience.into());
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an empty audience"
            );
        }
    }

    #[test]
    fn validation_rejects_document_audiences_with_leading_or_trailing_whitespace() {
        for audience in [" internal", "internal ", "\tinternal\n"] {
            let mut value = index();
            value.documents[0].audience = Some(audience.into());

            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains a non-canonical document audience"
            );
        }
    }

    #[test]
    fn validation_rejects_canonical_fields_with_leading_or_trailing_invisible_format_characters() {
        for value in [
            "\u{200B}quickstart",
            "quickstart\u{200B}",
            "\u{2060}quickstart",
            "quickstart\u{2060}",
        ] {
            let mut slug = index();
            slug.documents[0].slug = value.into();
            assert_eq!(
                slug.validate().unwrap_err(),
                "docs index contains a non-canonical slug"
            );

            let mut canonical_slug = index();
            canonical_slug.documents[0].canonical_slug = Some(value.into());
            assert_eq!(
                canonical_slug.validate().unwrap_err(),
                "docs index contains a non-canonical canonical slug"
            );

            let mut locale = index();
            locale.documents[0].locale = value.into();
            assert_eq!(
                locale.validate().unwrap_err(),
                "docs index contains a non-canonical locale"
            );
        }
    }

    #[test]
    fn validation_rejects_blank_required_document_fields() {
        for value in ["", " \t\n"] {
            let mut title = index();
            title.documents[0].title = value.into();
            assert_eq!(
                title.validate().unwrap_err(),
                "docs index contains an invalid document"
            );

            let mut description = index();
            description.documents[0].description = value.into();
            assert_eq!(
                description.validate().unwrap_err(),
                "docs index contains an invalid document"
            );

            let mut url = index();
            url.documents[0].url = value.into();
            assert_eq!(
                url.validate().unwrap_err(),
                "docs index contains an invalid document"
            );

            let mut markdown = index();
            markdown.documents[0].markdown = value.into();
            assert_eq!(
                markdown.validate().unwrap_err(),
                "docs index contains an invalid document"
            );
        }
    }

    #[test]
    fn validation_rejects_non_https_or_credential_bearing_document_urls() {
        for url in [
            "http://docs.fideslayer.com/quickstart/",
            "https://reader:secret@docs.fideslayer.com/quickstart/",
            "https://:443/quickstart/",
            "not-a-url",
        ] {
            let mut value = index();
            value.documents[0].url = url.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an invalid document URL"
            );
        }
    }

    #[test]
    fn validation_rejects_document_urls_with_malformed_percent_escapes() {
        for url in [
            "https://docs.fideslayer.com/quickstart/%zz",
            "https://docs.fideslayer.com/quickstart/?redirect=%zz",
            "https://docs.fideslayer.com/quickstart/#section%zz",
            "https://docs.fideslayer.com/quickstart/%",
            "https://docs.fideslayer.com/quickstart/%2",
            "https://docs.fideslayer.com/quickstart/?redirect=%",
            "https://docs.fideslayer.com/quickstart/?redirect=%2",
            "https://docs.fideslayer.com/quickstart/#section%",
            "https://docs.fideslayer.com/quickstart/#section%2",
            "https://docs.fideslayer.com/quickstart/%20%",
            "https://docs.fideslayer.com/quickstart/?redirect=%20%2",
            "https://docs.fideslayer.com/quickstart/#section%20%zz",
            "https://docs.fideslayer.com/quickstart/%2zguide/",
            "https://docs.fideslayer.com/quickstart/?redirect=%2z&next=/flows",
            "https://docs.fideslayer.com/quickstart/#section%2zone",
        ] {
            let mut value = index();
            value.documents[0].url = url.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an invalid document URL",
                "one-digit escape mid-string must be rejected: {url}"
            );
        }
    }

    #[test]
    fn validation_accepts_canonical_document_urls_with_valid_percent_escapes() {
        for url in [
            "https://docs.fideslayer.com/quickstart/%20",
            "https://docs.fideslayer.com/quickstart/?redirect=%2Fflows",
            "https://docs.fideslayer.com/quickstart/#section%20one",
        ] {
            let mut value = index();
            value.documents[0].url = url.into();
            assert!(value.validate().is_ok(), "expected valid URL {url}");
        }
    }

    #[test]
    fn validation_rejects_published_document_urls_that_require_normalization() {
        for url in [
            "HTTPS://docs.fideslayer.com/quickstart/",
            "https://docs.fideslayer.com:443/quickstart/",
            "https://docs.fideslayer.com",
            " https://docs.fideslayer.com/quickstart/",
            "https://docs.fideslayer.com/quickstart/ \t",
        ] {
            let mut value = index();
            value.documents[0].url = url.into();
            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an invalid document URL"
            );
        }
    }

    #[test]
    fn validation_rejects_duplicate_document_slugs() {
        let mut value = index();
        value.documents.push(value.documents[0].clone());

        assert_eq!(
            value.validate().unwrap_err(),
            "docs index contains a duplicate slug: quickstart"
        );
    }

    #[test]
    fn validation_rejects_duplicate_slugs_across_locales() {
        let mut value = index();
        let mut french_copy = value.documents[0].clone();
        french_copy.locale = "fr".into();
        french_copy.canonical_slug = Some("demarrage".into());
        value.documents.push(french_copy);

        assert_eq!(
            value.validate().unwrap_err(),
            "docs index contains a duplicate slug: quickstart"
        );
    }

    #[test]
    fn preserves_legacy_canonical_slug_omission_when_serializing() {
        let value: DocsIndex = serde_json::from_value(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": [{
                "slug": "quickstart",
                "title": "Quickstart",
                "description": "Start here",
                "audience": null,
                "url": "https://docs.fideslayer.com/quickstart/",
                "markdown": "Create a Flow."
            }]
        }))
        .expect("legacy docs index should deserialize");

        assert_eq!(value.documents[0].locale, "en");
        assert_eq!(value.documents[0].canonical_slug, None);
        assert!(value.clone().validate().is_ok());
        let serialized = serde_json::to_value(value).expect("legacy docs index should serialize");
        assert!(serialized["documents"][0].get("canonicalSlug").is_none());
        let round_trip: DocsIndex =
            serde_json::from_value(serialized).expect("serialized legacy index should deserialize");
        assert!(round_trip.validate().is_ok());
    }

    #[test]
    fn validation_rejects_an_explicitly_blank_canonical_slug() {
        let value: DocsIndex = serde_json::from_value(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": [{
                "slug": "quickstart",
                "canonicalSlug": "",
                "title": "Quickstart",
                "description": "Start here",
                "url": "https://docs.fideslayer.com/quickstart/",
                "markdown": "Create a Flow."
            }]
        }))
        .expect("index with an explicit canonical slug should deserialize");

        assert_eq!(
            value.validate().unwrap_err(),
            "docs index contains an empty canonical slug"
        );
    }

    #[test]
    fn rejects_an_explicitly_null_canonical_slug() {
        let result = serde_json::from_value::<DocsIndex>(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": [{
                "slug": "quickstart",
                "canonicalSlug": null,
                "title": "Quickstart",
                "description": "Start here",
                "url": "https://docs.fideslayer.com/quickstart/",
                "markdown": "Create a Flow."
            }]
        }));

        assert!(result.is_err());
    }

    #[test]
    fn deserializes_camel_case_canonical_slug_from_published_indexes() {
        let value: DocsIndex = serde_json::from_value(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": [{
                "slug": "quickstart",
                "locale": "en",
                "canonicalSlug": "quickstart",
                "title": "Quickstart",
                "description": "Start here",
                "audience": null,
                "url": "https://docs.fideslayer.com/quickstart/",
                "markdown": "Create a Flow."
            }]
        }))
        .expect("published docs index should deserialize");

        assert_eq!(
            value.documents[0].canonical_slug.as_deref(),
            Some("quickstart")
        );
    }

    #[test]
    fn serializes_docs_index_with_published_camel_case_fields() {
        let value = serde_json::to_value(index()).expect("docs index should serialize");

        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["generatedAt"], "now");
        assert_eq!(value["documents"][0]["canonicalSlug"], "quickstart");
        assert!(value.get("schema_version").is_none());
        assert!(value["documents"][0].get("canonical_slug").is_none());
    }

    #[test]
    fn validation_rejects_invisible_format_only_canonical_slugs() {
        for canonical_slug in ["\u{200B}", "\u{2060}"] {
            let mut value = index();
            value.documents[0].canonical_slug = Some(canonical_slug.into());

            assert_eq!(
                value.validate().unwrap_err(),
                "docs index contains an empty canonical slug"
            );
        }
    }
}
