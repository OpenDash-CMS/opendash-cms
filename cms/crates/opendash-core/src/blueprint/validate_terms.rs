use crate::field_schema::valid_sha256_media_id;

use super::{BlueprintFieldError, BlueprintTermSpec, valid_blueprint_ref_key};

pub(super) const MAX_BP_TERM_DESC_CHARS: usize = 500;
const MAX_TRANSLATION_GROUP_BYTES: usize = 80;

pub fn blueprint_term_translation_group_id(taxonomy: &str, slug: &str) -> String {
    let raw = format!("bp-{taxonomy}-{slug}");
    if raw.len() <= MAX_TRANSLATION_GROUP_BYTES {
        return raw;
    }
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in taxonomy.bytes().chain([0]).chain(slug.bytes()) {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let suffix = format!("-{hash:016x}");
    let room = MAX_TRANSLATION_GROUP_BYTES.saturating_sub(suffix.len());
    let mut prefix: String = raw.chars().take(room).collect();
    if prefix.is_empty() {
        prefix.push_str("bp");
    }
    format!("{prefix}{suffix}")
}

pub(super) fn validate_term_specs(
    terms: &[BlueprintTermSpec],
    errors: &mut Vec<BlueprintFieldError>,
) {
    for (i, term) in terms.iter().enumerate() {
        if !crate::id::valid_snake_key(&term.taxonomy) {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].taxonomy"),
                message: "invalid taxonomy snake_key".into(),
            });
        }
        if !crate::id::valid_kebab_segment_with_limit(&term.slug, 64) {
            errors.push(BlueprintFieldError {
                path: format!("terms[{i}].slug"),
                message: "term slug must be lowercase kebab-case <= 64 chars".into(),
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
        if let Some(desc) = term.description.as_deref() {
            let trimmed = desc.trim();
            if trimmed.chars().count() > MAX_BP_TERM_DESC_CHARS
                || trimmed.chars().any(|c| c.is_control() && c != '\n')
            {
                errors.push(BlueprintFieldError {
                    path: format!("terms[{i}].description"),
                    message: "term description must be <= 500 chars without control chars".into(),
                });
            }
        }
        if let Some(raw_img) = term.featured_image.as_deref() {
            let trimmed = raw_img.trim();
            let valid = if let Some(key) = trimmed.strip_prefix("$media:") {
                valid_blueprint_ref_key(key)
            } else {
                valid_sha256_media_id(trimmed)
            };
            if !valid {
                errors.push(BlueprintFieldError {
                    path: format!("terms[{i}].featured_image"),
                    message:
                        "term featured_image must be '$media:<key>' or a valid SHA-256 media ID"
                            .into(),
                });
            }
        }
    }
}
