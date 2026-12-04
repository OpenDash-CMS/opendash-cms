use super::*;
#[allow(clippy::too_many_arguments)]

pub(crate) fn validate_non_responsive_value(
    spec: &FieldSpec,
    ctx: FieldContext,
    val: &Value,
    visible: bool,
    prev_visible: bool,
    upgrade_exempt: bool,
    prev_val: Option<&Value>,
    root_specs: &[FieldSpec],
    root_values: &BTreeMap<String, Value>,
    prev_root_values: Option<&BTreeMap<String, Value>>,
    in_root: bool,
    allow_unfiltered_html: bool,
) -> Result<(), &'static str> {
    let req = visible && !upgrade_exempt && spec.effective_required();
    match spec.field_type {
        FieldType::Text => {
            let Some(s) = val.as_str() else {
                return Err("A text value must be a string.");
            };
            if s.chars().any(char::is_control) {
                return Err("A text value must not contain control characters.");
            }
            let max_c = spec.max_chars.unwrap_or(DEFAULT_TEXT_MAX_CHARS);
            let len = s.chars().count();
            if len > max_c {
                return Err("The text value exceeds max_chars.");
            }
            if req && s.trim().is_empty() {
                return Err("A required text field must not be empty.");
            }
            if !s.is_empty() && spec.min_chars.is_some_and(|mn| len < mn) {
                return Err("The text value is shorter than min_chars.");
            }
        }
        FieldType::Textarea => {
            let Some(s) = val.as_str() else {
                return Err("A textarea value must be a string.");
            };
            if s.contains('\0') {
                return Err("A textarea value must not contain NUL bytes.");
            }
            let max_c = spec.max_chars.unwrap_or(DEFAULT_TEXTAREA_MAX_CHARS);
            let len = s.chars().count();
            if len > max_c {
                return Err("The textarea value exceeds max_chars.");
            }
            if req && s.trim().is_empty() {
                return Err("A required textarea field must not be empty.");
            }
            if !s.is_empty() && spec.min_chars.is_some_and(|mn| len < mn) {
                return Err("The textarea value is shorter than min_chars.");
            }
            if ctx == FieldContext::StudioBlock && spec.key == "html" && !s.is_empty() {
                crate::richtext::validate_unfiltered_html(s, max_c, false)?;
            }
        }
        FieldType::Number | FieldType::Range => {
            let Some(n) = val.as_f64().filter(|f| f.is_finite()) else {
                return Err("A number/range value must be a finite number.");
            };
            if spec.min.is_some_and(|mn| n < mn) || spec.max.is_some_and(|mx| n > mx) {
                return Err("The number/range value is outside [min, max].");
            }
        }
        FieldType::Email => {
            let Some(s) = val.as_str() else {
                return Err("An email value must be a string.");
            };
            if s.trim().is_empty() {
                if req {
                    return Err("A required email field must not be empty.");
                }
            } else {
                let max_c = spec.max_chars.unwrap_or(MAX_EMAIL_CHARS);
                if s.chars().count() > max_c || !valid_email_address(s) {
                    return Err("Invalid email address.");
                }
            }
        }
        FieldType::Url => {
            let Some(s) = val.as_str() else {
                return Err("A url value must be a string.");
            };
            if s.trim().is_empty() {
                if req {
                    return Err("A required url field must not be empty.");
                }
            } else if !valid_safe_url(s) {
                return Err("Invalid URL or unsafe scheme.");
            }
        }
        FieldType::Secret => {
            // Wire representations allow write-only updates or null/sentinel placeholders;
            // exact SecretStore handling occurs in storage/settings.rs.
        }
        FieldType::Richtext => {
            let Some(s) = val.as_str() else {
                return Err("A richtext value must be a string.");
            };
            if req && strip_richtext_to_plain(s).trim().is_empty() {
                return Err("A required richtext field must not be empty.");
            }
            let preserve_unchanged =
                !allow_unfiltered_html && prev_val.and_then(Value::as_str).is_some_and(|p| p == s);
            if ctx == FieldContext::Content && in_root && spec.key == "body" {
                if contains_blocks(s) {
                    if s.contains('\0') {
                        return Err("Nội dung RichText không được chứa ký tự NUL.");
                    }
                    if s.len() > MAX_BUILDER_BLOCK_BODY_BYTES {
                        return Err("Block body content exceeds the 8 MiB limit.");
                    }
                } else if allow_unfiltered_html || preserve_unchanged {
                    crate::richtext::validate_unfiltered_html(
                        s,
                        crate::richtext::MAX_RICHTEXT_INPUT_BYTES,
                        false,
                    )?;
                } else {
                    crate::richtext::sanitize_richtext_with_limits(
                        s,
                        crate::richtext::MAX_RICHTEXT_INPUT_BYTES,
                        crate::richtext::MAX_RICHTEXT_OUTPUT_BYTES,
                    )?;
                }
            } else if !s.is_empty() {
                let cap = spec.max_bytes.unwrap_or(MAX_RICHTEXT_OUTPUT_BYTES);
                if allow_unfiltered_html || preserve_unchanged {
                    crate::richtext::validate_unfiltered_html(s, cap, false)?;
                } else {
                    let cleaned = sanitize_richtext(s)?;
                    if req && strip_richtext_to_plain(&cleaned).trim().is_empty() {
                        return Err("A required richtext field must not be empty.");
                    }
                    if cleaned.len() > cap {
                        return Err("The richtext content exceeds max_bytes after sanitization.");
                    }
                }
            }
        }
        FieldType::Media => {
            let Some(s) = val.as_str() else {
                return Err("A media value must be a media_id string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No file selected for a required media field.");
                }
            } else if !valid_sha256_media_id(s) {
                return Err("media_id must be a SHA-256 string of 64 hexadecimal characters.");
            }
        }
        FieldType::Gallery => {
            let Some(arr) = val.as_array() else {
                return Err("A gallery value must be an array of media_id values.");
            };
            let max_i = spec.max_items.unwrap_or(MAX_GALLERY_ITEMS);
            if arr.len() > max_i {
                return Err("The number of gallery items exceeds max_items.");
            }
            if req && arr.is_empty() {
                return Err("A required gallery field must not be empty.");
            }
            if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                return Err("The number of gallery items is below min_items.");
            }
            let mut seen = BTreeSet::new();
            for item in arr {
                let Some(id) = item.as_str() else {
                    return Err("A gallery element must be a media_id string.");
                };
                if !valid_sha256_media_id(id) || !seen.insert(id) {
                    return Err("Invalid or duplicate media_id in gallery.");
                }
            }
        }
        FieldType::Link => {
            let link: LinkValue = serde_json::from_value(val.clone())
                .map_err(|_| "A link value has an invalid structure.")?;
            if link.label.chars().count() > MAX_LINK_LABEL_CHARS
                || link.label.chars().any(char::is_control)
            {
                return Err(
                    "A link label must be at most 160 characters and contain no control characters.",
                );
            }
            if link.url.is_empty() {
                if req {
                    return Err("No URL provided for a required link field.");
                }
            } else if !valid_safe_url(&link.url) {
                return Err("Invalid URL in link field.");
            }
        }
        FieldType::Select => {
            let opt_vals: BTreeSet<&str> = spec.options.iter().map(|o| o.value.as_str()).collect();
            if spec.multiple {
                let Some(arr) = val.as_array() else {
                    return Err("A select multiple value must be an array.");
                };
                if req && arr.is_empty() {
                    return Err("A required select field must have at least 1 item selected.");
                }
                let mut seen = BTreeSet::new();
                for item in arr {
                    let Some(s) = item.as_str() else {
                        return Err("A select multiple element must be a string.");
                    };
                    if !seen.insert(s) {
                        return Err("A select multiple value must not contain duplicates.");
                    }
                    if spec.options_source.is_none() && !opt_vals.contains(s) {
                        return Err("The selection is not in the options list.");
                    }
                }
            } else {
                let Some(s) = val.as_str() else {
                    return Err("A select value must be a string.");
                };
                if s.is_empty() {
                    if req {
                        return Err("No selection made for a required select field.");
                    }
                } else if spec.options_source.is_none() && !opt_vals.contains(s) {
                    return Err("The selection is not in the options list.");
                }
            }
        }
        FieldType::Checkbox => {
            let Some(arr) = val.as_array() else {
                return Err("A checkbox value must be an array.");
            };
            let max_i = spec.max_items.unwrap_or(spec.options.len());
            if arr.len() > max_i {
                return Err("The number of checkbox selections exceeds max_items.");
            }
            if req && arr.is_empty() {
                return Err("A required checkbox field must have at least 1 item selected.");
            }
            if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                return Err("The number of checkbox selections is below min_items.");
            }
            let opt_vals: BTreeSet<&str> = spec.options.iter().map(|o| o.value.as_str()).collect();
            let mut seen = BTreeSet::new();
            for item in arr {
                let Some(s) = item.as_str() else {
                    return Err("A checkbox element must be a string.");
                };
                if !opt_vals.contains(s) || !seen.insert(s) {
                    return Err("A checkbox value is invalid or duplicated.");
                }
            }
        }
        FieldType::RadioButtons => {
            let Some(s) = val.as_str() else {
                return Err("A radio_buttons value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No selection made for a required radio_buttons field.");
                }
            } else if !spec.options.iter().any(|o| o.value == s) {
                return Err("The radio_buttons value is not in options.");
            }
        }
        FieldType::Boolean => {
            if !val.is_boolean() {
                return Err("A boolean value must be true or false.");
            }
        }
        FieldType::Color => {
            let Some(s) = val.as_str() else {
                return Err("A color value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No color selected for a required color field.");
                }
            } else if !valid_color_value(s) {
                return Err("Invalid color code.");
            }
        }
        FieldType::Icon => {
            let Some(s) = val.as_str() else {
                return Err("An icon value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No icon selected for a required icon field.");
                }
            } else if !crate::icons::valid_custom_icon_name(s) {
                return Err("Invalid icon name.");
            }
        }
        FieldType::Date => {
            let Some(s) = val.as_str() else {
                return Err("A date value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No date provided for a required date field.");
                }
            } else {
                if !valid_iso_date(s) {
                    return Err("The date must use a valid YYYY-MM-DD format.");
                }
                if spec.min_date.as_deref().is_some_and(|mn| s < mn)
                    || spec.max_date.as_deref().is_some_and(|mx| s > mx)
                {
                    return Err("The date is outside the min_date..=max_date interval.");
                }
            }
        }
        FieldType::Datetime => {
            let Some(s) = val.as_str() else {
                return Err("A datetime value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No date and time provided for a required datetime field.");
                }
            } else if !valid_iso_datetime_utc(s) {
                return Err("datetime must be valid ISO-8601 UTC.");
            }
        }
        FieldType::Time => {
            let Some(s) = val.as_str() else {
                return Err("A time value must be a string.");
            };
            if s.is_empty() {
                if req {
                    return Err("No time provided for a required time field.");
                }
            } else if !valid_iso_time(s) {
                return Err("time must have the format HH:MM or HH:MM:SS.");
            }
        }
        FieldType::Spacing => {
            let sp: SpacingValue = serde_json::from_value(val.clone())
                .map_err(|_| "A spacing value has an invalid structure.")?;
            let prop = spec.effective_spacing_property();
            let lo = spec.min.unwrap_or(match prop {
                SpacingProperty::Padding => 0.0,
                SpacingProperty::Margin => -128.0,
            });
            let hi = spec.max.unwrap_or(256.0);
            let sides = sp.sides();
            if req && sides.iter().all(Option::is_none) {
                return Err("A required spacing field must specify at least 1 side.");
            }
            for s in sides.into_iter().flatten() {
                if !s.is_finite() || s < lo || s > hi {
                    return Err("The spacing value is outside [min, max].");
                }
            }
        }
        FieldType::EntryRef | FieldType::TermRef => {
            let default_max = if spec.field_type == FieldType::EntryRef {
                MAX_ENTRY_REF_ITEMS
            } else {
                MAX_TERM_REF_ITEMS
            };
            if spec.multiple {
                let Some(arr) = val.as_array() else {
                    return Err("A multiple relationship field must be an array of integers.");
                };
                let max_i = spec.max_items.unwrap_or(default_max);
                if arr.len() > max_i {
                    return Err("The number of references exceeds max_items.");
                }
                if req && arr.is_empty() {
                    return Err(
                        "A required relationship field must have at least 1 item selected.",
                    );
                }
                if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                    return Err("The number of references is below min_items.");
                }
                let mut seen = BTreeSet::new();
                for item in arr {
                    let Some(id) = item.as_i64().filter(|n| *n > 0) else {
                        return Err("Reference IDs must be positive integers.");
                    };
                    if !seen.insert(id) {
                        return Err("Reference IDs must not be duplicated.");
                    }
                }
            } else if val.as_i64().is_none_or(|n| n <= 0) {
                return Err("A single reference ID must be a positive integer.");
            }
        }
        FieldType::Group => {
            let Some(obj) = val.as_object() else {
                return Err("A group value must be a JSON object.");
            };
            let map: BTreeMap<String, Value> =
                obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            let prev_map: Option<BTreeMap<String, Value>> = prev_val
                .and_then(Value::as_object)
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
            validate_map_against_specs(
                &spec.fields,
                ctx,
                &map,
                prev_map.as_ref(),
                root_specs,
                root_values,
                prev_root_values,
                visible,
                prev_visible,
                allow_unfiltered_html,
            )?;
        }
        FieldType::Repeater => {
            let Some(arr) = val.as_array() else {
                return Err("A repeater value must be an array.");
            };
            let cap = if ctx == FieldContext::StudioBlock {
                MAX_BLOCK_REPEATER_ITEMS
            } else {
                MAX_REPEATER_ITEMS
            };
            let max_items = spec.max_items.unwrap_or(cap);
            if arr.len() > max_items {
                return Err("The number of repeater items exceeds max_items.");
            }
            if req && arr.is_empty() {
                return Err("A required repeater field must contain at least 1 item.");
            }
            if ctx == FieldContext::StudioBlock {
                if visible && !upgrade_exempt && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                    return Err("The number of repeater items is below min_items.");
                }
            } else if !arr.is_empty() && spec.min_items.is_some_and(|mn| arr.len() < mn) {
                return Err("The number of repeater items is below min_items.");
            }
            for (idx, item) in arr.iter().enumerate() {
                let Some(obj) = item.as_object() else {
                    return Err("A repeater element must be a JSON object.");
                };
                if ctx == FieldContext::StudioBlock
                    && obj.len() > crate::block_schema::MAX_NODE_VALUES_KEYS
                {
                    return Err("Phần tử Repeater vượt quá 64 khóa.");
                }
                let map: BTreeMap<String, Value> =
                    obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let prev_map: Option<BTreeMap<String, Value>> = prev_val
                    .and_then(Value::as_array)
                    .and_then(|rows| rows.get(idx))
                    .and_then(Value::as_object)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
                validate_map_against_specs(
                    &spec.fields,
                    ctx,
                    &map,
                    prev_map.as_ref(),
                    root_specs,
                    root_values,
                    prev_root_values,
                    visible,
                    prev_visible,
                    allow_unfiltered_html,
                )?;
            }
        }
        FieldType::Tab | FieldType::Accordion | FieldType::Message => {}
    }
    Ok(())
}
