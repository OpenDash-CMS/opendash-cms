use super::*;
#[allow(clippy::too_many_arguments)]

pub(crate) fn validate_single_field_spec<'a>(
    spec: &'a FieldSpec,
    ctx: FieldContext,
    top_map: &BTreeMap<&'a str, &'a FieldSpec>,
    sibling_map: &BTreeMap<&'a str, &'a FieldSpec>,
    group_depth: usize,
    in_repeater: bool,
    seen_css_vars: &mut BTreeSet<&'a str>,
    total_block_repeater_max: &mut usize,
    leaf_data_count: &mut usize,
) -> Result<(), &'static str> {
    let ft = spec.field_type;
    let in_group = group_depth > 0;

    if ft == FieldType::Accordion && spec.endpoint {
        if !spec.label.is_empty() {
            validate_label(&spec.label)?;
        }
    } else {
        validate_label(&spec.label)?;
    }

    validate_optional_plain_text(
        spec.instructions.as_deref(),
        MAX_INSTRUCTIONS_LEN,
        true,
        "Field instructions must be at most 400 characters and contain no control characters.",
    )?;
    validate_optional_plain_text(
        spec.placeholder.as_deref(),
        MAX_PLACEHOLDER_LEN,
        false,
        "A field placeholder must be at most 120 characters.",
    )?;
    validate_optional_plain_text(
        spec.prepend.as_deref(),
        MAX_AFFIX_LEN,
        false,
        "The prepend prefix must be at most 32 characters.",
    )?;
    validate_optional_plain_text(
        spec.append.as_deref(),
        MAX_AFFIX_LEN,
        false,
        "The append suffix must be at most 32 characters.",
    )?;

    if let Some(w) = spec.width
        && !matches!(w, 25 | 33 | 50 | 66 | 75 | 100)
    {
        return Err("width only accepts one of {25, 33, 50, 66, 75, 100}.");
    }

    if (spec.prepend.is_some() || spec.append.is_some())
        && !matches!(
            ft,
            FieldType::Text | FieldType::Number | FieldType::Email | FieldType::Url
        )
    {
        return Err("prepend/append only applies to text, number, email, url.");
    }

    validate_context_capabilities(spec, ctx, in_group, in_repeater, seen_css_vars)?;

    // Strict unused attribute hygiene checks
    if spec.rows.is_some() && ft != FieldType::Textarea {
        return Err("The rows attribute only applies to textarea.");
    }
    if (spec.min_chars.is_some() || spec.max_chars.is_some())
        && !matches!(ft, FieldType::Text | FieldType::Textarea | FieldType::Email)
    {
        return Err("min_chars/max_chars only applies to text, textarea, email.");
    }
    if (spec.max_bytes.is_some() || spec.toolbar.is_some()) && ft != FieldType::Richtext {
        return Err("max_bytes/toolbar only applies to richtext.");
    }
    if (spec.min.is_some() || spec.max.is_some() || spec.step.is_some())
        && !matches!(
            ft,
            FieldType::Number | FieldType::Range | FieldType::Spacing
        )
    {
        return Err("min/max/step only applies to number, range, spacing.");
    }
    if (spec.min_date.is_some() || spec.max_date.is_some()) && ft != FieldType::Date {
        return Err("min_date/max_date only applies to date.");
    }
    if !spec.options.is_empty()
        && !matches!(
            ft,
            FieldType::Select | FieldType::Checkbox | FieldType::RadioButtons
        )
    {
        return Err("Only select, checkbox and radio_buttons may declare options.");
    }
    if (spec.display.is_some() || spec.allow_null) && ft != FieldType::Select {
        return Err("display/allow_null only applies to select.");
    }
    if spec.multiple
        && !matches!(
            ft,
            FieldType::Select | FieldType::EntryRef | FieldType::TermRef
        )
    {
        return Err("multiple only applies to select, entry_ref, term_ref.");
    }
    if (spec.on_label.is_some() || spec.off_label.is_some()) && ft != FieldType::Boolean {
        return Err("on_label/off_label only applies to boolean.");
    }
    if spec.allow_alpha && ft != FieldType::Color {
        return Err("allow_alpha only applies to color.");
    }
    if spec.media_kind.is_some() && !matches!(ft, FieldType::Media | FieldType::Gallery) {
        return Err("media_kind only applies to media or gallery.");
    }
    if (spec.min_items.is_some() || spec.max_items.is_some())
        && !matches!(
            ft,
            FieldType::Gallery
                | FieldType::Checkbox
                | FieldType::EntryRef
                | FieldType::TermRef
                | FieldType::Repeater
        )
    {
        return Err("min_items/max_items does not apply to this field type.");
    }
    if !spec.target_types.is_empty() && ft != FieldType::EntryRef {
        return Err("target_types only applies to entry_ref.");
    }
    if (spec.taxonomy.is_some() || spec.picker_style.is_some()) && ft != FieldType::TermRef {
        return Err("taxonomy/picker_style only applies to term_ref.");
    }
    if !spec.fields.is_empty() && !ft.is_container() {
        return Err("Only group and repeater may contain child fields.");
    }
    if spec.layout.is_some()
        && !matches!(
            ft,
            FieldType::Checkbox | FieldType::RadioButtons | FieldType::Repeater
        )
    {
        return Err("layout only applies to checkbox, radio_buttons or repeater.");
    }
    if (spec.item_label_field.is_some() || spec.button_label.is_some()) && ft != FieldType::Repeater
    {
        return Err("item_label_field/button_label only applies to repeater.");
    }
    if spec.placement.is_some() && ft != FieldType::Tab {
        return Err("placement only applies to tab.");
    }
    if (spec.open_by_default || spec.multi_expand || spec.endpoint) && ft != FieldType::Accordion {
        return Err("open_by_default/multi_expand/endpoint only applies to accordion.");
    }
    if (spec.tone.is_some() || spec.body.is_some()) && ft != FieldType::Message {
        return Err("tone/body only applies to message.");
    }

    // M7-S09 #1, #2, #4 when acl explicitly provided
    if let Some(acl) = &spec.acl {
        let min_view = acl.min_view_role.unwrap_or(FieldRole::Editor);
        let min_edit = acl.min_edit_role.unwrap_or(FieldRole::Editor);
        let pub_exp = acl.public_exposure.unwrap_or(PublicExposure::Public);
        if min_edit < min_view {
            return Err("invalid_field_acl: min_edit_role không được thấp hơn min_view_role.");
        }
        if pub_exp == PublicExposure::Public && min_view != FieldRole::Editor {
            return Err(
                "invalid_field_acl: Trường có min_view_role = admin không được đặt public_exposure = public.",
            );
        }
        if spec.effective_required() && min_edit == FieldRole::Admin {
            let valid = spec
                .default
                .as_ref()
                .is_some_and(|v| is_non_empty_json_value(spec, v));
            if !valid {
                return Err(
                    "admin_required_field_missing_default: A required field with min_edit_role = admin must have a valid, nonempty default.",
                );
            }
        }
    }

    // UI-only placement checks
    if ft.is_ui_only() {
        if in_repeater || group_depth >= MAX_GROUP_DEPTH {
            return Err("A UI layout field must not be placed in a repeater or a level-2 group.");
        }
        if spec.required {
            return Err("A UI layout field must not set required.");
        }
        if matches!(spec.default, Some(ref v) if !v.is_null()) {
            return Err("A UI layout field must not set default.");
        }
    }

    // Per-type structural & default checks
    match ft {
        FieldType::Tab | FieldType::Accordion => {}
        FieldType::Message => {
            let Some(body) = spec.body.as_deref() else {
                return Err("A message field requires body.");
            };
            if body.trim().is_empty()
                || body.chars().count() > MAX_MESSAGE_BODY_CHARS
                || body.chars().any(|c| c.is_control() && c != '\n')
                || body.contains('<')
                || body.contains('>')
            {
                return Err(
                    "Message content must be nonempty plain text, <= 1000 characters and contain no HTML.",
                );
            }
        }
        FieldType::Text => {
            *leaf_data_count += 1;
            let max_c = spec.max_chars.unwrap_or(DEFAULT_TEXT_MAX_CHARS);
            if max_c == 0 || max_c > MAX_TEXT_CHARS {
                return Err("The max_chars of text must be within 1..=2000.");
            }
            if let Some(min_c) = spec.min_chars
                && min_c > max_c
            {
                return Err("The min_chars of text is greater than max_chars.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default text value must be a string.");
                };
                if s.chars().any(char::is_control) {
                    return Err("A default text value must not contain control characters.");
                }
                let len = s.chars().count();
                if len > max_c || (!s.is_empty() && spec.min_chars.is_some_and(|mn| len < mn)) {
                    return Err("The default text value exceeds the length limit.");
                }
            }
        }
        FieldType::Textarea => {
            *leaf_data_count += 1;
            if let Some(rows) = spec.rows
                && !(MIN_TEXTAREA_ROWS..=MAX_TEXTAREA_ROWS).contains(&rows)
            {
                return Err("The rows of textarea must be within 2..=16.");
            }
            let max_c = spec.max_chars.unwrap_or(DEFAULT_TEXTAREA_MAX_CHARS);
            if max_c == 0 || max_c > MAX_TEXTAREA_CHARS {
                return Err("The max_chars of textarea must be within 1..=4194304.");
            }
            if let Some(min_c) = spec.min_chars
                && min_c > max_c
            {
                return Err("The min_chars of textarea is greater than max_chars.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default textarea value must be a string.");
                };
                let len = s.chars().count();
                if len > max_c || (!s.is_empty() && spec.min_chars.is_some_and(|mn| len < mn)) {
                    return Err("The default textarea value exceeds the length limit.");
                }
            }
        }
        FieldType::Number => {
            *leaf_data_count += 1;
            if let Some(mn) = spec.min
                && !mn.is_finite()
            {
                return Err("The min of number must be finite.");
            }
            if let Some(mx) = spec.max
                && !mx.is_finite()
            {
                return Err("The max of number must be finite.");
            }
            if let (Some(mn), Some(mx)) = (spec.min, spec.max)
                && mn > mx
            {
                return Err("number has min greater than max.");
            }
            if let Some(st) = spec.step
                && (!st.is_finite() || st <= 0.0)
            {
                return Err("The step of number must be finite and > 0.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(n) = def.as_f64().filter(|f| f.is_finite()) else {
                    return Err("A default number value must be a finite number.");
                };
                if spec.min.is_some_and(|mn| n < mn) || spec.max.is_some_and(|mx| n > mx) {
                    return Err("The default number value is outside [min, max].");
                }
            }
        }
        FieldType::Range => {
            *leaf_data_count += 1;
            let (Some(mn), Some(mx)) = (spec.min, spec.max) else {
                return Err("A range field must declare both min and max.");
            };
            if !mn.is_finite() || !mx.is_finite() || mn > mx {
                return Err("Invalid min/max interval for range.");
            }
            if let Some(st) = spec.step
                && (!st.is_finite() || st <= 0.0)
            {
                return Err("The step of range must be finite and > 0.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(n) = def.as_f64().filter(|f| f.is_finite()) else {
                    return Err("A default range value must be a finite number.");
                };
                if n < mn || n > mx {
                    return Err("The default range value is outside [min, max].");
                }
            }
        }
        FieldType::Email => {
            *leaf_data_count += 1;
            let max_c = spec.max_chars.unwrap_or(MAX_EMAIL_CHARS);
            if max_c == 0 || max_c > MAX_EMAIL_CHARS {
                return Err("The max_chars of email must be within 1..=254.");
            }
            if let Some(min_c) = spec.min_chars
                && min_c > max_c
            {
                return Err("The min_chars of email is greater than max_chars.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default email value must be a string.");
                };
                if !s.is_empty() && (!valid_email_address(s) || s.chars().count() > max_c) {
                    return Err("Invalid default email.");
                }
            }
        }
        FieldType::Url => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default url value must be a string.");
                };
                if !s.is_empty() && !valid_safe_url(s) {
                    return Err("Invalid default URL.");
                }
            }
        }
        FieldType::Secret => {
            *leaf_data_count += 1;
            if in_group || in_repeater {
                return Err("A secret field may only appear at the top level of OwnerSettings.");
            }
            if matches!(spec.default, Some(ref v) if !v.is_null()) {
                return Err("A secret field must not set a non-null default.");
            }
        }
        FieldType::Richtext => {
            *leaf_data_count += 1;
            let is_core_entry_body =
                ctx == FieldContext::Content && !in_group && !in_repeater && spec.key == "body";
            let cap = if is_core_entry_body {
                MAX_BUILDER_BLOCK_BODY_BYTES
            } else {
                MAX_RICHTEXT_OUTPUT_BYTES
            };
            let limit = spec.max_bytes.unwrap_or(cap);
            if limit == 0 || limit > cap {
                return Err("The max_bytes of richtext exceeds the allowed limit.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default richtext value must be a string.");
                };
                if !s.is_empty() {
                    let cleaned = sanitize_richtext(s)?;
                    if cleaned.len() > limit {
                        return Err(
                            "The default richtext value exceeds max_bytes after sanitization.",
                        );
                    }
                }
            }
        }
        FieldType::Media => {
            *leaf_data_count += 1;
            if matches!(spec.default, Some(ref v) if !v.is_null()) {
                return Err("A media field must not declare default.");
            }
        }
        FieldType::Gallery => {
            *leaf_data_count += 1;
            if spec.effective_media_kind() == MediaFieldKind::File {
                return Err("A gallery field only supports media_kind: image | video | any.");
            }
            let max_i = spec.max_items.unwrap_or(MAX_GALLERY_ITEMS);
            if max_i == 0 || max_i > MAX_GALLERY_ITEMS {
                return Err("The max_items of gallery must be within 1..=50.");
            }
            if let Some(min_i) = spec.min_items
                && min_i > max_i
            {
                return Err("The min_items of gallery is greater than max_items.");
            }
            if matches!(spec.default, Some(ref v) if !v.is_null()) {
                return Err("A gallery field must not declare default.");
            }
        }
        FieldType::Link => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let link: LinkValue = serde_json::from_value(def.clone())
                    .map_err(|_| "A default link value has an invalid structure.")?;
                if link.label.chars().count() > MAX_LINK_LABEL_CHARS
                    || link.label.chars().any(char::is_control)
                {
                    return Err(
                        "The default link label exceeds 160 characters or contains control characters.",
                    );
                }
                if !link.url.is_empty() && !valid_safe_url(&link.url) {
                    return Err("Invalid default URL in link field.");
                }
            }
        }
        FieldType::Select => {
            *leaf_data_count += 1;
            if spec.options_source.is_some() {
                if !spec.options.is_empty() {
                    return Err("options and options_source on select are mutually exclusive.");
                }
                if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                    if spec.multiple {
                        let Some(arr) = def.as_array() else {
                            return Err("A default select multiple value must be an array.");
                        };
                        for item in arr {
                            let Some(s) = item.as_str() else {
                                return Err("A default select multiple element must be a string.");
                            };
                            if s.is_empty() || s.len() > 128 || s.chars().any(char::is_control) {
                                return Err("Invalid default options_source element.");
                            }
                        }
                    } else {
                        let Some(s) = def.as_str() else {
                            return Err("A default single select value must be a string.");
                        };
                        if s.len() > 128 || s.chars().any(char::is_control) {
                            return Err("Invalid default options_source value.");
                        }
                    }
                }
            } else {
                validate_option_list(
                    &spec.options,
                    MAX_SELECT_OPTIONS,
                    spec.css_var.is_some(),
                    true,
                )?;
                let opt_vals: BTreeSet<&str> =
                    spec.options.iter().map(|o| o.value.as_str()).collect();
                if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                    if spec.multiple {
                        let Some(arr) = def.as_array() else {
                            return Err("A default select multiple value must be an array.");
                        };
                        let mut seen = BTreeSet::new();
                        for item in arr {
                            let Some(s) = item.as_str() else {
                                return Err("A default select element must be a string.");
                            };
                            if !opt_vals.contains(s) || !seen.insert(s) {
                                return Err("Invalid default select multiple value.");
                            }
                        }
                    } else {
                        let Some(s) = def.as_str() else {
                            return Err("A default select value must be a string.");
                        };
                        if !(s.is_empty() && (spec.allow_null || !spec.required))
                            && !opt_vals.contains(s)
                        {
                            return Err("The default select value is not in options.");
                        }
                    }
                }
            }
        }
        FieldType::Checkbox => {
            *leaf_data_count += 1;
            let _ = spec.checkbox_layout()?;
            validate_option_list(&spec.options, MAX_SELECT_OPTIONS, false, false)?;
            let max_i = spec.max_items.unwrap_or(spec.options.len());
            if max_i == 0 || max_i > spec.options.len() {
                return Err("The max_items of checkbox exceeds the number of options.");
            }
            if let Some(min_i) = spec.min_items
                && min_i > max_i
            {
                return Err("The min_items of checkbox is greater than max_items.");
            }
            let opt_vals: BTreeSet<&str> = spec.options.iter().map(|o| o.value.as_str()).collect();
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(arr) = def.as_array() else {
                    return Err("A default checkbox value must be an array.");
                };
                let mut seen = BTreeSet::new();
                for item in arr {
                    let Some(s) = item.as_str() else {
                        return Err("A default checkbox element must be a string.");
                    };
                    if !opt_vals.contains(s) || !seen.insert(s) {
                        return Err("A default checkbox value is not in options or is duplicated.");
                    }
                }
                if arr.len() > max_i {
                    return Err("The default checkbox value exceeds max_items.");
                }
                if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                    return Err("The default checkbox value has fewer than min_items.");
                }
            }
        }
        FieldType::RadioButtons => {
            *leaf_data_count += 1;
            let _ = spec.radio_layout()?;
            validate_option_list(
                &spec.options,
                MAX_RADIO_OPTIONS,
                spec.css_var.is_some(),
                true,
            )?;
            let opt_vals: BTreeSet<&str> = spec.options.iter().map(|o| o.value.as_str()).collect();
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default radio_buttons value must be a string.");
                };
                if !(s.is_empty() && !spec.required) && !opt_vals.contains(s) {
                    return Err("The default radio_buttons value is not in options.");
                }
            }
        }
        FieldType::Boolean => {
            *leaf_data_count += 1;
            validate_optional_plain_text(
                spec.on_label.as_deref(),
                MAX_ON_OFF_LABEL_CHARS,
                false,
                "on_label must be at most 64 characters.",
            )?;
            validate_optional_plain_text(
                spec.off_label.as_deref(),
                MAX_ON_OFF_LABEL_CHARS,
                false,
                "off_label must be at most 64 characters.",
            )?;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null())
                && !def.is_boolean()
            {
                return Err("A default boolean value must be true or false.");
            }
        }
        FieldType::Color => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default color value must be a string.");
                };
                if !s.is_empty() && !valid_color_value(s) {
                    return Err("Màu mặc định không hợp lệ.");
                }
            }
        }
        FieldType::Icon => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default icon value must be a string.");
                };
                if !s.is_empty() && !crate::icons::valid_custom_icon_name(s) {
                    return Err("The default icon must be valid kebab-case.");
                }
            }
        }
        FieldType::Date => {
            *leaf_data_count += 1;
            if let Some(mn) = spec.min_date.as_deref()
                && !valid_iso_date(mn)
            {
                return Err("min_date must be a valid YYYY-MM-DD date.");
            }
            if let Some(mx) = spec.max_date.as_deref()
                && !valid_iso_date(mx)
            {
                return Err("max_date must be a valid YYYY-MM-DD date.");
            }
            if let (Some(mn), Some(mx)) = (spec.min_date.as_deref(), spec.max_date.as_deref())
                && mn > mx
            {
                return Err("min_date must not be greater than max_date.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default date value must be a string.");
                };
                if !s.is_empty() {
                    if !valid_iso_date(s) {
                        return Err("A default date value must use the YYYY-MM-DD format.");
                    }
                    if spec.min_date.as_deref().is_some_and(|mn| s < mn)
                        || spec.max_date.as_deref().is_some_and(|mx| s > mx)
                    {
                        return Err("The default date value is outside [min_date, max_date].");
                    }
                }
            }
        }
        FieldType::Datetime => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default datetime value must be a string.");
                };
                if !s.is_empty() && !valid_iso_datetime_utc(s) {
                    return Err("A default datetime value must be valid ISO-8601 UTC.");
                }
            }
        }
        FieldType::Time => {
            *leaf_data_count += 1;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(s) = def.as_str() else {
                    return Err("A default time value must be a string.");
                };
                if !s.is_empty() && !valid_iso_time(s) {
                    return Err("A default time value must be HH:MM or HH:MM:SS.");
                }
            }
        }
        FieldType::Spacing => {
            *leaf_data_count += 1;
            let prop = spec.effective_spacing_property();
            let lo = spec.min.unwrap_or(match prop {
                SpacingProperty::Padding => 0.0,
                SpacingProperty::Margin => -128.0,
            });
            let hi = spec.max.unwrap_or(256.0);
            let min_bound = match prop {
                SpacingProperty::Padding => 0.0,
                SpacingProperty::Margin => -256.0,
            };
            if !lo.is_finite() || !hi.is_finite() || lo < min_bound || hi > 256.0 || lo > hi {
                return Err("Invalid min/max interval for spacing.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let val: SpacingValue = serde_json::from_value(def.clone())
                    .map_err(|_| "Invalid default spacing value.")?;
                for side in val.sides().into_iter().flatten() {
                    if !side.is_finite() || side < lo || side > hi {
                        return Err("The default spacing value is outside [min, max].");
                    }
                }
            }
        }
        FieldType::EntryRef => {
            *leaf_data_count += 1;
            if spec.target_types.is_empty() || spec.target_types.len() > MAX_ENTRY_REF_TYPES {
                return Err("entry_ref requires target_types to contain 1..=16 items.");
            }
            if spec.target_types.iter().any(|t| t == "*") {
                if ctx != FieldContext::StudioBlock || spec.target_types.len() != 1 {
                    return Err(
                        "The target_types wildcard [\"*\"] is only valid in StudioBlock and must not be mixed with specific CPTs.",
                    );
                }
            } else {
                let mut seen = BTreeSet::new();
                for t in &spec.target_types {
                    if t == "pattern" || !valid_snake_key(t) || !seen.insert(t.as_str()) {
                        return Err("target_types contains invalid or duplicate CPTs.");
                    }
                }
            }
            let max_i = spec.max_items.unwrap_or(MAX_ENTRY_REF_ITEMS);
            if max_i == 0 || max_i > MAX_ENTRY_REF_ITEMS {
                return Err("The max_items of entry_ref must be within 1..=50.");
            }
            if let Some(min_i) = spec.min_items
                && min_i > max_i
            {
                return Err("The min_items of entry_ref is greater than max_items.");
            }
            if !spec.multiple
                && (spec.min_items.is_some_and(|n| n > 1) || spec.max_items.is_some_and(|n| n > 1))
            {
                return Err("A single entry_ref does not allow min_items/max_items > 1.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                if spec.multiple {
                    let Some(arr) = def.as_array() else {
                        return Err(
                            "A default entry_ref multiple value must be an array of integers.",
                        );
                    };
                    if arr.len() > max_i {
                        return Err("The default entry_ref value exceeds max_items.");
                    }
                    let mut seen = BTreeSet::new();
                    for item in arr {
                        let Some(id) = item.as_i64().filter(|n| *n > 0) else {
                            return Err("Default entry_ref IDs must be positive integers.");
                        };
                        if !seen.insert(id) {
                            return Err("Default entry_ref IDs must not be duplicated.");
                        }
                    }
                } else if def.as_i64().is_none_or(|n| n <= 0) {
                    return Err("A default single entry_ref value must be a positive integer.");
                }
            }
        }
        FieldType::TermRef => {
            *leaf_data_count += 1;
            if ctx == FieldContext::StudioBlock {
                match (
                    spec.taxonomy.as_deref(),
                    spec.taxonomy_from_field.as_deref(),
                ) {
                    (Some(tax), None) => {
                        if !valid_snake_key(tax) {
                            return Err("Invalid taxonomy key for term_ref.");
                        }
                    }
                    (None, Some(src_field)) => {
                        if in_repeater || !valid_snake_key(src_field) || src_field == spec.key {
                            return Err("taxonomy_from_field is invalid or self-referencing.");
                        }
                        let target = lookup_condition_target(src_field, sibling_map, top_map)
                            .ok_or(
                                "taxonomy_from_field must reference an existing single select field.",
                            )?;
                        if target.field_type != FieldType::Select
                            || target.multiple
                            || target.responsive
                        {
                            return Err(
                                "taxonomy_from_field must reference a non-responsive single select field.",
                            );
                        }
                    }
                    (Some(_), Some(_)) => {
                        return Err(
                            "taxonomy and taxonomy_from_field on term_ref are mutually exclusive.",
                        );
                    }
                    (None, None) => {
                        return Err(
                            "term_ref in StudioBlock must declare taxonomy or taxonomy_from_field.",
                        );
                    }
                }
            } else {
                if spec.taxonomy_from_field.is_some() {
                    return Err("taxonomy_from_field is only valid in StudioBlock.");
                }
                let Some(tax) = spec.taxonomy.as_deref() else {
                    return Err("term_ref must declare taxonomy.");
                };
                if !valid_snake_key(tax) {
                    return Err("Invalid taxonomy key for term_ref.");
                }
            }
            let max_i = spec.max_items.unwrap_or(MAX_TERM_REF_ITEMS);
            if max_i == 0 || max_i > MAX_TERM_REF_ITEMS {
                return Err("The max_items of term_ref must be within 1..=50.");
            }
            if let Some(min_i) = spec.min_items
                && min_i > max_i
            {
                return Err("The min_items of term_ref is greater than max_items.");
            }
            if !spec.multiple
                && (spec.min_items.is_some_and(|n| n > 1) || spec.max_items.is_some_and(|n| n > 1))
            {
                return Err("A single term_ref does not allow min_items/max_items > 1.");
            }
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                if spec.multiple {
                    let Some(arr) = def.as_array() else {
                        return Err(
                            "A default term_ref multiple value must be an array of integers.",
                        );
                    };
                    if arr.len() > max_i {
                        return Err("The default term_ref value exceeds max_items.");
                    }
                    let mut seen = BTreeSet::new();
                    for item in arr {
                        let Some(id) = item.as_i64().filter(|n| *n > 0) else {
                            return Err("Default term_ref IDs must be positive integers.");
                        };
                        if !seen.insert(id) {
                            return Err("Default term_ref IDs must not be duplicated.");
                        }
                    }
                } else if def.as_i64().is_none_or(|n| n <= 0) {
                    return Err("A default single term_ref value must be a positive integer.");
                }
            }
        }
        FieldType::Group => {
            if spec.fields.is_empty() {
                return Err("A group field must contain at least 1 child field.");
            }
            let next_depth = group_depth + 1;
            if next_depth > MAX_GROUP_DEPTH {
                return Err("group supports a maximum depth of 2 levels.");
            }
            if in_repeater && next_depth > 1 {
                return Err("Only a single level of flat group is allowed within a repeater.");
            }
            validate_scope_specs(
                &spec.fields,
                ctx,
                top_map,
                next_depth,
                in_repeater,
                seen_css_vars,
                total_block_repeater_max,
                leaf_data_count,
            )?;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(obj) = def.as_object() else {
                    return Err("A default group value must be a JSON object.");
                };
                let map: BTreeMap<String, Value> =
                    obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                validate_map_against_specs(
                    &spec.fields,
                    ctx,
                    &map,
                    None,
                    &spec.fields,
                    &map,
                    None,
                    true,
                    true,
                    false,
                )?;
            }
        }
        FieldType::Repeater => {
            if spec.fields.is_empty() {
                return Err("A repeater field must contain at least 1 child field.");
            }
            if in_repeater {
                return Err("V1 does not support a repeater nested inside a repeater.");
            }
            if group_depth >= MAX_GROUP_DEPTH {
                return Err("A repeater must not be placed inside a level 2 group.");
            }
            let _ = spec.repeater_layout()?;
            validate_optional_plain_text(
                spec.button_label.as_deref(),
                MAX_BUTTON_LABEL_CHARS,
                false,
                "button_label must be at most 64 characters.",
            )?;
            let max_allowed = if ctx == FieldContext::StudioBlock {
                MAX_BLOCK_REPEATER_ITEMS
            } else {
                MAX_REPEATER_ITEMS
            };
            let max_items = spec.max_items.unwrap_or(max_allowed);
            if max_items == 0 || max_items > max_allowed {
                return Err("The max_items of repeater exceeds the allowed limit.");
            }
            if let Some(min_i) = spec.min_items
                && min_i > max_items
            {
                return Err("The min_items of repeater is greater than max_items.");
            }
            if ctx == FieldContext::StudioBlock {
                *total_block_repeater_max += max_items;
            }
            if let Some(item_label) = spec.item_label_field.as_deref() {
                let has_target = spec.fields.iter().any(|sub| {
                    sub.key == item_label && !sub.is_ui_only() && !sub.field_type.is_container()
                });
                if !has_target {
                    return Err(
                        "item_label_field must reference an existing primitive field within the repeater.",
                    );
                }
            }
            validate_scope_specs(
                &spec.fields,
                ctx,
                top_map,
                group_depth,
                true,
                seen_css_vars,
                total_block_repeater_max,
                leaf_data_count,
            )?;
            if let Some(def) = spec.default.as_ref().filter(|v| !v.is_null()) {
                let Some(arr) = def.as_array() else {
                    return Err("A default repeater value must be an array.");
                };
                if arr.len() > max_items {
                    return Err("The default repeater value exceeds max_items.");
                }
                if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                    return Err("The default repeater value has fewer than min_items.");
                }
                for item in arr {
                    let Some(obj) = item.as_object() else {
                        return Err("A default repeater element must be a JSON object.");
                    };
                    let map: BTreeMap<String, Value> =
                        obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    validate_map_against_specs(
                        &spec.fields,
                        ctx,
                        &map,
                        None,
                        &spec.fields,
                        &map,
                        None,
                        true,
                        true,
                        false,
                    )?;
                }
            }
        }
    }

    if let Some(conds) = spec.conditions.as_ref() {
        validate_conditions(conds, spec, ctx, sibling_map, top_map)?;
    }

    Ok(())
}
