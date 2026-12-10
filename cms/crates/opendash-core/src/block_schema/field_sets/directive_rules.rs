use std::collections::{BTreeMap, BTreeSet};

use crate::{
    field_schema::{
        ConditionGroups, ConditionRule, FieldSpec, FieldType, MAX_CONDITION_GROUPS,
        MAX_CONDITION_RULES_PER_GROUP, MAX_GROUP_DEPTH, MediaFieldKind, effective_value_for_spec,
        eval_rule_against_value, valid_css_var_name,
    },
    id::{valid_kebab_segment_with_limit, valid_snake_key},
};

use super::{
    BlockFieldSetDirective, CoreSetDef, RESERVED_FIELD_SET_PREFIX, ResolvedFieldSet,
    ResolvedFieldSetMap, core_field_set_registry,
};

pub(super) fn valid_generated_accordion_key(spec: &FieldSpec) -> bool {
    if spec.field_type != FieldType::Accordion {
        return false;
    }
    let suffix = if !spec.endpoint {
        spec.key.strip_prefix("od_fs_acc_")
    } else {
        spec.key.strip_prefix("od_fs_end_")
    };
    suffix.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn validate_author_field_key(
    spec: &FieldSpec,
    allow_preexpanded_od_fs: bool,
) -> Result<(), &'static str> {
    if spec.key.starts_with(RESERVED_FIELD_SET_PREFIX)
        && !(allow_preexpanded_od_fs && valid_generated_accordion_key(spec))
    {
        return Err("Field keys starting with 'od_fs_' are reserved for expanded field sets.");
    }
    Ok(())
}

pub(super) fn parse_field_set_ref(raw: &str) -> Result<(&str, &str), &'static str> {
    let Some((owner, key)) = raw.split_once('/') else {
        return Err("use_field_set must have the form '<owner>/<set_key>'.");
    };
    if !(owner == "core" || valid_kebab_segment_with_limit(owner, 64)) || !valid_snake_key(key) {
        return Err("Invalid owner or set key in use_field_set.");
    }
    Ok((owner, key))
}

pub(super) fn resolve_set_lookup<'a>(
    use_id: &str,
    owner_prefix: Option<&str>,
    theme_sets: &'a ResolvedFieldSetMap,
) -> Result<ResolvedSetView<'a>, &'static str> {
    let (set_owner, _) = parse_field_set_ref(use_id)?;
    if set_owner == "core" {
        let core = core_field_set_registry()
            .get(use_id)
            .ok_or("Unknown core/* field set referenced by use_field_set.")?;
        return Ok(ResolvedSetView::Core(core));
    }
    if owner_prefix != Some(set_owner) {
        return Err("Cross-package use_field_set references are forbidden.");
    }
    let theme_set = theme_sets
        .get(use_id)
        .ok_or("Unknown theme block field set referenced by use_field_set.")?;
    Ok(ResolvedSetView::Theme(theme_set))
}

pub(super) enum ResolvedSetView<'a> {
    Core(&'a CoreSetDef),
    Theme(&'a ResolvedFieldSet),
}

impl<'a> ResolvedSetView<'a> {
    pub(super) fn title(&self) -> &str {
        match self {
            Self::Core(c) => c.title,
            Self::Theme(t) => &t.title,
        }
    }

    pub(super) fn fields(&self) -> &[FieldSpec] {
        match self {
            Self::Core(c) => &c.fields,
            Self::Theme(t) => &t.fields,
        }
    }

    pub(super) fn origin_for(&self, rel_key: &str, full_id: &str) -> Option<String> {
        match self {
            Self::Core(_) => Some(full_id.to_owned()),
            Self::Theme(t) => t.origins.get(rel_key).cloned(),
        }
    }
}

pub(super) fn and_merge_conditions(
    a: Option<ConditionGroups>,
    b: Option<ConditionGroups>,
) -> Result<Option<ConditionGroups>, &'static str> {
    match (a, b) {
        (None, x) | (x, None) => Ok(x),
        (Some(ga), Some(gb)) => {
            if ga.is_empty() || gb.is_empty() {
                return Err("Merged conditions must contain at least 1 OR group.");
            }
            let mut merged: ConditionGroups = Vec::new();
            for group_a in &ga {
                for group_b in &gb {
                    let mut combined: Vec<ConditionRule> = group_a.clone();
                    for rule in group_b {
                        if !combined.contains(rule) {
                            combined.push(rule.clone());
                        }
                    }
                    if combined.len() > MAX_CONDITION_RULES_PER_GROUP {
                        return Err("Merged conditions exceed 8 rules per AND group.");
                    }
                    if !merged.contains(&combined) {
                        merged.push(combined);
                    }
                    if merged.len() > MAX_CONDITION_GROUPS {
                        return Err("Merged conditions exceed the limit of 8 OR groups.");
                    }
                }
            }
            Ok(Some(merged))
        }
    }
}

fn prune_omitted_field_conditions(
    conds: Option<ConditionGroups>,
    omitted_specs: &BTreeMap<String, FieldSpec>,
) -> Result<Option<ConditionGroups>, &'static str> {
    let Some(groups) = conds else {
        return Ok(None);
    };
    let mut surviving_groups = Vec::new();
    for group in groups {
        let mut surviving_rules = Vec::new();
        let mut group_impossible = false;
        for rule in group {
            if let Some(omitted_spec) = omitted_specs.get(&rule.field) {
                let effective = effective_value_for_spec(omitted_spec, None);
                if eval_rule_against_value(&rule, Some(omitted_spec), &effective) {
                    continue;
                } else {
                    group_impossible = true;
                    break;
                }
            }
            surviving_rules.push(rule);
        }
        if group_impossible {
            continue;
        }
        if surviving_rules.is_empty() {
            return Ok(None);
        }
        surviving_groups.push(surviving_rules);
    }
    if surviving_groups.is_empty() {
        return Err("Omitting a condition field leaves a dependent field permanently unreachable.");
    }
    Ok(Some(surviving_groups))
}

pub(super) fn field_supports_css_var(spec: &FieldSpec) -> bool {
    match spec.field_type {
        FieldType::Number
        | FieldType::Range
        | FieldType::RadioButtons
        | FieldType::Color
        | FieldType::Spacing => true,
        FieldType::Select => !spec.multiple && spec.options_source.is_none(),
        FieldType::Media => spec.effective_media_kind() == MediaFieldKind::Image,
        _ => false,
    }
}

pub(super) fn check_scoped_compat_rec(
    fields: &[FieldSpec],
    extra_depth: usize,
    in_repeater: bool,
) -> Result<(), &'static str> {
    if in_repeater && extra_depth > 1 {
        return Err("Scoped field set nesting exceeds repeater group depth.");
    }
    if extra_depth > MAX_GROUP_DEPTH {
        return Err("Scoped field set exceeds maximum group depth of 2.");
    }
    for f in fields {
        if f.responsive || f.css_var.is_some() {
            return Err(
                "A field set containing responsive or css_var fields requires flatten: true.",
            );
        }
        if f.field_type == FieldType::Group {
            check_scoped_compat_rec(&f.fields, extra_depth + 1, in_repeater)?;
        } else if f.field_type == FieldType::Repeater {
            if in_repeater {
                return Err("Nested repeaters inside field sets are forbidden.");
            }
            check_scoped_compat_rec(&f.fields, extra_depth, true)?;
        }
    }
    Ok(())
}

pub(super) fn collect_retained_fields(
    d: &BlockFieldSetDirective,
    view: &ResolvedSetView<'_>,
) -> Result<(Vec<FieldSpec>, BTreeMap<String, FieldSpec>), &'static str> {
    if d.pick.is_some() && d.omit.is_some() {
        return Err("pick and omit on use_field_set are mutually exclusive.");
    }
    let data_keys: BTreeSet<&str> = view
        .fields()
        .iter()
        .filter(|f| !f.is_ui_only())
        .map(|f| f.key.as_str())
        .collect();

    let pick_set: Option<BTreeSet<&str>> = if let Some(pick) = &d.pick {
        if pick.is_empty() {
            return Err("pick on use_field_set must not be empty.");
        }
        for k in pick {
            if !data_keys.contains(k.as_str()) {
                return Err("pick references a key that is not a data field in the target set.");
            }
        }
        Some(pick.iter().map(String::as_str).collect())
    } else {
        None
    };

    let omit_set: Option<BTreeSet<&str>> = if let Some(omit) = &d.omit {
        if omit.is_empty() {
            return Err("omit on use_field_set must not be empty.");
        }
        for k in omit {
            if !data_keys.contains(k.as_str()) {
                return Err("omit references a key that is not a data field in the target set.");
            }
        }
        Some(omit.iter().map(String::as_str).collect())
    } else {
        None
    };

    let is_retained = |key: &str| -> bool {
        if let Some(p) = &pick_set {
            p.contains(key)
        } else if let Some(o) = &omit_set {
            !o.contains(key)
        } else {
            true
        }
    };

    for k in d.defaults.keys() {
        if !data_keys.contains(k.as_str()) || !is_retained(k.as_str()) {
            return Err("defaults key must name a retained data field in the target field set.");
        }
    }
    for k in d.field_conditions.keys() {
        if !data_keys.contains(k.as_str()) || !is_retained(k.as_str()) {
            return Err(
                "field_conditions key must name a retained data field in the target field set.",
            );
        }
    }
    for (k, raw_var) in &d.field_css_vars {
        if !data_keys.contains(k.as_str()) || !is_retained(k.as_str()) {
            return Err(
                "field_css_vars key must name a retained data field in the target field set.",
            );
        }
        if !raw_var.is_empty() && !valid_css_var_name(raw_var) {
            return Err("field_css_vars value must be a valid --od-* CSS variable name.");
        }
    }

    let mut retained = Vec::new();
    let mut omitted_specs = BTreeMap::new();
    for spec in view.fields() {
        if spec.is_ui_only() {
            continue;
        }
        if is_retained(&spec.key) {
            let mut next = spec.clone();
            if let Some(new_def) = d.defaults.get(&spec.key) {
                next.default = Some(new_def.clone());
            }
            retained.push(next);
        } else {
            omitted_specs.insert(spec.key.clone(), spec.clone());
        }
    }
    if retained.is_empty() {
        return Err("pick/omit filters must leave at least 1 data field.");
    }
    for spec in &mut retained {
        if let Some(dep_field) = spec.taxonomy_from_field.as_deref()
            && omitted_specs.contains_key(dep_field)
        {
            return Err(
                "Cannot omit a taxonomy selector while retaining a term_ref using taxonomy_from_field.",
            );
        }
        spec.conditions = prune_omitted_field_conditions(spec.conditions.take(), &omitted_specs)?;
    }
    Ok((retained, omitted_specs))
}

pub(super) fn record_nested_origins(
    spec: &FieldSpec,
    view: &ResolvedSetView<'_>,
    use_id: &str,
    rel_path: &str,
    out_path: &str,
    out_origins: &mut BTreeMap<String, String>,
) {
    if let Some(origin) = view.origin_for(rel_path, use_id) {
        out_origins.insert(out_path.to_owned(), origin);
    }
    for child in &spec.fields {
        record_nested_origins(
            child,
            view,
            use_id,
            &format!("{rel_path}.{}", child.key),
            &format!("{out_path}.{}", child.key),
            out_origins,
        );
    }
}
