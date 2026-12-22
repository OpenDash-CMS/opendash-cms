use super::{
    media_performance as media,
    performance::{self as cache, unavailable},
};
use crate::{
    error::{ApiError, ApiResult},
    page_cache::FullPageCache,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Options {
    Cache { warm: bool, scope: Scope },
    Images { smart: bool },
    Videos { poster: bool },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Home,
    HomeUpdated,
}
impl Options {
    pub fn defaults(tab: &str) -> ApiResult<Self> {
        Ok(match tab {
            "cache" => Self::Cache {
                warm: false,
                scope: Scope::Home,
            },
            "images" => Self::Images { smart: true },
            "videos" => Self::Videos { poster: false },
            _ => return Err(ApiError::bad_request("Invalid performance tab.")),
        })
    }
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Change {
    Cache(cache::Change),
    Media(media::Settings),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    change: Change,
    options: Options,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extras {
    version: u8,
    pub revision: u64,
    pub options: Options,
}

pub async fn read(conn: &mut SqliteConnection, tab: &str) -> ApiResult<Extras> {
    let options = Options::defaults(tab)?;
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key=?")
            .bind(format!("_performance_v11_{tab}"))
            .fetch_optional(conn)
            .await
            .map_err(|_| unavailable())?;
    let Some(raw) = raw else {
        return Ok(Extras {
            version: 1,
            revision: 0,
            options,
        });
    };
    let r: Extras = serde_json::from_str(&raw).map_err(|_| unavailable())?;
    if r.version != 1
        || !(1..=9007199254740991).contains(&r.revision)
        || std::mem::discriminant(&options) != std::mem::discriminant(&r.options)
    {
        return Err(unavailable());
    }
    Ok(r)
}
pub async fn load(db: &SqlitePool, tab: &str) -> ApiResult<(Option<media::Record>, Extras)> {
    let mut tx = db.begin().await?;
    let extra = read(&mut tx, tab).await?;
    let record = if tab == "cache" {
        None
    } else {
        Some(media::read(&mut tx, tab).await?)
    };
    tx.commit().await?;
    Ok((record, extra))
}
pub async fn save(
    db: &SqlitePool,
    tab: &str,
    expected: (u64, u64),
    input: Update,
    cache: &FullPageCache,
) -> ApiResult<(bool, bool)> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut old = read(&mut tx, tab).await?;
    if old.revision != expected.1 {
        return Err(ApiError::precondition_failed(
            "Performance settings changed.",
        ));
    }
    if std::mem::discriminant(&old.options) != std::mem::discriminant(&input.options) {
        return Err(ApiError::bad_request("Invalid options."));
    }
    let base = match input.change {
        Change::Cache(c) if tab == "cache" => {
            let (a, b) = cache::stage(&mut tx, expected.0, c, cache).await?;
            a != b
        }
        Change::Media(c) if tab != "cache" => !media::stage(&mut tx, tab, expected.0, c)
            .await?
            .1
            .is_empty(),
        _ => return Err(ApiError::bad_request("Invalid tab settings.")),
    };
    let extra = old.options != input.options;
    if !base && !extra {
        tx.rollback().await?;
        return Ok((false, false));
    }
    if extra {
        if old.revision >= 9007199254740991 {
            return Err(unavailable());
        }
        old.revision += 1;
        old.options = input.options;
        sqlx::query("INSERT INTO site_global_option_values(option_key,value_json,updated_at) VALUES(?,?,datetime('now')) ON CONFLICT(option_key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at").bind(format!("_performance_v11_{tab}")).bind(serde_json::to_string(&old)?).execute(&mut *tx).await?;
    }
    let invalidate = base || tab != "cache";
    if invalidate {
        cache.committing();
    }
    let result = tx.commit().await;
    if invalidate {
        cache.install(cache::load(db).await.ok());
    }
    result.map_err(|_| unavailable())?;
    Ok((true, invalidate))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn two_revisions_and_legacy_writes() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE site_global_option_values(option_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at TEXT)").execute(&db).await.unwrap();
        let cache = FullPageCache::new(true);
        let input = || {
            serde_json::from_str::<Update>(r#"{"change":{"ttl_seconds":60,"max_mib":32},"options":{"warm":true,"scope":"home_updated"}}"#).unwrap()
        };
        assert_eq!(
            save(&db, "cache", (0, 0), input(), &cache).await.unwrap(),
            (true, false)
        );
        assert!(save(&db, "cache", (0, 0), input(), &cache).await.is_err());
        assert_eq!(
            save(&db, "cache", (0, 1), input(), &cache).await.unwrap(),
            (false, false)
        );
        cache::save(&db, 0, cache::Change::Toggle { enabled: false }, &cache)
            .await
            .unwrap();
        assert!(save(&db, "cache", (0, 1), input(), &cache).await.is_err());
        assert_eq!(load(&db, "cache").await.unwrap().1.options, input().options);
    }
}
