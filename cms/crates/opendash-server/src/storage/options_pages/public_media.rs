use std::collections::{BTreeMap, BTreeSet};

use opendash_core::field_schema::{FieldSpec, HydrationVisibility};
use sqlx::SqliteConnection;

use crate::error::ApiResult;
use crate::storage::fields::{HydratedMediaRow, HydratedTermRefRow};

pub(in crate::storage) enum OptionMediaOwners {
    AttachedGroups,
    ThemeAndSite,
}

/// Owner activity and field visibility are established by the public options readers.
/// A schema default can hydrate an asset without adding it to the public reference index.
pub(in crate::storage) async fn load_option_media_in_conn<'a>(
    conn: &mut SqliteConnection,
    media_ids: &BTreeSet<String>,
    terms: &BTreeMap<i64, HydratedTermRefRow>,
    specs_by_owner: impl IntoIterator<Item = (&'a str, &'a [FieldSpec])>,
    source: Option<OptionMediaOwners>,
) -> ApiResult<BTreeMap<String, HydratedMediaRow>> {
    let mut media =
        crate::storage::fields::load_media_hydration_map_in_conn(conn, media_ids).await?;
    let Some(source) = source else {
        return Ok(media);
    };
    let candidates: Vec<&str> = media
        .values()
        .filter(|row| row.location.is_some())
        .map(|row| row.id.as_str())
        .collect();
    if candidates.is_empty() {
        return Ok(media);
    }
    let mut keys_by_owner: BTreeMap<&str, Vec<&str>> = specs_by_owner
        .into_iter()
        .map(|(owner, specs)| {
            let keys = specs
                .iter()
                .filter(|spec| HydrationVisibility::OptionsPublicOnly.allows(spec))
                .map(|spec| spec.key.as_str())
                .collect();
            (owner, keys)
        })
        .collect();
    let (owner_kind, proved_revision) = match source {
        OptionMediaOwners::AttachedGroups => ("options_page", None),
        OptionMediaOwners::ThemeAndSite => {
            let live_active =
                crate::storage::theme::resolve_live_manifest_in_conn(&mut *conn, None).await?;
            let selected: Option<(String, String, String)> = sqlx::query_as(
                "SELECT v.theme_id, v.revision_id, v.manifest_json
                   FROM runtime_theme_selection AS s
                   JOIN runtime_theme_revisions AS v ON v.revision_id = s.revision_id
                  WHERE s.id = 1 AND v.source_format = 'v1'",
            )
            .fetch_optional(&mut *conn)
            .await?;
            let mut proof = None;
            if let Some((id, revision, db_manifest)) = selected {
                let effective_manifest = live_active
                    .filter(|r| r.theme_id == id)
                    .map(|r| r.resolved_manifest_json)
                    .unwrap_or(db_manifest);
                if let Some(keys) = keys_by_owner.get_mut(id.as_str())
                    && let Ok(fields) =
                        crate::storage::settings::parse_theme_options_schema(&effective_manifest)
                {
                    let public_keys: BTreeSet<&str> = fields
                        .iter()
                        .filter(|field| HydrationVisibility::OptionsPublicOnly.allows(field))
                        .map(|field| field.key.as_str())
                        .collect();
                    keys.retain(|key| public_keys.contains(*key));
                    proof = Some(revision);
                }
            }
            ("theme", proof)
        }
    };
    let mut public_ids: BTreeSet<String> = sqlx::query_scalar(
        "SELECT r.media_id
           FROM json_each(?1) AS owner
           JOIN json_each(owner.value) AS opt
           JOIN theme_option_media_refs AS r
             ON r.owner_kind = ?3 AND r.owner_id = owner.key AND r.option_key = opt.value
           LEFT JOIN site_locales AS sl ON sl.code = r.locale
          WHERE r.media_id IN (SELECT value FROM json_each(?2))
            AND (r.locale = '' OR (sl.enabled = 1 AND sl.deleted_at IS NULL
              AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
            AND (r.owner_id = 'site_global' AND r.owner_kind = 'options_page'
              OR (r.owner_kind = 'options_page' AND r.owner_id LIKE 'custom:%')
              OR EXISTS (
                  SELECT 1 FROM runtime_theme_selection AS s
                  JOIN runtime_theme_revisions AS v ON v.revision_id = s.revision_id
                  WHERE s.id = 1 AND v.source_format = 'v1'
                    AND ((r.owner_kind = 'theme' AND v.theme_id = r.owner_id AND v.revision_id = ?4)
                      OR (r.owner_kind = 'options_page' AND 'theme:' || v.theme_id = r.owner_id))
              ))
          UNION
         SELECT r.media_id FROM site_global_option_media_refs AS r
          WHERE ?3 = 'theme' AND r.media_id IN (SELECT value FROM json_each(?2))",
    )
    .bind(serde_json::to_string(&keys_by_owner)?)
    .bind(serde_json::to_string(&candidates)?)
    .bind(owner_kind)
    .bind(proved_revision)
    .fetch_all(conn)
    .await?
    .into_iter()
    .collect();
    public_ids.extend(
        terms
            .values()
            .filter_map(|term| term.featured_image_media_id.clone()),
    );
    for (id, row) in &mut media {
        if !public_ids.contains(id) {
            row.location = None;
        }
    }
    Ok(media)
}
