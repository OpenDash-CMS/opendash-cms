use std::collections::BTreeMap;

use serde_json::json;

use crate::{
    field_schema::{ConditionOp, ConditionRule, FieldSpec, FieldType, SelectOptionsSource},
    l10n::mark_msgid,
};

use super::{
    CoreSetDef,
    core_layout_sets::radius_options,
    core_query_sets::{cond, opt},
    insert_core_set,
};

fn section_header_fields() -> Vec<FieldSpec> {
    let mut eyebrow = FieldSpec::new(FieldType::Text, "eyebrow", mark_msgid("Eyebrow"));
    eyebrow.max_chars = Some(64);

    let mut heading = FieldSpec::new(FieldType::Text, "heading", mark_msgid("Heading"));
    heading.max_chars = Some(160);

    let mut heading_tag =
        FieldSpec::new(FieldType::Select, "heading_tag", mark_msgid("Heading Tag"));
    heading_tag.options = vec![
        opt("h1", mark_msgid("H1")),
        opt("h2", mark_msgid("H2")),
        opt("h3", mark_msgid("H3")),
        opt("p", mark_msgid("Paragraph")),
    ];
    heading_tag.default = Some(json!("h2"));

    let mut description = FieldSpec::new(
        FieldType::Textarea,
        "description",
        mark_msgid("Description"),
    );
    description.rows = Some(3);
    description.max_chars = Some(600);

    let mut align = FieldSpec::new(FieldType::RadioButtons, "align", mark_msgid("Alignment"));
    align.options = vec![
        opt("left", mark_msgid("Left")),
        opt("center", mark_msgid("Center")),
        opt("right", mark_msgid("Right")),
    ];
    align.default = Some(json!("left"));

    let cta = FieldSpec::new(FieldType::Link, "cta", mark_msgid("Call to Action"));

    vec![eyebrow, heading, heading_tag, description, align, cta]
}

fn typography_style_fields() -> Vec<FieldSpec> {
    let mut size = FieldSpec::new(FieldType::Select, "size", mark_msgid("Text Size"));
    size.options = vec![
        opt("xs", mark_msgid("XS")),
        opt("sm", mark_msgid("SM")),
        opt("md", mark_msgid("MD")),
        opt("lg", mark_msgid("LG")),
        opt("xl", mark_msgid("XL")),
        opt("2xl", mark_msgid("2XL")),
        opt("3xl", mark_msgid("3XL")),
        opt("4xl", mark_msgid("4XL")),
        opt("5xl", mark_msgid("5XL")),
        opt("6xl", mark_msgid("6XL")),
        opt("display", mark_msgid("Display")),
    ];
    size.default = Some(json!("md"));
    size.responsive = true;

    let mut weight = FieldSpec::new(FieldType::Select, "weight", mark_msgid("Font Weight"));
    weight.options = vec![
        opt("normal", mark_msgid("Normal")),
        opt("medium", mark_msgid("Medium")),
        opt("semibold", mark_msgid("Semibold")),
        opt("bold", mark_msgid("Bold")),
        opt("extrabold", mark_msgid("Extra Bold")),
    ];
    weight.default = Some(json!("normal"));

    let mut font_family =
        FieldSpec::new(FieldType::Select, "font_family", mark_msgid("Font Family"));
    font_family.options = vec![
        opt("heading", mark_msgid("Heading")),
        opt("body", mark_msgid("Body")),
        opt("mono", mark_msgid("Monospace")),
    ];
    font_family.default = Some(json!("body"));

    let mut align = FieldSpec::new(FieldType::RadioButtons, "align", mark_msgid("Alignment"));
    align.options = vec![
        opt("left", mark_msgid("Left")),
        opt("center", mark_msgid("Center")),
        opt("right", mark_msgid("Right")),
        opt("justify", mark_msgid("Justify")),
    ];
    align.default = Some(json!("left"));
    align.responsive = true;

    let color = FieldSpec::new(FieldType::Color, "color", mark_msgid("Text Color"));

    let mut max_lines = FieldSpec::new(
        FieldType::Select,
        "max_lines",
        mark_msgid("Max Lines (Clamp)"),
    );
    max_lines.options = vec![
        opt("none", mark_msgid("Unlimited")),
        opt("1", mark_msgid("1 line")),
        opt("2", mark_msgid("2 lines")),
        opt("3", mark_msgid("3 lines")),
        opt("4", mark_msgid("4 lines")),
    ];
    max_lines.default = Some(json!("none"));

    vec![size, weight, font_family, align, color, max_lines]
}

fn cta_button_fields() -> Vec<FieldSpec> {
    let link = FieldSpec::new(FieldType::Link, "link", mark_msgid("Link"));

    let mut variant = FieldSpec::new(FieldType::Select, "variant", mark_msgid("Variant"));
    variant.options = vec![
        opt("primary", mark_msgid("Primary")),
        opt("secondary", mark_msgid("Secondary")),
        opt("outline", mark_msgid("Outline")),
        opt("ghost", mark_msgid("Ghost")),
        opt("contrast", mark_msgid("Contrast")),
        opt("link", mark_msgid("Link Style")),
    ];
    variant.default = Some(json!("primary"));

    let mut size = FieldSpec::new(FieldType::RadioButtons, "size", mark_msgid("Button Size"));
    size.options = vec![
        opt("xs", mark_msgid("XS")),
        opt("sm", mark_msgid("SM")),
        opt("md", mark_msgid("MD")),
        opt("lg", mark_msgid("LG")),
        opt("xl", mark_msgid("XL")),
    ];
    size.default = Some(json!("md"));

    let mut radius = FieldSpec::new(FieldType::Select, "radius", mark_msgid("Border Radius"));
    radius.options = vec![
        opt("theme", mark_msgid("Theme Default")),
        opt("none", mark_msgid("None")),
        opt("md", mark_msgid("Medium")),
        opt("lg", mark_msgid("Large")),
        opt("full", mark_msgid("Full Pill")),
    ];
    radius.default = Some(json!("theme"));

    let icon = FieldSpec::new(FieldType::Icon, "icon", mark_msgid("Icon"));

    let mut icon_pos = FieldSpec::new(
        FieldType::RadioButtons,
        "icon_pos",
        mark_msgid("Icon Position"),
    );
    icon_pos.options = vec![
        opt("left", mark_msgid("Left")),
        opt("right", mark_msgid("Right")),
    ];
    icon_pos.default = Some(json!("left"));
    icon_pos.conditions = Some(vec![vec![ConditionRule {
        field: "icon".to_owned(),
        op: ConditionOp::NotEmpty,
        value: None,
    }]]);

    vec![link, variant, size, radius, icon, icon_pos]
}

fn media_frame_fields() -> Vec<FieldSpec> {
    let mut aspect_ratio = FieldSpec::new(
        FieldType::Select,
        "aspect_ratio",
        mark_msgid("Aspect Ratio"),
    );
    aspect_ratio.options = vec![
        opt("auto", mark_msgid("Original")),
        opt("1_1", mark_msgid("1:1 Square")),
        opt("4_3", mark_msgid("4:3 Classic")),
        opt("3_2", mark_msgid("3:2 Photo")),
        opt("16_9", mark_msgid("16:9 Wide")),
        opt("21_9", mark_msgid("21:9 Cinema")),
        opt("3_4", mark_msgid("3:4 Portrait")),
        opt("4_5", mark_msgid("4:5 Editorial")),
    ];
    aspect_ratio.default = Some(json!("auto"));

    let mut object_fit = FieldSpec::new(
        FieldType::RadioButtons,
        "object_fit",
        mark_msgid("Image Fit"),
    );
    object_fit.options = vec![
        opt("cover", mark_msgid("Cover")),
        opt("contain", mark_msgid("Contain")),
    ];
    object_fit.default = Some(json!("cover"));

    let mut radius = FieldSpec::new(FieldType::Select, "radius", mark_msgid("Border Radius"));
    radius.options = radius_options();
    radius.default = Some(json!("theme"));

    vec![aspect_ratio, object_fit, radius]
}

fn product_card_display_fields() -> Vec<FieldSpec> {
    let mut aspect_ratio = FieldSpec::new(
        FieldType::Select,
        "aspect_ratio",
        mark_msgid("Image Aspect Ratio"),
    );
    aspect_ratio.options = vec![
        opt("1_1", mark_msgid("1:1 Square")),
        opt("3_4", mark_msgid("3:4 Portrait")),
        opt("4_5", mark_msgid("4:5 Editorial")),
        opt("4_3", mark_msgid("4:3 Classic")),
        opt("16_9", mark_msgid("16:9 Wide")),
    ];
    aspect_ratio.default = Some(json!("1_1"));

    let mut show_category = FieldSpec::new(
        FieldType::Boolean,
        "show_category",
        mark_msgid("Show Category"),
    );
    show_category.default = Some(json!(false));

    let mut show_rating = FieldSpec::new(
        FieldType::Boolean,
        "show_rating",
        mark_msgid("Show Rating Stars"),
    );
    show_rating.default = Some(json!(true));

    let mut show_badges = FieldSpec::new(
        FieldType::Boolean,
        "show_badges",
        mark_msgid("Show Sale & Stock Badges"),
    );
    show_badges.default = Some(json!(true));

    let mut show_quick_add = FieldSpec::new(
        FieldType::Boolean,
        "show_quick_add",
        mark_msgid("Show Add to Cart Button"),
    );
    show_quick_add.default = Some(json!(true));

    let mut show_wishlist = FieldSpec::new(
        FieldType::Boolean,
        "show_wishlist",
        mark_msgid("Show Wishlist Button"),
    );
    show_wishlist.default = Some(json!(false));

    let mut show_compare = FieldSpec::new(
        FieldType::Boolean,
        "show_compare",
        mark_msgid("Show Compare Button"),
    );
    show_compare.default = Some(json!(false));

    let mut show_quick_view = FieldSpec::new(
        FieldType::Boolean,
        "show_quick_view",
        mark_msgid("Show Quick View Button"),
    );
    show_quick_view.default = Some(json!(false));

    let mut show_sold_count = FieldSpec::new(
        FieldType::Boolean,
        "show_sold_count",
        mark_msgid("Show Sold Count"),
    );
    show_sold_count.default = Some(json!(false));

    let mut card_surface = FieldSpec::new(
        FieldType::Select,
        "card_surface",
        mark_msgid("Card Surface"),
    );
    card_surface.options = vec![
        opt("flat", mark_msgid("Flat")),
        opt("bordered", mark_msgid("Bordered")),
        opt("elevated", mark_msgid("Elevated")),
    ];
    card_surface.default = Some(json!("bordered"));

    vec![
        aspect_ratio,
        show_category,
        show_rating,
        show_badges,
        show_quick_add,
        show_wishlist,
        show_compare,
        show_quick_view,
        show_sold_count,
        card_surface,
    ]
}

fn entry_card_display_fields() -> Vec<FieldSpec> {
    let mut show_image = FieldSpec::new(
        FieldType::Boolean,
        "show_image",
        mark_msgid("Show Featured Image"),
    );
    show_image.default = Some(json!(true));

    let mut aspect_ratio = FieldSpec::new(
        FieldType::Select,
        "aspect_ratio",
        mark_msgid("Image Aspect Ratio"),
    );
    aspect_ratio.options = vec![
        opt("auto", mark_msgid("Original")),
        opt("16_9", mark_msgid("16:9 Wide")),
        opt("4_3", mark_msgid("4:3 Classic")),
        opt("3_2", mark_msgid("3:2 Photo")),
        opt("1_1", mark_msgid("1:1 Square")),
        opt("3_4", mark_msgid("3:4 Portrait")),
    ];
    aspect_ratio.default = Some(json!("16_9"));
    aspect_ratio.conditions = Some(cond("show_image", ConditionOp::Eq, json!(true)));

    let mut show_taxonomy = FieldSpec::new(
        FieldType::Boolean,
        "show_taxonomy",
        mark_msgid("Show Terms"),
    );
    show_taxonomy.default = Some(json!(true));

    let mut show_date = FieldSpec::new(
        FieldType::Boolean,
        "show_date",
        mark_msgid("Show Published Date"),
    );
    show_date.default = Some(json!(true));

    let mut show_author =
        FieldSpec::new(FieldType::Boolean, "show_author", mark_msgid("Show Author"));
    show_author.default = Some(json!(false));

    let mut show_reading_time = FieldSpec::new(
        FieldType::Boolean,
        "show_reading_time",
        mark_msgid("Show Reading Time"),
    );
    show_reading_time.default = Some(json!(false));

    let mut show_excerpt = FieldSpec::new(
        FieldType::Boolean,
        "show_excerpt",
        mark_msgid("Show Excerpt"),
    );
    show_excerpt.default = Some(json!(true));

    let mut excerpt_lines = FieldSpec::new(
        FieldType::Select,
        "excerpt_lines",
        mark_msgid("Excerpt Max Lines"),
    );
    excerpt_lines.options = vec![
        opt("none", mark_msgid("Unlimited")),
        opt("2", mark_msgid("2 lines")),
        opt("3", mark_msgid("3 lines")),
        opt("4", mark_msgid("4 lines")),
    ];
    excerpt_lines.default = Some(json!("2"));
    excerpt_lines.conditions = Some(cond("show_excerpt", ConditionOp::Eq, json!(true)));

    let mut readmore_label = FieldSpec::new(
        FieldType::Text,
        "readmore_label",
        mark_msgid("Read More Label"),
    );
    readmore_label.max_chars = Some(80);
    readmore_label.default = Some(json!("Read more"));

    vec![
        show_image,
        aspect_ratio,
        show_taxonomy,
        show_date,
        show_author,
        show_reading_time,
        show_excerpt,
        excerpt_lines,
        readmore_label,
    ]
}

fn taxonomy_filter_bar_fields() -> Vec<FieldSpec> {
    let enabled = cond("show_taxonomy_filter", ConditionOp::Eq, json!(true));

    let mut show_taxonomy_filter = FieldSpec::new(
        FieldType::Boolean,
        "show_taxonomy_filter",
        mark_msgid("Show Taxonomy Filter Bar"),
    );
    show_taxonomy_filter.default = Some(json!(false));

    let mut filter_taxonomy = FieldSpec::new(
        FieldType::Select,
        "filter_taxonomy",
        mark_msgid("Filter Bar Taxonomy"),
    );
    filter_taxonomy.options_source = Some(SelectOptionsSource::Taxonomies);
    filter_taxonomy.allow_null = true;
    filter_taxonomy.conditions = Some(enabled.clone());

    let mut filter_all_label = FieldSpec::new(
        FieldType::Text,
        "filter_all_label",
        mark_msgid("\"All\" Button Label"),
    );
    filter_all_label.max_chars = Some(60);
    filter_all_label.conditions = Some(enabled.clone());

    let mut filter_all_url = FieldSpec::new(
        FieldType::Text,
        "filter_all_url",
        mark_msgid("\"All\" Destination URL"),
    );
    filter_all_url.max_chars = Some(200);
    filter_all_url.conditions = Some(enabled.clone());

    let mut filter_hide_empty = FieldSpec::new(
        FieldType::Boolean,
        "filter_hide_empty",
        mark_msgid("Hide Empty Filter Terms"),
    );
    filter_hide_empty.default = Some(json!(true));
    filter_hide_empty.conditions = Some(enabled);

    vec![
        show_taxonomy_filter,
        filter_taxonomy,
        filter_all_label,
        filter_all_url,
        filter_hide_empty,
    ]
}

fn pagination_controls_fields() -> Vec<FieldSpec> {
    let not_none = cond("pagination_mode", ConditionOp::Neq, json!("none"));

    let mut pagination_mode = FieldSpec::new(
        FieldType::RadioButtons,
        "pagination_mode",
        mark_msgid("Pagination Style"),
    );
    pagination_mode.options = vec![
        opt("none", mark_msgid("None")),
        opt("numbers", mark_msgid("Page Numbers")),
        opt("prev_next", mark_msgid("Previous / Next")),
        opt("compact", mark_msgid("Compact")),
    ];
    pagination_mode.default = Some(json!("numbers"));

    let mut prev_label =
        FieldSpec::new(FieldType::Text, "prev_label", mark_msgid("Previous Label"));
    prev_label.max_chars = Some(512);
    prev_label.conditions = Some(not_none.clone());

    let mut next_label = FieldSpec::new(FieldType::Text, "next_label", mark_msgid("Next Label"));
    next_label.max_chars = Some(512);
    next_label.conditions = Some(not_none.clone());

    let mut align = FieldSpec::new(FieldType::RadioButtons, "align", mark_msgid("Alignment"));
    align.options = vec![
        opt("left", mark_msgid("Left")),
        opt("center", mark_msgid("Center")),
        opt("right", mark_msgid("Right")),
    ];
    align.default = Some(json!("center"));
    align.responsive = true;
    align.conditions = Some(not_none.clone());

    let mut appearance = FieldSpec::new(FieldType::Select, "appearance", mark_msgid("Appearance"));
    appearance.options = vec![
        opt("outlined", mark_msgid("Outlined")),
        opt("plain", mark_msgid("Plain")),
    ];
    appearance.default = Some(json!("outlined"));
    appearance.conditions = Some(not_none);

    vec![pagination_mode, prev_label, next_label, align, appearance]
}

fn empty_fallback_fields() -> Vec<FieldSpec> {
    let mut hide_if_empty = FieldSpec::new(
        FieldType::Boolean,
        "hide_if_empty",
        mark_msgid("Hide Block When Empty"),
    );
    hide_if_empty.default = Some(json!(false));

    let mut empty_message = FieldSpec::new(
        FieldType::Text,
        "empty_message",
        mark_msgid("Empty State Message"),
    );
    empty_message.max_chars = Some(512);
    empty_message.conditions = Some(cond("hide_if_empty", ConditionOp::Eq, json!(false)));

    vec![hide_if_empty, empty_message]
}

pub(super) fn register_content_sets(out: &mut BTreeMap<String, CoreSetDef>) {
    insert_core_set(
        out,
        "core/section_header",
        mark_msgid("Section Header"),
        section_header_fields(),
    );
    insert_core_set(
        out,
        "core/typography_style",
        mark_msgid("Typography"),
        typography_style_fields(),
    );
    insert_core_set(
        out,
        "core/cta_button",
        mark_msgid("Button"),
        cta_button_fields(),
    );
    insert_core_set(
        out,
        "core/media_frame",
        mark_msgid("Media Frame"),
        media_frame_fields(),
    );
    insert_core_set(
        out,
        "core/product_card_display",
        mark_msgid("Product Card Display"),
        product_card_display_fields(),
    );
    insert_core_set(
        out,
        "core/entry_card_display",
        mark_msgid("Entry Card Display"),
        entry_card_display_fields(),
    );
    insert_core_set(
        out,
        "core/taxonomy_filter_bar",
        mark_msgid("Taxonomy Filter Bar"),
        taxonomy_filter_bar_fields(),
    );
    insert_core_set(
        out,
        "core/pagination_controls",
        mark_msgid("Pagination"),
        pagination_controls_fields(),
    );
    insert_core_set(
        out,
        "core/empty_fallback",
        mark_msgid("Empty State"),
        empty_fallback_fields(),
    );
}
