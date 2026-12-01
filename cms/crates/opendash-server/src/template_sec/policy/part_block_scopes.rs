use super::*;

pub(crate) fn extend_part_block_scopes(
    root: &mut BTreeMap<String, Option<UrlSourceKind>>,
    schema: &opendash_core::block_schema::BlockSchema,
) {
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
                    ("cover".to_owned(), FieldTemplateNode::Media),
                    (
                        "fields".to_owned(),
                        FieldTemplateNode::Group(BTreeMap::from([(
                            "summary".to_owned(),
                            FieldTemplateNode::Scalar,
                        )])),
                    ),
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
                ("cover_url".to_owned(), FieldTemplateNode::Url),
            ]),
        ))),
    );
}
