use super::Document;
use super::tests::index;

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
