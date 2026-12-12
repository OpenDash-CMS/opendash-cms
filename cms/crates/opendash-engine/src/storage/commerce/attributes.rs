use super::attribute_filters::valid_code;
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};
use opendash_core::commerce::ProductCommerceInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeValue {
    pub code: String,
    pub labels: BTreeMap<String, String>,
    pub color: Option<String>,
    pub image_id: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attribute {
    pub code: String,
    pub labels: BTreeMap<String, String>,
    pub kind: String,
    #[serde(default)]
    pub filterable: bool,
    pub unit: Option<String>,
    #[serde(default)]
    pub position: i64,
    pub expected_version: i64,
    pub values: Vec<AttributeValue>,
}
fn invalid() -> ApiError {
    ApiError::bad_request("Giá trị query không hợp lệ.")
}
fn conflict() -> ApiError {
    ApiError::conflict("Product attribute assignment conflicts with the current variants.")
}
fn stale() -> ApiError {
    ApiError::precondition_failed("Phiên bản giá/biến thể sản phẩm đã thay đổi. Vui lòng tải lại.")
}
fn valid_labels(labels: &BTreeMap<String, String>) -> bool {
    !labels.is_empty()
        && labels.len() <= 64
        && labels.iter().all(|(k, v)| {
            !k.is_empty() && k.len() <= 32 && !v.trim().is_empty() && v.chars().count() <= 128
        })
}
pub async fn list(db: &SqlitePool) -> ApiResult<Value> {
    let rows=sqlx::query("SELECT a.*, (SELECT json_group_array(json_object('code',v.code,'labels',json(v.labels),'color',v.color,'image_id',v.image_id) ORDER BY v.position,v.code) FROM commerce_attribute_values v WHERE v.attr_id=a.id) vals FROM commerce_attributes a ORDER BY a.position,a.code").fetch_all(db).await?;
    let mut items = vec![];
    for row in rows {
        let labels: Value = serde_json::from_str(row.try_get("labels")?)?;
        let vals: Value = serde_json::from_str(row.try_get("vals")?)?;
        items.push(json!({"code":row.get::<String,_>("code"),"kind":row.get::<String,_>("kind"),"version":row.get::<i64,_>("version"),"filterable":row.get::<bool,_>("filterable"),"position":row.get::<i64,_>("position"),"unit":row.get::<Option<String>,_>("unit"),"labels":labels,"values":vals}));
    }
    Ok(json!({"items":items}))
}
pub async fn save(db: &SqlitePool, actor: &SessionContext, input: Attribute) -> ApiResult<Value> {
    if !valid_code(&input.code)
        || !valid_labels(&input.labels)
        || !matches!(input.kind.as_str(), "product" | "variant")
        || input.values.len() > 500
        || input.unit.as_ref().is_some_and(|u| u.len() > 48)
    {
        return Err(invalid());
    }
    let mut seen = BTreeSet::new();
    for v in &input.values {
        if !valid_code(&v.code)
            || !seen.insert(&v.code)
            || !valid_labels(&v.labels)
            || v.color.as_deref().is_some_and(|s| {
                s.len() != 7
                    || !s.starts_with('#')
                    || !s[1..].bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            return Err(invalid());
        }
    }
    let mut tx = crate::storage::entries::begin_entry_write(db, actor).await?;
    if !crate::storage::settings::is_commerce_enabled_in_conn(&mut *tx).await? {
        return Err(ApiError::not_found(
            "commerce_disabled: Tính năng thương mại chưa được bật.",
        ));
    }
    let current: Option<(i64, String, i64)> =
        sqlx::query_as("SELECT id,kind,version FROM commerce_attributes WHERE code=?")
            .bind(&input.code)
            .fetch_optional(&mut *tx)
            .await?;
    let labels = serde_json::to_string(&input.labels)?;
    let id = if let Some((id, kind, ver)) = current {
        if ver != input.expected_version {
            return Err(stale());
        }
        if kind != input.kind {
            return Err(conflict());
        }
        sqlx::query("UPDATE commerce_attributes SET labels=?,unit=?,position=?,filterable=?,version=version+1 WHERE id=?").bind(labels).bind(input.unit).bind(input.position).bind(input.filterable).bind(id).execute(&mut *tx).await?;
        id
    } else {
        if input.expected_version != 0 {
            return Err(stale());
        }
        sqlx::query_scalar("INSERT INTO commerce_attributes(code,kind,labels,unit,position,filterable) VALUES(?,?,?,?,?,?) RETURNING id").bind(&input.code).bind(input.kind).bind(labels).bind(input.unit).bind(input.position).bind(input.filterable).fetch_one(&mut *tx).await?
    };
    for (pos, val) in input.values.iter().enumerate() {
        if let Some(image) = &val.image_id
            && sqlx::query_scalar::<_, i64>("SELECT 1 FROM media_assets WHERE id=?")
                .bind(image)
                .fetch_optional(&mut *tx)
                .await?
                .is_none()
        {
            return Err(invalid());
        }
        sqlx::query("INSERT INTO commerce_attribute_values(attr_id,code,labels,position,color,image_id) VALUES(?,?,?,?,?,?) ON CONFLICT(attr_id,code) DO UPDATE SET labels=excluded.labels,position=excluded.position,color=excluded.color,image_id=excluded.image_id").bind(id).bind(&val.code).bind(serde_json::to_string(&val.labels)?).bind(pos as i64).bind(&val.color).bind(&val.image_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(json!({"code":input.code,"version":input.expected_version+1}))
}
pub(super) async fn assignments(conn: &mut SqliteConnection, eid: i64) -> ApiResult<Value> {
    let mut attrs = BTreeMap::<String, Vec<String>>::new();
    let mut axes = BTreeMap::<String, String>::new();
    let mut variants = BTreeMap::<String, BTreeMap<String, String>>::new();
    for (k,v) in sqlx::query_as::<_,(String,String)>("SELECT a.code,v.code FROM commerce_product_attributes pa JOIN commerce_attributes a ON a.id=pa.attr_id JOIN commerce_attribute_values v ON v.id=pa.value_id WHERE pa.entry_id=? ORDER BY a.code,v.code").bind(eid).fetch_all(&mut *conn).await? {attrs.entry(k).or_default().push(v);}
    for (axis,k) in sqlx::query_as::<_,(i64,String)>("SELECT ax.axis,a.code FROM commerce_attribute_axes ax JOIN commerce_attributes a ON a.id=ax.attr_id WHERE ax.entry_id=?").bind(eid).fetch_all(&mut *conn).await? {axes.insert(axis.to_string(),k);}
    for (sku,k,v) in sqlx::query_as::<_,(String,String,String)>("SELECT cv.sku,a.code,v.code FROM commerce_variant_attributes va JOIN commerce_attributes a ON a.id=va.attr_id JOIN commerce_attribute_values v ON v.id=va.value_id JOIN commerce_variants cv ON cv.id=va.variant_id WHERE cv.entry_id=?").bind(eid).fetch_all(&mut *conn).await? {variants.entry(sku).or_default().insert(k,v);}
    Ok(json!({"attributes":attrs,"axes":axes,"variant_attributes":variants}))
}
pub(super) async fn sync(
    conn: &mut SqliteConnection,
    eid: i64,
    input: &ProductCommerceInput,
) -> ApiResult<()> {
    if let Some(attrs) = &input.attributes {
        sqlx::query("DELETE FROM commerce_product_attributes WHERE entry_id=?")
            .bind(eid)
            .execute(&mut *conn)
            .await?;
        for (code, vals) in attrs {
            if vals.is_empty() || vals.len() > 100 {
                return Err(invalid());
            }
            for v in vals {
                let result=sqlx::query("INSERT OR IGNORE INTO commerce_product_attributes(entry_id,attr_id,value_id) SELECT ?,a.id,av.id FROM commerce_attributes a JOIN commerce_attribute_values av ON av.attr_id=a.id WHERE a.kind='product' AND a.code=? AND av.code=?").bind(eid).bind(code).bind(v).execute(&mut *conn).await?;
                if result.rows_affected() != 1 {
                    return Err(invalid());
                }
            }
        }
    }
    match (&input.axes, &input.variant_attributes) {
        (None, None) => return Ok(()),
        (Some(axes), Some(variants)) => {
            if axes.len() > 3
                || (!axes.is_empty() && variants.len() != input.variants.len())
                || (axes.is_empty() && !variants.is_empty())
            {
                return Err(invalid());
            }
            sqlx::query("DELETE FROM commerce_attribute_axes WHERE entry_id=?")
                .bind(eid)
                .execute(&mut *conn)
                .await?;
            sqlx::query("DELETE FROM commerce_variant_attributes WHERE variant_id IN (SELECT id FROM commerce_variants WHERE entry_id=?)").bind(eid).execute(&mut *conn).await?;
            if axes.is_empty() {
                return Ok(());
            }
            let mut values = BTreeMap::new();
            for (axis, code) in axes {
                let n = match axis.as_str() {
                    "1" => 1,
                    "2" => 2,
                    "3" => 3,
                    _ => return Err(invalid()),
                };
                if n > input.options.len() {
                    return Err(invalid());
                }
                let result=sqlx::query("INSERT OR IGNORE INTO commerce_attribute_axes(entry_id,axis,attr_id) SELECT ?,?,id FROM commerce_attributes WHERE kind='variant' AND code=?").bind(eid).bind(n as i64).bind(code).execute(&mut *conn).await?;
                if result.rows_affected() != 1 {
                    return Err(invalid());
                }
                for v in &input.variants {
                    let sku = v.sku.as_ref().ok_or_else(invalid)?;
                    let labels = [&v.option1, &v.option2, &v.option3];
                    let label = labels[n - 1].as_ref().ok_or_else(invalid)?;
                    let mapping = variants
                        .get(sku)
                        .filter(|m| m.len() == axes.len())
                        .ok_or_else(invalid)?;
                    let value = mapping.get(code).ok_or_else(invalid)?;
                    if values
                        .insert((n, label), value)
                        .is_some_and(|prev| prev != value)
                    {
                        return Err(conflict());
                    }
                    let result=sqlx::query("INSERT INTO commerce_variant_attributes(variant_id,attr_id,value_id) SELECT cv.id,a.id,av.id FROM commerce_variants cv JOIN commerce_attributes a ON a.code=? JOIN commerce_attribute_values av ON av.attr_id=a.id AND av.code=? WHERE cv.entry_id=? AND cv.sku=?").bind(code).bind(value).bind(eid).bind(sku).execute(&mut *conn).await?;
                    if result.rows_affected() != 1 {
                        return Err(invalid());
                    }
                }
            }
        }
        _ => return Err(invalid()),
    }
    Ok(())
}
