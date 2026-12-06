//! SQL QueryBuilder bindings for authorized custom field filters and ORDER BY clauses.

use std::collections::BTreeMap;

use opendash_core::field_schema::FieldType;
use sqlx::{QueryBuilder, Sqlite};

use super::field_filters::{
    FieldFilterClause, FieldFilterOp, ScalarFilterVal, SortSpec, is_numeric_field,
};

fn json_path(key: &str) -> String {
    format!("$.\"{key}\"")
}

pub(super) fn push_field_filter_clause(
    qb: &mut QueryBuilder<Sqlite>,
    clause: &FieldFilterClause,
    ft: FieldType,
) {
    let path = json_path(&clause.key);
    match &clause.op {
        FieldFilterOp::Exists(true) => {
            qb.push(" AND json_type(e.values_json, ");
            qb.push_bind(path);
            qb.push(") IS NOT NULL");
        }
        FieldFilterOp::Exists(false) => {
            qb.push(" AND json_type(e.values_json, ");
            qb.push_bind(path);
            qb.push(") IS NULL");
        }
        FieldFilterOp::Eq(val) => push_eq_ne(qb, path, ft, val, true),
        FieldFilterOp::Ne(val) => push_eq_ne(qb, path, ft, val, false),
        FieldFilterOp::Lt(val) => push_ord(qb, path, ft, val, "<"),
        FieldFilterOp::Lte(val) => push_ord(qb, path, ft, val, "<="),
        FieldFilterOp::Gt(val) => push_ord(qb, path, ft, val, ">"),
        FieldFilterOp::Gte(val) => push_ord(qb, path, ft, val, ">="),
        FieldFilterOp::Contains(raw) => {
            let pat = super::queries::escape_like_pattern(raw);
            qb.push(" AND json_type(e.values_json, ");
            qb.push_bind(path.clone());
            qb.push(") = 'text' AND CAST(json_extract(e.values_json, ");
            qb.push_bind(path);
            qb.push(") AS TEXT) LIKE ");
            qb.push_bind(pat);
            qb.push(" ESCAPE '\\'");
        }
        FieldFilterOp::StartsWith(raw) => {
            let pat = super::queries::escape_like_prefix_pattern(raw);
            qb.push(" AND json_type(e.values_json, ");
            qb.push_bind(path.clone());
            qb.push(") = 'text' AND CAST(json_extract(e.values_json, ");
            qb.push_bind(path);
            qb.push(") AS TEXT) LIKE ");
            qb.push_bind(pat);
            qb.push(" ESCAPE '\\'");
        }
        FieldFilterOp::In(vals) => {
            if vals.is_empty() {
                qb.push(" AND 1 = 0");
                return;
            }
            push_in_list(qb, path, ft, vals, false);
        }
        FieldFilterOp::NotIn(vals) => {
            if vals.is_empty() {
                return;
            }
            push_in_list(qb, path, ft, vals, true);
        }
    }
}

fn push_eq_ne(
    qb: &mut QueryBuilder<Sqlite>,
    path: String,
    ft: FieldType,
    val: &ScalarFilterVal,
    is_eq: bool,
) {
    if is_numeric_field(ft)
        && let ScalarFilterVal::Num(n) = val
    {
        qb.push(" AND (json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") IN ('integer', 'real') AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(if is_eq {
            ") AS REAL) = "
        } else {
            ") AS REAL) != "
        });
        qb.push_bind(*n);
        qb.push(")");
        return;
    }
    if ft == FieldType::Boolean
        && let ScalarFilterVal::Bool(b) = val
    {
        let expected = i64::from(if is_eq { *b } else { !*b });
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") IN ('true', 'false') AND json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(") = ");
        qb.push_bind(expected);
        return;
    }
    if let ScalarFilterVal::Str(s) = val {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") = 'text' AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(if is_eq {
            ") AS TEXT) = "
        } else {
            ") AS TEXT) != "
        });
        qb.push_bind(s.clone());
    }
}

fn push_ord(
    qb: &mut QueryBuilder<Sqlite>,
    path: String,
    ft: FieldType,
    val: &ScalarFilterVal,
    op_sql: &str,
) {
    if is_numeric_field(ft)
        && let ScalarFilterVal::Num(n) = val
    {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") IN ('integer', 'real') AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(") AS REAL) ");
        qb.push(op_sql);
        qb.push(" ");
        qb.push_bind(*n);
    } else if let ScalarFilterVal::Str(s) = val {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") = 'text' AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(") AS TEXT) ");
        qb.push(op_sql);
        qb.push(" ");
        qb.push_bind(s.clone());
    }
}

fn push_in_list(
    qb: &mut QueryBuilder<Sqlite>,
    path: String,
    ft: FieldType,
    vals: &[ScalarFilterVal],
    negated: bool,
) {
    if is_numeric_field(ft) {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") IN ('integer', 'real') AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(if negated {
            ") AS REAL) NOT IN ("
        } else {
            ") AS REAL) IN ("
        });
        let mut sep = qb.separated(", ");
        for v in vals {
            if let ScalarFilterVal::Num(n) = v {
                sep.push_bind(*n);
            }
        }
        sep.push_unseparated(")");
    } else if ft == FieldType::Boolean {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") IN ('true', 'false') AND json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(if negated { ") NOT IN (" } else { ") IN (" });
        let mut sep = qb.separated(", ");
        for v in vals {
            if let ScalarFilterVal::Bool(b) = v {
                sep.push_bind(i64::from(*b));
            }
        }
        sep.push_unseparated(")");
    } else {
        qb.push(" AND json_type(e.values_json, ");
        qb.push_bind(path.clone());
        qb.push(") = 'text' AND CAST(json_extract(e.values_json, ");
        qb.push_bind(path);
        qb.push(if negated {
            ") AS TEXT) NOT IN ("
        } else {
            ") AS TEXT) IN ("
        });
        let mut sep = qb.separated(", ");
        for v in vals {
            if let ScalarFilterVal::Str(s) = v {
                sep.push_bind(s.clone());
            }
        }
        sep.push_unseparated(")");
    }
}

pub(super) fn push_order_by_clause(
    qb: &mut QueryBuilder<Sqlite>,
    sort: &SortSpec,
    allowed_fields: &BTreeMap<String, FieldType>,
) {
    qb.push(" ORDER BY ");
    match sort {
        SortSpec::PublishedAtDesc => {
            qb.push("COALESCE(e.published_at, e.updated_at) DESC, e.id DESC");
        }
        SortSpec::IdDesc => {
            qb.push("e.id DESC");
        }
        SortSpec::IdAsc => {
            qb.push("e.id ASC");
        }
        SortSpec::MenuOrderAsc => {
            qb.push("e.menu_order ASC, e.id ASC");
        }
        SortSpec::TitleAsc => {
            qb.push("e.title ASC, e.id ASC");
        }
        SortSpec::TitleDesc => {
            qb.push("e.title DESC, e.id DESC");
        }
        SortSpec::Random => {
            qb.push("RANDOM()");
        }
        SortSpec::Field { key, desc } => {
            let ft = allowed_fields.get(key).copied().unwrap_or(FieldType::Text);
            let path = json_path(key);
            if is_numeric_field(ft) {
                qb.push("CASE WHEN json_type(e.values_json, ");
                qb.push_bind(path.clone());
                qb.push(") IN ('integer', 'real') THEN 0 ELSE 1 END ASC, CAST(json_extract(e.values_json, ");
                qb.push_bind(path);
                qb.push(if *desc {
                    ") AS REAL) DESC, e.id DESC"
                } else {
                    ") AS REAL) ASC, e.id DESC"
                });
            } else {
                qb.push("CASE WHEN json_extract(e.values_json, ");
                qb.push_bind(path.clone());
                qb.push(") IS NULL THEN 1 ELSE 0 END ASC, json_extract(e.values_json, ");
                qb.push_bind(path);
                qb.push(if *desc {
                    ") DESC, e.id DESC"
                } else {
                    ") ASC, e.id DESC"
                });
            }
        }
    }
}
