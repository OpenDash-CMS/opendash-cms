//! Trusted identifiers and default expressions come only from embedded profiles.
//! Source rows are read through a separate read-only connection and bound one at a time.
use super::*;
use sha2::{Digest, Sha256};
use sqlx::{Row, sqlite::SqliteRow};
use std::future::poll_fn;

enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}
impl Value {
    fn read(row: &SqliteRow, index: usize) -> Result<Self> {
        let i = index * 2;
        let kind: String = row.try_get(i).map_err(|_| "cell_type")?;
        match kind.as_str() {
            "null" => Ok(Self::Null),
            "integer" => row
                .try_get_unchecked(i + 1)
                .map(Self::Int)
                .map_err(|_| "integer"),
            "real" => row
                .try_get_unchecked(i + 1)
                .map(Self::Real)
                .map_err(|_| "real"),
            "text" => row
                .try_get_unchecked(i + 1)
                .map(Self::Text)
                .map_err(|_| "text_encoding"),
            "blob" => row
                .try_get_unchecked(i + 1)
                .map(Self::Blob)
                .map_err(|_| "blob"),
            _ => Err("cell_type"),
        }
    }
    fn update(&self, h: &mut Sha256) {
        fn add(h: &mut Sha256, tag: u8, bytes: &[u8]) {
            h.update([tag]);
            h.update((bytes.len() as u64).to_be_bytes());
            h.update(bytes);
        }
        match self {
            Self::Null => add(h, 0, &[]),
            Self::Int(v) => add(h, 1, &v.to_be_bytes()),
            Self::Real(v) => add(h, 2, &v.to_be_bytes()),
            Self::Text(v) => add(h, 3, v.as_bytes()),
            Self::Blob(v) => add(h, 4, v),
        }
    }
}
fn expression(t: &Table, col: &str, source: bool) -> String {
    if source {
        if let Some(v) = t.defaults.get(col) {
            return v.clone().unwrap_or("NULL".into());
        }
        match (t.name.as_str(), col) {
            ("users", "totp_pending_secret_ref") => return "NULL".into(),
            ("site_smtp_settings" | "contact_form_sheet_configs", "enabled") => return "0".into(),
            _ => {}
        }
    }
    format!("[{col}]")
}
fn select(t: &Table, source: bool, inserting: bool) -> String {
    let cols = t
        .columns
        .iter()
        .map(|c| {
            let v = if t.name == "installed_packages"
                && matches!(c.as_str(), "content_digest" | "file_digests_json")
                && !inserting
            {
                format!(
                    "CASE WHEN kind='theme' AND source_origin='folder' THEN NULL ELSE [{c}] END"
                )
            } else {
                expression(t, c, source)
            };
            format!("typeof({v}),{v}")
        })
        .collect::<Vec<_>>()
        .join(",");
    let filter = if t.rule == Disposition::Registrations {
        "WHERE owner_kind!='core'"
    } else {
        ""
    };
    let keys = if t.keys.is_empty() {
        &t.columns
    } else {
        &t.keys
    };
    let order = keys
        .iter()
        .map(|c| format!("[{c}]"))
        .collect::<Vec<_>>()
        .join(",");
    format!("SELECT {cols} FROM [{}] {filter} ORDER BY {order}", t.name)
}
async fn transfer(
    src: &mut SqliteConnection,
    mut dst: Option<&mut SqliteConnection>,
    t: &Table,
    source: bool,
) -> Result<Vec<u8>> {
    let mut digest = Sha256::new();
    let names = t
        .columns
        .iter()
        .map(|s| format!("[{s}]"))
        .collect::<Vec<_>>()
        .join(",");
    let placeholders = vec!["?"; t.columns.len()].join(",");
    let insert = format!("INSERT INTO [{}] ({names}) VALUES ({placeholders})", t.name);
    let mut stream = sqlx::query(AssertSqlSafe(select(t, source, dst.is_some()))).fetch(&mut *src);
    while let Some(row) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        let row = row.map_err(|_| "read_row")?;
        let mut query = sqlx::query(AssertSqlSafe(insert.clone()));
        for (i, col) in t.columns.iter().enumerate() {
            let mut value = Value::read(&row, i)?;
            value.update(&mut digest);
            if dst.is_none() {
                continue;
            }
            if t.rule == Disposition::DraftFirst && col == "publication_status" {
                value = Value::Text("draft".into());
            }
            if t.name == "taxonomy_terms" && col == "parent_id" {
                value = Value::Null;
            }
            query = match value {
                Value::Int(v) => query.bind(v),
                Value::Real(v) => query.bind(v),
                Value::Text(v) => query.bind(v),
                Value::Blob(v) => query.bind(v),
                Value::Null => query.bind(Option::<i64>::None),
            };
        }
        if let Some(dest) = dst.as_deref_mut() {
            query.execute(dest).await.map_err(|_| "insert_row")?;
        }
    }
    Ok(digest.finalize().to_vec())
}
pub(super) async fn restore_links(
    src: &mut SqliteConnection,
    dst: &mut SqliteConnection,
) -> Result<()> {
    let mut rows = sqlx::query_as::<_, (i64, i64)>(
        "SELECT id,parent_id FROM taxonomy_terms WHERE parent_id IS NOT NULL",
    )
    .fetch(&mut *src);
    while let Some(row) = poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let (id, parent) = row.map_err(|_| "read_terms")?;
        sqlx::query("UPDATE taxonomy_terms SET parent_id=? WHERE id=?")
            .bind(parent)
            .bind(id)
            .execute(&mut *dst)
            .await
            .map_err(|_| "term_parent")?;
    }
    drop(rows);
    let mut rows = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM content_entries WHERE publication_status='published'",
    )
    .fetch(src);
    while let Some(row) = poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let id = row.map_err(|_| "read_status")?;
        sqlx::query("UPDATE content_entries SET publication_status='published' WHERE id=?")
            .bind(id)
            .execute(&mut *dst)
            .await
            .map_err(|_| "publish_status")?;
    }
    Ok(())
}
pub(super) async fn compare(
    src: &mut SqliteConnection,
    dst: &mut SqliteConnection,
    p: &Profile,
    copy: bool,
) -> Result<()> {
    for t in &p.tables {
        match t.rule {
            Disposition::Derive | Disposition::Sequence => continue,
            Disposition::New | Disposition::Expire => {
                if !t.name.starts_with("theme_media_") {
                    require(
                        number(dst, format!("SELECT count(*) FROM [{}]", t.name)).await? == 0,
                        "unexpected_rows",
                    )?;
                }
                continue;
            }
            _ => {}
        }
        if copy {
            transfer(src, Some(dst), t, true).await?;
        } else {
            require(
                transfer(src, None, t, true).await? == transfer(dst, None, t, false).await?,
                "row_mismatch",
            )?;
        }
    }
    Ok(())
}
pub(super) async fn sequence(
    src: &mut SqliteConnection,
    dst: &mut SqliteConnection,
    p: &Profile,
    copy: bool,
) -> Result<()> {
    for t in &p.tables {
        if matches!(
            t.rule,
            Disposition::New | Disposition::Derive | Disposition::Sequence
        ) {
            continue;
        }
        let seq: Option<i64> = sqlx::query_scalar("SELECT seq FROM sqlite_sequence WHERE name=?")
            .bind(&t.name)
            .fetch_optional(&mut *src)
            .await
            .map_err(|_| "source_sequence")?;
        if let Some(n) = seq {
            require(n >= 0 && n < i64::MAX, "sequence_limit")?;
            if copy {
                sqlx::query("INSERT INTO sqlite_sequence(name,seq) SELECT ?,? WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name=?)").bind(&t.name).bind(n).bind(&t.name).execute(&mut *dst).await.map_err(|_|"sequence_insert")?;
                sqlx::query("UPDATE sqlite_sequence SET seq=max(seq,?) WHERE name=?")
                    .bind(n)
                    .bind(&t.name)
                    .execute(&mut *dst)
                    .await
                    .map_err(|_| "sequence_update")?;
            }
            let after: i64 = sqlx::query_scalar("SELECT seq FROM sqlite_sequence WHERE name=?")
                .bind(&t.name)
                .fetch_one(&mut *dst)
                .await
                .map_err(|_| "sequence_missing")?;
            require(after >= n, "sequence_mismatch")?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_vector() {
        let mut h = Sha256::new();
        for v in [
            Value::Null,
            Value::Text(String::new()),
            Value::Blob(vec![]),
            Value::Int(-1),
            Value::Real(1.0),
        ] {
            v.update(&mut h);
        }
        assert_eq!(
            format!("{:x}", h.finalize()),
            "82bd9d749f8d7cd80f3cd87ffc79d092fbac9bd244d3de7060cace21cb1c2208"
        );
    }
}
