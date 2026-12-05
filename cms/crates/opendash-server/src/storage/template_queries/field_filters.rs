//! Fail-closed field ACL authorization and SQL QueryBuilder helpers for `od_query` / `od_query_page`.

use std::collections::{BTreeMap, BTreeSet};

use minijinja::{Value, value::ValueKind};
use opendash_core::{
    content::{EffectiveFieldStatus, FieldRole, is_restricted_to_admin_only},
    field_schema::{FieldType, PublicExposure},
    id::valid_snake_key,
    registry::{DeclarationState, ProviderStatus},
};
use sqlx::SqliteConnection;

use super::args::mj_err;

pub(super) const MAX_WHERE_CLAUSES: usize = 8;
pub(super) const MAX_IN_ITEMS: usize = 64;
pub(super) const MAX_ID_LIST_ITEMS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SortSpec {
    PublishedAtDesc,
    IdDesc,
    IdAsc,
    MenuOrderAsc,
    TitleAsc,
    TitleDesc,
    Random,
    Field { key: String, desc: bool },
}

impl SortSpec {
    pub fn is_random(&self) -> bool {
        matches!(self, Self::Random)
    }

    pub fn cache_tag(&self) -> String {
        match self {
            Self::PublishedAtDesc => "published_at_desc".to_owned(),
            Self::IdDesc => "id_desc".to_owned(),
            Self::IdAsc => "id_asc".to_owned(),
            Self::MenuOrderAsc => "menu_order_asc".to_owned(),
            Self::TitleAsc => "title_asc".to_owned(),
            Self::TitleDesc => "title_desc".to_owned(),
            Self::Random => "random".to_owned(),
            Self::Field { key, desc } => {
                format!("field:{key}:{}", if *desc { "desc" } else { "asc" })
            }
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum ScalarFilterVal {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
}

impl ScalarFilterVal {
    pub fn cache_tag(&self) -> String {
        match self {
            Self::Str(s) => format!("s:{s}"),
            Self::Num(n) => format!("n:{n}"),
            Self::Bool(b) => format!("b:{b}"),
            Self::Null => "null".to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum FieldFilterOp {
    Eq(ScalarFilterVal),
    Ne(ScalarFilterVal),
    Lt(ScalarFilterVal),
    Lte(ScalarFilterVal),
    Gt(ScalarFilterVal),
    Gte(ScalarFilterVal),
    In(Vec<ScalarFilterVal>),
    NotIn(Vec<ScalarFilterVal>),
    Contains(String),
    StartsWith(String),
    Exists(bool),
}

#[derive(Debug, Clone)]
pub(super) struct FieldFilterClause {
    pub key: String,
    pub op: FieldFilterOp,
}

impl FieldFilterClause {
    pub fn cache_tag(&self) -> String {
        match &self.op {
            FieldFilterOp::Eq(v) => format!("{}=eq({})", self.key, v.cache_tag()),
            FieldFilterOp::Ne(v) => format!("{}=ne({})", self.key, v.cache_tag()),
            FieldFilterOp::Lt(v) => format!("{}=lt({})", self.key, v.cache_tag()),
            FieldFilterOp::Lte(v) => format!("{}=lte({})", self.key, v.cache_tag()),
            FieldFilterOp::Gt(v) => format!("{}=gt({})", self.key, v.cache_tag()),
            FieldFilterOp::Gte(v) => format!("{}=gte({})", self.key, v.cache_tag()),
            FieldFilterOp::In(vs) => {
                let joined = vs
                    .iter()
                    .map(ScalarFilterVal::cache_tag)
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{}=in([{joined}])", self.key)
            }
            FieldFilterOp::NotIn(vs) => {
                let joined = vs
                    .iter()
                    .map(ScalarFilterVal::cache_tag)
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{}=not_in([{joined}])", self.key)
            }
            FieldFilterOp::Contains(s) => format!("{}=contains({s})", self.key),
            FieldFilterOp::StartsWith(s) => format!("{}=starts_with({s})", self.key),
            FieldFilterOp::Exists(b) => format!("{}=exists({b})", self.key),
        }
    }
}

pub(super) fn parse_sort_spec(raw: &str) -> Result<SortSpec, minijinja::Error> {
    match raw {
        "published_at_desc" => Ok(SortSpec::PublishedAtDesc),
        "id_desc" => Ok(SortSpec::IdDesc),
        "id_asc" => Ok(SortSpec::IdAsc),
        "menu_order_asc" => Ok(SortSpec::MenuOrderAsc),
        "title_asc" => Ok(SortSpec::TitleAsc),
        "title_desc" => Ok(SortSpec::TitleDesc),
        "random" => Ok(SortSpec::Random),
        other => {
            let Some(rest) = other.strip_prefix("field:") else {
                return Err(mj_err(format!("od_query: unsupported sort '{raw}'.")));
            };
            let (key, desc) = match rest.rsplit_once(':') {
                Some((k, "asc")) => (k, false),
                Some((k, "desc")) => (k, true),
                Some(_) => return Err(mj_err(format!("od_query: unsupported sort '{raw}'."))),
                None => (rest, false),
            };
            if !valid_snake_key(key) {
                return Err(mj_err(format!(
                    "od_query: invalid custom sort field '{key}'."
                )));
            }
            Ok(SortSpec::Field {
                key: key.to_owned(),
                desc,
            })
        }
    }
}

pub(super) fn parse_id_list(
    val: Option<&Value>,
    arg_name: &str,
) -> Result<Option<Vec<i64>>, minijinja::Error> {
    let Some(val) = val.filter(|v| !v.is_undefined() && !v.is_none()) else {
        return Ok(None);
    };
    if val.kind() != ValueKind::Seq {
        return Err(mj_err(format!(
            "od_query: '{arg_name}' must be an array of integer IDs."
        )));
    }
    let iter = val
        .try_iter()
        .map_err(|_| mj_err(format!("od_query: '{arg_name}' must be iterable.")))?;
    let mut ids = Vec::new();
    for item in iter {
        if ids.len() >= MAX_ID_LIST_ITEMS {
            return Err(mj_err(format!(
                "od_query: '{arg_name}' exceeds maximum of {MAX_ID_LIST_ITEMS} IDs."
            )));
        }
        let id = item
            .as_i64()
            .ok_or_else(|| mj_err(format!("od_query: '{arg_name}' items must be integers.")))?;
        ids.push(id);
    }
    Ok(Some(ids))
}

fn parse_scalar_val(val: &Value, context: &str) -> Result<ScalarFilterVal, minijinja::Error> {
    if val.is_none() || val.is_undefined() {
        return Ok(ScalarFilterVal::Null);
    }
    match val.kind() {
        ValueKind::Bool => Ok(ScalarFilterVal::Bool(val.is_true())),
        ValueKind::Number => {
            if let Some(i) = val.as_i64() {
                Ok(ScalarFilterVal::Num(i as f64))
            } else {
                let num = val
                    .to_string()
                    .parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite())
                    .ok_or_else(|| mj_err(format!("od_query: invalid float in {context}.")))?;
                Ok(ScalarFilterVal::Num(num))
            }
        }
        ValueKind::String => Ok(ScalarFilterVal::Str(
            val.as_str().unwrap_or_default().to_owned(),
        )),
        _ => Err(mj_err(format!(
            "od_query: filter value for '{context}' must be a scalar."
        ))),
    }
}

fn parse_scalar_list(val: &Value, context: &str) -> Result<Vec<ScalarFilterVal>, minijinja::Error> {
    if val.kind() != ValueKind::Seq {
        return Err(mj_err(format!(
            "od_query: '{context}' value must be an array."
        )));
    }
    let iter = val.try_iter()?;
    let mut out = Vec::new();
    for item in iter {
        if out.len() >= MAX_IN_ITEMS {
            return Err(mj_err(format!(
                "od_query: '{context}' array exceeds max {MAX_IN_ITEMS} items."
            )));
        }
        out.push(parse_scalar_val(&item, context)?);
    }
    Ok(out)
}

pub(super) fn parse_where_clauses(
    val: Option<&Value>,
) -> Result<Vec<FieldFilterClause>, minijinja::Error> {
    let Some(val) = val.filter(|v| !v.is_undefined() && !v.is_none()) else {
        return Ok(Vec::new());
    };
    if val.kind() != ValueKind::Map {
        return Err(mj_err(
            "od_query: 'where' must be a mapping of field rules.",
        ));
    }
    let mut clauses = Vec::new();
    for key_val in val.try_iter()? {
        let field_key = key_val
            .as_str()
            .ok_or_else(|| mj_err("od_query: 'where' keys must be strings."))?;
        if !valid_snake_key(field_key) {
            return Err(mj_err(format!(
                "od_query: invalid field key '{field_key}' in 'where'."
            )));
        }
        let rule = val.get_item(&key_val)?;
        if rule.kind() == ValueKind::Map {
            for op_key_val in rule.try_iter()? {
                if clauses.len() >= MAX_WHERE_CLAUSES {
                    return Err(mj_err(
                        "od_query: 'where' exceeds maximum of 8 filter clauses.",
                    ));
                }
                let op_name = op_key_val
                    .as_str()
                    .ok_or_else(|| mj_err("od_query: operator key must be a string."))?;
                let op_val = rule.get_item(&op_key_val)?;
                let op = match op_name {
                    "eq" => FieldFilterOp::Eq(parse_scalar_val(&op_val, field_key)?),
                    "ne" => FieldFilterOp::Ne(parse_scalar_val(&op_val, field_key)?),
                    "lt" => FieldFilterOp::Lt(parse_scalar_val(&op_val, field_key)?),
                    "lte" => FieldFilterOp::Lte(parse_scalar_val(&op_val, field_key)?),
                    "gt" => FieldFilterOp::Gt(parse_scalar_val(&op_val, field_key)?),
                    "gte" => FieldFilterOp::Gte(parse_scalar_val(&op_val, field_key)?),
                    "in" => FieldFilterOp::In(parse_scalar_list(&op_val, field_key)?),
                    "not_in" => FieldFilterOp::NotIn(parse_scalar_list(&op_val, field_key)?),
                    "contains" => {
                        let s = op_val
                            .as_str()
                            .ok_or_else(|| mj_err("od_query: 'contains' requires a string."))?;
                        FieldFilterOp::Contains(s.to_owned())
                    }
                    "starts_with" => {
                        let s = op_val
                            .as_str()
                            .ok_or_else(|| mj_err("od_query: 'starts_with' requires a string."))?;
                        FieldFilterOp::StartsWith(s.to_owned())
                    }
                    "exists" => {
                        if op_val.kind() != ValueKind::Bool {
                            return Err(mj_err("od_query: 'exists' requires a boolean."));
                        }
                        FieldFilterOp::Exists(op_val.is_true())
                    }
                    _ => {
                        return Err(mj_err(format!(
                            "od_query: unsupported filter operator '{op_name}'."
                        )));
                    }
                };
                clauses.push(FieldFilterClause {
                    key: field_key.to_owned(),
                    op,
                });
            }
        } else {
            if clauses.len() >= MAX_WHERE_CLAUSES {
                return Err(mj_err(
                    "od_query: 'where' exceeds maximum of 8 filter clauses.",
                ));
            }
            clauses.push(FieldFilterClause {
                key: field_key.to_owned(),
                op: FieldFilterOp::Eq(parse_scalar_val(&rule, field_key)?),
            });
        }
    }
    Ok(clauses)
}

pub(super) fn is_numeric_field(ft: FieldType) -> bool {
    matches!(ft, FieldType::Number | FieldType::Range)
}

fn is_string_like_field(ft: FieldType) -> bool {
    matches!(
        ft,
        FieldType::Text
            | FieldType::Textarea
            | FieldType::Email
            | FieldType::Url
            | FieldType::Select
            | FieldType::RadioButtons
            | FieldType::Color
            | FieldType::Icon
            | FieldType::Date
            | FieldType::Datetime
            | FieldType::Time
    )
}

pub(super) async fn authorize_query_fields(
    conn: &mut SqliteConnection,
    type_key: &str,
    has_explicit_type: bool,
    is_preview: bool,
    clauses: &[FieldFilterClause],
    sort: &SortSpec,
) -> Result<BTreeMap<String, FieldType>, String> {
    let sort_key = match sort {
        SortSpec::Field { key, .. } => Some(key.as_str()),
        _ => None,
    };
    if clauses.is_empty() && sort_key.is_none() {
        return Ok(BTreeMap::new());
    }
    if !has_explicit_type {
        return Err(
            "od_query: explicit 'type' is required when filtering or sorting by custom fields."
                .to_owned(),
        );
    }
    let Some(effective) =
        crate::storage::content::load_effective_content_schema_in_tx(&mut *conn, type_key)
            .await
            .map_err(|e| e.1.into_owned())?
    else {
        return Err(format!(
            "od_query: content type '{type_key}' does not exist."
        ));
    };
    if !is_preview
        && (effective.base.status != ProviderStatus::Active
            || effective.base.declaration_state != DeclarationState::Declared
            || !effective.base.descriptor.settings.public)
    {
        return Err(format!(
            "od_query: content type '{type_key}' is not active/declared/public."
        ));
    }

    let active_public_groups: BTreeSet<&str> = effective
        .attached_groups
        .iter()
        .filter(|grp| grp.is_runtime_active() && !is_restricted_to_admin_only(&grp.location))
        .map(|grp| grp.group_id.as_str())
        .collect();

    let mut allowed = BTreeMap::new();
    let check_field = |key: &str| -> Result<FieldType, String> {
        if !valid_snake_key(key) {
            return Err(format!("od_query: invalid field key '{key}'."));
        }
        let Some(fe) = effective.effective_fields.get(key) else {
            return Err(format!(
                "od_query: unknown field '{key}' on content type '{type_key}'."
            ));
        };
        let acl = fe.definition.effective_acl();
        if !(fe.source_id.starts_with("base:")
            || active_public_groups.contains(fe.source_id.as_str()))
            || fe.definition.is_ui_only()
            || fe.effective_status != EffectiveFieldStatus::Active
            || fe.definition.field_type == FieldType::Secret
            || acl.2 != PublicExposure::Public
            || acl.0 > FieldRole::Editor
        {
            return Err(format!(
                "od_query: field '{key}' is not an active public field on content type '{type_key}'."
            ));
        }
        Ok(fe.definition.field_type)
    };

    for clause in clauses {
        let ft = check_field(&clause.key)?;
        validate_op_for_field_type(&clause.key, ft, &clause.op)?;
        allowed.insert(clause.key.clone(), ft);
    }
    if let Some(sk) = sort_key {
        let ft = check_field(sk)?;
        if !is_numeric_field(ft) && !is_string_like_field(ft) && ft != FieldType::Boolean {
            return Err(format!(
                "od_query: field '{sk}' of type '{}' is not sortable.",
                ft.as_str()
            ));
        }
        allowed.insert(sk.to_owned(), ft);
    }
    Ok(allowed)
}

fn validate_op_for_field_type(key: &str, ft: FieldType, op: &FieldFilterOp) -> Result<(), String> {
    if matches!(op, FieldFilterOp::Exists(_)) {
        return Ok(());
    }
    if !is_numeric_field(ft) && !is_string_like_field(ft) && ft != FieldType::Boolean {
        return Err(format!(
            "od_query: field '{key}' of type '{}' does not support value filtering.",
            ft.as_str()
        ));
    }
    match op {
        FieldFilterOp::Eq(v) | FieldFilterOp::Ne(v) => validate_scalar_for_field(key, ft, v),
        FieldFilterOp::Lt(v)
        | FieldFilterOp::Lte(v)
        | FieldFilterOp::Gt(v)
        | FieldFilterOp::Gte(v) => {
            if is_numeric_field(ft) {
                match v {
                    ScalarFilterVal::Num(_) => Ok(()),
                    _ => Err(format!(
                        "od_query: numeric filter on '{key}' requires a number."
                    )),
                }
            } else if is_string_like_field(ft) {
                match v {
                    ScalarFilterVal::Str(_) => Ok(()),
                    _ => Err(format!(
                        "od_query: range filter on '{key}' requires a string."
                    )),
                }
            } else {
                Err(format!(
                    "od_query: range filter unsupported on boolean field '{key}'."
                ))
            }
        }
        FieldFilterOp::In(vs) | FieldFilterOp::NotIn(vs) => {
            for v in vs {
                validate_scalar_for_field(key, ft, v)?;
            }
            Ok(())
        }
        FieldFilterOp::Contains(_) | FieldFilterOp::StartsWith(_) => {
            if is_string_like_field(ft) {
                Ok(())
            } else {
                Err(format!(
                    "od_query: string match on '{key}' requires a text/string field."
                ))
            }
        }
        FieldFilterOp::Exists(_) => Ok(()),
    }
}

fn validate_scalar_for_field(
    key: &str,
    ft: FieldType,
    val: &ScalarFilterVal,
) -> Result<(), String> {
    if matches!(val, ScalarFilterVal::Null) {
        return Err(format!(
            "od_query: null value unsupported on '{key}'; use exists: false."
        ));
    }
    if is_numeric_field(ft) {
        if !matches!(val, ScalarFilterVal::Num(_)) {
            return Err(format!("od_query: field '{key}' expects a number filter."));
        }
    } else if ft == FieldType::Boolean {
        if !matches!(val, ScalarFilterVal::Bool(_)) {
            return Err(format!("od_query: field '{key}' expects a boolean filter."));
        }
    } else if !matches!(val, ScalarFilterVal::Str(_)) {
        return Err(format!("od_query: field '{key}' expects a string filter."));
    }
    Ok(())
}
