use std::collections::BTreeSet;

use super::{BlueprintFieldError, BlueprintMenuItemSpec, SiteBlueprintV1};

const MAX_BLUEPRINT_MENU_DEPTH: usize = 8;
const MAX_BLUEPRINT_MENU_ITEMS: usize = 200;

pub(super) fn validate_menus(bp: &SiteBlueprintV1, errors: &mut Vec<BlueprintFieldError>) {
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
