use super::*;

pub(crate) fn extend_part_block_scopes(
    root: &mut BTreeMap<String, Option<UrlSourceKind>>,
    schema: &opendash_core::block_schema::BlockSchema,
    entry_fields: &BTreeMap<String, FieldTemplateNode>,
) {
    let mut display = BTreeMap::new();
    for key in [
        "hero_eyebrow",
        "hero_title",
        "hero_description",
        "editorial_name",
        "editorial_bio",
        "enable_toc",
        "enable_bookmarks",
    ] {
        display.insert(key.to_owned(), FieldTemplateNode::Scalar);
    }
    for key in [
        "hero_primary",
        "hero_secondary",
        "contact_cta",
        "intro_page",
        "posts_link",
    ] {
        display.insert(
            key.to_owned(),
            FieldTemplateNode::Group(BTreeMap::from([
                ("url".into(), FieldTemplateNode::Url),
                ("label".into(), FieldTemplateNode::Scalar),
                ("title".into(), FieldTemplateNode::Scalar),
            ])),
        );
    }
    display.insert("editorial_avatar".into(), FieldTemplateNode::Media);
    display.insert(
        "topics_page".into(),
        FieldTemplateNode::Group(BTreeMap::from([("id".into(), FieldTemplateNode::Scalar)])),
    );
    display.insert(
        "featured_post".into(),
        FieldTemplateNode::Group(BTreeMap::from([("url".into(), FieldTemplateNode::Url)])),
    );
    let term = FieldTemplateNode::Group(BTreeMap::from([
        ("url".into(), FieldTemplateNode::Url),
        ("name".into(), FieldTemplateNode::Scalar),
    ]));
    display.insert(
        "topic_cards".into(),
        FieldTemplateNode::Repeater(BTreeMap::from([
            ("term".into(), term),
            ("description".into(), FieldTemplateNode::Scalar),
            ("icon".into(), FieldTemplateNode::Icon),
        ])),
    );
    display.insert(
        "tag_links".into(),
        FieldTemplateNode::Repeater(BTreeMap::from([
            ("url".into(), FieldTemplateNode::Url),
            ("name".into(), FieldTemplateNode::Scalar),
        ])),
    );
    root.insert(
        "display".into(),
        Some(UrlSourceKind::FieldNode(FieldTemplateNode::Group(display))),
    );
    for (name, node) in [
        (
            "site",
            FieldTemplateNode::Group(BTreeMap::from([
                ("title".to_owned(), FieldTemplateNode::Scalar),
                ("tagline".to_owned(), FieldTemplateNode::Scalar),
                ("current_year".to_owned(), FieldTemplateNode::Scalar),
            ])),
        ),
        (
            "locale",
            FieldTemplateNode::Group(BTreeMap::from([
                ("language_tag".to_owned(), FieldTemplateNode::Scalar),
                ("direction".to_owned(), FieldTemplateNode::Scalar),
                ("multilingual".to_owned(), FieldTemplateNode::Scalar),
                ("home_url".to_owned(), FieldTemplateNode::Url),
                ("search_url".to_owned(), FieldTemplateNode::Url),
                (
                    "links".to_owned(),
                    FieldTemplateNode::Repeater(BTreeMap::from([
                        ("label".to_owned(), FieldTemplateNode::Scalar),
                        ("code".to_owned(), FieldTemplateNode::Scalar),
                        ("url".to_owned(), FieldTemplateNode::Url),
                        ("current".to_owned(), FieldTemplateNode::Scalar),
                    ])),
                ),
            ])),
        ),
        (
            "search",
            FieldTemplateNode::Group(BTreeMap::from([
                ("query".to_owned(), FieldTemplateNode::Scalar),
                ("active".to_owned(), FieldTemplateNode::Scalar),
            ])),
        ),
    ] {
        root.insert(name.to_owned(), Some(UrlSourceKind::FieldNode(node)));
    }
    root.insert(
        "route".to_owned(),
        Some(UrlSourceKind::FieldNode(FieldTemplateNode::Group(
            BTreeMap::from([
                ("first_page".to_owned(), FieldTemplateNode::Scalar),
                ("content_type_label".to_owned(), FieldTemplateNode::Scalar),
                ("archive_url".to_owned(), FieldTemplateNode::Url),
            ]),
        ))),
    );
    if schema.allowed_contexts.as_ref().is_some_and(|contexts| {
        contexts
            .iter()
            .any(|c| c == "loop_item" || c == "part_entry")
    }) {
        root.insert(
            "entry".to_owned(),
            Some(UrlSourceKind::FieldNode(FieldTemplateNode::Group(
                BTreeMap::from([
                    ("id".to_owned(), FieldTemplateNode::Scalar),
                    ("title".to_owned(), FieldTemplateNode::Scalar),
                    ("slug".to_owned(), FieldTemplateNode::Scalar),
                    ("type_key".to_owned(), FieldTemplateNode::Scalar),
                    ("excerpt".to_owned(), FieldTemplateNode::Scalar),
                    ("published_at".to_owned(), FieldTemplateNode::Scalar),
                    (
                        "author".to_owned(),
                        FieldTemplateNode::Group(BTreeMap::from([(
                            "username".to_owned(),
                            FieldTemplateNode::Scalar,
                        )])),
                    ),
                    (
                        "field_list".to_owned(),
                        FieldTemplateNode::Repeater(BTreeMap::from([
                            ("key".to_owned(), FieldTemplateNode::Scalar),
                            ("label".to_owned(), FieldTemplateNode::Scalar),
                            ("field_type".to_owned(), FieldTemplateNode::Scalar),
                            ("is_entry_content".to_owned(), FieldTemplateNode::Scalar),
                            ("text".to_owned(), FieldTemplateNode::Scalar),
                            ("media".to_owned(), FieldTemplateNode::Media),
                            ("gallery".to_owned(), FieldTemplateNode::Gallery),
                            ("link".to_owned(), FieldTemplateNode::Link),
                        ])),
                    ),
                    ("reading_time_minutes".to_owned(), FieldTemplateNode::Scalar),
                    ("url".to_owned(), FieldTemplateNode::Url),
                    ("cover_url".to_owned(), FieldTemplateNode::MediaUrl),
                    ("cover_media".to_owned(), FieldTemplateNode::Media),
                    ("cover".to_owned(), FieldTemplateNode::Media),
                    (
                        "fields".to_owned(),
                        FieldTemplateNode::EntryFieldsMap({
                            let mut fields = entry_fields.clone();
                            fields
                                .entry("summary".to_owned())
                                .or_insert(FieldTemplateNode::Scalar);
                            fields
                        }),
                    ),
                    (
                        "all_terms".to_owned(),
                        FieldTemplateNode::Repeater(public_term_fields_map()),
                    ),
                    ("terms".to_owned(), FieldTemplateNode::TaxonomyTermsMap),
                    (
                        "primary_category".to_owned(),
                        FieldTemplateNode::Group(BTreeMap::from([
                            ("url".to_owned(), FieldTemplateNode::Url),
                            ("name".to_owned(), FieldTemplateNode::Scalar),
                        ])),
                    ),
                ]),
            ))),
        );
    }
    root.insert(
        "featured_story".to_owned(),
        Some(UrlSourceKind::FieldNode(FieldTemplateNode::Group(
            BTreeMap::from([
                ("id".to_owned(), FieldTemplateNode::Scalar),
                ("title".to_owned(), FieldTemplateNode::Scalar),
                ("excerpt".to_owned(), FieldTemplateNode::Scalar),
                ("url".to_owned(), FieldTemplateNode::Url),
                ("cover".to_owned(), FieldTemplateNode::Media),
                ("cover_url".to_owned(), FieldTemplateNode::MediaUrl),
            ]),
        ))),
    );
}

pub(super) fn public_term_fields_map() -> BTreeMap<String, FieldTemplateNode> {
    BTreeMap::from([
        ("id".to_owned(), FieldTemplateNode::Scalar),
        ("kind".to_owned(), FieldTemplateNode::Scalar),
        ("name".to_owned(), FieldTemplateNode::Scalar),
        ("slug".to_owned(), FieldTemplateNode::Scalar),
        ("url".to_owned(), FieldTemplateNode::Url),
    ])
}
