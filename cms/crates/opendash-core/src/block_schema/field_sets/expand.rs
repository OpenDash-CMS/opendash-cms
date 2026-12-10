use std::collections::{BTreeMap, HashMap};

use crate::{
    field_schema::{FieldSpec, FieldType, MAX_GROUP_DEPTH},
    id::valid_snake_key,
};

use super::super::RESERVED_BLOCK_FIELD_KEYS;
use super::{
    BlockFieldSetDecl, MAX_EXPANDED_SPECS_PER_SET, MAX_FIELD_SET_DEPTH, MAX_THEME_FIELD_SETS,
    RESERVED_FIELD_SET_PREFIX, RawBlockFieldEntry, ResolvedFieldSet, ResolvedFieldSetMap,
    directive_rules::{
        and_merge_conditions, check_scoped_compat_rec, collect_retained_fields,
        field_supports_css_var, parse_field_set_ref, record_nested_origins, resolve_set_lookup,
        validate_author_field_key,
    },
};

fn join_origin_path(prefix: &str, seg: &str) -> String {
    if prefix.is_empty() {
        seg.to_owned()
    } else {
        format!("{prefix}.{seg}")
    }
}

fn collect_set_refs_in_entries(entries: &[RawBlockFieldEntry], out: &mut Vec<String>) {
    for entry in entries {
        match entry {
            RawBlockFieldEntry::Field { children, .. } => {
                collect_set_refs_in_entries(children, out);
            }
            RawBlockFieldEntry::Directive(d) => {
                out.push(d.use_field_set.clone());
            }
        }
    }
}

fn dfs_resolve_theme_set<'a>(
    full_id: &'a str,
    theme_id: &str,
    raw_sets: &'a BTreeMap<String, BlockFieldSetDecl>,
    deps_map: &'a BTreeMap<String, Vec<String>>,
    dfs_state: &mut HashMap<&'a str, u8>,
    depth: usize,
    resolved: &mut ResolvedFieldSetMap,
) -> Result<(), &'static str> {
    match dfs_state.get(full_id).copied().unwrap_or(0) {
        1 => return Err("Cyclic dependency detected in theme.json block_field_sets."),
        2 => return Ok(()),
        _ => {}
    }
    if depth > MAX_FIELD_SET_DEPTH {
        return Err("block_field_sets nesting exceeds maximum depth of 4.");
    }
    dfs_state.insert(full_id, 1);

    if let Some(deps) = deps_map.get(full_id) {
        for dep in deps {
            let (owner, _) = parse_field_set_ref(dep)?;
            if owner == "core" {
                continue;
            }
            if owner != theme_id {
                return Err(
                    "Theme block_field_sets may only reference core/* or the current theme.",
                );
            }
            if !deps_map.contains_key(dep.as_str()) {
                return Err("Referenced theme field set does not exist in block_field_sets.");
            }
            let next_key = deps_map
                .get_key_value(dep.as_str())
                .map(|(k, _)| k.as_str())
                .unwrap_or(dep);
            dfs_resolve_theme_set(
                next_key,
                theme_id,
                raw_sets,
                deps_map,
                dfs_state,
                depth + 1,
                resolved,
            )?;
        }
    }

    let (_, short_key) = full_id.split_once('/').unwrap_or(("", full_id));
    let decl = &raw_sets[short_key];
    let mut seq = 0usize;
    let mut fields = Vec::new();
    let mut origins = BTreeMap::new();
    expand_entries_in_scope(
        &decl.fields,
        Some(theme_id),
        resolved,
        0,
        false,
        &mut seq,
        "",
        false,
        &mut fields,
        &mut origins,
    )?;
    if fields.len() > MAX_EXPANDED_SPECS_PER_SET {
        return Err("Expanded block_field_sets entry exceeds 48 top-level specs.");
    }
    if !fields.iter().any(|f| !f.is_ui_only()) {
        return Err("Each block_field_sets entry must produce at least 1 data field.");
    }
    crate::field_schema::validate_field_specs(
        &fields,
        crate::field_schema::FieldContext::StudioBlock,
    )?;

    resolved.insert(
        full_id.to_owned(),
        ResolvedFieldSet {
            title: decl.title.clone(),
            fields,
            origins,
        },
    );
    dfs_state.insert(full_id, 2);
    Ok(())
}

/// Validates and expands all declarations in `theme.json -> block_field_sets`.
pub fn resolve_theme_field_sets(
    theme_id: &str,
    raw_sets: &BTreeMap<String, BlockFieldSetDecl>,
) -> Result<ResolvedFieldSetMap, &'static str> {
    if raw_sets.is_empty() {
        return Ok(BTreeMap::new());
    }
    if theme_id == "core" {
        return Err("Theme ID 'core' must not override core block field sets.");
    }
    if raw_sets.len() > MAX_THEME_FIELD_SETS {
        return Err("A theme may declare at most 64 block_field_sets.");
    }

    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (set_key, decl) in raw_sets {
        if !valid_snake_key(set_key) {
            return Err("Each key in theme.json block_field_sets must be valid snake_case.");
        }
        if set_key.starts_with(RESERVED_FIELD_SET_PREFIX) {
            return Err("block_field_sets keys must not start with 'od_fs_'.");
        }
        if decl.title.trim().is_empty()
            || decl.title.chars().count() > 80
            || decl.title.chars().any(char::is_control)
        {
            return Err(
                "block_field_sets title must be nonempty, <= 80 characters, and contain no control characters.",
            );
        }
        if let Some(desc) = &decl.description
            && (desc.chars().count() > 240 || desc.chars().any(char::is_control))
        {
            return Err("block_field_sets description must be <= 240 characters.");
        }
        if decl.fields.is_empty() {
            return Err("Each block_field_sets entry must define at least 1 field or directive.");
        }
        let mut refs = Vec::new();
        collect_set_refs_in_entries(&decl.fields, &mut refs);
        deps_map.insert(format!("{theme_id}/{set_key}"), refs);
    }

    let mut dfs_state = HashMap::new();
    let mut resolved = ResolvedFieldSetMap::new();
    let all_ids: Vec<String> = deps_map.keys().cloned().collect();
    for full_id in &all_ids {
        dfs_resolve_theme_set(
            full_id,
            theme_id,
            raw_sets,
            &deps_map,
            &mut dfs_state,
            1,
            &mut resolved,
        )?;
    }
    Ok(resolved)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn expand_entries_in_scope(
    entries: &[RawBlockFieldEntry],
    owner_prefix: Option<&str>,
    theme_sets: &ResolvedFieldSetMap,
    group_depth: usize,
    in_repeater: bool,
    seq: &mut usize,
    prefix_path: &str,
    allow_preexpanded_od_fs: bool,
    out_fields: &mut Vec<FieldSpec>,
    out_origins: &mut BTreeMap<String, String>,
) -> Result<(), &'static str> {
    for entry in entries {
        match entry {
            RawBlockFieldEntry::Field { spec, children } => {
                validate_author_field_key(spec, allow_preexpanded_od_fs)?;
                let mut cloned = (**spec).clone();
                if !children.is_empty() {
                    if !cloned.field_type.is_container() {
                        return Err("Only group and repeater may contain child fields.");
                    }
                    let next_depth = if cloned.field_type == FieldType::Group {
                        group_depth + 1
                    } else {
                        group_depth
                    };
                    let next_rep = in_repeater || cloned.field_type == FieldType::Repeater;
                    let child_prefix = join_origin_path(prefix_path, &cloned.key);
                    let mut expanded_children = Vec::new();
                    expand_entries_in_scope(
                        children,
                        owner_prefix,
                        theme_sets,
                        next_depth,
                        next_rep,
                        seq,
                        &child_prefix,
                        allow_preexpanded_od_fs,
                        &mut expanded_children,
                        out_origins,
                    )?;
                    cloned.fields = expanded_children;
                }
                out_fields.push(cloned);
            }
            RawBlockFieldEntry::Directive(d) => {
                let view = resolve_set_lookup(&d.use_field_set, owner_prefix, theme_sets)?;
                let (mut retained, _) = collect_retained_fields(d, &view)?;
                if !d.flatten {
                    let Some(group_key) = d.key.as_deref() else {
                        return Err("Scoped use_field_set requires a 'key'.");
                    };
                    if !valid_snake_key(group_key)
                        || RESERVED_BLOCK_FIELD_KEYS.contains(&group_key)
                        || group_key.starts_with(RESERVED_FIELD_SET_PREFIX)
                    {
                        return Err("Invalid or reserved key for scoped use_field_set.");
                    }
                    if d.open_by_default {
                        return Err("open_by_default is only valid when flatten == true.");
                    }
                    if !d.field_conditions.is_empty() {
                        return Err("field_conditions is only supported when flatten == true.");
                    }
                    if !d.field_css_vars.is_empty() {
                        return Err("field_css_vars is only supported when flatten == true.");
                    }
                    check_scoped_compat_rec(&retained, group_depth + 1, in_repeater)?;
                    let custom_lbl = d.label.as_deref().map(str::trim).filter(|s| !s.is_empty());
                    let group_label = custom_lbl.unwrap_or_else(|| view.title()).to_owned();
                    let group_path = join_origin_path(prefix_path, group_key);
                    if custom_lbl.is_none()
                        && let Some(core_id) = view.origin_for("", &d.use_field_set).or_else(|| {
                            d.use_field_set
                                .starts_with("core/")
                                .then(|| d.use_field_set.clone())
                        })
                    {
                        out_origins.insert(group_path.clone(), core_id);
                    }
                    for child in &retained {
                        let out_child = join_origin_path(&group_path, &child.key);
                        record_nested_origins(
                            child,
                            &view,
                            &d.use_field_set,
                            &child.key,
                            &out_child,
                            out_origins,
                        );
                    }
                    let mut group = FieldSpec::new(FieldType::Group, group_key, group_label);
                    group.conditions = d.conditions.clone();
                    group.fields = retained;
                    out_fields.push(group);
                } else {
                    if d.key.is_some() {
                        return Err("key must not be set when flatten == true.");
                    }
                    let acc_label = d
                        .label
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    if d.open_by_default && acc_label.is_none() {
                        return Err(
                            "open_by_default requires a non-empty label when flatten == true.",
                        );
                    }
                    if acc_label.is_some() && (in_repeater || group_depth >= MAX_GROUP_DEPTH) {
                        return Err(
                            "A flattened field set with an accordion label cannot be placed inside a repeater or a level-2 group.",
                        );
                    }
                    if !d.field_css_vars.is_empty() && in_repeater {
                        return Err("field_css_vars cannot be used inside a repeater.");
                    }
                    for spec in &mut retained {
                        if let Some(raw_var) = d.field_css_vars.get(&spec.key) {
                            if raw_var.is_empty() {
                                spec.css_var = None;
                            } else {
                                if !field_supports_css_var(spec) {
                                    return Err(
                                        "field_css_vars target field type does not support css_var.",
                                    );
                                }
                                spec.css_var = Some(raw_var.clone());
                            }
                        }
                        let extra_cond = d.field_conditions.get(&spec.key).cloned();
                        let merged = and_merge_conditions(d.conditions.clone(), extra_cond)?;
                        spec.conditions = and_merge_conditions(merged, spec.conditions.take())?;
                    }
                    let acc_idx = acc_label.as_ref().map(|_| {
                        let idx = *seq;
                        *seq += 1;
                        idx
                    });
                    if let (Some(lbl), Some(idx)) = (&acc_label, acc_idx) {
                        let mut acc = FieldSpec::new(
                            FieldType::Accordion,
                            format!("od_fs_acc_{idx}"),
                            lbl.clone(),
                        );
                        acc.open_by_default = d.open_by_default;
                        acc.conditions = d.conditions.clone();
                        out_fields.push(acc);
                    }
                    for spec in retained {
                        let out_child = join_origin_path(prefix_path, &spec.key);
                        record_nested_origins(
                            &spec,
                            &view,
                            &d.use_field_set,
                            &spec.key,
                            &out_child,
                            out_origins,
                        );
                        out_fields.push(spec);
                    }
                    if let Some(idx) = acc_idx {
                        let mut end_acc =
                            FieldSpec::new(FieldType::Accordion, format!("od_fs_end_{idx}"), "");
                        end_acc.endpoint = true;
                        out_fields.push(end_acc);
                    }
                }
            }
        }
    }
    Ok(())
}
