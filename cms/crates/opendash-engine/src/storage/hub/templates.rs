use std::collections::{BTreeMap, HashMap};

use opendash_core::{
    cloud_library::CloudTemplateKind,
    content::{ContentEntryInput, ContentPublication},
};
use serde_json::Value;
use sqlx::{Row as _, SqlitePool};

use super::{
    HubCloudFeedSnapshot, HubFeedTemplateRow, HubFeedTermRow, HubTemplateImportDraftInput,
    require_hub_cpt_declared,
};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    hooks::HookDispatcher,
    storage::builder::EntryBuilderMutationError,
};

async fn load_terms_by_kind_and_locale(
    db: &SqlitePool,
    kind: &str,
    locale: &str,
) -> ApiResult<Vec<HubFeedTermRow>> {
    let rows = sqlx::query(
        "SELECT slug, name, description
           FROM taxonomy_terms
          WHERE kind = ? AND locale = ?
          ORDER BY sort_order ASC, id ASC",
    )
    .bind(kind)
    .bind(locale)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| HubFeedTermRow {
            slug: row.get("slug"),
            name: row.get("name"),
            description: row
                .get::<Option<String>, _>("description")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        })
        .collect())
}

pub async fn load_published_cloud_templates_for_feed(
    db: &SqlitePool,
) -> ApiResult<HubCloudFeedSnapshot> {
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;
    let categories =
        load_terms_by_kind_and_locale(db, "template_category", &default_locale).await?;
    let collections =
        load_terms_by_kind_and_locale(db, "template_collection", &default_locale).await?;

    let entry_rows = sqlx::query(
        "SELECT id, slug, title, locale, values_json, COALESCE(updated_at, created_at) AS updated_at
           FROM content_entries
          WHERE content_type_key = 'cloud_template'
            AND locale = ?
            AND publication_status = 'published'
            AND trashed_at IS NULL
          ORDER BY menu_order ASC, id ASC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let term_rows = sqlx::query(
        "SELECT et.entry_id, t.kind, t.slug
           FROM entry_terms et
           JOIN taxonomy_terms t ON t.id = et.term_id
           JOIN content_entries e ON e.id = et.entry_id
          WHERE e.content_type_key = 'cloud_template'
            AND e.locale = ?
            AND e.publication_status = 'published'
            AND e.trashed_at IS NULL
            AND t.kind IN ('template_category', 'template_collection')
          ORDER BY et.term_id ASC",
    )
    .bind(&default_locale)
    .fetch_all(db)
    .await?;

    let mut cat_by_entry: HashMap<i64, String> = HashMap::new();
    let mut col_by_entry: HashMap<i64, String> = HashMap::new();
    for row in term_rows {
        let entry_id: i64 = row.get("entry_id");
        let kind: String = row.get("kind");
        let slug: String = row.get("slug");
        match kind.as_str() {
            "template_category" => {
                cat_by_entry.entry(entry_id).or_insert(slug);
            }
            "template_collection" => {
                col_by_entry.entry(entry_id).or_insert(slug);
            }
            _ => {}
        }
    }

    let mut templates = Vec::with_capacity(entry_rows.len());
    for row in entry_rows {
        let entry_id: i64 = row.get("id");
        let values_json: String = row.get("values_json");
        let values: BTreeMap<String, Value> =
            serde_json::from_str(&values_json).unwrap_or_default();
        templates.push(HubFeedTemplateRow {
            entry_id,
            slug: row.get("slug"),
            title: row.get("title"),
            locale: row.get("locale"),
            values,
            category_slug: cat_by_entry.remove(&entry_id),
            collection_slug: col_by_entry.remove(&entry_id),
            updated_at: row.get("updated_at"),
        });
    }

    Ok(HubCloudFeedSnapshot {
        default_locale,
        categories,
        collections,
        templates,
    })
}

pub(super) async fn ensure_hub_term_id(
    db: &SqlitePool,
    actor: &SessionContext,
    kind: &str,
    locale: &str,
    slug: &str,
) -> ApiResult<Option<i64>> {
    let clean_slug = slug.trim().to_ascii_lowercase();
    if clean_slug.is_empty() {
        return Ok(None);
    }
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM taxonomy_terms WHERE kind = ? AND locale = ? AND slug = ? LIMIT 1",
    )
    .bind(kind)
    .bind(locale)
    .bind(&clean_slug)
    .fetch_optional(db)
    .await?
    {
        return Ok(Some(id));
    }

    let tax_exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM taxonomy_definitions
          WHERE key = ? AND provider_status = 'active' AND declaration_state = 'declared'
          LIMIT 1",
    )
    .bind(kind)
    .fetch_optional(db)
    .await?;
    if tax_exists.is_none() {
        return Ok(None);
    }

    let display_name = clean_slug
        .split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let name = if display_name.is_empty() {
        clean_slug.clone()
    } else {
        display_name
    };
    let term = crate::storage::taxonomy::create_term_with_locale(
        db,
        actor,
        kind,
        &name,
        &clean_slug,
        None,
        Some(locale),
        None,
        None,
    )
    .await?;
    Ok(Some(term.id))
}

fn map_builder_err(err: EntryBuilderMutationError) -> ApiError {
    match err {
        EntryBuilderMutationError::Api(api) => api,
        EntryBuilderMutationError::Veto(veto) => ApiError::unprocessable(veto.message),
    }
}

pub async fn upsert_imported_cloud_template_draft(
    db: &SqlitePool,
    actor: &SessionContext,
    hooks: &HookDispatcher,
    input: HubTemplateImportDraftInput,
) -> ApiResult<(i64, String, String, bool)> {
    let schema = require_hub_cpt_declared(db, "cloud_template").await?;
    let default_locale = crate::storage::settings::get_default_locale_code(db).await?;

    let mut term_ids = Vec::new();
    if let Some(cat_id) = ensure_hub_term_id(
        db,
        actor,
        "template_category",
        &default_locale,
        &input.category,
    )
    .await?
    {
        term_ids.push(cat_id);
    }
    if let Some(col_slug) = input.collection.as_deref()
        && let Some(col_id) =
            ensure_hub_term_id(db, actor, "template_collection", &default_locale, col_slug).await?
    {
        term_ids.push(col_id);
    }

    let existing: Option<(i64, i64, String, String)> = sqlx::query_as(
        "SELECT id, version, publication_status, values_json
           FROM content_entries
          WHERE content_type_key = 'cloud_template'
            AND locale = ?
            AND slug = ?
            AND trashed_at IS NULL
          LIMIT 1",
    )
    .bind(&default_locale)
    .bind(&input.slug)
    .fetch_optional(db)
    .await?;

    let mut values: BTreeMap<String, Value> = existing
        .as_ref()
        .and_then(|(_, _, _, raw)| serde_json::from_str(raw).ok())
        .unwrap_or_default();

    let kind_str = match input.kind {
        CloudTemplateKind::Section => "section",
        CloudTemplateKind::Page => "page",
    };
    values.insert(
        "template_kind".to_owned(),
        Value::String(kind_str.to_owned()),
    );
    if let Some(min_ver) = input.min_cms_version.filter(|v| !v.trim().is_empty()) {
        values.insert("min_cms_version".to_owned(), Value::String(min_ver));
    }
    if !input.tags.is_empty() {
        values.insert("tags_csv".to_owned(), Value::String(input.tags.join(", ")));
    } else if !values.contains_key("tags_csv") {
        values.insert("tags_csv".to_owned(), Value::String(String::new()));
    }
    if let Some(desc) = input.description.filter(|s| !s.trim().is_empty()) {
        values.insert("excerpt".to_owned(), Value::String(desc));
    }
    if let Some(feat_id) = input.featured_image_id {
        values.insert("featured_image".to_owned(), Value::String(feat_id));
    }
    if let Some(mobile_id) = input.mobile_preview_id {
        values.insert("mobile_preview".to_owned(), Value::String(mobile_id));
    }

    let entry_input = ContentEntryInput {
        title: input.title,
        slug: input.slug,
        locale: Some(default_locale),
        values,
        term_ids: Some(term_ids),
    };

    let (entry_id, created, version_for_builder, was_published) =
        if let Some((id, version, pub_status, _)) = existing {
            let mut next_ver = version;
            let was_pub = pub_status == "published";
            if was_pub && schema.settings.publication == ContentPublication::DraftPublish {
                let demoted = crate::storage::entries::set_publication_status(
                    db,
                    "cloud_template",
                    id,
                    version,
                    "draft",
                )
                .await?;
                next_ver = demoted.version;
            }
            let updated = crate::storage::entries::update_entry(
                db,
                actor,
                "cloud_template",
                &schema,
                id,
                next_ver,
                &entry_input,
            )
            .await?;
            (updated.id, false, updated.version, was_pub)
        } else {
            let created_rec = crate::storage::entries::create_entry(
                db,
                actor,
                "cloud_template",
                &schema,
                &entry_input,
            )
            .await?;
            (created_rec.id, true, created_rec.version, false)
        };

    crate::storage::builder::save_entry_builder(
        db,
        actor,
        hooks,
        "cloud_template",
        entry_id,
        version_for_builder,
        &input.document,
    )
    .await
    .map_err(map_builder_err)?;

    if was_published {
        hooks.notify_cloud_feed_dirty();
    }

    let final_rec = crate::storage::entries::get_entry(db, "cloud_template", entry_id)
        .await?
        .ok_or_else(|| ApiError::internal("Imported cloud_template entry disappeared."))?;
    Ok((final_rec.id, final_rec.slug, final_rec.title, created))
}
