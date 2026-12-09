use std::collections::BTreeMap;

use serde_json::json;

use crate::{
    field_schema::{
        ConditionOp, ConditionRule, CssUnit, FieldSpec, FieldType, MediaFieldKind, SpacingProperty,
    },
    l10n::mark_msgid,
};

use super::{
    CoreSetDef,
    core_query_sets::{cond, opt},
    insert_core_set,
};

pub(super) fn radius_options() -> Vec<crate::field_schema::SelectOption> {
    vec![
        opt("theme", mark_msgid("Theme Default")),
        opt("none", mark_msgid("None")),
        opt("sm", mark_msgid("Small")),
        opt("md", mark_msgid("Medium")),
        opt("lg", mark_msgid("Large")),
        opt("xl", mark_msgid("Extra Large")),
        opt("2xl", mark_msgid("2XL")),
        opt("full", mark_msgid("Full Pill")),
    ]
}

fn grid_layout_fields() -> Vec<FieldSpec> {
    let mut columns = FieldSpec::new(FieldType::Range, "columns", mark_msgid("Columns"));
    columns.min = Some(1.0);
    columns.max = Some(6.0);
    columns.step = Some(1.0);
    columns.default = Some(json!(3));
    columns.responsive = true;

    let mut gap = FieldSpec::new(FieldType::Range, "gap", mark_msgid("Grid Gap"));
    gap.min = Some(0.0);
    gap.max = Some(64.0);
    gap.step = Some(4.0);
    gap.unit = Some(CssUnit::Px);
    gap.default = Some(json!(24));
    gap.responsive = true;
    gap.css_var = Some("--od-grid-gap".to_owned());

    vec![columns, gap]
}

fn carousel_controls_fields() -> Vec<FieldSpec> {
    let mut slides_per_view = FieldSpec::new(
        FieldType::Range,
        "slides_per_view",
        mark_msgid("Slides Per View"),
    );
    slides_per_view.min = Some(1.0);
    slides_per_view.max = Some(6.0);
    slides_per_view.step = Some(1.0);
    slides_per_view.default = Some(json!(3));
    slides_per_view.responsive = true;

    let mut gap = FieldSpec::new(FieldType::Range, "gap", mark_msgid("Slide Gap"));
    gap.min = Some(0.0);
    gap.max = Some(64.0);
    gap.step = Some(4.0);
    gap.unit = Some(CssUnit::Px);
    gap.default = Some(json!(16));
    gap.responsive = true;

    let mut show_arrows = FieldSpec::new(
        FieldType::Boolean,
        "show_arrows",
        mark_msgid("Show Navigation Arrows"),
    );
    show_arrows.default = Some(json!(true));

    let mut show_dots = FieldSpec::new(
        FieldType::Boolean,
        "show_dots",
        mark_msgid("Show Pagination Dots"),
    );
    show_dots.default = Some(json!(true));

    let mut loop_slides = FieldSpec::new(FieldType::Boolean, "loop", mark_msgid("Infinite Loop"));
    loop_slides.default = Some(json!(false));

    let mut autoplay_seconds = FieldSpec::new(
        FieldType::Range,
        "autoplay_seconds",
        mark_msgid("Autoplay Interval (s)"),
    );
    autoplay_seconds.min = Some(0.0);
    autoplay_seconds.max = Some(15.0);
    autoplay_seconds.step = Some(1.0);
    autoplay_seconds.default = Some(json!(0));

    vec![
        slides_per_view,
        gap,
        show_arrows,
        show_dots,
        loop_slides,
        autoplay_seconds,
    ]
}

fn flex_alignment_fields() -> Vec<FieldSpec> {
    let mut direction =
        FieldSpec::new(FieldType::RadioButtons, "direction", mark_msgid("Direction"));
    direction.options = vec![
        opt("column", mark_msgid("Vertical")),
        opt("row", mark_msgid("Horizontal")),
    ];
    direction.default = Some(json!("column"));
    direction.responsive = true;

    let mut wrap = FieldSpec::new(FieldType::Boolean, "wrap", mark_msgid("Wrap Items"));
    wrap.default = Some(json!(false));

    let mut justify = FieldSpec::new(FieldType::Select, "justify", mark_msgid("Justify Content"));
    justify.options = vec![
        opt("start", mark_msgid("Start")),
        opt("center", mark_msgid("Center")),
        opt("end", mark_msgid("End")),
        opt("between", mark_msgid("Space Between")),
    ];
    justify.default = Some(json!("start"));

    let mut align = FieldSpec::new(FieldType::Select, "align", mark_msgid("Align Items"));
    align.options = vec![
        opt("stretch", mark_msgid("Stretch")),
        opt("start", mark_msgid("Start")),
        opt("center", mark_msgid("Center")),
        opt("end", mark_msgid("End")),
    ];
    align.default = Some(json!("stretch"));

    let mut gap = FieldSpec::new(FieldType::Range, "gap", mark_msgid("Gap"));
    gap.min = Some(0.0);
    gap.max = Some(64.0);
    gap.step = Some(4.0);
    gap.unit = Some(CssUnit::Px);
    gap.default = Some(json!(16));
    gap.responsive = true;

    vec![direction, wrap, justify, align, gap]
}

fn box_spacing_fields() -> Vec<FieldSpec> {
    let mut padding = FieldSpec::new(FieldType::Spacing, "padding", mark_msgid("Padding"));
    padding.property = Some(SpacingProperty::Padding);
    padding.min = Some(0.0);
    padding.max = Some(128.0);
    padding.unit = Some(CssUnit::Px);
    padding.responsive = true;

    let mut margin = FieldSpec::new(FieldType::Spacing, "margin", mark_msgid("Margin"));
    margin.property = Some(SpacingProperty::Margin);
    margin.min = Some(-64.0);
    margin.max = Some(128.0);
    margin.unit = Some(CssUnit::Px);
    margin.responsive = true;

    vec![padding, margin]
}

fn box_surface_fields() -> Vec<FieldSpec> {
    let mut surface = FieldSpec::new(FieldType::Select, "surface", mark_msgid("Surface"));
    surface.options = vec![
        opt("none", mark_msgid("None")),
        opt("flat", mark_msgid("Flat")),
        opt("subtle", mark_msgid("Subtle")),
        opt("bordered", mark_msgid("Bordered")),
        opt("elevated", mark_msgid("Elevated")),
        opt("glass", mark_msgid("Glass")),
    ];
    surface.default = Some(json!("flat"));

    let mut tone = FieldSpec::new(FieldType::Select, "tone", mark_msgid("Color Tone"));
    tone.options = vec![
        opt("default", mark_msgid("Default")),
        opt("muted", mark_msgid("Muted")),
        opt("accent", mark_msgid("Accent")),
        opt("brand", mark_msgid("Brand")),
        opt("contrast", mark_msgid("Contrast")),
        opt("neutral", mark_msgid("Neutral")),
        opt("info", mark_msgid("Info")),
        opt("success", mark_msgid("Success")),
        opt("warning", mark_msgid("Warning")),
    ];
    tone.default = Some(json!("default"));

    let mut bg_color = FieldSpec::new(
        FieldType::Color,
        "bg_color",
        mark_msgid("Background Color"),
    );
    bg_color.allow_alpha = true;
    bg_color.css_var = Some("--od-box-bg".to_owned());

    let mut radius = FieldSpec::new(FieldType::Select, "radius", mark_msgid("Border Radius"));
    radius.options = radius_options();
    radius.default = Some(json!("theme"));

    let mut hover_effect =
        FieldSpec::new(FieldType::Select, "hover_effect", mark_msgid("Hover Effect"));
    hover_effect.options = vec![
        opt("none", mark_msgid("None")),
        opt("lift", mark_msgid("Lift")),
        opt("border", mark_msgid("Highlight Border")),
        opt("glow", mark_msgid("Glow")),
    ];
    hover_effect.default = Some(json!("none"));

    vec![surface, tone, bg_color, radius, hover_effect]
}

fn background_media_fields() -> Vec<FieldSpec> {
    let mut bg_color = FieldSpec::new(
        FieldType::Color,
        "bg_color",
        mark_msgid("Background Color"),
    );
    bg_color.allow_alpha = true;

    let mut bg_gradient = FieldSpec::new(FieldType::Select, "bg_gradient", mark_msgid("Gradient"));
    bg_gradient.options = vec![
        opt("none", mark_msgid("None")),
        opt("brand_soft", mark_msgid("Soft Brand")),
        opt("contrast_glow", mark_msgid("Contrast Glow")),
        opt("surface_fade", mark_msgid("Surface Fade")),
        opt("radial_spotlight", mark_msgid("Radial Spotlight")),
    ];
    bg_gradient.default = Some(json!("none"));

    let mut bg_image = FieldSpec::new(
        FieldType::Media,
        "bg_image",
        mark_msgid("Background Image"),
    );
    bg_image.media_kind = Some(MediaFieldKind::Image);

    let mut bg_video = FieldSpec::new(
        FieldType::Media,
        "bg_video",
        mark_msgid("Background Video"),
    );
    bg_video.media_kind = Some(MediaFieldKind::Video);

    let mut bg_overlay =
        FieldSpec::new(FieldType::Color, "bg_overlay", mark_msgid("Overlay Color"));
    bg_overlay.allow_alpha = true;

    let img_not_empty = vec![vec![ConditionRule {
        field: "bg_image".to_owned(),
        op: ConditionOp::NotEmpty,
        value: None,
    }]];

    let mut bg_focal_x = FieldSpec::new(
        FieldType::Range,
        "bg_focal_x",
        mark_msgid("Image Focal Point X"),
    );
    bg_focal_x.min = Some(0.0);
    bg_focal_x.max = Some(100.0);
    bg_focal_x.step = Some(5.0);
    bg_focal_x.default = Some(json!(50));
    bg_focal_x.conditions = Some(img_not_empty.clone());

    let mut bg_focal_y = FieldSpec::new(
        FieldType::Range,
        "bg_focal_y",
        mark_msgid("Image Focal Point Y"),
    );
    bg_focal_y.min = Some(0.0);
    bg_focal_y.max = Some(100.0);
    bg_focal_y.step = Some(5.0);
    bg_focal_y.default = Some(json!(50));
    bg_focal_y.conditions = Some(img_not_empty);

    let mut text_scheme = FieldSpec::new(
        FieldType::RadioButtons,
        "text_scheme",
        mark_msgid("Text Color Scheme"),
    );
    text_scheme.options = vec![
        opt("auto", mark_msgid("Auto")),
        opt("light", mark_msgid("Light")),
        opt("dark", mark_msgid("Dark")),
    ];
    text_scheme.default = Some(json!("auto"));

    vec![
        bg_color,
        bg_gradient,
        bg_image,
        bg_video,
        bg_overlay,
        bg_focal_x,
        bg_focal_y,
        text_scheme,
    ]
}

fn motion_reveal_fields() -> Vec<FieldSpec> {
    let mut reveal = FieldSpec::new(FieldType::Select, "reveal", mark_msgid("Animation"));
    reveal.options = vec![
        opt("none", mark_msgid("None")),
        opt("fade_up", mark_msgid("Fade Up")),
        opt("fade_in", mark_msgid("Fade In")),
        opt("zoom_in", mark_msgid("Zoom In")),
    ];
    reveal.default = Some(json!("none"));

    let mut reveal_delay = FieldSpec::new(
        FieldType::Select,
        "reveal_delay",
        mark_msgid("Delay (ms)"),
    );
    reveal_delay.options = vec![
        opt("0", mark_msgid("0 ms")),
        opt("100", mark_msgid("100 ms")),
        opt("200", mark_msgid("200 ms")),
        opt("300", mark_msgid("300 ms")),
    ];
    reveal_delay.default = Some(json!("0"));
    reveal_delay.conditions = Some(cond("reveal", ConditionOp::Neq, json!("none")));

    vec![reveal, reveal_delay]
}

pub(super) fn register_layout_sets(out: &mut BTreeMap<String, CoreSetDef>) {
    insert_core_set(
        out,
        "core/grid_layout",
        mark_msgid("Grid Layout"),
        grid_layout_fields(),
    );
    insert_core_set(
        out,
        "core/carousel_controls",
        mark_msgid("Carousel Controls"),
        carousel_controls_fields(),
    );
    insert_core_set(
        out,
        "core/flex_alignment",
        mark_msgid("Flex Alignment"),
        flex_alignment_fields(),
    );
    insert_core_set(
        out,
        "core/box_spacing",
        mark_msgid("Spacing"),
        box_spacing_fields(),
    );
    insert_core_set(
        out,
        "core/box_surface",
        mark_msgid("Surface Style"),
        box_surface_fields(),
    );
    insert_core_set(
        out,
        "core/background_media",
        mark_msgid("Background"),
        background_media_fields(),
    );
    insert_core_set(
        out,
        "core/motion_reveal",
        mark_msgid("Reveal Animation"),
        motion_reveal_fields(),
    );
}
