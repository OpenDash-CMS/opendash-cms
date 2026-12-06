use sqlx::SqlitePool;

/// Read bootstrap state without disclosing account or binary metadata.
/// An unavailable row never enables first-time setup.
pub async fn is_setup_required(db: &SqlitePool) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT initialized FROM bootstrap WHERE id = 1")
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .is_some_and(|initialized| initialized == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn setup_is_available_only_for_an_uninitialized_bootstrap_row() {
        let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE bootstrap (id INTEGER PRIMARY KEY, initialized INTEGER)")
            .execute(&db)
            .await
            .unwrap();
        assert!(!is_setup_required(&db).await);
        sqlx::query("INSERT INTO bootstrap VALUES (1, 0)")
            .execute(&db)
            .await
            .unwrap();
        assert!(is_setup_required(&db).await);
        sqlx::query("UPDATE bootstrap SET initialized = 1 WHERE id = 1")
            .execute(&db)
            .await
            .unwrap();
        assert!(!is_setup_required(&db).await);
    }
}
