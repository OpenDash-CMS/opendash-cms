use minijinja::{
    Value,
    value::{Kwargs, ValueKind, from_args},
};

use super::{
    field_filters::{parse_id_list, parse_sort_spec, parse_where_clauses},
    queries::{EntryLookupSpec, QueryEntriesSpec, QueryPageSpec, TermsQuerySpec},
};

pub(super) fn mj_err(msg: impl Into<String>) -> minijinja::Error {
    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg.into())
}

fn map_str(map: Option<&Value>, key: &str) -> Option<String> {
    map?.get_attr(key)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
}

fn map_i64(map: Option<&Value>, key: &str) -> Option<i64> {
    map?.get_attr(key).ok().and_then(|v| v.as_i64())
}

fn map_bool(map: Option<&Value>, key: &str) -> Option<bool> {
    map?.get_attr(key).ok().and_then(|v| {
        if v.is_undefined() || v.is_none() {
            None
        } else {
            Some(v.is_true())
        }
    })
}

fn map_val(map: Option<&Value>, key: &str) -> Option<Value> {
    map?.get_attr(key)
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_none())
}

pub(super) fn parse_query_entries_spec(
    raw: &[Value],
    default_locale: &str,
) -> Result<QueryEntriesSpec, minijinja::Error> {
    parse_query_entries_inner(raw, default_locale, false).map(|(q, _, _)| q)
}

pub(super) fn parse_query_page_spec(
    raw: &[Value],
    default_locale: &str,
) -> Result<QueryPageSpec, minijinja::Error> {
    let (mut query, page, per_page) = parse_query_entries_inner(raw, default_locale, true)?;
    query.limit = per_page;
    query.offset = page.saturating_sub(1).saturating_mul(per_page);
    Ok(QueryPageSpec {
        query,
        page,
        per_page,
    })
}

fn parse_query_entries_inner(
    raw: &[Value],
    default_locale: &str,
    allow_pagination: bool,
) -> Result<(QueryEntriesSpec, i64, i64), minijinja::Error> {
    let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
    let pos_map = (pos.len() == 1)
        .then(|| &pos[0])
        .filter(|v| v.kind() == ValueKind::Map);
    let pos_type = if pos.len() == 1 && pos_map.is_none() {
        Some(
            pos[0]
                .as_str()
                .ok_or_else(|| {
                    mj_err("od_query: first argument must be a content type key or options map.")
                })?
                .to_owned(),
        )
    } else if pos.len() > 1 {
        return Err(mj_err("od_query: accepts at most 1 positional argument."));
    } else {
        None
    };

    let kw_type = kwargs.get::<Option<String>>("type")?;
    let kw_limit = kwargs.get::<Option<i64>>("limit")?;
    let limit = kw_limit
        .or_else(|| map_i64(pos_map, "limit"))
        .unwrap_or(10)
        .clamp(1, 200);
    let offset = if allow_pagination {
        0
    } else {
        kwargs
            .get::<Option<i64>>("offset")?
            .or_else(|| map_i64(pos_map, "offset"))
            .unwrap_or(0)
            .max(0)
    };
    let page = if allow_pagination {
        kwargs
            .get::<Option<i64>>("page")?
            .or_else(|| map_i64(pos_map, "page"))
            .unwrap_or(1)
            .max(1)
    } else {
        1
    };
    let per_page = if allow_pagination {
        kwargs
            .get::<Option<i64>>("per_page")?
            .or_else(|| map_i64(pos_map, "per_page"))
            .or(kw_limit)
            .or_else(|| map_i64(pos_map, "limit"))
            .unwrap_or(10)
            .clamp(1, 200)
    } else {
        limit
    };
    let kw_sort = kwargs.get::<Option<String>>("sort")?;
    let kw_order = kwargs.get::<Option<String>>("order")?;
    let sort_raw = kw_sort
        .or(kw_order)
        .or_else(|| map_str(pos_map, "sort"))
        .or_else(|| map_str(pos_map, "order"))
        .unwrap_or_else(|| "published_at_desc".to_owned());
    let sort = parse_sort_spec(&sort_raw)?;
    let taxonomy = kwargs
        .get::<Option<String>>("taxonomy")?
        .or_else(|| map_str(pos_map, "taxonomy"));
    let term = kwargs
        .get::<Option<Value>>("term")?
        .or_else(|| map_val(pos_map, "term"));
    let search = kwargs
        .get::<Option<String>>("search")?
        .or_else(|| map_str(pos_map, "search"));
    let exclude_id = kwargs
        .get::<Option<i64>>("exclude_id")?
        .or_else(|| map_i64(pos_map, "exclude_id"));
    let include_ids_val = kwargs
        .get::<Option<Value>>("include_ids")?
        .or_else(|| map_val(pos_map, "include_ids"));
    let include_ids = parse_id_list(include_ids_val.as_ref(), "include_ids")?;
    let exclude_ids_val = kwargs
        .get::<Option<Value>>("exclude_ids")?
        .or_else(|| map_val(pos_map, "exclude_ids"));
    let mut exclude_ids =
        parse_id_list(exclude_ids_val.as_ref(), "exclude_ids")?.unwrap_or_default();
    if let Some(id) = exclude_id
        && !exclude_ids.contains(&id)
    {
        exclude_ids.push(id);
    }
    let where_val = kwargs
        .get::<Option<Value>>("where")?
        .or_else(|| map_val(pos_map, "where"));
    let filters_val = kwargs
        .get::<Option<Value>>("field_filters")?
        .or_else(|| map_val(pos_map, "field_filters"));
    if where_val
        .as_ref()
        .is_some_and(|v| !v.is_none() && !v.is_undefined())
        && filters_val
            .as_ref()
            .is_some_and(|v| !v.is_none() && !v.is_undefined())
    {
        return Err(mj_err(
            "od_query: specify either 'where' or 'field_filters', not both.",
        ));
    }
    let field_filters = parse_where_clauses(where_val.as_ref().or(filters_val.as_ref()))?;
    let locale = kwargs
        .get::<Option<String>>("locale")?
        .or_else(|| map_str(pos_map, "locale"))
        .unwrap_or_else(|| default_locale.to_owned());
    let status = kwargs
        .get::<Option<String>>("status")?
        .or_else(|| map_str(pos_map, "status"))
        .unwrap_or_else(|| "published".to_owned());
    let include_body = kwargs
        .get::<Option<bool>>("include_body")?
        .or_else(|| map_bool(pos_map, "include_body"))
        .unwrap_or(false);
    kwargs.assert_all_used()?;

    let explicit_type = kw_type.or(pos_type).or_else(|| map_str(pos_map, "type"));
    let has_explicit_type = explicit_type.is_some();
    let type_key = explicit_type.unwrap_or_else(|| "post".to_owned());
    let (term_id, term_slug) = match term.as_ref() {
        Some(v) if !v.is_undefined() && !v.is_none() => {
            if let Some(id) = v.as_i64() {
                (Some(id), None)
            } else if let Some(s) = v.as_str() {
                (None, Some(s.to_owned()))
            } else {
                return Err(mj_err("od_query: term must be a slug string or term ID."));
            }
        }
        _ => (None, None),
    };
    Ok((
        QueryEntriesSpec {
            type_key,
            has_explicit_type,
            limit,
            offset,
            sort,
            taxonomy,
            term_slug,
            term_id,
            search,
            include_ids,
            exclude_ids,
            field_filters,
            locale,
            status,
            include_body,
        },
        page,
        per_page,
    ))
}

pub(super) fn parse_entry_lookup_spec(
    raw: &[Value],
    default_locale: &str,
) -> Result<EntryLookupSpec, minijinja::Error> {
    let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
    let pos_map = (pos.len() == 1)
        .then(|| &pos[0])
        .filter(|v| v.kind() == ValueKind::Map);
    let mut type_key = kwargs
        .get::<Option<String>>("type")?
        .or_else(|| map_str(pos_map, "type"));
    let mut slug = kwargs
        .get::<Option<String>>("slug")?
        .or_else(|| map_str(pos_map, "slug"));
    let mut id = kwargs
        .get::<Option<i64>>("id")?
        .or_else(|| map_i64(pos_map, "id"));
    let locale = kwargs
        .get::<Option<String>>("locale")?
        .or_else(|| map_str(pos_map, "locale"))
        .unwrap_or_else(|| default_locale.to_owned());
    let status = kwargs
        .get::<Option<String>>("status")?
        .or_else(|| map_str(pos_map, "status"))
        .unwrap_or_else(|| "published".to_owned());
    let include_body = kwargs
        .get::<Option<bool>>("include_body")?
        .or_else(|| map_bool(pos_map, "include_body"))
        .unwrap_or(true);
    kwargs.assert_all_used()?;

    if pos_map.is_none() {
        match pos.len() {
            0 => {}
            1 => {
                if let Some(pos_id) = pos[0].as_i64() {
                    id.get_or_insert(pos_id);
                } else if let Some(s) = pos[0].as_str() {
                    slug.get_or_insert_with(|| s.to_owned());
                } else {
                    return Err(mj_err(
                        "od_entry: expected ID, slug, or (type, slug_or_id).",
                    ));
                }
            }
            2 => {
                let t = pos[0]
                    .as_str()
                    .ok_or_else(|| mj_err("od_entry: first argument must be content type key."))?;
                type_key.get_or_insert_with(|| t.to_owned());
                if let Some(pos_id) = pos[1].as_i64() {
                    id.get_or_insert(pos_id);
                } else if let Some(s) = pos[1].as_str() {
                    slug.get_or_insert_with(|| s.to_owned());
                } else {
                    return Err(mj_err("od_entry: second argument must be slug or ID."));
                }
            }
            _ => return Err(mj_err("od_entry: too many positional arguments.")),
        }
    }
    Ok(EntryLookupSpec {
        type_key,
        slug,
        id,
        locale,
        status,
        include_body,
    })
}

pub(super) fn parse_terms_query_spec(
    raw: &[Value],
    default_locale: &str,
) -> Result<TermsQuerySpec, minijinja::Error> {
    let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
    let pos_tax = if pos.len() == 1 {
        Some(
            pos[0]
                .as_str()
                .ok_or_else(|| mj_err("od_terms: taxonomy key must be a string."))?
                .to_owned(),
        )
    } else if pos.len() > 1 {
        return Err(mj_err("od_terms: accepts at most 1 positional argument."));
    } else {
        None
    };
    let kw_tax = kwargs.get::<Option<String>>("taxonomy")?;
    let hide_empty = kwargs.get::<Option<bool>>("hide_empty")?.unwrap_or(false);
    let parent_id = kwargs.get::<Option<i64>>("parent_id")?;
    let limit = kwargs
        .get::<Option<i64>>("limit")?
        .unwrap_or(100)
        .clamp(1, 200);
    let locale = kwargs
        .get::<Option<String>>("locale")?
        .unwrap_or_else(|| default_locale.to_owned());
    kwargs.assert_all_used()?;
    let taxonomy = kw_tax
        .or(pos_tax)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| mj_err("od_terms: taxonomy key is required."))?;
    Ok(TermsQuerySpec {
        taxonomy,
        hide_empty,
        parent_id,
        limit,
        locale,
    })
}
