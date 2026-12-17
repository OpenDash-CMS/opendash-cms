use std::collections::BTreeSet;

use super::{BlueprintFieldError, BlueprintMenuItemSpec, SiteBlueprintV1, valid_blueprint_ref_key};

const MAX_BLUEPRINT_MENU_DEPTH: usize = 8;
const MAX_BLUEPRINT_MENU_ITEMS: usize = 200;

impl SiteBlueprintV1 {
    pub fn validate(&self) -> Result<(), Vec<BlueprintFieldError>> {
        self.validate_with_media_limit(64)
    }
    pub(super) fn validate_with_media_limit(
        &self,
        limit: usize,
    ) -> Result<(), Vec<BlueprintFieldError>> {
        let mut errors = Vec::new();
        if self.blueprint_version != 1 {
            errors.push(BlueprintFieldError {
                path: "blueprint_version".into(),
                message: "blueprint_version must be 1".into(),
            });
        }
        if let Some(sv) = self.schema_version.as_deref()
            && !matches!(sv, "1" | "1.0" | "1.1" | "1.2")
        {
            errors.push(BlueprintFieldError {
                path: "schema_version".into(),
                message: "schema_version must be one of 1, 1.0, 1.1, or 1.2".into(),
            });
        }
        if let Some(perms) = &self.permalinks {
            validate_permalinks(perms, &mut errors);
        }
        if let Some(site) = &self.site {
            if let Some(t) = site.title.as_deref() {
                let trimmed = t.trim();
                if t.chars().any(char::is_control)
                    || trimmed.is_empty()
                    || trimmed.chars().count() > 120
                {
                    errors.push(BlueprintFieldError {
                        path: "site.title".into(),
                        message: "site.title must be 1..=120 chars without control chars".into(),
                    });
                }
            }
            if let Some(tag) = site.tagline.as_deref()
                && (tag.chars().any(char::is_control) || tag.chars().count() > 240)
            {
                errors.push(BlueprintFieldError {
                    path: "site.tagline".into(),
                    message: "site.tagline must be <= 240 chars without control chars".into(),
                });
            }
            if let Some(tz) = site.timezone.as_deref()
                && (tz.is_empty() || tz.trim() != tz || tz.chars().any(char::is_control))
            {
                errors.push(BlueprintFieldError {
                    path: "site.timezone".into(),
                    message:
                        "site.timezone must be non-empty without outer whitespace/control chars"
                            .into(),
                });
            }
            if let Some(lang) = site.content_language.as_deref()
                && let Err(msg) = crate::id::valid_content_language_code(lang)
            {
                errors.push(BlueprintFieldError {
                    path: "site.content_language".into(),
                    message: msg.into(),
                });
            }
            if let Some(cms_locale) = site.cms_locale.as_deref()
                && crate::i18n::find_cms_locale(cms_locale).is_none()
            {
                errors.push(BlueprintFieldError {
                    path: "site.cms_locale".into(),
                    message: format!("unsupported cms_locale '{cms_locale}'"),
                });
            }
        }
        if let Some(theme) = &self.theme
            && let Some(tokens) = &theme.design_tokens_override
            && let Err(msg) = tokens.validate()
        {
            errors.push(BlueprintFieldError {
                path: "theme.design_tokens_override".into(),
                message: msg.into(),
            });
        }
        validate_schema_items(self, &mut errors);
        validate_entries(self, &mut errors);
        validate_media_and_forms(self, &mut errors, limit);
        validate_menus(self, &mut errors);
        if let Some(commerce) = &self.commerce {
            super::commerce::validate_commerce_spec(commerce, &mut errors);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn validate_permalinks(
    perms: &super::BlueprintPermalinksConfig,
    errors: &mut Vec<BlueprintFieldError>,
) {
    if let Some(ps) = perms.post_structure.as_deref()
        && (ps.is_empty()
            || !ps.starts_with('/')
            || ps.chars().count() > 256
            || ps.chars().any(char::is_control))
    {
        errors.push(BlueprintFieldError {
            path: "permalinks.post_structure".into(),
            message: "permalinks.post_structure must start with '/' and be <= 256 chars".into(),
        });
    }
    for (k, v) in &perms.content_type_bases {
        if !crate::id::valid_snake_key(k) || matches!(k.as_str(), "pattern" | "section") {
            errors.push(BlueprintFieldError {
                path: format!("permalinks.content_type_bases.{k}"),
                message: "invalid content type key in permalinks".into(),
            });
            continue;
        }
        if matches!(k.as_str(), "post" | "page") && v.is_some() {
            errors.push(BlueprintFieldError {
                path: format!("permalinks.content_type_bases.{k}"),
                message: "post and page do not accept rewrite_base".into(),
            });
            continue;
        }
        if let Some(base) = v.as_deref()
            && (base.trim().is_empty()
                || base.chars().count() > 128
                || base.chars().any(char::is_control))
        {
            errors.push(BlueprintFieldError {
                path: format!("permalinks.content_type_bases.{k}"),
                message: "rewrite_base must be non-empty <= 128 chars".into(),
            });
        }
    }
    for (k, v) in &perms.taxonomy_bases {
        if !crate::id::valid_snake_key(k) {
            errors.push(BlueprintFieldError {
                path: format!("permalinks.taxonomy_bases.{k}"),
                message: "invalid taxonomy key in permalinks".into(),
            });
            continue;
        }
        if let Some(base) = v.as_deref()
            && (base.trim().is_empty()
                || base.chars().count() > 128
                || base.chars().any(char::is_control))
        {
            errors.push(BlueprintFieldError {
                path: format!("permalinks.taxonomy_bases.{k}"),
                message: "rewrite_base must be non-empty <= 128 chars".into(),
            });
        }
    }
}

fn validate_schema_items(bp: &SiteBlueprintV1, errors: &mut Vec<BlueprintFieldError>) {
    for (i, ct) in bp.content_types.iter().enumerate() {
        if !crate::id::valid_snake_key(&ct.key) {
            errors.push(BlueprintFieldError {
                path: format!("content_types[{i}].key"),
                message: "invalid snake_key".into(),
            });
        }
        if ct.label.trim().is_empty() {
            errors.push(BlueprintFieldError {
                path: format!("content_types[{i}].label"),
                message: "label must not be empty".into(),
            });
        }
    }
    for (i, fg) in bp.field_groups.iter().enumerate() {
        if !crate::id::valid_snake_key(&fg.key) {
            errors.push(BlueprintFieldError {
                path: format!("field_groups[{i}].key"),
                message: "invalid snake_key".into(),
            });
        }
    }
    for (i, tx) in bp.taxonomies.iter().enumerate() {
        if !crate::id::valid_snake_key(&tx.key) {
            errors.push(BlueprintFieldError {
                path: format!("taxonomies[{i}].key"),
                message: "invalid snake_key".into(),
            });
        }
    }
    for (i, term) in bp.terms.iter().enumerate() {
        if !crate::id::valid_snake_key(&term.taxonomy) {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].taxonomy"),
                message: "invalid taxonomy snake_key".into(),
            });
        }
        if term.slug.trim().is_empty()
            || term.slug.len() > 120
            || term.slug.chars().any(char::is_control)
        {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].slug"),
                message: "term slug must be non-empty <= 120 chars".into(),
            });
        }
        if term.name.trim().is_empty() || term.name.chars().any(char::is_control) {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].name"),
                message: "term name must be non-empty without control chars".into(),
            });
        }
        if let Some(loc) = term.locale.as_deref()
            && !crate::id::valid_bcp47_tag(loc)
        {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].locale"),
                message: "invalid BCP47 locale tag".into(),
            });
        }
    }
}

fn validate_entries(bp: &SiteBlueprintV1, errors: &mut Vec<BlueprintFieldError>) {
    for (i, entry) in bp.entries.iter().enumerate() {
        if !crate::id::valid_snake_key(&entry.content_type) {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}].content_type"),
                message: "invalid content_type key".into(),
            });
        }
        if entry.slug.trim().is_empty() || entry.title.trim().is_empty() {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}]"),
                message: "slug and title must not be empty".into(),
            });
        }
        if let Some(st) = entry.status.as_deref()
            && !matches!(st, "draft" | "published")
        {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}].status"),
                message: "status must be 'draft' or 'published'".into(),
            });
        }
        if let Some(loc) = entry.locale.as_deref()
            && !crate::id::valid_bcp47_tag(loc)
        {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}].locale"),
                message: "invalid BCP47 locale tag".into(),
            });
        }
        if let Some(ex) = entry.excerpt.as_deref()
            && (ex.chars().count() > 2000
                || ex
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
        {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}].excerpt"),
                message: "excerpt contains control characters or exceeds 2000 chars".into(),
            });
        }
        if let Some(layout_key) = entry.page_layout_key.as_deref()
            && (entry.content_type != "page" || !valid_blueprint_ref_key(layout_key))
        {
            errors.push(BlueprintFieldError {
                path: format!("entries[{i}].page_layout_key"),
                message: "page_layout_key is only allowed on 'page' with valid key".into(),
            });
        }
        for (ti, tref) in entry.terms.iter().enumerate() {
            if !crate::id::valid_snake_key(&tref.taxonomy) {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].terms[{ti}].taxonomy"),
                    message: "invalid taxonomy snake_key".into(),
                });
            }
            if tref.slug.trim().is_empty()
                || tref.slug.len() > 120
                || tref.slug.chars().any(char::is_control)
            {
                errors.push(BlueprintFieldError {
                    path: format!("entries[{i}].terms[{ti}].slug"),
                    message: "term slug must be non-empty <= 120 chars".into(),
                });
            }
        }
    }
}

fn validate_media_and_forms(
    bp: &SiteBlueprintV1,
    errors: &mut Vec<BlueprintFieldError>,
    limit: usize,
) {
    if bp.media.len() > limit {
        errors.push(BlueprintFieldError {
            path: "media".into(),
            message: format!("blueprint media cannot exceed {limit} items"),
        });
    }
    let mut seen_media = BTreeSet::new();
    for (i, m) in bp.media.iter().enumerate() {
        if !valid_blueprint_ref_key(&m.key) || !seen_media.insert(m.key.as_str()) {
            errors.push(BlueprintFieldError {
                path: format!("media[{i}].key"),
                message: "media key must be unique [a-z0-9][a-z0-9_-]* (<= 64 chars)".into(),
            });
        }
        let src_count = u8::from(m.file.is_some())
            + u8::from(m.media_id.is_some())
            + u8::from(m.data_base64.is_some());
        if src_count != 1 {
            errors.push(BlueprintFieldError {
                path: format!("media[{i}]"),
                message: "media entry must declare exactly one of file, media_id, or data_base64"
                    .into(),
            });
        }
        if let Some(file) = m.file.as_deref()
            && (file.trim().is_empty() || file.chars().count() > 512)
        {
            errors.push(BlueprintFieldError {
                path: format!("media[{i}].file"),
                message: "media.file must be 1..=512 chars".into(),
            });
        }
        if let Some(mid) = m.media_id.as_deref() {
            let trimmed = mid.trim();
            if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(char::is_control) {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].media_id"),
                    message: "media_id must be 1..=128 chars without control chars".into(),
                });
            }
        }
        if let Some(b64) = m.data_base64.as_deref() {
            const MAX_RAW_B64_BYTES: usize = 11_500_000;
            const MAX_NON_WS_B64_CHARS: usize = 11_184_812;
            let non_ws = b64.bytes().filter(|b| !b.is_ascii_whitespace()).count();
            if non_ws == 0 || b64.len() > MAX_RAW_B64_BYTES || non_ws > MAX_NON_WS_B64_CHARS {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].data_base64"),
                    message: "media data_base64 must be non-empty and <= 8 MiB decoded".into(),
                });
            }
        }
        if let Some(ct) = m.content_type.as_deref() {
            if m.data_base64.is_none() {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].content_type"),
                    message: "content_type is only valid alongside data_base64".into(),
                });
            } else {
                let base = ct
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let norm = if base == "image/jpg" {
                    "image/jpeg"
                } else {
                    base.as_str()
                };
                if ct.trim().len() > 64
                    || !matches!(norm, "image/png" | "image/jpeg" | "image/webp")
                {
                    errors.push(BlueprintFieldError {
                        path: format!("media[{i}].content_type"),
                        message: "content_type must be image/png, image/jpeg, or image/webp".into(),
                    });
                }
            }
        }
        for (field_name, opt) in [("alt", m.alt.as_deref()), ("title", m.title.as_deref())] {
            if let Some(val) = opt
                && (val.chars().count() > 240 || val.chars().any(char::is_control))
            {
                errors.push(BlueprintFieldError {
                    path: format!("media[{i}].{field_name}"),
                    message: "media alt/title must be <= 240 chars without control chars".into(),
                });
            }
        }
    }
    let mut seen_forms = BTreeSet::new();
    for (i, cf) in bp.contact_forms.iter().enumerate() {
        if !crate::id::valid_kebab_segment_with_limit(&cf.slug, 64)
            || !seen_forms.insert(cf.slug.as_str())
        {
            errors.push(BlueprintFieldError {
                path: format!("contact_forms[{i}].slug"),
                message: "contact form slug must be unique kebab-case <= 64 bytes".into(),
            });
        }
        let title_trimmed = cf.title.trim();
        if title_trimmed.is_empty()
            || title_trimmed.chars().count() > 160
            || cf.title.chars().any(char::is_control)
        {
            errors.push(BlueprintFieldError {
                path: format!("contact_forms[{i}].title"),
                message: "contact form title must be 1..=160 chars without control chars".into(),
            });
        }
        if let Some(st) = cf.status.as_deref()
            && !matches!(st, "active" | "disabled")
        {
            errors.push(BlueprintFieldError {
                path: format!("contact_forms[{i}].status"),
                message: "status must be 'active' or 'disabled'".into(),
            });
        }
        if let Err(msg) = crate::contact::validate_form_schema(&cf.schema) {
            errors.push(BlueprintFieldError {
                path: format!("contact_forms[{i}].schema"),
                message: msg,
            });
        }
    }
}

fn validate_menus(bp: &SiteBlueprintV1, errors: &mut Vec<BlueprintFieldError>) {
    let mut seen_menus = BTreeSet::new();
    let mut seen_slots = BTreeSet::new();
    for (i, menu) in bp.menus.iter().enumerate() {
        if !crate::id::valid_menu_key(&menu.key) || !seen_menus.insert(menu.key.as_str()) {
            errors.push(BlueprintFieldError {
                path: format!("menus[{i}].key"),
                message: "menu key must be unique lowercase [a-z0-9_-] <= 64 chars".into(),
            });
        }
        let title_trimmed = menu.title.trim();
        if menu.title.chars().any(char::is_control)
            || title_trimmed.is_empty()
            || title_trimmed.chars().count() > 160
        {
            errors.push(BlueprintFieldError {
                path: format!("menus[{i}].title"),
                message: "menu title must be 1..=160 chars without control chars".into(),
            });
        }
        if let Some(slot) = menu.slot.as_deref()
            && (!crate::id::valid_menu_key(slot) || !seen_slots.insert(slot))
        {
            errors.push(BlueprintFieldError {
                path: format!("menus[{i}].slot"),
                message: "menu slot must be unique lowercase [a-z0-9_-] <= 64 chars".into(),
            });
        }
        let mut total_items = 0usize;
        let menu_items_path = format!("menus[{i}].items");
        validate_menu_items(
            &menu.items,
            &menu_items_path,
            &menu_items_path,
            1,
            &mut total_items,
            errors,
        );
    }
}

fn validate_menu_items(
    items: &[BlueprintMenuItemSpec],
    list_path: &str,
    root_items_path: &str,
    depth: usize,
    total_items: &mut usize,
    errors: &mut Vec<BlueprintFieldError>,
) {
    for (idx, item) in items.iter().enumerate() {
        let item_path = format!("{list_path}[{idx}]");
        *total_items += 1;
        if *total_items == MAX_BLUEPRINT_MENU_ITEMS + 1 {
            errors.push(BlueprintFieldError {
                path: root_items_path.to_owned(),
                message: format!("menu cannot exceed {MAX_BLUEPRINT_MENU_ITEMS} items"),
            });
        }
        if depth > MAX_BLUEPRINT_MENU_DEPTH {
            errors.push(BlueprintFieldError {
                path: item_path.clone(),
                message: format!("menu nesting depth cannot exceed {MAX_BLUEPRINT_MENU_DEPTH}"),
            });
        }
        let lbl = item.label.trim();
        if item.label.chars().any(char::is_control) || lbl.is_empty() || lbl.chars().count() > 160 {
            errors.push(BlueprintFieldError {
                path: format!("{item_path}.label"),
                message: "menu item label must be 1..=160 chars without control chars".into(),
            });
        }
        if let Some(loc) = item.locale.as_deref()
            && !crate::id::valid_bcp47_tag(loc)
        {
            errors.push(BlueprintFieldError {
                path: format!("{item_path}.locale"),
                message: "invalid BCP47 locale tag".into(),
            });
        }
        let mode_count = u8::from(item.url.is_some())
            + u8::from(item.entry_slug.is_some())
            + u8::from(item.term_slug.is_some());
        if mode_count != 1 {
            errors.push(BlueprintFieldError {
                path: item_path.clone(),
                message: "menu item must declare exactly one of url, entry_slug, or term_slug"
                    .into(),
            });
        } else if let Some(url) = item.url.as_deref() {
            if item.content_type.is_some() || item.taxonomy.is_some() {
                errors.push(BlueprintFieldError {
                    path: item_path.clone(),
                    message: "url menu item must not include content_type or taxonomy".into(),
                });
            }
            if let Err(msg) = crate::id::valid_blueprint_menu_url(url) {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.url"),
                    message: msg.into(),
                });
            }
        } else if let Some(entry_slug) = item.entry_slug.as_deref() {
            if item.taxonomy.is_some() {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.taxonomy"),
                    message: "taxonomy is invalid for entry_slug menu item".into(),
                });
            }
            if entry_slug.trim().is_empty()
                || entry_slug.len() > 120
                || entry_slug.chars().any(char::is_control)
            {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.entry_slug"),
                    message: "entry_slug must be non-empty <= 120 chars".into(),
                });
            }
            if let Some(ct) = item.content_type.as_deref()
                && !crate::id::valid_snake_key(ct)
            {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.content_type"),
                    message: "content_type must be a valid snake_case key".into(),
                });
            }
        } else if let Some(term_slug) = item.term_slug.as_deref() {
            if item.content_type.is_some() {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.content_type"),
                    message: "content_type is invalid for term_slug menu item".into(),
                });
            }
            match item.taxonomy.as_deref() {
                Some(tax) if crate::id::valid_snake_key(tax) => {}
                _ => errors.push(BlueprintFieldError {
                    path: format!("{item_path}.taxonomy"),
                    message: "term_slug menu item requires valid snake_case taxonomy".into(),
                }),
            }
            if term_slug.trim().is_empty()
                || term_slug.len() > 120
                || term_slug.chars().any(char::is_control)
            {
                errors.push(BlueprintFieldError {
                    path: format!("{item_path}.term_slug"),
                    message: "term_slug must be non-empty <= 120 chars".into(),
                });
            }
        }
        if !item.children.is_empty() {
            let child_list_path = format!("{item_path}.children");
            validate_menu_items(
                &item.children,
                &child_list_path,
                root_items_path,
                depth + 1,
                total_items,
                errors,
            );
        }
    }
}
