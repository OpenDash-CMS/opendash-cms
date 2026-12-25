use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::commerce::{
    CurrencyConfig, MAX_GALLERY_MEDIA, MAX_OPTION_VALUES, MAX_PRODUCT_OPTIONS,
    MAX_PRODUCT_VARIANTS, ProductKind, ProductOptionInput,
};
use crate::import::{
    ImportConflictMode, ImportWarningItem, ImportWarningSeverity, MAX_IMPORT_WARNINGS_STORED,
    normalize_kebab_slug,
};

pub const MAX_COMMERCE_TERM_DEPTH: usize = 8;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommerceWeightUnit {
    #[default]
    Grams,
    Kilograms,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommerceRunOptions {
    #[serde(default)]
    pub conflict_mode: ImportConflictMode,
    #[serde(default = "default_true")]
    pub sideload_images: bool,
    #[serde(default = "default_true")]
    pub update_inventory: bool,
    #[serde(default)]
    pub force_draft: bool,
    #[serde(default = "default_true")]
    pub strip_shortcodes: bool,
    #[serde(default)]
    pub default_weight_unit: CommerceWeightUnit,
}

impl Default for CommerceRunOptions {
    fn default() -> Self {
        Self {
            conflict_mode: ImportConflictMode::Upsert,
            sideload_images: true,
            update_inventory: true,
            force_draft: false,
            strip_shortcodes: true,
            default_weight_unit: CommerceWeightUnit::Grams,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommercePreflightCounts {
    pub products: usize,
    pub simple_products: usize,
    pub variable_products: usize,
    pub variants: usize,
    pub categories: usize,
    pub tags: usize,
    pub images: usize,
    pub existing_mapped_products: usize,
    pub slug_collisions: usize,
    pub trashed_slug_collisions: usize,
    pub sku_collisions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommercePreflightSampleItem {
    pub external_id: String,
    pub title: String,
    pub slug: String,
    pub product_kind: ProductKind,
    pub variants_count: usize,
    pub price_min_minor: i64,
    pub primary_sku: Option<String>,
    pub status: String,
    pub action: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommercePreflightReport {
    pub resolved_source_scope: String,
    pub target_locale: String,
    pub currency: CurrencyConfig,
    pub counts: CommercePreflightCounts,
    pub sample_items: Vec<CommercePreflightSampleItem>,
    pub warnings: Vec<ImportWarningItem>,
    pub total_warnings: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedCommerceTerm {
    pub taxonomy: String,
    pub external_id: String,
    pub slug_hint: String,
    pub name: String,
    pub parent_external_id: Option<String>,
    pub path_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedProductVariant {
    pub external_id: String,
    pub sku: Option<String>,
    pub title: Option<String>,
    pub option1: Option<String>,
    pub option2: Option<String>,
    pub option3: Option<String>,
    pub price_minor: i64,
    pub compare_at_minor: Option<i64>,
    pub cost_minor: Option<i64>,
    pub track_inventory: bool,
    pub stock_qty: i64,
    pub weight_grams: i64,
    pub image_url: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedProductRecord {
    pub external_id: String,
    pub title: String,
    pub raw_slug: String,
    pub raw_status: String,
    pub description_html: String,
    pub excerpt: String,
    pub product_kind: ProductKind,
    pub requires_shipping: bool,
    pub taxable: bool,
    pub weight_grams: i64,
    pub options: Vec<ProductOptionInput>,
    pub variants: Vec<ImportedProductVariant>,
    pub cover_image_url: Option<String>,
    pub gallery_image_urls: Vec<String>,
    pub category_external_ids: Vec<String>,
    pub tag_external_ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CommerceParsedCatalog {
    pub categories: Vec<ImportedCommerceTerm>,
    pub tags: Vec<ImportedCommerceTerm>,
    pub products: Vec<ImportedProductRecord>,
    pub warnings: Vec<ImportWarningItem>,
    pub total_warnings: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommerceParseError {
    CsvInvalid(String),
    XlsxInvalid(String),
    EntityForbidden,
    QuotaExceeded(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XlsxCell {
    pub value: String,
    pub is_numeric: bool,
}

pub fn push_commerce_warning(
    warnings: &mut Vec<ImportWarningItem>,
    total_warnings: &mut usize,
    code: &str,
    severity: ImportWarningSeverity,
    external_id: Option<&str>,
    message: impl Into<String>,
) {
    *total_warnings += 1;
    if warnings.len() < MAX_IMPORT_WARNINGS_STORED {
        warnings.push(ImportWarningItem {
            code: code.to_owned(),
            severity,
            external_id: external_id.map(str::to_owned),
            message: message.into(),
        });
    }
}

pub(crate) fn sanitize_header_token(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('\u{FEFF}');
    trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub(crate) fn split_escaped_comma_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(&next) = chars.peek()
                && matches!(next, ',' | '\\' | '>')
            {
                cur.push(chars.next().unwrap_or(next));
                continue;
            }
            cur.push(ch);
        } else if ch == ',' {
            let trimmed = cur.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    let trimmed = cur.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_owned());
    }
    out
}

pub(crate) fn register_category_path(
    raw_segments: &[String],
    cat_map: &mut BTreeMap<String, ImportedCommerceTerm>,
    order_out: &mut Vec<String>,
) -> Option<String> {
    let mut clean_names: Vec<String> = raw_segments
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(MAX_COMMERCE_TERM_DEPTH)
        .map(str::to_owned)
        .collect();
    if clean_names.is_empty() {
        return None;
    }
    let mut path_slugs = Vec::with_capacity(clean_names.len());
    let mut parent_ext: Option<String> = None;
    for (idx, name) in clean_names.drain(..).enumerate() {
        let slug = normalize_kebab_slug(&name, &name, "t-", 64);
        path_slugs.push(slug.clone());
        let joined = path_slugs.join("/");
        let ext_id = super::price_weight::clamp_external_key(
            "product_cat:",
            &format!("product_cat:{joined}"),
        );
        if !cat_map.contains_key(&ext_id) {
            cat_map.insert(
                ext_id.clone(),
                ImportedCommerceTerm {
                    taxonomy: "product_cat".to_owned(),
                    external_id: ext_id.clone(),
                    slug_hint: slug,
                    name: name.chars().take(120).collect(),
                    parent_external_id: parent_ext.clone(),
                    path_names: path_slugs.clone(),
                },
            );
            order_out.push(ext_id.clone());
        }
        let _ = idx;
        parent_ext = Some(ext_id);
    }
    parent_ext
}

pub(crate) fn register_tag_name(
    raw_name: &str,
    tag_map: &mut BTreeMap<String, ImportedCommerceTerm>,
    order_out: &mut Vec<String>,
) -> Option<String> {
    let name = raw_name.trim();
    if name.is_empty() {
        return None;
    }
    let slug = normalize_kebab_slug(name, name, "t-", 64);
    let ext_id =
        super::price_weight::clamp_external_key("product_tag:", &format!("product_tag:{slug}"));
    if !tag_map.contains_key(&ext_id) {
        tag_map.insert(
            ext_id.clone(),
            ImportedCommerceTerm {
                taxonomy: "product_tag".to_owned(),
                external_id: ext_id.clone(),
                slug_hint: slug,
                name: name.chars().take(120).collect(),
                parent_external_id: None,
                path_names: vec![name.chars().take(120).collect()],
            },
        );
        order_out.push(ext_id.clone());
    }
    Some(ext_id)
}

pub(crate) fn clamp_sku_utf8_bytes(
    raw: Option<&str>,
    ext_id: &str,
    warnings: &mut Vec<ImportWarningItem>,
    total_warnings: &mut usize,
) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() <= 64 {
        return Some(trimmed.to_owned());
    }
    let mut end = 64usize;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    let clamped = trimmed[..end].trim_end().to_owned();
    push_commerce_warning(
        warnings,
        total_warnings,
        "sku_clamped",
        ImportWarningSeverity::Warning,
        Some(ext_id),
        format!("SKU '{trimmed}' exceeded 64 UTF-8 bytes and was truncated to '{clamped}'."),
    );
    (!clamped.is_empty()).then_some(clamped)
}

pub(crate) fn clamp_option_name(raw: &str, fallback_idx: usize) -> String {
    let trimmed: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let clean = trimmed.trim();
    if clean.is_empty() {
        format!("Option {}", fallback_idx + 1)
    } else {
        clean.to_owned()
    }
}

pub(crate) fn clamp_option_value_unique(
    raw: &str,
    raw_to_clamped: &mut BTreeMap<String, String>,
    used_clamped: &mut BTreeSet<String>,
) -> String {
    let key = raw.trim();
    if let Some(existing) = raw_to_clamped.get(key) {
        return existing.clone();
    }
    let cleaned: String = key.chars().filter(|c| !c.is_control()).collect();
    let base: String = cleaned.trim().chars().take(56).collect();
    let base = if base.trim().is_empty() {
        "Default".to_owned()
    } else {
        base.trim().to_owned()
    };
    let chosen = if used_clamped.insert(base.clone()) {
        base
    } else {
        let mut n = 2usize;
        loop {
            let suffix = format!("-{n}");
            let head_cap = 56usize.saturating_sub(suffix.chars().count()).max(1);
            let head: String = cleaned.trim().chars().take(head_cap).collect();
            let cand = format!("{}{}", head.trim_end(), suffix);
            if used_clamped.insert(cand.clone()) {
                break cand;
            }
            n += 1;
        }
    };
    raw_to_clamped.insert(key.to_owned(), chosen.clone());
    chosen
}

pub(crate) fn sanitize_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return None;
    }
    let parsed = url::Url::parse(trimmed).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none_or(str::is_empty) {
        return None;
    }
    Some(parsed.to_string())
}

pub(crate) fn assign_cover_and_gallery(urls: Vec<String>) -> (Option<String>, Vec<String>) {
    let mut deduped = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in urls {
        if let Some(u) = sanitize_http_url(&raw)
            && seen.insert(u.clone())
        {
            deduped.push(u);
        }
    }
    let mut iter = deduped.into_iter();
    let cover = iter.next();
    let gallery: Vec<String> = iter.take(MAX_GALLERY_MEDIA).collect();
    (cover, gallery)
}

pub(crate) fn finalize_product_options_and_variants(
    raw_opt_names: &[String],
    mut variants: Vec<ImportedProductVariant>,
    ext_id: &str,
    warnings: &mut Vec<ImportWarningItem>,
    total_warnings: &mut usize,
) -> (Vec<ProductOptionInput>, Vec<ImportedProductVariant>) {
    let capped_axes = raw_opt_names.len().min(MAX_PRODUCT_OPTIONS);
    if raw_opt_names.len() > MAX_PRODUCT_OPTIONS {
        push_commerce_warning(
            warnings,
            total_warnings,
            "product_options_clamped",
            ImportWarningSeverity::Warning,
            Some(ext_id),
            format!(
                "Product had {} option axes; truncated to {MAX_PRODUCT_OPTIONS}.",
                raw_opt_names.len()
            ),
        );
    }

    let mut raw_maps: Vec<BTreeMap<String, String>> = vec![BTreeMap::new(); capped_axes];
    let mut used_sets: Vec<BTreeSet<String>> = vec![BTreeSet::new(); capped_axes];
    let mut axis_lists: Vec<Vec<String>> = vec![Vec::new(); capped_axes];

    let mut seen_tuples = BTreeSet::new();
    let mut out_variants = Vec::new();
    let mut seen_names = BTreeSet::new();
    let mut final_names = Vec::with_capacity(capped_axes);
    for (idx, raw_name) in raw_opt_names.iter().take(capped_axes).enumerate() {
        let mut name = clamp_option_name(raw_name, idx);
        while !seen_names.insert(name.to_ascii_lowercase()) {
            name = format!("{} {}", name.chars().take(60).collect::<String>(), idx + 1);
        }
        final_names.push(name);
    }

    for mut v in variants.drain(..) {
        if out_variants.len() >= MAX_PRODUCT_VARIANTS {
            push_commerce_warning(
                warnings,
                total_warnings,
                "product_variants_clamped",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                format!("Product exceeded {MAX_PRODUCT_VARIANTS} variants; extras truncated."),
            );
            break;
        }
        let slots = [&v.option1, &v.option2, &v.option3];
        let mut normed: [Option<String>; 3] = [None, None, None];
        let mut exceeded_values = false;
        for axis in 0..capped_axes {
            let raw_val = slots[axis]
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Default");
            let val = clamp_option_value_unique(raw_val, &mut raw_maps[axis], &mut used_sets[axis]);
            if !axis_lists[axis].contains(&val) {
                if axis_lists[axis].len() >= MAX_OPTION_VALUES {
                    exceeded_values = true;
                    break;
                }
                axis_lists[axis].push(val.clone());
            }
            normed[axis] = Some(val);
        }
        if exceeded_values {
            push_commerce_warning(
                warnings,
                total_warnings,
                "product_option_values_clamped",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                format!("Option values exceeded {MAX_OPTION_VALUES}; trailing variation skipped."),
            );
            continue;
        }
        v.option1 = normed[0].take();
        v.option2 = normed[1].take();
        v.option3 = normed[2].take();
        let tuple = (v.option1.clone(), v.option2.clone(), v.option3.clone());
        if capped_axes > 0 && !seen_tuples.insert(tuple) {
            push_commerce_warning(
                warnings,
                total_warnings,
                "duplicate_variation_tuple_skipped",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                "Duplicate variation option combination skipped.",
            );
            continue;
        }
        v.sku = clamp_sku_utf8_bytes(v.sku.as_deref(), &v.external_id, warnings, total_warnings);
        out_variants.push(v);
    }

    let options = final_names
        .into_iter()
        .zip(axis_lists)
        .filter(|(_, vals)| !vals.is_empty())
        .map(|(name, values)| ProductOptionInput { name, values })
        .collect();

    if !out_variants.is_empty() && !out_variants.iter().any(|v| v.is_default) {
        out_variants[0].is_default = true;
    }
    (options, out_variants)
}
