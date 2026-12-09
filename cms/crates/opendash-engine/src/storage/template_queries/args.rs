use minijinja::{
    Value,
    value::{Kwargs, ValueKind, from_args},
};

use super::{
    field_filters::{parse_sort_spec, parse_where_clauses},
    hydration_args::{
        extract_hydrated_id_list, extract_hydrated_term_ids, extract_term_filter, map_bool,
        map_i64, map_opt_str, map_str, map_val,
    },
    queries::{EntryLookupSpec, QueryEntriesSpec, QueryPageSpec},
    taxonomy_menu_queries::TermsQuerySpec,
};

pub(super) fn mj_err(msg: impl Into<String>) -> minijinja::Error {
    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg.into())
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
    let kw_query_mode = kwargs.get::<Option<String>>("query_mode")?;
    let kw_limit = kwargs.get::<Option<i64>>("limit")?;
    let kw_offset = kwargs.get::<Option<i64>>("offset")?;
    let kw_page = kwargs.get::<Option<i64>>("page")?;
    let kw_per_page = kwargs.get::<Option<i64>>("per_page")?;
    let kw_sort = kwargs.get::<Option<String>>("sort")?;
    let kw_order = kwargs.get::<Option<String>>("order")?;
    let kw_tax = kwargs.get::<Option<String>>("taxonomy")?;
    let kw_tax_key = kwargs.get::<Option<String>>("taxonomy_key")?;
    let kw_term = kwargs.get::<Option<Value>>("term")?;
    let kw_term_ids = kwargs.get::<Option<Value>>("term_ids")?;
    let kw_include_descendants = kwargs.get::<Option<bool>>("include_descendants")?;
    let kw_search = kwargs.get::<Option<String>>("search")?;
    let kw_exclude_id = kwargs.get::<Option<i64>>("exclude_id")?;
    let kw_include_ids = kwargs.get::<Option<Value>>("include_ids")?;
    let kw_exclude_ids = kwargs.get::<Option<Value>>("exclude_ids")?;
    let kw_exclude_current = kwargs.get::<Option<bool>>("exclude_current")?;
    let kw_where = kwargs.get::<Option<Value>>("where")?;
    let kw_field_filters = kwargs.get::<Option<Value>>("field_filters")?;
    let kw_locale = kwargs.get::<Option<String>>("locale")?;
    let kw_status = kwargs.get::<Option<String>>("status")?;
    let kw_include_body = kwargs.get::<Option<bool>>("include_body")?;
    kwargs.assert_all_used()?;

    let query_mode = kw_query_mode.or_else(|| map_opt_str(pos_map, "query_mode"));
    let manual_mode = match query_mode.as_deref().map(str::trim) {
        None | Some("dynamic") => false,
        Some("manual") => true,
        Some(other) => {
            return Err(mj_err(format!(
                "od_query: unsupported query_mode '{other}'."
            )));
        }
    };

    let limit = if manual_mode {
        kw_limit.unwrap_or(200).clamp(1, 200)
    } else {
        kw_limit
            .or_else(|| map_i64(pos_map, "limit"))
            .unwrap_or(10)
            .clamp(1, 200)
    };
    let offset = if allow_pagination || manual_mode {
        kw_offset.unwrap_or(0).max(0)
    } else {
        kw_offset
            .or_else(|| map_i64(pos_map, "offset"))
            .unwrap_or(0)
            .max(0)
    };
    let page = if allow_pagination {
        kw_page
            .or_else(|| map_i64(pos_map, "page"))
            .unwrap_or(1)
            .max(1)
    } else {
        1
    };
    let per_page = if allow_pagination {
        kw_per_page
            .or_else(|| map_i64(pos_map, "per_page"))
            .or(kw_limit)
            .or_else(|| (!manual_mode).then(|| map_i64(pos_map, "limit")).flatten())
            .unwrap_or(10)
            .clamp(1, 200)
    } else {
        limit
    };
    let explicit_sort = kw_sort.or(kw_order).or_else(|| {
        (!manual_mode)
            .then(|| map_opt_str(pos_map, "sort").or_else(|| map_opt_str(pos_map, "order")))
            .flatten()
    });
    let has_explicit_sort = explicit_sort.is_some();
    let sort_raw = explicit_sort.unwrap_or_else(|| "published_at_desc".to_owned());
    let sort = parse_sort_spec(&sort_raw)?;
    let taxonomy = kw_tax.or(kw_tax_key).or_else(|| {
        (!manual_mode)
            .then(|| {
                map_opt_str(pos_map, "taxonomy").or_else(|| map_opt_str(pos_map, "taxonomy_key"))
            })
            .flatten()
    });
    let term = kw_term.or_else(|| (!manual_mode).then(|| map_val(pos_map, "term")).flatten());
    let term_ids_val = kw_term_ids.or_else(|| {
        (!manual_mode)
            .then(|| map_val(pos_map, "term_ids"))
            .flatten()
    });
    let term_ids = extract_hydrated_term_ids(term_ids_val.as_ref(), "term_ids", "od_query")?;
    let include_descendants = kw_include_descendants
        .or_else(|| {
            (!manual_mode)
                .then(|| map_bool(pos_map, "include_descendants"))
                .flatten()
        })
        .unwrap_or(false);
    let search = kw_search.or_else(|| (!manual_mode).then(|| map_str(pos_map, "search")).flatten());
    let exclude_id = kw_exclude_id.or_else(|| {
        (!manual_mode)
            .then(|| map_i64(pos_map, "exclude_id"))
            .flatten()
    });
    let allow_map_include_ids = manual_mode || query_mode.is_none();
    let include_ids_val = kw_include_ids.or_else(|| {
        allow_map_include_ids
            .then(|| map_val(pos_map, "include_ids"))
            .flatten()
    });
    let include_ids =
        extract_hydrated_id_list(include_ids_val.as_ref(), "include_ids", "od_query")?;
    let exclude_ids_val = kw_exclude_ids.or_else(|| {
        (!manual_mode)
            .then(|| map_val(pos_map, "exclude_ids"))
            .flatten()
    });
    let mut exclude_ids =
        extract_hydrated_id_list(exclude_ids_val.as_ref(), "exclude_ids", "od_query")?
            .unwrap_or_default();
    if let Some(id) = exclude_id
        && !exclude_ids.contains(&id)
    {
        exclude_ids.push(id);
    }
    let exclude_current = kw_exclude_current
        .or_else(|| {
            (!manual_mode)
                .then(|| map_bool(pos_map, "exclude_current"))
                .flatten()
        })
        .unwrap_or(false);
    let where_val = kw_where.or_else(|| map_val(pos_map, "where"));
    let filters_val = kw_field_filters.or_else(|| map_val(pos_map, "field_filters"));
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
    let locale = kw_locale
        .or_else(|| map_str(pos_map, "locale"))
        .unwrap_or_else(|| default_locale.to_owned());
    let status = kw_status
        .or_else(|| map_str(pos_map, "status"))
        .unwrap_or_else(|| "published".to_owned());
    let include_body = kw_include_body
        .or_else(|| map_bool(pos_map, "include_body"))
        .unwrap_or(false);

    let explicit_type = kw_type
        .or(pos_type)
        .or_else(|| map_opt_str(pos_map, "type"))
        .or_else(|| {
            (!manual_mode)
                .then(|| map_opt_str(pos_map, "type_key"))
                .flatten()
        });
    let has_explicit_type = explicit_type.is_some();
    let type_key = explicit_type.unwrap_or_else(|| "post".to_owned());
    let (term_id, term_slug) = extract_term_filter(term.as_ref())?;
    Ok((
        QueryEntriesSpec {
            type_key,
            has_explicit_type,
            manual_mode,
            has_explicit_sort,
            limit,
            offset,
            sort,
            taxonomy,
            term_slug,
            term_id,
            term_ids,
            include_descendants,
            search,
            include_ids,
            exclude_ids,
            exclude_current,
            current_entry_id: None,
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
    let pos_map = (pos.len() == 1 && pos[0].kind() == ValueKind::Map).then_some(&pos[0]);
    let pos_tax = if pos.len() == 1 && pos_map.is_none() {
        Some(
            pos[0]
                .as_str()
                .ok_or_else(|| mj_err("od_terms: taxonomy key or options map required."))?
                .to_owned(),
        )
    } else if pos.len() > 1 {
        return Err(mj_err("od_terms: accepts at most 1 positional argument."));
    } else {
        None
    };
    let kw_query_mode = kwargs.get::<Option<String>>("query_mode")?;
    let kw_tax = kwargs.get::<Option<String>>("taxonomy")?;
    let kw_tax_key = kwargs.get::<Option<String>>("taxonomy_key")?;
    let kw_include_ids = kwargs.get::<Option<Value>>("include_ids")?;
    let kw_parent_only = kwargs.get::<Option<bool>>("parent_only")?;
    let kw_hide_empty = kwargs.get::<Option<bool>>("hide_empty")?;
    let kw_parent_id = kwargs.get::<Option<i64>>("parent_id")?;
    let kw_limit = kwargs.get::<Option<i64>>("limit")?;
    let kw_locale = kwargs.get::<Option<String>>("locale")?;
    kwargs.assert_all_used()?;

    let query_mode = kw_query_mode.or_else(|| map_opt_str(pos_map, "query_mode"));
    let manual_mode = match query_mode.as_deref().map(str::trim) {
        None | Some("dynamic") => false,
        Some("manual") => true,
        Some(other) => {
            return Err(mj_err(format!(
                "od_terms: unsupported query_mode '{other}'."
            )));
        }
    };
    let allow_map_include_ids = manual_mode || query_mode.is_none();
    let include_ids_val = kw_include_ids.or_else(|| {
        allow_map_include_ids
            .then(|| map_val(pos_map, "include_ids"))
            .flatten()
    });
    let mut include_ids =
        extract_hydrated_term_ids(include_ids_val.as_ref(), "include_ids", "od_terms")?;
    if manual_mode && include_ids.is_none() {
        include_ids = Some(Vec::new());
    }
    let parent_only = kw_parent_only
        .or_else(|| {
            (!manual_mode)
                .then(|| map_bool(pos_map, "parent_only"))
                .flatten()
        })
        .unwrap_or(false);
    let hide_empty = kw_hide_empty
        .or_else(|| {
            (!manual_mode)
                .then(|| map_bool(pos_map, "hide_empty"))
                .flatten()
        })
        .unwrap_or(false);
    let parent_id = kw_parent_id.or_else(|| {
        (!manual_mode)
            .then(|| map_i64(pos_map, "parent_id"))
            .flatten()
    });
    let limit = if manual_mode {
        kw_limit.unwrap_or(200).clamp(1, 200)
    } else {
        kw_limit
            .or_else(|| map_i64(pos_map, "limit"))
            .unwrap_or(100)
            .clamp(1, 200)
    };
    let locale = kw_locale
        .or_else(|| map_str(pos_map, "locale"))
        .unwrap_or_else(|| default_locale.to_owned());
    let taxonomy = kw_tax
        .or(kw_tax_key)
        .or(pos_tax)
        .or_else(|| map_opt_str(pos_map, "taxonomy"))
        .or_else(|| map_opt_str(pos_map, "taxonomy_key"))
        .unwrap_or_default()
        .trim()
        .to_owned();
    if taxonomy.is_empty() && !manual_mode {
        return Err(mj_err("od_terms: taxonomy key is required."));
    }
    Ok(TermsQuerySpec {
        taxonomy,
        query_mode,
        include_ids,
        parent_only,
        hide_empty,
        parent_id,
        limit,
        locale,
    })
}
