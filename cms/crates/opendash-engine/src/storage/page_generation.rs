//! SQLite data_version is only comparable on the same connection. Keep one
//! read-only observer per enabled site so even writers outside the normal
//! epoch path cannot leave an old HTML key reachable. Never take a pool slot.
use sqlx::{Connection, SqliteConnection, SqlitePool};
use tokio::sync::{Mutex, OnceCell};

#[derive(Default)]
pub struct PageGeneration(OnceCell<Mutex<(SqliteConnection, u64)>>);
impl PageGeneration {
    pub async fn read(&self, db: &SqlitePool) -> Result<(u64, i64), sqlx::Error> {
        let observer = self
            .0
            .get_or_try_init(|| async {
                let options = db
                    .connect_options()
                    .as_ref()
                    .clone()
                    .create_if_missing(false)
                    .read_only(true);
                SqliteConnection::connect_with(&options)
                    .await
                    .map(|conn| Mutex::new((conn, 0)))
            })
            .await?;
        let mut conn = observer.lock().await;
        let version = sqlx::query_scalar("PRAGMA data_version")
            .fetch_one(&mut conn.0)
            .await?;
        conn.1 += 1;
        Ok((conn.1, version))
    }
}

/// Derived sitemap updates also advance SQLite data_version. Let pending work
/// settle within the debounce window before taking an automatic render snapshot.
pub async fn sitemap_pending(db: &SqlitePool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sitemap_dirty WHERE next_attempt_at <= unixepoch())",
    )
    .fetch_one(db)
    .await
}

/// Never turn a malformed Commerce value into evidence of anonymous safety.
/// The render path retains its existing recovery behavior.
#[derive(sqlx::FromRow)]
pub struct PageScope {
    pub public_origin: Option<String>,
    pub commerce: Option<String>,
    pub extensions: bool,
    pub theme_id: String,
    pub digest: String,
    pub folder: String,
}

pub async fn read_page_scope(db: &SqlitePool) -> Result<Option<PageScope>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.public_origin,
          (SELECT value_json FROM site_global_option_values WHERE option_key = ?) AS commerce,
          EXISTS(SELECT 1 FROM plugins WHERE enabled=1) AS extensions,
          a.theme_id, p.content_digest AS digest, p.folder_slug AS folder
          FROM site_public_settings s
          JOIN theme_active_selection a ON a.id = s.id
          JOIN installed_packages p ON p.kind='theme' AND p.package_id=a.theme_id
          WHERE s.id=1 AND p.availability!='removed'",
    )
    .bind(super::settings::COMMERCE_ENABLED_OPTION_KEY)
    .fetch_optional(db)
    .await
}

impl PageScope {
    pub fn matches_live_theme(&self, root: &std::path::Path) -> bool {
        super::theme::load_live_folder_theme_cached(root, &self.folder, &self.theme_id)
            .is_ok_and(|bundle| bundle.is_some_and(|b| b.content_digest == self.digest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn observer_detects_commits_even_without_an_epoch_change() {
        let path = std::env::temp_dir().join(format!("opendash-fpc-{}.sqlite", std::process::id()));
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal),
            )
            .await
            .unwrap();
        sqlx::query("CREATE TABLE IF NOT EXISTS sample (n INTEGER)")
            .execute(&db)
            .await
            .unwrap();
        let observer = PageGeneration::default();
        let v = observer.read(&db).await.unwrap().1;
        let mut tx = db.begin().await.unwrap();
        sqlx::query("INSERT INTO sample VALUES (1)")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert_eq!(observer.read(&db).await.unwrap().1, v);
        tx.commit().await.unwrap();
        assert_ne!(observer.read(&db).await.unwrap().1, v);
        assert!(read_page_scope(&db).await.is_err());
        drop(observer);
        db.close().await;
        std::fs::remove_file(path).unwrap();
    }
}
