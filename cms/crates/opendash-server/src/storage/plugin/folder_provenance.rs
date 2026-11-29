use sqlx::SqlitePool;

pub async fn folder_slug_for_plugin(
    db: &SqlitePool,
    id: &str,
) -> Result<Option<String>, sqlx::Error> {
    Ok(
        sqlx::query_scalar("SELECT provenance_json FROM plugins WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?
            .and_then(|p: String| super::parse_folder_provenance(&p)),
    )
}
