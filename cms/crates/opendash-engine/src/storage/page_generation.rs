//! SQLite data_version is only comparable on the same connection. Keep one
//! read-only observer per enabled site so even writers outside the normal
//! epoch path cannot leave an old HTML key reachable. Never take a pool slot.
use sqlx::{Connection, SqliteConnection, SqlitePool};
use tokio::sync::{Mutex, OnceCell};

#[derive(Default)]
pub struct PageGeneration(OnceCell<Mutex<SqliteConnection>>);
impl PageGeneration {
    pub async fn read(&self, db: &SqlitePool) -> Result<i64, sqlx::Error> {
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
                    .map(Mutex::new)
            })
            .await?;
        let mut conn = observer.lock().await;
        sqlx::query_scalar("PRAGMA data_version")
            .fetch_one(&mut *conn)
            .await
    }
}
