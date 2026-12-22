//! Private per-site delivery settings. No media or document mutation.
use super::performance::unavailable;
use crate::{
    error::{ApiError, ApiResult},
    page_cache::FullPageCache,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

pub use opendash_core::media::loading::{Decode, Images};
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Preload {
    Auto,
    Metadata,
    None,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Videos {
    pub video: bool,
    pub background: bool,
    pub pause: bool,
    pub motion: bool,
    pub iframe: bool,
    pub click: bool,
    pub mobile: bool,
    pub preload: Preload,
    pub exclude: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(untagged)]
pub enum Settings {
    Images(Images),
    Videos(Videos),
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub schema_version: u8,
    pub revision: u64,
    pub settings: Settings,
}
impl Settings {
    pub fn defaults(tab: &str) -> ApiResult<Self> {
        Ok(match tab {
            "images" => Self::Images(Images {
                lazy: true,
                hero: true,
                responsive: true,
                webp: true,
                dimensions: true,
                bg: false,
                decode: Decode::Auto,
                exclude: vec![],
            }),
            "videos" => Self::Videos(Videos {
                video: true,
                background: true,
                pause: true,
                motion: true,
                iframe: true,
                click: true,
                mobile: false,
                preload: Preload::Auto,
                exclude: vec![],
            }),
            _ => return Err(ApiError::bad_request("Invalid media section.")),
        })
    }
    fn key(&self) -> &'static str {
        match self {
            Self::Images(_) => "_performance_images_v1",
            Self::Videos(_) => "_performance_videos_v1",
        }
    }
    pub fn validate(&mut self, tab: &str) -> ApiResult<()> {
        let list = match self {
            Self::Images(i) if tab == "images" => &mut i.exclude,
            Self::Videos(v) if tab == "videos" => &mut v.exclude,
            _ => return Err(ApiError::bad_request("Invalid media settings.")),
        };
        let mut clean = Vec::new();
        for x in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if !matches!(x, "img" | "video" | "iframe")
                && !(x.len() <= 64
                    && x.starts_with(['.', '#'])
                    && x.as_bytes()
                        .get(1)
                        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                    && x[1..]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
            {
                return Err(ApiError::bad_request("Invalid media selector."));
            }
            if !clean.iter().any(|v| v == x) {
                clean.push(x.to_owned());
            }
        }
        if clean.len() > 32 {
            return Err(ApiError::bad_request("Too many selectors."));
        }
        *list = clean;
        Ok(())
    }
}
pub(super) async fn read(conn: &mut SqliteConnection, tab: &str) -> ApiResult<Record> {
    let defaults = Settings::defaults(tab)?;
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key=?")
            .bind(defaults.key())
            .fetch_optional(conn)
            .await
            .map_err(|_| unavailable())?;
    let Some(raw) = raw else {
        return Ok(Record {
            schema_version: 1,
            revision: 0,
            settings: defaults,
        });
    };
    let mut r: Record = serde_json::from_str(&raw).map_err(|_| unavailable())?;
    if r.schema_version != 1 || r.revision == 0 || r.revision > 9007199254740991 {
        return Err(unavailable());
    }
    r.settings.validate(tab).map_err(|_| unavailable())?;
    Ok(r)
}
pub async fn load(db: &SqlitePool, tab: &str) -> ApiResult<Record> {
    let mut c = db.acquire().await.map_err(|_| unavailable())?;
    read(&mut c, tab).await
}
pub async fn save(
    db: &SqlitePool,
    tab: &str,
    expected: u64,
    mut settings: Settings,
    cache: &FullPageCache,
) -> ApiResult<(Record, Vec<String>)> {
    settings.validate(tab)?;
    let mut tx = db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|_| unavailable())?;
    let (r, fields) = stage(&mut tx, tab, expected, settings).await?;
    if fields.is_empty() {
        return Ok((r, fields));
    }
    cache.committing();
    let result = tx.commit().await;
    cache.install(super::performance::load(db).await.ok());
    result.map_err(|_| unavailable())?;
    Ok((r, fields))
}
pub(super) async fn stage(
    tx: &mut SqliteConnection,
    tab: &str,
    expected: u64,
    mut settings: Settings,
) -> ApiResult<(Record, Vec<String>)> {
    settings.validate(tab)?;
    let old = read(tx, tab).await?;
    if old.revision != expected {
        return Err(ApiError::precondition_failed("Media settings changed."));
    }
    if old.settings == settings {
        return Ok((old, vec![]));
    }
    if expected >= 9007199254740991 {
        return Err(unavailable());
    }
    let before = serde_json::to_value(old.settings).map_err(|_| unavailable())?;
    let after = serde_json::to_value(&settings).map_err(|_| unavailable())?;
    let fields = before
        .as_object()
        .ok_or_else(unavailable)?
        .keys()
        .filter(|k| before[*k] != after[*k])
        .cloned()
        .collect();
    let r = Record {
        schema_version: 1,
        revision: expected + 1,
        settings,
    };
    sqlx::query("INSERT INTO site_global_option_values(option_key,value_json,updated_at) VALUES(?,?,datetime('now')) ON CONFLICT(option_key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at").bind(r.settings.key()).bind(serde_json::to_string(&r).map_err(|_|unavailable())?).execute(&mut *tx).await.map_err(|_|unavailable())?;
    Ok((r, fields))
}

pub async fn snapshot(db: &SqlitePool) -> (Option<Images>, Option<Videos>, bool, bool) {
    use super::performance_v11::{Options, read as extras};
    let Ok(mut tx) = db.begin().await else {
        return (None, None, false, false);
    };
    let i = match read(&mut tx, "images").await.map(|r| r.settings) {
        Ok(Settings::Images(i)) => Some(i),
        _ => None,
    };
    let v = match read(&mut tx, "videos").await.map(|r| r.settings) {
        Ok(Settings::Videos(v)) => Some(v),
        _ => None,
    };
    let smart = matches!(
        extras(&mut tx, "images").await.map(|v| v.options),
        Ok(Options::Images { smart: true })
    );
    let poster = matches!(
        extras(&mut tx, "videos").await.map(|v| v.options),
        Ok(Options::Videos { poster: true })
    );
    if tx.commit().await.is_err() {
        return (None, None, false, false);
    }
    (i, v, smart, poster)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page_cache::{Key, Lookup};
    use std::sync::Arc;
    #[tokio::test]
    async fn save_blocks_old_leader_and_isolates_invalid_records() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE site_global_option_values(option_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at TEXT)").execute(&db).await.unwrap();
        let cache = Arc::new(FullPageCache::new(true));
        let key = Key {
            epoch: cache.clear(),
            generation: 1,
            maintenance: 0,
            origin: "https://example.org".into(),
            path: "/".into(),
            locale: "en".into(),
            theme: "starter".into(),
            target: "index".into(),
        };
        let Lookup::Build(old) = cache.lookup(key).await else {
            panic!("expected cold cache")
        };
        let (images, videos, ..) = snapshot(&db).await;
        assert!(videos.is_some());
        let mut images = images.unwrap();
        images.lazy = false;
        let value = Settings::Images(images);
        let (record, fields) = save(&db, "images", 0, value.clone(), &cache).await.unwrap();
        assert_eq!(record.revision, 1);
        assert_eq!(fields, ["lazy"]);
        assert!(old.publish(Arc::from("stale")).is_err());
        assert_eq!(cache.stats().entries, 0);
        assert!(save(&db, "images", 0, value.clone(), &cache).await.is_err());
        assert!(
            save(&db, "images", 1, value, &cache)
                .await
                .unwrap()
                .1
                .is_empty()
        );
        sqlx::query("UPDATE site_global_option_values SET value_json='{}'")
            .execute(&db)
            .await
            .unwrap();
        let (i, v, ..) = snapshot(&db).await;
        assert!(i.is_none() && v.is_some());
    }
}
