use std::collections::HashMap;

use minijinja::{Value, value::ValueKind};

use super::args::mj_err;

pub(super) const MAX_ID_LIST_ITEMS: usize = 200;

pub(super) fn map_val(map: Option<&Value>, key: &str) -> Option<Value> {
    map?.get_attr(key)
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_none())
}

pub(super) fn map_str(map: Option<&Value>, key: &str) -> Option<String> {
    map?.get_attr(key)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
}

pub(super) fn map_opt_str(map: Option<&Value>, key: &str) -> Option<String> {
    map_str(map, key).filter(|s| !s.trim().is_empty())
}

pub(super) fn map_i64(map: Option<&Value>, key: &str) -> Option<i64> {
    map?.get_attr(key).ok().and_then(|v| v.as_i64())
}

pub(super) fn map_bool(map: Option<&Value>, key: &str) -> Option<bool> {
    map?.get_attr(key).ok().and_then(|v| {
        if v.is_undefined() || v.is_none() {
            None
        } else {
            Some(v.is_true())
        }
    })
}

pub(super) fn extract_single_hydrated_id(val: &Value) -> Option<i64> {
    if val.is_undefined() || val.is_none() {
        return None;
    }
    if let Some(id) = val.as_i64() {
        return (id > 0).then_some(id);
    }
    if val.kind() == ValueKind::Map {
        return val
            .get_attr("id")
            .ok()
            .and_then(|v| v.as_i64())
            .filter(|id| *id > 0);
    }
    None
}

pub(super) fn extract_hydrated_id_list(
    val: Option<&Value>,
    arg_name: &str,
    fn_name: &str,
) -> Result<Option<Vec<i64>>, minijinja::Error> {
    let Some(val) = val.filter(|v| !v.is_undefined() && !v.is_none()) else {
        return Ok(None);
    };
    if val.kind() != ValueKind::Seq {
        return Err(mj_err(format!(
            "{fn_name}: '{arg_name}' must be an array of IDs or objects with id."
        )));
    }
    let iter = val
        .try_iter()
        .map_err(|_| mj_err(format!("{fn_name}: '{arg_name}' must be iterable.")))?;
    let mut ids = Vec::new();
    for item in iter {
        if item.is_undefined() || item.is_none() {
            continue;
        }
        if ids.len() >= MAX_ID_LIST_ITEMS {
            return Err(mj_err(format!(
                "{fn_name}: '{arg_name}' exceeds maximum of {MAX_ID_LIST_ITEMS} IDs."
            )));
        }
        let id = extract_single_hydrated_id(&item).ok_or_else(|| {
            mj_err(format!(
                "{fn_name}: '{arg_name}' items must be positive integer IDs or hydrated objects."
            ))
        })?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(Some(ids))
}

pub(super) fn extract_hydrated_term_ids(
    val: Option<&Value>,
    arg_name: &str,
    fn_name: &str,
) -> Result<Option<Vec<i64>>, minijinja::Error> {
    extract_hydrated_id_list(val, arg_name, fn_name)
}

pub(super) fn extract_term_filter(
    val: Option<&Value>,
) -> Result<(Option<i64>, Option<String>), minijinja::Error> {
    let Some(v) = val.filter(|v| !v.is_undefined() && !v.is_none()) else {
        return Ok((None, None));
    };
    if let Some(id) = v.as_i64() {
        return Ok((Some(id), None));
    }
    if let Some(s) = v.as_str() {
        let trimmed = s.trim();
        return Ok((None, (!trimmed.is_empty()).then(|| trimmed.to_owned())));
    }
    if v.kind() == ValueKind::Map {
        if let Some(id) = v
            .get_attr("id")
            .ok()
            .and_then(|x| x.as_i64())
            .filter(|n| *n > 0)
        {
            return Ok((Some(id), None));
        }
        if let Some(slug) = v
            .get_attr("slug")
            .ok()
            .and_then(|x| x.as_str().map(str::trim).map(str::to_owned))
            .filter(|s| !s.is_empty())
        {
            return Ok((None, Some(slug)));
        }
    }
    Err(mj_err(
        "od_query: term must be a slug string, term ID, or hydrated term object.",
    ))
}

pub(super) fn reorder_by_pinned_ids<T>(
    items: &mut [T],
    pinned_ids: &[i64],
    id_of: impl Fn(&T) -> i64,
) {
    let rank: HashMap<i64, usize> = pinned_ids
        .iter()
        .enumerate()
        .map(|(idx, &id)| (id, idx))
        .collect();
    items.sort_by_key(|item| rank.get(&id_of(item)).copied().unwrap_or(usize::MAX));
}
