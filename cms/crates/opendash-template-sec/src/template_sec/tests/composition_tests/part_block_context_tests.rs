use super::*;

#[test]
fn part_locale_urls_have_typed_provenance_and_search_action_is_restricted() {
    let schema: opendash_core::block_schema::BlockSchema =
        serde_json::from_value(serde_json::json!({
            "schema_version": 1, "id": "demo/part", "title": "Part",
            "category": "content", "render": "render.html", "fields": []
        }))
        .unwrap();
    for source in [
        r#"<p>{{ __("Search", "demo") }}</p>"#,
        r#"<a href="{{ locale.home_url }}">{{ site.title }}</a>"#,
        r#"<nav>{% for item in locale.links %}<a href="{{ item.url }}" lang="{{ item.code }}">{{ item.label }}</a>{% endfor %}</nav>"#,
        r#"<form method="get" action="{{ locale.search_url }}"><input type="search" name="s" value="{{ search.query }}"></form>"#,
    ] {
        validate_block_template_untrusted("demo/part", source, &schema).unwrap();
    }
    for source in [
        r#"<p>{{ __("Link", {"url": locale.home_url}) }}</p>"#,
        r#"<p>{{ locale.home_url }}</p>"#,
        r#"<a href="{{ site.title }}">Bad</a>"#,
        r#"<form method="get" action="{{ locale.home_url }}"></form>"#,
        r#"{% set locale = 'bad' %}<div>{{ locale }}</div>"#,
    ] {
        assert!(
            validate_block_template_untrusted("demo/part", source, &schema).is_err(),
            "{source}"
        );
    }
}
