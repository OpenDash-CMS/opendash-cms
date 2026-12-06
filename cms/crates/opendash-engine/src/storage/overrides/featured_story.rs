//! Keep the featured option a public, same-locale display source in both editor and public rendering.
use super::*;

pub(crate) async fn filter_featured_option_in_conn(
    conn: &mut SqliteConnection,
    options: &mut BTreeMap<String, serde_json::Value>,
    locale: &str,
) -> ApiResult<()> {
    let Some(id) = options
        .get("featured_post")
        .and_then(|value| value.get("id"))
        .and_then(serde_json::Value::as_i64)
    else {
        return Ok(());
    };
    let eligible: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_entries e JOIN content_types t ON t.key=e.content_type_key
          JOIN site_locales sl ON sl.code=e.locale
          WHERE e.id=? AND e.locale=? AND e.publication_status='published' AND e.trashed_at IS NULL
          AND t.provider_status='active' AND t.declaration_state='declared'
          AND COALESCE(json_extract(t.definition_json,'$.settings.public'),1)=1
          AND sl.enabled=1 AND sl.deleted_at IS NULL
          AND (sl.is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1))"
    ).bind(id).bind(locale).fetch_one(conn).await?;
    if !eligible {
        options.insert("featured_post".into(), serde_json::Value::Null);
    }
    Ok(())
}
